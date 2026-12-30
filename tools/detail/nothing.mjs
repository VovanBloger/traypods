import { X, Y, Z, O, pi, mul, norm, plus, dot, sin, cos } from './loft.mjs';

// Ear (a). Separate mouldings for the transparent box, the bright tray,
// the silicone sleeves and the flex assemblies inside both clear stems.
export function nothing(s) {
  const gray =
    (...c) =>
    (l, i) =>
      c[i];
  const shell = s.mat('gloss', gray('FFCE02', '2C2C2F', 'F4F4F6'));
  const lip = s.mat('matte', gray('F5BC00', '212124', 'E4E4E8'));
  const pad = s.mat('rubber', gray('F4BE0C', '2F3036', 'E7E6E7'));
  const body = s.mat('gloss', gray('121215', '101014', 'D3D4D5'));
  const gasket = s.mat('matte', gray('7B4400', '161318', '9D9A97'));
  const front = s.mat('metal', '69666A'),
    wire = s.mat('bright', 'A8ABB0');
  const glint = s.mat('bright', 'D4D9DC'),
    seam = s.mat('metal', '737070');
  const glass = s.mat('glass', 'DFE6EF'),
    smoke = s.mat('glass', 'A2ABB6');
  const black = s.mat('gloss', '0E0E13'),
    red = s.mat('print', 'F8292B'),
    white = s.mat('print', 'FCFFFF');
  const amber = s.mat('bright', 'E6B360');
  const inner = s.mat('metal', '242327');
  const etch = s.mat('metal', '8F9096');
  const edge = s.mat('bright', 'DBDEE3');
  const g = s.place([0, -43, 12], X, [0, 0, -1], Y);
  const hi = { m: 52 },
    low = { m: 16, low: true, ao: false },
    clr = { m: 36, ao: false };
  g.lathe(
    glass,
    [
      [-27, 0.1, 0.1, 0.09],
      [-27, 58, 44, 12],
      [-26, 68, 51, 16],
      [-24, 73, 55, 20],
      [-17, 76, 57, 21],
      [-5, 77, 57, 20],
      [0.1, 77, 57, 19],
      [1, 76.5, 56.5, 19],
      [1, 74, 54, 18],
      [0.2, 73, 54, 17],
    ],
    hi
  );
  g.lathe(
    smoke,
    [
      [-10, 76.6, 56.8, 20],
      [-3, 77.3, 57.3, 20],
      [-2, 77.1, 57.2, 20],
      [-2, 74, 53, 21],
    ],
    hi
  );
  g.lathe(
    lip,
    [
      [-25, 0.2, 0.2, 0.17],
      [-25, 46, 35, 27],
      [-24, 55, 42, 32],
      [-20, 61, 46, 31],
      [-16, 65, 49, 32],
      [-7, 69, 51, 32],
      [-6, 70, 52, 32],
    ],
    hi
  );
  g.lathe(
    shell,
    [
      [-6.1, 70, 52, 32],
      [-5.8, 70.5, 52.5, 32],
      [-2, 70.5, 52.5, 31],
      [-0.5, 70, 52, 31],
      [0, 69, 51, 30],
      [0, 66, 48, 27],
      [0, 0.1, 0.1, 0.09],
    ],
    hi
  );
  g.disk(smoke, [0, -55.5, -3], 21, 1.7, 2.3, 1, 1.2, clr);
  g.disk(seam, [0, 53, -14], 10, 1.9, 3.6, 0.8, 1.7, low);
  g.disk(black, [0, 55, -14], 8.3, 0.65, 2.6, 0.5, 0.7, low);
  g.disk(front, [0, 49, 0.5], 25, 5.6, 4.8, 1.2, 1, low);
  g.puck(wire, [0, 51, 5], X, 3.6, 3.6, 25, 0.7, { m: 20 });
  for (const d of [-1, 1]) g.puck(seam, [d * 18, 51, 5], X, 4, 4, 0.8, 0.25, low);
  const a = 1.1;
  const lid = g.place([0, 51, 5], X, [0, cos(a), sin(a)]).place([0, 52, 0]);
  lid.lathe(
    glass,
    [
      [-3, 76, 54.5, 19],
      [0.2, 76.5, 55, 19],
      [1.5, 76.1, 54.8, 18.8],
      [1.9, 75.2, 54, 18.5],
      [1.9, 72, 51, 17],
      [1.9, 63, 42, 14],
      [1.9, 48, 34, 11],
      [1.9, 35, 22, 8],
      [1.9, 22, 13, 6],
      [1.9, 10, 5, 2],
      [1.9, 0.1, 0.1, 0.09],
    ],
    hi
  );
  lid.lathe(
    edge,
    [
      [-5, 74.2, 53.5, 16],
      [-4.2, 74.5, 53.9, 16],
    ],
    { ...hi, ao: false }
  );
  lid.lathe(
    front,
    [
      [-10, 70.8, 52.3, 26],
      [-8.8, 71.6, 52.7, 24],
    ],
    { ...hi, ao: false }
  );
  lid.lathe(
    glint,
    [
      [-15.1, 69.2, 50, 30],
      [-14.1, 69.4, 50.6, 29],
    ],
    { ...hi, ao: false }
  );
  lid.lathe(
    etch,
    [
      [1.8, 71.5, 51, 18],
      [1.8, 71.1, 50.6, 17.7],
    ],
    { ...hi, ao: false }
  );
  for (const sign of [-1, 1])
    lid.torus(etch, [sign * 10, -6, -0.76], Z, 5.9, 5.9, 0.21, { steps: 24, m: 8, ao: false });
  const letters = [
    '11111/01000/00100/00010/11111',
    '01110/10001/10001/01110',
    '10000/10000/11111/10000/10000',
    '11111/00100/00100/11111',
    '11111',
    '11111/01000/00100/00010/11111',
    '01110/10001/10101/10110',
  ];
  let l = 0;
  for (const letter of letters) {
    for (const col of letter.split('/')) {
      for (let i = 0; i < 5; i++)
        if (col[i] === '1') {
          const p = [-36 - i * 0.96, 17 - l, -2];
          lid.bar(etch, p, plus(p, [0.1, 0.05, 0.09]), 0.34, { ao: false });
        }
      l += 0.98;
    }
    l += 1.3;
  }
  lid.lathe(
    glass,
    [
      [-3, 75.7, 54.5, 18],
      [-5, 74, 53.4, 16],
      [-10, 71, 52, 26],
      [-15, 69, 50, 30],
      [-17, 67, 48, 31],
      [-17.4, 65, 46, 30],
      [-17.5, 0.1, 0.1, 0.095],
    ],
    hi
  );
  // The stepped rim catches the light even on a very dark card.
  lid.lathe(
    smoke,
    [
      [-14, 69.6, 50.5, 31],
      [-12, 70.2, 51.2, 31],
      [-11, 69, 50, 29],
      [-10, 68.3, 49, 30],
      [-6, 68, 49, 30],
    ],
    hi
  );
  lid.lathe(
    glint,
    [
      [-13, 69.3, 50.4, 31],
      [-12.6, 69.7, 50.8, 31],
      [-12.3, 69.8, 50.9, 31],
    ],
    { ...hi, ao: false }
  );
  lid.lathe(
    seam,
    [
      [0.8, 76, 54.6, 18],
      [1.25, 76, 54.6, 18],
    ],
    { ...hi, ao: false }
  );
  lid.disk(front, [0, -49, -2], 13, 4.2, 2.2, 0.4, 1, low);
  lid.disk(wire, [0, -49, 0], 12, 4.2, 0.6, 0.21, 1, low);
  for (const d of [-1, 1]) {
    lid.ball(glass, [d * 10, -6, -2], 6.4, 6.4, 2.9, { m: 20 });
    lid.torus(glass, [d * 10, -6, -0.76], Z, 5.9, 5.9, 0.66, { steps: 22, m: 8 });
  }
  // The Bluetooth button and a pin LED sit below each cavity.
  g.disk(gasket, [49, -29, 0.25], 6.9, 6.9, 0.32, 0.14, undefined, low);
  g.disk(lip, [49, -29, 0.52], 6.55, 6.55, 0.5, 0.32, undefined, { m: 24 });
  g.disk(white, [-49, -29, 0.45], 1.05, 1.05, 0.4, 0.22, undefined, low);
  for (const d of [-1, 1]) {
    const p = [41 * d, 14, 0.1];
    g.place(p).lathe(
      gasket,
      [
        [0, 24, 20.1],
        [0.8, 23.9, 20],
        [1.2, 22.4, 19, null, 0.53],
        [0.8, 20, 17, null, 0.31],
        [0.7, 0.03, 0.03, null, 0.53],
      ],
      { m: 36 }
    );
    g.disk(shell, [23 * d, -11, 4], 6.1, 18, 7, 2, 4, { m: 20 });
    g.disk(gasket, [d * 11, -6, 0.6], 6.8, 26, 1, 0.6, 6.5, low);
    const n = norm([d, -0.44, 0.035]);
    const b = g.at([34 * d, 16, 9], n, Y);
    b.lathe(
      body,
      [
        [-24, 0.1],
        [-23, 6],
        [-18, 9],
        [-12, 13],
        [-9, 15.6],
        [-8, 16],
        [-6, 16],
      ],
      { m: 36 }
    );
    b.lathe(
      shell,
      [
        [-7, 16],
        [-6.3, 16.5],
        [-4.5, 17],
        [-1, 17.4],
        [2.2, 17.3],
        [6.2, 16.3],
        [10, 14.2],
        [13, 11.5],
        [15, 8.1],
        [16, 5],
        [16.2, 0.1],
      ],
      { m: 44 }
    );
    b.lathe(
      gasket,
      [
        [12.7, 11.7],
        [13.5, 11.3],
        [15.4, 9],
        [16, 8],
      ],
      { m: 28 }
    );
    b.lathe(
      pad,
      [
        [14.1, 9],
        [13.6, 12],
        [14, 13.2],
        [15.6, 13.6],
        [19, 13.2],
        [22.5, 11.7],
        [25.3, 8.6],
        [26, 6.5],
        [25.6, 4.9],
        [22, 4.6, 4.6, null, 0.45],
      ],
      { m: 32 }
    );
    b.disk(black, [0, 0, 22], 4.6, 4.6, 1, 0.5, undefined, low);
    const hub = g.place([d * 12, 18, 11]);
    hub.disk(black, O, 8.5, 8.5, 7, 3, 7, { m: 28 });
    hub.disk(front, [0, 0, 7.1], 6, 6, 0.67, 0.31, undefined, low);
    hub.disk(black, [0, 0, 7.7], 5.4, 5.4, 0.55, 0.26, undefined, low);
    hub.disk(d === 1 ? red : white, [-d * 2.1, 0.4, 8.4], 2.15, 2.15, 0.43, 0.21, undefined, { m: 24, ao: false });
    const stem = g.place([d * 11, -8, 10]);
    stem.disk(body, O, 5.45, 21.6, 4.6, 1.8, 4.4, { m: 24 });
    stem.disk(black, [0, 0, 3.8], 4.6, 20, 1.1, 0.7, 2.4, low);
    stem.disk(smoke, [0, 0.9, 0.1], 6.8, 24.2, 5.9, 3.8, 6.4, clr);
    stem.disk(glass, [0, 1.5, 5.7], 6.2, 22.7, 1.24, 1, 4.8, clr);
    stem.disk(inner, [d, 0, 5.12], 2.9, 13.7, 0.41, 0.36, 0.86, low);
    stem.disk(black, [d, -1, 5.6], 2.7, 10.3, 0.33, 0.2, 0.39, low);
    stem.disk(inner, [d, -1, 5.9], 2.35, 9.6, 0.25, 0.1, 0.27, low);
    stem.disk(body, [d, 13, 5.35], 2.7, 4.1, 0.4, 0.24, 0.55, low);
    for (let j = 0; j < 2; j++) stem.disk(amber, [d * 4, 1 + j * 11, 5.62], 0.68, 1.57, 0.38, 0.24, 0.38, low);
    stem.bar(wire, [-3.3 * d, -16.1, 5.45], [-3.3 * d, 15, 5.45], 0.31, { ao: false });
    stem.bar(black, [-5 * d, -13, 4.22], [-5 * d, 10, 4.22], 0.52, { ao: false });
    stem.disk(black, [0, -17.8, 5], 3.33, 3.33, 0.96, 0.45, undefined, low);
    stem.disk(front, [0, -17.8, 5.8], 1.65, 1.65, 0.33, 0.28, undefined, low);
    stem.disk(black, [0, -17.8, 6.1], 1.11, 1.11, 0.32, 0.2, undefined, low);
    for (const n of [-1, 1]) stem.puck(amber, [n * 2.49, -21.1, 1], Y, 1.6, 1.6, 0.78, 0.2, low);
  }
}

