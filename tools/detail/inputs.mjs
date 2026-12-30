// Model inputs for the current TPD2 catalogue. Use the reviewed v2 metadata
// directly. Older releases remain byte-for-byte reproducible without devices/v1.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const digest = (b) => createHash('sha256').update(b).digest('hex');
const stock = '7edd948cbd41036d2a1121ee6a7c3d566637171d2951d036507e5d0d79f9bf0c';

// Geometry corrections to the original catalogue. The base metadata and
// the generated results are verified independently.
const revisions = new Map([
  ['sony-wh-1000xm4', 'f84a5319d651d69e3c0ed14df8dfc57f67af18af1b358e07a3250ece659d0bf7'],
  ['sony-wh-1000xm5', '37eab31e5ff315232b570b2e29e58727bf4b175732486bf1180ba9f2015ca2b1'],
  ['sony-wh-1000xm6', '5169f6edc8899f709c4857995d390688d79ed17a9b3dfcff15ece476439d7f95'],
]);

// Finish order is persistent. The native controls describe an existing
// Windows output only. In particular, a HomePod file cannot add AirPlay.
const ice = 'E5E4E0 CBCBC9 62CEF8 F9F9F8 Ледяной белый';
const coal = '343439 232329 59C4FF DADDE2 Угольный';
const sonos = ['222326 17181B EEEFF0 A4A5A8 Чёрный', 'F1F0EC DEDED9 FEFEFE 929399 Белый'];
const jbl = ['292728 1E1D1F C3A571 EFD79D Чёрный с золотом', 'F0EAE0 D8D0C4 D5BC93 FFFEFD Белый с золотом'];
const nest = ['E1DFD9 CBCBC9 FBFCFF FFFFFF Мел', '38383B 252629 FBFCFF FFFFFF Угольный'];
const sky = '9FBACF 809EB5 FFFFFF FFFFFF Небесный';
const silver = 'F2F1ED DCDAD9 C3E7FF 9999A2 Белый';
const midnight = '252931 171A23 9DDCFF D2D4DA Тёмная ночь';
const speakers = {
  'apple-homepod-2': [
    ['Apple HomePod (2-го поколения)', 'HomePod (2nd generation)', 'HomePod 2'],
    [midnight, silver], 'cylinder 1 0 0 0 136 160 136', 'manual',
  ],
  'apple-homepod-mini': [
    ['Apple HomePod mini', 'HomePod mini'],
    [silver, '244766 194063 ACD3FF FFFFFF Синий', 'EF673F C15338 FBE4BA FFFFFF Оранжевый',
      'F4BC44 DAA341 FBE6AB FFFFFF Жёлтый', '3E3D43 303036 F2D8F6 ECECF1 Серый космос', midnight],
    'oval 1 0 0 0 168 146 168', 'manual',
  ],
  'amazon-echo-dot-5': [
    ['Amazon Echo Dot (5-го поколения)', 'Echo Dot (5th Gen)', 'Amazon Echo Dot 5', 'Echo Dot 5'],
    [coal, ice, '24436A 172C48 55C9FF E1F3FF Морской синий'], 'oval 1 0 0 0 164 148 164',
  ],
  'amazon-echo-dot-max': [
    ['Amazon Echo Dot Max', 'Echo Dot Max'],
    ['303035 1E1E22 669FFF D6D5DB Графит', ice, '897998 675676 88D6F8 FFFFFF Аметист'],
    'oval 1 0 0 0 164 150 164',
  ],
  'amazon-echo-pop': [
    ['Amazon Echo Pop', 'Echo Pop'],
    [coal, ice, 'B4A9DB 968FC5 6EC7FF FFFFFF Лавандовый', '42626C 264651 7BEFFF E1E2EA Тёмная бирюза'],
    'oval 1 0 0 0 164 150 136',
  ],
  'amazon-echo-studio': [
    ['Amazon Echo Studio (2019)', 'Echo Studio (1st Gen)', 'Amazon Echo Studio', 'Echo Studio'],
    [coal, ice], 'cylinder 1 0 0 0 136 160 136',
  ],
  'google-nest-audio': [
    ['Google Nest Audio', 'Nest Audio'],
    [...nest, '98B2A3 799587 FFFFFF FFFFFF Шалфей', 'EAB4A5 D29F8F FFFFFF FFFFFF Песочный', sky],
    'box 1 0 0 0 120 170 76 32',
  ],
  'google-nest-mini': [
    ['Google Nest Mini', 'Nest Mini', 'Nest Mini (2nd gen)'],
    [...nest, 'FD8066 EB614D FFFFFF FFFFFF Коралловый', sky], 'oval 1 0 0 0 166 72 166',
  ],
  'sonos-era-100': [['Sonos Era 100', 'Era 100'], sonos, 'cylinder 1 0 0 0 112 172 124'],
  'sonos-era-300': [['Sonos Era 300', 'Era 300'], sonos, 'box 1 0 0 0 168 104 120 42'],
  'jbl-authentics-200': [['JBL Authentics 200', 'JBL Authentics200'], jbl, 'box 1 0 0 0 172 110 106 9'],
  'jbl-authentics-300': [['JBL Authentics 300', 'JBL Authentics300'], jbl, 'box 1 0 0 0 172 98 90 9'],
  'jbl-authentics-500': [['JBL Authentics 500', 'JBL Authentics500'], [jbl[0]], 'box 1 0 0 0 172 92 98 9'],
};

export function inputs(base) {
  const original = readFileSync(join(base, 'index.json'));
  assert.equal(digest(original), stock, 'Expected the pinned v2 base');
  const rows = new Map();
  for (const item of JSON.parse(original).devices) {
    assert.match(item.id, /^[a-z0-9]+(-[a-z0-9]+)*$/);
    const bytes = readFileSync(join(base, 'models', item.id + '.traypods'));
    assert.equal(digest(bytes), item.sha256);
    assert.equal(bytes.subarray(0, 4).toString(), 'TPD2');
    const end = 6 + bytes.readUInt16LE(4);
    assert(end > 6 && end <= 4102 && end < bytes.length);
    rows.set(item.id, { ...item, sha256: revisions.get(item.id) ?? item.sha256, header: bytes.subarray(6, end) });
  }
  for (const [id, [names, paint, shape, bind = 'exact']] of Object.entries(speakers)) {
    assert(!rows.has(id));
    // TPD2 readers require a valid type/size primitive in the UTF-8 header.
    const lines = ['traypods 1', 'name ' + names[0], ...names.slice(1).map((n) => 'match ' + n),
      ...paint.map((finish) => 'color ' + finish), shape, ''];
    rows.set(id, {
      id, names, category: 'smart', bind, controls: ['windows.volume', 'windows.mute'],
      header: Buffer.from(lines.join('\n')),
    });
  }
  return rows;
}
