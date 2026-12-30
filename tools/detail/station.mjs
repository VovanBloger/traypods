import { X, Y, Z, O, pi, tau, mul, dot, range, arc, sin, cos, abs, mix } from './loft.mjs';

import { legend } from './lettering.mjs';
const pair = [-1, 1];
const tiny = { m: 12, low: true, ao: false },
  small = { m: 24, ao: false },
  no = { ao: false };
function palette(s) {
  return {
    body: s.mat('matte', 0),
    fabric: s.mat('braid', 0, 0.91),
    base: s.mat('rubber', 1),
    top: s.mat('rubber', 0),
    dark: s.mat('velvet', '15141B'),
    black: s.mat('velvet', '05040A'),
    edge: s.mat('bright', 1),
    shine: s.mat('print', 2),
    light: s.mat('print', 3),
    clear: s.mat('glass', '152539'),
    pearl: s.mat('metal', 1),
    al: s.mat('metal', 1, 0.94),
    dots: s.mat('rubber', 0, 0.52),
    cord: s.mat('metal', '898891'),
  };
}
function controls(g, c, x, r, lift = 0.31, paint = c.light) {
  for (let q of pair) g.bar(paint, [q * x - r, 0, lift], [q * x + r, 0, lift], 0.58, no);
  g.bar(paint, [x, -r, lift], [x, r, lift], 0.58, no);
}
function alice(g, k, r, z) {
  const contour = range(40, (t) => {
    const a = t * tau - 0.5 * pi,
      b = r * (1 + 0.119 * sin(3 * a));
    return [cos(a) * b, sin(a) * b * 0.944, z];
  });
  g.sweep(k, contour, 0.191 * r, { m: 8, closed: true, ref: Z, ao: false });
}
function display(s, g, c) {
  g.disk(c.black, O, 44.42, 24.95, 0.38, 0.22, 0.72, { ...small, solid: true });
  const ink = s.mat('print', 'F6F4F9');
  const art = g.place([0, 0, 0.46]);
  art.disk(s.mat('print', '0F0D1D'), O, 42.47, 23.24, 0.114, 0.08, 0.35, tiny);
  // A clock with folded ribbons behind it. Each inlay stays on the display plane.
  for (let i = 0; i < 18; i++) {
    let x = (i - 8.5) * 4.12;
    const step = i / 17,
      shade = s.mat('print', [
        54 + 31 * cos(step * 14 - 2),
        22 + 14 * (1 + sin(step * 15)),
        115 + 76 * cos(step * 14 - 2),
      ]);
    const pts = range(15, (t) => [x + (t - 0.5) * 5.85 + 2.68 * sin(3.8 * t + 0.47 * i), 44.1 * t - 22.05, 0.215]);
    art.line(shade, pts, (t) => [0.048, 0.261 + 1.58 * (0.5 + 0.5 * cos(t * 6.4 - i * 0.73))], { m: 8, ref: Z });
  }
  art.disk(c.clear, [0, 0, 0.861], 43.41, 24.32, 0.088, 0.07, 0.726, small);
  const panel = art.place([0, 0.45, 0.36]);
  const hour = [
    [
      [-30, 5.23],
      [-26.24, 8.82],
      [-26.24, -8],
    ],
    [
      [10.2, 8.91],
      [21.02, 8.91],
      [13.42, 1.21],
      [17.66, 1.21],
      [20.46, -0.35],
      [21.04, -3.85],
      [19.94, -6.94],
      [17.44, -8.09],
      [11.66, -8.09],
      [9.81, -6.55],
    ],
    [
      [37.53, 8.91],
      [27.52, 8.91],
      [26.81, 0.61],
      [30.41, 1.97],
      [34.9, 1.47],
      [37.34, -1.13],
      [37.69, -4.46],
      [36.4, -7.2],
      [33.48, -8.09],
      [28.82, -8.09],
      [26.77, -6.48],
    ],
  ];
  for (const row of hour)
    panel.line(
      ink,
      row.map(([x, y]) => [x - 3.32, y, 0]),
      [0.051, 1.08],
      { ref: Z }
    );
  panel.sweep(
    ink,
    range(32, (t) => {
      const a = tau * t,
        round = (v) => Math.sign(v) * abs(v) ** 0.696;
      return [-16.27 + 5.94 * round(cos(a)), 0.4 + 8.61 * round(sin(a)), 0];
    }),
    [0.051, 1.12],
    { m: 8, closed: true, ao: false, ref: Z }
  );
  for (let q of pair) panel.disk(ink, [-1.88, q * 3.86, 0], 1.33, 1.33, 0.061, 0.03, undefined, tiny);
  legend(panel, ink, 'BORK', [0, 16.72, 0], 13.68, 2.69, 0.32);
  for (let i = 0; i < 5; i++)
    panel.disk(i === 2 ? ink : c.dots, [(i - 2) * 3.61, -16.8, 0], 0.765, 0.765, 0.12, 0.06, undefined, tiny);
}
export function bork(s) {
  // Official 160 x 160 x 245 mm enclosure. Top collar, thin separation,
  // seamless wrap and four low isolators are independent shells.
  const c = palette(s);
  const w = 54.88;
  const g = s.at([0, -27.5, 0], Y);
  g.disk(c.fabric, O, w, w, 54.44, 2.51, 7.27, { m: 60, tiles: 157, v: 46, ao: false });
  g.disk(c.dark, [0, 0, 54.26], w - 1.51, w - 1.51, 1.07, 0.4, 6.02, small);
  g.disk(c.base, [0, 0, -54.52], w - 1.71, w - 1.71, 1.1, 0.86, 6.09, small);
  for (let a of pair)
    for (let b of pair) g.disk(c.base, [a * 41.3, b * 41.3, -55.82], 10.23, 10.23, 1.74, 1.31, 4.51, tiny);
  const collar = s.at([0, 54, 0], Y);
  collar.lathe(
    s.mat('mirror', 1, 1.123),
    [
      [-26.86, 0.06, 0.06, 0.04, 0.59],
      [-26.86, w - 1.21, w - 1.21, 6.43, 0.59],
      [-26.56, w - 0.32, w - 0.32, 7.32, 0.83],
      [-26, w, w, 7.64, 0.81],
      [-18, w, w, 7.64, 0.74],
      [-3, w, w, 7.64, 0.57],
      [8, w, w, 7.64, 0.61],
      [19, w, w, 7.64, 0.88],
      [25.94, w, w, 7.64, 0.96],
      [26.53, w - 0.22, w - 0.22, 7.42, 1],
      [26.86, w - 0.9, w - 0.9, 6.74, 0.92],
      [26.86, 0.06, 0.06, 0.04, 0.86],
    ],
    { m: 52, ao: false, solid: true }
  );
  collar.disk(c.al, [0, 0, 26.81], w - 0.97, w - 0.97, 0.28, 0.18, 6.38, { m: 48, ao: false });
  const t = collar.place([0, 0, 27.16]);
  t.disk(c.dark, O, 44.52, 44.52, 0.22, 0.2, undefined, { m: 64, ao: false });
  t.disk(c.pearl, [0, 0, 0.32], 43.62, 43.62, 0.44, 0.23, undefined, { m: 72, ao: false });
  t.torus(c.shine, [0, 0, 0.54], Z, 44.53, 44.53, 0.894, { steps: 72, m: 8, ao: false });
  t.torus(c.light, [0, 0, 1.11], Z, 44.49, 44.49, 0.51, { steps: 72, m: 8, ao: false });
  t.disk(c.dark, [0, 0, 0.75], 27.82, 27.82, 0.258, 0.2, undefined, { m: 48, ao: false });
  t.disk(c.al, [0, 0, 1.01], 27.36, 27.36, 0.31, 0.26, undefined, { m: 52, ao: false });
  for (let x of pair)
    for (let y of pair) t.disk(c.dots, [x * 38.88, y * 39.11, 0], 0.611, 0.611, 0.22, 0.18, undefined, tiny);
  t.disk(c.dots, [39.1, 39.19, 0.072], 4.72, 4.72, 0.21, 0.15, undefined, small);
  t.disk(c.pearl, [39.1, 39.19, 0.28], 4.47, 4.47, 0.24, 0.22, undefined, small);
  t.bar(c.dots, [37.36, 37.72, 0.58], [40.64, 40.79, 0.58], 0.35, no);
  controls(t, c, 18.48, 2.05, 1.36);
  alice(t, c.light, 3.71, 1.72);
  display(s, s.place([0, 54, w - 0.14]), c);
  const back = s.at([0, 0, -w], mul(Z, -1), mul(X, -1));
  back.disk(c.al, [0, 54, -0.36], 40.2, 16.63, 0.84, 0.68, 15.9, { m: 32 });
  back.disk(c.dark, [0, 54, 0.425], 38.68, 15.18, 0.32, 0.16, 14.91, small);
  back.disk(c.base, [0, 54, 0.72], 37.11, 13.96, 0.39, 0.28, 13.91, small);
  back.disk(c.base, [0, -26.98, -0.72], 11.1, 54.26, 1.24, 0.62, 1.34, small);
  for (let [y, w, h] of [
    [-46, 4, 1.56],
    [-57, 6, 2.16],
    [-69, 4.37, 2.99],
  ]) {
    back.disk(c.cord, [0, y, 0.53], w + 0.411, h + 0.36, 0.23, 0.2, h, small);
    back.disk(c.dark, [0, y, 0.82], w, h, 0.24, 0.19, h - 0.39, tiny);
    back.disk(c.base, [0, y, 0.97], w * 0.761, h * 0.34, 0.24, 0.12, 0.29, tiny);
  }
}

