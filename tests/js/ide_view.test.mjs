// The map's page packs (membrane/apps/babycode.c1f: ide_data, ide_view; docs/babycode.md) on the wasm engine in Node, with the shell. The test plays the HOST: a `Fetch:<x>.request` is answered by a write of `request_result`
// and the CLOCK is `tick`. Asserted: the tab registers, nothing is read while it is not in front, the read is the door's `run_cliff` of `IdeBoard:main.data`, the nodes on their decks coloured by state, babyclaude beside its module,
// the state filter, the click that opens the card and marks the edges, a failed read, and that nothing is drawn between data changes.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const app = (n) => read('../../membrane/apps/babycode.c1f/' + n + '.c1f');

const T0 = 1_800_000_000;           // 2027-01-15 08:00:00 UTC
const DAY = 86400;
function world() {
  const f = new Field();
  f.set_pack('dom', "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n");
  f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
  f.set_pack('shell_view', read('../../membrane/apps/barest.c1f/shell_view.c1f'));
  f.set_pack('now_view', read('../../membrane/apps/barest.c1f/now_view.c1f'));
  for (const n of ['ide_data', 'ide_view']) f.set_pack(n, app(n));
  assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the packs load');
  const w = { f, t: T0, log: [] };
  w.flush = () => { for (;;) { const o = JSON.parse(f.drain()); w.log.push(...o.writes); const gone = o.writes.filter((x) => x.prop === 'retire' && x.new === true); for (const x of gone) f.remove(x.eid, w.t); if (!gone.length) return; } };
  w.get = (e) => JSON.parse(f.get(e));
  w.write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), w.t); w.flush(); };
  w.tick = (dt = 4) => { w.t += dt; f.tick(w.t); w.flush(); };
  w.n = (k) => w.get(k) || {};
  w.asked = () => (w.get('Fetch:ide:data') || {}).request;
  w.reqs = () => w.log.filter((e) => e.eid === 'Fetch:ide:data' && e.prop === 'request' && !e.born).length;
  w.reply = (body) => w.write('Fetch:ide:data', 'request_result', { id: w.asked().id, status: 'ok', rc: 0, head: '200', http_status: 200, headers: {}, body: JSON.stringify({ jsonrpc: '2.0', id: 1, result: { content: [{ type: 'text', text: JSON.stringify(body) }] } }), started: w.t, finished: w.t, ms: 1 });
  w.fail = (why) => w.write('Fetch:ide:data', 'request_result', { id: w.asked().id, status: 'error', rc: 1, head: why, started: w.t, finished: w.t, ms: 1 });
  w.open = () => { f.load('Shell:main', 'Shell', '{}'); f.load('Conn:page', 'Conn', '{}'); w.write('Conn:page', 'hidden', false); w.write('Shell:main', 'open', true); };
  w.show = (name) => { w.write('Nav:' + name, 'active', true); };
  w.hide = (name) => { w.write('Nav:' + name, 'active', false); };
  return w;
}
const mod = (name, o) => ({ id: name, name, kind: 'pack', layer: 1, state: 'stable', note: '', branch: '', since: T0 - 30 * DAY, imports: [], used_by: [], worked_by: [], doc: null, dirty: false, commits: [], ...o });
const DATA = {
  structures: { project: { groups: [{ key: 'all', label: 'All' }] }, part: { groups: [{ key: 'classes', label: 'classes' }] }, class: { groups: [{ key: 'all', label: 'All' }, { key: 'lazy', label: 'lazy getters', f: 'k', v: ['lazy getter'] }] } },
  states: ['stable', 'under construction', 'being rebuilt', 'parked', 'planned'],
  kinds: [{ kind: 'pack', dir: 'membrane/packs', template: 'PACK <name> 1\n-- <description>\n' }, { kind: 'app', dir: 'membrane/apps', template: '<name>.c1f/\n  help/\n' }, { kind: 'peer', dir: '', template: '' }, { kind: 'engine', dir: '', template: '' }],
  workers: [{ name: 'babyclaude', on: 'IdeModule:b' }],
  modules: [
    mod('cliffvm', { kind: 'engine', layer: 0, used_by: ['a', 'b', 'x'] }),
    mod('graphlink-os', { kind: 'peer', layer: 0, state: 'parked', note: 'later' }),
    mod('a', { classes: [{ n: 'Alpha', g: ['one', 'two'], m: [{ n: 'one', k: 'getter' }, { n: 'two · getter', k: 'getter' }, { n: 'two · setter', k: 'setter' }] }, { n: 'Beta', g: ['x'], m: [{ n: 'x', k: 'lazy getter' }] }], imports: ['cliffvm'], used_by: ['b', 'x'], doc: 'docs/a.md', since: T0 - 3 * DAY, commits: [{ h: 'c2', at: T0 - DAY, s: 'x gets a view' }, { h: 'c1', at: T0 - 3 * DAY, s: 'first a' }] }),
    mod('b', { imports: ['a', 'cliffvm'], used_by: ['x'], state: 'being rebuilt', note: 'new door', branch: 'main', worked_by: ['babyclaude'], dirty: true, activity: { who: 'fork-7', what: 'x', when: 1, why: 'y', where: 'b' }, plans_left: 3, plans_since: 5, done: true }),
    mod('x', { kind: 'app', layer: 2, state: 'under construction', imports: ['a', 'b'], dirty: true }),
  ],
};

let n = 0;
const scenario = (name, fn) => { fn(); n++; console.log('  ok', name); };
const node = (w, m) => w.n('DomNode:ide:node:' + m);

scenario('the shell registers the Map tab', () => {
  const w = world(); w.open();
  assert.equal(w.n('Nav:ide').title, 'Map'); assert.ok(w.n('Nav:ide').order > 10);
  assert.equal(w.n('Nav:ship').title, undefined, 'the station is not a tab: it is around the home panel'); assert.equal(w.n('Home:ide').view, undefined, 'babycode writes no Home: the chat is home');
});

scenario('the station is the home: it is read once the page is drawn, one call at a time, the door run_cliff of IdeBoard:main.data; the Map tab asks no second one', () => {
  const w = world(); w.open(); w.tick();
  const rq = w.asked(); assert.equal(w.reqs(), 1, 'the home reads');
  assert.equal(rq.url, '/mcp'); assert.equal(rq.method, 'POST');
  const body = JSON.parse(rq.body);
  assert.equal(body.params.name, 'run_cliff'); assert.match(body.params.arguments.code, /IdeBoard:main/); assert.match(body.params.arguments.code, /data/);
  const before = w.reqs(); w.show('ide'); w.tick(1); assert.equal(w.reqs(), before, 'a call still out is not asked again');
});

