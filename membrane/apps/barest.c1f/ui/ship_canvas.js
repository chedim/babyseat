// THE PROJECT AS A SPACE STATION, DRAWN BY THE BROWSER (docs/babyide.md, "The station"; the file and class keep the name `ship`, the host hook and the `ship` value too): the engine decides WHAT (the modules, their states, the import edges, the selection,
// the filter, who works where) and writes it as ONE value, the `ship` of one canvas DomNode; this module draws it in real 3D (a perspective projection on the 2D canvas, the faces sorted far to near and flat shaded: the painter's algorithm, no library,
// no WebGL) and nothing else. The canvas is the SURROUND of the home ui's centre panel (docs/shell-activities.md): a hub with a spire, three rings joined to it by trusses, solar arrays and antennas. Every module is a POD docked on a ring, generated from
// its own data with no model: the shape from a hash of its name, the size from how connected it is (`d`, its lines, when the data has it), the ring from its layer (the engine on the hub, the peers on the inner ring, the packs on the middle ring, the apps
// on the outer ring), the state on the hull (lit windows, scaffolding and a crane, open panels, a dark hull). The person orbits it by dragging, zooms with the wheel, and a press that is not a drag (4 px) picks the part under it; the part under the
// pointer is lit and named. There is NO loop at rest: a frame is drawn when the value changes, and one frame per change of the view (requestAnimationFrame is asked only then); a hidden page draws nothing and draws once when it is shown again.
//
//   new ShipCanvas(canvas, {onpick(name|null), onfail(why), raf, hidden})   `set(v)` takes {mods: [{n, l, k, s, i, u, w, d}], sel, pick} or null (clear)
//   partOf(mod)  layoutOf(mods)  buildParts(value)  project(cam, W, H, p)  pointIn(poly, x, y)   the pure parts (tests/js/ship_canvas.test.mjs)

const fnv = (s) => { let h = 2166136261; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); } return h >>> 0; };
export const CELL = 2.4;
// the rings of the station (PROPOSAL, NOT APPROVED): the peers on the inner ring (layer 0), the packs on the middle (1), the apps on the outer (2); the engine docks on the hub platform
export const RINGS = [{ l: 0, R: 8 }, { l: 1, R: 15 }, { l: 2, R: 22 }];
export const HUB = { R: 3.2, cap: 8, plate: 5 };
const SHAPES = [['engine', 'engine', 'tank', 'block'], ['block', 'stack', 'tank', 'block', 'mast'], ['dome', 'dome', 'mast', 'stack']];
export const ACCENT = { stable: '#6ee7a0', 'under construction': '#f2b45a', 'being rebuilt': '#ff7a70', parked: '#8a97a8' };
const HULL = { stable: [88, 112, 138], 'under construction': [118, 124, 134], 'being rebuilt': [108, 96, 98], parked: [40, 46, 54] };
const LIGHT = (() => { const l = [-0.4, 0.8, 0.45], n = Math.hypot(...l); return l.map((c) => c / n); })();
const hexRgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const layerOf = (m) => Math.max(0, Math.min(2, m.l | 0));

/** the part of one module: the same module gives the same part. Size from `d` (lines of code) if the data has it, else from how many imports and importers it has. */
export function partOf(m) {
  const h = fnv(String(m.n)), set = SHAPES[layerOf(m)];
  const deg = m.d != null && m.d > 0 ? Math.log10(1 + m.d / 50) * 2.2 : (m.i || []).length + (m.u || []).length;
  const t = Math.min(1, Math.sqrt(Math.max(0, deg)) / 5), u = CELL * 0.5 * 0.85 * (0.55 + 0.45 * t);
  const p = (k) => ((h >>> k) & 255) / 255;
  return { shape: set[h % set.length], u, w: 2 * u * (0.7 + 0.3 * p(8)), d: 2 * u * (0.7 + 0.3 * p(16)), h: u * (1.0 + 1.6 * p(24)) * (1 + t), hash: h };
}

