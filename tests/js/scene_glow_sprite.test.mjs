// The graph scene's glows are cached sprites, not shadow blur (docs/messenger.md "Glows are sprites"): ctx.shadowBlur on a software canvas allocates and blurs a temporary surface per draw.
import assert from 'node:assert/strict';
let queue = [];
globalThis.requestAnimationFrame = (f) => { queue.push(f); return 1; };
const store = {};
globalThis.localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = v; } };
let made = 0, blurs = 0, images = 0;
const mkctx = (sprite) => new Proxy({}, {
  get: (t, k) => {
    if (k === 'measureText') return (s) => ({ width: String(s).length * 7 });
    if (String(k).startsWith('create')) return () => ({ addColorStop() {} });
    if (k === 'drawImage') return () => { if (!sprite) images++; };
    if (k in t) return t[k]; return () => {};
  },
  set: (t, k, v) => { if (k === 'shadowBlur' && v > 0) blurs++; t[k] = v; return true; },
});
globalThis.document = { createElement: () => { made++; const c = { width: 0, height: 0 }; const x = mkctx(true); c.getContext = () => x; return c; } };
const { Scene } = await import('../../membrane/apps/barest.c1f/ui/scene.js');
const el = { getContext: () => mkctx(false), addEventListener() {}, clientWidth: 1200, clientHeight: 800, width: 0, height: 0, getBoundingClientRect: () => ({ left: 0, top: 0 }) };
const P = (id, n) => ({ id, title: id, n, bad: false, sub: '', issues: 0, down: false });
const s = new Scene(el, { avoid: () => ({ left: 300, top: 100, right: 900, bottom: 700 }) });
const pulses = [{ k: '1#w', f: 'a', n: 1, a: 'page', b: 'fs' }, { k: '2#r', f: 'a', n: 1, a: 'page', b: 'os' }];
s.set({ peers: [P('os', 12), P('fs', 8)], edges: [{ a: 'page', b: 'fs', w: 5 }, { a: 'page', b: 'os', w: 5 }], pulses, hub: 'page', entities: [], busy: true, mood: null });
const run = (from, k) => { for (let i = 0; i < k; i++) { const f = queue.shift(); assert.ok(f, 'the loop ran'); f((from + i) * 40); } };
run(0, 20); assert.ok(s.arcs.length > 0, 'arcs exist');
for (const a of s.arcs) a.pulse.push({ t: 0, fwd: true, kind: 'w' }, { t: 0.2, fwd: false, kind: 'r' });
run(20, 10);
assert.equal(blurs, 0, 'a draw with pulses never sets shadowBlur above 0 (' + blurs + ')');
assert.ok(images > 0, 'the glows are drawn with drawImage (' + images + ')');
const first = made; assert.ok(first > 0 && first <= 40, 'sprites are made (' + first + ')');
for (const a of s.arcs) a.pulse.push({ t: 0, fwd: true, kind: 'w' }, { t: 0.2, fwd: false, kind: 'r' });
run(30, 10);
assert.equal(made, first, 'later frames reuse the sprites (' + made + ' against ' + first + ')');
assert.equal(blurs, 0);
console.log('ok scene_glow_sprite: ' + first + ' sprites, ' + images + ' drawImage');
