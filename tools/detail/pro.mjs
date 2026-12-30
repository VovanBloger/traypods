import { X, Y, Z, O, pi, mul, plus, minus, curve, range, arc, sin, cos, sqrt, mix } from './loft.mjs';

import { arch, cushion, placeCup } from './headphones.mjs';
import { legend } from './lettering.mjs';
const both = [-1, 1],
  small = { m: 24, ao: false },
  micro = { m: 12, ao: false, low: true },
  thin = { m: 8, ao: false };
export function paints(s) {
  return {
    body: s.mat('matte', 0, 0.88),
    edge: s.mat('metal', 0, 0.81),
    dark: s.mat('velvet', '14151A'),
    shell: s.mat('rubber', 0, 0.874),
    housing: s.mat('matte', 1),
    piping: s.mat('rubber', 2, 0.65),
    cable: s.mat('rubber', '191A1F'),
    arm: s.mat('metal', 1),
    pad: s.mat('leather', 2),
    foam: s.mat('cloth', 2),
    hide: s.mat('leather', 0, 0.83),
    label: s.mat('matte', 3, 0.96),
    steel: s.mat('bright', '969898'),
    reflection: s.mat('metal', 'BDBCBC'),
    black: s.mat('matte', '1A1A1C'),
    chrome: s.mat('turned', 'BCBCBE'),
    paper: s.mat('matte', 'DCDFE1'),
    grille: s.mat('perf', '36363B'),
    gold: s.mat('bright', 'C59D60'),
  };
}
function cable(s, g, c, x, r, y, z) {
  const a = g.pv([x, y, z]);
  const next = plus(a, [1, -8, 0]);
  s.line(c.cable, [a, next], r * 1.75, { m: 12 });
  for (let i = 0; i < 3; i++)
    s.puck(c.cable, mix(a, next, 0.25 + i * 0.21), minus(next, a), 2 * r, 2 * r, 0.473, 0.25, micro);
  s.line(
    c.cable,
    curve([next, plus(next, [1, -8, 0]), plus(next, [13, -3, -5]), plus(next, [18, -3, -16])]),
    (t) => r * (1 - t * t * 0.9),
    { m: 12 }
  );
}
function proBand(s, c, top = {}) {
  let { w = 70, h = 64, start = 1.37, y = 17 } = top;
  arch(s, c.body, { w, h, y, start: -start, end: start, r: 4.55, d: 14.74, c: 0.69 });
  arch(s, c.hide, { w, h, y, start: -start + 0.055, end: start - 0.055, r: 4.49, d: 15.06, c: 0.61, offset: 1 });
  arch(s, c.pad, {
    w,
    h,
    y,
    start: -start + 0.194,
    end: start - 0.194,
    r: (f) => 3.76 + 0.4 * sin(f * 21 * pi),
    d: 15.23,
    c: 0.92,
    offset: -4.18,
  });
  for (let j of both) {
    s.line(
      c.piping,
      range(46, (t) => {
        const a = (t - 0.5) * (2 * start - 0.32);
        return [(w + 3.31) * sin(a), y + (h + 3.27) * cos(a), 15.12 * j];
      }),
      0.39
    );
  }
}
export function beyer(s, open) {
  const c = paints(s),
    steel = s.mat('metal', '24262A'),
    darkPad = s.mat('leather', '1F1E20');
  proBand(s, { ...c, pad: darkPad }, { h: 62, y: 18, start: 1.29 });
  const mesh = s.mat('perf', '4B4C50');
  for (let q of both) {
    const { g } = placeCup(s, q, 50, -34.61, 0.212, 0.017),
      w = 40.05;
    cushion(g, s, w, w, -0.911, 21.91, { velour: true, piping: s.mat('cloth', '82828A'), well: 0.597 });
    g.disk(c.black, [0, 0, 0.11], 40.74, 40.74, 1.51, 0.79, undefined, { m: 56, ao: false });
    g.lathe(
      c.body,
      [
        [1, 0.21],
        [1, 39.22],
        [2, 39.86],
        [9, 39.57],
        [13, 38.91],
        [15.8, 37.6],
        [17.62, 36.5],
        [18, 35.98],
        [18.47, 34.4],
        [18.47, 0.09],
      ],
      { m: 60, solid: true }
    );
    g.disk(c.cable, [0, 0, 18.59], 34.21, 34.21, 1.4, 0.84, undefined, { m: 56 });
    if (open) {
      g.disk(s.mat('perf', 'A8A9AB'), [0, 0, 20.06], 32.79, 32.79, 0.32, 0.24, undefined, {
        m: 56,
        tiles: 15,
        ao: false,
      });
      for (let i = -7; i <= 7; i++) {
        let y = 4.12 * i,
          x = sqrt(33.91 ** 2 - y * y);
        g.disk(steel, [0, y, 20.82], x, 0.87, 0.62, 0.43, 0.57, micro);
      }
      for (let sign of both) g.disk(steel, [sign * 6.99, 0, 21.16], 1.28, 32.77, 0.56, 0.423, 0.94, micro);
    } else {
      g.disk(mesh, [0, 0, 19.88], 33.47, 33.47, 0.94, 0.62, undefined, { m: 56, tiles: 27, ao: false });
    }
    const a = open ? 21.77 : 21.07;
    g.disk(steel, [0, 0, a], 37.48, 6.46, 1.54, 0.751, 1.77, small);
    g.disk(c.black, [0, 0, a + 1.49], 35.27, 4.66, 0.29, 0.22, 0.97, micro);
    legend(g, c.paper, open ? 'DT 990 PRO' : 'DT 770 PRO', [0, 0, a + 1.91], 45.17, 4.31, 0.419);
    let side = s.at([q * 68.15, 25.99, 0], mul(X, q), mul(Z, -q));
    side.disk(c.body, O, 15.52, 12.19, 5.71, 1.23, 3.42, small);
    side.bar(c.cable, [-12, 1.43, 5.6], [12, 1.43, 5.6], 0.691);
    for (let k of both) side.disk(steel, [k * 10.91, 6, 5.86], 1.71, 1.71, 0.346, 0.28, undefined, micro);
    const arm = range(34, (t) => {
      const a = pi * t;
      return [42.66 * cos(a), 51.16 * sin(a), 10.11 + 9.71 * sin(a)];
    });
    g.sweep(steel, arm, [2.03, 4.09, 1.01], { m: 12, ref: Z, cap: true });
    let u = g.pv([0, 51.16, 19.82]);
    s.line(steel, [u, side.pv([0, -6.26, 0.09])], [5.31, 1.59, 0.97], { ref: Z, m: 12 });
    for (let j of both) {
      g.puck(c.black, [j * 41.53, 0.4, 10.05], mul(X, j), 5.24, 5.24, 3.18, 0.74, small);
      g.puck(c.body, [j * 44.64, 0.4, 10.05], mul(X, j), 3.61, 3.61, 0.86, 0.53, small);
    }
    const back = side.pv([13.61 * q, 4.68, 0.37]);
    s.line(
      c.cable,
      curve([back, plus(back, [2 * q, -4, -27]), g.pv([23 * q, 43, 8.21]), g.pv([17 * q, 34, 9.9])]),
      0.924
    );
    if (q < 0) cable(s, g, c, -7.12, 1.119, -38, 8);
  }
}
function senLogo(g, c, z, a) {
  g.disk(c.body, [0, 0, z], a * 1.013, a * 0.681, 0.46, 0.28, 0.41, small);
  g.disk(c.label, [0, 0, z + 0.344], a * 0.881, a * 0.561, 0.28, 0.13, 0.31, small);
  const layer = g.place([0, 0, z + 0.72]);
  for (let q of both) {
    layer.line(
      c.black,
      curve(
        [
          [q * -0.74 * a, q * -0.46 * a, 0],
          [q * 0.02 * a, q * -0.51 * a, 0],
          [q * -0.27 * a, q * 0.42 * a, 0],
          [q * 0.791 * a, q * 0.44 * a, 0],
        ],
        12
      ),
      a * 0.084
    );
  }
}
export function sennheiser(s, classic) {
  const c = paints(s),
    mould = s.mat('rubber', 0, 0.764);
  arch(s, c.shell, { w: 73, h: 66, y: 12, start: -1.566, end: 1.566, r: 3.61, d: 12.15, c: 0.691 });
  arch(s, c.body, { w: 73, h: 66, y: 12, start: -1.491, end: 1.491, r: 3.43, d: 11.97, c: 0.48, offset: 0.71 });
  arch(s, c.foam, {
    w: 73,
    h: 66,
    y: 12,
    start: -0.816,
    end: 0.816,
    r: (t) => 2.61 + 4.61 * (1 - cos(t * pi * (classic ? 8 : 4))) * 0.5,
    d: 12.81,
    c: 0.971,
    offset: -5.71,
    tiles: 36,
  });
  const ink = s.mat('print', '3685D0'),
    net = s.mat('perf', classic ? '54545A' : '38373B');
  for (let q of both) {
    const { g } = placeCup(s, q, 47.36, -35.12, 0.278, 0.133),
      w = 30.67,
      h = 45;
    cushion(g, s, w, h, 0, 19.61, { velour: true, well: 0.56 });
    g.disk(c.cable, [0, 0, 0.81], w + 0.371, h + 0.23, 2.01, 1.14, undefined, { m: 56, ao: false });
    g.lathe(
      c.body,
      [
        [2, 0.1, 0.1],
        [2, w, h],
        [4, w + 0.49, h + 0.32],
        [9.71, w - 0.3, h - 0.52],
        [13.62, w - 1.04, h - 1.42],
        [17.69, w - 2.92, h - 4],
        [19.3, w - 4.42, h - 5.62],
        [19.74, 0.07, 0.09],
      ],
      { m: 52, solid: true }
    );
    g.torus(c.black, [0, 0, 19.09], Z, 26.32, 40, 1.51, { steps: 54, m: 8, ao: false });
    g.disk(net, [0, 0, 19.73], 25.52, 39.4, 0.86, 0.77, undefined, { m: 48, tiles: 27, ao: false });
    if (classic) {
      for (let i = 0; i < 3; i++)
        g.torus(c.cable, [-2.74, 0, 20.97], Z, 9.47 + i * 6.08, 10.43 + i * 6.84, 0.79, {
          steps: 44,
          m: 8,
          ao: false,
        });
      g.torus(c.black, O, Z, 30, 44, 1.87, { steps: 56, m: 8, ao: false });
      const a = s.at([69.62 * q, 19, 0], mul(X, q), mul(Z, -q));
      a.disk(c.shell, O, 12.92, 10.93, 6.31, 1.4, 1.58, small);
      a.disk(ink, [0, 0, 6.37], 8.73, 3.97, 0.39, 0.22, 0.51, micro);
      legend(a, c.paper, 'HD 600', [0, 0, 6.87], 13.98, 2.14, 0.23);
      const pts = arc([0, -2, 14.91], mul(X, 32.4), mul(Y, 47.12), -0.14, pi + 0.14, 38);
      g.sweep(c.shell, pts, [4.25, 2.36, 1.78], { m: 16, cap: true });
      s.line(c.shell, [g.pv([0, 45.08, 14.76]), a.pv([0, -5, -0.2])], [7.34, 2.19, 1.22], { m: 12 });
    } else {
      senLogo(g, c, 20.81, 5.44);
      const side = s.at([q * 71.04, 17.94, 0], mul(X, q), mul(Z, -q));
      const guide = curve(
        [
          side.pv([q * 1.99, 4.57, -0.18]),
          side.pv([q * 3, -14, -2]),
          g.pv([q * 39, 35, 13]),
          g.pv([q * 30, -5, 11]),
        ],
        26
      );
      s.sweep(c.shell, guide, (t) => [11.18 - 3.72 * t, 3.62, 1.84], { m: 16, ref: Z, cap: true });
      side.disk(mould, O, 10.83, 7.41, 4.61, 1.77, 2.63, small);
      legend(side, c.label, 'HD 560S', [0, 0, 4.81], 16.36, 2.41, 0.27);
    }
    if (classic || q < 0) {
      const plug = classic && q > 0 ? s.mat('matte', 'A6202A') : c.black;
      g.bar(plug, [0, -43.25, 7], [0, -49.2, 7], 2.76);
      cable(s, g, c, 0, 0.96, -47.13, 7);
    }
  }
}

