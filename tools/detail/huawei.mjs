import { X, Y, Z, O, pi, mul, curve, arc, sin, cos } from './loft.mjs';
import { legend } from './lettering.mjs';

const sm = { m: 20, low: true, ao: false };
const sides = [-1, 1];
export function freeclip(s) {
  const pearl = s.mat('pearl', (_, i) => (i ? '3E3F47' : 'A098C9'));
  const bridge = s.mat('metal', (_, i) => (i ? '47474D' : 'B1AACD'));
  const shell = s.mat('bright', (_, i) => (i ? '333438' : '8D88B1'));
  const trim = s.mat('metal', (_, i) => (i ? '16161D' : '716889'));
  const slot = s.mat('rubber', '111016');
  const pin = s.mat('bright', 'DED5BB');
  const screen = s.mat('grille', '414048');
  for (const d of sides) {
    const incline = d < 0 ? 0.75 : pi + 0.7;
    const yaw = d * 0.35 - 0.05;
    const tilt = d * 0.21 + 0.13;
    const g = s
      .place([39 * d, -25 * d, -8 * d], [cos(yaw), 0, -sin(yaw)], Y)
      .place(O, X, [0, cos(tilt), sin(tilt)])
      .place(O, [cos(incline), sin(incline), 0], [-sin(incline), cos(incline), 0]);
    // Shaped C-bridge, diameter increases gradually towards both joints.
    const hoop = arc([0, 7, 0], [24, 0, 0], [0, 28, 0], -0.12, pi + 0.08, 46);
    g.sweep(bridge, hoop, (t) => 5.17 + 2.17 * (2 * t - 1) ** 6, { m: 24 });
    const ball = g.place([24, -10, 0], mul(X, 1.18), mul(Y, 1.18), mul(Z, 1.18));
    ball.ball(pearl, O, 19.5, 19.1, 19.1, { m: 60, steps: 30 });
    const ring = ball.at(O, [0.66, -0.18, 0.73]);
    ring.torus(trim, [0, 0, 2.3], Z, 19.18, 19.02, 0.15, { steps: 52, m: 8, ao: false });
    const top = ball.at(O, [0.37, 0.18, 0.92]);
    top.disk(slot, [0, 2, 18.86], 5.9, 1.22, 0.87, 0.31, 1.16, { m: 20 });
    top.disk(screen, [0, 2, 19.6], 4.8, 0.64, 0.12, 0.09, 0.63, sm);
    const duct = ball.at(O, [-0.84, -0.12, -0.53], Y);
    duct.disk(trim, [0, 0, 18.3], 10.2, 7.9, 1.66, 0.84, 7.4, { m: 28 });
    duct.disk(slot, [0, 0, 19.9], 9.1, 6.9, 0.5, 0.37, 6.8, { m: 28 });
    duct.disk(screen, [0, 0, 20.25], 8.5, 6.2, 0.33, 0.25, 6, { m: 28, tiles: 12, v: 6 });
    const cushion = g.place([-24, -12, 0], mul(X, 1.16), mul(Y, 1.04), mul(Z, 1.16));
    const h = cushion.at(O, [0.02, 0.92, -0.4]);
    h.lathe(
      pearl,
      [
        [-28, 0.03],
        [-27, 5.2, 6],
        [-25, 9, 9.5],
        [-22, 11.5, 12.2],
        [-18, 13.2, 13.9],
        [-12, 14, 15],
        [-7, 14.3, 15.6],
        [0, 14.6, 15.8],
        [9, 14.4, 15.6],
        [15, 13.9, 15],
        [19, 13.1, 14],
        [23, 10.8, 12],
        [25.6, 7.6, 9],
        [27, 4.5, 5],
        [27.4, 0.03],
      ],
      { m: 48 }
    );
    h.torus(trim, [0, 0, -17], Z, 13.4, 14.1, 0.2, { steps: 40, m: 8, ao: false });
    for (const j of sides) {
      h.puck(slot, [j * 3.9, -1.8, -27.5], Z, 1.9, 1.9, 0.68, 0.36, sm);
      h.puck(pin, [j * 3.9, -1.8, -28], Z, 1.34, 1.34, 0.5, 0.19, sm);
    }
    h.puck(trim, [0, -14.8, 12], Y, 2.2, 2.2, 0.61, 0.22, sm);
    h.puck(slot, [0, -15.23, 12], Y, 1.29, 1.29, 0.49, 0.25, sm);
    const sleeve = g.place([-24, 7.3, 0]);
    sleeve.puck(shell, O, Y, 8.4, 8.2, 1.7, 0.6, { m: 24 });
    sleeve.puck(trim, [0, 1.8, 0], Y, 7.4, 7.4, 0.4, 0.29, { m: 24 });
    sleeve.puck(bridge, [0, 3, 0], Y, 7.1, 7.1, 0.89, 0.6, { m: 24 });
  }
}

