import { X, Y, Z, O, pi, mul, curve, range, sin, cos, mix } from './loft.mjs';

const signs = [-1, 1];
function cylinder(g, k, y, r, h, b = 0.42, m = 36) {
  g.puck(k, [0, y, 0], Y, r, r, h, b, { m });
}
function barrel(g, k, prof, opt = {}) {
  g.place(O, X, Z, Y).lathe(k, prof, { m: 44, ...opt });
}
function cap(g, k, p, r, h, b = 0.22, m = 24) {
  g.puck(k, p, Z, r, r, h, b, { m });
}
function axle(s, k, shade, y, w, hole = 4.9, d = 4) {
  for (let sign of signs) {
    const g = s.at([sign * w, y, 0], mul(X, sign));
    cap(g, shade, O, hole * 1.19, 0.51, 0.29);
    cap(g, k, [0, 0, d * 0.68], hole, d * 0.59, 0.88);
    cap(g, k, [0, 0, d * 1.22], hole * 0.83, 0.44, 0.31);
  }
}
export function hyperx(g, k, p, w) {
  const a = (...paths) => g.label(k, paths, p, w / 24, w / 24, w * 0.022, (x) => -0.026 * x * x);
  a(
    [
      [-10, 3.5],
      [-10, -2.4],
    ],
    [
      [-7, 3.5],
      [-7, -2.4],
    ],
    [
      [-10, 0.6],
      [-7, 0.6],
    ],
    [
      [-5.9, 1.3],
      [-4.5, -0.33],
      [-3, 1.3],
    ],
    [
      [-4.5, -0.33],
      [-4.5, -2.4],
    ],
    [
      [-2, -2.4],
      [-2, 1.3],
      [0.25, 1.3],
      [0.68, 0.35],
      [0.4, -0.47],
      [-2, -0.47],
    ],
    [
      [4.1, -2.4],
      [1.69, -2.4],
      [1.69, 1.3],
      [4.1, 1.3],
    ],
    [
      [1.69, -0.44],
      [3.67, -0.44],
    ],
    [
      [5.27, -2.4],
      [5.27, 1.3],
      [7.26, 1.3],
      [7.59, 0.35],
      [7.15, -0.35],
      [5.27, -0.35],
    ],
    [
      [6.49, -0.35],
      [7.73, -2.4],
    ],
    [
      [4.5, 4.54],
      [12.48, -4.44],
    ],
    [
      [-12, -4.45],
      [-7.86, -3.55],
      [-2.1, -3.0],
      [2.7, -1.62],
      [6.45, -0.78],
      [12.8, 3.7],
    ]
  );
}
export function quad(s, ver) {
  const rgb = ver === 's';
  const hard = s.mat('matte', (a) => a[0], 0.95, -10);
  const alloy = s.mat('metal', 0, 0.82, -11),
    seam = s.mat('rubber', 0, 0.57, -7);
  const bottom = s.mat('rubber', 1, 0.39, -2),
    slot = s.mat('velvet', '0A0A10');
  const grille = s.mat(rgb ? 'led' : 'redLed', 0, 0.96, -10);
  const silver = s.mat('bright', 'AEB1BA');
  const tie = s.mat('cloth', rgb ? '6B6870' : 'CF1522'),
    mark = s.mat('print', (_, i) => (i === 0 ? 'D1D0D0' : '666771'));
  cylinder(s, bottom, -90.1, 36.8, 1.04, 0.52, 48);
  cylinder(s, alloy, -87.55, 38.8, 2.22, 1.22, 52);
  cylinder(s, hard, -85.63, 37.1, 0.46, 0.32, 48);
  const rail = [
    ...[
      [0, -87.4, -13],
      [0, -87.4, -37],
    ],
    ...range(9, (t) => [0, -76.4 - 11 * cos((t * pi) / 2), -37 - 11 * sin((t * pi) / 2)]).slice(1),
    [0, -18.5, -48],
  ];
  s.sweep(alloy, rail, [6.82, 1.76, 0.82], { ref: X, m: 16, cap: true });
  s.disk(hard, [0, -30.1, -47.85], 7.45, 5.25, 2.21, 0.91, 2.55, { m: 20 });
  s.disk(seam, [0, -18.5, -40.1], 8.62, 7.94, 7.76, 1.7, 3.88, { m: 20 });
  s.puck(hard, [0, -17.5, -45.85], X, 7.54, 7.54, 9.21, 0.91, { m: 24 });
  s.puck(alloy, [10, -17.5, -45.85], X, 7.9, 7.9, 1.73, 0.78, { m: 24 });
  const tilt = 0.064;
  const g = s.place([0, -0.4, 0], X, [0, cos(tilt), -sin(tilt)], [0, sin(tilt), cos(tilt)]);
  barrel(g, hard, [
    [-61, 0.01],
    [-61, 13.88],
    [-60.2, 16.74],
    [-59.3, 17.37],
    [-58.02, 18.1],
    [-54, 18.4],
    [-42, 18.68],
    [-2, 18.68],
    [9.7, 18.85],
    [13.8, 19.04],
    [14, 0.01],
  ]);
  cylinder(g, seam, -57, 18.48, 0.43, 0.14);
  cylinder(g, seam, -43.93, 18.85, 0.4, 0.14);
  cylinder(g, hard, -50.42, 18.93, 6.5, 0.55);
  cylinder(g, alloy, 14, 19.15, 2.31, 0.63);
  barrel(
    g,
    grille,
    range(9, (t) => [14.72 + 63.72 * t, 19.12, 19.12, undefined, 1, t * 18]),
    { m: 56, tiles: 32 }
  );
  barrel(g, hard, [
    [77.57, 19.11],
    [78.1, 19.24],
    [84.84, 19.21],
    [86.93, 18.76],
    [88.17, 17.47],
    [88.64, 15.7],
    [88.72, 0.01],
  ]);
  cylinder(g, seam, 88.59, 15.66, 0.34, 0.25);
  // Mute sensor and rear polar-pattern selector.
  g.torus(seam, [0, 89, 1], Y, 2.64, 3.83, 0.4, { m: 8, steps: 16 });
  g.bar(seam, [-2.86, 89, 4], [2.79, 89, -2.9], 0.41);
  g.puck(hard, [0, 4.35, -20.5], Z, 4.48, 4.48, 3.11, 0.49, { m: 20 });
  g.line(
    mark,
    [
      [0, 5.57, -23.6],
      [-0.81, 8.14, -23.6],
    ],
    0.38
  );
  g.disk(slot, [0, -31.32, -18.77], 3.28, 7.32, 1.04, 0.72, 3.24, { m: 20 });
  g.puck(silver, [0, -28.16, -19.96], Z, 1.89, 1.89, 0.17, 0.07, { m: 16 });
  g.puck(slot, [0, -28.16, -20.12], Z, 1.36, 1.36, 0.19, 0.1, { m: 16 });
  g.disk(alloy, [0, -34.58, -20.12], 2.72, 1.21, 0.28, 0.22, 1.05, { m: 16 });
  hyperx(g, mark, [0, 4.1, 19.27], 24);
  // Two separate open rails. The four crossing elastics attach only
  // to the clamps and leave a clear annular gap around the microphone.
  const center = -15.3;
  for (let d of signs) {
    const row = center + d * 6.16;
    barrel(
      g,
      alloy,
      [
        [row - 1.62, 32.22],
        [row - 1.62, 36.59],
        [row - 1.28, 37.2],
        [row + 1.33, 37.2],
        [row + 1.81, 36.64],
        [row + 1.86, 31.8],
        [row + 1.2, 31.35],
        [row - 1.48, 31.35],
        [row - 1.64, 32.35],
      ],
      { m: 52 }
    );
  }
  for (let a of [0, pi / 2, pi, 1.5 * pi]) {
    const u = g.place(O, [cos(a), 0, -sin(a)], Y, [sin(a), 0, cos(a)]);
    u.disk(hard, [0, center, 34.36], 3.45, 5.22, 2.76, 0.68, 1.22, { m: 12 });
    const eye = 30.16;
    for (let sign of signs) {
      const y = center + sign * 17.71;
      const k = u.place(O, [cos(0.65), 0, -sin(0.65)], Y, [sin(0.65), 0, cos(0.65)]);
      k.disk(hard, [0, y, 19.46], 3.59, 3.0, 3.63, 0.6, 1.62, { m: 16 });
      cap(k, seam, [0, y, 23], 2.32, 0.6, 0.3, 12);
      cap(k, alloy, [0, y, 23.44], 1.31, 0.37, 0.16, 12);
      for (let side of signs) {
        const target = [side * 16.93, y - sign * 1.6, 17.6];
        const middle = [side * 21.76, center + sign * 7.35, 25.93];
        u.line(tie, [target, middle, [side * 16.5, center + sign * 7.53, eye]], 0.91, { m: 8 });
      }
    }
  }
  for (let i = 0; i < 5; i++) {
    const a = (i - 2) * 0.177;
    g.ball(mark, [sin(a) * 18.88, -51.8, cos(a) * 18.88], 0.73, 0.55 + 0.33 * i, 0.49, {
      m: 8,
      steps: 4,
      ao: false,
    });
  }
  cap(g, mark, [0, -41.69, 18.85], 0.84, 0.26, 0.11, 12);
}
export function blue(g, k, z, y0 = 39, factor = 0.93) {
  let f = (p) =>
    g.line(
      k,
      p.map(([x, y]) => [x * factor, y * factor + y0, z]),
      0.305 * factor
    );
  f([
    [-5, -2.1],
    [-3.86, 2.25],
    [-3.34, 2.61],
    [-1.95, 2.25],
    [-2.35, 0.82],
    [-4.61, 0.24],
    [-2.37, 0.14],
    [-1.81, -1.17],
    [-3.01, -2.1],
    [-5.9, -1.97],
  ]);
  f([
    [-2.1, -1.47],
    [-0.31, 2.01],
    [-0.16, 2.37],
    [0.03, 1.46],
    [-1.24, -1.46],
    [-0.6, -1.88],
    [0.75, 0.48],
    [0.42, -1.46],
    [1.03, -1.85],
    [2.28, 0.5],
    [1.93, -1.4],
    [2.32, -1.68],
    [4.31, -0.16],
    [4.19, 0.37],
    [3.35, 0.3],
    [2.78, -1.16],
    [3.16, -1.87],
    [4.38, -1.5],
    [5.45, -0.9],
  ]);
}
export function yeti(s) {
  const steel = s.mat('metal', 0, 0.98, 1),
    face = s.mat('metal', 0, 1.05),
    satin = s.mat('matte', 0);
  const dark = s.mat('rubber', 1, 0.75, -4),
    big = s.mat('bright', (l) => mix(l[2], l[1], 0.3));
  const chrome = s.mat('bright', (_, i) => (i === 0 ? 'C4B79F' : '909395')),
    grid = s.mat('grille', (_, i) => ['968F82', '242427', 'E2E0DD', '62676B', '2C2D2F'][i]);
  const brand = s.mat('metal', 'D8CDB8'),
    mute = s.mat('print', 'F04842'),
    hole = s.mat('velvet', '111213');
  cylinder(s, dark, -89, 34.45, 1.38, 0.8, 44);
  barrel(s, satin, [
    [-88.21, 0.01],
    [-88.22, 34.12],
    [-87.98, 35.46],
    [-86.98, 36.51],
    [-84.45, 36.65],
    [-83.35, 36.01],
    [-81.91, 32.64],
    [-80.91, 30.95],
    [-76.82, 28.66],
    [-76.21, 27.45],
    [-75.75, 0.02],
  ]);
  // Bent cast metal base with the characteristic forked bridge.
  for (let d of signs) {
    const end = curve(
      [
        [d * 18.6, -78.1, 0],
        [d * 16.7, -53.4, 0],
        [d * 14.7, -53, 0],
        [d * 2.28, -49, 0],
      ],
      13
    );
    s.sweep(satin, end, (t) => [7.13, 4.48 + 1.32 * t, 2.81], { m: 16, ref: Z, cap: true });
  }
  s.disk(satin, [0, -44.13, 0], 8.44, 9.3, 7.2, 2.73, 4.27, { m: 28 });
  const stand = [
    [-26.13, 14.11, 0],
    [-26.13, -29.6, 0],
    ...range(8, (t) => [-19.61 - 6.52 * cos(t * pi * 0.5), -29.6 - 6.52 * sin(t * pi * 0.5), 0]).slice(1),
    ...range(8, (t) => [19.61 + 6.52 * sin(t * pi * 0.5), -29.6 - 6.52 * cos(t * pi * 0.5), 0]),
    [26.13, 14.11, 0],
  ];
  s.sweep(satin, stand, [6.45, 2.06, 1.41], { m: 16, ref: Z, cap: true });
  for (let d of signs) {
    const side = s.at([d * 25.1, 13.21, 0], mul(X, d));
    cap(side, steel, O, 6.16, 4.94, 0.71);
    cap(side, dark, [0, 0, 3.52], 8.06, 1.13, 0.6);
    cap(side, steel, [0, 0, 6.52], 7.18, 3.32, 0.96);
    cap(side, face, [0, 0, 9.77], 5.96, 0.61, 0.45);
  }
  const h = 0.15,
    g = s.place(O, X, [0, cos(h), -sin(h)], [0, sin(h), cos(h)]);
  barrel(g, steel, [
    [-26, 0.02],
    [-25.92, 15.4],
    [-25.57, 17.11],
    [-24.6, 18.12],
    [-20.74, 19.15],
    [-13.11, 20.1],
    [38.11, 20.84],
    [50.86, 21.15],
    [52, 21.1],
    [52.5, 0.01],
  ]);
  cylinder(g, chrome, 53.71, 21.78, 2.14, 0.71);
  barrel(
    g,
    grid,
    range(18, (t) => [
      55.81 + 34.86 * sin(t * 1.57),
      20.11 * cos(t * 1.57) ** 0.82,
      20.11 * cos(t * 1.57) ** 0.82,
      undefined,
      1,
      31 * t,
    ]),
    { m: 64, tiles: 88 }
  );
  g.puck(big, [0, 39, 20.53], Z, 8.65, 5.88, 1.34, 0.58, { m: 36 });
  g.puck(chrome, [0, 39, 21.79], Z, 7.83, 5.09, 0.64, 0.41, { m: 36 });
  blue(g, hole, 22.6);
  for (let [y, r] of [
    [24.06, 3.61],
    [9.78, 5.61],
  ]) {
    cap(g, dark, [0, y, 20.75], r + 0.52, 0.65, 0.29);
    cap(g, face, [0, y, 22.1], r, y > 20 ? 1.75 : 2.47, 0.76);
  }
  cap(g, mute, [0, 24.06, 23.9], 1.51, 0.21, 0.1, 16);
  g.bar(dark, [-0.38, 11.85, 24.59], [-2.34, 13.92, 24.59], 0.32, { ao: false });
  for (let y of [17, 36]) {
    cap(g, dark, [0, y, -20.56], 6.9, 0.85, 0.47);
    cap(g, satin, [0, y, -22.6], 6.14, 2.69, 0.71);
    g.bar(dark, [0, y + 1.85, -25.31], [0, y + 5.55, -25.31], 0.4);
  }
  for (let [x, r] of [
    [0, 5.6],
    [11, 2.61],
  ]) {
    g.puck(chrome, [x, -26, 0], Y, r, r, 0.5);
    g.puck(hole, [x, -26.67, 0], Y, r * 0.78, r * 0.78, 0.5);
  }
}
