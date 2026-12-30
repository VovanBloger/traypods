import { X, Y, Z, O, pi, mul, curve, arc } from './loft.mjs';

import { relief } from './jbl.mjs';
import { legend } from './lettering.mjs';
import { socket, sm, sides } from './jewels.mjs';

const low = { m: 24, ao: false },
  tiny = { m: 12, low: true, ao: false };
export function switches(a, k, distance = 25, size = 1, z = 1) {
  const b = a.place([0, 0, z], mul(X, size), mul(Y, size), Z);
  const dx = distance / size;
  for (let x of [-dx, dx]) {
    b.line(
      k,
      [
        [x - 5.17, 0, 0],
        [x + 5.17, 0, 0],
      ],
      1.12
    );
    if (x > 0)
      b.line(
        k,
        [
          [x, -5.09, 0],
          [x, 5.09, 0],
        ],
        1.12
      );
  }
  b.line(
    k,
    [
      [-3.29, 5.05, 0],
      [-3.29, -5.05, 0],
      [4.74, 0, 0],
      [-3.29, 5.05, 0],
    ],
    1.076,
    { m: 12, ao: false }
  );
}
export function power(g, k, x, y, z, r = 4) {
  g.line(k, arc([x, y, z], mul(X, r), mul(Y, r), 2.24, 7.173, 23), 0.263 * r);
  g.bar(k, [x, y + 0.25 * r, z], [x, y + 1.36 * r, z], 0.263 * r, { ao: false });
}
export function bluetooth(g, k, x, y, z, r = 4) {
  g.line(
    k,
    [
      [-0.71, -0.72],
      [0.72, 0.56],
      [0, 1.15],
      [0, -1.15],
      [0.72, -0.53],
      [-0.76, 0.8],
    ].map(([i, j]) => [x + i * r, y + j * r, z]),
    r * 0.217
  );
}
export function tab(g, k, trim, p, flip = false) {
  const b = g.at(p, flip ? Y : X, flip ? Z : Y);
  b.disk(trim, O, 5.87, 3.23, 3.21, 1.33, 1.95, low);
  const loop = curve(
    [
      [0, 0, 1],
      [2, 4, 8],
      [13, 4, 30],
      [3, 1, 33],
    ],
    18
  );
  const back = curve([loop.at(-1), [-12, -1, 37], [-1, -4, 8], [0, -1, 1]], 19);
  b.sweep(k, [...loop, ...back.slice(1)], [4.4, 1.11, 0.79], { m: 12, tiles: 7, ref: Y, v: 46 });
  b.disk(trim, [0, 0, 4.71], 6.03, 3.43, 2.25, 1.05, 2.42, sm);
}
export function pocketJbl(s, model) {
  const go = model.startsWith('go'),
    newer = model === 'go4' || model === 'clip5';
  const weave = s.mat('tweed', 0, 0.824, -3),
    body = s.mat('braid', 0, 0.826, -4),
    rim = s.mat('rubber', 0, 0.912);
  const side = s.mat('matte', 1, 0.857),
    ink = s.mat('rubber', 2, 1.052);
  const under = s.mat('rubber', ([a, b]) => (a[0] < 61 && a[2] < 160 ? 'D95324' : b));
  const light = s.mat('print', 'E6F3FD'),
    metal = s.mat('metal', 0, 0.999, 2),
    pad = s.mat('rubber', 1, 0.873);
  const hole = s.mat('matte', '17171A'),
    alloy = s.mat('metal', '8A8B91');
  const w = go ? 76.7 : 56.37,
    h = go ? 59.08 : 65.82,
    r = go ? (newer ? 24 : 27) : 53.61,
    d = go ? 35.71 : 31.6;
  const g = s.place([go ? -7 : 0, go ? -6 : -18.63, 0]);
  const outline = (x, y, a, z, l) => [z, x, y, a, 1, l];
  const rings = [
    [-0.663, 0.936, 0.922, 0.901, 0],
    [-0.48, 0.981, 0.981, 0.96, 3],
    [-0.18, 0.997, 0.997, 0.997, 9],
    [0.18, 1, 1, 1, 16],
    [0.48, 0.988, 0.987, 0.976, 21],
    [0.664, 0.963, 0.953, 0.917, 26],
  ];
  g.lathe(
    body,
    rings.map(([z, x, y, a, v]) => outline(w * x, h * y, r * a, z * d, v)),
    { m: 60, tiles: go ? 156 : 140 }
  );
  for (let q of sides) {
    const a = g.place(O, mul(X, q), Y, mul(Z, q));
    a.lathe(
      weave,
      [
        [0.625, 0.944, 0.947, 0.86],
        [0.682, 0.939, 0.933, 0.846],
        [0.769, 0.914, 0.91, 0.823],
        [0.845, 0.874, 0.862, 0.801],
        [0.891, 0.829, 0.82, 0.76],
        [0.945, 0.758, 0.741, 0.72],
        [0.982, 0.696, 0.681, 0.654],
        [1, 0.632, 0.622, 0.602],
        [1, 0.46, 0.435, 0.419],
        [1, 0.184, 0.174, 0.163],
        [1, 0.001, 0.001, 0.001],
      ].map(([z, x, y, p]) => outline(w * x, h * y, r * p, z * d, 0)),
      { m: 64, tiles: go ? 17 : 18 }
    );
  }
  const size = go ? 1.935 : 1.53;
  relief(g.place([go ? -0.6 : 0, go ? -0.63 : -4.42, d - 365]), ink, under, 365, size);
  const back = g.at([0, 0, -d - 0.24], mul(Z, -1));
  for (let i = -6; i <= 6; i++) {
    const z = go ? 0.01 : -0.831;
    const x = 4.46 * i,
      h = (go ? 28.16 : 37.32) * (1 - 0.71 * (i / 6) ** 2);
    const half = go ? h : h * 0.741;
    const shift = go ? half * 0.876 : half * 0.783;
    const p = [x - shift, -half + i * 1.05, z],
      end = [x + shift, half + i * 1.05, z];
    back.bar(ink, p, end, go ? 1.43 : 1.71, { m: 8, cap: true, ao: false });
  }
  if (go) {
    const top = g.at([0, h - 0.12, 0], Y);
    top.disk(rim, O, 50.01, 12.61, 1.89, 1.68, 11.64, { m: 32 });
    switches(top, ink, 31, 1.11, 2.4);
    for (let q of sides) {
      const a = g.at([w * q - 0.11 * q, 0, 0], mul(X, q), Y);
      a.disk(rim, O, 38.71, 18.09, 2.83, 2.8, 17.16, { m: 36 });
      power(a, side, 17, 0, 3.29, 4.58);
      bluetooth(a, side, -3, 0, 3.18, 4.76);
      if (q > 0) socket(a, side, hole, alloy, [-24, 0, 2.8], Z, 6.127);
      else a.disk(light, [-19, 0, 2.91], 1.07, 1.07, 0.47, 0.28, undefined, sm);
    }
    for (let i = -4; i <= 4; i++)
      g.bar(side, [i * 8 - 3, -h + 0.56, -12], [i * 8 + 3, -h + 0.56, 12], 1.57, { ao: false });
    const record = curve(
      [
        [w - 4, h - 18, -2],
        [w + 16, h - 11, -3],
        [w + 33, h + 5, -1],
        [w + 19, h + 22, 3],
      ],
      20
    );
    const returnPath = curve([record.at(-1), [w + 1, h + 39, 8], [w - 18, h + 17, 7], [w - 25, h - 2, 1]], 20);
    g.sweep(body, [...record, ...returnPath.slice(1)], newer ? [6.41, 3.42, 0.97] : 5.41, {
      ref: Z,
      m: 16,
      v: 57,
      tiles: 13,
    });
    g.sweep(rim, record.slice(1, 7), newer ? [7.45, 4.42, 1.67] : 6.41, { ref: Z, m: 12, cap: true });
  } else {
    switches(g.place([0, 36.19, d - 1.73]), rim, 22.77, 0.979, 1.13);
    const a = g.at([0, -h + 0.195, 0], mul(Y, -1));
    a.disk(rim, O, 17.16, 9.02, 2.49, 1.88, 8.14, { m: 28 });
    socket(a, side, hole, alloy, [0, 0, 2.48], Z, 8.74);
    for (let q of sides) {
      const a = g.at([q * (w - 0.83), 11.86, -1.65], mul(X, q), Y);
      a.disk(side, O, 21.3, 8.73, 2.62, 2.29, 8.07, { m: 28 });
      if (q > 0) {
        power(a, rim, 9, 0, 2.89);
        bluetooth(a, rim, -8, 0, 2.93);
      } else legend(a, ink, newer ? 'CLIP 5' : 'CLIP 4', [0, 0, 3.01], 27.6, 5.41, 0.79);
    }
    const W = newer ? 52.94 : 53.416;
    const h0 = newer ? 63 : 60;
    const ring = arc([0, h0, -4.56], mul(X, W), mul(Y, 47.98), pi, 0, 43);
    const brace = curve([[-54, 20, -4.56], [-55, 29, -4.56], [-W, 44, -4.56], ring[0]], 14);
    g.sweep(metal, [...brace, ...ring.slice(1, newer ? 34 : 28)], [5.24, 4.86, 4.47], { ref: Z, m: 16, cap: true });
    const stem = curve([ring.at(-1), [W, 53, -4.56], [55, 28, -4.56], [53, 27, -4.56]], 11);
    g.sweep(newer ? ink : rim, [...ring.slice(newer ? 33 : 27), ...stem.slice(1)], [5.44, 4.89, 4.27], {
      m: 16,
      ref: Z,
      cap: true,
    });
    g.puck(side, [53, 36, -1.64], Z, 3.43, 3.43, 2.17, 0.59, sm);
    g.disk(metal, [53, 36, 0.437], 1.91, 1.91, 0.28, 0.19, undefined, sm);
    for (let n of sides) g.bar(rim, [53 * n, 27, -4.56], [n * 50, 9, -4.56], [6.61, 5.92, 4.83], { m: 16, ref: Z });
  }
}
