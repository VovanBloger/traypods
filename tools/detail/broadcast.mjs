import { X, Y, Z, O, pi, tau, mul, plus, curve, range, arc, sin, cos, mix } from './loft.mjs';

import { legend } from './lettering.mjs';
const pair = [-1, 1],
  clear = { m: 24, ao: false },
  tiny = { m: 12, ao: false, low: true };
export function materials(s) {
  const light = (l) => l[0][0] > 172;
  return {
    body: s.mat('matte', 0, 0.88),
    shell: s.mat('metal', 0, 0.83),
    base: s.mat('rubber', 0, 0.78),
    bracket: s.mat('metal', 0, 0.85),
    rim: s.mat('bright', 1, 0.84),
    dark: s.mat('rubber', '191920'),
    black: s.mat('velvet', '0E0F10'),
    face: s.mat('metal', '151619'),
    blacktop: s.mat('matte', '19191C'),
    pad: s.mat('sponge', (l) => (light(l) ? '48484D' : '2C2C30')),
    silver: s.mat('bright', 'CCC7B9'),
    grille: s.mat('grille', 0, 0.8),
    ice: s.mat('print', '59ECFF'),
    bright: s.mat('print', 3),
    gold: s.mat('bright', 'D3A977'),
    logo: s.mat('matte', (l) => (light(l) ? '4E4D51' : 'DBDBDB')),
    baseInk: s.mat('matte', 1),
    metal: s.mat('metal', '222224'),
    gasket: s.mat('rubber', '121114'),
  };
}
export function yoke(s, c, { x = 29, y = 8, b = -33, r = 21, d = 6, th = 1.4, k = c.bracket } = {}) {
  const p = [
    [-x, y, 0],
    ...range(16, (t) => [-x + r * (1 - cos(t * 1.57)), b + r * (1 - sin(t * 1.57)), 0]),
    ...range(16, (t) => [x - r * (1 - sin(t * 1.57)), b + r * (1 - cos(t * 1.57)), 0]),
    [x, y, 0],
  ];
  s.sweep(k, p, [d, th, Math.min(th * 0.8, 1)], { ref: Z, m: 12, cap: true });
  for (let q of pair) s.puck(k, [q * x, y, 0], mul(X, q), d, d, th, 0.55, clear);
}
export function hinge(s, c, y, x, r, gap, knob = 2.1) {
  for (let q of pair) {
    let g = s.at([x * q, y, 0], mul(X, q), mul(Z, -q));
    g.disk(c.gasket, [0, 0, -gap / 2], r * 0.788, r * 0.788, gap * 0.5, 0.37, undefined, clear);
    g.disk(c.base, [0, 0, 0.34], r, r, 1.41, 0.61, undefined, clear);
    g.disk(c.shell, [0, 0, knob * 0.72 + 1.06], r * 0.958, r * 0.958, knob, 0.679, undefined, { m: 28 });
    g.disk(c.bracket, [0, 0, knob * 1.7 + 1.09], r * 0.714, r * 0.714, 0.39, 0.27, undefined, clear);
  }
}
export function tabletop(s, c, { base = -87, r = 33, to = -54, h = 4, neck = 5.57 } = {}) {
  let g = s.at([0, base, 0], Y);
  g.disk(c.gasket, [0, 0, -h], r - 1.36, r - 1.36, 0.98, 0.64, undefined, { m: 56, ao: false });
  g.lathe(
    c.bracket,
    [
      [-h, 0.04],
      [-h, r - 1.01],
      [-h + 0.25, r - 0.35],
      [-h + 0.79, r],
      [h - 0.71, r],
      [h - 0.23, r - 0.26],
      [h, r - 1.09],
      [h + 0.13, r - 2.02],
      [h + 0.55, neck + 3.61],
      [h + 0.59, 0.03],
    ],
    { m: 60, solid: true, ao: false }
  );
  g.disk(c.base, [0, 0, h + 2], neck * 1.28, neck * 1.28, 1.77, 0.46, undefined, { m: 28 });
  g.disk(c.shell, [0, 0, (to - base + h) * 0.5], neck, neck, (to - base - h) * 0.5, 0.77, undefined, { m: 32 });
  g.disk(c.base, [0, 0, to - base - 3.38], neck * 1.16, neck * 1.16, 3.38, 0.73, undefined, { m: 32 });
}
export function wind(g, c, start, end, r, k = c.pad) {
  const z = end - 0.36 * r;
  g.lathe(
    k,
    [
      [start, 0.01],
      [start, r - 1.53],
      [start + 0.19, r - 0.85],
      [start + 0.77, r - 0.31],
      [start + 1.69, r],
      [start + 3.51, r],
      [z, r],
      ...range(9, (t) => [z + 0.31 * r * sin(t * 1.571), r * (0.702 + 0.298 * cos(t * 1.57))]).slice(1),
      [end - 0.014 * r, r * 0.39],
      [end, 0.023],
    ],
    { m: 60, solid: true, ao: false }
  );
}
export function socket(g, c, p, r, xlr = true) {
  const t = g.place(p);
  t.disk(c.rim, O, r + 0.46, r + 0.46, 0.42, 0.25, undefined, clear);
  t.disk(c.black, [0, 0, 0.34], r, r, 0.39, 0.29, undefined, clear);
  if (xlr) {
    for (let a of [-0.25 * pi, 0.5 * pi, 1.25 * pi])
      t.disk(
        c.gold,
        [r * 0.56 * cos(a), r * 0.56 * sin(a), 0.89],
        r * 0.094,
        r * 0.094,
        0.47,
        0.22,
        undefined,
        tiny
      );
  }
}
export function usb(g, c, p, w = 3.21) {
  const u = g.place(p);
  u.disk(c.rim, O, w + 0.4, w * 0.45 + 0.42, 0.42, 0.3, w * 0.41, clear);
  u.disk(c.black, [0, 0, 0.35], w, w * 0.45, 0.29, 0.12, w * 0.34, tiny);
  u.disk(c.face, [0, 0, 0.59], w * 0.76, w * 0.13, 0.19, 0.12, w * 0.12, tiny);
}
export function spectrum(s, g, r, z, width, front = false) {
  let ink = ['FE5697', 'FF8E55', 'FFD634', 'FC367A', 'CB37FB', '7A53FC', '6391FF', '43F6CF'];
  let colors = ink.map((x) => x.match(/../g).map((z) => parseInt(z, 16)));
  const n = front ? 17 : 32;
  for (let i = 0; i < n; i++) {
    let a = i / n,
      b = (i + 1.02) / n;
    let f = 8 * a,
      u = Math.floor(f),
      key = s.mat('print', mix(colors[u], colors[(u + 1) % 8], f - u));
    let angle = (t) => (front ? 0.48 + 2.18 * t : t * tau);
    g.sweep(key, arc([0, 0, z], mul(X, r), mul(Y, r), angle(a - 0.0008), angle(b), 5), [width, 0.393, 0.287], {
      m: 8,
      ref: Z,
      cap: false,
      ao: false,
    });
  }
}
function shureLegend(g, c, x, z, w, h, slope = 0) {
  for (let q of pair) {
    let t = g.at([x * q, 0, z], mul(X, q), mul(Z, -q));
    legend(t, c.logo, 'SHURE', [0, 0, 0.23], w, h, 0.129 * h, (u, y) => (-0.5 * y * y) / x - u * q * slope);
  }
}
export function sm7(s) {
  const c = materials(s),
    h = 0.284,
    y = 16;
  const g = s.at([0, y, 0], [0, sin(h), cos(h)]);
  wind(g, c, 5.39, 89.74, 22.65);
  g.lathe(
    c.body,
    [
      [-77.58, 0.03],
      [-77.58, 21.57],
      [-77.36, 22.58],
      [-77.1, 22.91],
      [-76, 22.93],
      [-72, 22.94],
      [-4.33, 22.62],
      [-4.33, 0.1],
    ],
    { m: 56, solid: true }
  );
  g.disk(c.gasket, O, 23.48, 23.48, 5.01, 0.47, undefined, { m: 56 });
  g.disk(c.base, [0, 0, -0.36], 23.79, 23.79, 4.81, 0.36, undefined, { m: 56 });
  g.disk(c.rim, [0, 0, -4.94], 23.88, 23.88, 0.28, 0.21, undefined, { m: 52, ao: false });
  g.disk(c.rim, [0, 0, 4.95], 23.88, 23.88, 0.28, 0.21, undefined, { m: 52, ao: false });
  shureLegend(g, c, 23.79, 0.03, 7.94, 2.24);
  let back = g.at([0, 0, -77.43], mul(Z, -1), mul(X, -1));
  back.disk(c.gasket, O, 21.98, 21.98, 0.71, 0.48, undefined, { m: 44 });
  back.disk(c.blacktop, [0, 0, 0.71], 20.76, 20.76, 0.29, 0.19, undefined, { m: 44 });
  for (let q of pair) {
    back.disk(c.black, [q * 7.12, -2.51, 1.1], 3.48, 7.29, 0.28, 0.13, 0.61, tiny);
    back.disk(c.silver, [q * 7.12, -5.19, 1.52], 2.42, 1.31, 0.57, 0.3, 0.46, tiny);
    back.disk(c.rim, [q * 18, 0, 1.31], 1.19, 1.19, 0.24, 0.17, undefined, tiny);
  }
  legend(back, c.logo, 'SHURE', [0, 12.11, 1.29], 13.75, 3.45, 0.421);
  yoke(s, c, { x: 29.92, y, b: -35.27, r: 26.19, d: 7.88, th: 1.62 });
  hinge(s, c, y, 31.21, 7.78, 8.15, 3.66);
  const post = s.at([0, -36.61, 0], mul(Y, -1));
  post.disk(c.shell, [0, 0, 13.55], 6.93, 6.93, 14.37, 0.69, undefined, { m: 28 });
  post.disk(c.base, [0, 0, 25.7], 9.61, 9.61, 3.31, 0.59, undefined, { m: 32 });
  post.disk(c.black, [0, 0, 29], 6.37, 6.37, 0.337, 0.23, undefined, clear);
  post.disk(c.body, [0, -12.67, 18.08], 6.21, 13.36, 4.99, 0.71, 3.81, clear);
  post.disk(c.shell, [0, -26.13, 17.82], 9.91, 9.91, 10.86, 0.63, undefined, { m: 36 });
  socket(post, c, [0, -26.13, 28.68], 8.42);
  const p0 = g.pv([0, -21.41, -64.11]);
  s.line(c.gasket, curve([p0, plus(p0, [0, -21.61, 0]), [0, -48, -34], [0, -53, -31]]), 1.85, { m: 16 });
}
export function mv7(s) {
  const c = materials(s),
    h = 0.334,
    y = 13;
  const g = s.at([0, y, 0], [0, sin(h), cos(h)]);
  wind(g, c, 3.86, 79.61, 30.92);
  g.lathe(
    c.body,
    [
      [-77, 0.05],
      [-77, 25.21],
      [-76.67, 26.59],
      [-76, 27.36],
      [-74.63, 27.82],
      [-67.33, 28.24],
      [-10, 30.74],
      [-3, 30.88],
      [1.38, 30.84],
      [1.54, 0.15],
    ],
    { m: 56, solid: true }
  );
  g.disk(c.base, [0, 0, -0.33], 31.38, 31.38, 3.62, 0.63, undefined, { m: 60 });
  g.disk(c.gasket, [0, 0, 3.29], 31.42, 31.42, 0.83, 0.31, undefined, { m: 60, ao: false });
  spectrum(s, g, 31.35, 0.13, 1.57, true);
  shureLegend(g, c, 29.63, -36.5, 34.67, 7.94, 0.043);
  let b = g.at([0, 0, -76.99], mul(Z, -1), mul(X, -1));
  b.disk(c.base, O, 25.46, 25.46, 0.98, 0.56, undefined, { m: 44 });
  b.disk(c.face, [0, 0, 0.78], 22.43, 22.43, 0.61, 0.55, undefined, { m: 44 });
  socket(b, c, [0, -7.54, 1.51], 10.59);
  socket(b, c, [8.8, 9.79, 1.56], 2.83, false);
  usb(b, c, [-6.52, 9.79, 1.56], 4.58);
  yoke(s, c, { x: 36.77, y, b: -51.1, r: 35.79, d: 7.56, th: 1.94 });
  hinge(s, c, y, 38.68, 8.39, 9.19, 3.43);
  s.puck(c.bracket, [0, -59.45, 0], Y, 7.69, 7.69, 7.19, 0.53, { m: 32 });
  s.puck(c.bracket, [0, -68.66, 0], Y, 12.33, 12.33, 4.44, 0.67, { m: 32 });
  s.puck(c.black, [0, -73.31, 0], Y, 8.33, 8.33, 0.53, 0.26, { m: 32 });
}

