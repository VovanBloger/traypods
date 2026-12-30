import { X, Y, Z, O, pi, tau, mul, curve, range, sin, cos } from './loft.mjs';
import { legend } from './lettering.mjs';
const sides = [-1, 1],
  tiny = { m: 12, low: true, ao: false };
function paints(s) {
  const mat = (...args) => s.mat(...args);
  return {
    case: mat('matte', 0),
    front: mat('rubber', 0, 1.015),
    ink: mat('rubber', '111214'),
    line: mat('rubber', 0, 0.79),
    pvc: mat('rubber', '212225'),
    metal: mat('metal', '292B2E'),
    ring: mat('metal', 0, 1.02),
    cloth: mat('cloth', '26272A'),
    slot: mat('velvet', '0B0B0A'),
    rim: mat('matte', '36383B'),
    dome: mat('gloss', '141414'),
    steel: mat('bright', 'ACADB2'),
    print: mat('metal', 3),
    jack: mat('rubber', '161616'),
    gold: mat('metal', 'CE9658'),
    label: mat('matte', 'C6C7C9'),
    red: mat('rubber', 'CD3126'),
    green: mat('print', '68FF88'),
    light: mat('print', 'F7F7F4'),
    mesh: mat('grille', '4C4D51'),
  };
}
function port(g, c, x, y, r, z = 0.14) {
  const p = g.place([x, y, z]);
  p.lathe(
    c.rim,
    [
      [0, r],
      [0.54, r * 0.99],
      [0.65, r * 0.93],
      [0.4, r * 0.85],
    ],
    { m: 32 }
  );
  p.lathe(
    c.ink,
    [
      [0.4, r * 0.85],
      [0.31, r * 0.76, r * 0.76, null, 0.55],
      [0.24, r * 0.64, r * 0.64, null, 0.31],
      [0.15, 0.04, 0.04, null, 0.29],
    ],
    { m: 32, ao: false }
  );
}
function bolts(g, c, x, y, r, h, z = 2, k = c.metal, d = pi / 4) {
  for (let i = 0; i < 4; i++) {
    const a = (i * pi) / 2 + d;
    const p = g.place([x + r * cos(a), y + r * sin(a), z]);
    p.disk(k, O, h, h, 0.38, 0.26, undefined, tiny);
    p.disk(c.ink, [0, 0, 0.39], h * 0.52, h * 0.52, 0.15, 0.12, undefined, { m: 8, low: true, ao: false });
  }
}
function cone(
  g,
  c,
  x,
  y,
  r,
  {
    cone = c.cloth,
    cap = c.pvc,
    ring = c.metal,
    bolted = false,
    rim = 0.91,
    diaphragm = 0.72,
    center = 0.31,
    basket = c.pvc,
    pattern = 0,
  } = {}
) {
  const p = g.place([x, y, 0], mul(X, r), mul(Y, r), mul(Z, r));
  const shape = (k, pts, opt = {}) =>
    p.lathe(
      k,
      pts.map(([radius, z, a = 1, t = 0]) => [z, radius, radius, undefined, a, t]),
      { m: 56, ...opt }
    );
  shape(
    basket,
    [
      [1, 0],
      [1, 0.016],
      [0.994, 0.027],
      [0.97, 0.04],
      [0.943, 0.044],
      [rim, 0.044],
    ],
    { m: 52 }
  );
  shape(
    ring,
    [
      [0.982, 0.035],
      [0.967, 0.052],
      [0.941, 0.054],
      [rim, 0.041],
      [rim - 0.01, 0.021],
    ],
    { m: 52 }
  );
  shape(
    c.ink,
    [
      [rim, 0.035],
      [rim - 0.015, 0.053],
      [rim - 0.028, 0.064],
      [rim - 0.08, 0.045],
    ],
    { m: 52 }
  );
  const outer = rim - 0.037;
  // Half-roll suspension, inset paper or fibre cone and a separate dust cap.
  shape(
    c.pvc,
    range(9, (t) => [
      diaphragm + (outer - diaphragm) * (0.5 + 0.5 * cos(pi * t)),
      0.046 + 0.083 * sin(pi * t),
      0.79 + 0.21 * sin(pi * t),
    ])
  );
  const stops = [
    [diaphragm + 0.01, 0.049, 0.63, 0],
    [diaphragm - 0.03, 0.053, 0.82, 2],
    [diaphragm - 0.083, 0.045, 1, 4],
    [0.54, 0.029, 1, 8],
    [center + 0.032, 0.014, 0.86, 11],
    [center, 0.016, 0.61, 12],
  ];
  shape(cone, stops, { m: 60, tiles: pattern, ao: false });
  shape(
    c.ink,
    [
      [center + 0.028, 0.022],
      [center + 0.01, 0.025],
      [center - 0.015, 0.021],
    ],
    { m: 48 }
  );
  shape(
    cap,
    range(8, (t) => [center * cos(t * 1.568), 0.024 + 0.104 * sin(t * 1.568), 0.78 + 0.22 * sin(t * 1.568), 7 * t]),
    { m: 44, tiles: pattern * 0.46 }
  );
  if (bolted) bolts(g, c, x, y, r * 0.922, Math.max(0.96, r * 0.043), 0.052 * r, c.metal);
}
function tweeter(g, c, x, y, r, well = c.ring, face = c.dome, scale = 0.33) {
  const p = g.place([x, y, 0], mul(X, r), mul(Y, r), mul(Z, r));
  p.lathe(
    well,
    [
      [0.006, 1, 1, null, 0.99],
      [0.021, 0.966, 0.966, null, 0.99],
      [0.026, 0.82, 0.82, null, 0.952],
      [0.024, 0.68, 0.68, null, 0.854],
      [0.02, 0.52, 0.52, null, 0.773],
      [0.016, scale, scale, null, 0.48],
    ],
    { m: 44, ao: false }
  );
  p.torus(c.ink, [0, 0, 0.046], Z, scale, scale, 0.033, { steps: 32, m: 8 });
  p.lathe(
    face,
    range(8, (t) => [
      0.048 + 0.196 * sin(t * 1.569),
      scale * cos(t * 1.569),
      scale * cos(t * 1.569),
      null,
      1,
      t * 5,
    ]),
    { m: 36, tiles: 20 }
  );
}
function cabinet(
  g,
  c,
  w,
  h,
  d,
  r = 1.8,
  { wood = false, active = true, vent = true, panel = c.front, front = 4 } = {}
) {
  g.disk(c.case, [0, 0, -front / 2], w, h, d - front / 2, 0.79, r, { m: 28, ao: false });
  g.disk(c.line, [0, 0, d - front], w - 0.41, h - 0.48, 0.35, 0.29, r, { m: 24 });
  g.disk(panel, [0, 0, d - front * 0.46], w - 0.34, h - 0.32, front * 0.46, 0.87, r, { m: 32, ao: false });
  for (const a of sides)
    for (const b of sides) g.puck(c.ink, [a * w * 0.79, -h - 0.42, b * d * 0.72], Y, 2.38, 2.38, 0.95, 0.35, tiny);
  const rear = g.at([0, 0, -d], mul(Z, -1), mul(X, -1));
  if (vent) port(rear, c, 0, h * 0.59, w * 0.264);
  if (active) {
    rear.disk(c.pvc, [0, -h * 0.245, 0.48], w * 0.71, h * 0.509, 0.77, 0.46, 1.23, { m: 20 });
    const z = rear.place([0, -h * 0.24, 1.23]);
    for (const j of sides) {
      z.disk(c.metal, [j * w * 0.305, h * 0.344, 0.71], w * 0.115, w * 0.115, 1.83, 0.66, undefined, tiny);
      z.disk(
        j < 0 ? c.red : c.label,
        [j * w * 0.291, 0.53, 1.19],
        w * 0.081,
        w * 0.081,
        1.97,
        0.74,
        undefined,
        tiny
      );
      z.disk(c.slot, [j * w * 0.291, 0.53, 3.19], w * 0.041, w * 0.041, 0.21, 0.19, undefined, tiny);
      z.disk(c.label, [j * w * 0.302, h * 0.18, 0.19], w * 0.133, 0.48, 0.21, 0.19, 0.31, tiny);
    }
    z.disk(c.slot, [0, -h * 0.32, 0.47], w * 0.214, 4.82, 0.57, 0.49, 0.9, tiny);
    z.disk(c.rim, [-w * 0.445, -h * 0.302, 0.66], w * 0.083, 5.1, 1.09, 0.48, 0.66, tiny);
  } else {
    rear.disk(c.rim, [0, -h * 0.397, 0.58], w * 0.42, h * 0.125, 0.8, 0.32, 0.74, tiny);
    for (const j of sides)
      rear.disk(j < 0 ? c.ink : c.red, [j * 5.17, -h * 0.407, 2.03], 3.16, 2.61, 1.41, 0.39, 0.4, tiny);
  }
  return g.place([0, 0, d]);
}
export function mr4(s) {
  const c = paints(s);
  const weave = s.mat('cloth', '27282B');
  const text = s.mat('metal', (_, i) => (i ? 'BCBCBA' : '737272'));
  for (let d of sides) {
    const a = -d * 0.076;
    const body = s.place([42 * d, 0, 7 * d - 1], [cos(a), 0, -sin(a)], Y);
    const f = cabinet(body, c, 38.8, 63.4, 50, 1.42, { active: d === 1 });
    tweeter(f, c, 0, 35.9, 18.66, c.front, c.dome, 0.301);
    cone(f, c, 0, -15.18, 30.07, { cone: weave, pattern: 56, center: 0.335 });
    legend(f, text, 'EDIFIER', [0, -51, 0.31], 13.7, 2.37, 0.36);
    if (d < 0) continue;
    for (let x of [-27, -19.4]) {
      f.disk(c.steel, [x, -51, 0.38], 2.66, 2.66, 0.8, 0.48, undefined, tiny);
      f.disk(c.slot, [x, -51, 1.16], 2.14, 2.14, 0.71, 0.44, undefined, tiny);
      f.disk(text, [x, -56.3, 0.26], 1.35, 0.47, 0.27, 0.21, 0.46, tiny);
    }
    f.disk(c.green, [15, -51, 0.15], 0.67, 0.67, 0.34, 0.24, undefined, tiny);
    f.disk(c.ink, [24.85, -51, 0.89], 5.17, 5.17, 0.93, 0.58, undefined, { m: 20 });
    f.disk(c.metal, [24.85, -51, 3.19], 4.74, 4.74, 2.77, 0.43, undefined, { m: 36 });
    f.disk(c.rim, [24.85, -51, 5.97], 4.39, 4.39, 0.33, 0.2, undefined, { m: 28 });
    f.bar(c.label, [24.74, -47, 6.29], [24.73, -49.37, 6.29], 0.287, { ao: false });
    for (let j of sides)
      f.bar(text, [24.85 + 6.5 * j, -56.3, 0.3], [24.85 + 4.9 * j, -56.3, 0.3], 0.26, { ao: false });
  }
}

