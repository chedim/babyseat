// The graph link, slice 2, the PAGE GLUE (#1143, docs/graph-link.md "Slice 2: built"): `Link` in fieldvm.js, the host's part of the link, on STUBBED engine hooks (docs/graph-link.md 15b: `drain()` carries `subs` / `unsubs`,
// `feed_vals`, `feed_refused`, `feed_gone`, `link_reset`) and a fake `fetch`. Node, no browser, no wall clock: the test drives the microtask schedule and the retry timer itself, and COUNTS frames (POSTs), their bodies
// and the calls into the engine. What is asserted:
//   1. ONE frame per flush: many notes before the schedule runs are one POST, subs flat [[eid, prop]];
//   2. a reply's values are fed per entity with the reply's n as the revision, and the next frame acks it;
//   3. an idle page: exactly ONE request in flight (the held poll), one more per empty reply (the keepalive), nothing else;
//   4. news while a poll is held is a second POST at once; the released poll (`superseded`) does not start a third;
//   5. a hidden page says so in one frame ({hidden: true}) and keeps its held poll (the seat sends it no value); visible again it sends ONE frame with `resync`;
//   6. a changed epoch or `reset` is `link_reset()`, the ack back to 0, and the engine's full set sent again;
//   7. a failed POST is retried (the SAME frame) after a jitter of 0 to 3 s (growing to 30 s while it keeps failing), `Link:page.up` is false meanwhile;
//   8. `refused` rows reach the engine as `feed_refused`; a duplicate or superseded reply feeds nothing; the 501st replica is refused here, never fed;
//   9. a page whose engine has no link hooks (an older wasm) never starts: no POST, `up` is not set.
import assert from 'node:assert/strict';
import { Link } from '../../membrane/apps/barest.c1f/ui/fieldvm.js';

function world({ hooks = true, random = () => 0.5 } = {}) {
  const w = { t: 1000, posts: [], timers: [], micro: [], engine: [], fed: [], drains: [] };
  const f = {
    link_reset() { w.engine.push(['link_reset']); w.drains.push({ subs: w.all.map(([eid, props]) => ({ eid, props })), unsubs: [] }); },
    feed_vals(eid, props, rev, now) { w.engine.push(['vals', eid, JSON.parse(props), rev]); },
    feed_refused(eid, why, rev, now) { w.engine.push(['refused', eid, why, rev]); },
    feed_gone(eid, rev, now) { w.engine.push(['gone', eid, rev]); },
    meta(eid) { const e = w.entities[eid]; return e ? JSON.stringify({ class: eid.split(':')[0], properties: Object.keys(e).sort(), getters: [], setters: [] }) : 'null'; },   // the stub page engine's names of an entity
    list(cls) { return JSON.stringify(Object.keys(w.entities).filter((k) => k.startsWith(cls + ':')).sort()); },   // the stub page engine's entities of a class
  };
  if (!hooks) for (const k of Object.keys(f)) delete f[k];
  w.all = [];                                                      // every live subscription the stub engine would re-announce after link_reset
  w.entities = {};                                                 // the stub page engine's entities, for `get`
  const host = { f, now: () => w.t, get(eid) { return w.entities[eid] ?? null; }, drop(eid) { w.engine.push(['drop', eid]); }, write(eid, prop, value) { if (w.refuseWrite) throw new Error(w.refuseWrite); w.engine.push(['write', eid, prop, value]); }, flush() { w.flushes = (w.flushes || 0) + 1; const d = w.drains.shift(); if (d) link.note(d); }, feed(eid, cls, props) { w.fed.push([eid, props]); } };
  const fetch = (url, init) => new Promise((resolve, reject) => { w.posts.push({ url, body: JSON.parse(init.body), init, resolve, reject }); });
  const link = new Link(host, { ns: 'p1a2b3c4d', fetch, schedule: (fn) => w.micro.push(fn), after: (fn, ms) => w.timers.push({ fn, ms }), random });
  w.link = link;
  w.run = () => { while (w.micro.length) w.micro.shift()(); };
  w.say = async (i, body, status = 200) => { w.posts[i].resolve({ ok: status < 300, status, json: async () => body }); for (let k = 0; k < 6; k++) await Promise.resolve(); w.run(); };
  w.fail = async (i) => { w.posts[i].reject(new Error('network down')); for (let k = 0; k < 6; k++) await Promise.resolve(); w.run(); };
  return w;
}
const sub = (eid, ...props) => ({ eid, props });
const E = 'epoch-1';