scenario('every module is a node on the deck of its layer, with its state in the class and in the legend counts', () => {
  const w = world(); w.open(); w.show('ide'); w.tick(); w.reply(DATA); w.tick(0.1);
  assert.equal(node(w, 'x').parent, 'DomNode:ide:row:2'); assert.equal(node(w, 'a').parent, 'DomNode:ide:row:1'); assert.equal(node(w, 'cliffvm').parent, 'DomNode:ide:row:0'); assert.equal(node(w, 'graphlink-os').parent, 'DomNode:ide:row:0');
  assert.equal(w.n('DomNode:ide:row:1').parent, 'DomNode:ide:deck:1');
  assert.match(node(w, 'x').class, /under-construction/); assert.match(node(w, 'b').class, /being-rebuilt/); assert.match(node(w, 'graphlink-os').class, /parked/); assert.match(node(w, 'a').class, /stable/);
  assert.match(w.n('DomNode:ide:deckh:0').text, /2/); assert.match(w.n('DomNode:ide:deckh:2').text, /1/);
  assert.equal(w.n('DomNode:ide:chip:all').text, 'All · 5'); assert.equal(w.n('DomNode:ide:chip:parked').text, 'parked · 1'); assert.equal(w.n('DomNode:ide:chip:stable').text, 'stable · 2');
  assert.match(w.n('DomNode:ide:leg').text, /dashed = parked/, 'the legend says what the borders mean');
});

scenario('babyclaude is shown beside the module it is at, and only there', () => {
  const w = world(); w.open(); w.show('ide'); w.tick(); w.reply(DATA); w.tick(0.1);
  assert.match(node(w, 'b').text, /babyclaude/); assert.ok(!/babyclaude/.test(node(w, 'a').text));
});

scenario('a state button filters the nodes; a node that left the data or the filter leaves the page; All brings them back', () => {
  const w = world(); w.open(); w.show('ide'); w.tick(); w.reply(DATA); w.tick(0.1);
  w.write('DomNode:ide:chip:parked', 'clicked', w.t + 1);
  assert.equal(w.get('DomNode:ide:node:a'), null); assert.ok(w.get('DomNode:ide:node:graphlink-os'));
  assert.match(w.n('DomNode:ide:chip:parked').class, /on/);
  w.write('DomNode:ide:chip:all', 'clicked', w.t + 2);
  assert.ok(w.get('DomNode:ide:node:a'));
  w.tick(); w.reply({ ...DATA, modules: DATA.modules.filter((m) => m.name !== 'x') }); w.tick(0.1);
  assert.equal(w.get('DomNode:ide:node:x'), null);
});

scenario('a click on a node opens the card (state, note, branch, edges, docs, who works there, last commits) and marks the edges', () => {
  const w = world(); w.open(); w.show('ide'); w.tick(); w.reply(DATA); w.tick(0.1);
  w.write('DomNode:ide:node:a', 'clicked', w.t + 1);
  const p = w.n('Panel:detail');
  assert.equal(p.owner, 'ide'); assert.equal(w.n('Shell:main').view, 'card'); assert.equal(w.n('Shell:main').topic, 'DomNode:ide:node:a'); assert.equal(p.open, undefined, 'no slide-over'); assert.equal(p.title, 'a'); assert.equal(p.sub, 'pack');
  const rows = Object.fromEntries(p.rows.map((r) => [r.label, r.text]));
  assert.equal(rows['State'], 'stable'); assert.equal(rows['Imports'], 'cliffvm'); assert.equal(rows['Imported by'], 'b x'); assert.equal(rows['Docs'], 'docs/a.md');
  assert.match(rows['Last commits'], /c2 x gets a view · c1 first a/); assert.match(rows['Since'], /^2027-01-12$/);
  assert.match(node(w, 'a').class, /sel/); assert.match(node(w, 'cliffvm').class, /imp/); assert.match(node(w, 'b').class, /usedby/); assert.match(node(w, 'x').class, /usedby/); assert.ok(!/imp|usedby/.test(node(w, 'graphlink-os').class));
  w.write('DomNode:ide:node:b', 'clicked', w.t + 2);
  const r2 = Object.fromEntries(w.n('Panel:detail').rows.map((r) => [r.label, r.text]));
  assert.equal(r2['State'], 'being rebuilt'); assert.equal(r2['Note'], 'new door'); assert.equal(r2['Branch'], 'main'); assert.equal(r2['Working here'], 'babyclaude');
});

scenario('a failed read is a note on the page and the last nodes stay', () => {
  const w = world(); w.open(); w.show('ide'); w.tick(); w.reply(DATA); w.tick(); w.fail('connection refused'); w.tick(0.1);
  assert.equal(w.n('DomNode:ide:note').hidden, false); assert.match(w.n('DomNode:ide:note').text, /connection refused/);
  assert.ok(w.get('DomNode:ide:node:a'));
  w.tick(); w.reply(DATA); w.tick(0.1); assert.equal(w.n('DomNode:ide:note').hidden, true, 'the next good read clears it');
});

scenario('the same data again draws nothing again (no work between changes)', () => {
  const w = world(); w.open(); w.show('ide'); w.tick(); w.reply(DATA); w.tick(0.1);
  const k = w.log.length; w.tick(); w.reply(DATA); w.tick(0.1);
  const again = w.log.filter((e, i) => i >= k && e.eid.startsWith('DomNode:ide:') && e.prop !== 'request');
  assert.equal(again.length, 0, 'no DomNode written: ' + JSON.stringify(again.slice(0, 3)));
});

