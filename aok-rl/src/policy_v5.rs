//! Zero-dependency pure-Rust inference for `PolicyV5` (`arch="v5"`, loaded from `.v5bin`).
//!
//! Designed for standalone Desktop binaries (Linux/Windows/macOS, zero Python/PyTorch/ONNX DLLs)
//! and as an optional CPU fallback on WebAssembly (`wasm32-unknown-emscripten`).
//!
//! Uses NHWC tile layout internally so `TileRMSNorm`, `SiLU`, `masked_pool`, `Conv2d(3×3)`
//! (im2col + blocked GEMM), and action-head tile lookups stay contiguous in L1/L2 cache and
//! auto-vectorize cleanly under `rustc -O`.

use crate::encode::Planes;
use serde::Deserialize;
use std::collections::HashMap;

const MAGIC: &[u8; 8] = b"AOKV5BIN";

/// One observation packed for neural evaluation (either pure-Rust or external WebGPU ONNX).
#[derive(Clone, Debug)]
pub struct EvalObs {
    pub height: usize,
    pub width: usize,
    pub cat: Vec<u8>,
    pub num: Vec<u8>,
    pub globals: Vec<f32>,
    pub action_ints: Vec<i16>,
    pub action_floats: Vec<f32>,
    pub num_actions: usize,
}

impl EvalObs {
    pub fn from_planes(
        planes: &Planes,
        action_ints: &[i16],
        action_floats: &[f32],
        num_actions: usize,
    ) -> Self {
        Self {
            height: planes.height,
            width: planes.width,
            cat: planes.cat.clone(),
            num: planes.num.clone(),
            globals: planes.globals.clone(),
            action_ints: action_ints.to_vec(),
            action_floats: action_floats.to_vec(),
            num_actions,
        }
    }
}

/// Output of evaluating one observation: per-action log-probabilities and scalar state value.
#[derive(Clone, Debug)]
pub struct EvalResult {
    pub logits: Vec<f32>,
    pub value: f32,
}

#[derive(Deserialize)]
struct V5Header {
    channels: usize,
    blocks: usize,
    hidden: usize,
    action_hidden: usize,
    gpool_blocks: Vec<usize>,
    cat_vocabs: Vec<usize>,
    num_planes: usize,
    globals: usize,
    action_types: usize,
    action_items: usize,
    action_ints: usize,
    action_floats: usize,
    tensors: Vec<TensorEntry>,
}

#[derive(Deserialize)]
struct TensorEntry {
    name: String,
    shape: Vec<usize>,
    dtype: String,
    offset: usize,
    nbytes: usize,
}

pub(crate) struct Linear {
    pub(crate) out_dim: usize,
    pub(crate) in_dim: usize,
    /// Row-major `[out_dim, in_dim]`.
    pub(crate) w: Vec<f32>,
    pub(crate) b: Vec<f32>,
}

impl Linear {
    fn from_parts(w: Vec<f32>, b: Vec<f32>, out_dim: usize, in_dim: usize) -> Result<Self, String> {
        if w.len() != out_dim * in_dim || b.len() != out_dim {
            return Err(format!(
                "linear shape mismatch: w={}, b={}, expected ({out_dim}x{in_dim}, {out_dim})",
                w.len(),
                b.len()
            ));
        }
        Ok(Self {
            out_dim,
            in_dim,
            w,
            b,
        })
    }

    #[inline]
    fn forward_vec(&self, x: &[f32], out: &mut [f32]) {
        for o in 0..self.out_dim {
            let row = &self.w[o * self.in_dim..(o + 1) * self.in_dim];
            out[o] = self.b[o] + dot(row, x);
        }
    }

    /// Computes `out[n, o] = b[o] + sum_k x[n, k] * w[o, k]` for `n` rows (`[N, in_dim] -> [N, out_dim]`).
    fn forward_mat(&self, x: &[f32], n_rows: usize, out: &mut [f32]) {
        matmul_nt_bias(x, &self.w, Some(&self.b), n_rows, self.out_dim, self.in_dim, out);
    }
}

pub(crate) struct ResBlock {
    pub(crate) na_w: Vec<f32>,
    /// Pre-transposed to `[9 * in_c, out_c]` (`[kh*3 + kw, ic, oc]`) so inner `oc` loop is
    /// contiguous for auto-SIMD FMA (`out[m, oc] += col[m, k] * w[k, oc]`).
    pub(crate) a_w: Vec<f32>,
    pub(crate) a_b: Vec<f32>,
    pub(crate) nb_w: Vec<f32>,
    pub(crate) b_w: Vec<f32>,
    pub(crate) b_b: Vec<f32>,
    pub(crate) gp: Option<Linear>,
}

/// Loaded `PolicyV5` network ready for concurrent multi-threaded CPU or `wgpu` GPU evaluation.
pub struct PolicyV5Model {
    pub(crate) c: usize,
    pub(crate) hidden: usize,
    pub(crate) action_hidden: usize,
    pub(crate) cat_offs: [usize; 4],
    pub(crate) cat_total: usize,
    pub(crate) num_planes: usize,
    pub(crate) globals_dim: usize,
    pub(crate) n_types: usize,
    pub(crate) n_items: usize,
    pub(crate) action_ints_dim: usize,
    pub(crate) action_floats_dim: usize,