export function hs5(s) {
  const c = paints(s);
  const coneColor = s.mat('matte', 'F3F3F1');
  const mesh = s.mat('grille', 0, 1.12);
  const f = cabinet(s, c, 53.5, 84, 66.4, 3.6, { front: 7 });
  f.disk(c.line, [0, 44, 0.59], 31.04, 31.04, 0.63, 0.44, undefined, { m: 48 });
  f.disk(c.front, [0, 44, 1.08], 30.62, 30.62, 0.52, 0.31, undefined, { m: 52 });
  const t = f.place([0, 44, 1.65]);
  tweeter(t, c, 0, 0, 17.2, c.front, mesh, 0.72);
  bolts(t, c, 0, 0, 25.4, 2.22, 0.3, c.metal);
  bolts(t, c, 0, 0, 16.1, 1.27, 0.53, c.metal);
  cone(f, c, 0, -22.9, 48.4, {
    cone: coneColor,
    cap: coneColor,
    ring: c.ring,
    basket: c.front,
    bolted: true,
    rim: 0.835,
    diaphragm: 0.675,
    center: 0.282,
  });
  const badge = f.place([0, -69.3, 2.3]);
  badge.disk(c.ring, O, 7.49, 7.7, 2.42, 1.09, 1.69, { m: 20 });
  badge.disk(c.ink, [0, 0, 2.51], 6.48, 6.48, 0.65, 0.31, undefined, { m: 28 });
  badge.torus(c.light, [0, 0, 3.24], Z, 5.65, 5.65, 0.44, { m: 8, steps: 24, ao: false });
  for (let j = 0; j < 3; j++) {
    const a = (j * tau) / 3,
      r = badge.place([0, 0, 3.24], [cos(a), sin(a), 0], [-sin(a), cos(a), 0]);
    r.bar(c.light, [0, 4.55, 0], [0, -2.6, 0], 0.39, { ao: false });
    r.line(
      c.light,
      [
        [-1.13, -4, 0],
        [-1.13, -2, 0],
        [0, -1, 0],
        [1.13, -2, 0],
        [1.13, -4, 0],
      ],
      0.29
    );
  }
}

