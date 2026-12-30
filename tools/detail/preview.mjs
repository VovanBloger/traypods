import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import path from 'node:path';
import { deflateSync } from 'node:zlib';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { studio } from './loft.mjs';
import { withSwatches } from './palettes.mjs';
import { catalogue } from './catalogue.mjs';
const [root, target, wasm, proof, filter = '.', opts = ''] = process.argv.slice(2);
const be = (x) => {
  let a = Buffer.alloc(4);
  a.writeUInt32BE(x);
  return a;
};
function crc32(b) {
  let c = -1;
  for (let x of b) {
    c ^= x;
    for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
  }
  return ~c >>> 0;
}
function chunk(id, bytes) {
  const b = Buffer.concat([Buffer.from(id), bytes]);
  return Buffer.concat([be(bytes.length), b, be(crc32(b))]);
}
function save(name, w, h, buf) {
  const data = Buffer.alloc(h * (w * 4 + 1));
  for (let y = 0; y < h; y++) buf.copy(data, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  writeFileSync(
    path.join(proof, name + '.png'),
    Buffer.concat([
      Buffer.from('89504e470d0a1a0a', 'hex'),
      chunk('IHDR', Buffer.concat([be(w), be(h), Buffer.from([8, 6, 0, 0, 0])])),
      chunk('IDAT', deflateSync(data)),
      chunk('IEND', Buffer.alloc(0)),
    ])
  );
}
const lib = await WebAssembly.compile(readFileSync(wasm));
assert.deepEqual(WebAssembly.Module.imports(lib), []);
const core = (await WebAssembly.instantiate(lib)).exports;
function init(file, id) {
  const p = core.input();
  new Uint8Array(core.memory.buffer, p, file.length).set(file);
  assert.equal(core.parse(file.length), 0, 'failed ' + id);
}
function paint(color, turn, tilt, bg, w) {
  const pos = core.model_frame(color, bg, w, Math.round(turn * 1000), Math.round(tilt * 1000));
  assert(pos);
  return Buffer.from(new Uint8Array(core.memory.buffer, pos, w * w * 4));
}
function strip(name, images, n, cols) {
  let w = n * cols,
    h = n * Math.ceil(images.length / cols);
  let buf = Buffer.alloc(w * h * 4, 255);
  images.forEach((data, i) => {
    let l = (i % cols) * n,
      t = Math.floor(i / cols) * n;
    for (let y = 0; y < n; y++) data.copy(buf, ((t + y) * w + l) * 4, y * n * 4, (y + 1) * n * 4);
  });
  save(name, w, h, buf);
}
let items = [];
for (let [id, setup] of Object.entries(catalogue)) {
  if (!new RegExp(filter).test(id)) continue;
  const local = fileURLToPath(new URL('./metadata/' + id + '.traypods', import.meta.url));
  const src = withSwatches(
    id,
    readFileSync(existsSync(local) ? local : path.join(root, 'models', id + '.traypods'))
  );
  const [camera, builder, arg] = setup;
  const model = studio(src, camera, !id.startsWith('marshall-major-'));
  builder(model, arg ?? id);
  const { file, vertices, parts, paints } = model.finish({ quick: opts.includes('q') });
  console.log(id, parts, 'parts', vertices, 'vertices', file.length, 'bytes', paints, 'colors');
  init(file, id);
  writeFileSync(path.join(target, id + '.traypods'), file);
  const sha256 = createHash('sha256').update(file).digest('hex');
  items.push({ id, camera, sha256, bytes: file.length, parts, vertices, paints });
  let [yaw, tilt] = camera;
  const light = 0xfafafa,
    dark = 0x202126;
  const variants = Array.from({ length: paints }, (_, i) => i);
  const ix = setup[3] ?? 0,
    jx = paints > 1 ? 1 : 0;
  if (!opts.includes('n')) {
    const n = opts.includes('l') ? 448 : 332;
    let row = [];
    for (let [k, turn, pitch, bg] of [
      [ix, yaw, tilt, light],
      [ix, 0, tilt, light],
      [ix, -1.5, tilt * 0.1, light],
      [0, -yaw, tilt, dark],
      [jx, yaw, tilt, dark],
      [ix, Math.PI + yaw, 0.26, dark],
    ])
      row.push(paint(k, turn, pitch, bg, n));
    strip(id, row, n, 3);
    strip(
      id + '-colors',
      variants.map((k) => paint(k, yaw, tilt, light, 216)),
      216,
      Math.min(4, paints)
    );
    let beforeAfter = [];
    for (let [k, bg] of [
      [0, dark],
      [ix || jx, light],
    ]) {
      for (let b of [src, file]) {
        init(b, id);
        beforeAfter.push(paint(k, yaw, tilt, bg, 270));
      }
    }
    strip(id + '-ab', beforeAfter, 270, 2);
  }
}
if (filter === '.') writeFileSync(path.join(target, 'sizes.json'), JSON.stringify(items, null, 2) + '\n');
