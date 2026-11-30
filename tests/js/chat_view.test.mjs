// The bare chat as a c1f VIEW PACK (membrane/apps/barest.c1f/chat_view.c1f, #1143), on the wasm engine in Node: the page's VM with the packs `dom`,
// `fetch` and `chat_view`. The test plays the two things around the engine: the HOST (a DomNode event is a write: `value`, `key`, `submitted`,
// `clicked`; a `Fetch:<x>.request` is answered by a write of `request_result`, the way fieldvm.js does) and the CLOCK (`tick`). What is asserted is
// what the legacy chat (membrane/apps/barest.c1f/ui/chat.js) shows: who / bubbles / pending / tools, the composer, the double-submit guard,
// the failure note, the polls (legacy constants as facts) and "Load older turns".
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const DOM = "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n";
const FETCH = read('../../membrane/packs/fetch.c1f');
const PACK = read('../../membrane/apps/barest.c1f/chat_view.c1f');

const T0 = 1_000_000;
function world(facts) {
  const f = new Field();
  f.set_pack('dom', DOM); f.set_pack('fetch', FETCH); f.set_pack('markdown', read('../../membrane/apps/barest.c1f/markdown.c1f')); f.set_pack('shell_view', read('../../membrane/apps/barest.c1f/shell_view.c1f')); f.set_pack('chat_view', PACK);
  assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'chat_view loads once dom and fetch are there');
  const w = { f, t: T0, log: [] };
  w.subs = []; w.flush = () => { const o = JSON.parse(f.drain()); w.log.push(...o.writes); w.subs.push(...(o.subs || [])); return o.writes; };
  w.get = (e) => JSON.parse(f.get(e));
  w.write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), w.t); return w.flush(); };
  w.feed = (e, cls, props) => { if (f.get(e) === 'null') f.load(e, cls, '{}'); for (const [k, v] of Object.entries(props)) f.write(e, k, JSON.stringify(v ?? null), w.t); w.flush(); };
  w.tick = (dt) => { w.t += dt; f.tick(w.t); w.flush(); };
  // the host's Fetch: what the pack asked on `Fetch:<x>`, and the receipt back
  w.asked = (x) => (w.get('Fetch:' + x) || {}).request;
  w.reply = (x, status, body) => w.write('Fetch:' + x, 'request_result', { id: w.asked(x).id, status: 'ok', rc: 0, head: String(status), http_status: status, headers: {}, body: typeof body === 'string' ? body : JSON.stringify(body), started: w.t, finished: w.t, ms: 1 });
  w.fail = (x, why) => w.write('Fetch:' + x, 'request_result', { id: w.asked(x).id, status: 'error', rc: 1, head: why, started: w.t, finished: w.t, ms: 1 });
  w.reqs = (x) => w.log.filter((e) => e.eid === 'Fetch:' + x && e.prop === 'request' && !e.born);
  w.facts = (p) => { if (p) w.feed('Boot:seat', 'Boot', p); };
  w.open = () => w.feed('View:chat', 'View', { open: true });
  w.n = (k) => w.get('DomNode:chat:' + k) || {};
  // the text a node shows: its own text and, in order of creation, that of the nodes under it (the answer is markdown: DomNodes under `ans:md`)
  w.text = (eid) => { const kids = [...new Set(w.log.filter((e) => e.prop === 'parent').map((e) => e.eid))].filter((k) => (w.get(k) || {}).parent === eid); return ((w.get(eid) || {}).text ?? '') + kids.map((k) => w.text(k)).join(''); };
  return w;
}
const short = (v, n = 90) => { const t = typeof v === 'string' ? v : JSON.stringify(v); return t.length > n ? t.slice(0, n - 1) + '…' : t; };
const MSGS = [
  { id: '1000-1', text: 'hello', state: 'done', response: 'hi there', turn: { state: 'done', started: 100, ended: 105.4 }, tools: ['a', 'b'],
    tool_calls: [{ name: 'mcp__membrane__entity_read', input: { spec: 'X', prop: 'y' } }, { name: 'Bash', input: 'x'.repeat(120) }] },
  { id: '1001-2', text: 'again', state: 'running', response: null, turn: { state: 'running', started: 110 }, tools: ['a'], tool_calls: [] },
  { id: '1002-3', text: 'bad', state: 'error', response: 'Name the CLI first', turn: { state: 'error', started: 1, ended: 2 }, tools: [], tool_calls: [] },
  { id: '1003-4', text: 'later', state: 'queued', response: null, turn: null, tools: [], tool_calls: [] },
];
const page = (messages, more = false, next = null) => ({ messages, more, next });
const row = (w, id, k = '') => w.get(`DomNode:chat:row:${id}${k}`) || {};
let n = 0;
const scenario = (name, fn) => { fn(); n++; console.log('  ok', name); };

// 1. opening the view draws the skeleton and asks for the newest page (the legacy first load: 20 turns)
scenario('skeleton and first load', () => {
  const w = world(); w.open();
  assert.equal(w.n('root').tag, 'div'); assert.equal(w.n('root').class, 'chatview');
  assert.equal(w.n('log').parent, 'DomNode:chat:root'); assert.equal(w.n('log').class, 'log'); assert.equal(w.n('log')['aria-live'], 'polite');
  assert.equal(w.n('form').tag, 'form'); assert.equal(w.n('form').class, 'composer'); assert.equal(w.n('form').parent, 'DomNode:chat:root');
  assert.equal(w.n('input').tag, 'textarea'); assert.equal(w.n('input').parent, 'DomNode:chat:form'); assert.equal(w.n('input').rows, 2);
  assert.equal(w.n('input').placeholder, 'Tell the seat what you are working on. Enter sends, Shift+Enter adds a line.');
  assert.equal(w.n('input')['aria-label'], 'Message');
  assert.equal(w.n('send').tag, 'button'); assert.equal(w.n('send').text, 'Send'); assert.equal(w.n('send').type, 'submit');
  assert.equal(w.n('older').hidden, true, 'no older turns known yet');
  const q = w.asked('history');
  assert.equal(q.method ?? 'GET', 'GET'); assert.equal(q.url, '/membrane/chat/messages?limit=20');
});

