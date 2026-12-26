// THE PAGE'S HEAD, DRAWN BY THE BROWSER (docs/console-face.md 5g, "The head on a canvas"): the engine decides the pose (yaw, pitch, mouth, blink, mood, character: head_view.c1f writes them as the
// `head` value of one canvas DomNode) and this module draws it: the console's own renderer (faceparam.py `FaceR`, headrender.py `Head3D._map`: the ellipsoid turned by yaw and pitch, the jaw taper
// iterated three times, the ear plates, the light, the fixed dither) in plain JavaScript, cell for cell the same frames as the console's (tests/fixtures/face/golden.json, golden3d.json),
// written as the rows of text on a <canvas>. Nothing runs between two changes of the pose: there is no animation loop, and a hidden page draws nothing.
//
//   new HeadCanvas(canvas)          draws on `canvas`; `set(v)` takes the value of the DomNode's `head`: {K, ck, W, H, vb, P, yaw, pitch, fill} or null (clear)
//   HeadFace(K, W, H)               the renderer of one character at one grid: `rows(pose, yaw, pitch)` -> {g, a} (two layers of H strings of W cells: the head's, and the accent cells')
//
// K is the character's constants (the vulcan's where it has none: head_view.c1f `HeadView.K`), W x H the grid, P the pose [eyes, look, look down, brow raise, brow tilt, mouth curve, mouth open],
// yaw and pitch whole degrees. The head turns only where the console's does: a head with SQUARENESS 1 (an ellipsoid); a squared head (Bit) is drawn flat, with its antenna.

export const RAMP = " .'`:-~=+*oxX#%@";
const EDGE_FADE = [0.40, 0.65, 0.85], EDGE_DROP = [0.45, 0.15, 0.0], BUCKET_DEG = 15.0;       // the console's (faceparam.py): how much of its brightness each ring keeps, the share of its cells the dither empties, the dither's pose bucket
const LGT = (() => { const l = [-0.45, -0.55, 0.70], n = Math.hypot(...l); return l.map((c) => c / n); })(), LIGHT_GAIN = 0.55;    // headrender.py: the light and how much the turn changes the shading
const TANGENT = 0.03, SILH_Z = 0.04, FILL_R = 2, EAR_Z = -0.05, FAR_EYE_HIDE = [40.0, 60.0];
const RAD = 0.017453292519943295;
const clamp = (x, a = 0.0, b = 1.0) => Math.max(a, Math.min(b, x));
const smooth = (e0, e1, x) => { const t = clamp((x - e0) / (e1 - e0)); return t * t * (3 - 2 * t); };

/** the fixed dither: a number in 0..1 from the cell and the pose bucket (faceparam.py `rnd`), never from the time. The product is wider than 32 bits, so it is done in BigInt. */
export function rnd(i, j, bx = 0, by = 0) {
  let h = (BigInt(i) * 73856093n) ^ (BigInt(j) * 19349663n) ^ (BigInt(bx) * 83492791n) ^ ((BigInt(by) * 2654435761n) & 0xFFFFFFFFn);
  h = ((h ^ (h >> 13n)) * 1274126177n) & 0xFFFFFFFFn;
  return Number((h ^ (h >> 16n)) & 0xFFFFn) / 65536.0;
}
const bucket = (yaw, pitch) => [Math.round(yaw / BUCKET_DEG), Math.round(pitch / BUCKET_DEG)];

