// The portrait of a reply (docs/messenger.md, "The portrait of the reply"): each reply of the reactor on the Now page has a small face beside it;
// the newest follows the head's mood now, an older one keeps the mood its message holds, none (an old message) is the neutral face; the person's message has none.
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
f.load('Nav:now', 'Nav', '{}'); f.load('NowView:main', 'NowView', '{}'); f.load('VoicePage:main', 'VoicePage', '{}');
f.load('Fetch:now:chat', 'Fetch', '{}'); f.load('Fetch:now:send', 'Fetch', '{}');
write('Nav:now', 'active', true); write('HeadView:main', 'on', true);
f.load('NowView:main', 'NowView', '{}'); f.load('Nav:now', 'Nav', '{}');
write('Nav:now', 'active', true); write('HeadView:main', 'on', true);
tick(1000.0);
write('NowView:main', 'st', { mood_word: 'happy' });
write('NowView:main', 'chat', [
  { id: 'a-1', text: 'hi', sent_by: '', at: 1797921000 },
  { id: 'a-2', text: '', response: 'one', sent_by: 'reactor', at: 1797921010, mood: 'worried' },
  { id: 'a-3', text: '', response: 'two', sent_by: 'reactor', at: 1797921020 },
  { id: 'a-4', text: '', response: 'three', sent_by: 'reactor', at: 1797921030, mood: 'worried' },
]);
tick(1001.0); tick(1002.0);
const seat = get('NowView:main').lines_pair.filter((l) => l.c === 'nv-seat');
assert.equal(seat.length, 3);
const face = (w) => get('HeadView:main').glyphs.find((q) => q.w === w).g;
const glyphs = { happy: face('happy'), worried: face('worried'), neutral: face('neutral') };
assert.deepEqual([glyphs.happy, glyphs.worried, glyphs.neutral], ['ouo', 'ono', '-_-']);
assert.equal(seat[0].g, glyphs.worried, 'an older reply keeps the mood its message holds');
assert.equal(seat[1].g, glyphs.neutral, 'a message without a mood is the neutral face');
assert.equal(seat[2].g, glyphs.happy, 'the newest reply follows the head now');
assert.equal(get('NowView:main').lines_pair.filter((l) => l.c === 'nv-me').every((l) => l.g == null), true, 'the person has no portrait');
const faces = get('NowView:main').items.filter((i) => i.c === 'nv-face');
assert.deepEqual(faces.map((i) => i.t), ['ono', '-_-', 'ouo']);
console.log('ok portrait');