const SHIP = 'DomNode:ide:ship';
const home = () => { const w = world(); w.open(); w.tick(); w.reply(DATA); w.tick(0.1); return w; };
scenario('the station is the surround of the home panel: a canvas under the chat, the graph scene hidden, ONE value', () => {
  const w = home(); const sh = w.n('Shell:main');
  assert.equal(sh.view, 'now'); assert.equal(w.n('Nav:now').title, undefined, 'home is not a tab'); assert.equal(w.n('NowView:main').surround, 'cage'); assert.equal(w.n('DomNode:now:world').hidden, true); assert.ok(w.n('DomNode:now:world').scene == null, 'no graph scene is written behind the station');
  assert.equal(w.n(SHIP).tag, 'canvas'); assert.equal(w.n(SHIP).parent, 'DomNode:now:root'); assert.match(w.n(SHIP).class, /nv-world/); assert.equal(w.n(SHIP).before, 'DomNode:now:main', 'under the centre panel'); assert.equal(w.n('DomNode:ide:sroot').parent, 'DomNode:now:root');
  const v = w.n(SHIP).ship; assert.equal(v.mods.length, 5); assert.equal(v.structure.groups[0].label, 'All', 'the project cube ships its structure'); assert.equal(v.sel, null); assert.equal(v.pick, null);
  const b = v.mods.find((m) => m.n === 'b'); assert.deepEqual([b.l, b.s, b.w, b.i, b.u], [1, 'being rebuilt', true, ['a', 'cliffvm'], ['x']]);
  assert.equal(b.pl, 3, 'plans left reach the canvas'); assert.equal(b.ps, 5); assert.equal(b.dn, true); assert.equal(b.act.who, 'fork-7', 'the activity of a part reaches the canvas as act'); assert.equal(v.mods.find((m) => m.n === 'a').act, null, 'no activity, null'); assert.equal(v.mods.find((m) => m.n === 'cliffvm').l, 0); assert.equal(v.mods.find((m) => m.n === 'x').l, 2);
  assert.equal(w.n('DomNode:ide:sc:parked').text, 'parked · 1'); assert.equal(w.n('DomNode:ide:sl:a').parent, 'DomNode:ide:slrow', 'the parts are also a list of buttons (keyboard)');
  const k = w.log.length; w.tick(); w.reply(DATA); w.tick(0.1);
  assert.equal(w.log.slice(k).filter((e) => e.eid.startsWith('DomNode:ide:') && e.prop !== 'request').length, 0, 'the same data writes nothing to the canvas');
});
scenario('the style of the surround is chosen from the graph: the list is held by NowView, writing the prop redraws the canvas value without a restart, the selection stays, an unknown value is the station', () => {
  const w = home(); assert.deepEqual(w.n('NowView:main').surrounds, ['cage', 'station', 'building']); assert.equal(w.n('NowView:main').surround_style, 'cage', 'a fresh page opens in the cage'); assert.equal(w.n(SHIP).ship.style, 'cage'); assert.equal(w.n('DomNode:now:root')['data-surround'], 'cage');
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); assert.equal(w.n(SHIP).ship.sel, 'a');
  w.write('NowView:main', 'surround', 'building'); assert.equal(w.n('NowView:main').surround_style, 'building'); assert.equal(w.n(SHIP).ship.style, 'building', 'the canvas is told the new style'); assert.equal(w.n(SHIP).ship.sel, 'a', 'the selection stays'); assert.equal(w.n('DomNode:now:root')['data-surround'], 'building');
  assert.equal(w.n(SHIP).ship.mods.length, 5, 'the same data'); assert.equal(w.n(SHIP).tag, 'canvas', 'the same canvas');
  w.write('NowView:main', 'surround', 'nonsense'); assert.equal(w.n(SHIP).ship.style, 'cage', 'an unknown style falls back to the default, the cage'); assert.equal(w.n(SHIP).ship.sel, 'a');
  w.write('NowView:main', 'surround', 'building'); w.write('NowView:main', 'surround', 'station'); assert.equal(w.n(SHIP).ship.style, 'station');
});
scenario('the filter of the ship dims the others through the value', () => {
  const w = home(); w.write('DomNode:ide:sc:parked', 'clicked', w.t + 1);
  assert.equal(w.n(SHIP).ship.pick, 'parked'); assert.ok(w.n(SHIP).ship.mods.length === 5);
  w.write('DomNode:ide:sc:all', 'clicked', w.t + 2); assert.equal(w.n(SHIP).ship.pick, null);
});
scenario('a click on a part pushes the Now page with the module as its topic: the card above the chat, the composer stays empty (the selection is graph state, not text)', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 });
  const sh = w.n('Shell:main'); assert.equal(sh.view, 'now'); assert.deepEqual(sh.stack, [{ view: 'now', topic: 'IdeModule:a' }]); assert.equal(sh.topic, 'IdeModule:a');
  assert.equal(w.n(SHIP).ship.sel, 'a', 'the ship keeps the selection');
  assert.equal(w.n('DomNode:ide:topic').tag, undefined, 'no details panel exists: the facts are the cells of the hat');
  const cells = w.n(SHIP).ship.info.cells.map((c) => c.t); assert.match(cells[0], /^a · /); assert.equal(cells[1], 'State: stable'); assert.ok(cells.includes('Docs: docs/a.md')); assert.ok(cells.some((c) => /^Last commit: c2 x gets a view/.test(c)), 'the last commit'); assert.ok(!cells.some((c) => /^(->|<-) /.test(c)), 'details only: the dependencies are the ring\'s lens');
  assert.ok(!w.n('DomNode:now:input').value, 'a click on a part writes nothing into the composer'); assert.ok(!w.n('NowComposer:main').draft, 'nor into the draft'); assert.equal(w.n('IdeView:main').sel, 'a'); assert.equal(w.n('Shell:main').topic, 'IdeModule:a');
  w.write(SHIP, 'picked', { id: 'b', time: w.t + 2 });
  assert.equal(w.n('Shell:main').stack.length, 1, 'another part replaces the selection: the stack does not grow'); assert.equal(w.n('Shell:main').topic, 'IdeModule:b'); assert.ok(!w.n('DomNode:now:input').value);
});
scenario('Back (and the card\'s Close) pops (the station stays around the panel); the person\'s own words stay', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 });
  w.write('DomNode:shell:back', 'clicked', w.t + 2);
  assert.equal(w.n('Shell:main').view, 'now'); assert.deepEqual(w.n('Shell:main').stack, []); assert.equal(w.n(SHIP).ship.sel, null, 'the drawer retracts: nothing is selected');
  assert.ok(!w.n('DomNode:now:input').value); assert.equal(w.n(SHIP).ship.sel, null, 'Back unselects the part (the details page is gone)');
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 3 }); w.write('DomNode:now:input', 'value', 'IdeModule:a why is it rebuilt?'); w.write(SHIP, 'picked', { id: null, time: w.t + 4 });
  assert.equal(w.n('Shell:main').view, 'now'); assert.equal(w.n('DomNode:now:input').value, 'IdeModule:a why is it rebuilt?', 'a draft the person wrote is not erased');
});
scenario('a click on empty space clears the selection and pushes nothing; the list of parts opens a part too; the Now tab is the plain chat', () => {
  const w = home(); w.write('DomNode:ide:sl:b', 'clicked', w.t + 1); assert.equal(w.n('Shell:main').topic, 'IdeModule:b'); w.write('DomNode:shell:back', 'clicked', w.t + 2);
  assert.equal(w.n(SHIP).ship.sel, null, 'Back unselected it'); w.write('DomNode:ide:sl:b', 'clicked', w.t + 2.5); assert.equal(w.n(SHIP).ship.sel, 'b'); w.write(SHIP, 'picked', { id: null, time: w.t + 3 }); assert.equal(w.n(SHIP).ship.sel, null); assert.deepEqual(w.n('Shell:main').stack, []);
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 4 }); w.write('DomNode:shell:nav:home', 'clicked', w.t + 5);
  assert.equal(w.n('Shell:main').view, 'now'); assert.deepEqual(w.n('Shell:main').stack, []); assert.equal(w.n(SHIP).ship.sel, null, 'no topic: the chat as it is');
});
scenario('a canvas that cannot draw says so in the corner note and the chat stays (the deck view stays in the Map tab)', () => {
  const w = home(); w.write(SHIP, 'picked', { id: null, error: 'no 2d context', time: w.t + 1 });
  assert.equal(w.n('Shell:main').view, 'now'); assert.equal(w.n('DomNode:ide:snote').hidden, false); assert.match(w.n('DomNode:ide:snote').text, /cannot draw/); w.write('DomNode:shell:nav:ide', 'clicked', w.t + 2); assert.equal(w.n('Nav:ide').active, true);
});

