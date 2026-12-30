import { X, Y, Z, O, pi, mul, norm, plus, curve, range, sin, cos, mix } from './loft.mjs';
import { placeCup, cushion, arch } from './headphones.mjs';
const sides = [-1, 1],
  sm = { m: 16, ao: false, low: true };
// One connected, raised script. The path lives on the grille itself.
function script(g, k, p, w) {
  const scale = w / 83;
  function draw(paths, r = 0.79) {
    const shape = [];
    for (const path of paths) {
      if (path.length === 2) shape.push([path[0], path[1], 0]);
      else
        shape.push(
          ...curve([shape.at(-1), [path[0], path[1], 0], [path[2], path[3], 0], [path[4], path[5], 0]], 7).slice(1)
        );
    }
    const q = shape.map(([x, y]) => plus(p, [(x - 41.5) * scale, (y - 8.9) * scale, 0]));
    g.sweep(k, q, (t) => Math.max(0.075, scale * r * (0.55 + 0.45 * Math.min(1, 10 * t, 10 - 10 * t))), {
      cap: true,
      m: 8,
      ao: false,
    });
  }
  draw(
    [
      [4, 6],
      [1, 7, -1, -1, 4, 0.3],
      [9, 0.4, 13, 12, 17.33, 19.5],
      [12.9, 0],
      [24.7, 19.45],
      [19.2, 7.35, 17.6, -6, 26, 3],
    ],
    0.94
  );
  function a(x) {
    draw(
      [
        [x + 7.21, 6.56],
        [x + 7, 12, x - 2, 6, x, 0.83],
        [x + 2, -1, x + 5, 2.2, x + 8.7, 8.27],
        [x + 6.35, 4.48, x + 4, -3.1, x + 10.62, 2],
      ],
      0.889
    );
  }
  a(24.1);
  draw([
    [34.72, 2],
    [39.11, 9.2],
    [37.1, 9.17, 35.7, 7.74, 41.85, 7.4],
    [38.26, 1.47, 38, -3, 43.57, 2],
    [49.48, 8.56],
    [49.33, 6.1, 52.6, -0.32, 46.4, 0.44],
    [44.1, 1, 45.3, 3.65, 47.47, 2.48],
  ]);
  draw(
    [
      [46.47, 0.32],
      [51.04, 0.11, 53.29, 5.05, 60.39, 17.68],
      [51.02, 0.26],
      [58.41, 9.96, 61.11, 10.92, 58.3, 5.53],
      [56.66, 0.77, 56.21, -2.38, 61.76, 2.47],
    ],
    0.835
  );
  a(61);
  for (const x of [70.7, 76]) {
    draw(
      [
        [x - 2.72, 1.11],
        [x + 7.68, 9.59, x + 9.34, 16.98, x + 6.54, 16.66],
        [x + 3.54, 16.12, x - 1.52, 1.58, x, 0.59],
        [x + 1.65, -1.12, x + 4.04, 1.22, x + 6.83, 4.96],
      ],
      0.79
    );
  }
}
function dial(g, c, x, y, r, depth = 3.64) {
  const b = g.place([x, y, 0]);
  b.disk(c.vent, O, r + 0.92, r + 0.92, 0.71, 0.42, undefined, { m: 24 });
  b.disk(c.black, [0, 0, depth * 0.46], r, r, depth * 0.52, 0.39, undefined, { m: 24 });
  b.disk(c.gold, [0, 0, depth], r * 0.93, r * 0.93, 0.67, 0.43, undefined, { m: 28 });
  b.disk(c.brushed, [0, 0, depth + 0.62], r * 0.84, r * 0.84, 0.2, 0.13, undefined, { m: 36, ao: false });
}
function paints(s) {
  return {
    body: s.mat('tolex', 0, 0.9),
    rubber: s.mat('rubber', 0, 0.96),
    lip: s.mat('metal', 0, 0.91),
    leather: s.mat('leather', 0, 0.934),
    lining: s.mat('cane', '957A55'),
    gold: s.mat('bright', 'CEA96C'),
    brushed: s.mat('turned', 'D2BC88'),
    seam: s.mat('rubber', 0, 0.69),
    black: s.mat('matte', '1D1D20'),
    vent: s.mat('velvet', '111116'),
    indicator: s.mat('print', 'F62F20'),
    light: s.mat('print', 'F8F4DD'),
    wire: s.mat('metal', '222223'),
    toggle: s.mat('bright', 'B4B3AF'),
  };
}
function handle(s, c, w, h, z) {
  const inner = c.lining;
  const pts = range(58, (q) => {
    let a = (q - 0.5) * pi;
    return [(w + 3) * sin(a), h * 0.29 + 65 * cos(a), z - 4 * cos(a)];
  });
  const pad = pts.map(([x, y, z], i) => [x - Math.sign(x) * 0.89, y - 1.33, z]);
  s.sweep(inner, pad, [10.64, 1.36, 1.04], { m: 12, ref: Z, tiles: 20, v: 104, cap: true });
  s.sweep(c.leather, pts, [11.11, 1.28, 0.97], { m: 12, ref: Z, tiles: 18, v: 101, cap: true });
  for (const sign of sides) {
    const ax = s.at([sign * (w + 2.1), h * 0.29, z], mul(X, sign), mul(Z, -sign));
    ax.disk(c.leather, O, 11.23, 10.34, 1.55, 0.94, 8.51, { m: 24 });
    ax.disk(c.gold, [0, 0, 1.51], 4.36, 4.36, 1.24, 0.64, undefined, { m: 24 });
    ax.disk(c.brushed, [0, 0, 2.72], 3.21, 3.21, 0.39, 0.26, undefined, { m: 24 });
  }
}
function battery(q, c, x, y, vertical = false) {
  for (let j = 0; j < 10; j++) {
    const t = (j - 4.5) * 1.66;
    q.disk(
      j === 9 ? c.seam : c.indicator,
      [x + (vertical ? 0 : t), y + (vertical ? t : 0), 0.54],
      vertical ? 2.35 : 0.57,
      vertical ? 0.57 : 2.35,
      0.27,
      0.19,
      0.28,
      { m: 8, low: true, ao: false }
    );
  }
}
export function portable(s, isHandle) {
  const c = paints(s);
  const w = isHandle ? 76 : 87,
    h = isHandle ? 50.55 : 34.7,
    d = isHandle ? 43.8 : 35.71;
  const g = s.place([0, isHandle ? -27 : 0, 0]);
  const mesh = s.mat(isHandle ? 'perf' : 'lattice', (_, i) =>
    isHandle ? (i ? '525354' : '242329') : ['3D3833', '6C5D45', '35363C'][i]
  );
  const face = s.mat('metal', (_, i) =>
    isHandle ? (i ? 'E2DDCC' : 'DDB979') : i === 1 ? 'C6A670' : i === 2 ? 'E0DDD9' : 'E6BE77'
  );
  g.disk(c.body, O, w, h, d, 5.03, 6.1, { m: 36, ao: false, tiles: 12 });
  for (let dir of sides) {
    const blade = g.at([0, 0, d * dir], mul(Z, dir));
    const a = isHandle ? 3.44 : 1.74;
    blade.disk(c.seam, O, w - a, h - a, 1.44, 1.21, 4.9, { m: 36, ao: false });
    blade.disk(c.rubber, [0, 0, 1.09], w - a - 1, h - a - 1, 1.49, 0.94, 4.36, { m: 36, ao: false });
    blade.disk(mesh, [0, 0, 2.06], w - a - 2.19, h - a - 2.19, 0.94, 0.83, 3.48, {
      m: 40,
      tiles: isHandle ? 11 : 9.4,
      ao: false,
    });
    if (dir === 1) script(blade, face, [0, -0.44, 4.06], isHandle ? 65 : 71.4);
  }
  if (isHandle) {
    handle(g, c, w, h, 0);
    for (let sign of sides)
      for (let k of sides) {
        g.disk(c.rubber, [sign * (w - 8.02), k * (h - 8.02), d - 7.14], 8.29, 8.29, 8.06, 2.6, 3.61, { m: 20 });
        g.disk(c.lip, [sign * (w - 8.21), k * (h - 8.21), d - 0.11], 8.46, 8.46, 0.73, 0.58, 4.89, { m: 20 });
        g.puck(c.black, [sign * (w - 14), -h - 1.39, k * (d - 12)], Y, 7.37, 7.37, 2.14, 0.69, { m: 20 });
      }
    const panel = g.at([0, h, 11.1], Y);
    panel.disk(c.black, O, 50.62, 12, 0.56, 0.47, 11.56, { m: 36 });
    for (let x of [-22.23, -2.23, 17.77]) dial(panel, c, x, 0, 6.6, 4.2);
    panel.disk(c.wire, [-40, 0, 0.64], 3.44, 3.44, 0.83, 0.47, undefined, { m: 20 });
    battery(panel, c, 36.4, 0);
    const back = g.at([0, 0, -d - 3.04], mul(Z, -1));
    back.disk(c.black, [51, 24, 0], 12.1, 12.1, 1.3, 0.91, undefined, { m: 28 });
    back.disk(c.vent, [51, 24, 1.37], 9.14, 9.14, 0.43, 0.24, undefined, { m: 28 });
    back.disk(c.rubber, [-48, -26, 0.61], 12, 7.31, 1.05, 0.72, 4, sm);
  } else {
    const panel = g.at([0, h, 0.21], Y);
    dial(panel, c, 0, 0, 10.55, 1.48);
    battery(panel, c, 51.24, 0, true);
    panel.disk(c.lip, [-50, 0, 0.26], 5.68, 5.68, 0.62, 0.51, undefined, { m: 24 });
    panel.disk(c.indicator, [-50, 10, 0.09], 1.04, 1.04, 0.63, 0.37, undefined, sm);
    for (let d of sides) panel.bar(c.seam, [d * 21 - 1.98, 0, 0.31], [d * 21 + 1.98, 0, 0.31], 0.4);
    panel.bar(c.seam, [0, 18.14, 0.31], [0, 22.12, 0.31], 0.4);
    for (let y of [20, -20]) panel.bar(c.seam, [-2, y, 0.31], [2, y, 0.31], 0.4);
    g.at([w, -7, 13], X, Y).disk(c.vent, O, 5.18, 1.73, 0.58, 0.39, 1.66, sm);
  }
}

