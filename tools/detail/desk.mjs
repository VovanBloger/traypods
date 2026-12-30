import { X, Y, Z, O, pi, tau, mul, norm, plus, minus, curve, range, arc, sin, cos, sqrt, mix } from './loft.mjs';

import { materials, roundDial, tabletop, usb, hinge, socket, yoke, wind, spectrum } from './broadcast.mjs';
import { legend } from './lettering.mjs';
import { blue, hyperx } from './microphones.mjs';
const pair = [-1, 1],
  small = { m: 24, ao: false },
  tiny = { m: 12, ao: false, low: true };
function tripod(s, c, y, w, spread = 63) {
  let g = s.at([0, y, 0], Y);
  g.disk(c.face, O, w, w, w * 0.72, 1.26, undefined, { m: 32 });
  g.disk(c.dark, [0, 0, 7], w * 0.798, w * 0.798, 5.28, 1.23, undefined, { m: 28 });
  for (let a of [0.61, 2.706, 4.8]) {
    const p = (r, h) => [r * cos(a), h, r * sin(a)];
    let start = p(w * 0.86, y - 0.73),
      end = p(spread, -83.22);
    let q = norm(minus(start, end));
    s.bar(c.metal, start, end, 2.07, { m: 12 });
    s.puck(c.gasket, plus(end, mul(q, 2.76)), q, 3.06, 3.06, 6.29, 2.14, { m: 16 });
    s.puck(c.face, start, q, 3.26, 3.26, 3.43, 0.87, { m: 16 });
  }
}
export function nano(s) {
  const c = materials(s),
    rim = s.mat('bright', 'BDB6AD');
  const stand = s.at([0, -81, 0], Y);
  stand.lathe(
    c.shell,
    [
      [-8, 0.12],
      [-8, 36],
      [-7.41, 37.6],
      [-6.33, 38.52],
      [-5.41, 38.71],
      [1.3, 36.47],
      [1.94, 35.1],
      [2, 34],
      [2, 0.16],
    ],
    { m: 48, solid: true }
  );
  stand.disk(c.gasket, [0, 0, -8.22], 37.62, 37.62, 1.06, 0.84, undefined, { m: 44 });
  s.disk(c.body, [0, -51, -20], 13.12, 30.1, 5.38, 2.94, 3.42, { m: 24 });
  yoke(s, c, { x: 24.21, y: 5.7, b: -32.74, r: 13, d: 8.19, th: 2.42 });
  hinge(s, c, 5.71, 26.39, 7.89, 7, 3.65);
  const tilt = 0.175,
    g = s.place([0, 6.43, 0], X, [0, cos(tilt), -sin(tilt)]);
  const p = g.at(O, Y);
  p.lathe(
    c.body,
    [
      [-36, 0.04],
      [-36, 14.87],
      [-35, 16.54],
      [-32, 16.94],
      [6, 19.46],
      [38, 20.87],
      [40, 20.72],
      [40, 0.01],
    ],
    { m: 52, solid: true }
  );
  p.disk(rim, [0, 0, 40.16], 21.22, 21.22, 1.43, 0.77, undefined, { m: 48 });
  const grid = s.mat('grille', '827E7D');
  p.lathe(
    grid,
    range(22, (t) => {
      const r = 19.75 * cos(t * pi * 0.5) ** 0.788;
      return [41.6 + 36.8 * sin(t * pi * 0.5), r, r, null, 1, 32 * t];
    }),
    { m: 56, tiles: 84, solid: true, ao: false }
  );
  const tag = g.place([0, 25.67, 20.28]);
  tag.disk(rim, O, 7.93, 5.98, 1.07, 0.68, undefined, { m: 28 });
  tag.disk(c.face, [0, 0, 0.86], 7.22, 5.49, 0.74, 0.41, undefined, small);
  blue(tag, rim, 1.75, 0);
  tag.torus(c.silver, [0, 0, 1.52], Z, 6.69, 4.98, 0.21, { steps: 28, m: 8, ao: false });
  const dial = g.place([0, 6.73, 19.76]);
  dial.disk(c.bright, O, 6.39, 6.39, 0.98, 0.56, undefined, { m: 32 });
  roundDial(dial, c, [0, 0, 0.91], 5.48, 3.74);
  g.disk(c.base, [0, -4.51, -19.29], 5.44, 5.44, 1.86, 0.49, undefined, small);
  for (let q of pair) g.disk(c.dark, [q * 3.04, 11, -19.76], 0.87, 0.87, 0.21, 0.17, undefined, tiny);
  usb(p.at([8, 0, -36], mul(Z, -1)), c, O, 3.59);
}
export function snowball(s) {
  const c = materials(s),
    radius = 45.93,
    y = 38.46;
  tripod(s, c, -44.16, 11.33, 74.92);
  s.puck(c.rim, [0, -23, 0], Y, 5.68, 5.68, 19, 0.34, { m: 32 });
  s.puck(c.face, [0, -15.46, 0], Y, 8, 8, 8, 0.44, { m: 32 });
  const g = s.place([0, y, 0], X, [0, 0.9928, -0.1197]);
  const ink = s.mat('metal', 'B7B3AD'),
    net = s.mat('grille', '28272A');
  g.ball(c.body, O, radius, radius, radius, { m: 64, steps: 36, ao: false });
  g.torus(c.base, O, Z, radius - 0.16, radius - 0.16, 0.56, { m: 8, steps: 64, ao: false });
  for (let q of pair) {
    const face = g.at(O, mul(Z, q), mul(X, q));
    face.lathe(
      net,
      range(15, (t) => {
        const r = 0.07 + t * 33.39;
        return [sqrt((radius + 0.68) ** 2 - r * r), r, r, null, 1, 21 * t];
      }),
      { m: 60, tiles: 88, ao: false }
    );
    face.torus(c.base, [0, 0, 31.34], Z, 33.99, 33.99, 0.97, { m: 8, steps: 60, ao: false });
    for (let i of [-1, 1]) {
      const arcpts = range(32, (t) => {
        let x = (t - 0.5) * 46.67,
          y = i * (23.47 - 0.00877 * x * x);
        return [x, y, sqrt((radius + 1.12) ** 2 - x * x - y * y)];
      });
      face.sweep(c.body, arcpts, [0.926, 3.12, 0.86], { m: 12, cap: true, ref: Z });
    }
  }
  g.disk(c.dark, [0, 0, 44.36], 22.61, 13.84, 2.67, 1.41, undefined, { m: 48 });
  g.disk(c.black, [0, 0, 47.22], 22.39, 13.53, 0.36, 0.25, undefined, { m: 44 });
  g.torus(ink, [0, 0, 47.29], Z, 22.24, 13.71, 1.32, { steps: 54, m: 12, ao: false });
  blue(g, ink, 48.22, 0, 3.24);
  g.disk(c.bright, [0, 36, 29], 2.01, 2.01, 1.59, 0.94, undefined, tiny);
  const rear = g.at([0, 0, -46.3], mul(Z, -1), mul(X, -1));
  rear.disk(c.base, O, 14.7, 14.7, 0.88, 0.41, undefined, { m: 32 });
  usb(rear, c, O, 4.62);
}
export function nt1(s) {
  const c = materials(s),
    a = 0.144;
  const tilt = s.place(O, X, [0, cos(a), -sin(a)]);
  const g = tilt.at(O, Y),
    chrome = s.mat('bright', 'BFB8B0'),
    grid = s.mat('grille', '8A8480');
  g.lathe(
    c.body,
    [
      [-77, 0.01],
      [-77, 18.62],
      [-76.68, 20.45],
      [-75.21, 21.84],
      [-73, 22.54],
      [-60, 22.64],
      [10, 23.54],
      [13, 23.71],
      [13, 0.04],
    ],
    { m: 52, solid: true }
  );
  g.disk(c.shell, [0, 0, 15.53], 24.89, 24.89, 5.16, 1.36, undefined, { m: 52 });
  g.disk(c.face, [0, 0, -81.44], 11.15, 11.15, 4.84, 0.71, undefined, { m: 36 });
  g.disk(c.base, [0, 0, -86.49], 11.81, 11.81, 1.57, 0.54, undefined, { m: 36 });
  socket(g.at([0, 0, -88], mul(Z, -1)), c, O, 8.97);
  g.lathe(
    grid,
    [
      [20.82, 23.51, 20.61, null, 0.71, 0],
      [24, 23.61, 20.59, null, 1, 2.16],
      [66, 23.14, 20.21, null, 1, 32],
      [74, 22.2, 18.68, null, 0.96, 37],
      [79.47, 19.51, 16.55, null, 1, 41],
      [82, 14.36, 12.34, null, 1, 43.39],
      [83.39, 9.65, 7.51, null, 1, 46.53],
      [83.78, 0.01, 0.02, null, 1, 51],
    ],
    { m: 56, tiles: 82, ao: false }
  );
  for (let q of pair) {
    const pts = curve(
      [
        [q * 23.38, 21, 0],
        [q * 23.14, 95.41, 0],
        [q * 24.17, 83.56, 0],
        [0, 84.11, 0],
      ],
      28
    );
    tilt.sweep(chrome, pts, [1.61, 0.91, 0.47], { m: 12, ref: Z, cap: true });
  }
  const face = tilt.place([0, -47.26, 22.9]);
  const text = s.mat('matte', (l) => (l[0][0] > 137 ? '27232B' : 'E2E2DF'));
  legend(face, text, 'RODE', [0, 2.7, 0.21], 11.67, 2.4, 0.39, (x) => -0.022 * x * x);
  legend(face, text, 'NT1', [0, -2.65, 0.21], 10.36, 4.77, 0.52, (x) => -0.022 * x * x);
  face.bar(text, [-6.37, -6.48, -0.14], [6.37, -6.48, -0.14], 0.44);
  tilt.disk(c.gold, [0, 4.12, 23.62], 1.53, 1.53, 0.46, 0.36, undefined, tiny);
}

