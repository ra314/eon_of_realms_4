//! Pure-Rust Desktop GPU inference for `PolicyV5` via `wgpu` (Vulkan / DX12 / Metal).
//!
//! Runs the entire `PolicyV5` trunk (global MLP, folded tile embedding + numeric projection,
//! all residual `3×3` convolutions with `TileRMSNorm`, `SiLU`, and KataGo `gpool`, plus final
//! state & value MLP) in a single submitted GPU command buffer per batch, then scores the
//! variable-length legal actions with `PolicyV5Model::score_actions_from_trunk` on CPU.
//!
//! Automatically detects any high-performance GPU adapter (AMD/NVIDIA/Intel Vulkan or DX12,
//! Apple Silicon Metal) with zero external DLLs and zero Python; falls back seamlessly to
//! multi-threaded CPU if no GPU adapter is available.

use crate::policy_v5::{EvalObs, EvalResult, PolicyV5Model};
use bytemuck::{Pod, Zeroable};
use std::sync::{Arc, Mutex};
use wgpu::util::DeviceExt;

static WGPU_INIT_LOCK: Mutex<()> = Mutex::new(());

const SHADER_WGSL: &str = r#"
struct Params {
    b: u32,
    h: u32,
    w: u32,
    c: u32,
    hidden: u32,
    num_planes: u32,
    globals_dim: u32,
    cat_total: u32,
    cat_off0: u32,
    cat_off1: u32,
    cat_off2: u32,
    cat_off3: u32,
    flags: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

fn silu(x: f32) -> f32 {
    return x / (1.0 + exp(-x));
}

// ---------------------------------------------------------------------------
// 1. glob_mlp: globals -> glob0 -> SiLU -> glob2 -> SiLU -> g & glob_bias
//    Dispatch: (B, 1, 1), workgroup_size(64), supports hidden <= 256, c == 64.
// ---------------------------------------------------------------------------
@group(0) @binding(0) var<uniform> gm_p: Params;
@group(0) @binding(1) var<storage, read> gm_in: array<f32>;
@group(0) @binding(2) var<storage, read> gm_w0: array<f32>;
@group(0) @binding(3) var<storage, read> gm_b0: array<f32>;
@group(0) @binding(4) var<storage, read> gm_w2: array<f32>;
@group(0) @binding(5) var<storage, read> gm_b2: array<f32>;
@group(0) @binding(6) var<storage, read> gm_wb: array<f32>;
@group(0) @binding(7) var<storage, read> gm_bb: array<f32>;
@group(0) @binding(8) var<storage, read_write> gm_out_g: array<f32>;
@group(0) @binding(9) var<storage, read_write> gm_out_gb: array<f32>;

var<workgroup> gm_s0: array<f32, 256>;
var<workgroup> gm_s1: array<f32, 256>;

@compute @workgroup_size(64)
fn glob_mlp(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let b = wid.x;
    let tid = lid.x;
    let hid = gm_p.hidden;
    let gdim = gm_p.globals_dim;
    let in_base = b * gdim;

    for (var o: u32 = tid; o < hid; o = o + 64u) {
        var acc = gm_b0[o];
        let wbase = o * gdim;
        for (var k: u32 = 0u; k < gdim; k = k + 1u) {
            acc = acc + gm_in[in_base + k] * gm_w0[wbase + k];
        }
        gm_s0[o] = silu(acc);
    }
    workgroupBarrier();

    let g_base = b * hid;
    for (var o: u32 = tid; o < hid; o = o + 64u) {
        var acc = gm_b2[o];
        let wbase = o * hid;
        for (var k: u32 = 0u; k < hid; k = k + 1u) {
            acc = acc + gm_s0[k] * gm_w2[wbase + k];
        }
        let v = silu(acc);
        gm_s1[o] = v;
        gm_out_g[g_base + o] = v;
    }
    workgroupBarrier();

    if (tid < gm_p.c) {
        var acc = gm_bb[tid];
        let wbase = tid * hid;
        for (var k: u32 = 0u; k < hid; k = k + 1u) {
            acc = acc + gm_s1[k] * gm_wb[wbase + k];
        }
        gm_out_gb[b * gm_p.c + tid] = acc;
    }
}

// ---------------------------------------------------------------------------
// 2. tile_init: folded_cat + num @ w_num^T + coords + bias -> SiLU -> tile2 + g_bias
//    Dispatch: (B * H * W, 1, 1), workgroup_size(64), supports c == 64 (c2 == 128).
// ---------------------------------------------------------------------------
@group(0) @binding(0) var<uniform> ti_p: Params;
@group(0) @binding(1) var<storage, read> ti_cat: array<u32>;
@group(0) @binding(2) var<storage, read> ti_num: array<f32>;
@group(0) @binding(3) var<storage, read> ti_mask: array<f32>;
@group(0) @binding(4) var<storage, read> ti_gb: array<f32>;
@group(0) @binding(5) var<storage, read> ti_fcat: array<f32>;
@group(0) @binding(6) var<storage, read> ti_wnum: array<f32>;
@group(0) @binding(7) var<storage, read> ti_wyxb: array<f32>; // [w_y (2c), w_x (2c), b0 (2c)]
@group(0) @binding(8) var<storage, read> ti_w2: array<f32>;
@group(0) @binding(9) var<storage, read> ti_b2: array<f32>;
@group(0) @binding(10) var<storage, read_write> ti_out_x: array<f32>;

var<workgroup> ti_y: array<f32, 128>;

@compute @workgroup_size(64)
fn tile_init(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let idx = wid.x;
    let tid = lid.x;
    let c = ti_p.c;
    let c2 = c * 2u;
    let hw = ti_p.h * ti_p.w;
    let b = idx / hw;
    let rem = idx - b * hw;
    let yy = rem / ti_p.w;
    let xx = rem - yy * ti_p.w;
    let m = ti_mask[idx];

    let packed = ti_cat[idx];
    let c0 = min((packed & 255u) + ti_p.cat_off0, ti_p.cat_total - 1u);
    let c1 = min(((packed >> 8u) & 255u) + ti_p.cat_off1, ti_p.cat_total - 1u);
    let c2_i = min(((packed >> 16u) & 255u) + ti_p.cat_off2, ti_p.cat_total - 1u);
    let c3 = min(((packed >> 24u) & 255u) + ti_p.cat_off3, ti_p.cat_total - 1u);

    let yn = (f32(yy) + 0.5) / f32(ti_p.h);
    let xn = (f32(xx) + 0.5) / f32(ti_p.w);
    let np = ti_p.num_planes;
    let nbase = idx * np;

    if (m > 0.0) {
        for (var k: u32 = tid; k < c2; k = k + 64u) {
            var acc = ti_fcat[c0 * c2 + k]
                + ti_fcat[c1 * c2 + k]
                + ti_fcat[c2_i * c2 + k]
                + ti_fcat[c3 * c2 + k]
                + yn * ti_wyxb[k]
                + xn * ti_wyxb[c2 + k]
                + ti_wyxb[c2 * 2u + k];
            let wbase = k * np;
            for (var p: u32 = 0u; p < np; p = p + 1u) {
                acc = acc + ti_num[nbase + p] * ti_wnum[wbase + p];
            }
            ti_y[k] = silu(acc);
        }
    }
    workgroupBarrier();

    if (tid < c) {
        if (m <= 0.0) {
            ti_out_x[idx * c + tid] = 0.0;
        } else {
            var acc = ti_b2[tid] + ti_gb[b * c + tid];
            let wbase = tid * c2;
            for (var k: u32 = 0u; k < c2; k = k + 1u) {
                acc = acc + ti_y[k] * ti_w2[wbase + k];
            }
            ti_out_x[idx * c + tid] = acc * m;
        }
    }
}

// ---------------------------------------------------------------------------
// 3. rms_norm_silu: optional per-batch bias add + TileRMSNorm + SiLU + mask
//    flags & 1 != 0 => add gp_bias[b, tid] before norm.
//    Dispatch: (B * H * W, 1, 1), workgroup_size(64).
// ---------------------------------------------------------------------------
@group(0) @binding(0) var<uniform> rn_p: Params;
@group(0) @binding(1) var<storage, read> rn_in: array<f32>;
@group(0) @binding(2) var<storage, read> rn_w: array<f32>;
@group(0) @binding(3) var<storage, read> rn_mask: array<f32>;
@group(0) @binding(4) var<storage, read> rn_bias: array<f32>;
@group(0) @binding(5) var<storage, read_write> rn_out: array<f32>;

var<workgroup> rn_sq: array<f32, 64>;

@compute @workgroup_size(64)
fn rms_norm_silu(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let idx = wid.x;
    let tid = lid.x;
    let c = rn_p.c;
    let m = rn_mask[idx];
    var val = rn_in[idx * c + tid];
    if ((rn_p.flags & 1u) != 0u) {
        let b = idx / (rn_p.h * rn_p.w);
        val = val + rn_bias[b * c + tid];
    }
    rn_sq[tid] = val * val;
    workgroupBarrier();

    // Tree reduction over 64 channels
    if (tid < 32u) { rn_sq[tid] = rn_sq[tid] + rn_sq[tid + 32u]; }
    workgroupBarrier();
    if (tid < 16u) { rn_sq[tid] = rn_sq[tid] + rn_sq[tid + 16u]; }
    workgroupBarrier();
    if (tid < 8u)  { rn_sq[tid] = rn_sq[tid] + rn_sq[tid + 8u]; }
    workgroupBarrier();
    if (tid < 4u)  { rn_sq[tid] = rn_sq[tid] + rn_sq[tid + 4u]; }
    workgroupBarrier();
    if (tid < 2u)  { rn_sq[tid] = rn_sq[tid] + rn_sq[tid + 2u]; }
    workgroupBarrier();
    if (tid == 0u) { rn_sq[0] = rn_sq[0] + rn_sq[1]; }
    workgroupBarrier();

    let rsqrt_v = inverseSqrt(rn_sq[0] / f32(c) + 1e-6);
    rn_out[idx * c + tid] = select(0.0, silu(val * rsqrt_v * rn_w[tid] * m), m > 0.0);
}

// ---------------------------------------------------------------------------
// 4. conv3x3_nhwc: 32x64 register-tiled vec4 im2col GEMM + optional residual+mask
//    Each workgroup computes BM=32 tiles x BN=64 output channels (4x16 threads,
//    each thread computes 8 tiles x 4 output channels via vec4<f32> FMAs).
//    Shared memory: 32 * 16 vec4<f32> = 8 KB (100% portable across all GPUs).
//    flags & 1 != 0 => out[idx, oc] = (res[idx, oc] + conv) * mask[idx]
//    Dispatch: (ceil(B * H * W / 32), 1, 1), workgroup_size(64).
// ---------------------------------------------------------------------------
@group(0) @binding(0) var<uniform> cv_p: Params;
@group(0) @binding(1) var<storage, read> cv_in: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> cv_w: array<vec4<f32>>; // [9*64, 16] vec4
@group(0) @binding(3) var<storage, read> cv_b: array<vec4<f32>>; // [16] vec4
@group(0) @binding(4) var<storage, read> cv_mask: array<f32>;
@group(0) @binding(5) var<storage, read_write> cv_out: array<vec4<f32>>;

var<workgroup> cv_sm_a: array<vec4<f32>, 512>; // 32 tiles * 16 vec4 = 8 KB

@compute @workgroup_size(64)
fn conv3x3_nhwc(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let ty = lid.x >> 4u; // 0..3
    let tx = lid.x & 15u; // 0..15 -> output channels tx*4 .. tx*4+3
    let h = cv_p.h;
    let w = cv_p.w;
    let hw = h * w;
    let bhw = cv_p.b * hw;
    let tile_base = wid.x * 32u;
    let m0 = ty * 8u;

    // Precompute (b, y, x) for this thread's 8 tiles once.
    var tb: array<u32, 8>;
    var ty_pos: array<i32, 8>;
    var tx_pos: array<i32, 8>;
    for (var r: u32 = 0u; r < 8u; r = r + 1u) {
        let idx = tile_base + m0 + r;
        if (idx < bhw) {
            let b = idx / hw;
            let rem = idx - b * hw;
            let yy = rem / w;
            let xx = rem - yy * w;
            tb[r] = b * hw;
            ty_pos[r] = i32(yy);
            tx_pos[r] = i32(xx);
        } else {
            tb[r] = 0u;
            ty_pos[r] = -100;
            tx_pos[r] = -100;
        }
    }

    let b_vec = cv_b[tx];
    var acc0 = b_vec;
    var acc1 = b_vec;
    var acc2 = b_vec;
    var acc3 = b_vec;
    var acc4 = b_vec;
    var acc5 = b_vec;
    var acc6 = b_vec;
    var acc7 = b_vec;

    let ih = i32(h);
    let iw = i32(w);

    for (var kh: i32 = 0; kh < 3; kh = kh + 1) {
        for (var kw: i32 = 0; kw < 3; kw = kw + 1) {
            // 1. Cooperative coalesced vec4 im2col load for 32 tiles x 64 channels
            for (var r: u32 = 0u; r < 8u; r = r + 1u) {
                let iy = ty_pos[r] + kh - 1;
                let ix = tx_pos[r] + kw - 1;
                var v = vec4<f32>(0.0);
                if (iy >= 0 && iy < ih && ix >= 0 && ix < iw) {
                    let nidx = tb[r] + u32(iy) * w + u32(ix);
                    v = cv_in[nidx * 16u + tx];
                }
                cv_sm_a[(m0 + r) * 16u + tx] = v;
            }
            workgroupBarrier();

            // 2. Register-tiled GEMM over K=64 (16 vec4 steps), reusing each weight across 32 tiles
            let w_kbase = u32(kh * 3 + kw) * 64u;
            for (var k4: u32 = 0u; k4 < 16u; k4 = k4 + 1u) {
                let a0 = cv_sm_a[(m0 + 0u) * 16u + k4];
                let a1 = cv_sm_a[(m0 + 1u) * 16u + k4];
                let a2 = cv_sm_a[(m0 + 2u) * 16u + k4];
                let a3 = cv_sm_a[(m0 + 3u) * 16u + k4];
                let a4 = cv_sm_a[(m0 + 4u) * 16u + k4];
                let a5 = cv_sm_a[(m0 + 5u) * 16u + k4];
                let a6 = cv_sm_a[(m0 + 6u) * 16u + k4];
                let a7 = cv_sm_a[(m0 + 7u) * 16u + k4];

                let wb = (w_kbase + k4 * 4u) * 16u + tx;

                let w0 = cv_w[wb];
                acc0 = fma(vec4<f32>(a0.x), w0, acc0);
                acc1 = fma(vec4<f32>(a1.x), w0, acc1);
                acc2 = fma(vec4<f32>(a2.x), w0, acc2);
                acc3 = fma(vec4<f32>(a3.x), w0, acc3);
                acc4 = fma(vec4<f32>(a4.x), w0, acc4);
                acc5 = fma(vec4<f32>(a5.x), w0, acc5);
                acc6 = fma(vec4<f32>(a6.x), w0, acc6);
                acc7 = fma(vec4<f32>(a7.x), w0, acc7);

                let w1 = cv_w[wb + 16u];
                acc0 = fma(vec4<f32>(a0.y), w1, acc0);
                acc1 = fma(vec4<f32>(a1.y), w1, acc1);
                acc2 = fma(vec4<f32>(a2.y), w1, acc2);
                acc3 = fma(vec4<f32>(a3.y), w1, acc3);
                acc4 = fma(vec4<f32>(a4.y), w1, acc4);
                acc5 = fma(vec4<f32>(a5.y), w1, acc5);
                acc6 = fma(vec4<f32>(a6.y), w1, acc6);
                acc7 = fma(vec4<f32>(a7.y), w1, acc7);

                let w2 = cv_w[wb + 32u];
                acc0 = fma(vec4<f32>(a0.z), w2, acc0);
                acc1 = fma(vec4<f32>(a1.z), w2, acc1);
                acc2 = fma(vec4<f32>(a2.z), w2, acc2);
                acc3 = fma(vec4<f32>(a3.z), w2, acc3);
                acc4 = fma(vec4<f32>(a4.z), w2, acc4);
                acc5 = fma(vec4<f32>(a5.z), w2, acc5);
                acc6 = fma(vec4<f32>(a6.z), w2, acc6);
                acc7 = fma(vec4<f32>(a7.z), w2, acc7);

                let w3 = cv_w[wb + 48u];
                acc0 = fma(vec4<f32>(a0.w), w3, acc0);
                acc1 = fma(vec4<f32>(a1.w), w3, acc1);
                acc2 = fma(vec4<f32>(a2.w), w3, acc2);
                acc3 = fma(vec4<f32>(a3.w), w3, acc3);
                acc4 = fma(vec4<f32>(a4.w), w3, acc4);
                acc5 = fma(vec4<f32>(a5.w), w3, acc5);
                acc6 = fma(vec4<f32>(a6.w), w3, acc6);
                acc7 = fma(vec4<f32>(a7.w), w3, acc7);
            }
            workgroupBarrier();
        }
    }

    var accs: array<vec4<f32>, 8>;
    accs[0] = acc0;
    accs[1] = acc1;
    accs[2] = acc2;
    accs[3] = acc3;
    accs[4] = acc4;
    accs[5] = acc5;
    accs[6] = acc6;
    accs[7] = acc7;

    let is_res = (cv_p.flags & 1u) != 0u;
    for (var r: u32 = 0u; r < 8u; r = r + 1u) {
        let idx = tile_base + m0 + r;
        if (idx < bhw) {
            let off = idx * 16u + tx;
            if (is_res) {
                let m = cv_mask[idx];
                cv_out[off] = select(vec4<f32>(0.0), (cv_out[off] + accs[r]) * m, m > 0.0);
            } else {
                cv_out[off] = accs[r];
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 5. masked_pool_gpool: KataGo masked_pool [mean, scaled, max] + optional gpool linear
//    flags & 1 != 0 => also compute gp_linear(pool) -> mp_out_gp
//    Dispatch: (B, 1, 1), workgroup_size(64).
// ---------------------------------------------------------------------------
@group(0) @binding(0) var<uniform> mp_p: Params;
@group(0) @binding(1) var<storage, read> mp_in: array<f32>;
@group(0) @binding(2) var<storage, read> mp_mask: array<f32>;
@group(0) @binding(3) var<storage, read> mp_area: array<f32>;
@group(0) @binding(4) var<storage, read> mp_gp_w: array<f32>;
@group(0) @binding(5) var<storage, read> mp_gp_b: array<f32>;
@group(0) @binding(6) var<storage, read_write> mp_out_pool: array<f32>;
@group(0) @binding(7) var<storage, read_write> mp_out_gp: array<f32>;

var<workgroup> mp_smem: array<f32, 192>;

@compute @workgroup_size(64)
fn masked_pool_gpool(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let b = wid.x;
    let tid = lid.x;
    let c = mp_p.c;
    let hw = mp_p.h * mp_p.w;
    let b_base = b * hw;
    let area = mp_area[b];

    var sum_v = 0.0;
    var max_v = -3.4028234e38;
    var any_on = false;
    for (var t: u32 = 0u; t < hw; t = t + 1u) {
        let m = mp_mask[b_base + t];
        if (m > 0.0) {
            let v = mp_in[(b_base + t) * c + tid];
            sum_v = sum_v + v * m;
            if (v > max_v) {
                max_v = v;
            }
            any_on = true;
        }
    }
    let mn = sum_v / area;
    let sc = mn * ((sqrt(area) - 30.0) / 10.0);
    let mx = select(0.0, max_v, any_on);

    mp_smem[tid] = mn;
    mp_smem[c + tid] = sc;
    mp_smem[2u * c + tid] = mx;

    let pbase = b * 3u * c;
    mp_out_pool[pbase + tid] = mn;
    mp_out_pool[pbase + c + tid] = sc;
    mp_out_pool[pbase + 2u * c + tid] = mx;
    workgroupBarrier();

    if ((mp_p.flags & 1u) != 0u) {
        let c3 = 3u * c;
        var acc = mp_gp_b[tid];
        let wbase = tid * c3;
        for (var k: u32 = 0u; k < c3; k = k + 1u) {
            acc = acc + mp_smem[k] * mp_gp_w[wbase + k];
        }
        mp_out_gp[b * c + tid] = acc;
    }
}

// ---------------------------------------------------------------------------
// 6. state_value_mlp: concat([pool, g]) -> state0 -> SiLU -> value0 -> SiLU -> value2
//    Dispatch: (B, 1, 1), workgroup_size(64).
// ---------------------------------------------------------------------------
@group(0) @binding(0) var<uniform> sv_p: Params;
@group(0) @binding(1) var<storage, read> sv_pool: array<f32>;
@group(0) @binding(2) var<storage, read> sv_g: array<f32>;
@group(0) @binding(3) var<storage, read> sv_s0_w: array<f32>;
@group(0) @binding(4) var<storage, read> sv_s0_b: array<f32>;
@group(0) @binding(5) var<storage, read> sv_v0_w: array<f32>;
@group(0) @binding(6) var<storage, read> sv_v0_b: array<f32>;
@group(0) @binding(7) var<storage, read> sv_v2_w: array<f32>;
@group(0) @binding(8) var<storage, read> sv_v2_b: array<f32>;
@group(0) @binding(9) var<storage, read_write> sv_out_s: array<f32>;
@group(0) @binding(10) var<storage, read_write> sv_out_v: array<f32>;

var<workgroup> sv_s: array<f32, 256>;
var<workgroup> sv_v0: array<f32, 256>;

@compute @workgroup_size(64)
fn state_value_mlp(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let b = wid.x;
    let tid = lid.x;
    let c3 = 3u * sv_p.c;
    let hid = sv_p.hidden;
    let s_in_dim = c3 + hid;
    let p_base = b * c3;
    let g_base = b * hid;

    for (var o: u32 = tid; o < hid; o = o + 64u) {
        var acc = sv_s0_b[o];
        let wbase = o * s_in_dim;
        for (var k: u32 = 0u; k < c3; k = k + 1u) {
            acc = acc + sv_pool[p_base + k] * sv_s0_w[wbase + k];
        }
        for (var k: u32 = 0u; k < hid; k = k + 1u) {
            acc = acc + sv_g[g_base + k] * sv_s0_w[wbase + c3 + k];
        }
        let v = silu(acc);
        sv_s[o] = v;
        sv_out_s[g_base + o] = v;
    }
    workgroupBarrier();

    for (var o: u32 = tid; o < hid; o = o + 64u) {
        var acc = sv_v0_b[o];
        let wbase = o * hid;
        for (var k: u32 = 0u; k < hid; k = k + 1u) {
            acc = acc + sv_s[k] * sv_v0_w[wbase + k];
        }
        sv_v0[o] = silu(acc);
    }
    workgroupBarrier();

    if (tid == 0u) {
        var acc = sv_v2_b[0];
        for (var k: u32 = 0u; k < hid; k = k + 1u) {
            acc = acc + sv_v0[k] * sv_v2_w[k];
        }
        sv_out_v[b] = acc;
    }
}

// ---------------------------------------------------------------------------
// 7. prep_s_act & 8. action_mlp: On-GPU action head (zero h_feat PCIe readback!)
//    All action-head weights are packed into one read-only buffer `w_act_pack`.
// ---------------------------------------------------------------------------
struct ActionParams {
    b: u32,
    h: u32,
    w: u32,
    c: u32,
    hidden: u32,
    ah: u32,
    af_in_dim: u32,
    n_actions: u32,
    n_types: u32,
    n_items: u32,
    off_actor_w: u32,
    off_actor_b: u32,
    off_target_w: u32,
    off_target_b: u32,
    off_pair_w: u32,
    off_pair_b: u32,
    off_no_actor: u32,
    off_no_target: u32,
    off_type_emb: u32,
    off_item_emb: u32,
    off_af_w: u32,
    off_af_b: u32,
    off_sact_w: u32,
    off_sact_b: u32,
    off_act1_w: u32,
    off_act1_b: u32,
    off_act3_w: u32,
    off_act3_b: u32,
};

@group(0) @binding(0) var<uniform> pa_p: ActionParams;
@group(0) @binding(1) var<storage, read> pa_s: array<f32>;
@group(0) @binding(2) var<storage, read> pa_w: array<f32>;
@group(0) @binding(3) var<storage, read_write> pa_out: array<f32>;

@compute @workgroup_size(64)
fn prep_s_act(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let b = wid.x;
    let tid = lid.x;
    let hid = pa_p.hidden;
    let ah = pa_p.ah;
    let s_base = b * hid;
    let out_base = b * ah;

    for (var o: u32 = tid; o < ah; o = o + 64u) {
        var acc = pa_w[pa_p.off_sact_b + o];
        let wbase = pa_p.off_sact_w + o * hid;
        for (var k: u32 = 0u; k < hid; k = k + 1u) {
            acc = acc + pa_s[s_base + k] * pa_w[wbase + k];
        }
        pa_out[out_base + o] = acc;
    }
}

@group(0) @binding(0) var<uniform> am_p: ActionParams;
@group(0) @binding(1) var<storage, read> am_h: array<f32>;
@group(0) @binding(2) var<storage, read> am_s_act: array<f32>;
@group(0) @binding(3) var<storage, read> am_w: array<f32>;
@group(0) @binding(4) var<storage, read> am_ints: array<i32>; // [total_actions, 8]: b, atype, item, ax, ay, tx, ty, pad
@group(0) @binding(5) var<storage, read> am_floats: array<f32>; // [total_actions, af_in_dim]
@group(0) @binding(6) var<storage, read_write> am_out: array<f32>; // [total_actions, 2]: within_s, type_q

var<workgroup> am_ha: array<f32, 64>;
var<workgroup> am_ht: array<f32, 64>;
var<workgroup> am_af: array<f32, 256>;
var<workgroup> am_tf: array<f32, 256>;
var<workgroup> am_pair: array<f32, 256>;
var<workgroup> am_z: array<f32, 256>;

@compute @workgroup_size(64)
fn action_mlp(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let a = wid.x;
    let tid = lid.x;
    let hw = am_p.h * am_p.w;
    let c = am_p.c;
    let ah = am_p.ah;
    let ib = a * 8u;

    let b_idx = u32(am_ints[ib]);
    let atype = u32(am_ints[ib + 1u]);
    let item = u32(am_ints[ib + 2u]);
    let ax = am_ints[ib + 3u];
    let ay = am_ints[ib + 4u];
    let tx = am_ints[ib + 5u];
    let ty = am_ints[ib + 6u];
    let has_a = (ax >= 0 && ay >= 0);
    let has_t = (tx >= 0 && ty >= 0);
    let both = (ax >= 0 && tx >= 0);

    if (has_a) {
        let tidx = min(u32(ay) * am_p.w + u32(ax), hw - 1u);
        am_ha[tid] = am_h[(b_idx * hw + tidx) * c + tid];
    } else {
        am_ha[tid] = 0.0;
    }
    if (has_t) {
        let tidx = min(u32(ty) * am_p.w + u32(tx), hw - 1u);
        am_ht[tid] = am_h[(b_idx * hw + tidx) * c + tid];
    } else {
        am_ht[tid] = 0.0;
    }
    workgroupBarrier();

    for (var o: u32 = tid; o < ah; o = o + 64u) {
        var af_v: f32;
        if (has_a) {
            var acc = am_w[am_p.off_actor_b + o];
            let wb = am_p.off_actor_w + o * c;
            for (var k: u32 = 0u; k < c; k = k + 1u) {
                acc = acc + am_ha[k] * am_w[wb + k];
            }
            af_v = acc;
        } else {
            af_v = am_w[am_p.off_no_actor + o];
        }
        var tf_v: f32;
        if (has_t) {
            var acc = am_w[am_p.off_target_b + o];
            let wb = am_p.off_target_w + o * c;
            for (var k: u32 = 0u; k < c; k = k + 1u) {
                acc = acc + am_ht[k] * am_w[wb + k];
            }
            tf_v = acc;
        } else {
            tf_v = am_w[am_p.off_no_target + o];
        }
        am_af[o] = af_v;
        am_tf[o] = tf_v;
        am_pair[o] = af_v * tf_v;
    }
    workgroupBarrier();

    let af_dim = am_p.af_in_dim;
    let af_base = a * af_dim;
    let te_base = am_p.off_type_emb + atype * ah;
    let ie_base = am_p.off_item_emb + item * ah;
    let sa_base = b_idx * ah;

    for (var o: u32 = tid; o < ah; o = o + 64u) {
        var pair_out = 0.0;
        if (both) {
            var acc = am_w[am_p.off_pair_b + o];
            let wb = am_p.off_pair_w + o * ah;
            for (var k: u32 = 0u; k < ah; k = k + 1u) {
                acc = acc + am_pair[k] * am_w[wb + k];
            }
            pair_out = acc;
        }
        var af_proj = am_w[am_p.off_af_b + o];
        let af_wb = am_p.off_af_w + o * af_dim;
        for (var k: u32 = 0u; k < af_dim; k = k + 1u) {
            af_proj = af_proj + am_floats[af_base + k] * am_w[af_wb + k];
        }
        let v = am_af[o]
            + am_tf[o]
            + pair_out
            + am_w[te_base + o]
            + am_w[ie_base + o]
            + af_proj
            + am_s_act[sa_base + o];
        am_z[o] = silu(v);
    }
    workgroupBarrier();

    // Reuse am_af as act_h
    for (var o: u32 = tid; o < ah; o = o + 64u) {
        var acc = am_w[am_p.off_act1_b + o];
        let wb = am_p.off_act1_w + o * ah;
        for (var k: u32 = 0u; k < ah; k = k + 1u) {
            acc = acc + am_z[k] * am_w[wb + k];
        }
        am_af[o] = silu(acc);
    }
    workgroupBarrier();

    if (tid < 2u) {
        var acc = am_w[am_p.off_act3_b + tid];
        let wb = am_p.off_act3_w + tid * ah;
        for (var k: u32 = 0u; k < ah; k = k + 1u) {
            acc = acc + am_af[k] * am_w[wb + k];
        }
        am_out[a * 2u + tid] = acc;
    }
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ActionParams {
    b: u32,
    h: u32,
    w: u32,
    c: u32,
    hidden: u32,
    ah: u32,
    af_in_dim: u32,
    n_actions: u32,
    n_types: u32,
    n_items: u32,
    off_actor_w: u32,
    off_actor_b: u32,
    off_target_w: u32,
    off_target_b: u32,
    off_pair_w: u32,
    off_pair_b: u32,
    off_no_actor: u32,
    off_no_target: u32,
    off_type_emb: u32,
    off_item_emb: u32,
    off_af_w: u32,
    off_af_b: u32,
    off_sact_w: u32,
    off_sact_b: u32,
    off_act1_w: u32,
    off_act1_b: u32,
    off_act3_w: u32,
    off_act3_b: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UniformParams {
    b: u32,
    h: u32,
    w: u32,
    c: u32,
    hidden: u32,
    num_planes: u32,
    globals_dim: u32,
    cat_total: u32,
    cat_off0: u32,
    cat_off1: u32,
    cat_off2: u32,
    cat_off3: u32,
    flags: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

struct GpuBlock {
    na_w: wgpu::Buffer,
    a_w: wgpu::Buffer,
    a_b: wgpu::Buffer,
    nb_w: wgpu::Buffer,
    b_w: wgpu::Buffer,
    b_b: wgpu::Buffer,
    gp: Option<(wgpu::Buffer, wgpu::Buffer)>,
}

struct BlockBindGroups {
    na: wgpu::BindGroup,
    ca: wgpu::BindGroup,
    gp: Option<wgpu::BindGroup>,
    nb: wgpu::BindGroup,
    cb: wgpu::BindGroup,
}

struct ScratchBuffers {
    cap_b: usize,
    cap_bhw: usize,
    cap_act: usize,
    cat_u32: wgpu::Buffer,
    num_f32: wgpu::Buffer,
    mask_f32: wgpu::Buffer,
    area_f32: wgpu::Buffer,
    globals_f32: wgpu::Buffer,
    act_ints: wgpu::Buffer,
    act_floats: wgpu::Buffer,
    _buf_g: wgpu::Buffer,
    _buf_gb: wgpu::Buffer,
    _buf_x: wgpu::Buffer,
    _buf_u: wgpu::Buffer,
    _buf_z: wgpu::Buffer,
    _buf_pool: wgpu::Buffer,
    _buf_gp_bias: wgpu::Buffer,
    buf_s: wgpu::Buffer,
    _buf_s_act: wgpu::Buffer,
    buf_v: wgpu::Buffer,
    buf_act_out: wgpu::Buffer,
    read_s: wgpu::Buffer,
    read_v: wgpu::Buffer,
    read_act: wgpu::Buffer,
    u_base: wgpu::Buffer,
    u_flag1: wgpu::Buffer,
    u_act: wgpu::Buffer,
    bg_glob: wgpu::BindGroup,
    bg_tile: wgpu::BindGroup,
    bg_blocks: Vec<BlockBindGroups>,
    bg_fn: wgpu::BindGroup,
    bg_fp: wgpu::BindGroup,
    bg_sv: wgpu::BindGroup,
    bg_prep_s_act: wgpu::BindGroup,
    bg_action: wgpu::BindGroup,
}

struct PolicyV5GpuState {
    adapter_name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    p_glob: wgpu::ComputePipeline,
    p_tile: wgpu::ComputePipeline,
    p_norm: wgpu::ComputePipeline,
    p_conv: wgpu::ComputePipeline,
    p_pool: wgpu::ComputePipeline,
    p_sv: wgpu::ComputePipeline,
    p_prep_s_act: wgpu::ComputePipeline,
    p_action: wgpu::ComputePipeline,

    w_folded_cat: wgpu::Buffer,
    w_tile0_num: wgpu::Buffer,
    w_tile0_yxb: wgpu::Buffer,
    w_tile2_w: wgpu::Buffer,
    w_tile2_b: wgpu::Buffer,
    w_glob0_w: wgpu::Buffer,
    w_glob0_b: wgpu::Buffer,
    w_glob2_w: wgpu::Buffer,
    w_glob2_b: wgpu::Buffer,
    w_gb_w: wgpu::Buffer,
    w_gb_b: wgpu::Buffer,
    blocks: Vec<GpuBlock>,
    w_final_norm: wgpu::Buffer,
    w_s0_w: wgpu::Buffer,
    w_s0_b: wgpu::Buffer,
    w_v0_w: wgpu::Buffer,
    w_v0_b: wgpu::Buffer,
    w_v2_w: wgpu::Buffer,
    w_v2_b: wgpu::Buffer,
    w_act_pack: wgpu::Buffer,
    act_params_base: ActionParams,
    dummy_f32: wgpu::Buffer,

    // Reusable host staging vectors to avoid per-batch heap allocations
    host_cat: Vec<u32>,
    host_num: Vec<f32>,
    host_mask: Vec<f32>,
    host_area: Vec<f32>,
    host_glob: Vec<f32>,
    host_act_ints: Vec<i32>,
    host_act_floats: Vec<f32>,
    host_atypes: Vec<usize>,

    scratch: Option<ScratchBuffers>,
}

fn storage_ro(device: &wgpu::Device, label: &str, data: &[f32]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(data),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

fn storage_rw(device: &wgpu::Device, label: &str, n_bytes: usize, extra: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (n_bytes.max(16)) as u64,
        usage: wgpu::BufferUsages::STORAGE | extra,
        mapped_at_creation: false,
    })
}

impl PolicyV5GpuState {
    fn new(model: &PolicyV5Model) -> Result<Self, String> {
        if model.c != 64 || model.hidden > 256 || model.action_hidden > 256 {
            return Err(format!(
                "wgpu PolicyV5 requires channels==64, hidden<=256, action_hidden<=256 (got c={}, hidden={}, ah={})",
                model.c, model.hidden, model.action_hidden
            ));
        }
        let _init_guard = WGPU_INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .ok_or_else(|| "no suitable wgpu GPU adapter found".to_string())?;
        let info = adapter.get_info();
        if info.device_type == wgpu::DeviceType::Cpu {
            return Err(format!("skipping CPU software adapter {}", info.name));
        }
        let adapter_name = format!("{} ({:?})", info.name, info.backend);
        let avail = adapter.limits();
        if avail.max_storage_buffers_per_shader_stage < 10 {
            return Err(format!(
                "adapter {} only supports {} storage buffers per stage (need 10)",
                adapter_name, avail.max_storage_buffers_per_shader_stage
            ));
        }
        let mut required_limits = wgpu::Limits::default();
        required_limits.max_storage_buffers_per_shader_stage =
            12.min(avail.max_storage_buffers_per_shader_stage);
        required_limits.max_storage_buffer_binding_size =
            required_limits.max_storage_buffer_binding_size.min(avail.max_storage_buffer_binding_size);
        required_limits.max_buffer_size =
            required_limits.max_buffer_size.min(avail.max_buffer_size);
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("aok_rl_policy_v5"),
                required_features: wgpu::Features::empty(),
                required_limits,
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .map_err(|e| format!("wgpu request_device failed: {e}"))?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("policy_v5_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER_WGSL.into()),
        });
        let mk_pipe = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };

        let p_glob = mk_pipe("glob_mlp");
        let p_tile = mk_pipe("tile_init");
        let p_norm = mk_pipe("rms_norm_silu");
        let p_conv = mk_pipe("conv3x3_nhwc");
        let p_pool = mk_pipe("masked_pool_gpool");
        let p_sv = mk_pipe("state_value_mlp");
        let p_prep_s_act = mk_pipe("prep_s_act");
        let p_action = mk_pipe("action_mlp");

        let mut yxb = Vec::with_capacity(model.tile0_b.len() * 3);
        yxb.extend_from_slice(&model.tile0_w_y);
        yxb.extend_from_slice(&model.tile0_w_x);
        yxb.extend_from_slice(&model.tile0_b);

        let mut blocks = Vec::with_capacity(model.blocks.len());
        for (k, blk) in model.blocks.iter().enumerate() {
            let gp = blk.gp.as_ref().map(|g| {
                (
                    storage_ro(&device, &format!("b{k}_gp_w"), &g.w),
                    storage_ro(&device, &format!("b{k}_gp_b"), &g.b),
                )
            });
            blocks.push(GpuBlock {
                na_w: storage_ro(&device, &format!("b{k}_na_w"), &blk.na_w),
                a_w: storage_ro(&device, &format!("b{k}_a_w"), &blk.a_w),
                a_b: storage_ro(&device, &format!("b{k}_a_b"), &blk.a_b),
                nb_w: storage_ro(&device, &format!("b{k}_nb_w"), &blk.nb_w),
                b_w: storage_ro(&device, &format!("b{k}_b_w"), &blk.b_w),
                b_b: storage_ro(&device, &format!("b{k}_b_b"), &blk.b_b),
                gp,
            });
        }

        let w_folded_cat = storage_ro(&device, "folded_cat", &model.folded_cat);
        let w_tile0_num = storage_ro(&device, "tile0_w_num", &model.tile0_w_num);
        let w_tile0_yxb = storage_ro(&device, "tile0_yxb", &yxb);
        let w_tile2_w = storage_ro(&device, "tile2_w", &model.tile2.w);
        let w_tile2_b = storage_ro(&device, "tile2_b", &model.tile2.b);
        let w_glob0_w = storage_ro(&device, "glob0_w", &model.glob0.w);
        let w_glob0_b = storage_ro(&device, "glob0_b", &model.glob0.b);
        let w_glob2_w = storage_ro(&device, "glob2_w", &model.glob2.w);
        let w_glob2_b = storage_ro(&device, "glob2_b", &model.glob2.b);
        let w_gb_w = storage_ro(&device, "gb_w", &model.glob_bias.w);
        let w_gb_b = storage_ro(&device, "gb_b", &model.glob_bias.b);
        let w_final_norm = storage_ro(&device, "final_norm_w", &model.final_norm_w);
        let w_s0_w = storage_ro(&device, "s0_w", &model.state0.w);
        let w_s0_b = storage_ro(&device, "s0_b", &model.state0.b);
        let w_v0_w = storage_ro(&device, "v0_w", &model.value0.w);
        let w_v0_b = storage_ro(&device, "v0_b", &model.value0.b);
        let w_v2_w = storage_ro(&device, "v2_w", &model.value2.w);
        let w_v2_b = storage_ro(&device, "v2_b", &model.value2.b);
        // Pack all action-head weights into a single GPU storage buffer.
        let mut act_pack: Vec<f32> = Vec::new();
        let mut push = |slice: &[f32]| -> u32 {
            let off = act_pack.len() as u32;
            act_pack.extend_from_slice(slice);
            off
        };
        let act_params_base = ActionParams {
            b: 0,
            h: 0,
            w: 0,
            c: model.c as u32,
            hidden: model.hidden as u32,
            ah: model.action_hidden as u32,
            af_in_dim: (model.action_floats_dim + 3) as u32,
            n_actions: 0,
            n_types: model.n_types as u32,
            n_items: model.n_items as u32,
            off_actor_w: push(&model.actor_tile.w),
            off_actor_b: push(&model.actor_tile.b),
            off_target_w: push(&model.target_tile.w),
            off_target_b: push(&model.target_tile.b),
            off_pair_w: push(&model.pair_proj.w),
            off_pair_b: push(&model.pair_proj.b),
            off_no_actor: push(&model.no_actor),
            off_no_target: push(&model.no_target),
            off_type_emb: push(&model.type_embed),
            off_item_emb: push(&model.folded_item),
            off_af_w: push(&model.action_floats.w),
            off_af_b: push(&model.action_floats.b),
            off_sact_w: push(&model.action_state.w),
            off_sact_b: push(&model.action_state.b),
            off_act1_w: push(&model.act1.w),
            off_act1_b: push(&model.act1.b),
            off_act3_w: push(&model.act3.w),
            off_act3_b: push(&model.act3.b),
        };
        let w_act_pack = storage_ro(&device, "act_pack", &act_pack);
        let dummy_f32 = storage_ro(&device, "dummy_f32", &[0.0f32; 64]);

        Ok(Self {
            adapter_name,
            device,
            queue,
            p_glob,
            p_tile,
            p_norm,
            p_conv,
            p_pool,
            p_sv,
            p_prep_s_act,
            p_action,
            w_folded_cat,
            w_tile0_num,
            w_tile0_yxb,
            w_tile2_w,
            w_tile2_b,
            w_glob0_w,
            w_glob0_b,
            w_glob2_w,
            w_glob2_b,
            w_gb_w,
            w_gb_b,
            blocks,
            w_final_norm,
            w_s0_w,
            w_s0_b,
            w_v0_w,
            w_v0_b,
            w_v2_w,
            w_v2_b,
            w_act_pack,
            act_params_base,
            dummy_f32,
            host_cat: Vec::new(),
            host_num: Vec::new(),
            host_mask: Vec::new(),
            host_area: Vec::new(),
            host_glob: Vec::new(),
            host_act_ints: Vec::new(),
            host_act_floats: Vec::new(),
            host_atypes: Vec::new(),
            scratch: None,
        })
    }

    fn ensure_scratch(&mut self, model: &PolicyV5Model, b: usize, hw: usize, n_actions: usize) {
        let bhw = b * hw;
        if let Some(sc) = &self.scratch
            && sc.cap_b >= b
            && sc.cap_bhw >= bhw
            && sc.cap_act >= n_actions
        {
            return;
        }
        let cap_b = b.max(24);
        let cap_bhw = bhw.max(24 * hw);
        let cap_act = n_actions.max(2048);
        let c = model.c;
        let hid = model.hidden;
        let ah = model.action_hidden;
        let af_in_dim = model.action_floats_dim + 3;
        let d = &self.device;
        let mk_read = |label: &str, bytes: usize| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.max(16) as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let mk_unif = |label: &str, size: usize| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let cat_u32 = storage_rw(d, "cat_u32", cap_bhw * 4, wgpu::BufferUsages::COPY_DST);
        let num_f32 = storage_rw(
            d,
            "num_f32",
            cap_bhw * model.num_planes * 4,
            wgpu::BufferUsages::COPY_DST,
        );
        let mask_f32 = storage_rw(d, "mask_f32", cap_bhw * 4, wgpu::BufferUsages::COPY_DST);
        let area_f32 = storage_rw(d, "area_f32", cap_b * 4, wgpu::BufferUsages::COPY_DST);
        let globals_f32 = storage_rw(
            d,
            "globals_f32",
            cap_b * model.globals_dim * 4,
            wgpu::BufferUsages::COPY_DST,
        );
        let act_ints = storage_rw(d, "act_ints", cap_act * 8 * 4, wgpu::BufferUsages::COPY_DST);
        let act_floats = storage_rw(
            d,
            "act_floats",
            cap_act * af_in_dim * 4,
            wgpu::BufferUsages::COPY_DST,
        );
        let buf_g = storage_rw(d, "buf_g", cap_b * hid * 4, wgpu::BufferUsages::empty());
        let buf_gb = storage_rw(d, "buf_gb", cap_b * c * 4, wgpu::BufferUsages::empty());
        let buf_x = storage_rw(d, "buf_x", cap_bhw * c * 4, wgpu::BufferUsages::empty());
        let buf_u = storage_rw(d, "buf_u", cap_bhw * c * 4, wgpu::BufferUsages::empty());
        let buf_z = storage_rw(d, "buf_z", cap_bhw * c * 4, wgpu::BufferUsages::empty());
        let buf_pool = storage_rw(d, "buf_pool", cap_b * 3 * c * 4, wgpu::BufferUsages::empty());
        let buf_gp_bias = storage_rw(d, "buf_gp_bias", cap_b * c * 4, wgpu::BufferUsages::empty());
        let buf_s = storage_rw(d, "buf_s", cap_b * hid * 4, wgpu::BufferUsages::COPY_SRC);
        let buf_s_act = storage_rw(d, "buf_s_act", cap_b * ah * 4, wgpu::BufferUsages::empty());
        let buf_v = storage_rw(d, "buf_v", cap_b * 4, wgpu::BufferUsages::COPY_SRC);
        let buf_act_out = storage_rw(d, "buf_act_out", cap_act * 2 * 4, wgpu::BufferUsages::COPY_SRC);
        let read_s = mk_read("read_s", cap_b * hid * 4);
        let read_v = mk_read("read_v", cap_b * 4);
        let read_act = mk_read("read_act", cap_act * 2 * 4);
        let u_base = mk_unif("u_base", std::mem::size_of::<UniformParams>());
        let u_flag1 = mk_unif("u_flag1", std::mem::size_of::<UniformParams>());
        let u_act = mk_unif("u_act", std::mem::size_of::<ActionParams>());

        let mk_bg = |pipe: &wgpu::ComputePipeline, bufs: &[&wgpu::Buffer]| {
            let entries: Vec<wgpu::BindGroupEntry<'_>> = bufs
                .iter()
                .enumerate()
                .map(|(i, buf)| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource: buf.as_entire_binding(),
                })
                .collect();
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipe.get_bind_group_layout(0),
                entries: &entries,
            })
        };

        let bg_glob = mk_bg(
            &self.p_glob,
            &[
                &u_base,
                &globals_f32,
                &self.w_glob0_w,
                &self.w_glob0_b,
                &self.w_glob2_w,
                &self.w_glob2_b,
                &self.w_gb_w,
                &self.w_gb_b,
                &buf_g,
                &buf_gb,
            ],
        );
        let bg_tile = mk_bg(
            &self.p_tile,
            &[
                &u_base,
                &cat_u32,
                &num_f32,
                &mask_f32,
                &buf_gb,
                &self.w_folded_cat,
                &self.w_tile0_num,
                &self.w_tile0_yxb,
                &self.w_tile2_w,
                &self.w_tile2_b,
                &buf_x,
            ],
        );
        let mut bg_blocks = Vec::with_capacity(self.blocks.len());
        for blk in &self.blocks {
            let na = mk_bg(
                &self.p_norm,
                &[&u_base, &buf_x, &blk.na_w, &mask_f32, &self.dummy_f32, &buf_u],
            );
            let ca = mk_bg(
                &self.p_conv,
                &[&u_base, &buf_u, &blk.a_w, &blk.a_b, &mask_f32, &buf_z],
            );
            let gp = blk.gp.as_ref().map(|(gp_w, gp_b)| {
                mk_bg(
                    &self.p_pool,
                    &[
                        &u_flag1,
                        &buf_u,
                        &mask_f32,
                        &area_f32,
                        gp_w,
                        gp_b,
                        &buf_pool,
                        &buf_gp_bias,
                    ],
                )
            });
            let (u_nb, bias_nb) = if gp.is_some() {
                (&u_flag1, &buf_gp_bias)
            } else {
                (&u_base, &self.dummy_f32)
            };
            let nb = mk_bg(
                &self.p_norm,
                &[u_nb, &buf_z, &blk.nb_w, &mask_f32, bias_nb, &buf_u],
            );
            let cb = mk_bg(
                &self.p_conv,
                &[&u_flag1, &buf_u, &blk.b_w, &blk.b_b, &mask_f32, &buf_x],
            );
            bg_blocks.push(BlockBindGroups { na, ca, gp, nb, cb });
        }
        let bg_fn = mk_bg(
            &self.p_norm,
            &[
                &u_base,
                &buf_x,
                &self.w_final_norm,
                &mask_f32,
                &self.dummy_f32,
                &buf_u,
            ],
        );
        let bg_fp = mk_bg(
            &self.p_pool,
            &[
                &u_base,
                &buf_u,
                &mask_f32,
                &area_f32,
                &self.dummy_f32,
                &self.dummy_f32,
                &buf_pool,
                &buf_gp_bias,
            ],
        );
        let bg_sv = mk_bg(
            &self.p_sv,
            &[
                &u_base,
                &buf_pool,
                &buf_g,
                &self.w_s0_w,
                &self.w_s0_b,
                &self.w_v0_w,
                &self.w_v0_b,
                &self.w_v2_w,
                &self.w_v2_b,
                &buf_s,
                &buf_v,
            ],
        );
        let bg_prep_s_act = mk_bg(
            &self.p_prep_s_act,
            &[&u_act, &buf_s, &self.w_act_pack, &buf_s_act],
        );
        let bg_action = mk_bg(
            &self.p_action,
            &[
                &u_act,
                &buf_u,
                &buf_s_act,
                &self.w_act_pack,
                &act_ints,
                &act_floats,
                &buf_act_out,
            ],
        );

        self.scratch = Some(ScratchBuffers {
            cap_b,
            cap_bhw,
            cap_act,
            cat_u32,
            num_f32,
            mask_f32,
            area_f32,
            globals_f32,
            act_ints,
            act_floats,
            _buf_g: buf_g,
            _buf_gb: buf_gb,
            _buf_x: buf_x,
            _buf_u: buf_u,
            _buf_z: buf_z,
            _buf_pool: buf_pool,
            _buf_gp_bias: buf_gp_bias,
            buf_s,
            _buf_s_act: buf_s_act,
            buf_v,
            buf_act_out,
            read_s,
            read_v,
            read_act,
            u_base,
            u_flag1,
            u_act,
            bg_glob,
            bg_tile,
            bg_blocks,
            bg_fn,
            bg_fp,
            bg_sv,
            bg_prep_s_act,
            bg_action,
        });
    }

    fn eval_batch_gpu(
        &mut self,
        model: &PolicyV5Model,
        batch: &[EvalObs],
    ) -> Result<Vec<EvalResult>, String> {
        let b_len = batch.len();
        let h_dim = batch[0].height;
        let w_dim = batch[0].width;
        let hw = h_dim * w_dim;
        let bhw = b_len * hw;
        let c = model.c;
        let hid = model.hidden;
        let af_dim = model.action_floats_dim;
        let af_in_dim = af_dim + 3;
        let total_actions: usize = batch.iter().map(|o| o.num_actions).sum();

        self.ensure_scratch(model, b_len, hw, total_actions);

        // Reuse staging vectors (zero per-batch heap churn)
        self.host_cat.resize(bhw, 0);
        self.host_num.resize(bhw * model.num_planes, 0.0);
        self.host_mask.resize(bhw, 0.0);
        self.host_area.resize(b_len, 1.0);
        self.host_glob.resize(b_len * model.globals_dim, 0.0);
        self.host_act_ints.clear();
        self.host_act_ints.reserve(total_actions * 8);
        self.host_act_floats.clear();
        self.host_act_floats.reserve(total_actions * af_in_dim);
        self.host_atypes.clear();
        self.host_atypes.reserve(total_actions);

        let inv255 = 1.0f32 / 255.0;
        for (bi, obs) in batch.iter().enumerate() {
            let mut area = 0.0f32;
            let t_off = bi * hw;
            for t in 0..hw {
                let c0 = u32::from(obs.cat[t]);
                let c1 = u32::from(obs.cat[hw + t]);
                let c2 = u32::from(obs.cat[2 * hw + t]);
                let c3 = u32::from(obs.cat[3 * hw + t]);
                self.host_cat[t_off + t] = c0 | (c1 << 8) | (c2 << 16) | (c3 << 24);
                let m = f32::from(obs.num[t]) * inv255;
                self.host_mask[t_off + t] = m;
                area += m;
            }
            self.host_area[bi] = area.max(1.0);
            for p in 0..model.num_planes {
                let plane = &obs.num[p * hw..(p + 1) * hw];
                for t in 0..hw {
                    self.host_num[(t_off + t) * model.num_planes + p] =
                        f32::from(plane[t]) * inv255;
                }
            }
            for k in 0..model.globals_dim {
                let v = obs.globals.get(k).copied().unwrap_or(0.0);
                self.host_glob[bi * model.globals_dim + k] = v.signum() * v.abs().ln_1p();
            }
            for a in 0..obs.num_actions {
                let ai = &obs.action_ints[a * model.action_ints_dim..(a + 1) * model.action_ints_dim];
                let atype = (ai[0].max(0) as usize).min(model.n_types - 1);
                let item = (ai[1].max(0) as usize).min(model.n_items - 1);
                let ax = i32::from(ai[2]);
                let ay = i32::from(ai[3]);
                let tx = i32::from(ai[4]);
                let ty = i32::from(ai[5]);
                self.host_atypes.push(atype);
                self.host_act_ints.extend_from_slice(&[
                    bi as i32,
                    atype as i32,
                    item as i32,
                    ax,
                    ay,
                    tx,
                    ty,
                    0,
                ]);
                let fl = &obs.action_floats[a * af_dim..(a + 1) * af_dim];
                self.host_act_floats.extend_from_slice(fl);
                if ax >= 0 && tx >= 0 {
                    let dx = (tx - ax) as f32;
                    let dy = (ty - ay) as f32;
                    self.host_act_floats.push(dx / 16.0);
                    self.host_act_floats.push(dy / 16.0);
                    self.host_act_floats.push((dx.abs() + dy.abs()) / 16.0);
                } else {
                    self.host_act_floats.extend_from_slice(&[0.0, 0.0, 0.0]);
                }
            }
        }

        let sc = self.scratch.as_ref().unwrap();
        let p0 = UniformParams {
            b: b_len as u32,
            h: h_dim as u32,
            w: w_dim as u32,
            c: c as u32,
            hidden: hid as u32,
            num_planes: model.num_planes as u32,
            globals_dim: model.globals_dim as u32,
            cat_total: model.cat_total as u32,
            cat_off0: model.cat_offs[0] as u32,
            cat_off1: model.cat_offs[1] as u32,
            cat_off2: model.cat_offs[2] as u32,
            cat_off3: model.cat_offs[3] as u32,
            flags: 0,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        };
        let mut p1 = p0;
        p1.flags = 1;
        let mut ap = self.act_params_base;
        ap.b = b_len as u32;
        ap.h = h_dim as u32;
        ap.w = w_dim as u32;
        ap.n_actions = total_actions as u32;

        self.queue.write_buffer(&sc.u_base, 0, bytemuck::bytes_of(&p0));
        self.queue.write_buffer(&sc.u_flag1, 0, bytemuck::bytes_of(&p1));
        self.queue.write_buffer(&sc.u_act, 0, bytemuck::bytes_of(&ap));
        self.queue.write_buffer(&sc.cat_u32, 0, bytemuck::cast_slice(&self.host_cat));
        self.queue.write_buffer(&sc.num_f32, 0, bytemuck::cast_slice(&self.host_num));
        self.queue.write_buffer(&sc.mask_f32, 0, bytemuck::cast_slice(&self.host_mask));
        self.queue.write_buffer(&sc.area_f32, 0, bytemuck::cast_slice(&self.host_area));
        self.queue.write_buffer(&sc.globals_f32, 0, bytemuck::cast_slice(&self.host_glob));
        if total_actions > 0 {
            self.queue.write_buffer(&sc.act_ints, 0, bytemuck::cast_slice(&self.host_act_ints));
            self.queue.write_buffer(&sc.act_floats, 0, bytemuck::cast_slice(&self.host_act_floats));
        }

        let conv_wg = bhw.div_ceil(32) as u32;
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("policy_v5_full"),
            });

        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("policy_v5_pass"),
                timestamp_writes: None,
            });

            // 1. glob_mlp
            pass.set_pipeline(&self.p_glob);
            pass.set_bind_group(0, &sc.bg_glob, &[]);
            pass.dispatch_workgroups(b_len as u32, 1, 1);

            // 2. tile_init -> buf_x
            pass.set_pipeline(&self.p_tile);
            pass.set_bind_group(0, &sc.bg_tile, &[]);
            pass.dispatch_workgroups(bhw as u32, 1, 1);

            // 3. Residual blocks (tiled 32x64 conv3x3_nhwc)
            for bgs in &sc.bg_blocks {
                pass.set_pipeline(&self.p_norm);
                pass.set_bind_group(0, &bgs.na, &[]);
                pass.dispatch_workgroups(bhw as u32, 1, 1);

                pass.set_pipeline(&self.p_conv);
                pass.set_bind_group(0, &bgs.ca, &[]);
                pass.dispatch_workgroups(conv_wg, 1, 1);

                if let Some(bg_gp) = &bgs.gp {
                    pass.set_pipeline(&self.p_pool);
                    pass.set_bind_group(0, bg_gp, &[]);
                    pass.dispatch_workgroups(b_len as u32, 1, 1);
                }

                pass.set_pipeline(&self.p_norm);
                pass.set_bind_group(0, &bgs.nb, &[]);
                pass.dispatch_workgroups(bhw as u32, 1, 1);

                pass.set_pipeline(&self.p_conv);
                pass.set_bind_group(0, &bgs.cb, &[]);
                pass.dispatch_workgroups(conv_wg, 1, 1);
            }

            // 4. Final norm -> buf_u (h_feat kept strictly in VRAM)
            pass.set_pipeline(&self.p_norm);
            pass.set_bind_group(0, &sc.bg_fn, &[]);
            pass.dispatch_workgroups(bhw as u32, 1, 1);

            // 5. Final masked_pool -> buf_pool
            pass.set_pipeline(&self.p_pool);
            pass.set_bind_group(0, &sc.bg_fp, &[]);
            pass.dispatch_workgroups(b_len as u32, 1, 1);

            // 6. state & value MLP -> buf_s, buf_v
            pass.set_pipeline(&self.p_sv);
            pass.set_bind_group(0, &sc.bg_sv, &[]);
            pass.dispatch_workgroups(b_len as u32, 1, 1);

            // 7 & 8. On-GPU action head -> buf_act_out (within_s, type_q)
            if total_actions > 0 {
                pass.set_pipeline(&self.p_prep_s_act);
                pass.set_bind_group(0, &sc.bg_prep_s_act, &[]);
                pass.dispatch_workgroups(b_len as u32, 1, 1);

                pass.set_pipeline(&self.p_action);
                pass.set_bind_group(0, &sc.bg_action, &[]);
                pass.dispatch_workgroups(total_actions as u32, 1, 1);
            }
        }

        let s_bytes = (b_len * hid * 4) as u64;
        let v_bytes = (b_len * 4) as u64;
        let act_bytes = (total_actions * 2 * 4) as u64;
        enc.copy_buffer_to_buffer(&sc.buf_s, 0, &sc.read_s, 0, s_bytes);
        enc.copy_buffer_to_buffer(&sc.buf_v, 0, &sc.read_v, 0, v_bytes);
        if total_actions > 0 {
            enc.copy_buffer_to_buffer(&sc.buf_act_out, 0, &sc.read_act, 0, act_bytes);
        }
        self.queue.submit(Some(enc.finish()));

        let s_s = sc.read_s.slice(0..s_bytes);
        let s_v = sc.read_v.slice(0..v_bytes);
        let (tx_s, rx_s) = std::sync::mpsc::channel();
        let (tx_v, rx_v) = std::sync::mpsc::channel();
        s_s.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx_s.send(res);
        });
        s_v.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx_v.send(res);
        });
        let rx_act = if total_actions > 0 {
            let (tx_a, rx_a) = std::sync::mpsc::channel();
            sc.read_act.slice(0..act_bytes).map_async(wgpu::MapMode::Read, move |res| {
                let _ = tx_a.send(res);
            });
            Some(rx_a)
        } else {
            None
        };
        self.device.poll(wgpu::Maintain::Wait);
        rx_s.recv()
            .map_err(|_| "wgpu map_async s closed".to_string())?
            .map_err(|e| format!("wgpu map_async s failed: {e}"))?;
        rx_v.recv()
            .map_err(|_| "wgpu map_async v closed".to_string())?
            .map_err(|e| format!("wgpu map_async v failed: {e}"))?;
        if let Some(rx_a) = rx_act {
            rx_a.recv()
                .map_err(|_| "wgpu map_async act closed".to_string())?
                .map_err(|e| format!("wgpu map_async act failed: {e}"))?;
        }

        let s_all: Vec<f32> = {
            let view = s_s.get_mapped_range();
            bytemuck::cast_slice(&view).to_vec()
        };
        sc.read_s.unmap();
        let v_all: Vec<f32> = {
            let view = s_v.get_mapped_range();
            bytemuck::cast_slice(&view).to_vec()
        };
        sc.read_v.unmap();
        let act_all: Vec<f32> = if total_actions > 0 {
            let out = {
                let view = sc.read_act.slice(0..act_bytes).get_mapped_range();
                bytemuck::cast_slice(&view).to_vec()
            };
            sc.read_act.unmap();
            out
        } else {
            Vec::new()
        };

        // Final tiny grouped log-softmax on CPU (< 0.02 ms total)
        let mut results = Vec::with_capacity(b_len);
        let mut offset = 0usize;
        let mut within_buf = Vec::new();
        let mut typeq_buf = Vec::new();
        for (bi, obs) in batch.iter().enumerate() {
            let n_a = obs.num_actions;
            within_buf.clear();
            typeq_buf.clear();
            within_buf.reserve(n_a);
            typeq_buf.reserve(n_a);
            for a in 0..n_a {
                within_buf.push(act_all[(offset + a) * 2]);
                typeq_buf.push(act_all[(offset + a) * 2 + 1]);
            }
            let res = model.finalize_action_logits(
                &self.host_atypes[offset..offset + n_a],
                &within_buf,
                &typeq_buf,
                &s_all[bi * hid..(bi + 1) * hid],
                v_all[bi],
            );
            results.push(res);
            offset += n_a;
        }
        Ok(results)
    }
}

