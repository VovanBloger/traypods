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
    const { data, key, base, paint, ms, background, edge, yaw, tilt } = job;
    if (base == null && active !== key) {
      if (!data || data.length > 65536) throw Error('model length');
      const ptr = renderer.input();
      new Uint8Array(renderer.memory.buffer, ptr, data.length).set(data);
      active = null;
      if (renderer.parse(data.length)) throw Error('invalid model');
      active = key;
    }
    const start = performance.now();
    const address = base != null
      ? renderer.base_frame(base, paint, background, edge, yaw, tilt, ms ?? -1)
      : ms == null
        ? renderer.model_frame(paint, background, edge, yaw, tilt)
        : renderer.frame(paint, ms, background);
    if (!address) throw Error('invalid frame');
    const length = edge * edge * 4;
    const pixels = job.pixels?.length === length ? job.pixels : new Uint8ClampedArray(length);
    pixels.set(new Uint8ClampedArray(renderer.memory.buffer, address, length));
    self.postMessage({ pixels, cost: performance.now() - start }, [pixels.buffer]);
  } catch (error) {
    self.postMessage({ error: String(error) });
  }
};
