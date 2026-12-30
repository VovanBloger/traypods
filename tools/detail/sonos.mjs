import { X, Y, Z, O, mul } from './loft.mjs';
import { legend } from './lettering.mjs';

const sm = { ao: false, m: 16, low: true };

function controls(g, c, large) {
  const length = large ? 32.25 : 34.5;
  // Rolled lip and darker floor of the capacitive volume trough.
  g.disk(c.edge, O, length, 6, 0.3, 0.26, 5.98);
  g.disk(c.track, [0, 0, 0.24], length - 0.59, 5.41, 0.26, 0.21, 5.39);
  g.disk(c.switch, [0, -0.86, 0.48], length - 1.3, 3.68, 0.155, 0.12, 3.65);
  for (const j of [-1, 1]) {
    const x = j * (length - 6.54);
    g.line(c.text, [[x - 2.5, 0, 0.75], [x + 2.5, 0, 0.75]], 0.57);
    if (j > 0) g.line(c.text, [[x, -2.5, 0.75], [x, 2.5, 0.75]], 0.57);
    const player = g.place([j * 18, -15.78, 0.11], mul(X, j), Y, Z);
    player.line(c.text, [[-2.2, 2.08, 0], [1, 0, 0], [-2.2, -2.08, 0], [-2.2, 2.08, 0]], 0.6);
    player.line(c.text, [[2.66, 2.68, 0], [2.66, -2.68, 0]], 0.53);
  }
  const y = -15.78;
  g.line(c.text, [[-3.16, y + 2.7, 0.1], [0.2, y, 0.1], [-3.16, y - 2.7, 0.1], [-3.16, y + 2.7, 0.1]], 0.56);
  for (const x of [1.63, 3.33]) g.line(c.text, [[x, y + 2.4, 0.12], [x, y - 2.4, 0.12]], 0.56);
  g.disk(c.glow, [0, -24.6, 0.06], 1.09, 1.09, 0.36, 0.29, undefined, sm);
  for (const j of [-1, 1]) for (const x of [-21.52, 21.52])
    g.disk(c.dark, [x * 1.33, j * 11, 0.035], 0.47, 0.47, 0.14, 0.1, undefined, sm);
}

function ports(back, c, h) {
  const upper = back.place([0, h * 0.6, 0]);
  upper.disk(c.edge, O, 7.6, 7.6, 0.68, 0.5);
  upper.disk(c.switch, [0, 0, 0.61], 6.74, 6.74, 0.72, 0.6);
  upper.line(c.text, [[-2, 2, 1.3], [2, -1.8, 1.3], [0, -3.53, 1.3], [0, 3.53, 1.3],
    [2, 1.8, 1.3], [-2, -2, 1.3]], 0.34);
  const lower = back.place([0, -h * 0.64, 0]);
  lower.disk(c.track, O, 7.5, 15.75, 0.6, 0.47, 6.39);
  lower.disk(c.dark, [0, 6.73, 0.6], 4.6, 1.86, 0.26, 0.16, 1.83, sm);
  lower.disk(c.text, [0, 6.73, 0.89], 3, 0.45, 0.12, 0.08, 0.34, sm);
  lower.disk(c.edge, [0, -4.5, 0.74], 5.1, 2.78, 0.18, 0.14, 2.69, sm);
  lower.disk(c.switch, [2.18, -4.5, 1.06], 2.55, 2.55, 0.75, 0.64, undefined, sm);
}

function logo(g, c, h) {
  const front = g.place([0, h, 0], mul(Y, -1), X, Z);
  legend(front, c.text, 'SONOS', O, 23.8, 4.64, 0.61);
}

