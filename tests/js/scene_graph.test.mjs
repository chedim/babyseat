// The graph of the Now page looks like a graph (docs/messenger.md, "The graph on the Now page and on the console"): each peer is a hub disc with a thin edge to each of its entity dots, and a read lights
// its dots cool and dimmer, a write warm and brighter. A functional test on the page's real Scene with a recording canvas.
import assert from 'node:assert/strict';
let queue = [];
globalThis.requestAnimationFrame = (f) => { queue.push(f); return 1; };
const store = {};
globalThis.localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = v; } };
const { Scene } = await import('../../membrane/apps/barest.c1f/ui/scene.js');

function recorder() {
  const rec = { paths: [], cur: null, fills: [], arcs: 0 };
  const ctx = new Proxy({}, {
    get: (t, k) => {
      if (k === 'measureText') return (s) => ({ width: String(s).length * 7 });
      if (String(k).startsWith('create')) return () => ({ addColorStop() {} });
      if (k === 'beginPath') return () => { rec.cur = []; };
      if (k === 'moveTo' || k === 'lineTo') return (x, y) => { if (rec.cur) rec.cur.push([k, x, y]); };
      if (k === 'stroke') return () => { if (rec.cur) rec.paths.push(rec.cur); rec.cur = null; };
      if (k === 'arc') return () => { rec.arcs++; };
      if (k === 'fill') return () => { rec.fills.push(t.fillStyle); };
      if (typeof t[k] === 'function' || k in t) return t[k];
      return () => {};
    },
    set: (t, k, v) => { t[k] = v; return true; },
  });
  return { rec, el: { getContext: () => ctx, addEventListener() {}, clientWidth: 1200, clientHeight: 800, width: 0, height: 0, getBoundingClientRect: () => ({ left: 0, top: 0 }) } };
}
const P = (id, n) => ({ id, title: id, n, bad: false, sub: '', issues: 0, down: false });
const frames = (s, from, k) => { for (let i = 0; i < k; i++) { const f = queue.shift(); assert.ok(f, 'the loop ran'); f((from + i) * 120); } };
// the constants of the glow are the seat's (`glow` of GET /membrane/face, docs/console-face.md 5f2), as the page hands them to the scene
const GLOW = { read_level: 0.6, write_level: 1, min_gap_s: 0.7, fade_per_s: 0.24 };
function scene(pulses, glow = GLOW) {
  queue = []; for (const k of Object.keys(store)) delete store[k];
  const { rec, el } = recorder();
  const s = new Scene(el, { avoid: () => ({ left: 300, top: 100, right: 900, bottom: 700 }) });
  s.set({ peers: [P('os', 12), P('fs', 8), P('http', 0)], edges: [{ a: 'os', b: 'fs', w: 3 }], pulses, hub: 'page', entities: [], busy: false, glow, mood: null });
  return { s, rec };
}
const spokes = (rec) => rec.paths.filter((p) => p.length === 2 && p[0][0] === 'moveTo' && p[1][0] === 'lineTo');

// edges: a peer's entity dots are joined to it: one thin two-point line a dot (the peers' own tiles have one gloss line each, a peer with no entities has no spoke)
{
  const { s, rec } = scene([]); frames(s, 0, 40); rec.paths.length = 0; frames(s, 40, 1);
  const n = spokes(rec).length;
  assert.ok(n >= 12 + 8, 'a spoke for each of the 20 entity dots (and a gloss line a peer): ' + n);
  assert.ok(n <= 20 + 3, 'only those (and the glosses): ' + n);
}
// a hub disc at each peer's place: a disc more than the dots (arcs a frame: 20 dots + 3 hubs at least, the pearl of a live wire aside)
{
  const { s, rec } = scene([]); frames(s, 0, 40); rec.arcs = 0; frames(s, 40, 1);
  assert.ok(rec.arcs >= 20 + 2, 'the dots and a hub for the peers that have entities: ' + rec.arcs);
}
// activations: a read lights the dots cool, a write warm and brighter
const glowColours = (kind) => {
  const { s, rec } = scene([{ k: 'os>fs#' + kind, f: 1, n: 1, a: 'os', b: 'fs' }]); frames(s, 0, 20); rec.fills.length = 0; frames(s, 20, 6);
  return rec.fills.filter((f) => /^rgba\((200,255,245|255,200,120),/.test(String(f)));
};
const cool = glowColours('r'), warm = glowColours('w');
assert.ok(cool.length > 0 && cool.every((f) => String(f).startsWith('rgba(200,255,245,')), 'a read glows cool: ' + cool.length);
assert.ok(warm.length > 0 && warm.every((f) => String(f).startsWith('rgba(255,200,120,')), 'a write glows warm: ' + warm.length);
const peak = (arr) => Math.max(...arr.map((f) => +String(f).split(',').pop().replace(')', '')));
assert.ok(peak(warm) > peak(cool), 'a write is brighter than a read: ' + peak(warm) + ' against ' + peak(cool));
console.log('ok scene_graph');
