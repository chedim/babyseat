// The generator of the face's character data (docs/console-face.md 5g, "The character is DATA, one source"): the shipped packs are what the two JSON files make, a hand edit is found,
// the seat's pack has all 32 records and the vulcan as the files have them (read back by the engine, a float stays a float), the page's has only the characters its cells draw,
// and the seat's pack does not import `dom` (so it is not sent to the page). Run: node tests/js/gen_face_chars.test.mjs
import { readFileSync, writeFileSync, mkdtempSync, copyFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const gen = here('gen_face_chars.mjs'), app = here('../../membrane/apps/barest.c1f/');
const PAGE = app + 'face_chars.c1f', SEAT = app + 'characters.c1f';
const charsText = readFileSync(here('../fixtures/face/characters.json'), 'utf8'), chars = JSON.parse(charsText), base = JSON.parse(readFileSync(here('../fixtures/face/base.json'), 'utf8'));
const run = (...a) => spawnSync(process.execPath, [gen, ...a], { encoding: 'utf8' });
const dir = mkdtempSync(tmpdir() + '/genfc-');

// the shipped packs are what the files make
let r = run('--check'); assert.equal(r.status, 0, r.stdout + r.stderr);

// a hand edit of either is found (the other is the shipped one)
for (const [flag, src, other, otherSrc] of [['--page-out', PAGE, '--seat-out', SEAT], ['--seat-out', SEAT, '--page-out', PAGE]]) {
  const p = dir + '/' + src.split('/').pop(); writeFileSync(p, readFileSync(src, 'utf8').replace("'HEAD_A'", "'HEAD_AA'"));
  assert.notEqual(run('--check', flag, p, other, otherSrc).status, 0, `${src}: a changed pack is not the generated one`);
}

// what the engine reads back from the text
const readBack = (path, extra = '') => {
  initSync({ module: readFileSync(here('../../membrane/apps/barest.c1f/ui/fieldvm_core_bg.wasm')) });
  const f = new Field(); const text = readFileSync(path, 'utf8').split('\n').filter((l) => /^(FaceData\.(base|chars) getter|Character\.kind|FaceData\.kind)/.test(l)).join('\n');
  f.set_pack('t', 'PACK t 1\n' + text + '\n'); assert.deepEqual(JSON.parse(f.pack_errors()), {});
  f.load('FaceData:main', 'FaceData', '{}'); f.tick(1); f.drain(); return f.get('FaceData:main');
};
const seat = readBack(SEAT), page = readBack(PAGE);
assert.equal(Object.keys(chars).length, 32);
assert.deepEqual(JSON.parse(seat).chars, chars, 'the seat has the 32 records as the file has them'); assert.deepEqual(JSON.parse(seat).base, base);
assert.deepEqual(Object.keys(JSON.parse(page).chars), ['baby', 'bit']); assert.deepEqual(JSON.parse(page).chars.baby, chars.baby); assert.deepEqual(JSON.parse(page).chars.bit, chars.bit); assert.deepEqual(JSON.parse(page).base, base);
// a float stays a float and an integer an integer: the floats written with .0 in the two files come back from the engine with .0, kind by kind and number by number
const count = (t) => { const m = {}; for (const x of t.match(/-?\d+\.0(?![0-9])/g) || []) m[x] = (m[x] || 0) + 1; return m; };
const baseText = readFileSync(here('../fixtures/face/base.json'), 'utf8');
assert.deepEqual(count(seat), count(charsText + baseText), 'the floats written with .0 come back with .0');
assert.ok(Object.keys(count(charsText)).length > 5, 'the file has floats written with .0');

// the seat's pack is not the page's
const seatText = readFileSync(SEAT, 'utf8'), pageText = readFileSync(PAGE, 'utf8');
assert.ok(seatText.includes('GENERATED') && !seatText.split('\n').some((l) => l.startsWith('IMPORT dom')), 'no IMPORT dom: the seat does not send it to the page');
assert.ok(pageText.includes('GENERATED') && pageText.split('\n').some((l) => l.startsWith('IMPORT dom')));
assert.ok(seatText.includes('Boot.started on-setter seed-face-data') && seatText.includes('FaceData.of on-setter seed-characters'));
console.log('ok gen_face_chars');