// 1b. the seat's own message and an interrupted answer carry their small marks (the name carry-over's `sent_by`, a failed turn's kept words)
scenario('a message the seat sent and an interrupted answer are marked, and an ordinary row is not', () => {
  const w = world(); w.open();
  const sent = { id: '2000-1', text: 'The old store has this stored for your name: Memo.', state: 'done', response: 'Saved.', turn: { state: 'done', started: 1, ended: 2 }, tools: [], tool_calls: [], sent_by: 'seat' };
  const cut = { id: '2001-2', text: 'where to?', state: 'error', response: 'claude failed (rc 1): boom', interrupted: 'claude failed (rc 1): boom', kept: 'Which port?', turn: { state: 'error', started: 3, ended: 4 }, tools: [], tool_calls: [] };
  w.reply('history', 200, page([sent, cut, MSGS[0]]));
  assert.equal(row(w, '2000-1', ':by').text, 'sent by the seat'); assert.equal(row(w, '2000-1', ':by').hidden, false);
  assert.equal(row(w, '1000-1', ':by').hidden, true, 'an ordinary row has no seat mark');
  assert.equal(w.text('DomNode:chat:row:2001-2:ans'), 'Which port?', 'the kept words are the answer shown');
  assert.equal(row(w, '2001-2', ':cut').text, 'interrupted: claude failed (rc 1): boom'); assert.equal(row(w, '2001-2', ':cut').hidden, false);
  assert.equal(row(w, '1000-1', ':cut').hidden, true, 'an ordinary row has no interrupted mark');
  assert.equal(row(w, '2000-1', ':cut').hidden, true);
});

// 1c. an agent's message (run_agent, packs/agent.c1f): no person's words, so no person bubble; its short description is the title, in the same muted line as the seat's mark
scenario('an agent message shows its title and no person bubble while it works, then its answer', () => {
  const w = world(); w.open();
  const run = { id: '3000-1', text: '', state: 'running', response: null, turn: { state: 'running', started: 5, ended: null }, tools: [], tool_calls: [{ id: 'k1', name: 'script', input: {}, result: 'waiting for the model (call c0)', lines: [] }], sent_by: 'agent', agent: 'find the answer' };
  w.reply('history', 200, page([run, MSGS[0]]));
  assert.equal(row(w, '3000-1', ':by').text, 'agent: find the answer'); assert.equal(row(w, '3000-1', ':by').hidden, true, 'the title is the fold summary now');
  assert.ok(w.text('DomNode:chat:row:3000-1:fold:sum').startsWith('agent: find the answer'), 'the summary names the agent: ' + w.text('DomNode:chat:row:3000-1:fold:sum'));
  assert.equal(row(w, '3000-1', ':me').hidden, true, 'no person words: no person bubble');
  assert.equal(row(w, '1000-1', ':me').hidden, false, 'an ordinary row keeps its person bubble');
  assert.equal(row(w, '1000-1', ':by').hidden, true);
});

// 1c2. a finished tool of a running turn folds to one line as it finishes; a tool still working stays open
scenario('a finished tool of a running turn is folded, a working one is not', () => {
  const w = world(); w.open();
  const run = { id: '3100-1', text: 'go', state: 'running', response: null, turn: { state: 'running', started: 5, ended: null }, tools: ['a', 'b'], tool_calls: [
    { id: 'k1', name: 'entity_query', input: { q: 'kind:Pack' }, result: 'Pack:a (Pack)', lines: [] },
    { id: 'k2', name: 'run_cliff', input: { code: '1' }, result: '', lines: [] }] };
  w.reply('history', 200, page([run]));
  const k1 = row(w, '3100-1', ':live:t:k1'), k2 = row(w, '3100-1', ':live:t:k2');
  assert.ok(String(k1.class).includes('tdone'), 'the finished tool is folded: ' + k1.class);
  assert.equal(row(w, '3100-1', ':live:t:k1:res').hidden, true, 'its result is hidden');
  assert.ok(!String(k2.class).includes('tdone'), 'the working tool stays open: ' + k2.class);
});

// 1c3. WITHIN A TURN THE WORK COMES BEFORE THE ANSWER (operator 2026-11-29: the answer sat above its tools and read in reverse): the person's words, then the thinking and the tools, then the
// answer's caption and the answer bubble LAST. (The shell has no ordered children: a node is placed in the order it is made, so the order of the `parent` writes is the order on the page.)
scenario('in a turn the tools and the thinking come above the answer', () => {
  const w = world(); w.open();
  const t = { id: '3200-1', text: 'go', state: 'done', response: 'the answer', turn: { state: 'done', started: 5, ended: 9 }, tools: ['a'], tool_calls: [{ id: 'k1', name: 'run_cliff', input: { code: '1' }, result: 'ok', lines: [] }] };
  w.reply('history', 200, page([t]));
  const kids = w.log.filter((e) => e.prop === 'parent' && e.new === 'DomNode:chat:row:3200-1').map((e) => e.eid.split(':').pop());
  const at = (n) => kids.indexOf(n);
  assert.ok(at('me') >= 0 && at('ans') >= 0 && at('tools') >= 0 && at('live') >= 0 && at('think') >= 0 && at('who') >= 0, 'the parts exist: ' + kids);
  assert.equal(at('me'), 0, 'the person\'s words first: ' + kids);
  for (const part of ['think', 'live', 'tools', 'who']) assert.ok(at(part) < at('ans'), part + ' is above the answer: ' + kids);
  assert.equal(at('ans'), kids.length - 1, 'the answer bubble is last: ' + kids);
});

// 1c5. RUNNING AGENTS ARE DOCKED (operator 2026-11-30: "stick running agents to the bottom of the chat so that they are always visible"): under the log, outside what scrolls, a line for each agent that is working (its
// summary: the title and what it is doing), hidden once it is done; a message that is not an agent's has no line.
scenario('a running agent has a line in the dock under the log, a finished one and an ordinary message do not show one', () => {
  const w = world(); w.open();
  const done = { id: '3400-1', text: '', state: 'done', response: 'the report', turn: { state: 'done', started: 5, ended: 12 }, tools: [], tool_calls: [], sent_by: 'agent', agent: 'find the vault' };
  const run = { id: '3401-2', text: '', state: 'running', response: null, turn: { state: 'running', started: 20, ended: null, note: 'round 2: asking the model' }, tools: [], tool_calls: [], sent_by: 'agent', agent: 'read the banners' };
  const plain = { id: '3402-3', text: 'hi', state: 'done', response: 'hello', turn: { state: 'done', started: 1, ended: 2 }, tools: [], tool_calls: [] };
  w.reply('history', 200, page([done, run, plain]));
  const dock = w.get('DomNode:chat:dock');
  assert.equal(dock.parent, 'DomNode:chat:root', 'the dock is under the log, not inside what scrolls'); assert.equal(dock.class, 'dock');
  const chip = w.get('DomNode:chat:dock:3401-2');
  assert.equal(chip.parent, 'DomNode:chat:dock'); assert.equal(chip.hidden, false, 'a running agent is shown');
  assert.ok(String(w.text('DomNode:chat:dock:3401-2')).includes('read the banners') && String(w.text('DomNode:chat:dock:3401-2')).includes('round 2'), 'its line says which agent and what it is doing: ' + w.text('DomNode:chat:dock:3401-2'));
  assert.equal((w.get('DomNode:chat:dock:3400-1') || {}).hidden, true, 'a finished agent is not shown');
  assert.equal(w.get('DomNode:chat:dock:3402-3'), null, 'an ordinary message has no line at all');
  // the agent finishes: its line goes
  w.reply('history', 200, page([done, { ...run, state: 'done', response: 'found', turn: { state: 'done', started: 20, ended: 30 } }, plain]));
  assert.equal(w.get('DomNode:chat:dock:3401-2').hidden, true, 'a finished agent leaves the dock');
});

