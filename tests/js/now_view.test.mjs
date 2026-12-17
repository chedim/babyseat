// The seat's Now tab (membrane/apps/barest.c1f/now_view.c1f) in the page's field engine: the STATE, not the history. The current exchange (the person's last message and the
// seat's answer, or every message still waiting), (no older chat is shown: the history is not part of this page), then what the seat is doing, what is moving and what waits for the person.
// The page's other packs are stubs (`dom`, `fetch`, `shell_view`): what is under test is this pack's own writes and its two reads, driven by writing the entities the shell and the Fetch driver write.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const NOW = readFileSync(fileURLToPath(new URL('../../membrane/apps/barest.c1f/now_view.c1f', import.meta.url)), 'utf8');

assert.ok(!/membrama|@NS@/.test(NOW.replace(/--.*$/gm, '')), 'the code names no peer');

const f = new Field();
f.set_pack('dom', "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n");
f.set_pack('fetch', readFileSync(fileURLToPath(new URL('../../membrane/packs/fetch.c1f', import.meta.url)), 'utf8'));
f.set_pack('shell_view', 'PACK shell_view 1\nShell.tick getter: clock\n');
f.set_pack('voice_view', "PACK voice_view 1\nIMPORT dom 1\nJs.kind getter: 'js'\nVoicePage.mic_text getter: 'mic'\nDomNode.clicked on-setter voice-toggle-click:\n  WHEN this.eid in ['DomNode:voice:toggle', 'DomNode:now:mic']:\n    ('Js:GraphLinkVoice').call = {'id': 'voice-' + str(clock), 'method': 'toggle', 'args': []}\n");   // the voice pack owns the classes `Js` and `VoicePage` (Memo's ui voice client); the mic button of the composer only writes to them
f.set_pack('now_view', NOW);
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the now view loads');

const get = (e) => JSON.parse(f.get(e));
// the host's rule (as the page's): a `retire` write removes the entity, and what that changes is drained again
const w = (e, k, v, now = 1000) => {
  f.write(e, k, JSON.stringify(v), now);
  for (;;) {
    const gone = JSON.parse(f.drain()).writes.filter((x) => x.prop === 'retire' && x.new === true);
    for (const x of gone) f.remove(x.eid, now);
    if (!gone.length) return;
  }
};
const post = (e) => { const r = get(e).request; return r && JSON.parse(r.body); };
let rid = 0;
const mcp = (value) => ({ id: 'now-s-' + (rid + 1), status: 'ok', http_status: 200, body: JSON.stringify({ jsonrpc: '2.0', id: ++rid, result: { content: [{ type: 'text', text: JSON.stringify(value) }] } }) });
const mach = (value, id = 'now-m-1') => ({ id, status: 'ok', http_status: 200, body: JSON.stringify(value) });
const chat = (messages, more = false) => ({ id: 'now-c-1', status: 'ok', http_status: 200, body: JSON.stringify({ messages, more }) });
const nodeTexts = (prefix) => {
  const out = [];
  for (let n = 0; n < 80; n++) { const d = get(prefix + n); if (d && d.parent && d.text !== undefined) out.push(d.text); }
  return out;
};
const req = (e) => (get(e) || {}).request;
const screen = () => nodeTexts('DomNode:now:i:').join('\n');

// the shell opens: the tab registers FIRST (before Chat, 10) and draws into its slot when it is shown
f.load('Shell:main', 'Shell', '{}');
w('Shell:main', 'status_ms', 1000);
w('Shell:main', 'open', true);
assert.equal(get('Nav:now').title, 'Now');
assert.ok(get('Nav:now').order < 10, 'Now sits before Chat');
w('Nav:now', 'active', true);
assert.equal(get('DomNode:now:root').parent, 'DomNode:shell:slot:now');
assert.equal(get('Nav:now').filled, true);
// THE PAGE IS ONE SCENE: the conversation box in the middle of it
assert.equal(get('DomNode:now:main').parent, 'DomNode:now:root');
for (const n of ['asks', 'ex', 'form', 'note']) assert.equal(get('DomNode:now:' + n).parent, 'DomNode:now:main', n);
assert.equal(get('Scene:field'), null, 'and the 3D scene is not this tab\'s');

// the tick makes TWO reads: the chat's last messages (the page's own route) and one clifflet that only reads the state
w('Shell:main', 'tick', 100, 100000);
assert.match(get('Fetch:now:chat').request.url, /^\/membrane\/chat\/messages\?limit=\d+$/);
const ask = post('Fetch:now:state');
assert.equal(get('Fetch:now:state').request.url, '/mcp');
assert.equal(ask.params.name, 'run_cliff');
assert.ok(!/entity_write|\.tell\s*=/.test(ask.params.arguments.code), 'the tab only reads');
assert.match(ask.params.arguments.code, /instances\('Vm'\)/, 'what each mind is doing');
assert.match(ask.params.arguments.code, /GoalState:main/, 'what is moving and what waits for the person: the goals peer\'s state');
assert.match(ask.params.arguments.code, /running/, 'a step that runs is moving');
assert.match(ask.params.arguments.code, /stuck/, 'a step that is stuck is asked for too: the tile of its peer shows it');
assert.match(ask.params.arguments.code, /open/, 'a card that is open waits for the person');

