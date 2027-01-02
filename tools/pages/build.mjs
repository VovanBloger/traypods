// The only inputs from model-packs are model data and the v2 index.
// Build into a fresh directory. A failure must never publish a partial gallery.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, lstatSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';

const root = fileURLToPath(new URL('../../', import.meta.url));
const [checkout, output] = process.argv.slice(2);
assert(checkout && output, 'node tools/pages/build.mjs <model-packs> <new output directory>');
const packs = resolve(checkout);
const v2 = join(packs, 'devices', 'v2');
const site = resolve(output);
const wasm = join(site, 'model.wasm');
const read = (path) => readFileSync(join(site, path), 'utf8');
const write = (path, value) => writeFileSync(join(site, path), value);
const hash = (path) => createHash('sha256').update(readFileSync(join(site, path))).digest('hex').slice(0, 16);
const run = (tool, ...args) => execFileSync(tool, args, {
  cwd: root, stdio: 'inherit', env: { ...process.env, TRAYPODS_SITE_DIR: site },
});
const node = (...args) => run(process.execPath, ...args);

for (const path of [packs, join(packs, 'devices'), v2, join(v2, 'models')]) {
  assert(lstatSync(path).isDirectory(), 'Expected ordinary data directory ' + path);
}
mkdirSync(site);
for (const name of [
  'index.html', 'demo.js', 'models.js', 'gallery.js', 'render-worker.js', 'sections.css',
  'flow.avif', 'flow.svg', 'shadow.webp', 'traypods.svg', 'fonts', 'media',
  'PROMPT.md', 'LICENSE', 'THIRD-PARTY-NOTICES.txt', 'app/examples', 'models',
  'catalog/index.html', 'catalog/ui.css', 'catalog/app.js', 'catalog/worker.js', 'catalog/live.js',
]) {
  cpSync(join(root, name), join(site, name), {
    recursive: true,
    filter: (file) => {
      assert(!lstatSync(file).isSymbolicLink(), 'Unexpected link in static assets');
      return true;
    },
  });
}
run('python', 'tools/pages/base.py', packs, wasm);
node('app/preview/check.mjs', wasm);
node('tools/check-models.mjs', '--index');
node('tools/detail/gallery.mjs', v2);
node('tools/detail/check.mjs', v2, wasm);

const payload = gunzipSync(readFileSync(join(site, 'catalog/models.dat')), { maxOutputLength: 8_000_000 });
const rows = JSON.parse(payload.subarray(0, payload.indexOf(10)).toString('utf8'));
const ids = new Set(rows.map((row) => row.id));
const colors = rows.reduce((n, row) => n + row.colors.length, 0);
function plural(n, forms) {
  const i = n % 100;
  const j = n % 10;
  return n + ' ' + forms[i >= 11 && i <= 14 ? 2 : j === 1 ? 0 : j >= 2 && j <= 4 ? 1 : 2];
}
const summary = plural(rows.length, ['модель', 'модели', 'моделей']) + ' и ' +
  plural(colors, ['расцветка', 'расцветки', 'расцветок']);
const html = read('index.html').replace(/(<span id="catalog-count">)[^<]+/, '$1' + summary)
  .replace(/<a href="\.\/catalog\/#([a-z0-9-]+)">\s*<img [^>]*media\/catalog\/[^>]+>[\s\S]*?<\/a>/g,
    (anchor, id) => ids.has(id) ? anchor : '');
assert(html.includes('<span id="catalog-count">' + summary + '</span>'), 'Missing catalogue count in home page');
write('index.html', html);
node('tools/pages/previews.mjs', site);

// Version references from the leaves up. The module preload must use the
// very same URL as both importers. Unchanged assets stay cacheable.
const examples = JSON.parse(read('models/index.json'));
for (const entry of examples) entry.version = hash('models/' + entry.file);
write('models/index.json', JSON.stringify(examples) + '\n');
function version(file, paths) {
  let text = read(file);
  for (const path of paths) {
    const absolute = file.startsWith('catalog/') ? resolve(site, 'catalog', path) : resolve(site, path);
    const re = new RegExp(path.replace(/[.]/g, '\\.') + '(?:\\?v=[a-z0-9]+)?(?=["\\x27])', 'g');
    assert(re.test(text), 'Missing ' + path + ' in ' + file);
    text = text.replace(re, path + '?v=' + hash(absolute.slice(site.length + 1)));
  }
  write(file, text);
}
version('catalog/live.js', ['./snapshot.json']);
version('gallery.js', ['./model.wasm', './render-worker.js']);
version('demo.js', ['./gallery.js']);
version('models.js', ['./gallery.js', './models/index.json', './catalog/live.js']);
version('catalog/app.js', ['./models.dat', '../model.wasm', './worker.js', './live.js']);
version('catalog/index.html', ['./app.js', './ui.css']);
version('index.html', ['./sections.css', './gallery.js', './models.js', './demo.js',
  ...new Set([...html.matchAll(/src="(\.\/media\/catalog\/[\w-]+\.webp)/g)].map((match) => match[1])),
]);
console.log('Pages:', summary, 'catalogue', hash('catalog/models.dat'), 'renderer', hash('model.wasm'));
