// The project as a space station in real 3D (membrane/apps/barest.c1f/ui/ship_canvas.js; docs/babyide.md, "The ship"), with a fake 2D context in Node: the part of a module is deterministic and comes from its own data, a state changes the hull,
// the layout keeps a module's place, a click picks the right module in a fixed camera, a drag orbits and is not a click, the hover changes the picture only when the part under the pointer changes, a hidden page draws nothing,
// and nothing runs at rest (no timer, no frame asked).
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { partOf, layoutOf, buildPart, buildParts, project, ShipCanvas, RINGS, CAM0 } from '../../membrane/apps/barest.c1f/ui/ship_canvas.js';

const mod = (n, o) => ({ n, l: 1, k: 'pack', s: 'stable', i: [], u: [], w: false, d: null, ...o });
const NAMES = Array.from({ length: 30 }, (_, i) => 'pack_' + i);
const MODS = [mod('cliffvm', { l: 0, k: 'engine', u: ['a'] }), mod('graphlink-os', { l: 0, k: 'peer', s: 'parked' }), ...NAMES.map((n, i) => mod(n, { i: i ? ['pack_' + (i - 1)] : ['cliffvm'], u: i < 29 ? ['pack_' + (i + 1)] : [], s: i % 7 === 3 ? 'under construction' : (i % 11 === 5 ? 'being rebuilt' : 'stable') })), mod('babyide', { l: 2, k: 'app', i: ['pack_1', 'pack_2'], w: true }), mod('barest', { l: 2, k: 'app', i: ['pack_3'] })];
let n = 0;
const scenario = (name, fn) => { fn(); n++; console.log('  ok', name); };

const stats = () => { const c = { fills: 0, rects: 0, texts: [], paths: 0 }; const ctx = new Proxy({}, { get: (_, p) => (p === 'measureText' ? (t) => ({ width: t.length * 6 }) : (...a) => { if (p === 'fill') c.fills++; if (p === 'fillRect') c.rects++; if (p === 'fillText') c.texts.push(a[0]); if (p === 'beginPath') c.paths++; }), set: () => true }); return { ctx, c }; };
function canvas(opt = {}) {
  const { ctx, c } = stats(), ev = {}, raf = [], caught = [];
  const cv = { clientWidth: 900, clientHeight: 600, width: 0, height: 0, style: {}, getContext: () => ctx, addEventListener: (t, f) => { ev[t] = f; }, setPointerCapture: (id) => caught.push(id) };
  const sc = new ShipCanvas(cv, { raf: (f) => raf.push(f), hidden: () => opt.hidden && opt.hidden.v, onpick: (x) => opt.picks && opt.picks.push(x) });
  return { sc, c, ev, raf, caught, flush: () => { while (raf.length) raf.shift()(); } };
}

