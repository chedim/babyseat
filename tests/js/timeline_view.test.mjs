// The Timeline, a c1f VIEW PACK (membrane/apps/barest.c1f/timeline_view.c1f, #1143), on the wasm engine in Node: the page's VM with `dom`, `fetch`, `shell_view` and `timeline_view`.
// The test plays the HOST (a DomNode event is a write; a `Fetch:<x>.request` is answered by a write of `request_result`; a `retire` write removes the entity) and the CLOCK.
// Asserted: the skeleton, rows in -> lanes and dots out (the chat on top, a child under it with a line from the parent's round), colours, the window (buttons, wheel), the stage
// filter and its counts, a click opening the card, the poll cadence (one at a time, none while hidden or not in front), the failure note, and that an answer with the same rows writes nothing.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const DOM = "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n";

const NOW = 100000;
function world() {
  const f = new Field();
  f.set_pack('dom', DOM); f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
  f.set_pack('shell_view', read('../../membrane/apps/barest.c1f/shell_view.c1f')); f.set_pack('timeline_view', read('../../membrane/apps/barest.c1f/timeline_view.c1f'));
  assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'timeline_view loads');
  const w = { f, t: 5000, log: [] };
  w.flush = () => { const all = []; for (;;) { const o = JSON.parse(f.drain()); w.log.push(...o.writes); all.push(...o.writes); const gone = o.writes.filter((x) => x.prop === 'retire' && x.new === true); for (const x of gone) f.remove(x.eid, w.t); if (!gone.length) return all; } };
  w.get = (e) => JSON.parse(f.get(e));
  w.write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), w.t); return w.flush(); };
  w.feed = (e, cls, props) => { if (f.get(e) === 'null') f.load(e, cls, '{}'); for (const [k, v] of Object.entries(props)) f.write(e, k, JSON.stringify(v ?? null), w.t); w.flush(); };
  w.tick = (dt) => { w.t += dt; f.tick(w.t); w.flush(); };
  w.asked = () => (w.get('Fetch:tl:rows') || {}).request;
  w.reqs = () => ({ length: w.get('TimelineView:main').seq });   // the number of asks so far
  // the seat's answer to a run_cliff: an MCP result whose text is the JSON of {now, rows}
  w.reply = (rows, now = NOW) => w.write('Fetch:tl:rows', 'request_result', { id: w.asked().id, status: 'ok', rc: 0, head: '200', http_status: 200, headers: {}, body: JSON.stringify({ jsonrpc: '2.0', id: 1, result: { content: [{ type: 'text', text: JSON.stringify({ now, rows }) }] } }), started: w.t, finished: w.t, ms: 1 });
  w.n = (k) => w.get('DomNode:tl:' + k) || {};
  w.open = () => { w.feed('Shell:main', 'Shell', { view: 'now', open: true }); w.feed('Conn:page', 'Conn', { hidden: false }); w.write('Nav:timeline', 'active', true); };
  return w;
}
const R = (r, n, at, extra = {}) => ({ k: `Round:${r}:${n}`, r, n, p: '', s: 'think', at, took: 1.5, x: 'edit', e: false, ed: [], f: '', note: '', ...extra });
const ROWS = [
  R('Chat:main', 1, NOW - 3600, { s: 'examine', x: 'think' }),
  R('Chat:main', 2, NOW - 3500, { s: 'think', note: 'the person wants a graph' }),
  R('Chat:main', 3, NOW - 3000, { s: 'edit', x: 'fork', ed: ['Thing:a', 'Thing:b'] }),
  R('Chat:main', 4, NOW - 2900, { s: 'advance', x: '', e: true }),
  R('Reactor:fork-1', 1, NOW - 2990, { p: 'Chat:main', s: 'examine' }),
  R('Reactor:fork-1', 2, NOW - 2800, { p: 'Chat:main', s: 'edit', f: 'no such entity' }),
];
let n = 0;
const scenario = (name, fn) => { fn(); n++; console.log('  ok', name); };