// 1c4. AN AGENT'S MESSAGE FOLDS LIKE A TOOL CALL (operator 2026-11-29: "make the agent reports collapse as tools"): one summary line (the title and the state or what it is doing), the report and its call tree inside a
// `details` that is closed until the person opens it; an ordinary message is drawn as before.
scenario('an agent message is one folded line with its report inside, an ordinary message is not folded', () => {
  const w = world(); w.open();
  const done = { id: '3300-1', text: '', state: 'done', response: 'the report', turn: { state: 'done', started: 5, ended: 12 }, tools: ['a'], tool_calls: [{ id: 'k1', name: 'script', input: {}, result: 'ok', lines: [] }], sent_by: 'agent', agent: 'find the vault' };
  const run = { id: '3301-2', text: '', state: 'running', response: null, turn: { state: 'running', started: 20, ended: null, note: 'round 2: asking the model' }, tools: [], tool_calls: [], sent_by: 'agent', agent: 'read the banners' };
  const plain = { id: '3302-3', text: 'hi', state: 'done', response: 'hello', turn: { state: 'done', started: 1, ended: 2 }, tools: [], tool_calls: [] };
  w.reply('history', 200, page([done, run, plain]));
  assert.equal(row(w, '3300-1', ':fold').tag, 'details', 'an agent row has a fold'); assert.equal(row(w, '3300-1', ':fold').hidden, false);
  assert.ok(String(w.text('DomNode:chat:row:3300-1:fold:sum')).startsWith('agent: find the vault'), 'the summary names the agent: ' + w.text('DomNode:chat:row:3300-1:fold:sum'));
  assert.equal(row(w, '3300-1', ':fold:sum').tag, 'summary');
  assert.equal(row(w, '3300-1', ':ans').parent, 'DomNode:chat:row:3300-1:fold', 'the report is inside the fold');
  assert.equal(row(w, '3300-1', ':tools').parent, 'DomNode:chat:row:3300-1:fold', 'and its call tree');
  assert.equal(row(w, '3300-1', ':by').hidden, true, 'the title is in the summary, not on a line of its own');
  assert.ok(w.text('DomNode:chat:row:3301-2:fold:sum').includes('round 2'), 'a running agent says what it is doing in the summary: ' + w.text('DomNode:chat:row:3301-2:fold:sum'));
  assert.equal(row(w, '3302-3', ':fold').hidden, true, 'an ordinary message has no fold');
  assert.equal(row(w, '3302-3', ':ans').parent, 'DomNode:chat:row:3302-3', 'and its answer is where it was');
});

// 1d. a turn that works says WHAT it is doing (the turn's `note`, packs/chat_oai.c1f), under "Working on it…"; one with no note keeps the plain line
scenario('a running turn shows what it is doing', () => {
  const w = world(); w.open();
  const noted = { id: '4000-1', text: 'look around', state: 'running', response: null, turn: { state: 'running', started: 5, ended: null, note: 'round 2: running 3 tool calls: entity_query, entity_read' }, tools: [], tool_calls: [] };
  const plain = { id: '4001-2', text: 'and this', state: 'running', response: null, turn: { state: 'running', started: 6, ended: null }, tools: [], tool_calls: [] };
  w.reply('history', 200, page([noted, plain, MSGS[0]]));
  assert.equal(w.text('DomNode:chat:row:4000-1:ans:ph'), 'Working on it… round 2: running 3 tool calls: entity_query, entity_read');
  assert.equal(w.text('DomNode:chat:row:4001-2:ans:ph'), 'Working on it…', 'no note: the plain line');
});

// 2. a page of turns: who / bubbles / pending / tools, as the legacy chat draws them
scenario('a page of turns is drawn as the legacy chat draws it', () => {
  const w = world(); w.open(); w.reply('history', 200, page(MSGS));
  const [a, b, c, d] = ['1000-1', '1001-2', '1002-3', '1003-4'];
  assert.equal(row(w, a).tag, 'li'); assert.equal(row(w, a).class, 'msg'); assert.equal(row(w, a)['data-state'], 'done');
  assert.equal(row(w, a).parent, 'DomNode:chat:list');
  assert.equal(w.text(`DomNode:chat:row:${a}:me`), 'hello'); assert.equal(row(w, a, ':me').class, 'bubble me');
  assert.equal(row(w, a, ':who').text, 'seat · 5 s'); assert.equal(row(w, a, ':who').class, 'who');
  assert.equal(w.text(`DomNode:chat:row:${a}:ans`), 'hi there'); assert.equal(row(w, a, ':ans').class, 'bubble seat'); assert.ok(!row(w, a, ':ans').hidden);
  assert.equal(row(w, b, ':who').text, 'working'); assert.equal(w.text(`DomNode:chat:row:${b}:ans`), 'Working on it…'); assert.equal(row(w, b, ':ans').class, 'bubble seat pending');
  assert.equal(row(w, b)['data-state'], 'running');
  assert.equal(row(w, c, ':ans').class, 'bubble note', 'an error answer is shown as what to do next'); assert.equal(w.text(`DomNode:chat:row:${c}:ans`), 'Name the CLI first');
  assert.equal(row(w, d, ':who').text, 'queued'); assert.equal(w.text(`DomNode:chat:row:${d}:ans`), 'Waiting for a turn…'); assert.equal(row(w, d, ':ans').class, 'bubble seat pending');
  // the tools folded under the answer: a count, then each tool's name and its WHOLE input (no cut by default)
  assert.equal(row(w, a, ':tools').tag, 'details'); assert.equal(row(w, a, ':tools').class, 'tools-run');
  assert.equal(row(w, a, ':tools:sum').text, '2 tool calls');
  const names = w.log.filter((e) => e.prop === 'text' && /:tools:t:.*:name$/.test(e.eid)).map((e) => e.new);
  assert.deepEqual(names, ['mcp__membrane__entity_read', 'Bash']);
  const ins = w.log.filter((e) => e.prop === 'text' && /:tools:t:.*:in$/.test(e.eid)).map((e) => e.new);
  assert.deepEqual(ins, [' ' + short({ spec: 'X', prop: 'y' }), ' ' + 'x'.repeat(120)]);
  assert.equal(row(w, b, ':tools').hidden, true, 'a running turn lists no finished tools (tool_calls is [])');
  assert.equal(w.n('older').hidden, true, 'no more turns');
  // the order of the rows in the list is the order of the page (oldest first)
  const order = w.log.filter((e) => e.prop === 'parent' && e.new === 'DomNode:chat:list').map((e) => e.eid.split(':').pop());
  assert.deepEqual(order, ['1000-1', '1001-2', '1002-3', '1003-4']);
});