export function major(s, v) {
  const c = paints(s);
  const logo = s.mat('bright', (l) => (l[0][0] > 199 ? '9D7247' : 'EBE6DA')),
    dull = s.mat('rubber', 0, 0.72);
  const straps = s.mat('leather', 0, 0.84);
  const mould = s.mat(v ? 'tolex' : 'matte', 0, 0.86);
  const shine = s.mat('bright', 0, 0.58);
  const steel = s.mat('metal', (l) => mix(l[0], [20, 20, 24], 0.62));
  const cushionMat = s.mat('leather', 0, 0.894);
  arch(s, dull, { w: 71, h: 70, y: 10, start: -1.586, end: 1.586, r: 6.77, d: 14.41, c: 0.963, m: 24, n: 48 });
  arch(s, straps, {
    w: 71,
    h: 70,
    y: 10,
    start: -1.544,
    end: 1.544,
    r: 6.45,
    d: 14.04,
    offset: -1.01,
    c: 0.963,
    m: 24,
    n: 48,
    tiles: 22,
  });
  arch(s, c.leather, {
    w: 71,
    h: 70,
    y: 10,
    start: -1.518,
    end: 1.518,
    r: 3.55,
    d: 14.52,
    offset: 3.92,
    c: 0.734,
    m: 24,
    n: 48,
    tiles: 28,
  });
  for (const sign of sides) {
    let embro = range(58, (t) => [76.77 * sin((t - 0.5) * 2.96), 10 + 75.78 * cos((t - 0.5) * 2.96), 12.98 * sign]);
    s.line(c.seam, embro, 0.416, { ref: Z });
    const { g } = placeCup(s, sign, 48.91, -48.31, 0.348, 0.083);
    const w = v ? 34.74 : 33.54,
      h = v ? 35 : 33.69;
    cushion(g, s, w, h, -1.51, 20.28, { rect: 17.64, well: 0.49, foam: { id: cushionMat }, piping: c.seam });
    g.disk(c.seam, [0, 0, -0.89], w - 0.17, h - 0.17, 1.4, 0.61, 17.78, { m: 40, ao: false });
    g.lathe(
      c.rubber,
      [
        [-0.67, 0.1, 0.1, 0.03, 0.33],
        [-0.67, w - 0.62, h - 0.62, 16.26, 0.77],
        [0, w, h, 17],
        [4, w - 0.15, h - 0.15, 17.26],
        [7.78, w - 1, h - 1, 17.44],
        [10.63, w - 2.15, h - 2.15, 17.39],
        [12.64, w - 4.15, h - 4.15, 16.49],
        [14.08, w - 6, h - 6, 15.31],
        [14.44, 0.04, 0.04, 0.02],
      ],
      { m: 44, solid: true }
    );
    g.disk(steel, [0, 0, 14.37], w - 5.64, h - 5.64, 1.05, 0.69, 15.7, { m: 40, ao: false });
    g.disk(mould, [0, 0, 15.93], w - 6.14, h - 6.14, 1.49, 0.98, 15.32, { m: 44, tiles: 28, ao: false });
    script(g, logo, [0, -0.27, 17.98], 40.17);
    const slider = s.at([sign * 72, 8.56, 0], mul(X, sign), mul(Z, -sign));
    slider.disk(c.rubber, O, 15.28, 7.02, 8.75, 0.69, 2.04, { m: 24 });
    slider.disk(dull, [0, 0, 8.12], 14.23, 6.15, 1, 0.43, 1.77, smallCap);
    slider.bar(c.seam, [-3.12, -2.84, 9.19], [3.12, -2.84, 9.19], 0.47);
    for (let a of sides) {
      slider.puck(shine, [15.26 * a, 0, -0.11], mul(X, a), 3.48, 3.48, 0.67, 0.51, { m: 16 });
      slider.puck(c.seam, [15.91 * a, 0, -0.11], mul(X, a), 2.24, 2.24, 0.34, 0.29, sm);
      slider.bar(steel, [a * 9.44, -3.1, 10.95], [a * 9.44, -6.96, 9.06], 1.27);
      const pts = [
        [a * 9.44, -3.1, 10.95],
        [a * 9.44, 16.9, 10.64],
        [a * 9.24, 21, 10.24],
        [a * 8.25, 22.15, 9.85],
        [a * 5.01, 22.76, 9.74],
        [0, 22.76, 9.74],
      ];
      slider.line(steel, pts, 1.3, { m: 12 });
      const start = g.pv([a * (w + 1.09), 0.32, 5.72]),
        end = slider.pv([a * 9.44, -6.67, 9.29]);
      const path = curve(
        [start, g.pv([a * (w + 1.21), h + 11.5, 7.39]), g.pv([a * 11.99, h + 3.46, 32.71]), end],
        18
      );
      s.line(steel, path, 1.43, { m: 12 });
      g.puck(c.rubber, [a * w, 0, 5.61], mul(X, a), 4.18, 4.18, 2.68, 1.06, { m: 20 });
      g.puck(shine, [a * (w + 2.51), 0, 5.61], mul(X, a), 2.91, 2.91, 0.64, 0.48, sm);
    }
    s.line(
      c.seam,
      curve([g.pv([0, h - 1.22, 5.83]), g.pv([0, h + 14.41, 14.61]), [sign * 48, 1, -6], [sign * 65, 4.73, -5]]),
      1.35
    );
    let p = g.at([sign * 13, -h + 0.83, 6.08], [0, -1, 0]);
    p.disk(c.seam, O, 5.14, 5.14, 1.27, 0.57, undefined, smallCap);
    if (sign > 0 || v) {
      p.disk(sign > 0 ? c.gold : steel, [0, 0, 1.34], 4.43, 4.43, 1.35, 0.88, undefined, smallCap);
      p.disk(sign > 0 ? c.brushed : c.seam, [0, 0, 2.65], 3.89, 3.89, 0.24, 0.16, undefined, smallCap);
    } else p.disk(c.vent, [0, 0, 1.38], 3.48, 3.48, 0.21, 0.09, undefined, smallCap);
    if (sign < 0) {
      g.at([1, -h + 0.79, 6.72], [0, -1, 0]).disk(c.vent, O, 4.21, 1.43, 0.53, 0.22, 1.22, sm);
      g.puck(c.vent, [12.31, -h + 0.69, 6.96], [0, -1, 0], 2.84, 2.84, 1.41, 0.59, smallCap);
    }
  }
}
const smallCap = { m: 24, ao: false };

