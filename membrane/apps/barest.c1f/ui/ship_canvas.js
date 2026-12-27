// THE PROJECT AS A STATION OF ROOMS AND CORRIDORS, DRAWN BY THE BROWSER (docs/babycode.md, "The station"; the file and class keep the name `ship`, the host hook and the `ship` value too): the engine decides WHAT (the modules, their states, the import edges,
// the selection, the filter, who works where) and writes it as ONE value, the `ship` of one canvas DomNode; this module draws it in real 3D (a perspective projection on the 2D canvas, the faces sorted far to near and flat shaded: the painter's algorithm,
// no library, no WebGL) and nothing else. The canvas is the SURROUND of the home ui's centre panel (docs/shell-activities.md). Every module is a ROOM (a flat box with a lit window strip and a door notch) on a coarse square grid; the rooms are grouped in four
// SECTORS by kind (engine south, peers north, packs east, apps west; a kind grows up and into the next sector when its own is full), joined by short corridors, and the station grows cell by cell in shells AROUND AN EMPTY CORE: the cells under the centre panel's projected footprint are reserved and never hold a room. The default camera is derived from the cells.
// The imports are cables over the roofs with arrowheads for the selection; names are drawn for the rooms near the camera. The person orbits by dragging, zooms with the wheel, and a press that is not a drag (4 px) picks the room under it; the room under the
// pointer is lit and named. There is NO loop at rest: a frame is drawn when the value changes, and one frame per change of the view (requestAnimationFrame is asked only then); a hidden page draws nothing and draws once when it is shown again.
//
//   new ShipCanvas(canvas, {onpick(name|null), onfail(why), raf, hidden})   `set(v)` takes {mods: [{n, l, k, s, i, u, w, d}], sel, pick, marks: {<module>: [...]}} or null (clear)
//   partOf(mod)  coreOf(cam)  planOf(mods)  layoutOf(mods)  buildPart(mod, at)  buildParts(value)  pipesOf(built, v, hover)  labelsOf(built, cam, v, hover)  marksOf(v, name)  project(cam, W, H, p)  pointIn(poly, x, y)   the pure parts (tests/js/ship_canvas.test.mjs)

const fnv = (s) => { let h = 2166136261; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); } return h >>> 0; };
// PROPOSALS, NOT APPROVED (docs/babycode.md): a grid cell, the tallest room, the lane of the cables, how many cables and names are drawn at rest
/** the styles of the surround (docs/babycode.md, "The styles of the surround"): the floors a style has (PROPOSALS) and whether it wraps the rooms in a facade; an unknown style is the station */
export const STYLES = { station: { levels: 3 }, building: { levels: 5 }, cage: { cage: true } };   // the styles differ only by the floors; the grid (slabs, facade, parapet) is its own switch, `v.grid`
export const styleOf = (x) => (Object.prototype.hasOwnProperty.call(STYLES, x) ? x : 'station');
const PULL = 2.4;   // PROPOSAL: the pull of one cell towards a module imported by one other module
export const CELL = 3.2, HMAX = 3.0, FLOOR = 3.4, SPAN = 20, NEAR_PIPES = 24, NEAR_NAMES = 14;
export const REF = { W: 1200, H: 800, pw: 700, ph: 544, pad: 4, core: 1 };   // core: the part of the panel that is reserved (PROPOSAL, NOT APPROVED: all of it, no room behind the panel; it was the middle 50%)   // the reference screen and the centre panel on it (700 x 68vh), with the margin of the hole
export const ACCENT = { shipping: '#b79cff', stable: '#6ee7a0', 'under construction': '#f2b45a', 'being rebuilt': '#ff7a70', parked: '#8a97a8', planned: '#7d8da1' };
const HULL = { shipping: [88, 112, 138], stable: [88, 112, 138], 'under construction': [118, 124, 134], 'being rebuilt': [108, 96, 98], parked: [40, 46, 54], planned: [26, 32, 40] };
const LIGHT = (() => { const l = [-0.4, 0.8, 0.45], n = Math.hypot(...l); return l.map((c) => c / n); })();
const hexRgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const KINDS = { engine: ['base', 's'], peer: ['peers', 'n'], pack: ['packs', 'e'], app: ['apps', 'w'] };
const wingOf = (m) => (KINDS[m.k] ? KINDS[m.k] : [['peers', 'n'], ['packs', 'e'], ['apps', 'w']][Math.max(0, Math.min(2, m.l | 0))]);

/** the part of one module: the same module gives the same room. Size from `d` (lines of code) if the data has it, else from how many imports and importers it has. */
export function partOf(m) {
  const h = fnv(String(m.n));
  const deg = m.d != null && m.d > 0 ? Math.log10(1 + m.d / 50) * 2.2 : (m.i || []).length + (m.u || []).length;
  const t = Math.min(1, Math.sqrt(Math.max(0, deg)) / 5), u = CELL * 0.5 * 0.8 * (0.55 + 0.45 * t);
  const p = (k) => ((h >>> k) & 255) / 255;
  return { engine: m.k === 'engine', u, w: 2 * u * (0.7 + 0.3 * p(8)), d: 2 * u * (0.7 + 0.3 * p(16)), h: 1.4 + (HMAX - 1.4) * (0.25 + 0.75 * t) * (0.7 + 0.3 * p(24)), hash: h };
}

// ---- the camera ----
export const CAM0 = { yaw: 0, pitch: 0.95, dist: 150, fov: 0.4, tx: 0, ty: 0, tz: 0 };   // dist is a placeholder: the station's own camera is derived from its cells (planOf)
const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const FOV_MIN = 0.4, FOV_MAX = 1.9, FOV0 = 1.2, STEP = 0.0005;   // PROPOSALS, NOT APPROVED: the field of view runs from FOV_MIN to FOV_MAX and starts at FOV0; one wheel unit moves the zoom `u` by STEP
export const NEAR = 0.5, INSIDE = 0.5, CLOSEST = 0.03, EYE = 1.4;   // PROPOSALS, NOT APPROVED (docs/babycode.md, "One camera"): the near plane; inside = under this fraction of the radius; the closest distance is this fraction; the eye height at the closest
export function basis(cam) {
  const ty = cam.ty + (cam.inb ? EYE * Math.max(0, 1 - cam.dist / cam.inb) : 0);   // inside, the look-at (and so the eye) rises to eye height
  const cp = Math.cos(cam.pitch), eye = [cam.tx + cam.dist * cp * Math.sin(cam.yaw), ty + cam.dist * Math.sin(cam.pitch), cam.tz + cam.dist * cp * Math.cos(cam.yaw)];
  const F = [-cp * Math.sin(cam.yaw), -Math.sin(cam.pitch), -cp * Math.cos(cam.yaw)];   // the way it looks: away from the orbit offset (at distance 0 the eye is the pivot and this is the head's direction)
  let r = cross(F, [0, 1, 0]); const rm = Math.hypot(...r) || 1; r = r.map((c) => c / rm);
  return { eye, F, r, u: cross(r, F) };
}
/** a world point to the screen: [x, y, depth] (null when it is behind the camera) */
export function project(cam, W, H, p, B = basis(cam)) {
  const q = sub(p, B.eye), z = dot(q, B.F);
  if (z < NEAR) return null;
  const k = (H / 2) / Math.tan(cam.fov / 2) / z;
  return [W / 2 + dot(q, B.r) * k, H / 2 - dot(q, B.u) * k, z];
}
/** a polygon in view space ([x, y, z], z forward) clipped to the near plane (Sutherland-Hodgman, one plane): what crosses it is cut, what is behind it is gone */
export function clipNear(poly, near = NEAR) {
  const out = [];
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i], b = poly[(i + 1) % poly.length], ain = a[2] >= near, bin = b[2] >= near;
    if (ain) out.push(a);
    if (ain !== bin) { const t = (near - a[2]) / (b[2] - a[2]); out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, near]); }
  }
  return out;
}
/** the zoom `u` in [0, 2] as a distance and a field of view: 0..1 widens the view at the centre (the eye is the pivot); past 1 the eye leaves outward (the distance grows geometrically to 3 times the fitted one, the view narrows back to FOV_MIN) */
export function zoomOf(u, fitDist, radius) {
  if (u <= 1) return { dist: 0, fov: FOV_MIN + (FOV_MAX - FOV_MIN) * u };
  const t = u - 1, d1 = CLOSEST * radius; return { dist: d1 * Math.pow((3 * fitDist) / d1, t), fov: FOV_MAX + (FOV_MIN - FOV_MAX) * t };
}
export function pointIn(poly, x, y) {
  let c = false;
  for (let i = 0, j = poly.length - 2; i < poly.length; j = i, i += 2) if ((poly[i + 1] > y) !== (poly[j + 1] > y) && x < ((poly[j] - poly[i]) * (y - poly[i + 1])) / (poly[j + 1] - poly[i + 1]) + poly[i]) c = !c;
  return c;
}

/** THE EMPTY CORE: the cells (on every floor) whose projected box touches the centre panel's rectangle on the reference screen at the camera; {cells: Set of 'i,j,k', i0..j1: the bounds of the floor 0} */
export function coreOf(cam = CAM0, ref = REF, LEVELS = STYLES.station.levels) {
  const B = basis(cam), hw = (ref.pw * ref.core) / 2, hh = (ref.ph * ref.core) / 2, R = [ref.W / 2 - hw - ref.pad, ref.H / 2 - hh - ref.pad, ref.W / 2 + hw + ref.pad, ref.H / 2 + hh + ref.pad], cells = new Set();
  let i0 = 1e9, i1 = -1e9, j0 = 1e9, j1 = -1e9;
  for (let k = 0; k < LEVELS; k++) for (let i = -SPAN; i <= SPAN; i++) for (let j = -SPAN; j <= SPAN; j++) {
    const c0 = project(cam, ref.W, ref.H, [i * CELL, 0, j * CELL], B); if (!c0) continue;
    const reach = ((CELL * 1.5 + k * FLOOR + HMAX + 2.2) * (ref.H / 2)) / Math.tan(cam.fov / 2) / c0[2];   // a cell far from the panel on the screen is not in the hole: skip the exact test
    if (c0[0] < R[0] - reach || c0[0] > R[2] + reach || c0[1] < R[1] - reach || c0[1] > R[3] + reach) continue;
    let x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9, ok = true;
    for (const a of [-0.5, 0.5]) for (const b of [-0.5, 0.5]) for (const y of [0, k * FLOOR + HMAX + 2.2]) {
      const s = project(cam, ref.W, ref.H, [(i + a) * CELL, y, (j + b) * CELL], B); if (!s) { ok = false; continue; }
      x0 = Math.min(x0, s[0]); x1 = Math.max(x1, s[0]); y0 = Math.min(y0, s[1]); y1 = Math.max(y1, s[1]);
    }
    if (ok && x0 < R[2] && x1 > R[0] && y0 < R[3] && y1 > R[1]) { cells.add(i + ',' + j + ',' + k); if (k === 0) { i0 = Math.min(i0, i); i1 = Math.max(i1, i); j0 = Math.min(j0, j); j1 = Math.max(j1, j); } }
  }
  const foot = new Set([...cells].filter((k) => k.endsWith(',0')).map((k) => k.split(',').slice(0, 2).join(',')));   // the hole on the ground: what a cable keeps off
  return { cells, foot, i0, i1, j0, j1 };
}

const SIDES = ['n', 'e', 's', 'w'];
export const sectorOf = (c, i, j) => {
  const u = (i - (c.i0 + c.i1) / 2) / ((c.i1 - c.i0) / 2 + 1), v = (j - (c.j0 + c.j1) / 2) / ((c.j1 - c.j0) / 2 + 1);
  return Math.abs(u) >= Math.abs(v) ? (u > 0 ? 'e' : 'w') : (v > 0 ? 's' : 'n');
};
const N4 = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/** the cells nearest the hole first: [{i, j, k, d}] (d: the distance on the plan from the footprint of the hole, the same on every floor, so a floor is a ring around the panel and the floors stack on it), by a flood from the footprint; a cell that is in the hole of its own floor is left out */
function shells(core, LEVELS) {
  const W = 2 * SPAN + 1, id = (i, j) => (i + SPAN) * W + (j + SPAN), dist = new Int16Array(W * W).fill(-1), q = [];
  for (const key of core.cells) { const [i, j] = key.split(',').map(Number); if (dist[id(i, j)] < 0) { dist[id(i, j)] = 0; q.push([i, j]); } }
  for (let h = 0; h < q.length; h++) {
    const [i, j] = q[h], d = dist[id(i, j)];
    for (const [a, b] of N4) { const x = i + a, y = j + b; if (x < -SPAN || x > SPAN || y < -SPAN || y > SPAN || dist[id(x, y)] >= 0) continue; dist[id(x, y)] = d + 1; q.push([x, y]); }
  }
  const out = [];
  for (const [i, j] of q) { const d = dist[id(i, j)]; if (d < 1 || d > 12) continue; for (let k = 0; k < LEVELS; k++) if (!core.cells.has(i + ',' + j + ',' + k)) out.push({ i, j, k, d, key: i + ',' + j + ',' + k }); }
  return out.sort((a, b) => a.d - b.d || a.k - b.k || a.i - b.i || a.j - b.j);
}

/** the floor of every module by the architecture: the longest path down the import graph (a module that imports nothing is depth 0; one that imports others is one above the highest of them). A cycle is cut deterministically: the modules are visited in the order of their names, their imports in the order of theirs, and an import of a module still being visited (it closes a cycle) is left out. */
export function depthsOf(mods) {
  const by = new Map(mods.map((m) => [m.n, m])), dep = new Map(), open = new Set(), imps = (n) => [...new Set(by.get(n).i || [])].filter((t) => by.has(t) && t !== n).sort();
  const go = (n) => { if (dep.has(n)) return dep.get(n); open.add(n); let d = 0; for (const t of imps(n)) if (!open.has(t)) d = Math.max(d, 1 + go(t)); open.delete(n); dep.set(n, d); return d; };
  for (const n of [...by.keys()].sort()) go(n);
  return { dep, imps };
}

/** where each module sits, for a hole: the architecture decides, the hash only breaks ties. The modules are taken floor by floor (the floor is the import depth, at most 4 floors), a module that imports takes the free cell nearest the module it imports (the one just below it: the highest import, then the most imported, then the name) with a slight pull to the panel; a module that imports nothing takes the free cell nearest the panel, with a mild pull to its kind's side. {i, j, k, x, z, y, wing, pi, pj, link, anchor} (pi, pj: the neighbour cell its corridor goes to, link: 'room', 'hole' or null) */
function place(mods, core, LEVELS) {
  const out = {}, order = core.order || (core.order = shells(core, LEVELS)), used = new Map(), { dep, imps } = depthsOf(mods), floors = Array.from({ length: LEVELS }, () => []), users = new Map();
  for (const c of order) { if (c.sec === undefined) c.sec = SIDES.indexOf(sectorOf(core, c.i, c.j)); floors[c.k].push(c); }
  for (const m of mods) for (const t of imps(m.n)) users.set(t, (users.get(t) || 0) + 1);
  const list = mods.slice().sort((a, b) => dep.get(a.n) - dep.get(b.n) || fnv(a.n) - fnv(b.n) || (a.n < b.n ? -1 : 1));
  const cj = (core.j0 + core.j1) / 2, ci = (core.i0 + core.i1) / 2, secN = [0, 0, 0, 0];
  for (const m of list) {
    const [wing, side] = wingOf(m), me = SIDES.indexOf(side), k = Math.min(dep.get(m.n), LEVELS - 1), hm = fnv(m.n);
    const pl = imps(m.n).filter((t) => out[t]), anc = pl.slice().sort((a, b) => (users.get(a) || 0) - (users.get(b) || 0) || out[b].k - out[a].k || (a < b ? -1 : 1))[0], A = anc ? out[anc] : null;
    let best = null, bc = 1e9;
    for (const c of floors[k]) {
      if (used.has(c.key)) continue;
      let low = true; for (let kk = 0; kk < c.k; kk++) if (core.cells.has(c.i + ',' + c.j + ',' + kk)) low = false;
      if (!low) continue;
      const df = Math.abs(c.sec - me), pen = Math.min(df, 4 - df) * 0.4, tie = ((((hm ^ Math.imul((c.i * 73856093) ^ (c.j * 19349663) ^ (c.k * 83492791), 2654435761)) >>> 8) % 1000) / 1000) * 0.9;
      let pull = 0; for (const t of pl) pull += (PULL / (users.get(t) || 1)) * Math.min(4, Math.abs(c.i - out[t].i) + Math.abs(c.j - out[t].j) + Math.abs(k - out[t].k) * 0.5);   // the rarer the import, the stronger the pull
      const cost = pull + 1.6 * c.d + pen + 0.1 * secN[c.sec] + tie;
      if (cost < bc) { bc = cost; best = c; }
    }
    if (!best) continue;
    let pi = best.i, pj = best.j, link = null;
    const nb = N4.map(([a, b]) => [best.i + a, best.j + b]), room = (x) => used.has(x[0] + ',' + x[1] + ',' + best.k);
    const first = (A && nb.find((x) => x[0] === A.i && x[1] === A.j && A.k === best.k && room(x))) || nb.find(room);
    if (first) { pi = first[0]; pj = first[1]; link = 'room'; }
    else { const h = nb.find((x) => core.cells.has(x[0] + ',' + x[1] + ',' + best.k)); if (h) { pi = h[0]; pj = h[1]; link = 'hole'; } else { const dx = ci - best.i, dz = cj - best.j; pi = best.i + (Math.abs(dx) >= Math.abs(dz) ? Math.sign(dx) : 0); pj = best.j + (Math.abs(dx) >= Math.abs(dz) ? 0 : Math.sign(dz)); } }
    used.set(best.key, 1); secN[best.sec]++;
    out[m.n] = { i: best.i, j: best.j, k: best.k, x: best.i * CELL, z: best.j * CELL, y: best.k * FLOOR, wing, pi, pj, link, anchor: anc || null };
  }
  return out;
}

/** the screen box of every placed cell at a camera (the mass the camera has to fit) */
function massFits(lay, cam, ref) {
  const B = basis(cam), M = 24; let x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9;
  for (const p of Object.values(lay)) for (const a of [-0.5, 0.5]) for (const b of [-0.5, 0.5]) for (const y of [0, p.y + HMAX + 2.2]) {
    const s = project(cam, ref.W, ref.H, [p.x + a * CELL, y, p.z + b * CELL], B); if (!s) return false;
    x0 = Math.min(x0, s[0]); x1 = Math.max(x1, s[0]); y0 = Math.min(y0, s[1]); y1 = Math.max(y1, s[1]);
  }
  return x0 >= M && x1 <= ref.W - M && y0 >= M && y1 <= ref.H - M;
}
const DISTS = Array.from({ length: 34 }, (_, n) => 40 * Math.pow(1.12, n));
let memo = {}; const HOLES = { station: [], building: [] };   // the hole (and its shells) of each distance of the ladder: it does not depend on the modules
/** the station of a list of modules: {lay, core, cam}; the camera is the nearest of a ladder at which the mass, laid out around the hole of that very distance, fits the reference screen (the same data gives the same camera) */
export function planOf(mods, style) {
  style = styleOf(style); const lv = STYLES[style].levels;
  const key = mods.map((m) => [m.n, m.k, m.l, (m.i || []).length + (m.u || []).length].join(':')).sort().join('|');
  if (memo[style] && memo[style].key === key) return memo[style].plan;
  const at = (n) => { const cam = { ...CAM0, dist: DISTS[n] }, core = HOLES[style][n] || (HOLES[style][n] = coreOf(cam, REF, lv)), lay = place(mods, core, lv); return { cam, core, lay, fit: massFits(lay, cam, REF) }; };
  let lo = 0, hi = DISTS.length - 1, best = at(hi);
  if (best.fit) while (lo < hi) { const mid = (lo + hi) >> 1, r = at(mid); if (r.fit) { hi = mid; best = r; } else lo = mid + 1; }
  const radius = Math.max(1, ...Object.values(best.lay).map((c) => Math.hypot(c.x, c.z))) + CELL / 2, plan = { cam: { ...best.cam, inb: INSIDE * radius }, core: best.core, lay: best.lay, style, radius }; memo[style] = { key, plan };
  return plan;
}
export const layoutOf = (mods, style) => planOf(mods, style).lay;

// ---- the solids: a face is {v: [[x,y,z]...], n, col, em: emissive, win: a window, door, st: stroke colour, mi: the module}, turned to face away from the solid's middle; every face is a rectangle on an axis ----
function face(out, ctr, v, col, o = {}) {
  let n = cross(sub(v[1], v[0]), sub(v[2], v[0]));
  const m = Math.hypot(...n) || 1; n = n.map((c) => c / m);
  const mid = v.reduce((s, p) => [s[0] + p[0] / v.length, s[1] + p[1] / v.length, s[2] + p[2] / v.length], [0, 0, 0]);
  if (dot(n, sub(mid, ctr)) < 0) { v = v.slice().reverse(); n = n.map((c) => -c); }
  out.push({ v, n, col, ...o });
}
function box(out, x, y, z, w, h, d, col, o) {
  const ctr = [x, y + h / 2, z], X = [x - w / 2, x + w / 2], Y = [y, y + h], Z = [z - d / 2, z + d / 2], P = (i, j, k) => [X[i], Y[j], Z[k]];
  for (const q of [[P(0, 0, 0), P(1, 0, 0), P(1, 1, 0), P(0, 1, 0)], [P(0, 0, 1), P(1, 0, 1), P(1, 1, 1), P(0, 1, 1)], [P(0, 0, 0), P(0, 0, 1), P(0, 1, 1), P(0, 1, 0)], [P(1, 0, 0), P(1, 0, 1), P(1, 1, 1), P(1, 1, 0)], [P(0, 1, 0), P(1, 1, 0), P(1, 1, 1), P(0, 1, 1)]]) face(out, ctr, q, col, o);
}
/** a quad on a wall: `s` the side (n, s, e, w: -z, +z, +x, -x), t the middle along the wall, y0..y1 high, len long, just off the wall */
function onWall(out, x, z, w, d, s, t, y0, y1, len, col, o) {
  const e = 0.012, ctr = [x, (y0 + y1) / 2, z];
  const P = s === 'n' || s === 's' ? (a, y) => [x + t + a, y, z + (s === 'n' ? -1 : 1) * (d / 2 + e)] : (a, y) => [x + (s === 'e' ? 1 : -1) * (w / 2 + e), y, z + t + a];
  face(out, ctr, [P(-len / 2, y0), P(len / 2, y0), P(len / 2, y1), P(-len / 2, y1)], col, o);
}
const SIDE = { n: [0, -1], s: [0, 1], e: [1, 0], w: [-1, 0] };
const sideToward = (dx, dz) => (dx > 0 ? 'e' : dx < 0 ? 'w' : dz > 0 ? 's' : 'n');