/** where each module sits: the slot of its ring by a probe from its own hash, in the order of the hashes (a module keeps its place when others come and go, unless they collide) */
export function layoutOf(mods) {
  const out = {}, isHub = (m) => layerOf(m) === 0 && m.k === 'engine';
  const groups = [[HUB.R, HUB.cap, mods.filter(isHub)], ...RINGS.map((g) => [g.R, Math.floor((2 * Math.PI * g.R) / CELL), mods.filter((m) => layerOf(m) === g.l && !isHub(m))])];
  for (const [R, cap, list] of groups) {
    const taken = new Set();
    for (const m of list.sort((a, b) => fnv(a.n) - fnv(b.n) || (a.n < b.n ? -1 : 1))) {
      let k = fnv(m.n) % cap;
      while (taken.has(k)) k = (k + 1) % (cap * 4);   // past the last slot: a second level on top of the first
      taken.add(k);
      const c = k % cap, lev = Math.floor(k / cap), a = ((c + 0.5) / cap) * Math.PI * 2;
      out[m.n] = { x: R * Math.cos(a), z: R * Math.sin(a), y: lev * 3.2 };
    }
  }
  return out;
}

// ---- the solids: a face is {v: [[x,y,z]...], n, col, em: emissive, win: a window, st: stroke colour, mi: the module}, turned to face away from the part's middle ----
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
function face(out, ctr, v, col, o = {}) {
  let n = cross(sub(v[1], v[0]), sub(v[2], v[0]));
  const m = Math.hypot(...n) || 1; n = n.map((c) => c / m);
  const mid = v.reduce((s, p) => [s[0] + p[0] / v.length, s[1] + p[1] / v.length, s[2] + p[2] / v.length], [0, 0, 0]);
  if (dot(n, sub(mid, ctr)) < 0) { v = v.slice().reverse(); n = n.map((c) => -c); }
  out.push({ v, n, col, ...o });
}
function box(out, ctr, x, y, z, w, h, d, col, o) {
  const X = [x - w / 2, x + w / 2], Y = [y, y + h], Z = [z - d / 2, z + d / 2], P = (i, j, k) => [X[i], Y[j], Z[k]];
  for (const q of [[P(0, 0, 0), P(1, 0, 0), P(1, 1, 0), P(0, 1, 0)], [P(0, 0, 1), P(1, 0, 1), P(1, 1, 1), P(0, 1, 1)], [P(0, 0, 0), P(0, 0, 1), P(0, 1, 1), P(0, 1, 0)], [P(1, 0, 0), P(1, 0, 1), P(1, 1, 1), P(1, 1, 0)], [P(0, 1, 0), P(1, 1, 0), P(1, 1, 1), P(0, 1, 1)]]) face(out, ctr, q, col, o);
}
function cyl(out, ctr, ax, x, y, z, r, len, col, o, n = 10) {
  const pt = (k, a) => (ax === 'y' ? [x + r * Math.cos(a), y + k * len, z + r * Math.sin(a)] : [x + k * len, y + r * Math.cos(a), z + r * Math.sin(a)]);
  const A = (i) => (i / n) * Math.PI * 2;
  for (let i = 0; i < n; i++) face(out, ctr, [pt(0, A(i)), pt(0, A(i + 1)), pt(1, A(i + 1)), pt(1, A(i))], col, o);
  face(out, ctr, Array.from({ length: n }, (_, i) => pt(1, A(i))), col, o);
}
function dome(out, ctr, x, y, z, r, col, o, n = 8, rings = 3) {
  const pt = (k, a) => { const e = (k / rings) * Math.PI / 2; return [x + r * Math.cos(e) * Math.cos(a), y + r * Math.sin(e), z + r * Math.cos(e) * Math.sin(a)]; };
  const A = (i) => (i / n) * Math.PI * 2;
  for (let k = 0; k < rings; k++) for (let i = 0; i < n; i++) face(out, ctr, k === rings - 1 ? [pt(k, A(i)), pt(k, A(i + 1)), pt(rings, 0)] : [pt(k, A(i)), pt(k, A(i + 1)), pt(k + 1, A(i + 1)), pt(k + 1, A(i))], col, o);
}
/** windows on the four sides of a box: small emissive quads just off the wall */
function windows(out, ctr, x, y, z, w, h, d, col) {
  const rows = Math.max(1, Math.floor(h / 0.9)), cols = (len) => Math.max(1, Math.floor(len / 0.7)), e = 0.012, o = { em: true, win: true };
  for (const [sx, sz, len, ax] of [[0, 1, w, 'x'], [0, -1, w, 'x'], [1, 0, d, 'z'], [-1, 0, d, 'z']]) {
    const c = cols(len);
    for (let j = 0; j < rows; j++) for (let i = 0; i < c; i++) {
      const t = ((i + 0.5) / c - 0.5) * len * 0.8, yy = y + h * ((j + 0.5) / rows) - 0.12, a = 0.13, b = 0.1;
      const P = (s, up) => (ax === 'x' ? [x + t + s, yy + up, z + sz * (d / 2 + e)] : [x + sx * (w / 2 + e), yy + up, z + t + s]);
      face(out, ctr, [P(-a, -b), P(a, -b), P(a, b), P(-a, b)], col, o);
    }
  }
}