import { casePaint, clamshell, recess, sm, sleeve, sides, socket } from './jewels.mjs';
import { legend } from './lettering.mjs';

// CMF Buds Pro 2. The sockets and stems run diagonally across the tray.
export function cmf(s) {
  const hue = (_, i) => ['FB511E', '2A2929', 'DAD9D5', '354D82'][i];
  const knob = s.mat('metal', (_, i) => ['E74B23', '909096', 'B7B9BD', '888B9B'][i]);
  const c = casePaint(s, 'matte', hue);
  const stem = s.mat('rubber', hue, 0.997),
    coat = s.mat('gloss', hue, 0.98);
  const ear = s.mat('rubber', hue, 0.91);
  const mark = s.mat('metal', hue, 0.67, 73);
  const g = s.place([0, -41, 10]);
  const { plate, lid } = clamshell(g, c, {
    w: 73,
    d: 66,
    h: 33,
    r: 23,
    style: 'purse',
    theta: 1.17,
    cap: 15,
    usb: false,
  });
  const lock = lid.at([-42, 30, -13.8], mul(Z, -1), X);
  lock.disk(c.edge, [0, 0, -0.4], 19.6, 19.6, 7.1, 1.3, undefined, { m: 44 });
  lock.disk(knob, [0, 0, 1.82], 18.8, 18.8, 7.2, 1.5, undefined, { m: 52 });
  lock.disk(c.guide, [0, 0, 8.7], 17.5, 17.5, 0.4, 0.37, undefined, { m: 52 });
  lock.disk(knob, [0, 0, 9.1], 17.16, 17.16, 0.29, 0.2, undefined, { m: 48 });
  for (let j = 0; j < 28; j++) {
    const a = (j * pi) / 14,
      p = [18.85 * cos(a), 18.85 * sin(a), 0];
    lock.bar(c.rim, p, plus(p, [0, 0, 7]), 0.29, { ao: false });
  }
  lock.disk(mark, [0, 14, 9.54], 1.49, 1.49, 0.49, 0.31, undefined, sm);
  lid.disk(c.tray, [-42, 30, 1.1], 20.9, 21.2, 5.49, 2.24, 9.3, { m: 28 });
  const wall = plate.place([0, 0, 1]);
  wall.disk(c.etch, [47, -40, 0.39], 8.3, 8.3, 0.38, 0.32, undefined, { m: 24 });
  wall.disk(c.tray, [47, -40, 0.77], 7.92, 7.92, 0.36, 0.28, undefined, { m: 24 });
  const name = wall.place([-27, 20, 0], [0.707, -0.707, 0], [0.707, 0.707, 0]);
  legend(name, mark, 'CMF', O, 19.1, 4, 0.53);
  g.disk(c.etch, [2, -12.5, 66], 2.29, 2.29, 0.62, 0.39, undefined, sm);
  g.disk(c.light, [2, -12.5, 66.49], 1.42, 1.42, 0.48, 0.26, undefined, sm);
  socket(g, c.edge, c.dark, c.guide, [73, -12, -19], X, 8.8);
  for (const d of sides) {
    const x = d === 1 ? 26 : -32,
      y = d === 1 ? 29 : -19;
    const a = wall.place([x, y, 0.1], [0.7071, -0.7071, 0], [0.7071, 0.7071, 0]);
    recess(a, c.edge, 0, 0, 22, 21, null, 0.36, 0.32);
    const tip = a.at([0, 14 * d, 6], [0, d, -0.18], X);
    sleeve(tip, ear, c.edge, c.dark, 0.962);
    a.ball(coat, [0, 0, 9.1], 20, 19.6, 16.8, { m: 40, steps: 16 });
    a.disk(c.edge, [23, -6 * d, 0.46], 28, 9.06, 0.81, 0.4, 8.88, { m: 24 });
    a.disk(stem, [21, -7 * d, 19.3], 32, 8.4, 7.66, 3.61, 8.35, { m: 32 });
    a.disk(c.edge, [1, -7 * d, 26.8], 4.76, 4.76, 0.41, 0.31, undefined, sm);
    a.disk(c.rim, [1, -7 * d, 27.12], 4.19, 4.19, 0.3, 0.26, undefined, sm);
    a.disk(c.dark, [48.54, -7 * d, 26.7], 1.28, 1.29, 0.52, 0.41, undefined, sm);
    legend(a, mark, 'CMF', [34, -7 * d, 27.08], 12.5, 3.92, 0.42);
  }
}

