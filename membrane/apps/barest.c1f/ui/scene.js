// The scene of the page (docs/ui-rebuild-plan.md): the PURE parts of the 3D view, with no DOM, so they are tested in Node (tests/js/scene.test.mjs). The drawing (a canvas) is `Scene`, below.
//   layout(peers, edges, {prior})   where each peer sits: springs by how much each pair talks, a push apart, a hole in the middle for the chat; settles and stops (deterministic)
//   cloud(peer, place, count)       the entities of a peer: a gaussian cloud around its place, from a seed of its id (the same every time)
//   warp(x, y, rect)                the oval lens: what projects under the chat panel is moved out around it
//   sway(t)                         the camera's slow two-axis turn round the middle
//   follow(events, places)          where it looks while Memo works: towards the peers written to lately (idle: the middle)
//   flagHit(flags, x, y)            the flag under a click (a peer with a problem has a small red flag by its name)
//   breathe(t)                      the slow swell of the picture while Memo is idle (the camera turns only while it works)
//   trail(t, n)                     the samples of a streak of light on a wire: a head and a fading tail
//   project(p, cam, size)           a point to the screen; pick(places, cam, size, x, y, rect) the peer nearest a click

const hash = (s) => { let h = 2166136261; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); } return h >>> 0; };
const rng = (seed) => { let s = (seed % 2147483646) + 1; return () => (s = (s * 16807) % 2147483647) / 2147483647; };

export function layout(peers, edges, opt = {}) {
  const P = peers.map((p, i) => {
    const pr = opt.prior && opt.prior[p.id], prior = pr && [pr.x, pr.y, pr.z].every((v) => typeof v === 'number' && isFinite(v)) ? pr : null;   // a saved place that is not three numbers is no place
    const a = (i / Math.max(1, peers.length)) * Math.PI * 2, r = rng(hash(p.id));
    return prior ? { id: p.id, ...prior, vx: 0, vy: 0, vz: 0 } : { id: p.id, x: Math.cos(a) * 200, y: (r() - 0.5) * 120, z: Math.sin(a) * 200, vx: 0, vy: 0, vz: 0 };
  });
  const w = new Map(); for (const e of edges) { w.set(e.a + '\u0001' + e.b, e.w); w.set(e.b + '\u0001' + e.a, e.w); }
  const spring = (a, b) => w.get(a + '\u0001' + b) || 0;
  for (let it = 0; it < 600; it++) {
    for (const p of P) {
      let fx = 0, fy = 0, fz = 0;
      for (const q of P) {
        if (p === q) continue;
        const dx = q.x - p.x, dy = q.y - p.y, dz = q.z - p.z, d = Math.hypot(dx, dy, dz) || 1;
        const f = -26000 / (d * d) + spring(p.id, q.id) * (d - 170) * 0.012;
        fx += (dx / d) * f; fy += (dy / d) * f; fz += (dz / d) * f;
      }
      const d0 = Math.hypot(p.x, p.y, p.z) || 1;
      if (d0 < 150) { const f = (150 - d0) * 0.06; fx += (p.x / d0) * f; fy += (p.y / d0) * f; fz += (p.z / d0) * f; }
      fx -= p.x * 0.002; fy -= p.y * 0.01; fz -= p.z * 0.002;
      p.vx = (p.vx + fx) * 0.85; p.vy = (p.vy + fy) * 0.85; p.vz = (p.vz + fz) * 0.85;
    }
    for (const p of P) { p.x += p.vx; p.y += p.vy; p.z += p.vz; }
  }
  const out = {}; for (const p of P) out[p.id] = { x: p.x, y: p.y, z: p.z }; return out;
}

export function cloud(peer, place, count) {
  const r = rng(hash(peer.id)), g = () => (r() + r() + r() + r() - 2) * 1.2, rad = 26 + Math.sqrt(Math.max(0, peer.n || 0)) * 2.2, out = [];
  for (let i = 0; i < count; i++) out.push({ x: place.x + g() * rad, y: place.y + g() * rad * 0.8, z: place.z + g() * rad, s: 1 + r() * 1.2 });
  return out;
}

/** The oval lens: an ellipse that encloses `rect` (about 1.4 times its half sizes, and a margin); a point inside its reach (1.7 of it) moves out along the line from the middle, the farthest one not at all. */
export function warp(x, y, rect, RO = 1.7) {
  const cx = (rect.left + rect.right) / 2, cy = (rect.top + rect.bottom) / 2;
  const ha = ((rect.right - rect.left) / 2) * 1.42 + 22, hb = ((rect.bottom - rect.top) / 2) * 1.42 + 22;
  const dx = x - cx, dy = y - cy, r = Math.hypot(dx / ha, dy / hb);
  if (r >= RO) return [x, y];
  if (r < 1e-6) return [x + ha, y];
  const k = (1 + (r * (RO - 1)) / RO) / r;
  return [cx + dx * k, cy + dy * k];
}

// where the camera looks while Memo works: part of the way from the middle to the peers that were written to lately, the newest counting most
export function follow(events, places) {
  let sx = 0, sy = 0, sz = 0, sw = 0;
  for (const e of events) { const p = places[e.to]; if (!p) continue; const wt = 1 / (1 + (e.age || 0)); sx += p.x * wt; sy += p.y * wt; sz += p.z * wt; sw += wt; }
  return sw === 0 ? { x: 0, y: 0, z: 0 } : { x: (sx / sw) * 0.55, y: (sy / sw) * 0.55, z: (sz / sw) * 0.55 };
}

