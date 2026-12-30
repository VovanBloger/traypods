// Validate the same input and renderer the public catalogue uses.
// Run after generation. Uses no Web APIs apart from the bundled WASM runtime.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';

const [folder, wasm] = process.argv.slice(2);
const code = await WebAssembly.compile(readFileSync(wasm));
assert.deepEqual(WebAssembly.Module.imports(code), []);
const engine = (await WebAssembly.instantiate(code)).exports;
const load = (file) => {
  const ptr = engine.input();
  assert(file.length <= 65536);
  new Uint8Array(engine.memory.buffer, ptr, file.length).set(file);
  return engine.parse(file.length);
};
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');
const index = JSON.parse(readFileSync(join(folder, 'index.json')));
let frames = 0,
  colors = 0,
  min = 128;
const ids = new Set(),
  unique = new Set();
const edge = 128;
function inspect(row, color, yaw, tilt, background) {
  const at = engine.model_frame(color, background, edge, yaw, tilt);
  assert(at, row.id);
  const a = new Uint32Array(engine.memory.buffer, at, edge * edge);
  const empty = (0xff000000 | (background & 0xff00) | ((background & 255) << 16) | (background >> 16)) >>> 0;
  let count = 0,
    margin = edge;
  for (let i = 0; i < a.length; i++) {
    if (a[i] === empty) continue;
    const x = i % edge,
      y = Math.floor(i / edge);
    count++;
    margin = Math.min(margin, x, y, edge - 1 - x, edge - 1 - y);
  }
  const desc = [row.id, color, yaw, tilt, count, margin].join(' ');
  assert(count > (edge * edge) / 140, desc);
  assert(margin > 0, desc);
  min = Math.min(min, margin);
  frames++;
  return digest(a);
}
// A skewed button can remain attached at one end but show a gap at the other.
// At these side views a horizontal row across the bottom rim must be continuous.
function rimGaps(color, yaw, pitch) {
  const w = 512;
  // Chroma key outside the Sony palette, including the shaded black finish.
  const at = engine.model_frame(color, 0x00ff00, w, yaw, pitch);
  assert(at);
  const pixels = new Uint32Array(engine.memory.buffer, at, w * w);
  const x0 = yaw > 0 ? 300 : 86;
  const x1 = yaw > 0 ? 426 : 212;
  let gaps = 0,
    filled = 0;
  for (let y = 357; y < 451; ++y) {
    let runs = 0;
    for (let x = x0; x < x1; ++x) {
      const p = y * w + x;
      if (pixels[p] !== pixels[0] && (x === x0 || pixels[p - 1] === pixels[0])) ++runs;
    }
    if (runs) ++filled;
    if (runs > 1) ++gaps;
  }
  assert(filled > 40, 'expected the Sony rim in view');
  return gaps;
}
for (const row of index.devices) {
  assert.match(row.id, /^[a-z0-9]+(-[a-z0-9]+)*$/);
  assert(!ids.has(row.id));
  ids.add(row.id);
  const file = readFileSync(join(folder, 'models', row.id + '.traypods'));
  assert.equal(digest(file), row.sha256);
  assert.equal(file.length, row.bytes);
  assert.equal(load(file), 0, row.id);
  const h = file.readUInt16LE(4) + 6;
  const yaw = file.readInt16LE(h),
    pitch = file.readInt16LE(h + 2);
  const n = file[h + 8];
  if (/^sony-wh-1000xm[456]$/.test(row.id)) {
    for (let color = 0; color < n; color++) {
      for (const [angle, tilt] of [[1125, 28], [1090, 33], [-1560, 39]]) {
        const gaps = rimGaps(color, angle, tilt);
        // Allow one rasterized row where the two separate keys meet the rim.
        assert(gaps <= 1, `${row.id} finish ${color} at ${angle}/${tilt} has ${gaps} split rows`);
        frames++;
      }
    }
  }
  assert(!engine.model_frame(n, 0, edge, yaw, pitch));
  assert(!engine.model_frame(0, 0, 769, 0, 0));
  assert(!engine.model_frame(0, 0, 15, 0, 0));
  assert(!engine.model_frame(0, 0, edge, 6285, 0));
  assert(!engine.model_frame(0, 0, edge, 0, -1101));
  for (let j = 0; j < 16; j++) {
    const t = (2 * Math.PI * j) / 16;
    inspect(
      row,
      j % n,
      Math.round((t - Math.PI) * 1000),
      Math.round(950 * Math.sin(2 * t)),
      j % 2 ? 0x202126 : 0xffffff
    );
  }
  const prints = new Set();
  for (let k = 0; k < n; k++) {
    const key = inspect(row, k, yaw, pitch, 0xffffff);
    assert(!prints.has(key), 'identical finishes ' + row.id);
    prints.add(key);
    unique.add(key);
    inspect(row, k, yaw, pitch, 0x202126);
    colors++;
  }
  // A personalized download changes only the UTF-8 header.
  const local = Buffer.from('local Test USB Output\n');
  const edited = Buffer.concat([file.subarray(0, h), local, file.subarray(h)]);
  edited.writeUInt16LE(h - 6 + local.length, 4);
  assert.equal(load(edited), 0);
  assert(prints.has(inspect(row, 0, yaw, pitch, 0xffffff)));
  assert.notEqual(load(edited.subarray(0, edited.length - 1)), 0);
  assert.equal(engine.model_frame(0, 0, edge, 0, 0), 0);
  if (ids.size % 20 === 0) console.log(ids.size, frames, 'frames');
}
console.log({ files: ids.size, colors, unique: unique.size, frames, minMargin: min });
