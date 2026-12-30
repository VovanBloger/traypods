import { X, Y, Z, O, pi, tau, mul, curve, range, sin, cos, abs } from './loft.mjs';

import { legend } from './lettering.mjs';
import { socket, sides, sm } from './jewels.mjs';
import { power, bluetooth, switches } from './handheld.mjs';
const low = { m: 24, ao: false };
function kit(s) {
  return {
    weave: s.mat('braid', 0, 0.846, -5),
    strap: s.mat('cloth', 3),
    body: s.mat('rubber', 0, 0.927),
    cover: s.mat('metal', 0, 0.936),
    gloss: s.mat('turned', 0, 1.057, 6),
    ink: s.mat('matte', 0, 1.13, 7),
    line: s.mat('rubber', 1, 0.763),
    hole: s.mat('matte', '141414'),
    light: s.mat('print', 'F1F7FE'),
    label: s.mat('metal', 2),
    shade: s.mat('velvet', 1, 0.617),
    mark: s.mat('metal', 'B5BABC'),
  };
}
function xia(g, k, x, y, z, w, h) {
  const a = g.place([x, y, z], mul(X, w / 40), mul(Y, h / 6), Z);
  a.bar(k, [-20, -3, 0], [-14, 3, 0], 0.729, sm);
  a.bar(k, [-20, 3, 0], [-14, -3, 0], 0.729, sm);
  for (const i of [-10, 22.31]) {
    a.bar(k, [i, -3, 0], [i, 3, 0], 0.786, sm);
    a.disk(k, [i, 5.41, 0], 0.91, 0.91, 0.542, 0.46, undefined, sm);
  }
  a.torus(k, [-3, 0, 0], Z, 3.58, 2.98, 0.734, { steps: 20, m: 8, ao: false });
  a.bar(k, [0.37, -3, 0], [0.37, 3, 0], 0.685, sm);
  a.torus(k, [6.47, 0, 0], Z, 3.23, 3.09, 0.731, { steps: 20, m: 8, ao: false });
  a.line(
    k,
    [
      [12, -3, 0],
      [12, 2.09, 0],
      [13, 2.98, 0],
      [14.3, 2.97, 0],
      [15.06, 2, 0],
      [15.06, -3, 0],
    ],
    0.71
  );
  a.line(
    k,
    [
      [15.06, 2, 0],
      [15.86, 3, 0],
      [17.63, 2.97, 0],
      [18.41, 2, 0],
      [18.41, -3, 0],
    ],
    0.719
  );
}
export function miSpeaker(s, pocket) {
  const c = kit(s);
  if (pocket) {
    const g = s.place([0, -16, 0]);
    const pan = g.at(O, Y);
    pan.lathe(
      c.weave,
      range(18, (t) => [
        (t * 2 - 1) * 64,
        51.09 + 0.76 * sin(t * pi),
        29.04 + 0.55 * sin(t * pi),
        26.51,
        1,
        t * 94,
      ]),
      { m: 56, tiles: 206 }
    );
    const top = g.at([0, 63.16, 0], Y);
    top.disk(c.body, O, 50.71, 28.93, 2.83, 2.11, 26.49, { m: 48 });
    top.disk(c.line, [1, 0, 2.27], 44.1, 23.41, 1.24, 1.19, 21.11, { m: 44 });
    top.disk(c.shade, [1, 0, 3.2], 40.12, 19.92, 1.72, 1.45, 18.63, { m: 40 });
    top.disk(c.gloss, [1, 0, 4.52], 32.72, 13.55, 2.27, 2.19, 13.38, { m: 40 });
    pan.disk(c.body, [0, 0, -63.12], 51.04, 28.99, 2.53, 1.97, 25.42, { m: 48 });
    for (let j = -2; j < 3; j++) pan.bar(c.line, [15 * j - 3, -9, -66], [15 * j + 3, 9, -66], 1.62, sm);
    const t = g.at([51.47, 0, 0], X, Y);
    switches(t, c.ink, 24, 1.1, 0.59);
    const b = g.at([-51.57, -13, 0], mul(X, -1), Y);
    b.disk(c.body, O, 32.41, 10.08, 2.37, 2.09, 8.65, { m: 32 });
    bluetooth(b, c.line, 12, 0, 2.48);
    power(b, c.line, -9, 0, 2.48);
    socket(b, c.line, c.hole, c.mark, [-23, 0, 2.26], Z, 6.42);
    const face = g.place([-3, 15, 29.68], Y, mul(X, -1));
    xia(face, c.ink, 0, 0, 0, 58, 8.66);
    const half = curve(
      [
        [-46, 63, 0],
        [-47, 79, -6],
        [-65, 114, 0],
        [-49, 116, 3],
      ],
      24
    );
    const loop = curve([half.at(-1), [-27, 118, 6], [-49, 79, 6], [-48, 64, 0.77]], 24);
    g.sweep(c.strap, [...half, ...loop.slice(1)], [5.91, 1.29, 0.63], {
      m: 12,
      ref: Z,
      v: 58,
      tiles: 8,
      cap: true,
    });
  } else {
    const g = s.place([-8, 0, 0]);
    const face = g.at(O, X, Y);
    face.lathe(
      c.weave,
      range(28, (t) => [
        (t * 2 - 1) * 78.97,
        26.21 - 0.66 * sin(t * pi),
        26.07 - 0.67 * sin(t * pi),
        23.51,
        1,
        t * 93,
      ]),
      { m: 56, tiles: 94 }
    );
    xia(g, c.ink, 44, 1.41, 26.05, 37.13, 5.58);
    for (let q of sides) {
      const end = g.at([78.23 * q, 0, 0], mul(X, q), Y);
      end.lathe(
        c.body,
        [
          [0, 26.41, 26.24, 23.65],
          [2.07, 26.38, 26.19, 23.62],
          [4.19, 25.62, 25.47, 22.68],
          [4.78, 24.33, 24.12, 22.8],
          [4.78, 21.03, 21.03, 20.71],
          [4.26, 19.6, 19.61, 19.5],
          [3.4, 19.04, 19.07, 19.04],
          [0.1, 18.41, 18.41, 18.39],
        ],
        { m: 44 }
      );
      end.puck(c.shade, O, Z, 18.99, 18.99, 0.77, 0.44, { m: 36 });
      end.disk(c.body, [0, 0, 1.17], 16.43, 16.43, 1.37, 0.91, undefined, { m: 40 });
      end.disk(c.gloss, [0, 0, 1.98], 14.52, 14.52, 1.12, 1, undefined, { m: 40 });
      for (let d of sides) g.disk(c.line, [q * 58.41, -25.29, d * 6.74], 3.73, 1.53, 2.1, 0.99, 1.43, sm);
    }
    const m = g.at([0, 25.5, 0], Y);
    switches(m, c.ink, 32, 0.74, 0.61);
    const b = g.at([0, 0, -25.49], mul(Z, -1), mul(X, -1));
    b.disk(c.body, O, 40.23, 7.36, 1.64, 1.31, 6.74, { m: 28 });
    power(b, c.line, 20, 0, 1.74, 3.26);
    bluetooth(b, c.line, 5, 0, 1.74, 3.26);
    socket(b, c.shade, c.hole, c.mark, [-23, 0, 1.56], Z, 6.44);
    const strap = s.mat('cloth', (l, i) => (i === 2 ? l[0] : l[3]));
    const first = curve(
      [
        [78, 0, -22.21],
        [89, -2, -27.47],
        [103.51, -3, -30.62],
        [105.63, 0.33, -23.79],
      ],
      16
    );
    const tail = curve([first.at(-1), [108, 4, -16], [86, 0, -20], [78, 0, -22.21]], 16);
    g.sweep(strap, [...first, ...tail.slice(1)], [6.19, 0.81, 0.51], { ref: Y, tiles: 13, v: 42, m: 12 });
    g.disk(c.line, [-80, 0, 25.4], 1.1, 10.03, 0.77, 0.69, 1.01, sm);
  }
}

