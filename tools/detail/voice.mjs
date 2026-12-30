// Wrapped textiles are parameterised by distance along the turned profile.
// This keeps the pitch of the knit stable over the shoulder of a speaker.
import { X, Y, Z, O, mul, plus, mix, rgb, arc, range, pi, sin, cos } from './loft.mjs';

const small = { m: 16, low: true, ao: false };

export function wrap(g, k, profile, tiles, pitch) {
  let distance = 0;
  const rows = profile.map(([z, r, shade = 1], i) => {
    if (i) distance += Math.hypot(z - profile[i - 1][0], r - profile[i - 1][1]);
    return [z, r, r, undefined, shade, distance / pitch];
  });
  g.lathe(k, rows, { m: 72, tiles, solid: true });
}

function lightSurface(s, g, y, r) {
  // A stack of offset, ovoid contours on the touch surface. The luminous
  // centre and the two volume marks stay registered to the glass in a turn.
  const stops = ['5B7ED7', '4ECEFB', '87E9FF', 'ACACFC', 'E794EC', 'FFCEEB', 'FFFCEE'].map(rgb);
  const layers = 47;
  function halo(t) {
    const radius = r * (1 - 0.999 * t);
    return [
      [r * 0.155 * sin(t * pi * 1.7), -r * 0.18 * sin(t * pi), y + 0.04 + t * 0.52],
      [radius, 0, 0], [0, radius * (1 - 0.23 * sin(pi * t)), 0],
    ];
  }
  for (let i = 0; i < layers; i++) {
    const a = (i + 0.5) / layers * (stops.length - 1);
    const j = Math.floor(a);
    const color = mix(stops[j], stops[j + 1], a - j);
    g.loft(s.mat('print', color), [halo(i / layers), halo((i + 1) / layers)], { m: 48, ao: false });
  }
  const white = s.mat('print', 'FFFFFF');
  const a = 0.099 * r, x = 0.692 * r, z = y + 0.65;
  for (const j of [-x, x]) g.line(white, [[j - a, 0, z], [j + a, 0, z]], a * 0.18);
  g.line(white, [[x, -a, z], [x, a, z]], a * 0.18);
}

export function homepod(s, mini) {
  const g = s.at(O, Y);
  const weave = s.mat('braid', 0, 0.999, 11), lip = s.mat('gloss', 1);
  const r = mini ? 44.5 : 44, h = mini ? 66.1 : 79.3;
  const profile = mini ? [
    [-71, 0.02], [-70.9, 34, 0.5], [-69, 43, 0.83],
    ...range(30, t => {
      const a = -1.01 + t * 1.957;
      return [-1.8 + 79 * sin(a), 82 * cos(a)];
    }),
    [63.7, 46.3], [64.3, 44.2, 0.8], [64.1, 41, 0.63], [61, 0.02],
  ] : [
    [-79.8, 0.02], [-79.8, 36.8, 0.52], [-78.8, 44, 0.76],
    [-77, 52], [-73.4, 58.2], [-69.5, 62.4], [-64.8, 65], [-57, 67],
    [-49, 67.6], [-38, 67.72], [0, 67.75], [36, 67.72], [47, 67.65],
    [54, 67.4], [60, 66.45], [66, 64.5], [71, 61.1], [74.6, 56.7],
    [77.3, 51.4], [78.6, 46.8], [78.9, 44.5, 0.84], [78, 42, 0.62], [75, 0.02],
  ];
  wrap(g, weave, profile, mini ? 125 : 109, mini ? 4.05 : 3.89);
  g.disk(s.mat('rubber', 1, 0.9), [0, 0, mini ? -70.7 : -79.6], 37, 37, 1.8, 1, undefined, { m: 64 });
  g.disk(lip, [0, 0, h - 2.99], r, r, 3, 1.3, undefined, { m: 64 });
  g.disk(s.mat('gloss', 0), [0, 0, h - 0.12], r - 1.2, r - 1.2, 0.23, 0.18, undefined, { m: 64 });
  lightSurface(s, g, h + 0.17, r - 2.35);
  // Keep the strain relief, omit the trailing cable which has no fixed pose.
  const rear = s.at([0, mini ? -49 : -63, mini ? -64.8 : -65.1], [0, mini ? -0.64 : -0.31, -1]);
  rear.disk(lip, O, 5.1, 5.1, 1.2);
  rear.disk(s.mat('braid', 1), [0, 0, 3], 3.2, 3.2, 3.35, 1, undefined, { m: 24, tiles: 16, v: 6 });
}

function lights(s, g, z, step, round) {
  const halo = s.mat('print', 0, 0.51, 117), white = s.mat('print', 'FFFFFF');
  for (const x of [-1.5, -0.5, 0.5, 1.5]) {
    const p = [x * step, 0, z - (round ? x * x * 0.27 : 0)];
    g.disk(halo, p, 2.52, 2.52, 0.25, 0.15, undefined, small);
    g.disk(white, plus(p, [0, 0, 0.18]), 1.88, 1.88, 0.34, 0.23, undefined, small);
  }
}

