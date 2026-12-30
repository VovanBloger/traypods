import { X, Y, Z, O, mul, sin, cos } from './loft.mjs';
import { casePaint, clamshell, sleeve, recess, sides, sm } from './jewels.mjs';
import { legend } from './lettering.mjs';

export function blades(s, galaxy) {
  const hue = (_, i) => (galaxy ? ['94959A', 'F8F8FA'] : ['A59E98', '36373B', 'F2F2F2'])[i];
  const c = casePaint(s, 'metal', hue);
  const bud = s.mat(galaxy ? 'metal' : 'pearl', hue, 0.98);
  const trim = s.mat(galaxy ? 'bright' : 'mirror', hue);
  const tip = s.mat('rubber', hue, 1.08),
    mic = s.mat('grille', '2C2C30');
  const blue = s.mat('print', '55A3F7'),
    coral = s.mat('print', 'EF7E56');
  const blade = s.mat('print', 'F6FEFF'),
    chrome = s.mat('metal', 'C6C9CA');
  const w = galaxy ? 83 : 76;
  const g = s.place([0, galaxy ? -15 : -14, 9]);
  c.clear = s.mat('glass', galaxy ? 'ABB4C4' : 'D9DADD');
  const { plate, lid } = clamshell(g, c, {
    style: 'purse',
    w,
    d: 35,
    h: galaxy ? 71 : 72,
    r: 34,
    theta: 1.16,
    cap: galaxy ? 32 : 41,
    clear: galaxy,
  });
  g.disk(c.etch, [0, -18, 34.9], 1.94, 1.94, 0.42, 0.24, undefined, sm);
  g.disk(c.green, [0, -18, 35.3], 1.25, 1.25, 0.46, 0.26, undefined, sm);
  if (galaxy) {
    lid.lathe(
      c.clear,
      [
        [-6, 78, 33, 32],
        [-3, 80, 34, 33],
        [0, 81, 34, 32],
        [0.6, 79, 32, 31],
        [0.74, 72, 28, 27],
        [0.74, 0.03, 0.03, 0.02],
      ],
      { m: 48 }
    );
    lid.lathe(
      chrome,
      [
        [-0.05, 81.2, 34.04, 32],
        [0.68, 81, 34, 32],
      ],
      { m: 48, ao: false }
    );
    lid.lathe(
      c.guide,
      [
        [-4, 79.6, 33.6, 33],
        [-3.41, 79.9, 33.9, 33.2],
      ],
      { m: 48, ao: false }
    );
    legend(lid, chrome, 'SAMSUNG', [0, -0.6, 1.36], 54, 6.4, 0.69);
  } else {
    legend(lid.at([0, 0, -41.37], mul(Z, -1), X), c.etch, 'XIAOMI', O, 41.3, 6.12, 0.74);
  }
  for (const sign of sides) {
    const x = (galaxy ? 33 : 31) * sign;
    const led = sign < 0 ? blue : coral;
    plate.disk(c.edge, [sign * 15.1, -10, 1.32], 13, 19, 1.27, 1.15, 8, { m: 28 });
    if (galaxy) plate.disk(led, [sign * 16.2, -13, 2.8], 8.44, 5.92, 0.51, 0.3, 4.64, sm);
    const rest = g.at([sign * (galaxy ? 43.2 : 41.9), 0, -1], Y);
    const h = galaxy ? 19 : 33;
    const l = galaxy ? 31.8 : 29.5;
    // Side lips of the shaped inner charging tray. A centre slit exposes
    // the polished edge of each earpiece.
    rest.lathe(
      c.rim,
      [
        [0, l, 30, 27],
        [3, l, 30, 27],
        [h - 5, l - 1, 28, 25],
        [h - 1, l - 1.9, 27.1, 24],
        [h, l - 3, 26.2, 24],
        [h, l - 5, 24.2, 21],
      ],
      { m: 36 }
    );
    rest.lathe(
      c.tray,
      [
        [h, l - 5, 24.2, 21],
        [h, l - 6, 22.1, 20],
        [h - 1, l - 8, 20.1, 19],
        [h - 4, l - 9, 19, 18],
        [h - 11, l - 13, 14, 13],
        [h - 13, 0.03, 0.03, 0.03],
      ],
      { m: 32 }
    );
    if (!galaxy) recess(lid, c.lid, x, 0, 28, 23, 18, 0.84, 0.31);
    const high = galaxy && sign === 1;
    const a = high ? 0.23 : 0;
    const b = g.place([sign * 14, high ? 83 : galaxy ? 41 : 49, 21], [cos(a), sin(a), 0], [-sin(a), cos(a), 0]);
    b.loft(
      bud,
      [
        [-7, 1.4, 1.4, 2],
        [-5, 9, 12, 3],
        [-2, 15, 15, 2],
        [6, 20, 19, 1],
        [15, 23, 22, 0],
        [23, 23.4, 22, 0],
        [30, 21.3, 19.9, -0.3],
        [36, 18, 15.1, -1],
        [40, 14, 11, -2],
        [43.6, 9, 7.2, -3],
        [45, 3, 4, -3.96],
        [45.5, 0.2, 0.12, -4],
      ].map(([t, r, z, y]) => [
        [t * sign, y, -0.36 * t - 9],
        [0, r, 0],
        [0, 0, sign * z],
      ]),
      { m: 44 }
    );
    const aural = b.at([sign * 39, -2, -23.8], [sign * 0.96, -0.18, -0.24], Y);
    if (galaxy) {
      sleeve(aural, tip, c.dark, mic, 0.98);
      const vent = b.at([sign * 27, 20.72, -16], [sign * 0.33, 0.93, 0.16], Z);
      vent.disk(c.dark, O, 4.26, 1.38, 0.52, 0.43, 1.31, sm);
      const eye = b.at([sign * 31, -2, -40.23], [sign * 0.31, -0.14, -0.94]);
      eye.disk(c.dark, O, 5.7, 5.7, 1.1, 0.92, undefined, { m: 24 });
    } else {
      aural.disk(c.dark, [0, 0, 5.87], 8.84, 6.3, 1.12, 0.55, 6.21, { m: 28 });
      aural.disk(mic, [0, 0, 6.87], 8.13, 5.5, 0.31, 0.27, 5.21, sm);
    }
    const stem = b.at([0, 0.4, -1], Y);
    if (galaxy) {
      stem.lathe(
        bud,
        [
          [-57, 0.06, 0.06, 0.05],
          [-57, 8.61, 8.4, 3],
          [-56, 9.15, 9.11, 3.5],
          [-8, 9.34, 9.31, 4],
          [1, 10.4, 10, 5],
          [9, 10.32, 9.54, 6.9],
          [13, 8.7, 7.46, 6],
          [14.5, 5, 4, 4],
          [14.7, 0.04, 0.04, 0.04],
        ],
        { m: 24 }
      );
      b.disk(c.edge, [0, -19.1, 8.36], 1.93, 32.6, 0.46, 0.31, 1.89, sm);
      b.disk(blade, [0, -19.23, 8.78], 1.22, 31.8, 0.46, 0.29, 1.2, sm);
      const panel = b.at([sign * 9, -24, 1], [sign, 0, 0], Z);
      panel.disk(c.etch, O, 3.86, 23, 0.57, 0.34, 3.7, { m: 20 });
      panel.disk(c.rim, [0, 0, 0.5], 3.4, 22, 0.28, 0.17, 3.17, { m: 16 });
      stem.disk(led, [0, 0, -57.28], 7.7, 7.3, 0.52, 0.31, 2.57, sm);
      stem.disk(c.dark, [0, 0, -57.7], 4.2, 1.67, 0.38, 0.24, 1.58, sm);
    } else {
      stem.lathe(
        trim,
        [
          [-54, 0.07],
          [-53.5, 5],
          [-51, 8.2],
          [-48, 9.43],
          [-41, 10.23],
          [-18, 10.33],
          [-7, 10.48],
          [-2, 10.71],
          [4, 10.45],
          [9, 9.88],
          [13, 8.1],
          [15.7, 5.7],
          [16.5, 2],
          [16.7, 0.03],
        ],
        { m: 40 }
      );
      b.disk(c.dark, [sign * 3.1, -37, 8.8], 0.92, 3.7, 0.39, 0.27, 0.91, sm);
      b.disk(mic, [-sign * 3, 8, 8.21], 0.97, 3.61, 0.62, 0.38, 0.92, sm);
    }
  }
}
