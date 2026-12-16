// The page's scene (membrane/apps/barest.c1f/ui/scene.js): the pure parts of the 3D view, with no DOM: where the peers sit (a spring layout from how much each pair talks, a hole in the middle for the chat),
// the cloud of entities of a peer, the oval lens that moves what projects under the chat panel to around it, the camera's slow sway and the light streaks, and the projection.
import assert from 'node:assert/strict';
import { layout, cloud, warp, sway, breathe, follow, trail, flagHit, project, pick, Scene, look } from '../../membrane/apps/barest.c1f/ui/scene.js';

const peers = ['react', 'goals', 'membrane', 'seat', 'os', 'petri'].map((id) => ({ id }));
const edges = [['react', 'membrane', 9], ['react', 'seat', 6], ['goals', 'react', 8], ['goals', 'membrane', 5], ['goals', 'os', 3], ['petri', 'react', 2], ['seat', 'membrane', 4]].map(([a, b, w]) => ({ a, b, w }));
const dist = (L, a, b) => Math.hypot(L[a].x - L[b].x, L[a].y - L[b].y, L[a].z - L[b].z);

// LAYOUT: deterministic, connected peers near, unconnected apart, a hole in the middle, no NaN
const L = layout(peers, edges);
assert.deepEqual(layout(peers, edges), L, 'the same input gives the same places (a reload does not shuffle the scene)');
for (const p of peers) assert.ok([L[p.id].x, L[p.id].y, L[p.id].z].every(Number.isFinite), p.id + ' has a place');
assert.ok(dist(L, 'react', 'membrane') < dist(L, 'petri', 'membrane'), 'peers that talk a lot sit closer than ones that talk little');
assert.ok(dist(L, 'goals', 'react') < dist(L, 'goals', 'petri'), 'and than ones that never talk');
for (const p of peers) assert.ok(Math.hypot(L[p.id].x, L[p.id].y, L[p.id].z) >= 120, p.id + ' keeps out of the middle, which is the chat\'s');
const L2 = layout(peers.concat([{ id: 'phone' }]), edges.concat([{ a: 'phone', b: 'react', w: 7 }]));
assert.ok(dist(L2, 'phone', 'react') < dist(L2, 'phone', 'petri'), 'a new peer settles near what it talks to');
assert.deepEqual(layout([], []), {}, 'no peers, no places'); assert.ok(layout([{ id: 'one' }], [])['one'], 'one peer with no edges still has a place');
// a prior place is where a peer starts: with everything settled already, the layout hardly moves it
const again = layout(peers, edges, { prior: L });
for (const p of peers) assert.ok(Math.hypot(again[p.id].x - L[p.id].x, again[p.id].y - L[p.id].y, again[p.id].z - L[p.id].z) < 25, p.id + ' stays where it was');

// CLOUD: the entities of a peer, a gaussian cloud around it, as many as asked, deterministic
const c1 = cloud({ id: 'seat', n: 640 }, L['seat'], 300);
assert.equal(c1.length, 300); assert.deepEqual(cloud({ id: 'seat', n: 640 }, L['seat'], 300), c1);
assert.ok(c1.every((e) => [e.x, e.y, e.z, e.s].every(Number.isFinite)));
const meanx = c1.reduce((a, e) => a + e.x, 0) / c1.length; assert.ok(Math.abs(meanx - L['seat'].x) < 40, 'centred on its peer');
assert.equal(cloud({ id: 'x', n: 0 }, { x: 0, y: 0, z: 0 }, 0).length, 0);

// THE LENS: what projects under the chat panel is moved out around it (an oval that encloses the panel), the rest is not touched, nothing is lost
const rect = { left: 400, top: 300, right: 800, bottom: 500 };
const inside = (x, y) => x > rect.left && x < rect.right && y > rect.top && y < rect.bottom;
assert.deepEqual(warp(50, 50, rect), [50, 50], 'far from the panel: untouched');
for (const [x, y] of [[600, 400], [450, 320], [790, 490], [600, 310], [500, 400]]) { const [wx, wy] = warp(x, y, rect); assert.ok(!inside(wx, wy), `(${x},${y}) is moved out of the panel: ${wx},${wy}`); assert.ok(Number.isFinite(wx) && Number.isFinite(wy)); }
{ // along a ray from the panel's middle the order of the points is kept, and the move is continuous at the lens' edge
  let last = -1; for (let x = 600; x < 1400; x += 10) { const [wx] = warp(x, 400, rect); assert.ok(wx >= last, 'order kept at x=' + x); last = wx; }
  const edge = warp(1399, 400, rect), far = warp(1400, 400, rect); assert.ok(Math.abs(edge[0] - far[0]) < 12, 'no jump where the lens ends'); }
assert.ok(warp(600, 400, rect)[0] !== 600 || warp(600, 400, rect)[1] !== 400, 'the middle of the panel moves');
// a bigger panel pushes farther
assert.ok(warp(900, 400, { left: 300, top: 250, right: 900, bottom: 550 })[0] > warp(900, 400, rect)[0] - 1e-9);