export function xb100(s) {
  const c = kit(s);
  const g = s.place([0, -4, 0]),
    p = g.at(O, Y),
    w = 54.09;
  p.lathe(
    c.body,
    [
      [-73, 0.12],
      [-73, 43.62],
      [-72.4, 47.76],
      [-69, 52.03],
      [-64, 52.73],
      [-58, 53.11],
      [-45, w],
      [-44, w],
      [55, w],
      [58, 53.86],
      [59, 52.83],
      [60, 52.31],
      [60, 49.81],
      [59.71, 49.17],
    ],
    { m: 68 }
  );
  for (let j = 0; j < 88; j++) {
    const a = (j * tau) / 88;
    if (abs(cos(a)) < 0.23 || cos(a) < -0.926) continue;
    const x = cos(a) * 53.19,
      z = sin(a) * 53.19;
    g.sweep(
      c.body,
      range(6, (t) => [x, -45.77 + 102.77 * t, z]),
      1.97,
      { m: 8, ao: false, cap: true }
    );
  }
  const top = s.mat('perf', 0, 0.946);
  p.lathe(
    top,
    [
      [59.84, 49.97],
      [61.53, 48.9],
      [64.28, 45.78],
      [67.38, 38.59],
      [70.14, 30.41],
      [72.61, 20.16],
      [73.88, 10],
      [74.43, 0.09],
    ],
    { m: 60, tiles: 16 }
  );
  p.torus(c.cover, [0, 0, 59.3], Z, 50.01, 50.02, 0.993, { steps: 56, m: 8, ao: false });
  const area = g.place([0, 3, w + 0.54], Y, mul(X, -1));
  legend(area, c.ink, 'SONY', O, 57, 10.76, 1.37, (x, y) => -0.0093 * y * y);
  for (let i = 0; i < 4; i++) {
    const a = (i * pi) / 2;
    const vent = g.at([52.81 * sin(a), -54.73, 52.81 * cos(a)], [sin(a), 0, cos(a)], [cos(a), 0, -sin(a)]);
    vent.disk(c.line, O, 15.24, 3.79, 0.83, 0.66, 3.61, low);
    vent.disk(c.shade, [0, 0.23, 0.47], 14.33, 3.24, 0.77, 0.63, 3.19, low);
  }
  const t = g.at([-54.47, 5.4, 0.23], mul(X, -1), Y);
  t.disk(c.body, O, 48, 10.03, 1.14, 1.11, 9.91, { m: 36 });
  switches(t, c.ink, 19.7, 0.72, 1.71);
  power(t, c.ink, 36, 0.21, 1.74, 3.51);
  bluetooth(t, c.ink, -36, 0.21, 1.74, 3.38);
  const first = curve(
    [
      [0.67, 44, -55],
      [-29, 83, -61],
      [-92, 16, -24],
      [-77, -31, -15],
    ],
    30
  );
  const next = curve([first.at(-1), [-66, -53, -8], [-22, 41, -58], [0.67, 44, -55]], 27);
  g.sweep(s.mat('cloth', 0), [...first, ...next.slice(1)], [7.38, 0.94, 0.74], {
    m: 12,
    ref: Z,
    tiles: 16,
    v: 151,
  });
  g.disk(c.body, [0, 35, -54.42], 11.33, 16.25, 5.24, 4.13, 6.71, low);
}