/** the silhouette's outer rings: [[cell, ring]] with ring 1, 2, 3 = the Chebyshev distance 1..3 from the outside (the grid's border is outside); a cell of `thin` (an ear) fades only at its own outline */
function edgeRings(mask, W, H, thin) {
  const erode = (m) => {
    const o = new Uint8Array(W * H);
    for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) {
      if (!m[j * W + i]) continue;
      let all = 1;
      for (let dj = -1; dj <= 1 && all; dj++) for (let di = -1; di <= 1; di++) { const jj = j + dj, ii = i + di; if (jj < 0 || jj >= H || ii < 0 || ii >= W || !m[jj * W + ii]) { all = 0; break; } }
      o[j * W + i] = all;
    }
    return o;
  };
  const out = []; let cur = mask;
  for (let ring = 1; ring <= 3; ring++) {
    const nxt = erode(cur);
    for (let k = 0; k < W * H; k++) if (cur[k] && !nxt[k] && (ring === 1 || !(thin && thin[k]))) out.push([k, ring]);
    cur = nxt;
  }
  return out;
}

/** a cell's ramp code: the brightness in the ramp (dimmer below the mouth, every second row dimmer), plus 16 for an accent cell; blank cells are -1 */
function ch(j, v, b, acc) {
  if (v > 0.62) b *= 0.8;
  if (j % 2 === 1) b *= 0.88;
  return Math.trunc(clamp(b) * (RAMP.length - 1)) + (acc ? 16 : 0);
}

/** one character at one grid: the texture of the face before the pose (faceparam.py `FaceR.__init__`), then a frame for any pose and turn */
export class HeadFace {
  constructor(K, W, H) {
    this.K = K; this.W = W; this.H = H; this.maps = new Map(); this.frames = new Map();
    this.jaw = (v) => 1.0 - K.JAW_TAPER * smooth(0.0, 1.0, (v - K.JAW_FROM) / (K.JAW_TO - K.JAW_FROM));
    this.turns = (K.SQUARENESS ?? 1.0) === 1.0;
    const n = W * H;
    this.pre = new Float64Array(n).fill(NaN); this.acc = new Uint8Array(n); this.ear = new Float64Array(n).fill(-1); this.base = new Int8Array(n).fill(-1);
    const sq = (K.SQUARENESS ?? 1.0) !== 1.0, pw = 2.0 * (K.SQUARENESS ?? 1.0);
    for (let j = 0; j < H; j++) {
      const v = (j + 0.5 - H / 2) / (H / 2), jaw = this.jaw(v);
      for (let i = 0; i < W; i++) {
        const u = (i + 0.5 - W / 2) / (W / 2), k = j * W + i;
        const hx = u / (K.HEAD_A * jaw), hy = (v - K.HEAD_CY) / K.HEAD_B;
        let d = hx * hx + hy * hy;
        if (sq) d = Math.pow(Math.pow(Math.abs(hx), pw) + Math.pow(Math.abs(hy), pw), 2.0 / pw);
        if (d > 1.0) { const eb = this.earB(u, v); if (eb !== null) { this.ear[k] = eb; this.base[k] = ch(j, v, eb, false); } continue; }
        let b = K.BODY_B + K.BODY_SHADE * (0.30 * (-hx * 0.7 - hy * 0.5) + 0.25 * (1 - d));
        const au = Math.abs(u); let acc = false;
        if (v > -0.02 && v < 0.14 && au > 0.20 && au < 0.34) b = Math.min(1.0, b + K.CHEEKBONE);
        else if (v >= 0.14 && v < 0.24 && au > 0.17) b = Math.max(0.0, b - K.CHEEKBONE);
        const nb = K.NOSE_BUMP, ns = K.NOSTRIL;
        if (au < nb[3] && nb[0] < v && v < nb[1]) b = Math.min(1, b + nb[2]);
        if (ns[1] > 0 && Math.abs(u + 0.025) < ns[1] && Math.abs(v - ns[0]) < ns[2] && au > 0.028) b = 0.12;
        for (const [cu, cv, rx, ry, ab] of K.ACCENT) if (((u - cu) / rx) ** 2 + ((v - cv) / ry) ** 2 < 1) { b = ab; acc = true; }
        const c = K.CURL;
        if (c[2] > 0) { const dx = u - c[0], dy = v - c[1]; if (Math.abs(Math.hypot(dx, dy) - c[2]) < c[3] / 2 && !(dx > 0 && dy > 0 && dy < dx * 0.9)) { b = 0.12; acc = false; } }
        this.pre[k] = b; this.acc[k] = acc ? 1 : 0; this.base[k] = ch(j, v, b, acc);
      }
    }
    this.up = this.cells(K.UP_BOX); this.lo = this.cells(K.LO_BOX);
    const mask = new Uint8Array(n), thin = new Uint8Array(n);
    for (let k = 0; k < n; k++) { mask[k] = (!Number.isNaN(this.pre[k]) || this.ear[k] >= 0) ? 1 : 0; thin[k] = this.ear[k] >= 0 ? 1 : 0; }
    this.rings = edgeRings(mask, W, H, thin);
    this.arms = this.armCells();
  }