// SWAY: the camera does not chase activity; it turns gently round the middle on two axes (a slow yaw, a slighter pitch), the same for the same time, always within a narrow band
{
  const a0 = sway(0), a1 = sway(600), a2 = sway(1200);
  assert.deepEqual(sway(600), a1, 'deterministic');
  assert.ok(a1.yaw > a0.yaw && a2.yaw > a1.yaw, 'the yaw keeps turning one way');
  assert.ok(a1.yaw - a0.yaw < 0.8, 'still gentle: well under a radian in ten seconds (about 38 degrees)');
  let lo = 9, hi = -9; for (let i = 0; i < 20000; i += 37) { const q = sway(i).pitch; lo = Math.min(lo, q); hi = Math.max(hi, q); }
  assert.ok(hi - lo > 0.05 && hi < 0.6 && lo > 0.05, `the pitch sways in a narrow band above the plane (${lo.toFixed(3)}..${hi.toFixed(3)})`);
}

// FOLLOW: while Memo works, the camera's target is part of the way from the middle to the peer that was written to lately (the newest counting most); the middle when there is none
assert.deepEqual(follow([], L), { x: 0, y: 0, z: 0 });
{
  const t = follow([{ to: 'goals', age: 0 }], L); assert.ok(Math.abs(t.x - L['goals'].x * 0.55) < 1e-9 && Math.abs(t.z - L['goals'].z * 0.55) < 1e-9);
  const t2 = follow([{ to: 'goals', age: 0 }, { to: 'os', age: 5 }], L); assert.ok(Math.hypot(t2.x - L['goals'].x * .55, t2.y - L['goals'].y * .55, t2.z - L['goals'].z * .55) < Math.hypot(t2.x - L['os'].x * .55, t2.y - L['os'].y * .55, t2.z - L['os'].z * .55), 'the newest counts most');
  assert.deepEqual(follow([{ to: 'nobody', age: 0 }], L), { x: 0, y: 0, z: 0 }, 'a peer not in the scene is no target');
}

// FLAGHIT: a click within reach of a flag is that flag's; the nearest wins; none out of reach
{
  const F = [{ id: 'goals', x: 100, y: 100 }, { id: 'seat', x: 120, y: 100 }];
  assert.equal(flagHit(F, 101, 100), 'goals'); assert.equal(flagHit(F, 119, 101), 'seat', 'the nearest'); assert.equal(flagHit(F, 300, 300), null); assert.equal(flagHit([], 1, 1), null);
  assert.equal(flagHit(F, 100, 100 + 15), null, 'out of reach (14 px)'); assert.equal(flagHit(F, 100, 100 + 13), 'goals', 'a finger-sized target');
}

// BREATHE: at rest the whole picture swells and settles slowly (a scale about one, a slow sine), always within a few percent
{
  assert.deepEqual(breathe(0), 1, 'starts at the middle of the breath');
  let lo = 9, hi = 0; for (let i = 0; i < 4000; i += 7) { const q = breathe(i); lo = Math.min(lo, q); hi = Math.max(hi, q); }
  assert.ok(lo < 0.97 && hi > 1.03 && lo > 0.9 && hi < 1.1, `it swells and settles a few percent (${lo.toFixed(3)}..${hi.toFixed(3)})`);
  assert.ok(Math.abs(breathe(10) - breathe(11)) < 0.003, 'smoothly');
}

// TRAIL: a streak of light on a wire is a head and a tail of samples behind it, dimmer and thinner towards the tail; it ends when its tail leaves the wire
{
  const tr = trail(0.5, 6); assert.equal(tr.length, 6);
  assert.ok(Math.abs(tr[0].t - 0.5) < 1e-9 && tr[0].a === 1, 'the head is at t, full strength');
  for (let i = 1; i < tr.length; i++) assert.ok(tr[i].t < tr[i - 1].t && tr[i].a < tr[i - 1].a && tr[i].r < tr[i - 1].r, 'each sample is behind, dimmer and thinner');
  assert.deepEqual(trail(0.05, 6).filter((x) => x.t >= 0).length, 2, 'only the samples that are on the wire are drawn (the tail has not entered yet)');
  assert.deepEqual(trail(1.1, 6).filter((x) => x.t <= 1).length > 0, true, 'past the end the tail is still on the wire');
}