// the chat as the seat answers it (Memo's real shape, oldest first): the person's row has no `sent_by` and no `response`; the ANSWER is a row of its own, `sent_by: 'reactor'`, empty `text`
const P = (id, text, extra = {}) => ({ id, text, state: 'done', response: null, sent_by: null, ...extra });
const R = (id, response) => ({ id, text: '', state: 'done', response, sent_by: 'reactor' });
const rows = [
  P('1000000000000-00000001', 'first question'), R('1000000000001.5-r1', 'first answer'),
  P('1000000000100-00000002', 'second question'), R('1000000000101.5-r2', 'second answer'),
  { id: '1000000000150-00000003', text: 'a note from a goal worker', state: 'done', response: '', sent_by: 'seat' },
  P('1000000000200-00000004', 'run the tests'), R('1000000000201.5-r3', 'All 12 tests pass.'),
];
w('Fetch:now:chat', 'request_result', chat(rows), 100001);
let s = screen();
assert.match(s, /run the tests/, 'the last message of the person');
assert.match(s, /All 12 tests pass\./, 'and the answer to it');
assert.ok(!/second answer|second question/.test(s), 'the history is folded away');
assert.ok(!/a note from a goal worker/.test(s), 'a message of a goal worker is not the exchange');
assert.ok(!/first answer/.test(s));
assert.match(s, /Answered/, 'the status of the exchange is said');
assert.ok(!/\d{4}-\d/.test(s), 'no message id on the screen');

w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: 'the heartbeat' }, { id: 'Vm:goals', doing: 'working', woke: '' }], moving: ['Ship it'], stuck: [], done: ['Wrote the plan', 'Fixed the route'], queued: ['Check the system'], cards: ['Which bug first?'] }), 100001);
// what waits for the person is ALWAYS in the panel, first (a flag on a node is not enough for something you must act on)
s = screen();
assert.match(s, /Waiting for you/);
assert.match(s, /Which bug first\?/);
assert.ok(s.indexOf('Waiting for you') < s.indexOf('run the tests'), 'what waits for you comes before the exchange');
assert.equal(get('DomNode:now:input').placeholder, 'Enter your message. Enter sends, Shift+Enter adds a line.');
// THE WORLD (docs/ui-rebuild-plan.md): the tab is one full-page scene. A canvas the page's host draws (ui/scene.js) from the `scene` this pack writes; the conversation is in the middle of it (`avoid`: nothing is drawn under it);
// a vitals strip on top; TIME (what was done, what runs, what waits for the person, what is next, what just happened) as a list in a corner
const M = { nodes: [
  { id: 'Ns:goals', cls: 'Peer', n: 0, parent: null }, { id: 'Ns:membrane', cls: 'Peer', n: 700, parent: null }, { id: 'Ns:react', cls: 'Peer', n: 0, parent: null }, { id: 'Ns:seat', cls: 'Peer', n: 900, parent: null },
  { id: 'Ns:seat/Word', cls: 'Word', n: 396, parent: 'Ns:seat' }, { id: 'Ns:seat/Chat', cls: 'Chat', n: 4, parent: 'Ns:seat' }, { id: 'Ns:seat/Pack', cls: 'Pack', n: 9, parent: 'Ns:seat' }, { id: 'Ns:membrane/Cliff', cls: 'Cliff', n: 43, parent: 'Ns:membrane' }],
  total: 1600 };