  /** the head's half width (u) at row v: the tapered ellipse; 0 outside it */
  headEdge(v) { const K = this.K, hy = (v - K.HEAD_CY) / K.HEAD_B; return Math.abs(hy) >= 1.0 ? 0.0 : K.HEAD_A * this.jaw(v) * Math.sqrt(1.0 - hy * hy); }
  /** the brightness of the leaf ear at (u, v) outside the head, or null */
  earB(u, v) {
    const K = this.K;
    if (!(K.EAR_W > 0) || !(K.EAR_V0 <= v && v <= K.EAR_V1)) return null;
    const t = (K.EAR_V1 - v) / (K.EAR_V1 - K.EAR_V0), e = this.headEdge(v), au = Math.abs(u), lo = e + K.EAR_LEAN * Math.pow(t, 1.5);
    const hi = lo + K.EAR_W * (K.EAR_ROUND ? Math.sqrt(1.0 - (2 * t - 1) ** 2) : Math.pow(1.0 - t, 0.7));
    if (au <= e || !(lo <= au && au <= hi)) return null;
    return (au < lo + 0.012 || au > hi - 0.012) ? 0.28 : 0.62 - 0.14 * t;
  }
  /** the cells of the texture whose (|u|, v) lie in a box [|u| from, |u| to, v from, v to]: [cell, u, v] */
  cells(box) {
    const [a, z, v0, v1] = box, W = this.W, H = this.H, out = [];
    for (let j = 0; j < H; j++) {
      const v = (j + 0.5 - H / 2) / (H / 2); if (!(v0 <= v && v <= v1)) continue;
      for (let i = 0; i < W; i++) { const u = (i + 0.5 - W / 2) / (W / 2), au = Math.abs(u); if (a <= au && au <= z && !Number.isNaN(this.pre[j * W + i])) out.push([j * W + i, u, v]); }
    }
    return out;
  }

