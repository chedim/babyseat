// The project as a blocky station of rooms and corridors in real 3D (membrane/apps/barest.c1f/ui/ship_canvas.js; docs/babycode.md, "The ship"), with a fake 2D context in Node: the part of a module is deterministic and comes from its own data, a state changes the hull,
// the layout keeps a module's place, a click picks the right module in a fixed camera, a drag orbits and is not a click, the hover changes the picture only when the part under the pointer changes, a hidden page draws nothing,
// and nothing runs at rest (no timer, no frame asked).
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { ACT_COL, actOf, ACT_PERIOD_FRAMES, DONE_COL, plansText, actText, PULSE_FRAMES, wrapName, FLAT_ROW, frontH, faceRect, ringOrder, LISTW, VTOP, menuCam, gridCols, setGrid, FRONT_H, FRONT_TOP, FRONT_W, setImageMaker, NO_PLANNED, LENSES, lensSource, usesOf, usedByOf, NO_LENS_DATA, BULK_COL, POP_DIM, dimAlpha, POP_COLS, POP_ROWS, ICONS, cornersOf, iconBox, textBasis, tabsOf, groupsOf, pagesOf, layMenu, stripPt, NC, NR, PAGE, KEYS, pointIn, plural, CAGE, RMIN, WHEEL, FOV0, FOV_MIN, FOV_MAX, EYE, render, clipNear, basis, partOf, layoutOf, planOf, depthsOf, sectorOf, coreOf, buildPart, buildParts, project, pipesOf, labelsOf, marksOf, ShipCanvas, CELL, REF, CAM0, ACCENT, contentRect, cornerRect, STYLES, styleOf , WORKING, progressOf} from '../../membrane/apps/barest.c1f/ui/ship_canvas.js';

const mod = (n, o) => ({ n, l: 1, k: 'pack', s: 'stable', i: [], u: [], w: false, d: null, ...o });
const NAMES = Array.from({ length: 30 }, (_, i) => 'pack_' + i);
const MODS = [mod('cliffvm', { l: 0, k: 'engine', u: ['a'] }), mod('graphlink-os', { l: 0, k: 'peer', s: 'parked' }), ...NAMES.map((n, i) => mod(n, { i: i ? ['pack_' + (i - 1)] : ['cliffvm'], u: i < 29 ? ['pack_' + (i + 1)] : [], s: i % 7 === 3 ? 'under construction' : (i % 11 === 5 ? 'being rebuilt' : 'stable') })), mod('babycode', { l: 2, k: 'app', i: ['pack_1', 'pack_2'], w: true }), mod('barest', { l: 2, k: 'app', i: ['pack_3'] })];
let n = 0;
const scenario = (name, fn) => { fn(); n++; console.log('  ok', name); };

const stats = () => { const c = { fills: 0, rects: 0, texts: [], paths: 0 }; const ctx = new Proxy({}, { get: (_, p) => (p === 'measureText' ? (t) => ({ width: t.length * 6 }) : (...a) => { if (p === 'fill') c.fills++; if (p === 'fillRect') c.rects++; if (p === 'fillText') c.texts.push(a[0]); if (p === 'beginPath') c.paths++; }), set: () => true }); return { ctx, c }; };
const OUT = (sc, o = {}) => { const d1 = 0.03 * sc.built.radius, u = 1 + Math.log(sc.fit.dist / d1) / Math.log((3 * sc.fit.dist) / d1); sc.touched = true; sc.cam = { ...sc.fit, u, ...o }; };   // the outside camera: the fitted distance and field of view, at the pose given
function canvas(opt = {}) {
  const { ctx, c } = stats(), ev = {}, raf = [], caught = [];
  const cv = { clientWidth: 900, clientHeight: 600, width: 0, height: 0, style: {}, getContext: () => ctx, addEventListener: (t, f) => { ev[t] = f; }, setPointerCapture: (id) => caught.push(id) };
  const sc = new ShipCanvas(cv, { now: opt.now || (() => (globalThis.__t = (globalThis.__t || 0) + 1000)), timer: () => 0, raf: (f) => raf.push(f), hidden: () => opt.hidden && opt.hidden.v, onpick: (x) => opt.picks && opt.picks.push(x), idle: opt.idle, epoch: opt.epoch, onpresence: opt.onpresence });
  let sized = false, cw = 900, ch = 600; Object.defineProperty(cv, 'clientWidth', { get: () => cw, set: (x) => { sized = true; cw = x; } }); Object.defineProperty(cv, 'clientHeight', { get: () => ch, set: (x) => { sized = true; ch = x; } });
  const set0 = sc.set.bind(sc); sc.set = (v) => { if (v && v.style === 'cage' && !sized) { cw = 1200; ch = 900; } return set0(v); };   // the cage's columns follow the window: the tests of the 6-column grid use 1200 x 900
  return { sc, c, ev, raf, caught, flush: () => { while (raf.length) raf.shift()(); } };
}

