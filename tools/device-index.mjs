// Local build tool for the device catalogue. Input is a reviewed
// index from the data branch. The executable never sees JSON or user paths.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const digest = '73beb26f69b6062afbcc51d199da2b6255cd91fa28ae1451d6dbb5c9e0bed21b';
const target = fileURLToPath(new URL('../app/desktop/src/library/devices.txt', import.meta.url));
const body = readFileSync(process.argv[2]);
assert.equal(createHash('sha256').update(body).digest('hex'), digest, 'review the index and update its pin first');
const index = JSON.parse(body);
assert.equal(index.version, 2);
assert(index.devices.length <= 256);
const products = [];
const used = new Set();
for (const r of index.devices) {
  if (r.bind !== 'exact' && r.bind !== 'monitor') continue;
  assert(r.category === 'microphone' ? r.bind === 'monitor' && r.controls.length === 0 : r.bind === 'exact');
  assert(Number.isSafeInteger(r.bytes) && r.bytes >= 1 && r.bytes <= 65536 && /^[a-f0-9]{64}$/.test(r.sha256));
  assert(
    /^[a-z0-9]+(-[a-z0-9]+)*$/.test(r.id) &&
      r.id.length <= 79 &&
      !/^(aux|prn|nul|con|com[0-9]|lpt[0-9])$/.test(r.id)
  );
  assert(r.names.length > 0 && r.names.length <= 7);
  const names = r.names.map((n) => n.toLowerCase());
  for (const key of names) {
    assert(!used.has(key) && !/[|\r\n]/.test(key));
    used.add(key);
  }
  // Never transfer index fields that could be mistaken for executable instructions.
  products.push([r.id, r.bytes, r.sha256, ...names].join('|'));
}
const bytes = Buffer.from(products.join('\n') + '\n');
if (process.argv.includes('--check')) assert(bytes.equals(readFileSync(target)));
else writeFileSync(target, bytes);
console.log(products.length, 'products', used.size, 'names', bytes.length, 'bytes of read-only lookup data');