  /** the brows and the eyes at (u, v) (faceparam.py `paint_up`); p = [eyes, look, lookv, browr, brows, ew, cross, curve]; the eye on side `skip` is not drawn */
  paintUp(u, v, b, p, skip) {
    const K = this.K, [eyes, look, lookv, browr, brows, ew, cross, curve] = p, shape = K.EYE_SHAPE ?? 2.0, arch = K.EYE_ARCH ?? 0.0, droop = K.EYE_DROOP ?? 0.0, line = K.EYE_LINE ?? 0.012;
    for (const s of [-1, 1]) {
      const bx = u - s * K.EYE_U, bs = bx * s;
      const ln = K.BROW_V - 0.05 * browr + 0.45 * brows * bs - K.BROW_SLANT * bs - K.BROW_ARCH * (1.0 - Math.min(1.0, (bs / K.BROW_REACH) ** 2));
      if (Math.abs(bx) < K.BROW_REACH && Math.abs(v - ln) < K.BROW_THICK) b = 0.12;
    }
    for (const s of [-1, 1]) {
      if (s === skip) continue;
      const ex = (u - s * K.EYE_U) / K.EYE_RX, ey = (v - K.EYE_V) / ew;
      let ez = ey;
      if (arch || droop) { const w = eyes > 0.25 ? clamp((curve - 0.3) / 0.4) : 0.0; ez = (ez - arch * w * (ex * ex - 0.5) - droop * brows * (ex * s)) * (1.0 + 0.8 * w); }
      if (shape === 2.0 ? (ex * ex + ez * ez < 1) : (Math.pow(Math.abs(ex), shape) + Math.pow(Math.abs(ez), shape) < 1)) {
        b = eyes > 0.25 ? K.EYE_WHITE : 0.15;
        if (eyes > 0.25) {
          const cx = u - s * K.EYE_U - look * 0.05 + s * cross * 0.07, cy = v - K.EYE_V - 0.02 * lookv, sl = K.SLIT_HALF, gl = K.GLINT;
          if (sl[0] > 0 ? (Math.abs(cx) < sl[0] && Math.abs(cy) < sl[1]) : ((cx / K.EYE_PRX) ** 2 + (cy / K.EYE_PRY) ** 2 < 1)) {
            b = 0.05;
            if (gl[2] > 0 && ((cx - gl[0] * K.EYE_PRX) / gl[2]) ** 2 + ((cy - gl[1] * K.EYE_PRY) / gl[2]) ** 2 < 1) b = 0.98;
          }
        }
      } else if (eyes > 0.25 && K.EYE_SOCK > 0 && (ex * ex + ((v - K.EYE_V) / K.EYE_SOCK) ** 2) < 1.6) b = Math.min(b, 0.18);
      else if (eyes > 0.25 && K.EYE_RING > 0 && ex * ex + ey * ey < (1.0 + K.EYE_RING) ** 2) b = Math.min(b, 0.15);
      if (eyes <= 0.25 && Math.abs(ex) < 1 && Math.abs(v - K.EYE_V) < line) b = 0.1;
    }
    return b;
  }
  /** the mouth at (u, v) (`paint_lo`) */
  paintLo(u, v, b, curve, mopen) {
    const K = this.K;
    if (Math.abs(u) < K.MOUTH_W) {
      const k = 1 - (u / K.MOUTH_W) ** 2, y = K.MOUTH_V + K.MOUTH_AMP * clamp(curve + K.MOUTH_SMILE, -1.0, 1.0) * k;
      if (Math.abs(v - y) < K.LIP0 + K.MOUTH_AMP * mopen * k) b = K.MOUTH_B ?? 0.08;
    }
    return b;
  }

  /** the soft silhouette (`soften`): the outer rings step lighter on the ramp and the fixed dither empties some of their cells; `drop` is the dither of the rings (per bucket) */
  soften(codes, rg, drop) {
    for (let n = 0; n < rg.length; n++) {
      const k = rg[n][0], ring = rg[n][1], c = codes[k];
      if (c < 0 || (c & 15) === 0) continue;
      if (drop[n] < EDGE_DROP[ring - 1]) codes[k] = -1;
      else codes[k] = Math.trunc((c & 15) * EDGE_FADE[ring - 1]) + (c & 16);
    }
  }
  /** the dither of a list of rings at a pose bucket, kept on the list */
  dither(rings, bx, by) { const key = bx + ':' + by, W = this.W; rings.dith ||= new Map(); let d = rings.dith.get(key); if (!d) rings.dith.set(key, d = rings.map(([k]) => rnd(k % W, Math.trunc(k / W), bx, by))); return d; }

