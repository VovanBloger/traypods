// Bake light accessibility once per vertex. No ambient-occlusion passes run
// on the user's PC. Fibonacci-distributed orthographic views sample both
// hemispheres so mirrored objects and dual-sided bands need no special case.
const { hypot, sin, cos, min, max, floor, ceil, abs, PI, sqrt } = Math;
export function shade(parts) {
  const coord = [],
    tri = [],
    track = [];
  for (const { rings, m, rect } of parts) {
    const begin = coord.length / 3;
    const q = m / 4;
    for (const r of rings) {
      const idx = coord.length / 3;
      r.light = [];
      for (let i = 0; i < m; i++) {
        let theta = rect ? ((floor(i / q) + (i % q) / (q - 1)) * PI) / 2 : (i / m) * PI * 2;
        const cx = r.corner[0] / 255,
          cy = r.corner[1] / 255;
        let s = cos(theta),
          t = sin(theta);
        if (rect) {
          s = s * cx + (1 - cx) * (i >= q && i < 3 * q ? -1 : 1);
          t = t * cy + (1 - cy) * (i >= 2 * q ? -1 : 1);
        }
        for (let j = 0; j < 3; j++) coord.push(r.p[j] + r.u[j] * s + r.v[j] * t);
        let a = idx + i,
          b = idx + ((i + 1) % m);
        if (idx !== begin) tri.push(a - m, b - m, b, a - m, b, a);
      }
    }
    track.push({ rings, m, begin });
  }
  const size = 420,
    N = coord.length / 3,
    p = new Float32Array(coord),
    xyz = new Float32Array(p.length);
  const dep = new Float32Array(size * size),
    light = new Float32Array(N),
    weight = new Float32Array(N);
  const normal = new Float32Array(p.length);
  for (let { rings, m, begin } of track) {
    for (let j = 0; j < rings.length; j++) {
      for (let i = 0; i < m; i++) {
        let q = begin + j * m + i;
        const a = 3 * (i === 0 ? q + m - 1 : q - 1),
          b = 3 * (i === m - 1 ? q - m + 1 : q + 1);
        const c = 3 * (j === 0 ? q : q - m),
          d = 3 * (j === rings.length - 1 ? q : q + m);
        const u = p[b] - p[a],
          v = p[b + 1] - p[a + 1],
          w = p[b + 2] - p[a + 2],
          x = p[d] - p[c],
          y = p[d + 1] - p[c + 1],
          z = p[d + 2] - p[c + 2];
        const nx = v * z - w * y,
          ny = w * x - u * z,
          nz = u * y - v * x,
          r = hypot(nx, ny, nz) || 1;
        normal.set([nx / r, ny / r, nz / r], q * 3);
      }
    }
  }
  const views = 72;
  for (let view = 0; view < views; view++) {
    const a = view * PI * (3 - sqrt(5)),
      b = ((view + 0.5) / views) * 2 - 1,
      c = sqrt(1 - b * b),
      s = sin(a),
      t = cos(a);
    dep.fill(-1000);
    for (let i = 0; i < p.length; i += 3) {
      const x = p[i],
        y = p[i + 1],
        z = p[i + 2],
        k = t * z - x * s;
      xyz[i] = (t * x + s * z) * 1.7 + size / 2;
      xyz[i + 1] = (c * y - b * k) * 1.7 + size / 2;
      xyz[i + 2] = k * c + y * b;
    }
    for (let h = 0; h < tri.length; h += 3) {
      let i = tri[h] * 3,
        j = tri[h + 1] * 3,
        k = tri[h + 2] * 3;
      let x = xyz[i],
        y = xyz[i + 1],
        z = xyz[i + 2],
        ux = xyz[j] - x,
        uy = xyz[j + 1] - y,
        uz = xyz[j + 2] - z,
        vx = xyz[k] - x,
        vy = xyz[k + 1] - y,
        vz = xyz[k + 2] - z;
      let det = ux * vy - uy * vx;
      if (abs(det) < 1e-5) continue;
      const l = max(0, ceil(min(x, x + ux, x + vx))),
        r = min(size - 1, floor(max(x, x + ux, x + vx)));
      const u = max(0, ceil(min(y, y + uy, y + vy))),
        d = min(size - 1, floor(max(y, y + uy, y + vy)));
      const a1 = vy / det,
        b1 = -uy / det;
      for (let yi = u; yi <= d; yi++) {
        let a = (l - x) * a1 - ((yi - y) * vx) / det,
          f = (l - x) * b1 + ((yi - y) * ux) / det,
          idx = yi * size + l;
        for (let xi = l; xi <= r; xi++, idx++, a += a1, f += b1) {
          if (f < 0 || a < 0 || a + f > 1) continue;
          let h = z + uz * a + vz * f;
          if (h > dep[idx]) dep[idx] = h;
        }
      }
    }
    for (let j = 0; j < N; j++) {
      let i = j * 3;
      const nd = abs(normal[i + 1] * b + (t * normal[i + 2] - s * normal[i]) * c);
      weight[j] += nd;
      const at = floor(xyz[i + 1] + 0.5) * size + floor(xyz[i] + 0.5);
      let gap = dep[at] - xyz[i + 2];
      if (gap < 0.26 + 0.38 / (nd + 0.05)) light[j] += nd;
    }
  }
  for (const { rings, m, begin } of track) {
    function openness(j, i) {
      let k = begin + m * j + ((i + m) % m);
      return weight[k] < 0.0001 ? 1 : min(1, (light[k] * 2.02) / weight[k]);
    }
    for (let [j, r] of rings.entries()) {
      for (let i = 0; i < m; i++) {
        let v =
          0.46 * openness(j, i) +
          0.2 * (openness(j, i - 1) + openness(j, i + 1)) +
          0.07 * (openness(max(j - 1, 0), i) + openness(min(j + 1, rings.length - 1), i));
        r.light.push(0.36 + 0.64 * sqrt(v));
      }
    }
  }
}
