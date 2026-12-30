import { X, Y, Z, O, mul, curve, sin, cos } from './loft.mjs';

import { relief } from './jbl.mjs';
import { legend } from './lettering.mjs';
import { casePaint, clamshell, recess, sleeve, sm, sides, socket } from './jewels.mjs';

const low = { m: 24, ao: false },
  micro = { m: 12, ao: false, low: true };
function inks(s, base = 0, finish = 'metal') {
  const c = casePaint(s, finish, base);
  c.coat = s.mat('gloss', base);
  c.tip = s.mat('rubber', base, 0.92);
  c.band = s.mat('metal', base, 0.83);
  c.star = s.mat('bright', base, 0.927, 12);
  c.vent = s.mat('matte', '19191D');
  c.black = s.mat('perf', '303036');
  c.ring = s.mat('metal', base, 0.715);
  c.white = s.mat('print', 'FCFCFE');
  return c;
}
// Bud bodies are revolved around their acoustic centreline. The reference
// point is the top of the stem. A positive angle raises it out of the case.
function locate(g, p, angle, yaw, pitch = 0) {
  return g
    .place(p, [cos(angle), sin(angle), 0], [-sin(angle), cos(angle), 0])
    .place(O, X, [0, cos(pitch), -sin(pitch)])
    .place(O, [cos(yaw), 0, -sin(yaw)], Y);
}
function earpiece(b, c, d, { x = 13, l = 19, tilt = -0.13, sealed = true, bass = 0.944 } = {}) {
  const e = b.at([d * x, 0, -2], [d, tilt, 0.086], Y);
  if (sealed) {
    e.lathe(
      c.coat,
      [
        [-x - 8, 0.01],
        [-x - 7.8, 4.41],
        [-x - 6, 9.53],
        [-x - 2, 14.6],
        [-x + 3, 17.68],
        [-3.13, 19.9],
        [0.07, 20.09],
        [4.77, 19.59],
        [10.42, 17.77],
        [15.31, 14.91],
        [l, 11.41],
        [l + 0.66, 7.9],
      ],
      { m: 44 }
    );
    sleeve(e.place([0, 0, l - 0.37]), c.tip, c.band, c.vent, bass);
    e.torus(c.edge, [0, 0, 9.11], Z, 18.31, 18.31, 0.259, { steps: 32, m: 8, ao: false });
  } else {
    e.lathe(
      c.coat,
      [
        [-x - 7, 0.01],
        [-x - 5.8, 9],
        [-x - 2, 13.49],
        [-x + 3, 17.82],
        [-1.4, 19.04],
        [3, 18.49],
        [7, 16.69],
        [12, 14.71],
        [16.85, 13.17],
        [21, 11.34],
        [24.1, 8.31],
        [25.5, 4.26],
        [25.8, 0.03],
      ],
      { m: 44 }
    );
    const o = e.at([0, 0, 24.46], Z);
    o.disk(c.vent, O, 8.25, 6.01, 1.26, 1.21, 5.59, low);
    o.disk(c.black, [0, 0, 1.19], 7.34, 5.26, 0.44, 0.37, 5.2, { m: 24, tiles: 9, ao: false });
  }
  const port = e.at([sealed ? 19.19 : 18.1, 0.41, -2.12], X);
  port.disk(c.ring, O, 4.56, 1.43, 0.841, 0.71, 1.31, sm);
  port.disk(c.vent, [0, 0, 0.73], 4.22, 1.06, 0.44, 0.326, 1.01, sm);
}
function stem(b, c, r, l, { finish = c.coat, square = false, z = 9.8 } = {}) {
  const n = b.at([0, 0, z], Y);
  n.lathe(
    finish,
    [
      [1.27, 0.01],
      [1.14, 0.49],
      [0.87, 0.814],
      [0.55, 0.971],
      [0.32, 1],
      [-0.7, 1],
      [-l / r + 0.76, 0.96],
      [-l / r + 0.36, 0.919],
      [-l / r + 0.11, 0.81],
      [-l / r + 0.016, 0.67],
      [-l / r, 0.01],
    ].map(([y, d]) => [y * r, r * d, r * 0.941 * d, square ? 0.593 * r * d : null]),
    { m: 36 }
  );
  for (let q of sides) n.disk(c.contact, [q * 0.341 * r, 0, -l + 0.03], 1.99, 1.98, 0.68, 0.456, undefined, sm);
}
function glint(b, c, y, z, w = 1.11) {
  b.disk(c.ring, [0, y, z], w + 0.53, 3.18, 0.644, 0.48, w + 0.44, sm);
  b.disk(c.vent, [0, y, z + 0.55], w, 2.74, 0.41, 0.316, w * 0.986, sm);
}
function bowl(g, c, x, y, angle, r = 9, l = 54) {
  const pane = locate(g, [x, y, 0.071], angle, 0);
  recess(pane, c.edge, 0, 0, 21.6, 21.68, 16.16, 0.263, 0.05);
  recess(pane, c.edge, 0, -l / 2 + 1, r, l / 2 + 2, r, 0.21, 0.56);
  for (let a of [-4.8, 4.8]) pane.disk(c.contact, [a, -0.384 * l, 1.02], 1.26, 2.1, 0.566, 0.39, 1.19, sm);
}
function musicNote(o, k, p, r) {
  const a = o.place(p);
  a.torus(k, [-1.24 * r, -1.13 * r, 0], Z, 3.99 * r, 3.73 * r, 1.13 * r, { steps: 22, m: 8, ao: false });
  a.line(
    k,
    [
      [2.73 * r, -1.19 * r, 0],
      [2.73 * r, 5.54 * r, 0],
      [5.41 * r, 6.87 * r, 0],
    ],
    1.13 * r
  );
  a.line(
    k,
    [
      [-2.18 * r, 6.41 * r, 0],
      [0.97 * r, 7.21 * r, 0],
    ],
    0.92 * r
  );
}
// The Wave Buds carrier has no hinge or lid. Both of its wells have a
// high rim, with the rounded touch controls sitting barely above the lip.
export function jblTws(s, model) {
  const buds = model === 'buds',
    flex = model === 'flex';
  const c = inks(s, 0, 'rubber');
  const w = flex ? 71 : 84,
    h = buds ? 68 : flex ? 88 : 77,
    d = buds ? 39 : flex ? 36 : 35;
  const g = s.place([0, buds ? -10 : flex ? -0.7 : 1, 0]);
  let plate;
  if (buds) {
    const tray = g.at(O, Y);
    tray.lathe(
      c.skin,
      [
        [-h, 0.1, 0.1, 0.09],
        [-h, 53, 27, 25],
        [-h + 2, 61, 31, 26],
        [-h + 8, 70, 34, 32],
        [-h + 22, 78, 36.5, 35.1],
        [-h + 37, 82, 38.4, 36],
        [-20, 83.67, 38.81, 37],
        [-5, w, d, 37],
        [-2, w - 0.25, d - 0.09, 37],
        [0, w - 1, d - 1, 36],
        [0.44, w - 3, d - 3, 34.71],
        [0.51, w - 7, d - 7, 31.1],
        [0.03, w - 9.3, d - 9.3, 28.3],
        [-2, w - 11, d - 11, 26.42],
        [-10, w - 12, d - 12, 26],
      ],
      { m: 60 }
    );
    tray.disk(c.tray, [0, 0, -16.4], 75.14, 28.13, 7.6, 2.84, 27, { m: 52 });
    socket(g, c.edge, c.vent, c.star, [0, -36, -38.02], mul(Z, -1), 10.1);
    plate = tray.place([0, 0, -8.7]);
  } else {
    const set = clamshell(g, c, { style: 'purse', w, h, d, r: flex ? 32 : 34, cap: flex ? 41 : 32, theta: 1.101 });
    plate = set.plate;
    for (let q of sides)
      recess(set.lid, c.tray, q * (flex ? 30 : 38), 0, flex ? 28.9 : 32.23, 25.68, 22, 0.43, -0.12);
  }
  const t = g.place([0, flex ? -43 : -27, d - 0.47]);
  relief(t.place([0, 0, -269.53]), c.band, c.rim, 270, 0.778);
  g.disk(c.tray, [0, -4.31, d - 0.61], 22.09, 4.51, 1.16, 1.03, 3.91, low);
  for (let i = flex ? -1 : 0; i <= (flex ? 1 : 0); i++)
    g.bar(
      flex ? c.light : c.green,
      [i * 6.47 - 1.42, -6.13, d + 1.1],
      [i * 6.47 + 1.42, -2.71, d + 1.1],
      1.24,
      micro
    );
  for (let q of sides) {
    const lift = q === 1;
    const x = (flex ? 30 : buds ? 38 : 30) * q;
    recess(plate, c.well, x, 0, buds ? 32.81 : flex ? 27 : 33, buds ? 26 : 24, 21, 0.343, 0.12);
    const b = locate(
      g,
      [x, lift ? (buds ? 51 : flex ? 69 : 74) : buds ? 4 : 14, lift ? 13 : 0],
      q * (lift ? 0.37 : 0.14),
      -0.32 * q,
      buds ? (lift ? 0.33 : 1.062) : 0.096
    );
    if (buds) {
      const a = b.at([q * 13, -2, -1], [q * 0.77, -0.34, -0.52], Y);
      sleeve(a, c.tip, c.edge, c.vent, 0.84);
      b.ball(c.coat, O, 23.57, 20.56, 17.99, { m: 40, steps: 14 });
      b.disk(c.edge, [0, 1, 11], 23.68, 20.51, 6.71, 4.37, 17.11, { m: 36 });
      b.disk(c.skin, [0, 1, 13.92], 23.08, 20.02, 7.34, 6.82, 17.01, { m: 40 });
      b.disk(c.rim, [0, 1, 21.14], 16.37, 15.41, 0.82, 0.58, 14.34, { m: 32 });
      legend(b, c.etch, 'JBL', [0, 0, 22.18], 19.66, 7.98, 1.02);
      b.disk(c.vent, [11.48, -7, 21.84], 1.1, 1.1, 0.39, 0.26, undefined, micro);
      for (let j of sides) b.disk(c.contact, [6.62 * j, -2, -16.93], 2.26, 2.26, 1.59, 0.41, undefined, sm);
    } else {
      recess(plate, c.edge, x, 8, 11.94, 11.92, 8.66, 0.33, 0.54);
      earpiece(b, c, flex || !lift ? -q : q, { x: 10.64, sealed: !flex, tilt: lift ? 0.03 : -0.137, bass: 0.86 });
      stem(b, c, 10.67, 56.26, { finish: c.skin, square: !flex });
      b.disk(c.skin, [0, -21, 18.04], 9.36, 32.08, 3.217, 2.93, 8.78, { m: 32 });
      glint(b, c, 4.31, 21.14);
      glint(b, c, -46.46, 21.09, 0.93);
      legend(b.place([0, -21, 21.42], Y, mul(X, -1)), c.etch, 'JBL', O, 21.54, 8.6, 1.21);
    }
  }
}