import { casePaint, clamshell, recess, sleeve } from './jewels.mjs';

export function freebuds(s, type) {
  const four = type === 'pro4',
    pro = type === 'pro' || four,
    se = type === 'se',
    six = type === 6,
    seven = type === 7;
  const color = (_, i) =>
    (four
      ? ['303138', 'FAF9F5', '688178']
      : pro
        ? ['787E85', 'F2F1ED', '91B6B6']
        : se
          ? ['F8F9FA', 'CAE4F7']
          : six
            ? ['F3F4F7', '373940', 'BFBDE0']
            : ['F5F2ED', '414048', 'F4D9D3'])[i];
  const c = casePaint(s, four ? 'matte' : pro || six ? 'metal' : seven ? 'rubber' : 'gloss', color);
  const gold = s.mat('bright', 'D6B16D');
  if (four) c.rim = gold;
  const bead = s.mat(four ? 'metal' : pro || six ? 'pearl' : 'gloss', color, 0.96);
  const tip = s.mat('rubber', color, 0.95),
    guide = s.mat('metal', color, 0.73);
  const stroke = s.mat('metal', (_, i) => (i === 1 && !se ? '888991' : color(_, i)), 0.57, 24);
  const filter = s.mat('grille', '48484B'),
    hole = s.mat('matte', '0D0E11');
  const accent = four
    ? s.mat('metal', 'FDD794')
    : s.mat('print', (_, i) => (i === (pro ? 1 : 0) ? '777986' : 'F6F7F8'));
  const w = se ? 73 : pro ? 84 : 81,
    d = se ? 35 : 37,
    h = se ? 86 : seven ? 86 : pro ? 71 : 78;
  const g = s.place([0, se ? -1 : pro ? -12 : seven ? -5 : -9, 2]);
  const { plate, lid } = clamshell(g, c, {
    style: se ? 'purse' : pro ? 'pebble' : 'egg',
    w,
    d,
    h,
    r: se ? 34 : pro ? 36 : null,
    theta: se ? 1.22 : 1.25,
    cap: pro ? 28 : 33,
  });
  if (pro) {
    if (four)
      lid.lathe(
        gold,
        [
          [0.06, 82.8, 36.55, 34.32],
          [0.42, 82.32, 36.02, 34.08],
          [0.48, 81.34, 35.24, 33.48],
        ],
        { m: 56, ao: false }
      );
    const name = g.at([0, -29, -d + 0.52], [0, 0.032, -1], mul(X, -1));
    name.disk(four ? guide : c.rim, O, 34, 17, 1.62, 1.22, 2.3, { m: 28 });
    legend(name, accent, 'HUAWEI', [0, 0, 1.6], 36, 5.2, 0.63);
    g.puck(c.etch, [0, -15, d - 0.75], Z, 2.11, 2.11, 0.82, 0.41, sm);
    g.puck(c.green, [0, -15, d - 0.24], Z, 1.57, 1.57, 0.78, 0.32, sm);
    g.puck(c.etch, [w - 0.43, -19, 0.22], X, 4.33, 4.33, 0.44, 0.13, sm);
    g.puck(c.rim, [w - 0.21, -19, 0.22], X, 3.97, 3.97, 0.49, 0.18, sm);
  } else {
    if (!seven) {
      const y = se ? -23 : -17;
      legend(g, stroke, 'HUAWEI', [0, y, d + 0.04], se ? 39 : 43, 6.45, 0.74, (x, v) =>
        se ? -0.003 * (v + 1) : -0.00284 * x * x - 0.0048 * v * v + 0.034 * v
      );
    }
    const y = se ? -67 : seven ? -22 : -38;
    const z = se ? 32.7 : seven ? 36.8 : 35.12;
    g.puck(c.etch, [0, y, z], Z, 1.79, 1.79, 0.47, 0.28, sm);
    g.puck(c.green, [0, y, z + 0.44], Z, 1.23, 1.23, 0.57, 0.3, sm);
  }
  for (let sign of sides) {
    const x = sign * (se ? 30 : 36);
    recess(lid, c.lid, x, 0.6, pro ? 33 : se ? 29 : 33, pro ? 25 : 24, pro ? 19 : null, 0.76, -0.14);
    recess(plate, c.well, x, 0, se ? 27 : 32, se ? 24 : 23, pro || se ? 17 : null, 0.47, 0.05);
    const stemX = se ? 49 : pro ? 49 : 14;
    recess(plate, c.edge, sign * stemX, 0, se ? 12.1 : 13, 12, pro ? 5 : null, 0.25, 0.49);
    const lift = four || sign === (pro ? 1 : -1);
    const turn = (four ? -0.312 : se ? -0.116 : pro ? -0.16 : 0.228) * sign * (lift ? 1 : 0.35);
    const yaw = four ? -sign * 0.265 : lift ? sign * 0.3 : -sign * 0.09;
    const point = [
      sign * (stemX - (lift ? 0.5 : 0)),
      lift ? (se ? 66 : four ? 74 : pro ? 79 : seven ? 69 : 73) : se ? 10 : pro ? 23 : 13,
      lift ? 12 : 0,
    ];
    const b = g
      .place(point, [cos(turn), sin(turn), 0], [-sin(turn), cos(turn), 0])
      .place(O, [cos(yaw), 0, -sin(yaw)], Y);
    const t = pro || se ? -sign : sign;
    const a = four ? 0.291 : pro ? 0.11 : se ? 0.15 : 0.22;
    const n = [t * cos(a), -sin(a), se ? 0.15 : 0.061];
    const body = b.at([t * 16, 1, 0], n, Y);
    if (se) {
      // Open, unsealed SE 2. Its black curved outlet faces inwards.
      body.lathe(
        bead,
        [
          [-22, 0.04],
          [-21, 7],
          [-17, 13],
          [-13, 17],
          [-6, 20.4],
          [1, 20.1],
          [6, 18.8],
          [11, 16],
          [14, 14],
          [17, 13],
          [21, 12.5],
          [23, 11.9],
          [25, 9.4],
          [26, 6.8],
          [26.5, 0.03],
        ],
        { m: 48 }
      );
      const port = body.at([0, 0, 25.6], [0, 0, 1]);
      port.disk(hole, O, 8, 5, 1.06, 0.91, 4.9, { m: 24 });
      port.disk(filter, [0, 0, 1], 7.2, 4.1, 0.56, 0.43, 4, { m: 28, tiles: 12, v: 4 });
      const gill = b.at([t * 33, -2, 12.3], [t * 0.31, 0, 0.94]);
      gill.line(
        hole,
        curve(
          [
            [-0.4, -9, -3.1],
            [3, -4, 0.7],
            [3, 4, 0.7],
            [0, 8, -3],
          ],
          10
        ),
        1.19
      );
    } else {
      body.lathe(
        bead,
        [
          [-20, 0.13],
          [-19, 6],
          [-16, 11.2],
          [-12, 15.4],
          [-8, 18.2],
          [-3, 20.4],
          [1, 20.7],
          [4, 20.25],
          [9, 18.8],
          [11, 17.4],
          [14, 15.8],
          [17, 13.64],
          [18.6, 11.9],
          [19, 8.7],
        ],
        { m: 52 }
      );
      const tube = body.place([0, 0, 18.2]);
      sleeve(tube, tip, guide, filter, 0.965);
      body.torus(guide, [0, 0, 10], Z, 18.14, 18.14, 0.22, { m: 8, steps: 36, ao: false });
      const vent = body.at([19.5, 0, -4], [0.988, -0.015, -0.15], Y);
      vent.disk(c.edge, O, 5.42, 1.84, 0.57, 0.51, 1.73, sm);
      vent.disk(hole, [0, 0, 0.54], 5.02, 1.37, 0.51, 0.3, 1.31, sm);
    }
    const height = se ? 61 : pro ? 60 : seven ? 63 : 65;
    if (pro) {
      b.disk(bead, [0, -19, 8], 10.9, 35.4, 10.1, 3.7, 4.98, { m: 40 });
      b.disk(guide, [0, -54, 8], 9.97, 0.8, 9.52, 0.58, 0.6, { m: 24 });
      b.disk(bead, [0, -55, 8], 9.85, 0.93, 9.4, 0.62, 0.7, { m: 24 });
      if (four) {
        b.disk(gold, [0, -19, 18.047], 8.42, 32.93, 0.31, 0.26, 3.72, { m: 36, ao: false });
        b.disk(c.skin, [0, -19, 18.334], 7.72, 32.33, 0.208, 0.19, 3.51, { m: 36, ao: false });
        const stripe = b.at([sign * 10.796, -17, 8], [sign, 0, 0], Y);
        stripe.disk(guide, O, 16.4, 6.88, 0.31, 0.28, 5.7, { m: 32, ao: false });
        stripe.disk(bead, [0, 0, 0.29], 16.13, 6.21, 0.47, 0.35, 5.79, { m: 32, ao: false });
        b.line(
          gold,
          [
            [-1, 3, 18.71],
            [1, 4, 18.71],
            [-1, 6, 18.71],
            [1, 7, 18.71],
          ],
          0.62
        );
      }
      const label = b.place([0.2, -33, four ? 18.654 : 18.2], Y, [-1, 0, 0]);
      legend(label, accent, 'HUAWEI', O, 30, 4.1, 0.49);
      if (!four) for (const side of sides) b.disk(hole, [side * 8, 0.56, 16.9], 1, 6.4, 0.78, 0.65, 0.92, sm);
      b.disk(hole, [0, 9.3, four ? 18.31 : 17.9], 5.4, 1.1, 0.78, 0.52, 1, sm);
      for (let i = 0; i < 3; i++) b.disk(guide, [-3 + 3 * i, 9.3, 18.69], 0.42, 1.12, 0.21, 0.16, 0.37, sm);
    } else {
      const a = se ? 8.95 : seven ? 11.4 : 10;
      const rod = b.at([0, 0, 7.9], Y);
      rod.lathe(
        bead,
        [
          [11, a * 0.06],
          [10.5, a * 0.48],
          [8, a * 0.85],
          [5, a * 0.976],
          [1, a],
          [-7, a * 1.05],
          [-19, a * 1.025],
          [-height + 18, a * 0.99],
          [-height + 13, a * 0.95],
          [-height + 10, a * 0.84],
          [-height + 8, a * 0.54],
          [-height + 7, a * 0.04],
        ],
        { m: 32 }
      );
      if (!se) {
        const label = b.place([0, -25, 8 + a], Y, [-1, 0, 0]);
        legend(label, stroke, 'HUAWEI', O, 27.4, 3.92, 0.52, (x, y) => -0.054 * y * y + 0.008 * x);
      }
      b.disk(hole, [se ? t * 5.4 : 0, -height + 17, se ? 14.1 : 7.59 + a], 1.16, 3.2, 0.71, 0.48, 1.14, sm);
    }
    for (const side of sides)
      b.puck(c.contact, [side * 4.42, pro ? -55.9 : -height + 8.5, 7.94], Y, 2.32, 2.32, 0.54, 0.33, sm);
  }
}