    pub(crate) folded_cat: Vec<f32>, // [cat_total, 2c]
    pub(crate) tile0_w_num: Vec<f32>, // [2c, num_planes]
    pub(crate) tile0_w_y: Vec<f32>,   // [2c]
    pub(crate) tile0_w_x: Vec<f32>,   // [2c]
    pub(crate) tile0_b: Vec<f32>,     // [2c]
    pub(crate) tile2: Linear,         // 2c -> c

    pub(crate) glob0: Linear,         // globals -> hidden
    pub(crate) glob2: Linear,         // hidden -> hidden
    pub(crate) glob_bias: Linear,     // hidden -> c

    pub(crate) blocks: Vec<ResBlock>,
    pub(crate) final_norm_w: Vec<f32>, // [c]
    pub(crate) state0: Linear,         // 3c + hidden -> hidden
    pub(crate) value0: Linear,         // hidden -> hidden
    pub(crate) value2: Linear,         // hidden -> 1

    pub(crate) actor_tile: Linear,     // c -> h
    pub(crate) target_tile: Linear,    // c -> h
    pub(crate) pair_proj: Linear,      // h -> h
    pub(crate) no_actor: Vec<f32>,     // [h]
    pub(crate) no_target: Vec<f32>,    // [h]
    pub(crate) type_embed: Vec<f32>,   // [n_types, h]
    pub(crate) folded_item: Vec<f32>,  // [n_items, h]
    pub(crate) action_floats: Linear,  // (action_floats + 3) -> h
    pub(crate) action_state: Linear,   // hidden -> h
    pub(crate) act1: Linear,           // h -> h
    pub(crate) act3: Linear,           // h -> 2
    pub(crate) state_type: Linear,     // hidden -> n_types
}

impl PolicyV5Model {
    /// Decodes a `.v5bin` model from raw bytes (e.g. loaded from Godot's embedded `.pck`).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 16 || &bytes[0..8] != MAGIC {
            return Err("invalid .v5bin magic header".into());
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if version != 1 {
            return Err(format!("unsupported .v5bin version {version}"));
        }
        let hdr_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        if bytes.len() < 16 + hdr_len {
            return Err("truncated .v5bin header".into());
        }
        let hdr: V5Header = serde_json::from_slice(&bytes[16..16 + hdr_len])
            .map_err(|e| format!("invalid .v5bin header JSON: {e}"))?;
        if hdr.cat_vocabs.len() != 4 {
            return Err(format!("expected 4 cat planes, got {}", hdr.cat_vocabs.len()));
        }
        let payload = &bytes[16 + hdr_len..];
        let mut map: HashMap<String, (Vec<usize>, Vec<f32>)> =
            HashMap::with_capacity(hdr.tensors.len());
        for t in &hdr.tensors {
            let end = t
                .offset
                .checked_add(t.nbytes)
                .ok_or("tensor offset overflow")?;
            if end > payload.len() {
                return Err(format!("tensor {} out of bounds", t.name));
            }
            let slice = &payload[t.offset..end];
            let data = match t.dtype.as_str() {
                "f16" => {
                    if !slice.len().is_multiple_of(2) {
                        return Err(format!("odd f16 byte length for {}", t.name));
                    }
                    slice
                        .chunks_exact(2)
                        .map(|b| f16_to_f32(u16::from_le_bytes([b[0], b[1]])))
                        .collect()
                }
                "f32" => {
                    if !slice.len().is_multiple_of(4) {
                        return Err(format!("invalid f32 byte length for {}", t.name));
                    }
                    slice
                        .chunks_exact(4)
                        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                        .collect()
                }
                other => return Err(format!("unsupported dtype {other} for {}", t.name)),
            };
            map.insert(t.name.clone(), (t.shape.clone(), data));
        }

        let mut take = |name: &str| -> Result<Vec<f32>, String> {
            map.remove(name)
                .map(|(_, d)| d)
                .ok_or_else(|| format!("missing tensor {name}"))
        };

        let c = hdr.channels;
        let hidden = hdr.hidden;
        let h = hdr.action_hidden;
        let mut cat_offs = [0usize; 4];
        let mut acc = 0usize;
        for i in 0..4 {
            cat_offs[i] = acc;
            acc += hdr.cat_vocabs[i];
        }

        let mut blocks = Vec::with_capacity(hdr.blocks);
        for k in 0..hdr.blocks {
            let a_w = transpose_conv_oihw_to_khio(&take(&format!("b{k}_a_w"))?, c, c);
            let b_w = transpose_conv_oihw_to_khio(&take(&format!("b{k}_b_w"))?, c, c);
            let gp = if hdr.gpool_blocks.contains(&k) {
                Some(Linear::from_parts(
                    take(&format!("b{k}_gp_w"))?,
                    take(&format!("b{k}_gp_b"))?,
                    c,
                    3 * c,
                )?)
            } else {
                None
            };
            blocks.push(ResBlock {
                na_w: take(&format!("b{k}_na_w"))?,
                a_w,
                a_b: take(&format!("b{k}_a_b"))?,
                nb_w: take(&format!("b{k}_nb_w"))?,
                b_w,
                b_b: take(&format!("b{k}_b_b"))?,
                gp,
            });
        }