// the dim of the ship is a function of the selection (`IdeView.sel`) and the filter: every way out of a selection clears it (docs/babycode.md, "The ship", "What clears the selection")
scenario('a node picked in the Map tab and its card closed (Close, Back, Esc) leaves no selection to dim the ship', () => {
  for (const close of [(w) => w.write('DomNode:shell:panelclose', 'clicked', w.t + 2), (w) => w.write('DomNode:shell:back', 'clicked', w.t + 2), (w) => w.write('DomNode:shell:panel', 'key', { key: 'Escape' })]) {
    const w = home(); w.show('ide'); w.write('DomNode:ide:node:a', 'clicked', w.t + 1); assert.equal(w.n('IdeView:main').sel, 'a'); assert.equal(w.n('Shell:main').view, 'card');
    close(w); assert.notEqual(w.n('Shell:main').view, 'card'); assert.ok(w.n('IdeView:main').sel == null); assert.equal(w.n(SHIP).ship.sel, null);
  }
});
scenario('leaving the home for another tab clears the selection; coming back finds the station undimmed', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); assert.equal(w.n(SHIP).ship.sel, 'a');
  w.write('DomNode:shell:nav:ide', 'clicked', w.t + 3); w.write('DomNode:shell:nav:home', 'clicked', w.t + 4);
  assert.ok(w.n('IdeView:main').sel == null); assert.equal(w.n(SHIP).ship.sel, null);
});
scenario('a selected part that leaves the data leaves the selection (it does not come back dimming the ship when the part does)', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'x', time: w.t + 1 }); assert.equal(w.n(SHIP).ship.sel, 'x');
  w.tick(); w.reply({ ...DATA, modules: DATA.modules.filter((m) => m.name !== 'x') }); w.tick(0.1);
  assert.equal(w.n(SHIP).ship.sel, null); w.tick(); w.reply(DATA); w.tick(0.1); assert.equal(w.n(SHIP).ship.sel, null);
});

scenario('the hovered part is written to Station:main.hover (its name, none on leave), a click is unchanged by it, and the canvas reports it only as a change', () => {
  const w = home(); assert.ok(w.n('Station:main').hover == null);
  w.write(SHIP, 'hovered', { id: 'a', time: w.t + 1 }); assert.equal(w.n('Station:main').hover, 'a');
  w.write(SHIP, 'hovered', { id: 'b', time: w.t + 2 }); assert.equal(w.n('Station:main').hover, 'b');
  assert.ok(w.n('IdeView:main').sel == null, 'a hover selects nothing'); assert.deepEqual(w.n('Shell:main').stack || [], []);
  w.write(SHIP, 'hovered', { id: null, time: w.t + 3 }); assert.ok(w.n('Station:main').hover == null);
  w.write(SHIP, 'hovered', { id: 'a', time: w.t + 4 }); w.write(SHIP, 'picked', { id: 'a', time: w.t + 5 }); assert.equal(w.n('IdeView:main').sel, 'a'); assert.equal(w.n('Station:main').hover, 'a');
});

scenario('the Look group holds the Grid chip and no style chips (the page has no control for the style: the styles stay graph-held)', () => {
  const w = home(); assert.deepEqual(w.n('NowView:main').surrounds, ['cage', 'station', 'building']); assert.equal(w.n('DomNode:ide:styl').text, 'Look'); assert.equal(w.n('DomNode:ide:sty').role, 'group');
  assert.equal(w.n('DomNode:ide:grid').parent, 'DomNode:ide:sty', 'the Grid chip is in the Look group'); assert.ok(!w.log.some((e) => String(e.eid).startsWith('DomNode:ide:sty:')), 'no style chip is made');
});

scenario('a surround written from outside (the seat writes the page\'s own entity) lands every time: building, station, building, station', () => {
  const w = home(), st = () => w.n(SHIP).ship.style;
  w.write('NowView:main', 'surround', 'building'); assert.equal(st(), 'building'); w.write('NowView:main', 'surround', 'station'); assert.equal(st(), 'station'); w.write('NowView:main', 'surround', 'building'); assert.equal(st(), 'building');
  w.write('NowView:main', 'surround', 'station'); assert.equal(st(), 'station');
});

