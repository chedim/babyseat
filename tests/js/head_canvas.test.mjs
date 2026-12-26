// The page's head is drawn by the browser (docs/console-face.md 5g, "The head on a canvas"; membrane/apps/barest.c1f/ui/head_canvas.js): the cells it computes equal, cell for cell, the frames of the
// console's own renderer (tests/fixtures/face/golden.json: the front view of the baby and of Bit, every pose and grid; golden3d.json: the baby turned, 48 frames), a pose is a few canvas calls, a
// frame that was drawn is not drawn again, a hidden page draws nothing, and a turned frame is cheap: it never holds the page's one thread (the target is under 30 ms a frame on this Mac).
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { HeadFace, HeadCanvas } from '../../membrane/apps/barest.c1f/ui/head_canvas.js';

const read = (p) => JSON.parse(readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8'));
const golden = read('../fixtures/face/golden.json'), golden3 = read('../fixtures/face/golden3d.json');
const chars = read('../fixtures/face/characters.json'), base = read('../fixtures/face/base.json');
// the constants the page sends (head_view.c1f `HeadView.K`: the character's own, the vulcan's otherwise)
const KEYS = ['HEAD_A', 'HEAD_B', 'HEAD_CY', 'JAW_TAPER', 'JAW_FROM', 'JAW_TO', 'EAR_V0', 'EAR_V1', 'EAR_W', 'EAR_LEAN', 'EAR_ROUND', 'BROW_SLANT', 'BROW_ARCH', 'BROW_THICK', 'BROW_REACH', 'BROW_V', 'MOUTH_W', 'LIP0',
  'MOUTH_SMILE', 'MOUTH_V', 'MOUTH_AMP', 'EYE_U', 'EYE_V', 'EYE_RX', 'EYE_RYK', 'EYE_PRX', 'EYE_PRY', 'EYE_WHITE', 'EYE_SOCK', 'EYE_RING', 'GLINT', 'BODY_B', 'BODY_SHADE', 'CHEEKBONE', 'NOSE_BUMP', 'NOSTRIL', 'ACCENT',
  'CURL', 'UP_BOX', 'LO_BOX', 'SLIT_HALF', 'SQUARENESS', 'EYE_SHAPE', 'EYE_LINE', 'EYE_ARCH', 'EYE_DROOP', 'MOUTH_B', 'SCALE', 'ARMS', 'ARM_W', 'ARM_B', 'ARM_TIP', 'ARM_TIP_B', 'ARM_HANG_Z', 'ARM_LIFT', 'HEAD_C'];
const K = (name) => Object.fromEntries(KEYS.map((k) => [k, k in chars[name] ? chars[name][k] : base[k]]));
const POSES = { neutral: [0.55, 0, 0, 0, 0, 0.1, 0], happy: [0.8, 0, 0, 0.3, 0, 1.0, 0.3], blink: [0, 0, 0, 0, 0, 0.1, 0], open: [0.55, 0, 0, 0, 0, 0.1, 0.9], sad: [0.5, 0, 0, 0, 1.0, -0.8, 0], surprised: [1, 0, 0, 1.0, 0, 0, 0.9] };
for (const [n, v] of Object.entries(golden.poses)) assert.deepEqual(POSES[n], v, 'the pose ' + n + ' is the golden\'s');

const faces = new Map(); const face = (name, W, H) => { const k = `${name}:${W}x${H}`; if (!faces.has(k)) faces.set(k, new HeadFace(K(name), W, H)); return faces.get(k); };
let frames = 0;
for (const name of ['baby', 'bit']) {
  for (const [key, want] of Object.entries(golden.frames[name])) {
    const [, pose] = key.split(':'), H = want.g.length, W = want.g[0].length;
    const got = face(name, W, H).rows(POSES[pose], 0, 0);
    for (let j = 0; j < H; j++) { assert.equal(got.g[j], want.g[j], `${name} ${key}: the head's row ${j} is the console's`); assert.equal(got.a[j], want.a[j], `${name} ${key}: the accent row ${j} is the console's`); }
    frames++;
  }
}
assert.ok(frames >= 80, 'every golden frame of the front view was compared: ' + frames);
let turned = 0;
for (const [key, want] of Object.entries(golden3.frames.baby)) {
  const [H, pose, yaw, pitch] = key.split(':'), got = face('baby', 2 * +H, +H).rows(golden3.poses[pose], +yaw, +pitch);
  for (let j = 0; j < +H; j++) { assert.equal(got.g[j], want.g[j], `${key}: the turned head's row ${j} is the console's`); assert.equal(got.a[j], want.a[j], `${key}: the accent row ${j} is the console's`); }
  turned++;
}
assert.equal(turned, 48, 'all the turned frames of the console');
// a head that is squared (Bit) does not turn: a yaw is the flat face
assert.deepEqual(face('bit', 26, 13).rows(POSES.neutral, 20, 5), face('bit', 26, 13).rows(POSES.neutral, 0, 0), 'a squared head is drawn flat');

// ---- the canvas: a fake 2D context records the calls ----
const calls = [];
const ctx = new Proxy({}, { get: (_, p) => (p === 'measureText' ? () => ({ width: 6.02 }) : (...a) => { calls.push([p, ...a]); }), set: (_, p, v) => { calls.push(['set ' + p, v]); return true; } });
const cv = { clientWidth: 420, clientHeight: 420, width: 0, height: 0, getContext: () => ctx };
const hc = new HeadCanvas(cv);
const val = (over = {}) => ({ K: K('baby'), ck: 'baby', W: 60, H: 30, vb: '0 0 360 360', P: POSES.neutral, yaw: 0, pitch: 0, fill: 'rgb(94,234,212)', ...over });
const texts = () => calls.filter((c) => c[0] === 'fillText');
hc.set(val());
assert.equal(cv.width, 420, 'the canvas takes the size of its box'); assert.equal(cv.height, 420);
assert.deepEqual(hc.last, face('baby', 60, 30).rows(POSES.neutral, 0, 0), 'the canvas shows the rows of the pose');
const t1 = texts(); assert.ok(t1.length > 10 && t1.length <= 60, 'a frame is a fillText a row of each layer, not a call a cell: ' + t1.length);
assert.ok(calls.some((c) => c[0] === 'set fillStyle' && c[1] === 'rgb(94,234,212)'), 'the head is in the colour of the mood');
assert.ok(calls.some((c) => c[0] === 'set fillStyle' && c[1] === '#f2b45a'), 'the accent cells are in the page\'s amber');
assert.ok(t1.every((c) => c[2] === 0 && (c[3] - 9) % 12 === 0), 'a row sits at its line of 12 units');
const n1 = calls.length; hc.set(val()); assert.equal(calls.length, n1, 'the same pose is not drawn again');
hc.set(val({ P: POSES.happy })); assert.equal(hc.draws, 2, 'another pose is drawn'); assert.notDeepEqual(hc.last.g, face('baby', 60, 30).rows(POSES.neutral, 0, 0).g);
hc.set(val({ yaw: 9, pitch: -3 })); assert.deepEqual(hc.last, face('baby', 60, 30).rows(POSES.neutral, 9, -3), 'a turn is another frame');
hc.set(val({ fill: 'rgb(1,2,3)' })); assert.equal(hc.draws, 4, 'a colour is drawn again');
hc.set(null); assert.equal(hc.last, null, 'no value clears the canvas'); assert.ok(calls.some((c) => c[0] === 'clearRect'));
// a hidden page draws nothing; shown again, it draws what it was last told
globalThis.document = { hidden: true, addEventListener() {} };
const d0 = hc.draws; hc.set(val({ P: POSES.sad })); assert.equal(hc.draws, d0, 'a hidden page draws no frame');
document.hidden = false; hc.draw(); assert.equal(hc.draws, d0 + 1, 'shown again, it draws'); delete globalThis.document;

// ---- the cost: a turned frame at the grids the page uses must not hold the page's thread (under 30 ms a frame; the engine took 400 to 1600 ms) ----
const timing = [];
for (const H of [30, 50, 80]) {
  const f = new HeadFace(K('baby'), 2 * H, H); const c = new HeadCanvas({ ...cv, getContext: () => ctx, width: 0, height: 0 });
  let worst = 0, sum = 0, n = 0;
  for (let yaw = -14; yaw <= 14; yaw += 2) for (let pitch = -6; pitch <= 6; pitch += 3) {      // the idle sweep's range: every one is a new turned frame
    const t0 = performance.now(); c.set({ ...val({ yaw, pitch, W: 2 * H, H, ck: 'baby' }) }); const ms = performance.now() - t0; worst = Math.max(worst, ms); sum += ms; n++;
  }
  timing.push(`${H} rows: ${(sum / n).toFixed(1)} ms a new turned frame, worst ${worst.toFixed(1)} ms`);
  assert.ok(sum / n < 30, `${H} rows: a turned frame averages under 30 ms (${(sum / n).toFixed(1)})`);
}
console.log('ok head_canvas', frames, 'front frames,', turned, 'turned frames;', timing.join('; '));
