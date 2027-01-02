// Produce a static, compressed gallery and optionally a self-contained file
// that works via file:// without a server. No network access during this build.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { catalogue } from './catalogue.mjs';

const [data, offline] = process.argv.slice(2);
const root = fileURLToPath(new URL('../../', import.meta.url));
const web = join(root, 'catalog');
const read = (file) => readFileSync(join(web, file), 'utf8').replaceAll('\r\n', '\n');
const digest = (b) => createHash('sha256').update(b).digest('hex');
const index = JSON.parse(readFileSync(join(data, 'index.json')));
const sources = JSON.parse(readFileSync(new URL('./sources.json', import.meta.url)));
const module = await WebAssembly.compile(readFileSync(join(root, 'model.wasm')));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const core = (await WebAssembly.instantiate(module)).exports;
assert.equal(typeof core.model_frame, 'function');
assert.equal(typeof core.base_frame, 'function');
const buffers = [];
let total = 0;
const rows = index.devices.map(({ id, category, bind, names, bytes, sha256 }) => {
  assert.match(id, /^[a-z0-9]+(-[a-z0-9]+)*$/);
  const b = readFileSync(join(data, 'models', id + '.traypods'));
  assert.equal(b.length, bytes);
  assert.equal(digest(b), sha256);
  assert.equal(b.subarray(0, 4).toString(), 'TPD2');
  const address = core.input();
  assert(bytes <= 65536);
  new Uint8Array(core.memory.buffer, address, bytes).set(b);
  assert.equal(core.parse(bytes), 0, id);
  const h = b.readUInt16LE(4) + 6;
  const header = b.subarray(6, h).toString('utf8').split('\n');
  assert(!header.some((l) => l.startsWith('local ')));
  const colors = header
    .filter((l) => l.startsWith('color '))
    .map((line) => {
      let [, a, b, c, d, ...title] = line.split(' ');
      assert([a, b, c, d].every((s) => /^[a-f0-9]{6}$/i.test(s)));
      return [title.join(' '), a, b, c, d];
    });
  assert.equal(colors.length, b[h + 8]);
  const source = new URL(sources[id]);
  assert(source.protocol === 'https:' && !source.username && !source.password && !source.search);
  buffers.push(b);
  total += bytes;
  const paint = catalogue[id][3] ?? 0;
  assert(paint < colors.length);
  const camera = [0, 2, 6].map((k) => b.readInt16LE(h + k));
  return { id, names, category, bind, bytes, colors, paint, camera, source: source.href };
});
assert.deepEqual(
  Object.keys(sources).sort(),
  rows.map((r) => r.id)
);
const head = Buffer.from(JSON.stringify(rows) + '\n');
const packet = gzipSync(Buffer.concat([head, ...buffers]), { level: 9 });
mkdirSync(web, { recursive: true });
writeFileSync(join(web, 'models.dat'), packet);
console.log(rows.length, 'models', total, 'bytes, catalogue', packet.length, 'bytes', digest(packet));
if (offline) {
  const b64 = (path) => readFileSync(join(root, path)).toString('base64');
  const script = read('app.js');
  const worker = read('worker.js');
  const css = read('ui.css').replace(
    /\.\.\/fonts\/(onest-[a-z]+\.woff2)/g,
    (_, n) => 'data:font/woff2;base64,' + b64('fonts/' + n)
  );
  const page = read('index.html')
    .replace(/<link[^>]+rel="preload"[^>]*>\s*/g, '')
    .replace(/<link[^>]+rel="stylesheet"[^>]*>/, () => '<style>' + css + '</style>')
    .replaceAll('../traypods.svg', 'data:image/svg+xml;base64,' + b64('traypods.svg'))
    .replaceAll('href="../"', 'href="https://vovanbloger.github.io/traypods/"')
    .replaceAll('href="../#models"', 'href="https://vovanbloger.github.io/traypods/#models"')
    .replace(/<script[^>]+src="\.\/app.js[^>]*><\/script>/, '')
    .replace(
      "script-src 'self'",
      "script-src 'sha256-" + createHash('sha256').update(script).digest('base64') + "'"
    )
    .replace("connect-src 'self'", "connect-src 'none'")
    .replace(
      '</body>',
      () =>
        '<div hidden id="package">' +
        packet.toString('base64') +
        '</div>' +
        '<div hidden id="example">' +
        b64('models/defender-aurora-s30.traypods') +
        '</div>' +
        '<div hidden id="engine">' +
        b64('model.wasm') +
        '</div>' +
        '<div hidden id="runner">' +
        Buffer.from(worker).toString('base64') +
        '</div>' +
        '<script>' +
        script +
        '</script></body>'
    );
  assert(!/<\/script/i.test(script));
  const license = ['LICENSE', 'fonts/OFL.txt'].map((n) => readFileSync(join(root, n), 'utf8')).join('\n');
  mkdirSync(dirname(offline), { recursive: true });
  writeFileSync(offline, page + '\n<!--\n' + license.replaceAll('--', '—') + '\n-->\n');
}
