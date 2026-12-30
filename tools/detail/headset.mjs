import { X, Y, Z, O, pi, mul, norm, plus, minus, curve, range, sin, cos, mix, len } from './loft.mjs';
import { arch } from './headphones.mjs';

export const sides = [-1, 1],
  sm = { m: 16, low: true, ao: false };

export function padded(s, k, edge, { w = 69, h = 75, y = 10, r = 7, d = 15, a = 1.37, stitched = true } = {}) {
  arch(s, k, {
    w,
    h,
    y,
    start: -a,
    end: a,
    r: (t) => r * (1 - 0.33 * (2 * t - 1) ** 6),
    d,
    c: 0.68,
    n: 48,
    m: 20,
    tiles: 38,
  });
  arch(s, k, {
    w,
    h,
    y,
    start: -a + 0.061,
    end: a - 0.061,
    r: (t) => 0.84 + 3.83 * (1 - (2 * t - 1) ** 6),
    d: d * 0.96,
    c: 0.77,
    n: 40,
    m: 16,
    offset: -r * 0.899,
    tiles: 53,
  });
  for (const dir of sides) {
    const hem = range(58, (t) => {
      const q = (2 * t - 1) * a,
        p = 2.2 + (stitched && Math.round(58 * t) % 2 ? 0.61 : 0);
      return [(w + p) * sin(q), y + (h + p) * cos(q), d * 0.994 * dir];
    });
    s.line(edge, hem, stitched ? 0.5 : 0.34, { cap: false });
  }
}
export function boom(
  s,
  g,
  { r = 1.58, p = [-22, -35, 4.1], foam = true, tip = [-5, -76, 88], k = null, mouth = 1 } = {}
) {
  const wire = s.mat('rubber', '18181B'),
    cap = k ?? s.mat('metal', '252527'),
    ring = s.mat('metal', '49494D');
  const start = g.pv(p);
  const bend = plus(start, [-5, -7, 9]);
  const t = curve([start, plus(start, [-12, -19, 25]), plus(tip, [24, -9, -10]), tip], 25);
  const n = norm(minus(tip, t.at(-2)));
  s.sweep(wire, t, r, { m: 12, ref: X });
  s.bar(cap, plus(start, [2, 2.5, -3.4]), bend, r * 2.08, { m: 16 });
  s.bar(ring, plus(bend, [0.41, 0.5, -0.61]), bend, r * 2.17, { m: 16 });
  const b = s.at(tip, n);
  if (foam) {
    b.puck(cap, [0, 0, -8], Z, 3.41, 3.41, 3.61, 0.77, { m: 20 });
    b.lathe(
      s.mat('cloth', '212225'),
      [
        [-9, 1.74, 1.55, null, 0.52, 0],
        [-9.11, 4.76, 5.58, null, 0.84, 1],
        [-7.7, 7.14, 7.52, null, 1, 2],
        [-4.05, 8.6, 9.1, null, 1, 4],
        [0.31, 8.99, 9.42, null, 1, 7],
        [5, 8.64, 9.1, null, 1, 9.4],
        [9.32, 7.61, 8.13, null, 1, 12],
        [12.43, 4.66, 4.81, null, 1, 14],
        [13.44, 0.04, 0.04, null, 1, 15],
      ].map(([z, w, h, k, a, t]) => [z * mouth, w * mouth, h * mouth, k, a, t]),
      { m: 28, tiles: 53 }
    );
  } else {
    b.disk(cap, O, 4.47, 4.39, 10.25, 3.09, 3.77, { m: 24 });
    const p = b.at([0, 4.1, 2], Y, Z);
    p.disk(wire, O, 4.43, 1.63, 0.72, 0.6, 1.57, sm);
    for (let i = -2; i <= 2; i++) p.bar(ring, [1.49 * i, -1.38, 0.71], [1.49 * i, 1.38, 0.71], 0.27, { ao: false });
    b.puck(ring, [0, 0, -8.1], Z, 4.43, 4.42, 0.41, 0.31, { m: 16 });
  }
}
export function yoke(
  g,
  k,
  hinge,
  { w = 37.1, h = 50.05, z = 6.74, pivot = -4, r = 4.41, wide = 5.21, gap = false, arcAngle = pi / 2 + 0.044 } = {}
) {
  const depth = (t) => z + 0.83 * cos(t);
  const at = (t, s = 0) => [(w + s) * sin(t), pivot + (h + s) * cos(t), depth(t)];
  if (gap) {
    for (const a of [-r, r]) {
      g.sweep(
        k,
        range(43, (q) => at((2 * q - 1) * arcAngle, a)),
        [2.07, 1.42, 0.41],
        { m: 12, cap: true }
      );
    }
    for (const t of [-1.34, -0.39, 0, 0.39, 1.34])
      g.bar(k, at(t, -r), at(t, r), [2.05, t ? 1.1 : 2.8, 0.45], { m: 12 });
  } else {
    g.loft(
      k,
      range(44, (q) => {
        const t = (q * 2 - 1) * arcAngle;
        const swell = (1 - q) * q * 4;
        return [
          at(t),
          [sin(t) * (r * (0.81 + 0.19 * swell)), cos(t) * r, 0],
          [0, 0, wide - 1.1 * swell],
          [0.32, 0.33],
        ];
      }),
      { m: 16 }
    );
  }
  for (let d of sides) {
    const stop = at(arcAngle * d);
    const hub = g.at(stop, mul(X, d), Z);
    hub.disk(hinge, O, 5.31, 6.13, 3.79, 0.89, 2.51, { m: 20 });
    hub.disk(k, [0, 0, 3.81], 2.18, 2.17, 0.27, 0.21, undefined, sm);
    hub.disk(hinge, [0, 0, 4.02], 1.41, 1.41, 0.16, 0.11, undefined, sm);
  }
  return g.pv(at(0));
}
export function slider(s, side, k, start, end, { trim = k, w = 14.21, d = 5.77, track = k, loose = true } = {}) {
  let joint = plus(start, [0, -10.2, 0]);
  const g = s.at(start, Y, Z);
  g.disk(k, O, w, d, 9.98, 1.31, 3.2, { m: 24 });
  g.disk(trim, [0, 0, -8.99], w + 0.1, d + 0.1, 0.55, 0.32, 3.2, sm);
  for (let j of sides) g.puck(trim, [j * 9.04, -side * d, -1], mul(Y, -side), 1.21, 1.21, 0.35, 0.2, sm);
  const v = minus(end, joint);
  const t = s.at(mix(end, joint, 0.5), norm(v), Z);
  const r = len(v) / 2 + 2;
  t.disk(track, O, loose ? 5.32 : 8.91, loose ? 2.7 : 3.86, r, 0.68, 1.55, { m: 20 });
}