/** every face and line of one module's room at its place: the box, the window strip, the door toward its corridor, a vent, then what its state does to the hull */
export function buildPart(m, at, flags = {}) {
  const sp = partOf(m), st = m.s || 'stable', hull = HULL[st] || HULL.stable, mi = flags.mi, acc = hexRgb(ACCENT[st] || ACCENT.stable);
  const faces = [], lines = [], { x, z } = at, y0 = at.y || 0, { w, d, h } = sp, lit = st === 'stable' || st === 'shipping' || st === 'under construction';
  const hv = hull.map((c) => c * (0.9 + (sp.hash % 20) / 100)), toward = sideToward((at.pi ?? at.i) - at.i, (at.pj ?? at.j) - at.j);
  box(faces, x, y0, z, w, h, d, hv, {});
  for (const s of ['n', 's', 'e', 'w']) {   // the window strip, on every wall that is not the door's
    const len = (s === 'n' || s === 's' ? w : d) * 0.74;
    if (s !== toward && lit) onWall(faces, x, z, w, d, s, 0, y0 + h * 0.55, y0 + h * (st === 'stable' || st === 'shipping' ? 0.78 : 0.68), len, st === 'stable' || st === 'shipping' ? [255, 226, 150] : [255, 160, 60], { em: true, win: true });
  }
  const dl = (toward === 'n' || toward === 's' ? w : d);
  onWall(faces, x, z, w, d, toward, 0, y0, y0 + Math.min(h * 0.55, 1.4), Math.min(0.8, dl * 0.4), [14, 18, 24], { door: true });
  box(faces, x - w * 0.28, y0 + h, z + d * 0.22, 0.38, 0.28, 0.38, hv.map((c) => c * 1.1), {});   // a vent
  if (sp.engine) { const [sx, sz] = SIDE[toward]; for (const k of [-1, 1]) box(faces, x - sx * (w / 2 + 0.3) + (sz ? k * w * 0.25 : 0), y0 + 0.2, z - sz * (d / 2 + 0.3) + (sx ? k * d * 0.25 : 0), sz ? 0.55 : 0.6, 0.9, sx ? 0.55 : 0.6, lit ? [150, 200, 240] : [40, 46, 54], { em: lit }); }
  if (st === 'shipping') { const a = w * 0.52, b = d * 0.52, C = [[-a, -b], [a, -b], [a, b], [-a, b]], rc = hexRgb(ACCENT.shipping); for (let i = 0; i < 4; i++) { const p = C[i], q = C[(i + 1) % 4]; lines.push({ a: [x + p[0], y0 + h + 0.05, z + p[1]], b: [x + q[0], y0 + h + 0.05, z + q[1]], col: rc, w: 1.6, ring: true }); } }   // released: a ring round the roof
  if (st === 'under construction') {   // scaffolding: a cage of lines around and above, a crane with an orange lamp
    const a = w * 0.62, b = d * 0.62, H = h + 0.8, C = [[-a, -b], [a, -b], [a, b], [-a, b]], ac = [242, 180, 90];
    for (let i = 0; i < 4; i++) { const p = C[i], q = C[(i + 1) % 4]; lines.push({ a: [x + p[0], y0, z + p[1]], b: [x + p[0], y0 + H, z + p[1]], col: ac, w: 1 }, { a: [x + p[0], y0 + H, z + p[1]], b: [x + q[0], y0 + H, z + q[1]], col: ac, w: 1 }, { a: [x + p[0], y0 + H * 0.5, z + p[1]], b: [x + q[0], y0 + H * 0.5, z + q[1]], col: ac, w: 0.6 }); }
    const cx = x + a, cz = z + b, top2 = y0 + H + 1.4;
    lines.push({ a: [cx, y0, cz], b: [cx, top2, cz], col: ac, w: 1.4 }, { a: [cx, top2, cz], b: [x - a, top2, z], col: ac, w: 1.4 });
    box(faces, cx, top2, cz, 0.18, 0.18, 0.18, [255, 150, 40], { em: true });
  }
  if (st === 'being rebuilt') {   // open panels: the roof is a dark recess edged in red, two flaps stand open
    const T = y0 + h;
    face(faces, [x, T, z + 5], [[x - w * 0.4, T + 0.02, z - d * 0.4], [x + w * 0.4, T + 0.02, z - d * 0.4], [x + w * 0.4, T + 0.02, z + d * 0.4], [x - w * 0.4, T + 0.02, z + d * 0.4]], [14, 10, 12], { st: acc });
    for (const s of [-1, 1]) face(faces, [x, T - 5, z], [[x + s * w * 0.5, T, z - d * 0.5], [x + s * w * 0.5, T, z + d * 0.5], [x + s * (w * 0.5 + 0.2 * h), T + 0.4 * h, z + d * 0.5], [x + s * (w * 0.5 + 0.2 * h), T + 0.4 * h, z - d * 0.5]], hv.map((c) => c * 1.15), { st: acc, flap: true });
  }
  for (const f of faces) f.mi = mi;
  if (flags.pod) {   // babyclaude: a small cyan pod (a box with a lit cap) docked on the roof, with a tether
    const o = { mi, pod: true }, px = x + w * 0.25, pz = z - d * 0.25, T = y0 + h + 1.0;
    box(faces, px, T - 0.2, pz, 0.5, 0.18, 0.5, [60, 140, 160], o); box(faces, px, T - 0.02, pz, 0.34, 0.26, 0.34, [120, 240, 255], { ...o, em: true });
    lines.push({ a: [px, y0 + h, pz], b: [px, T - 0.2, pz], col: [120, 240, 255], w: 0.8 });
  }
  return { faces, lines, top: [x, y0 + h, z], h };
}

/** the short corridors from each room to the room (or the hole's edge) it touches on its floor */
function corridors(parts, lay) {
  const faces = [], at = new Map(parts.map((p) => [lay[p.m.n].i + ',' + lay[p.m.n].j + ',' + lay[p.m.n].k, p]));
  for (const p of parts) {
    const a = lay[p.m.n]; if (!a.link) continue;
    const q = at.get(a.pi + ',' + a.pj + ',' + a.k), s = sideToward(a.pi - a.i, a.pj - a.j), [sx, sz] = SIDE[s], sp = partOf(p.m);
    const half = (sx ? sp.w : sp.d) / 2, far = q ? (sx ? partOf(q.m).w : partOf(q.m).d) / 2 : CELL / 2 - 0.1, len = CELL - half - far + 0.04, mid = (half + (CELL - far)) / 2;
    box(faces, a.x + sx * mid, a.y, a.z + sz * mid, sx ? len : 0.7, 0.28, sz ? len : 0.7, [64, 80, 102], { corridor: true });
  }
  return faces;
}

/** the panel's content on a screen W x H (the panel's box: its composer sits at the bottom of it) and the corner's legend and chips (bottom left): the places a selected room is moved out of and a name is kept off (PROPOSALS) */
export const contentRect = (W, H, k = 1) => { const pw = Math.min(700, 0.88 * W) * k, ph = 0.68 * H * k; return [W / 2 - pw / 2, H / 2 - ph / 2, W / 2 + pw / 2, H / 2 + ph / 2]; };
export const cornerRect = (W, H) => [0, H - 170, Math.min(560, 0.46 * W), H];

export const marksOf = (v, name) => (v && v.marks && Array.isArray(v.marks[name]) ? v.marks[name] : []);   // the hook for the activity pods (a later task): empty today

/** the building's outside: a slab under every room, a faint glass facade round the plan with a line at every floor (the rooms show through), and a low parapet round the flat roof */
function buildShell(parts, lay) {
  const out = [], cells = parts.map((p) => lay[p.m.n]); if (!cells.length) return out;
  const i0 = Math.min(...cells.map((c) => c.i)), i1 = Math.max(...cells.map((c) => c.i)), j0 = Math.min(...cells.map((c) => c.j)), j1 = Math.max(...cells.map((c) => c.j)), K = Math.max(...cells.map((c) => c.k)) + 1, top = K * FLOOR;
  for (const c of cells) box(out, c.x, c.k * FLOOR - 0.25, c.z, CELL * 0.98, 0.25, CELL * 0.98, [58, 72, 92], { slab: true });
  const X0 = (i0 - 0.5) * CELL, X1 = (i1 + 0.5) * CELL, Z0 = (j0 - 0.5) * CELL, Z1 = (j1 + 0.5) * CELL, ctr = [(X0 + X1) / 2, top / 2, (Z0 + Z1) / 2], G = [150, 200, 230];
  for (let k = 0; k < K; k++) {
    const y0 = k * FLOOR, y1 = y0 + FLOOR;
    for (let i = i0; i <= i1; i++) { const a = (i - 0.5) * CELL, b = (i + 0.5) * CELL; for (const z of [Z0, Z1]) face(out, ctr, [[a, y0, z], [b, y0, z], [b, y1, z], [a, y1, z]], G, { ghost: true }); }
    for (let j = j0; j <= j1; j++) { const a = (j - 0.5) * CELL, b = (j + 0.5) * CELL; for (const x of [X0, X1]) face(out, ctr, [[x, y0, a], [x, y0, b], [x, y1, b], [x, y1, a]], G, { ghost: true }); }
  }
  for (let i = i0; i <= i1; i++) for (const z of [Z0, Z1]) box(out, i * CELL, top, z, CELL, 0.5, 0.3, [96, 118, 142], { parapet: true });
  for (let j = j0; j <= j1; j++) for (const x of [X0, X1]) box(out, x, top, j * CELL, 0.3, 0.5, CELL, [96, 118, 142], { parapet: true });
  return out;
}


// ---- the cage style (docs/babycode.md, "The cage style"): every part is a tile on an inner face of a cage around the eye; the faces are covered exactly ----
export const CAGE = 10;   // PROPOSAL, NOT APPROVED: the half-edge of the cage (it only scales the picture: the radius is the corner's distance)
export const AXIS_LOCK = 6, FRICTION = 0.94, VSAMPLE = 80, SNAP_EASE = 0.35, RUBBER = 0.4, RMIN = 4, WHEEL = 100, WHEEL_GAP = 150, EASE = 12;   // PROPOSALS, NOT APPROVED: the fewest cells to a face's edge, the wheel delta of one step (a notch), the frames of a step's move
const PANEL = [14, 22, 36], STRIP = 0.1;   // PROPOSAL, NOT APPROVED: the state strip along the bottom of a tile, as a share of its height
/** LEVEL 1, the GROUP MENU CAGE (docs/babycode.md, "Level 1 is the GROUP MENU CAGE"): the left wall lists the groups (kinds), the front wall holds the members of the current group, the right wall continues them (a tape of pages), the ceiling is the previous group, the floor the next */
const KCOL = { peer: '#6ee7a0', pack: '#7cc4ff', engine: '#ff7a70', app: '#b79cff' };   // a kind's colour mark (PROPOSALS)
export const NR = 5, MENUFOV = (100 * Math.PI) / 180, FRONT_H = 0.78, FRONT_TOP = 0.173, FRONT_W = 0.72;   // PROPOSALS, NOT APPROVED (docs/babycode.md, "The room"): 5 rows of tiles per wall; a 100 degree vertical view; the FRONT wall is 78% of the window height with its top edge at 17.3% of it (so it grows downward only) and about 72% of its width (the columns follow the window's aspect)
/** the columns of the grid follow the window's aspect so the front wall fills about FRONT_W of the width with square tiles: set by `setGrid(W, H)` (the canvas does it at every draw); NC, PAGE, VTOP, the pattern's size and the floor's cells follow */
export let LISTW = 1.4, NC = 6, PAGE = NC * NR, VTOP = (NR * (2 * CAGE)) / NC / 2, POP_COLS = NC - 2, FLOOR_CELLS = NC, WIN = null;
export const POP_ROWS = NR - 2, FLAT_ROW = 34, FLAT_MARGIN = 6;   // PROPOSALS: the flat cells on the floor and ceiling are at least 34 px tall (the floor strip under the wall is 46 px) and stay 6 px inside the face's visible rectangle
/** the front wall's height as a fraction of the window: FRONT_H, less where the floor strip would be under a row of flat cells (FLAT_ROW plus two margins) */
export const frontH = (H) => Math.min(FRONT_H, 1 - FRONT_TOP - (FLAT_ROW + 2 * FLAT_MARGIN) / H);
export function gridCols(W, H) { return Math.max(6, Math.min(14, Math.ceil((FRONT_W * NR * (W / H)) / frontH(H) - 0.2))); }
export function setGrid(W, H) { NC = gridCols(W, H); PAGE = NC * NR; VTOP = (NR * (2 * CAGE)) / NC / 2; POP_COLS = NC - 2; FLOOR_CELLS = NC; const cx = Math.floor((POP_COLS - 1) / 2), cy = Math.floor((POP_ROWS - 1) / 2); WIN = { l: cx + 0.5, r: POP_COLS - cx - 0.5, u: cy + 0.5, d: POP_ROWS - cy - 0.5 };
  const t = Math.tan(MENUFOV / 2), d = VTOP / (frontH(H) * t), vis = d - CAGE / (t * (W / H)); LISTW = Math.max(0.5, Math.min((2 * CAGE) / NC, 0.92 * vis)); }   // the side walls are narrow strips: the list's tiles are as deep as the strip shows (one column)
setGrid(1440, 900);
/** the camera of the cage for a window: the eye on the middle line at a height that puts the front wall's top at FRONT_TOP and its bottom at FRONT_TOP + frontH, no pitch; returns {fov, ty, tz} (the eye's height over the centre and its place along z) */
export function menuCam(W, H) {
  const fh = frontH(H), d = VTOP / (fh * Math.tan(MENUFOV / 2)), ey = VTOP * (1 - (1 - 2 * FRONT_TOP) / fh);   // the eye's height over the wall's middle: puts the wall's top at FRONT_TOP
  return { fov: MENUFOV, ty: ey - EYE, tz: -CAGE + d };
}

