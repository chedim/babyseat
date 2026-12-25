// The portrait of a reply (docs/messenger.md, "The portrait of the reply"): each reply of the reactor on the Now page has the real head, small, beside it, drawn once per mood word
// in use (`HeadView:still:<word>`); the newest follows the head's mood now, an older one keeps the mood its message holds, none (an old message) the neutral head; the person's message has none.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');

const f = new Field();
f.set_pack('dom', "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n");
f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
f.set_pack('shell_view', read('../../membrane/apps/barest.c1f/shell_view.c1f'));
f.set_pack('now_view', read('../../membrane/apps/barest.c1f/now_view.c1f'));
f.set_pack('voice_view', read('../../membrane/apps/barest.c1f/voice_view.c1f'));
f.set_pack('face_chars', read('../../membrane/apps/barest.c1f/face_chars.c1f'));
f.set_pack('face_cells', read('../../membrane/apps/barest.c1f/face_cells.c1f'));
f.set_pack('head_view', read('../../membrane/apps/barest.c1f/head_view.c1f'));
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the packs load');

let t = 1000;
const get = (e) => JSON.parse(f.get(e)) || {};
const write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), t); return JSON.parse(f.drain()).writes; };
const tick = (to) => { t = to; f.tick(t); f.drain(); };
const golden = JSON.parse(readFileSync(fileURLToPath(new URL('../fixtures/face/golden.json', import.meta.url)), 'utf8')).frames.baby;
f.load('NowView:main', 'NowView', '{}'); f.load('Nav:now', 'Nav', '{}');
write('Nav:now', 'active', true); write('HeadView:main', 'on', true);
tick(1000.0);
write('NowView:main', 'st', { mood_word: 'happy' });
write('NowView:main', 'chat', [
  { id: 'a-1', text: 'hi', sent_by: '', at: 1797921000 },
  { id: 'a-2', text: '', response: 'one', sent_by: 'reactor', at: 1797921010, mood: 'neutral' },
  { id: 'a-3', text: '', response: 'two', sent_by: 'reactor', at: 1797921020 },
  { id: 'a-4', text: '', response: 'three', sent_by: 'reactor', at: 1797921030, mood: 'neutral' },
]);
tick(1001.0); tick(1002.0);
// the lines of the exchange: a portrait before each of the three replies, the person's has none
const lines = get('NowView:main').lines_pair;
assert.deepEqual(lines.filter((l) => l.c === 'nv-seat').map((l) => l.w), ['neutral', 'neutral', 'happy'], 'older ones keep their word (none: neutral), the newest follows the head');
assert.ok(lines.filter((l) => l.c === 'nv-me').every((l) => l.w == null), 'the person has no portrait');
const faces = get('NowView:main').items.filter((i) => i.f != null);
assert.equal(faces.length, 3);
// the heads are drawn once per word in use: two words, 16 rows each, the console's own cells
const rows = (w, k) => [...Array(16).keys()].map((j) => get('FaceRow:still:' + w + ':' + j)[k]);
for (const [w, pose] of [['neutral', 'neutral'], ['happy', 'happy']]) {
  assert.equal(get('HeadView:still:' + w).H, 16, w + ': sixteen rows');
  const want = golden['16:' + pose];
  assert.deepEqual({ g: rows(w, 'line'), a: rows(w, 'aline') }, { g: want.g, a: want.a }, w + ': the cells are the console\'s at 16 rows');
}
assert.notDeepEqual(rows('neutral', 'line'), rows('happy', 'line'), 'a mood is another face');
assert.equal(get('FaceRow:still:calm:0').line, undefined, 'a word nobody shows is not drawn');
// the nodes of a portrait: the svg of two layers of text, with the rows of its word
const k = 'DomNode:now:f:' + faces[0].n;
assert.equal(get(k + ':g:5').text, golden['16:neutral'].g[5], 'the portrait shows its word\'s rows');
// a new mood of the newest reply draws only that word, the others stay
write('NowView:main', 'st', { mood_word: 'surprised' }); tick(1003.0); tick(1004.0);
assert.equal(get('HeadView:still:surprised').H, 16);
const shown = (n) => [...Array(16).keys()].map((j) => get('DomNode:now:f:' + n + ':g:' + j).text).join('\n');
assert.notEqual(shown(faces[2].n), shown(faces[0].n), 'the newest follows the live mood, the older ones stay');
assert.equal(shown(faces[0].n), shown(faces[1].n), 'two replies of one word show one head');
console.log('ok portrait');
