import { X, Y, Z, O, tau, mul, plus, dot, curve, sin, cos, mix } from './loft.mjs';

import { sm, sides, socket } from './jewels.mjs';

function ui(s, main, top, light) {
  const r = s.mat('rubber', 1, 0.694),
    ink = s.mat('matte', main, 0.522, 3);
  const k = s.mat('matte', top, 0.835);
  return {
    line: r,
    hole: s.mat('velvet', '0A0A0D'),
    base: ink,
    face: s.mat('matte', main),
    cap: k,
    wall: s.mat('mesh', main, 0.784),
    edge: s.mat('metal', main, 0.998),
    rim: s.mat('metal', top),
    pin: s.mat('bright', 'B0AFB3'),
    lit: s.mat('print', light),
    wire: s.mat('metal', top, 0.667),
    wash: s.mat('print', (l) => mix(l[0], l[3], 0.552)),
    symbol: s.mat('print', 3),
  };
}
function bottom(s, c, y, d) {
  const p = s.at([0, y, -d], mul(Z, -1), mul(X, -1));
  socket(p, c.line, c.hole, c.pin, O, Z, 6.42);
  p.disk(c.line, [11, 0, 0.19], 1.34, 1.34, 0.56, 0.31, undefined, sm);
}
function controls(s, c, g, r, button = false, lit = false) {
  const k = button ? c.base : c.wire;
  for (let q of sides) g.bar(k, [q * 0.727 * r - 5.46, 0, 0.44], [q * 0.727 * r + 5.46, 0, 0.44], 0.82, sm);
  g.bar(k, [0.727 * r, -5.46, 0.44], [0.727 * r, 5.46, 0.44], 0.82, sm);
  g.line(
    k,
    [
      [0, r * 0.737, 0.46],
      [0, r * 0.623, 0.46],
      [-4.66, r * 0.687, 0.46],
      [4.66, r * 0.687, 0.46],
    ],
    0.61
  );
  g.torus(lit ? c.lit : k, [0, -r * 0.73, 0.47], Z, 3.71, 3.71, 0.83, { steps: 24, m: 8, ao: false });
  for (let q of sides) g.disk(c.hole, [q * r * 0.47, 0, 0.13], 0.983, 0.983, 0.29, 0.18, undefined, sm);
}
function speakerCap(s, c, t, w, mini) {
  const top = mini ? c.edge : c.rim;
  const pit = w * 0.406;
  t.lathe(
    top,
    [
      [-4.33, w - 1],
      [-3, w - 0.01],
      [-1.1, w],
      [-0.332, w - 0.3],
      [0, w - 1.61],
      [0, pit + 1.76],
      [0.07, pit + 1],
      [0, pit],
    ],
    { m: 64 }
  );
  t.lathe(
    c.cap,
    [
      [0, pit],
      [-1, pit - 0.36],
      [-3, pit - 3],
      [-4.26, pit - 7],
      [-4.81, 0.09],
    ],
    { m: 52 }
  );
  t.disk(c.wire, [0, 0, -4.56], 3.4, 3.4, 0.421, 0.33, undefined, sm);
  t.torus(c.wire, [3.7, 3.7, -4.36], Z, 1.77, 1.77, 0.54, { steps: 20, m: 8, ao: false });
  controls(s, c, t, w, mini, true);
}
// Slats run the full length of the speaker. Their feet follow the short
// lower neck and the light is recessed inside the cage, below the top disc.
export function sber(s, mini) {
  const ink = mini
    ? (_, i) => ['FEE439', '465775', '32333C', 'DBDBD9'][i]
    : (_, i) => ['282D38', 'F3F1EB', '475889', 'A9444A', '898E98'][i];
  const c = ui(s, ink, ink, (_, i) => ['3DFA73', 'BCFF96', '658EFE', 'FF983F', '9EDEFF'][i]);
  const g = s.at(O, Y);
  const glass = s.mat('glass', (_, i) => (i === 0 ? 'FFFCA2' : 'F7FBFE'));
  const core = s.mat('grille', ink, mini ? 0.86 : 0.724);
  const mantle = s.mat('metal', ink, 1.021, 9);

  const rows = mini
    ? [
        [-43, 54],
        [-38, 54.43],
        [-34, 56],
        [-29, 61.44],
        [-23, 66.86],
        [-15, 69.45],
        [-9, 70.14],
        [0, 70.7],
        [12, 71.43],
        [25, 72.47],
        [34, 73.15],
        [38, 73.29],
      ]
    : [
        [-79, 38.8],
        [-74, 39.21],
        [-68, 42.96],
        [-61, 47.2],
        [-55, 49.83],
        [-45, 51.39],
        [-32, 52.46],
        [-15, 52.64],
        [0, 52.7],
        [21, 52.6],
        [40, 52.2],
        [55, 51.1],
        [65, 49.66],
        [71, 47.5],
        [76, 44.05],
        [79, 40.58],
        [81, 37.1],
        [82, 33.5],
      ];
  const belly = rows.map(([y, w], i) => [y, w - 3.14, w - 3.14, null, 1, i * 3.47]);
  g.lathe(core, belly, { m: 72, tiles: 157 });
  const count = mini ? 42 : 40;
  for (let i = 0; i < count; i++) {
    const theta = (i * tau) / count;
    const axis = [cos(theta), sin(theta), 0],
      side = [-sin(theta), cos(theta), 0];
    const loops = rows.map(([y, w], j) => [
      plus(mul(axis, w), [0, 0, y]),
      mul(side, mini ? 3.268 : 1.54),
      mul(axis, mini ? 4.15 : 3.43),
      [0.77, 0.79],
    ]);
    g.loft(mini ? c.edge : mantle, loops, { m: 12 });
  }
  if (mini) {
    g.lathe(
      glass,
      [
        [-44, 56],
        [-39, 56.97],
        [-33, 61],
        [-28, 67.7],
        [-22, 71.12],
        [-14, 73.29],
        [-5, 74.48],
        [7, 75.21],
        [22, 76.16],
        [36, 77.06],
        [39, 76.61],
        [41, 75.67],
      ],
      { m: 72 }
    );
    g.disk(c.cap, [0, 0, -41.81], 57.94, 57.94, 4.03, 2.16, undefined, { m: 60 });
    g.disk(c.face, [0, 0, 36.18], 76.34, 76.34, 3.7, 2.17, undefined, { m: 60 });
    speakerCap(s, c, g.place([0, 0, 42.83]), 77.1, true);
    bottom(s, c, -32, 61);
  } else {
    g.lathe(
      c.lit,
      [
        [54, 48.29, 48.29, null, 0.146],
        [60, 47.77, 47.77, null, 0.247],
        [66, 46.74, 46.74, null, 0.64],
        [73, 43.77, 43.77, null, 0.974],
        [78, 39.91, 39.91, null, 1],
        [81.6, 34.68, 34.68, null, 0.78],
        [83.67, 31.01, 31.01, null, 0.42],
      ],
      { m: 64, ao: false }
    );
    g.disk(c.cap, [0, 0, -80.24], 42.6, 42.6, 6.21, 2.21, undefined, { m: 52 });
    g.disk(c.face, [0, 0, 82.92], 35.32, 35.32, 2.24, 1.63, undefined, { m: 52 });
    controls(s, c, g.place([0, 0, 85.06]), 35.11);
    bottom(s, c, -80, 42.56);
  }
}