        Ok(Self {
            c,
            hidden,
            action_hidden: h,
            cat_offs,
            cat_total: acc,
            num_planes: hdr.num_planes,
            globals_dim: hdr.globals,
            n_types: hdr.action_types,
            n_items: hdr.action_items,
            action_ints_dim: hdr.action_ints,
            action_floats_dim: hdr.action_floats,

            folded_cat: take("folded_cat")?,
            tile0_w_num: take("tile0_w_num")?,
            tile0_w_y: take("tile0_w_y")?,
            tile0_w_x: take("tile0_w_x")?,
            tile0_b: take("tile0_b")?,
            tile2: Linear::from_parts(take("tile2_w")?, take("tile2_b")?, c, 2 * c)?,

            glob0: Linear::from_parts(take("glob0_w")?, take("glob0_b")?, hidden, hdr.globals)?,
            glob2: Linear::from_parts(take("glob2_w")?, take("glob2_b")?, hidden, hidden)?,
            glob_bias: Linear::from_parts(take("glob_bias_w")?, take("glob_bias_b")?, c, hidden)?,

            blocks,
            final_norm_w: take("final_norm_w")?,
            state0: Linear::from_parts(take("state0_w")?, take("state0_b")?, hidden, 3 * c + hidden)?,
            value0: Linear::from_parts(take("value0_w")?, take("value0_b")?, hidden, hidden)?,
            value2: Linear::from_parts(take("value2_w")?, take("value2_b")?, 1, hidden)?,

            actor_tile: Linear::from_parts(take("actor_tile_w")?, take("actor_tile_b")?, h, c)?,
            target_tile: Linear::from_parts(take("target_tile_w")?, take("target_tile_b")?, h, c)?,
            pair_proj: Linear::from_parts(take("pair_proj_w")?, take("pair_proj_b")?, h, h)?,
            no_actor: take("no_actor")?,
            no_target: take("no_target")?,
            type_embed: take("type_embed_w")?,
            folded_item: take("folded_item_w")?,
            action_floats: Linear::from_parts(
                take("action_floats_w")?,
                take("action_floats_b")?,
                h,
                hdr.action_floats + 3,
            )?,
            action_state: Linear::from_parts(
                take("action_state_w")?,
                take("action_state_b")?,
                h,
                hidden,
            )?,
            act1: Linear::from_parts(take("act1_w")?, take("act1_b")?, h, h)?,
            act3: Linear::from_parts(take("act3_w")?, take("act3_b")?, 2, h)?,
            state_type: Linear::from_parts(
                take("state_type_w")?,
                take("state_type_b")?,
                hdr.action_types,
                hidden,
            )?,
        })
    }

    /// Evaluates a single observation and returns `(logits, value)`.
    pub fn eval_one(&self, obs: &EvalObs) -> EvalResult {
        let h_dim = obs.height;
        let w_dim = obs.width;
        let hw = h_dim * w_dim;
        let c = self.c;
        let c2 = 2 * c;

        // 1. On-map mask & area
        let mut mask = vec![0.0f32; hw];
        let mut area = 0.0f32;
        for t in 0..hw {
            let m = f32::from(obs.num[t]) / 255.0;
            mask[t] = m;
            area += m;
        }
        let area = area.max(1.0);

        // 2. Global MLP: symlog(globals) -> glob0 -> SiLU -> glob2 -> SiLU -> glob_bias
        let mut g_in = vec![0.0f32; self.globals_dim];
        for (i, dst) in g_in.iter_mut().enumerate() {
            let v = obs.globals.get(i).copied().unwrap_or(0.0);
            *dst = v.signum() * v.abs().ln_1p();
        }
        let mut g0 = vec![0.0f32; self.hidden];
        self.glob0.forward_vec(&g_in, &mut g0);
        silu_inplace(&mut g0);
        let mut g = vec![0.0f32; self.hidden];
        self.glob2.forward_vec(&g0, &mut g);
        silu_inplace(&mut g);
        let mut g_bias = vec![0.0f32; c];
        self.glob_bias.forward_vec(&g, &mut g_bias);

        // 3. Tile input: folded cat embeddings + num @ w_num^T + normalized (y, x) + bias -> SiLU -> tile2
        let mut num_hw = vec![0.0f32; hw * self.num_planes];
        for p in 0..self.num_planes {
            let plane = &obs.num[p * hw..(p + 1) * hw];
            for t in 0..hw {
                num_hw[t * self.num_planes + p] = f32::from(plane[t]) / 255.0;
            }
        }
        let mut y_tile = vec![0.0f32; hw * c2];
        matmul_nt_bias(&num_hw, &self.tile0_w_num, None, hw, c2, self.num_planes, &mut y_tile);

        let inv_h = 1.0 / (h_dim.max(1) as f32);
        let inv_w = 1.0 / (w_dim.max(1) as f32);
        for yy in 0..h_dim {
            let yn = (yy as f32 + 0.5) * inv_h;
            for xx in 0..w_dim {
                let xn = (xx as f32 + 0.5) * inv_w;
                let t = yy * w_dim + xx;
                let row = &mut y_tile[t * c2..(t + 1) * c2];
                for p in 0..4 {
                    let ci = usize::from(obs.cat[p * hw + t]) + self.cat_offs[p];
                    let ci = ci.min(self.cat_total - 1);
                    let emb = &self.folded_cat[ci * c2..(ci + 1) * c2];
                    for k in 0..c2 {
                        row[k] += emb[k];
                    }
                }
                for k in 0..c2 {
                    let v = row[k] + yn * self.tile0_w_y[k] + xn * self.tile0_w_x[k] + self.tile0_b[k];
                    row[k] = silu(v);
                }
            }
        }

        let mut x = vec![0.0f32; hw * c];
        self.tile2.forward_mat(&y_tile, hw, &mut x);
        for t in 0..hw {
            let m = mask[t];
            let row = &mut x[t * c..(t + 1) * c];
            if m > 0.0 {
                for k in 0..c {
                    row[k] = (row[k] + g_bias[k]) * m;
                }
            } else {
                row.fill(0.0);
            }
        }

        // 4. Residual CNN trunk (NHWC)
        let mut u = vec![0.0f32; hw * c];
        let mut col = vec![0.0f32; hw * 9 * c];
        let mut z = vec![0.0f32; hw * c];
        let mut pool_buf = vec![0.0f32; 3 * c];
        let mut gp_out = vec![0.0f32; c];

        for blk in &self.blocks {
            // u = SiLU(RMSNorm(x, na_w) * mask)
            rms_norm_silu_nhwc(&x, &blk.na_w, &mask, hw, c, &mut u);
            // z = conv3x3(u, a_w, a_b)
            im2col_3x3_nhwc(&u, h_dim, w_dim, c, &mut col);
            matmul_nn_bias(&col, &blk.a_w, Some(&blk.a_b), hw, c, 9 * c, &mut z);
            if let Some(gp) = &blk.gp {
                masked_pool_nhwc(&u, &mask, area, hw, c, &mut pool_buf);
                gp.forward_vec(&pool_buf, &mut gp_out);
                for t in 0..hw {
                    let row = &mut z[t * c..(t + 1) * c];
                    for k in 0..c {
                        row[k] += gp_out[k];
                    }
                }
            }
            // u = SiLU(RMSNorm(z, nb_w) * mask)
            rms_norm_silu_nhwc(&z, &blk.nb_w, &mask, hw, c, &mut u);
            // z = conv3x3(u, b_w, b_b)
            im2col_3x3_nhwc(&u, h_dim, w_dim, c, &mut col);
            matmul_nn_bias(&col, &blk.b_w, Some(&blk.b_b), hw, c, 9 * c, &mut z);
            // x = (x + z) * mask
            for t in 0..hw {
                let m = mask[t];
                let xr = &mut x[t * c..(t + 1) * c];
                if m > 0.0 {
                    let zr = &z[t * c..(t + 1) * c];
                    for k in 0..c {
                        xr[k] = (xr[k] + zr[k]) * m;
                    }
                } else {
                    xr.fill(0.0);
                }
            }
        }

        // 5. Final norm + global state + value head
        let mut h_feat = vec![0.0f32; hw * c];
        rms_norm_silu_nhwc(&x, &self.final_norm_w, &mask, hw, c, &mut h_feat);
        masked_pool_nhwc(&h_feat, &mask, area, hw, c, &mut pool_buf);
        let mut s_in = Vec::with_capacity(3 * c + self.hidden);
        s_in.extend_from_slice(&pool_buf);
        s_in.extend_from_slice(&g);
        let mut s = vec![0.0f32; self.hidden];
        self.state0.forward_vec(&s_in, &mut s);
        silu_inplace(&mut s);

        let mut v0 = vec![0.0f32; self.hidden];
        self.value0.forward_vec(&s, &mut v0);
        silu_inplace(&mut v0);
        let mut val_out = [0.0f32; 1];
        self.value2.forward_vec(&v0, &mut val_out);
        let value = val_out[0];

        self.score_actions_from_trunk(obs, &h_feat, &s, value)
    }

    /// Scores `obs`'s legal actions given trunk tile features `h_feat [H*W*C]` (NHWC),
    /// state vector `s [hidden]`, and scalar `value`. Shared by both CPU and `wgpu` GPU paths.
    pub(crate) fn score_actions_from_trunk(
        &self,
        obs: &EvalObs,
        h_feat: &[f32],
        s: &[f32],
        value: f32,
    ) -> EvalResult {
        let w_dim = obs.width;
        let hw = obs.height * w_dim;
        let c = self.c;
        let n_act = obs.num_actions;
        if n_act == 0 {
            return EvalResult {
                logits: Vec::new(),
                value,
            };
        }
        let ah = self.action_hidden;
        let mut s_act = vec![0.0f32; ah];
        self.action_state.forward_vec(s, &mut s_act);

        let mut af = vec![0.0f32; ah];
        let mut tf = vec![0.0f32; ah];
        let mut pair_in = vec![0.0f32; ah];
        let mut pair_out = vec![0.0f32; ah];
        let mut af_in = vec![0.0f32; self.action_floats_dim + 3];
        let mut af_proj = vec![0.0f32; ah];
        let mut z_act = vec![0.0f32; ah];
        let mut act_h = vec![0.0f32; ah];
        let mut act_out = [0.0f32; 2];

        let mut within_s = vec![0.0f32; n_act];
        let mut type_q = vec![0.0f32; n_act];
        let mut atypes = vec![0usize; n_act];

        for a in 0..n_act {
            let ai = &obs.action_ints[a * self.action_ints_dim..(a + 1) * self.action_ints_dim];
            let atype = (ai[0].max(0) as usize).min(self.n_types - 1);
            let item = (ai[1].max(0) as usize).min(self.n_items - 1);
            let ax = ai[2];
            let ay = ai[3];
            let tx = ai[4];
            let ty = ai[5];
            atypes[a] = atype;

            if ax >= 0 && ay >= 0 {
                let tidx = ((ay as usize) * w_dim + (ax as usize)).min(hw - 1);
                self.actor_tile
                    .forward_vec(&h_feat[tidx * c..(tidx + 1) * c], &mut af);
            } else {
                af.copy_from_slice(&self.no_actor);
            }
            if tx >= 0 && ty >= 0 {
                let tidx = ((ty as usize) * w_dim + (tx as usize)).min(hw - 1);
                self.target_tile
                    .forward_vec(&h_feat[tidx * c..(tidx + 1) * c], &mut tf);
            } else {
                tf.copy_from_slice(&self.no_target);
            }

            let both = ax >= 0 && tx >= 0;
            if both {
                for k in 0..ah {
                    pair_in[k] = af[k] * tf[k];
                }
                self.pair_proj.forward_vec(&pair_in, &mut pair_out);
            }

            let fl = &obs.action_floats[a * self.action_floats_dim..(a + 1) * self.action_floats_dim];
            af_in[..self.action_floats_dim].copy_from_slice(fl);
            if both {
                let dx = f32::from(tx - ax);
                let dy = f32::from(ty - ay);
                af_in[self.action_floats_dim] = dx / 16.0;
                af_in[self.action_floats_dim + 1] = dy / 16.0;
                af_in[self.action_floats_dim + 2] = (dx.abs() + dy.abs()) / 16.0;
            } else {
                af_in[self.action_floats_dim] = 0.0;
                af_in[self.action_floats_dim + 1] = 0.0;
                af_in[self.action_floats_dim + 2] = 0.0;
            }
            self.action_floats.forward_vec(&af_in, &mut af_proj);

            let te = &self.type_embed[atype * ah..(atype + 1) * ah];
            let ie = &self.folded_item[item * ah..(item + 1) * ah];
            for k in 0..ah {
                let v = af[k]
                    + tf[k]
                    + if both { pair_out[k] } else { 0.0 }
                    + te[k]
                    + ie[k]
                    + af_proj[k]
                    + s_act[k];
                z_act[k] = silu(v);
            }
            self.act1.forward_vec(&z_act, &mut act_h);
            silu_inplace(&mut act_h);
            self.act3.forward_vec(&act_h, &mut act_out);
            within_s[a] = act_out[0];
            type_q[a] = act_out[1];
        }

        self.finalize_action_logits(&atypes, &within_s, &type_q, s, value)
    }

    /// Computes final hierarchical `log_p_type + log_p_within` logits from per-action
    /// `(within_s, type_q)` scores and global state vector `s`.
    pub(crate) fn finalize_action_logits(
        &self,
        atypes: &[usize],
        within_s: &[f32],
        type_q: &[f32],
        s: &[f32],
        value: f32,
    ) -> EvalResult {
        let n_act = atypes.len();
        if n_act == 0 {
            return EvalResult {
                logits: Vec::new(),
                value,
            };
        }
        let mut state_type_bias = vec![0.0f32; self.n_types];
        self.state_type.forward_vec(s, &mut state_type_bias);

        // Grouped log-softmax per action type
        let mut gmax = vec![f32::NEG_INFINITY; self.n_types];
        let mut qmax = vec![f32::NEG_INFINITY; self.n_types];
        for a in 0..n_act {
            let t = atypes[a];
            if within_s[a] > gmax[t] {
                gmax[t] = within_s[a];
            }
            if type_q[a] > qmax[t] {
                qmax[t] = type_q[a];
            }
        }
        let mut gsum = vec![0.0f32; self.n_types];
        for a in 0..n_act {
            let t = atypes[a];
            gsum[t] += (within_s[a] - gmax[t]).exp();
        }
        let mut glse = vec![0.0f32; self.n_types];
        let mut t_logits = vec![f32::NEG_INFINITY; self.n_types];
        let mut t_max = f32::NEG_INFINITY;
        for t in 0..self.n_types {
            if gmax[t].is_finite() {
                glse[t] = gmax[t] + gsum[t].max(1e-30).ln();
                let tl = state_type_bias[t] + qmax[t];
                t_logits[t] = tl;
                if tl > t_max {
                    t_max = tl;
                }
            }
        }
        let mut t_sum = 0.0f32;
        for &tl in &t_logits {
            if tl.is_finite() {
                t_sum += (tl - t_max).exp();
            }
        }
        let t_lse = t_max + t_sum.max(1e-30).ln();
        let mut logits = vec![0.0f32; n_act];
        for a in 0..n_act {
            let t = atypes[a];
            let log_p_type = t_logits[t] - t_lse;
            let log_p_within = within_s[a] - glse[t];
            logits[a] = log_p_type + log_p_within;
        }
        EvalResult { logits, value }
    }

    /// Evaluates a batch of observations, parallelizing across observations on desktop builds.
    pub fn eval_batch(&self, batch: &[EvalObs], threads: usize) -> Vec<EvalResult> {
        #[cfg(target_family = "wasm")]
        {
            let _ = threads;
            batch.iter().map(|o| self.eval_one(o)).collect()
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let n = batch.len();
            if n <= 1 || threads <= 1 {
                return batch.iter().map(|o| self.eval_one(o)).collect();
            }
            let n_threads = threads.min(n);
            let chunk = n.div_ceil(n_threads);
            let mut results: Vec<Option<EvalResult>> = (0..n).map(|_| None).collect();
            std::thread::scope(|scope| {
                let mut handles = Vec::with_capacity(n_threads);
                for (ci, slice) in batch.chunks(chunk).enumerate() {
                    let off = ci * chunk;
                    handles.push(scope.spawn(move || {
                        let out: Vec<EvalResult> = slice.iter().map(|o| self.eval_one(o)).collect();
                        (off, out)
                    }));
                }
                for h in handles {
                    let (off, out) = h.join().expect("policy_v5 worker");
                    for (j, r) in out.into_iter().enumerate() {
                        results[off + j] = Some(r);
                    }
                }
            });
            results.into_iter().map(Option::unwrap).collect()
        }
    }
}