scenario('open draws the skeleton, registers the Nav and asks the seat for the rounds', () => {
  const w = world(); w.open();
  assert.equal(w.get('Nav:timeline').title, 'Timeline'); assert.equal(w.get('Nav:timeline').wide, true, 'the Timeline is a wide panel');
  assert.equal(w.n('root').class, 'tlview'); assert.equal(w.n('svg').tag, 'svg'); assert.equal(w.n('root').parent, 'DomNode:shell:slot:timeline');
  assert.equal(w.asked().url, '/mcp'); assert.match(w.asked().body, /instances\('Round'\)/);
  assert.equal(w.n('empty').hidden, false, 'no rounds yet: the words say so');
  for (const s of ['examine', 'think', 'predict', 'edit', 'fork', 'hold', 'release', 'learn', 'advance', 'chat']) assert.equal(w.n('st:' + s).tag, 'button', s);
  assert.equal(w.get('Nav:timeline').filled, true);
});

scenario('rows in -> lanes (the chat on top, the child under it) and a coloured dot per round', () => {
  const w = world(); w.open(); w.reply(ROWS);
  assert.equal(w.n('empty').hidden, true);
  const y = (r) => w.get('TlLane:' + r).y;
  assert.ok(y('Chat:main') < y('Reactor:fork-1'), 'the chat is on top, its child under it');
  for (const r of ROWS) assert.equal(w.n('c:' + r.k).tag, 'circle', r.k);
  assert.equal(w.n('c:Round:Chat:main:1').cy, y('Chat:main')); assert.equal(w.n('c:Round:Reactor:fork-1:1').cy, y('Reactor:fork-1'));
  assert.equal(w.n('c:Round:Chat:main:1').class, 'tl-work'); assert.equal(w.n('c:Round:Chat:main:4').class, 'tl-end', 'the round that ended the turn is the other colour');
  assert.equal(w.n('c:Round:Reactor:fork-1:2').class, 'tl-ref', 'a refused answer is ringed');
  assert.ok(w.n('c:Round:Chat:main:1').cx < w.n('c:Round:Chat:main:2').cx, 'time runs to the right');
  const link = w.n('link:Reactor:fork-1');
  assert.equal(link.tag, 'line'); assert.equal(link.y1, y('Chat:main')); assert.equal(link.y2, y('Reactor:fork-1'));
  assert.equal(link.x1, w.n('c:Round:Chat:main:3').cx, 'the line leaves the parent round that started the child (the last one before the child began)');
  assert.equal(w.n('link:Chat:main').visibility, 'hidden', 'the chat has no parent');
  assert.equal(w.n('ln:Chat:main').text, 'Chat:main');
  assert.equal(w.n('ln:Reactor:fork-1').text, 'fork of Chat:main');
  assert.equal(w.n('count').text, '6 rounds in view of 6 kept');
});

scenario('a lane is named, never an id cut mid-word; the axis labels are not in the lane names\' group', () => {
  const w = world(); w.open();
  const FK = 'Reactor:fork-membrane--Chat-main-3-examine-7';
  w.reply([R('membrane::Chat:main', 1, NOW - 100), R(FK, 1, NOW - 90, { p: 'membrane::Chat:main' }), R('Reactor:examine-with-a-very-long-tail-name', 1, NOW - 80)]);
  assert.equal(w.n('ln:membrane::Chat:main').text, 'Chat:main', 'the prefix is stripped');
  assert.equal(w.n('ln:' + FK).text, 'fork of Chat:main', 'a fork reads as the lane that started it');
  const long = w.n('ln:Reactor:examine-with-a-very-long-tail-name').text;
  assert.equal(long, 'examine-with-a…', 'cut at a separator, then an ellipsis: never mid-word');
  assert.equal(w.n('ln:' + FK).parent, 'DomNode:tl:names'); assert.equal(w.n('ax:0').parent, 'DomNode:tl:axis');
  assert.notEqual(w.n('names').parent, 'DomNode:tl:axis', 'the names are not inside the axis group: no textContent of one runs into the other (\'ago\' + \'fork-..\')');
  assert.ok(w.n('ln:Chat:main').x ?? w.n('ln:membrane::Chat:main').x < 130, 'the names stay left of the plot (x 130)');
});