const GORDER = ['peer', 'pack', 'engine', 'app'];
export function groupsOf(mods, structure) {
  const { dep } = depthsOf(mods), cmp = (x, y) => dep.get(mods[x].n) - dep.get(mods[y].n) || (mods[x].n < mods[y].n ? -1 : mods[x].n > mods[y].n ? 1 : 0);
  if (structure && Array.isArray(structure.groups)) {   // the cube type's own structure (data): an ordered list of {key, label, f, v | rest}; a member may be in several groups; empty groups are not listed
    const out = [], named = {}, all = mods.map((_, i) => i);
    for (const g of structure.groups) {
      if (g.rest) { const seen = [...new Set(mods.map((m) => m[g.f]).filter((x) => x !== undefined && x !== null && !(named[g.f] || []).includes(x)))].sort(); for (const val of seen) { const ids = all.filter((i) => mods[i][g.f] === val).sort(cmp); out.push({ k: String(val), label: String(val), f: g.f, v: [val], n: ids.length, ids }); } continue; }
      const ids = (g.f ? all.filter((i) => (g.v || []).includes(mods[i][g.f])) : all.slice()).sort(cmp); if (g.f) named[g.f] = [...(named[g.f] || []), ...(g.v || [])];
      if (ids.length) out.push({ k: g.key, label: g.label || plural(g.key), f: g.f, v: g.v, n: ids.length, ids });
    }
    return out;
  }
  const by = {}; mods.forEach((m, i) => (by[m.k] = by[m.k] || []).push(i));
  const ks = [...GORDER.filter((k) => by[k]), ...Object.keys(by).filter((k) => !GORDER.includes(k)).sort()];
  return ks.map((k) => ({ k, n: by[k].length, ids: by[k].sort(cmp) }));
}
/** a group's name in the plural: the kinds add an s, a class is classes */
export const plural = (k) => (k === 'class' ? 'classes' : k + 's');
export const pagesOf = (g) => Math.max(1, Math.ceil(g.n / PAGE));
/** THE DEPTH CATALOGUE (docs/babycode.md, "The left wall is the depth catalogue"): inside a part the catalogue is one TAB per level, a grid rectangle two cells wide and half a cell high in the top row of the wall in front (the left wall is out of the 90 degree view at the inner levels), oldest leftmost, each labelled with its breadcrumb segment; the current one is lit, the older ones dim and receding (TAB_DIM, a PROPOSAL); derived from the same trail as the breadcrumb */
export const TAB_DIM = [0.45, 0.65, 1];
export function tabsOf(built, v) {
  const d = built.depth | 0; if (!d) return [];
  const w = (2 * CAGE) / NC, tr = (v && v.trail && v.trail.length ? v.trail : ['Project']).slice(0, d + 1), out = [];
  for (let i = 0; i <= d; i++) { const a0 = -CAGE + i * 2 * w, a1 = a0 + 2 * w, v1 = CAGE, v0 = CAGE - 0.5 * w; out.push({ i, label: tr[i] || '', cur: i === d, poly: stripPoly(a0, a1, v0, v1), mid: [(a0 + a1) / 2, (v0 + v1) / 2], dim: TAB_DIM[Math.min(2, d - i === 0 ? 2 : i)] }); }
  return out;
}
/** the strip round the cage: a runs along the front wall (-10..10), on to the right wall (10..30) and, the other way, to the left wall (-30..-10) */
export const stripPt = (a, v) => (a <= -CAGE ? [-CAGE, v, -2 * CAGE - a] : a >= CAGE ? [CAGE, v, a - 2 * CAGE] : [a, v, -CAGE]);
const wallN = (a) => (a < -CAGE ? [1, 0, 0] : a > CAGE ? [-1, 0, 0] : [0, 0, 1]);
const stripPoly = (a0, a1, v0, v1) => { const top = [], bot = [], mid = a0 < CAGE && a1 > CAGE ? [CAGE] : []; for (const a of [a0, ...mid, a1]) { top.push(stripPt(a, v1)); bot.unshift(stripPt(a, v0)); } return [...top, ...bot]; };
/** the faces of the menu for a state {g, pf} (pf: the page at the front, fractional during the tape): sets each part's faces and the `lay` of the visible tiles; pure of the canvas */
/** the visible rectangle of the floor (below the front wall's foot) or the ceiling (above its top) on the screen, inscribed in the face's quad and the window, M px inside; null when nothing of it shows; {x0, y0, x1, y1} */
export function faceRect(cam, W, H, B, up, M = FLAT_MARGIN) {
  const y = up ? VTOP : -VTOP, A = project(cam, W, H, [-CAGE, y, -CAGE], B), C = project(cam, W, H, [CAGE, y, -CAGE], B); if (!A || !C) return null;
  const r = up ? { x0: Math.max(A[0], M), y0: M, x1: Math.min(C[0], W - M), y1: A[1] - M } : { x0: Math.max(A[0], M), y0: A[1] + M, x1: Math.min(C[0], W - M), y1: H - M };
  return r.x1 - r.x0 > 0 && r.y1 - r.y0 >= FLAT_ROW ? r : null;
}
/** cells laid flat in a rectangle: NC columns, rows of at least FLAT_ROW px (at most 2), a last `+N more` cell when they do not fit; returns [{x, y, w, h, t, d, o}] */
export function flatLayout(cells, r) {
  if (!r || r.x1 - r.x0 < NC * 40 || !cells.length) return []; const rows = Math.max(1, Math.min(2, Math.floor((r.y1 - r.y0) / FLAT_ROW))), rh = Math.min(44, (r.y1 - r.y0) / rows), cw = (r.x1 - r.x0) / NC, cap = rows * NC, list = cells.length > cap ? [...cells.slice(0, cap - 1), { t: '+' + (cells.length - cap + 1) + ' more' }] : cells;
  return list.map((c, i) => ({ x: r.x0 + (i % NC) * cw, y: r.y0 + Math.floor(i / NC) * rh, w: cw, h: rh, t: c.t, back: c.back, lens: c.lens }));
}
/** THE TILE (docs/babycode.md, "One tile component"): the face of a member and its state strip along the bottom, the one builder for the main grid and for every raised grid; `rectAt(f, t)` is the quad from the fraction f to t of the tile's height; `m` is {n, k, s} (name, kind, state: the icon, the name and the colours come from it) and `props` the face flags of the caller (its part, its cell) */
function tileFaces(out, ctr, rectAt, m, props) {
  const st = m.s || 'stable', col = HULL[st] || HULL.stable;
  face(out, ctr, rectAt(0, 1), col, { ...props, st: BG, tile: true, m });   // no strip: the state colour is the icon's (docs/babycode.md, "Tile: icon colour and image")
}
export function layMenu(built, ms, ex = {}) {
  const M = built.menu, w = (2 * CAGE) / NC, G = M.groups, gi = Math.max(0, Math.min(G.length - 1, ms.g | 0)), lay = {}, rows = [], badges = [];
  for (const p of built.parts) p.faces = [];
  const tile = (p, poly, n, mid) => {
    tileFaces(p.faces, mid.map((c) => c * 2), poly, p.m, { mi: p.mi, n });
  };
  if (G.length) {
    const cur = G[gi];
    cur.ids.forEach((id, i) => {
      const pg = Math.floor(i / PAGE), k = i % PAGE, c = k % NC, r = Math.floor(k / NC), a0 = (pg - ms.pf) * 2 * CAGE - CAGE + c * w, a1 = a0 + w, c0 = Math.max(a0, -CAGE), c1 = Math.min(a1, 3 * CAGE);
      if (c1 - c0 < 0.02) return;
      const v1 = VTOP - r * w, v0 = v1 - w, p = built.parts[id], mid = stripPt((c0 + c1) / 2, (v0 + v1) / 2);
      tile(p, (f, t) => stripPoly(c0, c1, v0 + (v1 - v0) * f, v0 + (v1 - v0) * t), wallN((c0 + c1) / 2), mid); lay[p.m.n] = { face: 'front', u0: c0, u1: c1, v0, v1, x: mid[0], y: mid[1], z: mid[2] };
    });
    for (let q = 0; q < pagesOf(cur); q++) { const sl = q - ms.pf; if (sl > -0.7 && sl < 1.7) badges.push({ a: sl * 2 * CAGE, v: VTOP + 0.9, t: (q === 0 || sl < 0.5 ? (cur.label || plural(cur.k)).toUpperCase() : '(cont.)') + ' page ' + (q + 1) + ' / ' + pagesOf(cur) + ' · ' + (q * PAGE + 1) + '-' + Math.min(cur.n, (q + 1) * PAGE) + ' of ' + cur.n }); }
    M.prev = G[gi - 1] || null; M.next = G[gi + 1] || null;
  }
  // the list wall: a backing and one SQUARE TILE per group on the same grid as the members (the same cell, filled from the top-left: a column of NR, then the next column)
  built.extra = [];
  // the EMPTY CELLS of the grid (everything is a rectangle on the grid, and every wall reads as a wall out to the window's sides): the left wall's cells and the free cells of the page walls, faint
  const BLANK = [24, 34, 52], blank = (a0, a1, v0, v1, n) => { const c0 = Math.max(a0, -3 * CAGE), c1 = Math.min(a1, 3 * CAGE); if (c1 - c0 < 0.02) return; const mid = stripPt((c0 + c1) / 2, (v0 + v1) / 2); face(built.extra, mid.map((c) => c * 2), stripPoly(c0, c1, v0, v1), BLANK, { mi: -1, n, blank: true, em: true }); };
  const off0 = Math.max(0, gi - NR + 1); for (let r = 0; r < NR; r++) { if (off0 + r < G.length) continue; const v1 = VTOP - r * w; blank(-CAGE - LISTW, -CAGE, v1 - w, v1, [1, 0, 0]); }   // the list is ONE column that scrolls to keep the current group on screen
  if (G.length) for (const pg of [Math.floor(ms.pf), Math.floor(ms.pf) + 1]) for (let k = 0; k < PAGE; k++) { if (pg * PAGE + k < G[gi].n) continue; const c = k % NC, r = Math.floor(k / NC), a0 = (pg - ms.pf) * 2 * CAGE - CAGE + c * w, v1 = VTOP - r * w; blank(a0, a0 + w, v1 - w, v1, wallN(a0 + w / 2)); }
  G.forEach((g, i) => {
    const r = i - off0; if (r < 0 || r >= NR) return; const a1 = -CAGE, a0 = a1 - LISTW, v1 = VTOP - r * w + (ms.gs || 0) * w, v0 = v1 - w, cur = i === gi, poly = stripPoly(a0, a1, v0, v1), kc = hexRgb(g.f === 's' && g.v && ACCENT[g.v[0]] ? ACCENT[g.v[0]] : KCOL[g.k] || '#8a97a8');
    rows.push({ i, k: g.k, label: g.label || plural(g.k), n: g.n, poly, cur, mid: [(a0 + a1) / 2, (v0 + v1) / 2] });
    face(built.extra, [-30, 0, 0], poly, cur ? [52, 92, 150] : [26, 38, 60], { mi: -1, n: [1, 0, 0], row: i, st: BG }); face(built.extra, [-30, 0, 0], stripPoly(a0, a1, v0, v0 + (v1 - v0) * STRIP), kc, { mi: -1, n: [1, 0, 0], em: true });
  });
  // the previewed NEXT LEVEL's menu slides in over the list wall from the left (the deepest previewed level; the parent's rows stay beneath it)
  built.subRows = [];
  if (built.subNode) { const e = built.popK * built.popK * (3 - 2 * built.popK), sg = groupsOf(built.subNode.mods, built.subNode.structure), off = (1 - e) * 2 * w;
    face(built.extra, [-31, 0, 0], stripPoly(-3 * CAGE - off, -CAGE - 0.5 - off, -VTOP, VTOP), PANEL, { mi: -1, n: [1, 0, 0], em: true, layer: 1 });   // an OPAQUE panel over the parent's list (its tab edge, 0.5 wide, stays)
    sg.forEach((g, i) => { const r = i; if (r >= NR) return; const a1 = -CAGE - off, a0 = a1 - LISTW, v1 = VTOP - r * w, v0 = v1 - w, poly = stripPoly(a0, a1, v0, v1), kc = hexRgb(KCOL[g.k] || '#8a97a8');
      built.subRows.push({ i, label: g.label || plural(g.k), n: g.n, poly }); face(built.extra, [-31, 0, 0], poly, i === 0 ? [60, 104, 170] : [36, 56, 92], { mi: -1, n: [1, 0, 0], subrow: i, st: BG, layer: 2 }); face(built.extra, [-31, 0, 0], stripPoly(a0, a1, v0, v0 + (v1 - v0) * STRIP), kc, { mi: -1, n: [1, 0, 0], em: true, layer: 2 }); }); built.subE = e; } else built.subE = 0;
  // the FLOOR and the CEILING are surfaces of the cage; what they hold (the selection's details, the global status feed) is laid FLAT over them at render (`flatLayout`), never through their perspective
  built.floorSrc = ex.details || [];
  for (const y of [-VTOP, VTOP]) face(built.extra, [0, y * 2, 0], [[-CAGE, y, -CAGE], [CAGE, y, -CAGE], [CAGE, y, CAGE], [-CAGE, y, CAGE]], [16, 24, 38], { mi: -1, n: [0, y > 0 ? -1 : 1, 0], em: true, layer: 0 });
  built.lay = lay; built.rows = rows; built.badges = badges; built.gi = gi;
}
export const FIND_COL = '#5ad1ff';   /* PROPOSAL, NOT APPROVED: the ring of a search match */
export const ACT_COL = '#f2b84b', ACT_RATE = 0.08;   /* PROPOSALS, NOT APPROVED: the ring of a tile whose part has an activity (the agent is working on it) and how fast it beats (radians per frame) */
/** the five W's of an activity as one floor line (docs/babycode.md, "Tile cues while the agent works"); `when` is epoch seconds, shown as a local clock time */
export const actText = (a) => (a ? `${a.who} · ${a.what} · since ${new Date(Number(a.when) * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })} · why: ${a.why} · where: ${a.where}` : '');
export const DONE_COL = '#9aa7b6';   /* PROPOSAL, NOT APPROVED: the line through a done plan's tile */
/** the floor cell of a part's open plans (docs/babycode.md, "Plan-derived progress"): how many are left and since when the oldest was made; no estimate, nothing when none are left */
export const plansText = (m) => (m && m.pl > 0 ? `${m.pl} plan${m.pl === 1 ? '' : 's'} left · since ${new Date(Number(m.ps) * 1000).toLocaleDateString([], { month: 'short', day: 'numeric' })}` : '');
/** the floor's two cells for an activity: who and what; since when and why (where is the selected part itself) */
const actCells = (a) => (a ? [{ t: `${a.who} · ${a.what}` }, { t: `since ${new Date(Number(a.when) * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })} · why: ${a.why}` }] : []);
const actLines = (a) => (a ? `\nWho: ${a.who}\nWhat: ${a.what}\nWhen: ${new Date(Number(a.when) * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}\nWhy: ${a.why}\nWhere: ${a.where}` : '');
export const FOCUS_COL = '#5ad1ff', PULSE_FRAMES = 36;   /* PROPOSALS, NOT APPROVED: the agent's teleport cue: a ring on the tile and for how many frames it pulses */
export const BULK_COL = '#ffd24a';   /* PROPOSAL, NOT APPROVED: the ring of a tile in the bulk set */
export const POP_DIM = [1, 0.55, 0.35];   /* PROPOSAL, NOT APPROVED: alpha of a level by its distance below the open child (0 = the child itself); the last value repeats */
export const dimAlpha = (dist, k) => 1 - (1 - POP_DIM[Math.min(dist, POP_DIM.length - 1)]) * k;
export const POP_FRAMES = 10, POP_DEPTH_TILES = 0.35, POP_MARGIN = 12, POP_EYE = 1.5, POP_INNER = 0.62, GROW_FRAMES = 8;   // PROPOSALS, NOT APPROVED: ten eased frames, 0.35 tile edges out (a short leg), a hat that is the parent grid minus one tile on every side (4 x 3 cells of the parent's own size), kept 12 px inside the window, never nearer to the eye than 1.5 units, an inner hat 0.62 of its outer hat, eight frames for the hat to grow to the front wall
/** the cells of the DETAILS (the floor): the host's `info.cells` ({t, d?}) or, without it, the tile's name and tip lines; cut to the floor's 12 cells (6 x 2) with a last cell `+N more` */
export function popCells(v, m) {
  let c = v && v.info && Array.isArray(v.info.cells) ? v.info.cells : [{ t: m.n + ' · ' + (m.k || '') }, ...((m.tip || []).slice(1).map((t) => ({ t })))];
  if (c.length > FLOOR_CELLS) c = [...c.slice(0, FLOOR_CELLS - 1), { t: '+' + (c.length - FLOOR_CELLS + 1) + ' more' }];
  return c;
}
/** the RING PATTERN of a hat (docs/babycode.md, "Selecting a part previews the next level"): the selected component is the CENTRE cell and its sub-members grow around it in concentric square rings (ring 1 = the 8 neighbours, ring 2 the next 16, ...), each ring clockwise from its top-left, clipped to a window of POP_COLS x POP_ROWS cells (the parent grid minus one tile on each side) in which the centre sits at column 1, row 1; returns [{c, r}] (column and row relative to the centre) in filling order, the centre first */
export function ringOrder(cols = POP_COLS, rows = POP_ROWS, mirror = false, ext = null) {   // `ext` {l, r, u, d}: how many whole cells the window has beyond the centre (default: the cols x rows window around its middle); a lopsided window skips the cells outside it
  const cx = Math.floor((cols - 1) / 2), cy = Math.floor((rows - 1) / 2), out = [{ c: 0, r: 0 }], E = ext || { l: cx, r: cols - 1 - cx, u: cy, d: rows - 1 - cy }, inside = (c, r) => c >= -E.l && c <= E.r && r >= -E.u && r <= E.d;
  for (let k = 1; k <= Math.max(cols, rows) + 2; k++) {   // each ring in OPPOSITE PAIRS through the centre, so the pattern is centrally symmetric after every second member (docs/babycode.md, "Where the members go"); PROPOSAL for k > 1: the pairs' first cells in the order c descending, |r| ascending, up before down (k = 1 is the operator's own order)
    const reps = []; for (let c = -k; c <= k; c++) for (let r = -k; r <= k; r++) if (Math.max(Math.abs(c), Math.abs(r)) === k && (c > 0 || (c === 0 && r < 0))) reps.push({ c, r });
    reps.sort((a, b) => b.c - a.c || Math.abs(a.r) - Math.abs(b.r) || a.r - b.r);
    for (const q of reps) for (const z of [q, { c: -q.c || 0, r: -q.r || 0 }]) { const m = { c: mirror ? -z.c || 0 : z.c, r: z.r }; if (inside(m.c, m.r)) out.push(m); }
  }
  return out;
}
/** the cells of a previewed level around its centre: the first group's members (in order), as many as the ring capacity leaves after the centre, the last one a `+N more` cell when there are more */
export function subCells(node, cap = POP_COLS * POP_ROWS - 1, off = 0) {
  if (!node || !Array.isArray(node.mods) || !node.mods.length) return null;
  const g = groupsOf(node.mods, node.structure)[0]; if (!g) return [];
  const rest = g.ids.slice(off), all = rest.slice(0, cap).map((i) => ({ t: node.mods[i].n, k: node.mods[i].k, s: node.mods[i].s, id: node.mods[i].n })); if (rest.length <= cap) return all;
  return [...all.slice(0, cap - 1), { t: '+' + (rest.length - cap + 1) + ' more', k: 'more', id: null }];
}
/** the members the raised grid shows per page (the wheel over it moves the window by this many) and how many there are */
export function hatPaging(node) { const g = node && Array.isArray(node.mods) && node.mods.length ? groupsOf(node.mods, node.structure)[0] : null, cap = POP_COLS * POP_ROWS - 1; return { step: cap - 1, n: g ? g.n : 0, max: g ? Math.max(0, g.n - (cap - 1)) : 0 }; }
/** the previewed levels under the selection, outermost first: [{mods, structure, sel, info}, ...] (the host's `sub`, nested) */
export function subChain(v) { const out = []; for (let n = v && v.sub; n && Array.isArray(n.mods); n = n.sub) out.push(n); return out; }
/** the three views of the raised grid (docs/babycode.md, "The lens"): its contents, what the part uses, what uses it */
export const LENSES = ['contents', 'uses', 'used by', 'planned'];
export const NO_PLANNED = 'no planned parts here';
/** the planned parts whose `location` is this part (the IdePlan entities, shown as blueprint tiles: state `planned`) */
export const plannedOf = (built, m) => built.parts.filter((p) => p.m.p && p.m.loc === m.n).map((p) => p.m);
/** the source of `uses(part)` and `used_by(part)` PER KIND: a module's come from its import data (m.i / m.u); the kinds with no source yet (classes and their getters, lazy getters and setters: the engine does not expose a getter's inputs or body) give null, and the lens shows an empty ring with the floor line NO_LENS_DATA (a proposal for the engine read is in the docs: the operator decides) */
export const NO_SOURCE = ['class', 'getter', 'lazy getter', 'setter'], NO_LENS_DATA = 'not available yet';
export const lensSource = (m) => (NO_SOURCE.includes(m.k) ? null : { uses: m.i || [], used_by: m.u || [] });
export const usesOf = (m) => (lensSource(m) || { uses: [] }).uses, usedByOf = (m) => (lensSource(m) || { used_by: [] }).used_by;
/** the cells of a lens other than contents: the parts the part uses or is used by, each a jump */
/** the names a lens lists for a part (all of them: the ring shows what fits, the sub-cage shows every one) */
export function lensNames(built, m, lens) { return [...new Set(lens === 3 ? plannedOf(built, m).map((x) => x.n) : lens === 1 ? usesOf(m) : usedByOf(m))]; }
/** the view of a lens SUB-CAGE (docs/babycode.md, "The ring or the cage"): a cage level one deeper whose members are the lens's items, one group, the lens named in the trail; canvas-local, flagged */
export function lensCageView(v, lc) {
  const m = (v.mods || []).find((x) => x.n === lc.of); if (!m) return v; const by = new Map(v.mods.map((x) => [x.n, x])), names = lensNames(buildParts({ ...v, depth: v.depth | 0 }), m, lc.lens), mods = names.map((n) => by.get(n)).filter(Boolean);
  return { ...v, mods, structure: { groups: [{ key: 'all', label: LENSES[lc.lens] + ' (' + mods.length + ')' }] }, depth: (v.depth | 0) + 1, sel: null, pick: null, info: null, sub: null, enter: [], trail: [...(v.trail || []), LENSES[lc.lens] + ' of ' + lc.of], lensCage: { lens: lc.lens, of: lc.of } };
}
export function lensCells(built, m, lens, cap = POP_COLS * POP_ROWS - 1, off = 0) {
  const by = new Map(built.parts.map((p) => [p.m.n, p.m])), names = [...new Set(lens === 3 ? plannedOf(built, m).map((x) => x.n) : lens === 1 ? usesOf(m) : usedByOf(m))], rest = names.slice(off), all = rest.slice(0, cap).map((n) => ({ t: n, k: (by.get(n) || {}).k, s: (by.get(n) || {}).s, id: n }));
  return rest.length <= cap ? all : [...all.slice(0, cap - 1), { t: '+' + (rest.length - cap + 1) + ' more', k: 'more', id: null }];
}
/** the deepest selected thing's details: the info of the last previewed level that has a selection, else the part's own */
export function deepInfo(v, m) { const ch = subChain(v); for (let i = ch.length - 1; i >= 0; i--) if (ch[i].sel != null && ch[i].info) return popCells({ info: ch[i].info }, { n: ch[i].sel, k: '' }); return popCells(v, m); }
/** a name on up to two lines of `per` characters (broken after a `_ . -` or a space near the middle), the end cut with an ellipsis; the whole name is in the tooltip */
export function wrapName(t, per) {
  t = String(t); if (t.length <= per) return [t]; const cut = [...t.matchAll(/[_.\- ·]/g)].map((m) => m.index + 1).filter((i) => i <= per && i >= per / 2).pop() || per, a = t.slice(0, cut).trimEnd(), b = t.slice(cut);
  return [a, b.length > per ? b.slice(0, Math.max(1, per - 1)) + '…' : b];
}
/** the window of the ring pattern around its centre cell, in cells: how far it reaches left, right, up and down of the centre's middle */
const KCOLS = { getter: [30, 78, 96], 'lazy getter': [60, 70, 110], setter: [90, 62, 70], class: [38, 54, 82], more: [30, 40, 60] };
/** one raised grid over the tile `T`: a LEG up from the tile to the CENTRE cell (the selected component, highlighted) and the ring pattern of `cells` around it on a plane facing the viewer; the cells are `cw` wide and `ch` high (the parent's own tile size at full growth) with a small gap; the pattern's window is POP_COLS x POP_ROWS cells with the centre at column 1, row 1; returns the window's half sizes and each cell's quad */
function ringHat(faces, geo, T, centre, cx0, cy0, cz, cw, ch, node, col, st, lvl, cellsOver, cm, win = winOf({ l: WIN.l - 0.5, r: WIN.r - 0.5, u: WIN.u - 0.5, d: WIN.d - 0.5 })) {
  const cells = cellsOver || subCells(node, capOf(win.ext)) || [], ord = ringOrder(POP_COLS, POP_ROWS, false, win.ext);   // the centre cell sits at (cx0, cy0)
  const rect = (c, r, k) => { const x = cx0 + c * cw, y = cy0 - r * ch, gx = 0.04 * cw, gy = 0.04 * ch; return [[x - cw / 2 + gx, y - ch / 2 + gy, cz + k], [x + cw / 2 - gx, y - ch / 2 + gy, cz + k], [x + cw / 2 - gx, y + ch / 2 - gy, cz + k], [x - cw / 2 + gx, y + ch / 2 - gy, cz + k]]; };
  const C = rect(0, 0, 0.02), ctr = T.reduce((a, q) => [a[0] + q[0] / 4, a[1] + q[1] / 4, a[2] + q[2] / 4], [0, 0, 0]), inner = [(ctr[0] + cx0) / 2, (ctr[1] + cy0) / 2, (ctr[2] + cz) / 2];
  for (let i = 0; i < 4; i++) { const j = (i + 1) % 4; face(faces, inner, [T[i], T[j], C[j], C[i]], col.map((x) => x * 0.8), { mi: -1, leg: true, layer: 3, lvl }); }   // the extrusion of the centre tile only: no outline
  const out = [];
  const at = (q) => (f, t) => [[q[0][0], q[0][1] + (q[3][1] - q[0][1]) * f, q[0][2]], [q[1][0], q[1][1] + (q[3][1] - q[1][1]) * f, q[1][2]], [q[1][0], q[1][1] + (q[3][1] - q[1][1]) * t, q[1][2]], [q[0][0], q[0][1] + (q[3][1] - q[0][1]) * t, q[0][2]]].map((p, i) => (i < 2 ? p : p)), ctr0 = [cx0, cy0, cz - 1 + lvl * 0.01];
  tileFaces(faces, ctr0, at(C), cm || { n: centre, k: '', s: st }, { mi: -1, cell: lvl * 1000, lvl, layer: 3, ring: true });
  out.push({ q: C, t: centre, id: centre, k: 'centre', s: (cm && cm.s) || st, asp: ch / cw, sel: true, centre: true, rc: { c: 0, r: 0 } });
  cells.forEach((cl, i) => { const o = ord[i + 1]; if (!o) return; const q = rect(o.c, o.r, 0.02), sel = node && node.sel === cl.id;
    tileFaces(faces, ctr0, at(q), { n: cl.t, k: cl.k, s: cl.s }, { mi: -1, cell: i + 1 + lvl * 1000, ...(cl.id == null ? {} : { sub: cl.id }), ...(cl.k === 'more' ? { more: true } : {}), lvl, layer: 3, ring: !!sel });
    out.push({ q, t: cl.t, id: cl.id, k: cl.k, s: cl.s, asp: ch / cw, sel, rc: { c: o.c, r: o.r } });
  });
  geo.hats.push({ lvl, cells: out, node, hat: [[cx0 - win.l * cw, cy0 - win.d * ch, cz], [cx0 + win.r * cw, cy0 - win.d * ch, cz], [cx0 + win.r * cw, cy0 + win.u * ch, cz], [cx0 - win.l * cw, cy0 + win.u * ch, cz]], rect: { cx0, cy0, cw, ch } }); return { cells: out, cw, ch };
}
/** keep a hat's SCREEN rect (projected, margin POP_MARGIN) inside the window: shift it inward (its tile stays, the leg leans); a hat still larger than the window shrinks its half sizes; returns [cx, cy, scale] */
function fitScreen(scr, cx, cy, cz, cw, ch, win = WIN) {
  let sc = 1; const WIN = win;
  for (let it = 0; it < 14; it++) {
    const pts = [[-WIN.l, -WIN.d], [WIN.r, -WIN.d], [WIN.r, WIN.u], [-WIN.l, WIN.u]].map(([a, b]) => scr.project([cx + a * cw * sc, cy + b * ch * sc, cz])); if (!pts.every(Boolean)) break;
    const xs = pts.map((t) => t[0]), ys = pts.map((t) => t[1]), ppx = (Math.max(...xs) - Math.min(...xs)) / ((WIN.l + WIN.r) * cw * sc) || 1, M = POP_MARGIN, fw2 = (scr.W - 2 * M) / (Math.max(...xs) - Math.min(...xs)), fh2 = (scr.H - 2 * M) / (Math.max(...ys) - Math.min(...ys));
    if (fw2 < 1 || fh2 < 1) { sc *= Math.min(fw2, fh2); continue; }
    const dx = Math.max(0, M - Math.min(...xs)) - Math.max(0, Math.max(...xs) - (scr.W - M)), dy = Math.max(0, M - Math.min(...ys)) - Math.max(0, Math.max(...ys) - (scr.H - M)); if (!dx && !dy) break; cx += dx / ppx; cy -= dy / ppx;
  }
  return [cx, cy, sc];
}
/** the drawer of the selected tile (docs/babycode.md, "Selecting a part previews the next level"): a LEG up from the wall's tile and a raised GRID in rings around the selected part (its sub-structure), a grid nested INSIDE it for a selected sub-tile (a matryoshka), the deepest selection's details on the FLOOR (drawn by `layMenu`); `k` 0..1 is the eased progress, `g` 0..1 the growth to the front wall; bounded by the cage: never past the eye margin, never through the walls, kept inside the window */
/** the point D nearer the eye along the ray eye -> p: the same world length D for every tile: the raised grid then stays over its tile on screen and every stem is the same enlargement, whatever the tile's place (docs/babycode.md, "The stem"). No eye (no screen): along the wall's normal. */
const rayStep = (scr, p, D, N) => {
  if (!scr || !scr.eye) return [p[0] + N[0] * D, p[1] + N[1] * D, p[2] + N[2] * D];
  const e = scr.eye, d = [e[0] - p[0], e[1] - p[1], e[2] - p[2]], len = Math.hypot(d[0], d[1], d[2]) || 1, t = D / len; return [p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t];
};
/** the window of cells a raised grid may use around its centre (docs/babycode.md, "The stem"): the whole cells that fit inside `box` {x0, x1, y0, y1} on each side of the centre, at most the default window; the centre itself never moves for it */
const clipExt = (cx, cy, cw, ch, box) => { const E0 = { l: WIN.l - 0.5, r: WIN.r - 0.5, u: WIN.u - 0.5, d: WIN.d - 0.5 }, f = (x) => Math.max(0, Math.floor(x + 1e-9)); return { l: Math.min(E0.l, f((cx - box.x0 - cw / 2) / cw)), r: Math.min(E0.r, f((box.x1 - cx - cw / 2) / cw)), u: Math.min(E0.u, f((box.y1 - cy - ch / 2) / ch)), d: Math.min(E0.d, f((cy - box.y0 - ch / 2) / ch)) }; };
const winOf = (E) => ({ l: E.l + 0.5, r: E.r + 0.5, u: E.u + 0.5, d: E.d + 0.5, ext: E }), capOf = (E) => ringOrder(POP_COLS, POP_ROWS, false, E).length - 1;
function popOf(built, v, pop, scr) {
  const L = built.lay[pop.id], part = built.parts.find((p) => p.m.n === pop.id); if (!L || !part) return null;
  const w = (2 * CAGE) / NC, k = pop.k, e = k * k * (3 - 2 * k), g = pop.g || 0, chain = subChain(v), node = chain[0] || null, am = (L.u0 + L.u1) / 2, N = wallN(am), mid = [L.x, L.y, L.z], D = POP_DEPTH_TILES * w * e;
  if (mid[2] > -POP_EYE) return null;   // a tile behind the eye line is not popped
  const cw0 = w * e, ch0 = cw0;
  const ray = rayStep(scr, mid, D, N); let cx = ray[0], cy = ray[1], cz = ray[2]; const lim = CAGE - 0.3;   /* the hat sits on the eye's ray through the tile: over the tile on screen */
  const limY = Math.min(lim, VTOP), E1 = clipExt(cx, cy, cw0, ch0, { x0: -lim, x1: lim, y0: -limY, y1: limY }), win = winOf(E1), cap = capOf(E1);   /* the centre stays over the tile; the window of cells is what fits around it (the stem is the same everywhere: no shift for the window) */
  let sc = 1; if (scr && !g) [cx, cy, sc] = fitScreen(scr, cx, cy, cz, cw0, ch0, win);   /* the fit may have scaled or moved it: the window still stays inside the wall's own grid (a shift only if it would leave it) */ if (scr && !g) { cx = Math.max(-lim + win.l * cw0 * sc, Math.min(lim - win.r * cw0 * sc, cx)); cy = Math.max(-limY + win.d * ch0 * sc, Math.min(limY - win.u * ch0 * sc, cy)); }
  const T = [stripPt(L.u0, L.v0), stripPt(L.u1, L.v0), stripPt(L.u1, L.v1), stripPt(L.u0, L.v1)], st = part.m.s || 'stable', col = HULL[st] || HULL.stable, faces = [], geo = { tile: T, hats: [] };
  const gg = g * g * (3 - 2 * g), fx = cx + (0 - cx) * gg, fy = cy + (0 - cy) * gg, fz = cz + (-CAGE + 0.02 - cz) * gg, grow = 1 + gg * ((NC * w) / ((win.l + win.r) * cw0 * sc) - 1);   // growth: the pattern's window becomes the whole front grid
  geo.leg = D;
  const deep = chain.length - 1, o = ringHat(faces, geo, T, pop.id, fx, fy, fz, cw0 * sc * grow, ch0 * sc * grow, node, col, st, 0, deep <= 0 && pop.lens ? lensCells(built, part.m, pop.lens, cap, pop.off | 0) : deep === 0 && pop.off ? subCells(node, cap, pop.off) : null, { n: pop.id, k: part.m.k, s: part.m.s }, win);
  let outer = { c: [fx, fy, fz], cw: cw0 * sc * grow, ch: ch0 * sc * grow, cells: o.cells, win };
  for (let d = 1; d < chain.length && !g; d++) {   // a nested grid: the selected cell of the grid outside is ITS centre, its members around it, smaller, inside that grid's rect and a little nearer
    const cell = outer.cells.find((c) => c.sel && !c.centre); if (!cell) break; const nn = chain[d], q = cell.q, r2 = rayStep(scr, [(q[0][0] + q[1][0]) / 2, (q[0][1] + q[3][1]) / 2, outer.c[2]], D, [0, 0, 1]), qx = r2[0], qy = r2[1], cw1 = outer.cw * POP_INNER, ch1 = outer.ch * POP_INNER;
    let icx = qx, icy = qy; const icz = Math.min(-POP_EYE, r2[2]), ow = outer.win, E2 = clipExt(icx, icy, cw1, ch1, { x0: outer.c[0] - ow.l * outer.cw, x1: outer.c[0] + ow.r * outer.cw, y0: outer.c[1] - ow.d * outer.ch, y1: outer.c[1] + ow.u * outer.ch }), win2 = winOf(E2);   /* the stem of every grid is the same enlargement (rayStep); a nested grid keeps over its cell, its window is what fits inside the grid outside */ let cwn = cw1, chn = ch1; if (scr && !g) { const [fx2, fy2, sc2] = fitScreen(scr, icx, icy, icz, cw1, ch1, win2); icx = fx2; icy = fy2; cwn = cw1 * sc2; chn = ch1 * sc2; }
    if (pop.lens) break; const o2 = ringHat(faces, geo, q, cell.id, icx, icy, icz, cwn, chn, nn, col, st, d, d === deep && pop.off ? subCells(nn, capOf(E2), pop.off) : null, { n: cell.id, k: cell.k, s: cell.s }, win2); outer = { c: [icx, icy, icz], cw: cwn, ch: chn, cells: o2.cells, win: win2 };
  }
  geo.details = deepInfo(v, part.m); geo.chain = chain.length;
  return { faces, geo };
}
function buildCage(v, mods) {   // every level is the menu cage: the members laid by `layMenu` at each frame
  const radius = CAGE * Math.sqrt(3), parts = mods.map((m, mi) => ({ m, mi, marks: marksOf(v, m.n), faces: [], lines: [], top: [0, 0, 0], h: 0 }));
  return { parts, lay: {}, style: 'cage', radius, cam: { ...CAM0, dist: radius / Math.tan(FOV_MIN / 2), inb: INSIDE * radius }, core: null, cage: true, R: 0, fov: MENUFOV, menu: { groups: groupsOf(mods, v && v.structure) }, depth: (v && v.depth) | 0, frame: { rooms: parts.length, corridors: 0, supports: [], faces: [] } };
}
export function buildParts(v) {
  const mods = (v && v.mods) || [], style = styleOf(v && v.style); if (STYLES[style].cage) return buildCage(v, mods);
  const plan = planOf(mods, style), lay = plan.lay;
  const parts = mods.map((m, mi) => ({ m, mi, marks: marksOf(v, m.n), ...buildPart(m, lay[m.n], { mi, pod: !!m.w }) }));
  const cor = corridors(parts, lay), supports = new Set(), occ = new Set(parts.map((p) => lay[p.m.n].i + ',' + lay[p.m.n].j + ',' + lay[p.m.n].k)), blocks = [];
  for (const p of parts) { const a = lay[p.m.n]; for (let k = 0; k < a.k; k++) { const key = a.i + ',' + a.j + ',' + k; if (!occ.has(key) && !supports.has(key)) { supports.add(key); box(blocks, a.x, k * FLOOR, a.z, CELL * 0.62, FLOOR - 0.3, CELL * 0.62, [36, 46, 60], { support: true }); } } }   // a dim block of structure under an upper room where no room is
  const shell = v && v.grid === true ? buildShell(parts, lay) : [];
  return { parts, lay, style, radius: plan.radius, cam: plan.cam, core: plan.core, frame: { rooms: parts.length, corridors: cor.length / 5, supports: [...supports], faces: [...cor, ...blocks, ...shell] } };
}