#[inline]
fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

#[inline]
fn silu_inplace(v: &mut [f32]) {
    for x in v.iter_mut() {
        *x = silu(*x);
    }
}

#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len();
    let mut s0 = 0.0f32;
    let mut s1 = 0.0f32;
    let mut s2 = 0.0f32;
    let mut s3 = 0.0f32;
    let chunks = n / 4;
    for i in 0..chunks {
        let k = i * 4;
        s0 += a[k] * b[k];
        s1 += a[k + 1] * b[k + 1];
        s2 += a[k + 2] * b[k + 2];
        s3 += a[k + 3] * b[k + 3];
    }
    let mut sum = (s0 + s1) + (s2 + s3);
    for k in (chunks * 4)..n {
        sum += a[k] * b[k];
    }
    sum
}

/// Computes `out[m, n] = bias[n] + sum_k a[m, k] * b[n, k]` with 4×4 register blocking for auto-SIMD.
fn matmul_nt_bias(
    a: &[f32],
    b: &[f32],
    bias: Option<&[f32]>,
    m_rows: usize,
    n_cols: usize,
    k_dim: usize,
    out: &mut [f32],
) {
    let m4 = (m_rows / 4) * 4;
    let n4 = (n_cols / 4) * 4;

    for m in (0..m4).step_by(4) {
        let a0 = &a[m * k_dim..(m + 1) * k_dim];
        let a1 = &a[(m + 1) * k_dim..(m + 2) * k_dim];
        let a2 = &a[(m + 2) * k_dim..(m + 3) * k_dim];
        let a3 = &a[(m + 3) * k_dim..(m + 4) * k_dim];

        for n in (0..n4).step_by(4) {
            let b0 = &b[n * k_dim..(n + 1) * k_dim];
            let b1 = &b[(n + 1) * k_dim..(n + 2) * k_dim];
            let b2 = &b[(n + 2) * k_dim..(n + 3) * k_dim];
            let b3 = &b[(n + 3) * k_dim..(n + 4) * k_dim];

            let (mut c00, mut c01, mut c02, mut c03) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut c10, mut c11, mut c12, mut c13) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut c20, mut c21, mut c22, mut c23) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut c30, mut c31, mut c32, mut c33) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

            for k in 0..k_dim {
                let va0 = a0[k];
                let va1 = a1[k];
                let va2 = a2[k];
                let va3 = a3[k];
                let vb0 = b0[k];
                let vb1 = b1[k];
                let vb2 = b2[k];
                let vb3 = b3[k];
                c00 += va0 * vb0;
                c01 += va0 * vb1;
                c02 += va0 * vb2;
                c03 += va0 * vb3;
                c10 += va1 * vb0;
                c11 += va1 * vb1;
                c12 += va1 * vb2;
                c13 += va1 * vb3;
                c20 += va2 * vb0;
                c21 += va2 * vb1;
                c22 += va2 * vb2;
                c23 += va2 * vb3;
                c30 += va3 * vb0;
                c31 += va3 * vb1;
                c32 += va3 * vb2;
                c33 += va3 * vb3;
            }
            let (d0, d1, d2, d3) = match bias {
                Some(bs) => (bs[n], bs[n + 1], bs[n + 2], bs[n + 3]),
                None => (0.0, 0.0, 0.0, 0.0),
            };
            let o0 = m * n_cols + n;
            out[o0] = c00 + d0;
            out[o0 + 1] = c01 + d1;
            out[o0 + 2] = c02 + d2;
            out[o0 + 3] = c03 + d3;
            let o1 = (m + 1) * n_cols + n;
            out[o1] = c10 + d0;
            out[o1 + 1] = c11 + d1;
            out[o1 + 2] = c12 + d2;
            out[o1 + 3] = c13 + d3;
            let o2 = (m + 2) * n_cols + n;
            out[o2] = c20 + d0;
            out[o2 + 1] = c21 + d1;
            out[o2 + 2] = c22 + d2;
            out[o2 + 3] = c23 + d3;
            let o3 = (m + 3) * n_cols + n;
            out[o3] = c30 + d0;
            out[o3 + 1] = c31 + d1;
            out[o3 + 2] = c32 + d2;
            out[o3 + 3] = c33 + d3;
        }
        for n in n4..n_cols {
            let bn = &b[n * k_dim..(n + 1) * k_dim];
            let dn = bias.map_or(0.0, |bs| bs[n]);
            out[m * n_cols + n] = dot(a0, bn) + dn;
            out[(m + 1) * n_cols + n] = dot(a1, bn) + dn;
            out[(m + 2) * n_cols + n] = dot(a2, bn) + dn;
            out[(m + 3) * n_cols + n] = dot(a3, bn) + dn;
        }
    }
    for m in m4..m_rows {
        let am = &a[m * k_dim..(m + 1) * k_dim];
        for n in 0..n_cols {
            let bn = &b[n * k_dim..(n + 1) * k_dim];
            let dn = bias.map_or(0.0, |bs| bs[n]);
            out[m * n_cols + n] = dot(am, bn) + dn;
        }
    }
}