// The segmented dots follow the cloth rather than sitting on a flat billboard.
function ledClock(s, c, y, z, unit, curved = true) {
  const haze = s.mat('print', (l) => mix(l[0], l[3], 0.44)),
    light = s.mat('print', (l) => mix(l[0], l[3], 0.74));
  const m = unit;
  const seg = [
    [0, 2, 1, 0],
    [1, 1, 0, 1],
    [1, -1, 0, 1],
    [0, -2, 1, 0],
    [-1, -1, 0, 1],
    [-1, 1, 0, 1],
    [0, 0, 1, 0],
  ];
  function at(x, h) {
    const a = curved ? x / z : 0;
    return s.at([curved ? sin(a) * z : x, y + h, cos(a) * z], [sin(a), 0, cos(a)], [cos(a), 0, -sin(a)]);
  }
  function dot(x, h, hw, hh) {
    let g = at(m * x, m * h);
    const w = hw * m,
      t = hh * m;
    g.disk(haze, [0, 0, 0.018], w * 1.22 + 0.49, t * 1.156 + 0.44, 0.21, 0.176, undefined, tiny);
    g.disk(light, [0, 0, 0.196], w * 1.04, t * 1.04, 0.124, 0.06, undefined, tiny);
    g.disk(c.light, [0, 0, 0.327], 0.78 * w, 0.78 * t, 0.096, 0.07, undefined, tiny);
  }
  for (let [o, digits] of [
    [-5.72, '12'],
    [-1.92, '01643'],
    [1.92, '01623'],
    [5.72, '05623'],
  ]) {
    for (let n of digits) {
      const [x, h, w, v] = seg[+n];
      dot(o + x - 0.72, h, 0.227 + w * 0.455, 0.227 + v * 0.451);
    }
  }
  for (let q of pair) dot(-0.72, q * 0.98, 0.306, 0.306);
}
function pinholes(t, c, r, base, diagonal = false) {
  const n = diagonal ? 4 : 3;
  for (let i = 0; i < n; i++) {
    const a = diagonal ? (pi * (i + 0.5)) / 2 : (i * tau) / 3 + 0.5 * pi;
    t.disk(c.dots, [r * cos(a), r * sin(a), base], 0.619, 0.619, 0.182, 0.128, undefined, tiny);
  }
}
function rear(s, c, y, d) {
  const g = s.at([0, y, -d], mul(Z, -1), mul(X, -1));
  g.disk(c.top, O, 9.47, 4.47, 0.87, 0.59, 4.42, { m: 24 });
  g.disk(c.dots, [0, 0, 0.82], 6.42, 2.29, 0.17, 0.11, 2.21, small);
  g.disk(c.black, [0, 0, 1.01], 5.23, 1.57, 0.17, 0.11, 1.5, tiny);
  g.disk(c.edge, [0, 0, 1.16], 4.4, 0.449, 0.17, 0.14, 0.37, tiny);
}
function buttons(s, c, t, w, p) {
  const soft = s.mat('print', 'D082F4'),
    dark = s.mat('print', '9656B6');
  alice(t, dark, 7.08, p);
  alice(t, soft, 6.64, p + 0.52);
  alice(t, c.light, 6.54, p + 1.01);
  controls(t, c, w * 0.59, 3.49, p, c.base);
  pinholes(t, c, w * 0.74, p, true);
}
export function midi(s) {
  const c = palette(s),
    w = 59.81,
    h = 64.82,
    r = 16.07;
  const g = s.at([0, -3, 0], Y);
  g.lathe(
    c.fabric,
    [
      [-h, 0.1, 0.1, 0.09, 0.32, 0],
      [-h, w - 10, w - 10, r - 9, 0.57, 0],
      [-h + 1, w - 6, w - 6, r - 5, 0.77, 1],
      [-h + 3, w - 3.03, w - 3.03, r - 2, 0.9, 1.65],
      [-h + 5, w - 1.57, w - 1.57, r - 1, 1, 2.6],
      [-h + 10, w, w, r, 1, 4],
      [-h + 48, w, w, r, 1, 19],
      [h - 4, w, w, r, 1, 41.75],
      [h - 1.04, w - 0.609, w - 0.609, r - 0.61, 0.84, 42.65],
      [h, w - 2, w - 2, r - 2, 0.61, 43.4],
      [h, 0.04, 0.04, 0.04, 0.45, 43.5],
    ],
    { m: 64, tiles: 179, solid: true, ao: false }
  );
  g.disk(c.base, [0, 0, -h - 0.49], w - 11, w - 11, 1.68, 1.47, r - 4, small);
  g.disk(c.shine, [0, 0, h + 0.27], w - 1.97, w - 1.97, 1.71, 0.98, r - 2, small);
  g.disk(s.mat('print', 'CB9FFC'), [0, 0, h + 0.08], w - 1.45, w - 1.45, 0.44, 0.24, r - 1, small);
  const top = g.place([0, 0, h + 3.71]);
  top.disk(c.dark, O, w, w, 2.21, 1.18, r, { m: 48, ao: false });
  top.disk(s.mat('metal', '16161B'), [0, 0, 2.09], w - 0.98, w - 0.98, 0.35, 0.31, r - 1, { m: 48, ao: false });
  buttons(s, c, top, w, 2.41);
  ledClock(s, c, 16.5, w, 4.476, false);
  rear(s, c, -53.1, w);
  const mute = s.at([0, 31, -w], mul(Z, -1), mul(X, -1));
  mute.disk(c.base, O, 9.61, 4.54, 1.47, 0.82, 4.27, small);
  mute.disk(c.top, [0, 0, 1.34], 7.7, 3.43, 0.58, 0.34, 3.29, small);
  mute.bar(c.dots, [-1.72, -1.77, 1.98], [1.72, 1.77, 1.98], 0.36, no);
}