/** every face and line of one module's part, at its place: the shape, then what its state does to the hull */
export function buildPart(m, at, flags = {}) {
  const sp = partOf(m), st = m.s || 'stable', hull = HULL[st] || HULL.stable, mi = flags.mi, acc = hexRgb(ACCENT[st] || ACCENT.stable);
  const faces = [], lines = [], { x, z } = at, y0 = at.y, { w, d, h, u } = sp, ctr = [x, y0 + h / 2, z], lit = st === 'stable' || st === 'under construction';
  const hv = hull.map((c) => c * (0.9 + (sp.hash % 20) / 100));
  let hh = h;
  if (sp.shape === 'engine') {
    const r = Math.min(w, d) * 0.5, c2 = [x, y0 + r, z];
    cyl(faces, c2, 'x', x - u, y0 + r, z, r, 2 * u, hv, {});
    face(faces, c2, Array.from({ length: 10 }, (_, i) => { const a = (i / 10) * Math.PI * 2; return [x - u - 0.01, y0 + r + r * 0.8 * Math.cos(a), z + r * 0.8 * Math.sin(a)]; }), lit ? [190, 230, 255] : [30, 34, 40], { em: lit });
    hh = r * 2;
  } else if (sp.shape === 'tank') {
    const r = Math.min(w, d) * 0.45;
    cyl(faces, [x, y0 + h / 2, z], 'y', x, y0, z, r, h, hv, {}); dome(faces, [x, y0 + h, z], x, y0 + h, z, r, hv, {}); hh = h + r;
  } else {
    box(faces, ctr, x, y0, z, w, h, d, hv, {});
    if (sp.shape === 'stack') { box(faces, [x, y0 + h * 1.2, z], x, y0 + h, z, w * 0.55, h * 0.4, d * 0.55, hv.map((c) => c * 1.1), {}); cyl(faces, [x, y0 + h * 1.6, z], 'y', x + w * 0.15, y0 + h * 1.4, z, 0.14, h * 0.5, hv, {}, 6); hh = h * 1.9; }
    if (sp.shape === 'dome') { dome(faces, [x, y0 + h, z], x, y0 + h, z, Math.min(w, d) * 0.4, [150, 200, 230], { em: lit }); hh = h + Math.min(w, d) * 0.4; }
    if (sp.shape === 'mast') { box(faces, [x, y0 + h + 0.6, z], x, y0 + h, z, 0.1, 1.3, 0.1, [170, 176, 184], {}); box(faces, [x, y0 + h + 1.4, z], x, y0 + h + 1.3, z, 0.4, 0.07, 0.07, [170, 176, 184], {}); hh = h + 1.4; }
    if (st === 'stable') windows(faces, ctr, x, y0, z, w, h, d, [255, 226, 150]);
    if (st === 'under construction') windows(faces, ctr, x, y0, z, w, h * 0.5, d, [255, 160, 60]);
  }
  if (st === 'under construction') {   // scaffolding: a cage of lines around and above, a crane with an orange lamp
    const a = w * 0.62, b = d * 0.62, H = hh + 0.8, C = [[-a, -b], [a, -b], [a, b], [-a, b]], ac = [242, 180, 90];
    for (let i = 0; i < 4; i++) { const p = C[i], q = C[(i + 1) % 4]; lines.push({ a: [x + p[0], y0, z + p[1]], b: [x + p[0], y0 + H, z + p[1]], col: ac, w: 1 }, { a: [x + p[0], y0 + H, z + p[1]], b: [x + q[0], y0 + H, z + q[1]], col: ac, w: 1 }, { a: [x + p[0], y0 + H * 0.5, z + p[1]], b: [x + q[0], y0 + H * 0.5, z + q[1]], col: ac, w: 0.6 }); }
    const cx = x + a, cz = z + b, top2 = y0 + H + 1.6;
    lines.push({ a: [cx, y0, cz], b: [cx, top2, cz], col: ac, w: 1.4 }, { a: [cx, top2, cz], b: [x - a, top2, z], col: ac, w: 1.4 }, { a: [x - a * 0.5, top2, z - b * 0.3], b: [x - a * 0.5, y0 + hh + 0.3, z - b * 0.3], col: ac, w: 0.6 });
    box(faces, [cx, top2, cz], cx, top2, cz, 0.18, 0.18, 0.18, [255, 150, 40], { em: true });
  }
  if (st === 'being rebuilt') {   // open panels: the top is a dark recess edged in red, two flaps stand open
    const T = y0 + hh;
    face(faces, [x, T, z + 5], [[x - w * 0.4, T + 0.02, z - d * 0.4], [x + w * 0.4, T + 0.02, z - d * 0.4], [x + w * 0.4, T + 0.02, z + d * 0.4], [x - w * 0.4, T + 0.02, z + d * 0.4]], [14, 10, 12], { st: acc });
    for (const s of [-1, 1]) face(faces, [x, T - 5, z], [[x + s * w * 0.5, T, z - d * 0.5], [x + s * w * 0.5, T, z + d * 0.5], [x + s * (w * 0.5 + 0.2 * h), T + 0.4 * h, z + d * 0.5], [x + s * (w * 0.5 + 0.2 * h), T + 0.4 * h, z - d * 0.5]], hv.map((c) => c * 1.15), { st: acc });
  }
  for (const f of faces) f.mi = mi;
  if (flags.pod) {   // babyclaude: a small cyan pod hovering over the part with a tether
    const T = y0 + hh + 1.0, o = { mi, pod: true };
    dome(faces, [x, T, z], x, T, z, 0.32, [120, 240, 255], { em: true, ...o }); box(faces, [x, T - 0.2, z], x, T - 0.18, z, 0.5, 0.18, 0.5, [60, 140, 160], o);
    lines.push({ a: [x, y0 + hh, z], b: [x, T - 0.18, z], col: [120, 240, 255], w: 0.8 });
  }
  return { faces, lines, top: [x, y0 + hh, z] };
}

