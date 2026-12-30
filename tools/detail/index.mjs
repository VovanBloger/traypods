// Build a reviewed v2 index from the same TPD2 inputs as the renderer.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { catalogue } from './catalogue.mjs';
import { inputs } from './inputs.mjs';

const [base, built, v2] = process.argv.slice(2);
const read = (...args) => readFileSync(join(...args));
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');
const sources = inputs(base);
assert.deepEqual(Object.keys(catalogue).sort(), [...sources.keys()].sort());
const audit = JSON.parse(read(built, 'sizes.json'));
assert.equal(audit.length, Object.keys(catalogue).length);
const seen = new Set();
let namesTotal = 0,
  downloads = 0,
  palettes = 0,
  bytesTotal = 0;
const files = new Map();
const devices = Object.keys(catalogue)
  .sort()
  .map((id) => {
    assert.match(id, /^[a-z0-9]+(-[a-z0-9]+)*$/);
    const item = sources.get(id);
    const filename = id + '.traypods';
    const payload = read(built, filename);
    const bytes = payload.length,
      sha256 = hash(payload);
    assert.ok(bytes <= 65536 && bytes > 18);
    assert.equal(payload.subarray(0, 4).toString(), 'TPD2');
    const sample = audit.find((d) => d.id === id);
    assert.equal(sha256, sample.sha256);
    assert.equal(bytes, sample.bytes);
    const len = payload.readUInt16LE(4);
    const head = payload.subarray(6, 6 + len);
    assert.ok(len <= 4096 && head.equals(item.header));
    const fields = head.toString('utf8').split('\n');
    assert.equal(fields[0], 'traypods 1');
    assert(!fields.some((s) => /^\s*local\b/i.test(s)));
    const names = fields.filter((s) => /^(?:name|match) /.test(s)).map((s) => s.slice(s.indexOf(' ') + 1));
    assert(names.length >= 1 && names.length <= 7 && fields[1] === 'name ' + names[0]);
    assert.deepEqual(names, item.names);
    for (const name of names) {
      const key = name.toLowerCase();
      assert(!seen.has(key), 'Duplicate alias ' + name);
      seen.add(key);
    }
    const paints = fields.filter((s) => s.startsWith('color '));
    assert.equal(paints.length, sample.paints);
    assert.equal(paints.length, payload.readUInt8(6 + len + 8));
    palettes += paints.length;
    bytesTotal += bytes;
    const { category, bind, controls } = item;
    if (item.sha256) assert.equal(sha256, item.sha256, 'Unexpected change in ' + id);
    if (['exact', 'monitor'].includes(bind)) {
      downloads++;
      namesTotal += names.length;
    }
    files.set(filename, payload);
    return { id, category, names, bind, controls, bytes, sha256 };
  });
const schema = JSON.parse(read(base, 'schema.json'));
const index = '{"version":2,"devices":[\n' + devices.map((d) => JSON.stringify(d)).join(',\n') + '\n]}\n';
mkdirSync(join(v2, 'models'), { recursive: true });
for (const [filename, bytes] of files) writeFileSync(join(v2, 'models', filename), bytes);
writeFileSync(join(v2, 'schema.json'), JSON.stringify(schema, null, 2) + '\n');
writeFileSync(join(v2, 'index.json'), index);
console.log({ models: devices.length, palettes, bytesTotal, downloads, namesTotal, sha256: hash(index) });
