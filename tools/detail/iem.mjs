import { X, Y, Z, O, mul, norm, plus, minus, cross, curve, sin, cos } from './loft.mjs';

import { sm, sides, sleeve } from './jewels.mjs';

// The asymmetrical faceplates on these wired monitors are described as
// transverse slices. The nozzle, socket and memory wire share that frame.
function twisted(g, c, path, twist) {
  const ring = { ref: X, m: 8, ao: false };
  for (let sign of sides) {
    const coil = path.map((p, i) => {
      const v = norm(minus(path[Math.min(i + 1, path.length - 1)], path[Math.max(0, i - 1)]));
      const a = i * twist;
      return plus(p, mul(norm(cross(v, Z)), sign * cos(a) * 0.939), [0, 0, sign * sin(a) * 0.931]);
    });
    g.sweep(sign === 1 ? c.foil : c.shell, coil, 1.086, ring);
  }
  g.sweep(c.clear, path, 2.21, { m: 12, ref: Z, ao: false });
}
function plate(b, k, c, pro) {
  const cross = pro
    ? [
        [-34, -18, 1, 2],
        [-33, -17, 5, 5],
        [-30, -14, 12, 8],
        [-27, -10, 18, 10],
        [-22, -8, 21, 10.5],
        [-17, -4, 24, 11],
        [-9, 1, 29, 11.4],
        [2, 2, 28, 11.7],
        [11, 2, 28, 11.9],
        [18, 3, 26, 11.7],
        [24, 5, 23, 11.45],
        [29, 8, 18, 11.1],
        [33, 10, 14, 10.7],
        [35, 13, 9, 10.2],
        [36.3, 14, 6, 9],
        [37, 15, 3, 7],
        [37.2, 15, 0.3, 4],
      ]
    : [
        [-37, -5, 0.2, 4],
        [-36.5, -5, 4, 7],
        [-34, -3, 10, 9],
        [-29, -2, 15, 10.5],
        [-24, 0, 19, 11.5],
        [-16, 1, 23, 11.8],
        [-8, 1, 25, 12],
        [1, 2, 26, 12],
        [13, 3, 26, 11.8],
        [19, 5, 25, 11.6],
        [24, 6, 23, 11.3],
        [28, 6, 19, 11],
        [31, 6, 14, 10.7],
        [33, 6, 10, 10.2],
        [34, 6, 5, 8],
        [34.3, 6, 0.2, 5],
      ];
  const slice = (x, y, h, front) => [
    [x, y, front - 4],
    [0, h, 0],
    [0, 0, 4],
    [0.132, 0.36],
  ];
  b.loft(
    c.joint,
    cross.map((a) => slice(...a)),
    { m: 32 }
  );
  b.loft(
    k,
    cross.map(([x, y, h, d]) => slice(x * 0.973, y, h * 0.96, d + 1.716)),
    { m: 36 }
  );
  if (pro) {
    for (const pts of [
      [
        [-21, 14],
        [-1, 19],
        [21, -17],
      ],
      [
        [-3, 9],
        [0, -10],
        [19, -13],
      ],
      [
        [-29, -7],
        [-16, -6],
        [-14, -19],
      ],
    ]) {
      const z = (x) => 13.76 - 0.00194 * x * x;
      b.line(
        c.joint,
        pts.map(([x, y]) => [x, y, z(x)]),
        1.81,
        { m: 12 }
      );
      b.line(
        c.foil,
        pts.map(([x, y]) => [x, y + 0.914, z(x) + 0.95]),
        0.476,
        { m: 8, ao: false }
      );
    }
    b.disk(c.gold, [-23, -17, 12.53], 2.74, 2.74, 0.79, 0.73, undefined, { m: 20 });
    b.bar(c.joint, [-24, -17, 13.35], [-22, -17, 13.35], 0.32);
    b.disk(c.joint, [-21, -11, 12.65], 0.98, 0.98, 0.21, 0.16, undefined, sm);
  } else {
    for (const [x, y, f] of [
      [-20, 10, 1],
      [-6, 5, 1.6],
      [-11, 2, 0.69],
      [-1, -6, 0.73],
    ]) {
      b.sweep(
        c.gold,
        [
          [-24.8, -9, 13.23],
          [-19.1, -5, 13.57],
          [x, y, 13.97],
        ],
        (t) => [0.12 + f * (1 - t), 0.52],
        { m: 8, ao: false }
      );
    }
  }
}
export function monitor(s, pro) {
  const blue = (_, i) => ['1B84D0', '3E4044', 'B38C57'][i];
  const paint = pro ? s.mat('bright', blue) : s.mat('metal', '272A31');
  const c = {
    shell: s.mat('matte', '7F8288'),
    foil: s.mat('bright', 'F1F0EF'),
    clear: s.mat('glass', 'E1EBF2'),
    rubber: s.mat('rubber', '27282D'),
    tip: s.mat('rubber', '1B1C21'),
    gold: s.mat('bright', 'E1BB6D'),
    body: s.mat('gloss', '26262B'),
    mesh: s.mat('perf', 'C4BFBA'),
    joint: s.mat('metal', '17181C'),
  };
  for (let q of sides) {
    const angle = pro ? 0.39 : 0.265;
    const bias = pro ? -0.116 : 0.146;
    const g = s
      .place([q * 43, q * 6.5 - 11.1, 0], [q * cos(angle), 0, sin(angle)], Y, [q * -sin(angle), 0, cos(angle)])
      .place(O, [cos(bias), sin(bias), 0], [-sin(bias), cos(bias), 0]);
    const b = g.place([0, 1, 0]);
    b.ball(c.body, [2, 0, -6.12], 31.8, 25.56, 16.26, { m: 44, steps: 14 });
    b.ball(c.body, [-11, 0, -10.21], 21.63, 19.87, 16.14, { m: 40, steps: 12 });
    if (pro) {
      b.ball(c.clear, [-1, -1, -8.26], 34.06, 25.74, 18.61, { m: 40, steps: 14 });
      b.puck(c.foil, [-8, 0, -22.962], Z, 14, 14, 2.63, 1.34, { m: 32 });
      b.puck(c.joint, [-8, 0, -25.3], Z, 11.39, 11.39, 0.81, 0.66, { m: 32 });
      b.torus(c.gold, [-8, 0, -26.08], Z, 8.3, 8.3, 0.83, { steps: 32, m: 8 });
    }
    plate(b, paint, c, pro);
    const t = b.at([-19, 0.3, -17], [-0.664, 0.29, -0.867], Y);
    t.lathe(
      c.body,
      [
        [-13, 16.43],
        [-4, 15.33],
        [0, 13.68],
        [3, 12.01],
        [6, 10.75],
        [7, 10.43],
      ],
      { m: 36 }
    );
    t.disk(c.gold, [0, 0, 12.8], 10.11, 10.11, 6.17, 0.72, undefined, { m: 36 });
    t.disk(c.joint, [0, 0, 11.3], 10.26, 10.26, 0.67, 0.32, undefined, sm);
    if (pro || q > 0) sleeve(t.place([0, 0, 10.43]), c.tip, c.gold, c.mesh, 1.13);
    else {
      t.disk(c.gold, [0, 0, 18.34], 11.79, 11.79, 2.23, 1.12, undefined, { m: 36 });
      t.disk(c.mesh, [0, 0, 20.63], 8.98, 8.98, 0.28, 0.23, undefined, { m: 32, tiles: 16 });
    }
    const face = b.at([-13.3, 18.51, -1], [-0.223, 0.967, -0.1], X);
    face.disk(c.body, [0, 0, 3.45], 9.98, 5.786, 6.58, 1.31, 2.34, { m: 24 });
    for (let j of sides) face.puck(c.gold, [j * 3.91, 0.37, 14.9], Z, 1.47, 1.47, 6.86, 0.64, sm);
    face.disk(c.clear, [0, 0, 16.3], 8.65, 4.92, 8.74, 2.12, 2.32, { m: 24 });
    face.disk(c.foil, [0, 0, 17.31], 6.87, 3.19, 6.33, 1.93, 1.86, { m: 24 });
    face.disk(c.shell, [0, 0, 25.89], 3.34, 3.23, 4.73, 0.98, 2.57, { m: 20 });
    face.disk(c.clear, [0, 0, 25.44], 4.23, 3.8, 5.7, 1.45, 3.76, sm);
    const f = plus([-13.3, 19.51, -1], mul(norm([-0.223, 0.967, -0.1]), 23));
    const hook = curve([f, plus(f, [-4, 36, -7]), [51, 86, -21], [50, 18, -17]], 42);
    const tail = curve([hook.at(-1), [50, -25, -13], [33, -41, -8], [-6, -68, -6]], 36);
    twisted(g, c, [...hook, ...tail.slice(1)], pro ? 0.891 : 0.674);
    g.sweep(c.clear, hook, 2.93, { m: 12, ao: false });
  }
}