// THE DRAWING (`Scene`), with a stub canvas: it draws frames from `set()` data without throwing, plays a new pulse once, reports a pick, keeps the camera turning, keeps still with reduced motion
{
  const calls = []; const ctx = new Proxy({}, { get: (t, k) => (k === 'createRadialGradient' ? () => ({ addColorStop() {} }) : (...a) => { calls.push(k); } ), set: () => true });
  const handlers = {}; let raf = null; const rafs = [];
  const el = { width: 0, height: 0, clientWidth: 1000, clientHeight: 800, getContext: () => ctx, addEventListener: (k, f) => { handlers[k] = f; }, getBoundingClientRect: () => ({ left: 0, top: 0, width: 1000, height: 800 }), setPointerCapture() {} };
  const picked = []; globalThis.requestAnimationFrame = (f) => { rafs.push(f); return rafs.length; }; globalThis.devicePixelRatio = 1;
  globalThis.matchMedia = () => ({ matches: false }); globalThis.localStorage = { getItem: () => null, setItem() {} };
  globalThis.addEventListener = (k, f) => { handlers['w' + k] = f; };
  let box = { left: 300, top: 250, right: 700, bottom: 550 };
  const sc = new Scene(el, { avoid: () => box, onpick: (id) => picked.push(id) });
  const data = { peers: [{ id: 'react', title: 'Thinking', n: 60 }, { id: 'goals', title: 'Goals', n: 150, bad: true }, { id: 'seat', title: 'Engine room', n: 640 }], edges: [{ a: 'react', b: 'goals', w: 8 }, { a: 'react', b: 'seat', w: 6 }], pulses: [], follow: true };
  data.busy = true; sc.set(data);
  for (let i = 0; i < 5; i++) { const f = rafs.shift(); f(1000 + i * 16); }
  assert.ok(calls.includes('arc') && calls.includes('fillText'), 'dots and labels are drawn');
  assert.equal(sc.played, 0, 'no pulses, nothing played');
  sc.set({ ...data, pulses: [{ k: 'react>goals#w', f: 'a', a: 'react', b: 'goals' }] });
  assert.equal(sc.played, 1, 'a new pulse plays, once');
  sc.set({ ...data, pulses: [{ k: 'react>goals#w', f: 'a', a: 'react', b: 'goals' }] }); assert.equal(sc.played, 1, 'the same flip again plays nothing');
  sc.set({ ...data, pulses: [{ k: 'react>goals#w', f: 'b', a: 'react', b: 'goals' }] }); assert.equal(sc.played, 2, 'the flipped one plays again');
  sc.set({ ...data, pulses: [{ k: 'react>goals#w', f: 'a', a: 'react', b: 'goals' }] }); assert.equal(sc.played, 3, 'and flipped back plays again (a, b, a)');
  // MANY WRITES, MANY STREAKS (operator 2026-12-15: "not much getter/setter activity"): a pair that wrote n times in a poll sends n streaks, one after another (never together: nothing flashes); a peer writing its OWN entities lights its own cloud
  { const arc = () => sc.arcs.find((a) => (a.a === 'react' && a.b === 'goals') || (a.a === 'goals' && a.b === 'react')); const before = arc().pulse.length, played0 = sc.played;
    sc.set({ ...data, pulses: [{ k: 'react>goals#w', f: 'b', a: 'react', b: 'goals', n: 4 }] });
    const added = arc().pulse.slice(before); assert.equal(added.length, 4, 'four writes: four streaks');
    assert.deepEqual(added.map((p) => p.t < 0 || p === added[0]), [true, true, true, true]); assert.ok(added.slice(1).every((p, i) => p.t < added[i].t), 'each starts after the one before');
    assert.equal(sc.played - played0, 4, 'and each is played');
    const b2 = arc().pulse.length; sc.set({ ...data, pulses: [{ k: 'react>goals#w', f: 'a', a: 'react', b: 'goals', n: 40 }] }); assert.ok(arc().pulse.length - b2 <= 4, 'at most four a poll, however many writes');
    const c = sc.clouds.goals, last = c.fired || 0; sc.t += 100; sc.set({ ...data, pulses: [{ k: 'goals>goals#w', f: 'a', a: 'goals', b: 'goals', n: 2 }] });
    assert.equal(sc.clouds.goals.fired, last + 1, 'a peer writing its own entities glows its own cloud (and no wire is needed)'); }
  for (let i = 0; i < 20; i++) { const f = rafs.shift(); f(2000 + i * 16); }
  sc.set({ ...data, peers: data.peers.concat([{ id: 'phone', title: 'Phone', n: 3 }]), edges: data.edges.concat([{ a: 'phone', b: 'react', w: 5 }]) });
  for (let i = 0; i < 3; i++) { const f = rafs.shift(); f(3000 + i * 16); }
  assert.ok(sc.places['phone'], 'a peer that joins gets a place');
  // THE FLAGS: a peer with a problem (`bad`, or issues) has a small red flag by its name, never a ring; a click on the flag is the flag's (onflag), not the peer's
  {
    const flagged = []; sc.host.onflag = (id) => flagged.push(id);
    for (let i = 0; i < 3; i++) rafs.shift()(6000 + i * 16);
    const gf = sc.flags.find((x) => x.id === 'goals'); assert.ok(gf, 'the goals peer is flagged'); assert.equal(sc.flags.length, 1, 'only the peer with a problem');
    handlers.pointerdown({ clientX: gf.x, clientY: gf.y, pointerId: 1 }); handlers.wpointerup({ clientX: gf.x, clientY: gf.y });
    assert.deepEqual(flagged, ['goals'], 'a click on the flag opens the flag'); assert.deepEqual(picked, [], 'and picks no peer');
    sc.set({ ...data, peers: data.peers.map((q) => ({ ...q, bad: false, issues: q.id === 'seat' ? 2 : 0 })) });
    for (let i = 0; i < 3; i++) rafs.shift()(6100 + i * 16);
    assert.deepEqual(sc.flags.map((x) => x.id), ['seat'], 'issues flag a peer too; a peer that is fine loses its flag'); sc.set(data); for (let i = 0; i < 3; i++) rafs.shift()(6200 + i * 16);
  }
  // a click on a peer
  const q = project(sc.places['seat'], sc.view, { w: 1000, h: 800 }); const [wx, wy] = warp(q.x, q.y, { left: 300, top: 250, right: 700, bottom: 550 });
  handlers.pointerdown({ clientX: wx, clientY: wy, pointerId: 1 }); handlers.wpointerup({ clientX: wx, clientY: wy }); assert.deepEqual(picked, ['seat'], 'a click that did not drag picks the peer under it');
  sc.set({ ...data, pulses: [{ k: 'react>goals#r', f: 'a', a: 'react', b: 'goals' }, { k: 'react>goals#w', f: 'c', a: 'react', b: 'goals' }] });
  const arc = sc.arcs.find((x) => x.a === 'react' && x.b === 'goals');
  assert.deepEqual(arc.pulse.slice(-2).map((x) => x.kind), ['r', 'w'], 'a streak knows if it is a read (a getter) or a write (a setter)');
  // NO RESETS: the weights and counts change all the time; the places, the dots and the streaks in flight stay (only a peer that joins or leaves moves things)
  {
    const places0 = JSON.stringify(sc.places), dot = sc.clouds['react'].pts[0], arc0 = sc.arcs.find((x) => x.a === 'react' && x.b === 'goals'), inflight = arc0.pulse.length;
    assert.ok(inflight > 0, 'a streak is in flight');
    const heavier = { ...data, peers: data.peers.map((q) => (q.id === 'react' ? { ...q, n: 75 } : q)), edges: data.edges.map((e) => ({ ...e, w: e.w + 7 })) };
    sc.set(heavier);
    assert.equal(JSON.stringify(sc.places), places0, 'new weights move no peer');
    assert.equal(sc.clouds['react'].pts[0], dot, 'a cloud that grows keeps the dots it has');
    assert.equal(sc.clouds['react'].pts.length, 75);
    const arc1 = sc.arcs.find((x) => x.a === 'react' && x.b === 'goals');
    assert.equal(arc1, arc0, 'the wire is the same wire'); assert.equal(arc1.pulse.length, inflight, 'its streaks keep running'); assert.equal(arc1.w, data.edges[0].w + 7, 'with the new weight');
  }
  // THE LENS EASES: when the chat panel changes size the lens grows or shrinks to it over some frames, it does not jump
  {
    for (let i = 0; i < 200; i++) rafs.shift()(5000 + i * 16);
    assert.deepEqual(sc.lens, box, 'at rest the lens is the panel');
    box = { left: 200, top: 150, right: 800, bottom: 650 };
    rafs.shift()(9000);
    assert.ok(sc.lens.left < 300 && sc.lens.left > 200, `one frame later it is on its way (${sc.lens.left})`);
    let prev = sc.lens.left; for (let i = 0; i < 10; i++) { rafs.shift()(9016 + i * 16); assert.ok(sc.lens.left <= prev, 'it moves one way'); prev = sc.lens.left; }
    for (let i = 0; i < 400; i++) rafs.shift()(9300 + i * 16);
    assert.ok(Math.abs(sc.lens.left - 200) < 0.5 && Math.abs(sc.lens.bottom - 650) < 0.5, 'and arrives');
    box = { left: 300, top: 250, right: 700, bottom: 550 }; for (let i = 0; i < 400; i++) rafs.shift()(20000 + i * 16);
  }
  // THE CAMERA TURNS ONLY WHILE MEMO WORKS; idle, it holds still and the picture breathes
  sc.set({ ...data, busy: false }); for (let i = 0; i < 60; i++) rafs.shift()(3900 + i * 16);
  { const y0 = sc.goal.yaw, d0 = sc.zoom; for (let i = 0; i < 300; i++) rafs.shift()(4000 + i * 16); assert.equal(sc.goal.yaw, y0, 'idle: the camera does not turn'); assert.notEqual(sc.zoom, d0, 'idle: the picture breathes'); assert.ok(sc.zoom > 0.9 && sc.zoom < 1.1); }
  sc.set({ ...data, busy: true });
  { const y0 = sc.goal.yaw; for (let i = 0; i < 120; i++) rafs.shift()(9000 + i * 16); assert.ok(sc.goal.yaw > y0, 'working: the camera turns'); const z = sc.zoom; for (let i = 0; i < 60; i++) rafs.shift()(12000 + i * 16); assert.ok(Math.abs(sc.zoom - 1) < Math.abs(z - 1) + 1e-9 || Math.abs(sc.zoom - 1) < 0.01, 'working: the breath settles back to the normal size'); }
  // SAFE LIGHT: nothing flashes. A glow ramps up over frames (never full bright in one frame), and one peer's cloud glows at most about once every 0.7 s however many pulses arrive (well under the 3 flashes a second the photosensitivity guidance allows)
  {
    const sc4 = new Scene(el, { avoid: () => box, onpick() {} });
    const P4 = [{ id: 'react', n: 40 }, { id: 'goals', n: 40 }];
    sc4.set({ peers: P4, edges: [{ a: 'react', b: 'goals', w: 4 }], pulses: [] }); for (let i = 0; i < 3; i++) rafs.shift()(50000 + i * 16);
    const peak = () => Math.max(...sc4.clouds['goals'].pts.map((e) => e.glow));
    sc4.set({ peers: P4, edges: [{ a: 'react', b: 'goals', w: 4 }], pulses: [{ k: 'react>goals#w', f: 'a', a: 'react', b: 'goals' }] });
    sc4.set({ peers: P4, edges: [{ a: 'react', b: 'goals', w: 4 }], pulses: [{ k: 'react>goals#w', f: 'b', a: 'react', b: 'goals' }] });
    sc4.set({ peers: P4, edges: [{ a: 'react', b: 'goals', w: 4 }], pulses: [{ k: 'react>goals#w', f: 'c', a: 'react', b: 'goals' }] });
    assert.equal(sc4.played, 3, 'every pulse still plays its streak'); assert.equal(sc4.clouds['goals'].fired, 1, 'but the cloud glows once for the three');
    assert.equal(peak(), 0, 'nothing is lit in the frame the pulse arrives');
    rafs.shift()(50100); assert.ok(peak() < 0.2, `one frame later it has only begun to rise (${peak().toFixed(3)})`);
    let mx = 0, prev = peak(), step = 0; for (let i = 0; i < 120; i++) { rafs.shift()(50200 + i * 16); const q = peak(); mx = Math.max(mx, q); step = Math.max(step, Math.abs(q - prev)); prev = q; }
    assert.ok(mx <= 0.71, `never fully bright (${mx.toFixed(3)})`); assert.ok(step < 0.15, `no frame changes it by more than a sixth (${step.toFixed(3)})`);
    sc4.set({ peers: P4, edges: [{ a: 'react', b: 'goals', w: 4 }], pulses: [{ k: 'react>goals#w', f: 'd', a: 'react', b: 'goals' }] }); assert.equal(sc4.clouds['goals'].fired, 2, 'a pulse after the pause glows it again');
    sc4.destroy();
  }
  // UNKNOWN IS CALM: before the page knows whether Memo is working (the first state read has not landed) the picture holds still and breathes
  {
    const sc6 = new Scene(el, { avoid: () => box, onpick() {} });
    sc6.set({ peers: [{ id: 'react', n: 5 }], edges: [], pulses: [] });
    const y0 = sc6.goal.yaw; for (let i = 0; i < 300; i++) rafs.shift()(80000 + i * 16);
    assert.equal(sc6.goal.yaw, y0, 'no busy flag, no turning'); assert.notEqual(sc6.zoom, 1, 'it breathes'); sc6.destroy();
  }
  // QUIET WIRES STAY: a pair that talked and went quiet keeps its wire (faint) and its pull; one that comes back moves nothing
  {
    const sc3 = new Scene(el, { avoid: () => box, onpick() {} });
    const P = [{ id: 'react', n: 5 }, { id: 'goals', n: 5 }, { id: 'seat', n: 5 }];
    sc3.set({ peers: P, edges: [{ a: 'react', b: 'goals', w: 4 }, { a: 'goals', b: 'seat', w: 2 }], pulses: [] }); for (let i = 0; i < 3; i++) rafs.shift()(40000 + i * 16);
    const at = JSON.stringify(sc3.places);
    sc3.set({ peers: P, edges: [{ a: 'react', b: 'goals', w: 4 }], pulses: [] });
    assert.equal(JSON.stringify(sc3.places), at, 'a pair going quiet moves no peer'); assert.equal(sc3.arcs.length, 2, 'its wire stays'); assert.equal(sc3.arcs.find((x) => x.a === 'goals').w, 0, 'faint');
    sc3.set({ peers: P, edges: [{ a: 'react', b: 'goals', w: 4 }, { a: 'goals', b: 'seat', w: 9 }], pulses: [] });
    assert.equal(JSON.stringify(sc3.places), at, 'and when it comes back, nothing moves');
    // a pair never seen before gets its wire and moves NOTHING (the picture does not reorganise round activity); a peer that joins glides the others a little
    sc3.set({ peers: P, edges: [{ a: 'react', b: 'goals', w: 4 }, { a: 'react', b: 'seat', w: 9 }], pulses: [] });
    for (let i = 0; i < 200; i++) rafs.shift()(41000 + i * 16);
    assert.equal(JSON.stringify(sc3.places), at, 'a first-time pair moves no peer, now or later'); assert.ok(sc3.arcs.find((x) => x.a === 'react' && x.b === 'seat'), 'but it has its wire');
    const dot = sc3.clouds['seat'].pts[0], off = { x: dot.x - sc3.places['seat'].x, z: dot.z - sc3.places['seat'].z };
    sc3.set({ peers: P.concat([{ id: 'phone', n: 3 }]), edges: [{ a: 'react', b: 'goals', w: 4 }, { a: 'phone', b: 'react', w: 3 }], pulses: [] });
    assert.equal(JSON.stringify({ ...sc3.places, phone: undefined }), JSON.stringify({ ...JSON.parse(at), phone: undefined }), 'the frame it joins, nobody has jumped');
    for (let i = 0; i < 10; i++) rafs.shift()(43000 + i * 16);
    const mid = JSON.stringify(sc3.places);
    for (let i = 0; i < 600; i++) rafs.shift()(44000 + i * 16);
    assert.notEqual(JSON.stringify(sc3.places), mid, 'they glide, gradually');
    assert.ok(Math.abs(dot.x - sc3.places['seat'].x - off.x) < 1e-6 && Math.abs(dot.z - sc3.places['seat'].z - off.z) < 1e-6, 'the dots travel with their peer');
    sc3.destroy();
  }
  // a real DOMRect keeps left/top/right/bottom as getters on its prototype (a spread of it is empty): the lens must still be numbers
  {
    class Rect { constructor(l, t, r, b) { this._ = [l, t, r, b]; } get left() { return this._[0]; } get top() { return this._[1]; } get right() { return this._[2]; } get bottom() { return this._[3]; } }
    const real = new Rect(300, 250, 700, 550), was = box; box = real;
    const sc2 = new Scene(el, { avoid: () => box, onpick() {} }); sc2.set(data); for (let i = 0; i < 3; i++) rafs.shift()(30000 + i * 16);
    assert.deepEqual(sc2.lens, { left: 300, top: 250, right: 700, bottom: 550 }, 'the lens takes the numbers of a DOMRect');
    assert.ok(Object.values(sc2.cam).every((v) => typeof v !== 'number' || Number.isFinite(v)), 'no NaN in the camera'); sc2.destroy(); box = was;
  }
  // WHILE IT WORKS the camera also drifts towards the activity; idle it comes back to the middle
  {
    const sc5 = new Scene(el, { avoid: () => box, onpick() {} });
    const P5 = [{ id: 'react', n: 20 }, { id: 'goals', n: 20 }, { id: 'seat', n: 20 }], E5 = [{ a: 'react', b: 'goals', w: 4 }, { a: 'goals', b: 'seat', w: 2 }];
    sc5.set({ peers: P5, edges: E5, pulses: [], busy: true }); for (let i = 0; i < 3; i++) rafs.shift()(60000 + i * 16);
    assert.deepEqual([sc5.cam.focus.x, sc5.cam.focus.z], [0, 0], 'nothing happened yet: the middle');
    sc5.set({ peers: P5, edges: E5, pulses: [{ k: 'react>goals#w', f: 'a', a: 'react', b: 'goals' }], busy: true });
    for (let i = 0; i < 200; i++) rafs.shift()(60100 + i * 16);
    const g = sc5.places['goals']; assert.ok(Math.hypot(sc5.cam.focus.x - g.x * 0.55, sc5.cam.focus.z - g.z * 0.55) < Math.hypot(g.x * 0.55, g.z * 0.55) * 0.9 || Math.hypot(g.x, g.z) < 1, 'working: the focus has moved towards the peer written to');
    sc5.set({ peers: P5, edges: E5, pulses: [], busy: false });
    for (let i = 0; i < 1200; i++) rafs.shift()(70000 + i * 16);
    assert.ok(Math.hypot(sc5.cam.focus.x, sc5.cam.focus.y, sc5.cam.focus.z) < 1, 'idle: back to the middle');
    sc5.destroy();
  }
  const y0 = sc.cam.yaw; for (let i = 0; i < 120; i++) { const f = rafs.shift(); f(4000 + i * 16); } assert.ok(sc.cam.yaw > y0, 'the camera keeps turning while it works');
  sc.destroy(); assert.ok(true);
}
// MOOD: the dials (bright, pace, wires, tint) become a LOOK: the background and the peers' colours lean cool or warm, dots and wires are brighter or fainter, things move faster or slower. No mood = the picture as it was.
{
  const none = look(null);
  assert.equal(none.bg0, '#101a26'); assert.equal(none.bg1, '#070a0f'); assert.equal(none.dot, 1); assert.equal(none.wire, 1); assert.equal(none.pace, 1); assert.equal(none.mix, 0, 'no mood, no colour shift');
  const cool = look({ bright: 0.7, pace: 1, wires: 0.6, tint: 0 }), warm = look({ bright: 0.7, pace: 1, wires: 0.6, tint: 1 });
  const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  assert.ok(rgb(warm.bg0)[0] > rgb(cool.bg0)[0] && rgb(warm.bg0)[2] < rgb(cool.bg0)[2], 'warm leans red, cool leans blue');
  assert.ok(warm.accent[0] > cool.accent[0] && warm.accent[2] < cool.accent[2], 'the peers lean warm with the mood');
  for (const k of ['bg0', 'bg1']) for (const c of rgb(warm[k])) assert.ok(c >= 0 && c <= 255);
  assert.ok(look({ bright: 1, pace: 1, wires: 0.6, tint: 0 }).dot > look({ bright: 0.2, pace: 1, wires: 0.6, tint: 0 }).dot, 'brighter dots');
  assert.ok(look({ bright: 0.7, pace: 1, wires: 1, tint: 0 }).wire > look({ bright: 0.7, pace: 1, wires: 0.1, tint: 0 }).wire, 'more visible wires');
  assert.ok(look({ bright: 0.7, pace: 1.2, wires: 0.6, tint: 0 }).pace > look({ bright: 0.7, pace: 0.4, wires: 0.6, tint: 0 }).pace, 'faster things');
  assert.ok(look({ bright: 5, pace: 9, wires: 9, tint: 9 }).pace <= 2, 'a wild dial stays in range'); assert.ok(look({ bright: -5, pace: -9, wires: -9, tint: -9 }).pace > 0, 'and never stops the picture');
  assert.equal(look({ bright: 0.7, pace: 0.2, wires: 0.6, tint: 0.5 }, true).pace, 1, 'reduced motion: the pace is not changed (the colours are)');
  assert.equal(look({ bright: 'x' }).dot, 1, 'a dial that is not a number is no mood');
  // the scene GLIDES to the look: a mood that changes never jumps the picture
  const rafs = []; globalThis.requestAnimationFrame = (f) => rafs.push(f);
  const el = { getContext: () => new Proxy({}, { get: (_, k) => (k === 'createRadialGradient' || k === 'createLinearGradient' ? () => ({ addColorStop() {} }) : () => {}), set: () => true }), addEventListener() {}, clientWidth: 800, clientHeight: 600, getBoundingClientRect: () => ({ left: 0, top: 0 }), width: 800, height: 600 };
  const sm = new Scene(el, { avoid: () => ({ left: -1, top: -1, right: -1, bottom: -1 }) });
  sm.set({ peers: [{ id: 'a', n: 10 }], edges: [], pulses: [], busy: false, mood: { bright: 0.9, pace: 1.2, wires: 0.8, tint: 1 } });
  const p0 = sm.now.pace; rafs.shift()(1000);
  assert.ok(Math.abs(sm.now.pace - p0) < 0.1, 'one frame moves the pace a little, not all the way');
  for (let i = 0; i < 900; i++) rafs.shift()(2000 + i * 16);
  assert.ok(Math.abs(sm.now.pace - 1.2) < 0.05 && Math.abs(sm.now.mix - sm.look.mix) < 0.01, 'and it arrives');
  sm.destroy();
}

