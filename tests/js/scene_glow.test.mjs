// The page's graph lights from the seat's glow (docs/console-face.md 5f2): the levels, the gap and the fade are the constants the seat answers; the scene has none of its own (a seat that has not answered yet lights nothing).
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
function scene(glow, pulses = []) {
  queue = []; for (const k of Object.keys(store)) delete store[k];
  const { rec, el } = recorder();
  const s = new Scene(el, { avoid: () => ({ left: 300, top: 100, right: 900, bottom: 700 }) });
  s.set({ peers: [P('os', 12), P('fs', 8)], edges: [], pulses, hub: 'page', entities: [], busy: false, glow, mood: null });
  return { s, rec };
}
const row = (k, kind) => ({ k: k + (kind === 'write' ? '#w' : '#r'), f: 'a', n: 1, a: 'seat', b: 'fs' });
const lit = (rec) => rec.fills.filter((f) => /^rgba\((200,255,245|255,200,120),/.test(String(f)));
const peak = (arr) => Math.max(0, ...arr.map((f) => +String(f).split(',').pop().replace(')', '')));
const run = (glow, pulses, push) => { const { s, rec } = scene(glow, pulses); frames(s, 0, 10); rec.fills.length = 0; frames(s, 10, 6); const first = lit(rec); if (push) { s.set({ ...s.data, pulses: push, entities: [], hub: 'page', mood: null }); } return { s, rec, first }; };

// no constants from the seat: nothing glows, whatever the rows
assert.equal(run(null, [row('1', 'write')]).first.length, 0, 'a seat that has not answered lights nothing');
// the levels are the seat's: a write at 1 is brighter than the same write at 0.4
const strong = peak(run(GLOW(1), [row('1', 'write')]).first), weak = peak(run(GLOW(0.4), [row('1', 'write')]).first);
assert.ok(strong > 0 && weak > 0 && strong > weak, 'the level is the seat\'s: ' + strong + ' against ' + weak);
function GLOW(w, gap = 0.7) { return { read_level: 0.6, write_level: w, min_gap_s: gap, fade_per_s: 0.24 }; }
// the gap is the seat's: a second row of the same cloud inside the gap does not light it again; with a gap of 0 it does
const fired = (gap) => { const { s } = scene(GLOW(1, gap), [row('1', 'write')]); frames(s, 0, 10); s.set({ ...s.data, pulses: [row('1', 'write'), row('2', 'write')], entities: [], hub: 'page', glow: GLOW(1, gap), mood: null }); return s.clouds.fs.fired; };
assert.equal(fired(0.7), 1, 'inside the gap: one glow'); assert.equal(fired(0), 2, 'no gap: each row lights');
// the fade is the seat's: a faster fade has the dots dark sooner
const dark = (fade) => { const { s, rec } = scene({ ...GLOW(1), fade_per_s: fade }, [row('1', 'write')]); frames(s, 0, 150); rec.fills.length = 0; frames(s, 150, 1); return lit(rec).length; };
assert.ok(dark(3) < dark(0.24), 'a faster fade is dark sooner: ' + dark(3) + ' against ' + dark(0.24));
console.log('ok scene_glow');