/// Computes `out[m, n] = bias[n] + sum_k a[m, k] * b[k, n]` with contiguous inner `n` FMA
/// across 4 rows of `a` at once so LLVM auto-vectorizes cleanly into SIMD FMAs.
fn matmul_nn_bias(
    a: &[f32],
    b: &[f32],
    bias: Option<&[f32]>,
    m_rows: usize,
    n_cols: usize,
    k_dim: usize,
    out: &mut [f32],
) {
    let m4 = (m_rows / 4) * 4;
    for m in (0..m4).step_by(4) {
        let a0 = &a[m * k_dim..(m + 1) * k_dim];
        let a1 = &a[(m + 1) * k_dim..(m + 2) * k_dim];
        let a2 = &a[(m + 2) * k_dim..(m + 3) * k_dim];
        let a3 = &a[(m + 3) * k_dim..(m + 4) * k_dim];
        let (o0, rest) = out[m * n_cols..(m + 4) * n_cols].split_at_mut(n_cols);
        let (o1, rest) = rest.split_at_mut(n_cols);
        let (o2, o3) = rest.split_at_mut(n_cols);
        if let Some(bs) = bias {
            o0.copy_from_slice(bs);
            o1.copy_from_slice(bs);
            o2.copy_from_slice(bs);
            o3.copy_from_slice(bs);
        } else {
            o0.fill(0.0);
            o1.fill(0.0);
            o2.fill(0.0);
            o3.fill(0.0);
        }
        for k in 0..k_dim {
            let va0 = a0[k];
            let va1 = a1[k];
            let va2 = a2[k];
            let va3 = a3[k];
            let brow = &b[k * n_cols..(k + 1) * n_cols];
            for n in 0..n_cols {
                let bv = brow[n];
                o0[n] += va0 * bv;
                o1[n] += va1 * bv;
                o2[n] += va2 * bv;
                o3[n] += va3 * bv;
            }
        }
    }
    for m in m4..m_rows {
        let am = &a[m * k_dim..(m + 1) * k_dim];
        let om = &mut out[m * n_cols..(m + 1) * n_cols];
        if let Some(bs) = bias {
            om.copy_from_slice(bs);
        } else {
            om.fill(0.0);
        }
        for k in 0..k_dim {
            let va = am[k];
            let brow = &b[k * n_cols..(k + 1) * n_cols];
            for n in 0..n_cols {
                om[n] += va * brow[n];
            }
        }
    }
}