w('Fetch:now:machine', 'request_result', mach(M), 100002);
for (const k of ['world', 'bar', 'main', 'time']) assert.equal(get('DomNode:now:' + k).parent, 'DomNode:now:root', k);
assert.equal(get('DomNode:now:world').tag, 'canvas'); assert.equal(get('DomNode:now:world').class, 'nv-world'); assert.equal(get('DomNode:now:world').avoid, 'DomNode:now:main', 'nothing is drawn under the conversation');
assert.equal(get('DomNode:now:time').class, 'nv-rail nv-time'); assert.equal(get('DomNode:now:time:h').text, 'Memo right now', 'no mood known: the old header');
// the VITALS STRIP: one overall state in words and a dot (Fault, else Needs you, else Working, else Idle), what Memo holds, what waits for the person
const bar = (k) => (get('DomNode:now:bar:' + k) || {});
assert.equal(bar('n').text, 'Memo');
assert.equal(bar('t').text, 'Needs you', 'a card waits for the person (and nothing is stuck)'); assert.match(get('DomNode:now:bar').class, /wait/);
assert.equal(bar('e').text, '1600 entities'); assert.equal(bar('w').text, '1 waiting for you');
// THE SCENE: the peers in the order of what each is for (the thinking first), in plain words, with how many entities each holds; no entity id
const sc = () => get('DomNode:now:world').scene;
const pe = (id) => sc().peers.find((p) => p.id === id);
assert.deepEqual(sc().peers.map((p) => p.id), ['react', 'goals', 'seat', 'membrane'], 'by role, not by name');
assert.deepEqual(['goals', 'react', 'membrane', 'seat'].map((n) => pe(n).title), ['Goals', 'Thinking', 'Common graph', 'Memory']);
assert.equal(pe('seat').n, 900); assert.equal(pe('react').n, 0);
assert.deepEqual([pe('goals').bad, pe('seat').bad], [false, false]); assert.equal(pe('goals').sub, '');
w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: 'the heartbeat' }, { id: 'Vm:goals', doing: 'working', woke: '' }], moving: ['Ship it'], stuck: ['Improve the memory', 'Check the system'], done: [], queued: [], cards: [] }), 100010);
assert.equal(pe('goals').bad, true, 'a stuck step marks the peer that owns it'); assert.equal(pe('goals').sub, '2 stuck', 'and says how many (never the colour alone)'); assert.equal(pe('react').bad, false, 'only that peer');
assert.equal(bar('t').text, 'Fault: 2 stuck', 'the strip says the worst thing first'); assert.equal(sc().busy, false, 'background goal work and a stuck step are not Memo answering: the scene is calm'); assert.match(get('DomNode:now:bar').class, /bad/);
assert.equal(bar('w').text, 'Nothing waiting for you');
w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: 'the heartbeat' }, { id: 'Vm:goals', doing: 'working', woke: '' }], moving: ['Ship it'], stuck: [], done: ['Wrote the plan', 'Fixed the route'], queued: ['Check the system'], cards: [] }), 100011);
assert.equal(pe('goals').bad, false); assert.equal(bar('t').text, 'Working'); assert.match(get('DomNode:now:bar').class, /busy/); assert.equal(sc().busy, false, 'the strip says Working for a goal step, but the scene turns only for Memo\'s own turn');
w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: '' }], moving: [], stuck: [], done: [], queued: [], cards: [] }), 100012);
assert.equal(bar('t').text, 'Idle'); assert.match(get('DomNode:now:bar').class, /ok/); assert.equal(sc().busy, false, 'and breathes when it is idle');
w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'calling qwen4', woke: '' }, { id: 'Vm:goals', doing: 'working', woke: '' }], moving: ['Ship it'], stuck: ['Improve the memory'], done: [], queued: [], cards: [] }), 100013);
assert.equal(sc().busy, true, 'Memo answering (the thinking peer is in a turn): the scene turns and follows, even with a stuck step and background work');
w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: '' }, { id: 'Vm:goals', doing: 'working', woke: '' }], moving: ['Ship it'], stuck: ['Improve the memory'], done: [], queued: [], cards: [] }), 100014);
assert.equal(sc().busy, false, 'the answer is done: it stops turning at once although goals still work in the background');
w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: 'the heartbeat' }, { id: 'Vm:goals', doing: 'working', woke: '' }], moving: ['Ship it'], stuck: [], done: ['Wrote the plan', 'Fixed the route'], queued: ['Check the system'], cards: ['Which bug first?'] }), 100013);
// THE FLAGS: a peer with a problem has a small red flag (the scene says how many issues it reported); a click on the flag REPLACES the chat panel with that peer's own panel: what it says is wrong and what you can do about it,
// closeable. The words and the actions come from the peer (`Issue` entities it writes: title, text, actions = buttons that each write a property or answer a decision card); the page only draws them and makes the one call a button names.
{
  const ISSUE = { id: 'Issue:goals:slow', peer: 'goals', title: 'The memory step keeps failing', text: 'It ran twice and timed out.', actions: [
    { label: 'Try again', write: { spec: 'goals::Task:default:memory', prop: 'retry', value: true } },
    { label: 'Skip it for today', decide: { card: 'Decision:skip-memory', value: 'skip' } }] };
  w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: '' }, { id: 'Vm:goals', doing: 'idle', woke: '' }], moving: [], stuck: ['Improve the memory', 'Check the system'], done: [], queued: [], cards: [], issues: [ISSUE] }), 100050);
  assert.equal(pe('goals').issues, 1, 'the scene knows the peer reported an issue'); assert.equal(pe('react').issues, 0); assert.equal(pe('goals').bad, true);
  assert.equal(get('DomNode:now:issue').hidden, true, 'no flag clicked: no panel'); assert.equal(get('DomNode:now:main').hidden, false);
  w('DomNode:now:world', 'flagged', { id: 'goals', time: 1 }, 100051);
  assert.equal(get('DomNode:now:issue').hidden, false, 'a click on the flag opens the peer\'s panel'); assert.equal(get('DomNode:now:main').hidden, true, 'in place of the chat panel');
  assert.equal(get('DomNode:now:world').avoid, 'DomNode:now:issue', 'the scene keeps clear of the panel that is showing');
  const pan = () => Array.from({ length: 30 }, (_, i) => get('DomNode:now:p:' + i)).filter((x) => x && x.parent).map((x) => [x.class, x.text, x.tag]);
  assert.match(get('DomNode:now:issue:head').text, /Goals/); assert.equal(get('DomNode:now:issue:close')['aria-label'], 'Close'); assert.equal(get('DomNode:now:issue').role, 'dialog');
  const rows = pan();
  assert.ok(rows.some((r) => r[1] === 'Improve the memory'), 'the stuck steps the peer owns are listed'); assert.ok(rows.some((r) => r[1] === 'The memory step keeps failing' && /nv-it/.test(r[0])), 'the issue\'s title');
  assert.ok(rows.some((r) => r[1] === 'It ran twice and timed out.'), 'its text'); assert.deepEqual(rows.filter((r) => /nv-ia/.test(r[0])).map((r) => [r[1], r[2]]), [['Try again', 'button'], ['Skip it for today', 'button']], 'one button per action');
  assert.ok(!rows.some((r) => /Issue:|Decision:|goals::/.test(String(r[1]))), 'no entity id on the screen');
  const btn = (label) => { for (let i = 0; i < 30; i++) { const d = get('DomNode:now:p:' + i); if (d && d.parent && d.text === label) return 'DomNode:now:p:' + i; } };
  // a button that WRITES: one POST /mcp entity_write of what the peer named
  w(btn('Try again'), 'clicked', 1, 100052);
  const a1 = req('Fetch:now:act'); assert.equal(a1.url, '/mcp'); assert.equal(a1.method, 'POST');
  const b1 = JSON.parse(a1.body); assert.equal(b1.params.name, 'entity_write'); assert.deepEqual(b1.params.arguments, { spec: 'goals::Task:default:memory', prop: 'retry', value: true });
  w('Fetch:now:act', 'request_result', { id: a1.id, status: 'ok', http_status: 200, body: JSON.stringify({ jsonrpc: '2.0', id: 1, result: { content: [{ type: 'text', text: 'wrote goals::Task:default:memory.retry' }], isError: false } }) }, 100053);
  assert.match(get('DomNode:now:issue:note').text, /Try again.*done|done.*Try again/i, 'the result is said in words');
  // a button that ANSWERS a decision card: POST the door's answer route
  w(btn('Skip it for today'), 'clicked', 1, 100054);
  const a2 = req('Fetch:now:act'); assert.equal(a2.url, '/membrane/decision/answer'); assert.deepEqual(JSON.parse(a2.body), { card: 'Decision:skip-memory', value: 'skip' });
  w('Fetch:now:act', 'request_result', { id: a2.id, status: 'ok', http_status: 403, body: JSON.stringify({ error: { message: 'only the person decides' } }) }, 100055);
  assert.match(get('DomNode:now:issue:note').text, /did not work.*only the person decides/, 'a refusal is said, with the seat\'s reason');
  // close
  w('DomNode:now:issue:close', 'clicked', 1, 100056);
  assert.equal(get('DomNode:now:issue').hidden, true); assert.equal(get('DomNode:now:main').hidden, false, 'the chat panel is back'); assert.equal(get('DomNode:now:world').avoid, 'DomNode:now:main');
  // a peer that reported nothing: the panel says so, and still lists what is stuck
  w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: '' }, { id: 'Vm:goals', doing: 'idle', woke: '' }], moving: [], stuck: ['Improve the memory'], done: [], queued: [], cards: [], issues: [] }), 100057);
  w('DomNode:now:world', 'flagged', { id: 'goals', time: 2 }, 100058);
  assert.ok(pan().some((r) => /nothing more|did not say/i.test(String(r[1]))), 'no issue from the peer: it is said, not guessed');
  w('DomNode:now:world', 'flagged', { id: 'goals', time: 3 }, 100059); assert.equal(get('DomNode:now:issue').hidden, true, 'the same flag again closes it');
  // CLICK OUT: a click anywhere on the scene outside the panel (empty space, or a peer) closes the panel that replaced the chat
  w('DomNode:now:world', 'flagged', { id: 'goals', time: 4 }, 100062); assert.equal(get('DomNode:now:issue').hidden, false);
  w('DomNode:now:world', 'picked', { id: null, time: 5 }, 100063); assert.equal(get('DomNode:now:issue').hidden, true, 'a click on empty space closes it'); assert.equal(get('DomNode:now:main').hidden, false, 'the chat is back');
  w('DomNode:now:world', 'flagged', { id: 'goals', time: 6 }, 100064); w('DomNode:now:world', 'picked', { id: 'react', time: 7 }, 100065); assert.equal(get('DomNode:now:issue').hidden, true, 'a click on a peer outside the panel closes it too');
  w('DomNode:now:world', 'picked', { id: null, time: 8 }, 100066); assert.equal(get('DomNode:now:main').hidden, false, 'a click with nothing open changes nothing');
  w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: 'the heartbeat' }, { id: 'Vm:goals', doing: 'working', woke: '' }], moving: ['Ship it'], stuck: [], done: ['Wrote the plan', 'Fixed the route'], queued: ['Check the system'], cards: ['Which bug first?'] }), 100061);
}

