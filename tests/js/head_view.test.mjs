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
write('Nav:now', 'active', true);
tick(1000.0);

// no voice client reported yet: the conversation is the page, the head is its backdrop
assert.notEqual(get('DomNode:now:head').hidden, true, 'the head is the backdrop of the chat: shown outside voice mode');
assert.doesNotMatch(get('DomNode:now:head').class, /nv-voice|nv-paused/, 'dimmed, not paused');
assert.notEqual(get('DomNode:now:ex').hidden, true, 'the exchange shows');
assert.equal(get('DomNode:now:main').class, 'nv-main');

// the client reports it is there but off: the mic button appears, the page is the same
write('VoicePage:main', 'running', false);
assert.equal(get('DomNode:now:mic').hidden, false, 'the mic button appears once a voice client has reported');
assert.notEqual(get('DomNode:now:head').hidden, true);
const micBefore = { parent: get('DomNode:now:mic').parent, tag: get('DomNode:now:mic').tag };

// voice mode on: the conversation goes, the head comes, the mic is the SAME node in the SAME box
write('VoicePage:main', 'running', true);
assert.match(get('DomNode:now:head').class, /\bnv-voice\b/, 'the head is undimmed in voice mode');
assert.equal(get('DomNode:now:ex').hidden, true, 'the exchange is not in voice mode');
assert.equal(get('DomNode:now:asks').hidden, true, 'the open cards are not in voice mode');
assert.match(get('DomNode:now:main').class, /\bnv-voice\b/, 'the column takes the voice layout');
assert.match(get('DomNode:now:form').class, /\bnv-voice\b/, 'the composer keeps its place and shows only the mic');
assert.equal(get('DomNode:now:mic').parent, micBefore.parent, 'the mic stays in the composer box');
assert.equal(get('DomNode:now:mic').tag, micBefore.tag);
assert.equal(get('DomNode:now:mic').hidden, false);
assert.equal(get('DomNode:now:head').parent, 'DomNode:now:main', 'the head is in the column, where the conversation was');
assert.equal(get('DomNode:now:head').before, 'DomNode:now:ex', 'first in the column, behind the chat');
// the head is a div holding one svg of text rows (no control of its own: the mic is the page's); the page measures it for the grid
assert.deepEqual(['DomNode:now:head', 'DomNode:now:head:cells'].map((e) => get(e).tag), ['div', 'svg']);
assert.equal(get('DomNode:now:head').measure, true, 'the host reports the head\'s box');
// no frame: nothing of the head sets a border, a background, an outline or a shadow (the page's CSS is head_page.test.mjs)
for (const e of ['DomNode:now:head', 'DomNode:now:head:cells']) for (const k of ['border', 'background', 'outline', 'box-shadow', 'boxShadow', 'stroke', 'filter']) assert.equal(get(e)[k], undefined, `${e} has no ${k}`);

// voice mode off: the conversation is back as it was
write('VoicePage:main', 'running', false);
assert.doesNotMatch(get('DomNode:now:head').class, /nv-voice/);
assert.equal(get('DomNode:now:ex').hidden, false);
assert.equal(get('DomNode:now:asks').hidden, false);
assert.equal(get('DomNode:now:main').class, 'nv-main');
assert.doesNotMatch(get('DomNode:now:form').class, /nv-voice/);
write('VoicePage:main', 'running', true);