{
  // the PAGE takes the mood's colour too: `r, g, b` are the dials of the mood's colour; the look carries it as `tone` (no colour dials: the accent, as before), and the scene tells the host, gliding like the rest
  const cool = look({ bright: 0.7, pace: 1, wires: 0.6, tint: 0 });
  assert.deepEqual(cool.tone, cool.accent, 'no colour dials: the tone is the accent');
  assert.deepEqual(look({ bright: 0.7, pace: 1, wires: 0.6, tint: 0, r: 200, g: 100, b: 50 }).tone, [200, 100, 50]);
  assert.deepEqual(look({ bright: 0.7, pace: 1, wires: 0.6, tint: 0, r: 999, g: -5, b: 50 }).tone, [255, 0, 50], 'a wild colour stays in range');
  const rafs = []; globalThis.requestAnimationFrame = (f) => rafs.push(f);
  const el = { getContext: () => new Proxy({}, { get: (_, k) => (k === 'createRadialGradient' || k === 'createLinearGradient' ? () => ({ addColorStop() {} }) : () => {}), set: () => true }), addEventListener() {}, clientWidth: 800, clientHeight: 600, getBoundingClientRect: () => ({ left: 0, top: 0, width: 800, height: 600 }) };
  const tones = [];
  const st = new Scene(el, { avoid: () => ({ left: -1, top: -1, right: -1, bottom: -1 }), ontone: (c) => tones.push(c) });
  st.set({ peers: [{ id: 'a', n: 10 }], edges: [], pulses: [], busy: false, mood: { bright: 0.9, pace: 1, wires: 0.8, tint: 1, r: 240, g: 150, b: 200 } });
  rafs.shift()(1000); const first = tones[tones.length - 1];
  assert.match(first, /^rgb\(\d+, \d+, \d+\)$/, 'the host is told a colour: ' + first);
  for (let i = 0; i < 900; i++) rafs.shift()(2000 + i * 16);
  assert.equal(tones[tones.length - 1], 'rgb(240, 150, 200)', 'it arrives at the mood colour');
  assert.notEqual(first, tones[tones.length - 1], 'and glides there: never a jump');
  st.destroy();
}
console.log('scene: ok');