// the TIME list: what was done (the newest nearest the line), the line, what runs now, what waits for the person, what is next
const ev = () => Array.from({ length: 24 }, (_, i) => get('DomNode:now:e:' + i)).filter((x) => x && x.parent).map((x) => [x.class.replace('nv-ev ', ''), x.text]);
assert.deepEqual(ev(), [['done', 'Wrote the plan'], ['done', 'Fixed the route'], ['line', 'Now'], ['run', 'Ship it'], ['ask', 'Which bug first?'], ['next', 'Check the system']], 'past, the line, what runs, what needs you, what is next');
assert.equal(get('DomNode:now:e:0').parent, 'DomNode:now:time');
// the EDGES: how much two peers talk (the getters of the window read across: both directions added), and the PULSES: a pair whose reads changed since the last answer, a pair a write travelled (a flip a / b plays it again)
assert.match(get('Fetch:now:reads').request.url, /^\/ui\/fieldvm\/active\?m=\d+$/, 'asked of the same route the graph used, on the same tick');
assert.deepEqual(sc().edges, [], 'nothing read yet');
w('Fetch:now:reads', 'request_result', mach({ nodes: [], getters: [{ id: 'Chat:1', to: ['react::X:1', 'react::X:2', 'Pack:a'] }, { id: 'react::Y:1', to: ['Pack:b', 'react::Y:2'] }] }, 'now-r-1'), 100014);
assert.deepEqual(sc().edges, [{ a: 'react', b: 'seat', w: 3 }], 'the seat reads two entities of the thinking peer and the thinking peer one of the seat\'s; what a peer reads of itself is not an edge');
assert.deepEqual(sc().pulses, [], 'the first answer is only the baseline');
w('Fetch:now:reads', 'request_result', mach({ nodes: [], getters: [{ id: 'Chat:1', to: ['react::X:1', 'react::X:2', 'react::X:3', 'Pack:a'] }, { id: 'react::Y:1', to: ['Pack:b', 'react::Y:2'] }] }, 'now-r-2'), 100016);
assert.deepEqual(sc().pulses, [{ k: 'seat>react#r', f: 'a', a: 'seat', b: 'react' }], 'a pair whose reads changed pulses once');
w('Fetch:now:reads', 'request_result', mach({ nodes: [], getters: [{ id: 'Chat:1', to: ['react::X:1', 'react::X:2', 'react::X:3', 'react::X:4', 'Pack:a'] }, { id: 'react::Y:1', to: ['Pack:b', 'react::Y:2'] }] }, 'now-r-3'), 100017);
assert.equal(sc().pulses[0].f, 'b', 'and the next change flips it');
// the scene covers the page, so the way to the other pages is in the strip: a button for each registered page (not this one), in their order; a click opens it
f.load('Nav:log', 'Nav', '{}'); w('Nav:log', 'title', 'Log');
assert.equal(get('DomNode:now:bar:go:log').text, 'Log'); assert.equal(get('DomNode:now:bar:go:log').parent, 'DomNode:now:bar'); assert.equal(get('DomNode:now:bar:go:now'), null, 'not a button to the page it is on');
w('Shell:main', 'view', 'now', 110003);
w('DomNode:now:bar:go:log', 'clicked', 1, 110004); assert.equal(get('Shell:main').view, 'log');
// NO LIMIT ON PEERS: twelve and the reactor; a peer nobody has described is shown by its own name after the described ones
const many = { nodes: Array.from({ length: 12 }, (_, i) => ({ id: 'Ns:p' + String(i).padStart(2, '0'), cls: 'Peer', n: i + 1, parent: null })).concat([{ id: 'Ns:react', cls: 'Peer', n: 0, parent: null }]), total: 12 };
w('Fetch:now:machine', 'request_result', mach(many, 'now-t-9'), 130000);
assert.equal(sc().peers.length, 13); assert.equal(sc().peers[0].id, 'react', 'the described peer first'); assert.equal(sc().peers[1].id, 'p00'); assert.equal(sc().peers[12].id, 'p11');
assert.equal(pe('p03').title, 'p03', 'a peer nobody has described has its own name');
w('Fetch:now:machine', 'request_result', mach(M, 'now-t-10'), 130001);
assert.equal(sc().peers.length, 4, 'and the peers that left are gone');
// THE CHAT IS THE PAGE'S NODE: "This page" is not drawn as a peer with a label; the scene is told the chat in the middle is that node (`hub`), and the wires of the pairs that involve it are sent
{
  const withPage = { ...M, nodes: M.nodes.concat([{ id: 'Ns:page', cls: 'Peer', n: 0, parent: null }]) };
  w('Fetch:now:machine', 'request_result', mach(withPage, 'now-t-13'), 130004);
  assert.ok(!sc().peers.some((p) => p.id === 'page'), 'the page is not one of the drawn peers');
  assert.equal(sc().hub, 'page', 'the scene is told the page is the chat in the middle');
  w('Fetch:now:machine', 'request_result', mach(M, 'now-t-14'), 130005);
}
// FAKE PEERS are not drawn: a namespace nobody has described that holds nothing (a writer's generic name) is not a peer; one with entities, or one that is described, is
{
  const ids = () => sc().peers.map((p) => p.id);
  w('Fetch:now:machine', 'request_result', mach({ ...M, nodes: M.nodes.concat([{ id: 'Ns:page', cls: 'Peer', n: 0, parent: null }, { id: 'Ns:peer', cls: 'Peer', n: 0, parent: null }, { id: 'Ns:ghost', cls: 'Peer', n: 0, parent: null }, { id: 'Ns:stray', cls: 'Peer', n: 5, parent: null }]) }, 'now-t-11'), 130002);
  assert.ok(!ids().includes('peer') && !ids().includes('ghost'), 'an undescribed namespace with nothing in it is not a peer: ' + ids());
  assert.ok(!ids().includes('page'), 'the page is the chat in the middle, not a drawn peer');
  assert.ok(ids().includes('stray'), 'an undescribed one that holds entities is shown by its name');
  assert.ok(ids().includes('goals') && ids().includes('react'), 'a described peer is shown even with no entities of its own');
  // a peer the seat reaches but that holds no entity the machine route lists (the agent peer, until an agent starts) is drawn from its link: the state read carries `Vm:<ns>` with its link
  const keepState = get('NowView:main').st;
  w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: '', link: 'up' }], links: [{ id: 'Vm:react', link: 'up' }, { id: 'Vm:agent', link: 'up' }], moving: [], stuck: [], done: [], queued: [], cards: [] }), 130002);
  assert.ok(ids().includes('agent') && sc().peers.find((p) => p.id === 'agent').title === 'Agents', 'the agent peer has a plain title, shown with nothing of its own yet: ' + ids());
  assert.equal(sc().peers.find((p) => p.id === 'agent').down, false, 'its link is up');
  w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'idle', woke: '', link: 'up' }], links: [{ id: 'Vm:react', link: 'up' }, { id: 'Vm:agent', link: 'gone' }], moving: [], stuck: [], done: [], queued: [], cards: [] }), 130002.5);
  assert.equal(sc().peers.find((p) => p.id === 'agent').down, true, 'a link that is gone greys it out');
  w('Fetch:now:machine', 'request_result', mach(M, 'now-t-12'), 130003);
}
// the WRITES: a pair a write travelled pulses (the writer -> the peer the entity is in); the first call only learns where the journal is
w('Fetch:now:writes', 'request_result', mach({ head: '5', rows: [] }, 'now-w-1'), 120000);
assert.deepEqual(sc().pulses.filter((u) => u.k.endsWith('#w')), [], 'no pulse yet');
w('Fetch:now:writes', 'request_result', mach({ head: '9', rows: [{ k: '9', writer: 'link:react', eid: 'Pack:Memo.core', prop: 'n', ts: 1 }, { k: '8', writer: 'link:react', eid: 'membrane::Chat:x', prop: 'n', ts: 1 }] }, 'now-w-2'), 120001);
const wp = () => sc().pulses.filter((u) => u.k.endsWith('#w')).map((u) => [u.k, u.f, u.a, u.b]).sort();
assert.deepEqual(wp(), [['react>membrane#w', 'a', 'react', 'membrane'], ['react>seat#w', 'a', 'react', 'seat']]);
w('Fetch:now:writes', 'request_result', mach({ head: '10', rows: [{ k: '10', writer: 'link:react', eid: 'Pack:Memo.core', prop: 'n', ts: 1 }] }, 'now-w-3'), 120002);
assert.deepEqual(wp().map((x) => x.slice(0, 2)), [['react>membrane#w', 'a'], ['react>seat#w', 'b']], 'the next write to the same pair flips it');
assert.ok(sc().edges.some((e) => e.a === 'membrane' && e.b === 'react'), 'a pair only a write joined is an edge too');
// HOW MANY, AND ITS OWN: a pair that wrote three times says 3 (the scene sends that many streaks), and a peer writing its OWN entities pulses on itself (its cloud glows)
w('Fetch:now:writes', 'request_result', mach({ head: '15', rows: [
  { k: '15', writer: 'link:petri', eid: 'Pack:x', prop: 'n', ts: 1 }, { k: '14', writer: 'link:petri', eid: 'Pack:y', prop: 'n', ts: 1 }, { k: '13', writer: 'link:petri', eid: 'Pack:z', prop: 'n', ts: 1 },
  { k: '12', writer: 'link:goals', eid: 'goals::Task:g:a', prop: 'status', ts: 1 }, { k: '11', writer: 'link:goals', eid: 'goals::Task:g:b', prop: 'status', ts: 1 }] }, 'now-w-4'), 120003);