function watch(s, c, centre, y, r, step, curvePower = 1) {
  const letters = ['010/110/010/010/111', '111/101/101/101/111', '111/001/111/001/111', '111/101/101/101/111'];
  const dim = c.wash;
  const dot = (x, z) => {
    let a = (x / r) * curvePower;
    let t = s.at(
      [(r * sin(a)) / curvePower, y + z, centre + (r * (cos(a) - 1)) / curvePower],
      [sin(a), 0, cos(a)],
      [cos(a), 0, -sin(a)]
    );
    t.disk(dim, O, step * 0.692, step * 0.654, 0.52, 0.32, step * 0.43, { m: 8, low: true, ao: false });
    t.disk(c.symbol, [0, 0, 0.44], step * 0.414, step * 0.41, 0.41, 0.36, step * 0.323, {
      m: 12,
      low: true,
      ao: false,
    });
  };
  letters.forEach((ch, i) =>
    ch.split('/').forEach((r, j) =>
      [...r].forEach((l, k) => {
        if (l === '1') dot((k + [-8, -4, 2, 6][i]) * step, (2 - j) * step);
      })
    )
  );
  for (let i of sides) dot(0, i * step);
}
export function hearth(s) {
  const c = ui(s, 0, '303133', 2);
  const f = s.mat('braid', 0, 0.959),
    panel = s.mat('matte', '282B2D');
  const g = s.at(O, Y);
  g.lathe(
    f,
    [
      [-43, 66.4, 60.07, 36, 1, 0],
      [-41, 68, 61.1, 36, 1, 1],
      [-31, 69, 62, 37, 1, 5],
      [-1, 71.61, 63.66, 38, 1, 17],
      [25, 73.81, 65.73, 39, 1, 28],
      [46, 75.27, 67.15, 39, 1, 36],
      [48, 75, 67.04, 39, 1, 37],
    ],
    { m: 64, tiles: 172 }
  );
  g.lathe(
    panel,
    [
      [-54, 0.01, 0.01, 0.01],
      [-54, 57, 51, 34],
      [-52, 61, 55, 34],
      [-44, 66.71, 60.46, 36],
      [-42, 66.71, 60.46, 36],
    ],
    { m: 60 }
  );
  g.lathe(
    panel,
    [
      [47.94, 75, 67, 39],
      [50.45, 74.67, 66.8, 39],
      [52, 73.6, 65.4, 39],
      [52.35, 72.11, 64.15, 39],
      [52.35, 60, 56, 36],
      [52.35, 36, 32, 26],
      [52.35, 27, 27, 27],
    ],
    { m: 56 }
  );
  const t = g.place([0, 0, 52.41]);
  t.lathe(
    c.cap,
    [
      [0, 27],
      [-0.62, 25.73],
      [-2.47, 21.91],
      [-4.6, 16.21],
      [-6, 0.04],
    ],
    { m: 56 }
  );
  t.torus(c.line, [0, 0, -5.67], Z, 3.46, 3.46, 0.81, { steps: 20, m: 8, ao: false });
  controls(s, c, t, 70.26, false, true);
  const face = s.place([0, 0, 63.96], X, [0, 1, 0.076], Z);
  watch(face, c, 0, 0.13, 104, 5.31, 0.077);
  bottom(s, c, -37, 61.4);
}

