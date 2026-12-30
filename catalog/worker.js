// The full-size preview and the thumbnail strip share one WASM instance.
// Only the main thread sees a locally typed output name.
let renderer;
let active = null;
self.onmessage = ({ data: job }) => {
  if (job.module) {
    renderer = new WebAssembly.Instance(job.module).exports;
    return;
  }
  try {
    const { data, key, paint, ms, background, edge, yaw, tilt } = job;
    if (active !== key) {
      if (!data || data.length > 65536) throw Error('model length');
      const ptr = renderer.input();
      new Uint8Array(renderer.memory.buffer, ptr, data.length).set(data);
      active = null;
      if (renderer.parse(data.length)) throw Error('invalid model');
      active = key;
    }
    const address =
      ms == null ? renderer.model_frame(paint, background, edge, yaw, tilt) : renderer.frame(paint, ms, background);
    if (!address) throw Error('invalid frame');
    const pixels = new Uint8ClampedArray(renderer.memory.buffer, address, edge * edge * 4).slice();
    self.postMessage({ pixels }, [pixels.buffer]);
  } catch (error) {
    self.postMessage({ error: String(error) });
  }
};
