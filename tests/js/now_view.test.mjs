// The graph view (now_view.c1f) draws every connected peer: the list of roles names and describes a peer, it does not decide which are drawn.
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
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the view loads');

const now = 1000;
f.load('NowView:main', 'NowView', '{}');
// `os` is described and holds entities; `lsp` and `membrama` are connected, described by nothing and hold nothing
f.write('NowView:main', 'machine', JSON.stringify({ nodes: [{ id: 'Ns:os', cls: 'Peer', n: 3 }] }), now);
f.write('NowView:main', 'st', JSON.stringify({ links: [{ id: 'Vm:os', link: 'up' }, { id: 'Vm:lsp', link: 'up' }, { id: 'Vm:membrama', link: 'up' }] }), now);
f.drain();

const scene = JSON.parse(f.get('NowView:main')).scene3d;
assert.deepEqual(scene.peers.map((p) => p.id).sort(), ['lsp', 'membrama', 'os']);
const lsp = scene.peers.find((p) => p.id === 'lsp');
assert.equal(lsp.title, 'lsp'); assert.equal(lsp.what, 'A connected peer');
assert.equal(scene.peers.find((p) => p.id === 'os').title, 'Computer');
console.log('ok now_view');

// "Answered at hh:mm in mm:ss" reads the `at` of the messages, whatever shape their ids have (the reactor's message id is its report id)
f.write('NowView:main', 'chat', JSON.stringify([
  { id: '1797921000000-00000001', text: 'hi', sent_by: '', at: 1797921000 },
  { id: 'membrane--Chat-main-7', text: '', response: 'hello', sent_by: 'reactor', at: 1797921083 },
]), now);
f.drain();
const lines = JSON.parse(f.get('NowView:main')).lines_st;
assert.match(lines[lines.length - 1].t, /^Answered at \d\d:\d\d in 01:23$/);
console.log('ok now_view answered at');

// the glow is the seat's (docs/console-face.md 5f2): `busy`, the pulses and the constants of the graph are read from its answer, the page decides none of them
f.write('NowView:main', 'gl', JSON.stringify({ working: false, rows: [], read_level: 0.6, write_level: 1, min_gap_s: 0.7, fade_per_s: 0.24 }), now);
f.drain();
let nv = JSON.parse(f.get('NowView:main'));
assert.equal(nv.busy, false); assert.equal(nv.scene3d.busy, false); assert.deepEqual(nv.scene3d.pulses, []);
assert.deepEqual(nv.scene3d.glow, { read_level: 0.6, write_level: 1, min_gap_s: 0.7, fade_per_s: 0.24 });
f.write('NowView:main', 'gl', JSON.stringify({ working: true, rows: [{ k: '000000000007', eid: 'os::File:a', kind: 'write', at: 1, ns: 'os', writer: 'fs' }, { k: 'r1:Chat:main.waiting', eid: 'Chat:main', kind: 'read', at: 1, ns: 'seat', writer: 'seat' }], read_level: 0.6, write_level: 1, min_gap_s: 0.7, fade_per_s: 0.24 }), now);
f.drain();
nv = JSON.parse(f.get('NowView:main'));
assert.equal(nv.busy, true); assert.equal(nv.scene3d.busy, true);
assert.deepEqual(nv.scene3d.pulses.map((p) => [p.k, p.a, p.b]), [['000000000007#w', 'fs', 'os'], ['r1:Chat:main.waiting#r', 'seat', 'seat']]);
console.log('ok now_view glow');
// the answer of the route reaches `gl`, and its `head` is where the next look starts
f.load('Fetch:now:glow', 'Fetch', '{}');
f.write('NowView:main', 'wait_l', 'true', now);
f.write('Fetch:now:glow', 'request_result', JSON.stringify({ status: 'ok', http_status: 200, body: JSON.stringify({ glow: { working: true, head: '000000000042', rows: [], read_level: 0.6, write_level: 1, min_gap_s: 0.7, fade_per_s: 0.24 } }) }), now);
f.drain();
nv = JSON.parse(f.get('NowView:main'));
assert.equal(nv.lcur, '000000000042'); assert.equal(nv.gl.working, true); assert.equal(nv.wait_l, false);
console.log('ok now_view glow route');

// a message of a participant (a sender the seat knows by name, not the person, not the reactor) answers the waiting message: a bubble on the seat side with its name, no 'No reply yet'
f.write('NowView:main', 'chat', JSON.stringify([
  { id: '1797921000000-00000001', text: 'hi', sent_by: '', at: 1797921000 },
  { id: '1797921050000-00000002', text: 'on it, here is the fix', sent_by: 'claude-code', name: 'Claude Code', at: 1797921050 },
]), now);
f.drain();
nv = JSON.parse(f.get('NowView:main'));
assert.deepEqual(nv.waiting, [], 'the participant answered the waiting message');
assert.match(nv.lines_st[nv.lines_st.length - 1].t, /^Answered/);
assert.ok(!JSON.stringify(nv.lines_st).includes('No reply yet'));
const bubble = nv.lines_say.find((l) => l.t === 'on it, here is the fix');
assert.equal(bubble.p, 'DomNode:now:g:seat', 'the bubble is on the seat side');
assert.ok(nv.lines_say.some((l) => l.c === 'nv-who' && l.t === 'Claude Code'), 'labelled with its name');
console.log('ok now_view participant answers');
