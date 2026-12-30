// Share a single rendered frame between the visible cards. Keep canvas
// initialization and painting off the UI thread when supported.
"use strict";
let renderer, surfaces, contexts;
self.onmessage = ({data}) => {
  if (data.module) {
    surfaces = data.surfaces;
    contexts = [];
    renderer = new WebAssembly.Instance(data.module, {}).exports;
    return;
  }
  const {id, time, background, edge, yaw, version, visible} = data;
  const start = performance.now();
  const address = renderer.device_frame(id, time, background, edge, yaw);
  if (!address) throw Error("Invalid gallery frame");
  const size = edge * edge * 4;
  const frame = new Uint8ClampedArray(renderer.memory.buffer, address, size);
  let pixels = null;
  if (surfaces.length) {
    const image = new ImageData(frame, edge, edge);
    for (const [i,canvas] of surfaces.entries()) {
      if (!visible[i]) continue;
      const context = contexts[i] ||= canvas.getContext("2d", {alpha:false});
      if (canvas.width !== edge) canvas.width = canvas.height = edge;
      context.putImageData(image, 0, 0);
    }
  } else {
    // Only copy for browsers that cannot transfer the canvas to a worker.
    pixels = data.pixels?.length === size ? data.pixels : new Uint8ClampedArray(size);
    pixels.set(frame);
  }
  self.postMessage({pixels, visible, edge, version, cost:performance.now()-start},
    pixels ? [pixels.buffer] : []);
};
