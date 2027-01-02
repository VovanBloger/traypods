// Produce the public gallery and optionally an offline file. Never execute
// code from the data checkout or use its metadata as HTML or commands.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync, lstatSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { catalogue } from './catalogue.mjs';
import { baseModels } from './base.mjs';

const [data, offline] = process.argv.slice(2);
const root = process.env.TRAYPODS_SITE_DIR || fileURLToPath(new URL('../../', import.meta.url));
const web = join(root, 'catalog');
const read = (file) => readFileSync(join(web, file), 'utf8').replaceAll('\r\n', '\n');
const digest = (b) => createHash('sha256').update(b).digest('hex');
const sources = JSON.parse(readFileSync(new URL('./sources.json', import.meta.url)));
const module = await WebAssembly.compile(readFileSync(join(root, 'model.wasm')));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const core = (await WebAssembly.instantiate(module)).exports;
assert.equal(typeof core.model_frame, 'function');
assert.equal(typeof core.base_frame, 'function');

function regular(path, limit) {
  const info = lstatSync(path);
  assert(info.isFile() && info.size > 0 && info.size <= limit, 'Unexpected file or size: ' + path);
  return readFileSync(path);
}

const decoder = new TextDecoder('utf-8', { fatal: true });
function inspect(b, id, binary) {
  const address = core.input();
  new Uint8Array(core.memory.buffer, address, b.length).set(b);
  assert.equal(core.parse(b.length), 0, id);
  const end = binary ? b.readUInt16LE(4) + 6 : b.length;
  const header = decoder.decode(b.subarray(binary ? 6 : 0, end)).split('\n').map((l) => l.trim());
  assert(!header.some((l) => /^local\s/.test(l)), 'Private device name: ' + id);
  const names = header.filter((l) => /^(name|match) /.test(l)).map((l) => l.slice(l.indexOf(' ') + 1).trim());
  const colors = header.filter((l) => l.startsWith('color ')).map((line) => {
    const [, a, b, c, d, ...title] = line.split(/ +/);
    assert([a, b, c, d].every((s) => /^[a-f0-9]{6}$/i.test(s)));
    return [title.join(' '), a, b, c, d];
  });
  assert(colors.length > 0 && colors.length <= 12);
  if (binary) assert.equal(colors.length, b[end + 8]);
  const camera = binary ? [0, 2, 6].map((k) => b.readInt16LE(end + k)) : [-320, 105, 840];
  assert(Math.abs(camera[0]) <= 6284 && Math.abs(camera[1]) <= 1100);
  const category = header.some((l) => l.startsWith('phones ')) ? 'headphones'
    : header.some((l) => l.startsWith('buds ')) ? 'earbuds' : 'desktop';
  return { names, colors, camera, category };
}

const gh = 'https://github.com/VovanBloger/traypods/blob/';
const rows = [];
const buffers = [];
const base = baseModels();
const ids = new Set(base.map((item) => item.id));
const valid = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const categories = ['headphones', 'gaming', 'earbuds', 'smart', 'portable', 'desktop', 'microphone'];
const index = JSON.parse(decoder.decode(regular(join(data, 'index.json'), 512000)));
assert.equal(index.version, 2);
assert(Array.isArray(index.devices) && index.devices.length > 0 && index.devices.length <= 256);
const folder = join(data, 'models');
assert(lstatSync(folder).isDirectory());
assert.deepEqual(readdirSync(folder).filter((name) => name.endsWith('.traypods')).sort(),
  index.devices.map((r) => r.id + '.traypods').sort(), 'Update devices/v2/index.json together with the models');
for (const { id, category, bind, names, bytes, sha256 } of index.devices) {
  assert.match(id, valid);
  assert(id.length <= 79 && !ids.has(id), 'Invalid or duplicate ID: ' + id);
  assert(categories.includes(category) && ['exact', 'monitor', 'manual', 'illustration'].includes(bind), id);
  const b = regular(join(folder, id + '.traypods'), 65536);
  assert.equal(b.length, bytes, 'Unexpected size: ' + id);
  assert.equal(digest(b), sha256, 'SHA-256 mismatch: ' + id);
  assert.equal(b.subarray(0, 4).toString(), 'TPD2');
  const model = inspect(b, id, true);
  assert.deepEqual(names, model.names, 'Name mismatch: ' + id);
  const fileSource = !Object.hasOwn(sources, id);
  const source = new URL(fileSource ? gh + 'model-packs/devices/v2/models/' + id + '.traypods' : sources[id]);
  assert(source.protocol === 'https:' && !source.username && !source.password && !source.search);
  const preferred = Object.hasOwn(catalogue, id) ? catalogue[id][3] ?? 0 : 0;
  const paint = preferred < model.colors.length ? preferred : 0;
  rows.push({ id, names, category, bind, bytes, colors: model.colors, paint, camera: model.camera,
    source: source.href, ...(fileSource && { fileSource }) });
  ids.add(id);
  buffers.push(b);
}

// A detailed v2 model takes precedence over its editable workshop template.
// The template remains available on the home page (e.g. Sony WH-1000XM5).
const workshop = new Map();
for (const file of readdirSync(join(root, 'models')).sort()) {
  if (!file.endsWith('.traypods')) continue;
  const id = file.slice(0, -'.traypods'.length);
  assert.match(id, valid);
  const b = regular(join(root, 'models', file), 4096);
  workshop.set(id, createHash('sha1').update('blob ' + b.length + '\0').update(b).digest('hex'));
  if (ids.has(id)) continue;
  const model = inspect(b, id, false);
  rows.push({ id, ...model, bind: 'manual', format: 'text', bytes: b.length, paint: 0,
    source: gh + 'main/models/' + file, fileSource: true });
  ids.add(id);
  buffers.push(b);
}
rows.push(...base);
assert.equal(rows.length, ids.size);
const head = Buffer.from(JSON.stringify(rows) + '\n');
const total = buffers.reduce((n, b) => n + b.length, 0);
const packet = gzipSync(Buffer.concat([head, ...buffers]), { level: 9 });
assert(rows.length <= 512 && head.length <= 300000 && packet.length <= 5_000_000 && head.length + total <= 8_000_000,
  'Gallery exceeds browser limits');
mkdirSync(web, { recursive: true });
writeFileSync(join(web, 'models.dat'), packet);
// A small comparison table also lets the landing page update totals without
// downloading the complete geometry packet.
const snapshot = rows.map(({ id, colors, base, format, paint }, i) => ({
  id, colors: colors.length, paint, template: workshop.get(id),
  ...(base != null ? { base: true } : { sha256: digest(buffers[i]) }),
  ...(format === 'text' && { text: true }),
}));
writeFileSync(join(web, 'snapshot.json'), JSON.stringify(snapshot) + '\n');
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