const wn = () => Object.fromEntries(sc().pulses.filter((u) => u.k.endsWith('#w')).map((u) => [u.k, u.n]));
assert.equal(wn()['petri>seat#w'], 3, 'three writes of one pair: n 3'); assert.equal(wn()['goals>goals#w'], 2, 'a peer writing its own entities pulses on itself, with its count');
// JUST HAPPENED: what the writes said, in words (who wrote how many entities into which peer), the newest first, under what is next in TIME; the head line only when there is something
const tail = () => ev().filter((e) => e[0] === 'hd' || e[0] === 'feed');
assert.deepEqual(tail().slice(0, 1), [['hd', 'Just happened']]);
assert.ok(tail().some((e) => e[1] === 'Thinking wrote 1 entity in Memory') && tail().some((e) => e[1] === 'Thinking wrote 1 entity in Common graph'), JSON.stringify(tail()));
const all = sc().peers.map((p) => [p.title, p.sub].join(' ')).join(' ') + ' ' + ev().map((e) => e[1]).join(' ') + ' ' + ['t', 'e', 'w', 'n'].map((k) => bar(k).text).join(' ');
assert.ok(!/Vm:|Task:|Decision:|Pack:|Chat:1/.test(all), 'no entity id of the machinery on the screen');

// messages in a row from the SAME sender are ONE message: three unanswered messages of the person are one bubble (the old pair is folded), with one status (the latest row's)
w('Shell:main', 'tick', 200, 200000);
w('Fetch:now:chat', 'request_result', chat([...rows,
  P('1000000000300-00000005', 'now fix the bug', { state: 'running' }),
  P('1000000000310-00000006', 'and then deploy', { state: 'queued' }),
  P('1000000000320-00000007', 'and tell me')]), 200001);