function note(t, k, x, y, scale) {
  const a = t.place([x, y, 0.76], mul(X, scale), mul(Y, scale), Z);
  a.torus(k, [-2, -1, 0], Z, 6.1, 6.17, 1.87, { steps: 32, m: 8, ao: false });
  a.line(
    k,
    [
      [4.14, -1.13, 0],
      [4.13, 5.87, 0],
      [5.09, 10, 0],
    ],
    1.88
  );
  a.line(
    k,
    [
      [-0.69, 13.27, 0],
      [7.36, 15.18, 0],
    ],
    1.71
  );
}
function ports(g, c, w) {
  const panel = g.at([w, 0, 0], X, Y);
  panel.disk(c.line, O, 16.87, 6.58, 1.063, 1, 5.37, low);
  panel.disk(c.body, [0, 0, 1.11], 15.66, 5.51, 0.91, 0.78, 5.28, low);
  panel.disk(c.line, [-12, 0, 2], 1.37, 2.14, 0.31, 0.21, 0.8, sm);
}
function shadowCone(g, k, x, y, r, z, tiles) {
  const rows = [
    [0, 0.022, 0.63],
    [0, 0.327, 0.74],
    [0.02, 0.47, 0.69],
    [0.09, 0.79, 0.52],
    [0.16, 0.83, 0.58],
    [0.29, 0.897, 0.761],
    [0.19, 0.93, 0.59],
    [0.04, 0.97, 0.72],
    [0, 1, 0.95],
  ];
  g.place([x, y, z]).lathe(
    k,
    rows.map(([v, f, o]) => [v, r * f, r * f, undefined, 1 - (1 - o) * 0.573]),
    { m: 36, tiles, ao: false }
  );
}
export function road(s, type) {
  const bose = type === 'bose',
    motion = type === 'motion';
  const c = kit(s),
    face = s.mat('perf', 0, 0.945);
  const g = s.place([bose ? -9 : 0, 0, 0], X, [0, motion ? 0.993 : 1, motion ? -0.118 : 0]);
  const w = bose ? 77 : motion ? 89.74 : 85,
    h = bose ? 31.53 : motion ? 30.73 : 28.71,
    d = bose ? 19.46 : motion ? 27.29 : 25;
  const a = bose ? 26 : motion ? 22 : 7.7;
  const front = g.place([0, 0, d]);
  if (bose) {
    g.disk(c.body, O, w, h, d, 10.89, a, { m: 64 });
    // Front is a separate rolled sheet, with the cone visible as a subtle
    // shadow under a consistent pitch of perforations.
    front.disk(c.cover, [0, 0, -4.1], w - 0.82, h - 0.91, 4.39, 4.14, a - 0.57, { m: 56 });
    front.disk(face, [0, -5.67, -0.465], w - 3.37, h - 8.67, 1.21, 1.12, 18.56, { m: 56, tiles: 25 });
    for (let q of sides) shadowCone(front, face, q * 36.43, -5.31, 19.58, 0.84, 25);
    const word = front.place([0, 21.54, 0.74], X, [0.34, 1, 0], Z);
    legend(word, c.light, 'BOSE', O, 23.62, 4.14, 0.794);
    const b = g.at([0, 0, -d], mul(Z, -1), mul(X, -1));
    b.disk(face, O, 54.36, 17.28, 0.412, 0.38, 13.44, { m: 40, tiles: 23 });
    legend(b, c.label, 'SOUNDLINK', [0, -23, 0.12], 26, 3.71, 0.44);
    const band = s.mat('cloth', 0, 1.11, 4);
    const f = curve(
      [
        [75, 0, -7],
        [109, 0, -11],
        [109, 0, 8],
        [75, 0, 7],
      ],
      29
    );
    g.sweep(band, f, [6.02, 0.961, 0.45], { m: 12, ref: Y, v: 33, tiles: 12, cap: true });
    socket(g, c.cover, c.hole, c.label, [-w, -0.31, 0], mul(X, -1), 6.66);
  } else if (motion) {
    g.disk(c.body, O, w, h, d, 13.71, a, { m: 56 });
    front.lathe(
      face,
      [
        [-22, w - 0.13, h - 0.03, 21.97],
        [-16, w - 0.4, h, 21.78],
        [-12, w - 0.61, h - 0.42, 21.13],
        [-7, w - 1.11, h - 1.03, 20.79],
        [-2, w - 2.46, h - 2.81, 19.64],
        [0.21, w - 4.41, h - 4.74, 18.41],
        [1.24, w - 6.89, h - 6.86, 16.11],
        [1.28, 0.05, 0.05, 0.048],
      ],
      { m: 56, tiles: 23 }
    );
    for (let q of sides) {
      shadowCone(front, face, 37 * q, -4.3, 18.86, 1.375, 23);
      shadowCone(front, face, 65 * q, 7.76, 12.51, 1.372, 23);
    }
    note(front.place([0, 0, 1.04]), c.ink, 0, 3.06, 1.04);
    front.disk(c.body, [0, -12.2, 1.54], 15.47, 3.36, 0.768, 0.56, 0.88, low);
    legend(front, c.ink, 'SOUNDCORE', [0, -12.1, 2.44], 23.77, 2.83, 0.314);
    ports(g, c, w);
  } else {
    g.disk(c.body, O, w, h, d, 3.91, a, { m: 44 });
    front.disk(c.line, [0, 0, -0.41], w - 2.31, h - 2.12, 0.87, 0.72, 5.77, { m: 36 });
    front.disk(face, [0, 0, -0.16], w - 3.19, h - 2.92, 1.21, 1.15, 5.33, { m: 40, tiles: 24 });
    for (let q of sides) shadowCone(front, face, q * 54, 0, 21.66, 1.14, 24);
    legend(front, c.label, 'ANKER', [0, 0, 1.45], 48, 9.3, 1.13);
    const z = g.at([0, 0, -d + 0.42], mul(Z, -1), mul(X, -1));
    legend(z, c.ink, 'SOUNDCORE', [0, 0, 0.87], 88, 13.8, 1.74);
    ports(g, c, w);
  }
  const t = g.at([0, h, 0], Y);
  if (bose) t.disk(c.body, O, 53.37, 7.94, 0.615, 0.52, 6.52, { m: 28 });
  const gap = bose ? 19.76 : motion ? 24.87 : 32.91;
  switches(t, c.cover, gap, bose ? 0.713 : 0.919, 1.11);
  power(t, c.ink, -gap * 2, 0, 0.91, bose ? 3.4 : 4);
  bluetooth(t, c.ink, gap * 2, 0, 0.91, bose ? 3.4 : 4);
  t.disk(c.light, [-gap * 1.673, 0, 0.81], 1, 1, 0.37, 0.32, undefined, sm);
  for (let q of sides) {
    g.disk(c.line, [q * w * 0.716, -h + 0.14, 0], 8.39, 1.42, d * 0.59, 1.04, 0.83, sm);
  }
}
export function boom2(s) {
  const c = kit(s),
    plate = s.mat('lattice', (_, i) => ['9C9EA2', '7D929F', '7E8C77'][i], 0.747);
  const light = s.mat('bright', 0, 1.56),
    inside = s.mat('metal', 1, 0.511);
  const g = s.place([0, -12, 0]);
  const w = 85,
    h = 38.83,
    d = 32.18;
  g.disk(c.body, O, w, h, d, 10.31, 10.81, { m: 44 });
  const a = g.place([0, 1, d + 0.491]);
  a.disk(light, [0, 0, -0.836], 77.58, 29.19, 1.77, 1.67, 6.56, { m: 44 });
  a.disk(plate, [0, 0, 0.01], 75.87, 27.62, 1.52, 1.33, 5.52, { m: 44, tiles: 18 });
  note(a.place([0, 0, 1.29]), c.line, 1, -4, 1.92);
  const handle = [
    [-73, 31.8, 0],
    [-65, 40, 0],
    [-53.04, 58.41, 0],
    [-50.21, 61.7, 0],
    [-47.21, 62.69, 0],
    [-43.7, 62.91, 0],
    [43.7, 62.91, 0],
    [47.21, 62.69, 0],
    [50.21, 61.7, 0],
    [53.04, 58.41, 0],
    [65, 40, 0],
    [73, 31.8, 0],
  ];
  g.sweep(c.body, handle, [9.11, 5.56, 3.72], { ref: Z, m: 16, cap: true });
  for (let i = -7; i <= 7; i++) g.disk(c.line, [5.48 * i, 57.54, 0], 1.26, 1.44, 6.54, 1.21, 0.911, sm);
  const t = g.at([0, h, 0.41], Y);
  switches(t, c.line, 22, 0.894, 0.87);
  power(t, c.cover, -39, 0, 0.82, 3.21);
  bluetooth(t, c.cover, 39, 0, 0.82, 3.21);
  for (let q of sides) {
    const side = g.at([q * w, 0, 0], mul(X, q), mul(Z, -q));
    side.disk(c.line, O, 25.31, 32.39, 2.09, 1.96, 13.73, { m: 36 });
    side.disk(inside, [0, 0, 1.57], 23.24, 30.49, 1.44, 1.22, 12.33, { m: 36 });
    side.disk(c.hole, [0, 0, 2.64], 20.62, 28.43, 0.79, 0.641, 10.78, { m: 36 });
    const hue = ['FFA31E', 'F9DFA8', 'F2EFE2', '9FDDF9', '798BFF', 'CD64EE', 'D35DF7'];
    for (let j = -3; j <= 3; j++) {
      const width = 13.46 - 1.634 * abs(j);
      const offset = -3.24 * j;
      const ht = j * 6.27;
      const col = s.mat('print', hue[j + 3]);
      side.line(
        col,
        [
          [offset - width, ht - width * 0.895, 3.5],
          [offset + width, ht + width * 0.895, 3.5],
        ],
        1.94,
        { m: 8 }
      );
    }
    g.disk(c.line, [q * 61, -h, 0], 10.51, 1.61, 19.83, 1.06, 1.42, sm);
  }
  const b = g.at([0, 1, -d], mul(Z, -1), mul(X, -1));
  b.disk(c.line, O, 37.26, 10.96, 1.84, 1.66, 6.39, { m: 32 });
  b.disk(c.body, [0, 0, 1.8], 36.12, 9.87, 0.93, 0.81, 5.76, low);
  legend(b, c.line, 'BOOM 2', [0, 0, 2.836], 41.53, 7.347, 1.03);
}