// A PEER THAT IS NOT CONNECTED is greyed out: its name, its line under the name and its entities are drawn in grey and dimmer, and the line says so (a peer that is up keeps its colours)
{
  const texts = []; let fill = ''; const dots = [];
  const ctx = new Proxy({}, { get: (t, k) => (k === 'createRadialGradient' ? () => ({ addColorStop() {} }) : k === 'fillText' ? (s) => { texts.push({ s: String(s), fill }); } : k === 'arc' ? () => { dots.push(fill); } : () => {}), set: (t, k, v) => { if (k === 'fillStyle') fill = String(v); return true; } });
  const rafs = []; globalThis.requestAnimationFrame = (f) => { rafs.push(f); return rafs.length; }; globalThis.devicePixelRatio = 1;
  globalThis.matchMedia = () => ({ matches: false }); globalThis.localStorage = { getItem: () => null, setItem() {} }; globalThis.addEventListener = () => {};
  const el = { width: 0, height: 0, clientWidth: 1000, clientHeight: 800, getContext: () => ctx, addEventListener() {}, getBoundingClientRect: () => ({ left: 0, top: 0, width: 1000, height: 800 }), setPointerCapture() {} };
  const sc = new Scene(el, { avoid: () => null, onpick() {} });
  sc.set({ peers: [{ id: 'react', title: 'Thinking', n: 40 }, { id: 'os', title: 'Computer', n: 40, down: true }], edges: [{ a: 'react', b: 'os', w: 3 }], pulses: [], busy: false });
  for (let i = 0; i < 4; i++) rafs.shift()(1000 + i * 16);
  const of = (name) => texts.filter((x) => x.s === name).pop();
  assert.ok(of('Computer') && of('Thinking'), 'both names are drawn');
  assert.notEqual(of('Computer').fill, of('Thinking').fill, 'the name of a peer that is down is not drawn in the colour of one that is up');
  assert.match(of('Computer').fill, /^rgba\(138,\s*151,\s*168,/, 'it is grey');
  assert.ok(texts.some((x) => /^40 entities · not connected$/.test(x.s)), 'the line under the name says it is not connected');
  assert.ok(texts.some((x) => /^40 entities$/.test(x.s)), 'and a peer that is up says only its count');
  assert.ok(dots.some((f) => /^rgba\(138,\s*151,\s*168,/.test(f)), 'the entities of a peer that is down are grey');
}

// A COUNT OF ZERO IS NOT SAID: a peer whose entities the seat does not hold (they live inside the peer) has n = 0, and "0 entities" there claims something nobody knows; the line under the name is left out,
// or holds only the rest of what is known (not connected, a problem)
{
  const texts = [];
  const ctx = new Proxy({}, { get: (t, k) => (k === 'createRadialGradient' ? () => ({ addColorStop() {} }) : k === 'fillText' ? (s) => { texts.push(String(s)); } : () => {}), set: () => true });
  const rafs = []; globalThis.requestAnimationFrame = (f) => { rafs.push(f); return rafs.length; }; globalThis.devicePixelRatio = 1;
  globalThis.matchMedia = () => ({ matches: false }); globalThis.localStorage = { getItem: () => null, setItem() {} }; globalThis.addEventListener = () => {};
  const el = { width: 0, height: 0, clientWidth: 1000, clientHeight: 800, getContext: () => ctx, addEventListener() {}, getBoundingClientRect: () => ({ left: 0, top: 0, width: 1000, height: 800 }), setPointerCapture() {} };
  const sc = new Scene(el, { avoid: () => null, onpick() {} });
  sc.set({ peers: [{ id: 'goals', title: 'Goals', n: 0 }, { id: 'os', title: 'Computer', n: 0, down: true }, { id: 'seat', title: 'Memory', n: 12 }], edges: [], pulses: [], busy: false });
  for (let i = 0; i < 4; i++) rafs.shift()(1000 + i * 16);
  assert.ok(!texts.some((s) => /^0 entities/.test(s)), 'no peer says 0 entities: ' + texts.join(' | '));
  assert.ok(texts.includes('12 entities'), 'a known count is said');
  assert.ok(texts.includes('not connected'), 'a peer that is down says so even with no count');
}

// THE CHAT PANEL IS A NODE (the hub): the page's own link is not a peer drawn with a label and a cloud; the chat in the middle is that node. Wires and pulses to and from it end at the panel (the middle of the
// picture, which the lens opens up round the panel), and nothing is drawn for it as a peer
{
  const texts = []; const arcs = [];
  const ctx = new Proxy({}, { get: (t, k) => (k === 'createRadialGradient' ? () => ({ addColorStop() {} }) : k === 'fillText' ? (s) => { texts.push(String(s)); } : () => {}), set: () => true });
  const rafs = []; globalThis.requestAnimationFrame = (f) => { rafs.push(f); return rafs.length; }; globalThis.devicePixelRatio = 1;
  globalThis.matchMedia = () => ({ matches: false }); globalThis.localStorage = { getItem: () => null, setItem() {} }; globalThis.addEventListener = () => {};
  const el = { width: 0, height: 0, clientWidth: 1000, clientHeight: 800, getContext: () => ctx, addEventListener() {}, getBoundingClientRect: () => ({ left: 0, top: 0, width: 1000, height: 800 }), setPointerCapture() {} };
  const sc = new Scene(el, { avoid: () => ({ left: 300, top: 250, right: 700, bottom: 550 }), onpick() {} });
  const data = { peers: [{ id: 'react', title: 'Thinking', n: 40 }, { id: 'goals', title: 'Goals', n: 20 }], hub: 'page', edges: [{ a: 'page', b: 'react', w: 6 }, { a: 'react', b: 'goals', w: 3 }], pulses: [], busy: false };
  sc.set(data);
  for (let i = 0; i < 4; i++) rafs.shift()(1000 + i * 16);
  assert.deepEqual(sc.places.page, { x: 0, y: 0, z: 0 }, 'the hub is the middle of the picture, where the chat is');
  assert.ok(sc.arcs.some((a) => a.a === 'page' && a.b === 'react'), 'a wire runs between the chat and a peer that talks to it');
  assert.ok(sc.arcs.some((a) => a.a === 'react' && a.b === 'goals'), 'the peers keep their own wires');
  assert.ok(!sc.clouds.page, 'the chat has no cloud of entities');
  assert.ok(!texts.includes('page') && !texts.includes('This page'), 'and no label as a peer: ' + texts.join('|'));
  assert.ok(Object.keys(sc.places).every((id) => id === 'page' || Math.hypot(sc.places[id].x, sc.places[id].y, sc.places[id].z) >= 120), 'no peer sits in the middle, which is the chat\'s');
  // the panel does not move with the graph: the wire to the hub ends ON the panel's edge, whatever the camera does; only its other end follows the peer
  const box = { left: 300, top: 250, right: 700, bottom: 550 };
  const onEdge = (p) => (Math.abs(p.x - box.left) < 1.5 || Math.abs(p.x - box.right) < 1.5 || Math.abs(p.y - box.top) < 1.5 || Math.abs(p.y - box.bottom) < 1.5) && p.x > box.left - 1.5 && p.x < box.right + 1.5 && p.y > box.top - 1.5 && p.y < box.bottom + 1.5;
  assert.ok(sc.hubEnd && onEdge(sc.hubEnd), 'the wire ends on the panel\'s edge: ' + JSON.stringify(sc.hubEnd));
  sc.goal.yaw += 2.2; sc.goal.pitch += 0.4; for (let i = 0; i < 60; i++) rafs.shift()(1500 + i * 16);
  assert.ok(onEdge(sc.hubEnd), 'still on the panel\'s edge after the camera turned: ' + JSON.stringify(sc.hubEnd));
  const before = sc.played;
  sc.set({ ...data, pulses: [{ k: 'page>react#w', f: 'a', a: 'page', b: 'react' }] });
  for (let i = 0; i < 3; i++) rafs.shift()(2000 + i * 16);
  assert.equal(sc.played, before + 1, 'a write the page made is a pulse that runs from the chat to the peer');
}
