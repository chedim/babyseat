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