// ---- the cables: the imports over the roofs, along the grid ----
const LANE = (a, b, top) => top + 1 + (fnv(a + '>' + b) % 4) * 0.4;
function route(p, q, top, core, lane) {
  const y = lane == null ? LANE(p.m.n, q.m.n, top) : top + 1 + lane, zx = fnv(p.m.n + q.m.n) & 1, A = p.top, B = q.top, up = (P) => [P[0], y, P[2]];
  const over = (pts) => (core ? pts.reduce((n, P, k) => { if (!k) return n; const O = pts[k - 1]; if (Math.abs(O[1] - P[1]) > 1e-6) return n; for (let t = 1; t < 8; t++) { const x = O[0] + ((P[0] - O[0]) * t) / 8, z = O[2] + ((P[2] - O[2]) * t) / 8; if (core.foot.has(Math.round(x / CELL) + ',' + Math.round(z / CELL))) n++; } return n; }, 0) : 0);   // how many samples of its legs run over the hole
  const opts = [zx ? [A, up(A), [B[0], y, A[2]], up(B), B] : [A, up(A), [A[0], y, B[2]], up(B), B], zx ? [A, up(A), [A[0], y, B[2]], up(B), B] : [A, up(A), [B[0], y, A[2]], up(B), B]];
  if (core) for (const jr of [core.j0 - 1, core.j1 + 1]) for (const ir of [core.i0 - 1, core.i1 + 1]) {   // around the hole's edge: along a row or a column outside it
    opts.push([A, up(A), [A[0], y, jr * CELL], [B[0], y, jr * CELL], up(B), B], [A, up(A), [ir * CELL, y, A[2]], [ir * CELL, y, B[2]], up(B), B]);
    opts.push([A, up(A), [A[0], y, jr * CELL], [ir * CELL, y, jr * CELL], [ir * CELL, y, B[2]], up(B), B], [A, up(A), [ir * CELL, y, A[2]], [ir * CELL, y, jr * CELL], [B[0], y, jr * CELL], up(B), B]);
  }
  return opts.map((o) => [over(o), o]).sort((u, v) => u[0] - v[0])[0][1];
}
const pathLen = (pts) => pts.reduce((s, p, k) => (k ? s + Math.hypot(...sub(p, pts[k - 1])) : 0), 0);
/** the cables to draw: {from, to, kind: out|in|rest|hover, pts, w, alpha, arrow}; an arrow points at the module that is imported, only for the selected room's own cables */
export function pipesOf(built, v, hover = -1, N = NEAR_PIPES) {
  const by = new Map(built.parts.map((p) => [p.m.n, p])), sel = v && v.sel, hv = hover >= 0 && built.parts[hover] ? built.parts[hover].m.n : null, links = [], seen = new Set(), top = Math.max(0, ...built.parts.map((p) => p.top[1]));
  for (const p of built.parts) for (const t of p.m.i || []) { const q = by.get(t), k = p.m.n + '>' + t; if (q && !seen.has(k)) { seen.add(k); links.push({ p, q, len: pathLen(built.cage ? [p.top, q.top] : route(p, q, top, built.core)) }); } }
  const rest = [], out = [];
  for (const l of links) {
    const from = l.p.m.n, to = l.q.m.n, mine = sel && (from === sel || to === sel), pts = built.cage ? [l.p.top, l.q.top] : route(l.p, l.q, top, built.core, mine ? out.length * 0.35 : null);   // each of the selected room's cables has its own lane
    if (sel && from === sel) out.push({ from, to, kind: 'out', pts, w: 4, alpha: 0.95, arrow: true });
    else if (sel && to === sel) out.push({ from, to, kind: 'in', pts, w: 4, alpha: 0.95, arrow: true });
    else if (hv && (from === hv || to === hv)) out.push({ from, to, kind: 'hover', pts, w: 1.5, alpha: 0.5, arrow: false });
    else rest.push({ from, to, kind: 'rest', pts, w: built.cage ? 1.6 : 0.8, alpha: sel ? 0.06 : built.cage ? 0.45 : 0.22, arrow: false, len: l.len });
  }
  rest.sort((a, b) => a.len - b.len || (a.from < b.from ? -1 : 1));
  return [...rest.slice(0, N).map(({ len, ...r }) => r), ...out];
}
/** which rooms are named: the K that look biggest on the screen (the room's size over its distance) and are on it, the selected and the hovered one always (indices into the parts); W, H: the screen, to leave out what is off it */
export function labelsOf(built, cam, v, hover = -1, K = NEAR_NAMES, W = 0, H = 0) {
  const B = basis(cam), si = built.parts.findIndex((p) => p.m.n === (v && v.sel)), pri = [];
  built.parts.forEach((p, i) => { const s = project(cam, W || 1e9, H || 1e9, p.top, B); if (!s || (W && (s[0] < 0 || s[0] > W || s[1] < 0 || s[1] > H))) return; pri.push([partOf(p.m).u / s[2], i]); });
  const out = new Set(pri.sort((a, b) => b[0] - a[0] || a[1] - b[1]).slice(0, K).map((x) => x[1])); if (si >= 0) out.add(si); if (hover >= 0) out.add(hover);
  return [...out];
}

const BG = [10, 15, 22];
const rgb = (c, k = 1, mix = 0) => `rgb(${c.map((v, i) => Math.round(Math.min(255, v * k) * (1 - mix) + BG[i] * mix)).join(',')})`;

/** the KIND of a part is an ICON in the tile's top-left corner (docs/babycode.md, "Every cube type has its own structure"): one data table of drawing functions on a 20-unit box at (x, y); PROPOSALS, NOT APPROVED (peer = plug, pack = box, engine = gear, app = window, view = eye) */
export const ICONS = {
  peer: (c, x, y) => { c.beginPath(); c.moveTo(x + 7, y + 1); c.lineTo(x + 7, y + 8); c.moveTo(x + 13, y + 1); c.lineTo(x + 13, y + 8); c.moveTo(x + 4, y + 8); c.lineTo(x + 16, y + 8); c.lineTo(x + 16, y + 13); c.lineTo(x + 4, y + 13); c.closePath(); c.moveTo(x + 10, y + 13); c.lineTo(x + 10, y + 19); c.stroke(); },
  pack: (c, x, y) => { c.strokeRect(x + 2, y + 6, 16, 12); c.beginPath(); c.moveTo(x + 2, y + 10); c.lineTo(x + 18, y + 10); c.moveTo(x + 2, y + 6); c.lineTo(x + 5, y + 2); c.lineTo(x + 15, y + 2); c.lineTo(x + 18, y + 6); c.stroke(); },
  engine: (c, x, y) => { c.beginPath(); c.arc(x + 10, y + 10, 4.5, 0, 6.283); for (let k = 0; k < 8; k++) { const a = (k * Math.PI) / 4; c.moveTo(x + 10 + Math.cos(a) * 4.5, y + 10 + Math.sin(a) * 4.5); c.lineTo(x + 10 + Math.cos(a) * 8.5, y + 10 + Math.sin(a) * 8.5); } c.stroke(); },
  app: (c, x, y) => { c.strokeRect(x + 1, y + 3, 18, 14); c.beginPath(); c.moveTo(x + 1, y + 7.5); c.lineTo(x + 19, y + 7.5); c.stroke(); },
  view: (c, x, y) => { c.beginPath(); c.moveTo(x + 1, y + 10); c.quadraticCurveTo(x + 10, y + 1, x + 19, y + 10); c.quadraticCurveTo(x + 10, y + 19, x + 1, y + 10); c.moveTo(x + 13, y + 10); c.arc(x + 10, y + 10, 3, 0, 6.283); c.stroke(); },
};
/** a class member's type as a short mark (the class cube) */
export const MARKS = { getter: 'get', 'lazy getter': 'lazy', setter: 'set', trigger: 'on', field: 'fld' };
/** the corners of a projected tile in screen order: top-left, top-right, bottom-left (a wall seen at an angle is a trapezoid: its OWN corners, not the box a centred affine fits to it) */
export function cornersOf(q) {
  if (q.length > 4) { const h = q.length / 2, top = q.slice(0, h), bot = q.slice(h); return { tl: top[0], tr: top[top.length - 1], bl: bot[bot.length - 1], br: bot[0] }; }   // a tile across a seam between walls is a polygon (top edge then bottom edge reversed): its four corners
  const s = q.slice().sort((a, b) => a[1] - b[1]), top = s.slice(0, 2).sort((a, b) => a[0] - b[0]), bot = s.slice(2).sort((a, b) => a[0] - b[0]);
  return { tl: top[0], tr: top[1], bl: bot[0], br: bot[1] };
}
/** where the icon's 20-unit box (at 6, 6 of the tile's 100-unit box) lies on the tile: the tile-local frame is anchored at the tile's own top-left corner, with its edges as axes, so the icon sits at the same place of every tile on every wall */
export const iconBox = (q) => { const c = cornersOf(q), at = (u, v) => [c.tl[0] + (c.tr[0] - c.tl[0]) * u + (c.bl[0] - c.tl[0]) * v, c.tl[1] + (c.tr[1] - c.tl[1]) * u + (c.bl[1] - c.tl[1]) * v]; return [at(0.06, 0.06), at(0.26, 0.06), at(0.26, 0.26), at(0.06, 0.26)]; };
/** the icon or mark of each tile in view, drawn through the tile's own corner frame (so it follows the wall) */
/** tile images (docs/babycode.md, "Tile: icon colour and image"): the SVG text of a part's `image`, made into an Image once per text (the browser's SVG path), redrawn when it loads; `setImageMaker` is the test's seam */
let imageMaker = (svg) => { if (typeof Image === 'undefined') return null; const im = new Image(); im.onload = () => { for (const f of imageWatch) f(); }; im.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg); return im; };
const imageCache = new Map(), imageWatch = new Set();
export const setImageMaker = (f) => { imageMaker = f; imageCache.clear(); };
export const IMG_DIM = 0.35;   /* PROPOSAL, NOT APPROVED: the alpha of the dark overlay under a tile's text */
const imageOf = (svg) => { if (!svg) return null; if (!imageCache.has(svg)) imageCache.set(svg, imageMaker(svg)); const im = imageCache.get(svg); return im && im.complete !== false && (im.naturalWidth || im.width) ? im : null; };
/** the tile's image, clipped to the tile and cover-fitted, with a dark overlay so the text stays readable */
/** the progress bar of a part being worked on: the filled part (the regular tile background) grows from the bottom of the tile up; the rest of the tile is the state's negative colour */
export const WORKING = new Set(['under construction', 'being rebuilt']), NEG_COL = [150, 72, 68];   /* NEG_COL: the red of the unfilled part, PROPOSAL, NOT APPROVED */
export const progressOf = (m) => { const x = Number(m && m.pr); return Number.isFinite(x) ? Math.max(0, Math.min(1, x)) : 0; };
function drawTileBar(ctx, pts, pr, style) {
  if (!(pr > 0) || pts.length < 4 || !ctx.transform) return; const c = cornersOf(pts), ex = [(c.tr[0] - c.tl[0]) / 100, (c.tr[1] - c.tl[1]) / 100], ey = [(c.bl[0] - c.tl[0]) / 100, (c.bl[1] - c.tl[1]) / 100];
  ctx.save(); ctx.beginPath(); ctx.moveTo(pts[0][0], pts[0][1]); for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i][0], pts[i][1]); ctx.closePath(); ctx.clip();
  ctx.transform(ex[0], ex[1], ey[0], ey[1], c.tl[0], c.tl[1]); ctx.fillStyle = style; ctx.fillRect(0, 100 * (1 - pr), 100, 100 * pr); ctx.restore();
}
function drawTileImage(ctx, pts, svg) {
  const im = imageOf(svg); if (!im || pts.length < 4 || !ctx.transform) return;
  const c = cornersOf(pts), ex = [(c.tr[0] - c.tl[0]) / 100, (c.tr[1] - c.tl[1]) / 100], ey = [(c.bl[0] - c.tl[0]) / 100, (c.bl[1] - c.tl[1]) / 100], iw = im.naturalWidth || im.width, ih = im.naturalHeight || im.height, k = Math.max(100 / iw, 100 / ih), dw = iw * k, dh = ih * k;
  ctx.save(); ctx.beginPath(); ctx.moveTo(pts[0][0], pts[0][1]); for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i][0], pts[i][1]); ctx.closePath(); ctx.clip();
  ctx.transform(ex[0], ex[1], ey[0], ey[1], c.tl[0], c.tl[1]); ctx.drawImage(im, (100 - dw) / 2, (100 - dh) / 2, dw, dh); ctx.fillStyle = 'rgba(0,0,0,' + IMG_DIM + ')'; ctx.fillRect(0, 0, 100, 100); ctx.restore();
}
function drawIcons(ctx, tiles, built) {
  const out = [];
  for (const tl of tiles) {
    const tm = tl.m || built.parts[tl.mi].m, k = tm.k, ic = ICONS[k], mk = MARKS[k], icol = ACCENT[tm.s || 'stable'] || ACCENT.stable; if (!(ic || mk) || tl.pts.length < 4 || !ctx.transform) continue;
    const c = cornersOf(tl.pts), ex = [(c.tr[0] - c.tl[0]) / 100, (c.tr[1] - c.tl[1]) / 100], ey = [(c.bl[0] - c.tl[0]) / 100, (c.bl[1] - c.tl[1]) / 100]; if (Math.hypot(ex[0], ex[1]) * 100 < 20) continue;
    ctx.save(); ctx.transform(ex[0], ex[1], ey[0], ey[1], c.tl[0], c.tl[1]); ctx.strokeStyle = icol; ctx.fillStyle = icol; ctx.lineWidth = 2.4; ctx.lineJoin = 'round'; ctx.lineCap = 'round';
    if (ic) ic(ctx, 6, 6); else { ctx.font = '700 13px system-ui, sans-serif'; ctx.textBaseline = 'top'; ctx.textAlign = 'left'; ctx.fillText(mk, 6, 6); }
    ctx.restore(); out.push({ mi: tl.mi, kind: k, box: iconBox(tl.pts) });
  }
  return out;
}
/** one frame of a built station on a 2D context; returns {hits: [{poly, mi}] in draw order, faces, lines} */
export function render(ctx, built, v, cam, W, H, hover = -1, peel = null) {   // `peel` {alpha, clear}: one layer of a level step (docs/babycode.md, the wheel un-layers)
  built.subNode = v && v.pop && v.pop.k > 0 ? subChain(v).slice(-1)[0] || null : null; built.popK = v && v.pop ? v.pop.k : 0;
  { const pm = v && v.pop && v.pop.k > 0.05 ? built.parts.find((p) => p.m.n === v.pop.id) : null; if (built.menu) layMenu(built, (v && v.menu) || { g: 0, pf: 0 }, { details: ((d0, nb, pd, mv0, ac) => { const a00 = nb ? [...(d0 || []), { t: nb + ' in the bulk selection' }] : d0, a0b = ac ? [...(a00 || []), ...actCells(ac)] : a00, a0 = plansText(pm && pm.m) ? [...(a0b || []), { t: plansText(pm.m) }] : a0b, a1 = mv0 ? [...(a0 || []), { t: 'moved here by the agent' }] : a0; return pd ? [...(a1 || []), { t: 'pending: ' + pd }] : a1; })(pm ? [{ t: 'Lens: ' + LENSES[(v.pop.lens | 0) % LENSES.length] + '  (Tab)', lens: true }, ...((v.pop.lens | 0) === 3 ? (plannedOf(built, pm.m).length ? [] : [{ t: NO_PLANNED }]).concat(v.pop.show ? [{ t: String((built.parts.find((p) => p.m.n === v.pop.show) || { m: {} }).m.dsc || 'no description') }] : []) : v.pop.lens && !lensSource(pm.m) ? [{ t: NO_LENS_DATA }] : []), ...deepInfo(v, pm.m)] : null, v && v.bulk ? v.bulk.length : 0, v && v.pend, v && v.moved, pm ? pm.m.act : null)}); }
  const B = basis(cam), sel = v && v.sel, mods = built.parts.map((p) => p.m), si = mods.findIndex((m) => m.n === sel), S = si >= 0 ? mods[si] : null;
  const near = (m) => !S || m.n === S.n || (v.depn ? m.n === v.depn : (S.i || []).includes(m.n) || (S.u || []).includes(m.n));
  const dim = (m) => (near(m) && (v.pick == null || m.s === v.pick) ? 0 : 0.62);
  if (!peel || peel.clear) { ctx.fillStyle = '#0a0f16'; ctx.fillRect(0, 0, W, H); }
  if (peel) ctx.globalAlpha = peel.alpha;
  const draw = [], ghosts = [];
  const take = (f, mi, dm) => {
    const pts = []; let zs = 0; const fv = f.v; let vp = fv.map((q) => { const d = sub(q, B.eye); return [dot(d, B.r), dot(d, B.u), dot(d, B.F)]; });
    if (vp.some((q) => q[2] < NEAR)) { vp = clipNear(vp); if (vp.length < 3) return; }   // a face across the near plane is cut, not skipped
    const kk = (H / 2) / Math.tan(cam.fov / 2);
    for (const q of vp) { pts.push([W / 2 + (q[0] * kk) / q[2], H / 2 - (q[1] * kk) / q[2], q[2]]); zs += q[2]; }
    const mid = fv.reduce((s, p) => [s[0] + p[0], s[1] + p[1], s[2] + p[2]], [0, 0, 0]).map((c) => c / fv.length);
    if (dot(f.n, sub(B.eye, mid)) <= 0) return;   // facing away
    (f.ghost ? ghosts : draw).push({ f, mi, dm, pts, layer: f.layer || 0, z: zs / pts.length - (f.win || f.door ? 0.02 : 0) });
  };
  for (const f of built.frame.faces) take(f, -1, 0);
  for (const f of built.extra || []) take(f, -1, 0);
  const tabs = tabsOf(built, v); for (const t of tabs) { const fs = []; face(fs, [t.mid[0] * 2, t.mid[1] * 2, -2 * CAGE], t.poly, t.cur ? [52, 92, 150] : [26, 38, 60].map((c) => c * t.dim * 1.6), { mi: -1, n: [0, 0, 1], tab: t.i, st: BG }); take(fs[0], -1, 0); }
  for (const p of built.parts) { const dm = dim(p.m); for (const f of p.faces) take(f, p.mi, dm); }
  built.popGeo = null; let popMi = -1;
  if (built.cage && v && v.pop && v.pop.k > 0 && built.lay && built.lay[v.pop.id]) { const g = popOf(built, v, v.pop, { W, H, eye: B.eye, project: (p) => project(cam, W, H, p, B), ppu: (H / 2) / Math.tan(cam.fov / 2) / (CAGE * 0.97) }); if (g) { built.popGeo = g.geo; popMi = built.parts.findIndex((p) => p.m.n === v.pop.id); for (const f of g.faces) take(f, f.leg ? popMi : -1, 0); } }
  draw.sort((p, q) => p.layer - q.layer || q.z - p.z);   // a layer is drawn over the one below whatever the depth of their centres (the sub-menu's panel over the list, the hat over everything)
  const hits = [], tiles = []; let nf = 0;
  ctx.lineJoin = 'round';
  const base = ctx.globalAlpha;
  const imgByName = new Map(built.parts.filter((p) => p.m.img).map((p) => [p.m.n, p.m.img]));
  const bulkSet = new Set(v && v.bulk ? v.bulk : []);
  const fq = v && v.find ? String(v.find).toLowerCase() : '';
  const paint = (items, al = 1) => {   /* one level of the raised grids (0 = the wall): its faces, then its rings; the caller draws its names and icons next, and only then the next level (docs/babycode.md, "Paint order") */
    const mine = [], rg = [], bk = [], fd = [], pu = [], pa = [], dn = [];
  for (const d of items) {
    const f = d.f, shade = f.em ? 1 : 0.38 + 0.62 * Math.max(0, dot(f.n, LIGHT)), hot = d.mi === hover && hover >= 0 ? 1.3 : 1, isSel = d.mi === si && si >= 0;
    ctx.beginPath(); ctx.moveTo(d.pts[0][0], d.pts[0][1]);
    for (let i = 1; i < d.pts.length; i++) ctx.lineTo(d.pts[i][0], d.pts[i][1]);
    ctx.closePath();
    const wk = f.tile && f.m && d.mi >= 0 && WORKING.has(f.m.s || 'stable'), lit = shade * hot * (isSel ? 1.25 : 1); ctx.globalAlpha = base * (isSel ? 1 : al); ctx.fillStyle = rgb(wk ? NEG_COL : f.col, lit, d.dm); ctx.fill(); nf++;
    if (wk) drawTileBar(ctx, d.pts, progressOf(f.m), rgb(HULL.stable, lit, d.dm));   /* the bar: under the image, the icon and the name */
    if (f.st) { const pl = built.cage && d.mi >= 0 && built.parts[d.mi].m.p; ctx.strokeStyle = pl ? '#7d8da1' : rgb(f.st, 1, d.dm); ctx.lineWidth = 1.6; if (ctx.setLineDash) ctx.setLineDash(pl ? [6, 4] : []); ctx.stroke(); if (pl && ctx.setLineDash) ctx.setLineDash([]); }   // a planned part is a blueprint: a dashed outline (6 on, 4 off: PROPOSALS) else if (!f.win && !f.door) { ctx.strokeStyle = 'rgba(255,255,255,.08)'; ctx.lineWidth = 0.5; ctx.stroke(); }
    if (f.tile) { const t = { mi: d.mi, pts: d.pts, m: f.m && d.mi < 0 ? f.m : undefined }; mine.push(t); if (!t.m) tiles.push(t); }
    if (f.tile && f.m) { const sv = f.m.img || imgByName.get(f.sub !== undefined ? f.sub : f.m.n); if (sv) drawTileImage(ctx, d.pts, sv); }   /* the tile's image under the icon, name and ring */
    if (f.ring) rg.push(d.pts);
    if (fq && f.tile && f.m && String(f.sub !== undefined ? f.sub : f.m.n).toLowerCase().includes(fq)) fd.push(d.pts);   /* a match of the search */
    if (f.tile && f.m && v && v.pulse && (f.sub !== undefined ? f.sub : f.m.n) === v.pulse.n) pu.push(d.pts);   /* the agent's teleport: this tile pulses */
    if (f.tile && f.m && f.m.p && f.m.dn) dn.push(d.pts);   /* a done plan: struck */
    if (f.tile && f.m && f.m.act) pa.push(d.pts);   /* the agent is working on this part: the tile beats */
    if (f.tile && f.m && bulkSet.has(f.sub !== undefined ? f.sub : f.m.n)) bk.push(d.pts);   /* a tile in the bulk set */
    if (d.mi >= 0 && !f.pod && !f.accent) hits.push({ poly: d.pts.flatMap((p) => [p[0], p[1]]), mi: d.mi }); else if (f.tab !== undefined) hits.push({ poly: d.pts.flatMap((p) => [p[0], p[1]]), mi: -1, tab: f.tab }); else if (f.row !== undefined) hits.push({ poly: d.pts.flatMap((p) => [p[0], p[1]]), mi: -1, grp: f.row }); else if (f.hat) hits.push({ poly: d.pts.flatMap((p) => [p[0], p[1]]), mi: popMi, hat: true }); else if (f.cell !== undefined) hits.push({ poly: d.pts.flatMap((p) => [p[0], p[1]]), mi: f.dep || f.sub ? -1 : popMi, cell: f.cell, dep: f.dep, sub: f.sub, hat: f.lvl !== undefined }); else if (f.floor) hits.push({ poly: d.pts.flatMap((p) => [p[0], p[1]]), mi: -1, cell: -1 });
  }
  for (const q of rg) { ctx.beginPath(); ctx.moveTo(q[0][0], q[0][1]); for (let i = 1; i < q.length; i++) ctx.lineTo(q[i][0], q[i][1]); ctx.closePath(); ctx.strokeStyle = '#ffffff'; ctx.lineWidth = 3; ctx.stroke(); }   // the selected tile of a raised grid carries the same white ring as the selected tile of the wall
    for (const q of fd) { ctx.beginPath(); ctx.moveTo(q[0][0], q[0][1]); for (let i = 1; i < q.length; i++) ctx.lineTo(q[i][0], q[i][1]); ctx.closePath(); ctx.strokeStyle = FIND_COL; ctx.lineWidth = 3; ctx.stroke(); }   // PROPOSAL, NOT APPROVED: a cyan ring
    for (const q of pu) { ctx.beginPath(); ctx.moveTo(q[0][0], q[0][1]); for (let i = 1; i < q.length; i++) ctx.lineTo(q[i][0], q[i][1]); ctx.closePath(); ctx.save(); ctx.globalAlpha = 0.35 + 0.65 * v.pulse.a; ctx.strokeStyle = FOCUS_COL; ctx.lineWidth = 4; ctx.stroke(); ctx.restore(); }
    for (const q of dn) { const a = [(q[0][0] + q[3][0]) / 2, (q[0][1] + q[3][1]) / 2], b = [(q[1][0] + q[2][0]) / 2, (q[1][1] + q[2][1]) / 2]; ctx.beginPath(); ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.strokeStyle = DONE_COL; ctx.lineWidth = 2.5; ctx.stroke(); }
    for (const q of pa) { ctx.beginPath(); ctx.moveTo(q[0][0], q[0][1]); for (let i = 1; i < q.length; i++) ctx.lineTo(q[i][0], q[i][1]); ctx.closePath(); ctx.save(); ctx.globalAlpha = 0.35 + 0.65 * ((v && v.actA) || 0); ctx.strokeStyle = ACT_COL; ctx.lineWidth = 3; ctx.stroke(); ctx.restore(); }
    for (const q of bk) { ctx.beginPath(); ctx.moveTo(q[0][0], q[0][1]); for (let i = 1; i < q.length; i++) ctx.lineTo(q[i][0], q[i][1]); ctx.closePath(); ctx.strokeStyle = BULK_COL; ctx.lineWidth = 3; ctx.stroke(); }   // PROPOSAL, NOT APPROVED: a gold ring
    ctx.globalAlpha = base; return mine;
  };
  const byLevel = new Map(); for (const d of draw) { const L = d.f.lvl !== undefined && (d.f.leg || d.f.cell !== undefined || d.f.accent && d.f.lvl !== undefined) ? d.f.lvl + 1 : 0; if (!byLevel.has(L)) byLevel.set(L, []); byLevel.get(L).push(d); }
  const top = Math.max(0, ...byLevel.keys()), pk = v && v.pop ? v.pop.k : 0, alphaOf = (L) => (top > 0 ? dimAlpha(top - L, pk) : 1);   /* the fade of a level: dimAlpha by its distance below the deepest open grid */
  const level0 = paint(byLevel.get(0) || [], alphaOf(0));
  ctx.lineWidth = 0.6;   // the glass: faint, over the rooms, with its lines
  for (const d of ghosts) { ctx.beginPath(); ctx.moveTo(d.pts[0][0], d.pts[0][1]); for (let i = 1; i < d.pts.length; i++) ctx.lineTo(d.pts[i][0], d.pts[i][1]); ctx.closePath(); ctx.fillStyle = 'rgba(150,200,230,.07)'; ctx.fill(); ctx.strokeStyle = 'rgba(170,210,240,.28)'; ctx.stroke(); nf++; }
  const seg = (a, b, col, w, alpha) => {
    const va = sub(a, B.eye), vb = sub(b, B.eye), c2 = clipNear([[dot(va, B.r), dot(va, B.u), dot(va, B.F)], [dot(vb, B.r), dot(vb, B.u), dot(vb, B.F)]]);
    if (c2.length < 2) return; const kk = (H / 2) / Math.tan(cam.fov / 2), A = [W / 2 + (c2[0][0] * kk) / c2[0][2], H / 2 - (c2[0][1] * kk) / c2[0][2]], C = [W / 2 + (c2[1][0] * kk) / c2[1][2], H / 2 - (c2[1][1] * kk) / c2[1][2]];
    ctx.strokeStyle = col; ctx.globalAlpha = alpha; ctx.lineWidth = w; ctx.beginPath(); ctx.moveTo(A[0], A[1]); ctx.lineTo(C[0], C[1]); ctx.stroke(); ctx.globalAlpha = 1;
  };
  let nl = 0;
  for (const p of built.parts) { const dm = dim(p.m); for (const l of p.lines) { seg(l.a, l.b, rgb(l.col, 1, dm), l.w, 1); nl++; } }
  // the cables of the imports: lit for the selection (green out, blue in, with an arrowhead at the imported room), faint for the nearest N, the hovered room's own a little brighter
  const COL = { out: '#6ee7a0', in: '#7cc4ff', rest: '#8a97a8', hover: '#c8d4e2' };
  for (const c of pipesOf(built, v, hover)) {
    const q = c.pts.map((p) => project(cam, W, H, p, B)); if (q.some((x) => !x)) continue;
    if (c.arrow) { ctx.strokeStyle = 'rgba(8,12,18,.85)'; ctx.globalAlpha = 1; ctx.lineWidth = c.w + 2.4; ctx.beginPath(); ctx.moveTo(q[0][0], q[0][1]); for (const x of q.slice(1)) ctx.lineTo(x[0], x[1]); ctx.stroke(); }
    ctx.strokeStyle = COL[c.kind]; ctx.globalAlpha = c.alpha; ctx.lineWidth = c.w; ctx.beginPath(); ctx.moveTo(q[0][0], q[0][1]); for (const x of q.slice(1)) ctx.lineTo(x[0], x[1]); ctx.stroke(); ctx.globalAlpha = 1; nl++;
    if (c.arrow) {   // the arrowhead: on the long leg, near the imported end, pointing at the imported room
      const total = pathLen(c.pts); let at = total * 0.78, k = 1;
      for (; k < c.pts.length - 1; k++) { const l = Math.hypot(...sub(c.pts[k], c.pts[k - 1])); if (at <= l) break; at -= l; }
      const a = c.pts[k - 1], b = c.pts[k], l = Math.hypot(...sub(b, a)) || 1, f = Math.min(1, at / l), tip = project(cam, W, H, a.map((x, i) => x + (b[i] - x) * f), B), tl = project(cam, W, H, a.map((x, i) => x + (b[i] - x) * Math.max(0, f - 0.12 * 8 / l)), B);
      if (tip && tl) {
        const dx = tip[0] - tl[0], dy = tip[1] - tl[1], m = Math.hypot(dx, dy) || 1, ux = dx / m, uy = dy / m, s = 13;
        ctx.fillStyle = COL[c.kind]; ctx.beginPath(); ctx.moveTo(tip[0] + ux * s * 0.6, tip[1] + uy * s * 0.6); ctx.lineTo(tip[0] - ux * s - uy * s * 0.6, tip[1] - uy * s + ux * s * 0.6); ctx.lineTo(tip[0] - ux * s + uy * s * 0.6, tip[1] - uy * s - ux * s * 0.6); ctx.closePath(); ctx.fill();
      }
    }
  }
  built.flat = { floor: flatLayout(built.floorSrc || [], faceRect(cam, W, H, B, false)) };
  for (const [list, tag] of [[built.flat.floor, 100]]) list.forEach((c, i) => { ctx.fillStyle = c.back ? 'rgb(60,48,22)' : c.lens ? 'rgb(28,70,96)' : 'rgb(24,36,56)'; ctx.fillRect(c.x + 1, c.y + 1, c.w - 2, c.h - 2); ctx.save(); ctx.beginPath(); ctx.rect(c.x + 1, c.y + 1, c.w - 2, c.h - 2); ctx.clip(); ctx.font = '12px system-ui, sans-serif'; ctx.textBaseline = 'middle'; ctx.textAlign = 'left'; ctx.fillStyle = '#dfe8f2'; const ls = wrapName(c.t, Math.max(3, Math.floor((c.w - 12) / 6.3))); ls.forEach((t, k) => ctx.fillText(t, c.x + 6, c.y + c.h / 2 + (k - (ls.length - 1) / 2) * 13)); ctx.restore(); hits.push({ poly: [c.x, c.y, c.x + c.w, c.y, c.x + c.w, c.y + c.h, c.x, c.y + c.h], mi: -1, cell: tag + i, back: c.back, lens: c.lens }); });
  if (tabs.length) {   // the tabs' labels: the full name of the level, wrapped to the tab's width on up to two lines
    ctx.font = '12px system-ui, sans-serif'; ctx.textBaseline = 'middle'; ctx.textAlign = 'center';
    for (const t of tabs) { const pts = t.poly.map((q) => project(cam, W, H, q, B)); if (!pts.every(Boolean)) continue; const sc = textBasis(pts, 0.25).w / 100, words = String(t.label).split(/(?<=[ ._-])/), lines = ['']; ctx.font = 12 / sc + 'px system-ui, sans-serif'; for (const wd of words) { const cur = lines[lines.length - 1]; if (cur && ctx.measureText(cur + wd).width > 94) lines.push(wd); else lines[lines.length - 1] = cur + wd; } skewText(ctx, pts, 0.25, lines.map((t2) => ({ t: t2, col: t.cur ? '#ffffff' : '#9fb0c4' }))); }
    ctx.textAlign = 'left';
  }
  if (built.menu) {   // the menu's own text: the group rows on the left wall, the page badges, the labels of the previous and the next group
    ctx.font = '13px system-ui, sans-serif'; ctx.textBaseline = 'middle'; ctx.textAlign = 'left';
    const at = (p) => project(cam, W, H, p, B), put = (t, p, col) => { const q = at(p); if (q) { ctx.fillStyle = col; ctx.fillText(t, q[0], q[1]); } };
    for (const r of built.subE > 0 ? [] : built.rows) { const pts = r.poly.map((q) => at(q)); if (!pts.every(Boolean)) continue; skewText(ctx, pts, 1, [{ t: r.label, col: r.cur ? '#ffffff' : '#c8d4e2' }, { t: String(r.n), col: '#9fb0c4' }]); if (r.cur) { ctx.beginPath(); ctx.moveTo(pts[0][0], pts[0][1]); for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i][0], pts[i][1]); ctx.closePath(); ctx.strokeStyle = '#ffffff'; ctx.lineWidth = 3; ctx.stroke(); } }
    for (const r of built.subRows || []) { const pts = r.poly.map((q) => at(q)); if (!pts.every(Boolean)) continue; skewText(ctx, pts, 1, [{ t: r.label, col: '#ffffff' }, { t: String(r.n), col: '#b9c8da' }]); }
    for (const b of built.badges) { const a = Math.max(b.a - CAGE + 0.5, -CAGE + 0.3), P = stripPt(a, b.v); const P2 = stripPt(a + 0.4, b.v), ex = [P2[0] - P[0], P2[1] - P[1], P2[2] - P[2]].map((c) => c / 0.4); wallLine(ctx, cam, W, H, B, b.t, P, ex, [0, 1, 0], 14, '#7cc4ff'); }
    ctx.textAlign = 'start'; ctx.textBaseline = 'alphabetic';
  }
  if (built.cage) {   /* the names and icons of the wall, then every raised grid level by level: its faces, its names and icons, then the next (a higher level covers whatever of the lower one lies under it) */
    const lay = (L, fn) => { ctx.globalAlpha = base * alphaOf(L); const r = fn(); ctx.globalAlpha = base; return r; };
    const names = lay(0, () => tileNames(ctx, level0, built, si, hover)).slice(), icons = lay(0, () => drawIcons(ctx, level0, built)).slice();
    for (const L of [...byLevel.keys()].filter((x) => x > 0).sort((a, b) => a - b)) { const mine = paint(byLevel.get(L), alphaOf(L)); names.push(...lay(L, () => tileNames(ctx, mine, built, si, hover))); icons.push(...lay(L, () => drawIcons(ctx, mine, built))); }
    if (peel) ctx.globalAlpha = 1; return { hits, faces: nf, lines: nl, names, tiles, icons };
  }
  // the names: the rooms near the camera, the selected and the hovered one (the hovered one says its state)
  ctx.font = '12px system-ui, sans-serif'; ctx.textBaseline = 'alphabetic';
  const taken = [contentRect(W, H, 0.8), cornerRect(W, H)], order = labelsOf(built, cam, v, hover, NEAR_NAMES * 3, W, H).sort((a, b) => (b === hover) - (a === hover) || (b === si) - (a === si));   // the hovered and the selected first; a name that would sit on another one is left out
  let shown = 0;
  for (const i of order) {
    const p = built.parts[i], s = project(cam, W, H, [p.top[0], p.top[1] + 0.2, p.top[2]], B); if (!s) continue;
    const t = p.m.n, w = (ctx.measureText ? ctx.measureText(t).width : t.length * 6.5) + 10, hot = i === hover || i === si;
    if (!hot && shown >= NEAR_NAMES && !built.cage) continue;   // in the cage every tile in view says its name
    if (!hot && taken.some((r) => s[0] - w / 2 < r[2] && s[0] + w / 2 > r[0] && s[1] - 22 < r[3] && s[1] - 5 > r[1])) continue;
    taken.push([s[0] - w / 2, s[1] - 22, s[0] + w / 2, s[1] - 5]); if (!hot) shown++;
    ctx.fillStyle = hot ? 'rgba(10,15,22,.95)' : 'rgba(10,15,22,.7)'; ctx.fillRect(s[0] - w / 2, s[1] - 22, w, 17);
    ctx.fillStyle = hot ? '#ffffff' : '#c8d4e2'; ctx.fillText(t, s[0] - w / 2 + 5, s[1] - 9);
  }
  return { hits, faces: nf, lines: nl };
}