export function home(s, large) {
  const c = paints(s),
    w = 84.58,
    h = large ? 48.11 : 51.04,
    d = large ? 42.71 : 48.04;
  const cream = (l) => l[0][0] > 202;
  const grille = s.mat('tweed', (l) => (cream(l) ? 'BBA47E' : l[0][0] > 87 ? '6F5942' : '40403E'));
  const emboss = s.mat('bright', (l) => (cream(l) ? '8C5931' : 'EBC17F'));
  s.disk(c.body, O, w, h, d, 3.44, 4.71, { m: 40, tiles: 22, ao: false });
  s.disk(c.seam, [0, 0, d - 0.14], w - 3.91, h - 3.91, 0.73, 0.68, 2.28, { m: 24, ao: false });
  s.disk(grille, [0, 0.11, d + 0.52], w - 4.42, h - 4.52, 0.43, 0.38, 1.71, {
    m: 24,
    tiles: large ? 13.74 : 12.88,
    ao: false,
  });
  script(s, emboss, [0, 0.27, d + 1.61], large ? 58.4 : 64.78);
  s.disk(emboss, [0, -h + 5.27, d + 1.14], w - 4.61, 0.72, 0.37, 0.24, 0.54, sm);
  for (let sign of sides)
    for (let k of sides) {
      s.puck(c.black, [sign * (w - 10), -h - 1.82, k * (d - 9)], Y, 5.4, 5.4, 2.54, 0.89, smallCap);
    }
  const panel = s.at([0, h, 0], Y);
  const l = large ? 55.7 : 62.22;
  const factor = large ? 0.882 : 1;
  panel.disk(c.vent, O, l + 2.28, 13.64, 0.51, 0.37, 13.12, { m: 32, ao: false });
  panel.disk(c.seam, [0, 0, 0.32], l + 1.5, 12.96, 0.42, 0.22, 12.41, { m: 32, ao: false });
  panel.disk(c.gold, [0, 0, 0.69], l, 11.87, 0.47, 0.19, 11.69, { m: 36, ao: false });
  let t = panel.place([0, 0, 1.09]);
  for (let x of [-22.6, -2.7, 17.22]) {
    let x0 = x * factor;
    dial(t, c, x0, 0, 5.21 * factor, 3.99);
    for (let i = 0; i < 9; i++) {
      const a = pi * ((i * 1.54) / 8 - 0.262);
      t.disk(
        i > 4 ? c.indicator : c.black,
        [x0 + 7.46 * cos(a) * factor, 7.46 * sin(a) * factor, 0.07],
        0.465,
        0.465,
        0.181,
        0.12,
        undefined,
        { m: 8, low: true, ao: false }
      );
    }
  }
  t.disk(c.vent, [-49.41 * factor, 0, 0.04], 2.52, 2.52, 0.47, 0.24, undefined, sm);
  t.disk(c.indicator, [-41.11 * factor, 1.21, 0.09], 0.69, 0.69, 0.29, 0.19, undefined, sm);
  t.disk(c.vent, [-36.77 * factor, 0, 0.31], 2.31, 2.31, 0.59, 0.37, undefined, sm);
  t.disk(c.gold, [-36.77 * factor, 0, 0.73], 1.94, 1.94, 0.52, 0.34, undefined, sm);
  dial(t, c, 33.43 * factor, 0, 3.34, 1.22);
  dial(t, c, 47.41 * factor, 0, 4.03, 1.29);
  t.bar(c.gold, [47.41 * factor, 0, 2], [47.41 * factor, -1.41, 7.56], 1.41, { m: 16 });
  t.ball(c.brushed, [47.41 * factor, -1.41, 7.58], 1.39, 1.39, 1.27, { m: 12, ao: false, steps: 6 });
  const b = s.at([0, 0, -d], mul(Z, -1), mul(X, -1));
  b.disk(c.black, O, w - 5.1, h - 4.81, 0.71, 0.51, 2.26, smallCap);
  b.disk(c.wire, [48, 17, 0.76], 13.1, 13.1, 1.51, 1.33, undefined, { m: 28 });
  b.disk(c.vent, [48, 17, 2.17], 10.51, 10.51, 0.63, 0.46, undefined, smallCap);
  b.disk(c.vent, [-21, -29, 1.37], 10.77, 5.04, 0.64, 0.32, 1.44, sm);
  b.disk(c.wire, [-45, -12, 0.79], 14.28, 19.66, 0.18, 0.14, 1.29, sm);
  if (large) {
    for (let d of sides)
      b.puck(d > 0 ? c.indicator : c.light, [-46 + d * 4, -5, 1.51], Z, 2.66, 2.66, 1.51, 0.53, sm);
  }
  for (let j = 0; j < 5; j++)
    b.bar(c.seam, [-55.65, -15 - j * 2.12, 0.97], [-36.64, -15 - j * 2.12, 0.97], 0.34, noAO);
}
const noAO = { ao: false };
export function willen(s) {
  const c = paints(s),
    w = 69.1,
    h = 70.38,
    d = 27.33;
  s.disk(c.body, O, w, h, d, 6.94, 18.42, { m: 48, tiles: 20, ao: false });
  s.disk(c.seam, [0, 0, d - 0.66], w - 3.18, h - 3.11, 1.54, 0.94, 16.74, { m: 40, ao: false });
  const g = s.place([0, 0, d + 1.19]);
  g.disk(
    s.mat('lattice', (l) => (l[0][0] > 99 ? '44413C' : '252528')),
    O,
    w - 4.17,
    h - 4.17,
    1.43,
    1.33,
    15.51,
    { m: 40, tiles: 6.76, ao: false }
  );
  script(g, c.gold, [0, 1.07, 2.25], 79.43);
  g.disk(c.black, [47.82, 48.21, 0.78], 12.83, 12.83, 1.75, 0.97, undefined, { m: 36 });
  dial(g.place([0, 0, 2.47]), c, 47.82, 48.21, 7.48, 3.18);
  const p = s.at([0, h, 0.69], Y);
  battery(p, c, 28, 0, true);
  p.disk(c.rubber, [-27, 0, 0.19], 5.97, 5.97, 0.77, 0.51, undefined, smallCap);
  p.disk(c.indicator, [-27, 8.39, 0.39], 0.78, 0.78, 0.28, 0.13, undefined, sm);
  const back = s.at([0, 0, -d], mul(Z, -1), mul(X, -1));
  back.disk(c.black, O, w - 7, h - 7, 0.61, 0.52, 18, smallCap);
  back.disk(s.mat('perf', '1C1A1C'), [-27.38, -26.4, 0.67], 25, 25, 0.31, 0.29, 12.1, { ...smallCap, tiles: 15 });
  const diagonal = norm([1, -1, 0]);
  const strap = back.place(O, diagonal, norm([1, 1, 0]));
  strap.disk(c.wire, [0, 0, 2.89], 85.41, 14.51, 2.27, 0.82, 13.98, { m: 28 });
  for (let q of sides) {
    strap.disk(c.black, [q * 71, 0, 5.41], 11.67, 11.67, 2.4, 1.67, undefined, smallCap);
    strap.bar(c.seam, [-36, q * 5, 5.38], [36, q * 5, 5.38], 0.88, noAO);
  }
}