const bubbles = () => nodeTexts('DomNode:now:i:');
s = screen();
assert.ok(bubbles().includes('now fix the bug\nand then deploy\nand tell me'), 'one message, the texts in order: ' + JSON.stringify(bubbles()));
assert.ok(!/All 12 tests pass\./.test(s), 'the old answer is folded once something is waiting');
assert.equal((s.match(/No reply yet|Working|Queued/g) || []).length, 1, 'one status for the one message');
assert.match(s, /No reply yet/, 'the latest row is held as done with no answer after it, the reactor idle');
// the reactor is busy: the same message is being worked on
w('Shell:main', 'tick', 250, 250000);
w('Fetch:now:state', 'request_result', mcp({ minds: [{ id: 'Vm:react', doing: 'thinking', woke: '' }], moving: [], cards: [] }), 250002);
assert.ok(!/No reply yet/.test(screen()), 'a busy reactor means the message is being worked on');
assert.equal((screen().match(/Working/g) || []).length, 1);
// WORKING FOR HOW LONG: the status counts from the FIRST message nobody has answered (its id starts with the moment it was sent, in ms); a message with no such time just says Working
w('Shell:main', 'tick', 130, 130000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('100000-00000009', 'first', { state: 'running' }), P('120000-00000010', 'second', { state: 'running' })]), 130001);
assert.match(screen(), /Working for 30 s/, 'counted from the first unanswered message: ' + screen());
w('Shell:main', 'tick', 400, 400000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('100000-00000009', 'first', { state: 'running' }), P('120000-00000010', 'second', { state: 'running' })]), 400001);
assert.match(screen(), /Working for 5 min 0 s/, 'minutes and seconds');
w('Shell:main', 'tick', 3900, 3900000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('100000-00000009', 'first', { state: 'running' })]), 3900001);
assert.match(screen(), /Working for 1 h 3 min/, 'hours and minutes');
w('Shell:main', 'tick', 200, 200000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('1000000000300-00000005', 'later than now', { state: 'running' })]), 200002);
assert.ok(/Working/.test(screen()) && !/Working for/.test(screen()), 'a time in the future (a clock that is off) is not shown');
// the latest row of the group decides: a row just sent (queued) is Queued
w('Shell:main', 'tick', 255, 255000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('1000000000300-00000005', 'one'), P('1000000000310-00000006', 'two', { state: 'queued' })]), 255001);
assert.ok(bubbles().includes('one\ntwo'));
assert.match(screen(), /Queued/);

// the answer arrives as a row of its own: the exchange is the last message and the answer to it
w('Shell:main', 'tick', 260, 260000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('1000000000300-00000005', 'now fix the bug'), R('1000000000301.5-r4', 'Fixed it.')]), 260001);
s = screen();
assert.match(s, /now fix the bug/);
assert.match(s, /Fixed it\./, 'the answer row is shown under its message');
assert.match(s, /Answered/);
assert.ok(!/No reply yet|Working/.test(s));