// 2a. Tool calls as a tree: a call named `parent/child` hangs under `parent` (class d<depth>), and its result is a code block
scenario('tool calls are a tree by name path and show their result as code', () => {
  const w = world(); w.open();
  const m = { id: '3000-1', text: 'q', state: 'done', response: 'a', turn: { state: 'done', started: 1, ended: 2 }, tools: ['script'],
    tool_calls: [{ id: 'script', name: 'script', input: { setup: '[]', read: "'hi'" }, result: 'hi' },
                 { id: 'script/call:a', name: 'script/call:a', input: { prompt: 'p' }, result: 'reply a' },
                 { id: 'script/call:a/call:b', name: 'script/call:a/call:b', input: { prompt: 'q' }, result: '' }] };
  w.reply('history', 200, page([m]));
  const t = (k, sfx = '') => (w.get(`DomNode:chat:row:3000-1:tools:t:${k}${sfx}`) || {});
  assert.equal(t('script').class, 'tool d0'); assert.equal(t('script/call:a').class, 'tool d1'); assert.equal(t('script/call:a/call:b').class, 'tool d2');
  assert.equal(t('script', ':res').tag, 'pre'); assert.equal(t('script', ':res').class, 'tcode'); assert.equal(t('script', ':res').text, 'hi');
  assert.equal(t('script/call:a', ':res').text, 'reply a');
  assert.equal(t('script/call:a/call:b', ':res').hidden, true, 'no result, no block');
});

// 2b. A RUNNING turn: its tools are an always-visible list under the pending line (whole input, the result once there), the brain's live text is a muted block; a finished turn folds them
scenario('a running turn shows its tools and the live text; finishing folds them', () => {
  const w = world(); w.open();
  const run = { id: '3000-1', text: 'go', state: 'running', response: null, live: 'thinking about it', turn: { state: 'running', started: 1 }, tools: ['entity_read', 'entity_write'],
    tool_calls: [{ id: 'm:turn:tool:c1', name: 'entity_read', input: '{"spec":"' + 'y'.repeat(200) + '"}', result: 'the result' }, { id: 'm:turn:tool:c2', name: 'entity_write', input: '{"spec":"b"}' }] };
  w.reply('history', 200, page([run]));
  const r = '3000-1';
  assert.equal(row(w, r, ':live').hidden, false, 'the live list is visible while running');
  assert.equal(row(w, r, ':tools').hidden, true, 'the folded block waits for the finish');
  assert.equal(row(w, r, ':think').hidden, false); assert.equal(row(w, r, ':think').text, 'thinking about it');
  const ins = w.log.filter((e) => e.prop === 'text' && /:live:t:.*:in$/.test(e.eid)).map((e) => e.new);
  assert.equal(ins[0], ' {"spec":"' + 'y'.repeat(200) + '"}', 'the whole input, no ellipsis');
  const res = w.log.filter((e) => e.prop === 'text' && /:live:t:.*:res$/.test(e.eid)).map((e) => e.new);
  assert.deepEqual(res, ['the result', ''], 'the result under its row once it exists');
  // finished: the same rows fold, the live list and the text go
  w.tick(1.1);
  w.reply('history', 200, page([{ ...run, state: 'done', response: 'ok', live: '', turn: { state: 'done', started: 1, ended: 2 } }]));
  assert.equal(row(w, r, ':live').hidden, true); assert.equal(row(w, r, ':think').hidden, true);
  assert.equal(row(w, r, ':tools').hidden, false); assert.equal(row(w, r, ':tools:sum').text, '2 tool calls');
});

// 2b2. A running script's state lines: one element each, the class says running (white), done (gray) or error (red); the plain result text steps aside
scenario('a running script shows its lines with a class each: running, done, error', () => {
  const w = world(); w.open();
  const lines = [{ i: 'e0', st: 'error', text: 'attempt 1 refused: x' }, { i: 'c1', st: 'done', text: 'command 1 done: ls' }, { i: 'c2', st: 'running', text: 'command 2 running: sleep 9' }];
  const run = { id: '3100-1', text: 'go', state: 'running', response: null, live: '', turn: { state: 'running', started: 1 }, tools: ['script'],
    tool_calls: [{ id: 'm:turn:tool:script', name: 'script', input: { ask: 'go' }, result: 'plain text of the same', lines }] };
  w.reply('history', 200, page([run]));
  const k = 'm:turn:tool:script';
  const at = (i) => w.log.filter((e) => e.eid === 'DomNode:chat:row:3100-1:live:t:' + k + ':l:' + i && (e.prop === 'class' || e.prop === 'text')).map((e) => e.new);
  assert.deepEqual(at('e0'), ['tline error', 'attempt 1 refused: x']);
  assert.deepEqual(at('c1'), ['tline done', 'command 1 done: ls']);
  assert.deepEqual(at('c2'), ['tline running', 'command 2 running: sleep 9']);
  assert.equal(row(w, '3100-1', ':live:t:' + k + ':res').hidden, true, 'the lines replace the plain text');
});

