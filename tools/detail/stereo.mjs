import { X, Y, Z, O, pi, mul, range, sin, cos } from './loft.mjs';

import { paints, cone, port, tweeter, cabinet } from './monitors.mjs';
import { legend } from './lettering.mjs';
import { sides, sm, socket } from './jewels.mjs';

const tiny = { m: 12, low: true, ao: false },
  low = { m: 24, ao: false };
function dial(g, c, p, r, k = c.rim) {
  const a = g.place(p);
  a.disk(c.ink, O, r + 0.43, r + 0.43, 1.26, 0.53, undefined, low);
  a.disk(c.metal, [0, 0, r * 0.469], r, r, r * 0.536, 0.89, undefined, { m: 32 });
  a.disk(k, [0, 0, r * 1.02], r * 0.936, r * 0.936, 0.87, 0.64, undefined, { m: 32 });
  a.bar(c.label, [0, r * 0.91, r * 1.044 + 0.86], [0, r * 0.42, r * 1.044 + 0.86], 0.39, tiny);
}
export function personal(s, sven) {
  const c = paints(s),
    front = s.mat(sven ? 'gloss' : 'metal', 0, 0.836),
    wood = s.mat('timber', 1, 0.917);
  const ring = s.mat('bright', sven ? 3 : 'DE8E59');
  const diaphragm = s.mat('metal', '24262B'),
    cap = s.mat('turned', '2A2928');
  const led = s.mat('print', '3463FB');
  const w = sven ? 36.41 : 35.21,
    h = sven ? 72.8 : 61.44,
    d = sven ? 33 : 32;
  for (let q of sides) {
    const a = -q * 0.104;
    const g = s.place([q * (w + 6.78), 0, 0], [cos(a), 0, sin(a)], Y);
    const f = cabinet(g, c, w, h, d, sven ? 3.6 : 0.976, {
      panel: front,
      active: q > 0,
      front: sven ? 8 : 3.7,
      vent: false,
    });
    if (sven) {
      const side = g.at([w, 0, 0], X, mul(Z, -1));
      for (let j of sides)
        g.at([j * w, 0, -3.87], mul(X, j), mul(Z, -j)).lathe(
          wood,
          [
            [0, d - 4.74, h - 0.96, 0.88],
            [0.73, d - 4.94, h - 1.22, 0.84],
            ...range(6, (f) => [
              0.83,
              (d - 5.18) * (1 - 0.999 * f),
              (h - 1.37) * (1 - 0.999 * f),
              0.78 * (1 - 0.999 * f),
            ]),
          ],
          { m: 28, tiles: 56, ao: false }
        );
      for (let [y, r] of [
        [-19.74, 35.24],
        [36, 21.97],
      ]) {
        f.disk(ring, [0, y, 0.43], r, r, 0.811, 0.644, undefined, { m: 56 });
        f.disk(c.dome, [0, y, 1.19], r * 0.78, r * 0.78, 0.563, 0.48, undefined, { m: 48 });
      }
      const p = f.place([0, 0, 1.69]);
      cone(p, c, 0, -19.74, 22.47, { cone: diaphragm, cap: c.dome, center: 0.493, diaphragm: 0.71 });
      tweeter(p, c, 0, 36, 15.73, c.dome, c.dome, 0.36);
      p.torus(c.rim, [0, 36, 1.36], Z, 7.24, 7.24, 0.74, { steps: 32, m: 8 });
      legend(f, ring, 'SVEN', [-21.7, 65.06, 0.51], 19.1, 3.3, 0.535);
      if (q > 0) {
        side.disk(c.line, [1, 21.17, 1.28], 18.37, 26.17, 0.76, 0.71, 1.52, low);
        side.disk(c.metal, [1, 21.17, 2.01], 8.58, 23.33, 0.54, 0.45, 1.37, low);
        for (let j of sides) {
          dial(side, c, [1, 25.46 + j * 8.24, 2.51], 6.24, cap);
          for (let k of sides)
            side.disk(c.dome, [1 + j * 14.16, 21.13 + 21 * k, 2.03], 1.56, 1.56, 0.79, 0.64, undefined, tiny);
        }
        port(side, c, 6, 4.64, 2.67, 2.48);
        side.disk(c.light, [-4, 4.61, 2.51], 0.96, 0.96, 0.47, 0.41, undefined, sm);
      }
    } else {
      cone(f, c, 0, -3.73, 26.49, {
        cone: ring,
        ring: c.dome,
        cap: c.pvc,
        basket: c.dome,
        center: 0.391,
        diaphragm: 0.738,
      });
      tweeter(f, c, 0, 34.37, 12.77, c.dome, c.dome, 0.526);
      f.bar(c.rim, [-12.7, 34.37, 3.34], [12.7, 34.37, 3.34], 1.37, sm);
      if (q < 0) legend(f, c.label, 'DEFENDER', [0, -45.91, 0.274], 30.8, 4.31, 0.56);
      else {
        dial(f, c, [-18.41, -43.94, 0.44], 8.11, cap);
        dial(f, c, [1.83, -44.21, 0.44], 5.78, cap);
        f.disk(led, [17.27, -42.93, 0.53], 1.63, 1.63, 0.61, 0.47, undefined, sm);
        port(f, c, 17.14, -51.71, 2.11);
      }
    }
  }
}
export function pebble(s) {
  const c = paints(s),
    rim = s.mat('metal', 0, 0.89),
    copper = s.mat('bright', 'D6A777');
  const shell = s.mat('matte', 0, 0.937),
    blue = s.mat('print', '268CEB');
  for (let q of sides) {
    const yaw = -q * 0.18;
    const g = s.place([q * 46.17, 0, 0], [cos(yaw), 0, sin(yaw)], Y);
    const t = g.at(O, [0, 0.657, 0.754]);
    t.lathe(
      shell,
      [
        [-34, 0.01],
        [-34, 25.21],
        [-31, 29.96],
        [-24.3, 35.74],
        [-16, 40.11],
        [-9, 42.16],
        [-2, 43.19],
        [0, 43.16],
        [0.316, 42.88],
        [0.66, 42.93],
        [1.17, 43.18],
        [8, 42.62],
        [16.73, 39.94],
        [22, 37.31],
        [25, 35.41],
        [26, 34.71],
        [26.36, 33.74],
        [26.36, 0.08],
      ],
      { m: 60, solid: true }
    );
    t.lathe(
      c.line,
      [
        [0.18, 43.11],
        [0.46, 43.137],
        [0.84, 43.11],
      ],
      { m: 52, ao: false }
    );
    t.disk(rim, [0, 0, 26.29], 33.7, 33.7, 0.71, 0.68, undefined, { m: 52 });
    const f = t.place([0, 3.21, 27.03]);
    f.lathe(
      c.ink,
      [
        [0, 26.26],
        [0.43, 25.48],
        [0.51, 24.33],
        [0.61, 21.07],
        [0.21, 19.32],
      ],
      { m: 44 }
    );
    cone(f, c, 0, 0.09, 21.87, { cone: c.pvc, cap: copper, ring: c.pvc, center: 0.573 });
    if (q > 0) {
      dial(t, { ...c, metal: rim, ink: c.line }, [0, -25.43, 27.11], 6.56, shell);
      t.disk(blue, [-10.83, -25, 27.12], 0.84, 0.84, 0.43, 0.39, undefined, sm);
      t.disk(c.rim, [10.93, -25, 27.31], 1.85, 1.85, 0.67, 0.51, undefined, sm);
    } else legend(t, c.print, 'CREATIVE', [0, -25.32, 27.41], 20.41, 2.62, 0.36);
    const back = t.at([0, 0, -33.89], mul(Z, -1), mul(X, -1));
    back.disk(c.line, O, 25.3, 25.3, 0.98, 0.71, undefined, { m: 48 });
    back.disk(c.pvc, [0, 0, 0.8], 21.13, 21.13, 1.12, 1.11, undefined, { m: 44 });
    back.disk(rim, [0, 0, 1.86], 17.4, 17.4, 0.91, 0.76, undefined, { m: 44 });
    g.puck(c.line, [0, -41.12, 0], Y, 21.41, 21.41, 2.11, 1.31, { m: 44 });
  }
}

