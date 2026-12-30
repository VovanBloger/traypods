// One model frame in flight. The main thread hands the same buffer back
// after painting it on every visible card.
"use strict";
let renderer;
self.onmessage = ({data}) => {
  if (data.module) {
    renderer = new WebAssembly.Instance(data.module, {}).exports;
    return;
  }
  const {id, time, background, edge, yaw, version} = data;
  const start = performance.now();
  const address = renderer.device_frame(id, time, background, edge, yaw);
  if (!address) throw Error("Invalid gallery frame");
  const size = edge * edge * 4;
  const pixels = data.pixels?.length === size ? data.pixels : new Uint8ClampedArray(size);
  pixels.set(new Uint8Array(renderer.memory.buffer, address, size));
  self.postMessage({pixels, edge, version, cost:performance.now()-start}, [pixels.buffer]);
};
