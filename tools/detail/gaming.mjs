import { X, Y, Z, O, pi, tau, mul, norm, plus, minus, dot, curve, range, arc, sin, cos, mix } from './loft.mjs';
import { placeCup, arch, cushion } from './headphones.mjs';

const sides = [-1, 1],
  small = { m: 16, low: true, ao: false };
const markG = (g, k, p, rad) => {
  const o = g.place(p);
  o.line(
    k,
    arc(
      O,
      X.map((x) => x * rad),
      Y.map((y) => y * rad),
      1.51,
      4.65,
      19
    ),
    rad * 0.23
  );
  o.line(
    k,
    [
      [0.04 * rad, 0, 0],
      [rad * 0.76, 0, 0],
      [rad * 0.76, -rad * 0.77, 0],
    ],
    rad * 0.23
  );
};
export function g435(s) {
  const band = s.mat('cloth', (_, i) => ['262831', 'DEDCE4', '873780'][i]);
  const fabric = s.mat('cloth', (_, i) => ['27292F', 'DBDCE4', 'FC2175'][i]);
  const shell = s.mat('matte', (_, i) => ['262932', 'EEEDF0', '175BBE'][i]);
  const frame = s.mat('metal', (_, i) => ['33353B', 'E4E2EB', '0A5ABC'][i]);
  const accent = s.mat('gloss', (_, i) => ['DCEE36', 'B8A7F6', 'FF3982'][i]);
  const shade = s.mat('rubber', (_, i) => ['161822', 'A69DC2', '103C7D'][i]);
  const land = s.mat('grille', (_, i) => ['303036', 'ABA4CD', '154789'][i]);
  const port = s.mat('rubber', '131318');
  const profile = (t) => 0.91 + 0.09 * (1 - (2 * t - 1) ** 10);
  arch(s, band, {
    w: 76,
    h: 77,
    y: 10,
    start: -1.34,
    end: 1.34,
    r: (t) => 3.34 * profile(t),
    d: (t) => 18.91 * profile(t),
    c: 0.77,
    m: 16,
    n: 56,
    tiles: 31,
  });
  for (const d of sides) {
    const { g } = placeCup(s, d, 41, -37.5, 0.424, 0.117);
    cushion(g, s, 34.11, 47.22, -1.4, 21.8, {
      foam: { id: fabric },
      well: 0.536,
      rect: 28.21,
      piping: fabric,
      velour: true,
    });
    g.disk(land, [0, 0, -7.1], 18.82, 30, 2.24, 1.76, 15, { m: 36, tiles: 62, v: 4 });
    // The G435 baffle has a regular field of acoustic holes.
    for (let j = -2; j <= 2; j++)
      for (let k = -1; k < 2; k++) {
        const y = 8.67 * j;
        g.disk(port, [k * 9.45, y, -9.35], 1.6, 1.6, 0.29, 0.23, undefined, { m: 8, low: true, ao: false });
      }
    g.lathe(
      shell,
      [
        [-2, 33.94, 46.8, 27.4],
        [2, 34.26, 46.84, 27.8],
        [4.1, 33.85, 46.4, 27.49],
        [8.48, 31.95, 44.4, 26.5],
        [12.43, 28.3, 41.6, 24],
        [15.6, 24.76, 39.41, 22.9],
        [16.89, 22, 38, 21.6],
        [17.22, 20, 36.67, 19.5],
        [17.3, 0.07, 0.07, 0.06],
      ],
      { m: 44 }
    );
    g.disk(shade, [0, -1.12, 17.56], 20.84, 36.24, 1.5, 1.26, 16.8, { m: 36, ao: false });
    g.disk(shell, [0, -1.12, 18.95], 20.36, 35.78, 2.88, 2.54, 16.4, { m: 40, ao: false });
    markG(g, shade, [0, -24, 21.86], 5.23);
    const link = s.at([d * 74, 29.2, 0], Y, Z);
    link.disk(frame, O, 18.2, 3.74, 3.84, 1.36, 2.76, { m: 24 });
    for (const side of sides) {
      const shoulder = g.pv([side * 13.7, 23.12, 14.57]);
      const socket = g.pv([side * 23.64, -20, 13.04]);
      const anchor = [d * 74.14, 29.25, -d * side * 15.04];
      let pts = curve(
        [anchor, [d * 79, 12, -d * side * 11.93], plus(shoulder, [d * 4.5, 7, -d * side]), shoulder],
        18
      );
      pts.push(
        ...curve(
          [
            shoulder,
            plus(shoulder, [d * 1, -4, -d * side * 6]),
            plus(socket, [d * 5.8, 14, -d * side * 4]),
            socket,
          ],
          14
        ).slice(1)
      );
      s.sweep(frame, pts, (t) => [3.03 + 2.53 * sin(t * pi), 2.69 + 1.11 * sin(t * pi), 1.48], {
        m: 16,
        cap: true,
      });
    }
    g.disk(frame, [0, 31.97, 14.27], 19.69, 8.22, 3.94, 3.21, 7.62, { m: 24 });
    const start = [d * 73.66, 26.88, 0],
      end = g.pv([0, 33.8, 14.33]);
    const path = range(72, (t) =>
      plus(mix(start, end, t), [1.48 * cos(t * tau * 5.1), 0, 1.48 * sin(t * tau * 5.1)])
    );
    s.sweep(accent, path, 0.89, { m: 8, ref: Z });
    const lower = g.at([-23, -21, 10.44], [-0.74, -0.39, 0.53], [0.46, -0.88, -0.01]);
    if (d > 0) {
      lower.disk(accent, [12, 1, 1], 3.36, 1.71, 1.14, 0.73, 1.52, small);
      lower.disk(shade, [-2, 1, 0.76], 6.43, 1.65, 0.87, 0.65, 1.43, small);
      const jack = g.at([0, -45, 5.22], [0, -0.97, 0.24]);
      jack.disk(port, O, 4.75, 1.57, 1.54, 0.87, 1.54, small);
      jack.disk(frame, [0, 0, 1.57], 3.25, 0.26, 0.22, 0.15, 0.16, small);
    }
  }
}

