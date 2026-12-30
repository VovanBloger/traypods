import { X, Y, Z, O, mul, arc, pi } from './loft.mjs';
import { legend } from './lettering.mjs';

const sm = { m: 16, ao: false, low: true };
const bright = { m: 32, ao: false };

function grille(g, c, w, h, cols, rows) {
  const a = (w - 4.18) / cols, b = (h - 4.18) / rows;
  const deep = 0.54 * Math.min(a, b);
  g.disk(c.shadow, [0, 0, 0.61], w - 3.63, h - 3.63, 0.86, 0.6, 5.5);
  // The Quadrex face is an array of moulded fabric pillows. Shared local
  // highlights fall off into dark valleys, even at the size of a menu icon.
  for (let i = 0; i < cols; i++) for (let j = 0; j < rows; j++) {
    const x = (2 * i + 1 - cols) * a, y = (2 * j + 1 - rows) * b;
    const corner = (i === 0 || i === cols - 1) && (j === 0 || j === rows - 1);
    const cell = g.place([x, y, 1.37]);
    const ring = (z, t, k, light) => [z * deep, t * a, t * b, Math.min(a, b) * k, light];
    cell.lathe(c.weave, [
      ring(0, 0.998, corner ? 0.56 : 0.12, 0.43),
      ring(0.20, 0.957, corner ? 0.52 : 0.19, 0.7),
      ring(0.72, 0.85, 0.225, 0.96), ring(0.914, 0.755, 0.28, 1),
      ring(0.987, 0.638, 0.31, 1), ring(1, 0.003, 0.003, 1),
    ], { m: 16, tiles: 16, ao: false, solid: true });
  }
  const badge = g.place([-w + a * 1.97 + 4.11, -h + b * 1.68 + 4.22, 1.57 + deep]);
  badge.disk(c.shadow, O, 6.47, 5.44, 0.51, 0.32, 0.5, sm);
  badge.disk(c.gold, [0, 0, 0.54], 6.25, 5.17, 0.32, 0.27, 0.47, sm);
  legend(badge, c.ink, 'JBL', [0.91, 0, 1], 7.24, 3.96, 0.45);
  badge.line(c.ink, [[-4.43, 2.16, 1], [-4.43, -0.34, 1]], 0.51);
  badge.disk(c.ink, [-4.43, -1.81, 0.99], 0.56, 0.56, 0.17, 0.09, undefined, sm);
}

function handle(g, c, w, h) {
  const width = w + 4.13, top = h + 35.4;
  for (const sign of [-1, 1]) {
    const pivot = g.at([sign * w, 0, 0], mul(X, sign), Y);
    pivot.disk(c.shadow, O, 9.59, 9.59, 1.38, 1);
    pivot.disk(c.gold, [0, 0, 2.94], 8.63, 8.63, 2.05, 0.97);
    pivot.disk(c.bright, [0, 0, 5.47], 7.61, 7.61, 1.32, 0.63, undefined, bright);
    pivot.disk(c.gold, [0, 0, 6.65], 5.95, 5.95, 0.19, 0.12, undefined, bright);
    pivot.torus(c.bright, [0, 0, 6.8], Z, 4.8, 4.8, 0.23, { m: 8, steps: 28, ao: false });
  }
  const bend = 18;
  const rail = [
    [-width, 2.1, 0], [-width, top - bend - 2, 0],
    ...arc([-width + bend, top - bend, 0], [-bend, 0, 0], [0, bend, 0], 0, pi / 2, 14),
    ...arc([width - bend, top - bend, 0], [0, bend, 0], [bend, 0, 0], 0, pi / 2, 14),
    [width, top - bend - 2, 0], [width, 2.1, 0],
  ];
  g.sweep(c.gold, rail, [6.84, 1.63, 0.85], { ref: Z, m: 16, cap: true });
  const grip = g.at([0, top, 0], X, Z);
  grip.disk(c.vinyl, O, 7.44, 3.72, 50.72, 2.1, 3.69, { m: 28, v: 53, tiles: 18 });
  for (const sign of [-1, 1]) {
    grip.disk(c.bright, [0, 0, 51.69 * sign], 7.18, 3.33, 1.05, 0.66, 3.31, { m: 24 });
    grip.disk(c.shadow, [0, 0, 50.53 * sign], 7.16, 3.29, 0.36, 0.24, 3.22, { m: 24 });
  }
}