function halo(s, t, c, r, z) {
  t.disk(c.shine, [0, 0, z], r - 0.6, r - 0.6, 1.53, 0.61, undefined, { m: 68, ao: false });
  for (let i = 0; i < 32; i++) {
    const col = ['9A69F5', 'E1A0FF', '8F57FD', '9B79F7', 'D89BFF', '8E5CF5', '77DAFF', '9B7FFF'];
    const n = Math.floor(i / 4);
    const rgb = (j) => col[j % 8].match(/../g).map((v) => parseInt(v, 16));
    const ink = s.mat('print', mix(rgb(n), rgb(n + 1), (i % 4) / 4));
    const p = arc(
      [0, 0, z],
      mul(X, r - 0.51),
      mul(Y, r - 0.51),
      ((i - 0.027) * tau) / 32,
      ((i + 1.027) * tau) / 32,
      3
    );
    t.line(ink, p, [1.67, 0.47, 0.44], { ref: Z, m: 12, cap: false });
  }
}
export function mini(s, pro) {
  const c = palette(s),
    w = 76,
    h = pro ? 45.66 : 39.34;
  const g = s.at([0, pro ? -1.13 : 2.23, 0], Y);
  const text = s.mat('braid', 0, 1.02),
    panel = s.mat('rubber', '292930');
  g.lathe(
    text,
    [
      [-h - 3.77, 0.2, 0.2, null, 0.28, 0],
      [-h - 3.77, w - 14, w - 14, null, 0.63, 2],
      [-h - 2.5, w - 9, w - 9, null, 0.78, 3],
      [-h, w - 5, w - 5, null, 0.87, 5],
      [-h + 4.98, w - 1.94, w - 1.94, null, 0.96, 7.28],
      [-h + 11, w - 0.5, w - 0.5, null, 0.98, 10.11],
      [-h + 18, w, w, null, 1, 13.62],
      [0, w, w, null, 1, 0.468 * h + 5.18],
      [h - 3, w, w, null, 1, 0.934 * h + 3.6],
      [h - 1, w - 0.35, w - 0.35, null, 0.87, 0.934 * h + 4.36],
      [h, w - 2, w - 2, null, 0.75, 0.934 * h + 4.97],
      [h, 0.09, 0.09, null, 0.3, 0.934 * h + 5],
    ],
    { m: 72, tiles: 194, solid: true, ao: false }
  );
  g.disk(c.base, [0, 0, -h - 3.49], w - 12, w - 12, 3.39, 2.37, undefined, { m: 60, ao: false });
  g.disk(c.top, [0, 0, -h - 6.91], 48.77, 48.77, 0.67, 0.59, undefined, { m: 52, ao: false });
  const b = g.place([0, 0, h + (pro ? 5.21 : 1.87)]);
  if (pro) halo(s, g, c, w, h + 1.35);
  b.disk(c.dark, [0, 0, -0.72], w - 0.24, w - 0.24, 1.64, 0.78, undefined, { m: 72, ao: false });
  b.disk(panel, [0, 0, 0.14], w, w, 1.64, 1.28, undefined, { m: 72, ao: false });
  alice(b, s.mat('print', '8851A8'), 8.57, 1.33);
  alice(b, s.mat('print', 'D68AFF'), 8.22, 1.94);
  alice(b, s.mat('print', 'F7CAFF'), 7.95, 2.17);
  pinholes(b, c, 44.42, 1.9);
  controls(b, c, 44, 3.51, 1.71, s.mat('metal', 'A6A6AC'));
  rear(s, c, -h + 11.5, w - 0.23);
  let button = s.at([0, h - 11, -w], mul(Z, -1), mul(X, -1));
  button.disk(c.base, O, 6.84, 3.56, 0.99, 0.59, 3.48, small);
  button.disk(c.top, [0, 0, 0.78], 5.89, 2.76, 0.87, 0.73, 2.7, small);
  button.bar(c.dots, [-1.5, -1.6, 1.671], [1.5, 1.61, 1.671], 0.37, no);
  ledClock(s, c, 1.66, w, 6.55);
}
export function lite(s, v) {
  const c = palette(s);
  const g = s.at(O, Y),
    w = 75;
  if (v === 2) {
    g.lathe(
      c.body,
      [
        [-23, 0.09],
        [-23, 74.6],
        [-22.6, 75],
        [-20, 75],
        [7, 74.9],
        [28, 74.02],
        [37, 73.04],
        [43.12, 71.01],
        [47.08, 67.76],
        [48.25, 64.66],
        [48.8, 61.4],
        [48.8, 59.69],
        [48.8, 0.1],
      ],
      { m: 72, solid: true, ao: false }
    );
    g.disk(c.dots, [0, 0, -23], 74.78, 74.78, 0.49, 0.25, undefined, { m: 72, ao: false });
    g.lathe(
      c.top,
      [
        [-48, 0.2],
        [-47.9, 59.27],
        [-47.33, 64.8],
        [-46, 68.86],
        [-43, 72.47],
        [-39.5, 74],
        [-33, 74.91],
        [-23.67, 75],
        [-23.4, 74.61],
        [-23.4, 0.1],
      ],
      { m: 72, solid: true, ao: false }
    );
    g.disk(c.base, [0, 0, -48.5], 62.81, 62.81, 2.77, 2.23, undefined, { m: 56, ao: false });
    g.disk(c.dots, [0, 0, -51.36], 45.16, 45.16, 0.77, 0.57, undefined, { m: 52, ao: false });
    ledClock(s, c, 8.87, w, 6.44);
    pinholes(g, c, 49.66, 48.84);
    controls(g, c, 45.69, 3.68, 48.85);
    alice(g, c.light, 7.01, 49.05);
    rear(s, c, -13.87, 75);
  } else {
    g.disk(c.top, O, w, w, 37.46, 1.63, undefined, { m: 72, ao: false });
    g.disk(c.dots, [0, 0, -37.62], w - 0.7, w - 0.7, 0.51, 0.32, undefined, { m: 60, ao: false });
    g.disk(c.body, [0, 0, -40.45], w - 0.21, w - 0.21, 2.67, 1.33, undefined, { m: 72, ao: false });
    g.disk(c.base, [0, 0, -44.23], w - 5.12, w - 5.12, 2.23, 1.43, undefined, { m: 60, ao: false });
    const top = g.place([0, 0, 37.52]);
    top.disk(c.body, O, w - 1.31, w - 1.31, 0.44, 0.37, undefined, { m: 72, ao: false });
    for (let i = 0; i < 64; i++) {
      const a = (tau * i) / 64;
      const a0 = (t) => [cos(a + t * 0.0141) * (67.17 + t * 2.31), sin(a + t * 0.0141) * (67.17 + t * 2.31), 0.38];
      top.bar(c.dots, a0(-1), a0(1), 0.81, no);
      const p = (t) => [cos(a + t * 0.022) * 74.719, sin(a + t * 0.022) * 74.719, -78 + t * 1.94];
      top.bar(c.dots, p(-1), p(1), 0.74, no);
    }
    alice(top, c.light, 7.04, 0.59);
    controls(top, c, 36.9, 4.91, 0.65, c.dots);
    pinholes(top, c, 49.3, 0.59, true);
    for (let sign of pair) top.bar(c.dots, [sign * 2.14, -31, 0.67], [sign * 2.14, -41, 0.67], 0.93, no);
    top.torus(c.dots, [0, 36, 0.7], Z, 3.1, 4.58, 0.68, { steps: 24, m: 8, ao: false });
    top.bar(c.dots, [-4.78, 31, 0.7], [4.78, 41, 0.7], 0.73, no);
    rear(s, c, -27.2, w);
  }
}
export function second(s) {
  const c = palette(s),
    g = s.at(O, Y),
    w = 57.63,
    d = 46.7,
    h = 83.75;
  g.disk(c.fabric, O, w, d, h, 7.47, 11.73, { m: 48, tiles: 162, v: 73, ao: false });
  g.disk(c.base, [0, 0, -h - 0.38], w - 5.61, d - 5.61, 1.24, 0.94, 8.15, small);
  const t = g.place([0, 0, h]);
  t.disk(c.dark, [0, 0, -0.31], w - 0.51, d - 0.51, 1.89, 1.39, 11.53, { m: 40 });
  for (let i = 0; i < 28; i++) {
    const f = (i + 0.4) / 28;
    const ink = s.mat('print', (l) =>
      mix([27, 22, 39], mix(l[2], l[3], Math.max(0, f - 0.77) * 2.86), Math.min(1, 1.48 * f) ** 1.66)
    );
    const x = w - 2.17 - f * 31,
      y = d - 2.17 - f * 32,
      z = 1.63 + 0.022 * i;
    t.lathe(
      ink,
      [
        [z, x, y, Math.min(9.41 + 11.7 * f, y)],
        [z + 0.034, x - 1.35, y - 1.3, Math.min(9.27 + 11.7 * f, y - 1.31)],
      ],
      { m: 44, ao: false }
    );
  }
  t.disk(c.dark, [0, 0, 2.12], 30.31, 12.89, 0.71, 0.55, 12.7, { m: 44, ao: false });
  controls(t, c, 21.33, 2.02, 2.8, s.mat('metal', '8A868E'));
  alice(t, c.light, 3.82, 3.12);
  rear(s, c, -69, d);
  const b = s.at([0, 61, -d], mul(Z, -1), mul(X, -1));
  b.disk(c.base, O, 10.13, 5.11, 1.67, 0.87, 5, small);
  b.disk(c.top, [0, 0, 1.41], 8.41, 3.84, 0.82, 0.73, 3.82, small);
  b.bar(c.dots, [-1.72, -1.62, 2.28], [1.72, 1.62, 2.28], 0.41, no);
}