// 3. the composer: typing is a write, Enter or Send is one POST, the guard
scenario('typing, Enter, Send, and the double-submit guard', () => {
  const w = world(); w.open(); w.reply('history', 200, page([]));
  w.write('DomNode:chat:input', 'value', 'hi there  ');
  assert.equal(w.get('Composer:chat').draft, 'hi there  ', 'the input event is the draft');
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: true, ctrl: false, time: 1 });
  assert.equal(w.reqs('send').length, 0, 'Shift+Enter is a new line, not a send');
  w.write('DomNode:chat:input', 'key', { key: 'a', shift: false, ctrl: false, time: 2 });
  assert.equal(w.reqs('send').length, 0);
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 3, composing: true });
  assert.equal(w.reqs('send').length, 0, 'Enter that ends an IME composition is not a send');
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 4 });
  assert.equal(w.reqs('send').length, 1, 'Enter sends');
  const q = w.asked('send');
  assert.equal(q.url, '/membrane/chat/message'); assert.equal(q.method, 'POST');
  assert.deepEqual(q.headers, { 'content-type': 'application/json' });
  assert.deepEqual(JSON.parse(q.body), { text: 'hi there' }, 'the text goes trimmed, as the legacy chat sends it');
  assert.equal(w.get('Composer:chat').sending, true);
  assert.equal(w.n('input').disabled, true); assert.equal(w.n('send').disabled, true, 'both are disabled while the POST is out');
  // a second Enter, a held key, a click while it is out: nothing
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 5 });
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 6 });
  w.write('DomNode:chat:form', 'submitted', 7);
  assert.equal(w.reqs('send').length, 1, 'one POST per message');
  // the seat answers 202: the draft is cleared, the controls are back, the message is a row at once
  w.reply('send', 202, { id: '2000-9' });
  assert.equal(w.get('Composer:chat').sending, false); assert.equal(w.get('Composer:chat').draft, '');
  assert.equal(w.n('input').value, ''); assert.equal(w.n('input').disabled, false); assert.equal(w.n('send').disabled, false);
  assert.equal(w.n('input').focused, true, 'focus goes back to the box');
  assert.equal(w.text(`DomNode:chat:row:${'2000-9'}:me`), 'hi there'); assert.equal(row(w, '2000-9', ':who').text, 'queued');
  assert.equal(row(w, '2000-9')['data-state'], 'queued');
  // the form's submit (the Send button) sends too; an empty draft does not
  w.write('DomNode:chat:form', 'submitted', 8);
  assert.equal(w.reqs('send').length, 1, 'nothing in the box: nothing sent');
  w.write('DomNode:chat:input', 'value', 'second');
  w.write('DomNode:chat:form', 'submitted', 9);
  assert.equal(w.reqs('send').length, 2); assert.equal(JSON.parse(w.asked('send').body).text, 'second');
  assert.notEqual(w.reqs('send')[0].new.id, w.reqs('send')[1].new.id, 'a request id is never reused (the host would not fetch it twice)');
});

// 4. a failed POST: the note, the draft kept, the guard cleared
scenario('a failed POST shows the note and keeps the draft', () => {
  const w = world(); w.open(); w.reply('history', 200, page([]));
  w.write('DomNode:chat:input', 'value', 'keep me');
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 1 });
  w.reply('send', 500, { error: 'the turn queue is full' });
  assert.equal(w.get('Composer:chat').error, 'The message did not reach the seat: the turn queue is full. It is still in the box; send it again when the seat is back.');
  assert.equal(w.n('note').hidden, false); assert.equal(w.n('note:bubble').class, 'bubble note');
  assert.equal(w.n('note:bubble').text, w.get('Composer:chat').error);
  assert.equal(w.get('Composer:chat').draft, 'keep me'); assert.equal(w.get('Composer:chat').sending, false);
  assert.equal(w.n('input').disabled, false);
  // the next send clears the note; a body that is not JSON says the status; a network failure says why
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 2 });
  assert.equal(w.n('note').hidden, true, 'a new attempt takes the old note away');
  w.reply('send', 502, '<html>bad gateway</html>');
  assert.match(w.get('Composer:chat').error, /^The message did not reach the seat: the seat answered 502\. /);
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 3 });
  w.fail('send', 'Failed to fetch');
  assert.match(w.get('Composer:chat').error, /^The message did not reach the seat: Failed to fetch\. /);
  // a 200 without an id is a failure too (the legacy rule: ok and an id)
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 4 });
  w.reply('send', 200, {});
  assert.match(w.get('Composer:chat').error, /the seat answered 200/);
});

// 5. polling on the clock: the list poll, the active poll, one request at a time, and again after a send
scenario('polls: list period, active period, no overlap, and again after a send', () => {
  const w = world(); w.open();
  assert.equal(w.reqs('history').length, 1);
  w.tick(10); assert.equal(w.reqs('history').length, 1, 'the first load is still out: no second request');
  w.reply('history', 200, page([MSGS[0], MSGS[2]]));          // all finished
  w.tick(2.9); assert.equal(w.reqs('history').length, 1, 'under the list period (3000 ms)');
  w.tick(0.2); assert.equal(w.reqs('history').length, 2, 'the list poll');
  assert.equal(w.asked('history').url, '/membrane/chat/messages?limit=10', 'a poll reads the newest 10');
  w.tick(5); assert.equal(w.reqs('history').length, 2, 'still out');
  w.reply('history', 200, page([MSGS[0], MSGS[1], MSGS[2]]));  // one is running now
  w.tick(0.5); assert.equal(w.reqs('history').length, 2, 'a running turn: under the active period (700 ms)');
  w.tick(0.3); assert.equal(w.reqs('history').length, 3, 'the active poll');
  w.reply('history', 200, page([MSGS[0], { ...MSGS[1], state: 'done', response: 'finished now', turn: { started: 110, ended: 112 } }, MSGS[2]]));
  assert.equal(w.text(`DomNode:chat:row:${'1001-2'}:ans`), 'finished now'); assert.equal(row(w, '1001-2', ':ans').class, 'bubble seat');
  assert.equal(row(w, '1001-2', ':who').text, 'seat · 2 s'); assert.equal(row(w, '1001-2')['data-state'], 'done');
  w.tick(1); assert.equal(w.reqs('history').length, 3, 'all finished: back to the list period');
  // after a send: a poll at the next tick whatever the period
  w.write('DomNode:chat:input', 'value', 'go');
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 1 });
  w.reply('send', 202, { id: '3000-1' });
  w.tick(0.1); assert.equal(w.reqs('history').length, 4, 'a poll right after a send');
});

