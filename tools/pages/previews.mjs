// node tools/pages/previews.mjs <staged Pages directory>
// Render only the products advertised by the site, using the staged catalogue
// and the same WASM cameras and finishes as the interactive viewer.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';

const sharp = createRequire(import.meta.url)('sharp');
const root = process.argv[2];
assert(root, 'Missing Pages directory');
const html = readFileSync(join(root, 'index.html'), 'utf8');
const targets = new Set(
  Array.from(html.matchAll(/\bsrc=["']\.\/media\/catalog\/([a-z0-9-]+)\.webp(?:\?[^"']*)?["']/g), (m) => m[1])
);
assert(targets.size, 'No catalogue previews found in index.html');

const packet = gunzipSync(readFileSync(join(root, 'catalog/models.dat')), { maxOutputLength: 8_000_000 });
const header = packet.indexOf(10);
assert(header > 0 && header <= 300_000, 'Invalid catalogue header');
const rows = JSON.parse(packet.subarray(0, header).toString('utf8'));
const models = new Map();
let offset = header + 1;
for (const row of rows) {
  assert(Number.isInteger(row.bytes) && row.bytes >= 0 && row.bytes <= 65536, row.id);
  assert(!models.has(row.id), 'Duplicate model: ' + row.id);
  models.set(row.id, { ...row, data: packet.subarray(offset, offset + row.bytes) });
  offset += row.bytes;
}
assert.equal(offset, packet.length, 'Catalogue size mismatch');

const module = new WebAssembly.Module(readFileSync(join(root, 'model.wasm')));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const wasm = new WebAssembly.Instance(module).exports;
function pixels(ptr, size, id) {
  assert(ptr, 'Failed to render ' + id);
  // Copy out of WASM before the next frame can overwrite or detach the buffer.
  return Buffer.from(new Uint8Array(wasm.memory.buffer, ptr, size * size * 4));
}

function preview({ id, data, paint, camera }, size) {
  const input = wasm.input();
  new Uint8Array(wasm.memory.buffer, input, data.length).set(data);
  assert.equal(wasm.parse(data.length), 0, 'Invalid preview model: ' + id);
  return pixels(wasm.model_frame(paint, 0xffffff, size, camera[0], camera[1]), size, id);
}

function airPods(id, size, max) {
  const draw = (bg) =>
    pixels(wasm.base_frame(max ? 0 : 1, max ? 5 : 0, bg, size, max ? -300 : -230, 20, -1), size, id);
  // Recover antialiased edge coverage for the transparent foreground on the
  // changing colour of the noise-control demo.
  const rgba = draw(0);
  const white = draw(0xffffff);
  for (let i = 0; i < rgba.length; i += 4) {
    const alpha = 255 - white[i] + rgba[i];
    rgba[i + 3] = alpha;
    if (alpha > 0 && alpha < 255) {
      for (let k = i; k < i + 3; k++) rgba[k] = Math.min(255, Math.round((rgba[k] * 255) / alpha));
    }
  }
  return rgba;
}

for (const id of targets) {
  const max = id === 'apple-airpods-max';
  const apple = max || id === 'apple-airpods-pro';
  const size = max ? 500 : 360;
  const row = models.get(id);
  assert(apple || row?.data.length, 'Remove or replace missing preview in index.html: ' + id);
  const rgba = apple ? airPods(id, size, max) : preview(row, size);
  const image = await sharp(rgba, { raw: { width: size, height: size, channels: 4 } })
    .webp({ quality: apple ? 89 : 91, effort: 6 })
    .toBuffer();
  writeFileSync(join(root, 'media/catalog', id + '.webp'), image);
  console.log(id, image.length, 'bytes');
}