scenario('the part of a module is deterministic, from its name and its data; the layers pick other shapes', () => {
  assert.deepEqual(partOf(MODS[5]), partOf({ ...MODS[5] }));
  const shapes = new Set(NAMES.map((x) => partOf(mod(x)).shape)); assert.ok(shapes.size >= 3, 'the hash gives several shapes: ' + [...shapes]);
  assert.ok(partOf(mod('x', { l: 0 })).shape !== 'dome' && partOf(mod('x', { l: 2 })).shape !== 'engine');
  const small = partOf(mod('same')), big = partOf(mod('same', { i: ['a', 'b', 'c', 'd', 'e'], u: ['f', 'g', 'h', 'i', 'j'] }));
  assert.ok(big.u > small.u, 'more connected, bigger'); assert.ok(partOf(mod('same', { d: 5000 })).u > partOf(mod('same', { d: 20 })).u, 'more lines, bigger');
});
scenario('the layout puts the engine at the core, the peers, the packs and the apps on rings of growing radius, and a module keeps its place when others come', () => {
  const a = layoutOf(MODS), b = layoutOf(MODS.filter((m) => m.l !== 2)), rad = (n) => Math.hypot(a[n].x, a[n].z);
  assert.ok(rad('cliffvm') < rad('graphlink-os') && rad('graphlink-os') < rad('pack_0') && rad('pack_0') < rad('babyide'), 'core, inner ring, middle ring, outer ring');
  for (const m of MODS.filter((x) => x.l !== 2)) assert.deepEqual(a[m.n], b[m.n], m.n + ' stays where it was when the apps leave');
  const c = layoutOf(MODS.filter((m) => m.n !== 'pack_29')); assert.deepEqual(a.cliffvm, c.cliffvm); assert.deepEqual(a.babyide, c.babyide); assert.deepEqual(a.pack_0, c.pack_0);
  const cells = new Set(Object.values(a).map((p) => p.x.toFixed(3) + ',' + p.z.toFixed(3) + ',' + p.y)); assert.equal(cells.size, MODS.length, 'no two parts in one slot');
  assert.deepEqual(RINGS.map((r) => r.R), [8, 15, 22]); assert.deepEqual(layoutOf(MODS), a, 'deterministic');
  for (const n of ['pack_0', 'pack_7', 'pack_20']) assert.ok(Math.abs(rad(n) - 15) < 1e-6, n + ' is on the middle ring');
});
scenario('the station has a hub, rings and trusses, solar arrays and antennas, and no hull', () => {
  const t = canvas(); t.sc.set({ mods: MODS }); const f = t.sc.built.frame;
  assert.ok(f.rings >= 3 && f.trusses >= 12 && f.arrays >= 4 && f.antennas >= 4, JSON.stringify(f));
});
scenario('the state is on the hull: windows lit, scaffolding and a crane, open panels, a dark hull', () => {
  const at = { x: 0, y: 0, z: 0 }, P = (s) => buildPart(mod('same', { s }), at, { mi: 0 });
  const stable = P('stable'), uc = P('under construction'), rb = P('being rebuilt'), pk = P('parked');
  assert.ok(stable.faces.some((f) => f.win) && !pk.faces.some((f) => f.win), 'parked has no lit windows');
  assert.ok(uc.lines.length >= 12 && stable.lines.length === 0, 'scaffolding and a crane are lines');
  assert.ok(rb.faces.some((f) => f.st) && !stable.faces.some((f) => f.st), 'open panels are edged in the accent');
  const lum = (p) => p.faces.filter((f) => !f.win && !f.em).reduce((s, f) => s + f.col[0], 0) / p.faces.filter((f) => !f.win && !f.em).length;
  assert.ok(lum(pk) < lum(stable) * 0.6, 'a parked hull is dark');
  assert.ok(buildPart(mod('same', { w: true }), at, { mi: 0, pod: true }).faces.some((f) => f.pod), 'babyclaude is a pod');
});
scenario('a click picks the right module in a fixed camera (looking down: nothing hides a part)', () => {
  const t = canvas(); t.sc.cam = { ...CAM0, pitch: 1.45, yaw: 0 }; t.sc.set({ mods: MODS, sel: null, pick: null });
  assert.ok(t.c.fills > 200, 'it drew: ' + t.c.fills);
  const built = buildParts({ mods: MODS }); let ok = 0;
  for (const p of built.parts) {
    const s = project(t.sc.cam, 900, 600, [p.top[0], p.top[1] * 0.5, p.top[2]]); assert.ok(s);
    const got = t.sc.pickAt(s[0], s[1]); if (got === p.mi) ok++;
  }
  assert.ok(ok >= built.parts.length - 1, `the part under the point is the module: ${ok} of ${built.parts.length}`);
  assert.equal(t.sc.pickAt(3, 3), -1, 'the sky is no part');
});
scenario('click on a part opens it, a click on empty space gives null, a drag is not a click and turns the station', () => {
  const picks = [], t = canvas({ picks }); t.sc.cam = { ...CAM0, pitch: 1.45, yaw: 0 }; t.sc.set({ mods: MODS });
  const p = buildParts({ mods: MODS }).parts[5], s = project(t.sc.cam, 900, 600, [p.top[0], p.top[1] * 0.5, p.top[2]]);
  t.ev.pointerdown({ clientX: s[0], clientY: s[1] }); t.ev.pointermove({ clientX: s[0] + 2, clientY: s[1] + 1 }); t.ev.pointerup({ clientX: s[0] + 2, clientY: s[1] + 1 });
  assert.deepEqual(picks, [p.m.n]);
  t.ev.pointerdown({ clientX: 3, clientY: 3 }); t.ev.pointerup({ clientX: 3, clientY: 3 }); assert.deepEqual(picks, [p.m.n, null]);
  const yaw = t.sc.cam.yaw; t.ev.pointerdown({ clientX: s[0], clientY: s[1] }); t.ev.pointermove({ clientX: s[0] + 30, clientY: s[1] }); t.ev.pointerup({ clientX: s[0] + 30, clientY: s[1] });
  assert.equal(picks.length, 2, 'a drag is not a click'); assert.notEqual(t.sc.cam.yaw, yaw, 'a drag orbits'); assert.equal(t.raf.length, 1, 'one frame is asked, not one per move');
  const d = t.sc.cam.dist; t.ev.wheel({ deltaY: 300, preventDefault() {} }); assert.ok(t.sc.cam.dist > d, 'the wheel zooms');
});
scenario('a drag owns the pointer: captured, not left to the browser, the selection cleared, no text selection for its length, and every way out gives it back', () => {
  const body = { style: { userSelect: '' } }; let cleared = 0, prevented = 0;
  globalThis.document = { body, hidden: false, addEventListener: () => {} }; globalThis.getSelection = () => ({ removeAllRanges: () => cleared++ });
  try {
    const t = canvas(), down = { clientX: 10, clientY: 10, pointerId: 7, preventDefault: () => prevented++ };
    t.ev.pointerdown(down); assert.deepEqual(t.caught, [7], 'the canvas captures the pointer'); assert.equal(prevented, 1, 'the browser does not start a selection'); assert.equal(cleared, 1, 'a selection that was there is cleared'); assert.equal(body.style.userSelect, 'none');
    t.ev.pointermove({ clientX: 400, clientY: 300 }); assert.equal(body.style.userSelect, 'none', 'moving over the panel text selects nothing'); t.ev.pointerup({ clientX: 400, clientY: 300 }); assert.equal(body.style.userSelect, '', 'the release gives it back');
    body.style.userSelect = 'text'; t.ev.pointerdown(down); t.ev.pointercancel({}); assert.equal(body.style.userSelect, 'text', 'a cancelled pointer gives back what the page had');
    t.ev.pointerdown(down); t.ev.lostpointercapture({}); assert.equal(body.style.userSelect, 'text', 'a lost capture too');
    t.ev.pointerdown(down); t.sc.hidden = () => true; globalThis.document.hidden = true; t.sc.release(); assert.equal(body.style.userSelect, 'text', 'the page hiding too');
    t.ev.pointerdown(down); t.ev.pointerdown(down); t.ev.pointerup({ clientX: 10, clientY: 10 }); assert.equal(body.style.userSelect, 'text', 'two presses do not remember "none"');
  } finally { delete globalThis.document; delete globalThis.getSelection; }
});
scenario('hover: the picture changes only when the part under the pointer changes; the name is shown', () => {
  const t = canvas(); t.sc.cam = { ...CAM0, pitch: 1.45, yaw: 0 }; t.sc.set({ mods: MODS });
  const P = buildParts({ mods: MODS }).parts, at = (p) => project(t.sc.cam, 900, 600, [p.top[0], p.top[1] * 0.5, p.top[2]]);
  const a = at(P[4]), b = at(P[9]);
  t.ev.pointermove({ clientX: a[0], clientY: a[1] }); assert.equal(t.raf.length, 1); t.flush(); assert.ok(t.c.texts.some((x) => x.startsWith(P[4].m.n)), 'its name is drawn: ' + t.c.texts);
  t.ev.pointermove({ clientX: a[0] + 0.5, clientY: a[1] }); assert.equal(t.raf.length, 0, 'the same part: no frame');
  t.ev.pointermove({ clientX: b[0], clientY: b[1] }); assert.equal(t.raf.length, 1, 'another part: one frame');
  t.flush(); t.ev.pointermove({ clientX: 3, clientY: 3 }); assert.equal(t.raf.length, 1, 'off the ship: one frame to unlight');
});
scenario('the selection lights the pipes to its neighbours and dims the rest; the filter dims the other states', () => {
  const fills = (v) => { const t = canvas(); t.sc.set({ mods: MODS, ...v }); return t.c; };
  assert.ok(fills({ sel: 'pack_3' }).paths > fills({}).paths - 1);
  const lines = (v) => { const log = []; const ctx = new Proxy({}, { get: (_, p) => (p === 'measureText' ? () => ({ width: 1 }) : (...a) => { if (p === 'stroke') log.push(0); }), set: (_, p, x) => { if (p === 'strokeStyle' && x === '#6ee7a0') log.push('green'); if (p === 'strokeStyle' && x === '#7cc4ff') log.push('blue'); return true; } }); const sc = new ShipCanvas({ clientWidth: 900, clientHeight: 600, getContext: () => ctx }, { hidden: () => false }); sc.set({ mods: MODS, ...v }); return log; };
  assert.ok(!lines({}).includes('green')); const l = lines({ sel: 'pack_3' }); assert.ok(l.includes('green') && l.includes('blue'), 'its imports are green, its importers blue');
});
scenario('a hidden page draws nothing; it draws once when shown; at rest no timer and no frame are asked; a frame is cheap', () => {
  const hidden = { v: true }, t = canvas({ hidden }); t.sc.set({ mods: MODS }); assert.equal(t.c.fills, 0, 'hidden: nothing drawn'); assert.equal(t.raf.length, 0);
  hidden.v = false; t.sc.draw(); assert.ok(t.c.fills > 0);
  const src = readFileSync(fileURLToPath(new URL('../../membrane/apps/barest.c1f/ui/ship_canvas.js', import.meta.url)), 'utf8');
  assert.ok(!/setInterval|setTimeout/.test(src), 'no timer'); assert.equal((src.match(/requestAnimationFrame\(/g) || []).length, 1, 'frames are asked in one place only (a change)');
  const u = canvas(); u.sc.set({ mods: MODS }); u.sc.set({ mods: MODS, sel: 'pack_3' }); const ms = u.sc.last.ms; console.log('    a frame of', MODS.length, 'parts:', u.sc.last.faces, 'faces,', ms.toFixed(1), 'ms (fake context)');
  assert.ok(ms < 50, 'under a long task'); assert.equal(u.raf.length, 0, 'at rest nothing is scheduled');
});
console.log(n + ' scenarios passed');
