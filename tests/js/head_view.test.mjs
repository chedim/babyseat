// The head in voice mode (docs/console-face.md 5g; membrane/apps/barest.c1f/head_view.c1f), on the wasm engine: while `VoicePage:main.running` the Now page's conversation
// is hidden and Memo's head takes its place, the mic button is the same node in the same box, the face follows the mood word of the state read, the eyes blink on the
// shell's clock and the mouth opens while `VoicePage:main.speaking` (and stays closed otherwise). The position of the mic ON THE SCREEN is head_page.test.mjs (headless Chrome).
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
f.set_pack('head_view', read('../../membrane/apps/barest.c1f/head_view.c1f'));
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the packs load');

let t = 1000;
const get = (e) => JSON.parse(f.get(e)) || {};
const write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), t); return JSON.parse(f.drain()).writes; };
const tick = (to) => { t = to; f.tick(t); f.drain(); };
f.load('Nav:now', 'Nav', '{}'); f.load('NowView:main', 'NowView', '{}'); f.load('VoicePage:main', 'VoicePage', '{}');
f.load('Fetch:now:chat', 'Fetch', '{}'); f.load('Fetch:now:send', 'Fetch', '{}');
write('Nav:now', 'active', true);
tick(1000.0);

// no voice client reported yet: the conversation is the page, the head is not shown
assert.equal(get('DomNode:now:head').hidden, true, 'the head is hidden outside voice mode');
assert.notEqual(get('DomNode:now:ex').hidden, true, 'the exchange shows');
assert.equal(get('DomNode:now:main').class, 'nv-main');

// the client reports it is there but off: the mic button appears, the page is the same
write('VoicePage:main', 'running', false);
assert.equal(get('DomNode:now:mic').hidden, false, 'the mic button appears once a voice client has reported');
assert.equal(get('DomNode:now:head').hidden, true);
const micBefore = { parent: get('DomNode:now:mic').parent, tag: get('DomNode:now:mic').tag };

// voice mode on: the conversation goes, the head comes, the mic is the SAME node in the SAME box
write('VoicePage:main', 'running', true);
assert.equal(get('DomNode:now:head').hidden, false, 'the head shows in voice mode');
assert.equal(get('DomNode:now:ex').hidden, true, 'the exchange is not in voice mode');
assert.equal(get('DomNode:now:asks').hidden, true, 'the open cards are not in voice mode');
assert.match(get('DomNode:now:main').class, /\bnv-voice\b/, 'the column takes the voice layout');
assert.match(get('DomNode:now:form').class, /\bnv-voice\b/, 'the composer keeps its place and shows only the mic');
assert.equal(get('DomNode:now:mic').parent, micBefore.parent, 'the mic stays in the composer box');
assert.equal(get('DomNode:now:mic').tag, micBefore.tag);
assert.equal(get('DomNode:now:mic').hidden, false);
assert.equal(get('DomNode:now:head').parent, 'DomNode:now:main', 'the head is in the column, where the conversation was');
assert.equal(get('DomNode:now:head').before, 'DomNode:now:form', 'above the composer (the mic)');
// the head is a div holding one svg (no control of its own: the mic is the page's)
assert.deepEqual(['DomNode:now:head', 'DomNode:now:head:svg'].map((e) => get(e).tag), ['div', 'svg']);

// voice mode off: the conversation is back as it was
write('VoicePage:main', 'running', false);
assert.equal(get('DomNode:now:head').hidden, true);
assert.equal(get('DomNode:now:ex').hidden, false);
assert.equal(get('DomNode:now:asks').hidden, false);
assert.equal(get('DomNode:now:main').class, 'nv-main');
assert.doesNotMatch(get('DomNode:now:form').class, /nv-voice/);
write('VoicePage:main', 'running', true);