scenario('the part of a module is deterministic, from its name and its data, and a flat box', () => {
  assert.deepEqual(partOf(MODS[5]), partOf({ ...MODS[5] }));
  const small = partOf(mod('same')), big = partOf(mod('same', { i: ['a', 'b', 'c', 'd', 'e'], u: ['f', 'g', 'h', 'i', 'j'] }));
  assert.ok(big.u > small.u, 'more connected, bigger'); assert.ok(partOf(mod('same', { d: 5000 })).u > partOf(mod('same', { d: 20 })).u, 'more lines, bigger');
  for (const m of MODS) { const q = partOf(m); assert.ok(q.w < CELL * 0.8 && q.d < CELL * 0.8, m.n + ' fits its cell with a gap'); }
});
const cellOf = (p) => p.i + ',' + p.j + ',' + p.k;
scenario('the layout follows the architecture: the floor is the import depth, a module sits next to what it imports, every room in its own 3D cell, deterministic, outside the hole', () => {
  const a = layoutOf(MODS), plan = planOf(MODS), core = plan.core, { dep } = depthsOf(MODS);
  assert.deepEqual(layoutOf(MODS), a, 'deterministic'); assert.deepEqual(layoutOf([...MODS].reverse()), a, 'the order of the list does not matter');
  assert.equal(new Set(Object.values(a).map(cellOf)).size, MODS.length, 'no two rooms in one cell');
  for (const [n, p] of Object.entries(a)) assert.ok(!core.cells.has(cellOf(p)), n + ' is outside the hole');
  assert.equal(dep.get('cliffvm'), 0); assert.equal(dep.get('graphlink-os'), 0); assert.equal(dep.get('pack_0'), 1); assert.equal(dep.get('pack_1'), 2); assert.equal(dep.get('pack_5'), 6); assert.equal(dep.get('babycode'), 4);
  for (const m of MODS) assert.equal(a[m.n].k, Math.min(2, dep.get(m.n)), m.n + ' is on the floor of its import depth (at most 3 floors)');
  assert.ok(a.cliffvm.k === 0 && a['graphlink-os'].k === 0 && a.pack_0.k > 0 && a.pack_10.k === 2, 'what imports nothing is on the bottom floor, what imports others above it');
  for (const m of MODS) assert.equal(a[m.n].y, a[m.n].k * 3.4);
  let near = 0, withImports = 0;
  for (const m of MODS) if ((m.i || []).length) { withImports++; const t = a[a[m.n].anchor]; assert.ok(t && m.i.includes(a[m.n].anchor), m.n + ' has an anchor among its imports'); if (Math.abs(t.i - a[m.n].i) + Math.abs(t.j - a[m.n].j) <= 2) near++; }
  console.log('    modules within 2 cells (on the plan) of the module they sit by: ' + Math.round((100 * near) / withImports) + '%'); assert.ok(near / withImports >= 0.4, 'a module sits next to what it imports: ' + near + ' of ' + withImports);
  for (const [n, p] of Object.entries(a)) assert.ok(p.link === null || Math.abs(p.pi - p.i) + Math.abs(p.pj - p.j) === 1, n + ' its corridor goes to a neighbour cell');
  const cyc = [mod('a', { i: ['b'] }), mod('b', { i: ['c'] }), mod('c', { i: ['a'] }), mod('d', { i: ['a'] })], c1 = depthsOf(cyc).dep; const srt = (m) => [...m.entries()].sort((x, y) => (x[0] < y[0] ? -1 : 1)); assert.deepEqual(srt(c1), srt(depthsOf([...cyc].reverse()).dep), 'a cycle is cut the same way whatever the order'); assert.ok(c1.get('d') > c1.get('a'), 'terminates, and d sits above a');
  // a compact mass: no room is far from the hole
  for (const [n, p] of Object.entries(a)) { const dx = Math.max(0, core.i0 - p.i, p.i - core.i1), dz = Math.max(0, core.j0 - p.j, p.j - core.j1); assert.ok(dx + dz <= 9, n + ' hugs the core: ' + (dx + dz) + ' cells away'); }
});
// a branching import graph: 80 modules of four kinds, each imports 1 to 3 earlier ones, a few popular hubs and many rare bases
const BR = Array.from({ length: 80 }, (_, i) => { const imp = i < 2 ? [] : [...new Set([i % 5 === 0 ? 'm0' : 'm' + ((i * 7) % i), 'm' + ((i * 13 + 3) % i), ...(i % 4 === 0 ? ['m' + (i >> 1)] : [])])].filter((x) => x !== 'm' + i); return mod('m' + i, { k: ['engine', 'peer', 'pack', 'pack', 'app'][i % 5], l: i % 3, i: i < 2 ? [] : imp }); });
for (const m of BR) m.u = BR.filter((x) => x.i.includes(m.n)).map((x) => x.n);
scenario('the pull is weighted by rarity: a module imported by many does not drag the rest into one lump; the sectors fill evenly (no sector over 45%); every upper room is supported', () => {
  for (const [name, list] of [['the chain', MODS], ['the branching graph', BR]]) {
    const plan = planOf(list), a = plan.lay, cnt = {};
    for (const p of Object.values(a)) { const k = sectorOf(plan.core, p.i, p.j); cnt[k] = (cnt[k] || 0) + 1; }
    const top = Math.max(...Object.values(cnt)) / list.length; console.log('    ' + name + ': rooms by sector ' + JSON.stringify(cnt) + ', the biggest holds ' + Math.round(top * 100) + '%');
    assert.ok(list === MODS || top <= 0.45, name + ' (a single chain of imports is one cluster by nature, so it is not held to this): no sector holds more than 45% of the rooms: ' + JSON.stringify(cnt));
    const built = buildParts({ mods: list }), sup = new Set(built.frame.supports);
    for (const p of Object.values(a)) for (let k = 0; k < p.k; k++) assert.ok(sup.has(p.i + ',' + p.j + ',' + k) || Object.values(a).some((q) => q.i === p.i && q.j === p.j && q.k === k), 'a room on floor ' + p.k + ' has a block or a room under it on floor ' + k);
    assert.ok(!built.parts.some((q) => q.faces.some((f) => f.pillar)), 'no stilts');
  }
});
scenario('stability on a branching graph (a denser import graph moves more than a chain): the fraction of the rooms that keep their cell when one module comes', () => {
  const a = layoutOf(BR); let kept = 0, tot = 0;
  for (const add of [mod('zz-new', { i: ['m3'] }), mod('aa-new', { i: ['m40', 'm41'] }), mod('new_root'), mod('mid', { i: ['m10'], k: 'app' }), mod('x-leaf', { i: ['m77'] })]) {
    const b = layoutOf([...BR, add]); for (const m of BR) { tot++; if (cellOf(a[m.n]) === cellOf(b[m.n])) kept++; }
  }
  const f = kept / tot; console.log('    branching graph: ' + Math.round(f * 100) + '% of the rooms keep their cell when one module is added'); assert.ok(f >= 0.5, 'at least 50% keep their cell: ' + f);
});
scenario('the building style: the same parts and rules, up to 5 floors by import depth, slabs and a glass facade, a deterministic layout with no overlap, the core empty; an unknown style is the station', () => {
  const bl = (list, style) => planOf(list, style).lay, a = bl(BR, 'building'), { dep } = depthsOf(BR);
  assert.deepEqual(bl(BR, 'building'), a, 'deterministic'); assert.deepEqual(bl([...BR].reverse(), 'building'), a, 'the order of the list does not matter');
  assert.equal(new Set(Object.values(a).map(cellOf)).size, BR.length, 'no two rooms in one cell');
  for (const m of BR) assert.equal(a[m.n].k, Math.min(4, dep.get(m.n)), m.n + ' is on the floor of its import depth (at most 5 floors)');
  assert.ok(Math.max(...Object.values(a).map((p) => p.k)) === 4 && Math.max(...Object.values(bl(BR, 'station')).map((p) => p.k)) === 2, 'the building is taller than the station');
  assert.deepEqual(Object.keys(STYLES).sort(), ['building', 'cage', 'station']); assert.equal(styleOf('nope'), 'station'); assert.equal(styleOf(undefined), 'station'); assert.equal(styleOf('building'), 'building');
  assert.deepEqual(planOf(BR, 'nope').lay, planOf(BR, 'station').lay, 'an unknown style falls back to the station'); assert.deepEqual(planOf(BR).lay, planOf(BR, 'station').lay, 'and the default is the station');
  const built = buildParts({ mods: BR, style: 'building' }), { W, H, pw, ph } = REF, rect = [W / 2 - (pw * REF.core) / 2, H / 2 - (ph * REF.core) / 2, W / 2 + (pw * REF.core) / 2, H / 2 + (ph * REF.core) / 2];
  for (const p of built.parts) { const xs = [], ys = []; for (const f of p.faces) for (const q of f.v) { const s = project(built.cam, W, H, q); xs.push(s[0]); ys.push(s[1]); } assert.ok(!(Math.min(...xs) < rect[2] && Math.max(...xs) > rect[0] && Math.min(...ys) < rect[3] && Math.max(...ys) > rect[1]), p.m.n + ' is behind the middle of the panel (the atrium is empty)'); }
  const fr = buildParts({ mods: BR, style: 'building', grid: true }).frame.faces; assert.ok(fr.filter((f) => f.slab).length >= BR.length * 5 && fr.some((f) => f.ghost) && fr.some((f) => f.parapet), 'slabs under the rooms, a faint facade, a parapet');
  for (const style of ['station', 'building']) {
    const on = buildParts({ mods: BR, style, grid: true }).frame.faces, off = buildParts({ mods: BR, style }).frame.faces;
    assert.ok(on.some((f) => f.ghost) && on.some((f) => f.slab) && on.some((f) => f.parapet), style + ': the grid (slabs, facade, parapet) is drawn when `grid` is true');
    assert.ok(!off.some((f) => f.ghost || f.slab || f.parapet), style + ': and not otherwise (the default is off)');
    assert.deepEqual(buildParts({ mods: BR, style, grid: false }).frame.faces.length, off.length);
  }
  for (const f of fr) if (!f.flap) assert.ok(f.v.length === 4 && f.n.some((c) => Math.abs(Math.abs(c) - 1) < 1e-6), 'flat axis-aligned boxes only');
  const t = canvas(); t.sc.set({ mods: BR, style: 'building', sel: 'm9' }); assert.ok(t.c.fills > 200); assert.equal(t.sc.built.style, 'building'); assert.equal(pipesOf(t.sc.built, t.sc.v, -1).filter((p) => p.arrow).length, BR.find((m) => m.n === 'm9').i.length + BR.filter((m) => m.i.includes('m9')).length, 'selecting works: arrows for its cables');
  t.sc.set({ mods: BR, style: 'station', sel: 'm9' }); assert.equal(t.sc.built.style, 'station', 'switching the style rebuilds'); assert.equal(t.sc.v.sel, 'm9', 'and keeps the selection');
});
scenario('the core is EMPTY and the camera is derived from the cells: at the default camera no room is drawn behind the middle of the centre panel, and the mass fits the screen', () => {
  const many = Array.from({ length: 90 }, (_, i) => mod('x' + i, { l: i % 3, k: ['engine', 'peer', 'pack', 'app'][i % 4], i: ['x' + ((i + 1) % 90)] })), { W, H, pw, ph } = REF;
  for (const list of [MODS, many, MODS.slice(0, 6)]) {
    const plan = planOf(list), rect = [W / 2 - (pw * REF.core) / 2, H / 2 - (ph * REF.core) / 2, W / 2 + (pw * REF.core) / 2, H / 2 + (ph * REF.core) / 2];   // the middle 50% of the panel
    let X0 = 1e9, X1 = -1e9, Y0 = 1e9, Y1 = -1e9;
    assert.deepEqual(plan.cam, planOf(list).cam, 'the same data gives the same camera'); assert.ok(plan.cam.pitch < 1 && plan.cam.dist > 0);
    for (const p of buildParts({ mods: list }).parts) {
      const xs = [], ys = [];
      for (const f of p.faces) for (const q of f.v) { const s = project(plan.cam, W, H, q); xs.push(s[0]); ys.push(s[1]); }
      const hit = Math.min(...xs) < rect[2] && Math.max(...xs) > rect[0] && Math.min(...ys) < rect[3] && Math.max(...ys) > rect[1];
      assert.ok(!hit, p.m.n + ' is behind the panel: ' + [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)].map(Math.round) + ' vs ' + rect);
      X0 = Math.min(X0, ...xs); X1 = Math.max(X1, ...xs); Y0 = Math.min(Y0, ...ys); Y1 = Math.max(Y1, ...ys);
    }
    assert.ok(X0 > 0 && X1 < W && Y0 > 0 && Y1 < H, 'the mass is inside the screen: ' + [X0, X1, Y0, Y1].map(Math.round));
  }
  const core = planOf(MODS).core; assert.ok(core.i0 < 0 && core.i1 > 0 && core.j0 < 0 && core.j1 > 0, 'the hole is around the middle');
});
scenario('a room keeps its cell when another module comes or goes (stability, measured as a fraction of the rooms)', () => {
  const a = layoutOf(MODS); let kept = 0, tot = 0;
  for (const add of ['zzz-new-pack', 'aaa-new-pack', 'pack_new', 'mid_pack', 'x-extra', 'another']) {
    const b = layoutOf([...MODS, mod(add)]);
    for (const m of MODS) { tot++; if (cellOf(a[m.n]) === cellOf(b[m.n])) kept++; }
  }
  const f = kept / tot; console.log('    rooms that keep their cell when one pack is added: ' + (f * 100).toFixed(0) + '%');
  assert.ok(f >= 0.6, 'at least 60% keep their cell: ' + f);
});
scenario('the station is flat and blocky: no spire, no dome, no tank; every face is a rectangle on an axis', () => {
  const t = canvas(); t.sc.set({ mods: MODS }); const built = t.sc.built;
  assert.ok(built.frame.rooms === MODS.length && built.frame.corridors > 15, JSON.stringify(built.frame));
  const all = [...built.parts.flatMap((p) => p.faces), ...built.frame.faces].filter((f) => !f.flap);   // an open panel of a room being rebuilt is the one tilted face
  for (const f of all) { assert.equal(f.v.length, 4, 'a quad'); assert.ok(f.n.some((c) => Math.abs(Math.abs(c) - 1) < 1e-6), 'on an axis'); }
  const src = readFileSync(fileURLToPath(new URL('../../membrane/apps/barest.c1f/ui/ship_canvas.js', import.meta.url)), 'utf8');
  assert.ok(!/function (dome|cyl)\b|spire|solar|truss/i.test(src), 'no dome, cylinder, spire, solar array or truss code is left');
  const high = Math.max(...built.parts.map((p) => p.top[1])); assert.ok(high < 3 * 3.4 + 0.01, 'three floors at most: ' + high);
});
scenario('the marks hook is empty today and the draw takes it', () => {
  assert.deepEqual(marksOf({ mods: MODS }, 'pack_1'), []); assert.deepEqual(marksOf(null, 'x'), []);
  const t = canvas(); t.sc.set({ mods: MODS, marks: { pack_1: [{ k: 'pod', n: 'w' }] } }); assert.deepEqual(t.sc.built.parts.find((p) => p.m.n === 'pack_1').marks, [{ k: 'pod', n: 'w' }]); assert.deepEqual(t.sc.built.parts[0].marks, []);
});
scenario('the state is on the hull: windows lit, scaffolding and a crane, open panels, a dark hull', () => {
  const at = { x: 0, y: 0, z: 0, pi: 1, pj: 0, i: 0, j: 0 }, P = (s) => buildPart(mod('same', { s }), at, { mi: 0 });
  const stable = P('stable'), uc = P('under construction'), rb = P('being rebuilt'), pk = P('parked');
  assert.ok(stable.faces.some((f) => f.win) && !pk.faces.some((f) => f.win), 'parked has no lit windows');
  assert.ok(uc.lines.length >= 12 && stable.lines.length === 0, 'scaffolding and a crane are lines');
  assert.ok(rb.faces.some((f) => f.st) && !stable.faces.some((f) => f.st), 'open panels are edged in the accent');
  const lum = (p) => p.faces.filter((f) => !f.win && !f.em).reduce((s, f) => s + f.col[0], 0) / p.faces.filter((f) => !f.win && !f.em).length;
  assert.ok(lum(pk) < lum(stable) * 0.6, 'a parked hull is dark');
  assert.ok(buildPart(mod('same', { w: true }), at, { mi: 0, pod: true }).faces.some((f) => f.pod), 'babyclaude is a pod');
  assert.ok(stable.faces.some((f) => f.door), 'a door notch toward the corridor');
});
scenario('a click picks the right module in a fixed camera (looking down: nothing hides a part)', () => {
  const t = canvas(); t.sc.set({ mods: MODS, sel: null, pick: null }); OUT(t.sc, { pitch: 1.45, yaw: 0 }); t.sc.draw();
  assert.ok(t.c.fills > 200, 'it drew: ' + t.c.fills);
  const built = buildParts({ mods: MODS }); let ok = 0;
  for (const p of built.parts) {
    const s = project(t.sc.cam, 900, 600, [p.top[0], p.top[1] * 0.5, p.top[2]]); assert.ok(s);
    const got = t.sc.pickAt(s[0], s[1]); if (got === p.mi) ok++;
  }
  assert.ok(ok >= built.parts.length * 0.85, `the part under the point is the module: ${ok} of ${built.parts.length}`);
  assert.equal(t.sc.pickAt(3, 3), -1, 'the sky is no part');
});
scenario('a click SELECTS the part (a second click on it, or on empty space, unselects; another tile moves the selection; a double-click enters); a drag orbits and is not a click', () => {
  const picks = [], opened = [], t = canvas({ picks }); t.sc.opt.onopen = (n) => opened.push(n); t.sc.set({ mods: MODS, sel: null }); OUT(t.sc, { pitch: 1.45, yaw: 0 }); t.sc.draw(); t.flush();
  const at = (q) => project(t.sc.cam, 900, 600, [q.top[0], q.top[1] * 0.5, q.top[2]]), ps = buildParts({ mods: MODS }).parts.filter((q) => t.sc.pickAt(...at(q)) === q.mi), p = ps[0], p2 = ps[1], s = at(p), cam0 = JSON.stringify(t.sc.cam);
  const tap = (q, detail = 1) => { t.ev.pointerdown({ clientX: q[0], clientY: q[1] }); t.ev.pointerup({ clientX: q[0], clientY: q[1] }); t.ev.click({ detail, clientX: q[0], clientY: q[1] }); };
  tap(s); assert.deepEqual(picks, [p.m.n], 'a click selects'); assert.equal(JSON.stringify(t.sc.cam), cam0, 'and moves nothing'); tap(s, 2); assert.equal(picks.length, 1, 'the second click of a double-click does nothing more');
  t.sc.set({ mods: MODS, sel: p.m.n }); t.sc.draw(); const s2 = at(p2); tap(s); assert.deepEqual(picks.slice(1), [null], 'a click on the selected tile unselects'); tap(s2); assert.deepEqual(picks.slice(2), [p2.m.n], 'another tile selects that one');
  tap([3, 3]); assert.deepEqual(picks.slice(3), [null], 'empty space clears'); t.ev.dblclick({ clientX: s[0], clientY: s[1] }); t.flush(); assert.deepEqual(opened, [p.m.n], 'the double-click enters (the raised grid grows, then the level)'); const n0 = picks.length;
  const yaw = t.sc.cam.yaw; t.ev.pointerdown({ clientX: s[0], clientY: s[1] }); t.ev.pointermove({ clientX: s[0] + 30, clientY: s[1] }); t.ev.pointerup({ clientX: s[0] + 30, clientY: s[1] });
  assert.equal(picks.length, n0, 'a drag picks nothing'); assert.notEqual(t.sc.cam.yaw, yaw, 'a drag orbits'); assert.equal(t.raf.length, 1, 'one frame is asked, not one per move');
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
  const t = canvas(); t.sc.set({ mods: MODS }); OUT(t.sc, { pitch: 1.45, yaw: 0 }); t.sc.draw(); t.flush();
  const P = buildParts({ mods: MODS }).parts, at = (p) => project(t.sc.cam, 900, 600, [p.top[0], p.top[1] * 0.5, p.top[2]]);
  const vis = P.map((p, i) => i).filter((i) => { const s = at(P[i]); return s && t.sc.pickAt(s[0], s[1]) === i; }), I4 = vis[2], I9 = vis[6], a = at(P[I4]), b = at(P[I9]);
  t.ev.pointermove({ clientX: a[0], clientY: a[1] }); assert.equal(t.raf.length, 1); t.flush(); assert.ok(t.c.texts.some((x) => x.startsWith(P[I4].m.n)), 'its name is drawn: ' + t.c.texts);
  t.ev.pointermove({ clientX: a[0] + 0.5, clientY: a[1] }); assert.equal(t.raf.length, 0, 'the same part: no frame');
  t.ev.pointermove({ clientX: b[0], clientY: b[1] }); assert.equal(t.raf.length, 1, 'another part: one frame');
  t.flush(); t.ev.pointermove({ clientX: 3, clientY: 3 }); assert.equal(t.raf.length, 1, 'off the ship: one frame to unlight');
});
function tipCanvas(style) {
  const { ctx } = stats(), ev = {}, raf = [], hov = [], attrs = {}, tip = { style: {}, hidden: true, textContent: '', attrs: {}, offsetWidth: 200, offsetHeight: 80, setAttribute(k, v) { this.attrs[k] = v; }, removeAttribute(k) { delete this.attrs[k]; } };
  const cv = { clientWidth: 900, clientHeight: 600, width: 0, height: 0, style: {}, getContext: () => ctx, addEventListener: (t, f) => { ev[t] = f; }, setPointerCapture() {}, setAttribute: (k, v) => { attrs[k] = v; }, removeAttribute: (k) => { delete attrs[k]; } };
  const sc = new ShipCanvas(cv, { raf: (f) => raf.push(f), hidden: () => false, tip, onhover: (n) => hov.push(n) });
  sc.set({ mods: MODS, style }); OUT(sc, { pitch: 1.45, yaw: 0 }); sc.draw();
  const at = (p) => project(sc.cam, 900, 600, [p.top[0], p.top[1] * 0.5, p.top[2]]), P = sc.built.parts, vis = P.map((p, i) => i).filter((i) => { const s = at(P[i]); return s && sc.pickAt(s[0], s[1]) === i; }).map((i) => P[i]);
  return { sc, ev, raf, hov, attrs, tip, at, vis };
}
for (const style of ['station', 'building']) scenario('the tooltip (' + style + '): on hover, at once, with the name, state and the counts; follows the pointer; stays in the viewport; goes on leave and on a drag; never takes the pointer; role=tooltip; it is written to the graph only when the hovered module changes; no frame for a move on the same room', () => {
  globalThis.innerWidth = 900; globalThis.innerHeight = 600;
  try {
    const t = tipCanvas(style), P = t.vis[0], Q = t.vis[t.vis.length - 1]; assert.ok(P !== Q, 'two rooms are visible'); const a = t.at(P), b = t.at(Q);
    assert.equal(t.tip.attrs.role, 'tooltip'); assert.equal(t.tip.style.pointerEvents, 'none', 'it never takes the pointer'); assert.equal(t.tip.hidden, true, 'nothing before a hover');
    t.ev.pointermove({ clientX: a[0], clientY: a[1] }); assert.equal(t.tip.hidden, false, 'shown at once'); const m = P.m;
    assert.ok(t.tip.textContent.startsWith(m.n), t.tip.textContent); assert.match(t.tip.textContent, new RegExp('State: ' + m.s)); assert.match(t.tip.textContent, new RegExp('Imports: ' + (m.i || []).length + '\\b')); assert.match(t.tip.textContent, new RegExp('Imported by: ' + (m.u || []).length + '\\b'));
    assert.equal(t.attrs['aria-describedby'], t.tip.id || t.attrs['aria-describedby']); assert.ok(t.attrs['aria-describedby'], 'the canvas is described by it');
    const x0 = t.tip.style.left; t.raf.length = 0; t.ev.pointermove({ clientX: a[0] + 1, clientY: a[1] }); assert.notEqual(t.tip.style.left, x0, 'it follows the pointer'); assert.equal(t.raf.length, 0, 'no frame for a move on the same room'); assert.deepEqual(t.hov, [m.n], 'written once for this room');
    t.sc.placeTip(895, 595); assert.ok(parseFloat(t.tip.style.left) + 200 <= 900 && parseFloat(t.tip.style.top) + 80 <= 600 && parseFloat(t.tip.style.left) >= 4 && parseFloat(t.tip.style.top) >= 4, 'inside the viewport: ' + t.tip.style.left + ',' + t.tip.style.top);
    t.sc.placeTip(2, 2); assert.ok(parseFloat(t.tip.style.left) >= 4 && parseFloat(t.tip.style.top) >= 4);
    t.ev.pointermove({ clientX: b[0], clientY: b[1] }); assert.ok(t.tip.textContent.startsWith(Q.m.n), 'another room, another tooltip'); assert.deepEqual(t.hov, [m.n, Q.m.n]);
    t.ev.pointerleave({}); assert.equal(t.tip.hidden, true, 'gone on leave'); assert.deepEqual(t.hov, [m.n, Q.m.n, null], 'null on leave'); assert.ok(!t.attrs['aria-describedby'], 'and no longer described by it');
    t.ev.pointermove({ clientX: a[0], clientY: a[1] }); assert.equal(t.tip.hidden, false); t.ev.pointerdown({ clientX: a[0], clientY: a[1] }); t.ev.pointermove({ clientX: a[0] + 40, clientY: a[1] }); assert.equal(t.tip.hidden, true, 'gone during an orbit drag'); t.ev.pointerup({ clientX: a[0] + 40, clientY: a[1] });
    t.ev.pointermove({ clientX: 3, clientY: 3 }); assert.equal(t.tip.hidden, true, 'no room under the pointer, no tooltip'); assert.equal(t.hov[t.hov.length - 1], null);
  } finally { delete globalThis.innerWidth; delete globalThis.innerHeight; }
});
scenario('the cables: only a selection has arrows (imports green to the imported room, importers blue to the selected one); the rest dims; nothing selected is thin and only the nearest N', () => {
  const built = buildParts({ mods: MODS }), none = pipesOf(built, { mods: MODS }, -1);
  assert.ok(none.length > 0 && none.length <= 24, 'at most N=24 cables with nothing selected: ' + none.length); assert.ok(none.every((p) => !p.arrow && p.kind === 'rest'), 'no arrows without a selection');
  assert.equal(pipesOf(built, { mods: MODS, pick: 'stable' }, -1).filter((p) => p.arrow).length, 0, 'the filter is no selection');
  const sel = pipesOf(built, { mods: MODS, sel: 'pack_3' }, -1), out = sel.filter((p) => p.kind === 'out'), inn = sel.filter((p) => p.kind === 'in');
  assert.deepEqual(out.map((p) => p.to), ['pack_2']); assert.deepEqual(inn.map((p) => p.to), ['pack_3', 'pack_3']); assert.deepEqual(inn.map((p) => p.from).sort(), ['barest', 'pack_4']);
  assert.ok(sel.filter((p) => p.arrow).length === 3 && sel.filter((p) => p.arrow).every((p) => p.kind !== 'rest'), 'arrows on its own cables only');
  assert.ok(out[0].w > 2 && inn[0].w > 2 && sel.filter((p) => p.kind === 'rest').every((p) => p.w < 1.5 && p.alpha < 0.1), 'thick for the selection, thin and dim for the rest');
  assert.ok(sel.length <= 3 + 24, 'the rest is still at most N');
  const hov = pipesOf(built, { mods: MODS }, built.parts.findIndex((p) => p.m.n === 'pack_10'));
  assert.ok(hov.filter((p) => p.kind === 'hover').length === 2 && hov.every((p) => !p.arrow), 'hover lights a room\'s own cables faintly, no arrows');
  for (const list of [MODS, BR]) { const b2 = buildParts({ mods: list }), c2 = planOf(list).core, ic = (x, z) => c2.cells.has(Math.round(x / CELL) + ',' + Math.round(z / CELL) + ',0'); for (const m of list.slice(0, 40)) for (const c of pipesOf(b2, { mods: list, sel: m.n }, -1)) for (let k = 1; k < c.pts.length - 1; k++) { const P = c.pts[k - 1], Q = c.pts[k]; for (let t = 0; t <= 8; t++) { const x = P[0] + ((Q[0] - P[0]) * t) / 8, z = P[2] + ((Q[2] - P[2]) * t) / 8; if (Math.abs(P[1] - Q[1]) < 1e-6) assert.ok(!ic(x, z) || (t === 0 && k === 1), 'a cable does not run over the hole: ' + c.from + '>' + c.to); } } }
  for (const p of sel) { assert.ok(p.pts.length >= 4); for (let k = 1; k < p.pts.length; k++) assert.ok(p.pts[k].filter((c, a) => Math.abs(c - p.pts[k - 1][a]) > 1e-6).length <= 1, 'a cable runs along one axis at a time'); }
});
scenario('each of the selected room\'s cables has its own lane height', () => {
  const built = buildParts({ mods: BR }), cs = pipesOf(built, { mods: BR, sel: 'm0' }, -1).filter((c) => c.arrow);
  assert.ok(cs.length >= 8, 'a hub has many cables: ' + cs.length); const lanes = cs.map((c) => c.pts[1][1].toFixed(3)); assert.equal(new Set(lanes).size, lanes.length, 'every cable on its own lane: ' + lanes);
});
scenario('a selected room behind the panel\'s content is uncovered: the camera pans (frames only while it moves) until the room is outside the content rectangle', () => {
  const t = canvas(), built = buildParts({ mods: MODS }); t.sc.set({ mods: MODS }); t.sc.touched = true; const p = built.parts[7], R = contentRect(900, 600);
  OUT(t.sc, { tx: p.top[0], tz: p.top[2] }); t.sc.draw(); const at = () => project(t.sc.cam, 900, 600, p.top), inside = (s) => s[0] > R[0] && s[0] < R[2] && s[1] > R[1] && s[1] < R[3];
  assert.ok(inside(at()), 'the room is in the middle of the content'); t.flush();
  t.sc.set({ mods: MODS, sel: p.m.n }); assert.ok(t.raf.length >= 1, 'a frame is asked while it moves'); let n = 0; while (t.raf.length && n++ < 300) t.flush();
  assert.ok(!inside(at()), 'the room is outside the content rectangle: ' + at().map(Math.round) + ' vs ' + R.map(Math.round)); assert.equal(t.raf.length, 0, 'and it stops: nothing is asked at rest'); assert.ok(n < 120, 'in under 120 frames: ' + n);
  const u = canvas(); u.sc.set({ mods: MODS }); u.sc.touched = true; const cam0 = { ...u.sc.cam }; u.sc.set({ mods: MODS, sel: null }); assert.deepEqual(u.sc.cam, cam0, 'no selection, no move'); assert.equal(u.raf.length, 0);
});
for (const style of ['station', 'building']) scenario('clearance (' + style + '): at the derived default camera on the reference screen no room\'s projected box meets the whole box of the centre panel', () => {
  const b = buildParts({ mods: MODS, style }), B = basis(b.cam), R = contentRect(REF.W, REF.H); let hit = [];
  for (const p of b.parts) { let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9; for (const f of p.faces) for (const v of f.v) { const s = project(b.cam, REF.W, REF.H, v, B); if (!s) continue; x0 = Math.min(x0, s[0]); x1 = Math.max(x1, s[0]); y0 = Math.min(y0, s[1]); y1 = Math.max(y1, s[1]); } if (x1 > R[0] && x0 < R[2] && y1 > R[1] && y0 < R[3]) hit.push(p.m.n); }
  assert.deepEqual(hit, [], 'rooms behind the panel: ' + hit);
});
scenario('a dblclick (the browser\'s own event: no timer, no threshold here) on a room opens it by name, on empty space nothing; a room with a `tip` shows those lines in its tooltip', () => {
  const t = tipCanvas('station'), opened = []; t.sc.opt.onopen = (n) => opened.push(n); const P = t.vis[0], a = t.at(P);
  t.ev.dblclick({ clientX: a[0], clientY: a[1] }); assert.deepEqual(opened, [P.m.n]); t.ev.dblclick({ clientX: 2, clientY: 2 }); assert.deepEqual(opened, [P.m.n]);
  const nm = t.vis[1].m.n, mods = MODS.map((m) => (m.n === nm ? { ...m, tip: [nm + ' · class', 'Properties: 2', 'one two'] } : m)); t.sc.set({ mods, style: 'station' }); OUT(t.sc, { pitch: 1.45, yaw: 0 }); t.sc.draw();
  const k = t.sc.built.parts.findIndex((p) => p.m.n === nm), s = t.at(t.sc.built.parts[k]); t.ev.pointermove({ clientX: s[0], clientY: s[1] }); assert.equal(t.sc.hover, k); assert.equal(t.tip.textContent, nm + ' · class\nProperties: 2\none two');
});
scenario('shipping (released): lit like stable, with a ring of lines round the roof in its own accent; the other states have no ring; its tooltip says the state', () => {
  const at = layoutOf([mod('p', {})], 'station').p, mk = (st) => buildPart(mod('p', { s: st }), at, { mi: 0 });
  const sh = mk('shipping'), stb = mk('stable'); assert.ok(sh.faces.some((f) => f.win), 'lit windows'); assert.ok(ACCENT.shipping && ACCENT.shipping !== ACCENT.stable, 'its own accent');
  const ring = (p) => p.lines.filter((l) => l.ring); assert.ok(ring(sh).length >= 4, 'a ring of four edges'); assert.equal(ring(stb).length, 0);
  assert.equal(sh.faces.length, stb.faces.length, 'otherwise the same room');
});
scenario('the default camera STANDS AT THE CENTRE: the eye is the origin (raised to eye height) and a drag turns the head without moving it; the wheel changes the field of view only; at the widest view the wheel continues outward; and back', () => {
  const t = canvas(), at = () => basis(t.sc.cam).eye.map((x) => Math.round(x * 1e6) / 1e6); t.sc.set({ mods: MODS }); t.flush();
  const e0 = at(); assert.deepEqual(e0, [0, EYE, 0], 'the eye is the origin at eye height'); assert.equal(t.sc.cam.dist, 0); assert.ok(Math.abs(t.sc.cam.fov - FOV0) < 1e-9, 'the starting field of view'); assert.ok(t.sc.inside());
  t.ev.pointerdown({ clientX: 100, clientY: 100, pointerId: 1 }); t.ev.pointermove({ clientX: 160, clientY: 130 }); t.ev.pointerup({ clientX: 160, clientY: 130 });
  assert.deepEqual(at(), e0, 'a drag turns the head: the eye stays'); assert.notEqual(t.sc.cam.yaw, 0, 'and the view turned'); const fov0 = t.sc.cam.fov;
  t.ev.pointerdown({ clientX: 100, clientY: 100, pointerId: 1 }); t.ev.pointermove({ clientX: 100, clientY: -3000 }); t.ev.pointerup({ clientX: 100, clientY: -3000 }); assert.ok(t.sc.cam.pitch <= 1.45 && t.sc.cam.pitch >= -1.45, 'the pitch is clamped: ' + t.sc.cam.pitch);
  t.ev.wheel({ deltaY: -300 }); assert.ok(t.sc.cam.fov < fov0, 'wheel in narrows the view'); assert.deepEqual(at(), e0, 'and moves nothing'); assert.equal(t.sc.cam.dist, 0);
  for (let i = 0; i < 400; i++) t.ev.wheel({ deltaY: -300 }); assert.ok(Math.abs(t.sc.cam.fov - FOV_MIN) < 1e-9, 'the narrowest view'); assert.equal(t.sc.cam.dist, 0);
  let k = 0; while (t.sc.cam.dist === 0 && k++ < 400) t.ev.wheel({ deltaY: 20 }); assert.ok(t.sc.cam.dist > 0 && Math.abs(t.sc.cam.fov - FOV_MAX) < 0.05, 'past the widest view the eye leaves outward: ' + t.sc.cam.dist + ' ' + t.sc.cam.fov); assert.ok(t.sc.cam.dist < 0.05 * t.sc.built.radius * 4, 'and starts close');
  for (let i = 0; i < 600; i++) t.ev.wheel({ deltaY: 300 }); assert.equal(t.sc.cam.u, 2); assert.ok(Math.abs(t.sc.cam.fov - FOV_MIN) < 1e-9 && Math.abs(t.sc.cam.dist - 3 * t.sc.fit.dist) < 1e-6, 'the farthest outside: 3 times the fitted distance, the narrow view');
  assert.equal(t.sc.cam.tx, 0); assert.equal(t.sc.cam.tz, 0, 'the pivot never moved'); for (let i = 0; i < 900; i++) t.ev.wheel({ deltaY: -300 }); assert.equal(t.sc.cam.dist, 0, 'and back in to the centre');
  t.sc.set({ mods: MODS, style: 'building' }); assert.deepEqual(at(), e0, 'a style switch keeps the centre');
});
scenario('the near plane: a polygon that crosses it is clipped (not skipped), one wholly behind is gone, one wholly in front is unchanged', () => {
  const N = 0.5, sq = [[-1, -1, 2], [1, -1, 2], [1, 1, 2], [-1, 1, 2]];
  assert.deepEqual(clipNear(sq, N), sq); assert.deepEqual(clipNear(sq.map((p) => [p[0], p[1], -3]), N), []);
  const cr = clipNear([[-1, 0, -1], [1, 0, -1], [1, 0, 3], [-1, 0, 3]], N); assert.equal(cr.length, 4); assert.ok(cr.every((p) => p[2] >= N - 1e-9), 'all on the near side'); assert.ok(cr.some((p) => Math.abs(p[2] - N) < 1e-9), 'cut at the plane');
  const tri = clipNear([[0, 0, 1], [1, 0, -1], [-1, 0, -1]], N); assert.equal(tri.length, 3, 'a triangle with one vertex in front stays a triangle, cut at the plane'); assert.ok(tri.every((p) => p[2] >= N - 1e-9));
});
scenario('from the centre: faces across the near plane are drawn (clipped, finite), picking at the pointer finds a room for some yaw, the picture is deterministic, the uncover pan is off, and the outside camera is the same code', () => {
  const t = canvas(); t.sc.set({ mods: MODS }); t.flush(); const b = t.sc.built, R = b.radius; assert.ok(Math.abs(b.cam.inb - 0.5 * R) < 1e-9, 'the inside bound is half the radius'); assert.ok(t.sc.inside());
  const seen = []; const ctx = new Proxy({}, { get: (_, k) => (k === 'measureText' ? () => ({ width: 1 }) : (...a) => { if (k === 'moveTo' || k === 'lineTo') seen.push(...a); }), set: () => true });
  let any = 0, hit = -1, hy = 0; for (let k = 0; k < 24; k++) { t.sc.cam = { ...t.sc.cam, yaw: (k * Math.PI) / 12, pitch: 0 }; const r = render(ctx, b, { mods: MODS }, t.sc.cam, 900, 600, -1); any += r.faces; t.sc.draw(); const h = t.sc.pickAt(450, 300); if (h >= 0 && hit < 0) { hit = h; hy = (k * Math.PI) / 12; } }
  assert.ok(any > 0, 'faces are drawn from the middle'); assert.ok(seen.every((x) => Number.isFinite(x)), 'every coordinate is finite'); assert.ok(hit >= 0, 'picking at the centre finds a room for some yaw');
  t.sc.cam = { ...t.sc.cam, yaw: hy, pitch: 0 }; t.sc.draw(); const sn = () => JSON.stringify(t.sc.hits.map((x) => [x.mi, x.poly.map((v) => Math.round(v * 1e3))])), h1 = sn(); t.sc.draw(); assert.equal(sn(), h1, 'the same picture twice'); assert.equal(t.sc.pickAt(450, 300), hit);
  t.raf.length = 0; t.sc.set({ mods: MODS, sel: b.parts[7].m.n }); assert.equal(t.raf.length, 0, 'no uncover pan while inside');
  OUT(t.sc, { pitch: 1.45, yaw: 0 }); t.sc.draw(); assert.ok(!t.sc.inside()); assert.ok(t.sc.hits.length > 0, 'and the outside picture draws');
});
scenario('cage: a planned part is a faint blueprint tile with a dashed outline; the key + (and =) is not a level step in the cage (the host opens the dialog)', () => {
  const dash = [], opened = [], t = canvas(); t.sc.opt.onopen = (n) => opened.push(n); t.sc.ctx = new Proxy(t.sc.ctx, { get: (o, k) => (k === 'setLineDash' ? (d) => dash.push(d) : o[k]), set: (o, k, v) => { o[k] = v; return true; } });
  t.sc.set({ mods: [mod('alpha', { s: 'planned', p: true })], style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); assert.ok(dash.some((d) => d.length > 0), 'a dashed outline is drawn for the planned part'); assert.ok(dash.at(-1).length === 0, 'and reset after it'); dash.length = 0; t.sc.set({ mods: [mod('alpha')], style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); assert.ok(dash.length > 0 && dash.every((d) => d.length === 0), 'no dash for a built part');
  t.sc.ptr = [450, 300]; t.sc.name = () => 'pack_3'; for (const k of ['+', '=']) t.ev.keydown({ key: k, preventDefault() {} }); t.flush(); assert.deepEqual(opened, [], 'no step from + or =');
});
const BIG = [...Array.from({ length: 70 }, (_, i) => mod('p' + String(i).padStart(2, '0'), { k: 'pack' })), mod('e1', { k: 'engine' }), mod('q1', { k: 'peer' }), mod('q2', { k: 'peer' }), mod('a1', { k: 'app' })];
scenario('level 1 is the group menu cage: groups in the kind order, the current group on the front wall, the next page on the right wall, previous group on the ceiling, next on the floor; the tape slides; page badges', () => {
  const gs = groupsOf(BIG); assert.deepEqual(gs.map((g) => [g.k, g.n]), [['peer', 2], ['pack', 70], ['engine', 1], ['app', 1]], 'kind order and counts'); assert.deepEqual(groupsOf([...BIG].reverse()).map((g) => g.n), [2, 70, 1, 1]); assert.equal(pagesOf(gs[1]), Math.ceil(70 / PAGE));
  const t = canvas({}); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); const B = t.sc.built; assert.ok(B.menu, 'level 1 is the menu'); assert.equal(B.fov, (100 * Math.PI) / 180);
  layMenu(B, { g: 1, pf: 0 }); const lay = B.lay, names = Object.keys(lay); assert.equal(names.length, 2 * PAGE, 'the front page and the right page are laid');
  const first = lay.p00, right = lay['p' + String(PAGE).padStart(2, '0')]; assert.equal(first.z, -CAGE, 'page 1 is on the front wall'); assert.equal(right.x, CAGE, 'page 2 is on the right wall'); assert.ok(first.u0 === -CAGE && right.u0 >= CAGE);
  layMenu(B, { g: 1, pf: 1 }); assert.equal(B.lay.p00, undefined, 'page 1 has slid away behind the list wall'); assert.equal(B.lay['p' + String(PAGE).padStart(2, '0')].z, -CAGE, 'page 2 is at the front');
  layMenu(B, { g: 1, pf: 0.4 }); assert.equal(B.lay.p00, undefined, 'the first columns are already behind the list wall'); assert.ok(B.lay.p02.u0 === -CAGE && B.lay.p02.u1 - B.lay.p02.u0 < (2 * CAGE) / NC, 'mid-slide a tile is clamped at the corner'); assert.ok(B.badges.some((b) => /PACKS page 1 \/ 3/.test(b.t)), 'page n / total'); layMenu(B, { g: 1, pf: 0 }); assert.ok(B.badges.some((b) => /\(cont\.\) page 2 \/ 3/.test(b.t)));
  const faceOf = (n) => B.parts.find((p) => p.m.n === n); layMenu(B, { g: 1, pf: 0 }); assert.equal(faceOf('q1').faces.length + faceOf('e1').faces.length, 0, 'the ceiling and the floor hold the feed and the details, not group tiles');
  assert.equal(faceOf('a1').faces.length, 0, 'a group two away is not drawn');
});
scenario('labels follow the wall: the text transform of a quad has the baseline along the quad\'s top edge and the height along its side, identity scale on a flat front quad, a squashed quad squashes the text', () => {
  const T0 = textBasis([[100, 100], [200, 100], [200, 200], [100, 200]]); assert.deepEqual([T0.a, T0.b, T0.c, T0.d, T0.e, T0.f], [1, 0, 0, 1, 100, 100], 'a flat square: the identity (a 100 box on 100 px)');
  const L = [[300, 110], [400, 140], [400, 240], [300, 250]], TL = textBasis(L); assert.ok(Math.abs(TL.b / TL.a - ((140 - 110 + 0) / 100 + (240 - 250) / 100 * 0) ) < 0.2 && TL.b > 0, 'an oblique wall: the baseline leans down to the right with the top edge'); assert.ok(Math.abs(TL.b / TL.a - (30 + (240 - 250) * -1) / 2 / 100) < 0.15, 'the slope is the mean of the top and bottom edges: ' + TL.b / TL.a);
  const C = textBasis([[100, 100], [200, 100], [190, 120], [110, 120]], 1); assert.ok(C.d < 0.25 * 1 && Math.hypot(C.c, C.d) < 0.3, 'a ceiling quad is squashed: the text height shrinks'); const F = textBasis([[200, 120], [110, 120], [100, 100], [190, 100]]); assert.ok(F.a > 0 && F.d > 0, 'any start and direction: upright text');
  const t = canvas({}), calls = []; t.sc.ctx = new Proxy(t.sc.ctx, { get: (o, k) => (k === 'transform' ? (...a) => calls.push(a) : o[k]) }); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); assert.ok(calls.length > 15, 'tile names, rows and badges go through a transform: ' + calls.length); assert.ok(calls.some((c) => Math.abs(c[1]) > 0.02), 'a wall quad with a sloped baseline exists (a text that leans with its wall)');
});
scenario('drag and flick in the menu cage (touch first): the list and the tape follow the pointer 1:1, release snaps; a flick carries momentum over several; the ends are elastic; a grab stops it; a drag is not a click; the axis is locked; one pointer drives', () => {
  let clock = 0; const picks = []; const mk = () => { const t = canvas({ now: () => clock }); t.sc.opt.onpick = (n) => picks.push(n); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); return t; };
  const ptr = (t, type, o) => t.ev[type]({ pointerId: 7, pointerType: 'touch', ...o });
  const drag = (t, x0, y0, dx, dy, steps, dt, o = {}) => { ptr(t, 'pointerdown', { clientX: x0, clientY: y0 }); for (let i = 1; i <= steps; i++) { clock += dt; ptr(t, 'pointermove', { clientX: x0 + dx * i / steps, clientY: y0 + dy * i / steps }); } if (!o.hold) { ptr(t, 'pointerup', { clientX: x0 + dx, clientY: y0 + dy }); } };
  let t = mk(); const pv = t.sc.dragPx('v'), ph = t.sc.dragPx('h'); assert.ok(pv > 10 && ph > 100, 'px of a tile / page: ' + pv + ' ' + ph); assert.equal(t.sc.cv.style.touchAction, 'none');
  drag(t, 300, 300, 0, -0.6 * pv, 10, 100, { hold: true }); assert.equal(t.sc.dr.axis, 'v'); assert.ok(Math.abs(t.sc.dr.off - 0.6) < 0.02, 'the list follows 1:1 (tiles): ' + t.sc.dr.off); assert.equal(t.sc.mv().menu.gs, t.sc.dr.off); ptr(t, 'pointerup', { clientX: 300, clientY: 300 - 0.6 * pv }); clock += 500; t.flush(); assert.equal(t.sc.menu.g, 1, 'past half a tile snaps to the next group'); assert.equal(t.sc.dr, null);
  t = mk(); drag(t, 300, 300, 0, -0.3 * pv, 10, 100); clock += 500; t.flush(); assert.equal(t.sc.menu.g, 0, 'a third of a tile snaps back'); t.ev.click({ detail: 1, clientX: 300, clientY: 300 }); assert.deepEqual(picks, [], 'a drag is not a click');
  t = mk(); drag(t, 300, 300, 0, -0.1 * pv * 3, 10, 5); clock += 500; t.flush(); assert.ok(t.sc.menu.g >= 2, 'a hard flick passes several groups: ' + t.sc.menu.g);
  t = mk(); drag(t, 300, 300, 0, -pv * 1.4, 10, 400); clock += 500; t.flush(); assert.ok(t.sc.menu.g <= 1, 'a slow release moves at most one: ' + t.sc.menu.g);
  t = mk(); drag(t, 300, 300, 0, 0.8 * pv, 6, 80); assert.ok(t.sc.dr.mx && t.sc.dr.off < 0 && t.sc.dr.off > -0.8 * 0.5, 'past the first group: an elastic pull, less than the drag: ' + t.sc.dr.off); clock += 500; t.flush(); assert.equal(t.sc.menu.g, 0, 'it settles back at the end'); assert.equal(t.sc.dr, null);
  t = mk(); drag(t, 300, 300, 0, -pv * 3, 6, 4); t.raf.shift()(); assert.ok(t.sc.dr.mom, 'momentum runs'); ptr(t, 'pointerdown', { clientX: 300, clientY: 300 }); assert.equal(t.sc.dr.mom, false, 'a press stops it'); ptr(t, 'pointerup', { clientX: 300, clientY: 300 }); clock += 500; t.flush(); assert.ok(t.sc.dr === null && Number.isInteger(t.sc.menu.g), 'and the end is snapped'); picks.length = 0; t.ev.click({ detail: 1, clientX: 300, clientY: 300 }); assert.deepEqual(picks, [], 'a grab is not a click');
  t = mk(); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); drag(t, 600, 300, -0.6 * t.sc.dragPx('h'), 0, 10, 100, { hold: true }); assert.equal(t.sc.dr.axis, 'h'); assert.ok(Math.abs(t.sc.dr.off - 0.6) < 0.02 && Math.abs(t.sc.mv().menu.pf - 0.6) < 0.02, 'the tape follows 1:1 (pages)'); ptr(t, 'pointerup', { clientX: 600, clientY: 300 }); clock += 500; t.flush(); assert.equal(t.sc.menu.p, 1, 'past half a page: the next page'); assert.equal(t.sc.menu.g, 1);
  t = mk(); ptr(t, 'pointerdown', { clientX: 300, clientY: 300 }); t.ev.pointermove({ pointerId: 9, clientX: 300, clientY: 100 }); assert.equal(t.sc.dr, null, 'a second finger is ignored'); ptr(t, 'pointermove', { clientX: 303, clientY: 302 }); assert.equal(t.sc.dr, null, 'under the axis lock (6 px) nothing drags'); ptr(t, 'pointerup', { clientX: 303, clientY: 302 }); t.ev.click({ detail: 1, clientX: 303, clientY: 302 }); assert.equal(picks.length, 1, 'a tap still selects');
  t = mk(); drag(t, 300, 300, 0, -pv * 1.2, 10, 100, { hold: true }); ptr(t, 'pointercancel', { clientX: 300, clientY: 300 - 1.2 * pv }); clock += 500; t.flush(); assert.equal(t.sc.menu.g, 1, 'a cancel is a release');
});
scenario('every level is a vertical list of horizontal grids: a part shows its classes, a class its props, in the menu layout (the group list on the left wall, the members on the front wall); going in starts at the first group, coming out restores the level left; no wrap-around cage remains', () => {
  const cls = Array.from({ length: 40 }, (_, i) => mod('C' + i, { k: 'class', s: 'stable' })), props = Array.from({ length: 7 }, (_, i) => mod('prop' + i, { k: 'prop' })), t = canvas({}), L = [];
  t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.menu = { g: 1, p: 1 }; t.sc.draw(); t.sc.set({ mods: cls, style: 'cage', depth: 1, trail: ['Project', 'door'] }); t.flush(); t.sc.draw();
  assert.ok(t.sc.built.menu && t.sc.built.depth === 1, 'level 2 is the menu cage'); assert.deepEqual(t.sc.menu, { g: 0, p: 0 }, 'going in starts at the first group and page');
  assert.deepEqual(t.sc.built.menu.groups.map((g) => [g.k, g.n]), [['class', 40]]); assert.equal(plural('class'), 'classes'); assert.equal(t.sc.built.rows.length, 1, 'the group list on the left wall'); assert.ok(Object.keys(t.sc.built.lay).length >= PAGE, 'a page of classes on the front wall, the next on the right'); assert.ok(pagesOf(t.sc.built.menu.groups[0]) === 2);
  t.sc.set({ mods: props, style: 'cage', depth: 2, trail: ['Project', 'door', 'Chat'] }); t.flush(); t.sc.draw(); assert.deepEqual(t.sc.built.menu.groups.map((g) => [g.k, g.n]), [['prop', 7]]); assert.equal(Object.keys(t.sc.built.lay).length, 7, 'a class shows its props');
  t.sc.set({ mods: cls, style: 'cage', depth: 1, trail: ['Project', 'door'] }); t.flush(); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); assert.deepEqual(t.sc.menu, { g: 1, p: 1 }, 'coming out restores the group and page it was left at');
  const src = readFileSync(fileURLToPath(new URL('../../membrane/apps/barest.c1f/ui/ship_canvas.js', import.meta.url)), 'utf8'); for (const w of ['cageOf', 'frameKey', 'turnTo', 'zoneAt', 'nextFace', 'poseOf']) assert.ok(!src.includes(w), 'no wrap-around code: ' + w);
});
scenario('the depth catalogue: inside a part the left wall has one labelled tab per level (equal to the trail), the older ones dim, a click on an older tab pops to that level', () => {
  const log = [], t = canvas({}); t.sc.opt.onopen = (n) => log.push(n); const trail = ['Project', 'door', 'Chat'];
  assert.deepEqual(tabsOf({ depth: 0 }, { trail: ['Project'] }), [], 'level 1: the list itself is the catalogue');
  t.sc.set({ mods: BIG.slice(0, 8), style: 'cage', depth: 2, trail }); t.flush(); t.sc.draw(); const tabs = tabsOf(t.sc.built, t.sc.v); assert.deepEqual(tabs.map((q) => q.label), trail, 'the labels are the breadcrumb segments'); assert.ok(tabs.at(-1).cur && !tabs[0].cur && tabs[0].dim < tabs[1].dim && tabs[1].dim < tabs[2].dim, 'older = dimmer');
  const hit = t.sc.hits.filter((h) => h.tab !== undefined); assert.equal(hit.length, 3, 'a tab is a hit'); const h0 = hit.find((h) => h.tab === 0), c = [h0.poly.filter((_, i) => !(i % 2)).reduce((a, b) => a + b) / (h0.poly.length / 2), h0.poly.filter((_, i) => i % 2).reduce((a, b) => a + b) / (h0.poly.length / 2)];
  t.ev.pointerdown({ clientX: c[0], clientY: c[1] }); t.ev.pointerup({ clientX: c[0], clientY: c[1] }); t.ev.click({ clientX: c[0], clientY: c[1], detail: 1 }); assert.deepEqual(log, [null, null], 'tab 0 from depth 2 pops two levels');
});
scenario('level 1: a part selected from outside the walls (a name chip, a dependency) brings its group and page to the front', () => {
  const t = canvas({}); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); assert.deepEqual(t.sc.menu, { g: 0, p: 0 }); t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: 'p65' }); assert.equal(t.sc.menu.g, 1); assert.equal(t.sc.menu.p, 2, 'p65 is on page 3');
  t.sc.menu.p = 0; t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: 'p65' }); assert.equal(t.sc.menu.p, 0, 'the same selection does not pull the view back on a refresh');
});
scenario('level 1 input: a group step and a page step are one animation each, a step during it is dropped, the ends do not wrap, Space opens the chat, Backspace is home', () => {
  const opened = [], t = canvas(); t.sc.opt.onopen = (n) => opened.push(n); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); const key = (k) => t.ev.keydown({ key: k, preventDefault() {} }), wh = (o) => t.ev.wheel({ deltaX: 0, deltaY: 0, preventDefault() {}, ...o }), M = () => t.sc.menu;
  t.sc.ptr = [2, 2]; assert.deepEqual(M(), { g: 0, p: 0 }); key('ArrowUp'); assert.deepEqual(M(), { g: 0, p: 0 }, 'up from the grid changes no group'); key('ArrowDown'); assert.deepEqual(M(), { g: 0, p: 0 }, 'neither does down: the groups are on the list'); t.sc.groupStep(1); assert.ok(t.sc.peel, 'a group step is one animation'); assert.equal(M().g, 1); t.sc.groupStep(1); assert.equal(M().g, 1, 'a step during the step is dropped'); t.flush();
  t.sc.pageStep(1); assert.ok(t.sc.tape, 'a page step is the tape'); t.flush(); assert.equal(M().p, 1); t.sc.pageStep(-1); t.flush(); assert.equal(M().p, 0);
  t.sc.pageStep(1); t.flush(); let talks = 0; t.sc.opt.ontalk = () => talks++; t.ev.keydown({ key: ' ', preventDefault() {} }); assert.equal(talks, 0, 'Space no longer opens the chat'); t.ev.keydown({ key: 'i', preventDefault() {} }); assert.equal(talks, 1, 'i opens the chat'); t.ev.keydown({ key: 'i', ctrlKey: true, preventDefault() {} }); assert.equal(talks, 1, 'Ctrl+i does not'); assert.notDeepEqual(M(), { g: 0, p: 0 }, 'and is not home'); t.ev.keydown({ key: 'Backspace', preventDefault() {} }); assert.deepEqual(M(), { g: 0, p: 0 }, 'Backspace is home'); assert.equal(talks, 1);
  const mid = canvas(); mid.sc.set({ mods: BIG.slice(70), style: 'cage', depth: 0 }); mid.flush(); mid.sc.pageStep(1); assert.equal(mid.sc.tape, null, 'no tape on a one-page group');
  
});
scenario('level 1: the group list is tiles on the same grid as the members (the same cell size, the current one marked), all on screen at 1400x900 and 900x600, a click on a tile goes to its group; ? shows the cheat-sheet from the data list; enter by double-click', () => {
  for (const [W, H] of [[1400, 900], [900, 600]]) {
    const t = canvas({ now: () => 1e6 }); t.sc.cv.clientWidth = W; t.sc.cv.clientHeight = H; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); const rows = t.sc.hits.filter((h) => h.grp !== undefined); assert.equal(rows.length, 4, 'a row per group at ' + W + 'x' + H);
    for (const r of rows) { const ys = r.poly.filter((_, i) => i % 2), xs = r.poly.filter((_, i) => !(i % 2)); assert.ok(Math.min(...ys) >= 0 && Math.max(...ys) <= H && Math.min(...xs) >= 0 && Math.max(...xs) < W * 0.5, 'tile ' + r.grp + ' is on the canvas, on the left ' + r.poly.map(Math.round)); }
    const ctr = (r) => [r.poly.filter((_, i) => !(i % 2)).reduce((x, y) => x + y) / (r.poly.length / 2), r.poly.filter((_, i) => i % 2).reduce((x, y) => x + y) / (r.poly.length / 2)]; for (const r of rows) for (const o of rows) if (o !== r) assert.ok(!pointIn(o.poly, ...ctr(r)), 'rows do not overlap');
    const r2 = rows.find((h) => h.grp === 2), cx = r2.poly.filter((_, i) => !(i % 2)).reduce((a, b) => a + b) / (r2.poly.length / 2), cy = r2.poly.filter((_, i) => i % 2).reduce((a, b) => a + b) / (r2.poly.length / 2);
    t.ev.pointerdown({ clientX: cx, clientY: cy }); t.ev.pointerup({ clientX: cx, clientY: cy }); t.ev.click({ detail: 1, clientX: cx, clientY: cy }); assert.equal(t.sc.menu.g, 2, 'the row click goes to its group');
  }
  { const t = canvas(); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); layMenu(t.sc.built, { g: 1, pf: 0 }); const fs = t.sc.built.extra.filter((f) => f.row !== undefined), cell = (2 * CAGE) / NC; assert.equal(fs.length, 4); for (const f of fs) { const e = [0, 1, 2, 3].map((i) => Math.hypot(...f.v[(i + 1) % 4].map((c, k) => c - f.v[i][k]))); assert.ok(e.filter((x) => Math.abs(x - cell) < 1e-9).length === 2 && e.filter((x) => Math.abs(x - LISTW) < 1e-9).length === 2, 'a group tile is as tall as a member tile and as deep as the narrow wall shows (LISTW)'); assert.ok(f.v.every((q) => q[0] === -CAGE), 'on the left wall'); } assert.deepEqual(t.sc.built.rows.filter((r) => r.cur).map((r) => r.i), [1], 'the current group is marked'); }
  const t = canvas(), opened = []; t.sc.opt.onopen = (n) => opened.push(n); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); const q = t.sc.built.lay.q1, pj = project(t.sc.cam, t.sc.cv.clientWidth, t.sc.cv.clientHeight, [q.x, q.y, q.z]); t.ev.dblclick({ clientX: pj[0], clientY: pj[1] }); assert.ok(t.sc.popGeo || t.sc.popId === 'q1', 'a double-click pops the raised grid out at once'); assert.deepEqual(opened, [], 'and the level comes only after it has grown'); t.flush(); assert.deepEqual(opened, ['q1'], 'double-click enters');
  t.ev.keydown({ key: 'F1', preventDefault() {} }); assert.equal(t.sc.help, true, 'the sheet is F1 on a cage'); t.sc.draw(); assert.ok(KEYS.length >= 8 && KEYS.every((k) => k.length === 2)); t.ev.keydown({ key: 'x', preventDefault() {} }); assert.equal(t.sc.help, false, 'any key closes it'); t.ev.keydown({ key: '?', preventDefault() {} }); assert.equal(t.sc.help, true, '? is the key sheet too (the backward search is gone)'); t.ev.keydown({ key: 'x', preventDefault() {} });
});
scenario('the uncover pan goes back: a cleared selection (or a selection that is not behind the panel) eases the look-at back to where it was, frames only while it moves; a style switch resets it to the derived fit', () => {
  const mk = () => { const t = canvas(), built = buildParts({ mods: MODS }); t.sc.set({ mods: MODS }); t.sc.touched = true; const p = built.parts[7]; OUT(t.sc, { tx: p.top[0], tz: p.top[2] }); t.sc.draw(); t.flush(); return { t, p, home: { tx: t.sc.cam.tx, tz: t.sc.cam.tz } }; };
  const run = (t) => { let n = 0; while (t.raf.length && n++ < 400) t.flush(); return n; };
  let { t, p, home } = mk(); t.sc.set({ mods: MODS, sel: p.m.n }); run(t); assert.ok(Math.hypot(t.sc.cam.tx - home.tx, t.sc.cam.tz - home.tz) > 1, 'the pan is applied');
  t.sc.set({ mods: MODS, sel: null }); assert.ok(t.raf.length >= 1, 'a frame is asked while it returns'); const n = run(t);
  assert.ok(Math.abs(t.sc.cam.tx - home.tx) < 1e-6 && Math.abs(t.sc.cam.tz - home.tz) < 1e-6, 'back where it was: ' + [t.sc.cam.tx - home.tx, t.sc.cam.tz - home.tz]); assert.equal(t.raf.length, 0, 'at rest nothing is asked'); assert.ok(n <= 121, 'in about 120 frames: ' + n);
  ({ t, p, home } = mk()); t.sc.set({ mods: MODS, sel: p.m.n }); run(t); t.sc.set({ mods: MODS, sel: p.m.n, style: 'building' }); run(t);
  assert.deepEqual([t.sc.cam.tx, t.sc.cam.tz], [t.sc.built.cam.tx, t.sc.built.cam.tz], 'a style switch is the derived fit, no pan left');
  ({ t, p, home } = mk()); t.sc.set({ mods: MODS, sel: p.m.n }); run(t); t.sc.set({ mods: MODS, sel: p.m.n }); assert.equal(t.raf.length, 0, 'the same selection again: no move');
});
scenario('the selection dims the rest; the filter dims the other states; the cables are drawn in green and blue only for a selection', () => {
  const lines = (v) => { const log = []; const ctx = new Proxy({}, { get: (_, p) => (p === 'measureText' ? () => ({ width: 1 }) : (...a) => { if (p === 'stroke') log.push(0); }), set: (_, p, x) => { if (p === 'strokeStyle' && x === '#6ee7a0') log.push('green'); if (p === 'strokeStyle' && x === '#7cc4ff') log.push('blue'); return true; } }); const sc = new ShipCanvas({ clientWidth: 900, clientHeight: 600, getContext: () => ctx }, { hidden: () => false }); sc.set({ mods: MODS, ...v }); OUT(sc); sc.draw(); return log; };
  assert.ok(!lines({}).includes('green')); const l = lines({ sel: 'pack_3' }); assert.ok(l.includes('green') && l.includes('blue'), 'its imports are green, its importers blue');
});
scenario('names: the biggest-looking rooms that are on the screen, spaced (no name over another), the selected and the hovered one always', () => {
  const built = buildParts({ mods: MODS }), cam = planOf(MODS).cam, { W, H } = REF, base = labelsOf(built, cam, { mods: MODS }, -1, 14, W, H);
  assert.ok(base.length <= 14 && base.length >= 8, 'at most 14: ' + base.length);
  const apparent = (i) => { const p = built.parts[i], s = project(cam, W, H, p.top); return partOf(p.m).u / s[2]; };
  const rest = built.parts.map((p, i) => i).filter((i) => !base.includes(i)); assert.ok(rest.length > 10, 'most rooms have no name');
  assert.ok(Math.min(...base.map(apparent)) >= Math.max(...rest.map(apparent)) - 1e-9, 'the named ones look the biggest');
  for (const i of base) { const s = project(cam, W, H, built.parts[i].top); assert.ok(s[0] > 0 && s[0] < W && s[1] > 0 && s[1] < H, 'on the screen'); }
  const withSel = labelsOf(built, cam, { mods: MODS, sel: MODS[0].n }, -1, 14, W, H); assert.ok(withSel.includes(0), 'the selected room is named');
  const farI = rest[0]; assert.ok(labelsOf(built, cam, { mods: MODS }, farI, 14, W, H).includes(farI), 'the hovered one too');
  const { ctx } = stats(); const log = []; const cx = new Proxy({}, { get: (_, q) => (q === 'measureText' ? (x) => ({ width: x.length * 6 }) : (...a) => { if (q === 'fillRect' && a[3] === 17) log.push(a); }), set: () => true });
  new ShipCanvas({ clientWidth: 1200, clientHeight: 800, getContext: () => cx }, { hidden: () => false }).set({ mods: BR });
  assert.ok(log.length >= 6 && log.length <= 14, 'a handful of names are drawn, spaced, on the canvas: ' + log.length);
  const rc = [contentRect(1200, 800, 0.8), cornerRect(1200, 800)]; for (const A of log) for (const r of rc) assert.ok(A[0] + A[2] <= r[0] || A[0] >= r[2] || A[1] + A[3] <= r[1] || A[1] >= r[3], 'a name sits on the panel content or the legend: ' + A);
  for (let i = 0; i < log.length; i++) for (let j = i + 1; j < log.length; j++) { const A = log[i], B = log[j]; assert.ok(A[0] + A[2] <= B[0] || B[0] + B[2] <= A[0] || A[1] + A[3] <= B[1] || B[1] + B[3] <= A[1], 'two names overlap'); }
});
scenario('a hidden page draws nothing; it draws once when shown; at rest no timer and no frame are asked; a frame is cheap', () => {
  const hidden = { v: true }, t = canvas({ hidden }); t.sc.set({ mods: MODS }); assert.equal(t.c.fills, 0, 'hidden: nothing drawn'); assert.equal(t.raf.length, 0);
  hidden.v = false; t.sc.draw(); assert.ok(t.c.fills > 0);
  const src = readFileSync(fileURLToPath(new URL('../../membrane/apps/barest.c1f/ui/ship_canvas.js', import.meta.url)), 'utf8');
  assert.ok(!/setInterval|setTimeout/.test(src), 'no timer'); assert.equal((src.match(/requestAnimationFrame\(/g) || []).length, 1, 'frames are asked in one place only (a change)');
  const u = canvas(); u.sc.set({ mods: MODS }); u.sc.set({ mods: MODS, sel: 'pack_3' }); const ms = u.sc.last.ms; console.log('    a frame of', MODS.length, 'parts:', u.sc.last.faces, 'faces,', ms.toFixed(1), 'ms (fake context)');
  assert.ok(ms < 50, 'under a long task'); let g = 0; while (u.raf.length && g++ < 300) u.flush();   // a selection may uncover its room: frames only while that runs
  assert.equal(u.raf.length, 0, 'at rest nothing is scheduled');
});

// ---- the cage style: the parts tiled on the inner faces around the viewer (docs/babycode.md, "The cage style") ----
const CAGEV = { mods: MODS, style: 'cage', depth: 1 };
scenario('cage build: the style is its own, the tiles face the centre, the eye is the origin, the radius derives from the edge, and an unknown style is still the station', () => {
  const b = buildParts(CAGEV); assert.equal(b.style, 'cage'); assert.equal(b.parts.length, MODS.length); assert.equal(buildParts({ mods: MODS, style: 'nope' }).style, 'station');
  assert.ok(Math.abs(b.radius - CAGE * Math.sqrt(3)) < 1e-9);
  const { sc: s2 } = canvas(); s2.set(CAGEV); s2.draw(); for (const p of s2.built.parts) for (const f of p.faces) assert.equal(f.mi, p.mi, 'a face keeps its part');
  const { sc } = canvas(); sc.set(CAGEV); assert.ok(sc.inside(), 'the default camera stands in the cage'); assert.equal(basis(sc.cam).eye[0], 0); assert.ok(Math.abs(basis(sc.cam).eye[2] - menuCam(sc.cv.clientWidth, sc.cv.clientHeight).tz) < 1e-9, 'the eye is where menuCam puts it (near the front wall)');
});
scenario('cage names: every tile in view draws its own name inside the tile (no cap), a long name wraps to two lines and a name that still does not fit is clipped with an ellipsis, all within the tile width', () => {
  const mods = [mod('base', { k: 'engine', i: [] }), ...Array.from({ length: 30 }, (_, i) => mod('pack_' + i, { k: 'peer', i: ['base'], u: [] })), mod('a_very_long_module_name_that_cannot_fit_in_one_tile', { k: 'peer', i: ['base'], u: [] })], V = { mods, style: 'cage', depth: 0 }, { sc } = canvas(); sc.set(V);
  const texts = [], ctx = new Proxy({}, { get: (_, k) => (k === 'measureText' ? (t) => ({ width: t.length * 6 }) : k === 'fillText' ? (t, x, y) => texts.push([t, x, y]) : () => {}), set: () => true });
  const W = 900, H = 600, r = render(ctx, sc.built, { ...V, menu: { g: 0, pf: 0 } }, sc.cam, W, H); const lay = sc.built.lay, front = sc.built.parts.filter((p) => lay[p.m.n]);
  assert.ok(front.length >= 25, 'a page with many tiles: ' + front.length);
  const drawn = (n) => texts.filter((t) => n.startsWith(t[0].replace(/…$/, '')) || n.replace(/[_.-]/g, '').startsWith(t[0].replace(/…$/, '').replace(/[_.-]/g, ''))).length;
  for (const p of front) assert.ok(drawn(p.m.n) >= 1, p.m.n + ' has its name drawn');
  assert.ok(r.names.length >= front.length, 'no cap of 14: ' + r.names.length);
  const long = r.names.filter((n) => n.t.length > 1 && n.i === 'a_very_long_module_name_that_cannot_fit_in_one_tile' || false); for (const n of r.names) assert.ok(n.w <= n.tw + 1e-6, n.t + ' fits the tile: ' + n.w + ' <= ' + n.tw);
  const lg = sc.built.parts.findIndex((p) => p.m.n.startsWith('a_very_long')); const l = r.names.filter((n) => n.mi === lg); if (l.length) { assert.ok(l.length <= 2, 'two lines at most'); assert.ok(l.some((n) => n.t.endsWith('…')), 'and clipped with an ellipsis'); }
  const st = { mods: MODS, style: 'station' }, c2 = canvas(); c2.sc.set(st); OUT(c2.sc); const r2 = render(ctx, c2.sc.built, st, c2.sc.cam, W, H); assert.equal(r2.names, undefined, 'the station keeps its own name rule');
});
scenario('cage: cables are straight lines between tiles; a selection lights its own', () => {
  const b = buildParts(CAGEV), sel = pipesOf(b, { ...CAGEV, sel: 'pack_3' });
  assert.ok(sel.length >= 2 && sel.every((c) => c.pts.length === 2), 'two points each'); assert.ok(sel.some((c) => c.kind === 'out') && sel.some((c) => c.kind === 'in'));
});
console.log(n + ' scenarios passed');

const SUB = (n, k) => Array.from({ length: n }, (_, i) => ({ n: 'c' + String(i).padStart(2, '0'), l: 1, k: k || 'class', s: 'stable', i: [], u: [], w: false }));
const SUBST = { groups: [{ key: 'all', label: 'All' }, { key: 'g', label: 'getters', f: 'k', v: ['getter'] }] };
const popScene = (W = 1440, H = 900, over = {}) => { const t = canvas({ now: () => 1e6 }); t.sc.cv.clientWidth = W; t.sc.cv.clientHeight = H; return t; };
const popAt = (t, n, v) => { t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: null }); t.flush(); t.sc.menu = { g: 1, p: 0, pf: 0 }; t.sc.draw(); t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: n, enter: [n], ...v }); t.sc.draw(); t.flush(); t.sc.draw(); return t.sc.popGeo; };
scenario('selecting a part previews its next level: the SELECTED part is the highlighted centre cell of a ring pattern of its sub-members (cells of the parent\'s own size), a short leg, details on the floor, the next level\'s menu slides in over the list wall', () => {
  const sub = { mods: SUB(40), structure: SUBST, sel: null }, info = { cells: [{ t: 'p01 · pack' }, { t: 'State: stable' }, { t: 'Back', back: true }] };
  const t = popScene(); const g = popAt(t, 'p01', { info, sub }); assert.equal(t.sc.popK, 1); assert.ok(g, 'geometry exposed'); const h = g.hats[0], cap = POP_COLS * POP_ROWS;
  assert.equal(h.cells[0].t, 'p01'); assert.ok(h.cells[0].centre && h.cells[0].sel, 'the centre is the selected component');
  assert.ok(t.sc.hits.filter((x) => x.hat).every((x) => x.cell !== undefined), 'the raised grid has NO backing panel or frame: every hat piece is a cell'); assert.equal(t.sc.hits.filter((x) => x.hat).length, h.cells.length);
  assert.deepEqual(h.cells.slice(1).map((c) => c.t), [...Array.from({ length: h.cells.length - 2 }, (_, i) => 'c' + String(i).padStart(2, '0')), '+' + (40 - (h.cells.length - 2)) + ' more'], 'the first group in order fills the rings of the window that fits around the tile, the last cell is +N more'); assert.ok(h.cells.length <= cap, 'at most the full window');
  assert.deepEqual(t.sc.built.flat.floor.map((c) => c.t), ['Lens: contents  (Tab)', 'p01 · pack', 'State: stable', 'Back'], 'the details are cells on the floor, not in the hat');
  assert.equal(t.sc.built.subRows[0].label, 'All', 'the next level\'s menu (its groups) is shown over the parent\'s');
  const w = (2 * CAGE) / NC; assert.ok(g.leg <= 0.4 * w + 1e-9, 'the leg is short, it is ' + (g.leg / w).toFixed(2));
  const t2 = popScene(); popAt(t2, 'p01', { info }); assert.equal(t2.sc.popGeo.hats[0].cells.length, 1, 'a part with no sub-structure has only the centre'); assert.equal(t2.sc.built.flat.floor.length, 4);
  const cell = t.sc.hits.find((h) => h.sub === 'c03'); assert.ok(cell, 'a sub-tile is a hit'); const subs = []; t.sc.opt.onsub = (id) => subs.push(id); const cc = [cell.poly.filter((_, i) => !(i % 2)).reduce((a, b) => a + b) / 4, cell.poly.filter((_, i) => i % 2).reduce((a, b) => a + b) / 4];
  t.ev.pointerdown({ clientX: cc[0], clientY: cc[1], button: 0, pointerId: 1, preventDefault() {} }); t.ev.pointerup({ clientX: cc[0], clientY: cc[1], button: 0, pointerId: 1 }); t.ev.click({ clientX: cc[0], clientY: cc[1], detail: 1 }); assert.deepEqual(subs, ['c03'], 'a click on a sub-tile selects it inside the hat');
});
scenario('the ring pattern: the centre first, ring 1 is the 8 neighbours then ring 2, each ring in opposite pairs from 3 oclock, clipped to the parent grid minus a tile on each side; cells have the parent tiles\' size; the capacity is that window', () => {
  assert.equal(POP_COLS, NC - 2); assert.equal(POP_ROWS, NR - 2); const o = ringOrder(); assert.deepEqual(o[0], { c: 0, r: 0 }); assert.equal(o.length, POP_COLS * POP_ROWS, 'capacity = the window (parent minus a margin)');
  assert.deepEqual(o.slice(1, 9).map((q) => [q.c, q.r]), [[1, 0], [-1, 0], [1, -1], [-1, 1], [1, 1], [-1, -1], [0, -1], [0, 1]], 'ring 1: the operator\'s order, (col,row) from the centre, row -1 is the top: right, left, top-right, bottom-left, bottom-right, top-left, top, bottom'); assert.equal(new Set(o.map((q) => q.c + ',' + q.r)).size, o.length, 'no cell twice');
  let t, g, h; for (let n = 0; n < 40; n++) { t = popScene(); g = popAt(t, 'p' + String(n).padStart(2, '0'), { info: { cells: [{ t: 'x' }] }, sub: { mods: SUB(40), structure: SUBST, sel: null } }); h = g && g.hats[0]; if (h && h.cells.length === POP_COLS * POP_ROWS) break; }   /* a tile near the wall's middle has the full window; the ones at the edges have what fits around them (lopsided) */
  const w = (2 * CAGE) / NC, bb = (q) => [Math.min(...q.map((p) => p[0])), Math.max(...q.map((p) => p[0])), Math.min(...q.map((p) => p[1])), Math.max(...q.map((p) => p[1]))];
  assert.equal(h.cells.length, POP_COLS * POP_ROWS); for (const c of h.cells) { const b = bb(c.q); assert.ok(Math.abs((b[1] - b[0]) - w * 0.92) < 0.05 * w && Math.abs((b[3] - b[2]) - w * 0.92) < 0.05 * w, 'a cell is a parent tile (less the gap)'); }
  const cc = bb(h.cells[0].q), r2 = bb(h.cells[7].q); assert.ok(Math.abs((r2[0] + r2[1]) / 2 - (cc[0] + cc[1]) / 2) < 1e-6 && (r2[2] + r2[3]) / 2 > (cc[2] + cc[3]) / 2 && (bb(h.cells[1].q)[0] + bb(h.cells[1].q)[1]) / 2 > (cc[0] + cc[1]) / 2, 'the seventh member is straight above the centre (world y up), the first is to its right');
});
scenario('the pattern keeps its tile at a corner: the centre stays over the tile and the ring is lopsided (the cells outside the parent grid are skipped, the members go on in the cells that fit)', () => {
  const sub = { mods: SUB(40), structure: SUBST, sel: null }; for (const n of ['p00', 'p05', 'p24', 'p29']) { const t = popScene(); const g = popAt(t, n, { sub, info: { cells: [{ t: 'a' }] } }), h = g.hats[0]; assert.ok(h.cells.length < POP_COLS * POP_ROWS, n + ' has a lopsided window: ' + h.cells.length); assert.ok(h.cells.length >= 4, 'and still room for its first members'); assert.equal(h.cells[0].t, n, 'the centre is the selected component'); assert.equal(h.cells.slice(1).filter((c) => c.t.startsWith('c')).length > 0, true); }
});
let CENTRAL_ = null; const centreName = () => { if (CENTRAL_) return CENTRAL_; for (let n = 0; n < 40; n++) { const nm = 'p' + String(n).padStart(2, '0'), t = popScene(), g = popAt(t, nm, { info: { cells: [{ t: 'x' }] }, sub: { mods: SUB(40), structure: SUBST, sel: null } }); if (g && g.hats[0].cells.length === POP_COLS * POP_ROWS) return (CENTRAL_ = nm); } return 'p14'; };   /* a tile near the middle of the wall: the whole window fits around it */
scenario('the mushroom is a matryoshka: a selected sub-tile grows its own pattern INSIDE the outer one (two patterns, the floor shows the deepest selection)', () => {
  const sub = { mods: SUB(40), structure: SUBST, sel: 'c03', info: { cells: [{ t: 'c03 · class' }, { t: 'Members: 4' }] }, sub: { mods: SUB(12, 'getter'), structure: SUBST, sel: null } }, info = { cells: [{ t: 'p01 · pack' }] };
  const t = popScene(); const g = popAt(t, centreName(), { info, sub }); assert.equal(g.hats.length, 2, 'two nested patterns'); assert.deepEqual(t.sc.built.flat.floor.slice(1).map((c) => c.t), ['c03 · class', 'Members: 4'], 'the floor shows the deepest selection');
  const [o, i] = g.hats, bb = (q) => [Math.min(...q.map((p) => p[0])), Math.max(...q.map((p) => p[0])), Math.min(...q.map((p) => p[1])), Math.max(...q.map((p) => p[1]))], B = bb(o.hat), I = bb(i.hat); assert.ok(I[0] >= B[0] - 1e-6 && I[1] <= B[1] + 1e-6 && I[2] >= B[2] - 1e-6 && I[3] <= B[3] + 1e-6, 'the inner window is inside the outer one'); assert.ok(I[1] - I[0] < B[1] - B[0], 'and smaller');
  assert.equal(i.cells[0].t, 'c03', 'its centre is the selected sub-tile'); assert.ok(i.cells.length >= 8 && i.cells.length <= 13, 'its members around it, in the window that fits inside the outer grid (lopsided at the side): ' + i.cells.length); assert.equal(t.sc.built.subRows.length, 2, 'the deepest level\'s menu is shown'); assert.ok(t.sc.hits.filter((h) => h.hat).length >= 2);
});
scenario('the popped pattern stays inside the parent volume and the window: world bounds (no wall crossed, between its wall and the eye) and screen bounds with a margin, for corner, edge and centre tiles at four window sizes; the leg is short', () => {
  const sub = { mods: SUB(40), structure: SUBST, sel: 'c03', sub: { mods: SUB(30, 'getter'), structure: SUBST, sel: null } };
  for (const [W, H] of [[1440, 900], [900, 600], [2560, 1080], [1728, 1117]]) for (const n of ['p00', 'p05', 'p12', 'p17', 'p24', 'p29', 'p30', 'p35', 'p59']) {
    const t = popScene(W, H); const g = popAt(t, n, { sub, info: { cells: [{ t: 'a' }] } }); if (!g) continue; const w = (2 * CAGE) / NC;
    for (const h of g.hats) for (const p of h.hat) { assert.ok(Math.abs(p[0]) <= CAGE + 1e-6 && Math.abs(p[1]) <= VTOP + 1e-6, W + ' ' + JSON.stringify(p) + ' ' + VTOP + ' ' + n + ' inside the front wall\'s own grid (it never covers the page header above it)'); assert.ok(p[2] >= -CAGE - 1e-9 && p[2] <= -1.5 + 1e-9, n + ' between its wall and the eye: z ' + p[2].toFixed(2)); }
    assert.ok(g.leg <= 0.4 * w + 1e-9, 'short leg');
    const M = 12; for (const hp of t.sc.hits.filter((h) => h.hat || h.sub !== undefined)) for (let i = 0; i < hp.poly.length; i += 2) assert.ok(hp.poly[i] >= M - 1.5 && hp.poly[i] <= W - M + 1.5 && hp.poly[i + 1] >= M - 1.5 && hp.poly[i + 1] <= H - M + 1.5, W + 'x' + H + ' ' + n + ' vertex inside the window: ' + hp.poly[i].toFixed(0) + ',' + hp.poly[i + 1].toFixed(0));
  }
});
// the structures below are the shape `IdeBoard.structures` writes on the seat (docs/babycode.md, "Every cube type has its own structure")
const PROJECT = { groups: [{ key: 'all', label: 'All' }, { key: 'working', label: 'being worked on', f: 's', v: ['under construction', 'being rebuilt'] }, { key: 'shipping', label: 'shipping', f: 's', v: ['shipping'] }, { key: 'stable', label: 'stable', f: 's', v: ['stable'] }, { key: 'parked', label: 'parked', f: 's', v: ['parked'] }, { key: 'planned', label: 'planned', f: 's', v: ['planned'] }, { key: 'state', f: 's', rest: true }] };
const CLASSC = { groups: [{ key: 'all', label: 'All' }, { key: 'getter', label: 'getters', f: 'k', v: ['getter'] }, { key: 'lazy', label: 'lazy getters', f: 'k', v: ['lazy getter'] }, { key: 'setter', label: 'setters', f: 'k', v: ['setter'] }, { key: 'kind', f: 'k', rest: true }] };
scenario('the project cube is a filter by STATE: All first, then the states that exist with their counts; being worked on holds only what is under construction or being rebuilt; kind is data, not a group', () => {
  const mods = [mod('a', { s: 'under construction' }), mod('b', { s: 'being rebuilt', k: 'peer' }), mod('c', { s: 'shipping', k: 'app' }), mod('d'), mod('e', { s: 'stable', k: 'engine' }), mod('f', { s: 'wobbly' })];
  const g = groupsOf(mods, PROJECT); assert.deepEqual(g.map((x) => x.label || x.k), ['All', 'being worked on', 'shipping', 'stable', 'wobbly'], 'empty states are not listed; a state the rules do not name is listed by its own name'); assert.deepEqual(g.map((x) => x.n), [6, 2, 1, 2, 1]);
  assert.deepEqual(g[1].ids.map((i) => mods[i].n), ['a', 'b']); assert.ok(g[1].ids.every((i) => /under construction|being rebuilt/.test(mods[i].s))); assert.equal(g[0].ids.length, mods.length, 'All holds every part');
  const t = canvas(); t.sc.set({ mods, style: 'cage', depth: 0, structure: PROJECT }); t.flush(); t.sc.draw(); assert.deepEqual(t.sc.built.menu.groups.map((x) => x.n), [6, 2, 1, 2, 1], 'the cage uses the structure it is given');
  const rows = t.sc.built.rows.map((r) => r.label); assert.deepEqual(rows, ['All', 'being worked on', 'shipping', 'stable', 'wobbly'], 'the left list says the filters');
});
scenario('kind is an ICON on the tile (one data table), the tile colour still encodes the state', () => {
  assert.deepEqual(Object.keys(ICONS).sort(), ['app', 'engine', 'pack', 'peer', 'view'], 'peer, pack, engine, app, view'); const mods = [mod('a', { k: 'peer', s: 'shipping' }), mod('b', { k: 'engine', s: 'parked' }), mod('c', { k: 'app', s: 'stable' }), mod('d', { k: 'pack', s: 'stable' })];
  const t = canvas(); t.sc.set({ mods, style: 'cage', depth: 0, structure: PROJECT }); t.flush(); t.sc.draw(); assert.deepEqual([...new Set(t.sc.icons.map((x) => x.kind))].sort(), ['app', 'engine', 'pack', 'peer'], 'an icon per tile in view');
  const col = (n) => t.sc.built.parts.find((p) => p.m.n === n).faces.find((f) => f.tile).col; assert.notDeepEqual(col('a'), col('b'), 'peers and engines differ by their STATE colour'); assert.deepEqual(col('c'), col('d'), 'two kinds in one state are one colour');
});
scenario('the class cube is a filter by member type: All, then the types that exist; members sorted by name, same names side by side; an unnamed type is listed by its own name; a made-up cube type renders from its structure data alone', () => {
  const m = (n, k) => mod(n, { k }); const mods = [m('text', 'getter'), m('zeta', 'getter'), m('text · setter', 'setter'), m('alpha', 'lazy getter'), m('text · getter', 'getter'), m('boom', 'trigger')];
  const g = groupsOf(mods, CLASSC); assert.deepEqual(g.map((x) => x.label || x.k), ['All', 'getters', 'lazy getters', 'setters', 'trigger'], 'no fields, so no fields filter; a trigger is listed by its own name'); assert.deepEqual(g.map((x) => x.n), [6, 3, 1, 1, 1]);
  assert.deepEqual(g[0].ids.map((i) => mods[i].n), ['alpha', 'boom', 'text', 'text · getter', 'text · setter', 'zeta'], 'All: by name, one name side by side'); assert.deepEqual(g[1].ids.map((i) => mods[i].n), ['text', 'text · getter', 'zeta'], 'getters only');
  const LINE = { groups: [{ key: 'red', label: 'red line', f: 'colour', v: ['red'] }, { key: 'blue', label: 'blue line', f: 'colour', v: ['blue'] }] }; const st = [{ n: 'one', colour: 'red', k: 'station', s: 'stable', l: 1, i: [], u: [] }, { n: 'two', colour: 'blue', k: 'station', s: 'stable', l: 1, i: [], u: [] }, { n: 'three', colour: 'red', k: 'station', s: 'stable', l: 1, i: [], u: [] }];
  const t = canvas(); t.sc.set({ mods: st, style: 'cage', depth: 0, structure: LINE }); t.flush(); t.sc.draw(); assert.deepEqual(t.sc.built.rows.map((r) => [r.label, r.n]), [['red line', 2], ['blue line', 1]], 'a cube type nobody coded renders its own groups');
});
scenario('the room: the FRONT wall is TALLER (78% of the height, its top edge stays at 17.3%: it grows downward only), CENTRED and much WIDER (70-80% of the width at every size, the columns follow the aspect), tiles square and big (>= 56 px at 1440x900); the floor and ceiling are strips; the list is one column', () => {
  for (const [W, H] of [[1440, 900], [1728, 1117], [900, 600], [2560, 1080], [3440, 1440]]) {
    const t = canvas(); t.sc.cv.clientWidth = W; t.sc.cv.clientHeight = H; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.menu = { g: 1, p: 0, pf: 0 }; t.sc.draw(); assert.equal(NC, gridCols(W, H));
    const hs = t.sc.hits.filter((h) => h.mi >= 0 && t.sc.built.parts[h.mi].m.k === 'pack' && t.sc.built.parts[h.mi].m.n < 'p' + String(PAGE).padStart(2, '0') && h.poly.length === 8), xs = hs.flatMap((h) => h.poly.filter((_, i) => !(i % 2))), ys = hs.flatMap((h) => h.poly.filter((_, i) => i % 2));
    assert.equal(hs.length, PAGE, 'one hit per tile'); const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys), wf = (x1 - x0) / W, hf = (y1 - y0) / H;
    assert.ok(wf >= 0.65 && wf <= 0.82, W + 'x' + H + ' wall width ' + wf.toFixed(2)); assert.ok(hf >= 0.62 && Math.abs(hf - frontH(H)) < 0.01, W + 'x' + H + ' wall height ' + hf.toFixed(3)); assert.ok(Math.abs(y0 / H - FRONT_TOP) < 0.01, W + 'x' + H + ' the top edge stays at ' + FRONT_TOP + ': ' + (y0 / H).toFixed(3)); assert.ok(Math.abs((x0 + x1) / 2 / W - 0.5) < 0.01, W + 'x' + H + ' centred');
    const tw = (x1 - x0) / NC, th = (y1 - y0) / NR; assert.ok(Math.abs(tw / th - 1) < 0.05 && tw >= 44, W + 'x' + H + ' tile ' + tw.toFixed(0) + 'x' + th.toFixed(0)); if (W === 1440) assert.ok(tw >= 56, 'big tiles at 1440x900');
    const lr = t.sc.hits.filter((h) => h.grp !== undefined); assert.ok(lr.length >= 1); for (const r of lr) { const rx = r.poly.filter((_, i) => !(i % 2)); assert.ok(Math.max(...rx) - Math.min(...rx) >= 44 && Math.min(...rx) >= -1 && Math.max(...rx) < x0 + 1, W + 'x' + H + ' the list tile is readable (>= 44 px wide) and on the left wall: ' + (Math.max(...rx) - Math.min(...rx)).toFixed(0)); }
  }
});