// FreeBuds 6: the stem, waist and flared open earpiece are one continuous
// drop-shaped moulding. The sound aperture is on the rear-facing lobe.
export function freebuds6(s) {
  const col = (_, i) => ['B9A2C2', 'F6F6F1', '313039'][i];
  const c = casePaint(s, 'metal', col);
  const bud = s.mat('mirror', col, 1.06);
  const edge = s.mat('metal', col, 0.8),
    grille = s.mat('grille', '7E787A');
  const g = s.place([0, 1, 2]);
  const { plate, lid } = clamshell(g, c, { style: 'egg', w: 68, d: 43, h: 91, r: 42, theta: 1.17, cap: 37 });
  const title = lid.at([0, 0, -37.6], mul(Z, -1), X);
  legend(title, c.etch, 'HUAWEI', O, 46, 6.1, 0.87);
  g.disk(c.green, [0, -26, 42.67], 1.51, 1.51, 0.69, 0.36, undefined, sm);
  for (const sign of sides) {
    recess(lid, c.lid, sign * 29, 0.4, 26.6, 34, 22, 0.63, 0.32);
    recess(plate, c.edge, sign * 24, -7, 18.3, 17.9, 15, 0.46, 0.43);
    const b = g.place([sign * 24, 0, 9]);
    const prof = [
      [-7, 13, 12, 0, 0],
      [0, 14, 12.5, 0, 0],
      [4, 13.53, 12.2, -0.2, 0.6],
      [11, 10, 10.68, -0.26, 1],
      [15, 8.67, 10, -0.36, 2],
      [20, 8.1, 10, -0.42, 2.6],
      [24, 8.9, 10.9, -0.58, 3],
      [27, 10.5, 12.51, -0.62, 2.65],
      [29.7, 14, 14.5, 0.1, 1],
      [32, 17.7, 18.3, 0.54, -2],
      [35, 20.91, 21.4, 1, -4.3],
      [39.8, 23.3, 22.83, 1.2, -6],
      [44, 24, 23.66, 1.35, -6.89],
      [48, 23.7, 23.5, 1.14, -7],
      [52.6, 21.74, 22.6, 1.29, -7.2],
      [57, 18.35, 19.61, 1.61, -6.86],
      [60, 14.8, 15.67, 2, -6],
      [62, 10.21, 11, 2.3, -5.9],
      [63.2, 6.4, 6.8, 2.5, -5.7],
      [63.88, 0.07, 0.07, 2.6, -5.66],
    ];
    b.loft(
      bud,
      prof.map(([y, w, d, x, z]) => [
        [sign * x, y, z],
        [w, 0, 0],
        [0, 0, -d],
      ]),
      { m: 56 }
    );
    const m = b.at([0, 37.8, 16.95], [0, -0.13, 0.99]);
    m.disk(edge, O, 4.47, 5.29, 0.68, 0.59, undefined, { m: 24 });
    m.lathe(
      grille,
      [
        [0.64, 4.2, 4.9, null, 1, 0],
        [0.85, 4.1, 4.8, null, 1, 0.6],
        [0.92, 2.7, 3.1, null, 1, 2.7],
        [0.98, 0.09, 0.09, null, 1, 4.8],
      ],
      { m: 32, tiles: 15 }
    );
    b.at([0, 53.1, 15.05], [0, 0.38, 0.925]).disk(c.dark, O, 3.97, 0.95, 0.56, 0.38, 0.86, sm);
    const opening = b.at([sign * 8, 47, -28.7], [sign * 0.33, 0.14, -0.94], Y);
    opening.disk(c.dark, O, 12, 9, 1.51, 1.21, 7.7, { m: 36 });
    opening.disk(grille, [0, 0, 1.36], 10.66, 7.91, 0.5, 0.34, 6.7, { m: 36, tiles: 24, v: 3 });
    b.torus(edge, [sign * 1.07, 44.5, -6.94], Y, 24.08, 23.66, 0.204, { m: 8, steps: 48, ao: false });
  }
}
