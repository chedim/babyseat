// The page's face is the console's face (docs/console-face.md 5g): the cells of face_cells.c1f on the wasm engine equal, cell for cell, the frames of the console's own renderer
// (tests/fixtures/face/golden.json, made by gen_golden.py from the Legion's faceparam.py), for every pose and every grid in the file, the console's 120 x 60 and 160 x 80 included;
// the character data (face_chars.c1f) is the console's characters.json; the grid follows the space the page measures; a window resize re-lays the rows.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const golden = JSON.parse(read('../fixtures/face/golden.json'));
const chars = JSON.parse(read('../fixtures/face/characters.json'));
const base = JSON.parse(read('../fixtures/face/base.json'));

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

// ONE data source: the character data is characters.json (the canonical copy of graphlink-face, 32 characters) and the base is the vulcan; the page's pack is GENERATED from them (tests/js/gen_face_chars.mjs) and has the characters its cells draw
const data = get('FaceData:main');
assert.deepEqual(Object.keys(data.chars), ['baby', 'bit'], 'the characters built are those of the data (the other 30 are data on the seat\'s graph until their parts are built)');
assert.deepEqual(data.chars.bit, chars.bit, 'the bit of the page is the file\'s bit, key for key');
assert.deepEqual(data.chars.baby, chars.baby, 'the baby of the page is the file\'s baby, key for key');
assert.deepEqual(data.base, base, 'the vulcan of the pack is the file\'s, constant for constant');
assert.equal(Object.keys(chars).length, 32, 'the file has the 32 characters');

// the clock decides the blink (tick x.0: one in ten seconds) and the mouth's opening (the last digit of the tenth); the words of the console's POSES give the other poses
const how = { neutral: ['neutral', false, 1000.5], happy: ['happy', false, 1000.5], blink: ['neutral', false, 1000.0], open: ['neutral', true, 1000.3], sad: ['sad', false, 1000.5], surprised: ['surprised', false, 1000.5] };
const rows = (n) => { const g = [], a = []; for (let j = 0; j < n; j++) { g.push(get('DomNode:now:head:g:' + j).text); a.push(get('DomNode:now:head:a:' + j).text); } return { g, a }; };
let character = 'baby';      // the setting the page reads (`Face:main.character`): `st.character`
const show = (H, pose) => {
  const [word, speaking, at] = how[pose];
  write('NowView:main', 'st', { mood_word: word, mood: null, character }); write('VoicePage:main', 'speaking', speaking);
  tick(at - 0.1); tick(at); return rows(H);   // the page's clock ticks every tenth: a jump of the clock is a late tick, which slows the head (head_view.test.mjs, the pace)
};
write('VoicePage:main', 'running', true); write('HeadView:main', 'yaw', 0); write('HeadView:main', 'pitch', 0);   // front: the turn is face_turn.test.mjs
let frames = 0;
for (const H of [...new Set(Object.keys(golden.frames.baby).map((k) => +k.split(':')[0]))].sort((x, y) => x - y)) {
  write('DomNode:now:head', 'size', { w: 14 * H + 30, h: 14 * H });     // the shorter side is 14 px a row
  for (const pose of Object.keys(how)) {
    const want = golden.frames.baby[`${H}:${pose}`]; if (!want) continue;
    const got = show(H, pose);
    assert.equal(get('HeadView:main').H, H, `${H} rows for a side of ${14 * H}`);
    for (let j = 0; j < H; j++) { assert.equal(got.g[j], want.g[j], `${H} rows, ${pose}: the head's row ${j} is the console's`); assert.equal(got.a[j], want.a[j], `${H} rows, ${pose}: the accent row ${j} is the console's`); }
    frames++;
  }
}
assert.ok(frames >= 40, 'every golden frame was compared: ' + frames);
assert.ok(Object.keys(golden.frames.baby).includes('60:neutral') && Object.keys(golden.frames.baby).includes('80:happy'), 'the console\'s own sizes 120 x 60 and 160 x 80 are among them');

