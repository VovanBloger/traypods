import { X, Y, Z, O, tau, pi, mul, plus, arc, range, sin, cos, norm, mix } from './loft.mjs';
import { wrap } from './voice.mjs';

const small = { ao: false, m: 16, low: true };
function coating(s) {
  return {
    yarn: s.mat('braid', 0, 0.96, 14), shell: s.mat('matte', 0, 1, 4), soft: s.mat('rubber', 1),
    inset: s.mat('matte', 1, 0.64), ink: s.mat('matte', '111114'),
    key: s.mat('matte', 1, 0.98, 9), text: s.mat('matte', (l, i) => i === 1 ? [101, 101, 106] : l[3]),
  };
}

function ribbon(s, g, z, r, thickness, start = 0, sweep = tau) {
  const count = sweep === tau ? 24 : 10;
  for (let i = 0; i < count; i++) {
    const a = start + sweep * i / count, b = a + sweep / count;
    const glow = Math.pow(0.5 + 0.5 * cos((a + b) / 2 + (sweep < tau ? -1.11 : 1.34)), 3);
    const color = s.mat('print', mix([49, 80, 255], [57, 249, 255], glow));
    g.sweep(color, arc([0, 0, z], mul(X, r), mul(Y, r), a - 0.003, b + 0.003, 4), thickness,
      { m: 8, ao: false });
  }
}

function button(c, g, mark, r, dome = true) {
  if (dome) {
    g.disk(c.inset, O, r + 0.44, r + 0.44, 0.54, 0.32, undefined, { m: 28, ao: false });
    g.disk(c.key, [0, 0, 0.3], r, r, 1.36, 1.12, undefined, { m: 28 });
  }
  const z = dome ? 1.73 : 0.32;
  const ink = dome ? c.text : c.key;
  const p = [0, 0, z], d = r * 0.5, width = r * 0.087;
  if (mark === 'mute') {
    g.torus(ink, p, Z, d, d, width, { m: 8, steps: 24, ao: false });
    g.line(ink, [[-d, d, z], [d, -d, z]], width);
  } else if (mark === 'dot') {
    g.disk(ink, p, r * 0.23, r * 0.23, 0.29, 0.1, undefined, small);
  } else {
    g.line(ink, [[-d, 0, z], [d, 0, z]], width);
    if (mark === '+') g.line(ink, [[0, -d, z], [0, d, z]], width);
  }
}

function jack(g, c) {
  g.disk(c.soft, O, 7, 7, 1.5, 1.2);
  g.disk(c.ink, [0, 0, 1.43], 5.1, 5.1, 0.42, 0.32);
  g.disk(c.key, [0, 0, 1.86], 1.15, 1.15, 0.14, 0.08, undefined, small);
}