// the station: the hub (a platform and a spire), the rings (flat bands with walls), the trusses, the solar arrays and the antennas; it is the same for every project, built once
function buildStation() {
  const faces = [], lines = [], n = { rings: 0, trusses: 0, arrays: 0, antennas: 0 }, SEG = 48, TAU = Math.PI * 2, BAND = 0.9;
  const P = (R, a, y = 0) => [R * Math.cos(a), y, R * Math.sin(a)], A = (i, m = SEG) => (i / m) * TAU;
  const quad2 = (v, col, o) => { const m = v.reduce((s, p) => [s[0] + p[0] / 4, s[1] + p[1] / 4, s[2] + p[2] / 4], [0, 0, 0]); face(faces, [m[0], m[1] + 5, m[2]], v, col, o); face(faces, [m[0], m[1] - 5, m[2]], v, col, o); };
  // the hub: a plate (its top behind the pods, its rim solid) and the spire with its antennas
  face(faces, [0, -50, 0], Array.from({ length: 24 }, (_, i) => P(HUB.plate, A(i, 24))), [58, 72, 92], { base: true, bo: 2 });
  for (let i = 0; i < 24; i++) face(faces, [0, -0.5, 0], [P(HUB.plate, A(i, 24)), P(HUB.plate, A(i + 1, 24)), P(HUB.plate * 0.9, A(i + 1, 24), -0.8), P(HUB.plate * 0.9, A(i, 24), -0.8)], [34, 46, 62], {});
  cyl(faces, [0, 4, 0], 'y', 0, 0, 0, 0.55, 8.5, [120, 134, 152], {}, 8);
  box(faces, [0, 8.9, 0], 0, 8.5, 0, 0.1, 2.6, 0.1, [190, 196, 204], {}); box(faces, [0, 10, 0], 0, 10.2, 0, 1.6, 0.07, 0.07, [190, 196, 204], {}); n.antennas++;
  // the rings: a band (its top behind everything), an outer wall and an inner wall, a lit seam
  for (const { R } of RINGS) {
    for (let i = 0; i < SEG; i++) {
      const a0 = A(i), a1 = A(i + 1), am = (a0 + a1) / 2;
      face(faces, [0, -50, 0], [P(R - BAND, a0), P(R + BAND, a0), P(R + BAND, a1), P(R - BAND, a1)], i % 2 ? [44, 58, 76] : [50, 65, 84], { base: true, bo: 0 });
      face(faces, [P(R - 5, am)[0], -0.3, P(R - 5, am)[2]], [P(R + BAND, a0), P(R + BAND, a1), P(R + BAND, a1, -0.6), P(R + BAND, a0, -0.6)], [28, 38, 52], {});
      face(faces, [P(R + 5, am)[0], -0.3, P(R + 5, am)[2]], [P(R - BAND, a0), P(R - BAND, a1), P(R - BAND, a1, -0.6), P(R - BAND, a0, -0.6)], [24, 33, 46], {});
    }
    lines.push(...Array.from({ length: SEG }, (_, i) => ({ a: P(R + BAND, A(i), 0.02), b: P(R + BAND, A(i + 1), 0.02), col: [96, 120, 150], w: 0.7 })));
    n.rings++;
  }
  // the trusses: four spokes from the hub plate to the outer ring, flat struts with a lattice
  const spans = [[HUB.plate * 0.9, RINGS[0].R - BAND], [RINGS[0].R + BAND, RINGS[1].R - BAND], [RINGS[1].R + BAND, RINGS[2].R - BAND]];
  for (let k = 0; k < 4; k++) {
    const a = (k * TAU) / 4 + Math.PI / 4, nx = -Math.sin(a), nz = Math.cos(a), W = 0.35;
    for (const [r0, r1] of spans) {
      const q = (r, w) => [r * Math.cos(a) + nx * w, 0.02, r * Math.sin(a) + nz * w];
      face(faces, [0, -50, 0], [q(r0, -W), q(r1, -W), q(r1, W), q(r0, W)], [74, 92, 114], { base: true, bo: 1 });
      for (let t = 0; t < 4; t++) { const u0 = r0 + ((r1 - r0) * t) / 4, u1 = r0 + ((r1 - r0) * (t + 1)) / 4; lines.push({ a: q(u0, -W), b: q(u1, W), col: [150, 170, 196], w: 0.6 }, { a: q(u0, W), b: q(u1, -W), col: [150, 170, 196], w: 0.6 }); }
      n.trusses++;
    }
  }
  // the solar arrays: four booms from the spire, two blue panels on each (both sides lit), and the antennas on the outer ring
  for (let k = 0; k < 4; k++) {
    const a = (k * TAU) / 4, dx = Math.cos(a), dz = Math.sin(a), nx = -dz, nz = dx, Y = 7.2;
    lines.push({ a: [0, Y, 0], b: [dx * 13, Y, dz * 13], col: [190, 196, 204], w: 1.2 });
    for (const [r0, r1] of [[3, 7.6], [8.2, 12.8]]) {
      const q = (r, w) => [dx * r + nx * w, Y, dz * r + nz * w];
      quad2([q(r0, -1.5), q(r1, -1.5), q(r1, 1.5), q(r0, 1.5)], [36, 72, 140], {});
      for (let t = 1; t < 4; t++) lines.push({ a: q(r0 + ((r1 - r0) * t) / 4, -1.5), b: q(r0 + ((r1 - r0) * t) / 4, 1.5), col: [120, 160, 230], w: 0.5 });
    }
    n.arrays++;
    const aa = a + Math.PI / 4, ox = 22 * Math.cos(aa), oz = 22 * Math.sin(aa);
    box(faces, [ox, 2, oz], ox, 0, oz, 0.12, 4, 0.12, [190, 196, 204], {}); box(faces, [ox, 3.4, oz], ox, 3.2, oz, 1.1, 0.07, 0.07, [190, 196, 204], {}); n.antennas++;
  }
  return { faces, lines, counts: n };
}
const STATION = buildStation();