function glassNet(g, c, r, z1, z2, tiles = 88) {
  const h = z2 - z1;
  g.lathe(
    c.grille,
    [
      [z1, r, r, null, 0.72, 0],
      [z1 + 3, r, r, null, 1, 2.27],
      [z2 - 4, r, r, null, 1, 0.66 * h - 3],
      [z2 - 1, r - 0.288, r - 0.288, null, 0.86, 0.66 * h],
    ],
    { m: 56, tiles, solid: true, ao: false }
  );
  g.disk(c.shell, [0, 0, z2 - 0.46], r + 0.088, r + 0.088, 0.97, 0.69, undefined, { m: 56 });
}
export function at2020(s, x) {
  const c = materials(s),
    a = x ? 0.29 : 0.146;
  const tilt = s.place([0, x ? 14 : 2, 0], X, [0, cos(a), -sin(a)]);
  const g = tilt.at(O, Y),
    w = x ? 19.94 : 25.56,
    h = x ? 12.45 : 17.31;
  const bottom = x ? -55.41 : -80.21,
    top = x ? 69.11 : 80.81;
  g.disk(c.shell, [0, 0, (bottom + h) * 0.5], w, w, (h - bottom) * 0.5, 2.06, undefined, { m: 52 });
  g.disk(c.bracket, [0, 0, h - 4.3], w + 0.41, w + 0.41, 4.39, 0.93, undefined, { m: 52 });
  g.disk(c.base, [0, 0, h + 0.18], w + 0.72, w + 0.72, 1.25, 0.71, undefined, { m: 44 });
  const cover = s.mat('grille', '2A292D');
  glassNet(g, { ...c, grille: cover }, w - 0.12, h + 0.63, top, 88);
  g.disk(c.base, [0, 0, top - 1.36], w + 0.09, w + 0.09, 2.24, 0.89, undefined, { m: 48, ao: false });
  g.disk(s.mat('perf', '232329'), [0, 0, top + 0.91], w - 0.83, w - 0.83, 0.29, 0.19, undefined, {
    m: 44,
    tiles: 16,
    ao: false,
  });
  for (let q of pair)
    g.disk(c.bracket, [q * (w - 0.56), 0, (top + h) * 0.5], 1.56, 2.24, (top - h) * 0.47, 0.98, 1.22, small);
  const logo = tilt.place([0, h - 5.57, w + 0.54]);
  logo.torus(c.logo, O, Z, 2.64, 2.64, 0.28, { m: 8, steps: 20, ao: false });
  logo.line(
    c.logo,
    [
      [-1.65, -1.54, 0.1],
      [0, 1.59, 0.1],
      [1.74, -1.54, 0.1],
      [-1.65, -1.54, 0.1],
    ],
    0.27
  );
  if (x) {
    const glow = s.mat('print', '2F90FF');
    g.disk(glow, [0, 0, h + 2.13], w + 0.1, w + 0.1, 0.576, 0.24, undefined, { m: 48, ao: false });
    for (let y of [-1, -11.45]) {
      let p = tilt.place([0, y, w - 0.2]);
      p.disk(c.black, O, 9.78, 2.57, 0.75, 0.49, 2.31, small);
      p.disk(c.base, [0, 0, 0.58], 6.73, 1.67, 0.71, 0.51, 1.57, small);
      for (let i = -2; i <= 2; i++) p.bar(c.shell, [i * 2, -1.13, 1.36], [i * 2, 1.13, 1.36], 0.32);
    }
    roundDial(tilt, c, [0, -31.17, w], 8.47, 1.86);
    const t = s.at([0, -81.6, -2.71], Y);
    t.lathe(
      c.body,
      [
        [-4.81, 38.03],
        [-4.81, 47.76],
        [-4.12, 49.42],
        [0.49, 49.42],
        [1.2, 48.11],
        [1.3, 37],
        [0.4, 36.42],
        [-4.4, 36.42],
        [-4.81, 38.03],
      ],
      { m: 56 }
    );
    for (let q of pair) {
      s.line(
        c.bracket,
        curve([
          [q * 39, -78.54, -1.44],
          [q * 35, -76, -29],
          [q * 15, -48.5, -22],
          [0, -47.11, -17],
        ]),
        [4.12, 2.6, 1.41],
        { m: 12 }
      );
    }
    s.puck(c.bracket, [0, -48, -15], X, 6.21, 6.21, 14.91, 0.43, { m: 28 });
    g.disk(c.base, [0, 0, bottom - 4.11], 11.51, 11.51, 5.89, 0.81, undefined, { m: 36 });
    usb(g.at([0, 0, bottom - 10], mul(Z, -1)), c, O, 3.16);
  } else {
    g.disk(c.bracket, [0, 0, bottom], w + 0.49, w + 0.49, 2.61, 1.14, undefined, { m: 52 });
    g.disk(c.dark, [0, 0, bottom - 5.21], 12.12, 12.12, 4.31, 0.63, undefined, { m: 40 });
    socket(g.at([0, 0, bottom - 9.41], mul(Z, -1)), c, O, 9.49);
    legend(tilt, c.logo, 'AT2020', [0, -60, w + 0.26], 17.5, 3.1, 0.362, (x) => -0.019 * x * x);
    for (let q of pair) tilt.disk(c.base, [0, -41, w * q], 1.35, 1.35, 0.48, 0.21, undefined, tiny);
  }
}
export function k669(s) {
  const c = materials(s);
  tripod(s, c, -29.86, 10.17, 76.54);
  s.puck(c.body, [0, -10, 0], Y, 6.06, 6.06, 14.24, 0.8, small);
  s.puck(c.base, [0, 1.31, 0], X, 7.91, 7.91, 9.4, 0.6, small);
  s.puck(c.silver, [0, 1.31, 0], X, 3.11, 3.11, 9.64, 0.53, small);
  const h = 0.661;
  const tilt = s.place([0, 1, 0], X, [0, cos(h), -sin(h)]);
  const g = tilt.at(O, Y);
  g.disk(c.base, [0, 0, 9.51], 6.54, 6.54, 7.64, 0.56, undefined, small);
  g.disk(c.shell, [0, 0, 18.11], 16.88, 16.88, 3.79, 1.03, undefined, { m: 44 });
  g.disk(c.body, [0, 0, 34.62], 16.63, 16.63, 14.81, 0.91, undefined, { m: 44 });
  glassNet(g, c, 16.83, 49, 102.31, 68);
  g.disk(c.dark, [0, 0, 50], 16.98, 16.98, 0.81, 0.52, undefined, { m: 40 });
  roundDial(tilt, c, [0, 34.93, 16.64], 5.67, 3.24);
  legend(tilt, c.logo, 'FIFINE', [0, 44.16, 16.86], 13.31, 2.66, 0.363, (x) => -0.031 * x * x);
  tilt.line(
    c.logo,
    arc([0, 34.69, 16.48], mul(X, 7.51), mul(Y, 7.81), -0.54, pi + 0.54, 26).map(([x, y, z]) => [
      x,
      y,
      z - 0.031 * x * x,
    ]),
    0.27
  );
}
export function podmic(s) {
  const c = materials(s),
    y = 4,
    h = 0.382;
  const g = s.at([0, y, 0], [0, sin(h), cos(h)]);
  g.disk(c.body, [0, 0, -3.19], 34.72, 34.72, 22.81, 3.23, undefined, { m: 56 });
  g.disk(c.base, [0, 0, -26.02], 31.69, 31.69, 1.17, 0.95, undefined, { m: 52 });
  g.disk(c.body, [0, 0, -37.11], 12.88, 12.88, 10, 0.59, undefined, { m: 40 });
  socket(g.at([0, 0, -47.11], mul(Z, -1)), c, O, 10.16);
  const grid = s.mat('grille', (l) => (l[0][0] > 125 ? '85817E' : '272C31'));
  glassNet(g, { ...c, grille: grid }, 32.14, 18, 95, 117);
  g.disk(s.mat('perf', '454342'), [0, 0, 95.41], 31.72, 31.72, 0.71, 0.58, undefined, {
    m: 52,
    tiles: 15,
    ao: false,
  });
  for (let z of [21, 43.53, 66.21, 88.89]) {
    g.disk(c.base, [0, 0, z], 33.51, 33.51, 3.26, 1.378, undefined, { m: 52, ao: false });
    g.disk(c.shell, [0, 0, z], 33.72, 33.72, 2.41, 0.91, undefined, { m: 48, ao: false });
  }
  for (let q of pair) {
    g.disk(c.body, [q * 32.17, 0, 53.48], 1.39, 5.11, 35.71, 0.69, 1.1, small);
    let t = g.at([q * 33.56, 0, 55], mul(X, q), mul(Y, -1));
    legend(t, c.logo, 'RODE', [0, 0, 0.13], 8.66, 2.71, 0.463);
  }
  g.disk(c.gold, [0, 34.69, 0.14], 2.24, 2.24, 0.42, 0.37, undefined, tiny);
  yoke(s, c, { x: 44.13, y, b: -53.99, r: 15.68, d: 6.69, th: 1.36 });
  hinge(s, c, y, 44.91, 10.9, 11.83, 7.48);
  s.puck(c.base, [0, -65.1, 0], Y, 9.98, 9.98, 16.36, 0.84, { m: 36 });
  s.puck(c.black, [0, -81.19, 0], Y, 6.86, 6.86, 0.46, 0.21, small);
}

