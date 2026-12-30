import { X, Y, Z, O, mul, sin, cos } from './loft.mjs';
import { legend } from './lettering.mjs';
import { casePaint, clamshell, recess, sleeve, sm, sides, socket } from './jewels.mjs';

// The flat 5/6 shells store the stems horizontally. Lite and Pro use
// deep vertical sockets, and Play has no stem at all.
export function redmi(s, type) {
  const fivePro = type === 51,
    sixPro = type === 61,
    plusSeries = fivePro || sixPro;
  const five = type === 5,
    six = type === 6,
    flat = five || six,
    lite = type === 'lite',
    pro = type === 8,
    play = type === 'play';
  const color = (_, i) =>
    (fivePro
      ? ['303036', 'F7F7F7', 'BFC9E0']
      : sixPro
        ? ['343338', 'F9F9F8', 'CBC7E4']
        : five
          ? ['FAFAFA', '282930', 'BEC9E0']
          : six
            ? ['F6F5F3', '303137', 'B9DAD3']
            : lite
              ? ['28292F', 'F8F7F6', 'ADCCDF']
              : pro
                ? ['ADBFCC', '343438', 'EDEEEF']
                : ['F8F8F5', '333337', 'F2DCD9', '3D5574'])[i];
  const c = casePaint(s, play || lite ? 'matte' : 'metal', color);
  if (fivePro) {
    const liner = (_, i) => (i === 2 ? 'C1DACF' : color(_, i));
    c.tray = s.mat('matte', liner);
    c.lid = s.mat('matte', liner, 0.963);
    c.well = s.mat('matte', liner, 0.962);
  }
  if (flat || play) c.well = s.mat('matte', color, 0.94);
  if (flat) c.tray = s.mat('matte', (line, i) => (five && i === 2 ? 'E6EDD8' : color(line, i)), 0.975);
  const coat = s.mat(plusSeries ? 'pearl' : pro ? 'pearl' : 'gloss', color);
  const side = s.mat('matte', color, 0.96),
    insert = s.mat(pro ? 'bright' : 'metal', color, 0.94);
  const tip = s.mat('rubber', color, 0.975),
    shadow = s.mat('rubber', color, 0.42);
  const mic = s.mat('grille', '313137'),
    bar = s.mat('print', 'FCFFFF');
  const etched = s.mat('metal', color, 0.64, 13);
  const height = fivePro ? 68 : sixPro ? 79 : flat ? 31 : play ? 38 : lite ? 68 : 69;
  const g = s.place([0, flat ? -41 : play ? -38 : lite ? -11 : -14, flat || play ? 12 : 2]);
  const w = flat ? 76 : play ? 72 : lite ? 74 : plusSeries ? 83 : 78;
  const d = flat ? 56 : play ? 57 : plusSeries ? 34 : 37;
  const { plate, lid } = clamshell(g, c, {
    style: flat || play ? 'purse' : 'pebble',
    w,
    h: height,
    r: flat ? 34 : play ? 44 : lite ? 35 : plusSeries ? 33 : 31,
    d,
    theta: flat ? 1.19 : play ? 1.09 : lite ? 1.21 : 1.24,
    cap: flat ? 18 : play ? 21 : lite ? 26 : plusSeries ? 33 : 39,
    usb: !(flat || play),
  });
  if (flat) {
    socket(g, c.edge, c.dark, c.guide, [0, -13, 55.9], Z, 9.4);
    g.disk(c.well, [0, -4.5, 56], five ? 22 : 33, 2.9, 0.65, 0.5, 2.84, { m: 24 });
    g.disk(six ? bar : c.rim, [0, -4.5, 56.6], five ? 20 : 21, 0.87, 0.36, 0.27, 0.85, sm);
  } else if (!play) {
    const y = lite ? -49 : -13,
      z = lite ? 35.7 : d + 0.05;
    g.disk(c.edge, [0, y, z], lite ? 12 : 17, 1.6, 0.75, 0.47, 1.55, { m: 28 });
    g.disk(bar, [0, y, z + 0.59], lite ? 10 : 15.85, 1.015, 0.56, 0.29, 0.97, { m: 24 });
    g.puck(c.etch, [w - 0.46, -23, 0], X, 4.86, 4.86, 0.59, 0.3, sm);
    g.puck(c.rim, [w - 0.07, -23, 0], X, 4.19, 4.19, 0.51, 0.24, sm);
  } else {
    socket(g, c.rim, c.dark, c.guide, [0, -17, 56.42], Z, 9.8);
  }
  const name = lid.at([0, 0, flat ? -18 : play ? -21 : lite ? -26 : plusSeries ? -33 : -39], mul(Z, -1));
  legend(name, etched, 'REDMI', O, flat ? 44 : 37, 6.01, 0.68, (x, y) => -0.00106 * x * x - 0.0014 * y * y);
  for (const sign of sides) {
    let rising = fivePro || pro || sign === (lite ? 1 : -1);
    const signX = sign * (flat ? 37 : play ? 32 : 35);
    if (!flat && !play) recess(lid, c.lid, signX, 0.2, 34, 26, pro ? 21 : 18, 0.74, -0.06);
    recess(
      plate,
      c.well,
      signX,
      flat ? 16 : 0,
      flat ? 28 : play ? 29 : 32,
      flat ? 28 : play ? 36 : 24,
      play ? 28 : null,
      0.56,
      0.08
    );
    if (play) {
      const x = sign * 26;
      const b = plate.place([x, -4, 17], [cos(0.34), sign * sin(0.34), 0], [-sign * sin(0.34), cos(0.34), 0]);
      b.ball(coat, [0, -2, 0], 19, 25, 14, { m: 44, steps: 16 });
      const tube = b.at([sign * 10, -0.9, -5], [sign * 0.87, -0.13, -0.5]);
      sleeve(tube, tip, shadow, mic, 0.9);
      const o = b.place([0, -2, 0]);
      o.lathe(
        c.rim,
        [
          [5, 19, 25.7, 18],
          [11, 18.9, 26.5, 18],
          [14, 18.6, 26.4, 18],
          [14.6, 18.2, 26.2, 17.7],
        ],
        { m: 36 }
      );
      o.lathe(
        side,
        [
          [14.45, 18.5, 26.2, 17.75],
          [16.4, 18, 25.1, 17.9],
          [19, 16.9, 24, 16.8],
          [20, 15, 22, 14.8],
          [20.5, 11.5, 16, 11],
          [20.9, 0.05, 0.05, 0.04],
        ],
        { m: 40 }
      );
      o.disk(c.dark, [0, -20.4, 19.3], 1.01, 0.95, 1.28, 0.77, undefined, sm);
      for (const j of sides) o.puck(c.contact, [j * 4, -3, -14], Z, 1.89, 1.89, 0.52, 0.35, sm);
      continue;
    }
    const base = flat ? 16 : pro ? 46 : plusSeries ? 49.25 : 50;
    if (flat) {
      recess(plate, c.well, base * sign, -11, 8.49, 23, 8.11, 0.62, 0.64);
      for (const y of [-22, -15])
        plate.disk(c.contact, [base * sign, y, 1.38], 1.67, 1.67, 0.83, 0.51, undefined, sm);
    } else {
      recess(plate, c.edge, base * sign, 0, 11.95, 11.02, pro ? 6 : null, 0.27, 0.5);
    }
    const tilt = flat ? (rising ? 0.06 : 1.17) : -0.02;
    const rot = flat
      ? rising
        ? 0.037
        : 0
      : pro
        ? -0.51 * sign
        : fivePro
          ? -0.097 * sign
          : sixPro
            ? -0.221 * sign
            : lite
              ? -0.091 * sign
              : 0;
    const loc = flat
      ? [base * sign, rising ? 98 : 11, rising ? 8 : -17]
      : [
          base * sign,
          pro
            ? sign === 1
              ? 82
              : 57
            : fivePro
              ? sign === 1
                ? 72
                : 48
              : sixPro
                ? rising
                  ? 80
                  : 17
                : rising
                  ? 78
                  : 33,
          rising ? 12 : 3,
        ];
    const b = g
      .place(loc, [cos(rot), sin(rot), 0], [-sin(rot), cos(rot), 0])
      .place(O, X, [0, cos(tilt), -sin(tilt)])
      .place(O, [plusSeries ? cos(0.46) : 1, 0, plusSeries ? sign * sin(0.46) : 0], Y);
    const inward = flat ? sign : -sign;
    const u = b.at([inward * 13, 0.8, 0.1], [inward, -0.29, flat ? 0.17 : plusSeries ? 0.19 : 0.31], Y);
    u.lathe(
      coat,
      [
        [-22, 0.06],
        [-21, 6],
        [-19, 10],
        [-15, 14.7],
        [-11, 17.6],
        [-5, 19.6],
        [2, 19.9],
        [8, 18.6],
        [13, 15.7],
        [16, 12],
        [18, 9.4],
      ],
      { m: 48 }
    );
    sleeve(u.place([0, 0, 16.5]), tip, shadow, mic, flat ? 0.96 : 1.02);
    u.torus(c.edge, [0, 0, 12.4], Z, 16.09, 16.09, 0.34, { m: 8, steps: 32, ao: false });
    const inlet = u.at([19.08, 0.5, -5.7], [0.985, 0, -0.17], Y);
    inlet.disk(mic, O, 4.2, 1.47, 0.82, 0.47, 1.4, sm);
    const length = lite ? 64 : pro ? 53 : plusSeries ? 52 : 63;
    const n = b.at([0, 0, 10.6], Y);
    if (!pro) {
      n.lathe(
        coat,
        [
          [13, 0.1],
          [12, 4],
          [10, 7],
          [6, 9.4],
          [1, 9.96],
          [-11, 9.97],
          [-length + 16, 9.4],
          [-length + 7, 9.06],
          [-length + 3, 8.31],
          [-length + 1, 5.8],
          [-length, 0.08],
        ],
        { m: 40 }
      );
    } else {
      n.lathe(
        coat,
        [
          [12, 0.1, 0.1, 0.09],
          [11, 6, 5, 4],
          [8, 9.2, 8.2, 6.1],
          [4, 10, 9.4, 7.33],
          [-8, 10, 9.3, 7.35],
          [-length + 7, 9.53, 8.93, 6.93],
          [-length + 3, 9, 8.52, 6.6],
          [-length, 6.2, 6, 4.4],
          [-length, 0.08, 0.08, 0.07],
        ],
        { m: 36 }
      );
      b.disk(c.dark, [0, -20, 19.39], 8.8, 29.2, 1.05, 0.78, 8.58, { m: 32 });
    }
    if (!lite) {
      const x = pro ? 7.33 : fivePro ? 4.02 : sixPro ? 6.28 : five ? 4.3 : 4.1;
      const z = pro ? 20.13 : 20.06;
      if (plusSeries) {
        const bezel = s.mat('bright', color, 0.826, 17);
        const polished = s.mat(sixPro ? 'mirror' : 'bright', color, 0.893, 18);
        b.disk(bezel, [0, -19, z - 0.289], x + 0.56, 25.59, 0.735, 0.53, x + 0.5, { m: 32 });
        b.disk(polished, [0, -19, z + 0.141], x, 25.14, 1.313, 1.272, x * 0.975, { m: 36 });
        if (sixPro) b.disk(mic, [0, 0.357, z + 1.423], 3.761, 0.96, 0.282, 0.215, 0.94, sm);
      } else b.disk(insert, [0, pro ? -20 : -25, z], x, pro ? 28.3 : 28.5, 0.96, 0.82, x * 0.95, { m: 36 });
      if (pro) {
        const face = b.place([0, -27, z + 1.02], Y, mul(X, -1));
        legend(face, etched, 'REDMI', O, 19.22, 3.61, 0.48);
        b.disk(mic, [0.07, 3.36, z + 1], 3.73, 1.21, 0.39, 0.25, 1.16, sm);
      }
    }
    b.disk(
      c.dark,
      [lite ? 2.47 : 0, -length + 6.8, lite ? 19.04 : pro ? 20.14 : 19.36],
      1.16,
      3.03,
      0.64,
      0.46,
      1.1,
      sm
    );
    for (const j of sides) n.disk(c.contact, [j * 3.16, 0, -length + 0.02], 1.89, 1.89, 0.72, 0.38, undefined, sm);
  }
}