/** the parts of a value: one per module, with its faces and lines at its place */
export function buildParts(v) {
  const mods = (v && v.mods) || [], lay = layoutOf(mods);
  return { parts: mods.map((m, mi) => ({ m, mi, ...buildPart(m, lay[m.n], { mi, pod: !!m.w }) })), lay, frame: STATION.counts };
}

// ---- the camera ----
export const CAM0 = { yaw: -0.65, pitch: 0.55, dist: 56, fov: 0.8, tx: 0, ty: 1, tz: 0 };
export function basis(cam) {
  const cp = Math.cos(cam.pitch), eye = [cam.tx + cam.dist * cp * Math.sin(cam.yaw), cam.ty + cam.dist * Math.sin(cam.pitch), cam.tz + cam.dist * cp * Math.cos(cam.yaw)];
  const f = [cam.tx - eye[0], cam.ty - eye[1], cam.tz - eye[2]], fm = Math.hypot(...f), F = f.map((c) => c / fm);
  let r = cross(F, [0, 1, 0]); const rm = Math.hypot(...r) || 1; r = r.map((c) => c / rm);
  return { eye, F, r, u: cross(r, F) };
}
/** a world point to the screen: [x, y, depth] (null when it is behind the camera) */
export function project(cam, W, H, p, B = basis(cam)) {
  const q = sub(p, B.eye), z = dot(q, B.F);
  if (z < 0.5) return null;
  const k = (H / 2) / Math.tan(cam.fov / 2) / z;
  return [W / 2 + dot(q, B.r) * k, H / 2 - dot(q, B.u) * k, z];
}
export function pointIn(poly, x, y) {
  let c = false;
  for (let i = 0, j = poly.length - 2; i < poly.length; j = i, i += 2) if ((poly[i + 1] > y) !== (poly[j + 1] > y) && x < ((poly[j] - poly[i]) * (y - poly[i + 1])) / (poly[j + 1] - poly[i + 1]) + poly[i]) c = !c;
  return c;
}
const BG = [10, 15, 22];
const rgb = (c, k = 1, mix = 0) => `rgb(${c.map((v, i) => Math.round(Math.min(255, v * k) * (1 - mix) + BG[i] * mix)).join(',')})`;