// the camera turns gently round the middle on two axes: a slow yaw and a slighter pitch sway (t counts frames; the same t, the same view)
/** The point where the line from the middle of a rectangle (the chat panel) towards a point leaves it: the end of a wire that meets the panel. */
export function onEdge(r, to) {
  const cx = (r.left + r.right) / 2, cy = (r.top + r.bottom) / 2, hw = (r.right - r.left) / 2, hh = (r.bottom - r.top) / 2, dx = to.x - cx, dy = to.y - cy;
  if (Math.abs(dx) < 1e-6 && Math.abs(dy) < 1e-6) return { x: cx, y: r.top };
  const t = Math.min(Math.abs(dx) > 1e-6 ? hw / Math.abs(dx) : Infinity, Math.abs(dy) > 1e-6 ? hh / Math.abs(dy) : Infinity);
  return { x: cx + dx * t, y: cy + dy * t };   // always on the edge: an end that is behind the panel gives a short wire under it
}

export function sway(t) { return { yaw: 0.4 + t * 0.0011, pitch: 0.28 + 0.12 * Math.sin(t * 0.0023) }; }

// the flag nearest a click, within a finger's reach (14 px), else null (flags: [{id, x, y}] in screen pixels)
export function flagHit(flags, x, y, reach = 14) {
  let best = null, bd = reach * reach + 1;
  for (const f of flags) { const d = (f.x - x) ** 2 + (f.y - y) ** 2; if (d < bd && d <= reach * reach) { bd = d; best = f.id; } }
  return best;
}

// at rest the whole picture swells and settles a few percent, slowly, as if it breathed (t counts frames; about 6 s a breath)
export function breathe(t) { return 1 + 0.045 * Math.sin(t * 0.0175); }

// a streak of light on a wire: n samples from the head (at t along the wire) back towards the tail, each dimmer (a) and thinner (r); a sample behind the start (t < 0) is not on the wire yet
export function trail(t, n) { const out = []; for (let i = 0; i < n; i++) out.push({ t: t - i * 0.03, a: 1 - i / n, r: 1 - (i / n) * 0.75 }); return out; }

// A glow is a cached sprite, never ctx.shadowBlur (docs/messenger.md): on a software canvas every shadowed fill allocates and blurs a temporary surface. The sprite is the gaussian the blur made:
// sigma = blur / 2, peak alpha = r^2 / (2 sigma^2) of a disc of radius r, in one colour; made once per colour, radius (half pixels) and blur, drawn with drawImage and a globalAlpha.
const SPRITES = new Map();
export function glowSprite(col, r, blur) {
  const rr = Math.round(r * 2) / 2, bb = Math.max(1, Math.round(blur)), key = col + '|' + rr + '|' + bb, hit = SPRITES.get(key); if (hit !== undefined) return hit;
  let c = null; const sg = bb / 2, R = Math.ceil(3 * sg), peak = Math.min(1, (rr * rr) / (2 * sg * sg));
  try {
    c = typeof document !== 'undefined' && document.createElement ? document.createElement('canvas') : (typeof OffscreenCanvas !== 'undefined' ? new OffscreenCanvas(1, 1) : null);
    if (c) {
      c.width = c.height = 2 * R; const x = c.getContext('2d'), g = x.createRadialGradient(R, R, 0, R, R, R);
      for (let i = 0; i <= 8; i++) { const d = i / 8 * 3; g.addColorStop(i / 8, 'rgba(' + col + ',' + (peak * Math.exp(-d * d / 2)).toFixed(4) + ')'); }
      x.fillStyle = g; x.fillRect(0, 0, 2 * R, 2 * R);
    }
  } catch { c = null; }
  const sp = c ? { c, R } : null; SPRITES.set(key, sp); return sp;
}
const halo = (ctx, col, q, r, blur, alpha) => { const sp = glowSprite(col, r, blur); if (!sp) return; ctx.globalAlpha = alpha; ctx.drawImage(sp.c, q[0] - sp.R, q[1] - sp.R, 2 * sp.R, 2 * sp.R); ctx.globalAlpha = 1; };

export function project(p, cam, size) {
  let x = p.x - cam.focus.x, y = p.y - cam.focus.y, z = p.z - cam.focus.z;
  let c = Math.cos(cam.yaw), s = Math.sin(cam.yaw); const x1 = x * c - z * s, z1 = x * s + z * c;
  c = Math.cos(cam.pitch); s = Math.sin(cam.pitch); const y1 = y * c - z1 * s, z2 = y * s + z1 * c;
  const d = cam.dist + z2, k = 900 / Math.max(60, d);
  return { x: size.w / 2 + x1 * k, y: size.h / 2 + y1 * k, k, d: z2 };
}

export function pick(places, cam, size, mx, my, rect) {
  let best = null, bd = Infinity;
  for (const id of Object.keys(places)) {
    const q = project(places[id], cam, size), [wx, wy] = warp(q.x, q.y, rect), d = Math.hypot(wx - mx, wy - my);
    if (d < bd && d < 100 * q.k) { bd = d; best = id; }
  }
  return best;
}

