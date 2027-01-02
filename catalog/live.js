// Read-only updates for classic GitHub Pages. Do not send search terms,
// local aliases or credentials. Only data is fetched from the other branch.
'use strict';
const repo = 'VovanBloger/traypods';
const raw = 'https://raw.githubusercontent.com/' + repo + '/';
const source = 'https://github.com/' + repo + '/blob/';
const v2 = 'model-packs/devices/v2/';
const decoder = new TextDecoder('utf-8', { fatal: true });
const slug = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const kinds = new Set(['headphones','gaming','earbuds','smart','portable','desktop','microphone']);

function check(ok) {
  if (!ok) throw Error('Unverified model data');
}

async function bytes(url, max) {
  const res = await fetch(url, {
    credentials: 'omit', referrerPolicy: 'no-referrer', redirect: 'error', signal: AbortSignal.timeout(8000),
  });
  check(res.ok);
  const reader = res.body.getReader();
  const chunks = [];
  let length = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    if ((length += value.length) > max) {
      await reader.cancel();
      throw Error('Size limit');
    }
    chunks.push(value);
  }
  return new Uint8Array(await new Blob(chunks).arrayBuffer());
}
const json = async (url) => JSON.parse(decoder.decode(await bytes(url, 512000)));
async function digest(data, git) {
  // The contents API uses Git blob IDs. The v2 index uses SHA-256 of the file.
  const input = git ? await new Blob(['blob ' + data.length + '\0', data]).arrayBuffer() : data;
  const buffer = await crypto.subtle.digest(git ? 'SHA-1' : 'SHA-256', input);
  return Array.from(new Uint8Array(buffer), (b) => b.toString(16).padStart(2, '0')).join('');
}

function parse(engine, data, binary) {
  const view = new DataView(data.buffer);
  check(!binary || view.getUint32(0) === 0x54504432); // TPD2
  const end = binary ? 6 + view.getUint16(4, true) : data.length;
  check(end <= 4102 && (!binary || end + 9 <= data.length));
  const header = decoder.decode(data.subarray(binary ? 6 : 0, end)).split('\n').map((l) => l.trim());
  check(header[0] === 'traypods 1' && !header.some((l) => /^local\s/.test(l)));
  if (!binary) {
    check(!/\b(?:[a-f\d]{2}-){5}[a-f\d]{2}\b|\b[a-f\d]{12}\b|\b\d{1,3}(?:\.\d{1,3}){3}\b|\b[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}\b/i.test(header.join('\n')));
  }
  const names = header.filter((l) => /^(name|match) /.test(l)).map((l) => l.slice(l.indexOf(' ') + 1).trim());
  const colors = header.filter((l) => l.startsWith('color ')).map((line) => {
    const [, a, b, c, d, ...title] = line.split(/ +/);
    check([a,b,c,d].every((s) => /^[a-f0-9]{6}$/i.test(s)));
    return [title.join(' '), a, b, c, d];
  });
  check(names.length && colors.length && colors.length <= 12);
  const camera = binary ? [0, 2, 6].map((i) => view.getInt16(end + i, true)) : [-320, 105, 840];
  check(Math.abs(camera[0]) <= 6284 && Math.abs(camera[1]) <= 1100);
  const ptr = engine.input();
  new Uint8Array(engine.memory.buffer, ptr, data.length).set(data);
  check(engine.parse(data.length) === 0);
  check(engine.model_frame(0, 0xffffff, 96, camera[0], camera[1]));
  const category = header.some((l) => l.startsWith('phones ')) ? 'headphones'
    : header.some((l) => l.startsWith('buds ')) ? 'earbuds' : 'desktop';
  return { data, names, category, colors, camera, bytes: data.length, paint: 0,
    ...(binary ? { headerEnd: end } : { format: 'text' }) };
}

