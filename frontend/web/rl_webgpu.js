// WebGPU / WASM inference bridge for PolicyV5 (`archipelago_v5.onnx`) in Godot 4 Web exports.
// Loaded via `export_presets.cfg` `html/head_include` alongside `ort.webgpu.min.js` (CDN).
//
// Godot talks to `window.AokRlWeb` synchronously from GDScript (`JavaScriptBridge`) using compact
// base64-encoded binary packets (`~20-40 KB` in, `~14 KB` out) so WebGPU `session.run()` executes
// asynchronously without blocking the browser main thread or requiring COOP/COEP headers.
(function () {
  "use strict";

  const state = {
    session: null,
    initPromise: null,
    modelUrl: null,
    provider: "none",
    recommendedK: 4,
    ready: false,
    error: null,
    busy: false,
    completed: null, // { batchId: number, logitsB64: string, valuesB64: string }
  };

  function b64ToBytes(b64) {
    const bin = atob(b64);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) {
      out[i] = bin.charCodeAt(i);
    }
    return out;
  }

  function bytesToB64(u8) {
    let bin = "";
    const chunk = 0x8000;
    for (let i = 0; i < u8.length; i += chunk) {
      bin += String.fromCharCode.apply(null, u8.subarray(i, i + chunk));
    }
    return btoa(bin);
  }

  async function initInternal(modelUrl) {
    if (typeof window.ort === "undefined") {
      throw new Error("onnxruntime-web (ort) failed to load from CDN");
    }
    const ort = window.ort;
    // Single-threaded WASM fallback so GitHub Pages works without COOP/COEP headers.
    if (ort.env && ort.env.wasm) {
      ort.env.wasm.numThreads = 1;
      ort.env.wasm.simd = true;
    }

    const hasWebGpu = typeof navigator !== "undefined" && !!navigator.gpu;
    const attempts = hasWebGpu ? [["webgpu"], ["wasm"]] : [["wasm"]];
    let lastErr = null;
    for (const ep of attempts) {
      try {
        const sess = await ort.InferenceSession.create(modelUrl, {
          executionProviders: ep,
          graphOptimizationLevel: "all",
        });
        state.session = sess;
        state.provider = ep[0];
        state.recommendedK = ep[0] === "webgpu" ? 24 : 4;
        state.ready = true;
        state.error = null;
        console.log(
          `[AokRlWeb] initialized provider=${state.provider} (recommended K=${state.recommendedK}) from ${modelUrl}`
        );
        return;
      } catch (err) {
        console.warn(`[AokRlWeb] provider ${ep[0]} failed:`, err);
        lastErr = err;
      }
    }
    throw lastErr || new Error("No ONNX Runtime Web execution provider succeeded");
  }

  function init(modelUrl) {
    if (state.ready && state.modelUrl === modelUrl) {
      return;
    }
    if (state.initPromise && state.modelUrl === modelUrl) {
      return;
    }
    state.modelUrl = modelUrl;
    state.ready = false;
    state.error = null;
    state.initPromise = initInternal(modelUrl).catch((err) => {
      state.error = String(err && err.message ? err.message : err);
      console.error("[AokRlWeb] init failed:", state.error);
    });
  }

  function statusJson() {
    return JSON.stringify({
      ready: state.ready,
      provider: state.provider,
      recommended_k: state.recommendedK,
      busy: state.busy,
      error: state.error,
    });
  }

  function evalPackedBatchB64(b64) {
    if (!state.ready || !state.session || state.busy) {
      return false;
    }
    state.busy = true;
    state.completed = null;

    const bytes = b64ToBytes(b64);
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    // 40-byte header: u64 batch_id (read as two u32s), followed by eight u32s
    const bidLo = dv.getUint32(0, true);
    const bidHi = dv.getUint32(4, true);
    const batchId = bidHi * 4294967296 + bidLo;
    const B = dv.getUint32(8, true);
    const H = dv.getUint32(12, true);
    const W = dv.getUint32(16, true);
    const A = dv.getUint32(20, true);
    const numPlanes = dv.getUint32(24, true);
    const globalsDim = dv.getUint32(28, true);
    const actIntsDim = dv.getUint32(32, true);
    const actFloatsDim = dv.getUint32(36, true);

    const hw = H * W;
    let off = 40;
    const catLen = B * 4 * hw;
    const numLen = B * numPlanes * hw;

    const catI32 = new Int32Array(catLen);
    for (let i = 0; i < catLen; i++) {
      catI32[i] = bytes[off + i];
    }
    off += catLen;

    const numF32 = new Float32Array(numLen);
    for (let i = 0; i < numLen; i++) {
      numF32[i] = bytes[off + i];
    }
    off += numLen;

    const pad = (4 - (off % 4)) % 4;
    off += pad;

    const gLen = B * globalsDim;
    const aiLen = B * A * actIntsDim;
    const afLen = B * A * actFloatsDim;
    const amLen = B * A;

    const globalsF32 = new Float32Array(bytes.buffer, bytes.byteOffset + off, gLen).slice();
    off += gLen * 4;
    const actIntsI32 = new Int32Array(bytes.buffer, bytes.byteOffset + off, aiLen).slice();
    off += aiLen * 4;
    const actFloatsF32 = new Float32Array(bytes.buffer, bytes.byteOffset + off, afLen).slice();
    off += afLen * 4;
    const actMaskF32 = new Float32Array(bytes.buffer, bytes.byteOffset + off, amLen).slice();

    const ort = window.ort;
    const feeds = {
      cat: new ort.Tensor("int32", catI32, [B, 4, H, W]),
      num: new ort.Tensor("float32", numF32, [B, numPlanes, H, W]),
      globals: new ort.Tensor("float32", globalsF32, [B, globalsDim]),
      action_ints: new ort.Tensor("int32", actIntsI32, [B, A, actIntsDim]),
      action_floats: new ort.Tensor("float32", actFloatsF32, [B, A, actFloatsDim]),
      action_mask: new ort.Tensor("float32", actMaskF32, [B, A]),
    };

    state.session
      .run(feeds)
      .then((res) => {
        const logitsF32 = Float32Array.from(res.logits.data);
        const valuesF32 = Float32Array.from(res.value.data);
        const logitsU8 = new Uint8Array(logitsF32.buffer, logitsF32.byteOffset, logitsF32.byteLength);
        const valuesU8 = new Uint8Array(valuesF32.buffer, valuesF32.byteOffset, valuesF32.byteLength);
        state.completed = {
          batchId,
          logitsB64: bytesToB64(logitsU8),
          valuesB64: bytesToB64(valuesU8),
        };
        state.busy = false;
      })
      .catch((err) => {
        state.error = String(err && err.message ? err.message : err);
        state.busy = false;
        console.error("[AokRlWeb] evalBatch failed:", state.error);
      });
    return true;
  }

  function takeCompletedJson() {
    if (!state.completed) {
      return "";
    }
    const payload = state.completed;
    state.completed = null;
    return JSON.stringify(payload);
  }

  window.AokRlWeb = {
    init,
    statusJson,
    evalPackedBatchB64,
    takeCompletedJson,
  };
})();