  /** the antenna and other arms (`hair_cells` at yaw = pitch = 0, drawn over the finished head, after the soft edge): [cell, v, brightness, accent] of the covering sample of the greatest depth. Its own wave is not built. */
  armCells() {
    const K = this.K, W = this.W, H = this.H, best = new Map();
    for (const path of (K.ARMS || [])) {
      const P = [path[0], ...path, path[path.length - 1]], seg = path.length - 1, N = 90, samples = [];
      for (let k = 0; k < N; k++) {
        const x = k / (N - 1) * seg, s = Math.min(Math.trunc(x), seg - 1), t = x - s, [a, b, c, d] = [P[s], P[s + 1], P[s + 2], P[s + 3]];
        samples.push([0, 1, 2].map((q) => 0.5 * ((2 * b[q]) + (-a[q] + c[q]) * t + (2 * a[q] - 5 * b[q] + 4 * c[q] - d[q]) * t * t + (-a[q] + 3 * b[q] - 3 * c[q] + d[q]) * t ** 3)));
      }
      for (let k = 0; k < N; k++) {
        const [u, v, m] = samples[k], t = k / (N - 1), qy = v - K.HEAD_CY, jw = this.jaw(v), a2 = K.HEAD_A * jw, c2 = K.HEAD_C * jw, s = 1.0 - (u / a2) ** 2 - (qy / K.HEAD_B) ** 2;
        const zs = s > 0 ? c2 * Math.sqrt(s) + K.ARM_LIFT : 0.02, z = (1.0 - m) * zs + m * K.ARM_HANG_Z, vv = qy + K.HEAD_CY, w = K.ARM_W[0] + (K.ARM_W[1] - K.ARM_W[0]) * t;
        const c0 = Math.trunc(u * W / 2 + W / 2), r0 = Math.trunc(vv * H / 2 + H / 2), rc = Math.trunc(w * W / 2) + 2, rr = Math.trunc(w * H / 2) + 2, ac = t > 1.0 - K.ARM_TIP;
        for (let j = r0 - rr; j <= r0 + rr; j++) {
          if (j < 0 || j >= H) continue; const vc = (j + 0.5 - H / 2) / (H / 2);
          for (let i = c0 - rc; i <= c0 + rc; i++) {
            if (i < 0 || i >= W) continue;
            const d2 = ((i + 0.5 - W / 2) / (W / 2) - u) ** 2 + (vc - vv) ** 2; if (d2 >= w * w) continue;
            const b = (ac ? K.ARM_TIP_B : K.ARM_B) * (1.0 - 0.35 * d2 / (w * w)), old = best.get(j * W + i);
            if (!old || z > old[3]) best.set(j * W + i, [vc, b, ac, z]);
          }
        }
      }
    }
    return [...best].map(([k, [vc, b, ac]]) => [k, ch(Math.trunc(k / W), vc, b, ac)]);
  }