export function era(s, large) {
  const c = {
    shell: s.mat('matte', 0, 0.953), wrap: s.mat('grille', 0, 0.985, 9),
    face: s.mat('perf', 0, 0.97, 10), edge: s.mat('matte', 1, 0.66),
    switch: s.mat('matte', 0, 0.985), track: s.mat('rubber', 1, 0.8),
    text: s.mat('metal', 3), dark: s.mat('matte', '151518'), glow: s.mat('print', 'FCFEFF'),
  };
  if (!large) {
    const g = s.at(O, Y);
    g.disk(c.track, [0, 0, -82.63], 50.19, 55.57, 2.36, 1.69, undefined, { m: 60 });
    g.disk(c.shell, [0, 0, -79.61], 55.48, 60.26, 3.51, 1.43, undefined, { m: 72 });
    g.disk(c.edge, [0, 0, -76.43], 55.48, 60.41, 0.74, 0.33, undefined, { m: 72 });
    g.disk(c.wrap, [0, 0, 1.44], 55.54, 60.54, 77.64, 0.71, undefined, { m: 72, tiles: 179, v: 77 });
    g.disk(c.edge, [0, 0, 79.35], 55.37, 60.15, 0.61, 0.28, undefined, { m: 72 });
    g.disk(c.shell, [0, 0, 81.93], 55.51, 60.53, 2.35, 1.05, undefined, { m: 72 });
    const back = s.at([0, 0, -60.5], mul(Z, -1), mul(X, -1));
    back.disk(c.shell, O, 10.35, 78.16, 1.16, 0.61, 1.04);
    ports(back.place([0, 0, 1.22]), c, 83);
    logo(s.place([0, 0, 60.88]), c, 49.67);
    const pad = g.place([0, -22.3, 84.34]);
    controls(pad, c, false);
    pad.torus(c.text, [0, 53, 0.04], Z, 2.6, 2.6, 0.47, { m: 8, steps: 20, ao: false });
    pad.line(c.text, [[-2.5, 55.5, 0.04], [2.5, 50.5, 0.04]], 0.48);
    return;
  }
  // Era 300 is a shallow hourglass in plan. The front baffle projects
  // independently of the two larger lateral grilles and recessed waist.
  const section = (k, rows, tiles = 0) => {
    s.lathe(k, rows.map(([z, w, h, r, a]) => [z, w, h, r, a, (z + 61) * 0.46]), {
      m: 72, solid: true, tiles,
    });
  };
  section(c.wrap, [
    [-58.8, 0.02, 0.02, 0.018], [-58.8, 74, 44.75, 34],
    [-58.1, 78.9, 47.5, 35.58], [-56.6, 80.9, 49.26, 37],
    [-54, 82, 50.23, 38], [-48, 82.5, 50.62, 38.17],
    [-40, 82.16, 50.4, 38.1], [-30, 80.78, 49.95, 37.68], [-18, 77, 48.72, 37.34],
    [-8, 72, 46.64, 36.71], [0, 67.92, 43.88, 36], [2, 67, 43.5, 36], [2, 0.04, 0.04, 0.02],
  ], 188);
  s.disk(c.shell, [0, 0, -58.78], 74.56, 45.18, 0.82, 0.65, 35, { m: 68 });
  ports(s.at([0, 0, -59.72], mul(Z, -1), mul(X, -1)), c, 43);
  section(c.shell, [
    [1, 0.02, 0.02, 0.01], [1, 67.92, 43.91, 36], [4, 66.49, 43.26, 35.6],
    [8, 65.72, 43.04, 34.78], [14, 65.25, 43.34, 34], [21, 65.95, 44.1, 33.6],
    [28, 68.21, 45.06, 34.52], [38, 71.34, 46.26, 35.39],
    [43, 72.01, 46.52, 35.4], [44.4, 71.25, 46.17, 35.4], [44.4, 0.02, 0.02, 0.01],
  ]);
  s.disk(c.edge, [0, 0, 44.49], 71.52, 46.35, 0.71, 0.51, 35.45, { m: 64 });
  section(c.wrap, [
    [44.73, 0.02, 0.02, 0.01], [44.73, 71.4, 46.19, 35.4], [45.23, 72.04, 46.82, 35.61],
    [51, 72.48, 47, 35.83], [55, 72.23, 46.73, 35.62], [56.8, 71.71, 46.32, 35.47],
  ], 192);
  section(c.face, [
    [56.8, 71.71, 46.32, 35.47], [57.67, 70.53, 45.37, 35.08], [58.51, 63, 40, 30.48], [59.16, 40, 25.77, 20], [59.38, 0.02, 0.02, 0.01],
  ], 17);
  logo(s.place([0, 0, 59.57]), c, 12.1);
  const top = s.at([0, 44.55, 22.68], [0, 1, -0.103]);
  controls(top, c, true);
  const base = s.at([0, -49.34, -5], Y);
  base.lathe(c.shell, [
    [-2.28, 0.04, 0.04, 0.02], [-2.28, 44.17, 42.44, 18.1],
    [-1.38, 46.15, 43.55, 19.41], [0, 47.19, 44.5, 20.23],
    [3, 48, 45.69, 22], [8.13, 48.45, 46.13, 24], [9.24, 0.04, 0.04, 0.02],
  ], { m: 48, solid: true });
  base.disk(c.track, [0, 0, -2], 45, 42, 0.94, 0.6, 18);
}