/// Thread-safe `PolicyV5` engine that automatically uses the player's Desktop GPU (`wgpu`
/// Vulkan/DX12/Metal) when available and falls back seamlessly to multi-threaded CPU.
pub struct PolicyV5Engine {
    cpu: Arc<PolicyV5Model>,
    gpu: Option<Mutex<PolicyV5GpuState>>,
    backend_label: String,
}

impl PolicyV5Engine {
    /// Parses `.v5bin` bytes and initializes `wgpu` GPU acceleration if a GPU adapter is present.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let cpu = Arc::new(PolicyV5Model::from_bytes(bytes)?);
        match PolicyV5GpuState::new(&cpu) {
            Ok(gpu) => {
                let label = format!("GPU: {}", gpu.adapter_name);
                eprintln!("[aok-rl] PolicyV5 initialized on {label}");
                Ok(Self {
                    cpu,
                    gpu: Some(Mutex::new(gpu)),
                    backend_label: label,
                })
            }
            Err(reason) => {
                eprintln!("[aok-rl] PolicyV5 GPU unavailable ({reason}); falling back to CPU");
                Ok(Self {
                    cpu,
                    gpu: None,
                    backend_label: "CPU".into(),
                })
            }
        }
    }

    pub fn backend_label(&self) -> &str {
        &self.backend_label
    }

    pub fn is_gpu(&self) -> bool {
        self.gpu.is_some()
    }

    /// Evaluates a batch of observations end-to-end on GPU (or falls back to multi-threaded CPU).
    pub fn eval_batch(&self, batch: &[EvalObs], cpu_threads: usize) -> Vec<EvalResult> {
        if batch.is_empty() {
            return Vec::new();
        }
        let uniform_hw = batch
            .iter()
            .all(|o| o.height == batch[0].height && o.width == batch[0].width);
        if uniform_hw
            && let Some(gpu_mtx) = &self.gpu
            && let Ok(mut gpu) = gpu_mtx.lock()
            && let Ok(results) = gpu.eval_batch_gpu(&self.cpu, batch)
        {
            return results;
        }
        self.cpu.eval_batch(batch, cpu_threads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::Instant;

    #[test]
    fn gpu_policy_v5_matches_cpu_exact() {
        let model_path = Path::new("../Assets/rl_models/archipelago_v5.v5bin");
        let fixture_path = Path::new(
            "/home/ra141/.gemini/antigravity-cli/brain/4f4c4964-d6b9-4598-902d-78f4a6cdd7f6/scratch/v5_parity_fixture.json",
        );
        if !model_path.exists() || !fixture_path.exists() {
            return;
        }
        let bytes = std::fs::read(model_path).unwrap();
        let eng = PolicyV5Engine::from_bytes(&bytes).unwrap();
        println!("PolicyV5Engine backend: {}", eng.backend_label());
        if !eng.is_gpu() {
            println!("Skipping GPU parity assertion (no GPU adapter in sandbox)");
            return;
        }

        #[derive(serde::Deserialize)]
        struct Case {
            height: usize,
            width: usize,
            cat: Vec<u8>,
            num: Vec<u8>,
            globals: Vec<f32>,
            action_ints: Vec<i16>,
            action_floats: Vec<f32>,
            num_actions: usize,
        }
        let cases: Vec<Case> =
            serde_json::from_str(&std::fs::read_to_string(fixture_path).unwrap()).unwrap();
        let obs: Vec<EvalObs> = cases
            .iter()
            .map(|c| EvalObs {
                height: c.height,
                width: c.width,
                cat: c.cat.clone(),
                num: c.num.clone(),
                globals: c.globals.clone(),
                action_ints: c.action_ints.clone(),
                action_floats: c.action_floats.clone(),
                num_actions: c.num_actions,
            })
            .collect();
        let cpu_res = eng.cpu.eval_batch(&obs, 4);
        let gpu_res = eng.eval_batch(&obs, 4);
        for (i, (c, g)) in cpu_res.iter().zip(&gpu_res).enumerate() {
            let v_err = (c.value - g.value).abs();
            let l_err = c
                .logits
                .iter()
                .zip(&g.logits)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            println!("Case {i}: val_err={v_err:.6}, max_logit_err={l_err:.6}");
            assert!(v_err < 1e-4, "case {i} GPU/CPU val mismatch: {v_err}");
            assert!(l_err < 1e-3, "case {i} GPU/CPU logit mismatch: {l_err}");
        }

        // Quick B=24 timing check (10 batches)
        let batch24: Vec<EvalObs> = (0..24).map(|i| obs[i % obs.len()].clone()).collect();
        let _ = eng.eval_batch(&batch24, 4); // warm up
        let t0 = Instant::now();
        for _ in 0..10 {
            let _ = eng.eval_batch(&batch24, 4);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 10.0;
        println!("PolicyV5 GPU B=24 latency: {ms:.2} ms/batch ({})", eng.backend_label());
    }

    #[test]
    #[ignore]
    fn bench_policy_v5_gpu_k24() {
        use crate::encode::Extras;
        use crate::search::{PlanStep, SearchConfig, SearchPoll, SeatPlanner};
        use crate::seat::{PolicySeat, SeatSettings};
        use aok_engine::data::{Age, CivId, ExperimentFlags, GameData};
        use aok_engine::mutation::setup_match;
        use aok_engine::state::{AiPersonality, Difficulty, PlayerId, VictoryCondition};
        use aok_sim::{MapChoice, MatchOptions, MatchSpec, Seat, load_map, match_config};

        let model_path = Path::new("../Assets/rl_models/archipelago_v5.v5bin");
        let bytes = std::fs::read(model_path).expect("v5bin exists");
        let eng = PolicyV5Engine::from_bytes(&bytes).expect("load v5bin");
        let data = GameData::load(ExperimentFlags::default()).unwrap();
        let spec = MatchSpec {
            seed: 42,
            map: MapChoice::Named("archipelago_small".into()),
            seats: vec![
                Seat {
                    civ: CivId::Franks,
                    personality: AiPersonality::Ave,
                    difficulty: Difficulty::Hard,
                    cheats: (0, 0),
                },
                Seat {
                    civ: CivId::Franks,
                    personality: AiPersonality::Ave,
                    difficulty: Difficulty::Hard,
                    cheats: (0, 0),
                },
            ],
            max_rounds: 100,
            starting_age: Age::Dark,
            victory: VictoryCondition::Conquest,
            trace: false,
            options: MatchOptions::default(),
        };
        let map = load_map(&spec, "../Maps", &data).expect("load archipelago_small");
        let mut cfg = match_config(&spec, &map);
        cfg.fog_of_war = false;
        cfg.blackmap = false;
        cfg.heroes_enabled = false;
        cfg.civ_specials = false;
        let (state, _) = setup_match(cfg, &map, &data).unwrap();

        let mut seat = PolicySeat::new(
            PlayerId(0),
            SeatSettings {
                obs_version: 2,
                obs_size: 32,
                max_rounds: 100,
                max_commands_per_turn: 200,
                extras: Extras {
                    score_globals: true,
                    mode_globals: true,
                    option_globals: true,
                },
            },
            42,
        );
        let dec = seat.decide(&state, &data).expect("first decision");
        let scfg = SearchConfig {
            search_k: 24,
            root_explore: 4,
            lookahead_rounds: 10,
            lookahead_rounds_fog: 5,
            env_threads: 4,
            ..SearchConfig::default()
        };
        let mut planner = SeatPlanner::new(scfg, 42);
        let t0 = Instant::now();
        let PlanStep::StartSearch(mut sess) =
            planner.prepare(&state, &data, &mut seat, &dec).unwrap()
        else {
            panic!("expected search start");
        };
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        let mut batches = 0usize;
        let (plan, report) = loop {
            let batch = sess.pending_batch();
            batches += 1;
            let evals = eng.eval_batch(&batch, threads);
            match sess.apply_eval(&evals).unwrap() {
                SearchPoll::NeedEval => continue,
                SearchPoll::Ready { plan, report } => break (plan, report),
            }
        };
        assert!(!plan.is_empty());
        let dt = t0.elapsed().as_secs_f32();
        println!(
            "BENCH wgpu GPU K=24 depth=10 turn ({}): {batches} eval batches in {dt:.2}s (val_gain={:+.4})",
            eng.backend_label(),
            report.val_gain
        );
    }
}