function backPanel(s, g, mini) {
  const rim = s.mat('matte', 1), ink = s.mat('rubber', 1, 0.64);
  const dark = s.mat('matte', '161719');
  const socket = mini ? O : [0, -57, 0], sw = mini ? [0, 0, 0] : [0, 50, 0];
  if (!mini) {
    g.disk(rim, socket, 10.5, 10.5, 0.94);
    g.disk(ink, plus(socket, [0, 0, 0.5]), 8.8, 8.8, 0.68);
  }
  g.disk(dark, plus(socket, [0, 0, 1.23]), 4.46, 4.46, 0.55);
  g.disk(rim, plus(socket, [0, 0, 1.83]), 1.1, 1.1, 0.23, 0.11, undefined, small);
  const slider = mini ? g.place([23, 0, -4.13], [0.944, 0, -0.33], Y) : g.place(sw);
  slider.disk(rim, O, 10.5, 5.52, 1.2, 0.81, 5.4);
  slider.disk(ink, [0, 0, 1.25], 8.73, 4.26, 0.35, 0.21, 4.2);
  slider.disk(s.mat('matte', 0), [4.34, 0, 1.8], 3.95, 3.95, 1.12, 0.75);
}

function mark(s, g) {
  const ink = s.mat('rubber', 1, 0.92);
  g.line(ink, arc(O, mul(X, 5), mul(Y, 5), 0.78, pi * 2, 22), 1.2);
  g.line(ink, [[0, 0, 0], [5, 0, 0]], 1.2);
}

export function nest(s, mini) {
  const g = s.at(O, Y);
  const base = s.mat('rubber', 1), shell = s.mat('matte', 0, 0.95);
  if (mini) {
    wrap(g, shell, [
      [-34, 0.02], [-34, 51], [-33, 59], [-30, 68.5], [-27, 74], [-22, 79.4], [-16, 82],
      [-12, 82.8], [-9.7, 82.78], [-9.2, 82.3, 0.65], [-9.1, 0.02],
    ], 0, 1);
    wrap(g, s.mat('braid', 0, 1, 12), [
      [-9.45, 0.02], [-9.32, 81.4, 0.68], [-8.6, 82.23], [-7.6, 82.93], [-5, 83.09],
      [-1, 82.78], [4, 81.57], [9, 79.65], [14, 76.68], [19, 71.7], [23, 65.81],
      [26, 59], [27, 56], [30, 45.4], [32, 35.8], [33.57, 22.8], [34.6, 11], [35, 0.02],
    ], 181, 2.32);
    g.disk(base, [0, 0, -33.82], 55.3, 55.3, 1.58, 1.15);
    lights(s, g, 35.21, 10.35, true);
    backPanel(s, s.at([0, -17.85, -81.07], [0, -0.35, -1]), true);
    const underside = s.at([0, -35.46, 0], mul(Y, -1));
    mark(s, underside);
    underside.disk(s.mat('matte', 1, 0.44), [0, 33, 0], 4.22, 6.6, 0.3, 0.12, 4);
    underside.disk(s.mat('matte', 1, 0.4), [0, 27.6, 0.04], 6.85, 6.85, 0.3);
    return;
  }
  // A softly rounded enclosure. Separate edge profiles allow the front
  // baffle and the rear vent to meet on a continuous narrow welt.
  const profile = [
    [-82, 0.04, 0.04, 0.03], [-82, 39.3, 19, 14], [-81.4, 44, 25, 21],
    [-79.83, 48.6, 28.93, 23.68], [-77.5, 52.42, 32, 26.13],
    [-73, 55.61, 34.47, 29.9], [-66, 57.45, 35.85, 31], [-56, 58.35, 36.32, 32.46],
    [-38, 58.83, 36.7, 33.7], [-14, 59.1, 36.97, 34.7], [0, 59.17, 37.1, 34.9],
  ];
  const ring = [...profile, ...profile.slice(0, -1).reverse().map(([y,x,d,c]) => [-y, x, d, c])];
  g.lathe(s.mat('braid', 0, 1, 12), ring.map(([y,x,d,c]) => [y, x, d, c, 1, (y + 82) * 0.44]), { m: 64, tiles: 144, solid: true });
  const seam = ring.map(([y, x], i) => [y, x + 0.14, 0.46, 0.43, 0.93, i]);
  g.lathe(s.mat('matte', 1, 0.68), seam, { m: 24, ao: false });
  g.disk(base, [0, 0, -82.13], 45.6, 23.3, 1.85, 1.35, 20.5);
  lights(s, s, 37.37, 8.63, false);
  const back = s.at([0, 0, -37.2], mul(Z, -1), mul(X, -1));
  backPanel(s, back, false);
  mark(s, back);
}
