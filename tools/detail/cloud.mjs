import { O, pi, curve, sin, cos } from './loft.mjs';
import { placeCup, cushion } from './headphones.mjs';
import { padded, sides, sm, yoke, boom, slider } from './headset.mjs';
function mark(g, ink, w, z) {
  const p = (x, y) => [x * w, y * w, z - 0.0026 * (x * w) ** 2 - 0.0021 * (y * w) ** 2];
  const stroke = (a, r) =>
    g.line(
      ink,
      a.map((v) => p(...v)),
      w * r
    );
  stroke(
    [
      [-0.53, -0.08],
      [-0.39, 0.32],
    ],
    0.056
  );
  stroke(
    [
      [-0.16, -0.08],
      [-0.02, 0.32],
    ],
    0.056
  );
  stroke(
    [
      [-0.46, 0.104],
      [-0.11, 0.104],
    ],
    0.04
  );
  const tail = (cs) =>
    g.sweep(
      ink,
      curve(
        cs.map((t) => p(...t)),
        21
      ),
      (t) => [0.46, w * (0.016 + 0.041 * sin(t * pi))],
      { m: 8, cap: true, ao: false }
    );
  tail([
    [-0.99, -0.39],
    [-0.1, -0.54],
    [0.61, -0.34],
    [0.95, 0.49],
  ]);
  tail([
    [-0.31, 0.23],
    [0.46, 0.161],
    [0.67, -0.17],
    [1.01, -0.58],
  ]);
}
export function cloud(s, type) {
  const two = type === 2,
    alpha = type === 'alpha',
    three = type === 3;
  const trim = (_, i) => (i === 1 ? (two ? '7F838E' : '333438') : 'C8242D');
  const caseMat = s.mat('rubber', '1D1E21'),
    cavity = s.mat('velvet', '121215');
  const foam = s.mat('leather', '1D1D20'),
    strap = s.mat('leather', '1C1B1D');
  const frame = s.mat('metal', trim, 1.037),
    emblem = s.mat('matte', trim, 1.13),
    thread = s.mat('cloth', trim, 0.96);
  const seam = s.mat('metal', '39393C');
  const width = alpha ? 70 : 69,
    y = 11,
    h = 74,
    a = 1.353;
  padded(s, strap, thread, { w: width, h, y, r: 6.96, d: 14.7, a });
  for (let d of sides) {
    const { g } = placeCup(s, d, 43, -38.4, 0.333, 0.103);
    const w = three ? 36.49 : 35.1,
      H = three ? 46.28 : 44.35;
    cushion(g, s, w, H, -1.5, 20.93, { foam: { id: foam }, well: 0.54, piping: caseMat });
    g.lathe(
      caseMat,
      [
        [-2.1, w * 0.98, H * 0.99],
        [-1, w, H],
        [2.1, w, H],
        [4.8, w * 0.986, H * 0.981],
        [8.9, w * 0.94, H * 0.94],
        [12, w * 0.884, H * 0.89],
        [14.5, w * 0.82, H * 0.837],
        [15.8, w * 0.77, H * 0.79],
        [16, w * 0.73, H * 0.76],
        [16, w * 0.54, H * 0.61],
        [16, 0.04, 0.04],
      ],
      { m: 52 }
    );
    const ring = three ? 0.84 : 0.78;
    g.lathe(
      seam,
      [
        [13.3, w * ring, H * ring],
        [15.4, w * ring, H * ring],
        [16.46, w * (ring - 0.022), H * (ring - 0.022)],
        [16.36, w * (ring - 0.05), H * (ring - 0.05)],
      ],
      { m: 56 }
    );
    const r = ring - 0.051;
    g.lathe(
      cavity,
      [
        [15.9, w * r, H * r],
        [16.4, w * r, H * r],
        [16.55, w * (r - 0.021), H * (r - 0.021)],
      ],
      { m: 56 }
    );
    g.lathe(
      s.mat(three ? 'matte' : 'metal', three ? '28292A' : '1E1F21'),
      [
        [16.31, w * r, H * r],
        [16.66, w * (r - 0.02), H * (r - 0.02)],
        [17.33, w * (r - 0.05), H * (r - 0.06)],
        [18.24, w * 0.52, H * 0.518],
        [18.96, w * 0.36, H * 0.36],
        [19.25, w * 0.19, H * 0.19],
        [19.35, 0.06, 0.06],
      ],
      { m: 56 }
    );
    mark(g, emblem, three ? 15.8 : 18.7, 19.76);
    const mount = yoke(g, frame, caseMat, {
      w: w + (alpha ? 4.92 : 2.68),
      h: H + (alpha ? 10.2 : 8.44),
      z: alpha ? 10.24 : 7.7,
      pivot: -5.7,
      r: alpha ? 4.01 : 4.92,
      wide: 4.88,
      gap: alpha,
      arcAngle: 1.585,
    });
    const start = [d * width * sin(a), y + h * cos(a) - 1, -0.47];
    slider(s, d, caseMat, start, mount, { trim: seam, w: 15.36, d: 6.49, track: frame });
    s.sweep(
      caseMat,
      curve([[d * 69, 19, -7], [d * 66, 16, -24], [d * 58, 6, -20], g.pv([17 * d, 31, 4])], 15),
      1.26,
      { m: 8 }
    );
    if (d > 0) {
      boom(s, g, { foam: !three, tip: [-7, -72, 91], p: [-21, -33, 3.54], mouth: 1.011 });
      const jack = g.at([0, -43.2, 5], [0, -1, 0.123]);
      jack.disk(caseMat, O, 3.81, 3.81, 2.79, 1.13, undefined, sm);
      jack.disk(cavity, [0, 0, 2.85], 2.56, 2.55, 0.59, 0.28, undefined, sm);
    }
  }
}