// ---- the drawing: one canvas, one animation frame loop; the page's host (fieldvm.js) makes it for a DomNode that has a `scene` prop and calls `set` with each new value ----
// THE LOOK of a mood (#1143, operator 2026-12-16 "make it moody"): the seat's dials (bright, pace, wires, tint; each 0..1, pace around 1) become what the scene draws with. Tint leans the background and the
// peers' colours between cool and warm (warm is amber, never red: red stays for faults); bright and wires scale the dots and the wires; pace the speed of streaks and of the breathing. A mood never hides a flag.
// No mood (an older seat, a dial that is not a number) = the picture as it was. Reduced motion keeps the colours and not the pace. The numbers are tried, not decided.
const COOL = [94, 234, 212], WARM = [242, 180, 90];
const lerp = (a, b, t) => a + (b - a) * t, clamp01 = (x) => Math.max(0, Math.min(1, x));
const hex = (c) => '#' + c.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0')).join('');
const roundRect = (ctx, x, y, w, h, r) => { ctx.beginPath(); ctx.moveTo(x + r, y); ctx.arcTo(x + w, y, x + w, y + h, r); ctx.arcTo(x + w, y + h, x, y + h, r); ctx.arcTo(x, y + h, x, y, r); ctx.arcTo(x, y, x + w, y, r); ctx.closePath(); };
export function look(m, reduce) {
  const ok = m && ['bright', 'pace', 'wires', 'tint'].every((k) => typeof m[k] === 'number' && isFinite(m[k]));
  if (!ok) return { bg0: '#101a26', bg1: '#070a0f', bg0n: [16, 26, 38], bg1n: [7, 10, 15], dot: 1, wire: 1, pace: 1, accent: COOL.slice(), tone: COOL.slice(), mix: 0, lamp: 0.18 };
  const t = clamp01(m.tint);
  const accent = [lerp(COOL[0], WARM[0], t), lerp(COOL[1], WARM[1], t), lerp(COOL[2], WARM[2], t)];
  const c = (k) => (typeof m[k] === 'number' && isFinite(m[k]) ? clamp01(m[k] / 255) * 255 : null), cr = c('r'), cg = c('g'), cb = c('b');
  const tone = cr !== null && cg !== null && cb !== null ? [cr, cg, cb] : accent.slice();   // the mood's own colour (the page leans on it); no colour dials, the accent
  const b0raw = [lerp(16, 30, t), lerp(26, 22, t), lerp(38, 18, t)], b1raw = [lerp(7, 13, t), lerp(10, 9, t), lerp(15, 7, t)];
  const mb = 0.04 + 0.10 * t, mt = 0.02 + 0.06 * t;
  const b0 = b0raw.map((v, i) => lerp(v, tone[i], mb)), b1 = b1raw.map((v, i) => lerp(v, tone[i], mt));
  return { bg0: hex(b0), bg1: hex(b1), bg0n: b0, bg1n: b1, dot: 0.5 + clamp01(m.bright), wire: 0.3 + 1.2 * clamp01(m.wires), pace: reduce ? 1 : Math.max(0.25, Math.min(1.6, m.pace)), accent, mix: 0.3, tone: tone, lamp: 0.035 + 0.085 * clamp01(m.bright) };
}
const LOOKS = ['bg0n', 'bg1n', 'accent', 'tone'];
/** one frame of the glide from the look the picture has to the look it wants (k = 1: at once) */
function glide(now, want, k) {
  for (const key of ['dot', 'wire', 'pace', 'mix', 'lamp']) now[key] += (want[key] - now[key]) * k;
  for (const key of LOOKS) for (let i = 0; i < 3; i++) now[key][i] += (want[key][i] - now[key][i]) * k;
}

const PALETTE = [[94, 234, 212], [242, 180, 90], [122, 167, 255], [176, 148, 246], [143, 227, 160], [255, 159, 176], [208, 216, 106], [139, 152, 169]];

const FRAME_ACTIVE_MS = 1000 / 30, FRAME_IDLE_MS = 1000 / 10;

