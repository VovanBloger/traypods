import { X, Y, Z, O, pi, mul, curve, sin, cos } from './loft.mjs';

import { paints } from './pro.mjs';
import { arch, cushion, placeCup } from './headphones.mjs';
import { legend } from './lettering.mjs';
const micro = { m: 12, low: true, ao: false },
  sm = { m: 24, ao: false },
  mid = { m: 40, ao: false };
export function transparent(s, seriesA) {
  const c = paints(s),
    loop = s.mat('matte', 0, 0.945),
    bezel = s.mat('metal', 0, 0.893),
    plate = s.mat('matte', 1),
    line = s.mat('metal', 1, 0.66, 5),
    alloy = s.mat('bright', 0, 0.742, 15),
    lid = s.mat('glass', 'F1F5FD'),
    glass = s.mat('glass', 1, 0.64, 94),
    shadow = s.mat('glass', '8E979F'),
    ribbon = s.mat('rubber', '303034'),
    red = s.mat('print', 'DA222D'),
    port = s.mat('perf', 1, 0.64, 15),
    white = s.mat('print', 'F3F3F6');
  const W = 69.89,
    H = 76.26,
    y0 = 9.8,
    t0 = 0.756,
    t1 = 1.468;
  arch(s, loop, { w: W, h: H, y: y0, start: -t0, end: t0, r: 3.95, d: 12.86, c: 0.82, m: 20 });
  arch(s, c.pad, {
    w: W,
    h: H,
    y: y0,
    start: -t0 + 0.055,
    end: t0 - 0.055,
    r: (t) => 5.73 * Math.min(1, 0.1 + sin(t * pi) * 4),
    d: (t) => 11.54 * Math.min(1, 0.12 + sin(t * pi) * 3.52),
    offset: (t) => -5.815 - 0.98 * sin(t * pi),
    c: 1,
    n: 36,
    m: 20,
  });
  for (let q of [-1, 1]) {
    arch(s, loop, { w: W, h: H, y: y0, start: q * t0, end: q * t1, r: 5.146, d: 13.8, c: 0.91, m: 20, n: 26 });
    const end = [q * W * sin(t1), y0 + H * cos(t1), 0],
      start = [q * W * sin(t0), y0 + H * cos(t0), 0];
    const joint = s.at(start, [q * 0.721, -0.693, 0], Z);
    joint.disk(bezel, O, 13.76, 5.11, 0.733, 0.547, 4.86, sm);
    const lug = s.at(end, [q * 0.11, -0.994, 0], Z);
    lug.disk(loop, O, 13.821, 5.16, 3.776, 3.35, 4.66, { m: 32 });
    lug.disk(alloy, [0, 0, 3.3], 5.61, 3.16, 1.82, 0.45, 1.27, sm);
    lug.disk(c.dark, [0, 0, 4.27], 4.986, 2.7, 1.14, 0.71, 0.961, sm);
    const { g } = placeCup(s, q, 36.68, -33.8, seriesA ? 0.436 : 0.486, 0.06);
    const w = seriesA ? 33.03 : 35.36,
      h = 44.38,
      corner = seriesA ? 22.13 : 17.11;
    const link = curve(
      [lug.pv([0, 0, 5]), lug.pv([0, 0, 13]), g.pv([0, 48.11, 11.47]), g.pv([0, 47.14, 15.72])],
      14
    );
    const tail = curve([link.at(-1), g.pv([0, 46.928, 19.4]), g.pv([0, 43.7, 19.38]), g.pv([0, 34.11, 19.32])], 12);
    s.sweep(ribbon, [...link, ...tail.slice(1)], [4.78, 1.83, 0.62], { m: 12, ref: Z, cap: true });
    cushion(g, s, w - 0.64, h - 0.19, 0, 19.447, {
      rect: corner + 2.35,
      foam: { id: c.pad },
      piping: c.black,
      well: 0.535,
    });
    g.disk(c.dark, O, w - 0.97, h - 0.98, 1.65, 0.93, corner, { m: 48 });
    g.disk(bezel, [0, 0, 7.593], w, h, 6.816, 2.12, corner, { m: 60 });
    g.disk(alloy, [0, 0, 14.08], w - 1.83, h - 2.03, 0.71, 0.64, corner - 1.83, mid);
    g.disk(loop, [0, 0, 14.63], w - 2.21, h - 2.4, 0.42, 0.36, corner - 2.19, mid);
    g.disk(c.label, [q * -23.75, 31.21, 15], 2.7, 2.7, 0.67, 0.47, undefined, sm);
    const a = g.at([q * w, 0, 7.13], [q, 0, 0], Y);
    a.disk(line, [13.8, 0, 0], 6.04, 2.94, 0.43, 0.32, 2.7, sm);
    a.disk(c.housing, [13.8, 0, 0.22], 5.42, 2.66, 1.34, 1.21, 2.4, sm);
    a.disk(c.black, [-3.4, 0, 0.16], 6.15, 1.42, 0.48, 0.41, 0.646, sm);
    a.disk(alloy, [-3.4, 0, 0.53], 5.81, 1.21, 0.78, 0.69, 0.41, sm);
    a.disk(c.dark, [-16.5, 0.13, 0.15], 0.723, 0.82, 0.45, 0.27, undefined, micro);
    const b = g.at([0, -h, 7.2], mul(Y, -1), X);
    b.disk(c.dark, [-1, 0, 0.04], 4.7, 1.46, 0.56, 0.3, 1.36, sm);
    b.disk(bezel, [-1, 0, 0.45], 3.92, 0.34, 0.28, 0.21, 0.21, micro);
    b.disk(c.dark, [11, 0, 0.05], 1.93, 1.93, 0.49, 0.42, undefined, sm);
    const r = seriesA ? 28.43 : 28.62,
      t = seriesA ? 34.97 : 35.94;
    const o = seriesA ? 24.1 : 27.8;
    g.disk(line, [0, 0, 15.09], r - 0.48, t - 0.48, 0.53, 0.46, o - 0.48, mid);
    g.disk(plate, [0, 0, 18.72], r - 1.22, t - 1.22, 3.71, 1.5, o - 1.22, { m: 52 });
    g.disk(plate, [0, 0, 22.9], r - 2.4, t - 2.4, 0.842, 0.62, o - 2.4, mid);
    g.lathe(
      shadow,
      [
        [15.1, r - 0.21, t - 0.21, o - 0.21],
        [15.5, r, t, o],
        [21.72, r, t, o],
        [23.71, r - 0.58, t - 0.58, o - 0.58],
      ],
      { m: 56 }
    );
    g.lathe(
      lid,
      [
        [15.01, r - 0.14, t - 0.14, o - 0.14],
        [16.3, r + 0.1, t + 0.1, o + 0.1],
        [22.15, r + 0.1, t + 0.1, o + 0.1],
        [23.15, r - 0.12, t - 0.12, o - 0.12],
        [24.51, r - 1.03, t - 1.03, o - 1.03],
      ],
      { m: 56 }
    );
    if (seriesA) {
      g.disk(line, [0, -1, 23.8], 15.85, 20.93, 0.28, 0.17, 13.9, mid);
      g.disk(plate, [0, -1, 24.02], 15.28, 20.39, 0.26, 0.2, 13.4, mid);
      g.disk(port, [0, -1, 24.29], 10.85, 10.86, 0.137, 0.11, undefined, { m: 36, tiles: 16, ao: false });
      g.disk(plate, [0, -1, 24.46], 9.88, 9.88, 0.18, 0.13, undefined, sm);
      g.disk(line, [q * 23, 0, 23.8], 1.48, 7.3, 0.4, 0.21, 0.79, sm);
    } else {
      for (let d of [-1, 1]) {
        g.disk(line, [0, 8.77 * d, 23.68], 6.885, 6.885, 0.4, 0.29, undefined, sm);
        g.disk(port, [0, 8.77 * d, 24.02], 6.51, 6.51, 0.26, 0.18, undefined, { m: 40, ao: false, tiles: 17 });
        g.line(
          line,
          [
            [0, d * 16.31, 23.85],
            [0, d * 18.6, 23.85],
            [-d * 4, d * 22.2, 23.85],
          ],
          0.33,
          { m: 8, ao: false }
        );
      }
      g.disk(line, [q * 25.37, 0, 23.82], 1.14, 4.15, 0.38, 0.263, 0.54, micro);
      g.disk(q === 1 ? red : white, [q * 24.47, 0.76, 24.21], 1.85, 3.28, 0.341, 0.21, 0.34, micro);
      g.disk(line, [-q * 21.53, 4.13, 23.76], 0.776, 7.46, 0.312, 0.21, 0.65, micro);
      g.disk(c.dark, [-q * 21.53, 4.13, 23.99], 0.418, 6.8, 0.25, 0.23, 0.37, micro);
    }
    for (let [x, y] of [
      [-15, 17],
      [12.21, -21.7],
      [-17.64, -15],
      [7, 24],
      [17.81, 9],
      [-16.23, -9.11],
    ]) {
      g.disk(alloy, [q * x, y, 23.727], 1.21, 1.21, 0.33, 0.24, undefined, micro);
      g.disk(c.black, [q * x, y, 23.995], 0.731, 0.731, 0.295, 0.2, undefined, micro);
    }
    g.disk(glass, [0, 0, 24.87], r - 1.14, t - 1.14, 0.671, 0.594, o - 1.14, { m: 52, ao: false });
    g.lathe(
      alloy,
      [
        [25.13, r - 1.24, t - 1.24, o - 1.24],
        [25.41, r - 1.67, t - 1.67, o - 1.67],
      ],
      mid
    );
    const word = g.place([q * 11.7, 0.64, 24.574], mul(Y, -q), mul(X, q));
    legend(word, line, 'NOTHING', O, 13.51, 1.623, 0.196);
  }
}