/** one frame of a built station on a 2D context; returns {hits: [{poly, mi}] in draw order, faces, lines} */
export function render(ctx, built, v, cam, W, H, hover = -1) {
  const B = basis(cam), sel = v && v.sel, mods = built.parts.map((p) => p.m), si = mods.findIndex((m) => m.n === sel), S = si >= 0 ? mods[si] : null;
  const near = (m) => !S || m.n === S.n || (S.i || []).includes(m.n) || (S.u || []).includes(m.n);
  const dim = (m) => (near(m) && (v.pick == null || m.s === v.pick) ? 0 : 0.62);
  ctx.fillStyle = '#0a0f16'; ctx.fillRect(0, 0, W, H);
  const draw = [];
  const take = (f, mi, dm) => {
    const pts = []; let zs = 0;
    for (const q of f.v) { const s = project(cam, W, H, q, B); if (!s) return; pts.push(s); zs += s[2]; }
    const mid = f.v.reduce((s, p) => [s[0] + p[0], s[1] + p[1], s[2] + p[2]], [0, 0, 0]).map((c) => c / f.v.length);
    if (!f.base && dot(f.n, sub(B.eye, mid)) <= 0) return;   // facing away
    draw.push({ f, mi, dm, pts, z: f.base ? 1e6 - (f.bo || 0) * 1e5 + zs / f.v.length : zs / f.v.length - (f.win ? 0.02 : 0) });
  };
  for (const f of STATION.faces) take(f, -1, 0);
  for (const p of built.parts) { const dm = dim(p.m); for (const f of p.faces) take(f, p.mi, dm); }
  draw.sort((p, q) => q.z - p.z);
  const hits = []; let nf = 0;
  ctx.lineJoin = 'round';
  for (const d of draw) {
    const f = d.f, shade = f.em ? 1 : 0.38 + 0.62 * Math.max(0, dot(f.n, LIGHT)), hot = d.mi === hover && hover >= 0 ? 1.3 : 1, isSel = d.mi === si && si >= 0;
    ctx.beginPath(); ctx.moveTo(d.pts[0][0], d.pts[0][1]);
    for (let i = 1; i < d.pts.length; i++) ctx.lineTo(d.pts[i][0], d.pts[i][1]);
    ctx.closePath();
    ctx.fillStyle = rgb(f.col, shade * hot * (isSel ? 1.25 : 1), d.dm); ctx.fill(); nf++;
    if (f.st) { ctx.strokeStyle = rgb(f.st, 1, d.dm); ctx.lineWidth = 1.6; ctx.stroke(); } else if (!f.win && !f.base) { ctx.strokeStyle = 'rgba(255,255,255,.07)'; ctx.lineWidth = 0.5; ctx.stroke(); }
    if (d.mi >= 0 && !f.pod) hits.push({ poly: d.pts.flatMap((p) => [p[0], p[1]]), mi: d.mi });
  }
  // lines: the parts' scaffolding and tethers, then the pipes of the imports (lit for the open part and its neighbours, faint for the rest)
  const seg = (a, b, col, w, alpha, mid) => {
    const A = project(cam, W, H, a, B), C = project(cam, W, H, b, B);
    if (!A || !C) return;
    ctx.strokeStyle = col; ctx.globalAlpha = alpha; ctx.lineWidth = w; ctx.beginPath(); ctx.moveTo(A[0], A[1]);
    const M = mid && project(cam, W, H, mid, B); if (M) ctx.lineTo(M[0], M[1]);
    ctx.lineTo(C[0], C[1]); ctx.stroke(); ctx.globalAlpha = 1;
  };
  let nl = 0;
  for (const l of STATION.lines) { seg(l.a, l.b, rgb(l.col, 1, 0.25), l.w, 1); nl++; }
  for (const p of built.parts) { const dm = dim(p.m); for (const l of p.lines) { seg(l.a, l.b, rgb(l.col, 1, dm), l.w, 1); nl++; } }
  const byName = new Map(built.parts.map((p) => [p.m.n, p]));
  for (const p of built.parts) for (const t of p.m.i || []) {
    const q = byName.get(t); if (!q) continue;
    const mid = [(p.top[0] + q.top[0]) / 2, Math.max(p.top[1], q.top[1]) + 2.2, (p.top[2] + q.top[2]) / 2];
    if (S && p.m.n === S.n) seg(p.top, q.top, '#6ee7a0', 2.4, 0.95, mid); else if (S && q.m.n === S.n) seg(p.top, q.top, '#7cc4ff', 2.4, 0.95, mid); else seg(p.top, q.top, '#8a97a8', 0.8, S ? 0.05 : 0.16, mid);
    nl++;
  }
  if (hover >= 0 && built.parts[hover]) {   // the name of the part under the pointer
    const p = built.parts[hover], s = project(cam, W, H, p.top, B);
    if (s) {
      const t = `${p.m.n} · ${p.m.s || 'stable'}`; ctx.font = '12px system-ui, sans-serif';
      const w = (ctx.measureText ? ctx.measureText(t).width : t.length * 6.5) + 12;
      ctx.fillStyle = 'rgba(10,15,22,.88)'; ctx.fillRect(s[0] - w / 2, s[1] - 30, w, 20);
      ctx.fillStyle = '#e8edf3'; ctx.fillText(t, s[0] - w / 2 + 6, s[1] - 16);
    }
  }
  return { hits, faces: nf, lines: nl };
}

