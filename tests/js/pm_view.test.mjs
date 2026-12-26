// The project manager's page packs (membrane/apps/pm.c1f: pm_data, board_view, timeline_view; docs/pm.md) on the wasm engine in Node, with the shell. The test plays the HOST: a `Fetch:<x>.request` is
// answered by a write of `request_result` (the way fieldvm.js does) and the CLOCK is `tick`. Asserted: the tabs register, nothing is read while no tab is in front, the read is the door's `run_cliff`
// of `PmBoard:main.data`, the Board's columns and cards (what a card says, its order, overdue and blocked in words), the project filter, the detail panel, the Timeline's order and its Now line, a failed read.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const app = (n) => read('../../membrane/apps/pm.c1f/' + n + '.c1f');

const T0 = 1_800_000_000;           // 2027-01-15 08:00:00 UTC
const DAY = 86400;
function world() {
  const f = new Field();
  f.set_pack('dom', "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n");
  f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
  f.set_pack('shell_view', read('../../membrane/apps/barest.c1f/shell_view.c1f'));
  for (const n of ['pm_data', 'board_view', 'timeline_view']) f.set_pack(n, app(n));
  assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the packs load');
  const w = { f, t: T0, log: [] };
  w.flush = () => { for (;;) { const o = JSON.parse(f.drain()); w.log.push(...o.writes); const gone = o.writes.filter((x) => x.prop === 'retire' && x.new === true); for (const x of gone) f.remove(x.eid, w.t); if (!gone.length) return; } };
  w.get = (e) => JSON.parse(f.get(e));
  w.write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), w.t); w.flush(); };
  w.tick = (dt = 4) => { w.t += dt; f.tick(w.t); w.flush(); };
  w.n = (k) => w.get(k) || {};
  w.asked = () => (w.get('Fetch:pm:data') || {}).request;
  w.reqs = () => w.log.filter((e) => e.eid === 'Fetch:pm:data' && e.prop === 'request' && !e.born).length;
  w.reply = (body) => w.write('Fetch:pm:data', 'request_result', { id: w.asked().id, status: 'ok', rc: 0, head: '200', http_status: 200, headers: {}, body: JSON.stringify({ jsonrpc: '2.0', id: 1, result: { content: [{ type: 'text', text: JSON.stringify(body) }] } }), started: w.t, finished: w.t, ms: 1 });
  w.fail = (why) => w.write('Fetch:pm:data', 'request_result', { id: w.asked().id, status: 'error', rc: 1, head: why, started: w.t, finished: w.t, ms: 1 });
  w.open = () => { f.load('Shell:main', 'Shell', '{}'); f.load('Conn:page', 'Conn', '{}'); w.write('Conn:page', 'hidden', false); w.write('Shell:main', 'open', true); };
  w.show = (name) => { w.write('Nav:' + name, 'active', true); };
  w.hide = (name) => { w.write('Nav:' + name, 'active', false); };
  return w;
}
const task = (id, o) => ({ id: 'PmTask:memo:' + id, title: id.toUpperCase(), state: 'todo', owner: '', due: null, estimate: null, labels: [], project: 'Project:memo', milestone: '', sprint: '', blockers: 0, reason: '', finished: null, ...o });
const DATA = {
  projects: [{ id: 'Project:memo', title: 'Memo', state: 'active', total: 5, done: 1 }, { id: 'Project:home', title: 'Home', state: 'planned', total: 1, done: 0 }],
  tasks: [
    task('a', { title: 'Write docs', state: 'todo', owner: 'ann', due: T0 + 3 * DAY, estimate: 5, labels: ['doc'] }),
    task('b', { title: 'Late thing', state: 'todo', due: T0 - 2 * DAY }),
    task('c', { title: 'Build board', state: 'doing', owner: 'bob' }),
    task('d', { title: 'Waits', state: 'blocked', blockers: 2 }),
    task('e', { title: 'Shipped', state: 'done', due: T0 - 5 * DAY, finished: T0 - 6 * DAY }),
    task('h', { title: 'Paint', state: 'todo', project: 'Project:home' }),
  ],
  milestones: [{ id: 'Milestone:memo:beta', title: 'Beta', project: 'Project:memo', due: T0 + 7 * DAY, state: 'open', total: 4, done: 1 }, { id: 'Milestone:memo:gamma', title: 'Gamma', project: 'Project:memo', due: null, state: 'open', total: 0, done: 0 }, { id: 'Milestone:memo:alpha', title: 'Alpha', project: 'Project:memo', due: T0 - 10 * DAY, state: 'open', total: 2, done: 1 }],
  sprints: [],
};