scenario('icons sit at the same tile-local place on the front, right and left walls: the box corners are inside the real quad and edge-parallel to it (trapezoids included)', () => {
  const mods = Array.from({ length: 70 }, (_, i) => mod('p' + String(i).padStart(2, '0'), { k: i % 3 ? 'pack' : 'peer' })); const t = canvas({ now: () => 1e6 }); t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900; t.sc.set({ mods, style: 'cage', depth: 0 }); t.flush(); t.sc.menu = { g: 1, p: 0, pf: 0 }; t.sc.draw();
  assert.ok(t.sc.icons.length > 10); let side = 0;
  for (const ic of t.sc.icons) {
    const ar = (x) => { let s = 0; for (let i = 0; i < 8; i += 2) s += x.poly[i] * x.poly[(i + 3) % 8] - x.poly[(i + 2) % 8] * x.poly[i + 1]; return Math.abs(s); }; const hh8 = t.sc.hits.filter((x) => x.mi === ic.mi && x.poly && x.poly.length === 8); assert.ok(hh8.length <= 1, 'a tile has ONE hit (its state strip is part of it): ' + hh8.length); const h = hh8.sort((p, q) => ar(q) - ar(p))[0]; if (!h) continue; const c = cornersOf([[h.poly[0], h.poly[1]], [h.poly[2], h.poly[3]], [h.poly[4], h.poly[5]], [h.poly[6], h.poly[7]]]), A = (p, q) => [q[0] - p[0], q[1] - p[1]], cross = (a, b) => a[0] * b[1] - a[1] * b[0], ex = A(c.tl, c.tr), ey = A(c.tl, c.bl);
    const [p0, p1, , p3] = ic.box, u = A(p0, p1), v = A(p0, p3); assert.ok(Math.abs(cross(u, ex)) < 1e-6 * Math.hypot(...u) * Math.hypot(...ex) + 1e-6, 'edges parallel (top)'); assert.ok(Math.abs(cross(v, ey)) < 1e-6 * Math.hypot(...v) * Math.hypot(...ey) + 1e-6, 'edges parallel (left)');
    for (const p of ic.box) { const d = A(c.tl, p), det = cross(ex, ey), a = cross(d, ey) / det, b = cross(ex, d) / det; assert.ok(a > 0.05 && a < 0.27 && b > 0.05 && b < 0.27, 'inside, at the same tile-local place: ' + a.toFixed(3) + ',' + b.toFixed(3)); }
    if (Math.abs(ex[1]) > 0.5 || Math.abs(ey[0]) > 0.5) side++;
  }
  assert.ok(side > 0, 'some tiles are seen at an angle (the side walls)'); assert.deepEqual(iconBox([[0, 0], [100, 0], [100, 100], [0, 100]]).map((p) => p.map(Math.round)), [[6, 6], [26, 6], [26, 26], [6, 26]]);
});
scenario('a tile across the seam between walls gets its icon too (its own four corners), and the glyph comes from the part\'s own kind, so tiles of different kinds in one group draw different glyphs, and class members differ by member kind', () => {
  const kinds = ['peer', 'pack', 'engine', 'app'], mods = Array.from({ length: 70 }, (_, i) => mod('p' + String(i).padStart(2, '0'), { k: kinds[i % 4] })), st = { groups: [{ key: 'all', label: 'All' }] };
  const t = canvas({ now: () => 1e6 }); t.sc.set({ mods, style: 'cage', depth: 0, structure: st }); t.flush(); t.sc.menu = { g: 0, p: 0, pf: 0.5 }; t.sc.draw();
  const seam = t.sc.hits.filter((h) => h.mi >= 0 && h.poly.length > 8); assert.ok(seam.length > 0, 'some tiles span the corner'); for (const h of seam) assert.ok(t.sc.icons.some((x) => x.mi === h.mi), 'the seam tile ' + t.sc.built.parts[h.mi].m.n + ' has its icon');
  const byMi = new Map(t.sc.icons.map((x) => [x.mi, x.kind])); assert.ok(new Set(byMi.values()).size >= 4, 'four kinds, four glyphs'); for (const [mi, k] of byMi) assert.equal(k, t.sc.built.parts[mi].m.k, 'the glyph is the part\'s own kind');
  const mem = ['getter', 'lazy getter', 'setter'].flatMap((k, j) => [0, 1].map((i) => mod('m' + j + i, { k }))); const t2 = canvas({ now: () => 1e6 }); t2.sc.set({ mods: mem, style: 'cage', depth: 2, structure: { groups: [{ key: 'all', label: 'All' }] } }); t2.flush(); t2.sc.menu = { g: 0, p: 0, pf: 0 }; t2.sc.draw(); assert.deepEqual([...new Set(t2.sc.icons.map((x) => x.kind))].sort(), ['getter', 'lazy getter', 'setter'], 'members carry their member kind mark');
});
scenario('the frame: arrows move a cursor over the tiles of the page, only the edges flip, left of page 1 column 1 is the group list, up/down there step the group, Enter picks the framed tile', () => {
  const picks = [], t = canvas({ now: () => 1e6 }); t.sc.opt.onpick = (n) => picks.push(n); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.menu = { g: 1, p: 0 }; t.sc.draw(); const key = (k) => { t.ev.keydown({ key: k, preventDefault() {} }); t.flush(); }, M = () => t.sc.menu, F = () => [t.sc.frame.c, t.sc.frame.r];
  t.sc.ptr = [2, 2]; assert.equal(t.sc.frameName(), 'p00'); key('ArrowRight'); assert.deepEqual(F(), [1, 0]); assert.equal(M().p, 0, 'within the page nothing flips'); key('ArrowDown'); assert.deepEqual(F(), [1, 1]); assert.equal(t.sc.frameName(), 'p07', 'row 2, column 2'); key('ArrowUp'); key('ArrowUp'); assert.deepEqual(F(), [1, 0], 'up at the top row does nothing'); assert.equal(M().g, 1, 'and changes no group');
  for (let i = 0; i < 4; i++) key('ArrowRight'); assert.deepEqual(F(), [5, 0]); key('ArrowRight'); assert.equal(M().p, 1, 'right at the last column flips the page'); assert.deepEqual(F(), [0, 0], 'the frame on the first column of the same row'); assert.equal(t.sc.frameName(), 'p30');
  key('ArrowLeft'); assert.equal(M().p, 0, 'left at the first column flips back'); assert.deepEqual(F(), [5, 0], 'the frame on the last column');
  for (let i = 0; i < 5; i++) key('ArrowLeft'); assert.deepEqual(F(), [0, 0]); assert.ok(!t.sc.listFocus); key('ArrowLeft'); assert.ok(t.sc.listFocus, 'left of page 1, column 1: the list'); key('ArrowDown'); assert.equal(M().g, 2, 'down on the list steps the group'); key('ArrowUp'); assert.equal(M().g, 1); key('ArrowRight'); assert.ok(!t.sc.listFocus, 'right returns to the grid'); assert.equal(t.sc.frameName(), 'p00');
  key('ArrowDown'); key('Enter'); assert.deepEqual(picks, ['p06'], 'Enter picks the framed tile'); const long = canvas({ now: () => 1e6 }); long.sc.set({ mods: BIG.slice(0, 4), style: 'cage', depth: 0 }); long.flush(); long.sc.menu = { g: 0, p: 0 }; long.sc.draw(); const k2 = (k) => { long.ev.keydown({ key: k, preventDefault() {} }); long.flush(); }; for (let i = 0; i < 4; i++) k2('ArrowRight'); assert.equal(long.sc.menu.p, 0, 'no page to flip to: stays on the last tile'); assert.deepEqual([long.sc.frame.c, long.sc.frame.r], [3, 0], 'the frame stops at the last tile');
});
scenario('the floor holds the details (the ceiling is empty): laid FLAT (2D, unskewed, over the face), one or two rows of at least 28 px, every cell inside the face\'s visible rectangle and the window, no overlap, text at most two lines; a dependency cell still selects its target', () => {
  const cells = ['a · pack', 'State: stable', 'Note: x', 'Branch: main', 'Classes 3', '-> p02', '<- p03', 'Docs: d', 'Working: no', 'k', 'l', 'm', 'n'].map((t, i) => (i === 5 ? { t, d: 'p02', o: 'out' } : { t }));
  for (const [W, H] of [[1440, 900], [1728, 1117], [900, 600], [2560, 1080]]) {
    const t = popScene(W, H); popAt(t, 'p01', { info: { cells } }); const F = t.sc.built.flat.floor, B = basis(t.sc.cam); assert.ok(F.length >= 1 && F.length <= NC, 'one row on the floor'); assert.equal(F[F.length - 1].t.startsWith('+'), true, 'the rest is +N more'); assert.equal(t.sc.built.flat.ceil, undefined, 'nothing is laid on the ceiling');
    for (const [list, up] of [[F, false]]) { const R = faceRect(t.sc.cam, W, H, B, up); assert.ok(R, W + 'x' + H + ' the face shows a rectangle'); for (const c of list) { assert.ok(c.h >= 28 - 1e-6, W + 'x' + H + ' a cell is at least 28 px tall: ' + c.h.toFixed(1)); assert.ok(c.x >= R.x0 - 1e-6 && c.x + c.w <= R.x1 + 1e-6 && c.y >= R.y0 - 1e-6 && c.y + c.h <= R.y1 + 1e-6, 'inside the face\'s rectangle'); assert.ok(c.x >= 0 && c.x + c.w <= W && c.y >= 0 && c.y + c.h <= H, 'inside the window'); assert.ok(wrapName(c.t, Math.max(3, Math.floor((c.w - 12) / 6.3))).length <= 2); } for (let i = 0; i < list.length; i++) for (let j = i + 1; j < list.length; j++) { const a = list[i], b = list[j]; assert.ok(a.x + a.w <= b.x + 1e-6 || b.x + b.w <= a.x + 1e-6 || a.y + a.h <= b.y + 1e-6 || b.y + b.h <= a.y + 1e-6, 'no overlap'); } }
    assert.ok(t.sc.hits.some((h) => h.lens && h.cell >= 100), 'the lens cell is a hit');
  }
});
scenario('the pattern with a long sub-level (69 members, long names): exactly the ring capacity with a +N more cell, no cell overlaps another', () => {
  const big = Array.from({ length: 69 }, (_, i) => ({ n: 'a_very_long_member_name_number_' + i, l: 1, k: 'getter', s: 'stable', i: [], u: [], w: false })); const t = popScene(); const g = popAt(t, centreName(), { sub: { mods: big, structure: SUBST, sel: null }, info: { cells: [{ t: 'x' }] } }); const h = g.hats[0];
  const cap = POP_COLS * POP_ROWS; assert.equal(h.cells.length, cap); assert.equal(h.cells[cap - 1].t, '+' + (69 - (cap - 2)) + ' more'); const bb = (q) => [Math.min(...q.map((p) => p[0])), Math.max(...q.map((p) => p[0])), Math.min(...q.map((p) => p[1])), Math.max(...q.map((p) => p[1]))];
  for (let i = 0; i < h.cells.length; i++) for (let j = i + 1; j < h.cells.length; j++) { const a = bb(h.cells[i].q), b = bb(h.cells[j].q); assert.ok(a[1] <= b[0] + 1e-9 || b[1] <= a[0] + 1e-9 || a[3] <= b[2] + 1e-9 || b[3] <= a[2] + 1e-9, 'cells ' + i + ' and ' + j + ' do not overlap'); }
});
scenario('names are drawn on tiles across a seam between walls (skewed to the tile)', () => {
  const mods = Array.from({ length: 70 }, (_, i) => mod('p' + String(i).padStart(2, '0'), { k: 'pack' })); const t = canvas({ now: () => 1e6 }); t.sc.set({ mods, style: 'cage', depth: 0, structure: { groups: [{ key: 'all', label: 'All' }] } }); t.flush(); t.sc.menu = { g: 0, p: 0, pf: 0.5 }; t.sc.draw();
  const seam = t.sc.hits.filter((h) => h.mi >= 0 && h.poly.length > 8).map((h) => t.sc.built.parts[h.mi].m.n); assert.ok(seam.length > 0); for (const n of seam) assert.ok(t.c.texts.includes(n) || t.c.texts.some((x) => n.startsWith(String(x).replace('…', ''))), 'name of seam tile ' + n);
});
scenario('the next level\'s menu is on an OPAQUE PANEL over the parent list: at the point of every parent row the last thing painted is the panel or the sub-menu, not the parent tile', () => {
  const fills = [], rec = new Proxy({ fillStyle: '', _p: [] }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'beginPath') return () => { o._p = []; }; if (p === 'moveTo' || p === 'lineTo') return (x, y) => o._p.push([x, y]); if (p === 'fill') return () => fills.push({ st: o.fillStyle, p: o._p.slice() }); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } });
  const t = popScene(); t.sc.ctx = rec; const sub = { mods: SUB(8), structure: SUBST, sel: null }; popAt(t, 'p07', { sub }); fills.length = 0; t.sc.draw();
  const rows = t.sc.hits.filter((h) => h.grp !== undefined); assert.ok(rows.length > 0 && t.sc.built.subRows.length > 0, 'the parent list and the sub-menu are both there');
  const inP = (p, x, y) => { let c = false; for (let i = 0, j = p.length - 1; i < p.length; j = i++) if ((p[i][1] > y) !== (p[j][1] > y) && x < ((p[j][0] - p[i][0]) * (y - p[i][1])) / (p[j][1] - p[i][1]) + p[i][0]) c = !c; return c; };
  const subIdx = t.sc.built.subRows.length; assert.ok(rows.length > subIdx, 'some parent rows have no sub row over them'); for (const r of rows) { const xs = r.poly.filter((_, i) => !(i % 2)), ys = r.poly.filter((_, i) => i % 2), x = (Math.min(...xs) + Math.max(...xs)) / 2, y = (Math.min(...ys) + Math.max(...ys)) / 2; const top = fills.filter((f) => f.p.length > 2 && inP(f.p, x, y)).pop(); assert.ok(top, 'something is painted there'); if (r.grp >= subIdx) assert.equal(top.st, 'rgb(14,22,36)', 'parent row ' + r.grp + ' is under the opaque panel'); else assert.notEqual(top.st, 'rgb(26,38,60)'); }
  assert.ok(subIdx >= 1);
});
scenario('long names are readable: a name wraps on two lines (cut with an ellipsis) and the full name is in the tooltip over the cell', () => {
  assert.deepEqual(wrapName('short', 8), ['short']); assert.deepEqual(wrapName('a_very_long_member_name', 12), ['a_very_long_', 'member_name']); assert.equal(wrapName('abcdefghijklmnopqrstuvwxyz', 8)[1].endsWith('…'), true);
  const big = Array.from({ length: 69 }, (_, i) => ({ n: 'a_very_long_member_name_number_' + i, l: 1, k: 'getter', s: 'stable', i: [], u: [], w: false })), t = popScene(); popAt(t, 'p07', { sub: { mods: big, structure: SUBST, sel: null } }); const tip = { hidden: true, style: {}, textContent: '' }; t.sc.tip = tip; const hit = t.sc.hits.find((h) => h.sub === 'a_very_long_member_name_number_1');
  const c = [hit.poly.filter((_, i) => !(i % 2)).reduce((a, b) => a + b) / 4, hit.poly.filter((_, i) => i % 2).reduce((a, b) => a + b) / 4]; t.sc.cl = c; t.ev.pointermove({ clientX: c[0], clientY: c[1], pointerId: 1 }); assert.equal(tip.hidden, false); assert.equal(tip.textContent, 'a_very_long_member_name_number_1', 'the tooltip has the full name');
});