function landscape(s, t) {
  // Amber evening sky over three ridges. The silhouette is sampled in panel coordinates.
  const ink = s.mat('print', 'FFFDF7');
  for (let i = 0; i <= 29; i++) {
    const u = i / 29;
    const k = s.mat('print', mix([255, 178, 121], [53, 65, 118], u ** 0.72));
    const y = -16 + 59.66 * u;
    t.sweep(
      k,
      [
        [0, y - 1.18, 0.11 + 0.002 * i],
        [0, y + 1.18, 0.11 + 0.002 * i],
      ],
      [80.08, 0.031, [0.001, 0.92]],
      { ref: X, m: 8, ao: false }
    );
  }
  t.disk(s.mat('print', 'FFDAC0'), [46, -5, 0.28], 9.2, 9.2, 0.08, 0.05, undefined, small);
  for (let i = 0; i < 3; i++) {
    let color = ['795564', '343253', '171B39'][i];
    let path = range(76, (v) => {
      const x = (v - 0.5) * 160.16,
        a = 5 * i;
      const y =
        -4 -
        i * 9.9 +
        10.23 * cos(6.78 * v + a) +
        6.54 * sin(10.15 * v + 1.4 * a) +
        2.49 * sin(48 * v + 1.12 * a) +
        1.34 * cos(156 * v - 2 * a);
      return [[x, (y - 45) * 0.5, 0.64 + i * 0.27], mul(Z, 0.055), mul(Y, (y + 45) * 0.5), null, 1 - 0.32 * v, 0];
    });
    t.loft(s.mat('print', color), path, { m: 12, ao: false });
  }
  const lines = [
    [
      [0, 8],
      [4, 11],
      [4, -4],
    ],
    [
      [10.6, 8.35],
      [12, 10.57],
      [14.26, 11.41],
      [17, 11.25],
      [19, 9.76],
      [19.39, 7.66],
      [18.92, 5.83],
      [10.36, -4],
      [19.93, -4],
    ],
    [
      [27.7, 11.23],
      [36.41, 11.23],
      [30.45, 4.74],
      [34.4, 4.74],
      [36.76, 2.35],
      [36.63, -0.66],
      [35.25, -2.97],
      [32.56, -4.14],
      [29.5, -4.14],
      [27.39, -2.65],
    ],
    [
      [51, 11.31],
      [42.78, 11.31],
      [41.71, 4.11],
      [44.41, 5.18],
      [48.46, 5.18],
      [50.68, 3.78],
      [51.84, 1.46],
      [51.57, -1.42],
      [49.46, -3.53],
      [44.32, -4.16],
      [41.76, -2.78],
    ],
  ];
  for (const a of lines)
    t.line(
      ink,
      a.map(([x, y]) => [(x - 26) * 1.21, y * 1.37 + 1, 1.49]),
      [0.04, 0.927],
      { ref: Z }
    );
  for (let y of [1.86, 9.65]) t.disk(ink, [-3.31, y, 1.51], 0.91, 0.91, 0.13, 0.08, undefined, tiny);
  t.disk(ink, [-65, 32, 1.6], 2.8, 2.8, 0.09, 0.05, undefined, small);
  legend(t, ink, '23', [-54, 32, 1.65], 7.88, 5, 0.425);
  t.torus(ink, [-47.95, 34.84, 1.59], Z, 0.92, 0.92, 0.26, { steps: 12, m: 8, ao: false });
  const tile = t.place([0, -29.42, 1.7]);
  tile.disk(s.mat('print', '3D3851'), O, 38, 7.61, 0.11, 0.07, 3.6, small);
  tile.disk(s.mat('print', 'AB6FA9'), [-30.8, 0, 0.18], 4.85, 4.85, 0.1, 0.06, 1.27, tiny);
  for (let i = 0; i < 2; i++)
    tile.disk(
      i ? s.mat('print', '9B96B8') : ink,
      [-15.62 - i * 2.71, 1.74 - i * 3.39, 0.31],
      7.7 - i * 2.71,
      0.47,
      0.11,
      0.082,
      0.38,
      tiny
    );
  for (let h of [-1, 1])
    for (let x of [8.54, 25.36]) tile.disk(ink, [x + h * 0.76, 0, 0.31], 0.39, 2.05, 0.11, 0.082, 0.38, tiny);
  tile.line(
    ink,
    [
      [15, -2.3, 1],
      [19.01, 0, 1],
      [15, 2.3, 1],
      [15, -2.3, 1],
    ],
    0.48
  );
}
export function duo(s) {
  const c = palette(s),
    w = 49.8,
    d = 32.87;
  const body = s.at([0, -26.51, -7.69], Y);
  body.disk(c.fabric, O, w, d, 49.46, 4.13, 10.67, { m: 52, tiles: 116, v: 41, ao: false });
  body.disk(c.base, [0, 0, -49.41], w - 2.7, d - 2.7, 1.13, 1.1, 9.41, small);
  body.disk(c.shine, [0, 0, -50.55], w - 3, d - 3, 0.76, 0.64, 8.69, small);
  body.disk(c.dark, [0, 0, -51.64], w - 3.11, d - 3.11, 0.72, 0.53, 8.41, small);
  body.disk(c.top, [0, 0, 59.54], w, d, 11.46, 1.66, 10.69, { m: 44 });
  rear(s, c, -63.81, d + 7.69);
  s.puck(c.body, [0, 42, 20], X, 9.21, 9.21, 35.5, 1.51, { m: 48 });
  const tilt = 0.302;
  const t = s.place([0, 24.71, 37.61], X, [0, cos(tilt), -sin(tilt)]);
  t.disk(c.body, O, 88.23, 54.65, 3.99, 2.36, 7.11, { m: 40 });
  t.disk(c.dark, [0, 0, 3.98], 87.29, 53.99, 0.84, 0.76, 6.54, { m: 36, ao: false });
  t.disk(c.black, [0, 50.7, 4.81], 2.11, 2.11, 0.32, 0.19, undefined, small);
  t.disk(c.edge, [0, 50.7, 5.15], 1.28, 1.28, 0.1, 0.05, undefined, tiny);
  t.disk(c.base, [47.1, 54.02, 0.68], 6.22, 1.49, 1.9, 0.75, 1.03, small);
  const back = t.at([0, 0, -3.92], mul(Z, -1), mul(X, -1));
  back.disk(c.body, [0, 19.91, 0.06], 36.65, 11.34, 2.69, 2.36, 10.82, { m: 36 });
  back.disk(c.top, [65, 29, 0.12], 10.98, 4.67, 0.59, 0.42, 4.06, small);
  landscape(s, t.place([0, 0.22, 4.91]));
  t.lathe(
    c.clear,
    [
      [5.07, 86.8, 53.43, 6.71],
      [7.39, 86.74, 53.42, 6.64],
      [7.41, 0.1, 0.1, 0.1],
    ],
    { m: 44, ao: false }
  );
}