{ // 1. ONE frame per flush
  const w = world();
  w.link.start(); w.run();
  assert.equal(w.posts.length, 1, 'the first frame (the poll that also says hello)');
  assert.equal(w.posts[0].url, '/ui/link');
  assert.deepEqual(w.posts[0].body, { v: 1, ns: 'p1a2b3c4d', n: 1, ack: 0, hidden: false, epoch: '', subs: [], unsubs: [] });
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });
  assert.equal(w.posts.length, 2, 'an empty answer: the next poll, one request in flight');
  w.link.note({ subs: [sub('membrane::Setting:a', 'current', 'label')], unsubs: [] });
  w.link.note({ subs: [sub('membrane::Setting:b', 'current')], unsubs: [sub('membrane::Setting:z', 'current')] });
  assert.equal(w.posts.length, 2, 'nothing is sent before the schedule runs');
  w.run();
  assert.equal(w.posts.length, 3, 'two notes, ONE more frame');
  assert.deepEqual(w.posts[2].body.subs, [['membrane::Setting:a', 'current'], ['membrane::Setting:a', 'label'], ['membrane::Setting:b', 'current']]);
  assert.deepEqual(w.posts[2].body.unsubs, [['membrane::Setting:z', 'current']]);
  assert.equal(w.posts[2].body.n, 3, 'frame numbers count every POST');
  assert.equal(w.posts[2].body.epoch, E, 'the epoch the page last saw');
}
{ // 2. values fed per entity, rev = the seat's n; the next frame acks; 4. news while held; the superseded poll starts nothing
  const w = world();
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });               // poll #2 is held (posts[1])
  w.link.note({ subs: [sub('membrane::Setting:a', 'current', 'label')], unsubs: [] }); w.run();   // posts[2]: news at once
  assert.equal(w.posts.length, 3);
  await w.say(1, { v: 1, epoch: E, n: 0, superseded: true, vals: [] });
  assert.equal(w.posts.length, 3, 'the released poll starts no third request: the news frame is still in flight');
  assert.deepEqual(w.engine, []);
  await w.say(2, { v: 1, epoch: E, n: 1, resync: false, vals: [{ id: 'membrane::Setting:a', prop: 'current', value: 7 }, { id: 'membrane::Setting:a', prop: 'label', value: 'A' }] });
  assert.deepEqual(w.engine, [['vals', 'membrane::Setting:a', { current: 7, label: 'A' }, 1]], 'one feed per entity, the seat frame number as the revision');
  assert.equal(w.posts.length, 4, 'then exactly one poll again');
  assert.equal(w.posts[3].body.ack, 1, 'and it acks what it applied');
}
{ // 3. idle: one request per empty reply
  const w = world();
  w.link.start(); w.run();
  for (let i = 0; i < 5; i++) await w.say(i, { v: 1, epoch: E, n: 0, vals: [] });
  assert.equal(w.posts.length, 6, 'five keepalive answers, five more polls: one request per hold, never two');
  assert.equal(w.timers.length, 0, 'no timer of its own while the seat answers');
  assert.deepEqual(w.engine, []);
}
{ // 5. hidden: the page SAYS it is hidden (one frame) and keeps its held poll, so the seat can still reach it (the seat sends a hidden page no value); visible again: one frame with resync
  const w = world();
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });
  w.link.visibility(true); w.run();
  assert.equal(w.posts.length, 3);
  assert.equal(w.posts[2].body.hidden, true, 'one frame says hidden');
  await w.say(1, { v: 1, epoch: E, n: 0, superseded: true, vals: [] });
  assert.equal(w.posts.length, 3, 'the released poll starts no third request: the hidden frame is still in flight');
  await w.say(2, { v: 1, epoch: E, n: 1, vals: [], want: [{ eid: 'Shell:main', props: ['view'] }] });
  w.run();
  assert.equal(w.posts.length, 4, 'answered, a hidden page polls again: exactly one request is in flight, so the seat can reach it');
  assert.equal(w.posts[3].body.hidden, true);
  w.link.note({ subs: [sub('membrane::Setting:a', 'current')], unsubs: [] }); w.run();
  assert.equal(w.posts.length, 5, 'what the engine names is sent at once, hidden or not');
  w.link.visibility(false); w.run();
  assert.equal(w.posts[w.posts.length - 1].body.hidden, false);
  assert.equal(w.posts[w.posts.length - 1].body.resync, true, 'visible again: one frame that asks for a resync');
  const h = world(); h.link.visibility(true); h.link.start(); h.run();
  assert.equal(h.posts.length, 1, 'a page that loads hidden still polls (the seat can reach it)');
  assert.equal(h.posts[0].body.hidden, true);
}
{ // 6. epoch change and reset: link_reset, ack 0, the full set again
  const w = world();
  w.all = [['membrane::Setting:a', ['current']], ['membrane::Setting:b', ['label']]];
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 1, vals: [{ id: 'membrane::Setting:a', prop: 'current', value: 1 }] });
  assert.equal(w.posts[1].body.ack, 1);
  await w.say(1, { v: 1, epoch: 'epoch-2', n: 0, vals: [] });           // the seat restarted
  assert.deepEqual(w.engine.filter((x) => x[0] === 'link_reset').length, 1);
  assert.equal(w.posts[2].body.ack, 0, 'the numbering of the new seat starts again');
  assert.deepEqual(w.posts[2].body.subs, [['membrane::Setting:a', 'current'], ['membrane::Setting:b', 'label']], 'every live subscription is announced again, in one frame');
  assert.equal(w.posts[2].body.epoch, 'epoch-2');
  await w.say(2, { v: 1, epoch: 'epoch-2', n: 0, reset: true, vals: [] });
  assert.equal(w.engine.filter((x) => x[0] === 'link_reset').length, 2, 'a reset answer does the same');
}
{ // 7. a failed POST: the same frame again after a jitter, never a storm; up is false meanwhile
  const w = world({ random: () => 1 });
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });
  assert.deepEqual(w.fed.filter(([e]) => e === 'Link:page').pop()[1], { up: true });
  await w.fail(1);
  assert.deepEqual(w.fed.filter(([e]) => e === 'Link:page').pop()[1], { up: false });
  assert.equal(w.posts.length, 2, 'no request until the jitter is over');
  assert.equal(w.timers.length, 1);
  assert.ok(w.timers[0].ms >= 0 && w.timers[0].ms <= 3000, `the first retry is within 3 s: ${w.timers[0].ms}`);
  w.timers.shift().fn();
  assert.equal(w.posts.length, 3);
  assert.equal(w.posts[2].body.n, w.posts[1].body.n, 'the SAME frame is sent again (the seat drops a duplicate by n)');
  await w.fail(2);
  assert.ok(w.timers[0].ms > 3000 && w.timers[0].ms <= 30000, `it backs off while it keeps failing: ${w.timers[0].ms}`);
  w.timers.shift().fn();
  await w.say(3, { v: 1, epoch: E, n: 0, dup: true, vals: [] });
  assert.deepEqual(w.fed.filter(([e]) => e === 'Link:page').pop()[1], { up: true });
}
{ // 8. refused, duplicate, superseded, the replica cap
  const w = world();
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 1, vals: [{ id: 'membrane::Chat:main', refused: 'refused: chat is never sent to a page' }, { id: 'membrane::Setting:a', prop: 'current', value: 1 }] });
  assert.deepEqual(w.engine, [['refused', 'membrane::Chat:main', 'refused: chat is never sent to a page', 1], ['vals', 'membrane::Setting:a', { current: 1 }, 1]]);
  w.engine.length = 0;
  await w.say(1, { v: 1, epoch: E, n: 1, dup: true, vals: [{ id: 'membrane::Setting:a', prop: 'current', value: 99 }] });
  assert.deepEqual(w.engine, [], 'a duplicate answer feeds nothing');
  const c = world();
  c.link.start(); c.run();
  const many = Array.from({ length: 502 }, (_, i) => ({ id: `membrane::Setting:r${i}`, prop: 'current', value: i }));
  await c.say(0, { v: 1, epoch: E, n: 1, vals: many });
  assert.equal(c.engine.filter((x) => x[0] === 'vals').length, 500, '500 replicas per page');
  assert.deepEqual(c.engine.filter((x) => x[0] === 'refused').map((x) => x[1]), ['membrane::Setting:r500', 'membrane::Setting:r501']);
  assert.match(c.engine.find((x) => x[0] === 'refused')[2], /too many replicas/);
}
{ // 10. THE SEAT WRITES INTO THE PAGE (the graph link, the seat's `wr`): a reply's `wr` rows are applied as the page's own outside writes (ids as the page spells them: bare), each answered in the NEXT frame by `res`
  const w = world();
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });                                    // the held poll (posts[1])
  await w.say(1, { v: 1, epoch: E, n: 1, vals: [], wr: [{ wid: 'w1', id: 'Shell:main', prop: 'open', value: true }, { wid: 'w2', id: 'Note:a', prop: 'text', value: 'hi' }] });
  assert.deepEqual(w.engine.filter((x) => x[0] === 'write'), [['write', 'Shell:main', 'open', true], ['write', 'Note:a', 'text', 'hi']], 'each write applied once, in order');
  w.run();
  const next = w.posts[w.posts.length - 1].body;
  assert.deepEqual(next.res, [{ wid: 'w1', ok: true }, { wid: 'w2', ok: true }], 'the verdicts go back in the next frame, at once (not after the poll hold)');
  await w.say(w.posts.length - 1, { v: 1, epoch: E, n: 1, vals: [], wr: [{ wid: 'w1', id: 'Shell:main', prop: 'open', value: true }] });
  assert.equal(w.engine.filter((x) => x[0] === 'write').length, 2, 'a wid seen before is not applied again');
  w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.res, [{ wid: 'w1', ok: true }], 'but it is answered again (the verdict may have been lost)');
  const c = world();
  c.link.start(); c.run();
  c.refuseWrite = 'the engine refused';
  await c.say(0, { v: 1, epoch: E, n: 1, vals: [], wr: [{ wid: 'x1', id: 'Shell:main', prop: 'open', value: true }] });
  c.run();
  assert.deepEqual(c.posts[c.posts.length - 1].body.res, [{ wid: 'x1', refused: 'refused: the engine refused' }], 'a write the page cannot apply is refused with the reason');
}
{ // 11. THE SEAT READS THE PAGE (the graph link: what the seat reads of this page's entities): a reply's `want` ([{eid, props}], ids as the page spells them) is the set the page SERVES: it sends the values now,
  //     and each change after, in `vals` ([{id, prop, value} | {id, gone: true}]); what is not wanted is not sent, and a prop no longer wanted stops
  const w = world();
  w.entities['Shell:main'] = { view: 'chat', open: true, secret: 'x' };
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });                                    // the held poll (posts[1])
  await w.say(1, { v: 1, epoch: E, n: 1, vals: [], want: [{ eid: 'Shell:main', props: ['view', 'open'] }, { eid: 'Note:missing', props: ['text'] }] });
  w.run();
  let f = w.posts[w.posts.length - 1].body;
  assert.deepEqual(f.vals, [{ id: 'Shell:main', prop: 'view', value: 'chat' }, { id: 'Shell:main', prop: 'open', value: true }, { id: 'Note:missing', gone: true }], 'the current values, at once, in the next frame; a missing entity is gone');
  assert.ok(!JSON.stringify(f.vals).includes('secret'), 'what is not wanted is not sent');
  await w.say(w.posts.length - 1, { v: 1, epoch: E, n: 1, vals: [] });
  w.link.touched('Shell:main', 'view', 'settings'); w.link.touched('Shell:main', 'secret', 'y'); w.run();
  f = w.posts[w.posts.length - 1].body;
  assert.deepEqual(f.vals, [{ id: 'Shell:main', prop: 'view', value: 'settings' }], 'a change of a wanted prop is one value; a change of one nobody reads is nothing');
  await w.say(w.posts.length - 1, { v: 1, epoch: E, n: 2, vals: [], want: [{ eid: 'Shell:main', props: ['open'] }] });
  const sent = w.posts.length;
  w.link.touched('Shell:main', 'view', 'chat'); w.run();
  assert.equal(w.posts.length, sent, 'a prop that is no longer wanted stops: nothing is sent');
  w.link.touched('Shell:main', 'open', false); w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.vals, [{ id: 'Shell:main', prop: 'open', value: false }], 'and the one still wanted goes on');
}
{ // 12. THE SEAT LISTS THE PAGE (`instances('<ns>::Class')`): the reserved id `#list:<Class>` is served as its `ids` (the page engine's entities of that class), and again when the list changes
  const w = world();
  w.entities['Shell:main'] = { view: 'chat' };
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });
  await w.say(1, { v: 1, epoch: E, n: 1, vals: [], want: [{ eid: '#list:Shell', props: ['ids'] }] });
  w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.vals, [{ id: '#list:Shell', prop: 'ids', value: ['Shell:main'] }], 'the list of the class, at once');
  await w.say(w.posts.length - 1, { v: 1, epoch: E, n: 1, vals: [] });
  const sent = w.posts.length;
  w.link.refreshLists(); w.run();
  assert.equal(w.posts.length, sent, 'an unchanged list is not sent again');
  w.entities['Shell:other'] = { view: 'x' };
  w.link.refreshLists(); w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.vals, [{ id: '#list:Shell', prop: 'ids', value: ['Shell:main', 'Shell:other'] }], 'a new entity of the class: the new list');
}
{ // 13. THE SEAT MAKES AND DESTROYS THE PAGE'S ENTITIES (a `wr` with prop '': a birth is {cls, props}, a death is null): the page makes it as its own, or drops it, and answers like any write
  const w = world();
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });
  await w.say(1, { v: 1, epoch: E, n: 1, vals: [], wr: [{ wid: 'b1', id: 'Note:x', prop: '', value: { cls: 'Note', props: { text: 'hi', n: 2 } } }, { wid: 'd1', id: 'Note:y', prop: '', value: null }] });
  assert.deepEqual(w.fed.filter((x) => x[0] === 'Note:x'), [['Note:x', { text: 'hi', n: 2 }]], 'a birth: the entity is made with its properties');
  assert.deepEqual(w.engine.filter((x) => x[0] === 'drop'), [['drop', 'Note:y']], 'a death: the entity is dropped');
  w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.res, [{ wid: 'b1', ok: true }, { wid: 'd1', ok: true }], 'both answered');
}
{ // 14. THE SEAT ASKS THE PAGE FOR THE NAMES OF AN ENTITY (`meta('<ns>::Class:id')`): the reserved id `#meta:<id>` is served as its `meta` (the page engine's names), again when they change, `gone` when there is no such entity
  const w = world();
  w.entities['Shell:main'] = { view: 'chat' };
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });
  await w.say(1, { v: 1, epoch: E, n: 1, vals: [], want: [{ eid: '#meta:Shell:main', props: ['meta'] }, { eid: '#meta:Note:none', props: ['meta'] }] });
  w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.vals, [{ id: '#meta:Shell:main', prop: 'meta', value: { class: 'Shell', properties: ['view'], getters: [], setters: [] } }, { id: '#meta:Note:none', gone: true }], 'the names, at once; no such entity is gone');
  await w.say(w.posts.length - 1, { v: 1, epoch: E, n: 1, vals: [] });
  w.entities['Shell:main'].open = true;
  w.link.refreshLists(); w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.vals, [{ id: '#meta:Shell:main', prop: 'meta', value: { class: 'Shell', properties: ['open', 'view'], getters: [], setters: [] } }], 'a new property: the new names');
}
{ // 15. AN ENTITY THE SEAT READS THAT GOES, AND COMES BACK: `gone` once when it is no longer in the page's engine, and its wanted values again when it is
  const w = world();
  w.entities['Note:x'] = { text: 'hi' };
  w.link.start(); w.run();
  await w.say(0, { v: 1, epoch: E, n: 0, vals: [] });
  await w.say(1, { v: 1, epoch: E, n: 1, vals: [], want: [{ eid: 'Note:x', props: ['text'] }] });
  w.run();
  await w.say(w.posts.length - 1, { v: 1, epoch: E, n: 1, vals: [] });
  delete w.entities['Note:x'];
  w.link.refreshLists(); w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.vals, [{ id: 'Note:x', gone: true }], 'it went: gone, once');
  await w.say(w.posts.length - 1, { v: 1, epoch: E, n: 2, vals: [] });
  const sent = w.posts.length;
  w.link.refreshLists(); w.run();
  assert.equal(w.posts.length, sent, 'and not again');
  w.entities['Note:x'] = { text: 'back' };
  w.link.refreshLists(); w.run();
  assert.deepEqual(w.posts[w.posts.length - 1].body.vals, [{ id: 'Note:x', prop: 'text', value: 'back' }], 'it is back: its wanted values again');
}
{ // 9. an engine without the hooks: the link does not start
  const w = world({ hooks: false });
  w.link.start(); w.run();
  assert.equal(w.posts.length, 0);
  assert.deepEqual(w.fed, []);
}
console.log('link client: ok');