function miniFace(g, c) {
  const parts = [
    [0, 2, 1, 0],
    [1, 1, 0, 1],
    [1, -1, 0, 1],
    [0, -2, 1, 0],
    [-1, -1, 0, 1],
    [-1, 1, 0, 1],
    [0, 0, 1, 0],
  ];
  function pin(x, y, w, h) {
    const a = x / 89.7,
      r = 90.71 - 0.0032 * (y - 2) * (y - 2);
    const t = g.at([sin(a) * r, y, cos(a) * r], [sin(a), 0.0064 * y, cos(a)], [cos(a), 0, -sin(a)]);
    t.disk(c.wash, O, w * 1.09, h * 1.09, 0.445, 0.33, Math.min(w, h) * 0.83, sm);
    t.disk(c.symbol, [0, 0, 0.411], w * 0.89, h * 0.89, 0.37, 0.23, Math.min(w, h) * 0.866, sm);
  }
  for (let [x, digit] of [
    [-33, '12'],
    [-12, '012345'],
    [12, '01623'],
    [33, '012345'],
  ]) {
    for (let i of digit) {
      let [u, v, a, b] = parts[+i];
      pin(x + 6.29 * u - 3, -3 + 6.29 * v, 1.496 + 3.146 * a, 1.46 + 3.157 * b);
    }
  }
  for (let q of sides) pin(-3, -3 + 6.31 * q, 2.04, 2.04);
}
export function capsule(s, neo) {
  const c = ui(s, 0, 1, 2);
  const p = s.at(O, Y);
  if (neo) {
    const low = s.mat('metal', 0, 0.936);
    p.lathe(
      c.face,
      [
        [-28, 81.38],
        [-27, 81.56],
        [-22, 81.71],
        [0, 81.37],
        [22, 79.83],
        [40, 77.7],
        [52, 72.6],
        [58, 66.53],
        [61, 60.04],
        [63.36, 51.2],
        [63.91, 41.13],
        [64, 0.07],
      ],
      { m: 68 }
    );
    p.lathe(
      c.base,
      [
        [-66, 0.12],
        [-66, 47.34],
        [-64.44, 58.66],
        [-59, 64.42],
        [-45, 72.1],
        [-30, 77.36],
        [-27.7, 80.47],
      ],
      { m: 64 }
    );
    for (let j = 0; j < 80; j++) {
      let a = (j * tau) / 80;
      const n = [cos(a), sin(a), 0],
        v = [-sin(a), cos(a), 0];
      p.loft(
        low,
        [
          [-63.72, 56.7, 1],
          [-61.8, 61.7, 1.21],
          [-55.79, 68, 1.47],
          [-47.28, 72.4, 1.62],
          [-37.1, 75.71, 2.03],
          [-28.13, 76.99, 2.67],
        ].map(([y, r, t]) => [plus(mul(n, r), [0, 0, y]), mul(n, 4.51), mul(v, t), [0.31, 0.61]]),
        { m: 8, ao: false }
      );
    }
    p.lathe(
      c.face,
      [
        [-39, 79.1],
        [-32, 81.16],
        [-28.21, 81.47],
      ],
      { m: 60 }
    );
    const top = p.place([0, 0, 64.01]);
    controls(s, c, top, 57, false, false);
    for (let q of sides) {
      const a = 0.41 * q;
      const t = s.at([81.62 * sin(a), 11.5, 81.62 * cos(a)], [sin(a), 0.037, cos(a)], [cos(a), 0, -sin(a)]);
      for (let [x, y, h, w] of [
        [0, 6.4, 1.86, 4.7],
        [-6, 0, 4.61, 1.84],
        [6, 0, 4.61, 1.84],
      ]) {
        t.disk(c.wash, [x, y, 0.12], w + 0.91, h + 0.91, 0.94, 0.72, 1.84, sm);
        t.disk(c.symbol, [x, y, 1.12], w - 0.07, h - 0.07, 0.54, 0.51, 1.36, sm);
      }
    }
    s.disk(c.symbol, [0, 0.04, 81.57], 1.65, 1.65, 0.53, 0.51, undefined, sm);
    s.disk(c.hole, [0, 44.2, 76.28], 0.91, 0.94, 0.48, 0.43, undefined, sm);
    bottom(s, c, -3.43, 81.42);
  } else {
    const fabric = s.mat('braid', 0, 0.964);
    p.lathe(
      c.face,
      [
        [-43.6, 0.05],
        [-43.5, 45],
        [-43.29, 55.42],
        [-42, 61.73],
        [-40, 67.43],
        [-37, 72.416],
        [-32, 78.6],
        [-26.11, 83.62],
        [-20.17, 86],
        [-18.7, 86.89],
      ],
      { m: 68 }
    );
    const curve = [
      [-18.91, 86.86],
      [-16, 87.94],
      [-9.11, 89.41],
      [-2.13, 90.12],
      [3.36, 90.03],
      [8.38, 89.68],
      [15.53, 87.94],
      [22.83, 84.92],
      [30, 79.67],
      [34.25, 74.4],
      [37.74, 68.31],
      [40.7, 61.19],
      [42.03, 53.16],
      [42.41, 46.91],
    ];
    p.lathe(
      fabric,
      curve.map(([y, r], i) => [y, r, r, null, 1, i * 2.43]),
      { m: 72, tiles: 216 }
    );
    p.disk(c.lit, [0, 0, 42.85], 48.17, 48.17, 1.36, 1.19, undefined, { m: 60 });
    p.disk(c.face, [0, 0, 44.69], 46.89, 46.89, 1.63, 1.31, undefined, { m: 60 });
    for (let q of sides) p.disk(c.line, [q * 30, 0, 46.31], 1.09, 1.09, 0.58, 0.48, undefined, sm);
    miniFace(s, c);
    bottom(s, c, -24, 84.37);
  }
}
