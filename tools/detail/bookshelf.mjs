import { X, Y, Z, O, mul, sin, cos } from './loft.mjs';
import { legend } from './lettering.mjs';
import { paints, port, bolts, cone, tweeter, cabinet } from './monitors.mjs';

const sides = [-1, 1],
  tiny = { m: 12, low: true, ao: false };
function adjust(g, c) {
  g.disk(c.ink, O, 10, 24.5, 0.62, 0.38, 2, { m: 20 });
  g.disk(c.rim, [0, 0, 0.49], 8.68, 23.2, 0.42, 0.23, 1.8, { m: 20 });
  for (let j = -1; j <= 1; j++) {
    const y = 14.48 * j;
    g.disk(c.slot, [0, y, 0.89], 5.81, 5.81, 0.41, 0.34, undefined, { m: 20 });
    g.disk(c.metal, [0, y, 2.62], 4.59, 4.59, 1.84, 0.41, undefined, { m: 24 });
    g.bar(c.label, [0, y + 1.89, 4.51], [0, y + 4.17, 4.51], 0.28, { ao: false });
  }
}
function covered(g, c, cloth, w, h) {
  g.disk(cloth, [0, 0, 4], w, h, 4, 2.16, 4.1, { m: 32, ao: false });
  g.disk(c.steel, [0, 3, 8.31], w * 0.74, 0.62, 0.49, 0.29, 0.61, tiny);
  legend(g, c.print, 'EDIFIER', [0, -h + 8, 8.32], 17.7, 2.74, 0.44);
}
export function bookshelf(s, type) {
  const classic = type === 1280;
  const c = paints(s);
  c.case = s.mat('rubber', 1, 0.86);
  const side = s.mat('timber', 0, classic ? 1.1 : 0.98);
  const metal = s.mat('metal', 1, classic ? 1.11 : 0.84),
    grille = s.mat('grille', '424242');
  const cover = s.mat('cloth', 1, classic ? 1.04 : 0.97);
  const diaphragm = s.mat('grille', '414143');
  const w = classic ? 37 : 38.2,
    h = classic ? 62 : 63.61,
    b = classic ? 47.33 : 49.16;
  for (const d of sides) {
    const a = d * -0.048;
    const body = s.place([d * 41.5, 0, d * 3], [cos(a), 0, -sin(a)], Y);
    const tilt = classic ? 0 : 0.17452;
    const g = body.place(O, X, [0, cos(tilt), -sin(tilt)]);
    const f = cabinet(g, c, w - 3.01, h - 1.1, b, 1.31, { panel: metal, vent: false, active: d === 1 });
    for (const k of sides) {
      const board = g.at([k * (w - 1.46), 0, -0.4], mul(X, k), Z);
      board.disk(side, O, b - 0.33, h, 2.26, 1.46, 2.46, { m: 28, ao: false });
      if (k === 1 && d === 1) adjust(g.at([w + 0.85, classic ? 20 : 13, 19], X), c);
    }
    if (d === -1) {
      covered(f, c, cover, w - 2.83, h - 0.66);
      continue;
    }
    if (classic) {
      port(f, c, -19, 17, 9.4);
      f.torus(c.steel, [-19, 17, 0.93], Z, 9.46, 9.46, 0.49, { steps: 32, m: 8 });
      tweeter(f, c, 8, 29.8, 18.3, c.metal, c.dome, 0.32);
      bolts(f, c, 8, 29.8, 15.4, 1.24, 1.06);
      f.sweep(
        c.metal,
        [
          [-10, 29.8, 1.4],
          [1, 29.8, 5.06],
          [15, 29.8, 5.06],
          [26, 29.8, 1.4],
        ],
        0.92,
        { m: 8 }
      );
      cone(f, c, 0, -16.91, 29.1, {
        cone: diaphragm,
        ring: c.metal,
        bolted: true,
        pattern: 63,
        diaphragm: 0.704,
        rim: 0.866,
      });
      for (let t of sides) for (let j of sides) port(f, c, j * 27.5, t > 0 ? 48.1 : -45.2, 2.69);
      legend(f, c.print, 'EDIFIER', [0, -53.7, 0.26], 16.2, 2.91, 0.39);
    } else {
      tweeter(f, c, 0, 37.51, 14.51, c.ink, c.dome, 0.45);
      f.torus(c.metal, [0, 37.51, 0.47], Z, 15, 15, 0.84, { steps: 40, m: 8 });
      cone(f, c, 0, -4.46, 28.93, {
        cone: grille,
        cap: c.dome,
        bolted: true,
        pattern: 52,
        diaphragm: 0.72,
        rim: 0.861,
      });
      port(f, c, 0, -45.4, 9.28);
      for (const j of sides) for (const t of sides) port(f, c, j * 26, t * 53.6, 1.94);
    }
  }
}
export function d12(s) {
  const c = paints(s);
  const wood = s.mat('timber', 0);
  c.case = s.mat('timber', 0);
  c.front = s.mat('rubber', '18191A');
  const f = cabinet(s, c, 88.41, 37, 39.7, 4.7, { vent: false, front: 5 });
  const speaker = s.mat('grille', '5D5856');
  for (const d of sides) {
    s.at([88.39 * d, 0, 0], mul(X, d)).disk(wood, O, 39.5, 37, 0.53, 0.41, 4.44, { m: 28, ao: false });
    tweeter(f, c, d * 67.1, 12, 12.12, c.metal, c.dome, 0.39);
    port(f, c, d * 67.6, -13.88, 10.24);
    for (const j of sides) port(f, c, d * 74.24, j * 27.1, 2.37);
    cone(f, c, d * 27.53, 0, 26.56, {
      cap: c.dome,
      cone: speaker,
      ring: c.metal,
      pattern: 58,
      bolted: true,
      rim: 0.878,
    });
  }
  f.disk(c.dome, [50.22, 29, 0.46], 4.96, 4.97, 0.71, 0.58, undefined, { m: 24 });
  s.disk(c.pvc, [0, 37, 1], 85.21, 0.38, 35.58, 0.23, 0.27, { m: 16, ao: false });
  const panel = s.at([36.3, 37.5, 16], Y);
  panel.disk(c.ink, O, 24.31, 8.39, 0.28, 0.25, 1.9, { m: 20, ao: false });
  for (let j = -1; j <= 1; j++) {
    const x = j * 15.7;
    panel.disk(c.rim, [x, 0, 0.77], 5.68, 5.68, 0.55, 0.3, undefined, { m: 28 });
    panel.disk(c.metal, [x, 0, 3], 4.67, 4.67, 2.96, 0.45, undefined, { m: 28 });
    panel.bar(c.label, [x, 1.94, 5.96], [x, 4.51, 5.96], 0.29, { ao: false });
  }
}