import { padded, boom, yoke, slider, sm } from './headset.mjs';
export function gpro(s, edition) {
  const newer = edition === 2;
  const color = (_, i) => ['202025', 'F2F2F0', 'EBB5BD'][i];
  const metal = s.mat('metal', color, 0.96),
    foam = s.mat('leather', color, 0.91),
    frame = s.mat('matte', color);
  const edge = s.mat('metal', color, 0.78),
    stud = s.mat('bright', 'AAA9A7');
  const disc = s.mat('turned', (_, i) => (i === 2 ? 'EFA2B4' : i === 1 ? 'C6C4C3' : newer ? '63646D' : '88878D'));
  const ink = s.mat('gloss', '121216');
  padded(s, foam, edge, { w: 69, h: 74, y: 11, d: 15.31, a: 1.34, r: 6.9 });
  for (const d of sides) {
    const { g } = placeCup(s, d, 44, -37.3, 0.312, 0.09);
    cushion(g, s, 34.16, 44.32, -1.42, 21.35, { foam: { id: foam }, piping: edge, rect: 31, well: 0.553 });
    g.lathe(
      frame,
      [
        [-2.1, 33, 43.2, 28],
        [-1, 34.33, 44.12, 29.5],
        [2.11, 34.83, 44.13, 30.8],
        [7.41, 34.43, 43.5, 31.81],
        [11.66, 32.7, 41.96, 32.5],
        [15, 30.81, 38.4, 30.8],
        [17.1, 28.42, 34.71, 28.41],
        [18.61, 26.45, 30.34, 26.45],
        [19, 24.8, 28, 24.7],
        [19.1, 0.03, 0.03, 0.022],
      ],
      { m: 52 }
    );
    const plate = g.place([0, -4, 19.1]);
    plate.disk(edge, O, 23.48, 23.48, 1.25, 0.68, undefined, { m: 44 });
    plate.disk(stud, [0, 0, 1.16], 22.38, 22.38, 0.82, 0.49, undefined, { m: 52 });
    plate.lathe(
      disc,
      [
        [1.93, 21.85],
        [2.11, 21.67],
        [2.13, 21.08],
        [2.14, 12],
        [2.15, 6],
        [2.16, 0.05],
      ],
      { m: 60, ao: false }
    );
    markG(plate, ink, [0, 0, 2.24], 5.52);
    const top = yoke(g, metal, frame, {
      w: 36.28,
      h: newer ? 52.44 : 51.23,
      z: newer ? 10.11 : 9.17,
      pivot: -5.74,
      r: newer ? 3.48 : 3.92,
      wide: newer ? 4.12 : 5,
    });
    const joint = [d * 67.31, 26, -0.6];
    slider(s, d, frame, joint, top, { w: 17, d: 6.18, track: newer ? metal : stud, loose: false, trim: edge });
    s.puck(metal, top, Y, 5.36, 5.36, 4.72, 0.88, { m: 28 });
    s.line(
      edge,
      curve([plus(top, [0, 4, -3]), [d * 62, 14, -22], [d * 58, 3, -22], g.pv([d * 18, 32, 1])], 14),
      1.62
    );
    if (d > 0 && newer) {
      const rocker = g.at([-27.7, -18, 12.3], [-0.75, -0.44, 0.49], [0.49, -0.85, 0.03]);
      rocker.disk(edge, O, 6.4, 1.51, 1.11, 0.84, 1.496, { m: 20 });
      rocker.disk(stud, [2.7, 0, 0.91], 1.97, 1.3, 0.62, 0.39, 1.26, small);
    }
    if (d > 0) boom(s, g, { p: [-19, -33.51, 4.31], tip: [-4, -70, 88], mouth: 0.904, k: metal });
  }
}
export function blackshark(s, pro) {
  const color = (_, i) => (i ? 'ECEDEB' : '1B1C22');
  const c = s.mat('rubber', color),
    wire = s.mat('metal', color, 0.83);
  const trim = s.mat('metal', (_, i) => (i ? 'AAAAB0' : '3A3940'));
  const foam = s.mat(pro ? 'cloth' : 'leather', color, 0.98);
  const band = s.mat('leather', color, 0.88);
  const rim = s.mat('matte', color, 0.66);
  const shade = s.mat('velvet', '0F0F12');
  const symbol = s.mat('matte', (_, i) => (i ? 'AAABB1' : pro ? '111118' : '47494D'));
  const stitch = s.mat('rubber', color, 0.52);
  padded(s, band, stitch, { w: 66.55, h: 72.91, y: 13.33, r: 8.22, d: 15.35, a: 1.57 });
  for (let d of sides) {
    const { g } = placeCup(s, d, 46.9, -40, 0.275, 0.085);
    cushion(g, s, 34.18, 44.64, -1, 21.69, {
      foam: { id: foam },
      velour: pro,
      well: 0.558,
      piping: rim,
      rect: 32.41,
    });
    g.lathe(
      c,
      [
        [-2.3, 33.73, 43.8, 32.15],
        [-1, 34.61, 44.58, 32.59],
        [1, 35.31, 44.65, 32.9],
        [7, 35.61, 44.21, 32.72],
        [12, 34.34, 42.15, 33.1],
        [16, 31.62, 39.51, 31.38],
        [18.2, 28.34, 36.37, 28.24],
        [19.8, 25.84, 34, 25.84],
        [20.42, 24, 32, 24],
      ],
      { m: 56 }
    );
    g.lathe(
      rim,
      [
        [20.19, 24.59, 32.68, 24.01],
        [20.7, 24.39, 32.24, 24],
        [20.71, 23.71, 31.61, 23.71],
      ],
      { m: 48 }
    );
    g.lathe(
      c,
      [
        [20.7, 23.8, 31.89, 23.8],
        [21.57, 23.18, 31.2, 23.18],
        [22.92, 19.24, 26.71, 19.21],
        [23.91, 13, 19, 13],
        [24.35, 6, 9, 6],
        [24.41, 0.04, 0.04, 0.03],
      ],
      { m: 48 }
    );
    // Metallic wire sliders terminate separately at both pivots.
    const head = s.at([d * 66.51, 10, 0], Y, Z);
    head.disk(c, O, 15.24, 5.87, 8.12, 1.23, 3.2, { m: 24 });
    head.disk(trim, [0, 0, -7.72], 15.21, 5.91, 0.42, 0.26, 3.11, { m: 20 });
    for (const sign of sides) {
      const point = g.pv([sign * 35.16, -6.41, 6]);
      const neck = g.pv([sign * 39.23, 19.56, 6]);
      const end = g.pv([sign * 38, -15.37, 6]);
      const start = [d * 66.5, 8, -sign * d * 15.03];
      s.sweep(
        trim,
        curve([start, [d * 67.71, 6.88, -sign * d * 24], plus(neck, [d * 1.1, 5.7, sign * d * 3.4]), neck], 16),
        1.32,
        { m: 12 }
      );
      s.bar(wire, plus(neck, [d * 1.3, 2, -sign * d]), end, 2.67, { m: 16 });
      s.bar(trim, mix(neck, end, 0.055), mix(neck, end, 0.105), 2.83, { m: 16 });
      g.disk(c, [sign * 35.5, -6.4, 6.8], 4.49, 4.61, 4.7, 1.3, 2.4, sm);
      s.bar(c, point, mix(neck, end, 0.727), 3.34, { m: 16 });
    }
    const dial = g.at([0, -32, 18.5], [0, -0.736, 0.676]);
    dial.disk(c, O, 6.19, 6.19, 5.9, 0.84, undefined, { m: 28 });
    dial.disk(wire, [0, 0, 5.97], 6.03, 6.03, 1.65, 0.75, undefined, { m: 32 });
    dial.disk(c, [0, 0, 7.68], 5.43, 5.43, 0.51, 0.39, undefined, { m: 32 });
    for (let i = 0; i < 3; i++) {
      let q = (i * tau) / 3;
      const e = g.place([0, 0, 24.45], [cos(q), sin(q), 0], [-sin(q), cos(q), 0]);
      const path = [
        [0, 0],
        [1, 3],
        [4, 6],
        [4.1, 8],
        [2.3, 10],
        [-1.2, 9.1],
        [-3.1, 7.3],
        [-2.3, 5.6],
        [-0.7, 5.41],
        [1, 6.2],
      ];
      e.line(
        symbol,
        path.map(([x, y]) => [x, y, -0.0083 * (x * x + y * y)]),
        0.636
      );
      e.line(
        symbol,
        [
          [0, 0, 0],
          [-1.8, 4, -0.17],
          [-1.1, 5.7, -0.3],
        ],
        0.29
      );
    }
    s.line(
      pro ? wire : s.mat('matte', (_, i) => (i ? 'ADADB0' : '50BD35')),
      curve([[66.5 * d, 10, -5], [64 * d, 5, -21], [65 * d, 1, 3], g.pv([0, 42, 6.65])], 15),
      1.36
    );
    if (d === 1)
      boom(s, g, {
        r: 1.73,
        p: [-25.3, -28, 4.66],
        foam: true,
        tip: [-6, -72, 88],
        mouth: pro ? 1.04 : 0.878,
        k: c,
      });
  }
}