let n = 0;
const scenario = (name, fn) => { fn(); n++; console.log('  ok', name); };

scenario('the shell registers the two tabs', () => {
  const w = world(); w.open();
  assert.equal(w.n('Nav:board').wide, true); assert.equal(w.n('Nav:timeline').wide, true); assert.equal(w.n('Nav:board').title, 'Board'); assert.equal(w.n('Nav:timeline').title, 'Timeline');
  assert.ok(w.n('Nav:board').order > 10, 'after the Chat'); assert.ok(w.n('Nav:timeline').order > w.n('Nav:board').order);
});

scenario('nothing is read while no tab of the app is in front; one read when one is, the door run_cliff of PmBoard:main.data', () => {
  const w = world(); w.open(); w.tick(); w.tick();
  assert.equal(w.reqs(), 0, 'no tab, no read');
  w.show('board'); w.tick();
  const rq = w.asked();
  assert.equal(rq.url, '/mcp'); assert.equal(rq.method, 'POST');
  const body = JSON.parse(rq.body);
  assert.equal(body.params.name, 'run_cliff'); assert.match(body.params.arguments.code, /PmBoard:main/); assert.match(body.params.arguments.code, /data/);
  const before = w.reqs(); w.tick(1); assert.equal(w.reqs(), before, 'a call still out is not asked again');
  w.reply(DATA); w.tick(4); assert.equal(w.reqs(), before + 1, 'after the answer, the next read comes on the next beat');
  w.write('Conn:page', 'hidden', true); w.reply(DATA); const h0 = w.reqs(); w.tick(); w.tick(); assert.equal(w.reqs(), h0, 'a page that is hidden reads nothing'); w.write('Conn:page', 'hidden', false); w.tick(); w.reply(DATA);
  w.hide('board'); w.reply(DATA); const k = w.reqs(); w.tick(); w.tick(); assert.equal(w.reqs(), k, 'a hidden tab does not read');
});

scenario('the Board: four columns, a card per task in its column, ordered by due then title', () => {
  const w = world(); w.open(); w.show('board'); w.tick(); w.reply(DATA); w.tick(0.1);
  for (const [s, head] of [['todo', 'To do'], ['doing', 'Doing'], ['blocked', 'Blocked'], ['done', 'Done']]) {
    assert.equal(w.n('DomNode:board:col:' + s).parent, 'DomNode:board:cols', s);
  }
  const card = (id) => w.n('DomNode:board:card:PmTask:memo:' + id);
  assert.equal(card('a').parent, 'DomNode:board:col:todo'); assert.equal(card('c').parent, 'DomNode:board:col:doing');
  assert.equal(card('d').parent, 'DomNode:board:col:blocked'); assert.equal(card('e').parent, 'DomNode:board:col:done');
  assert.equal(card('a').text, 'Write docs');
  assert.match(w.n('DomNode:board:cardm:PmTask:memo:a').text, /ann/); assert.match(w.n('DomNode:board:cardm:PmTask:memo:a').text, /2027-01-18/); assert.match(w.n('DomNode:board:cardm:PmTask:memo:a').text, /5/); assert.match(w.n('DomNode:board:cardm:PmTask:memo:a').text, /doc/);
  assert.match(w.n('DomNode:board:cardm:PmTask:memo:b').text, /overdue/); assert.ok(!/overdue/.test(w.n('DomNode:board:cardm:PmTask:memo:a').text));
  assert.match(w.n('DomNode:board:cardm:PmTask:memo:d').text, /blocked by 2/);
  assert.ok(!/overdue/.test(w.n('DomNode:board:cardm:PmTask:memo:e').text), 'a done task is not late');
  assert.match(w.n('DomNode:board:colh:todo').text, /To do/); assert.match(w.n('DomNode:board:colh:todo').text, /3/, 'the count of the column');
  const order = w.log.filter((x) => x.prop === 'parent' && x.new === 'DomNode:board:col:todo' && x.eid.startsWith('DomNode:board:card:')).map((x) => x.eid);
  assert.ok(order.indexOf('DomNode:board:card:PmTask:memo:b') < order.indexOf('DomNode:board:card:PmTask:memo:a'), 'the earlier due first');
  assert.ok(order.indexOf('DomNode:board:card:PmTask:memo:a') < order.indexOf('DomNode:board:card:PmTask:memo:h'), 'no due last');
});

