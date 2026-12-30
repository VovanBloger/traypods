import { X, Y, Z, O, pi, mul, norm, plus, minus, curve, range, sin, cos, abs } from './loft.mjs';

import { arch, cushion, placeCup } from './headphones.mjs';
import { legend } from './lettering.mjs';
import { paints } from './pro.mjs';
const both = [-1, 1],
  sm = { m: 20, ao: false },
  tiny = { m: 12, ao: false, low: true };
function jack(g, c, w, h, z, j) {
  const a = j === 0 ? -0.21 : 0.293;
  const t = g.at([w * sin(a), -h * cos(a), z], [sin(a), -cos(a), 0], [cos(a), sin(a), 0]);
  if (j === 0) {
    t.disk(c.edge, O, 5.65, 1.979, 0.42, 0.21, 1.74, sm);
    t.disk(c.dark, [0, 0, 0.368], 4.7, 1.5, 0.29, 0.12, 1.336, sm);
    t.disk(c.housing, [0, 0, 0.587], 3.884, 0.316, 0.196, 0.12, 0.29, tiny);
  } else {
    t.disk(c.arm, O, 2.88, 2.88, 0.493, 0.31, undefined, sm);
    t.disk(c.dark, [0, 0, 0.448], 1.946, 1.946, 0.281, 0.18, undefined, sm);
  }
}
function keys(g, c, w, h, z, q) {
  for (let i of [0, 1, 2]) {
    const a = 0.337 + i * 0.263;
    const p = [q * w * cos(a), -h * sin(a), z],
      axis = [cos(a) * q, -sin(a), 0];
    const b = g.at(p, axis, [sin(a), q * cos(a), 0]);
    b.disk(c.shell, O, 4.26, 1.469, 0.692, 0.489, 1.36, sm);
  }
}
function port(g, c, p, r = 1.32) {
  g.disk(c.edge, p, r + 0.464, r + 0.464, 0.291, 0.16, undefined, tiny);
  g.disk(c.dark, plus(p, [0, 0, 0.238]), r, r, 0.18, 0.12, undefined, tiny);
}
export function quiet(s, v) {
  const c = paints(s),
    ultra = v === 'ultra',
    nc = v === 700;
  const raised = s.mat('bright', 1, 0.854);
  const k = ultra ? c.hide : c.shell;
  const W = nc ? 78.14 : 73.26,
    H = nc ? 71.44 : 55.47,
    Y0 = nc ? 11.82 : 22.84;
  let end = nc ? 1.07 : 1.421;
  arch(s, k, {
    w: W,
    h: H,
    y: Y0,
    start: -end,
    end,
    r: nc ? 5.29 : 6.38,
    d: (t) => (nc ? 6.44 + 6.07 * sin(t * pi) : 12.13 + 2.41 * sin(t * pi)),
    c: 0.91,
    m: 20,
  });
  arch(s, c.pad, {
    w: W,
    h: H,
    y: Y0,
    start: -end * 0.835,
    end: end * 0.835,
    r: (t) => (nc ? 3.06 : 4.36) * Math.min(1, 0.08 + sin(t * pi) * 4),
    d: (t) => (nc ? 9.42 : 12.1) * Math.min(1, 0.09 + sin(t * pi) * 4),
    c: 0.922,
    m: 16,
    offset: (t) => -4.41 * Math.min(1, 0.4 + sin(t * pi) * 3),
  });
  for (let q of both) {
    const { g } = placeCup(s, q, 46.28, -35.54, nc ? 0.321 : 0.273, 0.173);
    const w = nc ? 34.43 : 35.79,
      h = nc ? 43.29 : 44.32;
    const sample = (x, y, z) => g.pv([x, y, z]);
    cushion(g, s, w, h, 0, ultra ? 23.46 : 20.49, { piping: c.piping, foam: { id: c.pad }, well: 0.516 });
    g.disk(c.piping, O, w - 0.41, h - 0.44, 1.54, 0.87, undefined, { m: 48, ao: false });
    const z = nc ? 17.64 : ultra ? 21.14 : 19.33;
    g.lathe(
      c.body,
      [
        [0.48, 0.1, 0.12],
        [0.49, w - 0.13, h - 0.29],
        [1.11, w + 0.24, h + 0.34],
        [3.11, w + 0.81, h + 0.68],
        [6.47, w + 0.294, h + 0.01],
        [10.12, w - 1.02, h - 1.76],
        [z - 3.68, w - 3.97, h - 5.08],
        [z - 1.67, w - 6, h - 8],
        [z - 0.87, w - 7.45, h - 9.39],
        [z - 1.04, 0.06, 0.052],
      ],
      { m: 56, solid: true }
    );
    g.disk(c.shell, [0, 0, z - 0.64], w - 7.59, h - 9.38, 0.931, 0.73, undefined, { m: 52, ao: false });
    g.disk(c.body, [0, 0, z], w - 8.12, h - 10.05, 2.17, 2.09, undefined, { m: 56, ao: false });
    const tx = g.place([0, 0, z + 2.41], X, [0.318, 1, 0], Z);
    legend(
      tx,
      c.label,
      'BOSE',
      [nc ? -9.41 * q : 0, nc ? 4 : -0.784, 0],
      nc ? 14.16 : 19.52,
      nc ? 2.62 : 3.47,
      nc ? 0.449 : 0.62
    );
    if (nc) {
      const from = [q * W * sin(end), Y0 + H * cos(end), 0];
      let a = sample(10 * q, -26.31, 20.41);
      const pts = curve([from, plus(from, [q * 14.31, -31, -4]), sample(q * 12, 7.64, 28.13), a], 38);
      s.sweep(raised, pts, (t) => [5.746 - 1.94 * t, 3.55 - 1.36 * t, 2.14], { ref: Z, m: 16, cap: true });
      g.ball(c.arm, [10 * q, -26.1, 20.46], 3.76, 4.31, 2.77, sm);
      g.disk(c.shell, [q * 18, -14, 19.77], 3.09, 4.34, 0.483, 0.36, 2.77, sm);
    } else {
      const top = [q * W * sin(end), Y0 + H * cos(end), 0];
      const peg = sample(0, 37.05, 13.84);
      const guide = curve([top, plus(top, [q * 0.83, -10.96, 0.41]), sample(0, 39.63, 13.41), peg], 13);
      s.sweep(ultra ? raised : c.shell, guide, [ultra ? 8.81 : 11.46, 4.17, 2.96], { m: 16, ref: Z, cap: true });
      const cap = s.at(top, [q * 0.19, -0.98, 0], Z);
      cap.disk(k, O, 12.41, 6.36, 3.11, 2.19, 5.11, sm);
      cap.disk(c.edge, [0, 0, 3.23], 11.58, 5.51, 0.839, 0.54, 4.72, sm);
      const bez = range(34, (t) => {
        let a = pi * (0.071 + t * 0.858);
        return [(w - 2.05) * cos(a), (h - 4.317) * sin(a), 14.74 - 4.41 * abs(cos(a))];
      });
      g.sweep(ultra ? raised : c.body, bez, (t) => [4.49, 4.84 + 0.49 * cos(t * pi * 2), 3.93], {
        ref: Z,
        m: 16,
        cap: true,
      });
      for (let j of both) {
        const p = bez.at(j < 0 ? 0 : -1);
        g.ball(ultra ? raised : c.shell, p, 4.169, 5.33, 4.62, sm);
      }
      if (!ultra) {
        const slider = g.place([0, 18.86, z + 2.39]);
        slider.disk(c.piping, O, 5.91, 2.37, 0.41, 0.279, 2.27, sm);
        slider.disk(c.arm, [-2.37, 0, 0.49], 3, 2.07, 0.71, 0.41, 1.95, sm);
      }
      for (let j of [0, 1, 2]) {
        g.disk(c.piping, [q * 23.11, -3.27 + j * 2.03, z + 1.87], 0.441, 0.683, 0.59, 0.139, undefined, tiny);
      }
    }
    jack(g, c, w, h, 6, q < 0 ? 1 : 0);
    if (q === 1) keys(g, c, w, h, 6, q);
  }
}
export function momentum(s) {
  const c = paints(s),
    woven = s.mat('braid', 1, 0.946);
  arch(s, c.pad, { w: 70, h: 59, y: 19, start: -1.42, end: 1.42, r: 6.39, d: 15.33, c: 0.89, m: 20 });
  arch(s, woven, {
    w: 70,
    h: 59,
    y: 19,
    start: -1.41,
    end: 1.41,
    r: 4.53,
    d: 15.51,
    c: 0.71,
    offset: 4.34,
    m: 28,
    n: 56,
    tiles: 29,
  });
  for (let q of both) {
    const { g } = placeCup(s, q, 47.78, -35.26, 0.219, 0.064);
    cushion(g, s, 33.47, 45.21, 0.2, 21.36, { piping: c.piping, foam: { id: c.pad }, well: 0.48 });
    g.disk(c.body, [0, 0, 2.44], 34.27, 45.71, 2.66, 1.72, undefined, { m: 48, ao: false });
    g.lathe(
      c.body,
      [
        [4.71, 0.16, 0.12],
        [4.71, 33.84, 45.36],
        [6.34, 34.11, 45.64],
        [10.14, 33.72, 45.02],
        [13.68, 32.4, 43.11],
        [16.74, 31, 40.67],
        [18.61, 29.26, 38.74],
        [18.88, 27.32, 37.92],
        [18.92, 0.14, 0.15],
      ],
      { m: 52, solid: true }
    );
    g.disk(c.edge, [0, 0, 18.82], 28.12, 38.11, 0.51, 0.47, undefined, { m: 48, ao: false });
    g.disk(c.body, [0, 0, 19.31], 27.67, 37.87, 1.39, 1.24, undefined, { m: 52, ao: false });
    const holder = s.at([q * 69.06, 30.23, 0], mul(X, q), mul(Z, -q));
    holder.disk(c.shell, O, 15.46, 4.21, 6.46, 1.87, 2.12, sm);
    const tile = holder.place([0, 7.83, 8.89]);
    tile.disk(c.label, O, 6.37, 4.73, 0.81, 0.74, 0.862, sm);
    tile.line(
      c.shell,
      [
        [-4.36, -2.66, 0.81],
        [-1.65, -1.84, 0.81],
        [2.12, 2.27, 0.81],
        [4.46, 2.77, 0.81],
      ],
      1.1
    );
    const p0 = holder.pv([0, -4.02, 0]);
    s.line(
      c.body,
      curve([p0, plus(p0, [q * 2, -12, 0]), g.pv([0, 45.51, 9.42]), g.pv([0, 40.11, 9.42])]),
      [6.41, 3.82, 2.5],
      { m: 16, ref: Z }
    );
    for (let k of both)
      for (let a of [-0.55, 0.58]) {
        port(g, c, [k * 27.43 * cos(a), 37.88 * sin(a), 20.37], 0.706);
      }
    jack(g, c, 34, 45.61, 6.56, q > 0 ? 0 : 1);
    if (q > 0)
      for (let i = 0; i < 5; i++) {
        let a = 0.536 + 0.064 * i;
        g.disk(c.label, [-29.03 * cos(a), -38.71 * sin(a), 18.72], 0.71, 0.68, 0.53, 0.26, undefined, tiny);
      }
  }
}