fn transpose_conv_oihw_to_khio(w: &[f32], out_c: usize, in_c: usize) -> Vec<f32> {
    let mut dst = vec![0.0f32; 9 * in_c * out_c];
    for oc in 0..out_c {
        for ic in 0..in_c {
            for kh in 0..3 {
                for kw in 0..3 {
                    let src_idx = ((oc * in_c + ic) * 3 + kh) * 3 + kw;
                    let k_idx = (kh * 3 + kw) * in_c + ic;
                    dst[k_idx * out_c + oc] = w[src_idx];
                }
            }
        }
    }
    dst
}

fn im2col_3x3_nhwc(x: &[f32], h: usize, w: usize, c: usize, col: &mut [f32]) {
    let stride = 9 * c;
    col.fill(0.0);
    for y in 0..h {
        for x_pos in 0..w {
            let t = y * w + x_pos;
            let dst_base = t * stride;
            for kh in 0..3usize {
                let iy = y as isize + kh as isize - 1;
                if iy < 0 || iy >= h as isize {
                    continue;
                }
                for kw in 0..3usize {
                    let ix = x_pos as isize + kw as isize - 1;
                    if ix < 0 || ix >= w as isize {
                        continue;
                    }
                    let src_t = (iy as usize) * w + (ix as usize);
                    let src = &x[src_t * c..(src_t + 1) * c];
                    let slot = (kh * 3 + kw) * c;
                    col[dst_base + slot..dst_base + slot + c].copy_from_slice(src);
                }
            }
        }
    }
}