// Rotate the latitude planes gradually between the horizontal base and the
// sloping seam. Points stay on one sphere, so there is no rim at the join.
export function echoDot(s, max) {
  const c = coating(s), g = s.at(O, Y);
  const r = 81, mid = -8.4, bottom = -0.834, top = max ? 1.027 : pi / 2 - 0.00022;
  const tilt = max ? 1.036 : 0.662, seam = max ? 1.027 : 0.04;
  const ring = (angle, shade = 1, shrink = 0) => {
    const roll = angle > seam ? tilt * (top - angle) / (top - seam)
      : Math.max(0, (angle - bottom) / (seam - bottom)) * tilt;
    const n = [0, cos(roll), sin(roll)], rad = (r - shrink) * cos(angle);
    return [
      plus([0, mid, 0], mul(n, (r - shrink) * sin(angle))),
      mul(X, rad), mul([0, sin(roll), -cos(roll)], rad),
      undefined, shade, 27 + angle * (max ? 18.15 : 28.45),
    ];
  };
  if (max) {
    s.loft(c.yarn, range(39, t => ring(bottom + (top - bottom) * t)), { m: 72, tiles: 107, solid: true });
    const n = [0, cos(tilt), sin(tilt)];
    const face = s.at(plus([0, mid, 0], mul(n, r * sin(top))), n);
    const radius = r * cos(top);
    face.disk(c.soft, O, radius, radius, 1.32, 1.25, undefined, { m: 64 });
    face.disk(s.mat('rubber', '25242B'), [0, 0, 1.09], radius - 1.18, radius - 1.18, 0.46, 0.36, undefined, { m: 60 });
    ribbon(s, face, 1.64, radius - 3, 1.76);
    face.disk(s.mat('matte', '1D1D22'), [0, 0, 1.67], radius - 4.4, radius - 4.4, 0.46, 0.43, undefined, { m: 60 });
    const keys = { ...c, key: s.mat('rubber', '37383D'), text: s.mat('matte', 'F1F0F0') };
    ['-', 'mute', '+'].forEach((v, i) => button(keys, face.place([(i - 1) * 21.4, 0, 2.26]), v, 9.4));
    for (const x of [-12, 12]) for (const y of [-20, 20])
      face.disk(c.ink, [x, y, 2.16], 0.88, 0.88, 0.2, 0.12, undefined, small);
  } else {
    const lower = range(16, t => ring(bottom + (seam - bottom - 0.004) * t));
    lower.push(ring(seam, 0.53, 0.36));
    s.loft(c.shell, lower, { m: 72, solid: true });
    const upper = range(31, t => ring(seam + 0.008 + (top - seam - 0.008) * t));
    upper.unshift(ring(seam, 0.62, 0.36));
    s.loft(c.yarn, upper, { m: 72, tiles: 163, solid: true });
    for (const [x, z, v] of [[-23, 0, '-'], [23, 0, '+'], [0, 23, 'mute'], [0, -23, 'dot']]) {
      const n = norm([x, Math.sqrt(r * r - x * x - z * z), z]);
      button(c, s.at(plus([0, mid, 0], mul(n, r - 0.29)), n), v, 9.2);
    }
    ribbon(s, g, -71.11, 53.1, 2.82);
  }
  g.disk(c.soft, [0, 0, -68.64], 54.48, 54.48, 1.43, 1.53, undefined, { m: 64 });
  g.disk(c.inset, [0, 0, -71.18], 49, 49, 1.73, 1.06, undefined, { m: 60 });
  const n = norm([0, -0.46, -1]);
  jack(s.at(plus([0, mid, 0], mul(n, r)), n), c);
}

export function echoPop(s) {
  const c = coating(s);
  const n = [0, 0.306, 0.952], face = s.at([0, 0.5, 19.5], n);
  // A rear dome with a flat, forward inclined knitted baffle.
  const back = [
    [-101, 0.1], [-100.5, 9], [-98.6, 22], [-94.3, 34], [-89, 44],
    [-82, 53.7], [-72, 63.4], [-61, 71], [-48, 76.5], [-35, 79.47],
    [-26, 80.2], [-14, 79.88], [-7, 78.72], [-3, 77.79], [-0.5, 76.65], [0, 75.69], [0, 0.2],
  ];
  face.loft(c.shell, back.map(([z, w]) => {
    const h = Math.min(w, 77 + z * 0.318);
    const offset = (w - h) * 0.54;
    return [[0, offset, z], [w, 0, 0], [0, h + offset, 0]];
  }), { m: 72, solid: true });
  const lower = s.at([0, -73, 18], Y);
  lower.disk(c.soft, O, 29.2, 28, 1.68, 1, undefined, { m: 48 });
  face.disk(c.inset, [0, 0, 0.42], 75.2, 75.2, 0.93, 0.71, undefined, { m: 64 });
  face.lathe(s.mat('tweed', 0, 1.09, 9), [
    [0.6, 0.02], [0.6, 73.3], [1.4, 74.2], [2.75, 73.7], [3.78, 72], [4.46, 66],
    [4.9, 53], [5.14, 29], [5.17, 0.03],
  ], { m: 72, tiles: 14, solid: true });
  ribbon(s, face, 0.73, 76.15, 1.58, 1.064, 1.013);
  ['-', 'mute', '+'].forEach((v, i) => {
    const a = (i - 1) * 0.267;
    const p = [79.95 * sin(a), 80.7 * cos(a), -24];
    button(c, face.at(p, [sin(a), cos(a), -0.032]), v, 8.16);
  });
  jack(s.at([0, -44, -69.75], [0, -0.3, -1]), c);
}