/** LABELS FOLLOW THE WALL (docs/babycode.md, "Navigation"): the transform that maps a local box (100 wide, 100 * asp high, the baseline along x, y down) onto a projected quad of four points in cyclic order (either direction, any start): the baseline is the quad's more horizontal edge pair, so the text shears and compresses with the wall; the affine form of the wall's projection (exact on the front wall) */
export function textBasis(q, asp = 1) {
  const e = q.map((p, i) => [q[(i + 1) % 4][0] - p[0], q[(i + 1) % 4][1] - p[1]]), h0 = Math.abs(e[0][0]) + Math.abs(e[2][0]), h1 = Math.abs(e[1][0]) + Math.abs(e[3][0]), k = h0 >= h1 ? 0 : 1;
  let b = [(e[k][0] - e[k + 2][0]) / 2, (e[k][1] - e[k + 2][1]) / 2], d = [(e[1 - k][0] - e[3 - k][0]) / 2, (e[1 - k][1] - e[3 - k][1]) / 2];
  if (b[0] < 0) b = [-b[0], -b[1]]; if (d[1] < 0) d = [-d[0], -d[1]];
  const c = q.reduce((a, p) => [a[0] + p[0] / 4, a[1] + p[1] / 4], [0, 0]), H = 100 * asp;
  return { a: b[0] / 100, b: b[1] / 100, c: d[0] / H, d: d[1] / H, e: c[0] - (b[0] + d[0]) / 2, f: c[1] - (b[1] + d[1]) / 2, w: Math.hypot(b[0], b[1]), h: Math.hypot(d[0], d[1]), H };
}
/** draws lines [{t, col}] centred (or from the left) in the quad through its transform; the font is 12 screen px along the baseline, its height follows the wall; clipped to the box; returns [{t, x, y, w}] in the screen */
function skewText(ctx, q, asp, lines, o = {}) {
  const T = textBasis(q, asp), s = T.w / 100, fs = 12 / s, out = []; if (!(s > 0.05) || !ctx.transform) return out;
  ctx.save(); ctx.transform(T.a, T.b, T.c, T.d, T.e, T.f); ctx.beginPath(); ctx.rect(0, 0, 100, T.H); ctx.clip(); ctx.font = fs + 'px system-ui, sans-serif'; ctx.textBaseline = 'middle'; ctx.textAlign = o.left ? 'left' : 'center';
  const wid = (t) => (ctx.measureText ? ctx.measureText(t).width : t.length * 6.5 / s), ws = lines.map((l) => { ctx.font = '12px system-ui, sans-serif'; return wid(l.t) / (ctx.measureText ? 1 : s); }); ctx.font = fs + 'px system-ui, sans-serif';
  lines.forEach((l, i) => { const y = T.H / 2 + (i - (lines.length - 1) / 2) * fs * 1.2, x = o.left ? 2 / s : 50; ctx.fillStyle = l.col; ctx.fillText(l.t, x, y); out.push({ t: l.t, x: T.e + T.a * x + T.c * y, y: T.f + T.b * x + T.d * y, w: ws[i] }); });
  ctx.restore(); return out;
}
/** a text lying on a wall: from the 3D point P along ex (L long), centred on P's height with ey up (a height of 1.2) */
const wallLine = (ctx, cam, W, H, B, t, P, ex, ey, L, col) => { const pts = [[0, 0], [L, 0], [L, 1], [0, 1]].map(([u, v]) => { const g = -0.6 + 1.2 * v; return project(cam, W, H, [P[0] + ex[0] * u + ey[0] * g, P[1] + ex[1] * u + ey[1] * g, P[2] + ex[2] * u + ey[2] * g], B); }); if (pts.every(Boolean)) skewText(ctx, pts, 1.2 / L, [{ t, col }], { left: true }); };
/** the cage's names (docs/babycode.md, "Names: every tile says its name"): each tile in view draws its own name centred in the tile, wrapped to two lines and clipped with an ellipsis to the tile's projected width */
function tileNames(ctx, tiles, built, si, hover) {
  const out = []; ctx.font = '12px system-ui, sans-serif'; ctx.textBaseline = 'middle'; ctx.textAlign = 'center';
  const wid = (t) => (ctx.measureText ? ctx.measureText(t).width : t.length * 6.5);
  const clip = (t, w) => { if (wid(t) <= w) return t; let k = t.length; while (k > 1 && wid(t.slice(0, k) + '…') > w) k--; return t.slice(0, k) + '…'; };
  for (const tl of tiles) {
    const xs = tl.pts.map((p) => p[0]), ys = tl.pts.map((p) => p[1]), x = (Math.min(...xs) + Math.max(...xs)) / 2, y = (Math.min(...ys) + Math.max(...ys)) / 2, quad = tl.pts.length === 4 ? tl.pts : ((c) => [c.tl, c.tr, c.br, c.bl])(cornersOf(tl.pts)), w = textBasis(quad.map((q) => [q[0], q[1]])).w - 8, name = (tl.m || built.parts[tl.mi].m).n;
    let lines = [name];
    if (wid(name) > w) { const cut = [...name.matchAll(/[_.-]/g)].map((m) => m.index + 1).sort((a, b) => Math.abs(a - name.length / 2) - Math.abs(b - name.length / 2))[0] || Math.ceil(name.length / 2); lines = [name.slice(0, cut), name.slice(cut)].map((l) => clip(l, w)); }
    const hot = tl.mi >= 0 && (tl.mi === hover || tl.mi === si); ctx.fillStyle = hot ? '#ffffff' : '#c8d4e2';
    { const col = ctx.fillStyle; for (const o of skewText(ctx, quad.map((q) => [q[0], q[1]]), 1, lines.map((t) => ({ t, col })))) out.push({ ...o, mi: tl.mi, tw: Math.max(w, 1) }); continue; }
  }
  ctx.textAlign = 'start'; ctx.textBaseline = 'alphabetic';
  return out;
}

/** the tooltip's element beside the canvas (none where there is no document) */
function makeTip(cv) {
  const d = globalThis.document; if (!d || !d.createElement || !cv.parentNode) return null;
  const e = d.createElement('div'); e.className = 'ide-tip'; cv.parentNode.appendChild(e); return e;
}

/** the search field (docs/babycode.md, "Search"): a small input beside the canvas; its events go to the canvas through `on` {input(text), enter(), escape()} */
function makeFinder(cv) {
  const d = globalThis.document; if (!d || !d.createElement || !cv.parentNode) return null;
  const box = d.createElement('div'), input = d.createElement('input'), count = d.createElement('span'); box.className = 'ide-find'; input.type = 'text'; input.setAttribute('aria-label', 'Search'); input.setAttribute('autocomplete', 'off'); box.appendChild(input); box.appendChild(count); box.hidden = true;
  Object.assign(box.style, { position: 'absolute', top: '10px', left: '50%', transform: 'translateX(-50%)', zIndex: 5, display: 'flex', gap: '8px', alignItems: 'center', background: 'rgba(10,15,22,.92)', color: '#e8eef5', padding: '4px 8px', border: '1px solid #4a6a8a', borderRadius: '4px', font: '13px system-ui, sans-serif' });
  const f = { box, input, count, on: {}, open(q) { box.hidden = false; input.value = q || ''; input.focus(); }, close() { box.hidden = true; }, text(t) { count.textContent = t; } };
  input.addEventListener('input', () => f.on.input && f.on.input(input.value)); input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); f.on.enter && f.on.enter(); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); f.on.escape && f.on.escape(); } });
  cv.parentNode.appendChild(box); return f;
}
function makeLive(cv) {
  const d = globalThis.document; if (!d || !d.createElement || !cv.parentNode) return null;
  const e = d.createElement('div'); e.setAttribute('role', 'status'); e.setAttribute('aria-live', 'polite'); Object.assign(e.style, { position: 'absolute', width: '1px', height: '1px', overflow: 'hidden', clip: 'rect(0 0 0 0)' }); cv.parentNode.appendChild(e); return e;
}

/** the cheat-sheet of the keys (`?`): one data list */
/** the arrows as data: key -> [dx, dy] over a grid (y grows downward on the screen) */
export const DIR = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
export const KEYS = [['Arrows', 'move the frame over what is on screen at the deepest level (the raised grid of a selected part; else the page: the edges flip pages, left of page 1 goes to the list)'], ['Tab', 'walk the floor\'s dependency cells (Enter jumps)'], ['Enter', 'pick the framed tile (again: enter it)'], ['Scroll over the list or empty wall', 'previous (up) / next (down) group'], ['Scroll down over a tile', 'push in: enter it (up: back out)'], ['Scroll left / right, shift+scroll', 'previous / next page'], ['Click', 'select a part (again: unselect)'], ['Double-click, Enter, Shift+J', 'enter the selected part'], ['Shift+K', 'leave: one level out'], ['Escape', 'retract the raised grid, then unselect (close the details); with nothing selected, back one level'], ['Arrows, a part selected', 'walk its dependencies; Enter selects the lit one'], ['+', 'plan a new component'], ['Backspace', 'home of this level'], ['Space', 'add / remove the framed tile in the bulk selection of this level (Escape clears it)'], ['Shift + arrows', 'block mode: the bulk selection is the rectangle between where the frame was and the frame'], ['i', 'open the chat (the only letter that does)'], ['h j k l', 'the arrows: left, down, up, right'], ['gg G, 12G', 'first / last member of the level (12G: the 12th); in the list the first / last group'], ['H M L, 0 ^ $', 'top / middle / bottom row of the page; first / last column of the row'], ['w b, { }, Ctrl-f Ctrl-b, Ctrl-d Ctrl-u', 'next / previous group; page; half a page of rows'], ['a number before a motion', 'repeats it (5j, 3w, 2})'], ['?', 'this list']];