scenario('the project buttons filter the cards; a card that left the data leaves the page', () => {
  const w = world(); w.open(); w.show('board'); w.tick(); w.reply(DATA); w.tick(0.1);
  assert.equal(w.n('DomNode:board:chip:all').text, 'All'); assert.equal(w.n('DomNode:board:chip:Project:home').text, 'Home');
  w.write('DomNode:board:chip:Project:home', 'clicked', w.t + 1);
  assert.equal(w.get('DomNode:board:card:PmTask:memo:a'), null, 'the Memo tasks are gone from the page');
  assert.equal(w.n('DomNode:board:card:PmTask:memo:h').parent, 'DomNode:board:col:todo');
  assert.equal(w.n('DomNode:board:chip:Project:home').class.includes('on'), true);
  w.write('DomNode:board:chip:all', 'clicked', w.t + 2);
  assert.ok(w.get('DomNode:board:card:PmTask:memo:a'));
  w.tick(); w.reply({ ...DATA, tasks: DATA.tasks.filter((x) => x.id !== 'PmTask:memo:c') }); w.tick(0.1);
  assert.equal(w.get('DomNode:board:card:PmTask:memo:c'), null);
});

scenario('a click on a card opens the card (pushed on the shell stack) with the task', () => {
  const w = world(); w.open(); w.show('board'); w.tick(); w.reply(DATA); w.tick(0.1);
  w.write('DomNode:board:card:PmTask:memo:d', 'clicked', w.t + 1);
  const p = w.n('Panel:detail');
  assert.equal(p.owner, 'board'); assert.equal(w.n('Shell:main').view, 'card', 'the card is pushed into the centre panel'); assert.equal(p.open, undefined, 'no slide-over'); assert.equal(p.title, 'Waits');
  const text = JSON.stringify(p.rows); assert.match(text, /blocked/); assert.match(text, /Project:memo/);
});

scenario('a failed read is a note on the page and the last cards stay', () => {
  const w = world(); w.open(); w.show('board'); w.tick(); w.reply(DATA); w.tick(); w.fail('connection refused'); w.tick(0.1);
  assert.equal(w.n('DomNode:board:note').hidden, false); assert.match(w.n('DomNode:board:note').text, /connection refused/);
  assert.ok(w.get('DomNode:board:card:PmTask:memo:a'));
  w.tick(); w.reply(DATA); w.tick(0.1); assert.equal(w.n('DomNode:board:note').hidden, true, 'the next good read clears it');
});

scenario('the Timeline: milestones and due dates oldest first with a Now line between past and coming', () => {
  const w = world(); w.open(); w.show('timeline'); w.tick(); w.reply(DATA); w.tick(0.1);
  const titles = [...Array(20).keys()].map((i) => (w.get('DomNode:tl:rt:' + i) || {}).text).filter(Boolean);
  assert.deepEqual(titles, ['Alpha', 'Shipped', 'Late thing', 'Now', 'Write docs', 'Beta'], 'oldest first, Now between: ' + titles);
  const at = (t) => [...Array(20).keys()].find((i) => (w.get('DomNode:tl:rt:' + i) || {}).text === t);
  assert.match(w.n('DomNode:tl:rd:' + at('Alpha')).text, /2027-01-05/);
  assert.match(w.n('DomNode:tl:rk:' + at('Alpha')).text, /milestone/); assert.match(w.n('DomNode:tl:rk:' + at('Late thing')).text, /task/);
  assert.match(w.n('DomNode:tl:rs:' + at('Alpha')).text, /late/); assert.match(w.n('DomNode:tl:rs:' + at('Alpha')).text, /1 of 2/);
  assert.match(w.n('DomNode:tl:rs:' + at('Late thing')).text, /overdue/); assert.match(w.n('DomNode:tl:rs:' + at('Shipped')).text, /done/);
  assert.match(w.n('DomNode:tl:rs:' + at('Beta')).text, /1 of 4/);
  assert.ok(!titles.includes('Build board'), 'a task with no due is not on the timeline'); assert.ok(!titles.includes('Gamma'), 'nor a milestone with no due');
});

scenario('a click on a timeline row opens the card', () => {
  const w = world(); w.open(); w.show('timeline'); w.tick(); w.reply(DATA); w.tick(0.1);
  const i = [...Array(20).keys()].find((k) => (w.get('DomNode:tl:rt:' + k) || {}).text === 'Beta');
  w.write('DomNode:tl:r:' + i, 'clicked', w.t + 1);
  assert.equal(w.n('Panel:detail').owner, 'timeline'); assert.equal(w.n('Panel:detail').title, 'Beta'); assert.equal(w.n('Shell:main').view, 'card');
});

console.log(n + ' scenarios passed');