// Flat cases. Their wells follow the stem direction, distinct for each model.
export function flatBuds(s, kind) {
  const one = kind === 'one',
    air = kind === 7 || kind === 8,
    nc = kind === 'liberty',
    p20 = kind === 'p20',
    k20 = kind === 'k20';
  const core = nc || p20 || k20;
  const color = (_, i) =>
    (kind === 7
      ? ['BFAF98', '434543', '51A493', 'B04F3C']
      : kind === 8
        ? ['7D8186', 'E3CBA5', 'B49BC3']
        : one
          ? ['89ACBF', '424448']
          : _[0])[i] ?? _[0];
  const base = air || one ? color : 0;
  const c = inks(s, base, one || air || nc ? 'metal' : k20 ? 'gloss' : 'matte');
  if (one) c.coat = s.mat('pearl', base);
  if (air) c.coat = s.mat('metal', base, 1.08);
  const pearl = s.mat('bright', base, 1.04, 13),
    metal = s.mat('metal', base, 0.82);
  const leather = s.mat('leather', base, 0.953);
  const accent = s.mat('metal', 3);
  const inside = (a, i) => (kind === 7 ? (i === 0 ? 'D7CDC0' : '232425') : i === 1 ? 'E6D5BB' : a[0]);
  if (air) {
    c.tray = s.mat('matte', inside);
    c.well = s.mat('matte', inside, 0.92);
    c.edge = s.mat('matte', inside, 0.68);
    c.tip = s.mat('rubber', inside, 0.83);
    c.band = s.mat('bright', 'C1834C');
  }
  const w = air ? 78 : k20 ? 73 : 72,
    h = one ? 35 : air ? 28 : nc ? 37 : 34,
    d = air ? 61 : k20 ? 49 : 64;
  const r = air ? 23 : k20 ? 24 : one ? 32 : nc ? 41 : 36;
  const g = s.place([0, air ? -49 : one ? -44 : nc ? -41 : -43, 11]);
  const neck = air ? 1.19 : k20 ? 1.27 : nc ? 1.02 : 1.16;
  const depth = air ? 21 : one ? 20 : k20 ? 18 : 21;
  const { plate, lid } = clamshell(g, c, { style: 'purse', w, h, d, r, cap: depth, theta: neck, usb: false });
  socket(g, c.rim, c.dark, c.guide, [0, -h * 0.52, -d + 0.312], mul(Z, -1), 8.93);
  if (air) {
    const p = plate.place([0, 0, -h * 0.022]);
    p.lathe(
      c.skin,
      [
        [-h + 0.11, 0.1, 0.1, 0.08],
        [-h + 0.11, w - 6, d - 6, r - 6],
        [-h + 1.6, w - 2, d - 2, r - 2],
        [-h + 4, w - 0.08, d - 0.22, r],
        [-5, w + 0.21, d + 0.12, r],
        [-1, w, d, r],
        [-0.04, w - 1, d - 1, r - 1],
        [0.21, w - 5, d - 5, r - 5],
      ],
      { m: 48 }
    );
    p.lathe(
      c.star,
      [
        [-h + 3, w - 0.41, d - 0.37, r],
        [-h + 3.72, w - 0.09, d - 0.06, r],
      ],
      { m: 48, ao: false }
    );
    lid.disk(c.rim, [0, 0, -9.5], w - 1.08, d - 1.2, 9.31, 5.14, r, { m: 52 });
    lid.disk(c.tray, [0, 0, -1.43], w - 4.12, d - 3.68, 1.64, 1.22, r - 2.7, { m: 48 });
    lid.disk(leather, [0, 0, -18.61], w - 6, d - 6, 3.46, 2.86, r - 5, { m: 44, tiles: 93, v: 36 });
    legend(lid, c.guide, kind === 7 ? 'MAKE IT REAL' : 'REALME', [0, 0, 0.55], kind === 7 ? 54 : 33, 4.1, 0.45);
    legend(lid.at([0, 0, -22.1], mul(Z, -1)), accent, 'REALME', O, 45, 7.32, 0.87);
  } else {
    const cover = lid.at([0, 0, -depth + 0.01], mul(Z, -1));
    if (core && !k20) musicNote(cover, c.etch, O, 1.33);
    else
      legend(
        cover,
        c.ring,
        one ? 'ONEPLUS' : k20 ? 'SOUNDCORE' : 'QCY',
        O,
        one ? 41 : k20 ? 57 : 24,
        6.42,
        0.83,
        (x, y) => -0.0031 * x * x - 0.004 * y * y
      );
    if (nc) {
      g.disk(c.band, [0, -5, d - 0.15], 22.43, 6.75, 3.8, 3.36, 6.49, { m: 32 });
      g.disk(pearl, [0, -5, d + 2.24], 20.48, 5.46, 2.96, 2.61, 5.24, { m: 32 });
      g.disk(c.rim, [0, -5, d + 5.1], 18.94, 4.76, 0.39, 0.31, 4.62, low);
      g.disk(c.white, [0, -4.98, d + 5.37], 12.11, 0.795, 0.33, 0.27, 0.774, low);
    } else if (!k20) {
      plate.disk(c.edge, [0, -d * 0.58, 0], 8.84, 4.93, 0.51, 0.39, 4.82, low);
      plate.disk(c.tray, [0, -d * 0.58, 0.43], 8.39, 4.64, 0.42, 0.27, 4.57, low);
    }
  }
  if (!nc) {
    g.disk(air ? c.guide : c.rim, [0, -h * 0.43, d - 0.24], one ? 4.41 : 10.95, 1.73, 0.78, 0.59, 1.57, low);
    g.disk(air ? c.green : c.white, [0, -h * 0.43, d + 0.449], one ? 3.64 : 9.74, 0.821, 0.524, 0.481, 0.79, low);
  }
  if (p20) {
    const loop = curve(
      [
        [71, -18, -34],
        [88, -19, -45],
        [88, -15, -29],
        [71, -12, -26],
      ],
      10
    );
    g.sweep(c.skin, loop, 3.41, { m: 12 });
    const cord = curve(
      [
        [79, -15, -31],
        [91, -17, -11],
        [114, -26, 67],
        [95, -31, 67],
      ],
      24
    );
    const close = curve([cord.at(-1), [80, -31, 67], [83, -17, -4], [80, -16, -27]], 24);
    g.sweep(s.mat('braid', '44444A'), [...cord, ...close.slice(1)], 2.15, { m: 12, cap: true, tiles: 5, v: 61 });
  }
  for (let q of sides) {
    const x = one ? 19 : air ? 17 : nc ? 18 : p20 ? 28 : 18,
      y = k20 ? 21 : 28;
    const angle = one ? 0.55 : air ? 0.517 : nc ? 0.297 : p20 ? 0.151 : 0;
    const raised = one ? false : air || q === (nc ? 1 : -1);
    const h0 = air ? (q === 1 ? 99 : 74) : raised ? (nc ? 91 : k20 ? 76 : 92) : 9.03;
    const length = one ? 68 : air ? 61 : k20 ? 59 : nc ? 61 : p20 ? 54 : 59;
    const t0 = one ? 1.433 : raised ? 0.022 : 1.353;
    const a0 = q * angle;
    if (!air) {
      recess(lid, c.well, q * 29, 24, 22.79, 21.17, 17.23, 0.56, -0.51);
      const a = locate(lid, [q * x, 24, -0.68], a0, 0);
      recess(a, c.well, 0, -20, 9.37, 33.15, 8.86, 0.69, -0.12);
    }
    bowl(plate, c, x * q, y, a0, 10.32, length);
    recess(plate, c.edge, (one ? 32 : air ? 38 : 31) * q, y, 24.63, 21.09, 17.11, 0.46, 0.053);
    const b = raised
      ? locate(
          g,
          [q * (x + (air ? 14 : p20 ? 3 : 10)), h0, q === 1 ? -9 : 18],
          air ? -0.061 * q : -0.096 * q,
          q * 0.235,
          t0
        )
      : g.place([q * x, h0, -y], X, [0, cos(t0), -sin(t0)]).place(O, [cos(a0), sin(a0), 0], [-sin(a0), cos(a0), 0]);
    earpiece(b, c, q, { x: 12.79, sealed: !k20, tilt: -0.216, bass: 0.89 });
    stem(b, c, one ? 9.38 : air ? 10.96 : k20 ? 8.31 : 9.65, length, {
      finish: one ? c.star : c.coat,
      square: k20 || p20,
    });
    if (one) {
      b.disk(pearl, [0, -25.8, 17.55], 7.75, 34.94, 2.77, 2.71, 7.66, { m: 28 });
      b.disk(c.star, [0, -25.8, 20.08], 6.711, 33.86, 0.731, 0.64, 6.67, { m: 28 });
      glint(b, c, -54.7, 20.29, 0.824);
    } else if (air) {
      b.disk(c.star, [0, -22, 17.34], 9.31, 34.68, 3.91, 3.85, 9.23, { m: 32 });
      b.disk(c.coat, [0, -22, 20.86], 8.42, 33.83, 1.78, 1.67, 8.38, { m: 32 });
      const v = b.at([q * 9.54, -22, 10.51], mul(X, q), Y);
      v.disk(metal, O, 13.43, 2.6, 0.83, 0.74, 2.56, low);
      glint(b, c, -50.67, 22.34, 0.82);
    } else if (nc) {
      b.disk(c.star, [0, -20, 17.24], 8.84, 32.64, 2.27, 2.21, 8.72, { m: 28 });
      b.disk(c.coat, [0, -20, 19.29], 8.06, 31.8, 0.97, 0.82, 7.68, { m: 28 });
      musicNote(b, accent, [0, 1.44, 20.68], 0.829);
      glint(b, c, -45.85, 20.37, 1.57);
      b.disk(c.white, [0, -24, 20.37], 0.7, 6.21, 0.36, 0.29, 0.63, sm);
    } else if (k20) {
      b.disk(c.skin, [0, -25.8, 17.624], 6.07, 30.45, 1.53, 1.33, 5.19, { m: 28 });
      glint(b, c, -51.91, 18.77, 0.724);
      b.disk(c.edge, [0, -56, 18], 5.88, 0.59, 0.87, 0.54, 0.44, sm);
    } else {
      b.disk(c.skin, [0, -19.31, 17.61], 8.051, 31.47, 2.81, 2.7, 7.06, { m: 28 });
      if (p20) musicNote(b, c.etch, [0, 0.89, 20.49], 0.914);
      else legend(b.place([0, -7.61, 20.45], Y, mul(X, -1)), c.rim, 'QCY', O, 15.4, 5.04, 0.671);
      glint(b, c, -44.94, 20.34);
    }
  }
}