// two messages of the person before one answer: ONE message, then the answer; two answer rows in a row: ONE reply
w('Shell:main', 'tick', 280, 280000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('1000000000500-00000009', 'first part'), P('1000000000510-0000000a', 'second part'), R('1000000000511.5-r6', 'Answer one.'), R('1000000000512.5-r7', 'Answer two.')]), 280001);
assert.ok(bubbles().includes('first part\nsecond part'), 'the person\'s two messages are one: ' + JSON.stringify(bubbles()));
assert.ok(bubbles().includes('Answer one.\nAnswer two.'), 'the two answer rows are one reply: ' + JSON.stringify(bubbles()));
assert.match(screen(), /Answered/);
// an answer between two messages ends the group: only the LAST group is the exchange
w('Shell:main', 'tick', 290, 290000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('1000000000600-0000000b', 'old a'), R('1000000000601.5-r8', 'old reply'), P('1000000000610-0000000c', 'new a'), P('1000000000620-0000000d', 'new b'), R('1000000000621.5-r9', 'new reply')]), 290001);
assert.ok(bubbles().includes('new a\nnew b') && !bubbles().some((t) => /old a/.test(t)), 'an answer in between ends the group: ' + JSON.stringify(bubbles()));

// an empty reply says so, in words (it used to look like silence)
w('Shell:main', 'tick', 300, 300000);
w('Fetch:now:chat', 'request_result', chat([...rows, P('1000000000400-00000008', 'say hi'), R('1000000000401.5-r5', '')]), 300001);
s = screen();
assert.match(s, /say hi/);
assert.match(s, /finished with no reply/);
assert.ok(!/Answered/.test(s));


// THE TAB IS THE WHOLE INTERFACE: the person writes here too (the chat route, one POST at a time), so there is no jumping to the chat
assert.equal(get('DomNode:now:input').tag, 'textarea');
assert.equal(get('DomNode:now:form').tag, 'form');
// THE COMPOSER: the send button and a microphone button sit INSIDE the box (one row, the same height); the microphone only exists once a voice client has reported in, shows its state in words and by pressed-ness, and toggles the same way the voice bar does
assert.equal(get('DomNode:now:send').parent, 'DomNode:now:box', 'send is inside the input box'); assert.equal(get('DomNode:now:input').parent, 'DomNode:now:box');
assert.equal(get('DomNode:now:box').parent, 'DomNode:now:form'); assert.equal(get('DomNode:now:mic').parent, 'DomNode:now:box', 'the microphone is next to send, inside the box');
assert.equal(get('DomNode:now:send')['aria-label'], 'Send'); assert.equal(get('DomNode:now:mic').type, 'button', 'the microphone never submits');
assert.equal(get('DomNode:now:mic').hidden, true, 'no voice client, no microphone button');
f.load('VoicePage:main', 'VoicePage', '{}'); w('VoicePage:main', 'running', false, 321000);
assert.equal(get('DomNode:now:mic').hidden, false, 'a voice client reported in'); assert.equal(get('DomNode:now:mic')['aria-pressed'], 'false'); assert.equal(get('DomNode:now:mic')['aria-label'], 'Start voice');
const sent0 = JSON.stringify(get('Fetch:now:send') && get('Fetch:now:send').request);
w('DomNode:now:mic', 'clicked', 1, 321100);
assert.equal(get('Js:GraphLinkVoice').call.method, 'toggle', 'a click on the mic is taken by the voice pack, which asks the page voice client to toggle'); assert.deepEqual(get('Js:GraphLinkVoice').call.args, []);
assert.equal(JSON.stringify(get('Fetch:now:send') && get('Fetch:now:send').request), sent0, 'and sends nothing');
w('VoicePage:main', 'running', true, 321200);
assert.equal(get('DomNode:now:mic')['aria-pressed'], 'true'); assert.equal(get('DomNode:now:mic')['aria-label'], 'Stop voice'); assert.match(get('DomNode:now:mic').class, /\bon\b/);
w('VoicePage:main', 'running', false, 321300);
const enter = { key: 'Enter', shift: false, composing: false };
w('DomNode:now:input', 'value', '   ');
w('DomNode:now:input', 'key', enter, 320000);
assert.equal(req('Fetch:now:send'), undefined, 'an empty box sends nothing');
w('DomNode:now:input', 'value', 'ship it today');
w('DomNode:now:input', 'key', { key: 'Enter', shift: true, composing: false }, 320001);
assert.equal(req('Fetch:now:send'), undefined, 'Shift+Enter adds a line, it does not send');
w('DomNode:now:input', 'key', { key: 'Enter', shift: false, composing: true }, 320002);
assert.equal(req('Fetch:now:send'), undefined, 'an Enter that ends an IME composition does not send');
w('DomNode:now:input', 'key', enter, 320003);
assert.equal(get('Fetch:now:send').request.url, '/membrane/chat/message');
assert.equal(get('Fetch:now:send').request.method, 'POST');
assert.equal(post('Fetch:now:send').text, 'ship it today');
assert.equal(get('DomNode:now:input').disabled, true, 'the box is locked while the POST is out');
const sid = get('Fetch:now:send').request.id;
w('DomNode:now:input', 'key', enter, 320004);
assert.equal(get('Fetch:now:send').request.id, sid, 'a second Enter while sending does nothing');
w('Fetch:now:send', 'request_result', { id: sid, status: 'ok', http_status: 200, body: JSON.stringify({ id: '2000-9' }) }, 320005);
assert.equal(get('NowComposer:main').draft, '', 'the box is emptied');
assert.equal(get('DomNode:now:input').value, '');
assert.equal(get('DomNode:now:input').disabled, false);
s = screen();
assert.match(s, /ship it today/, 'the sent message is the current exchange at once');
assert.match(s, /Queued/);
// a send the seat refuses is said in text, and the draft stays
w('DomNode:now:input', 'value', 'second try');
w('DomNode:now:input', 'key', enter, 330000);
w('Fetch:now:send', 'request_result', { id: get('Fetch:now:send').request.id, status: 'ok', http_status: 500, body: 'down' }, 330001);
assert.match(get('DomNode:now:note').text, /did not reach the seat/);
assert.equal(get('NowComposer:main').draft, 'second try', 'the draft stays');