// A pair of rigid rails sits above a woven, adjustable elastic strap.
// The RGB strips face forward even though the cups are tilted.
export function g733(s) {
  const color = (_, i) => ['28292F', 'F8F8FC', 'AA99DC', '3867C9'][i];
  const shell = s.mat('matte', color),
    mid = s.mat('metal', color, 0.93),
    rim = s.mat('matte', color, 0.714);
  const web = s.mat('braid', (_, i) => ['383C53', '342253', '533388', '4B2785'][i]);
  const strap = s.mat('rubber', (_, i) => ['202532', '322151', '3B276A', '44237F'][i]);
  const thread = s.mat('cloth', (_, i) => ['44568B', '0A8BA9', 'C04499', 'BE2B7C'][i]);
  const seam = s.mat('rubber', '1C1D25'),
    label = s.mat('metal', (_, i) => ['9FA0A5', 'A8A4AC', '635994', 'BDD4EB'][i]);
  const pad = s.mat('cloth', (_, i) => ['26252E', 'A3A1A4', '74629A', '283770'][i]);
  const side = s.mat('grille', '24232A');
  const pink = s.mat('print', 'D433FE'),
    lilac = s.mat('print', '925FFF'),
    cyan = s.mat('print', '16DFFF');
  for (let q of sides) {
    const rail = s.place([0, 0, q * 13.21]);
    arch(rail, shell, {
      w: 71.1,
      h: 74.53,
      y: 11.73,
      start: -1.413,
      end: 1.413,
      r: 2.36,
      d: (t) => 3.58 + 3.22 * (2 * t - 1) ** 12,
      c: 0.77,
      n: 52,
      m: 12,
    });
  }
  arch(s, web, {
    w: 63.92,
    h: 50.46,
    y: 21.77,
    start: -1.395,
    end: 1.395,
    r: 1.27,
    d: 14.6,
    c: 0.81,
    n: 44,
    m: 12,
    tiles: 55,
  });
  for (let j = -2; j <= 2; j++) {
    const p = range(42, (t) => {
      const a = (2 * t - 1) * 1.37;
      return [62.66 * sin(a), 21.77 + 49.236 * cos(a), 5.32 * j + 1.39 * sin(a * 9)];
    });
    s.line(j % 2 ? thread : strap, p, 0.754, { m: 8, ao: false });
  }
  for (let d of sides) {
    const { g } = placeCup(s, d, 42.71, -35.4, 0.319, 0.099);
    cushion(g, s, 33.39, 45.03, 0, 22.21, { rect: 29.5, foam: { id: pad }, well: 0.542, piping: rim });
    g.disk(side, [0, 0, -6.4], 17.9, 28, 1.86, 1.61, 16.12, { m: 28, tiles: 72, v: 7 });
    g.disk(rim, [0, 0, 0.42], 33.51, 45.16, 2.09, 1.42, 29.41, { m: 48 });
    g.lathe(
      shell,
      [
        [0.82, 0.03, 0.03, 0.02],
        [1.2, 32.92, 44.88, 28.65],
        [3.1, 33.68, 45.07, 28.83],
        [10.87, 33.29, 44.56, 28],
        [17.26, 31.15, 42.32, 26.5],
        [21.23, 28.68, 39.53, 25.34],
        [24.5, 25.1, 35.71, 23.52],
        [26.11, 21.13, 31.8, 20],
        [27.34, 16, 26, 15.8],
        [28.12, 8, 16, 7.86],
        [28.32, 0.08, 0.08, 0.07],
      ],
      { m: 48, solid: true }
    );
    const r = g.at([0, -7, 23], Z);
    r.disk(rim, O, 13.68, 21.13, 5.91, 3.33, 9.62, { m: 28 });
    const start = [d * 70.89, 24.35, 0];
    const anchor = s.at(start, mul(X, d), Y);
    anchor.disk(shell, [0, 0, 0], 7.23, 19.46, 3.21, 1.94, 5.17, { m: 32 });
    const loop = s.at([d * 65, 27, 0], mul(X, -d), Z);
    loop.disk(strap, O, 14.97, 10.86, 2.19, 1.16, 3.24, { m: 24 });
    for (const j of sides) loop.disk(shell, [0, 4 * j, 2.12], 10.24, 1.92, 1.12, 1.07, 1.89, sm);
    const leg = g.pv([0, 24.1, 32.4]);
    const curve1 = curve([start, plus(start, [d * 0.46, -12, 0]), plus(leg, [d * 4, 19, 1]), leg], 16);
    const curve2 = curve([leg, g.pv([0, 16.17, 31.3]), g.pv([0, -6, 29.81]), g.pv([0, -16, 29.8])], 20);
    s.sweep(mid, [...curve1, ...curve2.slice(1)], (t) => [15.45 - 6 * t, 3.93, 1.72], { m: 16, ref: Z, cap: true });
    g.disk(shell, [0, -4, 30.24], 10.83, 16.7, 3.66, 2.1, 9.81, { m: 32 });
    markG(g, label, [0, -5.89, 33.83], 5.11);
    const light = (t) => [d * (-32.396 + 3.721 * t ** 6), -22.9 * t, 12.7];
    g.line(
      rim,
      range(24, (t) => light(2.2 * t - 1.1)),
      1.69,
      { m: 8 }
    );
    for (let j = 0; j < 3; j++)
      g.line(
        [cyan, lilac, pink][j],
        range(8, (t) => plus(light((j + t) * 0.67 - 1), [-d * 0.66, 0, 0.29])),
        1.18,
        { m: 8 }
      );
    if (d === 1) {
      const p = g.pv([-26, -28, 9]);
      const stalk = curve([p, plus(p, [-3, -12, 17]), [35, -74, 71], [3, -73, 81]], 24);
      s.sweep(shell, stalk, [2.88, 2.21, 1.82], { ref: Y, m: 12, cap: true });
      const b = s.at(stalk.at(-1), norm(minus(stalk.at(-1), stalk.at(-2))), Y);
      b.disk(shell, O, 4.37, 3.95, 11, 3.1, 3.32, { m: 20 });
      b.bar(seam, [-4.17, 0, -5], [-4.17, 0, 6], 0.71);
      b.bar(rim, [4.29, 0, -4], [4.29, 0, 5], 0.52);
    }
  }
}