export class Scene {
  /** `host.avoid()` is the rectangle (px of the screen) that nothing is drawn under; `host.onpick(id)` a click on a peer. */
  constructor(el, host) {
    this.el = el; this.host = host; this.ctx = el.getContext('2d'); this.data = { peers: [], edges: [], pulses: [] };
    this.places = {}; this.clouds = {}; this.arcs = []; this.played = 0; this.flags = []; this.hits = []; this.labelHits = []; this.entityIds = {}; this.activity = []; this.pairs = new Map(); this.target = {}; this.lens = null; this.zoom = 1; this.br = 0; this.view = null; this.sw = 0; this.seen = new Map(); this.sel = null; this.stop = false; this.t = 0; this.idle = 0;
    this.cam = { yaw: 0.4, pitch: 0.28, dist: 620, focus: { x: 0, y: 0, z: 0 } }; this.goal = { yaw: 0.4, pitch: 0.28, dist: 620 }; this.tfocus = { x: 0, y: 0, z: 0 };
    this.reduce = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
    this.drag = null; this.key = ''; this.look = look(null); this.now = look(null); this.now.accent = this.now.accent.slice(); this.now.bg0n = this.now.bg0n.slice(); this.now.bg1n = this.now.bg1n.slice();
    el.addEventListener('pointerdown', (e) => { this.drag = { x: e.clientX, y: e.clientY, m: 0 }; this.idle = -400; if (el.setPointerCapture && e.pointerId != null) { try { el.setPointerCapture(e.pointerId); } catch {} } });
    this.up = (e) => { if (this.drag && this.drag.m < 4) this.click(e.clientX, e.clientY); this.drag = null; };
    this.move = (e) => { if (!this.drag) return; const dx = e.clientX - this.drag.x, dy = e.clientY - this.drag.y; this.drag.m += Math.abs(dx) + Math.abs(dy); this.drag.x = e.clientX; this.drag.y = e.clientY; this.goal.yaw -= dx * 0.005; this.goal.pitch = Math.max(-1.2, Math.min(1.2, this.goal.pitch + dy * 0.005)); };
    if (typeof addEventListener === 'function') { addEventListener('pointerup', this.up); addEventListener('pointermove', this.move); }
    el.addEventListener('wheel', (e) => { this.goal.dist = Math.max(260, Math.min(1100, this.goal.dist * (1 + e.deltaY * 0.001))); this.idle = -400; }, { passive: true });
    this.arm();
    if (typeof document !== 'undefined' && document.addEventListener) { this.vis = () => { if (!document.hidden) this.arm(); }; document.addEventListener('visibilitychange', this.vis); }
  }
  /** ask for the next frame, once: a hidden document asks for none (the visibilitychange to visible asks again) */
  arm() {
    if (this.stop || this.armed || (typeof document !== 'undefined' && document.hidden)) return;
    this.armed = true; requestAnimationFrame((t) => { this.armed = false; this.frame(t); });
  }
  destroy() { this.stop = true; if (this.vis && typeof document !== 'undefined') document.removeEventListener('visibilitychange', this.vis); if (typeof removeEventListener === 'function') { removeEventListener('pointerup', this.up); removeEventListener('pointermove', this.move); } }
  size() { return { w: this.el.clientWidth || 1000, h: this.el.clientHeight || 800 }; }
  rect() { return (this.host.avoid && this.host.avoid()) || { left: -1, top: -1, right: -1, bottom: -1 }; }