function curvedBand(s, c, p) {
  const { w = 70, h = 61, end = 1.411, y = 17, depth = 12, r = 4.7 } = p;
  arch(s, c.body, { w, h, y, start: -end, end, d: depth, r, c: 0.715, m: 24 });
  const smooth = (t) => 0.014 + 0.986 * Math.min(1, 5 * sin(pi * t) ** 0.751);
  arch(s, c.pad, {
    w,
    h,
    y,
    start: -end * 0.51,
    end: end * 0.51,
    r: (t) => smooth(t) * 3.19,
    d: (t) => smooth(t) * depth * 0.947,
    c: 0.893,
    m: 16,
    n: 32,
    offset: -r + 0.3,
  });
  for (let q of both) {
    let a = end * q;
    const t = s.at([w * sin(a), y + h * cos(a), 0], [q * cos(a), -sin(end), 0], Z);
    t.disk(c.shell, O, depth, r + 0.13, 1.36, 0.48, r * 0.67, sm);
    t.disk(c.housing, [0, 0, 1.53], depth * 0.88, r - 0.27, 0.42, 0.29, r * 0.58, sm);
  }
  return (q) => [q * w * sin(end), y + h * cos(end), 0];
}
function slope(s, c, g, q, top, target, opts = {}) {
  const { w = 10.34, d = 4.91, r = 3.57, k = c.body, curveX = 5.21, p = 8.51 } = opts;
  const pre = g.pv(target);
  const points = curve([top, plus(top, [q * curveX, -p, 0]), plus(pre, [q * 3, p * 0.88, 0]), pre], 19);
  s.sweep(k, points, (t) => [w * (1 - 0.096 * t), d, r], { m: 16, ref: Z, cap: true });
  return points;
}
function shoulder(g, c, w, h, z, rad = 0.714, material = c.shell) {
  const arm = range(38, (t) => {
    const a = (0.5 + rad * 0.5 - t * rad) * pi;
    return [w * cos(a), h * sin(a), z + 2.01 * cos(a * 2)];
  });
  g.sweep(material, arm, [3.67, 4.11, 2.81], { ref: Z, m: 16, cap: true });
  for (let q of both) g.ball(material, arm.at(q > 0 ? 0 : -1), 3.85, 3.99, 3.47, sm);
}
function cup(g, s, c, w, h, r) {
  cushion(g, s, w, h, 0.12, 20.27, { foam: { id: c.pad }, well: 0.523, piping: c.piping });
  g.disk(c.piping, [0, 0, 0.16], w + 0.069, h + 0.171, 1.03, 0.51, undefined, { m: 44, ao: false });
  g.lathe(
    c.body,
    [
      [0.71, 0.1, 0.11],
      [0.71, w - 0.21, h - 0.31],
      [1.34, w + 0.241, h + 0.214],
      [2.61, w + 0.56, h + 0.51],
      [5.76, w + 0.21, h + 0.171],
      [9, w - 0.64, h - 0.71],
      [r - 2, w - 4.01, h - 4.12],
      [r, w - 7.66, h - 7.81],
      [r, 0.07, 0.08],
    ],
    { m: 48, solid: true }
  );
}
export function sonyLite(s, v) {
  const c = paints(s),
    ult = v === 'ult',
    light = v === 520;
  const k = s.mat('rubber', 0, 0.81),
    m = s.mat('metal', 0, 0.931);
  const b = curvedBand(s, c, {
    w: light ? 72.68 : 72.86,
    end: 1.433,
    h: light ? 62.31 : 58.87,
    y: light ? 20.61 : 20.22,
    r: light ? 4.19 : ult ? 6.51 : 5.01,
    depth: ult ? 12.27 : 10.43,
  });
  for (let q of both) {
    let [w, h] = light ? [34.23, 34.23] : [35.81, 43.13];
    const { g } = placeCup(s, q, light ? 51.46 : 47.61, light ? -43.11 : -36.64, light ? 0.203 : 0.264, 0.096);
    cup(g, s, c, w, h, light ? 12.04 : 16.87);
    let p = slope(s, c, g, q, b(q), [0, h - 2, 11.17], { w: light ? 10.46 : 11.24, d: ult ? 6.12 : 4.56 });
    const stamp = s.place(p[8], norm(minus(p[10], p[6])), mul(Z, -q));
    legend(
      stamp,
      ult ? c.reflection : c.label,
      'SONY',
      [0, 0, ult ? 6.34 : 4.81],
      12.8,
      3.06,
      0.429,
      (x) => -0.012 * x * x
    );
    if (light) {
      g.disk(m, [0, 0, 12.66], 24.66, 24.66, 2.51, 2.26, undefined, { m: 52 });
      g.disk(c.body, [0, 0, 15.01], 22.42, 22.42, 0.63, 0.41, undefined, { m: 52 });
      shoulder(g, c, 29.7, 29.7, 10.71, 0.993);
      for (let j of both) port(g, c, [j * 26.6, 0, 13.46], 1.31);
    } else if (ult) {
      g.lathe(
        k,
        [
          [13.91, 0.1, 0.1],
          [14, 31.51, 35.34],
          [16, 31.66, 34.29],
          [19.1, 30.22, 32.87],
          [25, 26.65, 26.98],
          [25.51, 26.27, 26.39],
          [25.71, 0.1, 0.1],
        ],
        { m: 48, solid: true }
      );
      g.disk(c.body, [0, 0, 25.75], 25.73, 25.74, 0.79, 0.61, undefined, { m: 48 });
      shoulder(g, c, 33.59, 38.72, 14.68, 0.72);
      g.disk(c.edge, [0, 32, 17.89], 6.14, 5.47, 2.06, 1.91, 4.81, sm);
      g.disk(c.piping, [0, 32, 19.46], 2.59, 2.12, 0.34, 0.26, 1.74, sm);
      if (q < 0) g.disk(c.label, [24, -14, 20.6], 3.44, 1.68, 1.43, 0.81, 1.4, sm);
    } else {
      g.disk(c.piping, [0, 0, 16.69], 28.5, 31.7, 1.24, 0.82, undefined, { m: 48, ao: false });
      g.disk(c.shell, [0, 0, 17.43], 27.63, 30.91, 1.99, 1.44, undefined, { m: 48 });
      shoulder(g, c, 31.93, 36.42, 15.97, 0.949);
      g.disk(c.cable, [0, 21.61, 19.51], 1.54, 3.54, 0.27, 0.18, 1.51, sm);
      g.disk(k, [0, 21.61, 19.71], 1.12, 3.21, 0.21, 0.13, 1.07, sm);
    }
    jack(g, c, w, h, 6.57, q > 0 ? 0 : 1);
    if (q > 0) keys(g, c, w, h, 6.18, q);
  }
}
function jblWord(g, k, z, scale) {
  let p = (x, y) => [x * scale, y * scale, z];
  const lines = [
    [
      [-6.4, 4],
      [-6.4, -2.65],
      [-7.42, -4],
      [-9.6, -4],
      [-10.4, -2.77],
    ],
    [
      [-2.98, -4],
      [-2.98, 4],
      [0.52, 4],
      [1.51, 2.94],
      [1.51, 1.23],
      [0.28, 0.21],
      [-2.96, 0.21],
    ],
    [
      [0, 0.21],
      [1.98, -0.71],
      [1.98, -3.13],
      [0.87, -4],
      [-3, -4],
    ],
    [
      [5.26, 4],
      [5.26, -4],
      [9.06, -4],
      [9.06, -2.54],
    ],
    [
      [-10.3, 3.99],
      [-10.3, 0.46],
    ],
  ];
  for (const path of lines)
    g.line(
      k,
      path.map((v) => p(...v)),
      0.903 * scale,
      { m: 8 }
    );
  g.disk(k, p(-10.31, -1.29), 0.83 * scale, 0.83 * scale, 0.36, 0.19, undefined, tiny);
}
export function tune(s, v) {
  const c = paints(s),
    small = v === 520;
  const w = small ? 34.61 : 36.12,
    h = small ? 34.89 : 42.34;
  const b = curvedBand(s, c, { w: 71, h: 62.7, end: 1.195, y: 17, depth: small ? 10.09 : 12.37, r: 4.58 });
  const logo = s.mat('metal', 0, 1.24, 4);
  for (let q of both) {
    const { g } = placeCup(s, q, small ? 51.57 : 49, small ? -43 : -37, small ? 0.215 : 0.346, 0.09);
    cup(g, s, c, w, h, 13.94);
    g.disk(c.edge, [0, 0, 13.74], w - 6, h - 8.73, 1.91, 1.59, undefined, { m: 48, ao: false });
    g.disk(c.body, [0, 0, 16.46], w - 7.31, h - 9.78, 3.51, 3.12, undefined, { m: 48, ao: false });
    const r = small ? 20.16 : 22.32;
    g.disk(c.piping, [0, 0, 19.31], r + 1, r + 1, 1.03, 0.77, undefined, { m: 48, ao: false });
    g.disk(c.shell, [0, 0, 20.06], r, r, 1.14, 1.08, undefined, { m: 48, ao: false });
    jblWord(g, logo, 21.39, small ? 1.11 : 1.21);
    const t = g.place(O, [0.97, -0.243 * q, 0], [0.243 * q, 0.97, 0]);
    shoulder(t, c, w - 5.41, h - 7.44, 14.11, small ? 0.997 : 0.853, c.body);
    const bridge = slope(s, c, g, q, b(q), [8 * q, h - 7.89, 12.52], {
      w: small ? 9.89 : 11.47,
      d: 4.53,
      p: 16.48,
    });
    const socket = s.at(bridge[13], mul(X, q), mul(Z, -q));
    socket.disk(c.arm, O, 9.55, 1.58, 4.77, 0.82, 1.02, sm);
    if (q > 0) {
      keys(g, c, w, h, 6, 1);
      jack(g, c, w, h, 5.88, 0);
      if (v === 770) {
        g.disk(c.piping, [-11.8, 8.2, 21.29], 0.82, 0.82, 0.34, 0.21, undefined, tiny);
        g.disk(c.piping, [11.8, 8.2, 21.29], 0.82, 0.82, 0.34, 0.21, undefined, tiny);
      }
    } else if (!small) jack(g, c, w, h, 6.02, 1);
  }
}