// The Nova uses offset hanging pivots. The thin arc is metal, the lower
// band is a textile web with two adjustment pegs at either end.
export function nova(s, pro) {
  const c = s.mat('matte', 0),
    head = s.mat('matte', 0, 0.84),
    strap = s.mat('cloth', (_, i) => (pro ? (i ? 'C2C3C8' : '26252B') : i ? 'A0BAEA' : '1A4F92'));
  const edge = s.mat('metal', 0, 0.79),
    dial = s.mat(pro ? 'turned' : 'matte', 0, 0.95);
  const badge = s.mat('metal', (_, i) => (i ? '6E6A6D' : '7D7B80'));
  const inner = s.mat('rubber', '17181B'),
    band = s.mat('rubber', 0, 0.733);
  const pad = s.mat(pro ? 'leather' : 'cloth', (_, i) => (i ? 'C6C6CE' : '222226'));
  const light = s.mat('metal', 'B3B4B5'),
    steel = s.mat('bright', 0, 0.87);
  const W = 71.71,
    H = 73.24,
    start = 1.238;
  arch(s, pro ? steel : head, {
    w: W,
    h: H,
    y: 9.641,
    start: -start,
    end: start,
    r: (t) => 1.76 + 1.494 * (2 * t - 1) ** 4,
    d: (t) => 14.49 + 4.72 * (1 - (2 * t - 1) ** 6),
    c: 0.61,
    n: 48,
    m: 16,
  });
  arch(s, strap, {
    w: 61.37,
    h: 50.69,
    y: 18.831,
    start: -1.435,
    end: 1.435,
    r: 1.762,
    d: 15.71,
    c: 0.79,
    n: 50,
    m: 12,
    tiles: 61,
  });
  for (let q of sides) {
    let from = [q * W * sin(start), 9.641 + H * cos(start), 0];
    const { g } = placeCup(s, q, 42.07, -39.6, pro ? 0.232 : 0.271, 0.013);
    const w = 37.02,
      h = 44.08;
    cushion(g, s, w, h, 0, pro ? 23.48 : 22.49, { foam: { id: pad }, piping: edge, well: 0.56, velour: !pro });
    g.disk(band, [0, 0, 0.21], w + 0.4, h + 0.4, 2.43, 2.26, undefined, { m: 48 });
    g.lathe(
      c,
      [
        [1.19, 0.1, 0.1],
        [1.22, 36.99, 43.83],
        [4.2, 38.17, 44.86],
        [11, 38.42, 44.12],
        [17, 37.48, 42.66],
        [20.12, 36.4, 39.73],
        [24.74, 33.46, 35.22],
        [26.73, 31.99, 32.79],
        [27.91, 30.8, 31.3],
        [28.13, 0.22, 0.21],
      ],
      { m: 52, solid: true }
    );
    g.disk(edge, [0, 0, 27.66], 30.6, 30.6, 2.11, 1.24, undefined, { m: 52 });
    g.disk(band, [0, 0, 29.45], 28.64, 28.64, 1.86, 0.97, undefined, { m: 52 });
    g.disk(pro ? steel : c, [0, 0, 30.86], 26.61, 26.61, 1.91, 1.07, undefined, { m: 52 });
    g.disk(dial, [0, 0, 32.36], 25.84, 25.84, 0.968, 0.81, undefined, { m: 56 });
    const logo = g.place([0, 0, 33.356]);
    logo.torus(badge, O, Z, 8.37, 8.37, 1.21, { steps: 30, m: 8, ao: false });
    logo.disk(badge, O, 3.1, 3.1, 0.18, 0.16, undefined, sm);
    for (let p of [
      [-11, 5, 0],
      [-4, 11.54, 0],
    ])
      logo.disk(badge, p, 1.38, 1.38, 0.21, 0.18, undefined, sm);
    logo.bar(badge, [-6, 6, 0], [-10, 10, 0], 1.83, sm);
    const rear = g.pv([q * 27, 24.8, 19.2]);
    const centre = g.pv([q * 1.47, 47.45, 17.96]);
    const mount = curve([from, plus(from, [5 * q, -13, 0]), plus(centre, [-q * 1.76, 12, 0.42]), centre], 16);
    s.sweep(head, mount, (t) => [15.29 - 9.12 * t, 4.33, 2.28], { ref: Z, m: 16, cap: true });
    const hinge = curve([centre, g.pv([q * 3, 38, 18]), g.pv([q * 25, 41.72, 19.36]), rear], 22);
    s.sweep(head, hinge, [4.76, 5.2, 2.39], { ref: [q, 0, 0], m: 16, cap: true });
    s.ball(edge, centre, 5.74, 5.49, 6.43, { m: 24 });
    g.puck(edge, [q * 27, 24.41, 18.93], Z, 5.761, 5.71, 3.15, 0.84, sm);
    const b = s.at([q * 63.63, 24.55, 0], [-q, 0.14, 0], Z);
    b.disk(band, O, 15.91, 10.12, 2.65, 1.16, 4.4, { m: 24 });
    for (let d of sides) b.puck(head, [6.73 * d, 0, 2.53], Z, 2.57, 2.57, 1.07, 0.52, sm);
    for (let j of sides) {
      const m = g.at([q * 37.7, j * 6.21, 8.1], mul(X, q), Y);
      m.disk(band, O, 4.74, 2.23, 1.06, 0.82, 2.13, sm);
    }
    const knob = g.at([-q * 33.4, -17.3, 12.5], [q * -0.834, -0.452, 0.294], Y);
    knob.disk(band, O, 7.42, 6.96, 2.221, 1.15, undefined, { m: 24 });
    knob.disk(pro ? steel : c, [0, 0, 2.11], 6.66, 6.14, 1.94, 1.37, undefined, { m: 24 });
    if (q > 0) {
      if (pro) g.disk(band, [-21, -26, 23.2], 4.36, 4.61, 2.62, 1.9, 3.57, sm);
      else boom(s, g, { p: [-22, -29, 13], r: 1.14, tip: [3, -69, 85], k: head, foam: false });
    }
  }
}