  /** the table of a turned head, built once per (yaw, pitch) in whole degrees (headrender.py `Head3D._map`): per cell its texture cell, light and front-view point, and the ears that show */
  mapOf(ky, kp) {
    const key = ky + ':' + kp; let m = this.maps.get(key); if (m) return m;
    if (this.maps.size > 80) this.maps.clear();
    const K = this.K, W = this.W, H = this.H, n = W * H, a = K.HEAD_A, b = K.HEAD_B, c = K.HEAD_C ?? 0.46, pre = this.pre;
    const yaw = ky * RAD, pitch = kp * RAD, cy = Math.cos(yaw), sy = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch);
    const inv = (x, y, z) => { const y1 = cp * y + sp * z, z1 = -sp * y + cp * z; return [cy * x - sy * z1, y1, sy * x + cy * z1]; };
    const fwd = (x, y, z) => { const x1 = cy * x + sy * z, z1 = -sy * x + cy * z; return [x1, cp * y - sp * z1, sp * y + cp * z1]; };
    const src = new Int32Array(n).fill(-1), light = new Float64Array(n), tu = new Float64Array(n), tv = new Float64Array(n), ears = new Map();
    const B = inv(0, 0, 1), al = (B[0] / a) ** 2 + (B[1] / b) ** 2 + (B[2] / c) ** 2, turned = ky !== 0 || kp !== 0;
    for (let j = 0; j < H; j++) {
      const v = (j + 0.5 - H / 2) / (H / 2) - K.HEAD_CY;
      for (let i = 0; i < W; i++) {
        const u = (i + 0.5 - W / 2) / (W / 2); if (u > 0.70 || u < -0.70) continue;
        const A = inv(u, v, 0); let zh = null;
        head: {
          const be = 2 * (A[0] * B[0] / (a * a) + A[1] * B[1] / (b * b) + A[2] * B[2] / (c * c)), ga = (A[0] / a) ** 2 + (A[1] / b) ** 2 + (A[2] / c) ** 2 - 1;
          let disc = be * be - 4 * al * ga;
          if (disc < 0 && !turned) break head;
          if (disc < 0 && !(disc > -TANGENT * be * be)) break head;
          if (disc < 0) disc = 0.0;
          let z = (-be + Math.sqrt(disc)) / (2 * al), qx = A[0] + z * B[0], qy = A[1] + z * B[1], qz = A[2] + z * B[2];
          if (qz < 0) break head;
          let a2 = 1.0, c2 = 1.0, jw = this.jaw(qy + K.HEAD_CY);
          if (jw < 0.9999) {
            let ok = false;
            for (let it = 0; it < (turned ? 3 : 1); it++) {
              a2 = a * jw; c2 = c * jw;
              const al2 = (B[0] / a2) ** 2 + (B[1] / b) ** 2 + (B[2] / c2) ** 2, be2 = 2 * (A[0] * B[0] / (a2 * a2) + A[1] * B[1] / (b * b) + A[2] * B[2] / (c2 * c2)), ga2 = (A[0] / a2) ** 2 + (A[1] / b) ** 2 + (A[2] / c2) ** 2 - 1;
              let disc2 = be2 * be2 - 4 * al2 * ga2;
              if (disc2 < 0 && turned && disc2 > -TANGENT * be2 * be2) disc2 = 0.0;
              if (disc2 < 0) break;
              z = (-be2 + Math.sqrt(disc2)) / (2 * al2); qx = A[0] + z * B[0]; qy = A[1] + z * B[1]; qz = A[2] + z * B[2]; ok = true;
              if (!turned) break;
              jw = this.jaw(qy + K.HEAD_CY);
            }
            if (!ok) break head;
            if (qz < 0 && !(turned && qz > -SILH_Z)) break head;
          } else { a2 = a; c2 = c; }
          const x = qx, y = qy + K.HEAD_CY;
          let si = Math.trunc(x * W / 2 + W / 2), sj = Math.trunc(y * H / 2 + H / 2);
          if (!(si >= 0 && si < W && sj >= 0 && sj < H) || Number.isNaN(pre[sj * W + si])) {
            if (!turned) break head;
            let found = null;
            fill: for (let d = 1; d <= FILL_R; d++) for (let dj = -d; dj <= d; dj++) for (let di = -d; di <= d; di++) {
              if (Math.max(Math.abs(dj), Math.abs(di)) !== d) continue;
              const ti = si + di, tj = sj + dj;
              if (ti >= 0 && ti < W && tj >= 0 && tj < H && !Number.isNaN(pre[tj * W + ti])) { found = [ti, tj]; break fill; }
            }
            if (!found) break head;
            [si, sj] = found;
          }
          let n0 = [qx / (a2 * a2), qy / (b * b), qz / (c2 * c2)]; const nl = Math.hypot(...n0); n0 = n0.map((q) => q / nl);
          const n1 = fwd(...n0);
          const k = j * W + i; src[k] = sj * W + si; tu[k] = x; tv[k] = y; zh = z;
          light[k] = 1.0 + LIGHT_GAIN * ((n1[0] * LGT[0] + n1[1] * LGT[1] + n1[2] * LGT[2]) - (n0[0] * LGT[0] + n0[1] * LGT[1] + n0[2] * LGT[2]));
        }
        const au = Math.abs(u);
        if (au > 0.10 && au < 0.80 && v > -1.0 && v < 0.35 && Math.abs(B[2]) > 1e-6) {
          const ze = (EAR_Z - A[2]) / B[2];
          if (zh === null || ze > zh) {
            const qx = A[0] + ze * B[0], qy = A[1] + ze * B[1], eb = this.earB(qx, qy + K.HEAD_CY);
            if (eb !== null) ears.set(j * W + i, [qy + K.HEAD_CY, eb]);
          }
        }
      }
    }
    const mask = new Uint8Array(n), thin = new Uint8Array(n);
    for (let k = 0; k < n; k++) { mask[k] = (src[k] >= 0 || ears.has(k)) ? 1 : 0; thin[k] = ears.has(k) ? 1 : 0; }
    m = { src, light, tu, tv, ears, rings: edgeRings(mask, W, H, thin) };
    this.maps.set(key, m); return m;
  }

  /** the codes of a frame (-1 blank, 0..15 the ramp, +16 accent) for a pose and a turn; a head that does not turn, or at no turn, is the 2D face */
  codes(P, yaw, pitch) {
    const K = this.K, W = this.W, H = this.H, [eyes, look, lookv, browr, brows, curve, mopen] = P, cross = P[7] ?? 0;
    const p = [eyes, look, lookv, browr, brows, Math.max(0.012, K.EYE_RYK * eyes), cross, curve];
    if (!(this.turns && (yaw !== 0 || pitch !== 0))) {
      const codes = Int8Array.from(this.base);
      for (const [k, u, v] of this.up) codes[k] = ch(Math.trunc(k / W), v, this.paintUp(u, v, this.pre[k], p, 0), this.acc[k]);
      for (const [k, u, v] of this.lo) codes[k] = ch(Math.trunc(k / W), v, this.paintLo(u, v, this.pre[k], curve, mopen), this.acc[k]);
      this.soften(codes, this.rings, this.dither(this.rings, 0, 0));
      for (const [k, c] of this.arms) codes[k] = c;
      return codes;
    }
    const m = this.mapOf(yaw, pitch), codes = new Int8Array(W * H).fill(-1), up = K.UP_BOX, lo = K.LO_BOX, mw = K.MOUTH_W;
    const hide = smooth(FAR_EYE_HIDE[0], FAR_EYE_HIDE[1], Math.abs(yaw)), skip = hide > 0.5 ? (yaw > 0 ? 1 : -1) : 0;
    for (let k = 0; k < W * H; k++) {
      const s = m.src[k]; if (s < 0) continue;
      let b = this.pre[s]; const u = m.tu[k], v = m.tv[k], au = Math.abs(u);
      if (up[0] <= au && au <= up[1] && up[2] <= v && v <= up[3]) b = this.paintUp(u, v, b, p, skip);
      else if (lo[0] <= au && au <= lo[1] && lo[2] <= v && v <= lo[3] && au < mw) b = this.paintLo(u, v, b, curve, mopen);
      codes[k] = ch(Math.trunc(k / W), v, clamp(b * m.light[k]), this.acc[s]);
    }
    for (const [k, [tv, eb]] of m.ears) codes[k] = ch(Math.trunc(k / W), tv, clamp(eb), false);
    const [bx, by] = bucket(yaw, pitch);
    this.soften(codes, m.rings, this.dither(m.rings, bx, by));
    return codes;
  }

  /** the two layers of text of a frame: `g` the head's cells, `a` the accent cells (amber); a blank cell is a space in both */
  rows(P, yaw = 0, pitch = 0) {
    const key = P.join(',') + '|' + yaw + '|' + pitch; let f = this.frames.get(key); if (f) return f;
    if (this.frames.size > 40) this.frames.clear();
    const codes = this.codes(P, yaw, pitch), W = this.W, g = [], a = [];
    for (let j = 0; j < this.H; j++) {
      let rg = '', ra = '';
      for (let i = 0; i < W; i++) { const c = codes[j * W + i]; rg += (c >= 0 && c < 16) ? RAMP[c] : ' '; ra += c >= 16 ? RAMP[c - 16] : ' '; }
      g.push(rg); a.push(ra);
    }
    this.frames.set(key, f = { g, a }); return f;
  }
}