// BIT, the seat's default character (docs/console-face.md 5g): the squared head (SQUARENESS), square eyes, the arch and droop of the mood; it is drawn SCALE (0.32) of the box on a grid of that share of the
// box (the console's scaled.py: W = 2 H x 0.32, H x 0.32, each at least 8 and 4), centred in the box, and does not turn. The golden frames are the console's own, for every grid and pose in the file.
character = 'bit';
let bitFrames = 0;
for (const Hb of [...new Set(Object.keys(golden.frames.bit).map((k) => +k.split(':')[0]))].sort((x, y) => x - y)) {
  write('DomNode:now:head', 'size', { w: 14 * Hb + 30, h: 14 * Hb });
  const w = Math.max(8, Math.round(2 * Hb * 0.32)), h = Math.max(4, Math.round(Hb * 0.32));
  for (const pose of Object.keys(how)) {
    const want = golden.frames.bit[`${Hb}:${pose}`]; if (!want) continue;
    const got = show(h, pose);
    const v = get('HeadView:main');
    assert.deepEqual([v.W, v.H], [w, h], `bit: a box of ${Hb} rows is drawn on ${w} x ${h}`);
    assert.equal(v.tn, 0, 'a squared head does not turn');
    for (let j = 0; j < h; j++) { assert.equal(got.g[j], want.g[j], `bit ${Hb} rows, ${pose}: the head's row ${j} is the console's`); assert.equal(got.a[j], want.a[j], `bit ${Hb} rows, ${pose}: the accent row ${j} is the console's`); }
    bitFrames++;
  }
}
assert.ok(bitFrames >= 40, 'every golden frame of bit was compared: ' + bitFrames);
// the small grid sits in the middle of the box: the box is the full one (40 rows = 480 units a side), the grid's origin moves to the centre (27 columns and 13.5 rows in, whole cells)
write('DomNode:now:head', 'size', { w: 14 * 40, h: 14 * 40 });
assert.equal(get('HeadView:main').vb, `${-Math.floor((80 - 26) / 2) * 6} ${-Math.floor((40 - 13) / 2) * 12} 480 480`, 'bit: the box of 40 rows, its 26 x 13 cells centred');
character = 'baby'; write('NowView:main', 'st', { mood_word: 'neutral', mood: null, character });

// the grid follows the space: about 14 px per row, W = 2 H, between 16 and 80 rows; a wider box does not widen the grid (the box of cells is square)
const gridOf = (w, h) => { write('DomNode:now:head', 'size', { w, h }); tick(t + 0.1); const v = get('HeadView:main'); return [v.W, v.H]; };
assert.deepEqual(gridOf(654, 422), [60, 30]); assert.deepEqual(gridOf(2000, 422), [60, 30]); assert.deepEqual(gridOf(351, 480), [50, 25]);
assert.deepEqual(gridOf(40, 40), [32, 16], 'a tiny box keeps 16 rows'); assert.deepEqual(gridOf(5000, 5000), [160, 80], 'a huge box stops at 80 rows');
assert.deepEqual(gridOf(0, 0), [undefined, undefined], 'a box with no size draws nothing (the head is hidden outside voice mode)');
// a window resize re-lays the grid: the rows beyond the new grid are emptied, the rows within are the new grid's
gridOf(1120, 1120); tick(t + 0.1);
assert.equal(get('DomNode:now:head:g:79').text.length, 160, 'at 80 rows the last row has 160 cells');
const small = gridOf(300, 300); tick(t + 0.1);
assert.deepEqual(small, [42, 21]); assert.equal(get('DomNode:now:head:g:20').text.length, 42); assert.equal(get('DomNode:now:head:g:21').text, '', 'the rows beyond the grid are empty');
assert.equal(get('DomNode:now:head:cells').viewBox, '0 0 252 252', 'the box of cells is 6 x 12 units a cell');
assert.equal(get('DomNode:now:head:g:5').textLength, 252, 'a row is pinned to its width');
// the same face at the new size is the console's at that size: 21 rows is not in the golden file, 20 and 24 are: the size that makes them
write('DomNode:now:head', 'size', { w: 300, h: 280 }); write('VoicePage:main', 'speaking', false); write('NowView:main', 'st', { mood_word: 'happy', mood: null }); tick(1000.5);
const w20 = golden.frames.baby['20:happy']; const g20 = rows(20);
assert.deepEqual(g20.g, w20.g, 'after a resize the cells are the console\'s at the new size');

// a character the page has no data for draws the baby (the setting names a character the data lacks)
write('NowView:main', 'st', { mood_word: 'happy', mood: null, character: 'no-such-character' }); tick(1000.6);
assert.equal(get('HeadView:main').cname, 'baby');
console.log('ok face_cells', frames, 'frames');