export function roundDial(g, c, p, r, d) {
  let t = g.place(p);
  t.disk(c.gasket, O, r + 0.62, r + 0.62, 0.743, 0.371, undefined, clear);
  t.disk(c.shell, [0, 0, d * 0.5], r, r, d * 0.55, 0.69, undefined, { m: 32, tiles: 52 });
  t.disk(c.base, [0, 0, d * 1.051], r * 0.87, r * 0.87, 0.28, 0.21, undefined, clear);
  t.bar(c.logo, [-0.41 * r, 0.68 * r, d * 1.06 + 0.27], [-0.23 * r, 0.42 * r, d * 1.06 + 0.28], 0.268);
}
export function am8(s) {
  const c = materials(s);
  const a = 0.308,
    g = s.at([0, 18.61, 0], [0, cos(a), -sin(a)]);
  const r = 22.59;
  tabletop(s, c, { base: -85.44, h: 2.75, r: 34.47, to: -44.32, neck: 5.62 });
  yoke(s, c, { y: 13, x: 28.23, b: -43.61, r: 8.21, d: 7.52, th: 1.61 });
  hinge(s, c, 13, 29.84, 7.94, 8.16, 2.47);
  wind(g, c, 17.21, 69.36, 22.44);
  g.disk(c.body, [0, 0, -14.6], r, r, 32.49, 1.28, undefined, { m: 56 });
  g.disk(c.base, [0, 0, -46.6], r + 0.32, r + 0.32, 0.49, 0.3, undefined, { m: 56, ao: false });
  spectrum(s, g, r, -48.29, 1.51);
  g.disk(c.body, [0, 0, -50.27], 22.43, 22.43, 0.72, 0.56, undefined, { m: 52, ao: false });
  const end = g.at([0, 0, -50.8], mul(Z, -1), mul(X, -1));
  end.disk(c.face, O, 19.42, 19.42, 0.48, 0.31, undefined, { m: 44 });
  socket(end, c, [0, -5.83, 0.31], 9.61);
  usb(end, c, [5.27, 8.16, 0.66], 3.74);
  socket(end, c, [-6.88, 8.06, 0.43], 2.36, false);
  const face = g.at([0, -r, -12], mul(Y, -1));
  for (let i of pair) {
    roundDial(face, c, [0, i * 8.29, 0], 5.34, 4.2);
    face.disk(c.rim, [0, i * 8.29 + 6.93, 0.2], 1.19, 1.19, 0.21, 0.08, undefined, tiny);
  }
  face.disk(c.ice, [0, -20.81, 0.24], 1.12, 1.12, 0.31, 0.11, undefined, tiny);
  const back = g.at([0, r, -15], Y);
  legend(back, c.logo, 'FIFINE', [0, 0, 0.38], 19.44, 3.87, 0.35, (x) => (-x * x) / 42.9);
}
export function k688(s) {
  const c = materials(s),
    a = 0.46,
    y = -31;
  const g = s.at([0, y, 0], [0, sin(a), cos(a)]);
  wind(g, c, 20.33, 100.32, 25.32);
  g.disk(c.body, [0, 0, -9.62], 24.51, 24.51, 30.31, 1.39, undefined, { m: 60 });
  g.disk(c.base, [0, 0, -43.89], 24.29, 24.29, 5.31, 1.04, undefined, { m: 56 });
  const port = g.at([0, 0, -49.19], mul(Z, -1), mul(X, -1));
  port.disk(c.face, O, 21.92, 21.92, 0.57, 0.42, undefined, { m: 48 });
  socket(port, c, [6.48, -6.99, 0.61], 9.1);
  usb(port, c, [-8.59, -8.61, 0.8], 4.2);
  socket(port, c, [0, 13.01, 0.78], 2.84, false);
  for (let q of pair) roundDial(port, c, [q * 11.75, 6.03, 0.62], 5.47, 3.87);
  const yokeY = 23;
  for (let q of pair) {
    const top = s.at([q * 42.61, y, 0], mul(X, q));
    top.disk(c.base, O, 7.19, 7.19, 4.25, 0.62, undefined, clear);
    top.disk(c.body, [0, 0, 3.19], 8.87, 8.87, 2.51, 0.74, undefined, clear);
    top.disk(c.shell, [0, 0, 6.11], 7.59, 7.59, 2.22, 0.62, undefined, clear);
  }
  const cradle = s.place(O, X, mul(Y, -1), mul(Z, -1));
  yoke(cradle, c, { x: 43.22, y: -y, b: -yokeY, r: 9.1, d: 9.11, th: 2.4 });
  g.lathe(
    c.bracket,
    [
      [-15.1, 34.48],
      [-15.1, 38.72],
      [-14.1, 39.52],
      [1.22, 39.52],
      [2.1, 38.37],
      [2.1, 34.48],
      [1.37, 34.14],
      [-14.12, 34.14],
      [-15.1, 34.48],
    ],
    { m: 60 }
  );
  for (let i = 0; i < 14; i++) {
    let a = (i * tau) / 14,
      b = ((i + 0.69) * tau) / 14;
    g.bar(c.base, [cos(a) * 24.44, sin(a) * 24.44, -4], [cos(b) * 35.14, sin(b) * 35.14, -11], 1.02);
  }
  for (let q of pair) {
    let t = g.at([0, q * 24.56, 9.04], mul(Y, q), X);
    legend(t, c.logo, 'FIFINE', [0, 0, 0.23], 19.94, 4.04, 0.49, (x) => (-x * x) / 47.36);
  }
  s.puck(c.body, [0, 32, 0], Y, 10.14, 10.14, 8.3, 0.78, { m: 32 });
  s.puck(c.black, [0, 40.28, 0], Y, 6.36, 6.36, 0.51, 0.3, clear);
}
export function ntMini(s) {
  const c = materials(s),
    a = 0.109;
  const frame = s.place([0, 29, 0], X, [0, cos(a), -sin(a)]);
  const g = frame.at(O, Y);
  tabletop(s, c, { r: 43.63, h: 5.73, base: -84.71, to: -60.87, neck: 9.71 });
  yoke(s, c, { y: 18, x: 36.82, b: -58.29, r: 16.31, d: 11.51, th: 2.06 });
  hinge(s, c, 18, 38.48, 10.96, 7.43, 2.67);
  g.disk(c.body, [0, 0, -36.41], 32.99, 22.73, 25.82, 1.09, 20.77, { m: 44 });
  g.disk(c.base, [0, 0, -60.99], 32.73, 22.61, 1.89, 0.72, 20.32, clear);
  g.disk(c.black, [0, 0, 21.85], 32.33, 22.24, 32.56, 1.12, 20.39, { m: 48, ao: false });
  g.disk(s.mat('grille', '242328'), [0, 0, 22.37], 32.73, 22.57, 32.98, 1.11, 20.42, {
    m: 56,
    tiles: 90,
    v: 41,
    ao: false,
  });
  g.disk(c.shell, [0, 0, 55.59], 32.91, 22.68, 1.39, 0.78, 20.67, { m: 40 });
  g.disk(c.dark, [0, 0, 57.04], 30.45, 20.22, 0.31, 0.18, 18.27, { m: 40 });
  const face = frame.place([0, 0, 22.79]);
  legend(face, c.logo, 'RODE', [0, -27, 0.2], 24.5, 5.37, 0.71);
  face.bar(c.logo, [-7.11, -30.64, 0.34], [-0.64, -23.27, 0.34], 0.38);
  face.disk(c.gold, [0, -33, 0.23], 0.996, 0.996, 0.27, 0.14, undefined, tiny);
  for (let x of pair)
    face.disk(x > 0 ? c.ice : c.logo, [x * 5.71, -17.56, 0.075], 0.79, 0.79, 0.27, 0.14, undefined, tiny);
  roundDial(face, c, [0, -47.74, 0], 10.28, 6.64);
  const rear = frame.at([0, -44.13, -22.72], mul(Z, -1), mul(X, -1));
  usb(rear, c, [6, 0, 0.1], 5.16);
  socket(rear, c, [-7, 0, 0.16], 3.54, false);
}
export function sm58(s) {
  const c = materials(s),
    angle = -0.421;
  const g = s.at(O, [sin(angle), cos(angle), 0], [cos(angle), -sin(angle), 0]);
  g.lathe(
    c.body,
    [
      [-91, 0.1],
      [-91, 10.22],
      [-90.44, 10.72],
      [-88, 10.79],
      [-72, 11.29],
      [21.34, 14.86],
      [22.27, 14.93],
      [22.91, 15.25],
      [36.21, 15.32],
      [37.13, 0.16],
    ],
    { m: 48, solid: true }
  );
  g.disk(c.gasket, [0, 0, 36.84], 15.73, 15.73, 2.21, 0.67, undefined, { m: 40 });
  g.disk(c.face, [0, 0, 32.78], 15.44, 15.44, 4.41, 0.44, undefined, { m: 48 });
  const chrome = s.mat('bright', 'BAADA4'),
    grid = s.mat('grille', 'AAA5A0');
  const fleck = s.mat('mesh', '99938B');
  g.lathe(
    grid,
    range(26, (t) => {
      const a = (t - 0.5) * pi;
      return [64.14 + 26.59 * sin(a), 26.57 * cos(a) ** 0.912, 26.57 * cos(a) ** 0.912, null, 1, 46 * t];
    }),
    { m: 72, tiles: 84, solid: true, ao: false }
  );
  g.disk(chrome, [0, 0, 62.99], 27.8, 27.8, 1.86, 0.73, undefined, { m: 68, ao: false });
  g.disk(fleck, [0, 0, 40.81], 18.04, 18.04, 1.52, 0.57, undefined, { m: 48, ao: false });
  g.disk(chrome, [0, 0, 39], 16.38, 16.38, 0.72, 0.6, undefined, { m: 48 });
  for (let q of pair) {
    let t = g.at([0, q * 15.48, 33.7], mul(Y, q), mul(X, -q));
    legend(t, c.logo, 'SHURE', [0, 0, 0.32], 11.7, 2.74, 0.338, (x) => (-0.5 * x * x) / 15.28);
  }
  let port = g.at([0, 0, -91], mul(Z, -1), mul(X, -1));
  socket(port, c, O, 9.06);
  g.puck(c.face, [0, -11.11, -77.25], mul(Y, -1), 1.18, 1.18, 0.61, 0.29, tiny);
}