export function upright(s, honor) {
  const c = inks(s, 0, honor ? 'gloss' : 'matte');
  const coat = s.mat('mirror', (_, i) => (honor ? 'E7E7EA' : i ? 'CCA979' : '5E5F62'));
  const lip = s.mat('bright', 0, 1.05, 20);
  const g = s.place([0, honor ? -1 : -6, 4]);
  const w = honor ? 84 : 76,
    h = honor ? 81 : 75,
    d = honor ? 35 : 41,
    round = honor ? 34 : 38;
  const { lid, plate } = clamshell(g, c, { w, h, d, r: round, style: 'pebble', theta: 1.14, cap: honor ? 31 : 43 });
  if (!honor) {
    legend(
      lid.at([0, 0, -43], mul(Z, -1)),
      c.etch,
      'QCY',
      O,
      37,
      10,
      1.41,
      (x, y) => -0.0036 * x * x - 0.006 * y * y
    );
    g.disk(c.star, [0, -26, d - 0.2], 2.08, 2.08, 0.53, 0.47, undefined, sm);
    g.disk(c.white, [0, -26, d + 0.29], 1.17, 1.17, 0.41, 0.36, undefined, sm);
  } else {
    const back = g.at([0, -18, -d + 0.1], mul(Z, -1));
    back.disk(c.rim, O, 39.76, 4.3, 0.53, 0.44, 1.56, low);
    g.disk(c.rim, [0, -51, d - 2.46], 1.5, 1.5, 1, 0.65, undefined, sm);
  }
  for (let q of sides) {
    recess(plate, c.edge, q * (honor ? 38 : 32), 0, honor ? 32 : 28, 25, 22, 0.47, 0.1);
    recess(plate, c.edge, q * 19, -4, 11.5, 10.9, 6.64, 0.28, 0.54);
    recess(lid, c.well, q * (honor ? 37 : 33), 0.1, honor ? 32 : 29, 26, 22, 0.666, -0.16);
    const lift = q === 1;
    const b = locate(
      g,
      [q * (lift ? 27 : 19), lift ? (honor ? 81 : 72) : 20, lift ? 10 : 0],
      q * (lift ? 0.211 : 0.057),
      q * 0.265
    );
    earpiece(b, c, q, { x: 13.2, sealed: true, bass: 0.826 });
    stem(b, c, honor ? 8.87 : 10.38, honor ? 57.7 : 57.3, { finish: c.coat, square: honor });
    if (honor) {
      b.disk(c.skin, [0, -22, 17.49], 7.459, 31.43, 2.82, 2.74, 7.36, { m: 32 });
      b.disk(c.rim, [0, -50, 17.69], 7.43, 0.489, 2.71, 0.47, 0.34, low);
      b.disk(c.edge, [0, 6.37, 20.31], 2.2, 0.681, 0.36, 0.26, 0.65, sm);
    } else {
      b.disk(lip, [0, -22.74, 17.64], 8.81, 32.51, 3.33, 3.27, 8.74, { m: 32 });
      b.disk(coat, [0, -22.74, 20.34], 7.939, 31.86, 2.12, 2.09, 7.91, { m: 32 });
      b.disk(c.ring, [0, -51, 19.73], 7.69, 1.76, 2.61, 1.64, 1.69, low);
      legend(b.place([0, -38, 22.67], Y, mul(X, -1)), c.star, 'QCY', O, 16.91, 4.77, 0.58);
      b.disk(c.vent, [0, 4.04, 22.33], 1.34, 2.77, 0.52, 0.23, 1.31, sm);
    }
  }
}