// a failed read is said in the tab, and the last screen stays
w('Fetch:now:chat', 'request_result', { id: 'now-c-x', status: 'ok', http_status: 500, body: 'broken' }, 400001);
assert.match(get('DomNode:now:note').text, /did not answer/);
assert.match(screen(), /ship it today/, 'the screen stays');

// a view that is not in front asks for nothing
// MOOD: the seat's mood (the dials and a phrase, from the field) reaches the scene, and the time rail's header says how Memo feels in words; no mood (an older seat) leaves both as they were
{
  const base = { minds: [{ id: 'Vm:react', doing: 'idle', woke: '' }], moving: [], stuck: [], done: [], queued: [], cards: [], issues: [] };
  w('Fetch:now:state', 'request_result', mcp(base), 100500);
  assert.equal(sc().mood, null, 'no mood sent: the scene has none');
  assert.equal(get('DomNode:now:time:h').text, 'Memo right now');
  w('Fetch:now:state', 'request_result', mcp({ ...base, mood: { bright: 0.8, pace: 0.8, wires: 0.7, tint: 0.15 }, mood_phrase: 'calm and playful' }), 100600);
  assert.deepEqual(sc().mood, { bright: 0.8, pace: 0.8, wires: 0.7, tint: 0.15 }, 'the dials go to the scene');
  assert.equal(get('DomNode:now:time:h').text, 'Memo feels calm and playful', 'the mood is said in words, never by colour alone');
}
// A PEER THAT IS NOT CONNECTED reaches the scene as down (it is greyed out there); one that is up, or one that says nothing about its link (an older seat), is not
{
  const base = { moving: [], stuck: [], done: [], queued: [], cards: [], issues: [] };
  w('Fetch:now:state', 'request_result', mcp({ ...base, minds: [{ id: 'Vm:react', doing: 'idle', woke: '', link: 'up' }, { id: 'Vm:goals', doing: 'idle', woke: '', link: 'down' }, { id: 'Vm:os', doing: 'idle', woke: '' }] }), 100700);
  const downs = Object.fromEntries(sc().peers.map((p) => [p.id, p.down]));
  if ('goals' in downs) assert.equal(downs.goals, true, 'a peer whose link is down is down');
  assert.ok(!downs.react, 'a peer whose link is up is not down');
  assert.ok(!downs.os, 'a peer that says nothing about its link is not down');
}
// THE LONG ANSWER: it scrolls inside its own area and the composer stays whole under it (a tall answer ran under the input box)
{
  const css = fs.readFileSync(new URL('../../membrane/apps/barest.c1f/ui/app.css', import.meta.url), 'utf8');
  const rule = (sel) => { const re = new RegExp('(?:^|\\n)' + sel.replace(/[.]/g, '\\.') + ' \\{([^}]*)\\}', 'g'); const all = [...css.matchAll(re)].map((m) => m[1]); assert.ok(all.length, sel + ' has a rule'); return all.join(' '); };
  assert.match(rule('.nv-exchange'), /overflow-y:\s*auto/, 'the answer scrolls in its own area');
  assert.match(rule('.nv-exchange'), /flex:\s*1 1 auto/, 'and takes the room that is left');
  assert.match(rule('.nv-composer'), /flex:\s*none/, 'the composer never shrinks and is never overlapped');
  assert.match(rule('.nv-main'), /overflow:\s*hidden/, 'the panel itself does not scroll under its own input');
  assert.match(rule('.nv-main'), /max-height:\s*68vh/, 'the panel has a height it never passes');
  assert.ok(css.includes('.nv-exchange::-webkit-scrollbar-thumb') && css.includes('scrollbar-width: thin'), 'the scroll bar of the answer area is drawn, so it is seen');
  const rh = rule('.nv-rh');
  assert.ok(/background:\s*var\(--panel\)/.test(rh) && /backdrop-filter/.test(rh), 'the header over the graph has a backdrop of its own: the labels drawn on the canvas would show through a transparent one and overlap its words');
}
// A LOST REQUEST NEVER STALLS THE PAGE: a poll that was asked and never came back (the seat restarted under an open page) is asked again once it is clearly overdue (30 s, past the request's own 20 s)
w('Nav:now', 'active', true);
const asked = () => ['state', 'chat', 'machine', 'writes', 'reads'].map((k) => (get('Fetch:now:' + k).request || {}).id);
w('Shell:main', 'tick', 5045, 5045000); const a0 = asked();
w('Shell:main', 'tick', 5055, 5055000); const a1 = asked();
assert.deepEqual(a1, a0, 'ten seconds on, the unanswered requests are still waited for: ' + JSON.stringify([a0, a1]));
w('Shell:main', 'tick', 5090, 5090000); const a2 = asked();
a2.forEach((id, i) => assert.notEqual(id, a1[i], 'a request overdue by 30 s is asked again: ' + ['state', 'chat', 'machine', 'writes', 'reads'][i]));
// A POLL THE SEAT ANSWERED WITH AN ERROR says the seat's own words, not "the seat answered 200" (2026-12-17: the clifflet of the state read ran past its time and the person saw only the status)
w('Nav:now', 'active', true);
w('Fetch:now:state', 'request_result', { id: 'now-s-x', status: 'ok', http_status: 200, body: JSON.stringify({ jsonrpc: '2.0', id: 1, result: { isError: true, content: [{ type: 'text', text: 'the block ran past its time (30 s)' }] } }) }, 6000001);
assert.match(get('DomNode:now:note').text, /the seat did not answer the Now tab: the block ran past its time/, 'the seat\'s reason is said: ' + get('DomNode:now:note').text);
assert.ok(!/seat answered 200/.test(get('DomNode:now:note').text), 'never the bare status');
w('Nav:now', 'active', false);
const seq = get('NowView:main').seq;
w('Shell:main', 'tick', 900, 900000);
assert.equal(get('NowView:main').seq, seq);
console.log('now_view: ok');