  set(data) {
    this.data = { peers: (data.peers || []).map((p) => ({ ...p, n: Number.isFinite(p.n) && p.n > 0 ? p.n : 0 })), edges: data.edges || [], pulses: data.pulses || [], busy: data.busy === true, glow: data.glow && Number.isFinite(data.glow.min_gap_s) && Number.isFinite(data.glow.fade_per_s) && Number.isFinite(data.glow.read_level) && Number.isFinite(data.glow.write_level) ? data.glow : null };   // the glow's constants are the SEAT's (docs/console-face.md 5f2): none yet, nothing glows
    this.entityIds = {}; for (const e of (data.entities || [])) { const a = this.entityIds[e.peer] || (this.entityIds[e.peer] = []); a.push(e.id); }
    const hub = typeof data.hub === 'string' && data.hub ? data.hub : null;   // the chat panel in the middle is a node of its own (the page's link): no label, no cloud, no place among the peers; its wires and pulses end at the middle, where the panel is
    this.hub = hub;
    this.look = look(data.mood, this.reduce);   // the mood the picture glides to (frame)
    // what moves things is WHO is there, nothing else (not how much, not who talks now, not who talked first): a pair that goes quiet keeps its faint wire, one that starts gets a wire, and the picture does not reorganise round activity
    // (the pairs seen so far shape the layout whenever it is made: when a peer joins or leaves)
    const ids = new Set(this.data.peers.map((p) => p.id)); const withHub = new Set(hub ? [...ids, hub] : ids);
    for (const e of this.data.edges) if (withHub.has(e.a) && withHub.has(e.b)) { const k = e.a + '\u0001' + e.b, o = this.pairs.get(k); this.pairs.set(k, { a: e.a, b: e.b, w: Math.max(1, e.w || 0, o ? o.w : 0) }); }
    const pairs = [...this.pairs.values()].filter((e) => withHub.has(e.a) && withHub.has(e.b));
    const among = pairs.filter((e) => ids.has(e.a) && ids.has(e.b));   // the layout is of the peers: the hub is not placed
    const key = JSON.stringify(this.data.peers.map((p) => p.id));   // only WHO is there lays the picture out again; a pair that talks for the first time gets its wire and moves nothing
    if (key !== this.key) {
      this.key = key;
      let prior = null; try { prior = JSON.parse((typeof localStorage !== 'undefined' && localStorage.getItem('scene.layout')) || 'null'); } catch {}
      this.target = layout(this.data.peers, among, { prior: { ...(prior || {}), ...this.places } });
      try { if (typeof localStorage !== 'undefined') localStorage.setItem('scene.layout', JSON.stringify(this.target)); } catch {}
      for (const id of Object.keys(this.places)) if (!this.target[id] && id !== hub) { delete this.places[id]; delete this.clouds[id]; }
      for (const id of Object.keys(this.target)) if (!this.places[id]) this.places[id] = { ...this.target[id] };   // a peer that joins appears at its place; the others glide
    }
    if (hub) this.places[hub] = { x: 0, y: 0, z: 0 }; else for (const id of Object.keys(this.places)) if (!ids.has(id)) delete this.places[id];
    const old = new Map(this.arcs.map((a) => [a.a + '\u0001' + a.b, a]));
    this.arcs = pairs.map((e) => { const a = old.get(e.a + '\u0001' + e.b) || { a: e.a, b: e.b, pulse: [], amb: (hash(e.a + '>' + e.b) % 1000) / 1000 }; a.w = 0; if (a.amb === undefined) a.amb = (hash(e.a + '>' + e.b) % 1000) / 1000; return a; });
    for (const e of this.data.edges) { const a = this.arcs.find((x) => x.a === e.a && x.b === e.b); if (a) a.w = e.w; }
    for (const p of this.data.peers) {
      const n = Math.min(p.n || 0, 360), c = this.clouds[p.id];
      if (c && c.n === n) continue;
      const fresh = cloud(p, this.places[p.id] || { x: 0, y: 0, z: 0 }, n).map((e) => ({ ...e, glow: 0, gt: 0 }));   // the same seed gives the same first dots: the ones already there stay, only the tail is added or cut
      this.clouds[p.id] = { n, pts: c ? c.pts.slice(0, n).concat(fresh.slice(c.pts.length)) : fresh };
    }
    for (const u of this.data.pulses) {
      if (this.seen.get(u.k) === u.f) continue;
      this.seen.set(u.k, u.f);
      const many = Math.max(1, Math.min(4, Math.floor(u.n) || 1));      // a pair that wrote n times sends n streaks, one after another (the cap of 4 is tried, not decided)
      this.played += many; this.activity.push({ to: u.b, age: 0 }); if (this.activity.length > 8) this.activity.shift();
      const arc = this.arcs.find((a) => (a.a === u.a && a.b === u.b) || (a.a === u.b && a.b === u.a));
      if (arc) for (let i = 0; i < many; i++) arc.pulse.push({ t: -i * 0.2, fwd: arc.a === u.a, kind: String(u.k).endsWith('#w') ? 'w' : 'r' });
      // a cloud glows at most once every `min_gap_s` of the seat (0.7 s: 42 frames at 60 a second) however many pulses arrive, and the glow RISES over frames: nothing flashes (photosensitivity: far under 3 a second, never a hard on)
      // a read glows cool and dimmer (`read_level`), a write warm and brighter (`write_level`); the levels, the gap and the fade are read from the seat, none is written here
      const gl = this.data.glow, c = gl && this.clouds[u.b]; if (c && (c.last === undefined || this.t - c.last >= Math.round(gl.min_gap_s * 60))) { c.last = this.t; c.fired = (c.fired || 0) + 1; c.warm = String(u.k).endsWith('#w'); for (const e of c.pts) e.gt = c.warm ? gl.write_level : gl.read_level; }
    }
  }

  click(x, y) {
    const b = this.el.getBoundingClientRect(), fx = x - b.left, fy = y - b.top;
    const fid = flagHit(this.flags, fx, fy); if (fid) { if (this.host.onflag) this.host.onflag(fid); return; }
    const label = this.labelHits.find((l) => fx >= l.left && fx <= l.right && fy >= l.top && fy <= l.bottom);
    if (label) { this.sel = label.id; this.selEntity = null; if (this.host.onpick) this.host.onpick(label.id); return; }
    let hit = null, hd = 16 * 16;
    for (const h of this.hits) { const d = (h.x - fx) ** 2 + (h.y - fy) ** 2; if (d < hd) { hd = d; hit = h; } }
    if (hit) { this.sel = hit.peer; this.selEntity = hit; if (this.host.onentity) this.host.onentity(hit.peer, hit.i, hit.entity); else if (this.host.onpick) this.host.onpick(hit.peer); return; }
    const id = pick(this.places, this.view || this.cam, this.size(), fx, fy, this.lens || this.rect());
    this.sel = id; this.selEntity = null; if (this.host.onpick) this.host.onpick(id);
  }

