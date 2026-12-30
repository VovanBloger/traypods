import { X, Y, Z, O, tau, mul, norm, plus, minus, range, sin, cos, mix, len } from './loft.mjs';
const pair = [-1, 1];
export const ov = (x, y, w, h, n = 16) => range(n, (t) => [x + w * cos(t * tau), y + h * sin(t * tau)]);
function sonyMark(g, k, p, w, vertical = false) {
  const letters = [
    [
      [0.86, 0.79],
      [0.68, 0.94],
      [0.31, 0.97],
      [0.08, 0.83],
      [0.1, 0.64],
      [0.23, 0.54],
      [0.73, 0.43],
      [0.88, 0.31],
      [0.86, 0.14],
      [0.67, 0.04],
      [0.29, 0.05],
      [0.08, 0.18],
    ],
    ov(1.62, 0.5, 0.455, 0.475, 16),
    [
      [2.4, 0.02],
      [2.4, 0.97],
      [3.25, 0.03],
      [3.25, 0.98],
    ],
    [
      [3.48, 0.98],
      [3.94, 0.5],
      [4.36, 0.98],
    ],
    [
      [3.94, 0.5],
      [3.94, 0.01],
    ],
  ];
  for (let row of letters) {
    g.line(
      k,
      row.map(([x, y]) => plus(p, mul(vertical ? [y - 0.5, -x + 2.22, 0] : [x - 2.22, y - 0.5, 0], w / 4.44))),
      w * 0.021,
      { m: 8 }
    );
  }
}
// Open annular shells, not dark ellipsoids. A cord runs around the pad lip,
// with a separate recessed acoustic cloth disc inside each ear well.
export function cushion(
  g,
  s,
  w,
  h,
  z,
  thickness,
  { rect = 0, foam = 2, piping, velour = false, well = 0.52 } = {}
) {
  const mat = typeof foam === 'object' ? foam : s.mat(velour ? 'cloth' : 'leather', foam);
  const k = typeof mat === 'object' ? mat.id : mat;
  const lining = s.mat('cloth', foam === 2 ? foam : 0, 0.64, 2);
  const seam = piping ?? s.mat('matte', 2, 0.68, 1);
  const T = thickness;
  const shell = (rows) =>
    rows.map(([d, x, y, f, v]) => [z - d * T, w * x, h * y, rect ? rect * x : undefined, f, v]);
  g.lathe(
    k,
    shell([
      [0, 0.91, 0.91, 0.55, 0],
      [0.025, 0.965, 0.965, 0.72, 1],
      [0.105, 1.004, 1.005, 0.96, 2],
      [0.24, 1.02, 1.016, 1, 4],
      [0.48, 1.026, 1.014, 1, 6],
      [0.64, 1.018, 1.007, 1, 8],
      [0.795, 0.975, 0.977, 1, 10],
      [0.922, 0.915, 0.932, 1, 11],
      [0.984, 0.838, 0.879, 1, 12],
      [1, 0.765, 0.844, 1, 13],
      [0.989, 0.675, 0.798, 0.99, 14],
      [0.935, well + 0.073, 0.755, 0.97, 15],
      [0.852, well + 0.023, 0.708, 0.89, 16],
      [0.715, well, 0.674, 0.79, 17],
      [0.5, well - 0.003, 0.656, 0.72, 18],
      [0.32, well, 0.641, 0.6, 19],
      [0.19, well - 0.014, 0.625, 0.5, 20],
    ]),
    { m: 52, tiles: 128 }
  );
  g.lathe(
    seam,
    shell([
      [0.185, 1.007, 1, 0.96, 0],
      [0.202, 1.014, 1.011, 1, 0],
      [0.218, 1.016, 1.011, 0.93, 0],
    ]),
    { m: 48, ao: false }
  );
  g.lathe(
    lining,
    shell([
      [0.19, well + 0.03, 0.68, 0.86, 0],
      [0.202, well - 0.04, 0.59, 0.9, 1],
      [0.247, 0.29, 0.35, 1, 5],
      [0.26, 0.004, 0.004, 1, 12],
    ]),
    { m: 40, tiles: 116 }
  );
}
export function placeCup(s, sign, x, y, angle, lean = 0.08) {
  const C = cos(angle),
    S = sin(angle);
  const a = mul(Z, -sign),
    b = [sign * S, C, 0],
    n = [sign * C, -S, 0];
  const u = plus(mul(a, cos(lean)), mul(b, -sign * sin(lean)));
  const v = plus(mul(b, cos(lean)), mul(a, sign * sin(lean)));
  const g = s.place([sign * x, y, 0], u, v, n);
  return { g, u, v, n };
}
export function arch(
  s,
  k,
  {
    w = 71,
    h = 77,
    y = 8,
    start = -1.5,
    end = 1.5,
    r = 7,
    d = 13,
    c = 0.8,
    m = 20,
    n = 44,
    offset = 0,
    tiles = 22,
    amount = 1,
  } = {}
) {
  function value(t, i) {
    return typeof t === 'number' ? t : t(i);
  }
  const rings = range(n, (f, i) => {
    const t = start + (end - start) * f,
      normal = [sin(t), cos(t), 0];
    return [
      plus([w * sin(t), y + h * cos(t), 0], mul(normal, value(offset, f))),
      mul(normal, value(r, f)),
      mul(Z, value(d, f)),
      c === 1 ? undefined : [c, c],
      1,
      96 * f,
    ];
  });
  s.loft(k, rings, { m, tiles, amount });
}
const bevel = (q) => (q < 0.025 ? 0.835 : q < 0.045 ? 0.979 : 1);
export function sony(s, generation) {
  const fold = generation === 6,
    x4 = generation === 4;
  const shell = s.mat('matte', 0, 1, -1);
  const cap = s.mat('rubber', 0, 0.998, 1);
  const pad = s.mat('leather', (line) => mix(line[0], line[2], 0.4), 0.98, -2);
  const mold = s.mat('matte', 0, 0.9, 0);
  const top = s.mat('leather', 0, 0.994, 0);
  const seam = s.mat('matte', 0, 0.69, 0);
  const metal = s.mat('metal', 1, 0.86, -2),
    ink = s.mat('print', (l, i) => (i === 1 ? 'A99376' : i === 3 ? 'F4D8C3' : 'D3A676'));
  const copper = s.mat('bright', (l, i) => (i === 1 ? 'C6AC89' : 'B87845'));
  const port = s.mat('velvet', '111216'),
    led = s.mat('print', '9AD4FC');
  const a = x4 ? 1.34 : 1.565;
  const span = x4 ? 69.5 : fold ? 68 : 66.9;
  const h = x4 ? 77 : 75.8,
    y = x4 ? 8 : 10.5;
  arch(s, top, {
    w: span,
    h,
    y,
    start: -a,
    end: a,
    r: (t) => (x4 ? 5.8 : fold ? 5.8 : 6.4) * bevel(Math.min(t, 1 - t)),
    d: (t) => (x4 ? 13.8 : fold ? 14.5 - 4.4 * (2 * t - 1) ** 4 : 9.5) * bevel(Math.min(t, 1 - t)),
    c: x4 ? 0.85 : fold ? 0.91 : 1,
    m: 24,
    n: 54,
  });
  if (x4) {
    arch(s, pad, {
      w: span,
      h,
      y,
      start: -0.966,
      end: 0.966,
      r: (t) => 4 * (1 - (2 * t - 1) ** 8) + 0.55,
      d: (t) => 12.8 * (1 - 0.34 * (2 * t - 1) ** 4),
      offset: -5.5,
      c: 0.93,
      m: 20,
      n: 40,
    });
  }
  for (let side of pair) {
    const { g, u, v, n } = placeCup(
      s,
      side,
      x4 ? 42.7 : 41.9,
      x4 ? -42 : -41,
      x4 ? 0.337 : 0.373,
      x4 ? 0.159 : fold ? 0.23 : 0.168
    );
    const W = x4 ? 37.2 : 39.85,
      H = x4 ? 45.1 : 47.1;
    cushion(g, s, W, H, -1.8, 20.5, { foam: { id: pad }, well: x4 ? 0.52 : 0.5 });
    // Baffle, gasket and seam between the two injection mouldings.
    g.lathe(
      seam,
      [
        [-3.6, W * 0.91, H * 0.91],
        [-2.2, W * 1.005, H * 1.003],
        [-1.6, W, H],
        [-1.1, W, H],
      ],
      { m: 48 }
    );
    g.lathe(
      shell,
      [
        [-1.4, W * 0.996, H * 0.993],
        [-1, W, H],
        [0.4, W, H],
        [1.68, W * 0.996, H * 0.995],
        [2.52, W * 0.983, H * 0.983],
      ],
      { m: 52 }
    );
    g.lathe(
      seam,
      [
        [2.3, W * 0.987, H * 0.985],
        [2.93, W * 0.975, H * 0.974],
      ],
      { m: 52 }
    );
    const shoulder = x4
      ? [
          [4, 36.3, 44.13],
          [8, 34.9, 42.4],
        ]
      : [
          [4.42, W * 0.969, H * 0.968],
          [6.95, W * 0.927, H * 0.926],
        ];
    if (!x4) {
      g.lathe(
        shell,
        [
          [2.53, W * 0.981, H * 0.98],
          [3.14, W * 0.979, H * 0.975],
          ...shoulder,
          [10.7, W * 0.864, H * 0.857],
          [13.3, W * 0.8, H * 0.785],
          [15.74, W * 0.728, H * 0.716],
          [17.22, W * 0.679, H * 0.659],
          [18.04, W * 0.625, H * 0.622],
          [18.2, W * 0.607, H * 0.6],
        ],
        { m: 60 }
      );
      g.lathe(
        cap,
        [
          [18.14, W * 0.611, H * 0.604],
          [18.26, W * 0.57, H * 0.56],
          [18.4, W * 0.39, H * 0.37],
          [18.49, 0.03, 0.03],
        ],
        { m: 60 }
      );
      // The small raised slide ends on top of the front cap.
      const pos = g.pv([0, 34.9, 11.55]);
      const start = [side * span, 11.5, 0],
        joint = mix(start, pos, 0.5);
      const head = s.at(start, mul(Y, -1), Z);
      head.lathe(
        mold,
        [
          [-3.5, 8.45, 5.38],
          [-1.5, 9.18, 5.93],
          [0.95, 9.38, 6.05],
          [2.14, 8.92, 5.65],
          [2.62, 7.84, 4.84],
          [2.64, 0.03, 0.03],
        ],
        { m: 28 }
      );
      const finish = s.at(joint, norm(minus(pos, start)), Z);
      const l = len(minus(pos, start)) / 2;
      const r = fold ? 5.18 : 5;
      finish.lathe(
        shell,
        [
          [-l, 6, 3.96, 3.6],
          [-l + 2, 5.74, 3.83, 3.52],
          [-3.5, 5.45, 3.78, 3.4],
          [-2.9, 5.48, 3.77, 3.34],
          [-2.35, 5.51, 3.91, 3.1],
          [-1, 5.6, 4.01, 2.99],
          [l - 3, 5.5, 4.12, 2.9],
          [l, 5.32, 4, 2.75],
          [l + 0.6, 4.67, 3.5, 2.3],
          [l + 0.64, 0.01, 0.01, 0.008],
        ],
        { m: 24 }
      );
      finish.disk(fold ? copper : seam, [0, 0, -3.04], 5.64, 3.93, fold ? 0.55 : 0.28, 0.19, 3.5, { m: 24 });
      if (fold) finish.disk(metal, [0, 0, -4.17], 5.76, 4.03, 0.63, 0.15, 3.6, { m: 20 });
      sonyMark(finish.place(O, mul(X, -side), Z, mul(Y, -side)), ink, [0, 3.58, 4.15], 9.75, true);
      g.disk(mold, [0, 35.4, 10.8], 5.53, 4.5, 2.6, 0.8, 3.4, { m: 24 });
      head.ball(s.mat('print', side < 0 ? 'CA5F4E' : '8F9698'), [0, side * 5.95, -2.93], 1.12, 0.48, 1.12, {
        m: 12,
        steps: 6,
      });
    } else {
      g.lathe(
        shell,
        [
          [2.55, 36.5, 44.25],
          ...shoulder,
          [13, 31.6, 39.8],
          [17, 28.9, 36.25],
          [18.2, 27.64, 34.95],
          [18.8, 26.42, 33.9],
          [18.885, 25.9, 33.4],
          [18.9, 24.6, 31.77],
          [18.94, 16, 21.42],
          [18.998, 8.3, 10.73],
          [19, 0.02, 0.02],
        ],
        { m: 56 }
      );
      // XM4 yoke embraces the outside of the cup. The centre plaque
      // widens into a pair of tapered forks and two physical pivot pins.
      g.loft(
        mold,
        range(50, (t) => {
          const th = (t - 0.5) * 3.54,
            ct = cos(th),
            st = sin(th),
            bias = Math.exp(-th * th * 4.3);
          return [
            [st * 37.2, ct * 44.7, 5.74],
            [st * (2.95 + 4 * bias), ct * (2.95 + 4 * bias), 0],
            [0, 0, 5.27 + 2.38 * bias],
            [0.53, 0.63],
          ];
        }),
        { m: 16 }
      );
      for (let sign of pair) g.puck(metal, [sign * 37.34, -7.31, 5.56], X, 3.92, 4.8, 2.12, 0.51, { m: 16 });
      const slide = s.at([side * 67.44, 18.69, 1.24], Y, Z);
      slide.disk(mold, [0, 0, 0.3], 13.24, 5.37, 9.68, 2.13, 4.67, { m: 28 });
      slide.disk(metal, [0, 0, 2.35], 13.29, 5.27, 1.15, 0.35, 3.5, { m: 24 });
      g.loft(
        mold,
        [
          [36.1, 27.1, 2.4],
          [39.5, 23, 4.05],
          [42.8, 19.6, 5.8],
          [48.8, 13.98, 6.13],
          [53, 12.18, 5.5],
          [58.31, 11.62, 4.83],
          [61.27, 10.4, 4.25],
        ].map(([j, w, d]) => [
          [-side * Math.min(11.5, Math.max(0, (j - 48) * 0.83)), j, 6.43 + Math.max(0, (j - 52) * 0.072)],
          mul(X, w),
          mul(Z, d),
          3.8,
        ]),
        { m: 32 }
      );
      sonyMark(g, ink, [-side * 1.1, 49.9, 12.63], 18.55);
      g.disk(copper, [0, 37.2, 16.42], 5.1, 1.51, 0.85, 0.28, 1.41, { m: 20 });
      g.disk(port, [0, 37.3, 17.18], 4.34, 0.92, 0.3, 0.17, 0.87, { m: 16 });
    }
    for (let sign of pair) {
      const theta = sign * 1.25;
      const front = g.at(
        [W * sin(theta) * 0.93, H * cos(theta) * 0.939, 5.45],
        norm([sin(theta), cos(theta), 0.61]),
        [-cos(theta), sin(theta), 0]
      );
      front.disk(seam, O, 4.67, 0.72, 0.56, 0.12, 0.67, { m: 16 });
      front.disk(port, [0, 0, 0.45], 3.98, 0.39, 0.31, 0.08, 0.36, { m: 12 });
    }
    const lower = g.at([0, -H * 0.949, 5.2], [0, -1, 0.39]);
    lower.disk(port, [-3, 0, 0], 4.2, 1.59, 0.67, 0.27, 1.29, { m: 20 });
    lower.disk(metal, [-3, 0, 0.67], 3, 0.21, 0.21, 0.1, 0.17, { m: 12 });
    lower.ball(led, [3.1, 0, 0.52], 0.54, 0.48, 0.29, { m: 12, steps: 4, ao: false });
    if (side === 1) {
      // Both switches sit on the curved shoulder. Moving the second key sideways
      // in the first key's tangent plane leaves its far edge hanging in air.
      const z = 5.06;
      const [[z0, x0, y0], [z1, x1, y1]] = shoulder;
      const dx = (x1 - x0) / (z1 - z0),
        dy = (y1 - y0) / (z1 - z0),
        rx = x0 + dx * (z - z0),
        ry = y0 + dy * (z - z0);
      const theta = Math.atan2(0.625, 0.722);
      // Centre spacing is 12 mm along the ellipse, measured at the mid-angle.
      const middle = theta + 6 / ((rx + ry) * 0.5);
      const separation = 12 / Math.hypot(rx * cos(middle), ry * sin(middle));
      for (const [t, half, rise, m] of [
        [theta, 7.4, 0.62, 20],
        [theta + separation, 3.4, 0.76, 16],
      ]) {
        const a = sin(t),
          b = cos(t),
          p = [-rx * a, -ry * b, z],
          normal = [-a / rx, -b / ry, (-dx * a * a) / rx - (dy * b * b) / ry],
          along = [rx * b, -ry * a, 0];
        // Embed the bottom face past the sagitta at both ends of the switch.
        const depth = 1.2;
        g.at(p, normal, along).disk(mold, [0, 0, rise - depth], half, 1.84, depth, 0.36, 1.8, { m });
      }
    }
  }
}