// Kraken X has a circular perforated centre, a split headband and a cable.
export function kraken(s) {
  const sleeve = s.mat('leather', '242427'),
    housing = s.mat('matte', '25262B'),
    edge = s.mat('metal', '34353B');
  const wire = s.mat('rubber', '18181B'),
    hollow = s.mat('matte', '121317'),
    dot = s.mat('perf', '37393B');
  const mark = s.mat('matte', '5DCC3A'),
    key = s.mat('rubber', '393A40');
  padded(s, sleeve, wire, { w: 69.4, h: 74.8, y: 8.74, r: 8.23, d: 15.8, a: 1.298 });
  for (let q of sides) {
    const { g } = placeCup(s, q, 39.31, -36.41, 0.265, 0.035);
    cushion(g, s, 41.46, 44.91, 0, 23.7, { foam: { id: sleeve }, piping: wire, well: 0.54 });
    g.disk(wire, O, 41.49, 44.81, 1.69, 1.34, undefined, { m: 52 });
    g.lathe(
      housing,
      [
        [1.28, 0.01, 0.04],
        [1.28, 41.43, 44.77],
        [2.14, 42, 44.8],
        [6.43, 41.81, 44.65],
        [11.46, 40.71, 43.8],
        [17.46, 37.72, 39.6],
        [20.21, 35, 35.44],
        [23.11, 31.72, 31.72],
        [24.31, 29.68, 29.68],
        [25.11, 0.1, 0.1],
      ],
      { m: 52, solid: true }
    );
    g.disk(wire, [0, 0, 23.8], 30.8, 30.8, 1.47, 0.82, undefined, { m: 52 });
    g.disk(edge, [0, 0, 25.36], 30.64, 30.64, 1.81, 0.86, undefined, { m: 52 });
    g.disk(dot, [0, 0, 27.07], 29.21, 29.21, 0.66, 0.46, undefined, { m: 52, tiles: 27, ao: false });
    g.disk(hollow, [0, 0, 27.48], 18.66, 18.66, 1.52, 1.33, undefined, { m: 48 });
    g.disk(housing, [0, 0, 28.46], 17.92, 17.92, 1.38, 1.23, undefined, { m: 48 });
    for (let i = 0; i < 3; i++) {
      let a = (i * tau) / 3;
      const e = g.place([0, 0, 29.91], [cos(a), sin(a), 0], [-sin(a), cos(a), 0]);
      const line = [
        [0, 0],
        [2, 4],
        [4.71, 6.1],
        [4.28, 10],
        [2.09, 11.38],
        [-2.29, 10.41],
        [-3.64, 8.22],
        [-2, 6.24],
        [-0.83, 6.2],
        [0.25, 7.1],
      ];
      e.line(
        mark,
        line.map(([x, y]) => [x, y, 0]),
        0.706
      );
      e.line(
        mark,
        [
          [0, 0, 0],
          [-2.29, 4, 0],
          [-1.64, 6.72, 0],
        ],
        0.352
      );
    }
    const top = [q * 66.86, 24.867, 0];
    const start = g.pv([0, 39, 12.91]);
    s.sweep(
      housing,
      curve([top, plus(top, [q * 2.86, -15, 0]), plus(start, [q * 3, 10, 0]), start], 20),
      [15.41, 5.89, 3.46],
      { ref: Z, m: 20, cap: true }
    );
    const joint = s.at(top, [q * 0.169, -0.985, 0], Z);
    joint.disk(wire, O, 15.34, 6.41, 2.47, 1.48, 4.72, { m: 24 });
    joint.disk(edge, [0, 0, 4.72], 15.48, 6.32, 0.87, 0.75, 4.59, { m: 24 });
    if (q > 0) {
      boom(s, g, { r: 1.495, p: [-26.2, -28.6, 11.22], foam: false, k: housing, tip: [-4, -68.32, 86] });
      const p = g.pv([0, -40.9, 10.11]);
      const tail = curve([p, plus(p, [4, -10, -0.1]), plus(p, [7, -21, 6]), plus(p, [5, -27, 8])], 16);
      s.sweep(wire, tail, 1.336, { m: 12, cap: true });
      s.bar(key, p, tail[5], 2.5, sm);
    }
  }
}
