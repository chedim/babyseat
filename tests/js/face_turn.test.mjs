// The head's turn (docs/console-face.md 5g): the cells of the turned head of face_cells.c1f on the wasm engine equal, cell for cell, the frames of the console's own 3D head (tests/fixtures/face/golden3d.json, made by
// gen_golden3d.py from the Legion's headrender.py and faceparam.py), for every pose and every angle in the file.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const golden = JSON.parse(read('../fixtures/face/golden3d.json'));
const only = process.env.ONLY ? process.env.ONLY.split(',') : null;

const f = new Field();
f.set_pack('dom', "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n");
f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
for (const n of ['shell_view', 'now_view', 'voice_view', 'face_chars', 'face_cells', 'head_view']) f.set_pack(n, read(`../../membrane/apps/barest.c1f/${n}.c1f`));
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the packs load');
let t = 1000;
const get = (e) => JSON.parse(f.get(e)) || {};
const write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), t); f.drain(); };
const tick = (to) => { t = to; f.tick(t); f.drain(); };
f.load('Nav:now', 'Nav', '{}'); f.load('NowView:main', 'NowView', '{}'); f.load('VoicePage:main', 'VoicePage', '{}'); f.load('Fetch:now:chat', 'Fetch', '{}'); f.load('Fetch:now:send', 'Fetch', '{}');
write('Nav:now', 'active', true); tick(1000);
const how = { neutral: ['neutral', false, 1000.5], happy: ['happy', false, 1000.5], blink: ['neutral', false, 1000.0], open: ['neutral', true, 1000.3] };
const rows = (n) => { const g = [], a = []; for (let j = 0; j < n; j++) { g.push(get('DomNode:now:head:g:' + j).text); a.push(get('DomNode:now:head:a:' + j).text); } return { g, a }; };
write('VoicePage:main', 'running', true);
if (process.env.DBG) {
  write('DomNode:now:head', 'size', { w: 14 * (+process.env.HH || 28) + 30, h: 14 * (+process.env.HH || 28) }); write('NowView:main', 'st', { mood_word: 'neutral', mood: null });
  write('HeadView:main', 'yaw', +(process.env.YAW ?? 25)); write('HeadView:main', 'pitch', 0); tick(1000.5);
  const hv = get('HeadView:main'); console.log('AN', hv.AN, 'tn', hv.tn, 'trig', hv.trig, 'ky', hv.ky);
  const r = get('FaceRow:' + process.env.DBG);
  for (const k of ['nd','nb','x0','x1','g','m','mh','ml','rx','rn','on3', 'rv', 'in3', 'ta0', 'ta1', 'tbe', 'tds', 'thv', 'tz0', 'tq0z', 'ts3', 'thd', 'tsrc', 'thh', 'tpb', 'lgt', 'hm', 'mk', 'sh']) console.log(k, JSON.stringify(r[k])?.slice(0, 260));
  console.log('hvrefused', JSON.stringify(hv.refused)); console.log('dA60', JSON.stringify(hv.dA?.[60]), 'dA3', JSON.stringify(hv.dA?.[3]), 'nCD', JSON.stringify(hv.nCD), 'bk', JSON.stringify(hv.bk), 'cC', hv.cC, 'cD', hv.cD); console.log('refused', JSON.stringify(r.refused)?.slice(0, 1500)); console.log('meta', JSON.stringify(JSON.parse(f.meta('FaceRow:' + process.env.DBG))).slice(0, 1500));
  process.exit(0);
}
let frames = 0, bad = 0, cells = 0;
const t0 = Date.now();
for (const key of Object.keys(golden.frames.baby)) {
  if (only && !only.some((o) => key.startsWith(o))) continue;
  const [H, pose, yaw, pitch] = key.split(':'); const [word, speaking, at] = how[pose];
  write('DomNode:now:head', 'size', { w: 14 * +H + 30, h: 14 * +H });
  write('NowView:main', 'st', { mood_word: word, mood: null }); write('VoicePage:main', 'speaking', speaking);
  write('HeadView:main', 'yaw', +yaw); write('HeadView:main', 'pitch', +pitch);
  const t1 = Date.now(); tick(at); const got = rows(+H); const ms = Date.now() - t1;
  const want = golden.frames.baby[key]; let diff = 0;
  for (let j = 0; j < +H; j++) for (const L of ['g', 'a']) { const A = got[L][j], B = want[L][j]; if (A !== B) { for (let i = 0; i < B.length; i++) if (A[i] !== B[i]) diff++; if (process.env.SHOW) console.log(L, j, JSON.stringify(A), '\n  ', ' ', JSON.stringify(B)); } }
  cells += 2 * H * 2 * H; if (diff) bad++; frames++;
  console.log(key, diff ? `DIFF ${diff}` : 'same', ms + ' ms');
}
console.log(frames - bad, 'of', frames, 'frames equal;', Date.now() - t0, 'ms');
if (bad) process.exit(1);
console.log('ok face_turn', frames, 'frames');
