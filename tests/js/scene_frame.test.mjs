// The peers graph of the page (membrane/apps/barest.c1f/ui/scene.js, #1143): its frame loop keeps running, and the picture stays drawable, whatever the data it is given.
// A frame that throws used to end the loop for good (the next frame is asked for at the end of the frame), so the camera never moved again: the graph was un-draggable and un-scrollable
// while the rest of the page worked. A canvas that refuses a non-finite number (createLinearGradient, addColorStop of a bad colour) is faked here the way a real one does.
import assert from 'node:assert/strict';
let queue = [];
globalThis.requestAnimationFrame = (f) => { queue.push(f); return 1; };
const store = {};
globalThis.localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = v; } };
const errors = []; const realError = console.error; console.error = (...a) => { errors.push(a.join(' ')); };
const { Scene } = await import('../../membrane/apps/barest.c1f/ui/scene.js');

function canvas() {
  const grad = { addColorStop(_o, c) { if (/NaN|undefined/.test(String(c))) throw new SyntaxError('bad colour ' + c); } };
  const ctx = new Proxy({}, {
    get: (t, k) => { if (k === 'measureText') return (s) => ({ width: String(s).length * 7 }); if (String(k).startsWith('create')) return (...a) => { if (a.some((x) => !Number.isFinite(x))) throw new TypeError('non-finite ' + String(k)); return grad; }; if (k in t) return t[k]; return () => {}; },
    set: (t, k, v) => { t[k] = v; return true; },
  });
  return { getContext: () => ctx, addEventListener() {}, clientWidth: 1200, clientHeight: 800, width: 0, height: 0, getBoundingClientRect: () => ({ left: 0, top: 0 }) };
}
const P = (id, n) => ({ id, title: id, n, bad: false, sub: '', issues: 0, down: false });
const IDS = ['os', 'fs', 'http', 'sql', 'cron', 'voice', 'speech', 'legion-4b', 'mac-35b', 'mac-claude-haiku'];
function play(name, peers, prior) {
  queue = []; errors.length = 0; for (const k of Object.keys(store)) delete store[k];
  if (prior) store['scene.layout'] = JSON.stringify(prior);
  const s = new Scene(canvas(), { avoid: () => ({ left: 300, top: 100, right: 900, bottom: 700 }) });
  s.set({ peers, edges: [], pulses: [], hub: 'page', entities: [], busy: true, mood: null });
  for (let i = 0; i < 120; i++) { const f = queue.shift(); assert.ok(f, name + ': the frame loop ended at frame ' + i); f(i * 16); }
  const before = s.cam.yaw; s.goal.yaw += 1;
  for (let i = 0; i < 60; i++) { const f = queue.shift(); assert.ok(f, name + ': the loop ended after a drag'); f(2000 + i * 16); }
  assert.ok(s.cam.yaw > before + 0.5, name + ': the camera follows a drag (' + before + ' to ' + s.cam.yaw + ')');
  s.destroy();
  console.log('  ok', name);
}
play('a normal field', IDS.map((i, k) => P(i, k * 10)));
play('a peer count below zero', IDS.map((i, k) => P(i, k ? -5 : 10)));
play('a peer count that is not a number', IDS.map((i, k) => P(i, k ? 'many' : 10)));
play('a saved layout with places that are not numbers', IDS.map((i) => P(i, 3)), Object.fromEntries(IDS.map((i) => [i, { x: 'a', y: 1, z: 2 }])));
play('a saved layout with no places', IDS.map((i) => P(i, 3)), Object.fromEntries(IDS.map((i) => [i, {}])));
console.error = realError;
console.log('scene frame: ok');