fn rms_norm_silu_nhwc(x: &[f32], w: &[f32], mask: &[f32], hw: usize, c: usize, out: &mut [f32]) {
    let inv_c = 1.0 / (c as f32);
    for t in 0..hw {
        let m = mask[t];
        let dst = &mut out[t * c..(t + 1) * c];
        if m <= 0.0 {
            dst.fill(0.0);
            continue;
        }
        let src = &x[t * c..(t + 1) * c];
        let mut sq = 0.0f32;
        for &v in src {
            sq += v * v;
        }
        let rsqrt = 1.0 / (sq * inv_c + 1e-6).sqrt();
        for k in 0..c {
            dst[k] = silu(src[k] * rsqrt * w[k] * m);
        }
    }
}

fn masked_pool_nhwc(x: &[f32], mask: &[f32], area: f32, hw: usize, c: usize, out: &mut [f32]) {
    let (mean, rest) = out.split_at_mut(c);
    let (scaled, mx) = rest.split_at_mut(c);
    mean.fill(0.0);
    mx.fill(f32::NEG_INFINITY);
    for t in 0..hw {
        let m = mask[t];
        if m <= 0.0 {
            continue;
        }
        let row = &x[t * c..(t + 1) * c];
        for k in 0..c {
            mean[k] += row[k] * m;
            if row[k] > mx[k] {
                mx[k] = row[k];
            }
        }
    }
    let inv_area = 1.0 / area;
    let size_scale = (area.sqrt() - 30.0) / 10.0;
    for k in 0..c {
        let mn = mean[k] * inv_area;
        mean[k] = mn;
        scaled[k] = mn * size_scale;
        if !mx[k].is_finite() {
            mx[k] = 0.0;
        }
    }
}