export function fiio(s) {
  const c = paints(s),
    skin = s.mat('glass', (l) => (l[2][0] > 106 ? 'D3CCC6' : '51515B'));
  const timber = s.mat('timber', (l) => (l[2][0] > 106 ? 'DEAE70' : l[0]));
  arch(s, c.steel, { w: 64, h: 75, y: 10, r: 0.714, d: 3.93, c: 0.62, m: 12, n: 44, start: -1.733, end: 1.733 });
  arch(s, skin, { w: 64, h: 75, y: 10, r: 1.47, d: 5.28, c: 0.68, m: 16, n: 44, start: -1.746, end: 1.746 });
  for (let q of both) {
    let { g } = placeCup(s, q, 52, -42.17, 0.146, 0.019);
    const orange = s.mat('sponge', 2, 1.118);
    g.lathe(
      orange,
      [
        [-26, 0.21],
        [-25.71, 23.12],
        [-24.46, 29.09],
        [-21.19, 33.21],
        [-17.65, 34.68],
        [-8.29, 34.81],
        [-4, 34.27],
        [-1.28, 32.6],
        [1.79, 28.28],
        [2.47, 24.71],
        [2.54, 0.07],
      ],
      { m: 60, solid: true }
    );
    const plate = s.at([q * 65.21, -2.74, 0], mul(X, q), mul(Z, -q));
    plate.disk(c.steel, O, 4.36, 23, 0.83, 0.51, 2.7, small);
    plate.disk(skin, O, 6.17, 25, 2.14, 0.94, 3.41, small);
    legend(plate.place([0, 1.84, 1.16], mul(Y, -1), X), c.paper, 'FIIO', O, 13.65, 3.44, 0.356);
    plate.disk(c.reflection, [0, 18, 2.51], 2.14, 2.14, 0.72, 0.47, undefined, small);
    plate.disk(c.steel, [0, 13.91, 1.36], 0.85, 0.85, 0.45, 0.27, undefined, micro);
    const a = plate.pv([0, -21, 0]);
    s.line(skin, [a, g.pv([0, 17.01, 9.19]), g.pv([0, 8, 9.13])], [5.29, 2.96, 0.91], { ref: Z, m: 12 });
    g.disk(c.steel, [0, 0, 4.74], 21.06, 21.06, 4.51, 0.71, undefined, { m: 52 });
    g.disk(c.dark, [0, 0, 8.57], 17.77, 17.77, 1.23, 0.64, undefined, { m: 44, ao: false });
    for (let j = 0; j < 12; j++) {
      let a = (j * pi) / 6;
      g.disk(
        j % 3 === 0 ? c.chrome : c.housing,
        [13.17 * cos(a), 13.17 * sin(a), 9.77],
        1.54,
        1.54,
        0.72,
        0.16,
        undefined,
        micro
      );
    }
    g.disk(skin, [0, 0, 7.21], 22.62, 22.62, 6.05, 2.24, undefined, { m: 56, ao: false });
    g.disk(timber, [0, 0, 14.68], 20.22, 20.22, 3.41, 1.25, undefined, { m: 60, ao: false });
    g.torus(c.label, [0, 0, 16.79], Z, 20, 20, 0.46, { steps: 48, m: 8, ao: false });
  }
}
export function k92(s) {
  const c = paints(s),
    wire = s.mat('bright', 'CEAE76'),
    stitch = s.mat('metal', '956A38');
  for (let q of both) {
    let pts = range(48, (t) => {
      let a = (t - 0.5) * 3.1;
      return [73.73 * sin(a), 13.5 + 72 * cos(a), q * (11 + 4.81 * cos(a))];
    });
    s.line(wire, pts, 1.48, { m: 12 });
    s.line(
      stitch,
      pts.map(([x, y, z]) => [x * 0.984, y * 0.984, z * 0.966]),
      0.66
    );
    for (let sign of both) s.bar(c.body, [72.17 * q, 32.67, 12 * sign], [72.94 * q, 12, 11.1 * sign], 1.8);
  }
  arch(s, c.hide, {
    w: 70,
    h: 52,
    y: 17.23,
    r: 2.36,
    d: (f) => 14.56 + 3.59 * sin(pi * f) ** 2,
    c: 0.76,
    m: 16,
    n: 48,
    start: -1.54,
    end: 1.54,
  });
  for (let q of both) {
    const { g } = placeCup(s, q, 51.32, -37.72, 0.255, 0.05);
    const side = s.at([72 * q, 15.68, 0], mul(X, q), mul(Z, -q));
    side.disk(c.black, O, 14.56, 10.14, 5.22, 1.64, 3.92, small);
    side.disk(c.gold, [0, 0, 5.09], 6.15, 6.15, 0.71, 0.52, undefined, small);
    side.disk(c.cable, [0, 0, 5.76], 5.62, 5.62, 0.49, 0.37, undefined, small);
    legend(side, c.gold, 'K92', [0, 0, 6.31], 7.39, 2.33, 0.32);
    cushion(g, s, 40.08, 40.94, -1.07, 18.78, { foam: { id: c.pad }, piping: c.dark });
    g.lathe(
      c.black,
      [
        [-1, 0.03],
        [-1, 40.19],
        [1.09, 40.84],
        [4.1, 40.49],
        [6.49, 39.38],
        [9, 36.94],
        [10, 35.26],
        [15, 27.43],
        [17, 25.89],
        [18, 0.2],
      ],
      { m: 56, solid: true }
    );
    g.torus(wire, [0, 0, 10.14], Z, 35.28, 35.28, 1.53, { m: 12, steps: 56, ao: false });
    g.disk(c.cable, [0, 0, 15.06], 26.86, 26.86, 6.46, 1.49, undefined, { m: 52 });
    for (let a of both) {
      g.line(
        c.body,
        [
          [10 * a, 23, 12],
          [10.6 * a, 37.4, 11],
          [10.53 * a, 42.52, 11],
        ],
        [2.11, 1.74, 0.56],
        { m: 12 }
      );
      s.line(c.housing, [g.pv([10.53 * a, 39, 11]), side.pv([10.77 * a, -8, 0])], 1.72);
    }
    g.disk(c.dark, [0, 0, 21.18], 23.39, 23.39, 2.33, 0.96, undefined, { m: 52 });
    g.disk(s.mat('turned', 'DDAC62'), [0, 0, 24.07], 20.91, 20.91, 1.12, 0.65, undefined, { m: 56, ao: false });
    legend(g, c.dark, 'AKG', [0, 0, 25.32], 14.52, 4.77, 0.63);
    if (q < 0) cable(s, g, c, 0, 1.14, -39.24, 4.72);
  }
}
function audioLogo(g, k, z, r) {
  g.torus(k, [0, 0, z], Z, r, r, r * 0.061, { m: 8, steps: 36, ao: false });
  for (let j of [0, 1]) {
    let h = r * (0.936 - j * 0.32),
      w = 0.744 * h;
    g.line(
      k,
      [
        [-w, -0.554 * h, z],
        [0, h, z],
        [w, -0.554 * h, z],
        [-w, -0.554 * h, z],
      ],
      r * 0.057
    );
  }
}
export function studioPhones(s, sony) {
  const c = paints(s),
    frame = s.mat('matte', 0, 0.816);
  const blue = s.mat('matte', '087AD2'),
    red = s.mat('matte', 'C71F2E');
  const silk = s.mat('matte', (l) => (l[0][0] > 156 ? '47484C' : 'D3D2D0'));
  proBand(s, c, { w: 71, h: 63, y: 18, start: 1.464 });
  const d = sony ? 34 : 35.74;
  for (let q of both) {
    const { g } = placeCup(s, q, 46.73, -37.27, 0.256, 0.093);
    const a = s.at([70.6 * q, 20.13, 0], mul(X, q), mul(Z, -q));
    a.disk(c.body, O, 14.84, 8.14, 7.31, 1.17, 3.96, small);
    a.disk(c.shell, [0, -8.61, 0], 13.37, 4.41, 7.06, 1.13, 2.51, small);
    if (sony) {
      a.disk(q < 0 ? blue : red, [0, 1.32, 7.26], 7.94, 3.28, 0.38, 0.29, 0.93, micro);
      legend(a, c.paper, q < 0 ? 'L' : 'R', [0, 1.31, 7.73], 1.92, 3.01, 0.25);
    } else {
      a.disk(c.piping, [0, -0.21, 7.29], 11.52, 3.38, 0.53, 0.36, 1.41, micro);
      a.disk(c.arm, [0, 0.08, 7.86], 8.17, 1.61, 0.36, 0.28, 0.93, micro);
    }
    cushion(g, s, d, 41.71, -0.71, 19.87, { foam: { id: c.pad }, well: 0.534 });
    g.disk(c.piping, O, d + 0.34, 42.06, 1.83, 1.06, undefined, { m: 48, ao: false });
    g.disk(c.body, [0, 0, 6.14], d + 0.25, 41.94, 5.16, 2.73, undefined, { m: 48 });
    let hub = g.pv([0, 41, 13.57]);
    s.line(c.body, [hub, a.pv([0, -9, 0])], [8.54, 4.74, 1.17], { m: 16, ref: Z });
    s.puck(c.edge, hub, X, 5.67, 5.67, 5.98, 1.02, small);
    if (sony) {
      g.lathe(
        c.shell,
        [
          [10, 0.12, 0.12],
          [10, 32.37, 39.99],
          [12.49, 31.13, 39],
          [16, 29.76, 36.21],
          [20.91, 25.74, 26.61],
          [22.43, 23.31, 23.56],
          [22.49, 0.02, 0.02],
        ],
        { m: 48, solid: true }
      );
      g.disk(frame, [0, 0, 22.53], 22.46, 22.46, 0.77, 0.59, undefined, { m: 40 });
      g.disk(blue, [0, -11, 23.39], 18.67, 3.14, 0.33, 0.22, 0.69, micro);
      legend(g, c.paper, 'SONY', [0, 8.76, 23.52], 15.43, 4.07, 0.462);
      legend(g, c.gold, 'MDR-7506', [0, -2.68, 23.54], 20.18, 3.13, 0.362);
      legend(g, c.paper, 'PROFESSIONAL', [0, -10.98, 23.79], 25, 2.22, 0.246);
      const arm = arc([0, 0.42, 13.72], mul(X, 34.22), mul(Y, 41.62), -0.14, pi + 0.14, 40);
      g.sweep(c.body, arm, [3.05, 3.37, 1.22], { ref: Z, m: 12, cap: true });
      s.line(
        c.cable,
        curve([
          a.pv([9.09 * q, 1.67, -2]),
          a.pv([43 * q, -6, 1]),
          g.pv([31 * q, 37.16, 10]),
          g.pv([14 * q, 35.97, 7.1]),
        ]),
        0.981
      );
    } else {
      g.disk(c.shell, [0, 0, 15.44], 34.64, 34.64, 7.86, 5.11, undefined, { m: 56 });
      g.disk(c.piping, [0, 0, 22.61], 30.76, 30.76, 1.84, 1.46, undefined, { m: 44 });
      g.disk(c.chrome, [0, 0, 24.59], 30.35, 30.35, 0.98, 0.51, undefined, { m: 56, ao: false });
      g.disk(c.body, [0, 0, 25.42], 26.98, 26.98, 1.58, 0.84, undefined, { m: 56, ao: false });
      audioLogo(g, c.label, 27.13, 13.31);
      const arm = arc([0, 1, 13.28], mul(X, 36.29), mul(Y, 41.74), -0.045, pi + 0.045, 40);
      g.sweep(c.body, arm, [5.87, 3.12, 2.1], { m: 12, cap: true, ref: Z });
    }
    for (let sign of both) {
      g.puck(c.edge, [d * sign, 1, 13.46], mul(X, sign), 5.89, 5.89, 4.76, 0.76, small);
      g.puck(sony ? c.steel : c.arm, [(d + 4.8) * sign, 1, 13.46], mul(X, sign), 3.71, 3.71, 0.642, 0.46, small);
    }
    if (q < 0) cable(s, g, c, -4, 1.13, -41.67, 6);
  }
}