// The cylindrical Ear (stick) is turned diagonally to display the rotary
// red end, exposed charging bay and opposing stems at menu size.
export function stick(s) {
  const white = s.mat('matte', 'F0EFED'),
    gloss = s.mat('gloss', 'FAFAFA'),
    rubber = s.mat('rubber', 'CECBC7');
  const red = s.mat('gloss', 'DD1420'),
    led = s.mat('print', 'FE232D');
  const clear = s.mat('glass', 'E5E7ED'),
    ice = s.mat('glass', 'CACBD0');
  const rim = s.mat('bright', '9EA1AA'),
    frame = s.mat('metal', 'D5D6D8');
  const body = s.mat('gloss', '15141B'),
    board = s.mat('matte', '252328'),
    hole = s.mat('matte', '070707');
  const dot = s.mat('print', 'FEFEFE');
  const a = 0.74;
  const g = s.place(O, [cos(a), sin(a), 0], [-sin(a), cos(a), 0]);
  const c = g.at(O, X, Y);
  c.lathe(
    clear,
    [
      [-101, 0.07],
      [-101, 28],
      [-100.7, 29.2],
      [-100, 30.8],
      [-99, 31.1],
      [-90, 31.2],
      [-77.4, 31.24],
      [-77, 31.2],
      [-68, 31.17],
      [0, 31.17],
      [60, 31.17],
      [90, 31.17],
      [98, 31.17],
      [99.73, 30.26],
      [100.4, 29.4],
      [100.8, 0.09],
    ],
    { m: 64 }
  );
  for (let x of [-100, -78.2, -75.8, 98.9]) {
    c.torus(ice, [0, 0, x], Z, 30.19, 30.19, 1.24, { steps: 48, m: 12 });
    c.torus(rim, [0, 0, x - 0.32], Z, 30.41, 30.41, 0.41, { steps: 48, m: 8, ao: false });
  }
  c.loft(
    white,
    [
      [-74.5, 0, 0.02, 0.02],
      [-74.5, 0, 26, 26],
      [-74.1, 0, 27.6, 27.6],
      [-73, 0, 28, 28],
      [-69, 0, 28, 28],
      [-66, -1.4, 28, 26.5],
      [-61, -3.5, 28, 24.5],
      [-53, -4, 28, 24],
      [72, -4, 28, 24],
      [81, -3.6, 28, 24.4],
      [86, -1.7, 28, 26.3],
      [90, 0, 28, 28],
      [94, 0, 28, 28],
      [96, 0, 27.6, 27.6],
      [96, 0, 0.02, 0.02],
    ].map(([x, z, w, h]) => [
      [0, z, x],
      [w, 0, 0],
      [0, h, 0],
    ]),
    { m: 48 }
  );
  c.disk(rubber, [0, 0, -78.1], 27.8, 27.8, 1.86, 0.32, undefined, { m: 48 });
  c.disk(red, [0, 0, -93], 25, 25, 5.75, 1.41, undefined, { m: 48 });
  c.disk(gloss, [0, 0, -80.4], 24.7, 24.7, 2.56, 0.96, undefined, { m: 40 });
  c.disk(gloss, [0, 0, 97], 27.4, 27.4, 1.39, 0.56, undefined, { m: 48 });
  c.disk(white, [0, 0, 98.11], 26, 26, 0.62, 0.36, undefined, { m: 48 });
  c.disk(frame, [0, 0, -98.87], 20.5, 20.5, 0.57, 0.51, undefined, { m: 40 });
  socket(g, rim, hole, frame, [-99.57, -1, 0], mul(X, -1), 11);
  c.disk(white, [-5.1, 0, -88], 15, 21, 6, 2.7, 8, { m: 32 });
  c.disk(red, [8, 10, -90], 14, 16, 7.8, 2.96, 6.4, { m: 32 });
  c.disk(rim, [-17, 7, -89.16], 6.5, 7.1, 8.39, 1.89, 4.7, { m: 28 });
  const pan = g.place([10, 0, 0]);
  // The flat cut-away in the barrel has a raised polished lip.
  pan.disk(rubber, [0, 0, 16.6], 72.81, 22.56, 4.21, 2.46, 24.8, { m: 44 });
  pan.disk(white, [0, 0, 20.4], 70.7, 21.41, 1.6, 0.92, 24.1, { m: 44 });
  for (const d of sides) {
    const b = pan.place([d * 24, 0, 22.1], mul(X, d), mul(Y, d));
    b.disk(rubber, [0, 0, -1], 18, 18.3, 3, 0.8, 15.37, { m: 24 });
    b.disk(hole, [0, 0, 1.9], 15.8, 15.3, 0.89, 0.59, 12.8, { m: 24 });
    b.disk(gloss, [0, 0, 2.4], 13.23, 13.88, 2.21, 1.53, 12.6, { m: 32 });
    b.disk(body, [0, 0, 4.7], 11.5, 12.1, 2.5, 1.17, 9.11, { m: 24 });
    b.disk(ice, [18, 0, 4.88], 26.4, 7.54, 3.75, 2.6, 7.25, { m: 24 });
    b.disk(frame, [18, 0, 5.7], 25.45, 6.56, 1.41, 0.96, 6.36, { m: 24 });
    b.disk(board, [18, 0, 6.83], 24.52, 5.73, 0.93, 0.72, 5.41, { m: 24 });
    b.disk(d === -1 ? led : dot, [0.01, 0, 7.71], 2.4, 2.41, 0.72, 0.39, undefined, sm);
    b.disk(hole, [39, 0, 7.8], 1.2, 1.2, 0.39, 0.32, undefined, sm);
    legend(b, rim, 'NOTHING', [21, 0, 7.82], 21, 2.48, 0.27);
  }
  pan.disk(gloss, [0, 13, 26], 0.93, 0.93, 0.62, 0.53, undefined, sm);
}