// the face follows the mood word of the state read (the dials give the colour)
const mood = (word, dials) => { write('NowView:main', 'st', { mood_word: word, mood: dials || null }); };
const parts = () => ({
  brow: get('DomNode:now:head:browL').d, mouth: get('DomNode:now:head:mouth').d, eye: get('DomNode:now:head:eyeL').ry,
  face: get('DomNode:now:head:face').fill,
});
const nums = (d) => (d.match(/-?\d+(?:\.\d+)?/g) || []).map(Number);
mood('calm', { r: 80, g: 160, b: 200, bright: 0.55 }); tick(1000.5);
const calm = parts();
mood('surprised', { r: 80, g: 160, b: 200, bright: 0.55 }); tick(1000.6);
const surprised = parts();
mood('sad', { r: 80, g: 160, b: 200, bright: 0.55 }); tick(1000.7);
const sad = parts();
assert.notEqual(surprised.brow, calm.brow, 'a mood changes the brows');
assert.notEqual(sad.mouth, calm.mouth, 'a mood changes the mouth');
assert.ok(nums(surprised.brow)[1] < nums(sad.brow)[1] || nums(surprised.brow)[3] < nums(sad.brow)[3], 'surprised brows are higher than sad ones (a smaller y)');
// the mouth: M x1 y Q cx cy x2 y ...: a smile's control point is below the corners, a frown's above
const m = (d) => nums(d);
const happy = (mood('happy', { r: 80, g: 160, b: 200, bright: 0.55 }), tick(1000.8), parts());
assert.ok(m(happy.mouth)[3] > m(happy.mouth)[1], 'happy: the mouth curves down in the middle (a smile)');
assert.ok(m(sad.mouth)[3] < m(sad.mouth)[1], 'sad: the mouth curves up in the middle (a frown)');
assert.notEqual(happy.eye, undefined);
// the dials give the colour; a different colour is a different face fill
mood('calm', { r: 240, g: 150, b: 60, bright: 0.9 }); tick(1000.9);
assert.notEqual(parts().face, calm.face, 'the mood colour tints the face');
// an unknown word and no mood at all show the neutral face (no crash, a face)
mood('no-such-word', null); tick(1001.0);
assert.ok(parts().mouth.length > 5, 'an unknown word draws the neutral face');

// the blink: the eyes close for one tick in ten seconds of the shell's clock; any other tick they are open
mood('calm', { r: 80, g: 160, b: 200, bright: 0.55 });
tick(1020.0); const blink = get('DomNode:now:head:eyeL').ry;
tick(1020.5); const open = get('DomNode:now:head:eyeL').ry;
assert.ok(blink < open / 3, 'the eyes are nearly closed at the blink tick and open a moment later');

// the mouth: closed and steady while nobody speaks; opening and closing while VoicePage:main.speaking, from the clock (it is not in step with the audio: a boolean)
write('VoicePage:main', 'speaking', false);
const closed = new Set(); for (let i = 0; i < 12; i++) { tick(1030.1 + i * 0.1); closed.add(get('DomNode:now:head:mouth').d); }
assert.equal(closed.size, 1, 'the mouth does not move while Memo is silent');
write('VoicePage:main', 'speaking', true);
const talking = new Set(); for (let i = 0; i < 12; i++) { tick(1031.1 + i * 0.1); talking.add(get('DomNode:now:head:mouth').d); }
assert.ok(talking.size >= 3, 'the mouth opens and closes while Memo speaks');
write('VoicePage:main', 'speaking', false); tick(1033.0);
assert.equal(get('DomNode:now:head:mouth').d, [...closed][0], 'silent again: the closed mouth is back');

// outside voice mode the head does no work: no tick writes anything of it (not its state, not its nodes)
write('VoicePage:main', 'running', false);
f.drain();
const mine = []; for (let i = 0; i < 20; i++) { t += 0.1; f.tick(t); mine.push(...JSON.parse(f.drain()).writes.filter((w) => String(w.eid).startsWith('HeadView:') || String(w.eid).startsWith('DomNode:now:head'))); }
assert.deepEqual(mine, [], 'the head writes nothing per tick while voice mode is off');
console.log('ok head_view');