scenario('a surround written after the start persists: the default applies only while the value is unset, and the start setter (run again) does not override it', () => {
  const w = home(); assert.equal(w.n('NowView:main').surround, 'cage'); w.write('NowView:main', 'surround', 'station'); w.tick(3); assert.equal(w.n('NowView:main').surround, 'station'); assert.equal(w.n(SHIP).ship.style, 'station');
  w.write('NowView:main', 'on', false); w.tick(0.1); w.write('NowView:main', 'on', true); w.tick(3); assert.equal(w.n('NowView:main').surround, 'station', 'the start setter keeps a set value'); assert.equal(w.n('DomNode:now:root')['data-surround'], 'station');
  w.write('NowView:main', 'surround', 'cage'); w.tick(3); assert.equal(w.n(SHIP).ship.style, 'cage');
});
scenario('a double-click on a part is the one action: a part with classes is ENTERED (the chat panel stays, {now, IdeIn:<module>}, its classes are the rooms), one without opens its component page; inside it selects a class (the project selection is kept); Back and Escape leave', () => {
  const w = home(); w.write(SHIP, 'opened', { id: 'b', time: w.t + 1 }); assert.equal(w.n('Shell:main').topic, 'IdeModule:b', 'no classes: the component page'); assert.equal(w.n(SHIP).ship.sel, 'b'); w.write('DomNode:shell:back', 'clicked', w.t + 2); assert.equal(w.n('Shell:main').stack.length, 0);
  w.write(SHIP, 'opened', { id: 'a', time: w.t + 3 }); const sh = w.n('Shell:main'); assert.equal(sh.view, 'now'); assert.equal(sh.topic, 'IdeIn:a'); assert.equal(sh.stack.length, 1); assert.equal(w.n('DomNode:shell:back').hidden, false, 'the shell\'s Back is shown');
  const sv = w.n(SHIP).ship; assert.deepEqual(sv.mods.map((m) => m.n), ['Alpha', 'Beta']); assert.ok(sv.mods.every((m) => m.k === 'class' && m.i.length === 0)); assert.equal(sv.sel, null, 'no class is selected yet'); assert.equal(sv.structure.groups[0].key, 'classes'); assert.deepEqual(sv.mods[0].tip, ['Alpha · class', 'Properties: 2', 'one two']);
  assert.equal(w.n(SHIP).ship.depth, 1, 'level 2 (inside a part) says its depth'); assert.equal(w.n('DomNode:ide:crumb').text, 'Project › a', 'the breadcrumb names the level');
  w.write('IdeView:main', 'hit', { n: 'Beta', t: w.t + 3.5 }); assert.equal(w.n(SHIP).ship.sel, 'Beta', 'the list of parts still selects a class'); assert.ok(!w.n(SHIP).ship.info, 'inside a part the tile tips are the cells (no info)');
  w.write(SHIP, 'opened', { id: 'Beta', time: w.t + 4 }); const s3 = w.n('Shell:main'); assert.equal(s3.topic, 'IdeIn:a~Beta', 'a double-click on a class goes through its wall: one more stack entry'); assert.equal(s3.stack.length, 2);
  const v3 = w.n(SHIP).ship; assert.deepEqual(v3.mods.map((m) => m.n), ['x']); assert.ok(v3.mods.every((m) => m.k === 'lazy getter' && m.i.length === 0), 'a member carries its kind'); assert.deepEqual(v3.structure.groups.map((g) => g.label), ['All', 'lazy getters'], 'the class cube ships its structure'); assert.equal(sv.structure.groups[0].key, 'classes', 'the part cube ships its structure'); assert.equal(v3.depth, 2); assert.equal(w.n('DomNode:ide:crumb').text, 'Project › a › Beta');
  w.write(SHIP, 'opened', { id: null, time: w.t + 4.5 }); assert.equal(w.n('Shell:main').topic, 'IdeIn:a', 'the wheel out (opened with no id) is the Back: one level up'); assert.equal(w.n('Shell:main').stack.length, 1); assert.deepEqual(w.n(SHIP).ship.mods.map((m) => m.n), ['Alpha', 'Beta']);
  w.write(SHIP, 'opened', { id: 'Beta', time: w.t + 4.7 }); w.write(SHIP, 'key', { key: 'Escape', time: w.t + 4.8 }); assert.equal(w.n('Shell:main').topic, 'IdeIn:a', 'Escape leaves one level');
  w.write(SHIP, 'key', { key: 'Escape', time: w.t + 5 }); assert.equal(w.n('Shell:main').stack.length, 0); assert.equal(w.n('DomNode:ide:crumb').text, 'Project'); assert.equal(w.n(SHIP).ship.depth, 0); assert.ok(w.n(SHIP).ship.mods.map((m) => m.n).includes('cliffvm'), 'the project again');
  w.write(SHIP, 'opened', { id: 'a', time: w.t + 6 }); w.write('DomNode:shell:back', 'clicked', w.t + 7); assert.equal(w.n('Shell:main').stack.length, 0); assert.equal(w.n(SHIP).ship.mods.length, DATA.modules.length);
});
scenario('select, move the selection, and unselect in every way: a tile click selects (details on the stack), another tile replaces it without growing the stack, a click on empty space, Escape, Close and Back each clear it; Enter on the selected part enters it', () => {
  const w = home(), st = () => w.n('Shell:main'), selOf = () => w.n(SHIP).ship.sel, head = () => w.n(SHIP).ship.info.cells[0].t;
  w.write(SHIP, 'picked', { id: 'b', time: w.t + 1 }); assert.equal(selOf(), 'b'); assert.equal(st().topic, 'IdeModule:b'); assert.equal(st().stack.length, 1); assert.match(head(), /^b/);
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 2 }); assert.equal(selOf(), 'a', 'another tile moves the selection'); assert.equal(st().stack.length, 1, 'without growing the stack'); assert.equal(st().topic, 'IdeModule:a'); assert.match(head(), /^a/, 'the details show the new one');
  w.write(SHIP, 'picked', { id: null, time: w.t + 3 }); assert.equal(selOf(), null, 'empty space clears'); assert.equal(st().stack.length, 0, 'and the details page is gone'); assert.ok(!w.n(SHIP).ship.info, 'no info without a selection');
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 4 }); w.write(SHIP, 'key', { key: 'Escape', time: w.t + 5 }); assert.equal(selOf(), null, 'Escape clears the selection'); assert.equal(st().stack.length, 0);
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 6 }); w.write(SHIP, 'picked', { id: null, time: w.t + 7 }); assert.equal(selOf(), null, 'an empty click clears it'); assert.equal(st().stack.length, 0);
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 8 }); w.write('DomNode:shell:back', 'clicked', w.t + 9); assert.equal(selOf(), null, 'Back clears it');
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 10 }); w.write(SHIP, 'key', { key: 'Enter', time: w.t + 11 }); assert.equal(st().topic, 'IdeIn:a', 'Enter on the selected part enters it'); w.write(SHIP, 'key', { key: 'Escape', time: w.t + 12 }); assert.equal(st().topic, 'IdeModule:a', 'Escape: entered -> selected'); assert.equal(selOf(), 'a'); w.write(SHIP, 'key', { key: 'Escape', time: w.t + 13 }); assert.equal(selOf(), null, 'selected -> nothing'); assert.equal(st().stack.length, 0);
});
scenario('space on the canvas is home of THIS level: the host clears the selection and leaves the level where it is (the canvas goes to its first group and page)', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); w.write(SHIP, 'opened', { id: 'a', time: w.t + 2 }); assert.equal(w.n('Shell:main').topic, 'IdeIn:a');
  w.write(SHIP, 'key', { key: 'Backspace', time: w.t + 3 }); assert.equal(w.n('Shell:main').topic, 'IdeIn:a', 'the level stays'); assert.equal(w.n(SHIP).ship.sel, null); assert.equal(w.n(SHIP).ship.depth, 1);
});
scenario('Escape: one press unselects and closes the details (a part selected); inside a part with a tile selected it clears the tile, the next press goes back one level', () => {
  const w = home(), esc = () => w.write(SHIP, 'key', { key: 'Escape', time: w.t + (esc.c = (esc.c || 0) + 1) });
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); assert.equal(w.n(SHIP).ship.sel, 'a'); assert.equal(w.n('Shell:main').topic, 'IdeModule:a'); esc(); assert.ok(w.n(SHIP).ship.sel == null, 'unselected'); assert.ok(!String(w.n('Shell:main').topic || '').startsWith('IdeModule:'), 'the details are closed');
  w.write(SHIP, 'opened', { id: 'a', time: w.t + 20 }); assert.equal(w.n('IdeView:main').inn, 'a'); w.write(SHIP, 'picked', { id: 'Alpha', time: w.t + 21 }); assert.equal(w.n('IdeView:main').csel, 'Alpha'); esc(); assert.ok(w.n('IdeView:main').csel == null, 'the tile is cleared first'); assert.equal(w.n('IdeView:main').inn, 'a'); esc(); assert.ok(w.n('IdeView:main').inn == null, 'then back one level');
});
scenario('jumps: a dependency jump (picked with push) selects the target and pushes one more entry; Back returns to the previous selection', () => {
  const w = home(), st = () => w.n('Shell:main'), selOf = () => w.n(SHIP).ship.sel; w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 });
  assert.ok(w.n(SHIP).ship.links === undefined, 'the dependencies are the ring\'s lens: no links list any more');
  w.write(SHIP, 'picked', { id: 'b', time: w.t + 2, push: true }); assert.equal(selOf(), 'b'); assert.equal(st().stack.length, 2, 'a label click is one more focus step'); assert.equal(st().topic, 'IdeModule:b');
  w.write('DomNode:shell:back', 'clicked', w.t + 3); assert.equal(st().topic, 'IdeModule:a'); assert.equal(selOf(), 'a', 'Back returns to the previous selection');
  w.write('DomNode:shell:back', 'clicked', w.t + 4); assert.equal(selOf(), null);
});
scenario('the + dialog: + (or =) on the canvas opens a centred dialog that asks name, description, type, location with a template preview; confirm records a planned part (one request, no file); cancel records nothing; typing in the chat does not open it', () => {
  let c = 100; const w = home(), D = (k) => w.n('DomNode:ide:dlg' + k), open = () => w.write(SHIP, 'key', { key: c % 2 ? '+' : '=', time: w.t + (c++) });
  assert.equal(D('').hidden, true, 'closed at first'); w.write('DomNode:now:input', 'key', { key: '+', time: w.t + (c++) }); assert.equal(D('').hidden, true, 'a + typed in the chat opens nothing');
  open(); assert.equal(D('').hidden, false); assert.equal(D(':box').role, 'dialog'); assert.equal(D(':box')['aria-modal'], 'true'); assert.equal(D(':name').focused, true, 'the focus goes to the first field');
  assert.deepEqual(['name', 'desc', 'type', 'loc'].map((k) => D(':' + k).tag), ['input', 'input', 'select', 'input']);
  assert.deepEqual(w.get('IdeView:main').kinds.map((x) => x.kind), ['pack', 'app', 'peer', 'engine']); assert.deepEqual(['pack', 'app', 'peer', 'engine'].map((k) => w.n('DomNode:ide:dlg:opt:' + k).value), ['pack', 'app', 'peer', 'engine'], 'the types are the data kinds');
  assert.equal(D(':loc').value, 'membrane/packs', 'the location is the folder of the type'); w.write('DomNode:ide:dlg:type', 'value', 'app'); assert.equal(D(':loc').value, 'membrane/apps', 'a new type refills it');
  w.write('DomNode:ide:dlg:type', 'value', 'pack'); w.write('DomNode:ide:dlg:name', 'value', 'zeta'); w.write('DomNode:ide:dlg:desc', 'value', "it's a test"); assert.match(D(':tpl').text, /^PACK zeta 1\n-- it.s a test/, 'the preview is the template of the type');
  const k = w.log.length; w.write('DomNode:ide:dlg:cancel', 'clicked', w.t + (c++)); assert.equal(D('').hidden, true); assert.equal(w.log.slice(k).filter((e) => e.eid === 'Fetch:ide:plan').length, 0, 'cancel records nothing');
  open(); w.write('DomNode:ide:dlg:name', 'value', 'a'); w.write('DomNode:ide:dlg:ok', 'clicked', w.t + (c++)); assert.equal(D('').hidden, false, 'a name that is taken does not confirm'); assert.ok(D(':err').text.length > 0);
  w.write('DomNode:ide:dlg:name', 'value', 'zeta'); w.write('DomNode:ide:dlg:desc', 'value', "it's a test"); w.write('DomNode:ide:dlg:ok', 'clicked', w.t + (c++)); assert.equal(D('').hidden, true, 'confirm closes');
  const rq = w.n('Fetch:ide:plan').request; assert.ok(rq && /IdeRepo:main/.test(rq.body) && /zeta/.test(rq.body) && /membrane\/packs/.test(rq.body) && /'kind': 'pack'/.test(rq.body) && !/it's/.test(rq.body), 'ONE request to the seat carries the part, the quote of the text replaced');
  open(); w.write('DomNode:ide:dlg', 'key', { key: 'Escape', time: w.t + (c++) }); assert.equal(D('').hidden, true, 'Escape cancels'); open(); w.write('DomNode:ide:dlg:s1', 'focused', true); assert.equal(D(':name').focused, true, 'the focus is trapped');
  const d2 = JSON.parse(JSON.stringify(DATA)); d2.modules.push({ ...mod('zeta', { kind: 'pack', state: 'planned', note: 'it', planned: true, path: 'a' }) }); w.tick(31); w.reply(d2); w.tick(0.1); const z = w.n(SHIP).ship.mods.find((m) => m.n === 'zeta'); assert.deepEqual([z.s, z.p], ['planned', true], 'a planned part is a blueprint tile'); assert.deepEqual([z.loc, z.dsc], ['a', 'it'], 'with its location and description for the Planned lens'); assert.equal(w.n(SHIP).ship.mods.find((m) => m.n === 'a').loc, null, 'a real part has none');
});
scenario('a click on the part whose page is already in front pushes nothing again (a double-click is two clicks and an enter)', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); w.write(SHIP, 'picked', { id: 'a', time: w.t + 2 }); w.write(SHIP, 'picked', { id: 'a', time: w.t + 3 });
  assert.equal(w.n('Shell:main').stack.length, 1); w.write(SHIP, 'picked', { id: 'b', time: w.t + 4 }); assert.equal(w.n('Shell:main').stack.length, 1, 'another part replaces the page (the stack does not grow)');
});

