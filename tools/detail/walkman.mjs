import { X, Y, Z, O, mul, sin, cos } from './loft.mjs';
import { legend } from './lettering.mjs';
import { casePaint, clamshell, recess, sleeve, sm, sides, socket } from './jewels.mjs';

export function wf(s, xm) {
  const color = (_, i) => (xm ? ['242427', 'E9E5D9', 'DABEB9'] : ['2D2E31', 'FCF9ED', 'B6C9AA', 'C3CAEA'])[i];
  const c = casePaint(s, 'matte', color);
  const side = s.mat(xm ? 'gloss' : 'matte', color, 0.88),
    face = s.mat('matte', color, 0.984);
  const port = s.mat(xm ? 'grille' : 'cloth', xm ? 3 : 2, 0.91);
  const copper = s.mat('metal', xm ? 3 : 1, 1.01);
  const foam = s.mat('velvet', color, 0.89);
  const g = s.place([0, xm ? -19 : -31, 3]);
  const { lid, plate } = clamshell(g, c, {
    style: xm ? 'pebble' : 'purse',
    w: xm ? 83 : 87,
    d: xm ? 34 : 32,
    r: xm ? 32 : 31,
    h: xm ? 64 : 39,
    cap: xm ? 29 : 28,
    theta: 1.23,
    usb: false,
  });
  g.disk(c.dark, [0, -13, xm ? 34 : 31.8], 2, 1.14, 0.67, 0.46, 1.1, sm);
  g.disk(c.green, [0, -13, xm ? 34.55 : 32.44], 1.52, 0.73, 0.52, 0.39, 0.69, sm);
  const name = lid.at([0, 0, xm ? -29.51 : -28.5], mul(Z, -1), X);
  legend(name, copper, 'SONY', O, 51, 9, 0.94, (x, y) => -0.00037 * x * x - 0.002 * y * y);
  socket(g, c.edge, c.dark, c.guide, [0, -14, xm ? -33.86 : -31.42], mul(Z, -1), 9.3);
  for (const d of sides) {
    if (xm) recess(lid, c.lid, 37 * d, 0, 26, 26, null, 0.82, 0.01);
    recess(plate, c.well, 38 * d, 0.5, 29, 24, null, 0.45, 0.22);
    for (let j of sides) plate.disk(c.contact, [38 * d + j * 5, 0, 1], 1.9, 1.9, 0.8, 0.55, undefined, sm);
    const up = d === 1;
    let yaw = up ? -0.86 : 0.22;
    const spin = up ? 0.14 : -0.42;
    const pitch = up ? 0.16 : 0.84;
    const body = g
      .place([d * 32, up ? (xm ? 75 : 90) : 6, up ? 16 : 1], [cos(yaw), 0, -sin(yaw)], Y)
      .place(O, X, [0, cos(pitch), -sin(pitch)])
      .place(O, [cos(spin), sin(spin), 0], [-sin(spin), cos(spin), 0]);
    const tube = body.at([d * 9, -2, -8], [d * 0.47, -0.09, -0.86]);
    tube.puck(c.edge, [0, 0, 5], Z, 15.7, 15.7, 9.2, 6.7, { m: 40 });
    sleeve(tube.place([0, 0, 10]), xm ? foam : c.edge, c.dark, port, 1.06);
    if (xm) {
      // The touch panel tapers down to the copper sound port.
      const row = (z, w, h, y) => [
        [0, y, z],
        [w, 0, 0],
        [0, h, 0],
      ];
      body.loft(
        side,
        [
          row(-19, 0.07, 0.07, 0),
          row(-19, 9, 10, 1),
          row(-16, 17, 18, 1),
          row(-10, 22.6, 23.7, 1),
          row(-4, 25, 26.65, 0),
          row(1, 24.85, 26.91, 0.5),
          row(6, 23.81, 26.8, 1),
          row(9, 22.55, 25.8, 2),
          row(12, 21.92, 25, 3),
          row(13, 21, 24, 3),
        ],
        { m: 52 }
      );
      body.loft(
        face,
        [
          row(12.2, 21.85, 24.87, 3),
          row(13, 21.5, 24.45, 3),
          row(15, 20.9, 23.8, 3),
          row(17, 19.3, 22, 3.6),
          row(19, 16.7, 19, 4),
          row(21, 11.31, 14, 5.3),
          row(22, 6, 7, 6),
          row(22, 0.08, 0.09, 6),
        ],
        { m: 56 }
      );
      const v = body.at([0, -12.12, 19.13], [0, -0.407, 0.913]);
      v.disk(copper, O, 5.52, 5.52, 1.16, 0.76, undefined, { m: 32 });
      v.lathe(
        port,
        [
          [0.86, 4.9, 4.9, null, 1, 0],
          [1.25, 4.7, 4.7, null, 1, 2],
          [1.43, 2.6, 2.6, null, 1, 4],
          [1.48, 0.03, 0.03, null, 1, 6],
        ],
        { m: 32, tiles: 21 }
      );
      const mark = body.at([-d * 23.98, 3.4, 4.2], [-d * 0.941, 0.03, 0.335], Y);
      legend(mark, copper, 'SONY', O, 24.5, 4.35, 0.55, (x, y) => -0.023 * x * x - 0.009 * y * y);
      body.disk(c.dark, [6, 5, -18], 2.88, 2.87, 0.56, 0.35, undefined, sm);
    } else {
      body.lathe(
        face,
        [
          [-19, 0.05],
          [-18, 10],
          [-14, 18],
          [-7, 22],
          [1, 23],
          [9, 20],
          [15, 16],
          [18, 12.4],
          [19, 8.2],
          [19, 0.06],
        ],
        { m: 48 }
      );
      body.disk(c.edge, [0, 0, 18], 12.9, 12.9, 1.17, 0.9, undefined, { m: 32 });
      body.disk(c.skin, [0, 0, 19.15], 12.43, 12.43, 1.11, 0.94, undefined, { m: 36 });
      body.puck(port, [-d * 18, 0, 9], [-d * 0.86, 0, 0.48], 6.38, 6.38, 1.81, 1.34, { m: 28 });
    }
    for (let k of sides) body.disk(c.contact, [k * 4, -7, -17.9], 1.9, 1.9, 0.81, 0.46, undefined, sm);
  }
}
