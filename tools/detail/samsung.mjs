import { X, Y, Z, O, mul, sin, cos } from './loft.mjs';
import { legend } from './lettering.mjs';
import { casePaint, clamshell, recess, sleeve, sm, sides } from './jewels.mjs';

// A continuously bent outline and a much narrower microphone end distinguish
// the Buds Live earpieces from the later in-ear Galaxy Buds.
function bean(b, c, d) {
  const contour = (k, p) => {
    b.loft(
      k,
      p.map(([y, x, w, z, depth, shade]) => [[d * x, y, z], [w, 0, 0], [0, 0, -depth], null, shade]),
      { m: 48 }
    );
  };
  contour(c.metal, [
    [-39, 9, 0.1, 1, 0.1],
    [-38.5, 9, 4.8, 1, 4.2],
    [-37, 9, 8.6, 1, 7.1],
    [-34, 9, 13, 1, 10.3],
    [-30, 8.5, 16.3, 1, 12.4],
    [-26, 8, 18.5, 1.4, 13.1],
    [-20, 6, 19.4, 1.8, 14.1],
    [-14, 4, 19.8, 2.2, 14.3],
    [-8, 1.4, 19, 2.5, 14.1],
    [-2, -0.78, 18.6, 2.65, 13.91],
    [5, -2.2, 19, 2.9, 14.75],
    [10, -3.3, 20.1, 3, 15.3],
    [16, -3.5, 20.9, 3, 15.72],
    [21, -3.6, 20.52, 2.9, 15.36],
    [26, -3.6, 18.8, 2.5, 13.87],
    [31, -3.4, 16.2, 1.92, 11.4],
    [35, -3.4, 12.9, 0.77, 8.76],
    [38, -3.4, 8.7, 0.33, 6.22],
    [39.6, -3.4, 5, 0.23, 3.7],
    [40, -3.4, 0.1, 0, 0.1],
  ]);
  const e = b.at([d * 2.41, -16, 16.25], [-d * 0.24, -0.05, 0.96], [0.946, d * 0.33, 0]);
  e.disk(c.edge, O, 1.86, 8.35, 0.58, 0.41, 1.73, { m: 20 });
  e.disk(c.skin, [0, 0, 0.37], 1.42, 7.74, 0.45, 0.35, 1.32, { m: 16 });
  e.disk(c.dark, [0, -6.35, 0.74], 1.36, 1.29, 0.39, 0.26, undefined, sm);
  b.disk(c.dark, [-3.1 * d, 7.92, 17.9], 1.32, 1.3, 0.45, 0.33, undefined, sm);
  const vent = b.at([15.7 * d, -3, 11.9], [0.64 * d, 0.21, 0.64], Y);
  vent.disk(c.dark, O, 5.81, 2.57, 0.9, 0.71, 2.47, { m: 20 });
  for (let j = -3; j <= 3; j++)
    vent.bar(c.skin, [j * 1.41, -1.35, 0.88], [j * 1.41, 1.35, 0.88], 0.29, { ao: false });
}
export function galaxy(s, type) {
  const live = type === 'live',
    fe = type === 'fe';
  const color = (_, i) =>
    (live ? ['D29781', '343439', 'F1EFEA'] : fe ? ['FAFAFA', 'FAFAFA'] : ['36343D', 'F1EFEB', 'C0ADD2'])[i];
  const c = casePaint(s, live ? 'metal' : fe ? 'gloss' : 'rubber', color);
  const ink = (_, i) => (fe && i === 0 ? '3A383F' : color(_, i));
  c.metal = s.mat(live ? 'mirror' : 'metal', ink, 1.03);
  if (live) {
    c.tray = s.mat('matte', color, 0.87);
    c.well = s.mat('matte', color, 0.86);
  }
  if (fe) c.tray = s.mat('metal', ink);
  const bed = s.mat('rubber', ink, live ? 0.46 : 0.62);
  const bud = s.mat('rubber', ink),
    rib = s.mat('gloss', ink, 0.72);
  const mic = s.mat('grille', '232333'),
    ear = s.mat('rubber', ink, 0.87);
  const g = s.place([0, -36, 11]);
  const { plate, lid } = clamshell(g, c, {
    style: 'purse',
    w: 74,
    d: 62,
    r: 44,
    h: 39,
    cap: 27,
    theta: 1.26,
    usb: false,
  });
  const led = g.at([0, -14.7, 61.91], [0, -0.033, 1]);
  led.disk(c.etch, O, 1.99, 1.99, 0.59, 0.42, undefined, sm);
  led.disk(c.green, [0, 0, 0.52], 1.15, 1.15, 0.55, 0.34, undefined, sm);
  plate.disk(c.dark, [0, -30.4, 0.5], 1.19, 1.19, 0.41, 0.26, undefined, sm);
  const cover = lid.at([0, 0, -27.17], mul(Z, -1));
  legend(cover, c.etch, 'SAMSUNG', O, 49, 6.3, 0.76, (x, y) => -0.00028 * (x * x + y * y));
  if (!live) legend(plate, c.etch, 'SOUND BY AKG', [0, 32, 1.24], 43, 3.28, 0.39);
  else lid.disk(c.tray, [0, 45, 0.2], 26, 4.28, 1.25, 1, 4.1, { m: 20 });
  for (let d of sides) {
    let x = 31 * d;
    recess(lid, c.lid, x, -6, 26, live ? 35 : 28, null, 0.74, 0.25);
    recess(plate, bed, x, live ? 0 : -8, live ? 23.75 : 26, live ? 39 : 31, null, 0.39, 0.46);
    const axis = live ? -0.044 : -0.27;
    const b = plate
      .place(
        [d * 31, live ? -1 : -6, live ? 5.9 : 9.3],
        [cos(axis), d * sin(axis), 0],
        [-d * sin(axis), cos(axis), 0]
      )
      .place(O, X, [0, cos(live ? 0.08 : 0.33), sin(live ? 0.08 : 0.33)]);
    if (live) {
      bean(b, c, d);
      plate.disk(c.well, [d * 16, -45, 0.26], 5.8, 5.81, 0.38, 0.29, 4.21, sm);
      legend(plate, c.rim, d === -1 ? 'L' : 'R', [d * 16, -45, 0.8], 4.62, 6.31, 0.65);
      continue;
    }
    const h = b.at([d * 2.6, -9, -2], [0.57 * d, -0.42, -0.72]);
    sleeve(h, ear, rib, mic, 1.15);
    b.ball(bud, O, 22, 25.1, 21.89, { m: 48, steps: 19 });
    if (fe) {
      b.loft(
        ear,
        [
          [-11, 21, 23, 1],
          [1, 23, 27, 1],
          [6, 21, 31, 6],
          [8, 20, 28, 5],
          [12, 18, 24, 3],
          [16, 16, 20, 2],
          [18, 15, 19, 1],
        ].map(([z, w, h, o]) => [
          [0, o, z],
          [w, 0, 0],
          [0, h, 0],
        ]),
        { m: 44 }
      );
      b.disk(rib, [0, 2.5, 17.83], 16, 19, 3.16, 2.48, undefined, { m: 40 });
      b.disk(c.metal, [0, 2.5, 20.2], 14.9, 18, 1.75, 1.36, undefined, { m: 40 });
      b.disk(c.dark, [0, -18, 13.54], 1, 1, 0.67, 0.44, undefined, sm);
    } else {
      const vent = b.at([d * 3, 15.6, 16.77], [d * 0.18, 0.53, 0.84]);
      vent.disk(c.dark, O, 10.5, 3.6, 0.88, 0.56, 3.58, { m: 28 });
      vent.disk(mic, [0, 0, 0.65], 9.3, 2.74, 0.63, 0.36, 2.7, { m: 24, tiles: 12, v: 3 });
      b.torus(rib, [0, 0, -5.72], Z, 21.61, 24.61, 0.29, { steps: 44, m: 8, ao: false });
      const edge = b.at([-2, -11.4, 19.5], [-0.021, -0.46, 0.9]);
      edge.disk(rib, O, 4.4, 0.75, 0.69, 0.38, 0.73, sm);
      edge.disk(c.dark, [2.7, 0.01, 0.51], 1.28, 1.03, 0.61, 0.45, undefined, sm);
    }
  }
}