// 5b. THE DOORBELL (#1143, the graph link slice 2, docs/graph-link.md decision 10): with the link up the view subscribes ONE value, `membrane::Doorbell:chat.at`, and reads the history route ONLY when it changed:
// no 700 ms / 3 s timer. (The test plays the link: the foreign entity is fed as a local one, which every engine reads and never subscribes.) Counted in requests, never time.
scenario('with the link up the history is read only when the doorbell rings: no timer, one read per ring, none while hidden, the poll timers return when the link is down', () => {
  const w = world(); w.open();
  w.feed('Link:page', 'Link', { up: true });
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));               // a running turn: the active timer would poll at 700 ms
  const reads = () => w.reqs('history').length;
  assert.equal(reads(), 1);
  for (let i = 0; i < 400; i++) w.tick(0.1);                       // 40 s of ticks
  assert.equal(reads(), 1, 'no timer poll, running turn or not');
  w.feed('membrane::Doorbell:chat', 'Doorbell', { at: 100 });      // the first value of the bell: one read (a message may have come between the load and the subscription)
  w.tick(0.1); assert.equal(reads(), 2, 'a ring is one read'); assert.equal(w.asked('history').url, '/membrane/chat/messages?limit=10');
  w.feed('membrane::Doorbell:chat', 'Doorbell', { at: 101 });
  w.tick(0.1); assert.equal(reads(), 2, 'a ring while a read is out is not a second request');
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  w.tick(0.1); assert.equal(reads(), 3, 'the ring that came meanwhile is read once the first is answered');
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  for (let i = 0; i < 200; i++) w.tick(0.1);
  assert.equal(reads(), 3, 'quiet again');
  w.feed('Conn:page', 'Conn', { hidden: true });
  w.feed('membrane::Doorbell:chat', 'Doorbell', { at: 102 });
  w.tick(5); assert.equal(reads(), 3, 'hidden: nothing is read');
  w.feed('Conn:page', 'Conn', { hidden: false });
  w.tick(0.1); assert.equal(reads(), 4, 'visible again: the ring that was owed is read once');
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  // a send reads at once (the person's own message), link or not
  w.write('DomNode:chat:input', 'value', 'go');
  w.write('DomNode:chat:input', 'key', { key: 'Enter', shift: false, ctrl: false, time: 1 });
  w.reply('send', 202, { id: '3000-1' });
  w.tick(0.1); assert.equal(reads(), 5, 'a read right after a send');
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  // the link goes down: the timers are back (the active period while a turn runs)
  w.feed('Link:page', 'Link', { up: false });
  w.tick(0.8); assert.equal(reads(), 6, 'no link: the poll timers are the fallback');
});

// 5b2. a read that does not succeed leaves the page owing it: with the link up the next tick asks again, without a new ring (it used to wait for the next ring, so the note "the view asks again" was a lie)
scenario('with the link up a read that failed or timed out is asked again without a new ring; a good answer hides the note and the page is quiet', () => {
  const w = world(); w.open();
  w.feed('Link:page', 'Link', { up: true });
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  const reads = () => w.reqs('history').length;
  w.feed('membrane::Doorbell:chat', 'Doorbell', { at: 100 });
  w.tick(0.1); assert.equal(reads(), 2);
  w.fail('history', 'timeout after 10 s');
  assert.equal(w.get('DomNode:chat:pollnote').hidden, false, 'the failure is said');
  w.tick(0.1); assert.equal(reads(), 3, 'asked again without a new ring');
  w.fail('history', 'timeout after 10 s');
  w.tick(0.1); assert.equal(reads(), 4, 'and again while it fails');
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  assert.equal(w.get('DomNode:chat:pollnote').hidden, true, 'a good answer hides the note');
  for (let i = 0; i < 100; i++) w.tick(0.1);
  assert.equal(reads(), 4, 'no extra read after a good answer');
});

// 5c. THE REAL ENGINE PATH: the engine names ONE subscription, the doorbell's `at`, and a value the link feeds rings it (the same counts as 5b, with the hooks instead of a local entity)
scenario('the engine subscribes only the doorbell, and a value fed by the link is one read of the history', () => {
  const w = world(); w.f.set_ns('pAAAAAAAA'); w.open();
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  assert.equal(w.subs.length, 0, 'link not up: nothing subscribed');
  w.feed('Link:page', 'Link', { up: true });
  assert.deepEqual(w.subs, [{ eid: 'membrane::Doorbell:chat', props: ['at'] }], 'the chat view reads one value of the seat\'s and nothing else (never Chat:)');
  const reads = () => w.reqs('history').length;
  for (let i = 0; i < 100; i++) w.tick(0.1);
  assert.equal(reads(), 1, 'pending: no read, no timer');
  w.f.feed_val('membrane::Doorbell:chat', 'at', '100.5', 1, w.t); w.flush();
  w.tick(0.1); assert.equal(reads(), 2, 'a ring is one read');
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));
  for (let i = 0; i < 100; i++) w.tick(0.1);
  assert.equal(reads(), 2, 'quiet');
  w.f.feed_val('membrane::Doorbell:chat', 'at', '101.5', 2, w.t); w.flush();
  w.tick(0.1); assert.equal(reads(), 3);
  assert.equal(w.subs.length, 1, 'no further subscription');
});

// 6. "Load older turns": the button, `before`, the older rows ABOVE the loaded ones
scenario('Load older turns uses before and puts the older turns above', () => {
  const w = world(); w.open();
  w.reply('history', 200, page([MSGS[2], MSGS[3]], true, '1002-3'));
  assert.equal(w.n('older').hidden, false); assert.equal(w.n('older:btn').text, 'Load older turns'); assert.equal(w.n('older:btn').tag, 'button');
  w.write('DomNode:chat:older:btn', 'clicked', 1);
  assert.equal(w.asked('older').url, '/membrane/chat/messages?limit=20&before=1002-3');
  assert.equal(w.n('older:btn').disabled, true, 'one click, one request');
  w.write('DomNode:chat:older:btn', 'clicked', 2);
  assert.equal(w.reqs('older').length, 1);
  w.reply('older', 200, page([MSGS[0], MSGS[1]], false, null));
  assert.equal(w.n('older').hidden, true, 'no older turns left');
  assert.equal(w.n('older:btn').disabled, false);
  // ONE list, no generations: each older row sits above the oldest row that was there (`before`), so the DOM order is oldest first
  assert.equal(w.get('View:chat').gen, undefined, 'no list generation');
  assert.equal(w.get('DomNode:chat:list:1'), null);
  assert.equal(row(w, '1000-1').parent, 'DomNode:chat:list'); assert.equal(row(w, '1000-1').before, 'DomNode:chat:row:1002-3');
  assert.equal(row(w, '1001-2').parent, 'DomNode:chat:list'); assert.equal(row(w, '1001-2').before, 'DomNode:chat:row:1002-3');
  assert.equal(row(w, '1002-3').before, undefined, 'the rows that were there are not moved');
  assert.equal(w.text(`DomNode:chat:row:${'1000-1'}:me`), 'hello');
  assert.notEqual(w.n('list').hidden, true);
  // a failure of the older fetch says so on the button, and it can be tried again
  const v = world(); v.open(); v.reply('history', 200, page([MSGS[3]], true, '1003-4'));
  v.write('DomNode:chat:older:btn', 'clicked', 1); v.fail('older', 'Failed to fetch');
  assert.equal(v.n('older:btn').text, 'Load older turns (the seat did not answer: try again)'); assert.equal(v.n('older:btn').disabled, false);
});