function soundcoreLogo(g, k, z) {
  g.torus(k, [-1.24, -1.13, z], Z, 3.99, 3.73, 1.13, { steps: 32, m: 8, ao: false });
  g.line(
    k,
    [
      [2.73, -1.19, z],
      [2.73, 5.54, z],
      [5.41, 6.87, z],
    ],
    1.13
  );
  g.line(
    k,
    [
      [-2.18, 6.41, z],
      [0.97, 7.21, z],
    ],
    0.92
  );
}
export function soundcore(s, gen) {
  let c = paints(s),
    space = gen === 1;
  const top = curvedBand(s, c, { w: 72, h: 63, y: 17.4, r: 5.03, depth: gen === 30 ? 11.56 : 13.14, end: 1.293 });
  const k = s.mat('bright', 1, 0.89),
    emblem = s.mat('bright', 3, 1.038);
  for (let q of both) {
    const { g } = placeCup(s, q, 48.39, -36.09, 0.258, 0.063);
    const w = space ? 36.77 : 35,
      h = 43;
    cup(g, s, c, w, h, 14.11);
    slope(s, c, g, q, top(q), [0, 38.43, 12.22], { k: space ? k : c.body, w: space ? 5.68 : 10.65, d: 4.01 });
    if (space) {
      g.disk(c.body, [0, 0, 15.57], w - 1.67, h - 2.36, 2.11, 1.66, undefined, { m: 56 });
      g.disk(c.piping, [0, 0, 17.39], w - 3.22, h - 3.48, 0.71, 0.58, undefined, { m: 52, ao: false });
      g.disk(c.arm, [0, 0, 19.26], w - 2.26, h - 2.61, 1.37, 0.86, undefined, { m: 56 });
      g.disk(c.body, [0, 0, 21.77], w - 3.49, h - 3.74, 1.23, 1.11, undefined, { m: 56, ao: false });
      soundcoreLogo(g, emblem, 23.37);
      const arm = range(36, (t) => {
        let a = pi * t;
        return [36.61 * cos(a), 42.16 * sin(a), 13.39];
      });
      g.sweep(k, arm, [2.73, 1.97, 1.36], { ref: Z, m: 12, cap: true });
      port(g, c, [0, 31.38, 23.04], 1.21);
    } else {
      const p = gen === 30;
      shoulder(g, c, w - 2.61, h - 3, 13.75, p ? 0.828 : 0.66, c.shell);
      g.lathe(
        c.edge,
        [
          [11, 0.2],
          [11, 30.71],
          [14, 30.86],
          [17.63, 29.13],
          [19.2, 26.83],
          [19.44, 26.18],
          [19.45, 0.1],
        ],
        { m: 48, solid: true }
      );
      g.disk(c.piping, [0, 0, 19.17], 26.22, 26.22, 0.91, 0.56, undefined, { m: 48, ao: false });
      g.disk(p ? c.shell : c.body, [0, 0, 21.92], 25.61, 25.61, p ? 5.73 : 3.81, 4.91, undefined, { m: 52 });
      soundcoreLogo(g, p ? c.label : emblem, p ? 27.96 : 26.03);
      const rail = s.at([q * 71.61, 31.86, 0], mul(X, q), mul(Z, -q));
      legend(rail.place([0, 0, 4.77], mul(Y, -1), X, Z), c.label, 'SOUNDCORE', O, 18.39, 2.42, 0.24);
    }
    keys(g, c, w, h, 5.34, q);
    jack(g, c, w, h, 6.3, q > 0 ? 0 : 1);
  }
}
export function baseus(s, eh) {
  const c = paints(s);
  const top = curvedBand(s, c, { w: 70, h: 62.6, y: 18, end: eh ? 1.483 : 1.21, r: 5.62, depth: 11.12 });
  const w = eh ? 36.31 : 35.56,
    h = eh ? 40.4 : 42.19;
  for (let q of both) {
    const { g } = placeCup(s, q, 49.49, -38.69, 0.252, 0.049);
    cup(g, s, c, w, h, 14.71);
    slope(s, c, g, q, top(q), [0, h - 3.41, 11.1], { k: eh ? c.arm : c.shell, w: 9.32, d: 4.86 });
    if (eh) {
      g.disk(c.body, [0, 0, 14.89], 31.32, 31.32, 5.16, 4.42, undefined, { m: 48 });
      g.disk(c.edge, [0, 0, 21.99], 26.94, 26.94, 4.22, 3.86, undefined, { m: 44 });
      g.disk(c.body, [0, 0, 25.99], 19.11, 19.11, 1.27, 1.21, undefined, { m: 44 });
      legend(g, c.label, 'BASEUS', [0, 0, 27.41], 14.34, 3.01, 0.459);
      shoulder(g, c, w - 4.01, h - 3.14, 15.18, 0.841);
      keys(g, c, w, h, 6.71, q);
    } else {
      g.disk(c.piping, [0, 0, 15.29], 29.11, 32.62, 1.67, 1.38, 23.19, { m: 56 });
      g.disk(c.edge, [0, 0, 17.89], 28.56, 32.04, 2.37, 1.61, 22.71, { m: 52 });
      g.disk(c.body, [0, 0, 20.46], 27.42, 30.67, 1.11, 0.84, 22.11, { m: 52, ao: false });
      g.disk(c.arm, [0, 17.64, 21.58], 0.789, 3.44, 0.24, 0.19, 0.74, sm);
      g.disk(c.edge, [0, -30.31, 20.47], 9.12, 6.09, 1.48, 1.39, 3.42, sm);
      legend(g, c.label, 'BASEUS', [0, -29.11, 22.14], 10.87, 2.27, 0.312);
      g.disk(c.shell, [0, 39.14, 11.4], 9.67, 5.11, 4.75, 2.11, 4.71, sm);
    }
    jack(g, c, w, h, 5.42, q > 0 ? 0 : 1);
  }
}
export function hitune(s, pro) {
  const c = paints(s),
    w = 35.27,
    h = 43.82;
  const top = curvedBand(s, c, { w: 72.33, h: 56.71, y: 23, end: 1.43, r: pro ? 6.83 : 7.67, depth: 14.22 });
  const ring = s.mat(pro ? 'turned' : 'metal', (l) => (pro ? l[1] : l[3]));
  for (let q of both) {
    const { g } = placeCup(s, q, 45.97, -36.11, 0.234, 0.083);
    cup(g, s, c, w, h, 16.55);
    slope(s, c, g, q, top(q), [0, h - 2.4, 9.37], { w: 6.85, d: 3.39, r: 2.61, k: pro ? c.arm : ring });
    g.disk(c.black, [0, 0, 16.42], w - 1.78, h - 1.12, 2.13, 1.97, undefined, { m: 48 });
    g.disk(ring, [0, 0, 18.32], w - 1.7, h - 1.03, 1.51, 1.41, undefined, { m: 48, ao: false });
    g.disk(pro ? c.edge : c.body, [0, 0, 21.16], w - 2.44, h - 1.81, 3.99, 3.53, undefined, { m: 52 });
    if (pro) {
      g.disk(c.shell, [0, 0, 24.89], w - 6.42, h - 6.09, 1.01, 0.93, undefined, { m: 44, ao: false });
      legend(g.place([0, -6, 26.18], mul(Y, -1), X), c.label, 'UGREEN', O, 15.77, 2.77, 0.36);
    } else {
      g.disk(c.shell, [0, 0, 25.1], w - 5.1, h - 5.24, 0.893, 0.82, 21.88, { m: 40, ao: false });
      g.disk(c.arm, [0, 19.61, 25.92], 1.41, 6.23, 0.54, 0.4, 1.31, sm);
      g.disk(c.dark, [0, 19.61, 26.37], 0.61, 5.17, 0.28, 0.17, 0.54, tiny);
      port(g, c, [0, -25.3, 26.07], 0.71);
    }
    keys(g, c, w, h, 6.41, q);
    jack(g, c, w, h, 6.31, q > 0 ? 0 : 1);
  }
}
