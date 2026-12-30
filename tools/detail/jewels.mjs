import { X, Y, Z, O, mul, cross, range, sin, cos } from './loft.mjs';

// Charging cases are drawn at their open angle. The seated buds, contact pads,
// silicone sleeves and camera all use the same coordinates as the hinge.
export const sm = { m: 16, low: true, ao: false };
export const sides = [-1, 1];
export function socket(g, trim, hole, contact, p, n, w = 10) {
  const c = g.at(p, n);
  c.disk(trim, O, w + 1, 4.3, 0.57, 0.44, 4.2, { m: 24 });
  c.disk(hole, [0, 0, 0.54], w, 3.6, 0.5, 0.38, 3.51, { m: 24 });
  c.disk(contact, [0, 0, 0.94], w * 0.65, 1.15, 0.25, 0.17, 0.83, sm);
}
export function casePaint(s, bright = 'metal', col = 0) {
  return {
    skin: s.mat(bright, col),
    tray: s.mat('matte', col, 0.92),
    lid: s.mat('gloss', col, 0.91),
    well: s.mat('matte', col, 0.78),
    rim: s.mat('metal', col, 0.93),
    etch: s.mat('metal', col, 0.53, 20),
    edge: s.mat('gloss', col, 0.66),
    dark: s.mat('matte', '181819'),
    guide: s.mat('bright', 'A4A4A9'),
    contact: s.mat('bright', 'D6AB61'),
    light: s.mat('print', 'FFFFFF'),
    green: s.mat('print', '57FC66'),
  };
}
export function recess(g, k, x, y, w, h, corner = null, deep = 0.48, z = 0) {
  const section = (o, f, a) => [o, w * f, h * f, corner && corner * f, a];
  g.place([x, y, z]).lathe(
    k,
    [
      section(0, 1, 0.94),
      section(0.22, 0.985, 0.91),
      section(0.28, 0.95, 0.84),
      section(0.31, 0.86, 0.77),
      section(0.32, 0.66, deep + 0.08),
      section(0.34, 0.41, deep),
      section(0.35, 0.001, deep),
    ],
    { m: 36, ao: false }
  );
}
export function clamshell(
  g,
  c,
  { w = 80, d = 38, h = 80, r = 34, style = 'egg', theta = 1.12, cap = 28, usb = true, clear = false } = {}
) {
  const pan = g.at(O, Y);
  const ring = (z, x, y, a = 1) => [h * z, x * w, y * d, r ? Math.min(x, y) * r : null, a];
  // A narrow waist just before the seam is characteristic of the pebble cases.
  const belly =
    style === 'egg'
      ? [
          [-1, 0.001, 0.001],
          [-0.998, 0.109, 0.115],
          [-0.982, 0.24, 0.252],
          [-0.953, 0.364, 0.39],
          [-0.9, 0.5, 0.55],
          [-0.816, 0.64, 0.73],
          [-0.7, 0.764, 0.873],
          [-0.574, 0.857, 0.94],
          [-0.431, 0.934, 0.98],
          [-0.3, 0.976, 0.996],
          [-0.164, 1, 1],
          [-0.052, 0.994, 0.992],
          [-0.015, 0.986, 0.984],
        ]
      : style === 'purse'
        ? [
            [-1, 0.001, 0.001],
            [-1, 0.35, 0.25],
            [-0.994, 0.56, 0.51],
            [-0.97, 0.72, 0.7],
            [-0.92, 0.82, 0.82],
            [-0.85, 0.9, 0.906],
            [-0.75, 0.955, 0.96],
            [-0.61, 0.983, 0.989],
            [-0.45, 0.998, 0.999],
            [-0.27, 1, 1],
            [-0.04, 0.999, 0.992],
            [-0.009, 0.996, 0.99],
          ]
        : [
            [-1, 0.001, 0.001],
            [-1, 0.3, 0.22],
            [-0.998, 0.53, 0.43],
            [-0.985, 0.626, 0.61],
            [-0.956, 0.736, 0.76],
            [-0.903, 0.805, 0.844],
            [-0.821, 0.869, 0.926],
            [-0.72, 0.928, 0.958],
            [-0.599, 0.97, 0.988],
            [-0.46, 0.992, 1],
            [-0.31, 1, 1],
            [-0.04, 1, 1],
            [-0.01, 0.994, 0.994],
          ];
  const end = belly.at(-1)[1] - 0.006;
  pan.lathe(c.skin, belly.map((t) => ring(...t)).concat([ring(0, end, end), ring(0, end - 0.023, end - 0.05)]), {
    m: 64,
  });
  pan.lathe(
    c.rim,
    [
      ring(-0.013, end - 0.027, end - 0.056),
      ring(0, end - 0.025, end - 0.053),
      ring(0.012, end - 0.029, end - 0.061),
      ring(0.019, end - 0.049, end - 0.091),
      ring(0.02, end - 0.06, end - 0.11),
    ],
    { m: 56 }
  );
  pan.lathe(
    c.tray,
    [
      ring(0.02, end - 0.06, end - 0.11),
      ring(0.021, end - 0.12, end - 0.18),
      ...range(7, (t) => ring(0.021, 0.81 - 0.809 * t, 0.77 - 0.769 * t)),
    ],
    { m: 48 }
  );
  const v = [0, sin(theta), -cos(theta)],
    n = cross(X, v);
  const lid = g.place([0, 1.9, -d * 0.835], X, v, n).place([0, d * 0.91, 0]);
  lid.lathe(
    clear ? c.clear : c.skin,
    [
      [-cap, 0.06, 0.06, r && 0.03],
      [-cap * 0.99, w * 0.33, d * 0.33, r && r * 0.28],
      [-cap * 0.95, w * 0.55, d * 0.58, r && r * 0.51],
      [-cap * 0.85, w * 0.71, d * 0.73, r && r * 0.67],
      [-cap * 0.69, w * 0.84, d * 0.86, r && r * 0.82],
      [-cap * 0.47, w * 0.92, d * 0.94, r && r * 0.93],
      [-cap * 0.24, w * 0.965, d * 0.978, r && r * 0.96],
      [-cap * 0.06, w * 0.974, d * 0.996, r && r * 0.98],
      [-0.52, w * end, d * 0.992, r && r * 0.955],
      [0.1, w * end - 0.62, d * 0.976, r && r * 0.942],
      [0.15, w * end - 3, d * 0.91, r && r * 0.893],
      [0.08, w * end - 4, d * 0.88, r && r * 0.86],
    ],
    { m: 56 }
  );
  if (!clear)
    lid.lathe(
      c.well,
      [
        [0.08, w * end - 4, d * 0.88, r && r * 0.86],
        [0.1, w * end - 5, d * 0.86, r && r * 0.85],
        ...range(7, (t) => [
          -0.36 - 1.6 * t * (2 - t),
          w * (0.84 - 0.839 * t),
          d * (0.78 - 0.779 * t),
          r && r * (0.74 - 0.739 * t),
          0.86 + 0.12 * t,
        ]),
      ],
      { m: 48, ao: false }
    );
  g.puck(c.edge, [0, 0, -d * 0.848], X, 3.9, 3.9, w * 0.4, 0.71, { m: 24 });
  g.puck(c.rim, [0, 0, -d * 0.85], X, 4.12, 4.1, w * 0.338, 0.5, { m: 20 });
  if (usb) socket(g, c.edge, c.dark, c.guide, [0, -h, 0.05], [0, -1, 0], 8.1);
  return { lid, plate: pan.place([0, 0, h * 0.021]), pan };
}
export function sleeve(g, k, slot, sound, ring = 1) {
  const h = g.place(O, mul(X, ring), mul(Y, ring), mul(Z, ring));
  h.lathe(
    slot,
    [
      [-2, 9],
      [0, 10.6],
      [3, 10.7],
      [5, 9],
      [6, 7],
    ],
    { m: 28 }
  );
  h.lathe(
    k,
    [
      [0.8, 11.4],
      [0.7, 13],
      [1.2, 14.6],
      [2.4, 15.4],
      [4.9, 15.7],
      [8.2, 15.2],
      [11.2, 14.2],
      [14.3, 12.1],
      [16.2, 9.6],
      [17.2, 7.7],
      [17, 6.15],
      [16.4, 5.65],
      [15, 5.4],
      [11.6, 5.4, 5.4, null, 0.47],
    ],
    { m: 36 }
  );
  h.disk(sound, [0, 0, 12], 5.45, 5.45, 1.22, 0.68, undefined, { m: 28, tiles: 14, v: 3 });
}
