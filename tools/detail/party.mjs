import { X, Y, Z, O, mul } from './loft.mjs';

import { legend } from './lettering.mjs';
import { sm, sides, socket } from './jewels.mjs';
import { power, bluetooth } from './handheld.mjs';
const low = { m: 24, ao: false };

// Only the bevel is visible around each inset grille. Leave the large
// hidden panels open to avoid rendering four coincident surfaces.
function border(g, k, w, h, z, depth, r) {
  g.lathe(
    k,
    [
      [z - depth, w - 0.86, h - 0.86, r - 0.71],
      [z - depth * 0.61, w, h, r],
      [z - 0.82, w, h, r],
      [z - 0.31, w - 0.25, h - 0.25, r - 0.21],
      [z, w - 0.88, h - 0.88, r - 0.81],
      [z, w - 4.03, h - 4.03, r - 3.65],
    ],
    { m: 44, ao: false }
  );
}
function glow(g, ink, r, tiles, narrow = false) {
  const p = narrow ? 1.18 : 1;
  g.lathe(
    ink,
    [
      [0.001, 0.01],
      [0.573, 0.01],
      [0.717, 0.08],
      [0.82, 0.44],
      [0.904, 0.71],
      [0.955, 1],
      [0.987, 0.96],
      [1, 0.789],
      [1.081, 0.52],
      [1.14, 0.27],
      [1.28, 0.07],
      [1.374, 0],
    ].map(([a, l]) => [0.3 - 0.06 * a, r * a, r * a, null, Math.min(1, l * p)]),
    { m: narrow ? 36 : 68, tiles, ao: false }
  );
}
export function party(s, encore) {
  const skin = s.mat('matte', '28292C'),
    shell = s.mat('metal', '313237');
  const face = s.mat('perf', '333338'),
    edge = s.mat('rubber', '1C1D20'),
    hole = s.mat('velvet', '0F1011');
  const ink = s.mat('metal', 'B6B7B9'),
    white = s.mat('print', 'F0FAFF');
  const orange = s.mat('matte', 'E63B08'),
    ring = s.mat('halo', encore ? 'F71AA2' : '35E8FF');
  const w = encore ? 63.49 : 43.64,
    h = encore ? 76.78 : 91.7,
    d = encore ? 61.55 : 42.16;
  const corner = encore ? 17.8 : 11.16;
  const pitch = encore ? 21 : 24;
  s.disk(skin, O, w, h, d, corner * 0.816, corner, { m: 60 });
  border(s, edge, w - 0.58, h - 6.22, d + 0.95, 9.7, corner - 0.37);
  s.disk(face, [0, 0, d - 1.98], w - 2.41, h - 7.19, 4.72, 4.13, corner - 1.49, { m: 56, tiles: pitch });
  const mask = s.place([0, 0, d + 2.84]);
  if (encore) glow(mask, ring, 40.78, pitch);
  else {
    glow(mask.place([0, 35.56, 0.05]), ring, 25.3, pitch);
    glow(mask.place([0, -35.56, 0.05], X, mul(Y, -1), Z), ring, 25.3, pitch);
    for (let q of sides) glow(mask.place([q * 26, 0, 0.12]), ring, 9.63, pitch, true);
  }
  const badge = encore ? 9.01 : 6.73;
  mask.disk(orange, [0, 0, 1], badge, badge, 0.991, 0.65, 0.75, low);
  legend(mask, white, 'JBL', [0, 0.04, 2.17], badge * 1.36, badge * 0.694, badge * 0.119);
  for (let q of sides) {
    const side = s.at([q * w, 0, 0], mul(X, q), mul(Z, -q));
    border(side, edge, d - 8.04, h - 11.44, 1.07, 5.39, 8.01);
    side.disk(face, [0, 0, 0.03], d - 10.98, h - 14.83, 2.31, 2.12, 6.32, { m: 36, tiles: 17 });
    const pivot = side.place([0, 0, 2.59]);
    pivot.loft(
      shell,
      [
        [0.13, -2.73],
        [9.6, 17.67],
        [9.9, 18],
        [0.1, 18.1],
      ].map(([r, y]) => [[0, y, 0], mul(X, r), [0, 0, 1.48], 0.19]),
      { m: 12 }
    );
    pivot.disk(shell, [0, -11, 0], 5.19, 5.19, 1.41, 0.91, undefined, low);
    if (!encore)
      for (let j of sides)
        s.disk(orange, [q * (w - 1.39), j * (h - 11), 0], 2.84, 5.11, d - 12.45, 1.94, 2.44, low);
    s.disk(white, [0, q * (h - 12), d + 2.77], encore ? 2.92 : 2.07, 1.13, 0.38, 0.24, 0.86, sm);
  }
  const top = s.at([0, h, 0], Y);
  border(top, edge, w - 16.13, d - 8.37, 1.72, 3.44, 10.52);
  top.disk(skin, [0, 0, 1.46], w - 17.56, d - 9.76, 0.73, 0.49, 9.52, { m: 36 });
  top.disk(hole, [0, d * 0.3, 2.12], w * 0.61, d * 0.419, 0.988, 0.67, 7.4, { m: 40 });
  top.disk(orange, [0, d * 0.3, 3.27], encore ? 9 : 6, d * 0.398, 1, 0.76, 4, low);
  top.disk(shell, [0, d * 0.3, 5], encore ? 8.24 : 5.3, d * 0.531, 3.42, 2.16, 4.31, low);
  top.disk(edge, [0, -d * 0.41, 2.44], encore ? 11 : 7.4, encore ? 11 : 7.4, 1.78, 1.1, undefined, low);
  top.disk(skin, [0, -d * 0.41, 4.21], encore ? 9 : 6.73, encore ? 9 : 6.73, 2.19, 1.36, undefined, low);
  for (let q of sides) {
    const o = top.place([q * w * 0.43, -0.42 * d, 2.82]);
    o.disk(edge, O, 6.04, 6.04, 1, 0.7, undefined, sm);
    (q > 0 ? power : bluetooth)(o, ink, 0, 0, 1.41, 2.66);
  }
  const b = s.at([0, 0, -d], mul(Z, -1), mul(X, -1));
  b.disk(edge, O, w * 0.62, h * 0.63, 2, 1.32, 5, { m: 32 });
  b.disk(skin, [0, -h * 0.049, 1.46], w * 0.58, h * 0.542, 1.44, 1.23, 4, { m: 32 });
  for (let q of sides) {
    b.disk(hole, [q * w * 0.241, h * 0.167, 2.94], 4.1, 4.1, 0.728, 0.51, undefined, sm);
    b.disk(shell, [q * w * 0.241, h * 0.384, 3.55], 5.02, 5.02, 3.62, 0.95, undefined, low);
  }
  socket(b, shell, hole, ink, [0, -h * 0.261, 2.8], Z, 8.19);
}