  /** A frame that fails is reported once and the loop goes on: the next frame is asked for whatever this one did, so a picture that cannot be drawn does not also stop answering a drag (docs/ui-rebuild-plan.md). */
  frame(ts) {
    if (this.stop) return;
    // the frame rate follows the motion: a picture that moves is drawn at most 30 times a second, one that holds (it only breathes) 10 times; CONSTANTS, PROPOSALS NOT APPROVED
    const t0 = Number.isFinite(ts) ? ts : null;
    if (t0 !== null && this.last !== undefined && t0 - this.last < FRAME_ACTIVE_MS - 4) { this.arm(); return; }
    if (t0 !== null && this.last !== undefined && t0 - this.last < FRAME_IDLE_MS - 4 && !this.moving()) { this.arm(); return; }
    if (t0 !== null) this.last = t0;
    try { this.draw(); } catch (err) { const m = String((err && err.message) || err); if (m !== this.failed) { this.failed = m; console.error('scene: a frame failed: ' + m); } }
    this.arm();
  }
  /** Something is moving: a drag, work in flight, a pulse or an activity, a glow on its way, the camera or a peer still gliding. Only the breathing of an idle picture is not (it is slow). */
  moving() {
    if (this.drag || this.data.busy || this.activity.length) return true;
    if (this.arcs.some((a) => a.pulse.length)) return true;
    const c = this.cam, g = this.goal;
    if (Math.abs(g.yaw - c.yaw) > 0.002 || Math.abs(g.pitch - c.pitch) > 0.002 || Math.abs(g.dist - c.dist) > 0.5) return true;
    for (const id of Object.keys(this.target)) { const p = this.places[id], t = this.target[id]; if (p && (Math.abs(t.x - p.x) > 0.05 || Math.abs(t.y - p.y) > 0.05 || Math.abs(t.z - p.z) > 0.05)) return true; }
    for (const k of Object.keys(this.clouds)) for (const e of this.clouds[k].pts) if (e.gt > 0 || e.glow > 0.01) return true;
    return false;
  }
  draw() {
    this.t++; this.idle++;
    const { w, h } = this.size(), dpr = (typeof devicePixelRatio === 'number' && devicePixelRatio) || 1;
    const pw = Math.round(w * dpr), ph = Math.round(h * dpr);
    if (this.el.width !== pw) this.el.width = pw;
    if (this.el.height !== ph) this.el.height = ph;
    const ctx = this.ctx; ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    for (const id of Object.keys(this.target)) {              // the peers glide to where the layout wants them, their dots with them
      const p = this.places[id], t = this.target[id], c = this.clouds[id]; if (!p) continue;
      const e = this.reduce ? 1 : 0.03, dx = (t.x - p.x) * e, dy = (t.y - p.y) * e, dz = (t.z - p.z) * e;
      if (!dx && !dy && !dz) continue;
      p.x += dx; p.y += dy; p.z += dz; if (c) for (const q of c.pts) { q.x += dx; q.y += dy; q.z += dz; }
    }
    const k = this.reduce ? 1 : 0.045, cam = this.cam, g = this.goal;
    if (this.idle > 0 && !this.reduce && this.data.busy) { const s0 = sway(this.sw), s1 = sway(++this.sw); g.yaw += s1.yaw - s0.yaw; g.pitch += s1.pitch - s0.pitch; }
    cam.yaw += (g.yaw - cam.yaw) * k; cam.pitch += (g.pitch - cam.pitch) * k; cam.dist += (g.dist - cam.dist) * k;
    for (const a of this.activity) a.age += 1 / 60;
    this.activity = this.activity.filter((a) => a.age < 8);
    const tf = this.data.busy && this.idle > 0 && !this.reduce ? follow(this.activity, this.places) : { x: 0, y: 0, z: 0 };   // working: towards the activity; idle: back to the middle
    for (const a of ['x', 'y', 'z']) cam.focus[a] += (tf[a] - cam.focus[a]) * 0.02;
    // the lens follows the panel's box a little each frame: a panel that changes size is met by a lens that grows or shrinks to it, never a jump
    // working: the camera turns and the picture is at its size; idle: the camera holds still and the picture breathes
    const zt = this.data.busy || this.reduce ? 1 : breathe(this.br += this.now.pace); this.zoom += (zt - this.zoom) * 0.05;
    const view = this.view = { ...cam, dist: cam.dist / this.zoom };
    const r0 = this.rect(), want = { left: r0.left, top: r0.top, right: r0.right, bottom: r0.bottom };   // copied by name: a DOMRect's fields are getters, a spread of it is empty
    if (!this.lens || this.reduce) this.lens = want; else for (const e of ['left', 'top', 'right', 'bottom']) { const d = want[e] - this.lens[e]; this.lens[e] = Math.abs(d) < 0.05 ? want[e] : this.lens[e] + d * 0.08; }
    const rect = this.lens, size = { w, h }, W = (x, y) => warp(x, y, rect);
    ctx.clearRect(0, 0, w, h);
    glide(this.now, this.look, this.reduce ? 1 : 0.02); const L = this.now;
    if (this.host.ontone) { const css = 'rgb(' + L.tone.map((v) => Math.round(v)).join(', ') + ')'; if (css !== this.toned) { this.toned = css; this.host.ontone(css); } }   // the page's own background leans on the mood colour, gliding with the picture
    const bgk = w + 'x' + h + hex(L.bg0n) + hex(L.bg1n); if (this.bgk !== bgk) { const g0 = ctx.createRadialGradient(w / 2, h / 2, 40, w / 2, h / 2, Math.max(w, h) * 0.7); g0.addColorStop(0, hex(L.bg0n)); g0.addColorStop(1, hex(L.bg1n)); this.bgk = bgk; this.bgg = g0; } ctx.fillStyle = this.bgg; ctx.fillRect(0, 0, w, h);
    for (const a of this.arcs) {
      let A = project(this.places[a.a], view, size), B = project(this.places[a.b], view, size);
      // the chat panel is fixed on the screen: a wire to the hub ends ON the panel's edge, on the line from the panel's middle towards the other end; only that other end follows the graph
      if (a.a === this.hub) { A = { ...onEdge(want, B), k: B.k, d: B.d }; this.hubEnd = { x: A.x, y: A.y }; } else if (a.b === this.hub) { B = { ...onEdge(want, A), k: A.k, d: A.d }; this.hubEnd = { x: B.x, y: B.y }; }
      const mx = (A.x + B.x) / 2, my = (A.y + B.y) / 2 - 60 * A.k;
      const pt = (t) => { const u = 1 - t; return W(u * u * A.x + 2 * u * t * mx + t * t * B.x, u * u * A.y + 2 * u * t * my + t * t * B.y); };
      const nw = Math.min(24, Math.max(0, a.w || 0));
      ctx.strokeStyle = 'rgba(120,140,165,' + Math.min(0.9, (0.12 + nw * 0.012) * L.wire) + ')'; ctx.lineWidth = 1 + nw * 0.12; ctx.beginPath();
      for (let i = 0; i <= 28; i++) { const q = pt(i / 28); if (i) ctx.lineTo(q[0], q[1]); else ctx.moveTo(q[0], q[1]); }
      ctx.stroke();
      // a quiet pearl travels each live wire, so the picture is alive between the bright getter/setter pulses
      if (!this.reduce && a.w > 0) {
        const t = (this.t * 0.0009 + a.amb) % 1, q = pt(t);
        ctx.globalCompositeOperation = 'lighter';
        const pa = Math.min(0.45, 0.20 * L.wire); ctx.fillStyle = 'rgba(94,234,212,' + pa + ')'; halo(ctx, '94,234,212', q, 2.2, 9, pa);
        ctx.beginPath(); ctx.arc(q[0], q[1], 2.2, 0, 6.3); ctx.fill();
        ctx.globalCompositeOperation = 'source-over';
      }
      // a getter fired (a read: cool light) or a setter (a write: warm light): a streak runs along the wire, a bright head with a fading tail, added to the light already there
      a.pulse = a.pulse.filter((p) => p.t < 1.2);
      ctx.globalCompositeOperation = 'lighter';
      for (const p of a.pulse) {
        p.t += 0.007 * L.pace; const col = p.kind === 'w' ? '255,190,92' : '94,234,212';
        for (const s of trail(p.t, 9)) { if (s.t < 0 || s.t > 1) continue; const q = pt(p.fwd ? s.t : 1 - s.t); ctx.fillStyle = 'rgba(' + col + ',' + (0.85 * s.a) + ')'; halo(ctx, col, q, 1.2 + 2.6 * s.r, 16 * s.a, 0.85 * s.a); ctx.beginPath(); ctx.arc(q[0], q[1], 1.2 + 2.6 * s.r, 0, 6.3); ctx.fill(); }
      }
      ctx.globalCompositeOperation = 'source-over';
      for (const p of a.pulse) { if (p.t < 0) continue; p.t += 0.006 * L.pace; const q = pt(p.fwd ? p.t : 1 - p.t); halo(ctx, '94,234,212', q, 4.2, 14, 1); ctx.fillStyle = '#5eead4'; ctx.beginPath(); ctx.arc(q[0], q[1], 4.2, 0, 6.3); ctx.fill(); }
    }
    const pts = [];
    this.data.peers.forEach((p, i) => { const c = this.clouds[p.id], ids = this.entityIds[p.id] || []; if (c) c.pts.forEach((e, j) => pts.push({ e, peer: p, i: j, entity: ids[j] || null, down: p.down === true, col: p.down ? [138, 151, 168] : PALETTE[i % PALETTE.length].map((v, j2) => lerp(v, L.accent[j2], L.mix)), q: project(e, view, size), hub: project(this.places[p.id] || { x: 0, y: 0, z: 0 }, view, size), warm: c.warm === true })); });
    pts.sort((a, b) => b.q.d - a.q.d);
    this.hits = [];
    for (const { e, col, q, down, peer, i, entity, hub, warm } of pts) {
      const al = Math.max(0.15, Math.min(0.95, (0.95 - q.d / 1400 + 0.1) * L.dot)) * (down ? 0.5 : 1); e.gt = this.data.glow ? Math.max(0, e.gt - this.data.glow.fade_per_s / 60) : 0; e.glow += (e.gt - e.glow) * 0.14; const w2 = W(q.x, q.y);
      const faded = this.sel && (this.sel !== peer.id || (this.selEntity && !(this.selEntity.peer === peer.id && this.selEntity.i === i)));
      const aa = Math.min(1, al + e.glow) * (faded ? 0.14 : 1);
      const hw = W(hub.x, hub.y);   // the owner edge: an entity belongs to its peer, a thin line from the hub to the dot, lit a little by the glow
      ctx.strokeStyle = `rgba(${col[0]},${col[1]},${col[2]},${Math.min(0.5, 0.13 * L.wire + e.glow * 0.3) * (faded ? 0.14 : 1) * (down ? 0.5 : 1)})`; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(hw[0], hw[1]); ctx.lineTo(w2[0], w2[1]); ctx.stroke();
      ctx.fillStyle = `rgba(${col[0]},${col[1]},${col[2]},${aa})`;
      ctx.beginPath(); ctx.arc(w2[0], w2[1], e.s * q.k * (1 + e.glow * 0.55), 0, 6.3); ctx.fill();
      if (e.glow > 0.03) { ctx.fillStyle = `rgba(${warm ? '255,200,120' : '200,255,245'},${Math.min(0.92, e.glow * 0.78)})`; ctx.beginPath(); ctx.arc(w2[0], w2[1], e.s * q.k * (0.45 + e.glow * 0.25), 0, 6.3); ctx.fill(); }
      this.hits.push({ peer: peer.id, i, entity, x: w2[0], y: w2[1] });
    }
    const labelFont = '600 13px ui-sans-serif, -apple-system, system-ui, sans-serif';
    const peerCol = (i, p) => p.down ? [138, 151, 168] : PALETTE[i % PALETTE.length].map((v, j) => lerp(v, L.accent[j], L.mix));
    ctx.font = labelFont; ctx.textAlign = 'center';
    const nextFlags = [];
    this.labelHits = [];
    this.data.peers.forEach((p, i) => {
      const pl = this.places[p.id]; if (!pl) return;
      const lift = 30 + Math.sqrt(p.n || 0) * 2.6, q0 = project({ x: pl.x, y: pl.y - lift, z: pl.z }, view, size), q = W(q0.x, q0.y);
      const label = String(p.title || p.id);
      const col = peerCol(i, p);
      if (p.n) { const h0 = project(pl, view, size), hq = W(h0.x, h0.y); ctx.fillStyle = `rgba(${col[0]},${col[1]},${col[2]},${(p.down ? 0.45 : 0.85) * (this.sel && this.sel !== p.id ? 0.28 : 1)})`; ctx.beginPath(); ctx.arc(hq[0], hq[1], (3 + Math.sqrt(p.n) * 0.45) * h0.k, 0, 6.3); ctx.fill(); }   // the peer's own node: its size grows with what it owns
      const alpha = Math.max(0.45, Math.min(1, 1.2 - q0.d / 900));
      const tw = ctx.measureText(label).width, bw = tw + 18, bh = 20, bx = q[0] - bw / 2, by = q[1] - 15, br = 7;
      const faded = this.sel && this.sel !== p.id;
      const faint = p.n ? 1 : 0.45;                                   // a peer with no entities is drawn more see-through
      ctx.save(); ctx.globalAlpha = (p.down ? Math.min(1, 0.72 + alpha * 0.2) : Math.min(1, 0.82 + alpha * 0.18)) * (faded ? 0.28 : 1) * faint;
      const tile = ctx.createLinearGradient(0, by, 0, by + bh);
      tile.addColorStop(0, `rgba(${col[0]},${col[1]},${col[2]},${p.down ? 0.78 : 0.94})`);
      tile.addColorStop(0.52, `rgba(${col[0]},${col[1]},${col[2]},${p.down ? 0.70 : 0.86})`);
      tile.addColorStop(1, `rgba(${col[0]},${col[1]},${col[2]},${p.down ? 0.60 : 0.76})`);
      roundRect(ctx, bx, by, bw, bh, br); ctx.fillStyle = tile; ctx.fill();
      ctx.strokeStyle = `rgba(${col[0]},${col[1]},${col[2]},${p.down ? 0.36 : p.id === this.sel ? 1 : 0.72})`; ctx.lineWidth = 1; ctx.stroke();
      ctx.beginPath(); ctx.moveTo(bx + br, by + 1.5); ctx.lineTo(bx + bw - br, by + 1.5); ctx.strokeStyle = 'rgba(255,255,255,.23)'; ctx.stroke();   // the gloss line on the top edge
      ctx.restore();
      ctx.globalAlpha = faint;
      ctx.fillStyle = p.down ? 'rgba(200,208,218,.82)' : p.id === this.sel ? '#5eead4' : `rgba(255,255,255,${Math.max(0.72, alpha) * (faded ? 0.28 : 1)})`;
      ctx.fillText(label, q[0], q[1]);
      this.labelHits.push({ id: p.id, left: bx, right: bx + bw, top: by, bottom: by + bh });
      ctx.fillStyle = p.down ? 'rgba(138,151,168,.5)' : 'rgba(190,201,214,.82)'; ctx.font = '500 11px ui-sans-serif, -apple-system, system-ui, sans-serif'; { const line = [p.n ? p.n + ' entities' : '', p.down ? 'not connected' : '', p.sub || ''].filter(Boolean).join(' · '); if (line) ctx.fillText(line, q[0], q[1] + 14); } ctx.font = labelFont; ctx.globalAlpha = 1;
      if (p.bad || p.issues > 0) {                                  // a small red flag by the name (a pole and a pennant, still: nothing flashes), clickable
        const half = bw / 2, fx = q[0] + half + 12, fy = q[1] - 4;
        ctx.strokeStyle = '#ff7a70'; ctx.fillStyle = '#ff7a70'; ctx.lineWidth = 1.6; ctx.beginPath(); ctx.moveTo(fx, fy + 8); ctx.lineTo(fx, fy - 9); ctx.stroke();
        ctx.beginPath(); ctx.moveTo(fx, fy - 9); ctx.lineTo(fx + 11, fy - 5); ctx.lineTo(fx, fy - 1); ctx.closePath(); ctx.fill();
        nextFlags.push({ id: p.id, x: fx + 4, y: fy - 2 });
      }
    });
    this.flags = nextFlags;
  }
}
