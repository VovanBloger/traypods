// Offline modelling helpers. Geometry is authored in the product's own coordinate
// frame, with Y up and Z towards the viewer. Only bounded data goes into a file.
import assert from 'node:assert/strict';
import { shade } from './occlusion.mjs';
export const X = [1, 0, 0],
  Y = [0, 1, 0],
  Z = [0, 0, 1],
  O = [0, 0, 0],
  pi = Math.PI,
  tau = 2 * pi;
export const plus = (a, ...bs) => bs.reduce((a, b) => a.map((n, j) => n + b[j]), a),
  mul = (a, d) => a.map((x) => x * d),
  minus = (a, b) => plus(a, mul(b, -1)),
  dot = (a, b) => a.reduce((s, x, i) => s + x * b[i], 0),
  len = (a) => Math.hypot(...a),
  norm = (a) => mul(a, 1 / (len(a) || 1)),
  cross = ([x, y, z], [i, j, k]) => [y * k - z * j, z * i - x * k, x * j - y * i];
export const mix = (a, b, t) => plus(mul(a, 1 - t), mul(b, t));
export const { sin, cos, sqrt, abs } = Math;
export function rgb(c) {
  if (typeof c === 'number') return [(c >> 16) & 255, (c >> 8) & 255, c & 255];
  if (typeof c === 'string') {
    assert(/^[abcdef0123456789]{6}$/i.test(c), c);
    return rgb(parseInt(c, 16));
  }
  assert(Array.isArray(c) && c.length === 3);
  return c.map((v) => Math.max(0, Math.min(255, Math.round(v))));
}
export const range = (n, fn) => Array.from({ length: n + 1 }, (_, i) => fn(i / n, i));
export const curve = ([a, b, c, d], n = 16) =>
  range(n, (t) => mix(mix(mix(a, b, t), mix(b, c, t), t), mix(mix(b, c, t), mix(c, d, t), t), t));
export const arc = (p, u, v, a = 0, b = tau, n = 48) =>
  range(n, (t) => {
    let th = a + (b - a) * t;
    return plus(p, mul(u, cos(th)), mul(v, sin(th)));
  });