/** is a text field that is shown the focus owner (then the keys are its, not the canvas's)? */
/** the vim keymap: key sequence -> action name (docs/babycode.md, "Keys: the vim set"); the board's own `keys` (IdeBoard.keymap) wins, this is the fallback */
export const KEYMAP = { h: 'left', j: 'down', k: 'up', l: 'right', 'g g': 'first', G: 'last', H: 'pageTop', M: 'pageMid', L: 'pageBottom', 0: 'colFirst', '^': 'colFirst', $: 'colLast', w: 'groupNext', b: 'groupPrev', '}': 'pageNext', '{': 'pagePrev', 'C-f': 'pageNext', 'C-b': 'pagePrev', 'C-d': 'halfDown', 'C-u': 'halfUp', ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down', 'm *': 'setMark', "' *": 'jumpMark', "' '": 'jumpBack', 'C-o': 'jumpBack', 'C-i': 'jumpFwd', '*': 'searchWord' };
const HJKL = { h: 'ArrowLeft', j: 'ArrowDown', k: 'ArrowUp', l: 'ArrowRight' };
const typedIn = () => { const a = globalThis.document && globalThis.document.activeElement; return !!(a && a.closest && a.closest('input, textarea, select, [contenteditable]') && (!a.getClientRects || a.getClientRects().length)); };
/** the grid (columns, page size, camera numbers) is module state set by `setGrid(W, H)`: every entry of a canvas first sets ITS OWN window's grid, so two canvases of different sizes never see each other's (`ShipCanvas.prototype.grid`) */
export class ShipCanvas {
  constructor(cv, opt = {}) {
    this.cv = cv; this.opt = opt; this.v = null; this.built = null; this.cam = { ...CAM0 }; this.touched = false; this.unc = 0; this.range = [20, 460]; this.hover = -1; this.hn = null; this.cl = [0, 0]; this.ptr = null; this.chips = []; this.menu = { g: 0, p: 0 }; this.tape = null; this.help = false; this.wacc = 0; this.lm = []; this.dr = null; this.clock = opt.now || (() => (globalThis.performance ? performance.now() : Date.now())); this.pan = [0, 0]; this.back = 0; this.hits = []; this.dirty = false; this.pending = false;
    imageWatch.add(() => this.invalidate()); this.finder = opt.finder !== undefined ? opt.finder : makeFinder(cv); this.fq = ''; if (this.finder) this.finder.on = { input: (q) => this.findSet(q), enter: () => this.findAccept(), escape: () => this.findClose(true, true) };
    this.tip = opt.tip !== undefined ? opt.tip : makeTip(cv);   // the tooltip of the room under the pointer: a div beside the canvas, role=tooltip, never takes the pointer
    if (this.tip) { this.tip.hidden = true; this.tip.style.pointerEvents = 'none'; Object.assign(this.tip.style, { position: 'fixed', whiteSpace: 'pre', background: 'rgba(10,15,22,.92)', color: '#e8eef5', font: '12px/1.4 system-ui, sans-serif', padding: '6px 9px', borderRadius: '6px', border: '1px solid #2c3a4a', zIndex: '50' }); if (this.tip.setAttribute) this.tip.setAttribute('role', 'tooltip'); } this.down = null; this.last = null; this.sel = undefined;
    this.live = opt.live !== undefined ? opt.live : makeLive(cv);   // a polite live region that says the framed tile's name
    this.raf = opt.raf || ((f) => globalThis.requestAnimationFrame(f));
    this.hidden = opt.hidden || (() => !!(globalThis.document && globalThis.document.hidden));
    this.ctx = cv.getContext && cv.getContext('2d');
    if (!this.ctx && opt.onfail) opt.onfail('no 2d context');
    const on = (t, f, o) => cv.addEventListener && cv.addEventListener(t, f, o);
    if (cv.style) cv.style.touchAction = 'none';   // a touch drives the canvas, never scrolls or zooms the page
    on('pointerdown', (e) => { this.touch(); if (this.pid != null && e.pointerId != null && e.pointerId !== this.pid) return; this.pid = e.pointerId == null ? null : e.pointerId; this.grab(e); });   // only the first pointer drives
    on('pointermove', (e) => { this.touch(); if (this.pid != null && e.pointerId != null && e.pointerId !== this.pid) return; this.cl = [e.clientX, e.clientY]; this.pmove(this.xy(e)); this.ptr = this.xy(e); });
    on('pointerup', (e) => { if (this.pid != null && e.pointerId != null && e.pointerId !== this.pid) return; this.pid = null; this.release(e); this.pup(this.xy(e)); });
    on('pointercancel', (e) => { if (this.pid != null && e.pointerId != null && e.pointerId !== this.pid) return; this.pid = null; this.release(e); this.pup(this.xy(e), true); this.down = null; });   // a cancel is a release with the momentum so far
    on('lostpointercapture', (e) => this.release(e));
    on('pointerleave', () => this.pleave());
    on('click', (e) => this.click(e));
    on('dblclick', (e) => { const n = this.name(this.pickAt(...this.xy(e))); if (n) this.commitOpen(n); });   // the browser's own double-click: it enters the part (no timer, no threshold here)
    on('wheel', (e) => { this.touch(); if (e.preventDefault) e.preventDefault(); this.wheel(e.deltaY, e.deltaX || 0, !!e.shiftKey, e.clientX !== undefined ? this.xy(e) : null, e.deltaMode || 0); }, { passive: false });
    // the canvas takes its keys before the host does, WHICHEVER element has the focus (docs/babycode.md, dependency navigation): the focus is lost to the body after a click on an overlay, a restart or a chat that hides; the one exception is a text field that is SHOWN and has the focus
    const keyH = (e) => { this.touch(); if (typedIn()) return; if (this.key(e) && e.stopImmediatePropagation) e.stopImmediatePropagation(); }, doc0 = globalThis.document;
    if (doc0 && doc0.addEventListener) doc0.addEventListener('keydown', keyH, true); else on('keydown', keyH, { capture: true });
    if (globalThis.document && globalThis.document.addEventListener) globalThis.document.addEventListener('visibilitychange', () => { if (this.hidden()) { this.release(); this.setHere(false); } else { this.setHere(true); if (this.dirty) this.draw(); } });
    if (globalThis.addEventListener) { globalThis.addEventListener('blur', () => { this.release(); this.setHere(false); }); globalThis.addEventListener('focus', () => this.setHere(true)); }
    if (typeof ResizeObserver !== 'undefined' && cv.nodeType) new ResizeObserver(() => this.invalidate()).observe(cv);
  }
  /** the room under the pointer (an index into the parts, -1 for none): lit by the next frame, its tooltip shown at once, and the module's name handed to `onhover` only when it CHANGES */
  setHover(i) {
    this.hover = i; const n = this.name(i);
    if (n !== this.hn) { this.hn = n; if (this.opt.onhover) this.opt.onhover(n); }
    if (i < 0) this.hideTip(); else this.showTip(i);
  }
  showTip(i) {
    const t = this.tip, p = this.built && this.built.parts[i]; if (!t || !p) return;
    const m = p.m; t.textContent = Array.isArray(m.tip) ? m.tip.join('\n') : `${m.n} · ${m.k || ''}\nState: ${m.s || 'stable'}\nImports: ${(m.i || []).length}\nImported by: ${(m.u || []).length}${actLines(m.act)}`; t.hidden = false;
    if (t.id === undefined || t.id === '') t.id = 'ide-station-tip'; if (this.cv.setAttribute) this.cv.setAttribute('aria-describedby', t.id);
    this.placeTip(this.cl[0], this.cl[1]);
  }
  /** next to the pointer (14 px right, 16 px below: PROPOSALS), flipped to the other side at the viewport's edge and never outside it */
  placeTip(cx, cy) {
    const t = this.tip; if (!t) return;
    const w = t.offsetWidth || 180, h = t.offsetHeight || 70, VW = globalThis.innerWidth || this.cv.clientWidth || 800, VH = globalThis.innerHeight || this.cv.clientHeight || 500;
    let x = cx + 14, y = cy + 16; if (x + w > VW - 4) x = cx - w - 14; if (y + h > VH - 4) y = cy - h - 16;
    t.style.left = Math.max(4, Math.min(VW - w - 4, x)) + 'px'; t.style.top = Math.max(4, Math.min(VH - h - 4, y)) + 'px';
  }
  showCellTip(id) { const t = this.tip; if (!t) return; t.textContent = String(id); t.hidden = false; if (t.id === undefined || t.id === '') t.id = 'ide-station-tip'; this.placeTip(this.cl[0], this.cl[1]); }
  hideTip() { if (this.tip) this.tip.hidden = true; if (this.cv.removeAttribute) this.cv.removeAttribute('aria-describedby'); }
  xy(e) { const r = this.cv.getBoundingClientRect ? this.cv.getBoundingClientRect() : { left: 0, top: 0 }; return [e.clientX - r.left, e.clientY - r.top]; }
  set(v) {
    this.raw = v; this.actWatch(v); this.pres = (v && v.presence) || null; if (this.pres && this.here == null) this.setHere(!this.hidden()); else if (this.here && this.idleT == null) this.idleReset(); if (v && v.keys) this.keys = v.keys; if (v && v.focus && v.focus.seq !== this.fseq) { this.fseq = v.focus.seq; this.fwant = v.focus.n; } if (this.pulse && v && v.sel === this.pulse.n && !this.pulse.at) { this.pulse.at = true; this.jumpTo(this.pulse.n); } if (this.lc) { if (v && typeof v === 'object' && v.sel === this.lc.of && (v.depth | 0) === this.lc.depth) v = lensCageView(v, this.lc); else this.lc = null; }   /* an open lens sub-cage lasts while its part stays selected at its level */
    setGrid(this.cv.clientWidth || 800, this.cv.clientHeight || 500); this.gw = this.cv.clientWidth || 800; this.gh = this.cv.clientHeight || 500; const was = this.v && this.v.sel, oldB = this.built, oldV = this.v, oldMenu = this.menu; this.v = v && typeof v === 'object' ? v : null; this.built = this.v ? buildParts(this.v) : null; this.setHover(-1);
    if (this.grow && !(v && v.sel && v.sel === this.grow.n)) this.grow = null;   /* Escape (or any unselect) during the grow cancels the entering: it is applied, not dropped */
    this.peel = null; const lv = this.built ? this.built.depth : 0, was0 = this.level; this.level = lv; if (lv !== was0) { this.pend = null; this.visual = false; } if (!(v && v.sel) || lv !== was0 || (v.sel || null) !== (was || null)) { this.rf = null; this.hatOff = 0; this.lens = this.lc ? this.lc.lens : 0; }
    if (lv !== was0 && was0 !== undefined && this.cv.focus && typeof document !== 'undefined' && (!document.activeElement || document.activeElement === document.body)) this.cv.focus();   /* a level change re-draws the page and the focus can fall to the body: then Escape never reaches the page (the key is written by the focused element); the canvas takes it back */
    if (lv !== was0 || !(v && v.sel) !== !was) this.listFocus = false;   /* a new level or a new selection starts on the grid: the list focus is not carried over */
    if (lv !== was0 && was0 !== undefined && this.fq) { this.fq = ''; this.fopen = false; if (this.finder) { this.finder.close(); this.finder.text(''); } }   /* a new level, a new search */
    if (this.built && lv !== was0 && was0 !== undefined) { if (lv > was0) { this.lm.push({ ...oldMenu }); this.menu = { g: 0, p: 0 }; } else { const e = this.lm.pop(); this.menu = e ? { ...e } : { g: 0, p: 0 }; } if (lv === 0) this.lm = []; }   // a level of its own: a new one starts at its first group, coming back restores the one left
    if (this.built && this.built.menu) { const M = this.built.menu, g = Math.max(0, Math.min(M.groups.length - 1, this.menu.g)); this.menu = { g, p: M.groups.length ? Math.min(this.menu.p, pagesOf(M.groups[g]) - 1) : 0 }; this.tape = null;
      if (this.v.sel && this.v.sel !== was) {   // a newly selected part (a name chip, a dependency) that is not on the walls: the menu goes to its group and page
        const has = (g) => g.ids.some((id) => this.built.parts[id].m.n === this.v.sel), gi = M.groups[this.menu.g] && has(M.groups[this.menu.g]) ? this.menu.g : M.groups.findIndex(has);   // the group you are in keeps the part (selection is by module name, never by position)
        if (gi >= 0) { const pg = Math.floor(M.groups[gi].ids.findIndex((id) => this.built.parts[id].m.n === this.v.sel) / PAGE); if (gi !== this.menu.g || (pg !== this.menu.p && pg !== this.menu.p + 1)) this.menu = { g: gi, p: pg }; }
        this.frameTo(this.v.sel);   // the keyboard frame stands on the newly selected part (the ring pattern's centre), so Enter goes at once
      }
    }
    if (this.built) { this.fit = this.built.cam;
    if (!this.touched || (this.style && this.style !== this.built.style) || (this.built.cage && lv !== was0)) { this.cam = this.centre(); this.pan = [0, 0]; this.back = 0; } this.style = this.built.style; }   /* the camera is derived from the cells; a person's own orbit or zoom is kept; a level has no transition of its own: the raised grid grows to the front wall, then the level is the grid */
    this.draw();
    if (this.built && (this.v.sel || null) !== (was || null) && (this.opt.raf || globalThis.requestAnimationFrame)) {
      if (this.v.sel) { this.back = 0; this.unc = 120; this.stepUncover(); }
      if (!this.unc) this.goBack();
    }
  }
  /** a step between levels is ONE short animation: the layers peel (docs/babycode.md): frames only while it runs */
  stepPeel() { const p = this.peel; if (!p) return; p.i++; if (p.i >= EASE) this.peel = null; this.invalidate(); if (this.peel) this.raf(() => this.stepPeel()); }
  /** the default camera: standing in the centre (the pivot is the eye), looking out, at the starting field of view */
  centre() { if (this.built.cage) { const m = menuCam(this.cv.clientWidth || 800, this.cv.clientHeight || 500); return { ...this.fit, yaw: 0, pitch: 0, tx: 0, ty: m.ty, tz: m.tz, u: 0, dist: 0, fov: m.fov }; }
    const u = (FOV0 - FOV_MIN) / (FOV_MAX - FOV_MIN), c = { ...this.fit, yaw: 0, pitch: 0, tx: 0, ty: 0, tz: 0, u }; return { ...c, ...zoomOf(u, this.fit.dist, this.built.radius) }; }
  /** the camera is inside the building: under the inside bound (a fraction of its radius) */
  inside() { return !!(this.cam.inb && this.cam.dist < this.cam.inb); }
  /** a selected room that is behind the panel's content: pan the look-at a few pixels per frame until it is outside (frames are asked only while it moves) */
  stepUncover() {
    const p = this.built && this.v && this.built.parts.find((x) => x.m.n === this.v.sel);
    if (!p || !this.unc || this.unc-- < 0 || this.inside()) { this.unc = 0; return; }   // no pan inside: moving does not hide a room behind the panel there
    const W = (this.cv.clientWidth || 800), H = this.cv.clientHeight || 500, c = this.cam, B = basis(c), s = project(c, W, H, p.top, B), R = contentRect(W, H);
    if (!s || s[0] < R[0] || s[0] > R[2] || s[1] < R[1] || s[1] > R[3]) { this.unc = 0; return; }
    const d = [[s[0] - R[0], -1, 0], [R[2] - s[0], 1, 0], [s[1] - R[1], 0, -1], [R[3] - s[1], 0, 1]].sort((a, b) => a[0] - b[0])[0], k = (H / 2) / Math.tan(c.fov / 2) / s[2], px = 18;
    const f = Math.hypot(B.F[0], B.F[2]) || 1, g = [B.F[0] / f, B.F[2] / f];   // the ground direction the camera looks along
    const x0 = c.tx, z0 = c.tz;
    c.tx -= (B.r[0] * d[1] * px) / k; c.tz -= (B.r[2] * d[1] * px) / k;   // the room goes the way of the nearest edge of the content: the look-at goes the other way
    c.tx += (g[0] * d[2] * px) / (k * Math.sin(c.pitch)); c.tz += (g[1] * d[2] * px) / (k * Math.sin(c.pitch));
    this.pan[0] += c.tx - x0; this.pan[1] += c.tz - z0;
    this.invalidate(); this.raf(() => this.stepUncover());
  }
  /** the selection is gone (or its room is clear of the panel): the look-at eases back the way the uncover pan took it, in as many frames as the pan may take (frames only while it moves) */
  goBack() { if (!this.pan[0] && !this.pan[1]) return; this.back = 120; this.stepBack(); }
  stepBack() {
    if (!this.back || this.unc) return;
    const k = 1 / this.back--; this.cam.tx -= this.pan[0] * k; this.cam.tz -= this.pan[1] * k; this.pan = [this.pan[0] * (1 - k), this.pan[1] * (1 - k)];
    if (!this.back) { this.cam.tx -= this.pan[0]; this.cam.tz -= this.pan[1]; this.pan = [0, 0]; }
    this.invalidate(); if (this.back) this.raf(() => this.stepBack());
  }
  invalidate() { this.dirty = true; if (!this.pending) { this.pending = true; this.raf(() => { this.pending = false; this.draw(); }); } }
  size() {
    const cv = this.cv, dpr = Math.min(2, globalThis.devicePixelRatio || 1), W = cv.clientWidth || 800, H = cv.clientHeight || 500;
    if (this.built && this.built.cage && (this.gw !== W || this.gh !== H)) { this.gw = W; this.gh = H; setGrid(W, H); if (!this.touched) this.cam = this.centre(); this.built = buildParts(this.v); }   // a new window size: new columns and a new camera
    if (cv.width !== Math.round(W * dpr) || cv.height !== Math.round(H * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
    if (this.ctx.setTransform) this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);   // the canvas is the whole window and so is the picture: the chat, the details and the strip float over it
    return [W, H];
  }
  draw() {
    if (this.fwant) this.applyFocus();
    this.dirty = true;
    if (!this.ctx || this.hidden()) return;
    const [W, H] = this.size(), now = () => (globalThis.performance ? performance.now() : 0), t0 = now();
    this.dirty = false;
    if (!this.built) { this.ctx.clearRect(0, 0, W, H); this.hits = []; return; }
    let r; const pl = this.peel, vv = this.mv();
    if (pl) {   // a level step: the inner layer first, the outer on top (it peels away / comes back); the hits are the new layer's
      const c = this.ctx, k = pl.i / EASE, sm = k * k * (3 - 2 * k), O = [W / 2, H / 2], zoom = (s, f) => { c.save(); c.translate(O[0], O[1]); c.scale(s, s); c.translate(-O[0], -O[1]); try { return f(); } finally { c.restore(); } };
      let L;   // [built, view, scale, alpha] of the inner and then the outer layer
      L = [[this.built, vv, 1, sm], [pl.old, pl.oldV, 1, 1 - sm]];
      c.fillStyle = '#0a0f16'; c.fillRect(0, 0, W, H);
      const a = zoom(L[0][2], () => render(c, L[0][0], L[0][1], this.cam, W, H, -1, { alpha: L[0][3], clear: false })), b = zoom(L[1][2], () => render(c, L[1][0], L[1][1], this.cam, W, H, -1, { alpha: L[1][3], clear: false })); r = L[0][0] === this.built ? a : b;
    } else {
      r = render(this.ctx, this.built, vv, this.cam, W, H, this.hover, null);
    }
    this.popTick(); this.popGeo = this.built.popGeo || null;
    if (this.built.cage && this.v && this.v.sel && r.tiles && !pl) {   // the selected part is ALWAYS ringed; the dependency mode lights its target and the line to it
      const c = this.ctx, ring = (n, col, w, fill) => { const t = r.tiles.find((q) => this.built.parts[q.mi].m.n === n); if (!t) return null; c.beginPath(); c.moveTo(t.pts[0][0], t.pts[0][1]); for (let i = 1; i < t.pts.length; i++) c.lineTo(t.pts[i][0], t.pts[i][1]); c.closePath(); if (fill) { c.fillStyle = fill; c.fill(); } c.strokeStyle = col; c.lineWidth = w; c.stroke(); return t; };
      if (this.popK <= 0.2) ring(this.v.sel, '#ffffff', 3);   // a popped part has its raised grid instead of the ring
    }
    if (this.built.cage && this.popGeo && this.popGeo.hats.length) {   // the frame in the raised grid: a bright ring on the framed cell of the deepest pattern
      const c = this.ctx, h = this.popGeo.hats[this.popGeo.hats.length - 1], rf = this.ringFrame(h), cell = h.cells.find((x) => x.rc.c === rf.c && x.rc.r === rf.r);
      if (cell) { const q = cell.q.map((p) => project(this.cam, W, H, p)); if (q.every(Boolean)) { c.beginPath(); q.forEach((p, i) => (i ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1]))); c.closePath(); c.strokeStyle = '#7cc4ff'; c.lineWidth = 3.5; c.stroke(); } }
    }
    if (this.built.menu && r.tiles && !(this.popGeo && this.popGeo.hats.length)) {   // the frame: a bright ring on the framed tile, or on the focused group of the list
      const c = this.ctx, poly = (pts) => { c.beginPath(); c.moveTo(pts[0][0], pts[0][1]); for (let i = 1; i < pts.length; i++) c.lineTo(pts[i][0], pts[i][1]); c.closePath(); c.strokeStyle = '#7cc4ff'; c.lineWidth = 3.5; c.stroke(); };
      if (this.listFocus) { const h = (r.hits || []).find((q) => q.grp === this.menu.g); if (h) poly(h.poly.reduce((a, v, i) => (i % 2 ? (a[a.length - 1].push(v), a) : (a.push([v]), a)), [])); this.framed = null; }
      else { const fn = this.frameName(), t = fn && r.tiles.find((q) => this.built.parts[q.mi].m.n === fn); if (t) poly(t.pts); this.framed = fn; }
    }
    if (this.help) { const c = this.ctx, w = 520, h = 40 + KEYS.length * 24, x = (W - w) / 2, y = (H - h) / 2; c.fillStyle = 'rgba(10,15,22,.96)'; c.fillRect(x, y, w, h); c.strokeStyle = '#7cc4ff'; c.lineWidth = 1; c.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1); c.font = '13px system-ui, sans-serif'; c.textBaseline = 'middle'; c.fillStyle = '#ffffff'; c.fillText('Keys', x + 16, y + 20); KEYS.forEach((q, i) => { c.fillStyle = '#ffd166'; c.fillText(q[0], x + 16, y + 48 + i * 24); c.fillStyle = '#c8d4e2'; c.fillText(q[1], x + 190, y + 48 + i * 24); }); c.textBaseline = 'alphabetic'; }
    this.icons = r.icons || []; this.hits = r.hits; this.last = { ms: now() - t0, faces: r.faces, lines: r.lines, W, H };
  }
  say(t) { if (this.live) this.live.textContent = t; }
  /** the module under a point (an index into the parts, -1 for none): the front-most face drawn there */
  pickAt(x, y) { for (let i = this.hits.length - 1; i >= 0; i--) if (pointIn(this.hits[i].poly, x, y)) return this.hits[i].mi; return -1; }
  name(i) { return i >= 0 && this.built && this.built.parts[i] ? this.built.parts[i].m.n : null; }
  /** a press owns the pointer until it ends: captured, not left to the browser, no selection for the length of the drag */
  grab(e) {
    if (e.preventDefault) e.preventDefault(); if (this.cv.focus) this.cv.focus();   // a press gives the canvas the focus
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
  pdown(p) { this.down = { x: p[0], y: p[1], moved: false, px: p[0], py: p[1] }; if (this.dr && this.dr.mom) { this.dr.mom = false; this.dr.vel = 0; this.down.grab = true; this.dr.base = this.dr.off; } }   // a press during momentum stops it (a grab)
  /** the drag of the menu (docs/babycode.md, "Drag and flick"): the axis is locked by the first AXIS_LOCK px; the list (vertical) or the tape (horizontal) follows the pointer 1:1 in tiles / pages and the release carries its velocity */
  dragMenu(p) {
    const d = this.down, dx = p[0] - d.x, dy = p[1] - d.y; let dr = this.dr;
    if (!dr || !dr.axis) { if (Math.hypot(dx, dy) < AXIS_LOCK) return true; dr = this.dr = { axis: Math.abs(dy) > Math.abs(dx) ? 'v' : 'h', off: 0, base: 0, vel: 0, mom: false, S: [] }; const px = this.dragPx(dr.axis); dr.px = px; }
    const M = this.built.menu, gi = this.menu.g, G = M.groups.length, mx = dr.axis === 'v' ? [-gi, G - 1 - gi] : [-this.menu.p, pagesOf(M.groups[gi]) - 1 - this.menu.p];
    let o = dr.base + (dr.axis === 'v' ? -dy : -dx) / dr.px; if (o < mx[0]) o = mx[0] + (o - mx[0]) * RUBBER; else if (o > mx[1]) o = mx[1] + (o - mx[1]) * RUBBER;   // no wrap: an elastic pull past the ends
    dr.off = o; dr.mx = mx; dr.S.push([this.clock(), o]); while (dr.S.length > 2 && dr.S[0][0] < dr.S[dr.S.length - 1][0] - VSAMPLE) dr.S.shift(); this.hover = -1; this.invalidate(); return true;
  }
  /** the pixels of one tile (the list) or one page (the tape) on the screen, from what was last drawn */
  dragPx(axis) {
    const t = (this.hits || []).find((h) => (axis === 'v' ? h.grp !== undefined : h.mi >= 0 && this.built.lay && this.built.lay[this.built.parts[h.mi].m.n])); if (!t) return axis === 'v' ? 60 : (this.cv.clientWidth || 800) * 0.5;
    const q = []; for (let i = 0; i < t.poly.length; i += 2) q.push([t.poly[i], t.poly[i + 1]]); const xs = q.map((a) => a[0]), ys = q.map((a) => a[1]);
    return Math.max(20, axis === 'v' ? Math.max(...ys) - Math.min(...ys) : (Math.max(...xs) - Math.min(...xs)) * NC);
  }
  /** after the release: momentum (the velocity over the last VSAMPLE ms, FRICTION per frame), an elastic spring at the ends, then the snap to the nearest group / page; one frame state, no timers */
  flick() {
    const dr = this.dr; if (!dr || !dr.axis) { this.dr = null; return; } const S = dr.S, a = S[0], b = S[S.length - 1], dt = b[0] - a[0]; dr.vel = dt > 0 ? ((b[1] - a[1]) / dt) * 16 : 0; dr.mom = true; this.invalidate(); this.raf(() => this.stepMom());
  }
  stepMom() {
    const dr = this.dr; if (!dr || !dr.mom) return; const [lo, hi] = dr.mx;
    if (dr.off < lo || dr.off > hi) { const bd = dr.off < lo ? lo : hi; dr.vel = dr.vel * 0.8 + (bd - dr.off) * 0.25; dr.off += dr.vel; if ((bd === lo ? dr.off >= lo : dr.off <= hi) || (Math.abs(bd - dr.off) < 0.01 && Math.abs(dr.vel) < 0.01)) { dr.off = bd; dr.vel = 0; } }   // back at the end: it rests there
    else if (Math.abs(dr.vel) > 0.01) { dr.off += dr.vel; dr.vel *= FRICTION; }
    else { const tg = Math.max(lo, Math.min(hi, Math.round(dr.off))); dr.off += (tg - dr.off) * SNAP_EASE; if (Math.abs(tg - dr.off) < 0.01) { dr.off = tg; this.landDrag(tg); return; } }
    this.invalidate(); this.raf(() => this.stepMom());
  }
  /** the drag came to rest on a whole group / page: the menu state takes it (a group: the cross-fade; a page: no more slide, it is already there) */
  landDrag(n) { const dr = this.dr; this.dr = null; if (dr.axis === 'v') { if (n) this.groupStep(n); } else if (n) this.menu = { g: this.menu.g, p: this.menu.p + n }; this.invalidate(); }
  pmove(p) {
    const d = this.down;
    if (d) {
      if (!d.moved && Math.hypot(p[0] - d.x, p[1] - d.y) > 4) d.moved = true;   // within 4 px it is still a click
      if (d.moved && this.built && this.built.menu && this.inside() && !this.peel && !this.tape && this.dragMenu(p)) return;
      if (d.moved && this.built && this.built.cage && this.inside()) { d.px = p[0]; d.py = p[1]; }   // the cage view rests on a face: a drag turns nothing
      else if (d.moved) { this.touched = true; this.cam.yaw -= (p[0] - d.px) * 0.008; this.cam.pitch = Math.max(this.inside() ? -1.45 : 0.08, Math.min(1.45, this.cam.pitch + (p[1] - d.py) * 0.006)); d.px = p[0]; d.py = p[1]; this.setHover(-1); this.invalidate(); }
      return;
    }
    const ch = (this.hits || []).slice().reverse().find((q) => q.sub !== undefined && pointIn(q.poly, p[0], p[1]));   // a hat cell: its full name in the tooltip
    if (ch) { this.cellTip = true; this.showCellTip(ch.sub); return; } else if (this.cellTip) { this.cellTip = false; this.hideTip(); }
    const h = this.pickAt(p[0], p[1]);
    if (h !== this.hover) { this.setHover(h); if (this.cv.style) this.cv.style.cursor = h >= 0 ? 'pointer' : 'grab'; this.invalidate(); }   // redrawn only when the part under the pointer changes
    else if (h >= 0) this.placeTip(this.cl[0], this.cl[1]);   // the same room: its tooltip follows the pointer, nothing is drawn
  }
  pup(p, cancel) {
    if (this.pulse && !cancel && this.pulse.i >= PULSE_FRAMES) { this.pulse = null; this.fmsg = false; }   /* his own click clears the cue */
    if (this.fwant) this.applyFocus();
    const d = this.down; this.down = null; this.wasClick = !!d && !d.moved && !cancel; if (this.dr) { if (this.dr.axis) this.flick(); else this.dr = null; if (d && d.grab) this.wasClick = false; }
  }
  /** the click (the browser's `click` with detail 1 after a press that was not a drag): it selects the part under the pointer, unselects it when it is the selected one, and clears on empty space */
  click(e) {
    if (!this.wasClick || e.detail > 1) return; this.wasClick = false;
    { const p = this.xy(e), h = (this.hits || []).slice().reverse().find((q) => (q.hat || q.cell !== undefined) && pointIn(q.poly, p[0], p[1])); if (h) { if (h.back && this.opt.onpick) this.opt.onpick('#back', false); else if (h.lens) this.cycleLens(1); else if (h.more) this.enterMore(); else if (h.sub !== undefined && this.opt.onsub) this.opt.onsub(h.sub); return; } }   // the hat: a dependency cell selects its target, the rest is no click on empty space
    if (this.popGeo && this.popGeo.hats.length && this.v && this.v.sel && this.opt.onclose) { const mi = this.pickAt(...this.xy(e)); if (this.name(mi) !== this.v.sel) { this.opt.onclose(); return; } }   /* a click OUTSIDE the open raised grids (not on a cell, the stem or the selected tile): one layer closes, like Escape; nothing is selected */
    { const p = this.xy(e), tb = (this.hits || []).slice().reverse().find((h) => h.tab !== undefined && pointIn(h.poly, p[0], p[1])); if (tb) { const up = (this.built.depth | 0) - tb.tab; for (let i = 0; i < up && this.opt.onopen; i++) this.opt.onopen(null); return; } }   // a click on an older tab pops the stack to that level
    { const p = this.xy(e), row = (this.hits || []).slice().reverse().find((h) => h.grp !== undefined && pointIn(h.poly, p[0], p[1])); if (row) { this.goGroup(row.grp); return; } }   // a click on a group's row: go to that group
    { const mi = this.pickAt(...this.xy(e)), tl = this.built.menu && mi >= 0 ? this.tileOf(mi) : null;   /* Shift+click: the block between the anchor and the clicked tile; Ctrl/Cmd+click: toggle the tile (as Space); the clicked tile gets the frame */
      if (tl && e.shiftKey) { this.blockStart(this.frame || { c: 0, r: 0 }); this.blockTo(tl); this.frameTo(this.name(mi)); this.lastTile = { g: this.menu.g, ...tl }; return; }
      if (tl && (e.ctrlKey || e.metaKey) && this.opt.onbulk) { this.opt.onbulk(this.name(mi)); this.frameTo(this.name(mi)); this.lastTile = { g: this.menu.g, ...tl }; return; }
      if (tl) { this.anch = null; this.lastTile = { g: this.menu.g, ...tl }; } }
    const n = this.name(this.pickAt(...this.xy(e))); this.frameTo(n); if (this.opt.onpick) this.opt.onpick(n && this.v && n === this.v.sel ? null : n);
  }
  pleave() { this.down = null; this.ptr = null; if (this.hover !== -1) { this.setHover(-1); this.invalidate(); } }
  /** the wheel: inside a cage it UN-LAYERS in steps (docs/babycode.md, "The wheel un-layers"); anywhere else it zooms */
  /** the wheel (docs/babycode.md, "Navigation", the table of the wheel by pointer position): scroll DOWN (deltaY > 0, I push the content away) goes IN, UP goes back OUT; at level 1 it is position-dependent: over a tile of the front or right wall down enters it, over the group list or empty space (ceiling, floor, bare wall) up/down are the previous/next group, horizontal (deltaX or shift) the page; inside a part down over a tile enters it, up goes back one level; outside the cage it zooms the camera */
  wheel(dy, dx = 0, shift = false, pt = null, mode = 0) {
    if (!(this.built && this.built.cage && this.inside())) { this.zoom(dy); return; }
    const horiz = shift || Math.abs(dx) > Math.abs(dy); const d = horiz ? (shift && !dx ? dy : dx || dy) : dy, p = pt || this.ptr || [(this.cv.clientWidth || 800) / 2, (this.cv.clientHeight || 500) / 2];
    const hit = (this.hits || []).slice().reverse().find((h) => (h.hat || h.grp !== undefined || h.mi >= 0) && pointIn(h.poly, p[0], p[1])), xs = hit ? hit.poly.filter((_, k) => !(k % 2)) : [], ys = hit ? hit.poly.filter((_, k) => k % 2) : [];
    const unit = Math.max(8, hit ? (horiz ? Math.max(...xs) - Math.min(...xs) : Math.max(...ys) - Math.min(...ys)) : (horiz ? (this.cv.clientWidth || 800) / NC : (this.cv.clientHeight || 500) / NR)); const raw = Math.sign(d); if (!raw) return;
    const notch = mode > 0 || (Number.isInteger(d) && Math.abs(d) >= WHEEL / 2), dir = notch ? raw : -raw, t = this.clock(); let steps;   /* a trackpad (natural scrolling) follows the FINGERS: its delta is negated, no flag read; a mouse notch keeps the delta's sign */   /* a mouse wheel notch (lines, or a whole-number delta of at least half the old notch) is one step; anything else is a trackpad: its deltas add up and a step is made each time they pass one tile (docs/babycode.md, "The wheel moves the frame") */
    if (notch) { steps = 1; this.wacc = 0; } else {
      if (t - (this.wlast === undefined ? -1e9 : this.wlast) > WHEEL_GAP) { this.wacc = 0; this.wfirst = true; } if (Math.sign(this.wacc || dir) !== dir) this.wacc = 0;
      this.wacc = (this.wacc || 0) - d; steps = 0; if (this.wfirst) { steps = 1; this.wfirst = false; this.wacc = 0; } while (Math.abs(this.wacc) >= unit) { steps++; this.wacc -= dir * unit; }
    }
    this.wlast = t;
    const key = horiz ? (dir > 0 ? 'ArrowRight' : 'ArrowLeft') : (dir > 0 ? 'ArrowDown' : 'ArrowUp'), e = { key, preventDefault() {} };
    for (let n = 0; n < steps; n++) {
      if (hit && hit.hat && !this.listFocus && this.popGeo && this.popGeo.hats.length && this.v && this.v.sel) this.ringKey(key, e);   /* the frame of the raised grid under the pointer */
      else if (this.built.menu) { if (!this.listFocus && !this.frame) this.listFocus = !!(hit && hit.grp !== undefined); this.gridKey(key, e); }   /* the scope of the FRAME (the list while it is there, else the grid, as the arrow keys); the pointer decides only while no frame exists */
    }
  }
  /** the FRAME (docs/babycode.md, "Keyboard: the frame"): a cursor tile on the front wall's grid; arrows move it one tile, only the EDGES flip: right at the last column goes to the next page (first column, same row), left at the first column to the previous page (last column), left of page 1 column 1 focuses the group LIST (up/down there step the group, right returns to the grid), up at the top row and down at the bottom row do nothing; Enter picks the framed tile (Enter again enters it); Escape leaves the list */
  /** Shift+arrow (block mode): the frame moves as the arrow does, then the block follows it (blockTo) */
  blockKey(k, e) { const M = this.built.menu, g = M.groups[Math.min(this.menu.g, M.groups.length - 1)]; if (!g) return; const f0 = this.frame || (this.frame = { c: 0, r: 0 }); this.blockStart(f0, true); this.gridKey(k, e); this.blockTo({ X: (this.tape ? this.tape.to : this.menu.p) * NC + f0.c, r: f0.r }); }
  /** the anchor of a block: kept while a block runs, else the last Space-toggled or clicked tile of this group, else the frame's tile (docs/babycode.md, "Block mode") */
  blockStart(f0, key) { if (this.anch && this.anch.g === this.menu.g) return; const F = { X: this.menu.p * NC + f0.c, r: f0.r }, T = this.lastTile && this.lastTile.g === this.menu.g ? this.lastTile : null, L = T && (!key || (T.X === F.X && T.r === F.r)) ? T : F; this.anch = { g: this.menu.g, X: L.X, r: L.r, pre: new Set(this.v && this.v.bulk ? this.v.bulk : []), blk: new Set() }; }
  /** the rectangle of tiles, in tape coordinates (column = page * NC + c), between the anchor and `b`: the host takes the change as one `bulkblock` {add, drop}; moving back drops only what the block itself added */
  blockTo(b) {
    const M = this.built.menu, g = M.groups[Math.min(this.menu.g, M.groups.length - 1)], a = this.anch, names = new Set(); if (!g || !a) return;
    for (let X = Math.min(a.X, b.X); X <= Math.max(a.X, b.X); X++) for (let r = Math.min(a.r, b.r); r <= Math.max(a.r, b.r); r++) { const i = Math.floor(X / NC) * PAGE + r * NC + (X % NC); if (i < g.ids.length) names.add(this.built.parts[g.ids[i]].m.n); }
    const add = [...names].filter((n) => !a.pre.has(n)), drop = [...a.blk].filter((n) => !names.has(n)); a.blk = new Set(add);
    if ((add.length || drop.length) && this.opt.onbulkblock) this.opt.onbulkblock({ add, drop });
  }
  /** the tile (tape column, row) of a part in the current group, or null */
  tileOf(mi) { const M = this.built.menu, g = M && M.groups[Math.min(this.menu.g, M.groups.length - 1)], i = g ? g.ids.indexOf(mi) : -1; return i < 0 ? null : { X: Math.floor(i / PAGE) * NC + (i % PAGE) % NC, r: Math.floor((i % PAGE) / NC) }; }
  /** search (docs/babycode.md, "Search"): `/` opens the field, the matches (a case-insensitive substring of the part's name) are ringed live and counted `M of T` over the group; Enter jumps the frame to the first match at or after it and closes the field; n / N step through the matches of the group in its order (wrapping, across pages) while the search is active; the first Escape clears it */
  findNames() { const M = this.built && this.built.menu, g = M && M.groups[Math.min(this.menu.g, M.groups.length - 1)]; return g ? g.ids.map((id) => this.built.parts[id].m.n) : []; }
  findHits() { const all = this.findNames(), q = this.fq.toLowerCase(); return { all, at: q ? all.map((n, i) => (n.toLowerCase().includes(q) ? i : -1)).filter((i) => i >= 0) : [] }; }
  findOpen(back) { if (!this.finder) return; this.fback = !!back; this.fstart = { menu: { ...this.menu }, frame: { ...(this.frame || { c: 0, r: 0 }) }, i: this.findCur() }; this.finder.open(this.fq); this.fopen = true; this.findSet(this.fq); }
  findSet(q) { this.fq = q || ''; const h = this.findHits(), st = this.fopen && this.fstart; if (st) { if (this.fq && h.at.length) this.findGo(this.fback ? ([...h.at].reverse().find((x) => x <= st.i) ?? h.at[h.at.length - 1]) : (h.at.find((x) => x >= st.i) ?? h.at[0])); else { this.menu = { ...this.menu, p: st.menu.p }; this.frame = { ...st.frame }; } }   /* incremental: the frame follows the first match from where the search began (the page too); no match: back where it began */
    if (this.finder) this.finder.text(this.fq ? h.at.length + ' of ' + h.all.length : ''); this.invalidate(); }
  findClose(clear, restore) { if (restore && this.fstart) { this.menu = { ...this.menu, p: this.fstart.menu.p }; this.frame = { ...this.fstart.frame }; } this.fopen = false; if (clear) this.fq = ''; if (this.finder) { this.finder.close(); if (clear) this.finder.text(''); } if (this.cv.focus) this.cv.focus(); this.invalidate(); }
  /** put the frame on the tile at group position i (the page too) */
  findGo(i) { if (i < 0) return; this.menu = { ...this.menu, g: this.menu.g, p: Math.floor(i / PAGE) }; this.frame = { c: (i % PAGE) % NC, r: Math.floor((i % PAGE) / NC) }; this.listFocus = false; this.invalidate(); }
  findCur() { const f = this.frame || { c: 0, r: 0 }; return this.menu.p * PAGE + f.r * NC + f.c; }
  findAccept() { this.findClose(false); }   /* the frame is already on the hit */
  findStep(dir) { const h = this.findHits(); if (!h.at.length) return; const c = this.findCur(); this.findGo(dir > 0 ? (h.at.find((x) => x > c) ?? h.at[0]) : ([...h.at].reverse().find((x) => x < c) ?? h.at[h.at.length - 1])); }
  cols() { return NC; }   // the columns of the grid for this window (the test reads it)
  frameName() { const M = this.built && this.built.menu; if (!M || !M.groups.length) return null; const g = M.groups[Math.min(this.menu.g, M.groups.length - 1)], f = this.frame || { c: 0, r: 0 }, id = g.ids[this.menu.p * PAGE + f.r * NC + f.c]; return id === undefined ? null : this.built.parts[id].m.n; }
  frameTo(n) { const M = this.built && this.built.menu; if (!M || !M.groups.length || n == null) return; const g = M.groups[Math.min(this.menu.g, M.groups.length - 1)], i = g.ids.findIndex((x) => this.built.parts[x].m.n === n); if (i < 0 || Math.floor(i / PAGE) !== this.menu.p) return; const k = i % PAGE; this.frame = { c: k % NC, r: Math.floor(k / NC) }; this.listFocus = false; }
  gridKey(k, e) {
    const M = this.built.menu; if (!M.groups.length) return;
    if (k !== 'Enter' && e.preventDefault) e.preventDefault();
    const g = M.groups[Math.min(this.menu.g, M.groups.length - 1)], pages = pagesOf(g), p = this.menu.p, f = this.frame || (this.frame = { c: 0, r: 0 }), onPage = Math.min(PAGE, g.n - p * PAGE), has = (c, r) => r * NC + c < onPage;
    if (k === 'Escape') { this.listFocus = false; this.invalidate(); return false; }   /* Escape leaves the list AND goes on to the page's own order: a focus state never swallows it */
    if (k === 'Enter') { if (this.listFocus) { this.listFocus = false; this.invalidate(); return true; } const n = this.frameName(); if (!n) return; const v = this.v; if (v && v.sel === n) { this.commitOpen(n); return true; }   // Enter never deselects: on the selected tile it GOES (the hat grows to the front wall; a part with no next level opens its page)
      if (this.opt.onpick) this.opt.onpick(n); return true; }
    if (k === ' ') { if (!this.listFocus) { const n = this.frameName(); if (n && this.opt.onbulk) { this.opt.onbulk(n); this.lastTile = { g: this.menu.g, X: (this.tape ? this.tape.to : this.menu.p) * NC + f.c, r: f.r }; } } return true; }   /* Space toggles the framed tile in the bulk set of the level (marked, counted on the floor); it selects and enters nothing */
    if (this.listFocus) {
      if (k === 'ArrowDown') this.groupStep(1); else if (k === 'ArrowUp') this.groupStep(-1); else if (k === 'ArrowRight') { this.listFocus = false; if (this.popGeo && this.popGeo.hats.length && this.v && this.v.sel) { this.invalidate(); return true; } f.c = 0; f.r = Math.min(f.r, Math.max(0, Math.ceil(onPage / NC) - 1)); } this.invalidate(); return true;
    }
    if (k === 'ArrowRight') { if (f.c < NC - 1 && has(f.c + 1, f.r)) f.c++; else if (p < pages - 1) { if (this.tape || this.peel) return true; this.pageStep(1); const on2 = Math.min(PAGE, g.n - (p + 1) * PAGE); this.frame = { c: 0, r: Math.min(f.r, Math.max(0, Math.ceil(on2 / NC) - 1)) }; } }
    else if (k === 'ArrowLeft') { if (f.c > 0) f.c--; else if (p > 0) { if (this.tape || this.peel) return true; this.pageStep(-1); this.frame = { c: NC - 1, r: f.r }; } else this.listFocus = true; }
    else if (k === 'ArrowDown') { if (has(f.c, f.r + 1)) f.r++; else if (f.r < NR - 1 && f.r * NC + NC < onPage) f.r++; }
    else if (k === 'ArrowUp') { if (f.r > 0) f.r--; }
    this.invalidate(); return true;
  }
  /** the menu's steps: a group is one cross-fade (the layer peel), a page is the tape sliding */
  groupStep(d) {
    const M = this.built && this.built.menu; if (!M || this.peel || this.tape) return; this.frame = { c: 0, r: 0 };
    const g = Math.max(0, Math.min(M.groups.length - 1, this.menu.g + d)); if (g === this.menu.g) return;
    this.peel = { old: this.built, oldV: this.mv(), dir: 'in', i: 0, flat: true }; this.menu = { g, p: 0 }; this.hover = -1; this.invalidate(); this.raf(() => this.stepPeel());
  }
  goGroup(i) { this.groupStep(i - this.menu.g); }
  pageStep(d) {
    const M = this.built && this.built.menu; if (!M || this.peel || this.tape || !M.groups.length) return; this.frame = { c: 0, r: 0 };
    const p = Math.max(0, Math.min(pagesOf(M.groups[this.menu.g]) - 1, this.menu.p + d)); if (p === this.menu.p) return;
    this.tape = { from: this.menu.p, to: p, i: 0 }; this.invalidate(); this.raf(() => this.stepTape());
  }
  stepTape() { const t = this.tape; if (!t) return; t.i++; if (t.i >= EASE) { this.menu.p = t.to; this.tape = null; } this.invalidate(); if (this.tape) this.raf(() => this.stepTape()); }
  /** the view the renderer gets: the value with the menu state (the page at the front is fractional while the tape slides) */
  /** the drawer's progress: it grows while the selected tile is in view and retracts when it is not (then a new selection grows from 0); one step a frame, POP_FRAMES in all */
  popTick() {
    const want = this.v && this.v.sel && this.built && this.built.cage && this.built.lay && this.built.lay[this.v.sel] && !this.peel ? this.v.sel : null;
    if (this.popK == null) { this.popK = 0; this.popId = null; }
    if (want === this.popId) { if (want && this.popK < 1) this.popK = Math.min(1, this.popK + 1 / POP_FRAMES); }
    else if (this.popK > 0) this.popK = Math.max(0, this.popK - 1 / POP_FRAMES); else this.popId = want;
    if ((want === this.popId && want && this.popK < 1) || (want !== this.popId) || (!want && this.popK > 0)) this.invalidate();
  }
  mv() { const t = this.tape, k = t ? t.i / EASE : 0; let pf = t ? t.from + (t.to - t.from) * k * k * (3 - 2 * k) : this.menu.p; const dr = this.dr; if (dr && dr.axis === 'h') pf += dr.off; return { ...this.v, menu: { g: this.menu.g, pf, gs: dr && dr.axis === 'v' ? dr.off : 0 }, pop: this.popId && this.popK > 0 ? { id: this.popId, k: this.popK, g: this.growG(), off: this.hatOff | 0, lens: this.lens | 0, show: this.planShow || null } : null, pulse: this.pulse ? { n: this.pulse.n, a: this.pulse.i >= PULSE_FRAMES ? 1 : 0.5 + 0.5 * Math.sin(this.pulse.i * 0.6) } : null, moved: !!this.fmsg, actA: 0.5 + 0.5 * Math.sin((this.ab | 0) * ACT_RATE), find: this.fq || '', pend: this.pend && (this.pend.n || this.pend.seq) ? this.pend.n + this.pend.seq : '' }; }
  /** how far the popped hat has grown toward the front wall: the wheel's push (up to 0.45 of the way, the elastic pull) and then the grow animation to the wall (docs/babycode.md) */
  growG() { return this.grow ? 0.45 + 0.55 * (this.grow.i / GROW_FRAMES) : 0; }
  /** entering a part: its hat GROWS to the front wall and then the level changes (the host's `opened`); a part that is not popped yet opens at once */
  commitOpen(n) { const o = this.opt; if (this.grow) return; if (n && this.built && this.built.cage && this.built.depth === 0 && n !== this.popId) { this.popId = n; this.popK = 1; this.draw(); } if (n && n === this.popId && this.popK > 0.5 && this.built && this.built.cage && this.built.depth === 0) { this.grow = { i: 0, n }; this.invalidate(); this.raf(() => this.stepGrow()); } else if (o.onopen) o.onopen(n); }
  stepGrow() { const g = this.grow; if (!g) return; g.i++; if (g.i >= GROW_FRAMES) { this.grow = null; if (this.opt.onopen) this.opt.onopen(g.n); this.invalidate(); return; } this.invalidate(); this.raf(() => this.stepGrow()); }
  zoom(dy) { this.touched = true; const c = this.cam, u = Math.max(0, Math.min(2, (c.u ?? 0) + dy * STEP)); Object.assign(c, { u }, zoomOf(u, this.fit.dist, this.built.radius)); this.invalidate(); }
  /** the lens of the raised grid (contents, uses, used by): Tab, or a click on the floor's lens cell; the frame starts on the centre again */
  /** the vim set (docs/babycode.md, "Keys: the vim set"): tokens map to action names by the keymap; a count and a pending `g` live in `pend` (no timer); true when the key was taken */
  vim(e) {
    const k = e.key; if (e.synth || e.metaKey || e.altKey || !this.built || !this.built.menu || k === 'Shift' || k === 'Control' || k === 'Alt' || k === 'Meta') return false;
    const km = this.keys || KEYMAP, p = this.pend || (this.pend = { n: '', seq: '' });
    if (!p.seq && !p.n && !e.ctrlKey && (k === 'v' || k === 'V') && !this.listFocus && !(this.popGeo && this.popGeo.hats.length && this.v && this.v.sel)) { this.visualKey(k); return true; }   /* visual mode / the row (docs/babycode.md, "Visual mode") */
    if (this.visual && !e.ctrlKey && !e.shiftKey && k.startsWith('Arrow') && !p.n) { this.visualRun(() => this.key({ key: k, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, synth: true, preventDefault() {} })); return true; }
    if (k === 'Escape') { if (this.visual) { this.visual = false; this.anch = null; }  const had = p.n || p.seq; this.pend = null; if (had) this.invalidate(); return !!had; }
    if (!e.ctrlKey && e.shiftKey && k.startsWith('Arrow')) { this.pend = null; return false; }
    const tok = (e.ctrlKey ? 'C-' : '') + k;
    if (p.seq) { const a = km[p.seq + ' ' + tok] || (/^[a-z]$/.test(k) && !e.ctrlKey ? km[p.seq + ' *'] : null); p.seq = ''; this.vlet = k; if (a) return this.vimAct(a, p, e); }
    if (!e.ctrlKey && /^[0-9]$/.test(k) && (k !== '0' || p.n)) { p.n += k; this.invalidate(); return true; }
    if (Object.keys(km).some((q) => q.startsWith(tok + ' '))) { p.seq = tok; this.invalidate(); return true; }
    if (km[tok]) return this.vimAct(km[tok], p, e);
    const had = p.n || p.seq; this.pend = null; if (had) this.invalidate(); return false;
  }
  /** the agent's teleport (docs/babycode.md, "The agent's teleport"): taken only when he is idle (not typing, no drag / grow / slide); then the host selects the part and the tile pulses */
  applyFocus() {
    if (!this.fwant || typedIn() || this.dr || this.grow || this.peel || this.tape) return; const n = this.fwant; this.fwant = null;
    if (String(n).startsWith('group:')) { const M = this.built && this.built.menu, name = String(n).slice(6), gi = M ? M.groups.findIndex((g) => (g.label || g.k) === name || g.k === name) : -1; if (gi >= 0) { this.menu = { g: gi, p: 0 }; this.tape = null; this.fmsg = true; this.invalidate(); } return; }   /* a group of the left list: no part, no pulse; an empty (not listed) or unknown group is no teleport */
    this.pulse = { n, i: 0, at: false }; this.fmsg = true;
    if (this.opt.onfocus) this.opt.onfocus(n); this.raf(() => this.pulseStep()); this.invalidate();
  }
  /** the beat of a tile whose part has an activity: a frame loop that runs only while some part has one (and the page is visible); the activity is the host's, so only the host's clearing ends it */
  actWatch(v) { this.actAny = !!(v && Array.isArray(v.mods) && v.mods.some((m) => m && m.act)); if (this.actAny && !this.actRun) { this.actRun = true; this.raf(() => this.actStep()); } }
  actStep() { if (!this.actAny || (this.opt.hidden && this.opt.hidden())) { this.actRun = false; return; } this.ab = (this.ab | 0) + 1; this.invalidate(); this.raf(() => this.actStep()); }
  /** presence (docs/babycode.md, "Awareness"): `here` is false when the window is unfocused or hidden, or when no input came for the host's idle seconds (`v.presence.after`: the page has no default); ONE timer (the host's: `opt.idle` {set, clear}; this file owns none), reset on every input, set only while he is here; the host is told only when `here` changes, with the time of his last input */
  epoch() { return this.opt.epoch ? this.opt.epoch() : Date.now() / 1000; }
  setHere(h) { if (!this.pres) return; if (h === this.here) { if (h) this.idleReset(); return; } this.here = h; this.idleReset(); if (this.opt.onpresence) this.opt.onpresence(h, this.lastIn); }
  touch() { if (!this.pres) return; this.lastIn = this.epoch(); if (this.here !== true) this.setHere(true); else this.idleReset(); }
  idleReset() { const I = this.opt.idle, after = this.pres && this.pres.after; if (!I) return; if (this.idleT != null) { I.clear(this.idleT); this.idleT = null; } if (this.here && after > 0) this.idleT = I.set(() => { this.idleT = null; this.setHere(false); }, after * 1000); }
  pulseStep() { const p = this.pulse; if (!p) return; p.i = Math.min(PULSE_FRAMES, p.i + 1); this.invalidate(); if (p.i < PULSE_FRAMES) this.raf(() => this.pulseStep()); }   /* the beat ends after PULSE_FRAMES but the ring STAYS (a settled ring) until he acts: a cue never expires by time (docs/babycode.md, "No presence checks") */
  /** the jump list (Ctrl-O back, Ctrl-I forward) and the marks: positions are part NAMES of the level; a jump goes to the first group that holds the name; the list is per canvas and kept across levels (a name not on this level is skipped) */
  pushJump() { const cur = this.frameName(), jl = this.jl || (this.jl = []); if (this.ji !== undefined && this.ji < jl.length) jl.length = this.ji + 1; if (cur && jl[jl.length - 1] !== cur) jl.push(cur); this.ji = jl.length; }
  jumpTo(name) { const M = this.built && this.built.menu; if (!M) return false; for (let gi = 0; gi < M.groups.length; gi++) { const i = M.groups[gi].ids.findIndex((id) => this.built.parts[id].m.n === name); if (i >= 0) { this.menu = { g: gi, p: Math.floor(i / PAGE) }; this.tape = null; this.findGo(i); return true; } } return false; }
  jumpStep(d) { const jl = this.jl || []; if (this.ji === undefined) this.ji = jl.length; if (d < 0 && this.ji >= jl.length) { const cur = this.frameName(); if (cur && jl[jl.length - 1] !== cur) jl.push(cur); this.ji = jl.length - 1; } let j = this.ji + d; while (j >= 0 && j < jl.length && !this.jumpTo(jl[j])) j += d; if (j >= 0 && j < jl.length) this.ji = j; this.invalidate(); }
  /** visual mode: `v` anchors at the frame, every motion extends the block (the bulk selection) as Shift+arrows do, `v` or Escape ends it (the host's Escape then clears the set); `V` selects the whole row of the frame */
  visualKey(k) {
    const M = this.built.menu, g = M.groups[Math.min(this.menu.g, M.groups.length - 1)]; if (!g) return; const f = this.frame || (this.frame = { c: 0, r: 0 }), X = (this.tape ? this.tape.to : this.menu.p) * NC;
    if (k === 'V') { this.anch = null; this.blockStart({ c: 0, r: f.r }, false); this.anch.X = X; this.blockTo({ X: X + Math.min(NC, Math.min(PAGE, g.n - this.menu.p * PAGE) - f.r * NC) - 1, r: f.r }); this.visual = false; this.anch = null; this.invalidate(); return; }
    if (this.visual) { this.visual = false; this.anch = null; this.invalidate(); return; }
    this.visual = true; this.anch = null; this.blockStart(f, false); this.anch.X = X + f.c; this.anch.r = f.r; this.blockTo({ X: X + f.c, r: f.r }); this.invalidate();
  }
  visualRun(fn) { const a = this.anch; fn(); this.anch = a; const f = this.frame || { c: 0, r: 0 }; if (a) this.blockTo({ X: (this.tape ? this.tape.to : this.menu.p) * NC + f.c, r: f.r }); this.invalidate(); }
  vimAct(a, p, e) { if (this.visual) { let o; this.visualRun(() => { o = this.vimAct0(a, p, e); }); return o; } return this.vimAct0(a, p, e); }
  vimAct0(a, p, e) {
    const n = parseInt(p.n, 10) || 0, M = this.built.menu; this.pend = null; if (e.preventDefault) e.preventDefault();
    const arrow = { left: 'ArrowLeft', right: 'ArrowRight', up: 'ArrowUp', down: 'ArrowDown' }[a];
    if (arrow) { if (!n && !p.seq && e.key === arrow) return false; for (let i = 0; i < Math.max(1, n); i++) this.key({ key: arrow, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, synth: true, preventDefault() {} }); this.invalidate(); return true; }
    const ring = this.popGeo && this.popGeo.hats.length && this.v && this.v.sel && !this.listFocus, g = M.groups[Math.min(this.menu.g, M.groups.length - 1)];
    if (!g) return true; const pages = pagesOf(g), pg = this.menu.p, onPage = Math.min(PAGE, g.n - pg * PAGE), rows = Math.max(1, Math.ceil(onPage / NC)), f = this.frame || (this.frame = { c: 0, r: 0 }), lastC = (r) => Math.min(NC, onPage - r * NC) - 1;
    if (a === 'setMark') { const nm = this.frameName(); if (nm) (this.marks || (this.marks = {}))[this.vlet] = nm; this.invalidate(); return true; }
    if (a === 'jumpMark') { const nm = this.marks && this.marks[this.vlet]; if (nm) { this.pushJump(); this.jumpTo(nm); } return true; }
    if (a === 'jumpBack') { this.jumpStep(-1); return true; } if (a === 'jumpFwd') { this.jumpStep(1); return true; }
    if (a === 'searchWord') { const nm = this.frameName(); if (nm) { this.fq = nm.toLowerCase(); this.fback = false; if (this.finder) this.finder.text(this.findHits().at.length + ' of ' + g.n); this.pushJump(); this.findStep(1); } return true; }
    if (this.listFocus && (a === 'first' || a === 'last')) { this.goGroup(a === 'first' ? 0 : M.groups.length - 1); return true; }
    if (ring && (a === 'first' || a === 'last' || a === 'colFirst' || a === 'colLast')) {
      const h = this.popGeo.hats[this.popGeo.hats.length - 1], rf = this.ringFrame(h), cs = h.cells.filter((c) => c.k !== 'more'), row = cs.filter((c) => c.rc.r === rf.r);
      const to = a === 'first' ? (cs[1] || cs[0]) : a === 'last' ? cs[cs.length - 1] : row.reduce((m, c) => (a === 'colFirst' ? (c.rc.c < m.rc.c ? c : m) : (c.rc.c > m.rc.c ? c : m)), row[0] || cs[0]); if (to) { rf.c = to.rc.c; rf.r = to.rc.r; } this.invalidate(); return true;
    }
    const nth = (i) => { i = Math.max(0, Math.min(g.n - 1, i)); const pp = Math.floor(i / PAGE), k = i % PAGE; if (pp !== this.menu.p) this.pageStep(pp - this.menu.p); this.frame = { c: k % NC, r: Math.floor(k / NC) }; this.listFocus = false; };
    if (a === 'first') { this.pushJump(); nth(n ? n - 1 : 0); } else if (a === 'last') { this.pushJump(); nth(n ? n - 1 : g.n - 1); }
    else if (a === 'pageTop') f.r = 0; else if (a === 'pageBottom') f.r = rows - 1; else if (a === 'pageMid') f.r = Math.floor((rows - 1) / 2);
    else if (a === 'colFirst') f.c = 0; else if (a === 'colLast') f.c = lastC(f.r);
    else if (a === 'halfDown') f.r = Math.min(rows - 1, f.r + Math.max(1, Math.floor(NR / 2)) * Math.max(1, n)); else if (a === 'halfUp') f.r = Math.max(0, f.r - Math.max(1, Math.floor(NR / 2)) * Math.max(1, n));
    else if (a === 'pageNext') this.pageStep(Math.max(1, n)); else if (a === 'pagePrev') this.pageStep(-Math.max(1, n));
    else if (a === 'groupNext') this.groupStep(Math.max(1, n)); else if (a === 'groupPrev') this.groupStep(-Math.max(1, n));
    if (a === 'pageTop' || a === 'pageBottom' || a === 'pageMid' || a === 'halfDown' || a === 'halfUp') f.c = Math.min(f.c, lastC(f.r)); this.invalidate(); void pages; return true;
  }
  /** the '+N more' cell: Enter / click / Shift+J enter the part as a sub-cage (the part's own level, or the lens's items) */
  enterMore() { const v = this.raw || this.v; if (!v || !v.sel) return; if (this.lens) { this.lc = { lens: this.lens, of: v.sel, depth: v.depth | 0 }; this.frame = null; this.set(this.raw); this.invalidate(); } else if (this.popGeo && this.popGeo.hats.length === 1) this.commitOpen(v.sel); }
  lensCageKey(k, e) {   // inside a lens sub-cage: Escape closes it (back to the ring), Tab changes the lens and the cage stays open, Enter on an item jumps to it (a push)
    if (k === 'Escape' && !this.fq && !this.help && !(this.listFocus)) { const l = this.lc.lens; this.lc = null; this.set(this.raw); this.lens = l; this.invalidate(); return true; }   /* back to the ring on the same lens */
    if (k === 'Tab') { if (e.preventDefault) e.preventDefault(); const L = [1, 2, 3], i = L.indexOf(this.lc.lens), j = (i + (e.shiftKey ? -1 : 1) + L.length) % L.length; this.lc = { ...this.lc, lens: L[j] }; this.set(this.raw); this.invalidate(); return true; }
    if (k === 'Enter' && !this.listFocus && this.built && this.built.menu) { const n = this.frameName(); if (!n) return true; this.lc = null; if (this.opt.onpick) this.opt.onpick(n, true); return true; }
    return false;
  }
  cycleLens(dir) { if (!(this.popGeo && this.popGeo.hats.length)) return; this.lens = (((this.lens | 0) + dir) % LENSES.length + LENSES.length) % LENSES.length; this.planShow = null; this.rf = null; this.hatOff = 0; this.invalidate(); }
  /** a point of the cage on the screen (for tests and hosts) */
  project(p) { return project(this.cam, this.cv.clientWidth || 800, this.cv.clientHeight || 500, p); }
  /** the frame of the deepest raised grid: {c, r} relative to its centre (the selected component); starts on the centre and is kept while the number of nested grids is the same */
  ringFrame(h) { const n = this.popGeo ? this.popGeo.hats.length : 0; if (!this.rf || this.rf.n !== n) this.rf = { n, c: 0, r: 0 }; return this.rf; }
  /** a key in the raised grid: arrows move over its cells in square coordinates (no wrap, no jumps), Enter on the centre GOES, Enter on a member selects it (a nested grid grows), Tab walks the floor's dependency cells, Escape is the host's (it retracts the innermost) */
  ringKey(k, e) {
    const h = this.popGeo.hats[this.popGeo.hats.length - 1], f = this.ringFrame(h), d = DIR[k];
    if (k === 'Tab') { if (e.preventDefault) e.preventDefault(); this.cycleLens(e.shiftKey ? -1 : 1); return true; }
    if (k === 'Enter') { const cell = h.cells.find((x) => x.rc.c === f.c && x.rc.r === f.r); if (!cell) return false; if (cell.k === 'more' && this.popGeo.hats.length === 1) { this.enterMore(); return true; } if (this.lens === 3) { if (!cell.centre && cell.id != null) { this.planShow = cell.id; this.invalidate(); } return true; }   /* a planned part: its description on the floor, nothing to enter */
      if (this.lens) { if (!cell.centre && cell.id != null && this.opt.onpick) this.opt.onpick(cell.id, true); return true; } if (cell.centre) { if (this.v.sel && this.popGeo.hats.length === 1) this.commitOpen(this.v.sel); } else if (cell.id != null && this.opt.onsub) this.opt.onsub(cell.id); return true; }
    if (k === ' ') { if (e.preventDefault) e.preventDefault(); const cell = h.cells.find((x) => x.rc.c === f.c && x.rc.r === f.r); if (cell && !cell.centre && !this.lens && cell.id != null && this.opt.onbulk) this.opt.onbulk(cell.id); return true; }   /* Space toggles the framed member in the bulk set, nothing more */
    if (!d) return false; if (e.preventDefault) e.preventDefault(); 
    const to = h.cells.find((x) => x.rc.c === f.c + d[0] && x.rc.r === f.r + d[1]); if (to) { f.c = to.rc.c; f.r = to.rc.r; } else if (k === 'ArrowLeft' && this.popGeo.hats.length === 1 && this.built.menu && !h.cells.some((x) => x.rc.c < f.c)) this.listFocus = true;   /* left of the raised grid's first column: the left-face list of this level (docs/babycode.md, "Leaving the raised grid to the left") */
    this.invalidate(); return true;
  }
  key(e) {
    const k = e.key, c = this.cam; if (typedIn()) return; if (this.fmsg || this.pulse) { this.fmsg = false; this.pulse = null; this.invalidate(); } if (this.vim(e)) return true; if (this.lc && !e.ctrlKey && !e.metaKey && !e.altKey && this.lensCageKey(k, e)) return true;
    if (HJKL[e.key] && !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey) return this.key({ key: HJKL[e.key], shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, preventDefault() { if (e.preventDefault) e.preventDefault(); } });   /* h j k l are the arrows */   // the canvas never takes a key while a text field has the focus (Backspace is the chat's, not home)
    if (k === 'Backspace' && this.built && this.built.menu && this.inside()) { this.menu = { g: 0, p: 0 }; this.tape = null; this.invalidate(); return; }   // home: the first group, page 1 (the host clears the selection)
    if (k === 'i' && !e.ctrlKey && !e.metaKey && !e.altKey && this.opt.ontalk) { if (e.preventDefault) e.preventDefault(); this.opt.ontalk(); return true; }   // i opens the chat on demand (the host: ui/chat_hide.js)
    if (this.built && this.built.cage && this.inside()) {
      if (this.help) { this.help = false; this.invalidate(); return true; }   // any key closes the cheat-sheet
      if ((k === '?' && !(this.built && this.built.menu)) || k === 'F1') { this.help = true; this.invalidate(); return true; }
      if (e.shiftKey && (k === 'J' || k === 'K')) { if (k === 'J') { const en = { ...e, key: 'Enter' }; if (this.popGeo && this.popGeo.hats.length && this.v && this.v.sel) this.ringKey('Enter', en); else if (this.built.menu) this.gridKey('Enter', en); }   /* exactly Enter, on the frame */ else if (this.built.depth > 0 && this.opt.onopen) { if (e.preventDefault) e.preventDefault(); this.opt.onopen(null); } return true; }   /* Shift+J goes in (as Enter on the selected tile), Shift+K goes one level out; plain h j k l are not keys */
      if ((k === '/' || k === '?') && !e.ctrlKey && !e.metaKey && !e.altKey && this.built.menu) { if (e.preventDefault) e.preventDefault(); this.findOpen(k === '?'); return true; }   /* `?` searches BACKWARD (vim); the help sheet is F1 on a cage (PROPOSAL) */
      if (this.fq && !this.fopen && (k === 'n' || k === 'N') && !e.ctrlKey && !e.metaKey && !e.altKey) { if (e.preventDefault) e.preventDefault(); this.findStep((k === 'N' ? -1 : 1) * (this.fback ? -1 : 1)); return true; }
      if (this.fq && k === 'Escape') { this.findClose(true); return true; }   /* the first Escape clears the search, then the usual order */
      if (k.startsWith('Arrow') && e.shiftKey && this.built.menu && !(this.popGeo && this.popGeo.hats.length && this.v && this.v.sel) && !this.listFocus) { this.blockKey(k, e); return true; }   /* Shift+arrow: the block mode (bulk set) */
      if (!(k === 'Shift')) this.anch = null;   /* any other key ends a block: the set is kept */
      if (k === '+' || k === '=') return;   // the host opens the planned-part dialog (docs/babycode.md, "Planned parts")
      if (this.listFocus && this.built.menu && this.popGeo && this.popGeo.hats.length && this.v && this.v.sel && (k.startsWith('Arrow') || k === 'Enter')) return this.gridKey(k, e);   /* the list has the frame: it walks the groups, Right goes back into the raised grid at the same cell */
      if (this.popGeo && this.popGeo.hats.length && this.v && this.v.sel) { const o = this.ringKey(k, e); if (o) return true; }   // a selected part: the frame lives in its raised grid
      if (this.built.menu && (k.startsWith('Arrow') || k === 'Enter' || k === ' ' || (k === 'Escape' && this.listFocus))) return this.gridKey(k, e);   // the FRAME: arrows move it over the tiles of the page, the edges flip pages, left of the first column is the group list
    }
    if (k === 'ArrowLeft') c.yaw += 0.1; else if (k === 'ArrowRight') c.yaw -= 0.1; else if (k === 'ArrowUp') c.pitch = Math.min(1.45, c.pitch + 0.06); else if (k === 'ArrowDown') c.pitch = Math.max(this.inside() ? -1.45 : 0.08, c.pitch - 0.06);
    else if (k === '+' || k === '=') { this.wheel(-WHEEL); return; } else if (k === '-') { this.wheel(WHEEL); return; } else { if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) { if (e.preventDefault) e.preventDefault(); return true; } return; }   /* a plain letter is swallowed: the shell's typing hand-off must not write it into a draft */
    this.touched = true;
    if (e.preventDefault) e.preventDefault();
    this.invalidate();
  }
}
ShipCanvas.prototype.grid = function () { const W = this.cv.clientWidth || 800, H = this.cv.clientHeight || 500; if (this.gw !== W || this.gh !== H || gridOwner !== this) setGrid(W, H); gridOwner = this; };
let gridOwner = null;
for (const m of ['set', 'draw', 'pdown', 'pmove', 'pup', 'click', 'wheel', 'gridKey', 'key', 'frameName', 'frameTo', 'groupStep', 'pageStep', 'goGroup', 'stepTape', 'popTick', 'pickAt', 'commitOpen', 'stepGrow', 'cols']) { const f = ShipCanvas.prototype[m]; ShipCanvas.prototype[m] = function (...a) { this.grid(); return f.apply(this, a); }; }   // every entry sets this canvas's own grid first
