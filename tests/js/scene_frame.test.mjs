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

let radial = 0;
function canvas() {
  const grad = { addColorStop(_o, c) { if (/NaN|undefined/.test(String(c))) throw new SyntaxError('bad colour ' + c); } };
  const ctx = new Proxy({}, {
    get: (t, k) => { if (k === 'measureText') return (s) => ({ width: String(s).length * 7 }); if (String(k).startsWith('create')) return (...a) => { if (k === 'createRadialGradient') radial++; if (a.some((x) => !Number.isFinite(x))) throw new TypeError('non-finite ' + String(k)); return grad; }; if (k in t) return t[k]; return () => {}; },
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

// THE FRAME RATE (docs/messenger.md): a picture that holds is drawn at most 10 times a second, one that moves at most 30 (a canvas redrawn at 60 fps with nothing moving slowed the browser)
function rate(name, data, drag) {
  queue = []; for (const k of Object.keys(store)) delete store[k];
  const s = new Scene(canvas(), { avoid: () => ({ left: 300, top: 100, right: 900, bottom: 700 }) });
  let draws = 0, grads = 0; const d0 = s.draw.bind(s); s.draw = () => { draws++; d0(); };
  s.set({ peers: IDS.map((i, k) => P(i, k * 10)), edges: [], pulses: [], hub: 'page', entities: [], busy: false, mood: null, ...data });
  let ts = 0; const run = (ms) => { const end = ts + ms; while (ts < end) { const f = queue.shift(); assert.ok(f, name + ': the loop ended'); f(ts); ts += 16; } };
  run(30000);                                  // settle: the peers glide to their places
  if (drag) s.drag = { x: 0, y: 0, m: 0 };
  draws = 0; radial = 0; run(2000); grads = radial;
  console.log('  ' + name + ': ' + draws + ' draws in 2 s, ' + grads + ' background gradients');
  s.destroy(); return { draws, grads };
}
const idle = rate('an idle picture', {});
assert.ok(idle.draws >= 15 && idle.draws <= 22, 'idle: about 10 a second: ' + idle.draws);
assert.ok(idle.grads <= 2, 'the background gradient is cached while its size and colours hold: ' + idle.grads);
const busy = rate('a picture at work', { busy: true });
assert.ok(busy.draws >= 45 && busy.draws <= 66, 'moving: about 30 a second: ' + busy.draws);
const dragged = rate('a picture being dragged', {}, true);
assert.ok(dragged.draws >= 45 && dragged.draws <= 66, 'dragged: about 30 a second: ' + dragged.draws);

// THE SIZE IS ASSIGNED ONLY WHEN IT CHANGES (assigning width clears the canvas and reallocates its backing store: megapixels a frame)
{
  queue = []; for (const k of Object.keys(store)) delete store[k];
  const cv = canvas(); let sets = 0; let w = 0, h = 0;
  Object.defineProperty(cv, 'width', { get: () => w, set: (v) => { sets++; w = v; } });
  Object.defineProperty(cv, 'height', { get: () => h, set: (v) => { sets++; h = v; } });
  const s = new Scene(cv, { avoid: () => ({ left: 300, top: 100, right: 900, bottom: 700 }) });
  s.set({ peers: IDS.map((i, k) => P(i, k)), edges: [], pulses: [], hub: 'page', entities: [], busy: true, mood: null });
  let ts = 0; const run = (n) => { for (let i = 0; i < n; i++) { const f = queue.shift(); assert.ok(f, 'the loop ended'); f(ts); ts += 40; } };
  run(30);
  assert.equal(sets, 2, 'a canvas that keeps its size is sized once (width and height), not per frame: ' + sets);
  cv.clientHeight = 700; run(3); assert.equal(h, 700, 'a change of the height alone resizes the canvas: ' + h);
  assert.equal(sets, 3, 'only the height was assigned: ' + sets);
  s.destroy();
  console.log('  ok size assigned only when it changes');
}
// NO FRAMES WHILE THE DOCUMENT IS HIDDEN: the loop asks for none, and the visibilitychange to visible asks for the next
{
  queue = []; let onvis = null; const doc = { hidden: false, addEventListener: (t, f) => { if (t === 'visibilitychange') onvis = f; }, removeEventListener() {} };
  globalThis.document = doc;
  const s = new Scene(canvas(), { avoid: () => ({ left: 300, top: 100, right: 900, bottom: 700 }) });
  let draws = 0; const d0 = s.draw.bind(s); s.draw = () => { draws++; d0(); };
  let ts = 0; for (let i = 0; i < 10; i++) { const f = queue.shift(); f(ts); ts += 40; }
  assert.ok(draws > 0 && queue.length === 1, 'visible: it draws and asks for the next frame');
  doc.hidden = true; const hf = queue.shift(); const d1 = draws; hf(ts); ts += 40;
  assert.equal(draws, d1, 'hidden: no draw'); assert.equal(queue.length, 0, 'hidden: no frame is asked for');
  doc.hidden = false; assert.ok(onvis, 'the scene listens to visibilitychange'); onvis(); onvis();
  assert.equal(queue.length, 1, 'shown again: exactly one frame is asked for (a second event does not double the loop)');
  queue.shift()(ts + 500); assert.ok(draws > d1, 'and it draws'); assert.equal(queue.length, 1, 'the loop goes on');
  s.destroy(); delete globalThis.document;
  console.log('  ok no frames while hidden');
}
console.error = realError;
console.log('scene frame: ok');