export function seiren(s, newer) {
  const c = materials(s),
    h = 0.12;
  const g = s.place([0, 22, 0], X, [0, cos(h), -sin(h)]),
    t = g.at(O, Y);
  tabletop(s, { ...c, shell: c.body }, { base: -80.37, h: 5.76, r: 42.62, to: -42.19, neck: 6.29 });
  s.puck(c.body, [0, -38.71, 0], Y, 8, 8, 11.71, 0.83, small);
  t.lathe(
    c.body,
    [
      [-62, 0.02],
      [-62, 8.54],
      [-61, 13.28],
      [-58.1, 18],
      [-54.5, 22],
      [-48.64, 26.1],
      [-43.04, 28.43],
      [-37, 29.88],
      [-31, 30.34],
      [-12, 30.42],
      [-9.5, 30.39],
      [-9.1, 0.02],
    ],
    { m: 52, solid: true }
  );
  t.disk(c.base, [0, 0, -8.36], 30.47, 30.47, 1.24, 0.41, undefined, { m: 48, ao: false });
  t.disk(c.shell, [0, 0, -4.22], 30.62, 30.62, 4.17, 1.06, undefined, { m: 56, ao: false });
  const net = s.mat('grille', (l) => (l[0][0] > 149 ? mix(l[0], [143, 138, 133], 0.482) : '38363C'));
  t.lathe(
    net,
    [
      [0, 30.49, 30.49, null, 0.77, 0],
      [1.21, 30.44, 30.44, null, 0.96, 1],
      [29.77, 30.42, 30.42, null, 1, 24.45],
      ...range(16, (u) => {
        let a = u * pi * 0.5;
        return [29.78 + 31.6 * sin(a), 30.44 * cos(a), 30.44 * cos(a), null, 1, 24.45 + 31 * u];
      }).slice(1),
    ],
    { m: 64, tiles: 117, solid: true, ao: false }
  );
  if (newer) {
    t.disk(c.base, [0, 0, 59.33], 11.11, 11.11, 1.56, 0.88, undefined, { m: 28 });
    t.disk(c.shell, [0, 0, 60.75], 10.66, 10.66, 0.77, 0.45, undefined, small);
    t.bar(c.logo, [-2.42, -2.67, 61.57], [2.42, 2.67, 61.57], 0.63, { ao: false });
  }
  const mark = g.at([0, -4.37, 30.68], Z);
  legend(mark, c.logo, 'RAZER', O, 15.21, 2.9, 0.346, (x) => -0.017 * x * x);
  g.disk(c.gasket, [0, -17.89, 30.42], 1.69, 1.69, 0.31, 0.29, undefined, tiny);
  g.disk(c.bright, [0, -17.89, 30.75], 1.08, 1.08, 0.26, 0.11, undefined, tiny);
  usb(g.at([0, -19, -30.21], mul(Z, -1)), c, O, 4.7);
}
function elgato(t, k, p, r, warp = () => 0) {
  const a = arc(p, mul(X, r), mul(Y, r), 0.59, tau - 0.57, 31).map(([x, y, z]) => [x, y, z + warp(x - p[0])]);
  const b = [
    [0.81, 0.42],
    [0.96, 0.08],
    [0.8, -0.5],
    [-0.39, -0.75],
    [-0.39, 0.36],
    [0.28, -0.04],
    [-0.39, -0.43],
  ].map(([x, y]) => plus(p, [r * x, r * y, warp(x * r)]));
  t.line(k, a, 0.092 * r);
  t.line(k, b.slice(4).concat([b[4]]), 0.082 * r);
}
export function wave(s, v) {
  const c = materials(s),
    dx = v === 'dx',
    w = dx ? 32.51 : 26.91,
    d = dx ? 27.72 : 14.74;
  let a = dx ? 0.39 : 0.114,
    y = dx ? 12 : 23;
  const g = s.place([0, y, 0], X, [0, cos(a), -sin(a)]);
  const t = g.at(O, Y),
    r = dx ? 14.6 : 8.34;
  if (!dx) {
    tabletop(s, c, { base: -83.19, h: 4.71, r: 38.24, to: -48.76, neck: 7.39 });
    const b = 4.21;
    yoke(s, c, { y: b, x: 31.45, b: -49, r: 11.94, d: 6.73, th: 1.73 });
    hinge(s, c, b, 33, 7.67, 7.42, 2.9);
  } else {
    g.disk(c.base, [0, -58, 0], w - 2, 2.37, d - 1.96, 1.22, 1.91, small);
    s.puck(c.face, [36, -20, 0], X, 10.65, 10.65, 5.1, 1.12, small);
    s.puck(c.base, [43, -20, 0], X, 8.67, 8.67, 3.1, 1.11, small);
    s.disk(c.shell, [38, -42, 0], 2.44, 23.83, 8.06, 1.43, 2.06, small);
    s.puck(c.shell, [37, -72.61, 0], Y, 12.1, 12.1, 11.4, 1.26, { m: 32 });
    s.puck(c.gasket, [37, -84, 0], Y, 8.19, 8.19, 0.37, 0.27, small);
  }
  t.disk(c.bracket, [0, 0, -34.59], w, d, 23.67, 2.41, r, { m: 44 });
  const net = s.mat('grille', (l) => (l[0][0] > 151 ? '363539' : '242327'));
  t.disk(net, [0, 0, 22.14], w - 0.07, d - 0.044, 33.81, 3.66, r, { m: 44, tiles: 98, v: 52, ao: false });
  if (dx) {
    t.disk(c.bracket, [0, 0, 56.16], w - 1.47, d - 1.58, 2.74, 1.83, r - 1.36, { m: 40 });
    t.disk(s.mat('perf', '282829'), [0, 0, 58.88], w - 2.94, d - 3.12, 0.32, 0.25, r - 2.37, {
      m: 40,
      tiles: 17,
      ao: false,
    });
    g.disk(c.body, [0, -45, d], 13.36, 5.67, 0.88, 0.63, 0.71, small);
    legend(g, c.logo, 'WAVE DX', [0, -45, d + 0.98], 19.41, 3, 0.46);
    socket(t.at([0, 0, -60.23], mul(Z, -1)), c, O, 10.13);
  } else {
    for (let q of pair) g.disk(c.shell, [q * (w - 0.26), 20.41, 0], 0.91, 32.54, 5.7, 0.63, 0.72, small);
    t.disk(c.body, [0, 0, 55.77], w - 0.61, d - 0.47, 2.31, 1.09, r, { m: 36 });
    t.disk(c.base, [0, 0, 58.22], 10.34, 4.73, 0.34, 0.19, 4.42, small);
    g.disk(c.face, [0, 35.23, d], 6.47, 6.47, 0.89, 0.61, undefined, small);
    elgato(g, c.silver, [0, 35.23, d + 1.1], 4.02);
    let f = g.place([0, -42.41, d + 0.15]);
    f.disk(c.bright, O, 8.91, 8.91, 0.61, 0.53, undefined, { m: 36 });
    roundDial(f, c, [0, 0, 0.58], 7.9, 5.42);
    for (let i = -3; i < 4; i++)
      f.disk(i < 0 ? c.silver : c.rim, [i * 4.11, 21.48, 0.13], 0.775, 0.775, 0.24, 0.19, undefined, tiny);
    for (let i = -1; i < 2; i++) f.disk(c.base, [i * 5.41, 13.98, 0], 1.62, 1.62, 0.21, 0.13, undefined, tiny);
    usb(g.at([4, -43, -d], mul(Z, -1)), c, O, 4.2);
    socket(g.at([-9, -43, -d], mul(Z, -1)), c, O, 2.91, false);
  }
}
export function cast(s, solo) {
  const c = materials(s),
    h = solo ? 0.158 : 0.221;
  const g = s.place([0, 17, 0], X, [0, cos(h), -sin(h)]);
  const t = g.at(O, Y),
    r = solo ? 25.7 : 20.94;
  tabletop(s, c, { base: -85.66, h: 3.08, r: solo ? 39.68 : 42.73, to: solo ? -30.12 : -38.78, neck: 6.37 });
  t.lathe(
    c.body,
    [
      [-56, 0.1],
      [-55.17, r - 10],
      [-54, r - 6],
      [-51.25, r - 2.17],
      [-46.1, r - 0.52],
      [-34.81, r],
      [1, r],
      [2, 0.12],
    ],
    { m: 52, solid: true }
  );
  if (solo) {
    const net = s.mat('grille', (l) => (l[0][0] > 154 ? '9CA1AA' : '2D2C30'));
    t.lathe(
      net,
      [
        [3.44, r, r, null, 0.8, 0],
        [8.71, r, r, null, 1, 4],
        [46.25, r, r, null, 1, 28],
        ...range(14, (p) => [
          46.25 + 18.02 * sin(pi * p * 0.5),
          r * cos(pi * p * 0.5) ** 0.66,
          r * cos(pi * p * 0.5) ** 0.66,
          null,
          1,
          28 + 22 * p,
        ]).slice(1),
      ],
      { m: 60, tiles: 94, ao: false }
    );
    t.disk(c.shell, [0, 0, 2.74], r + 0.61, r + 0.61, 2.66, 1.46, undefined, { m: 52, ao: false });
    t.disk(c.base, [0, 0, 63.49], 12.82, 12.82, 0.92, 0.72, undefined, { m: 36 });
    t.disk(c.body, [0, 0, -24.82], r + 3.78, r + 3.78, 7.19, 2.63, undefined, { m: 52, ao: false });
    g.disk(c.base, [0, -36.38, -26.26], 9.28, 15.44, 7.24, 3.43, 4.79, small);
    s.line(
      c.body,
      [
        [0, -37, 0],
        [0, -36, -28],
        [0, -16, -29],
      ],
      [8.13, 3.66, 2.74],
      { m: 16 }
    );
    g.disk(c.bright, [0, -0.12, r + 0.65], 1.58, 1.58, 0.46, 0.28, undefined, tiny);
    hyperx(g, c.logo, [0, -10.61, r + 0.33], 26.18);
  } else {
    glassNet(t, c, r, -5.24, 66.52, 62);
    t.disk(c.base, [0, 0, 66.42], r + 0.1, r + 0.1, 1.81, 1.16, undefined, { m: 44 });
    t.disk(c.shell, [0, 0, 68.17], 13.96, 13.96, 0.49, 0.37, undefined, { m: 32 });
    t.disk(c.gasket, [0, 0, -5.17], r + 0.52, r + 0.52, 2.15, 0.49, undefined, { m: 48, ao: false });
    spectrum(s, t, r + 0.29, -5.1, 1.53);
    roundDial(g, c, [0, -5.18, r + 0.5], 6.17, 3.68);
    t.lathe(
      c.bracket,
      [
        [-35, 31],
        [-35, 38],
        [-34, 39],
        [-23, 39],
        [-22, 38],
        [-22, 31],
        [-23, 30],
        [-34, 30],
        [-35, 31],
      ],
      { m: 52 }
    );
    for (let i = 0; i < 14; i++) {
      let a = (i * tau) / 14;
      t.bar(c.base, [r * cos(a), r * sin(a), -29], [31 * cos(a + 0.476), 31 * sin(a + 0.476), -29], 1.11);
    }
    s.disk(c.shell, [0, -26.3, 25.19], 5.21, 15.28, 5.74, 1.82, 2.69, small);
    s.bar(c.bracket, [0, -39, 0], [0, -39, 27], [6.74, 3.2, 1.83], { m: 12 });
    hyperx(g, c.logo, [0, -15, r + 0.49], 15.26);
  }
  usb(t.at([0, 0, -56], mul(Z, -1)), c, O);
}