export function echoStudio(s) {
  const c = coating(s), g = s.at(O, Y);
  wrap(g, c.yarn, [
    [-39.52, 0.02, 0.46], [-39.52, 66.1, 0.56], [-39.17, 67.25, 0.8], [-38.4, 67.71],
    [-35, 67.77], [-14, 67.77], [57, 67.77], [68, 67.68], [72, 67.32], [74, 66.75],
    [76, 65.69], [77.1, 64.14], [77.82, 61.95], [77.9, 59.3, 0.72], [76, 0.02],
  ], 157, 2.73);
  wrap(g, c.yarn, [
    [-78.5, 0.02], [-78.5, 59, 0.68], [-77.87, 63.4], [-76, 66.41], [-72.65, 67.7],
    [-58.1, 67.77], [-56.9, 67.13, 0.91], [-56.55, 66.4, 0.57], [-56.55, 0.02, 0.5],
  ], 157, 2.73);
  g.disk(c.soft, [0, 0, -79.23], 58, 58, 1.64, 1.1);
  // The bass port goes all the way through. Build the two remaining
  // circular segments and lining instead of painting a black slot.
  for (const sign of [-1, 1]) {
    const arcSide = s.at([54.6 * sign, -48.05, 0], mul(X, sign), Y);
    const axis = range(17, t => {
      const a = 0.637 * (1 - t * 0.9995);
      return [67.77 * cos(a) - 54.6, 8.75, 67.77 * sin(a), 0.54, 1, 42.8 * t / 2.73];
    });
    arcSide.lathe(c.yarn, axis, { m: 24, tiles: 45 });
    arcSide.disk(c.inset, [0, 0, 0.53], 8.65, 39.74, 0.66, 0.38, 0.44);
  }
  for (const y of [-39.77, -56.29]) g.disk(c.inset, [0, 0, y], 66.6, 66.6, 0.39, 0.27, undefined, { m: 64 });
  g.disk(c.soft, [0, 0, 77.31], 60.47, 60.47, 0.94, 0.69, undefined, { m: 60 });
  g.disk(c.shell, [0, 0, 78.19], 57.3, 57.3, 0.66, 0.4, undefined, { m: 64 });
  ribbon(s, g, 78.34, 58.22, 1.81);
  g.disk(c.inset, [0, 0, 78.77], 39, 39, 0.34, 0.21, undefined, { m: 60 });
  g.disk(s.mat('perf', 1, 1.08, 13), [0, 0, 79.08], 37.89, 37.89, 0.28, 0.20, undefined, { m: 60, tiles: 15 });
  for (const [j, mark] of ['mute', '-', '+', 'dot'].entries()) {
    const a = (j - 1.5) * 0.48;
    button(c, g.place([48.13 * sin(a), -48.13 * cos(a), 78.92]), mark, 6.1);
  }
  for (let i = 0; i < 7; i++) {
    const a = pi * 2 * i / 7;
    g.disk(c.ink, [45.55 * sin(a), 45.55 * cos(a), 78.87], 0.65, 0.65, 0.21, 0.06, undefined, small);
  }
  const back = s.at([0, -67.7, -67.6], mul(Z, -1), mul(X, -1));
  back.disk(c.inset, O, 14.5, 7.31, 0.68, 0.39, 2.54);
  for (const x of [-6.81, 6.81]) back.disk(c.ink, [x, 0, 0.82], 3.44, 3.44, 0.25);
}