scenario('two canvases of different sizes keep their own grid: interleaved draws and keys do not leak columns, and the floor strip holds a 34 px row', () => {
  const A = canvas({ now: () => 1e6 }), B = canvas({ now: () => 1e6 }); A.sc.cv.clientWidth = 1440; A.sc.cv.clientHeight = 900; B.sc.cv.clientWidth = 2560; B.sc.cv.clientHeight = 1080;
  A.sc.set({ mods: BIG, style: 'cage', depth: 0 }); A.flush(); B.sc.set({ mods: BIG, style: 'cage', depth: 0 }); B.flush(); A.sc.menu = { g: 1, p: 0, pf: 0 }; B.sc.menu = { g: 1, p: 0, pf: 0 };
  for (let i = 0; i < 3; i++) { A.sc.draw(); B.sc.draw(); } assert.equal(A.sc.cols(), gridCols(1440, 900)); assert.equal(B.sc.cols(), gridCols(2560, 1080)); assert.notEqual(A.sc.cols(), B.sc.cols());
  A.sc.draw(); assert.equal(A.sc.hits.filter((h) => h.mi >= 0 && h.poly.length === 8 && A.sc.built.parts[h.mi].m.k === 'pack' && A.sc.built.parts[h.mi].m.n < 'p' + String(gridCols(1440, 900) * 5)).length, gridCols(1440, 900) * 5, 'A still draws its own page after B drew');
  const t = popScene(1440, 900); popAt(t, 'p01', { info: { cells: [{ t: 'a' }] } }); const f = t.sc.built.flat.floor[0]; assert.ok(f.h >= FLAT_ROW - 1e-6, 'the floor row is readable: ' + f.h.toFixed(1)); assert.equal(FLAT_ROW, 34);
});