function shock(t, c, r, z, d) {
  let w = 1.641 * r;
  for (let q of pair)
    t.lathe(
      c.bracket,
      [
        [z + q * (d - 1), w - 3.5],
        [z + q * (d + 1), w - 3.21],
        [z + q * (d + 1.53), w - 0.32],
        [z + q * (d + 0.96), w + 0.96],
        [z + q * (d - 0.58), w + 0.96],
        [z + q * (d - 1), w - 3.5],
      ],
      { m: 48 }
    );
  for (let i = 0; i < 12; i++) {
    const a = (i * tau) / 12;
    const p = (v, y, r) => [r * cos(v), r * sin(v), z + y];
    t.bar(c.shell, p(a, -d, w - 0.97), p(a, d, w - 0.97), 1.241);
    for (let q of pair) t.bar(c.base, p(a, q * d, w - 0.78), p(a + q * 0.51, -q * d, r - 0.251), 0.81);
  }
  t.disk(c.base, [0, 0, z], r + 1.06, r + 1.06, d + 1.16, 1.64, undefined, { m: 40 });
}
export function podcast(s, maono) {
  const c = materials(s),
    r = maono ? 28.2 : 25.6;
  const h = maono ? 0.32 : 0.15;
  const g = s.place([0, -4.51, 0], X, [0, cos(h), -sin(h)]);
  const t = g.at(O, Y);
  const foam = s.mat('sponge', (l) => (l[0][0] > 158 ? 'D3D3D9' : '2A292D'));
  wind(t, c, 5.29, 88.72, r + 0.21, foam);
  t.disk(c.body, [0, 0, -32], r, r, 37.34, 1.38, undefined, { m: 48 });
  t.disk(c.base, [0, 0, -67.34], r + 0.44, r + 0.44, 3.37, 0.83, undefined, { m: 48 });
  spectrum(s, t, r, maono ? 2.31 : -64.71, 1.87);
  const pos = maono ? -23.16 : -17.43;
  roundDial(g, c, [0, pos, r], 11.22, 7.87);
  const led = s.mat('print', maono ? '69F699' : '4DE466');
  g.torus(led, [0, pos, r + 8.28], Z, 9.33, 9.33, 0.792, { m: 8, steps: 48, ao: false });
  g.disk(c.base, [0, pos - 18.42, r + 0.03], 3.29, 3.29, 0.42, 0.32, undefined, small);
  const y = maono ? -53.26 : -50.91;
  shock(t, c, r, y, 8.11);
  const socketed = t.at([0, 0, -70.72], mul(Z, -1));
  socket(socketed, c, [-6.94, -3.24, 0.13], 11.1);
  usb(socketed, c, [8.55, 8.27, 0.13], 5.13);
  socket(socketed, c, [11, -7.38, 0.33], 3.21, false);
  for (let q of pair) {
    const a = t.at([r * q, 0, -18], mul(X, q), Z);
    legend(a, c.logo, maono ? 'MAONO' : 'FIFINE', [0, 0, 0.41], 23.1, 5.29, 0.63, (_, v) => (-v * v) / (2 * r));
  }
  const end = g.place([-1.7 * r, y, 0]);
  end.puck(c.bracket, O, X, 7.81, 7.81, 7.53, 0.92, small);
  end.disk(c.base, [-6.61, -18, 0], 4.71, 18.27, 7.9, 1.42, 3.93, small);
  end.puck(c.dark, [-6.61, -35.44, 0], Y, 10.61, 10.61, 4.28, 0.49, small);
  end.puck(c.black, [-6.61, -39.69, 0], Y, 7.31, 7.31, 0.56, 0.52, small);
}
export function pop(s, maono) {
  const c = materials(s),
    r = maono ? 25.21 : 23.71,
    y = maono ? 1.19 : 11.31,
    h = maono ? 0.129 : 0.256;
  const g = s.place([0, y, 0], X, [0, cos(h), -sin(h)]);
  const t = g.at(O, Y);
  const net = s.mat('led', (l) => (l[0][0] > 154 ? '97989D' : '25262A')),
    black = s.mat('matte', '19181F');
  const z = maono ? 77.46 : 74.16;
  t.lathe(
    net,
    [
      [3.51, r, r, null, 1, 0],
      [9.39, r, r, null, 1, 2.1],
      [z - 3, r, r, null, 1, 19],
      [z, r - 0.77, r - 0.77, null, 1, 20],
    ],
    { m: 56, tiles: 71, solid: true, ao: false }
  );
  t.disk(c.shell, [0, 0, z + 1.09], r + 0.14, r + 0.14, 2.61, 1.6, undefined, { m: 52 });
  t.disk(c.base, [0, 0, z + 3.61], r * 0.894, r * 0.894, 0.47, 0.41, undefined, { m: 44 });
  t.disk(c.body, [0, 0, -8.43], r, r, 13.52, 2.09, undefined, { m: 44 });
  t.disk(c.base, [0, 0, -24.64], r - 2.73, r - 2.73, 6.84, 1.29, undefined, { m: 40 });
  shock(t, c, r, -7.48, 6.33);
  const screen = g.place([0, 41, r + 16.4]);
  screen.disk(black, O, 22.21, 38.84, 0.96, 0.61, 9.82, { m: 36 });
  screen.disk(s.mat('perf', '3B3A40'), [0, 0, 1.05], 19.9, 36.61, 0.42, 0.21, 8.21, {
    m: 40,
    tiles: 19,
    ao: false,
  });
  screen.bar(c.base, [-12, -36.44, 0], [-12, -45.44, 0], 1.34);
  screen.bar(c.base, [12, -36.44, 0], [12, -45.44, 0], 1.34);
  if (maono) {
    screen.line(
      c.logo,
      [
        [-14.9, 0, 1.69],
        [-9.7, 0, 1.69],
        [-6, 8, 1.69],
        [-2.6, -4, 1.69],
        [1.11, 15, 1.69],
        [4.62, -10.41, 1.69],
        [8.87, 0, 1.69],
        [14, 0, 1.69],
      ],
      0.68
    );
    const p = s.at([0, -81, 0], Y);
    p.disk(c.shell, O, 49.31, 42.38, 4.41, 2.74, 17.34, { m: 44 });
    p.disk(c.gasket, [0, 0, -4.46], 47.34, 40.41, 0.97, 0.62, 16.42, { m: 40 });
    s.disk(c.body, [-43.19, -39.13, 0], 4.83, 38.64, 8.96, 1.11, 3.94, small);
    s.puck(c.bracket, [-43.19, -5, 0], X, 7.71, 7.71, 11.41, 1.11, small);
    s.puck(c.base, [-55.88, -5, 0], X, 6.79, 6.79, 3.48, 0.59, small);
  } else {
    const smile = s.mat('print', 'DD4759');
    for (let q of pair) screen.disk(smile, [q * 13.43, -13.94, 1.61], 1.34, 1.34, 0.22, 0.16, undefined, tiny);
    screen.line(
      smile,
      curve([
        [-9.46, -16.26, 1.63],
        [-3.21, -21.99, 1.63],
        [3.21, -21.99, 1.63],
        [9.46, -16.26, 1.63],
      ]),
      0.79
    );
    tripod(s, c, -38.96, 8.23, 63.22);
    s.puck(c.bracket, [0, -7, -25], Y, 6.44, 18.47, 8.25, 1.1, small);
    s.line(
      c.shell,
      [
        [0, -30, 0],
        [0, -26, -33],
        [0, -6, -42],
      ],
      [6.61, 3.89, 1.76],
      { m: 12, ref: X }
    );
    s.puck(c.base, [0, -8, -39], X, 7.41, 7.41, 13.09, 1.06, small);
  }
  usb(t.at([0, 0, -31.47], mul(Z, -1)), c, O, 4.41);
}