// 7. the legacy constants are facts, with today's values when no fact says otherwise
scenario('the carried-over constants are Boot facts', () => {
  const d = world(); d.open();
  assert.deepEqual([d.get('View:chat').page_size, d.get('View:chat').poll_size, d.get('View:chat').list_ms, d.get('View:chat').active_ms, d.get('View:chat').stick_px, d.get('View:chat').tool_chars],
    [20, 10, 3000, 700, 80, 0]);
  const w = world();
  w.facts({ chat_page_size: 5, chat_poll_size: 2, chat_list_poll_ms: 1000, chat_active_poll_ms: 100, chat_stick_px: 40, chat_tool_chars: 10 });
  w.open();
  assert.equal(w.asked('history').url, '/membrane/chat/messages?limit=5');
  w.reply('history', 200, page([{ ...MSGS[0], tool_calls: [{ name: 'T', input: 'abcdefghijklmnop' }] }]));
  w.tick(1.1); assert.equal(w.asked('history').url, '/membrane/chat/messages?limit=2');
  assert.equal(w.log.filter((e) => e.prop === 'text' && /:tools:t:.*:in$/.test(e.eid)).pop().new, ' abcdefghi…', 'a seat that sets tool_chars shortens');
  assert.equal(w.get('View:chat').tick_ms, 100, 'the host ticks the clock at the active poll');
  assert.equal(d.get('View:chat').tick_ms, 700);
  // the scroll of the log: near the bottom within stick_px (the shell has no scroll write yet: the state is kept, nothing moves it)
  w.write('DomNode:chat:log', 'scroll', { top: 120, height: 500, client: 360 });
  assert.equal(w.get('View:chat').near, true);
  w.write('DomNode:chat:log', 'scroll', { top: 0, height: 500, client: 360 });
  assert.equal(w.get('View:chat').near, false);
});

// 7b. the log is kept at the bottom: a scroll write 'end' after the rows are drawn, unless the person scrolled up (near false)
scenario('stick to the bottom: the pack writes scroll end unless the person scrolled away', () => {
  const w = world(); w.open();
  const ends = () => w.log.filter((e) => e.eid === 'DomNode:chat:log' && e.prop === 'scroll' && e.new === 'end').length;
  w.reply('history', 200, page([MSGS[0]]));
  assert.ok(ends() >= 1, 'the first load puts the log at the bottom');
  w.write('DomNode:chat:log', 'scroll', { top: 0, height: 500, client: 360 });      // the person scrolled up
  const n = ends();
  w.tick(3.1); w.reply('history', 200, page([MSGS[0], MSGS[3]]));
  assert.equal(ends(), n, 'a new row while the person reads up does not move the log');
  w.write('DomNode:chat:log', 'scroll', { top: 140, height: 500, client: 360 });    // back near the bottom
  w.tick(3.1); w.reply('history', 200, page([MSGS[0], MSGS[3], { ...MSGS[2], id: '1004-5' }]));
  assert.ok(ends() > n, 'near the bottom: the log follows');
});

// 7c. a hidden tab pauses the polls (Conn:page.hidden, written by the shell)
scenario('polls pause while the page is hidden', () => {
  const w = world(); w.open();
  w.reply('history', 200, page([MSGS[0]]));
  w.feed('Conn:page', 'Conn', { hidden: true });
  w.tick(10); assert.equal(w.reqs('history').length, 1, 'hidden: no poll, however late');
  w.feed('Conn:page', 'Conn', { hidden: false });
  w.tick(0.1); assert.equal(w.reqs('history').length, 2, 'visible again: the poll that was due goes');
});

// 7c2. a call cannot wedge the view: every call carries a timeout; a poll that fails (or times out: the host's receipt) is said in text, the poll is armed again and the finished turn is read
scenario('a poll that never answers is aborted by its timeout, said in text, and the next poll reads the finished turn', () => {
  const w = world(); w.open();
  assert.equal(w.asked('history').timeout_s, 10, 'the first load has a timeout (10 s tried; the fact chat_poll_timeout_s says otherwise)');
  w.reply('history', 200, page([{ ...MSGS[3] }]));                                      // a queued turn
  assert.match(w.text('DomNode:chat:row:1003-4:ans'), /Waiting for a turn/);
  w.tick(0.8); assert.equal(w.asked('history').timeout_s, 10, 'a poll has it too');
  w.fail('history', 'timeout after 10 s');                                              // the host aborted the hung poll
  assert.match(w.n('pollnote').text, /did not answer the last read of the turns \(timeout after 10 s\)/); assert.equal(w.n('pollnote').hidden, false);
  w.tick(0.8); assert.equal(w.reqs('history').length, 3, 'armed again');
  w.reply('history', 200, page([{ ...MSGS[3], state: 'done', response: 'finished', turn: { state: 'done', started: 1, ended: 2 } }]));
  assert.equal(w.text('DomNode:chat:row:1003-4:ans'), 'finished', 'the turn the seat finished is shown');
  assert.equal(w.n('pollnote').hidden, true, 'the line goes with the good answer');
  const d = world(); d.feed('Boot:seat', 'Boot', { chat_poll_timeout_s: 3 }); d.open(); assert.equal(d.asked('history').timeout_s, 3);
});

// 7d. two identical tool calls are two lines (each call has an id from the history route)
scenario('tool rows are keyed by the call id', () => {
  const w = world(); w.open();
  const call = (id) => ({ id, name: 'Bash', input: 'ls' });
  w.reply('history', 200, page([{ ...MSGS[0], tools: ['Bash', 'Bash'], tool_calls: [call('t:1'), call('t:2')] }]));
  assert.equal(new Set(w.log.filter((e) => e.prop === 'parent' && e.new === 'DomNode:chat:row:1000-1:tools:list').map((e) => e.eid)).size, 2, 'two calls, two lines');
});