export const kind = {
  matte: 0,
  metal: 1,
  gloss: 2,
  leather: 3,
  cloth: 4,
  braid: 5,
  grille: 6,
  led: 7,
  print: 8,
  bright: 9,
  rubber: 10,
  cane: 11,
  wood: 12,
  mesh: 13,
  redLed: 14,
  velvet: 15,
  glass: 16,
  pearl: 17,
  mirror: 18,
  timber: 19,
  turned: 20,
  lattice: 21,
  tolex: 22,
  perf: 23,
  tweed: 24,
  sponge: 25,
  halo: 26,
};
const level = (v) => Math.max(0, Math.min(1, v));
export const root = { p: O, u: X, v: Y, w: Z };
export function frame(p = O, u = X, v = Y, w = cross(u, v)) {
  return { p, u, v, w };
}
export const basis = (f, [x, y, z]) => plus(mul(f.u, x), mul(f.v, y), mul(f.w, z));
export const on = (f, ...p) => plus(f.p, basis(f, p));
export function axes(p, n, front = X) {
  n = norm(n);
  if (abs(dot(front, n)) > 0.99) front = abs(dot(n, Z)) < 0.99 ? Z : Y;
  const v = norm(cross(n, front));
  return frame(p, norm(cross(v, n)), v, n);
}
export function studio(source, camera, sortFaces = true) {
  const lines = source
    .toString('utf8')
    .split('\n')
    .filter((l) => l.startsWith('color '))
    .map((l) => l.split(' ').slice(1, 5).map(rgb));
  const materials = [],
    parts = [],
    n = lines.length;
  const mat = (type, color, scale = 1, offset = 0) => {
    assert(Object.hasOwn(kind, type), type);
    const code = [
      kind[type],
      ...lines.flatMap((line, i) => {
        let raw =
          typeof color === 'function'
            ? color(line, i)
            : typeof color === 'number' && color >= 0 && color < 4
              ? line[color]
              : color;
        return rgb(rgb(raw).map((a) => a * scale + offset));
      }),
    ];
    const j = materials.findIndex((v) => v.toString() === code.toString());
    if (j >= 0) return j;
    materials.push(code);
    return materials.length - 1;
  };
  function group(f = root) {
    const pv = (p) => plus(f.p, basis(f, p)),
      axis = (a) => basis(f, a);
    function place(origin, u = X, v = Y, w = cross(u, v)) {
      return group(frame(pv(origin), axis(u), axis(v), axis(w)));
    }
    function at(p, n = Z, u = X) {
      const t = axes(p, n, u);
      return place(p, t.u, t.v, t.w);
    }
    // Each ring has a centre, two local half axes, optional rounded corners,
    // a relative brightness and a V coordinate for the material pattern.
    function loft(k, geometry, { m = 36, tiles = 0, rect = false, ao = true, amount = 1, solid = false } = {}) {
      assert(k >= 0 && k < materials.length);
      let rings = geometry.map(([p, u, v, r, a = 1, t = 0]) => {
        if (r != null) rect = true;
        let radius = (x, d) => Math.max(1, Math.min(255, Math.round((255 * x) / Math.max(d, 0.001))));
        let corner =
          r == null
            ? [255, 255]
            : Array.isArray(r)
              ? r.map((x) => Math.max(1, Math.round(x * 255)))
              : [radius(r, len(u)), radius(r, len(v))];
        return { p: pv(p), u: axis(u), v: axis(v), corner, a: a * amount, t };
      });
      assert(rings.length >= 2 && rings.length <= 96 && m % 4 === 0 && m >= 8 && m <= 80);
      const winding = solid ? (dot(cross(f.u, f.v), f.w) < 0 ? 8 : 4) : 0;
      parts.push({ k, m, rect, tiles, rings, ao, winding });
      return parts.at(-1);
    }
    function lathe(k, profile, opts) {
      return loft(
        k,
        profile.map(([z, w, h = w, r, a = 1, t = 0]) => [[0, 0, z], [w, 0, 0], [0, h, 0], r, a, t]),
        opts
      );
    }
    function shell(k, p, n, profile, opts) {
      return at(p, n, opts?.along || X).lathe(k, profile, opts);
    }
    // Fully closed solid, softly bevelled profile. All sizes are half axes.
    function disk(k, p, w, h, d, bevel = 0.2, corner, opts = {}) {
      let b = Math.min(bevel, w * 0.62, h * 0.62, d * 0.98);
      let c = corner != null,
        r = (t) => (c ? Math.max(0.018, corner - t) : undefined);
      let ring = (z, off, a = 1) => [z, w - off, h - off, r(off), a, opts.v ? opts.v * ((z / d) * 0.5 + 0.5) : 0];
      let core = (z) => [z, 0.022, 0.022, c ? 0.019 : undefined, 1, 0];
      const edge = (sign) => [ring(sign * d, b), ring(sign * (d - b * 0.29), b * 0.29), ring(sign * (d - b), 0)];
      // A guard ring carries the plane normal right up to the chamfer.
      const guard = (z) =>
        !opts.low && Math.min(w, h) > 6 && d > 0.18 ? [ring(z, b + Math.min(0.4, Math.min(w, h) * 0.042))] : [];
      const end = opts.low ? [ring(d, b), ring(d - b, 0)] : edge(1);
      return place(p).lathe(
        k,
        [
          core(-d),
          ...guard(-d),
          ...(opts.low ? [ring(-d, b), ring(-d + b, 0)] : edge(-1)),
          ...end.reverse(),
          ...guard(d),
          core(d),
        ],
        { solid: true, ...opts }
      );
    }
    function puck(k, p, n, w, h, d, b = 0.22, opts = {}) {
      return at(p, n, opts.along || X).disk(k, O, w, h, d, b, undefined, opts);
    }
    function ball(k, p, w, h, d, { steps = 10, ...opts } = {}) {
      return place(p).lathe(
        k,
        range(steps, (t) => {
          let a = (t - 0.5) * (pi - 0.006);
          return [d * sin(a), w * cos(a), h * cos(a), undefined, 1, t * (opts.v || 0)];
        }),
        { solid: true, ...opts }
      );
    }
    function sweep(k, points, r, { ref = Z, m = 12, closed = false, cap = false, ...opts } = {}) {
      let last = ref;
      const profile = points.map((p, i) => {
        const tangent = norm(
          minus(
            points[i + 1 === points.length ? (closed ? 1 : i) : i + 1],
            points[i === 0 ? (closed ? points.length - 2 : 0) : i - 1]
          )
        );
        if (abs(dot(tangent, last)) > 0.985) last = abs(tangent[1]) > 0.985 ? X : Y;
        const v = norm(cross(tangent, last)),
          u = norm(cross(v, tangent));
        last = u;
        const r0 = typeof r === 'function' ? r(i / (points.length - 1), i) : r;
        let [w, h = w, c, a = 1] = Array.isArray(r0) ? r0 : [r0];
        return [p, mul(u, w), mul(v, h), c, a, ((opts.v || 0) * i) / (points.length - 1)];
      });
      if (cap) {
        const tip = ([p, u, v, c]) => [p, mul(u, 0.015), mul(v, 0.015), c && 0.008];
        profile.push(tip(profile.at(-1)));
        profile.unshift(tip(profile[0]));
      }
      return loft(k, profile, { m, ...opts });
    }
    function bar(k, a, b, r, opts = {}) {
      return sweep(k, [a, b], r, { m: 8, cap: true, ...opts });
    }
    function torus(k, p, n, a, b, r, { m = 12, steps = 48, ...opts } = {}) {
      const g = at(p, n, opts.along || X);
      return g.sweep(k, arc(O, mul(X, a), mul(Y, b), 0, tau, steps), r, { closed: true, m, ref: Z, ...opts });
    }
    function line(k, points, r, opts = {}) {
      return sweep(k, points, r, { m: 8, cap: true, ao: false, ...opts });
    }
    // An extruded stroke in a local plane. Used for debossed legends,
    // narrow vent openings and small embossed details.
    function label(k, paths, p, w, h, r, curveZ = () => 0, opts = {}) {
      for (const path of paths) {
        let points = path.map(([x, y]) => plus(p, [x * w, y * h, curveZ(x * w, y * h)]));
        line(k, points, r, opts);
      }
    }
    return { loft, lathe, shell, place, at, disk, puck, ball, sweep, bar, torus, line, label, pv, axis };
  }
  function finish({ quick = false } = {}) {
    assert(
      n >= 1 && n <= 12 && materials.length <= 80 && parts.length <= 400 && parts.length > 0,
      JSON.stringify({ n, materials: materials.length, parts: parts.length })
    );
    const c = [],
      b = (...vs) => {
        for (let x of vs) {
          assert(x >= 0 && x <= 255 && Number.isInteger(x), String(x));
          c.push(x);
        }
      };
    const short = (x) => {
      let v = Math.round(x);
      assert(Number.isFinite(x) && v >= -32768 && v <= 32767, String(x));
      b(v & 255, (v >> 8) & 255);
    };
    // Bound the whole sweep rather than correcting the scale per frame.
    // The support function of a rounded rectangle is a box plus an ellipse.
    const [yaw, pitch, scale, travel] = camera;
    let peak = 0;
    for (let i = 0; i <= 64; i++) {
      let t = i / 64,
        alpha = yaw + travel * t;
      for (let beta of [pitch, pitch + 0.038]) {
        const a = cos(alpha),
          b = sin(alpha),
          c = cos(beta),
          d = sin(beta);
        const project = ([x, y, z]) => [x * a + z * b, y * c - d * (z * a - x * b), y * d + c * (z * a - x * b)];
        for (const part of parts)
          for (let ring of part.rings) {
            const [rx, ry] = ring.corner.map((n) => n / 255);
            let p = project(ring.p),
              u = project(ring.u),
              v = project(ring.v);
            const radius = (j) =>
              abs(u[j]) * (1 - rx) + abs(v[j]) * (1 - ry) + sqrt((rx * u[j]) ** 2 + (ry * v[j]) ** 2);
            const limit = Math.max(abs(p[0]) + radius(0), abs(p[1]) + radius(1));
            peak = Math.max(peak, (limit * 1870) / (1870 - p[2] - radius(2)));
          }
      }
    }
    const fit = Math.min(scale, 96.3 / peak);
    for (let x of [yaw, pitch, fit, travel]) short(x * 1000);
    assert.equal(camera.length, 4);
    b(n, materials.length);
    short(parts.length);
    for (let a of materials) b(...a);
    let vertices = 0;
    if (!quick) shade(parts.filter((part) => materials[part.k][0] !== 16));
    // Clear polycarbonate must follow solid inserts, relief and hinges.
    // Opaque parts near the centre of the camera sweep hide the expensive
    // broad surfaces behind them. Emit those parts first, retaining source
    // order for coplanar details, then composite glass in authored order.
    for (const group of parts) {
      const rows = group.rings;
      let p = mul(
        rows.reduce((sum, r) => plus(sum, r.p), O),
        1 / rows.length
      );
      const a = yaw + 0.5 * travel;
      const depth = p[1] * sin(pitch) + (p[2] * cos(a) - p[0] * sin(a)) * cos(pitch);
      group.depth = materials[group.k][0] === 16 ? -9999 : sortFaces ? Math.round(depth * 8) : 0;
    }
    parts.sort((a, b) => b.depth - a.depth);
    for (const { k, m, rect, tiles, rings, ao, winding } of parts) {
      const bake = ao && !quick && materials[k][0] !== 16;
      vertices += m * rings.length;
      b(k, m, rings.length, Number(rect) + 2 * Number(bake) + winding);
      short(32 * tiles);
      for (let { p, u, v, corner, a, t, light } of rings) {
        for (let x of [...p, ...u, ...v]) short(x * 128);
        b(...corner);
        short(32 * t);
        if (!bake) {
          b(Math.round(255 * level(a)));
          continue;
        }
        for (let i = 0; i < m; i += 2) {
          const oc = (j) => Math.round(15 * level((a * light[j] - 0.25) / 0.75));
          b(oc(i) | (oc(i + 1) << 4));
        }
      }
    }
    const prefix = Buffer.from([84, 80, 68, 50, source.length & 255, source.length >> 8]);
    const file = Buffer.concat([prefix, source, Buffer.from(c)]);
    assert(vertices <= 48000 && file.length <= 65536, JSON.stringify({ vertices, size: file.length }));
    return { file, vertices, parts: parts.length, paints: n };
  }
  return { ...group(), mat, finish, palette: lines, materials, parts };
}