const now = () => (typeof performance !== 'undefined' ? performance.now() : Date.now());
const MONO = 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';

/** the head on a canvas: `set(v)` draws the frame of the value (head_view.c1f's `HeadView.draw`) when it differs from the last one; nothing is drawn while the page is hidden (it is drawn when it is shown again) */
export class HeadCanvas {
  constructor(canvas) {
    this.cv = canvas; this.ctx = canvas.getContext('2d'); this.face = null; this.fk = null; this.last = null; this.v = null; this.vk = null; this.draws = 0; this.ms = 0; this.dirty = false;
    if (typeof ResizeObserver !== 'undefined') { this.ro = new ResizeObserver(() => { if (this.v) this.draw(); }); this.ro.observe(canvas); }
    if (typeof document !== 'undefined') document.addEventListener('visibilitychange', () => { if (!document.hidden && this.dirty) this.draw(); });
  }
  set(v) {
    const k = v ? JSON.stringify([v.ck, v.W, v.H, v.vb, v.P, v.yaw, v.pitch, v.fill]) : null;
    if (k === this.vk) return;
    this.vk = k; this.v = v || null; this.draw();
  }
  draw() {
    const v = this.v, cv = this.cv, ctx = this.ctx;
    if (typeof document !== 'undefined' && document.hidden) { this.dirty = true; return; }
    this.dirty = false;
    const t0 = now(), dpr = (typeof devicePixelRatio === 'number' && devicePixelRatio) || 1;
    const cw = Math.max(1, Math.round((cv.clientWidth || cv.width || 1) * dpr)), ch2 = Math.max(1, Math.round((cv.clientHeight || cv.height || 1) * dpr));
    if (cv.width !== cw || cv.height !== ch2) { cv.width = cw; cv.height = ch2; this.font = null; }
    ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.clearRect(0, 0, cw, ch2);
    if (!v || !v.K || !v.W || !v.H) { this.last = null; return; }
    const fk = v.ck + ':' + v.W + 'x' + v.H;
    if (fk !== this.fk) { this.face = new HeadFace(v.K, v.W, v.H); this.fk = fk; }
    const f = this.face.rows(v.P, v.yaw | 0, v.pitch | 0);
    const [vx, vy, vw, vh] = String(v.vb || '0 0 12 12').split(/\s+/).map(Number), s = Math.min(cw / vw, ch2 / vh);
    ctx.setTransform(s, 0, 0, s, (cw - vw * s) / 2 - vx * s, (ch2 - vh * s) / 2 - vy * s);
    ctx.font = '10px ' + MONO; ctx.textBaseline = 'alphabetic';
    const mw = ctx.measureText('M').width || 6;          // a cell is 6 units wide: the monospace glyph is squeezed or stretched to it, as the SVG's textLength did
    ctx.scale(6 / mw, 1);
    const layers = [[f.g, v.fill || 'rgb(94,234,212)'], [f.a, this.accent()]];
    for (const [rows, colour] of layers) {
      ctx.fillStyle = colour;
      for (let j = 0; j < rows.length; j++) if (rows[j].trim() !== '') ctx.fillText(rows[j], 0, 12 * j + 9);
    }
    this.last = { g: f.g, a: f.a }; this.draws++; this.ms = now() - t0;
  }
  accent() { if (this.acc) return this.acc; let c = ''; try { c = getComputedStyle(this.cv).getPropertyValue('--warn').trim(); } catch {} return (this.acc = c || '#f2b45a'); }
}
