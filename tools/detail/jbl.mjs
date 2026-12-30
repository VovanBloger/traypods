import {
  X,
  Y,
  Z,
  O,
  pi,
  tau,
  mul,
  norm,
  plus,
  minus,
  dot,
  cross,
  curve,
  range,
  arc,
  sin,
  cos,
  mix,
} from './loft.mjs';

// Raised characters on a round woven sleeve. Each cross section follows
// the front radius. A thin second layer is the coloured rubber undercut.
export function relief(s, ink, shadow, R, size, offset = 0) {
  for (let [k, depth, thick] of [
    [shadow, 0.32, 1.09],
    [ink, 1.24, 1],
  ]) {
    const p = (x, y, z = 0) => {
      const a = (y * size * 1.095 + offset) / R;
      return [x * size, sin(a) * (R + depth + z), cos(a) * (R + depth + z)];
    };
    const stroke = (path, w) => {
      const rings = path.map(([x, y], i) => {
        const before = path[Math.max(i - 1, 0)],
          after = path[Math.min(i + 1, path.length - 1)];
        const t = norm([before[1] - after[1], after[0] - before[0], 0]);
        const v = (y * size * 1.095 + offset) / R;
        const dir = [0, sin(v), cos(v)];
        const u = mul(
          [t[0], cos(v) * t[1], -sin(v) * t[1]],
          ((typeof w === 'function' ? w(i) : w) * size * thick) / 2
        );
        return [p(x, y), u, mul(dir, k === ink ? 0.52 : 0.88), 0.16];
      });
      const tip = ([a, b, c]) => [a, mul(b, 0.02), mul(c, 0.02), 0.001];
      s.loft(k, [tip(rings[0]), ...rings, tip(rings.at(-1))], { m: 12, ao: false });
    };
    const glyph = (x, y, r) =>
      s.puck(
        k,
        p(x, y),
        [0, sin((y * size + offset) / R), cos((y * size + offset) / R)],
        r * size * thick,
        r * size * thick,
        0.66,
        0.13,
        { m: 20, ao: false }
      );
    stroke(
      [
        [-18.3, 12.5],
        [-18.3, 10.6],
        [-18.3, 6.5],
        [-18.3, 2.8],
      ],
      (i) => [7.1, 5.76, 2.71, 0.16][i]
    );
    glyph(-18.3, -0.7, 2.43);
    stroke(
      [
        [-9.7, 12.48],
        [-9.7, 8],
        [-9.7, 4],
        [-9.7, 0],
        [-9.7, -5.2],
        [-9.7, -7],
        [-9.97, -8.65],
        [-10.73, -9.71],
        [-12.17, -10.4],
        [-14.17, -10.41],
        [-16, -10.11],
        [-17.57, -9.1],
        [-18.27, -7.73],
        [-18.27, -4.3],
      ],
      4.52
    );
    stroke(
      [
        [-2.72, 12.49],
        [-2.72, 7],
        [-2.72, 1],
        [-2.72, -5],
        [-2.72, -12.61],
      ],
      4.76
    );
    for (let d of [1, -1]) {
      const h = 5.27 * d;
      stroke(
        [
          [-3.0, 2 * h],
          [-0.16, 2 * h],
          [2.59, 2 * h],
          [4.2, h * 1.92],
          [5.14, h * 1.74],
          [5.54, h * 1.49],
          [5.55, h],
          [5.54, h * 0.55],
          [5.18, h * 0.29],
          [4.23, h * 0.098],
          [2.95, 0],
          [0.1, 0],
          [-3.0, 0],
        ],
        3.84
      );
    }
    stroke(
      [
        [12.62, 12.48],
        [12.62, 6],
        [12.62, 0.5],
        [12.62, -6],
        [12.62, -12.53],
      ],
      4.71
    );
    stroke(
      [
        [11.7, -10.57],
        [21.83, -10.57],
      ],
      3.91
    );
    stroke(
      [
        [20.07, -11.52],
        [20.07, -5.65],
      ],
      3.53
    );
  }
}
function strap(s, k, accent, x, r, long) {
  const a = [x - 5, r * 0.74, -r * 0.72],
    b = [x + 6, r * 0.7, -r * 0.72];
  const seam = [x + 12, r + 1, -r - 6];
  const pts = long
    ? [
        ...curve([a, [x + 8, r + 14, -r], [x + 51, r + 14, -r - 20], [x + 52, r - 7, -r - 20]], 18),
        ...curve([[x + 52, r - 7, -r - 20], [x + 50, r - 18, -r - 21], [x + 27, r - 5, -r - 21], b], 16).slice(1),
      ]
    : [
        ...curve([a, [x - 1, r + 11, -r - 16], [x + 21, r + 13, -r - 12], seam], 13),
        ...curve([seam, [x + 9, r - 3, -r - 4], [x + 5, r, -r], b], 10).slice(1),
      ];
  s.sweep(k, pts, long ? [1.2, 2.5, 0.66] : 1.13, { m: long ? 16 : 12, ref: Y, tiles: 4, v: 48 });
  s.bar(accent, a, b, 2.82, { m: 12 });
}
export function jbl(s, version) {
  const extreme = version === 'xtreme',
    boom = version === 'boombox';
  const flip = version.startsWith('flip'),
    next = version.endsWith('7') || version === 'charge6';
  const r = flip ? 32.7 : extreme ? 42.37 : boom ? 39.43 : 39.6,
    w = flip ? 76.6 : boom ? 80.18 : extreme ? 80 : 75.2;
  const body = s.mat('braid', 0, 0.79, -4),
    rubber = s.mat('rubber', 0, 0.94, -2);
  const shade = s.mat('matte', 1, 0.83, -2),
    shelf = s.mat('rubber', 1, 1.1, 1);
  const print = s.mat('matte', (l) => mix(l[2], l[0], 0.08), 1.07, 4),
    inset = s.mat('print', ([a, b]) => (a[2] > a[0] * 1.18 || a[0] < 61 ? 'D44924' : b), 0.89, 0);
  const foil = s.mat('metal', 2, 1.12, -2),
    dark = s.mat('velvet', 3, 0.51, -3);
  const led = s.mat('print', 'D9EDFF');
  const rr = (x) =>
    r *
    (extreme
      ? 1 - 0.017 * (x / w) ** 2 - 0.049 * (x / w) ** 8
      : boom
        ? 1 - 0.1 * (x / w) ** 2 - 0.059 * (x / w) ** 4
        : flip
          ? 1 - (next ? 0.05 : 0.016) * (x / w) ** 4
          : 1 - 0.057 * (x / w) ** 2 - (next ? 0.081 : 0.022) * (x / w) ** 6);
  const barrel = s.place(O, Z, Y, X);
  barrel.lathe(
    body,
    range(24, (t) => {
      const x = (2 * t - 1) * w,
        a = rr(x);
      return [x, a, a, undefined, 1, t * (flip ? 80 : 86)];
    }),
    { m: 68, tiles: flip ? 106 : 126 }
  );
  for (let d of [-1, 1]) {
    const end = s.place([w * d, 0, 0], mul(Z, -d), Y, mul(X, d));
    const lip = rr(w),
      outer = lip - 0.9,
      scale = flip ? 0.96 : 1;
    end.lathe(
      shade,
      [
        [-1.2, lip * 0.981],
        [0, lip * 1.001],
        [0.49, lip * 0.991],
        [1.6, lip * 0.982],
      ],
      { m: 56 }
    );
    const section = [
      [-0.15, lip * 0.98],
      [0.25, lip * 0.995],
      [1, lip * 1.001],
      [3.1, lip],
      [7.45, lip - 0.27],
      [9.78, outer - 0.13],
      [10.42, outer - 1.1],
      [10.48, outer - 3.9],
      [10.2, outer - 4.73],
      [9.22, outer - 5.14],
      [4.25, outer - 6.06],
      [2.27, outer - 6.17],
    ];
    // The protective ribs have gently relieved ends around a recessed cone.
    end.lathe(
      rubber,
      section.map(([z, a]) => [z * scale, a]),
      { m: 52 }
    );
    const rad = outer - 5.62;
    end.lathe(
      shade,
      [
        [2.09, rad],
        [2.65, rad],
        [3.96, rad - 0.7],
        [4.2, rad - 1.54],
        [3.55, rad - 2.54],
        [2.78, rad - 4.5],
        [2.7, rad - 6.55],
        [3.7, rad - 8.31],
      ],
      { m: 48 }
    );
    end.lathe(
      s.mat('cloth', 1, 0.84, 0),
      [
        [3.31, rad - 7.13],
        [4.7, rad - 7.63],
        [5.3, rad - 8.55, rad - 8.55, undefined, 1, 1],
        [5.37, 0.01, 0.01, undefined, 1, 15],
      ],
      { m: 48, tiles: 66 }
    );
    // Triangular top and round dot on the passive radiator.
    let a = rad - 7.79;
    end.loft(
      print,
      [
        [0, 0.12],
        [0.55, 0.288],
        [0.741, 0.371],
      ].map(([h, r], i) => [[0, a * h, 5.98], mul(X, i ? r * a : 0.01), mul(Z, 0.82), 0.38]),
      { m: 12 }
    );
    end.puck(print, [0, -0.39 * a, 5.87], Z, 0.203 * a, 0.203 * a, 1.03, 0.34, { m: 20 });
    for (let i = 0; i < 3; i++) {
      const theta = (tau * i) / 3 + pi / 2;
      let side = end.place(
        [cos(theta) * outer * 0.925, sin(theta) * outer * 0.925, 8.1],
        [-sin(theta), cos(theta), 0],
        [cos(theta), sin(theta), 0],
        Z
      );
      side.disk(rubber, O, next ? 10.6 : 6.92, next ? 3.3 : 2.65, next ? 4.48 : 2.88, next ? 2.1 : 0.9, 2.53, {
        m: 20,
      });
    }
  }
  relief(s, print, inset, r, flip ? 0.958 : boom ? 0.763 : extreme ? 0.821 : 1.022, flip ? 0 : 1.8);
  // Tactile controls on the upper generatrix. The waterproof recess has
  // a darker floor, with the charging indicator on the front below the mark.
  const A = flip ? 1.24 : boom ? 1.064 : 1.333;
  const t = s.place([0, r * sin(A), r * cos(A)], X, [0, cos(A), -sin(A)], [0, sin(A), cos(A)]);
  function keys(x, shape) {
    for (let path of shape)
      t.line(
        rubber,
        path.map(([i, j]) => [x + i, j, 0.804 - 0.006 * j * j - (r - rr(x + i))]),
        0.871,
        { m: 8, cap: true, ref: Z }
      );
  }
  let minus = [
      [
        [-3.54, 0],
        [3.54, 0],
      ],
    ],
    plusKey = [
      ...minus,
      [
        [0, -3.54],
        [0, 3.54],
      ],
    ],
    play = [
      [
        [-2.3, -3.29],
        [3.4, 0],
        [-2.3, 3.29],
        [-2.3, -3.29],
      ],
    ];
  if (next) {
    keys(-19, minus);
    keys(19, plusKey);
    keys(0, play);
  } else {
    keys(flip ? -23 : -22.3, minus);
    keys(flip ? 0 : 22.3, plusKey);
    keys(flip ? 23 : 39, play);
  }
  if (!flip && !next) {
    keys(-38, [
      [
        [-3, 2.2],
        [-1, 2.2],
        [3, -2],
        [5, 0],
        [3, 2],
        [-1, -2],
        [-3, -2],
        [-4, 0],
        [-3, 2.2],
      ],
    ]);
    t.disk(shade, O, 12.26, 5.09, 0.79, 0.42, 5, { m: 24 });
    t.disk(metalMix(), [0, 0, 0.54], 11.51, 4.54, 0.52, 0.32, 4.5, { m: 24 });
    t.disk(rubber, [0, 0, 0.98], 11, 4.02, 0.33, 0.24, 3.97, { m: 24 });
    const sym = next ? led : s.mat('print', 'D0E2F2');
    t.line(sym, arc([-5, 0, 1.46], mul(X, 2.4), mul(Y, 2.4), 2.33, 7.1, 15), 0.34);
    t.bar(sym, [-5, 0.34, 1.42], [-5, 2.94, 1.42], 0.36, { ao: false });
    t.line(
      sym,
      [
        [3.41, -1.72, 1.46],
        [6.59, 1.28, 1.46],
        [5.15, 2.58, 1.46],
        [5.15, -2.67, 1.46],
        [6.59, -1.32, 1.46],
        [3.41, 1.69, 1.46],
      ],
      0.34
    );
  }
  if (!flip) {
    const indicator = s.at([0, -r * 0.585, r * 0.811], [0, -0.585, 0.811]);
    indicator.disk(shade, [0, 0, -0.2], 1.87, 6.22, 0.82, 0.32, 1.76, { m: 20 });
    indicator.disk(led, [0, 0, 0.72], 0.63, 4.69, 0.19, 0.08, 0.62, { m: 16 });
    for (let i = -3; i <= 3; i++) {
      s.disk(rubber, [i * 8.6, -r + 1.09, 0], 2.62, 1.56, 8.6, 0.65, 1.5, { m: 12 });
    }
  }
  function metalMix() {
    return s.mat('bright', 2);
  }
  const back = s.at([0, 0, -r], mul(Z, -1));
  back.disk(rubber, O, flip ? 57 : 35, flip ? 7 : 8, 1.45, 0.9, flip ? 6.9 : 7.91, { m: 28 });
  back.disk(dark, [0, 0, 1.52], 4.9, 1.97, 0.35, 0.31, 1.77, { m: 20 });
  back.disk(foil, [0, 0, 1.91], 2.8, 0.32, 0.22, 0.07, 0.28, { m: 12 });
  if (boom || extreme) {
    const trim = s.mat('metal', 0, 0.81);
    for (let sign of [-1, 1]) {
      const eye = s.at([sign * (boom ? 67 : 59), boom ? 36.23 : rr(59) - 2.61, 0], Y);
      eye.disk(rubber, O, 7.83, 10.06, 3.13, 1.62, 5.21, { m: 28 });
      if (extreme) {
        eye.disk(shade, [0, 0, 3.08], 6.8, 9.23, 0.97, 0.77, 4.26, { m: 24 });
        eye.sweep(foil, arc([0, 0, 3.71], mul(Y, 6.12), mul(Z, 6.28), 0, pi, 26), 2.09, {
          ref: X,
          m: 12,
          cap: true,
        });
      } else {
        eye.disk(trim, [0, 0, 3.63], 6.25, 10.96, 3.43, 2.57, 4.56, { m: 24 });
      }
      const side = s.at([sign * w, 0, 0], mul(X, sign), Z);
      const lip = rr(w);
      for (let i = -2; i <= 2; i++) {
        const a = i * 1.18;
        side.bar(
          rubber,
          [sin(a) * (lip - 3), cos(a) * (lip - 3), 9.12],
          [sin(a) * lip, cos(a) * lip, 3.37],
          [1.22, 4.24, 0.98],
          { m: 12, ao: false }
        );
      }
    }
    if (boom) {
      const arch = range(52, (t) => [67.88 * (2 * t - 1), 40.57 + 20.46 * sin(pi * t) ** 0.758, 0]);
      s.sweep(trim, arch, (t) => [10.67 - 3.69 * sin(t * pi), 3.74, 0.98], { ref: Z, cap: true, m: 16 });
      const hand = arch.slice(11, -11).map((p) => plus(p, [0, -3.16, 0]));
      s.sweep(shade, hand, [6.41, 1.43, 1.09], { ref: Z, m: 12, cap: true });
      for (let i = 0; i < 15; i++) {
        const p = plus(hand.at(i * 2), [0, -1.53, 0]);
        s.bar(inset, plus(p, [0, 0, -4.41]), plus(p, [0, 0, 4.41]), 0.49, { ao: false });
      }
    }
  }
  if (flip) strap(s, s.mat('braid', 1), rubber, 52, r, false);
  if (next) {
    for (let sign of [-1, 1]) {
      let mount = s.at([sign * w * 0.75, (r * 0.955 * rr(0.75 * w)) / r, -r * 0.15], Y);
      mount.disk(shade, O, 6.7, 4.4, 1.3, 0.59, 3.38, { m: 20 });
      mount.disk(dark, [0, 0, 1.46], 3.34, 1.58, 0.27, 0.18, 1.43, { m: 12 });
      mount.bar(foil, [-2.41, 0, 1.8], [2.41, 0, 1.8], 0.57);
    }
  }
}