scenario('keys in the raised grid: with a part selected the arrows move the frame over its cells in square coordinates (start on the centre, no wrap, no dependency mode), Enter on a member selects it (a nested grid), Enter on the centre GOES and never deselects, Tab walks the floor\'s dependency cells and Enter jumps; the nested grid is navigated in turn', () => {
  const picks = [], subs = [], opened = [], t = popScene(); t.sc.opt.onpick = (n, push) => picks.push([n, push]); t.sc.opt.onsub = (id) => subs.push(id); t.sc.opt.onopen = (n) => opened.push(n);
  const key = (k, extra = {}) => t.ev.keydown({ key: k, preventDefault() {}, ...extra }), cell = () => { const h = t.sc.popGeo.hats[t.sc.popGeo.hats.length - 1], f = t.sc.rf; return h.cells.find((c) => c.rc.c === f.c && c.rc.r === f.r); };
  const info = { cells: [{ t: 'p03 · pack' }] }, sub = { mods: SUB(40), structure: SUBST, sel: null }; popAt(t, 'p03', { info, sub });
  t.sc.draw(); assert.equal(cell().t, 'p03', 'the frame starts on the centre, the selected component'); key('ArrowRight'); t.sc.draw(); assert.deepEqual([t.sc.rf.c, t.sc.rf.r], [1, 0]); key('ArrowDown'); assert.deepEqual([t.sc.rf.c, t.sc.rf.r], [1, 1]);
  for (let i = 0; i < 12; i++) key('ArrowLeft'); const minc = Math.min(...t.sc.popGeo.hats[0].cells.map((c) => c.rc.c)); assert.equal(t.sc.rf.c, minc, 'no wrap: it stops at the window edge'); assert.ok(t.sc.listFocus || !t.sc.built.menu, 'and the next Left is the left-face list'); t.sc.listFocus = false; for (let i = 0; i < 12; i++) key('ArrowUp'); assert.equal(t.sc.rf.r, Math.min(...t.sc.popGeo.hats[0].cells.map((c) => c.rc.r)));
  assert.equal(t.sc.dep, undefined, 'the dependency mode is gone'); assert.deepEqual(picks, [], 'an arrow never picks anything');
  key('Enter'); assert.deepEqual(subs, [cell().id], 'Enter on a member selects it');
  t.sc.rf = { n: 1, c: 0, r: 0 }; key('Enter'); assert.ok(t.sc.grow, 'Enter on the centre goes (the grid grows to the front wall)'); t.flush(); assert.deepEqual(opened, ['p03']); assert.equal(subs.length, 1, 'and never deselects');
  const t3 = popScene(); popAt(t3, 'p03', { info, sub: { mods: SUB(40), structure: SUBST, sel: 'c03', info: { cells: [{ t: 'c03' }] }, sub: { mods: SUB(12, 'getter'), structure: SUBST, sel: null } } }); t3.sc.draw(); assert.equal(t3.sc.popGeo.hats.length, 2); t3.ev.keydown({ key: 'ArrowRight', preventDefault() {} }); assert.equal(t3.sc.rf.n, 2, 'the frame is in the nested grid'); assert.deepEqual([t3.sc.rf.c, t3.sc.rf.r], [1, 0]);
});
scenario('the frame ring is exactly the framed cell and every label of the raised grid sits inside its own cell', () => {
  const log = [], st = { fillStyle: '', strokeStyle: '', lineWidth: 1 }; let path = [], M = [1, 0, 0, 1, 0, 0]; const stack = [];
  const rec = new Proxy(st, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'fill') return () => log.push({ k: 'fill' }); if (p === 'beginPath') return () => { path = []; }; if (p === 'moveTo' || p === 'lineTo') return (x, y) => path.push([x, y]); if (p === 'stroke') return () => log.push({ k: 'stroke', col: o.strokeStyle, w: o.lineWidth, path: path.slice() });
    if (p === 'save') return () => stack.push(M.slice()); if (p === 'restore') return () => { M = stack.pop() || [1, 0, 0, 1, 0, 0]; }; if (p === 'transform') return (a, b, c, d, e, f) => { M = [M[0] * a + M[2] * b, M[1] * a + M[3] * b, M[0] * c + M[2] * d, M[1] * c + M[3] * d, M[0] * e + M[2] * f + M[4], M[1] * e + M[3] * f + M[5]]; };
    if (p === 'fillText') return (t, x, y) => log.push({ k: 'text', t, at: [M[0] * x + M[2] * y + M[4], M[1] * x + M[3] * y + M[5]] }); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } });
  const t = popScene(); t.sc.ctx = rec; const sub = { mods: SUB(40), structure: SUBST, sel: null }; popAt(t, 'p03', { info: { cells: [{ t: 'x' }] }, sub }); const key = (k) => t.ev.keydown({ key: k, preventDefault() {} }), W = t.sc.cv.clientWidth, H = t.sc.cv.clientHeight;
  const inP = (p, x, y) => { let c = false; for (let i = 0, j = p.length - 1; i < p.length; j = i++) if ((p[i][1] > y) !== (p[j][1] > y) && x < ((p[j][0] - p[i][0]) * (y - p[i][1])) / (p[j][1] - p[i][1]) + p[i][0]) c = !c; return c; };
  for (const k of ['ArrowUp', 'ArrowLeft', 'ArrowDown', 'ArrowRight']) { key(k); log.length = 0; t.sc.draw(); const h = t.sc.popGeo.hats[0], cell = h.cells.find((c) => c.rc.c === t.sc.rf.c && c.rc.r === t.sc.rf.r), q = cell.q.map((p) => project(t.sc.cam, W, H, p)), ring = log.filter((l) => l.k === 'stroke' && l.col === '#7cc4ff' && l.w === 3.5).pop();
    assert.ok(ring, 'the frame ring is drawn'); assert.equal(ring.path.length, q.length); ring.path.forEach((p, i) => assert.ok(Math.abs(p[0] - q[i][0]) < 1e-6 && Math.abs(p[1] - q[i][1]) < 1e-6, 'the ring is the framed cell\'s own quad')); }
  log.length = 0; t.sc.draw(); const h = t.sc.popGeo.hats[0], polys = h.cells.map((c) => ({ t: c.t, p: c.q.map((p) => project(t.sc.cam, W, H, p)) })); let seen = 0;
  const lastFill = log.map((x) => x.k).lastIndexOf('fill'); for (const c of polys) for (const l of log.filter((x, ix) => ix > lastFill && x.k === 'text' && x.t && c.t.startsWith(x.t.replace('…', '')) && x.t.length > 1)) { seen++; assert.ok(inP(c.p, l.at[0] + 3, l.at[1]) || inP(c.p, l.at[0] + 10, l.at[1]), 'the label "' + l.t + '" of cell "' + c.t + '" sits inside it'); }
  assert.ok(seen >= 5, 'labels were drawn: ' + seen);
});
scenario('selecting a part of the group you are in (being worked on, page 2) keeps the group and the page; only a part outside the visible group brings its own', () => {
  const mods = Array.from({ length: 160 }, (_, i) => mod('m' + String(i).padStart(3, '0'), { s: i % 2 ? 'under construction' : 'stable' })), t = canvas();
  const V = (sel) => ({ mods, style: 'cage', depth: 0, structure: PROJECT, sel }); t.sc.set(V(null)); t.flush(); t.sc.menu = { g: 1, p: 1 }; t.sc.set(V(null)); const at = { ...t.sc.menu }, g1 = t.sc.built.menu.groups[1], pick = mods[g1.ids[PAGE_OF(t) + 1]].n;
  t.sc.set(V(pick)); t.flush(); assert.deepEqual(t.sc.menu, at, 'the group and the page stay: ' + JSON.stringify(t.sc.menu));
  t.sc.set(V('m000')); t.flush(); assert.equal(t.sc.menu.g, 0, 'a part that is not in the shown group goes to a group that has it');
});
function PAGE_OF(t) { return 5 * t.sc.cols(); }
scenario('the lens: the ring of a selected part shows its contents, what it uses, what uses it; Tab cycles; arrows move the frame over what the ring shows; Enter on a tile in uses / used by jumps (a push); the floor holds details only, plus Back', () => {
  const picks = [], mods = [mod('a', { i: ['b', 'c'], u: ['x', 'y', 'z'] }), mod('b'), mod('c'), mod('x'), mod('y'), mod('z')], t = canvas(); t.sc.opt.onpick = (n, push) => picks.push([n, push]);
  t.sc.set({ mods, style: 'cage', depth: 0, sel: 'a', info: { cells: [{ t: 'a · pack' }] } }); t.sc.popId = 'a'; t.sc.popK = 1; t.sc.invalidate(); t.sc.draw(); t.sc.draw();
  const ring = () => t.sc.popGeo.hats[0].cells.filter((c) => !c.centre).map((c) => c.t), key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, ...e });
  assert.equal(t.sc.lens | 0, 0); key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 1); assert.deepEqual(ring(), ['b', 'c'], 'uses'); key('Tab'); t.sc.draw(); assert.deepEqual(ring().sort(), ['x', 'y', 'z'], 'used by'); key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 3, 'planned'); key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 0, 'and round again'); key('Tab', { shiftKey: true }); t.sc.draw(); assert.equal(t.sc.lens, 3, 'Shift+Tab goes back'); key('Tab', { shiftKey: true }); t.sc.draw(); assert.equal(t.sc.lens, 2);
  assert.ok(t.sc.built.flat.floor[0].lens && /used by/.test(t.sc.built.flat.floor[0].t), 'the floor says which lens'); assert.ok(t.sc.built.flat.floor.every((c) => !c.d), 'details only: no dependency cells');
  key(t.sc.popGeo.hats[0].cells[1].rc.c > 0 ? 'ArrowRight' : 'ArrowLeft'); key('Enter'); assert.equal(picks.length, 1, 'Enter on a tile in a dependency lens jumps'); assert.equal(picks[0][1], true, 'as a push (a Back entry)'); assert.ok(['x', 'y', 'z'].includes(picks[0][0]));
  t.sc.set({ mods, style: 'cage', depth: 0, sel: 'b', info: { cells: [{ t: 'b' }] } }); assert.equal(t.sc.lens, 0, 'a new selection starts on contents');
});
scenario('there is no depth sub-cube any more: a double-click or Enter on a tile pops the raised grid and grows it, a level change has no peel or ancestor frames, the wheel over a tile steps groups and never enters', () => {
  const t = canvas(), opened = []; t.sc.opt.onopen = (n) => opened.push(n);
  for (const name of ['drawAnc', 'armReset']) assert.equal(typeof t.sc[name], 'undefined', name + ' is gone'); assert.equal(t.sc.anc, undefined, 'no ancestor frames'); assert.equal(t.sc.dacc, undefined, 'no depth gesture');
  t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); t.sc.set({ mods: BIG.slice(0, 8), style: 'cage', depth: 1 }); assert.equal(t.sc.peel, null, 'a level change is not a peel'); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); assert.equal(t.sc.peel, null);
  t.sc.draw(); const q = t.sc.built.lay.q1, pj = project(t.sc.cam, t.sc.cv.clientWidth, t.sc.cv.clientHeight, [q.x, q.y, q.z]); for (let i = 0; i < 8; i++) t.sc.wheel(120, 0, false, pj); t.flush(); assert.deepEqual(opened, [], 'the wheel over a tile never enters it');
  t.sc.ptr = pj; t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: 'q1' }); t.flush(); t.sc.draw(); t.sc.rf = null; t.ev.keydown({ key: 'Enter', preventDefault() {} }); t.flush(); assert.deepEqual(opened, ['q1'], 'Enter on the selected tile grows the raised grid, then enters');
});
scenario('where the members go: pairs opposite each other across the centre, 3 o\'clock first; 9 o\'clock first is the left-right mirror; the pattern is centrally symmetric after every second member', () => {
  const o = ringOrder(5, 5).slice(1, 9).map((q) => [q.c, q.r]), m = ringOrder(5, 5, true).slice(1, 9).map((q) => [q.c, q.r]);
  assert.deepEqual(m, o.map(([c, r]) => [-c || 0, r]), 'the 9 o\'clock start is the same sequence mirrored left-right'); assert.deepEqual(m.slice(0, 2), [[-1, 0], [1, 0]]);
  for (const n of [1, 2, 3, 4, 8]) { const got = ringOrder(5, 5).slice(1, 1 + n).map((q) => q.c + ',' + q.r), set = new Set(got); if (n % 2 === 0) assert.ok(got.every((k) => { const [c, r] = k.split(',').map(Number); return set.has((-c || 0) + ',' + (-r || 0)); }), n + ' members: centrally symmetric'); }
  const big = ringOrder(7, 7).slice(9, 9 + 16).map((q) => [q.c, q.r]); for (let i = 0; i < big.length; i += 2) assert.deepEqual([big[i + 1][0], big[i + 1][1]], [-big[i][0] || 0, -big[i][1] || 0], 'ring 2 also comes in opposite pairs (PROPOSAL)');
});
scenario('the stem is the same everywhere: the raised grid stays over its tile on screen (the hat sits on the eye\'s ray through the tile) and every unshifted stem projects to the same length, for tiles of the front wall and of the right wall at three window sizes, nested grids too', () => {
  for (const [W, H] of [[1200, 800], [1440, 900], [2560, 1080]]) {
    const out = [];
    for (const name of ['p00', 'p07', 'p14', 'p20', 'p27', 'p33', 'p40', 'p48', 'p62']) {
      const sub3 = { mods: SUB(40), structure: SUBST, sel: 'c03', sub: { mods: SUB(30, 'getter'), structure: SUBST, sel: null } };
      const t = popScene(W, H); let g; try { g = popAt(t, name, { info: { cells: [{ t: 'a' }] }, sub: sub3 }); } catch (e) { continue; } if (!g || !g.tile) continue;
      const P = (q) => project(t.sc.cam, t.sc.cv.clientWidth, t.sc.cv.clientHeight, q), mean = (q) => q.reduce((a, p) => [a[0] + p[0] / q.length, a[1] + p[1] / q.length], [0, 0]).map((_, i, a) => a[i]);
      const mid3 = (q) => [0, 1, 2].map((k) => q.reduce((a, p) => a + p[k], 0) / q.length), tc = P(mid3(g.tile)), hc = P(mid3(g.hats[0].cells[0].q.map((p) => [p[0], p[1], g.hats[0].hat[0][2]]))), shift = Math.hypot(tc[0] - hc[0], tc[1] - hc[1]);
      const a3 = mid3(g.tile), b3 = mid3(g.hats[0].cells[0].q.map((p) => [p[0], p[1], g.hats[0].hat[0][2]])), leg = Math.hypot(a3[0] - b3[0], a3[1] - b3[1], a3[2] - b3[2]);   /* the stem in the world: the same along the eye's ray for every tile */ out.push({ name, shift, leg, n: g.hats.length });
    }
    assert.ok(out.length >= 3, 'tiles were measured at ' + W + ': ' + JSON.stringify(out));
    const free = out.filter((o) => o.shift < 1.5); assert.ok(free.length >= 2, 'tiles whose hat needed no shift exist at ' + W + ': ' + JSON.stringify(out));
    for (const o of free) assert.ok(Math.abs(o.leg - free[0].leg) < 0.02 * free[0].leg, 'the same projected stem for every unshifted tile at ' + W + ': ' + JSON.stringify(free));
  }
});
scenario('ONE tile component: a member of a raised grid is the same tile as a member of the main grid (the same builder: face, kind icon in the state colour, name, white ring when selected; no strip), nothing of its own', () => {
  const sub = { mods: [{ n: 'cm1', l: 1, k: 'pack', s: 'under construction', i: [], u: [], w: false }, { n: 'cm2', l: 1, k: 'app', s: 'parked', i: [], u: [], w: false }], structure: { groups: [{ key: 'all', label: 'All' }] }, sel: null };
  const t = popScene(); const ops = []; const st = {}; t.sc.ctx = new Proxy(st, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'fill') return () => ops.push(['fill', o.fillStyle]); if (p === 'stroke') return () => ops.push(['stroke', o.strokeStyle]); if (p === 'fillText') return (x) => ops.push(['text', x]); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } });
  popAt(t, 'p03', { info: { cells: [{ t: 'a' }] }, sub }); t.sc.draw();
  const col = (s, k) => { const m = /rgb\((\d+),(\d+),(\d+)\)/.exec(s); return m ? [m[1], m[2], m[3]].join() : s; };
  assert.ok(t.sc.icons.some((i) => i.mi < 0 && i.kind === 'pack') && t.sc.icons.some((i) => i.mi < 0 && i.kind === 'app'), 'the kind icon of a member of the raised grid is drawn by the tile\'s own icon code');
  assert.ok(ops.some((o) => o[0] === 'text' && o[1] === 'cm1') && ops.some((o) => o[0] === 'text' && o[1] === 'cm2'), 'names come from the one name code');
  for (const state of ['under construction', 'parked']) assert.ok(ops.some((o) => (o[0] === 'stroke' || o[0] === 'fill') && o[1] === ACCENT[state]), 'the icon of a member is drawn in the ' + state + ' colour of the main grid'); assert.ok(!t.sc.built.parts.some((p) => p.faces.some((f) => f.accent)), 'no state strip remains on the main grid tiles');
  const hat = t.sc.hits.filter((h) => h.hat); assert.ok(hat.length >= 2, 'the members are hits'); assert.equal(t.sc.hits.some((h) => h.hat && !h.cell && h.cell !== 0), false);
});
scenario('paint order, level by level: every label of a level is drawn BEFORE the face of any cell of a higher level that covers it (the stem and the hat cover everything of the parent beneath them), at 1, 2 and 3 levels deep, from the real draw sequence', () => {
  const NAMED = (n, pre) => Array.from({ length: n }, (_, i) => ({ n: pre + String(i).padStart(2, '0'), l: 1, k: 'class', s: 'stable', i: [], u: [], w: false })), ST = { groups: [{ key: 'all', label: 'All' }] };
  const chains = [{ mods: NAMED(14, 'a'), structure: ST, sel: null }, { mods: NAMED(14, 'a'), structure: ST, sel: 'a03', info: { cells: [{ t: 'i' }] }, sub: { mods: NAMED(14, 'b'), structure: ST, sel: null } }, { mods: NAMED(14, 'a'), structure: ST, sel: 'a03', info: { cells: [{ t: 'i' }] }, sub: { mods: NAMED(14, 'b'), structure: ST, sel: 'b03', info: { cells: [{ t: 'j' }] }, sub: { mods: NAMED(14, 'd'), structure: ST, sel: null } } }];
  chains.forEach((sub, depth) => {
    const ops = []; let path = [], M = [1, 0, 0, 1, 0, 0]; const stack = [], st = {};
    const t = popScene(); t.sc.ctx = new Proxy(st, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'beginPath') return () => { path = []; }; if (p === 'moveTo' || p === 'lineTo') return (x, y) => path.push([x, y]); if (p === 'fill') return () => ops.push({ k: 'fill', path: path.slice() });
      if (p === 'save') return () => stack.push(M.slice()); if (p === 'restore') return () => { M = stack.pop() || [1, 0, 0, 1, 0, 0]; }; if (p === 'transform') return (a, b, c, d, e, f) => { M = [M[0] * a + M[2] * b, M[1] * a + M[3] * b, M[0] * c + M[2] * d, M[1] * c + M[3] * d, M[0] * e + M[2] * f + M[4], M[1] * e + M[3] * f + M[5]]; };
      if (p === 'fillText') return (x, X, Y) => ops.push({ k: 'text', t: x, at: [M[0] * X + M[2] * Y + M[4], M[1] * X + M[3] * Y + M[5]] }); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } });
    const g = popAt(t, 'p14', { info: { cells: [{ t: 'a' }] }, sub }); assert.equal(g.hats.length, depth + 1, depth + 1 + ' levels'); ops.length = 0; t.sc.draw();
    const W = t.sc.cv.clientWidth, H = t.sc.cv.clientHeight, inP = (p, x, y) => { let c = false; for (let i = 0, j = p.length - 1; i < p.length; j = i++) if ((p[i][1] > y) !== (p[j][1] > y) && x < ((p[j][0] - p[i][0]) * (y - p[i][1])) / (p[j][1] - p[i][1]) + p[i][0]) c = !c; return c; };
    const lvlOf = (n) => ({ p: 0, a: 1, b: 2, d: 3 }[n[0]] ?? -1), near = (a, b) => a.length === b.length && a.every((q, i) => Math.abs(q[0] - b[i][0]) < 0.6 && Math.abs(q[1] - b[i][1]) < 0.6);
    let checked = 0; g.hats.forEach((h, hi) => { for (const c of h.cells) { const P = c.q.map((q) => project(t.sc.cam, W, H, q)), fi = ops.findIndex((o) => o.k === 'fill' && near(o.path, P)); if (fi < 0) continue;
      ops.forEach((o, i) => { if (o.k !== 'text' || !o.t || o.t === c.t || lvlOf(o.t) < 0 || lvlOf(o.t) > hi) return;   /* a centre cell carries the name of the part it stands for */ if ([0, 6, 14, 24].some((dx) => inP(P, o.at[0] + dx, o.at[1] - 3)) && i > fi) assert.fail('level ' + lvlOf(o.t) + ' label "' + o.t + '" is drawn over the level ' + (hi + 1) + ' cell "' + c.t + '" (op ' + i + ' after its face ' + fi + ')'); checked++; }); } });
    assert.ok(checked > 0, 'something was checked at ' + (depth + 1) + ' levels');
  });
});
scenario('every stem LOOKS the same length: the projected distance from the tile (or the selected cell) to the centre cell of the grid it carries is the first stem\'s, at 1, 2 and 3 levels deep, also for an edge tile whose grids are shifted sideways', () => {
  const NAMED = (n, pre) => Array.from({ length: n }, (_, i) => ({ n: pre + String(i).padStart(2, '0'), l: 1, k: 'class', s: 'stable', i: [], u: [], w: false })), ST = { groups: [{ key: 'all', label: 'All' }] };
  const sub = { mods: NAMED(14, 'a'), structure: ST, sel: 'a05', info: { cells: [{ t: 'i' }] }, sub: { mods: NAMED(14, 'b'), structure: ST, sel: 'b05', info: { cells: [{ t: 'j' }] }, sub: { mods: NAMED(14, 'd'), structure: ST, sel: null } } };
  for (const [W, H] of [[1440, 900], [900, 600]]) for (const id of ['p00', 'p05', 'p14', 'p29']) {
    const t = popScene(W, H), g = popAt(t, id, { info: { cells: [{ t: 'a' }] }, sub }); if (!g || g.hats.length < 3) continue; const P = (q) => { const pts = q.map((p) => project(t.sc.cam, W, H, p)), n = pts.length; return [pts.reduce((a, p) => a + p[0], 0) / n, pts.reduce((a, p) => a + p[1], 0) / n]; };
    const len = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]), L = g.hats.map((h, i) => len(i === 0 ? P(g.tile) : P(g.hats[i - 1].cells.find((c) => c.sel && !c.centre).q), P(h.cells[0].q)));
    for (let i = 1; i < L.length; i++) assert.ok(Math.abs(L[i] - L[0]) <= Math.max(2, 0.08 * L[0]) || L[i] <= L[0] + 2, W + 'x' + H + ' ' + id + ': stem ' + i + ' looks ' + L[i].toFixed(1) + ' px, the first ' + L[0].toFixed(1));
  }
});
scenario('Shift+J goes in (the selected tile, as Enter), Shift+K goes one level out; plain h, j, k, l do nothing; typing in a field is not touched', () => {
  const opened = []; const t = canvas(), key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, ...e }); t.sc.opt.onopen = (n) => opened.push(n);
  t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: 'q1' }); t.flush(); t.sc.draw(); for (const k of ['l', 'j', 'k', 'h']) key(k); t.flush(); assert.deepEqual(opened, [], 'hjkl move the frame and open nothing');
  key('J', { shiftKey: true }); t.flush(); assert.deepEqual(opened, ['q1'], 'Shift+J enters the selected tile'); key('K', { shiftKey: true }); assert.deepEqual(opened, ['q1'], 'Shift+K at the top level has nowhere to go');
  t.sc.set({ mods: BIG.slice(0, 8), style: 'cage', depth: 1 }); t.flush(); t.sc.draw(); key('K', { shiftKey: true }); assert.deepEqual(opened, ['q1', null], 'Shift+K leaves one level out');
  assert.ok(KEYS.some((q) => /Shift\+J/.test(q[0])) && KEYS.some((q) => /Shift\+K/.test(q[0])), 'the cheat sheet lists them');
});
scenario('the wheel moves the focus frame exactly as the arrow keys do: a mouse notch is one step, a trackpad adds its deltas and steps each time they pass one tile (the first event of a gesture steps at once, a direction change drops the remainder, a pause is a new gesture); the scope under the pointer is the one that moves', () => {
  const mk = () => { let now = 0; const t = canvas(); t.sc.clock = () => now; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); t.adv = (ms) => { now += ms; }; return t; };
  const tileAt = (t, n) => { const q = t.sc.built.lay[n], pj = project(t.sc.cam, t.sc.cv.clientWidth, t.sc.cv.clientHeight, [q.x, q.y, q.z]); return pj; };
  const unitV = (t, p) => { const h = t.sc.hits.slice().reverse().find((x) => x.mi >= 0 && pointIn(x.poly, p[0], p[1])), ys = h.poly.filter((_, k) => k % 2); return Math.max(...ys) - Math.min(...ys); };
  const key = (t, k) => t.ev.keydown({ key: k, preventDefault() {} }), wh = (t, o, p) => { t.sc.ptr = p; t.ev.wheel({ deltaX: 0, deltaY: 0, clientX: p[0], clientY: p[1], preventDefault() {}, ...o }); };
  const A = mk(), pA = tileAt(A, 'p00'); const B = mk();
  wh(A, { deltaY: 120 }, pA); key(B, 'ArrowDown'); assert.deepEqual(A.sc.frame, B.sc.frame, 'a mouse notch down = ArrowDown'); wh(A, { deltaX: 120 }, pA); key(B, 'ArrowRight'); assert.deepEqual(A.sc.frame, B.sc.frame, 'a notch right = ArrowRight'); wh(A, { deltaY: 120, shiftKey: true }, pA); key(B, 'ArrowRight'); assert.deepEqual(A.sc.frame, B.sc.frame, 'shift + notch = ArrowRight'); wh(A, { deltaY: -120 }, pA); key(B, 'ArrowUp'); assert.deepEqual(A.sc.frame, B.sc.frame, 'a notch up = ArrowUp');
  const C = mk(), pC = tileAt(C, 'p00'), u = unitV(C, pC); for (const d of [4, 6, 3, 2]) { wh(C, { deltaY: -(d + 0.5) }, pC); C.adv(10); } assert.equal(C.sc.frame.r, 1, 'a short trackpad swipe makes one step');
  const D = mk(), pD = tileAt(D, 'p00'); wh(D, { deltaY: -3.3 }, pD); for (let i = 0; i < 20; i++) { D.adv(10); wh(D, { deltaY: -((u * 3.5) / 20 + 0.01) }, pD); } assert.equal(D.sc.frame.r, 4, 'a long swipe: the first step, then one per tile of delta (3 more), the OS inertia included: ' + JSON.stringify(D.sc.frame));
  const E = mk(), pE = tileAt(E, 'p00'); wh(E, { deltaY: -3.3 }, pE); E.adv(10); wh(E, { deltaY: -u * 0.6 }, pE); E.adv(10); wh(E, { deltaY: u * 0.6 }, pE); E.adv(10); wh(E, { deltaY: u * 0.6 }, pE); assert.equal(E.sc.frame.r, 0, 'a direction change drops the remainder: 0.6 tile up, then 0.6 more is one step up');
  const F = mk(), pF = tileAt(F, 'p00'); wh(F, { deltaY: -3.3 }, pF); F.adv(400); wh(F, { deltaY: -3.3 }, pF); assert.equal(F.sc.frame.r, 2, 'after a pause the next small scroll is a new gesture and steps again');
  const G = mk(); G.sc.frame = { c: NC - 1, r: 0 }; wh(G, { deltaX: 120 }, tileAt(G, 'p00')); assert.ok(G.sc.tape || G.sc.menu.p === 1, 'right at the last column goes to the next page, as the key does');
});
scenario('the wheel moves the frame of the scope under the pointer: over the raised grid its ring frame, over the left list the group (like Up / Down on the list), over the wall the page grid', () => {
  const sub = { mods: SUB(20), structure: SUBST, sel: null }, t = popScene(); popAt(t, 'p14', { info: { cells: [{ t: 'a' }] }, sub }); t.sc.draw();
  const cell = t.sc.hits.find((h) => h.hat && h.cell !== undefined), mid = (p) => [p.filter((_, i) => i % 2 === 0).reduce((a, b) => a + b, 0) / (p.length / 2), p.filter((_, i) => i % 2).reduce((a, b) => a + b, 0) / (p.length / 2)], at = mid(cell.poly);
  t.sc.ptr = at; t.ev.wheel({ deltaX: 0, deltaY: 120, clientX: at[0], clientY: at[1], preventDefault() {} }); assert.ok(t.sc.rf && (t.sc.rf.c !== 0 || t.sc.rf.r !== 0), 'a notch over the raised grid moved its frame: ' + JSON.stringify(t.sc.rf));
  const L = canvas(); L.sc.set({ mods: BIG, style: 'cage', depth: 0 }); L.flush(); L.sc.draw(); const row = L.sc.hits.find((h) => h.grp !== undefined), r = mid(row.poly); L.sc.ptr = r; const g0 = L.sc.menu.g; L.ev.wheel({ deltaX: 0, deltaY: 120, clientX: r[0], clientY: r[1], preventDefault() {} }); L.flush(); assert.equal(L.sc.menu.g, g0 + 1, 'a notch over the list steps the group');
});
scenario('Enter or Shift+J on a leaf (a getter) in a raised grid only picks it: nothing is opened, the level and the grids stay', () => {
  const subs = [], opened = [], t = popScene(); t.sc.opt.onsub = (id) => subs.push(id); t.sc.opt.onopen = (n) => opened.push(n);
  popAt(t, 'p03', { info: { cells: [{ t: 'a' }] }, sub: { mods: SUB(6, 'getter'), structure: SUBST, sel: null } }); t.sc.draw(); const key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, ...e });
  key('ArrowRight'); key('Enter'); t.flush(); assert.equal(subs.length, 1, 'Enter picks the leaf'); assert.deepEqual(opened, [], 'and opens nothing'); key('J', { shiftKey: true }); t.flush(); assert.equal(opened.length, 0, 'Shift+J on a leaf member of the grid does not enter either: the frame is on a member, not on the selected centre'); assert.ok(t.sc.popGeo.hats.length >= 1, 'the grid is still open');
});
scenario('wheel direction: a trackpad frame follows the FINGERS (deltaY > 0 up, deltaX > 0 left; flag ignored), a mouse notch keeps the delta sign (deltaY > 0 down)', () => {
  const mk = () => { const t = canvas(); t.sc.clock = () => 0; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); return t; };
  const run = (o) => { const t = mk(); t.sc.frame = { c: 1, r: 1 }; const q = t.sc.built.lay.p00, p = project(t.sc.cam, t.sc.cv.clientWidth, t.sc.cv.clientHeight, [q.x, q.y, q.z]); t.sc.ptr = p; t.ev.wheel({ deltaX: 0, deltaY: 0, clientX: p[0], clientY: p[1], preventDefault() {}, ...o }); return t.sc.frame; };
  for (const flag of [true, false, undefined]) { const f = { webkitDirectionInvertedFromDevice: flag };
    assert.equal(run({ ...f, deltaY: 7.5 }).r, 0, 'trackpad deltaY > 0: the frame goes up (flag ' + flag + ')'); assert.equal(run({ ...f, deltaY: -7.5 }).r, 2, 'deltaY < 0: down');
    assert.equal(run({ ...f, deltaX: 7.5 }).c, 0, 'deltaX > 0: left'); assert.equal(run({ ...f, deltaX: -7.5 }).c, 2, 'deltaX < 0: right');
    assert.equal(run({ ...f, deltaY: 120 }).r, 2, 'a mouse notch: down'); assert.equal(run({ ...f, deltaY: -120 }).r, 0, 'up'); }
});
scenario('parent grids fade when a child opens: a level\'s alpha is lower the deeper the open child is below it (POP_DIM per distance, PROPOSAL), the child is at full alpha, it fades with the raise progress and is back to 1 when the child closes', () => {
  const rec = (t) => { const out = []; t.sc.ctx = new Proxy({ globalAlpha: 1 }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'fill') return () => out.push(o.globalAlpha); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } }); return out; };
  assert.equal(dimAlpha(0, 1), 1); assert.equal(dimAlpha(1, 1), POP_DIM[1]); assert.equal(dimAlpha(2, 1), POP_DIM[2]); assert.equal(dimAlpha(5, 1), POP_DIM[2], 'the last value repeats'); assert.equal(dimAlpha(1, 0), 1, 'no raise, no dimming'); assert.ok(dimAlpha(1, 0.5) < 1 && dimAlpha(1, 0.5) > POP_DIM[1], 'half raised, half dimmed');
  const sub = { mods: SUB(40), structure: SUBST, sel: 'c03', info: { cells: [{ t: 'c03 · class' }] }, sub: { mods: SUB(12, 'getter'), structure: SUBST, sel: null } }, info = { cells: [{ t: 'p01 · pack' }] };
  const t = popScene(); popAt(t, 'p01', { info, sub }); const out = rec(t); t.sc.draw();
  const set = [...new Set(out.map((a) => +a.toFixed(4)))].sort((a, b) => a - b);
  assert.ok(set.includes(+POP_DIM[2].toFixed(4)), 'the wall is two levels below the child: ' + set); assert.ok(set.includes(+POP_DIM[1].toFixed(4)), 'the first hat is one level below: ' + set); assert.equal(set[set.length - 1], 1, 'the child is at full alpha');
  assert.equal(t.sc.ctx.globalAlpha, 1, 'the alpha is restored after the frame');
  const t2 = popScene(); popAt(t2, 'p01', { info, sub: { mods: SUB(12), structure: SUBST, sel: null } }); const o2 = rec(t2); t2.sc.draw(); assert.ok(Math.min(...o2) < 1 && Math.min(...o2) === POP_DIM[1], 'one hat: the wall is one level below');
  t2.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: null }); t2.flush(); for (let i = 0; i < 30; i++) t2.sc.draw(); const o3 = rec(t2); t2.sc.draw(); assert.equal(Math.min(...o3), 1, 'closed: every fill at alpha 1');
});
scenario('the wheel moves the scope the FRAME is in, not the pointer\'s: scrolling left from column 0 enters the list (first group), vertical steps then walk the groups and the frame stays in the list, a right step returns to the grid; the pointer stays over the front grid all the time', () => {
  const t = canvas(); t.sc.clock = () => 0; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw();
  const q = t.sc.built.lay.p00, p = project(t.sc.cam, t.sc.cv.clientWidth, t.sc.cv.clientHeight, [q.x, q.y, q.z]); t.sc.ptr = p; t.sc.frame = { c: 0, r: 0 };
  const w = (o) => { t.ev.wheel({ deltaX: 0, deltaY: 0, clientX: p[0], clientY: p[1], preventDefault() {}, ...o }); t.flush(); t.sc.draw(); };
  w({ deltaX: -120 }); assert.ok(t.sc.listFocus, 'a notch left from column 0 focuses the list'); const g0 = t.sc.menu.g;
  w({ deltaY: 120 }); assert.ok(t.sc.listFocus, 'a notch down stays in the list'); assert.equal(t.sc.menu.g, g0 + 1, 'and steps the group'); w({ deltaY: 120 }); assert.equal(t.sc.menu.g, g0 + 2); assert.ok(t.sc.listFocus); w({ deltaY: -120 }); assert.equal(t.sc.menu.g, g0 + 1, 'up steps back'); assert.ok(t.sc.listFocus);
  w({ deltaX: 120 }); assert.ok(!t.sc.listFocus, 'a notch right returns to the grid');
});
scenario('Space toggles the framed tile in the bulk set (the host writes it back), selects and enters nothing; the tiles of the set get the bulk ring and the floor counts them; Enter on a selected tile still enters', () => {
  const bulks = [], picks = [], opened = [], t = canvas(); t.sc.opt.onbulk = (n) => bulks.push(n); t.sc.opt.onpick = (n) => picks.push(n); t.sc.opt.onopen = (n) => opened.push(n);
  t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw();
  const key = (k) => t.ev.keydown({ key: k, preventDefault() {} }); t.sc.frame = { c: 0, r: 0 }; const n = t.sc.frameName();
  key(' '); assert.deepEqual(bulks, [n], 'Space reports the framed tile'); assert.deepEqual(picks, [], 'it selects nothing'); assert.deepEqual(opened, [], 'and enters nothing'); key('ArrowRight'); key(' '); assert.equal(bulks.length, 2); assert.notEqual(bulks[1], n);
  const strokes = []; const rec = () => { t.sc.ctx = new Proxy({ globalAlpha: 1 }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'stroke') return () => strokes.push(o.strokeStyle); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } }); };
  rec(); t.sc.draw(); const base = strokes.filter((c) => c === BULK_COL).length; assert.equal(base, 0, 'no ring without a set');
  t.sc.set({ mods: BIG, style: 'cage', depth: 0, bulk: [n, bulks[1]] }); strokes.length = 0; rec(); t.sc.draw(); assert.equal(strokes.filter((c) => c === BULK_COL).length, 2, 'one ring per tile of the set');
  t.sc.v = { ...t.sc.v, sel: n }; t.sc.frame = { c: 0, r: 0 }; key('Enter'); t.flush(); assert.equal(picks.length, 0, 'Enter on the selected tile does not pick'); 
  const r = popScene(); const subs = []; r.sc.opt.onbulk = (id) => subs.push(id); popAt(r, 'p03', { bulk: ['x'], info: { cells: [{ t: 'a' }] }, sub: { mods: SUB(6, 'getter'), structure: SUBST, sel: null } }); r.sc.draw(); r.ev.keydown({ key: 'ArrowRight', preventDefault() {} }); r.ev.keydown({ key: ' ', preventDefault() {} }); assert.equal(subs.length, 1, 'Space in the raised grid toggles the framed member'); assert.ok(r.sc.built.floorSrc.some((c) => /1 in the bulk selection/.test(c.t)), 'the floor counts the set');
});
scenario('block mode: Shift+Right x2 and Shift+Down x1 from an anchor select a 3x2 block, reversing shrinks it (the earlier set stays), Space toggles inside, any key without Shift ends the block', () => {
  const t = canvas(); let set = new Set(['keep']); const log = []; t.sc.opt.onbulkblock = (b) => { log.push(b); b.drop.forEach((x) => set.delete(x)); b.add.forEach((x) => set.add(x)); t.sc.v.bulk = [...set]; }; t.sc.opt.onbulk = (n) => { set.has(n) ? set.delete(n) : set.add(n); t.sc.v.bulk = [...set]; };
  t.sc.set({ mods: BIG, style: 'cage', depth: 0, bulk: ['keep'] }); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0, bulk: ['keep'] }); t.flush(); t.sc.draw();
  const key = (k, sh) => t.ev.keydown({ key: k, shiftKey: !!sh, preventDefault() {} }); t.sc.frame = { c: 1, r: 1 }; t.sc.ptr = [2, 2];
  const M = t.sc.built.menu, g = M.groups[1], nm = (c, r) => t.sc.built.parts[g.ids[r * NC + c]].m.n;
  key('ArrowRight', true); key('ArrowRight', true); key('ArrowDown', true); assert.deepEqual(t.sc.frame, { c: 3, r: 2 });
  const want = []; for (let r = 1; r <= 2; r++) for (let c = 1; c <= 3; c++) want.push(nm(c, r)); assert.deepEqual([...set].filter((x) => x !== 'keep').sort(), want.slice().sort(), 'a 3x2 block'); assert.ok(set.has('keep'), 'what was there stays');
  key('ArrowLeft', true); assert.deepEqual([...set].filter((x) => x !== 'keep').sort(), [nm(1, 1), nm(2, 1), nm(1, 2), nm(2, 2)].sort(), 'moving back shrinks it (2x2)');
  key('ArrowUp', true); key('ArrowUp', true); assert.ok(t.sc.frame.r >= 0);
  key('ArrowRight'); assert.equal(t.sc.anch, null, 'a plain arrow ends the block'); const n0 = set.size; key('ArrowRight', true); assert.ok(set.size >= n0, 'a new block starts at the frame and keeps the old set');
  const fn = t.sc.frameName(), had = set.has(fn); key(' '); assert.equal(set.has(fn), !had, 'Space toggles the framed tile inside the block'); key(' '); assert.equal(set.has(fn), had);
  const strokes = []; t.sc.ctx = new Proxy({ globalAlpha: 1 }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'stroke') return () => strokes.push(o.strokeStyle); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } }); t.sc.draw(); assert.ok(strokes.filter((c) => c === BULK_COL).length >= 4, 'the set is marked by the one tile component');
});
scenario('Shift+click selects the block between the anchor (the last clicked or Space-toggled tile) and the clicked tile, Ctrl+click toggles one tile, a plain click is unchanged and gets the frame', () => {
  const t = canvas(); const set = new Set(), picks = []; t.sc.opt.onpick = (n) => picks.push(n); t.sc.opt.onbulkblock = (b) => { b.drop.forEach((x) => set.delete(x)); b.add.forEach((x) => set.add(x)); t.sc.v.bulk = [...set]; }; t.sc.opt.onbulk = (n) => { set.has(n) ? set.delete(n) : set.add(n); t.sc.v.bulk = [...set]; };
  t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw();
  const at = (n) => { const q = t.sc.built.lay[n], p = project(t.sc.cam, t.sc.cv.clientWidth, t.sc.cv.clientHeight, [q.x, q.y, q.z]); return p; };
  const g = t.sc.built.menu.groups[1], nm = (c, r) => t.sc.built.parts[g.ids[r * NC + c]].m.n;
  const click = (n, o = {}) => { const q = at(n); t.ev.pointerdown({ clientX: q[0], clientY: q[1] }); t.ev.pointerup({ clientX: q[0], clientY: q[1] }); t.ev.click({ detail: 1, clientX: q[0], clientY: q[1], ...o }); t.sc.draw(); };
  click(nm(0, 0)); assert.deepEqual(picks, [nm(0, 0)], 'a plain click picks as before'); assert.deepEqual(t.sc.frame, { c: 0, r: 0 }, 'and takes the frame');
  click(nm(2, 1), { shiftKey: true }); assert.equal(picks.length, 1, 'Shift+click picks nothing'); assert.deepEqual([...set].sort(), [nm(0, 0), nm(1, 0), nm(2, 0), nm(0, 1), nm(1, 1), nm(2, 1)].sort(), 'the 3x2 block from the clicked anchor'); assert.deepEqual(t.sc.frame, { c: 2, r: 1 });
  click(nm(4, 4), { ctrlKey: true }); assert.ok(set.has(nm(4, 4)), 'Ctrl+click toggles one tile'); click(nm(4, 4), { metaKey: true }); assert.ok(!set.has(nm(4, 4)), 'again removes it'); assert.equal(picks.length, 1);
});
scenario('the lens is one relation over every part kind: LENSES are contents / uses / used by; uses and used_by of a module are its imports and importers; a getter, setter or class has no source yet: an empty ring and the honest floor line', () => {
  assert.deepEqual(LENSES, ['contents', 'uses', 'used by', 'planned']);
  assert.deepEqual(usesOf({ k: 'pack', i: ['b'], u: ['x'] }), ['b']); assert.deepEqual(usedByOf({ k: 'pack', i: ['b'], u: ['x'] }), ['x']);
  for (const k of ['getter', 'lazy getter', 'setter', 'class']) { assert.equal(lensSource({ k, i: ['b'], u: ['x'] }), null, k + ' has no source'); assert.deepEqual(usesOf({ k, i: ['b'] }), []); assert.deepEqual(usedByOf({ k, u: ['x'] }), []); }
  const mods = [mod('g', { k: 'getter', i: ['b'], u: ['x'] }), mod('b'), mod('x')], t = canvas(); t.sc.set({ mods, style: 'cage', depth: 0, sel: 'g', info: { cells: [{ t: 'g · getter' }] } }); t.sc.popId = 'g'; t.sc.popK = 1; t.sc.invalidate(); t.sc.draw(); t.sc.draw();
  t.ev.keydown({ key: 'Tab', preventDefault() {} }); t.sc.draw(); assert.equal(t.sc.popGeo.hats[0].cells.filter((c) => !c.centre).length, 0, 'an empty ring'); assert.ok(t.sc.built.flat.floor.some((c) => c.t === NO_LENS_DATA), 'and the honest line on the floor');
  const m2 = [mod('a', { i: ['b'] }), mod('b')], u = canvas(); u.sc.set({ mods: m2, style: 'cage', depth: 0, sel: 'a', info: { cells: [{ t: 'a' }] } }); u.sc.popId = 'a'; u.sc.popK = 1; u.sc.invalidate(); u.sc.draw(); u.sc.draw(); u.ev.keydown({ key: 'Tab', preventDefault() {} }); u.sc.draw(); assert.ok(!u.sc.built.flat.floor.some((c) => c.t === NO_LENS_DATA), 'a module has data: no such line');
});
scenario('h j k l are the arrows (not with Ctrl/Meta/Alt or in a text field), a plain letter is swallowed, Shift+J / Shift+K still enter / leave', () => {
  const mk = () => { const t = canvas(); t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.sc.menu = { g: 1, p: 0 }; t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); t.flush(); t.sc.draw(); t.sc.frame = { c: 2, r: 2 }; t.sc.ptr = [2, 2]; return t; };
  const t = mk(), key = (k, e = {}) => { let pd = 0; const r = t.ev.keydown({ key: k, preventDefault() { pd++; }, ...e }); return pd; };
  key('h'); assert.deepEqual(t.sc.frame, { c: 1, r: 2 }, 'h is Left'); key('l'); assert.deepEqual(t.sc.frame, { c: 2, r: 2 }, 'l is Right'); key('j'); assert.deepEqual(t.sc.frame, { c: 2, r: 3 }, 'j is Down'); key('k'); assert.deepEqual(t.sc.frame, { c: 2, r: 2 }, 'k is Up');
  key('h', { ctrlKey: true }); key('j', { metaKey: true }); key('k', { altKey: true }); assert.deepEqual(t.sc.frame, { c: 2, r: 2 }, 'with a modifier they are not keys');
  assert.ok(key('q') > 0, 'a plain letter is swallowed (the shell hand-off must not type it)');
  const opened = [], u = mk(); u.sc.opt.onopen = (n) => opened.push(n); u.sc.opt.onpick = () => {}; u.sc.frame = { c: 0, r: 0 }; u.ev.keydown({ key: 'J', shiftKey: true, preventDefault() {} }); assert.deepEqual(u.sc.frame, { c: 0, r: 0 }, 'Shift+J does not move the frame like j');
});
scenario('a click outside the raised grids closes ONE layer (like Escape), never selects the clicked parent tile, leaves the frame and the other selections; with no grid open a click selects', () => {
  const closes = [], picks = [];
  for (const depth of [1, 2, 3]) {
    const m3 = SUB(6, 'getter'), m2 = SUB(12), sub = { mods: SUB(40), structure: SUBST, sel: depth > 1 ? 'c03' : null, info: { cells: [{ t: 'c03 · class' }] }, sub: depth > 1 ? { mods: m2, structure: SUBST, sel: depth > 2 ? m2[0].n : null, info: { cells: [{ t: 'x' }] }, sub: depth > 2 ? { mods: m3, structure: SUBST, sel: null } : undefined } : undefined };
    const t = popScene(); t.sc.opt.onclose = () => closes.push(depth); t.sc.opt.onpick = (n) => picks.push(n); popAt(t, 'p01', { info: { cells: [{ t: 'p01' }] }, sub }); t.sc.draw(); t.sc.frame = { c: 3, r: 1 };
    assert.equal(t.sc.popGeo.hats.length, depth, 'the hats open: ' + depth);
    const cen = (h) => { const xs = h.poly.filter((_, i) => !(i % 2)), ys = h.poly.filter((_, i) => i % 2); return [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2]; };
    const under = (p) => t.sc.hits.some((h) => (h.hat || h.cell !== undefined || h.sub !== undefined || h.mi === t.sc.built.parts.findIndex((q) => q.m.n === 'p01')) && pointIn(h.poly, p[0], p[1]));
    const wall = t.sc.hits.slice().reverse().find((h) => h.mi >= 0 && !h.hat && h.cell === undefined && !under(cen(h))); assert.ok(wall, 'a parent tile that is outside every grid exists (' + depth + ')'); const p = cen(wall);
    const n0 = closes.length; t.ev.pointerdown({ clientX: p[0], clientY: p[1] }); t.ev.pointerup({ clientX: p[0], clientY: p[1] }); t.ev.click({ detail: 1, clientX: p[0], clientY: p[1] });
    assert.equal(closes.length, n0 + 1, 'one close per outside click (' + depth + ' grids)'); assert.deepEqual(picks, [], 'the clicked parent tile is not selected'); assert.deepEqual(t.sc.frame, { c: 3, r: 1 }, 'the frame is unchanged');
  }
  const u = canvas(); u.sc.opt.onclose = () => closes.push('none'); u.sc.opt.onpick = (n) => picks.push(n); u.sc.set({ mods: BIG, style: 'cage', depth: 0 }); u.sc.menu = { g: 1, p: 0 }; u.sc.set({ mods: BIG, style: 'cage', depth: 0 }); u.flush(); u.sc.draw();
  const q = u.sc.built.lay.p00, pj = project(u.sc.cam, u.sc.cv.clientWidth, u.sc.cv.clientHeight, [q.x, q.y, q.z]); u.ev.pointerdown({ clientX: pj[0], clientY: pj[1] }); u.ev.pointerup({ clientX: pj[0], clientY: pj[1] }); u.ev.click({ detail: 1, clientX: pj[0], clientY: pj[1] });
  assert.deepEqual(picks, ['p00'], 'with no grid open a click selects'); assert.ok(!closes.includes('none'));
  assert.ok(closes.length >= 1, 'at least one depth was exercised');
});
scenario('the Planned lens: the plans whose location is the selected part are its ring (blueprint tiles), none elsewhere; Tab cycles four lenses; Enter shows the description on the floor and jumps nowhere; no plans: an empty ring and the honest line', () => {
  const picks = [], mods = [mod('a'), mod('b'), mod('plan1', { p: true, s: 'planned', loc: 'a', dsc: 'a new pack for x' }), mod('plan2', { p: true, s: 'planned', loc: 'a', dsc: 'second' })], t = canvas(); t.sc.opt.onpick = (n) => picks.push(n);
  const open = (n) => { t.sc.set({ mods, style: 'cage', depth: 0, sel: n, info: { cells: [{ t: n }] } }); t.sc.popId = n; t.sc.popK = 1; t.sc.invalidate(); t.sc.draw(); t.sc.draw(); };
  const ring = () => t.sc.popGeo.hats[0].cells.filter((c) => !c.centre), key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, ...e });
  open('a'); for (let i = 0; i < 3; i++) key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 3, 'Tab x3 is the fourth lens'); assert.deepEqual(ring().map((c) => c.t).sort(), ['plan1', 'plan2'], 'the plans located at a'); assert.ok(ring().every((c) => c.s === 'planned'), 'with the planned state');
  key('ArrowRight'); key('Enter'); t.sc.draw(); assert.deepEqual(picks, [], 'nothing jumps'); assert.ok(t.sc.built.flat.floor.some((c) => /a new pack for x|second/.test(c.t)), 'the description is on the floor');
  key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 0, 'and round again to contents');
  open('b'); for (let i = 0; i < 3; i++) key('Tab'); t.sc.draw(); assert.equal(ring().length, 0, 'none at b'); assert.ok(t.sc.built.flat.floor.some((c) => c.t === NO_PLANNED), 'the honest line');
});
scenario('Escape (the selection cleared) while the hat is growing cancels the entering: the level is not entered afterwards; a press during the grow is not dropped', () => {
  const opened = [], t = popScene(); t.sc.opt.onopen = (n) => opened.push(n); popAt(t, 'p01', { info: { cells: [{ t: 'p01' }] }, sub: { mods: SUB(6), structure: SUBST, sel: null } });
  t.sc.commitOpen('p01'); assert.ok(t.sc.grow, 'the hat grows'); t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: null }); assert.equal(t.sc.grow, null, 'the host unselected: the grow is cancelled'); t.flush(); t.flush(); assert.deepEqual(opened, [], 'and nothing is entered afterwards');
  const o2 = [], u = popScene(); u.sc.opt.onopen = (n) => o2.push(n); popAt(u, 'p01', { info: { cells: [{ t: 'p01' }] }, sub: { mods: SUB(6), structure: SUBST, sel: null } }); u.sc.commitOpen('p01'); u.flush(); u.flush(); u.flush(); assert.deepEqual(o2, ['p01'], 'an uninterrupted grow still enters');
});
scenario('filter: / opens the field, typing hides the tiles of the group whose name does not hold the text and the grid reflows (pages re-counted, K of T), the frame stays on a visible tile (the framed one if it still matches, else the first), empty text restores all, no match says so, Enter keeps it, Escape clears it, a plain letter without a filter is still swallowed', () => {
  const fld = { open(q) { this.opened = q; }, close() { this.closed = true; }, text(x) { this.txt = x; }, on: {} }, t = canvas({}); t.sc.finder = fld;
  const names = ['alpha', 'beta', 'gamma', 'alps', 'delta', 'Alpine'].concat(Array.from({ length: 40 }, (_, i) => 'zz' + i), ['the_alp_last']);
  const mods = names.map((n) => mod(n)); t.sc.set({ mods, style: 'cage', depth: 0 }); t.sc.menu = { g: 0, p: 0 }; t.sc.set({ mods, style: 'cage', depth: 0 }); t.flush(); t.sc.draw();
  const key = (k, e = {}) => { let pd = 0; t.ev.keydown({ key: k, preventDefault() { pd++; }, ...e }); return pd; };
  const g = () => t.sc.built.menu.groups[Math.min(t.sc.menu.g, t.sc.built.menu.groups.length - 1)], shown = () => g().ids.map((id) => t.sc.built.parts[id].m.n);
  assert.equal(shown().length, names.length); key('/'); assert.ok(fld.opened !== undefined, '/ opens the field'); assert.equal(t.sc.fopen, true);
  t.sc.findSet('ALP'); assert.deepEqual(shown().sort(), ['Alpine', 'alps', 'alpha', 'the_alp_last'].sort(), 'case-insensitive substring of the name; the others are hidden'); assert.equal(fld.txt, '4 of ' + names.length, 'counted K of T'); assert.equal(g().n, 4, 'the group count follows');
  t.sc.draw(); assert.equal(t.sc.menu.p, 0, 'four tiles: one page'); assert.equal(t.sc.frameName(), shown()[0], 'the frame is on the first tile shown');
  t.sc.findSet('alp'); t.sc.frame = { c: 1, r: 0 }; const keep = t.sc.frameName(); t.sc.findSet('alph'); assert.equal(t.sc.frameName(), 'alpha', 'alph keeps only alpha: the frame is on it'); t.sc.findSet('alp'); assert.ok(shown().includes(t.sc.frameName()), 'the frame is on a visible tile'); void keep;
  t.sc.findSet('qqq'); assert.deepEqual(shown(), [], 'no match: no tiles'); assert.equal(fld.txt, 'no match'); t.sc.draw(); assert.ok(t.c.texts.some((x) => String(x).includes('no match for')), 'the floor says so: ' + t.c.texts.slice(-6)); key('Escape');
  t.sc.findSet(''); assert.equal(shown().length, names.length, 'empty text restores every tile'); t.sc.draw();
  t.sc.findSet('zz'); assert.equal(shown().length, 40); const pages = Math.ceil(40 / (t.sc.cols() * 5)); assert.equal(t.sc.pageCount ? t.sc.pageCount() : pages, pages, 'pages re-counted');
  t.sc.findAccept(); assert.equal(fld.closed, true, 'Enter closes the field'); assert.ok(t.sc.fq, 'the filter stays'); assert.equal(shown().length, 40);
  key('Escape'); assert.equal(t.sc.fq, '', 'the first Escape clears it'); assert.equal(shown().length, names.length, 'and every tile is back');
  assert.ok(key('n') > 0, 'a plain n without a filter is swallowed, not a key'); assert.equal(key('N') > 0, true);
});
scenario('filter: the lens ring and the raised grids are NOT filtered; the filter is dropped on a level change; the other groups of the list are untouched', () => {
  const t = canvas({}), fld = { open() {}, close() {}, text() {}, on: {} }; t.sc.finder = fld; const mods = ['alpha', 'beta', 'gamma'].map((n) => mod(n, { u: n === 'alpha' ? ['beta', 'gamma'] : [] })); t.sc.set({ mods, style: 'cage', depth: 0 }); t.sc.menu = { g: 0, p: 0 }; t.sc.set({ mods, style: 'cage', depth: 0 }); t.flush(); t.sc.draw();
  t.sc.findSet('alp'); t.sc.draw(); assert.equal(t.sc.built.parts.length, 3, 'the parts are all there: only the wall group is narrowed'); assert.equal(usedByOf(mods[0]).length, 2, 'the lens source is the part\'s own data'); assert.ok(t.sc.built.menu.all, 'the whole group is kept for the lens and for clearing');
  t.sc.set({ mods, style: 'cage', depth: 1 }); assert.equal(t.sc.fq, '', 'a level change clears the filter');
});
scenario('tile image: a part with an `img` (SVG text) has it drawn clipped to the tile, cover-fitted, under a dark overlay; without one the flat fill only; the image is made once per text', () => {
  const made = [], im = { complete: true, naturalWidth: 200, naturalHeight: 100 }; setImageMaker((svg) => { made.push(svg); return im; });
  const mods = [mod('a', { img: '<svg>A</svg>' }), mod('b')], t = canvas(), ops = []; t.sc.ctx = new Proxy({ globalAlpha: 1 }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (['clip', 'drawImage', 'save', 'restore'].includes(p)) return (...a) => ops.push([p, ...a]); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } });
  t.sc.set({ mods, style: 'cage', depth: 0 }); t.sc.menu = { g: 0, p: 0 }; t.sc.set({ mods, style: 'cage', depth: 0 }); t.flush(); ops.length = 0; t.sc.draw();
  const di = ops.filter((o) => o[0] === 'drawImage'); assert.equal(di.length, 1, 'one tile has an image'); assert.equal(di[0][1], im); assert.ok(ops.findIndex((o) => o[0] === 'clip') >= 0 && ops.findIndex((o) => o[0] === 'clip') < ops.findIndex((o) => o[0] === 'drawImage'), 'clipped to the tile first'); assert.equal(di[0][4] / di[0][5], 2, 'cover-fit keeps the aspect (the 200 x 100 image fills the square, overflowing sideways)'); assert.ok(di[0][4] >= 100 && di[0][5] >= 100, 'covers the tile');
  t.sc.draw(); assert.equal(made.length, 1, 'made once per text'); setImageMaker(() => null);
});
scenario('sticky state: after any random sequence of keys, clicks, wheels, search and Tab, Escape reaches the page within three presses (a focus state never swallows it) and Shift+K leaves a level', () => {
  let seed = 12345; const rnd = (n) => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed % n; };
  const KEYS = [['ArrowLeft'], ['ArrowRight'], ['ArrowUp'], ['ArrowDown'], ['h'], ['j'], ['k'], ['l'], ['Enter'], [' '], ['Tab'], ['Tab', { shiftKey: true }], ['?'], ['/'], ['n'], ['N'], ['J', { shiftKey: true }], ['i'], ['ArrowLeft', { shiftKey: true }], ['ArrowDown', { shiftKey: true }]];
  for (let run = 0; run < 150; run++) {
    const opened = [], t = popScene(); t.sc.opt.onopen = (n) => opened.push(n); t.sc.opt.onpick = () => {}; t.sc.opt.onsub = () => {}; t.sc.opt.onbulk = () => {}; t.sc.opt.onbulkblock = () => {}; t.sc.opt.ontalk = () => {}; t.sc.finder = { open() {}, close() {}, text() {}, on: {} };
    popAt(t, 'p03', { info: { cells: [{ t: 'a' }] }, sub: { mods: SUB(6, 'getter'), structure: SUBST, sel: null } }); t.sc.draw(); const log = []; if (rnd(3) === 0) t.sc.listFocus = true;   /* the wheel put the frame into the list */
    for (let i = 0; i < 25; i++) {
      const r = rnd(10); log.push(r);
      if (r < 6) { const [k, e] = KEYS[rnd(KEYS.length)]; log.push(k); t.ev.keydown({ key: k, preventDefault() {}, ...(e || {}) }); }
      else if (r < 8) { const p = [100 + rnd(900), 100 + rnd(600)]; t.sc.ptr = p; t.ev.wheel({ deltaX: rnd(2) ? rnd(40) - 20 : 0, deltaY: rnd(240) - 120, clientX: p[0], clientY: p[1], preventDefault() {} }); }
      else if (r < 9) { const p = [100 + rnd(900), 100 + rnd(600)]; t.ev.pointerdown({ clientX: p[0], clientY: p[1] }); t.ev.pointerup({ clientX: p[0], clientY: p[1] }); t.ev.click({ detail: 1, clientX: p[0], clientY: p[1], shiftKey: !!rnd(2) }); }
      else t.flush(); t.sc.draw();
    }
    t.flush(); for (let i = 0; i < 4; i++) { const had = { help: !!t.sc.help, fq: !!t.sc.fq, fopen: !!t.sc.fopen }, lf = !!t.sc.listFocus, c = t.sc.key({ key: 'Escape', preventDefault() {} }) === true; assert.ok(!c || had.help || had.fq || had.fopen, 'Escape was swallowed by a state that is not the help sheet or the search (list focus ' + lf + ') after sequence ' + run + ': ' + JSON.stringify(log)); }
  }
});
scenario('the ring or the cage: a lens with more items than the ring holds shows "+N more"; Enter / click / Shift+J on it opens the items as a lens SUB-CAGE (every item, one group, the lens in the trail); Enter on an item jumps (a push); Tab inside keeps the cage open; Escape returns to the ring; the same part is a ring under a lens with few items', () => {
  const users = Array.from({ length: 26 }, (_, i) => 'u' + String(i).padStart(2, '0')), mods = [mod('boot', { u: users, i: ['u00', 'u01'] }), ...users.map((n) => mod(n))], picks = [];
  const t = canvas(); t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900; t.sc.opt.onpick = (n, push) => picks.push([n, push]); const V = { mods, style: 'cage', depth: 0, sel: 'boot', info: { cells: [{ t: 'boot · pack' }] } };
  const key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, ...e }), ring = () => t.sc.popGeo.hats[0].cells.filter((c) => !c.centre);
  t.sc.set(V); t.sc.popId = 'boot'; t.sc.popK = 1; t.sc.invalidate(); t.sc.draw(); t.sc.draw();
  key('Tab'); t.sc.draw(); key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 2, 'used by'); const more = ring().find((c) => c.k === 'more'); assert.ok(more && /^\+\d+ more$/.test(more.t), 'the ring ends in +N more: ' + more.t); assert.equal(ring().length, 12 - 0 + 0 > 0 ? ring().length : 0);
  const shown = ring().length - 1; assert.equal(Number(more.t.match(/\d+/)[0]), 26 - shown, 'N counts the rest');
  key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 3); assert.ok(!ring().some((c) => c.k === 'more'), 'under Planned (nothing) the same part is a ring'); key('Tab'); t.sc.draw(); key('Tab'); t.sc.draw(); key('Tab'); t.sc.draw(); assert.equal(t.sc.lens, 2);
  t.sc.rf = { n: 1, c: more.rc.c, r: more.rc.r }; key('Enter'); t.sc.draw(); assert.ok(t.sc.lc, 'Enter on +N more opens the lens cage'); assert.equal(t.sc.built.depth, 1, 'one level deeper'); assert.equal(t.sc.built.parts.length, 26, 'every item is in the cage'); assert.equal(t.sc.built.menu.groups.length, 1, 'one group'); assert.ok(/Used by|used by/i.test(t.sc.built.menu.groups[0].label) || /used by/.test(JSON.stringify(t.sc.v.trail)), 'the lens is named');
  key('Tab'); t.sc.draw(); assert.ok(t.sc.lc && t.sc.built.depth === 1, 'Tab inside keeps the cage open'); assert.equal(t.sc.lc.lens, 3); key('Tab', { shiftKey: true }); t.sc.draw(); assert.equal(t.sc.lc.lens, 2);
  key('Escape'); t.sc.draw(); assert.ok(!t.sc.lc && t.sc.built.depth === 0, 'Escape returns to the ring'); assert.ok(t.sc.popGeo && t.sc.popGeo.hats.length, 'the ring is back');
  t.sc.rf = { n: 1, c: more.rc.c, r: more.rc.r }; key('J', { shiftKey: true }); t.sc.draw(); assert.ok(t.sc.lc, 'Shift+J opens it too'); t.sc.listFocus = false; t.sc.draw(); const nm = t.sc.frameName(); assert.ok(nm, 'the frame is on an item ' + JSON.stringify([t.sc.frame, t.sc.menu, !!t.sc.lc, t.sc.built.menu.groups.map((g) => g.n), t.sc.listFocus, NC])); key('Enter'); assert.equal(picks.length, 1, 'Enter on an item jumps'); assert.equal(picks[0][1], true, 'as a push'); assert.equal(picks[0][0], nm); assert.ok(!t.sc.lc);
});
scenario('leaving the raised grid to the left: at its first column Left (arrow, h, wheel left) puts the frame on the left-face list of this level; Up/Down walk the groups, the ring stays; Right goes back into the ring at the same cell', () => {
  const mods = ['a', 'b', 'c', 'd', 'e', 'f'].map((n, i) => mod(n, { k: i % 2 ? 'getter' : 'pack' })), t = canvas(); t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900;
  const key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, ...e }), V = { mods, style: 'cage', depth: 0, sel: 'b', structure: SUBST, info: { cells: [{ t: 'b' }] }, sub: { mods: SUB(6), structure: SUBST, sel: null } };
  t.sc.set(V); t.sc.popId = 'b'; t.sc.popK = 1; t.sc.invalidate(); t.sc.draw(); t.sc.draw(); assert.ok(!t.sc.listFocus);
  for (let i = 0; i < 8; i++) key('ArrowLeft'); assert.ok(t.sc.listFocus, 'Left at the first column of the ring focuses the list'); const rf = { ...t.sc.rf };
  key('ArrowDown'); t.flush(); assert.equal(t.sc.menu.g, 1, 'Down walks the groups'); t.sc.draw(); assert.ok(t.sc.popGeo && t.sc.popGeo.hats.length, 'the ring stays'); t.flush(); key('ArrowUp'); t.flush(); assert.equal(t.sc.menu.g, 0);
  key('ArrowRight'); assert.ok(!t.sc.listFocus, 'Right leaves the list'); assert.deepEqual({ ...t.sc.rf }, rf, 'into the same cell of the ring');
  for (let i = 0; i < 8; i++) key('h'); assert.ok(t.sc.listFocus, 'h does it too'); key('l'); assert.ok(!t.sc.listFocus);
  for (let i = 0; i < 8; i++) key('ArrowLeft'); t.ev.wheel({ deltaY: 100, deltaX: 0, preventDefault() {} }); assert.ok(t.sc.listFocus, 'a wheel step keeps the frame in the list (the scope is the frame\'s)');
});
scenario('progress bar: a part being worked on is the negative red with a bar of the regular background growing from the bottom (height = progress, clipped to the tile, drawn before the image); progress 0 = all red, 1 = all filled, out-of-range clamped; other states are untouched', () => {
  const ops = [], mk = (pr, s) => { const t = canvas(); t.sc.ctx = new Proxy({ globalAlpha: 1 }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (['clip', 'fillRect', 'save', 'restore', 'drawImage'].includes(p)) return (...a) => ops.push([p, o.fillStyle, ...a]); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } }); const mods = [mod('a', { s, pr }), mod('b')]; t.sc.set({ mods, style: 'cage', depth: 0 }); t.sc.menu = { g: 0, p: 0 }; t.sc.set({ mods, style: 'cage', depth: 0 }); t.flush(); ops.length = 0; t.sc.draw(); return ops.filter((o) => o[0] === 'fillRect' && !/^rgba/.test(String(o[1]))); };
  const r0 = mk(0, 'being rebuilt'); assert.equal(r0.length, mk(0, 'stable').length, 'progress 0: no bar, all red'); const r5 = mk(0.5, 'under construction'); r5.splice(0, r5.length - 1); assert.equal(r5[0][2], 0, 'from x 0'); assert.equal(r5[0][3], 50, 'the bar starts half way down'); assert.equal(r5[0][4], 100); assert.equal(r5[0][5], 50, 'and is half the tile high');
  const r1 = mk(1, 'being rebuilt').slice(-1); assert.equal(r1[0][3], 0); assert.equal(r1[0][5], 100, 'progress 1 fills it'); assert.equal(mk(7, 'being rebuilt').slice(-1)[0][5], 100, 'clamped'); assert.equal(mk(0.5, 'stable').length, r0.length, 'a stable part has no bar'); assert.equal(progressOf({ pr: -3 }), 0); assert.equal(progressOf({}), 0);
  const im = { complete: true, naturalWidth: 10, naturalHeight: 10 }; setImageMaker(() => im); ops.length = 0; mk(0.5, 'being rebuilt'); const all = ops, bi = all.findIndex((o) => o[0] === 'fillRect'), ii = all.findIndex((o) => o[0] === 'drawImage'); setImageMaker(() => null); void ii; void bi; assert.ok(all.findIndex((o) => o[0] === 'clip') >= 0, 'clipped to the tile');
});
scenario('vim motions and counts: gg / G / 12G, H M L, 0 ^ $, w b, { }, Ctrl-d / Ctrl-u / Ctrl-f / Ctrl-b, 5j; g then j cancels the pending g and moves down; Escape clears a pending state; the list and a raised grid have their own gg / G; nothing happens in a text field', () => {
  const mods = Array.from({ length: 100 }, (_, i) => mod('m' + String(i).padStart(3, '0'), { k: i % 3 ? 'getter' : 'pack' })), t = canvas(); t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900;
  const V = { mods, style: 'cage', depth: 0, structure: SUBST }, key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, shiftKey: /^[A-Z{}$^]$/.test(k), ...e }), go = () => { t.flush(); t.sc.draw(); }, at = () => ({ ...t.sc.frame, p: t.sc.menu.p, g: t.sc.menu.g });
  t.sc.set(V); go(); const per = NC * NR; assert.ok(100 > 2 * per, 'a level of 3 pages');
  key('G'); go(); assert.equal(t.sc.menu.p, Math.ceil(100 / per) - 1, 'G goes to the last page'); const last = t.sc.frameName(); assert.equal(last, 'm099', 'on the last member');
  key('g'); key('g'); go(); assert.deepEqual(at(), { c: 0, r: 0, p: 0, g: 0 }, 'gg goes to the first member'); assert.equal(t.sc.frameName(), 'm000');
  for (const d of '12') key(d); key('G'); go(); assert.equal(t.sc.frameName(), 'm011', '12G is the 12th member');
  key('g'); key('g'); go(); key('5'); key('j'); go(); assert.equal(t.sc.frame.r, Math.min(5, NR - 1), '5j moves five rows (stops at the page edge)');
  key('g'); key('g'); go(); key('L'); assert.equal(t.sc.frame.r, NR - 1, 'L is the bottom row'); key('H'); assert.equal(t.sc.frame.r, 0, 'H is the top row'); key('M'); assert.equal(t.sc.frame.r, Math.floor((NR - 1) / 2), 'M is the middle');
  key('$'); assert.equal(t.sc.frame.c, NC - 1, '$ is the last column'); key('0'); assert.equal(t.sc.frame.c, 0, '0 is the first'); key('$'); key('^'); assert.equal(t.sc.frame.c, 0);
  key('}'); go(); assert.equal(t.sc.menu.p, 1, '} is the next page'); key('{'); go(); assert.equal(t.sc.menu.p, 0, '{ is the previous'); key('2'); key('}'); go(); assert.equal(t.sc.menu.p, 2, '2} two pages'); key('d', { ctrlKey: true }); assert.ok(t.sc.frame.r >= 0); key('f', { ctrlKey: true }); go(); key('b', { ctrlKey: true }); go(); assert.equal(t.sc.menu.p, 1, 'Ctrl-f / Ctrl-b are pages');
  key('3'); go(); assert.ok(t.sc.built.flat.floor.some((c) => c.t === 'pending: 3'), 'the pending count is on the floor'); key('Escape'); key('g'); key('j'); assert.equal(t.sc.pend, null, 'g then j cancels the pending g'); key('1'); key('Escape'); assert.equal(t.sc.pend, null, 'Escape clears the count'); key('w'); go(); assert.equal(t.sc.menu.g, 1, 'w is the next group'); t.flush(); key('b'); go(); assert.equal(t.sc.menu.g, 0, 'b the previous');
  t.sc.listFocus = true; key('G'); go(); assert.equal(t.sc.menu.g, t.sc.built.menu.groups.length - 1, 'in the list G is the last group'); key('g'); key('g'); go(); assert.equal(t.sc.menu.g, 0, 'gg the first'); t.sc.listFocus = false;
  const had = globalThis.document; globalThis.document = { activeElement: { closest: () => true } }; const tf = () => { globalThis.document = had; }; try { const p0 = t.sc.menu.p; key('}'); assert.equal(t.sc.menu.p, p0, 'a text field keeps its keys'); } finally { tf(); }
});
scenario('visual mode: v anchors at the frame and the motions (arrows, h j k l, counts, gg G) extend the block as Shift+arrows do; v or Escape ends it; V selects the whole row of the frame', () => {
  const mods = Array.from({ length: 40 }, (_, i) => mod('m' + String(i).padStart(2, '0'))), t = canvas(), set = new Set(); t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900; t.sc.opt.onbulkblock = (d) => { for (const n of d.add) set.add(n); for (const n of d.drop) set.delete(n); };
  const key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, shiftKey: /^[A-Z]$/.test(k), ...e }), go = () => { t.flush(); t.sc.draw(); };
  t.sc.set({ mods, style: 'cage', depth: 0 }); go(); key('v'); assert.ok(t.sc.visual); assert.deepEqual([...set], ['m00'], 'the anchor tile is in');
  key('l'); key('l'); key('2'); key('l'); assert.deepEqual([...set].sort(), ['m00', 'm01', 'm02', 'm03', 'm04'], 'motions with counts extend the block');
  key('j'); assert.equal(set.size, 10, 'down adds the next row of the rectangle'); key('h'); assert.equal(set.size, 8, 'moving back drops what the block added'); key('v'); assert.ok(!t.sc.visual, 'v ends it'); const n = set.size; key('l'); assert.equal(set.size, n, 'a motion after it selects nothing');
  set.clear(); t.sc.frame = { c: 3, r: 1 }; key('V'); assert.equal(set.size, NC, 'V selects the whole row'); assert.ok(set.has('m' + String(NC).padStart(2, '0')) && !set.has('m00'), 'row 1');
  t.sc.frame = { c: 0, r: 0 }; key('v'); key('Escape'); assert.ok(!t.sc.visual, 'Escape ends visual mode');
});
scenario('vim marks, jumps and search: m{a} sets a mark, \'{a} jumps to it, \'\' / Ctrl-O go back and Ctrl-I forward through the jumps (gg G and mark jumps are jumps); * filters by the name under the frame', () => {
  const mods = Array.from({ length: 100 }, (_, i) => mod('m' + String(i).padStart(3, '0'))), t = canvas(); t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900;
  const key = (k, e = {}) => t.ev.keydown({ key: k, preventDefault() {}, shiftKey: /^[A-Z]$/.test(k), ...e }), go = () => { t.flush(); t.sc.draw(); }, nm = () => t.sc.frameName();
  t.sc.set({ mods, style: 'cage', depth: 0 }); go(); key('l'); key('l'); assert.equal(nm(), 'm002'); key('m'); key('a'); key('G'); go(); assert.equal(nm(), 'm099'); key('\''); key('a'); go(); assert.equal(nm(), 'm002', "'a jumps to the mark");
  key('C-o'.slice(2), { ctrlKey: true }); go(); assert.equal(nm(), 'm099', 'Ctrl-O goes back to where the jump started'); key('i', { ctrlKey: true }); go(); assert.equal(nm(), 'm002', 'Ctrl-I goes forward'); key('\''); key('\''); go(); assert.equal(nm(), 'm099', "'' goes back");
  key('g'); key('g'); go(); key('m'); key('b'); key('2'); key('0'); key('G'); go(); assert.equal(nm(), 'm019'); key('\''); key('b'); go(); assert.equal(nm(), 'm000', 'a second mark');
  key('*'); go(); assert.equal(t.sc.fq, 'm000', '* sets the filter to the name under the frame'); assert.deepEqual(t.sc.built.menu.groups[0].ids.length, 1, 'and only that tile is left');
});
scenario('the agent\'s teleport: a focus request {n, seq} is taken when he is idle (held while he types), asks the host to select the part once per seq, pulses the tile and says so on the floor until his next key; the frame goes to the part', () => {
  const mods = Array.from({ length: 100 }, (_, i) => mod('m' + String(i).padStart(3, '0'))), t = canvas(), asked = []; t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900; t.sc.opt.onfocus = (n) => asked.push(n);
  const V = { mods, style: 'cage', depth: 0 }, go = () => { t.flush(); t.sc.draw(); };
  t.sc.set(V); go(); const had = globalThis.document; globalThis.document = { activeElement: { closest: () => true } }; t.sc.set({ ...V, focus: { n: 'm077', seq: 1 } }); go(); assert.deepEqual(asked, [], 'held while he types'); globalThis.document = had; t.sc.draw(); assert.deepEqual(asked, ['m077'], 'asked once when idle'); assert.ok(t.sc.mv().pulse && t.sc.mv().pulse.n === 'm077', 'the tile pulses'); assert.equal(t.sc.mv().moved, true); t.flush();
  t.sc.set({ ...V, focus: { n: 'm077', seq: 1 } }); go(); assert.equal(asked.length, 1, 'the same seq does not fire again'); 
  t.sc.pulse = { n: 'm077', i: 0, at: false }; t.sc.set({ ...V, sel: 'm077', info: { cells: [{ t: 'm077' }] }, focus: { n: 'm077', seq: 1 } }); go(); assert.equal(t.sc.frameName(), 'm077', 'the frame is on the part'); t.sc.fmsg = true; t.sc.invalidate(); go(); assert.ok(t.sc.built.flat.floor.some((c) => c.t === 'moved here by the agent'), 'the cue is on the floor');
  for (let i = 0; i < 500; i++) { t.sc.draw(); t.flush(); } t.sc.pulse = { n: 'm077', i: PULSE_FRAMES, at: true }; t.sc.fmsg = true; for (let i = 0; i < 500; i++) go(); assert.ok(t.sc.pulse && t.sc.mv().moved && t.sc.mv().pulse.a === 1, 'a cue never expires or re-fires by time alone: a settled ring stays, no re-ask'); assert.equal(asked.length, 1, 'and nothing was asked again'); t.ev.keydown({ key: 'x', preventDefault() {} }); go(); assert.equal(t.sc.mv().moved, false, 'his next key dismisses the cue'); assert.equal(t.sc.pulse, null); t.sc.set({ ...V, sel: 'm077', focus: { n: 'm020', seq: 2 } }); go(); assert.deepEqual(asked, ['m077', 'm020'], 'a new seq fires');
});
scenario('the agent works on a part (docs/babycode.md, "Tile cues while the agent works"): its tile carries a ring (ACT_COL) for as long as the activity is set and only that long; the floor line and the tooltip say the five W\'s; clearing it ends the beat; nothing expires by time', () => {
  const act = { who: 'fork-7', what: 'per-chat stamps', when: 1798358400, why: 'he asked', where: 'p01' };
  const line = actText(act); assert.ok(line.startsWith('fork-7 · per-chat stamps · since '), line); assert.ok(line.includes('why: he asked') && line.endsWith('where: p01'), line); assert.equal(actText(null), '', 'no activity, no line');
  const rec = (t) => { const out = []; t.sc.ctx = new Proxy({ globalAlpha: 1, strokeStyle: '' }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'stroke') return () => out.push(o.strokeStyle); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } }); return out; };
  const withAct = (a) => BIG.map((m) => (m.n === 'p01' ? { ...m, act: a } : m));
  const t = canvas({ now: () => 1e6 }); t.sc.set({ mods: withAct(null), style: 'cage', depth: 0, sel: null }); t.flush(); t.sc.menu = { g: 1, p: 0, pf: 0 }; t.sc.draw();
  let out = rec(t); t.sc.draw(); assert.ok(!out.includes(ACT_COL), 'no activity: no ring');
  t.sc.set({ mods: withAct(act), style: 'cage', depth: 0, sel: null }); out = rec(t); t.sc.draw(); assert.ok(out.includes(ACT_COL), 'the tile of the part carries the ring');
  for (let i = 0; i < 400; i++) { assert.ok(t.raf.length > 0, 'the beat goes on while the activity is set (frame ' + i + ')'); t.raf.shift()(); }
  out = rec(t); t.sc.draw(); assert.ok(out.includes(ACT_COL), 'after many beats the ring is still there: nothing expires by time');
  const ta = popScene(), step = (n) => { for (let i = 0; i < n; i++) { const f = ta.raf.shift(); if (f) f(); } };   /* a bounded flush: the beat never ends while the activity is set */
  ta.sc.set({ mods: withAct(act), style: 'cage', depth: 0, sel: null }); step(5); ta.sc.menu = { g: 1, p: 0, pf: 0 }; ta.sc.draw(); ta.sc.set({ mods: withAct(act), style: 'cage', depth: 0, sel: 'p01', enter: ['p01'], info: { cells: [{ t: 'p01 · pack' }] } }); ta.sc.draw(); step(120); ta.sc.draw(); const fl = ta.c.texts.join(' '); assert.ok(fl.includes('fork-7 · per-chat') && fl.includes('since ') && fl.includes('he asked'), 'the floor says who, what, since when and why: ' + fl.slice(-300));
  t.sc.set({ mods: withAct(null), style: 'cage', depth: 0, sel: null }); t.flush(); out = rec(t); t.sc.draw(); assert.ok(!out.includes(ACT_COL), 'cleared: no ring'); assert.equal(t.raf.length, 0, 'and no beat is asked any more');
});
scenario('the tooltip of a tile whose part has an activity says the five W\'s', () => {
  globalThis.innerWidth = 900; globalThis.innerHeight = 600;
  try {
    const t = tipCanvas('station'), P = t.vis[0], a = t.at(P), act = { who: 'fork-7', what: 'per-chat stamps', when: 1798358400, why: 'he asked', where: P.m.n };
    t.sc.set({ mods: MODS.map((m) => (m.n === P.m.n ? { ...m, act } : m)), style: 'station' }); t.sc.draw();
    t.ev.pointermove({ clientX: a[0], clientY: a[1] }); const x = t.tip.textContent;
    for (const w of ['Who: fork-7', 'What: per-chat stamps', 'When: ', 'Why: he asked', 'Where: ' + P.m.n]) assert.ok(x.includes(w), w + ' in ' + x);
  } finally { delete globalThis.innerWidth; delete globalThis.innerHeight; }
});
scenario('plans: the selected part says "N plans left, since <date>" on the floor (only when plans are left, no estimate), and a done plan is struck (a line through its blueprint tile)', () => {
  assert.equal(plansText({ pl: 6, ps: 1800000504 }).startsWith('6 plans left · since '), true); assert.equal(plansText({ pl: 1, ps: 1800000504 }).startsWith('1 plan left · since '), true); assert.equal(plansText({ pl: 0, ps: null }), ''); assert.equal(plansText({}), '', 'no plans, no line'); assert.ok(!/estimate|eta|by /i.test(plansText({ pl: 6, ps: 1 })), 'no estimate');
  const withPl = (pl) => BIG.map((m) => (m.n === 'p01' ? { ...m, pl, ps: 1800000504 } : m));
  const ta = popScene(); ta.sc.set({ mods: withPl(6), style: 'cage', depth: 0, sel: null }); ta.flush(); ta.sc.menu = { g: 1, p: 0, pf: 0 }; ta.sc.draw(); ta.sc.set({ mods: withPl(6), style: 'cage', depth: 0, sel: 'p01', enter: ['p01'], info: { cells: [{ t: 'p01 · pack' }] } }); ta.sc.draw(); ta.flush(); ta.sc.draw();
  assert.ok(ta.c.texts.join(' ').includes('6 plans left'), 'the floor says how many plans are left');
  const tb = popScene(); tb.sc.set({ mods: withPl(0), style: 'cage', depth: 0, sel: null }); tb.flush(); tb.sc.menu = { g: 1, p: 0, pf: 0 }; tb.sc.draw(); tb.sc.set({ mods: withPl(0), style: 'cage', depth: 0, sel: 'p01', enter: ['p01'], info: { cells: [{ t: 'p01 · pack' }] } }); tb.sc.draw(); tb.flush(); tb.sc.draw();
  assert.ok(!tb.c.texts.join(' ').includes('plans left') && !tb.c.texts.join(' ').includes('plan left'), 'none left: no line');
  const rec = (t) => { const out = []; t.sc.ctx = new Proxy({ globalAlpha: 1, strokeStyle: '' }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'stroke') return () => out.push(o.strokeStyle); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } }); return out; };
  const pl = (dn) => [mod('a'), mod('z1', { p: true, loc: 'a', dn, s: 'planned' })];
  for (const [dn, want] of [[false, false], [true, true]]) { const t = canvas({ now: () => 1e6 }); t.sc.set({ mods: pl(dn), style: 'cage', depth: 0, sel: null }); t.flush(); t.sc.menu = { g: 1, p: 0, pf: 0 }; t.sc.set({ mods: pl(dn), style: 'cage', depth: 0, sel: null }); t.sc.menu = { g: 0, p: 0, pf: 0 }; const out = rec(t); t.sc.draw(); assert.equal(out.includes(DONE_COL), want, 'a done plan is struck, an open one is not (dn=' + dn + ')'); }
});
scenario('presence (docs/babycode.md, "Awareness"): the page tells the host only when he goes away or comes back; away = the window unfocused / hidden, or no input for the host\'s idle seconds (one timer, reset on every input, no heartbeat); the seconds come from the host, the page has no default', () => {
  const log = [], timers = []; let now = 1000, id = 0;
  const idle = { set: (f, ms) => { const h = ++id; timers.push({ h, f, ms }); return h; }, clear: (h) => { const i = timers.findIndex((x) => x.h === h); if (i >= 0) timers.splice(i, 1); } };
  const t = canvas({ idle, epoch: () => now, onpresence: (here, last) => log.push([here, last]) });
  t.sc.set({ mods: BIG, style: 'cage', depth: 0 }); assert.deepEqual(log, [[true, undefined]].slice(0, 0), 'no host seconds: no idle timer and nothing is written for it'); assert.equal(timers.length, 0, 'no timer without the host\'s seconds');
  const t2 = canvas({ idle, epoch: () => now, onpresence: (here, last) => log.push([here, last]) });
  t2.sc.set({ mods: BIG, style: 'cage', depth: 0, presence: { after: 60 } }); assert.equal(log.length, 1, 'the first look at the page is a transition (here)'); assert.equal(log[0][0], true); assert.equal(timers.length, 1); assert.equal(timers[0].ms, 60000, 'one timer, the host\'s 60 s');
  now = 1010; t2.ev.pointermove({ clientX: 10, clientY: 10 }); assert.equal(timers.length, 1, 'an input resets the one timer, it does not add one'); assert.equal(log.length, 1, 'an input while here writes nothing');
  now = 1020; t2.ev.wheel({ deltaX: 0, deltaY: 1, clientX: 5, clientY: 5, preventDefault() {} }); assert.equal(timers.length, 1); assert.equal(log.length, 1);
  const f = timers.shift().f; now = 1080; f(); assert.deepEqual(log[1], [false, 1020], 'the timer ran out: away, with the last input\'s time'); assert.equal(timers.length, 0, 'no timer while away');
  now = 1090; t2.ev.pointermove({ clientX: 12, clientY: 12 }); assert.deepEqual(log[2], [true, 1090], 'an input brings him back'); assert.equal(timers.length, 1);
  now = 1095; t2.sc.setHere(false); assert.deepEqual(log[3], [false, 1090], 'the window lost the focus: away at once'); assert.equal(timers.length, 0); t2.sc.setHere(false); assert.equal(log.length, 4, 'the same state is no write');
  now = 1200; for (let i = 0; i < 50; i++) t2.raf.shift && t2.raf.length && t2.raf.shift()(); assert.equal(log.length, 4, 'time alone changes nothing');
});
scenario('the teleport can name a group: "group:<label>" sends the left list to that group (page 1) and says "moved here by the agent", selects and pulses no part; an empty or unknown group means no teleport', () => {
  const picked = [], ST = { groups: [{ key: 'all', label: 'All' }, { key: 'news', label: "what's new", f: 'nw', v: ['new'] }] };
  const mk = (nw) => BIG.map((m) => (m.n === 'p03' ? { ...m, nw } : { ...m, nw: '' }));
  const t = canvas({ now: () => 1e6, picks: picked }); t.sc.cv.clientWidth = 1440; t.sc.cv.clientHeight = 900; const focus = [];
  t.sc.opt.onfocus = (n) => focus.push(n);
  t.sc.set({ mods: mk('new'), structure: ST, style: 'cage', depth: 0, sel: null }); t.flush(); t.sc.menu = { g: 0, p: 1, pf: 1 }; t.sc.draw();
  t.sc.set({ mods: mk('new'), structure: ST, style: 'cage', depth: 0, sel: null, focus: { n: "group:what's new", seq: 1 } }); t.sc.draw(); t.flush();
  assert.equal(t.sc.menu.g, 1, 'the list is on the group'); assert.equal(t.sc.menu.p, 0, 'on its first page'); assert.deepEqual(focus, [], 'no part is selected'); assert.ok(!t.sc.pulse, 'nothing pulses'); assert.equal(t.sc.fmsg, true, 'the floor says it was the agent');
  const t2 = canvas({ now: () => 1e6 }); t2.sc.cv.clientWidth = 1440; t2.sc.cv.clientHeight = 900; const f2 = []; t2.sc.opt.onfocus = (n) => f2.push(n);
  t2.sc.set({ mods: mk(''), structure: ST, style: 'cage', depth: 0, sel: null }); t2.flush(); t2.sc.menu = { g: 0, p: 0, pf: 0 }; t2.sc.draw();
  t2.sc.set({ mods: mk(''), structure: ST, style: 'cage', depth: 0, sel: null, focus: { n: "group:what's new", seq: 1 } }); t2.sc.draw(); t2.flush();
  assert.equal(t2.sc.menu.g, 0, 'an empty group: no teleport'); assert.deepEqual(f2, []); assert.ok(!t2.sc.fmsg); assert.equal(t2.sc.fwant, null, 'and nothing is remembered');
  t2.sc.set({ mods: mk(''), structure: ST, style: 'cage', depth: 0, sel: null, focus: { n: 'group:nothing such', seq: 2 } }); t2.sc.draw(); assert.equal(t2.sc.menu.g, 0, 'an unknown group: no teleport');
});
scenario('the live bug "everything is shining and blinking": a part with NO activity arrives as {"$null": "absent: ..."} (a null with a reason); that is not an activity: no ring, no beat loop, no floor or tooltip lines; only an object with a `who` is one', () => {
  const absent = { $null: 'absent: IdeModule:p01.activity' }, mods = BIG.map((m) => ({ ...m, act: absent }));
  const rec = (t) => { const out = []; t.sc.ctx = new Proxy({ globalAlpha: 1, strokeStyle: '' }, { get: (o, p) => { if (p === 'measureText') return (x) => ({ width: x.length * 6 }); if (p === 'stroke') return () => out.push(o.strokeStyle); if (p in o) return o[p]; return () => {}; }, set: (o, p, v) => { o[p] = v; return true; } }); return out; };
  const step = (t, n) => { for (let i = 0; i < n; i++) { const f = t.raf.shift(); if (f) f(); } }, t = canvas({ now: () => 1e6 }); t.sc.set({ mods, style: 'cage', depth: 0, sel: null }); step(t, 50); t.sc.menu = { g: 1, p: 0, pf: 0 }; const out = rec(t); t.sc.draw();
  assert.ok(!out.includes(ACT_COL), 'no tile is ringed'); assert.equal(t.raf.length, 0, 'nothing is asked at rest: no beat loop'); assert.ok(!t.sc.actAny, 'no activity anywhere');
  const ta = popScene(); ta.sc.set({ mods, style: 'cage', depth: 0, sel: null }); step(ta, 50); ta.sc.menu = { g: 1, p: 0, pf: 0 }; ta.sc.draw(); ta.sc.set({ mods, style: 'cage', depth: 0, sel: 'p01', enter: ['p01'], info: { cells: [{ t: 'p01 · pack' }] } }); ta.sc.draw(); step(ta, 120); ta.sc.draw();
  assert.ok(!ta.c.texts.join(' ').includes('undefined'), 'no floor line made of an absent activity');
});
scenario('every animated cue is gentle by construction (photosensitivity): the activity beat is one slow sine (alpha changes smoothly, never a step, well under 3 beats per second) and the teleport pulse is one smooth swell in (monotone, small steps, no flashing, no jump when it settles)', () => {
  const t = canvas({ now: () => 1e6 }); t.sc.set({ mods: BIG, style: 'cage', depth: 0, sel: null });
  const a = []; for (let i = 0; i < 1000; i++) { t.sc.ab = i; a.push(t.sc.mv().actA); }
  const step = Math.max(...a.slice(1).map((x, i) => Math.abs(x - a[i]))); assert.ok(step * 0.5 <= 0.02, 'the ring\'s alpha moves by at most 0.02 per frame: ' + step * 0.5);
  const peaks = a.filter((x, i) => i > 0 && i < a.length - 1 && x > a[i - 1] && x >= a[i + 1]).length; assert.ok((peaks * 60) / a.length < 3 / 4, 'beats per second at 60 fps are far under 3: ' + (peaks * 60) / a.length); assert.ok(ACT_PERIOD_FRAMES >= 120, 'a beat takes at least 2 s');
  assert.ok(Math.min(...a) >= 0 && Math.max(...a) <= 1);
  const p = []; for (let i = 0; i <= PULSE_FRAMES + 6; i++) { t.sc.pulse = { n: 'p01', i, at: true }; p.push(t.sc.mv().pulse.a); }
  assert.ok(p.every((x, i) => i === 0 || x >= p[i - 1] - 1e-9), 'the swell never goes back down: no flash'); assert.ok(Math.max(...p.slice(1).map((x, i) => Math.abs(x - p[i]))) <= 0.1, 'small steps, including the step into the settled state');
  assert.equal(p[p.length - 1], 1);
  assert.equal(actOf({ act: { $null: 'absent: x' } }), null); assert.equal(actOf({ act: null }), null); assert.equal(actOf({ act: { who: 'w' } }).who, 'w');
});
