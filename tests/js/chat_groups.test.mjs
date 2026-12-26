// The groups of the chat on the Now page and its window of two (docs/messenger.md, "The chat on the Now page"), the operator's example step by step.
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
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the packs load');
let t = 1000;
const get = (e) => JSON.parse(f.get(e)) || {};
f.load('NowView:main', 'NowView', '{}');
const put = (rows) => { t += 1; f.write('NowView:main', 'chat', JSON.stringify(rows), t); f.drain(); f.tick(t); f.drain(); return get('NowView:main'); };
const row = (id, who, text) => who === 'me' ? { id, text, sent_by: '', at: 1 } : { id, text: '', response: text, sent_by: 'reactor', at: 1 };
const A = row('1', 'me', 'A'), B = row('2', 'me', 'B'), C = row('3', 'seat', 'C'), D = row('4', 'seat', 'D'), E = row('5', 'me', 'E'), F = row('6', 'seat', 'F');
const view = (v) => v.win.map((g) => g.who + ':' + g.rows.join(''));

assert.deepEqual(view(put([])), [], 'nothing said: no group');
assert.deepEqual(view(put([A, B])), ['me:AB'], 'A, B from the person are one group');
assert.deepEqual(view(put([A, B, C])), ['me:AB', 'seat:C'], 'C closes AB and opens C');
assert.deepEqual(view(put([A, B, C, D])), ['me:AB', 'seat:CD'], 'D joins C');
assert.deepEqual(view(put([A, B, C, D, E])), ['seat:CD', 'me:E'], 'E opens a group; AB leaves the view');
assert.deepEqual(view(put([A, B, C, D, E, F])), ['me:E', 'seat:F'], 'F opens a group; CD leaves the view');
const v = put([A, B, C, D, E, F]);
assert.equal(v.groups.length, 4, 'every group is kept: only the view is two');
assert.deepEqual(v.slots.map((s) => [s.k, s.h, s.c.includes('nv-new')]), [['DomNode:now:g:seat', false, true], ['DomNode:now:g:me', false, false]], 'the slot of the newer group is the lower one');
// a row of the seat or a worker is no part of the chat
assert.deepEqual(view(put([A, { id: '9', text: 'tick', sent_by: 'seat', at: 1 }, B])), ['me:AB'], 'chatter between two messages of one sender does not split their group');
console.log('ok chat_groups');