// The Ear (2) and Ear use a clear square case. Its diagonal centre rail is
// entirely separate from the stems and the round finger-rest in the lid.
export function squareEar(s, newModel) {
  const ink = s.mat('matte', 0, 0.94),
    rim = s.mat('gloss', 0, 0.95),
    tub = s.mat('metal', 0, 0.89);
  const etch = s.mat('matte', (_, i) => (i ? 'CDCDD2' : '6E6E72'));
  const cap = s.mat('gloss', 0),
    pad = s.mat('rubber', 0, 0.91),
    contact = s.mat('bright', 'E9CA95');
  const dark = s.mat('matte', '111114'),
    k = s.mat('metal', '26272B'),
    dot = s.mat('print', 'FAF9F7');
  const nickel = s.mat('bright', '9A9EA4'),
    silver = s.mat('metal', 'BEC3C7'),
    edge = s.mat('bright', 'EAEBEE');
  const clear = s.mat('glass', 'D9E1E8'),
    shade = s.mat('glass', '939CA9'),
    red = s.mat('print', 'FF181C');
  const hi = { m: 56, ao: false },
    mini = { m: 12, ao: false };
  const g = s.place([0, -47, 11]).at(O, Y);
  const w = newModel ? 69 : 70,
    r = newModel ? 20 : 19;
  g.lathe(
    clear,
    [
      [-27.41, 0.1, 0.1, 0.08],
      [-27.4, w - 13, w - 13, r - 4],
      [-25, w - 4, w - 4, r - 2],
      [-21, w - 1, w - 1, r - 0.5],
      [-18, w, w, r],
      [-2, w, w, r],
      [-1, w - 0.5, w - 0.5, r - 0.5],
      [0, w - 2, w - 2, r - 2],
    ],
    hi
  );
  g.disk(ink, [0, 0, -12], w - 6, w - 6, 13.5, 6.4, r - 3, { m: 48 });
  g.disk(rim, [0, 0, -3], w - 4, w - 4, 4.42, 3.11, r - 2, { m: 52 });
  g.disk(ink, [0, 0, 0.9], w - 5, w - 5, 0.8, 0.73, r - 3, { m: 52 });
  g.lathe(
    nickel,
    [
      [-10, w + 0.01, w + 0.01, r],
      [-9.27, w + 0.13, w + 0.13, r],
    ],
    hi
  );
  g.lathe(
    edge,
    [
      [-2, w, w, r],
      [-1.3, w + 0.12, w + 0.12, r],
    ],
    hi
  );
  socket(g, nickel, dark, tub, [w, 0.21, -12], X, 9.1);
  g.puck(tub, [w, -24, -12], X, 4.34, 4.34, 0.58, 0.52, sm);
  g.puck(ink, [w + 0.31, -24, -12], X, 3.99, 3.99, 0.67, 0.44, sm);
  const a = 1.224,
    lid = g.place([0, w - 4, 4], X, [0, cos(a), sin(a)]).place([0, w - 4, 0]);
  lid.lathe(
    clear,
    [
      [-14.64, w - 2, w - 2, r - 2],
      [-11, w - 0.8, w - 0.8, r - 1],
      [-1, w, w, r],
      [0, w - 0.3, w - 0.3, r],
      [0.81, w - 1, w - 1, r - 0.6],
      [1.7, w - 3, w - 3, r - 2],
      [1.91, w - 6, w - 6, r - 3],
      [1.91, w - 13, w - 13, r - 6],
      [1.91, 46, 46, 9],
      [1.91, 32, 32, 8],
      [1.91, 19, 19, 7],
      [1.91, 0.1, 0.1, 0.09],
    ],
    hi
  );
  lid.lathe(
    nickel,
    [
      [-14.72, w - 2, w - 2, r - 2],
      [-14.12, w - 1.65, w - 1.65, r - 1.7],
    ],
    hi
  );
  lid.lathe(
    edge,
    [
      [-12.51, w - 1, w - 1, r - 1],
      [-11.9, w - 0.97, w - 0.97, r - 1],
    ],
    hi
  );
  lid.lathe(
    shade,
    [
      [-14.8, w - 2, w - 2, r - 2],
      [-14.93, w - 4, w - 4, r - 4],
      [-11, w - 3, w - 3, r - 3],
      [-5, w - 2.74, w - 2.74, r - 3],
      [-1, w - 3, w - 3, r - 3],
    ],
    hi
  );
  lid.lathe(
    nickel,
    [
      [-0.6, w - 3, w - 3, r - 3],
      [-0.36, w - 3.48, w - 3.48, r - 3.49],
    ],
    hi
  );
  lid.lathe(
    clear,
    [
      [-1, w - 3, w - 3, r - 3],
      [-2, w - 3.98, w - 3.98, r - 4],
      [-2, w - 12, w - 12, r - 4],
      [-1, 0.01, 0.01, 0.01],
    ],
    hi
  );
  lid.lathe(
    shade,
    [
      [-6, w - 4, w - 4, r - 4],
      [-5, w - 5, w - 5, r - 5],
      [-4, w - 6, w - 6, r - 6],
      [-4, w - 9, w - 9, r - 9],
      [-5, w - 10, w - 10, r - 10],
    ],
    hi
  );
  lid.lathe(
    nickel,
    [
      [-5, w - 9, w - 9, r - 9],
      [-4.98, w - 9.68, w - 9.68, r - 9.68],
    ],
    hi
  );
  lid.lathe(
    edge,
    [
      [-10.82, w - 1.1, w - 1.1, r - 1.1],
      [-9.78, w - 1.11, w - 1.11, r - 1.11],
    ],
    hi
  );
  lid.lathe(
    nickel,
    [
      [-1, w - 0.24, w - 0.24, r - 0.24],
      [0.9, w - 0.49, w - 0.49, r - 0.49],
    ],
    hi
  );
  lid.disk(nickel, [0, w - 4, -1], 16.94, 1.44, 0.44, 0.274, 1.33, sm);
  lid.disk(silver, [0, -w + 4, -5], 15, 4.79, 6.75, 1.3, 1.3, sm);
  g.puck(nickel, [0, w - 4, 2.5], X, 5.72, 5.73, 24, 0.82, sm);
  for (let d of sides) g.puck(k, [d * 17, w - 4, 2.5], X, 5.83, 5.83, 0.47, 0.29, mini);
  lid.lathe(
    clear,
    [
      [1.81, 18],
      [0.8, 17],
      [-1.5, 16.92],
      [-3.2, 15.8],
      [-6.5, 13],
      [-8.1, 8],
      [-8.7, 0.01],
    ],
    hi
  );
  lid.torus(nickel, [0, 0, 1.82], Z, 17.56, 17.56, 0.42, { steps: 44, m: 8, ao: false });
  lid.torus(clear, [0, 0, 1.84], Z, 16.71, 16.71, 1.66, { steps: 40, m: 12, ao: false });
  lid.torus(shade, [0, 0, -5.54], Z, 14.14, 14.14, 0.69, { steps: 36, m: 8, ao: false });
  for (let d of sides) {
    const t = g.place([d * 31, d * 29, 2], mul([0.707, -0.707, 0], 1), [0.707, 0.707, 0]);
    t.disk(tub, [9.2, -6 * d, -1], 36.31, 20.51, 4.23, 3.55, 17.38, { m: 40 });
    recess(t, tub, -9, 0, 24.18, 23.71, 19, 0.36, 3.67);
    t.disk(tub, [19, -13 * d, 2.9], 31.1, 10.1, 0.9, 0.54, 9.94, { m: 32 });
    const body = t.at([-11, 0, 10], [0.184, d, -0.19], X);
    sleeve(body.place([0, 0, 12]), pad, tub, dark, 0.886);
    t.ball(cap, [-10, 0, 11], 18.86, 18.43, 17.69, { m: 40, steps: 14 });
    t.disk(k, [-9, -9 * d, 14], 14.3, 13.32, 11.9, 7.86, 12.3, { m: 36 });
    t.disk(dark, [-9, -10.31 * d, 25.55], 11.87, 10.31, 1.07, 0.91, 10, { m: 32 });
    t.disk(tub, [-13, -10 * d, 26.43], 4.51, 4.51, 0.5, 0.41, undefined, sm);
    const b = t.place([11, -11.87 * d, 22.44]);
    b.disk(clear, [3, 0, 0], 33.15, 7.94, 7.8, 4.78, 7.21, { m: 36 });
    b.disk(silver, [3, 0, -0.12], 32.1, 6.44, 6.3, 4.21, 6.21, { m: 32 });
    b.disk(k, [4.7, 0, 5.67], 29.8, 5.72, 1.25, 0.721, 4.6, { m: 24 });
    b.disk(dark, [2.53, 0, 6.92], 27.7, 4.79, 0.27, 0.18, 2.94, sm);
    b.disk(newModel ? tub : nickel, [3.4, -3.21, 7.11], 15.36, 0.72, 0.27, 0.16, 0.56, sm);
    b.disk(nickel, [30.7, 0.23, 6.9], 2.65, 2.65, 0.28, 0.19, undefined, sm);
    b.disk(dark, [30.7, 0.23, 7.1], 1.61, 1.61, 0.29, 0.21, undefined, sm);
    b.disk(d > 0 ? red : dot, [-20.74, 0.01, 7.39], 3.58, 3.58, 0.61, 0.4, undefined, { m: 24, ao: false });
    for (let side of sides) {
      b.disk(contact, [-11.51, side * 3.45, 7.14], 1.83, 0.573, 0.53, 0.31, 0.45, mini);
      b.disk(contact, [24.97, side * 3.45, 7.14], 1.83, 0.573, 0.53, 0.31, 0.45, mini);
    }
    legend(b, dot, 'NOTHING', [5, 0, 7.41], 22, 2.88, 0.317);
  }
  const label = g.place([-32, 31, 1.89], [0.707, -0.707, 0], [0.707, 0.707, 0]);
  legend(label, etch, 'NOTHING', O, 29.5, 3.81, 0.46);
  g.disk(dot, [35, -33, 1.82], 1.69, 1.69, 0.46, 0.34, undefined, sm);
}