export class ShipCanvas {
  constructor(cv, opt = {}) {
    this.cv = cv; this.opt = opt; this.v = null; this.built = null; this.cam = { ...CAM0 }; this.hover = -1; this.hits = []; this.dirty = false; this.pending = false; this.down = null; this.last = null; this.sel = undefined;
    this.raf = opt.raf || ((f) => globalThis.requestAnimationFrame(f));
    this.hidden = opt.hidden || (() => !!(globalThis.document && globalThis.document.hidden));
    this.ctx = cv.getContext && cv.getContext('2d');
    if (!this.ctx && opt.onfail) opt.onfail('no 2d context');
    const on = (t, f, o) => cv.addEventListener && cv.addEventListener(t, f, o);
    on('pointerdown', (e) => this.grab(e));
    on('pointermove', (e) => this.pmove(this.xy(e)));
    on('pointerup', (e) => { this.release(e); this.pup(this.xy(e)); });
    on('pointercancel', (e) => { this.release(e); this.down = null; });
    on('lostpointercapture', (e) => this.release(e));
    on('pointerleave', () => this.pleave());
    on('wheel', (e) => { if (e.preventDefault) e.preventDefault(); this.zoom(e.deltaY); }, { passive: false });
    on('keydown', (e) => this.key(e));
    if (globalThis.document && globalThis.document.addEventListener) globalThis.document.addEventListener('visibilitychange', () => { if (this.hidden()) this.release(); else if (this.dirty) this.draw(); });
    if (globalThis.addEventListener) globalThis.addEventListener('blur', () => this.release());
    if (typeof ResizeObserver !== 'undefined' && cv.nodeType) new ResizeObserver(() => this.invalidate()).observe(cv);
  }
  xy(e) { const r = this.cv.getBoundingClientRect ? this.cv.getBoundingClientRect() : { left: 0, top: 0 }; return [e.clientX - r.left, e.clientY - r.top]; }
  set(v) { this.v = v && typeof v === 'object' ? v : null; this.built = this.v ? buildParts(this.v) : null; this.hover = -1; this.draw(); }
  invalidate() { this.dirty = true; if (!this.pending) { this.pending = true; this.raf(() => { this.pending = false; this.draw(); }); } }
  size() {
    const cv = this.cv, dpr = Math.min(2, globalThis.devicePixelRatio || 1), W = cv.clientWidth || 800, H = cv.clientHeight || 500;
    if (cv.width !== Math.round(W * dpr) || cv.height !== Math.round(H * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
    if (this.ctx.setTransform) this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return [W, H];
  }
  draw() {
    this.dirty = true;
    if (!this.ctx || this.hidden()) return;
    const [W, H] = this.size(), now = () => (globalThis.performance ? performance.now() : 0), t0 = now();
    this.dirty = false;
    if (!this.built) { this.ctx.clearRect(0, 0, W, H); this.hits = []; return; }
    const r = render(this.ctx, this.built, this.v, this.cam, W, H, this.hover);
    this.hits = r.hits; this.last = { ms: now() - t0, faces: r.faces, lines: r.lines, W, H };
  }
  /** the module under a point (an index into the parts, -1 for none): the front-most face drawn there */
  pickAt(x, y) { for (let i = this.hits.length - 1; i >= 0; i--) if (pointIn(this.hits[i].poly, x, y)) return this.hits[i].mi; return -1; }
  name(i) { return i >= 0 && this.built && this.built.parts[i] ? this.built.parts[i].m.n : null; }
  /** a press owns the pointer until it ends: captured, not left to the browser, no selection for the length of the drag */
  grab(e) {
    if (e.preventDefault) e.preventDefault();
    if (this.cv.setPointerCapture && e.pointerId !== undefined) try { this.cv.setPointerCapture(e.pointerId); } catch (_) { /* a pointer that is already gone */ }
    const d = globalThis.document;
    if (d && d.body && d.body.style) { if (this.sel === undefined) this.sel = d.body.style.userSelect || ''; d.body.style.userSelect = 'none'; }
    if (globalThis.getSelection) globalThis.getSelection().removeAllRanges();
    this.pdown(this.xy(e));
  }
  release() {
    const d = globalThis.document;
    if (this.sel !== undefined && d && d.body && d.body.style) { d.body.style.userSelect = this.sel; this.sel = undefined; }
  }
  pdown(p) { this.down = { x: p[0], y: p[1], moved: false, px: p[0], py: p[1] }; }
  pmove(p) {
    const d = this.down;
    if (d) {
      if (!d.moved && Math.hypot(p[0] - d.x, p[1] - d.y) > 4) d.moved = true;   // within 4 px it is still a click
      if (d.moved) { this.cam.yaw -= (p[0] - d.px) * 0.008; this.cam.pitch = Math.max(0.08, Math.min(1.45, this.cam.pitch + (p[1] - d.py) * 0.006)); d.px = p[0]; d.py = p[1]; this.hover = -1; this.invalidate(); }
      return;
    }
    const h = this.pickAt(p[0], p[1]);
    if (h !== this.hover) { this.hover = h; if (this.cv.style) this.cv.style.cursor = h >= 0 ? 'pointer' : 'grab'; this.invalidate(); }   // redrawn only when the part under the pointer changes
  }
  pup(p) {
    const d = this.down; this.down = null;
    if (d && !d.moved && this.opt.onpick) this.opt.onpick(this.name(this.pickAt(p[0], p[1])));   // empty space: null
  }
  pleave() { this.down = null; if (this.hover !== -1) { this.hover = -1; this.invalidate(); } }
  zoom(dy) { this.cam.dist = Math.max(20, Math.min(120, this.cam.dist * Math.exp(dy * 0.001))); this.invalidate(); }
  key(e) {
    const k = e.key, c = this.cam;
    if (k === 'ArrowLeft') c.yaw += 0.1; else if (k === 'ArrowRight') c.yaw -= 0.1; else if (k === 'ArrowUp') c.pitch = Math.min(1.45, c.pitch + 0.06); else if (k === 'ArrowDown') c.pitch = Math.max(0.08, c.pitch - 0.06);
    else if (k === '+' || k === '=') c.dist = Math.max(20, c.dist * 0.9); else if (k === '-') c.dist = Math.min(120, c.dist * 1.1); else return;
    if (e.preventDefault) e.preventDefault();
    this.invalidate();
  }
}