scenario('the grid is its own switch: a button (aria-pressed) writes NowView:main.grid, the canvas value carries it for both styles, an outside write to the owner reaches it, and the style switch does not change it', () => {
  const w = home(), G = 'DomNode:ide:grid', B = (k) => ((w.write('NowView:main', 'surround', k)), null);
  assert.equal(w.n(G).tag, 'button'); assert.equal(w.n(G)['aria-pressed'], 'false'); assert.ok(!w.n(SHIP).ship.grid, 'off by default');
  w.write(G, 'clicked', w.t + 1); assert.equal(w.n('NowView:main').grid, true); assert.equal(w.n(SHIP).ship.grid, true); assert.equal(w.n(G)['aria-pressed'], 'true');
  B('building'); assert.equal(w.n(SHIP).ship.grid, true, 'a style change keeps it'); B('station'); assert.equal(w.n(SHIP).ship.grid, true);
  w.write('NowView:main', 'grid', false); assert.ok(!w.n(SHIP).ship.grid); assert.equal(w.n(G)['aria-pressed'], 'false'); w.write('NowView:main', 'grid', true); assert.equal(w.n(SHIP).ship.grid, true);
  w.write(G, 'clicked', w.t + 4); assert.ok(!w.n(SHIP).ship.grid, 'a press toggles it back');
});