// Z407 is represented as the whole 2.1 set: two satellite stands, the
// bass enclosure and its separate remote puck. Z207 has kickstands.
export function logi(s, set) {
  const c = paints(s);
  const silver = s.mat('metal', 'B8B7BA'),
    matte = s.mat('rubber', 0, 0.954),
    panel = s.mat('matte', 0, 1.035);
  const ink = s.mat('matte', (_, i) => (i ? '67676B' : 'B7B6BB')),
    caseInk = s.mat('metal', 0, 0.807);
  const mark = (t, p, angle = 0) =>
    legend(
      t.place(p, [cos(angle), sin(angle), 0], [-sin(angle), cos(angle), 0]),
      ink,
      'LOGI',
      O,
      set ? 7.1 : 13.41,
      set ? 2.1 : 3.23,
      set ? 0.298 : 0.446
    );
  if (set) {
    const sub = s.place([0, 1.93, -20.36]);
    const w = 41.28,
      h = 54.1,
      d = 37.79;
    sub.disk(matte, O, w, h, d, 1.33, 1.66, { m: 32 });
    const front = sub.place([0, 0, d]);
    front.disk(panel, O, w - 0.32, h - 0.32, 0.662, 0.56, 0.821, { m: 24 });
    front.place([0, 25, 0.73]).lathe(
      caseInk,
      [
        [0.016, 18.35],
        [0.42, 17.43],
        [0.8, 16.81],
        [0.97, 15.31],
        [0.81, 13.56],
        [0.64, 11.65, 11.65, null, 0.884],
        [0.43, 10.48, 10.48, null, 0.41],
        [0.148, 9.21, 9.21, null, 0.13],
        [0.106, 0.041, 0.041, null, 0.14],
      ],
      { m: 44 }
    );
    front.disk(c.slot, [0, 25, 0.913], 9.43, 9.43, 0.141, 0.13, undefined, { m: 32 });
    mark(front, [0, -41, 0.874]);
    for (let q of sides)
      for (let j of sides) sub.puck(c.pvc, [q * 32, -h - 3.18, j * 29], Y, 3.59, 3.59, 4.66, 1.44, { m: 16 });
    const b = sub.at([0, -18, -d], mul(Z, -1), mul(X, -1));
    b.disk(c.line, O, 29.43, 24.99, 1.02, 0.91, 1.46, low);
    for (let q of sides) port(b, c, q * 11, 4, 4.41, 1.36);
    socket(b, c.metal, c.slot, c.steel, [0, -9, 1.05], Z, 6.22);
    const knob = s.at([0, -50.83, 51.61], Y);
    knob.disk(c.ink, O, 17.87, 17.87, 7.91, 1.91, undefined, { m: 36 });
    knob.disk(panel, [0, 0, 1.13], 18.14, 18.14, 6.89, 1.11, undefined, { m: 40 });
    knob.disk(c.ring, [0, 0, 7.81], 17.11, 17.11, 1.1, 0.82, undefined, { m: 40 });
    knob.disk(matte, [0, 0, 8.83], 16.46, 16.46, 0.41, 0.32, undefined, { m: 40 });
    knob.disk(c.light, [0, -18, 1], 0.52, 0.41, 3.41, 0.38, 0.39, tiny);
  }
  const w = set ? 19.31 : 32.04,
    h = set ? 38.63 : 67.52,
    d = set ? 13.86 : 17.26;
  for (let q of sides) {
    const yaw = -q * (set ? 0.206 : 0.159),
      a = set ? 0.073 : 0.197;
    const base = s.place(
      [q * (set ? 66.63 : 43.16), set ? -19.41 : 0, set ? 7.64 : 3.14],
      [cos(yaw), 0, sin(yaw)],
      Y
    );
    const g = base.place(O, X, [0, cos(a), -sin(a)]);
    g.disk(caseInk, O, w, h, d, set ? 3.63 : 2.76, set ? w - 1.04 : 5.22, { m: 40 });
    g.disk(c.line, [0, 0, d - 1.15], w - 0.43, h - 0.42, 1.796, 1.36, set ? w - 2 : 5.11, { m: 40 });
    const f = g.place([0, 0, d + 0.81]);
    f.disk(panel, O, w - 1.11, h - 1.1, 0.74, 0.68, set ? w - 2.01 : 4.9, { m: 44 });
    const t = f.place([0, 0, 0.76]);
    if (set) {
      t.disk(c.ring, [0, 17.92, 1], 15.79, 15.79, 1.26, 0.74, undefined, { m: 36 });
      cone(t.place([0, 0, 2.21]), c, 0, 17.92, 14.74, { cap: silver, cone: c.metal, ring: caseInk, center: 0.554 });
      mark(t, [0, -19.69, 0.07], pi / 2);
      base.disk(c.line, [0, -39.45, 0.74], 17.43, 1.43, 23.13, 1.14, 1.39, low);
      base.disk(caseInk, [0, -37.36, -1], 9.36, 2.86, 7.56, 1.04, 2.54, low);
    } else {
      for (let y of [34, -13]) {
        t.disk(c.ring, [0, y, 0.27], 22.51, 22.51, 0.76, 0.68, undefined, { m: 40 });
        cone(t.place([0, 0, 0.87]), c, 0, y, 21.51, { cap: c.pvc, cone: c.ink, ring: caseInk, center: 0.48 });
      }
      if (q > 0) {
        dial(t, c, [-1.72, -48.33, 0.41], 9.11, matte);
        t.disk(c.green, [0, -36.46, 0.25], 1.17, 1.17, 0.347, 0.286, undefined, sm);
        port(t, c, 15, -47, 2.54);
        t.disk(c.line, [-16.31, -47.41, 0.33], 3.41, 3.41, 0.66, 0.51, undefined, sm);
      } else mark(t, [0, -50, 0.22]);
      const lowY = -h - 3.01;
      const path = [
        [20.42, -8.88, -16.61],
        [21.33, lowY + 5.3, -42.88],
        [20.09, lowY + 1.2, -44.23],
        [16.31, lowY, -44.87],
        [-16.31, lowY, -44.87],
        [-20.09, lowY + 1.2, -44.23],
        [-21.33, lowY + 5.3, -42.88],
        [-20.42, -8.88, -16.61],
      ];
      base.sweep(caseInk, path, [1.77, 2.16, 0.91], { m: 12, cap: true, ref: X });
      base.disk(c.line, [0, lowY + 0.99, 14], 23, 2.62, 5.67, 1.17, 2.055, low);
    }
    const rear = g.at([0, 0, -d], mul(Z, -1), mul(X, -1));
    rear.disk(c.line, [0, -h * 0.266, 0.12], w * 0.32, 2.61, 0.76, 0.57, 0.74, sm);
    rear.disk(c.slot, [0, -h * 0.266, 0.91], w * 0.22, 1.32, 0.19, 0.16, 0.49, tiny);
  }
}