/// Decodes IEEE-754 binary16 (fp16) to f32 without external crates.
#[inline]
fn f16_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits >> 15) << 31;
    let exp = u32::from((bits >> 10) & 0x1F);
    let frac = u32::from(bits & 0x03FF);
    let f32_bits = if exp == 0 {
        if frac == 0 {
            sign
        } else {
            // Subnormal fp16 -> normal f32
            let mut f = frac;
            let mut e = 127u32 - 14;
            while (f & 0x0400) == 0 {
                f <<= 1;
                e -= 1;
            }
            f &= 0x03FF;
            sign | (e << 23) | (f << 13)
        }
    } else if exp == 0x1F {
        sign | (0xFF << 23) | (frac << 13)
    } else {
        sign | ((exp + 112) << 23) | (frac << 13)
    };
    f32::from_bits(f32_bits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn f16_decode_edge_cases() {
        assert_eq!(f16_to_f32(0x0000), 0.0);
        assert_eq!(f16_to_f32(0x3C00), 1.0);
        assert_eq!(f16_to_f32(0xBC00), -1.0);
        assert_eq!(f16_to_f32(0x4000), 2.0);
        assert!((f16_to_f32(0x3555) - 0.33325195).abs() < 1e-6);
        assert!((f16_to_f32(0x0001) - 5.960_464_5e-8).abs() < 1e-12);
    }

    #[test]
    fn policy_v5_rust_matches_pytorch_fixture() {
        let model_path = Path::new("../Assets/rl_models/archipelago_v5.v5bin");
        let fixture_path = Path::new(
            "/home/ra141/.gemini/antigravity-cli/brain/4f4c4964-d6b9-4598-902d-78f4a6cdd7f6/scratch/v5_parity_fixture.json",
        );
        if !model_path.exists() || !fixture_path.exists() {
            return;
        }
        let bytes = std::fs::read(model_path).expect("read v5bin");
        let net = PolicyV5Model::from_bytes(&bytes).expect("parse v5bin");

        #[derive(Deserialize)]
        struct Case {
            height: usize,
            width: usize,
            cat: Vec<u8>,
            num: Vec<u8>,
            globals: Vec<f32>,
            action_ints: Vec<i16>,
            action_floats: Vec<f32>,
            num_actions: usize,
            expected_logits: Vec<f32>,
            expected_value: f32,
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
        let res = net.eval_batch(&obs, 4);
        for (idx, (c, r)) in cases.iter().zip(&res).enumerate() {
            let val_err = (r.value - c.expected_value).abs();
            let max_l_err = r
                .logits
                .iter()
                .zip(&c.expected_logits)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            let arg_r = r
                .logits
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            let arg_e = c
                .expected_logits
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            assert!(
                val_err < 2e-3,
                "case {idx}: value err {val_err} ({} vs {})",
                r.value,
                c.expected_value
            );
            assert!(
                max_l_err < 2.5e-2,
                "case {idx}: max logit err {max_l_err}"
            );
            assert_eq!(arg_r, arg_e, "case {idx}: argmax mismatch {arg_r} vs {arg_e}");
        }
    }
}
