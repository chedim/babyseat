// The graph link, slice 1 (#1143), the page's CAPABILITIES as data, no browser: what `Host.describe()` reads from the loaded packs (PACK/IMPORT lines, their transitive closure), the DOM allow-list as data
// with a hash, and the placement rule "a pack may run on a VM that provides every pack of its import closure" (docs/graph-link.md, "Placement by imports").
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { pack_facts, closure, eligible, dom_map_report, DOM_PACK, FETCH_PACK } from '../../membrane/apps/barest.c1f/ui/fieldvm.js';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const app = path.join(repo, 'membrane/apps/barest.c1f');
const files = (dir) => readdirSync(dir).filter((f) => f.endsWith('.c1f')).map((f) => [f.slice(0, -4), readFileSync(path.join(dir, f), 'utf8')]);

// 1. requires = the pack's own IMPORT lines, parsed here a second way (line by line), for every pack of the page and of the seat
for (const [name, src] of [...files(app), ...files(path.join(repo, 'membrane/packs')), ['dom', DOM_PACK], ['fetch', FETCH_PACK]]) {
  const want = src.split('\n').filter((l) => l.startsWith('IMPORT ')).map((l) => l.split(/\s+/)).map((w) => ({ pack: w[1], major: Number(w[2]) }));
  const f = pack_facts(src);
  assert.deepEqual(f.imports, want, `${name}: requires is the IMPORT lines`);
  assert.equal(f.pack, src.split('\n').find((l) => l.startsWith('PACK ')).split(/\s+/)[1], `${name}: the pack's own name`);
}

// 2. the closure is transitive, in discovery order, leaves the pack itself out, names a pack nobody loaded, and survives a cycle
const f = {
  a: pack_facts('PACK a 1\nIMPORT b 1\nIMPORT dom 1\n'), b: pack_facts('PACK b 2\nIMPORT c 3\n'), c: pack_facts('PACK c 3\nIMPORT a 1\n'), dom: pack_facts(DOM_PACK),
};
assert.deepEqual(closure('a', f), [{ pack: 'b', major: 1 }, { pack: 'dom', major: 1 }, { pack: 'c', major: 3 }]);
assert.deepEqual(closure('dom', f), []);
assert.deepEqual(closure('z', { z: pack_facts('PACK z 1\nIMPORT nowhere 4\n') }), [{ pack: 'nowhere', major: 4 }]);

// 3. placement: the page provides what it loads (dom, fetch and the view packs); the seat what barest.packs loads
const seatPacks = readFileSync(path.join(repo, 'membrane/apps/barest.packs'), 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
const seat = seatPacks.map((n) => { const x = pack_facts(readFileSync(path.join(repo, 'membrane/packs', n + '.c1f'), 'utf8')); return { pack: x.pack, major: x.major }; });
const page = [DOM_PACK, FETCH_PACK].map((s) => { const x = pack_facts(s); return { pack: x.pack, major: x.major }; });
const vms = { seat, page };
const needs = (src, all) => { const g = { ...Object.fromEntries(all.map(([n, s]) => [n, pack_facts(s)])) }; const me = pack_facts(src); g.me = me; return closure('me', g); };
assert.deepEqual(eligible(needs('PACK v 1\nIMPORT dom 1\nIMPORT fetch 1\n', []), vms), { vms: ['page'], conflict: {} }, 'dom + fetch: the page');
assert.deepEqual(eligible(needs('PACK s 1\nIMPORT sql 1\n', []), vms), { vms: ['seat'], conflict: {} }, 'sql: the seat');
const mix = eligible(needs('PACK m 1\nIMPORT dom 1\nIMPORT sql 1\n', []), vms);
assert.deepEqual(mix, { vms: [], conflict: { seat: ['dom'], page: ['sql'] } }, 'dom + sql: no one VM, the conflict names the imports');
assert.deepEqual(eligible(needs('PACK p 1\n', []), vms), { vms: ['seat', 'page'], conflict: {} }, 'a pure pack: both');
assert.deepEqual(eligible([{ pack: 'dom', major: 9 }], vms).vms, [], 'a major the VM does not provide is not provided');
// a pack that imports a page-only pack, through another pack: the closure decides
const chain = [['viewlib', 'PACK viewlib 1\nIMPORT dom 1\n']];
assert.deepEqual(eligible(needs('PACK w 1\nIMPORT viewlib 1\n', chain), { seat, page: [...page, { pack: 'viewlib', major: 1 }] }).vms, ['page'], 'dom comes in through viewlib');

// 4. what the page's DOM host does, as data: it reflects (no table), the verbs it answers, and a hash of that
const rep = dom_map_report();
assert.equal(rep.mode, 'reflect'); assert.equal(rep.tags, 'any'); assert.equal(rep.attrs, 'any');
assert.deepEqual(rep.verbs.DomNode, ['call', 'get', 'set', 'listen']); assert.deepEqual(rep.verbs.Js, ['call', 'get', 'set', 'listen']);
assert.equal(rep.allow, undefined, 'there is no allow-list to report');
assert.match(rep.hash, /^[0-9a-f]{8}$/);
assert.equal(dom_map_report().hash, rep.hash, 'the hash is stable');
console.log('link caps: ok');