scenario('the legend names the shipping state (a ring), and a shipping module is a state like the others: its chip, its room, its tooltip', () => {
  const w = home(); assert.match(w.n('DomNode:ide:slegt').text, /ring = shipping/);
  const d = { ...DATA, states: ['shipping', ...DATA.states], modules: DATA.modules.map((m) => (m.name === 'a' ? { ...m, state: 'shipping' } : m)) }; w.tick(); w.reply(d); w.tick(0.1);
  assert.equal(w.n(SHIP).ship.mods.find((m) => m.n === 'a').s, 'shipping'); assert.ok(w.n('DomNode:ide:sc:shipping').text.startsWith('shipping'));
});

console.log(n + ' scenarios passed');
scenario('selecting a part previews its next level: the ship carries `sub` (its classes), a class picked in the hat previews its members (with kinds), Escape clears the innermost first, a new selection clears it', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); w.tick(0.1); let v = w.n(SHIP).ship; assert.equal(v.sel, 'a'); assert.deepEqual(v.sub.mods.map((m) => m.n), ['Alpha', 'Beta'], 'a selected part previews its classes'); assert.equal(v.sub.sel, null); assert.equal(v.sub.sub, null);
  w.write(SHIP, 'subpicked', { id: 'Alpha', time: w.t + 2 }); w.tick(0.1); v = w.n(SHIP).ship; assert.equal(v.sub.sel, 'Alpha', 'a class picked inside the hat'); assert.deepEqual(v.sub.sub.mods.map((m) => [m.n, m.k]), [['one', 'getter'], ['two · getter', 'getter'], ['two · setter', 'setter']], 'previews its members with their kinds'); assert.ok(v.sub.info.cells.length >= 1, 'with its details');
  w.write(SHIP, 'key', { key: 'Escape', time: w.t + 3 }); w.tick(0.1); v = w.n(SHIP).ship; assert.equal(v.sel, 'a', 'Escape retracts the innermost first'); assert.equal(v.sub.sel, null);
  w.write(SHIP, 'subpicked', { id: 'Beta', time: w.t + 4 }); w.tick(0.1); w.write(SHIP, 'picked', { id: 'b', time: w.t + 5 }); w.tick(0.1); v = w.n(SHIP).ship; assert.equal(v.sel, 'b'); assert.equal(v.sub, null, 'a part with no classes previews nothing');
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 6 }); w.tick(0.1); assert.equal(w.n(SHIP).ship.sub.sel, null, 'a new selection starts with no class chosen'); w.write(SHIP, 'key', { key: 'Escape', time: w.t + 7 }); w.tick(0.1); assert.equal(w.n(SHIP).ship.sel, null, 'then Escape retracts the part');
});
scenario('the floor Back cell is the shell\'s Back', () => {
  const w = home(), st = () => w.n('Shell:main'); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); w.write(SHIP, 'picked', { id: 'b', time: w.t + 2, push: true }); assert.equal(st().topic, 'IdeModule:b');
  assert.ok(w.n(SHIP).ship.info.cells.some((c) => c.back), 'a Back cell while there is something to go back to'); w.write(SHIP, 'picked', { id: '#back', time: w.t + 3 }); assert.equal(st().topic, 'IdeModule:a', 'the Back cell goes back');
});
scenario('a LEAF (a getter or a setter) picked in a class\'s raised grid is selected there and its details are shown; the grid stays open, the class stays selected, nothing is entered', () => {
  const w = home(); w.write(SHIP, 'picked', { id: 'a', time: w.t + 1 }); w.tick(0.1); w.write(SHIP, 'subpicked', { id: 'Alpha', time: w.t + 2 }); w.tick(0.1);
  for (const [leaf, at] of [['one', 3], ['two · setter', 5]]) {
    w.write(SHIP, 'subpicked', { id: leaf, time: w.t + at }); w.tick(0.1); const v = w.n(SHIP).ship;
    assert.equal(v.sel, 'a', 'the part stays selected'); assert.equal(v.sub.sel, 'Alpha', 'the class stays selected: the grid stays open'); assert.ok(v.sub.sub, 'its members are still there'); assert.equal(v.sub.sub.sel, leaf, 'the leaf is selected'); assert.ok(v.sub.sub.info.cells.some((c) => c.t.includes(leaf)), 'its details are on the floor: ' + JSON.stringify(v.sub.sub.info));
    w.write(SHIP, 'subpicked', { id: leaf, time: w.t + at + 1 }); w.tick(0.1); assert.equal(w.n(SHIP).ship.sub.sub.sel, null, 'picked again it is unselected, the grid still open'); assert.equal(w.n(SHIP).ship.sub.sel, 'Alpha');
  }
  w.write(SHIP, 'subpicked', { id: 'one', time: w.t + 9 }); w.tick(0.1); w.write(SHIP, 'key', { key: 'Escape', time: w.t + 10 }); w.tick(0.1); const v = w.n(SHIP).ship; assert.equal(v.sub.sub.sel, null, 'Escape unselects the leaf first'); assert.equal(v.sub.sel, 'Alpha', 'the class is still selected');
});
scenario('the bulk set: a bulked id toggles in IdeView.bulk and rides in the ship value; Escape clears it first; selecting a part (a new level) clears it', () => {
  const w = home(); w.write(SHIP, 'bulked', { id: 'a', time: w.t + 1 }); w.tick(0.1); w.write(SHIP, 'bulked', { id: 'b', time: w.t + 2 }); w.tick(0.1);
  assert.deepEqual(w.n('IdeView:main').bulk, ['a', 'b']); assert.deepEqual(w.n(SHIP).ship.bulk, ['a', 'b'], 'the canvas gets the set');
  w.write(SHIP, 'bulked', { id: 'a', time: w.t + 3 }); w.tick(0.1); assert.deepEqual(w.n('IdeView:main').bulk, ['b'], 'again removes it');
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 4 }); w.tick(0.1); w.write(SHIP, 'bulked', { id: 'b', time: w.t + 5 }); w.tick(0.1); w.write(SHIP, 'bulked', { id: 'c', time: w.t + 6 }); w.tick(0.1);
  w.write(SHIP, 'key', { key: 'Escape', time: w.t + 7 }); w.tick(0.1); assert.deepEqual(w.n('IdeView:main').bulk || [], [], 'Escape clears the set'); assert.equal(w.n(SHIP).ship.sel, 'a', 'and nothing else: the part is still selected');
  w.write(SHIP, 'bulked', { id: 'b', time: w.t + 8 }); w.tick(0.1); w.write(SHIP, 'picked', { id: 'b', time: w.t + 9 }); w.tick(0.1); assert.deepEqual(w.n('IdeView:main').bulk || [], [], 'selecting another part is a new level: the set is cleared');
});
scenario('a block (Shift+arrows) adds its names to the bulk set and gives back only what it drops', () => {
  const w = home(); w.write(SHIP, 'bulked', { id: 'x', time: w.t + 1 }); w.tick(0.1); w.write(SHIP, 'bulkblock', { add: ['a', 'b'], drop: [], time: w.t + 2 }); w.tick(0.1);
  assert.deepEqual(w.n('IdeView:main').bulk, ['x', 'a', 'b']); w.write(SHIP, 'bulkblock', { add: [], drop: ['b'], time: w.t + 3 }); w.tick(0.1); assert.deepEqual(w.n('IdeView:main').bulk, ['x', 'a'], 'shrinking drops the block\'s own tile; the earlier one stays');
});
scenario('Escape order at the top level: (1) a bulk set clears alone, then (2) a selected leaf, (3) the class (its grid), (4) the part unselects; each press one step, a block (Shift+arrows) is a bulk set', () => {
  const w = home(); let tt = 1; const esc = () => { w.write(SHIP, 'key', { key: 'Escape', time: w.t + (tt++) }); w.tick(0.1); }, V = () => w.n('IdeView:main');
  w.write(SHIP, 'picked', { id: 'a', time: w.t + 90 }); w.tick(0.1); w.write(SHIP, 'subpicked', { id: 'Alpha', time: w.t + 91 }); w.tick(0.1); w.write(SHIP, 'subpicked', { id: 'one', time: w.t + 92 }); w.tick(0.1);
  w.write(SHIP, 'bulkblock', { add: ['p', 'q'], drop: [], time: w.t + 93 }); w.tick(0.1); w.write(SHIP, 'bulked', { id: 'r', time: w.t + 94 }); w.tick(0.1);
  assert.deepEqual(V().bulk, ['p', 'q', 'r']);
  esc(); assert.deepEqual(V().bulk || [], [], '(1) the bulk set clears alone'); assert.equal(V().sel, 'a'); assert.equal(V().psel, 'Alpha'); assert.equal(V().msel, 'one', 'nothing else changed');
  esc(); assert.equal(V().msel || null, null, '(2) the leaf unselects'); assert.equal(V().psel, 'Alpha');
  esc(); assert.equal(V().psel || null, null, '(3) the class (its grid) closes'); assert.equal(V().sel, 'a');
  esc(); assert.equal(V().sel || null, null, '(4) the part unselects');
});
scenario('a part\'s image (SVG text) rides in the ship value as img, none without', () => {
  const w = home(), d2 = JSON.parse(JSON.stringify(DATA)); d2.modules.find((m) => m.name === 'a').image = '<svg>x</svg>'; w.tick(31); w.reply(d2); w.tick(0.1); const ms = w.n(SHIP).ship.mods;
  assert.equal(ms.find((m) => m.n === 'a').img, '<svg>x</svg>'); assert.ok(!ms.find((m) => m.n !== 'a').img, 'a part with none has none');
});
scenario('the agent\'s teleport: IdeFocus:main.target rides in the ship value as {n, seq}; the same target written twice fires twice (seq); the canvas\'s `focused` selects the part with a Back entry; from inside a part the page leaves to the project level and then selects', () => {
  const w = home(); const ship = () => w.n(SHIP).ship || {}; w.f.load('IdeFocus:main', 'IdeFocus', '{}');
  w.write('IdeFocus:main', 'target', 'a'); w.tick(0.1); assert.deepEqual(ship().focus, { n: 'a', seq: 1 }, 'the request rides in the ship value');
  w.write('IdeFocus:main', 'target', null); w.tick(0.1); w.write('IdeFocus:main', 'target', 'a'); w.tick(0.1); assert.equal(ship().focus.seq, 2, 'written again: a new seq');
  w.write(SHIP, 'focused', { id: 'b', time: w.t + 1 }); w.tick(0.1); assert.equal(w.n('IdeView:main').sel, 'b', 'the canvas asked: the part is selected'); assert.equal(w.n('Shell:main').stack.length, 1, 'with a Back entry');
  w.write(SHIP, 'opened', { id: 'a', time: w.t + 3 }); w.tick(0.1); assert.equal(w.n('IdeView:main').inn, 'a', 'inside a part'); w.write(SHIP, 'focused', { id: 'b', time: w.t + 5 }); w.tick(0.1); assert.equal(w.n('IdeView:main').inn || null, null, 'the page left to the project level'); assert.equal(w.n('IdeView:main').sel, 'b', 'and selected the part'); assert.equal(w.n('Shell:main').topic, 'IdeModule:b');
});
scenario('presence: the ship value carries the host\'s idle seconds (one place: IdePresence.idle_after, his 60 s); the canvas\'s `presence` transitions are written to IdePresence:main (here, since from the clock, last_input_at only when here turns false); nothing else is written', () => {
  const w = home(); const ship = () => w.n(SHIP).ship || {}; w.f.load('IdePresence:main', 'IdePresence', '{}'); w.tick(0.1);
  assert.deepEqual(ship().presence, { after: 60 }, 'the one constant, from the host');
  w.write(SHIP, 'presence', { here: true, last: undefined, time: w.t + 1 }); w.tick(0.1); const p = () => w.n('IdePresence:main');
  assert.equal(p().here, true); assert.equal(typeof p().since, 'number', 'since is stamped by the host\'s clock'); assert.equal(p().last_input_at ?? null, null, 'coming back writes no last_input_at');
  w.write(SHIP, 'presence', { here: false, last: 1234.5, time: w.t + 2 }); w.tick(0.1); assert.equal(p().here, false); assert.equal(p().last_input_at, 1234.5, 'written when here turns false');
  const since = p().since; w.tick(300); assert.equal(p().since, since, 'time alone writes nothing'); assert.equal(p().here, false);
  w.write(SHIP, 'presence', { here: true, last: 1300, time: w.t + 3 }); w.tick(0.1); assert.equal(p().here, true); assert.equal(p().last_input_at, 1234.5, 'the last input before leaving stays');
});
scenario('what\'s new: opening a part (selecting or entering it) stamps IdeModule.seen_at with the host\'s clock; the mods carry nw; (the group itself is data: ide_1143)', () => {
  const w = home(); const ship = () => w.n(SHIP).ship || {}; w.f.load('IdeModule:b', 'IdeModule', '{}'); w.f.load('IdeModule:a', 'IdeModule', '{}');
  w.write('IdeView:main', 'hit', { n: 'b', t: w.t + 1 }); w.tick(0.1); assert.equal(w.n('IdeView:main').sel, 'b'); assert.equal(typeof w.n('IdeModule:b').seen_at, 'number', 'selecting stamps seen_at');
  assert.equal(w.n('IdeModule:a').seen_at ?? null, null, 'only the opened part');
  assert.ok(ship().mods.every((m) => 'nw' in m), 'every mod carries nw');
});
scenario('product: the mods carry pt (the product\'s name; (products) for a product\'s own tile; (no product) for a part with none) and a selected product previews its members with their kinds', () => {
  const w = home(); const ship = () => w.n(SHIP).ship || {};
  assert.ok(ship().mods.every((m) => typeof m.pt === 'string'), 'every mod has pt'); assert.equal(ship().mods.find((m) => m.n === 'a').pt, '(no product)');
});