export function krk(s) {
  const c = paints(s);
  const yellow = s.mat('cloth', 'F1D16A');
  const f = cabinet(s, c, 56.33, 84.1, 67, 3.15, { front: 6, vent: false });
  const face = f.place([0, 13.76, 4.03]);
  face.disk(c.front, [0, 0, -1.1], 55.5, 69.32, 4.43, 3.81, 3.98, { m: 36, ao: false });
  const th = face.place([0, -1, 3.46]);
  for (const d of sides) {
    const r = face.at([d * 53.2, 0, 1.28], [d * 0.635, 0, 0.773]);
    r.disk(c.metal, O, 3.84, 68.11, 0.94, 0.71, 2.4, { m: 24, ao: false });
  }
  tweeter(th, c, 0, 42.6, 18.31, c.ink, c.dome, 0.46);
  th.torus(c.slot, [0, 42.6, 0.45], Z, 18.54, 18.54, 0.85, { m: 8, steps: 44 });
  cone(th, c, 0, -26.1, 37.44, {
    cone: yellow,
    cap: c.dome,
    ring: c.ink,
    basket: c.pvc,
    diaphragm: 0.701,
    center: 0.288,
    pattern: 84,
  });
  th.disk(c.slot, [-28.4, 20.68, 0.73], 6.3, 4.7, 0.84, 0.41, 0.47, tiny);
  legend(th, c.light, 'KRK', [-29.17, 20.7, 1.73], 8.4, 4.6, 0.48);
  th.line(
    yellow,
    [
      [-23.6, 23.1, 1.92],
      [-23.6, 18.19, 1.92],
    ],
    0.62
  );
  f.disk(c.slot, [0, -63.96, 1.3], 52.18, 9.5, 1.63, 0.62, 8.78, { m: 36 });
  f.disk(c.slot, [0, -60.08, 1.4], 52.28, 5.6, 1.74, 0.89, 1.65, { m: 20 });
  f.disk(c.metal, [0, -78.88, 1.12], 48.49, 2.4, 1.16, 0.91, 1.92, { m: 24 });
}
export function jbl305(s) {
  const c = paints(s);
  const black = s.mat('gloss', '14141A'),
    steel = s.mat('bright', '1C1C22');
  const f = cabinet(s, c, 54.11, 86, 67.5, 3.88, { front: 8 });
  f.disk(black, [0, 31.16, 0.26], 48.76, 47.96, 1.39, 1.23, 4.61, { m: 28, ao: false });
  f.disk(black, [0, 3.43, 0.28], 48.74, 26.14, 1.33, 1.16, 1.53, { m: 28, ao: false });
  f.disk(black, [0, -22.2, 1.08], 48.66, 48.71, 1.65, 1.33, undefined, { m: 56, ao: false });
  const p = f.place([0, 51, 1.89]);
  // Deep rectangular waveguide with a pinched, polished throat.
  p.lathe(
    steel,
    [
      [1.48, 40, 22.81, 1.22],
      [2, 39.83, 22.56, 1.45],
      [3, 34, 19.39, 1.95],
      [2.85, 23, 13.61, 3.96],
      [1.91, 16, 11.08, 5.7],
      [1.3, 12.14, 10.21, 9.1],
      [0.4, 9.39, 9.41, 9.3],
    ],
    { m: 44, ao: false }
  );
  for (let d of sides) {
    for (let k of sides) {
      const path = curve(
        [
          [39.69 * d, k * 22.55, 2],
          [28.58 * d, k * 15.1, 2.82],
          [18.11 * d, 6.94 * k, 2.65],
          [7 * d, 6.89 * k, 0.72],
        ],
        12
      );
      p.line(black, path, 0.88, { m: 8 });
    }
  }
  p.torus(black, [0, 0, 1.81], Z, 9.84, 9.84, 1.22, { m: 12, steps: 36 });
  p.ball(c.dome, [0, 0, 1.71], 8.64, 8.64, 4.66, { m: 32, steps: 10 });
  const t = f.place([0, -24.02, 3.13]);
  cone(t, c, 0, 0, 43.8, {
    cone: c.rim,
    cap: c.dome,
    ring: black,
    basket: black,
    center: 0.281,
    diaphragm: 0.781,
    rim: 0.941,
  });
  f.disk(c.label, [0, 24, 3.6], 6.11, 5.8, 1.64, 1, 0.98, { m: 16 });
  legend(f, c.slot, 'JBL', [0, 24.3, 5.55], 8, 4.09, 0.48);
}
export function desktop(s, green) {
  const c = paints(s);
  const stripe = s.mat('print', green ? '95EB31' : '27ABFF');
  const blue = s.mat('cloth', '41526C');
  const coneInk = s.mat('cloth', '424649');
  const mark = s.mat('matte', 'B5B9BC');
  const w = green ? 38 : 39.81;
  for (const d of sides) {
    const a = -d * 0.065;
    const g = s.place([d * 43, 0, d * 4 - 1], [cos(a), 0, -sin(a)], Y);
    const f = cabinet(g, c, w, green ? 55.8 : 59.62, green ? 46.8 : 46.55, green ? 1.06 : 2.46, {
      active: d === -1,
    });
    if (green) {
      f.disk(stripe, [0, 0, 0.28], w - 1.72, 54.2, 0.52, 0.38, 0.71, { m: 16, ao: false });
      f.disk(c.front, [0, 0, 0.76], w - 3.07, 52.83, 0.59, 0.39, 0.69, { m: 16, ao: false });
    }
    const q = f.place([0, 0, green ? 1.37 : 0.08]);
    tweeter(q, c, 0, green ? 32 : 41.33, green ? 13.18 : 14.65, c.line, c.mesh, 0.65);
    cone(q, c, 0, green ? -7.66 : -5.07, 28.27, {
      cone: green ? coneInk : blue,
      ring: c.ink,
      cap: c.pvc,
      center: green ? 0.36 : 0.409,
      pattern: 58,
    });
    if (green) {
      q.torus(stripe, [0, -7.66, 0.58], Z, 28.97, 28.97, 0.67, { m: 8, steps: 52, ao: false });
      q.torus(stripe, [0, 32, 0.53], Z, 13.18, 13.18, 0.61, { m: 8, steps: 32, ao: false });
      q.disk(c.light, [-23, 31, 0.51], 3.8, 3.8, 0.51, 0.31, undefined, tiny);
      q.line(
        c.ink,
        [
          [-25, 29, 1.19],
          [-23, 31.8, 1.19],
          [-21, 29, 1.19],
        ],
        0.51
      );
    } else {
      q.disk(c.line, [0, -37.58, 0.11], w - 0.45, 0.37, 0.34, 0.19, 0.21, tiny);
      q.disk(d < 0 ? stripe : c.line, [0, -37.59, 0.62], 7.55, 0.56, 0.54, 0.22, 0.48, tiny);
      q.disk(c.rim, [31, -31.4, 0.38], 4.19, 3.5, 0.43, 0.36, 1.6, tiny);
      for (let j = -1; j < 2; j++)
        q.line(
          mark,
          [
            [29 + j * 1.82, -29.28, 0.86],
            [31 + j * 1.75, -33.46, 0.86],
          ],
          0.44,
          { m: 8 }
        );
    }
    if (d > 0) continue;
    const x = green ? 22 : -27.05,
      y = green ? -43.21 : -48.45;
    q.disk(green ? stripe : c.ink, [x, y, 1.04], 6.17, 6.17, 1.39, 0.67, undefined, { m: 24 });
    q.disk(c.metal, [x, y, 2.77], 5.17, 5.17, 2.31, 0.76, undefined, { m: 24 });
    q.bar(stripe, [x, y + 4.63, 5.13], [x, y + 1.53, 5.13], 0.32, { ao: false });
    for (let j of sides) port(q, c, j * 3.52 - 7, y, 2.46);
    if (!green) {
      q.disk(c.ink, [27, y, 1.23], 6.11, 6.11, 1.44, 0.62, undefined, tiny);
      q.disk(c.pvc, [27, y, 2.51], 4.99, 5, 0.97, 0.61, undefined, tiny);
      q.bar(c.light, [27, y + 1, 3.58], [27, y + 3, 3.58], 0.42, { ao: false });
      q.torus(c.light, [27, y - 2, 3.58], Z, 0.75, 0.75, 0.19, { m: 8, steps: 12, ao: false });
    }
  }
}

export { paints, port, bolts, cone, tweeter, cabinet };
