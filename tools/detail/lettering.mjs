import { X, Y, Z, O, plus } from './loft.mjs';

// Thin engraved legends, not a runtime font. A label is baked into tubes
// on the actual surface, including curved stems and cylindrical enclosures.
const cap = {
  A: '00 25 40/11.8 31.8',
  B: '00 05 35 44 43.3 32.5 02.5/32.5 41.7 41 30 00',
  C: '44.2 35 15 04 01 10 30 40.8',
  D: '00 05 35 44 41 30 00',
  E: '45 05 00 40/02.5 32.5',
  F: '45 05 00/02.5 32.5',
  G: '44 35 15 04 01 10 30 41 42.3 22.3',
  H: '05 00/02.5 42.5/45 40',
  I: '05 00',
  J: '45 41 30 10 01',
  K: '05 00/45 01.5/22.9 40',
  L: '05 00 40',
  M: '00 05 22.4 45 40',
  N: '00 05 40 45',
  O: '04 15 35 44 41 30 10 01 04',
  P: '00 05 35 44 43 32.2 02.2',
  Q: '04 15 35 44 41 30 10 01 04/21.7 40',
  R: '00 05 35 44 43 32.2 02.2/22.2 40',
  S: '44.4 35 15 04.4 03.3 12.6 32.4 41.7 40.7 30 10 00.6',
  T: '05 45/25 20',
  U: '05 01 10 30 41 45',
  V: '05 20 45',
  W: '05 10 22.9 30 45',
  X: '05 40/45 00',
  Y: '05 22.5 45/22.5 20',
  Z: '05 45 00 40',
  0: '04 15 35 44 41 30 10 01 04',
  4: '35 30/35 01.4 41.4',
  5: '45 05 02.7 32.7 41.7 41 30 00',
  6: '44 35 15 04 01 10 30 41 42 33 03',
  7: '05 45 20',
  8: '15 35 44 43 32.5 12.5 03 04 15/12.5 02 01 10 30 41 42 32.5',
  9: '40 44 35 15 04 03 12 32 43',
  1: '14 25 20',
  2: '04 15 35 44 43 00 40',
  3: '05 45 22.8 32.8 42 41 30 00',
  '-': '02.5 32.5',
  '+': '02.5 42.5/24.5 20.5',
  ' ': '',
};
export function legend(g, k, word, p, w, h, thick, warp = () => 0) {
  let lines = [],
    adv = 0;
  for (let l of word.toUpperCase()) {
    let shape = cap[l];
    if (shape == null) throw new Error('Missing glyph ' + l);
    if (shape)
      for (let element of shape.split('/')) {
        let path = element.split(' ').map((cmd) => [adv + Number(cmd[0]), +cmd.slice(1) - 2.5]);
        lines.push(path);
      }
    adv += l === 'I' ? 2.1 : l === ' ' ? 4.3 : 5.9;
  }
  adv -= 1.9;
  for (const path of lines) {
    g.line(
      k,
      path.map(([a, b]) => {
        const x = w * (a / adv - 0.5),
          y = b * h * 0.2;
        return plus(p, [x, y, warp(x, y)]);
      }),
      thick,
      { m: 8, ao: false }
    );
  }
}