write('DomNode:now:head', 'size', { w: 420, h: 420 });   // the page measures the voice space (the host's ResizeObserver)
// the face follows the mood word of the state read (the dials give the colour); what is drawn is the rows of cells
const mood = (word, dials) => { write('NowView:main', 'st', { mood_word: word, mood: dials || null }); };
const cells = () => { const g = [], a = []; for (let j = 0; j < get('HeadView:main').H; j++) { g.push(get('DomNode:now:head:g:' + j).text); a.push(get('DomNode:now:head:a:' + j).text); } return { g: g.join('\n'), a: a.join('\n') }; };
const colour = { r: 80, g: 160, b: 200, bright: 0.55 };
mood('calm', colour); tick(1000.5); const calm = cells();
assert.equal(get('HeadView:main').H, 30, 'a side of 420 px is 30 rows');
assert.ok(calm.g.split('\n').every((r) => r.length === 60), 'the head is 60 cells wide');
assert.ok(/[#%@Xox]/.test(calm.g), 'the face is drawn with the console\'s ramp');
mood('surprised', colour); tick(1000.6); const surprised = cells();
mood('sad', colour); tick(1000.7); const sad = cells();
mood('happy', colour); tick(1000.8); const happy = cells();
assert.notEqual(surprised.g, calm.g, 'a mood changes the face'); assert.notEqual(sad.g, calm.g); assert.notEqual(happy.g, sad.g);
const rowOf = (c, j) => c.g.split('\n')[j];
const brows = (c) => c.g.split('\n').slice(9, 14).join('\n');
assert.notEqual(brows(surprised), brows(sad), 'the brows differ between surprised and sad');
assert.notEqual(surprised.g.split('\n').slice(19, 23).join('\n'), calm.g.split('\n').slice(19, 23).join('\n'), 'the surprised mouth is open');
assert.equal(get('DomNode:now:head:cells').fill, 'rgb(' + 80 * (0.45 + 0.55 * 0.55) + ',' + 160 * (0.45 + 0.55 * 0.55) + ',' + 200 * (0.45 + 0.55 * 0.55) + ')', 'the dials tint the cells');
mood('calm', { r: 240, g: 150, b: 60, bright: 0.9 }); tick(1000.9);
assert.notEqual(get('DomNode:now:head:cells').fill, 'rgb(' + 80 * (0.45 + 0.55 * 0.55) + ',' + 160 * (0.45 + 0.55 * 0.55) + ',' + 200 * (0.45 + 0.55 * 0.55) + ')', 'another colour of the mood is another tint');
assert.equal(cells().g, calm.g, 'the colour does not change the cells');
// an unknown word and no mood at all show the neutral face (no crash, a face)
mood('neutral', null); tick(1001.0); const neutral = cells();
mood('no-such-word', null); tick(1001.1);
assert.equal(cells().g, neutral.g, 'an unknown word draws the neutral face');
// the accent cells (the baby's cheeks) are a second layer of text, amber by CSS: some cell of it is not a space, and none of the head's cells sits under it
const acc = cells().a.replace(/[ \n]/g, ''); assert.ok(acc.length > 4, 'the cheeks are accent cells');

// the turn is written here: no idle sweep under the blink and the mouth
write('HeadView:main', 'yaw', 0); write('HeadView:main', 'pitch', 0);
// the blink: the eyes close for one tick in ten seconds of the shell's clock; any other tick they are open (the eye rows differ)
mood('calm', colour);
tick(1020.0); const blink = cells(); tick(1020.5); const open = cells();
assert.notEqual(blink.g, open.g, 'the eyes are shut at the blink tick');
assert.equal(blink.g.split('\n').slice(0, 9).join(), open.g.split('\n').slice(0, 9).join(), 'only the eyes change');
tick(1020.6); assert.equal(cells().g, open.g, 'and open a moment later');

// the mouth: closed and steady while nobody speaks; opening and closing while VoicePage:main.speaking, from the clock (it is not in step with the audio: a boolean)
write('VoicePage:main', 'speaking', false);
const closed = new Set(); for (let i = 1; i < 10; i++) { tick(1030.0 + i * 0.1); closed.add(cells().g); }
assert.equal(closed.size, 1, 'the mouth does not move while Memo is silent');
write('VoicePage:main', 'speaking', true);
const talking = new Set(); for (let i = 1; i < 10; i++) { tick(1031.0 + i * 0.1); talking.add(cells().g); }
assert.ok(talking.size >= 3, 'the mouth opens and closes while Memo speaks');
write('VoicePage:main', 'speaking', false); tick(1033.5);
assert.equal(cells().g, [...closed][0], 'silent again: the closed mouth is back');

 // the idle turn: with nobody writing a yaw the head sweeps by itself in whole degrees of the clock (a sine, 14 degrees of yaw, 6 of pitch, a step every half second), and the cells follow
write('HeadView:main', 'yaw', null); write('HeadView:main', 'pitch', null);
const turned = new Set(); const yaws = new Set();
for (let i = 0; i < 120; i++) { tick(1100.0 + i * 0.1); if (i % 5 === 0) { turned.add(cells().g); yaws.add(get('HeadView:main').ky); } }   // the page's clock ticks every tenth of a second
assert.ok(yaws.size >= 6, 'the idle sweep turns the head through several degrees: ' + [...yaws]);
assert.ok(Math.max(...yaws) <= 14 && Math.min(...yaws) >= -14, 'and stays within 14 degrees of yaw');
assert.ok(turned.size >= 6, 'and the cells follow the turn');
tick(1100.0); const at0 = get('HeadView:main').ky; tick(1100.2); assert.equal(get('HeadView:main').ky, at0, 'a turn changes only on the half second');

// THE PACE (docs/console-face.md 5g): the head never degrades the page. The page's clock ticks every tenth of a second and reads the time, so a tick that comes late says the engine was busy with
// the last frame: a gap of more than two tenths between ticks of the same grid, while the head is turned (or speaking) and the page is shown, stops the idle sweep at that grid and slows the mouth.
const hv = () => get('HeadView:main');
assert.equal(hv().allow, true, 'a head that keeps up with the clock turns');
assert.notEqual(hv().slow, hv().H, 'and no grid is marked slow');
const untilTurned = () => { for (let i = 0; i < 400 && hv().tn !== 1; i++) tick(t + 0.1); assert.equal(hv().tn, 1, 'the head is turned'); };
// a tick that comes more than ten seconds late is a page that was asleep: not counted
untilTurned(); tick(t + 20);
assert.equal(hv().allow, true, 'a page that slept is not a slow head');
// the first late tick after a new grid is the texture being built: not counted
write('DomNode:now:head', 'size', { w: 390, h: 390 }); tick(t + 1.5);
assert.equal(hv().H, 27, 'a side of 390 px is 27 rows');
assert.equal(hv().allow, true, 'the texture of a new grid is not a slow frame');
// a hidden page's timers are slowed by the browser: not the head's doing
untilTurned(); write('Conn:page', 'hidden', true); tick(t + 1.5);
assert.equal(hv().allow, true, 'a hidden page is not a slow head');
write('Conn:page', 'hidden', false); tick(t + 0.1);
// the engine is busy: the next tick comes a second and a half late while the head is turned and the page is shown
untilTurned(); tick(t + 1.5);
assert.equal(hv().allow, false, 'a late tick marks the grid slow');
assert.equal(hv().slow, hv().H);
assert.equal(hv().tn, 0, 'the idle sweep stops');
assert.equal(hv().ky, 0, 'the face is drawn flat');
for (let i = 0; i < 12; i++) { tick(t + 0.5); assert.equal(hv().ky, 0, 'and stays flat'); }
// the mouth steps at most every half second at a slow grid (it changes every tenth at a grid that keeps up)
write('VoicePage:main', 'speaking', true);
let same = 0, moved = 0, prev = cells().g; for (let i = 0; i < 10; i++) { tick(t + 0.1); const now = cells().g; if (now === prev) same++; else moved++; prev = now; }
assert.ok(moved <= 3, 'a slow grid\'s mouth moves at most every half second: ' + moved + ' changes in a second');
write('VoicePage:main', 'speaking', false);
// a new grid (the window is resized) is tried again
write('DomNode:now:head', 'size', { w: 420, h: 420 }); tick(t + 0.1);
assert.equal(hv().H, 30);
assert.equal(hv().allow, true, 'another grid is tried again');
for (let i = 0; i < 20; i++) tick(t + 0.1);
assert.equal(hv().allow, true, 'and a head that keeps up keeps turning');
// the boop: a click on the head shows the character's next poke for three seconds, then it goes
assert.equal(get('DomNode:now:head:line').hidden, true, 'no line before a boop');
tick(1200.0); write('DomNode:now:head', 'clicked', 1200.0); tick(1200.1);
assert.equal(get('DomNode:now:head:line').text, 'Boop!', 'the first poke');
assert.equal(get('DomNode:now:head:line').hidden, false);
tick(1203.5); assert.equal(get('DomNode:now:head:line').hidden, true, 'the line is gone after three seconds');
write('DomNode:now:head', 'clicked', 1204.0); tick(1204.1);
assert.equal(get('DomNode:now:head:line').text, 'Again!', 'the next click is the next poke');

// a HIDDEN tab: the head does no work (no sweep, no mouth step, no turned frame): after the page says it is hidden, ticks write nothing of the head; shown again it runs
f.load('Conn:page', 'Conn', '{}'); write('VoicePage:main', 'speaking', true); write('Conn:page', 'hidden', true); f.drain();
const hid = []; for (let i = 0; i < 30; i++) { t += 0.1; f.tick(t); hid.push(...JSON.parse(f.drain()).writes.filter((w) => String(w.eid).startsWith('HeadView:') || String(w.eid).startsWith('FaceRow:') || String(w.eid).startsWith('DomNode:now:head'))); }
assert.equal(hid.length, 0, 'a hidden page draws no head frame: ' + JSON.stringify(hid).slice(0, 300));
write('Conn:page', 'hidden', false); f.drain();
const shown = []; for (let i = 0; i < 30; i++) { t += 0.1; f.tick(t); shown.push(...JSON.parse(f.drain()).writes.filter((w) => String(w.eid).startsWith('FaceRow:'))); }
assert.ok(shown.length > 0, 'shown again, the head draws');
write('VoicePage:main', 'speaking', false);

// while the Now page is not drawn the head does no work: no tick writes anything of it (not its state, not its nodes)
write('VoicePage:main', 'running', false); write('HeadView:main', 'on', false);
f.drain();
const mine = []; for (let i = 0; i < 20; i++) { t += 0.1; f.tick(t); mine.push(...JSON.parse(f.drain()).writes.filter((w) => String(w.eid).startsWith('HeadView:') || String(w.eid).startsWith('FaceRow:') || String(w.eid).startsWith('DomNode:now:head'))); }
assert.deepEqual(mine, [], 'the head writes nothing per tick while the page is not drawn');

// THE PAGE'S CLOCK PERIOD (`Shell:main.clock_ms`, docs/messenger.md): the host ticks at this period. 100 ms only while the Field view is shown or the head speaks; 500 ms (the head's half second step)
// while the head is drawn and shown; 1000 ms when it is not, and when the tab is hidden.
f.load('Shell:main', 'Shell', '{}'); f.drain();
const ms = () => get('Shell:main').clock_ms;
write('Conn:page', 'hidden', false); write('VoicePage:main', 'speaking', false); write('HeadView:main', 'on', true); write('Shell:main', 'view', 'now');
assert.equal(ms(), 500, 'the head is drawn: its half second step');
write('VoicePage:main', 'speaking', true); assert.equal(ms(), 100, 'the head speaks: a tenth of a second');
write('VoicePage:main', 'speaking', false);
assert.ok(write('Shell:main', 'view', 'field').some((w) => w.eid === 'Shell:main' && w.prop === 'clock_ms' && w.new === 100), 'the host is told the new period (a write of clock_ms)'); assert.equal(ms(), 100, 'the Field view is shown: a tenth of a second');
write('Shell:main', 'view', 'now'); write('HeadView:main', 'on', false); assert.equal(ms(), 1000, 'nothing needs a fast clock: a second');
write('HeadView:main', 'on', true); write('Conn:page', 'hidden', true); assert.equal(ms(), 1000, 'a hidden tab: a second');
write('Shell:main', 'view', 'field'); assert.equal(ms(), 1000, 'a hidden tab: a second, whichever the view');
write('Conn:page', 'hidden', false);
console.log('ok head_view');