scenario('the window: zoom out/in with the buttons and the wheel, earlier/later; a round outside is hidden', () => {
  const w = world(); w.open(); w.reply(ROWS);
  assert.equal(w.get('TimelineView:main').span, 21600);
  assert.equal(w.n('c:Round:Chat:main:1').visibility ?? null, null, 'inside the 6 h window');
  w.write('DomNode:tl:zin', 'clicked', w.t); assert.equal(w.get('TimelineView:main').span, 10800);
  for (let i = 0; i < 6; i++) w.write('DomNode:tl:zin', 'clicked', w.t + i + 1);
  assert.equal(w.get('TimelineView:main').span, 300, 'no closer than 5 minutes');
  assert.equal(w.n('c:Round:Chat:main:1').visibility, 'hidden', 'an hour ago is outside a 5 minute window');
  w.write('DomNode:tl:zout', 'clicked', w.t + 20); assert.equal(w.get('TimelineView:main').span, 600);
  w.write('DomNode:tl:early', 'clicked', w.t + 21); assert.equal(w.get('TimelineView:main').back, 300);
  w.write('DomNode:tl:late', 'clicked', w.t + 22); assert.equal(w.get('TimelineView:main').back, 0);
  w.write('DomNode:tl:late', 'clicked', w.t + 23); assert.equal(w.get('TimelineView:main').back, 0, 'live is the right edge');
  w.write('DomNode:tl:svg', 'wheel', { dy: 1000, dx: 0 }); assert.equal(w.get('TimelineView:main').span, 1200, 'the wheel down zooms out');
  assert.equal(w.n('ax:4').text, 'now'); assert.equal(w.n('ax:0').text, '20 min ago');
});

scenario('a drag pans the window with the pointer (right = earlier), clamps to the oldest row and to now, and a drag is not a click', () => {
  const w = world(); w.open(); w.reply(ROWS);
  const ptr = (type, x) => w.write('DomNode:tl:svg', 'pointer', { type, x, y: 50, w: 1000, h: 120, buttons: type === 'pointerup' ? 0 : 1, time: w.t });
  const tv = () => w.get('TimelineView:main');
  ptr('pointerdown', 500); ptr('pointermove', 585);
  assert.ok(Math.abs(tv().back - 2160) < 1e-6, 'a pull of 85 of 1000 is 0.1 of the 21600 s window: the axis follows the pointer to the right = earlier');
  ptr('pointermove', 500); assert.ok(Math.abs(tv().back) < 1e-6, 'back where it began');
  ptr('pointermove', 400); assert.equal(tv().back, 0, 'never into the future');
  ptr('pointermove', 1000); assert.equal(tv().back, 3600, 'never past the oldest row (an hour ago)');
  ptr('pointerup', 1000);
  ptr('pointermove', 900); assert.equal(tv().back, 3600, 'no button held after the release: a move pans nothing');
  // a drag does not open a card; the next click does
  w.write('DomNode:tl:c:Round:Chat:main:3', 'clicked', w.t); assert.equal((w.get('Shell:main').stack || []).length, 0, 'the click that ends a drag opens nothing');
  ptr('pointerdown', 300); ptr('pointerup', 300); w.write('DomNode:tl:c:Round:Chat:main:3', 'clicked', w.t + 1);
  assert.equal(w.get('Shell:main').view, 'card', 'a press that did not move is a click: the card activity is pushed'); assert.equal(w.get('Shell:main').topic, 'TlRow:Round:Chat:main:3');
  ptr('pointerdown', 300); ptr('pointermove', 302); ptr('pointerup', 302); w.write('DomNode:tl:c:Round:Chat:main:2', 'clicked', w.t + 2);
  assert.equal(w.get('TimelineView:main').selected, 'Round:Chat:main:2', 'two pixels is a click');
});

scenario('a stage filter draws only that stage; every stage button counts its rounds', () => {
  const w = world(); w.open(); w.reply(ROWS);
  assert.equal(w.n('st:examine').text, 'examine 2'); assert.equal(w.n('st:edit').text, 'edit 2'); assert.equal(w.n('st:fork').text, 'fork 0');
  w.write('DomNode:tl:st:edit', 'clicked', w.t);
  assert.equal(w.n('st:edit').class, 'tl-stage tl-on');
  assert.equal(w.n('c:Round:Chat:main:3').visibility ?? null, null); assert.equal(w.n('c:Round:Chat:main:1').visibility, 'hidden');
  assert.match(w.n('count').text, /only edit is drawn/);
  w.write('DomNode:tl:st:edit', 'clicked', w.t + 1);
  assert.equal(w.n('c:Round:Chat:main:1').visibility ?? null, null, 'a second click clears it');
});