// 7b. the history cutover (packs/legacy_cutover.c1f): while the earlier seat's history is imported the answer carries `import`, a plain line; the view shows it, keeps the
// older button (older turns arrive as the import goes on) and drops the line when an answer has none
scenario('the import line is shown while the history is imported and goes away when it is done', () => {
  const LINE = 'Importing your earlier conversations: 340 of 1605. Older turns appear as this proceeds.';
  const w = world(); w.open();
  assert.equal(w.n('import').hidden, true, 'a fresh user sees no line');
  w.reply('history', 200, { ...page([MSGS[2], MSGS[3]], false, null), import: LINE });
  assert.equal(w.n('import').hidden, false); assert.equal(w.n('import').text, LINE); assert.equal(w.n('import').role, 'status');
  // the button stays although the seat has nothing older yet: it asks for what is older than the oldest turn shown
  assert.equal(w.n('older').hidden, false);
  w.write('DomNode:chat:older:btn', 'clicked', 1);
  assert.equal(w.asked('older').url, '/membrane/chat/messages?limit=20&before=1002-3');
  w.reply('older', 200, { ...page([], false, null), import: LINE });
  assert.equal(w.n('older').hidden, false, 'nothing older yet, the import goes on: ask again later');
  w.write('DomNode:chat:older:btn', 'clicked', 2);
  assert.equal(w.asked('older').url, '/membrane/chat/messages?limit=20&before=1002-3', 'the same cursor');
  w.reply('older', 200, { ...page([MSGS[0], MSGS[1]], false, null), import: LINE });
  assert.equal(w.text('DomNode:chat:row:1000-1:me'), 'hello', 'the older turns that arrived are drawn');
  // a poll after the end of the import: no line
  w.tick(3.5);
  w.reply('history', 200, { ...page([MSGS[2], MSGS[3]], false, null), import: null });
  assert.equal(w.n('import').hidden, true, 'the line is gone when the import is done');
  w.write('DomNode:chat:older:btn', 'clicked', 3);
  w.reply('older', 200, page([], false, null));
  assert.equal(w.n('older').hidden, true, 'the import is over and nothing is older: the button goes');
  // an error line (the reason) is shown the same way
  const v = world(); v.open();
  v.reply('history', 200, { ...page([], false, null), import: 'The earlier seat store was not found at /x. Pass the path.' });
  assert.equal(v.n('import').text, 'The earlier seat store was not found at /x. Pass the path.');
});

// 8. the pack on the seat does nothing: no View entity, no request
scenario('no View entity, nothing happens', () => {
  const w = world(); w.tick(100);
  assert.equal(w.get('Fetch:history'), null); assert.equal(w.get('DomNode:chat:root'), null);
});

// STOP: shown only while a turn runs; one click is one POST to the abort route of the running message; the receipt is read; a refusal is said in text
scenario('Stop: shown while a turn runs, one POST, errors as text, gone when idle', () => {
  const w = world(); w.open();
  assert.equal(w.n('stop').tag, 'button'); assert.equal(w.n('stop').type, 'button'); assert.equal(w.n('stop').text, 'Stop'); assert.equal(w.n('stop')['aria-label'], 'Stop the answer', 'a name for a screen reader');
  assert.equal(w.n('stop').hidden, true, 'nothing runs: no Stop');
  w.reply('history', 200, page([MSGS[0], MSGS[1]]));          // 1001-2 is running
  assert.equal(w.n('stop').hidden, false, 'a running turn: Stop');
  w.write('DomNode:chat:stop', 'clicked', 1); w.write('DomNode:chat:stop', 'clicked', 2);
  assert.equal(w.reqs('stop:1001-2').length, 1, 'two clicks, one stop');
  const q = w.asked('stop:1001-2');
  assert.equal(q.url, '/membrane/chat/message/1001-2/abort'); assert.equal(q.method, 'POST');
  assert.equal(w.n('stop').disabled, true); assert.equal(w.n('stop').text, 'Stopping…');
  // the seat refuses: said as text, the button is back (the turn still runs)
  w.reply('stop:1001-2', 500, { error: 'boom' });
  assert.match(w.n('note:bubble').text, /Stop did not reach the seat: boom/); assert.equal(w.n('stop').disabled, false); assert.equal(w.n('stop').text, 'Stop');
  // again: taken; the next read shows the turn ended (an error that keeps the answer so far): Stop goes
  w.write('DomNode:chat:stop', 'clicked', 3);
  w.reply('stop:1001-2', 200, true);
  assert.equal(w.n('note:bubble').text, '', 'a good stop clears the note');
  assert.equal(w.n('input').focused, true, 'after a stop the composer has the focus back');
  w.tick(1000); w.reply('history', 200, page([{ ...MSGS[1], state: 'error', response: 'half an answer\n\n(stopped from the page)', turn: { state: 'error', started: 110, ended: 120 } }]));
  assert.equal(w.n('stop').hidden, true, 'the turn ended: no Stop');
  assert.match(w.text('DomNode:chat:row:1001-2:ans'), /half an answer/); assert.match(w.text('DomNode:chat:row:1001-2:ans'), /\(stopped from the page\)/);
  assert.equal(row(w, '1001-2', ':ans').class, 'bubble seat stopped', 'the stopped turn is neutral, not an error');
});


scenario('tool calls: a clear label, singular for one, collapsible by the keyboard (details/summary), name and a short input', () => {
  const w = world(); w.open();
  w.reply('history', 200, page([{ id: '3000-1', text: 'x', state: 'done', response: 'ok', turn: { state: 'done', started: 1, ended: 2 }, tools: ['Bash'], tool_calls: [{ id: 't1', name: 'Bash', input: 'ls' }] },
    { id: '3001-2', text: 'y', state: 'done', response: 'ok', turn: { state: 'done', started: 1, ended: 2 }, tools: [], tool_calls: Array.from({ length: 12 }, (_, i) => ({ id: 'u' + i, name: 'Read', input: 'f' + i })) }]));
  assert.equal(row(w, '3000-1', ':tools:sum').text, '1 tool call'); assert.equal(row(w, '3001-2', ':tools:sum').text, '12 tool calls');
  assert.equal(row(w, '3001-2', ':tools:sum').tag, 'summary'); assert.equal(row(w, '3001-2', ':tools').tag, 'details');
});
scenario('a turn the person stopped is a neutral note, an error stays an error', () => {
  const w = world(); w.open();
  w.reply('history', 200, page([{ id: '4000-1', text: 'x', state: 'error', response: 'half\n\n(stopped from the page)', turn: { state: 'error', started: 1, ended: 2 }, tools: [], tool_calls: [] },
    { id: '4001-2', text: 'y', state: 'error', response: 'claude failed (rc 3)', turn: { state: 'error', started: 1, ended: 2 }, tools: [], tool_calls: [] }]));
  assert.equal(row(w, '4000-1', ':ans').class, 'bubble seat stopped'); assert.equal(row(w, '4001-2', ':ans').class, 'bubble note');
});
console.log(`chat_view: ok (${n} scenarios)`);