function deck(g, c, width, portable) {
  const top = g.place([0, 0, 0.24]);
  top.disk(c.gold, O, width, 14.8, 0.51, 0.34, 11.6);
  top.disk(c.panel, [0, 0, 0.56], width - 0.97, 13.76, 0.46, 0.33, 10.43);
  const spacing = width / 2.78;
  for (let i = -1; i < 2; i++) {
    const k = top.place([spacing * i, 0, 1.18]);
    const r = (i === -1 ? 0.52 : 0.447) * spacing;
    k.disk(c.shadow, O, r + 1.08, r + 1.08, 0.58, 0.41, undefined, bright);
    k.disk(c.gold, [0, 0, 1.95], r, r, 1.93, 0.79, undefined, bright);
    k.disk(c.knob, [0, 0, 2.37], r + 0.075, r + 0.075, 1.08, 0.23, undefined, { m: 36, v: 1.2, tiles: 41 });
    k.disk(c.bright, [0, 0, 3.81], r - 0.18, r - 0.18, 0.39, 0.33, undefined, bright);
    k.disk(c.gold, [0, 0, 4.2], r - 1.5, r - 1.5, 0.15, 0.1, undefined, bright);
    k.line(c.illum, arc([0, 0, 4.37], mul(X, r - 1.09), mul(Y, r - 1.09), 0.8 + 0.62 * i, 3.95, 21), 0.34);
    if (i === -1) {
      k.line(c.ink, [[-1.1, 1.71, 4.41], [1.62, 0, 4.41], [-1.1, -1.71, 4.41], [-1.1, 1.71, 4.41]], 0.36);
    } else {
      k.line(c.ink, [[0, r - 2.3, 4.39], [0, r - 4.49, 4.39]], 0.32);
    }
  }
  for (const sign of [-1, 1]) {
    const x = sign * (width - 9.18);
    for (const y of portable || sign > 0 ? [-5, 5] : [0]) {
      const b = top.place([x, y, 1.07]);
      b.disk(c.shadow, O, 3.78, 3.78, 0.31, 0.29, undefined, sm);
      b.disk(c.panel, [0, 0, 0.61], 3.42, 3.42, 0.55, 0.44, undefined, sm);
      if (sign < 0 && y <= 0)
        b.line(c.bright, [[-1, 1, 1.24], [1, -1, 1.24], [0, -2, 1.24], [0, 2, 1.24], [1, 1, 1.24], [-1, -1, 1.24]], 0.21);
      else b.torus(c.bright, [0, 0, 1.18], Z, 1.33, 1.33, 0.28, { m: 8, steps: 16, ao: false });
    }
    top.disk(c.ink, [x, -9.65, 1.12], 0.56, 0.56, 0.19, 0.1, undefined, sm);
  }
}

function plugs(back, c, w, h) {
  const plate = back.place([0, 3.4 - h * 0.64, 0]);
  plate.disk(c.shadow, O, w * 0.476, 8.21, 0.63, 0.56, 3.33);
  plate.disk(c.panel, [0, 0, 0.51], w * 0.463, 7.34, 0.32, 0.26, 2.69);
  for (const [x, a, b] of [[-20, 6.32, 3.43], [4, 3.07, 1.47], [18, 5.9, 4.1]]) {
    plate.disk(c.shadow, [x, 0, 0.81], a + 0.4, b + 0.4, 0.19, 0.16, b * 0.52, sm);
    plate.disk(c.ink, [x, 0, 1.09], a, b, 0.14, 0.12, b * 0.5, sm);
  }
  for (const x of [-22.9, -17.1]) plate.disk(c.gold, [x, 0, 1.25], 0.71, 0.71, 0.18, 0.1, undefined, sm);
  plate.disk(c.ink, [-6.1, 0, 1], 2, 2, 0.22, 0.11, undefined, sm);
  for (const x of [-1, 1]) for (const y of [-1, 1])
    back.disk(c.shadow, [(w - 7) * x, (h - 7) * y, 0], 1.12, 1.12, 0.46, 0.26, undefined, sm);
  back.disk(c.panel, [0, h * 0.61, 0], 10, 3.74, 0.86, 0.42, 3.5, { m: 24 });
  back.disk(c.gold, [5.9, h * 0.61, 0.92], 2.78, 2.78, 0.68, 0.38, undefined, sm);
}

export function authentics(s, model) {
  const c = {
    vinyl: s.mat('leather', 0, 0.98, 4), panel: s.mat('matte', 1), shadow: s.mat('rubber', 1, 0.44),
    bright: s.mat('metal', 3), weave: s.mat('sponge', 0, 0.99, 15), gold: s.mat('metal', 2),
    knob: s.mat('grille', 2), illum: s.mat('print', 'FFFCE3'), ink: s.mat('matte', '201D1B'),
  };
  const portable = model === 300;
  const [w, h, d, cols, rows] = {
    200: [79, 47.83, 48.15, 10, 6],
    300: [76, 42.21, 40.04, 11, 6],
    500: [82, 40.95, 45.94, 14, 7],
  }[model];
  const g = s.place([0, portable ? -17 : -1, 0]);
  g.disk(c.vinyl, [0, 0, -1.28], w, h, d - 1.42, 3.82, 9.85, { m: 52, tiles: 222, v: 42 });
  g.disk(c.panel, [0, 0, -d + 0.31], w - 2.74, h - 2.74, 0.86, 0.73, 7.16, { m: 44 });
  // Only the lip of the aluminium frame is visible. Open centre rings
  // leave space for the grille and avoid drawing multiple hidden baffles.
  const rim = (k, path) => g.lathe(k, path.map(([z, t]) =>
    [d + z, w + t, h + t, 9.68 + t]), { m: 52, ao: false });
  rim(c.shadow, [[-5.31, -1.36], [-5.12, 0.02], [-4.73, 0.15], [-3.87, 0.14]]);
  rim(c.gold, [[-4.39, -1.31], [-4.26, 0.08], [-4.13, 0.21], [0.44, 0.21], [0.78, -0.07]]);
  rim(c.bright, [[0.77, -0.06], [1.07, -0.22], [1.19, -0.92]]);
  rim(c.gold, [[1.18, -0.72], [1.32, -0.91], [1.39, -3.32], [1.18, -3.96], [0.31, -4.7]]);
  grille(g.place([0, 0, d + 0.86]), c, w, h, cols, rows);
  deck(g.at([0, h, 0.12 * d], Y), c, model === 500 ? 41 : 45, portable);
  plugs(g.at([0, 0, -d - 0.54], mul(Z, -1), mul(X, -1)), c, w, h);
  for (const x of [-1, 1]) for (const z of [-1, 1]) {
    const base = g.at([(w - 13) * x, -h, (d - 12) * z], Y);
    base.disk(c.gold, [0, 0, -1.23], 6.77, 6.77, 1.41, 0.44, undefined, sm);
    base.disk(c.shadow, [0, 0, -2.84], 6.04, 6.04, 1.22, 0.61, undefined, sm);
  }
  if (portable) handle(g, c, w, h);
}