scenario('a click on a dot opens its card: stage, exit, took, the note, the entities it wrote, the refusal', () => {
  const w = world(); w.open(); w.reply(ROWS);
  w.write('DomNode:tl:c:Round:Chat:main:3', 'clicked', w.t);
  const p = w.get('Panel:detail');
  assert.equal(p.owner, 'timeline'); assert.ok(!p.open, 'not the slide-over'); assert.equal(w.get('Shell:main').view, 'card'); assert.equal(w.get('Shell:main').stack.length, 1); assert.equal(p.title, 'edit');
  const t = (k) => (p.rows.find((r) => r.key === k) || {}).text;
  assert.equal(t('a2'), 'fork'); assert.equal(t('a3'), '1.5 s');
  assert.deepEqual(p.rows.filter((r) => r.target).map((r) => r.target), ['Thing:a', 'Thing:b'], 'a written entity is a link');
  w.write('DomNode:tl:c:Round:Chat:main:2', 'clicked', w.t + 1);
  assert.equal(w.get('Panel:detail').rows.find((r) => r.key === 'a4').text, 'the person wants a graph');
  w.write('DomNode:tl:c:Round:Reactor:fork-1:2', 'clicked', w.t + 2);
  assert.equal(w.get('Panel:detail').note, 'Refused: no such entity'); assert.match(w.get('Panel:detail').sub, /started by Chat:main/);
  assert.equal(w.get('Shell:main').stack.length, 1, 'the next dot while a card is shown changes the card, no second push'); assert.equal(w.get('Shell:main').topic, 'TlRow:Round:Chat:main:3', 'the topic is the first push');
  w.write('Shell:main', 'pop', 1); assert.equal(w.get('Shell:main').stack.length, 0); assert.equal(w.get('TimelineView:main').selected ?? null, null, 'Back clears the selection');
  w.write('DomNode:tl:c:Round:Chat:main:3', 'clicked', w.t + 3); assert.equal(w.get('TimelineView:main').selected, 'Round:Chat:main:3'); assert.equal(w.get('Shell:main').view, 'card', 'and the same dot opens it again');
});

scenario('the poll: one at a time, every 10 s, none while hidden or not in front; the same rows write nothing; a gone round leaves; a failure is a note', () => {
  const w = world(); w.open(); w.reply(ROWS);
  const base = w.reqs().length;
  w.tick(3); assert.equal(w.reqs().length, base, 'not yet');
  w.tick(8); assert.equal(w.reqs().length, base + 1, 'after poll_s');
  w.tick(12); assert.equal(w.reqs().length, base + 1, 'one at a time: the last is not answered');
  w.log = []; w.reply(ROWS);
  assert.equal(w.log.filter((e) => /^(TlRow|TlLane|DomNode:tl:c:)/.test(e.eid) && !e.born).length, 0, 'the same rows write no dot');
  w.write('Conn:page', 'hidden', true); w.tick(30); assert.equal(w.reqs().length, base + 1, 'a hidden tab asks nothing');
  w.write('Conn:page', 'hidden', false); w.write('Nav:timeline', 'active', false); w.tick(30); assert.equal(w.reqs().length, base + 1, 'a view not in front asks nothing');
  w.write('Nav:timeline', 'active', true); w.tick(1); assert.equal(w.reqs().length, base + 2);
  w.reply(ROWS.slice(0, 4));
  assert.equal(w.get('TlRow:Round:Reactor:fork-1:1'), null, 'a round that left the answer leaves the page'); assert.equal(w.get('DomNode:tl:c:Round:Reactor:fork-1:1'), null);
  assert.equal(w.get('TlLane:Reactor:fork-1'), null, 'and its lane');
  w.tick(11); w.write('Fetch:tl:rows', 'request_result', { id: w.asked().id, status: 'error', rc: 1, head: 'refused', started: w.t, finished: w.t, ms: 1 });
  assert.match(w.n('note').text, /did not give the rounds/); assert.equal(w.n('note').hidden, false);
});

console.log(`ok timeline_view (${n} scenarios)`);