// Cap concurrent requests. A corrupt file never replaces its local counterpart.
async function load(records, read) {
  const queue = records.slice();
  const deadline = performance.now() + 15000;
  const result = [];
  async function next() {
    while (queue.length && performance.now() < deadline) {
      const entry = queue.shift();
      try {
        const row = await read(entry);
        if (row) result.push(row);
      } catch { /* The snapshot remains available. */ }
    }
  }
  await Promise.all(Array.from({ length: 4 }, next));
  return result;
}

async function detailed(snapshot, engine) {
  const index = await json(raw + v2 + 'index.json');
  check(index.version === 2 && Array.isArray(index.devices) && index.devices.length <= 256);
  check(new Set(index.devices.map((r) => r.id)).size === index.devices.length);
  return load(index.devices, async ({ id, bytes: size, category, bind, names, sha256 }) => {
    check(typeof id === 'string' && id.length <= 79 && slug.test(id) && /^[0-9a-f]{64}$/.test(sha256));
    const old = snapshot.get(id);
    if (old?.base || old?.sha256 === sha256) return;
    check(kinds.has(category) && ['exact','manual','illustration','monitor'].includes(bind));
    check(Number.isInteger(size) && size >= 18 && size <= 65536);
    const path = v2 + 'models/' + id + '.traypods';
    const data = await bytes(raw + path + '?v=' + sha256, size);
    check(data.length === size && await digest(data, false) === sha256);
    const row = parse(engine, data, true);
    check(JSON.stringify(row.names) === JSON.stringify(names));
    const paint = old?.paint < row.colors.length ? old.paint : 0;
    return { ...row, id, paint, category, bind, source: source + path, fileSource: true };
  });
}

async function templates(snapshot, engine) {
  const records = await json('https://api.github.com/repos/' + repo + '/contents/models?ref=main');
  check(Array.isArray(records) && records.length <= 256);
  const files = records.filter((r) => r.type === 'file' && /^[a-z0-9]+(-[a-z0-9]+)*\.traypods$/.test(r.name));
  return load(files, async ({ name, size, sha }) => {
    check(name.length <= 88 && Number.isInteger(size) && size >= 18 && size <= 4096 && /^[0-9a-f]{40}$/.test(sha));
    const id = name.slice(0, -'.traypods'.length);
    if (snapshot.get(id)?.template === sha) return;
    const path = 'main/models/' + name;
    const data = await bytes(raw + path + '?v=' + sha, size);
    check(data.length === size && await digest(data, true) === sha);
    const row = parse(engine, data, false);
    return { ...row, id, bind: 'manual', source: source + path, fileSource: true, sha256: await digest(data, false) };
  });
}

async function refresh({ module, previews = [] }) {
  const engine = new WebAssembly.Instance(module).exports;
  const snapshot = new Map((await json('./snapshot.json?v=030')).map((row) => [row.id, row]));
  const [devices, examples] = await Promise.all([
    detailed(snapshot, engine).catch(() => []),
    templates(snapshot, engine).catch(() => []),
  ]);
  const updated = new Map(devices.map((r) => [r.id, r]));
  for (const row of examples) {
    const old = snapshot.get(row.id);
    if (!updated.has(row.id) && (!old || (old.text && row.sha256 !== old.sha256))) updated.set(row.id, row);
  }
  for (const row of updated.values()) {
    snapshot.set(row.id, { colors: row.colors.length });
    if (previews.includes(row.id)) {
      const ptr = engine.input();
      new Uint8Array(engine.memory.buffer, ptr, row.data.length).set(row.data);
      if (engine.parse(row.data.length)) continue;
      const address = engine.model_frame(row.paint, 0xffffff, 360, row.camera[0], row.camera[1]);
      if (address) row.preview = new Uint8ClampedArray(engine.memory.buffer, address, 360 * 360 * 4).slice();
    }
  }
  self.postMessage({
    rows: Array.from(updated.values()),
    templates: examples.map((r) => ({ file: r.id + '.traypods', name: r.names[0], text: decoder.decode(r.data) })),
    models: snapshot.size,
    colors: Array.from(snapshot.values()).reduce((n, r) => n + r.colors, 0),
  });
}
self.onmessage = ({ data }) => refresh(data).catch(() => self.postMessage(null));
