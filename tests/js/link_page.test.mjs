// The graph link, slice 1, END TO END (#1143, docs/graph-link.md "Slice 1: built"): a REAL private cliffvm barest seat (the shipped packs + the barest app, own store, own port, no model) and the page in
// headless Chrome over the DevTools protocol. What is asserted (counts and content, never time):
//   1. a page load tells the seat: ONE POST /mcp for `Vm:<ns>.caps` and ONE for `Page:<ns>.report` (no other POST), and the model's own door reads them back: the packs it runs, the DOM tag list, its version;
//   2. an idle page sends ZERO more POSTs (no timer, no heartbeat); the shell's own GET poll is not a write;
//   3. a change of the view, of hidden/visible and of the width class is ONE report each (and the seat reads it);
//   4. two tabs are two roots (`kind:Vm` lists two), each with its own name; the names are `p` + 8 hex digits;
//   5. a deliberately broken pack's load error reaches the seat as text, and that pack is not in `provides`;
//   6. no script error on the page.
// (a page's `run_cliff` is a READ: `b.reads`; `b.posts` are the writes and other POSTs.)
// (the graph link's frames, `POST /ui/link`, are counted apart: `b.link`; `b.posts` is every OTHER POST, so the slice-1 counts below still mean what they said.)
// (SLICE 2 of the graph link has no consumer in the page now: the Settings window was its first one and is gone with its tab; the seat side is `seat-tests/tests/link_slice2_1143.rs`, the glue `tests/js/link_client.test.mjs`.)
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync, rmSync, existsSync, writeFileSync, readFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const bin = process.env.CLIFFVM || path.join(process.env.CLIFFVM_DIST || '', 'bin', 'cliffvm');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
if (!existsSync(bin)) { console.log(`link page: skipped, no cliffvm at ${bin} (build it, or set CLIFFVM)`); process.exit(0); }
if (!existsSync(chrome)) { console.log(`link page: skipped, no Chrome at ${chrome} (set CHROME)`); process.exit(0); }

const packs = readFileSync(path.join(repo, 'membrane/apps/barest.packs'), 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#')).map((n) => `membrane/packs/${n}.c1f`);
let nseat = 0;
function startSeat({ apps = [], facts = [], port: at, dir: reuse } = {}) {
  const port = at || 24000 + Math.floor(Math.random() * 1000) + 7 * nseat++;
  const dir = reuse || mkdtempSync(path.join(tmpdir(), 'link-page-'));
  const args = ['run', ...packs, 'membrane/apps/barest.c1f', ...apps, '--store', path.join(dir, 'field.sqlite3'), '--port', String(port), '--fact', 'minds={"loops":"claude","cortex":"claude","workers":"claude","seat_default":"claude"}', '--fact', 'seat_name=Rosie', ...facts.flatMap((f) => ['--fact', f])];
  const child = spawn(bin, args, { cwd: repo, stdio: 'ignore', env: { ...process.env } });
  return { port, dir, url: `http://127.0.0.1:${port}`, down: () => { child.kill(); }, stop: () => { child.kill(); rmSync(dir, { recursive: true, force: true }); } };
}
async function up(seat) { for (let i = 0; i < 150; i++) { try { if ((await fetch(`${seat.url}/`)).ok) return; } catch {} await sleep(200); } throw new Error('the seat did not come up'); }
const call = async (s, tool, args) => (await (await fetch(`${s.url}/mcp`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } }) })).json()).result.content[0].text;

const dbg = 25000 + Math.floor(Math.random() * 500);
const prof = mkdtempSync(path.join(tmpdir(), 'link-page-prof-'));
const br = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${prof}`, `--remote-debugging-port=${dbg}`, 'about:blank'], { stdio: 'ignore' });
async function tabs() { for (let i = 0; i < 50; i++) { try { return await (await fetch(`http://127.0.0.1:${dbg}/json`)).json(); } catch { await sleep(200); } } throw new Error('no browser'); }
const open = [];
async function tab(url) {
  const t = url ? await (await fetch(`http://127.0.0.1:${dbg}/json/new?${encodeURIComponent('about:blank')}`, { method: 'PUT' })).json() : (await tabs()).find((x) => x.type === 'page');
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener('open', r, { once: true }));
  let id = 0; const waiting = new Map(); const b = { errors: [], posts: [], reads: [], link: [], gets: [] };
  ws.addEventListener('message', (m) => {
    const d = JSON.parse(m.data);
    if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); return; }
    const p = d.params || {};
    if (d.method === 'Runtime.exceptionThrown') b.errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text);
    else if (d.method === 'Network.requestWillBeSent' && p.request.method === 'POST') { const x = { path: new URL(p.request.url).pathname, body: p.request.postData }; if (x.path === '/mcp' && !/"name":"entity_write"/.test(x.body || '')) b.reads.push(x); else (x.path === '/ui/link' ? b.link : b.posts).push(x); }
    else if (d.method === 'Network.requestWillBeSent' && p.request.method === 'GET') b.gets.push(new URL(p.request.url).pathname);
  });
  const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Runtime.enable'); await send('Page.enable'); await send('Network.enable');
  b.send = send;
  b.ev = async (expr) => (await send('Runtime.evaluate', { expression: expr, returnByValue: true })).result?.result?.value;
  b.until = async (expr, what, ms = 20000) => { const t0 = Date.now(); for (;;) { const v = await b.ev(expr); if (v) return v; if (Date.now() - t0 > ms) throw new Error(`timed out waiting for ${what}`); await sleep(100); } };
  b.go = (u) => send('Page.navigate', { url: u });
  // what the page wrote to the seat: [{spec, prop, value}] in order
  b.writes = () => b.posts.filter((p) => p.path === '/mcp').map((p) => { const a = JSON.parse(p.body).params.arguments; return { spec: a.spec, prop: a.prop, value: a.value }; });
  open.push(ws);
  if (url) await b.go(url);
  return b;
}

// the page has ONE view of its own (Now): a second view for the tests that move the screen in front is a stand-in with the shell's contract and nothing else
const otherDir = mkdtempSync(path.join(tmpdir(), 'link-other-')) + '.c1f';
mkdirSync(otherDir);
writeFileSync(path.join(otherDir, 'other_view.c1f'), "PACK other_view 1\nIMPORT dom 1\nIMPORT shell_view 1\nShell.open on-setter other-register:\n  WHEN this.open:\n    ('Nav:other').title = 'Other'\n    ('Nav:other').order = 90\nIdeView.sel on-setter other-sel:\n  WHEN True:\n    this.seen = True\nShell.open on-setter other-ide:\n  WHEN this.open:\n    ('IdeView:main').sel = None\n");
// (`IdeView` is the IDE app's class; this stand-in makes it exist on the barest page, as the app does)
const seat = startSeat({ apps: [otherDir] });
const brokenDir = mkdtempSync(path.join(tmpdir(), 'link-broken-')) + '.c1f';
mkdirSync(brokenDir);
writeFileSync(path.join(brokenDir, 'broken_view.c1f'), 'PACK broken_view 1\nIMPORT dom 1\nBox.x getter: this.y +* (\n');
const seat2 = startSeat({ apps: [brokenDir] });
let code = 0;
try {
  await Promise.all([up(seat), up(seat2)]);
  const a = await tab();
  await a.go(`${seat.url}/`);
  const ns = await a.until(`(window.MEMBRANE_PAGE && window.MEMBRANE_PAGE.get('Link:page') || {}).ns`, 'the page knows its name');
  assert.match(ns, /^p[0-9a-f]{8}$/, 'the page is named by the seat: p + 8 hex digits');
  await a.until(`window.MEMBRANE_PAGE.get('Shell:main').open === true`, 'the shell is open');
  const seen = async (n) => { for (let i = 0; i < 100; i++) { const w = a.writes(); if (w.length >= n) return w; await sleep(100); } return a.writes(); };

  // 1. ONE caps and ONE report, nothing else; the model's door reads them back
  const w = await seen(2); await sleep(700);
  assert.deepEqual(a.writes().map((x) => `${x.spec} ${x.prop}`).sort(), [`Page:${ns} report`, `Vm:${ns} caps`].sort(), 'the load: one caps write and one report write');
  assert.equal(a.posts.length, 2, 'no other POST of any kind');
  const caps = await call(seat, 'run_cliff', { code: "${'" + `Vm:${ns}` + "'}['caps']" });
  for (const must of ['shell_view', 'now_view', 'other_view', 'link_view', 'dom', 'fetch', 'closure', 'reflect', 'listen', 'hash', 'protocol', 'json', 'desktop', 'write-request', 'subscriptions']) assert.ok(caps.includes(must), `caps tell ${must}: ${caps.slice(0, 300)}`);
  const rep = await call(seat, 'run_cliff', { code: "${'" + `Page:${ns}` + "'}['report']" });
  assert.ok(/now/.test(rep) && /cliffvm-/.test(rep) && /shell_view/.test(rep) && /wide/.test(rep), `the report: ${rep.slice(0, 300)}`);
  assert.equal(await call(seat, 'run_cliff', { code: "${'" + `Vm:${ns}` + "'}['state']" }), 'connected');
  const reportOf = (n) => a.writes().filter((x) => x.prop === 'report')[n].value;
  assert.deepEqual(reportOf(0).load_errors, {}, 'nothing failed to load');
  assert.equal(reportOf(0).view, 'now'); assert.equal(reportOf(0).hidden, false);

  // 2. an idle page sends ZERO more (the shell's GET poll runs meanwhile: a read, not a write)
  const gets = await a.ev(`performance.getEntriesByType('resource').filter((r) => r.name.includes('/membrane/chat/messages?limit=1')).length`);
  await sleep(4500);
  assert.ok((await a.ev(`performance.getEntriesByType('resource').filter((r) => r.name.includes('/membrane/chat/messages?limit=1')).length`)) > gets, 'the status poll went on (so the idle window was real)');
  assert.equal(a.posts.length, 2, 'an idle page sends zero POSTs');

  // 3. one report for each change: the view, hidden, visible, the width class; the seat reads each
  await a.ev(`document.querySelector('[data-key="DomNode:shell:nav:other"]').dispatchEvent(new MouseEvent('click', {bubbles: true}))`);
  await seen(3); await sleep(500);
  assert.equal(a.writes().length, 3); assert.equal(reportOf(1).view, 'other');
  await a.ev(`Object.defineProperty(document, 'hidden', {value: true, configurable: true}); document.dispatchEvent(new Event('visibilitychange'))`);
  await seen(4); await sleep(500);
  assert.equal(a.writes().length, 4); assert.equal(reportOf(2).hidden, true, 'a hidden tab reports hidden');
  assert.match(await call(seat, 'run_cliff', { code: "${'" + `Page:${ns}` + "'}['report']" }), /hidden['"]?: ?(true|True)/);
  await a.ev(`Object.defineProperty(document, 'hidden', {value: false, configurable: true}); document.dispatchEvent(new Event('visibilitychange'))`);
  await seen(5); await sleep(500);
  assert.equal(a.writes().length, 5); assert.equal(reportOf(3).hidden, false);
  await a.send('Emulation.setDeviceMetricsOverride', { width: 500, height: 700, deviceScaleFactor: 1, mobile: false });
  await seen(6); await sleep(500);
  assert.equal(a.writes().length, 6); assert.equal(reportOf(4).width, 'narrow', 'the width class crossed');
  assert.ok(a.writes().slice(2).every((x) => x.prop === 'report'), 'caps are told once');
  assert.equal(a.posts.length, 6, 'one POST per change, nothing else');

  // 3b. the person's ACTIVITY is in the report as plain values: a selection (`sel`), a pushed card (`top`, `stack`), Back; each is read from the seat
  const lastRep = () => { const r = a.writes().filter((x) => x.prop === 'report'); return r[r.length - 1].value; };
  const until = async (f, why) => { for (let i = 0; i < 100; i++) { if (f()) return; await sleep(100); } assert.ok(f(), why); };
  assert.equal(lastRep().sel, ''); assert.deepEqual(lastRep().stack, []); assert.equal(typeof lastRep().home, 'string');
  await a.ev(`window.MEMBRANE_PAGE.write('IdeView:main', 'sel', 'mod_a')`);
  await until(() => lastRep().sel === 'mod_a', 'a selection is in the report');
  const seatSel = () => call(seat, 'run_cliff', { code: "r = ${'" + `Page:${ns}` + "'}['report']\nr['sel']" });
  for (let i = 0; i < 100 && !/mod_a/.test(await seatSel()); i++) await sleep(100);
  assert.match(await seatSel(), /mod_a/, 'the seat reads the selection: report.sel');
  await a.ev(`window.MEMBRANE_PAGE.write('Shell:main', 'push', {view: 'other', topic: 'T:1'})`);
  await until(() => lastRep().top && lastRep().top.view === 'other' && lastRep().top.topic === 'T:1', 'a pushed card is the top');
  assert.deepEqual(lastRep().stack, [{ view: 'other', topic: 'T:1' }]);
  await a.ev(`window.MEMBRANE_PAGE.write('Shell:main', 'pop', 1)`);
  await until(() => lastRep().stack.length === 0 && lastRep().top.topic === '', 'Back empties the stack and the top');
  await a.ev(`window.MEMBRANE_PAGE.write('IdeView:main', 'sel', null)`);
  await until(() => lastRep().sel === '', 'a cleared selection is the empty string');
  const nAct = a.writes().length; await sleep(700); assert.equal(a.writes().length, nAct, 'nothing more is written while he does nothing');
  assert.ok(!JSON.stringify(lastRep()).includes('"text"'), 'no chat text in the report');

  // 4. a second tab is a second root
  const b = await tab(`${seat.url}/`);
  const ns2 = await b.until(`(window.MEMBRANE_PAGE && window.MEMBRANE_PAGE.get('Link:page') || {}).ns`, 'the second page knows its name');
  assert.notEqual(ns2, ns); assert.match(ns2, /^p[0-9a-f]{8}$/);
  await b.until(`window.MEMBRANE_PAGE.get('Shell:main').open === true`, 'the second shell is open');
  for (let i = 0; i < 100 && b.writes().length < 2; i++) await sleep(100);
  await sleep(500);
  assert.equal(b.writes().length, 2, 'the second tab told its own caps and report');
  const q = (await call(seat, 'entity_query', { q: 'kind:Vm' })).split('\n').map((l) => l.split(' ')[0]).sort();
  assert.deepEqual(q, [`Vm:${ns}`, `Vm:${ns2}`].sort(), 'two tabs, two roots');
  assert.equal(a.writes().length, nAct, 'the first tab sent nothing for the second');

  // 5. a broken pack: its load error reaches the seat as text, and it is not in `provides`
  const c = await tab(`${seat2.url}/`);
  const ns3 = await c.until(`(window.MEMBRANE_PAGE && window.MEMBRANE_PAGE.get('Link:page') || {}).ns`, 'the page of the second seat');
  // the page writes its report when its packs have loaded: ask until it is there (bounded), not after a fixed nap
  let rep3 = '';
  for (let i = 0; i < 100 && !rep3.includes('broken_view'); i++) { rep3 = String(await call(seat2, 'run_cliff', { code: "${'" + `Page:${ns3}` + "'}['report']" })); if (!rep3.includes('broken_view')) await sleep(200); }
  assert.ok(rep3.includes('broken_view'), `the load error names the pack: ${rep3.slice(0, 400)}`);
  const lerr = c.writes().find((x) => x.prop === 'report').value.load_errors;
  assert.deepEqual(Object.keys(lerr), ['broken_view']); assert.ok(String(lerr.broken_view).length > 0, 'with the loader\'s own message');
  const caps3 = c.writes().find((x) => x.prop === 'caps').value;
  assert.ok(!caps3.provides.some((p) => p.pack === 'broken_view'), 'a pack that did not load is not provided');
  assert.ok(caps3.provides.some((p) => p.pack === 'link_view'));

  // 6. THE SEAT WRITES INTO THE PAGE (docs/graph-link.md slice 3): the model's door writes the page's own `Shell:main.view`; the page's engine takes it as its own write (the view really changes) and the page's verdict
  //    comes back. The page is the real one: the real fieldvm.js and the real wasm engine.
  const view0 = await a.ev(`window.MEMBRANE_PAGE.get('Shell:main').view`);
  const view1 = view0 === 'now' ? 'other' : 'now';
  await call(seat, 'run_cliff', { code: `('${ns}::Shell:main').view = '${view1}'` });   // a block of run_cliff, the way Memo writes
  await a.until(`window.MEMBRANE_PAGE.get('Shell:main').view === ${JSON.stringify(view1)}`, 'the page changed its view because the seat wrote it');
  assert.equal(await call(seat, 'run_cliff', { code: "${'" + `${ns}::Shell:main` + "'}['view']" }).then((x) => /absent|null/.test(x)), true, 'the seat keeps no copy of the page\'s own entity');
  // the page says it (its report follows its view), so the seat reads it back from the page's own words
  for (let i = 0; i < 100 && !(await call(seat, 'run_cliff', { code: "${'" + `Page:${ns}` + "'}['report']" })).includes(view1); i++) await sleep(150);
  assert.ok((await call(seat, 'run_cliff', { code: "${'" + `Page:${ns}` + "'}['report']" })).includes(view1), 'the report shows the new view');

  // 6b. THE SEAT READS THE PAGE (docs/graph-link.md): a getter on the page's own entity reads the page's LIVE value: what the seat wrote (above), and what the person does (a click) after it
  await call(seat, 'entity_write', { spec: 'Pack:readp', prop: 'text', value: `PACK readp 1\nProbe.view getter: \${'${ns}::Shell:main'}['view']\n` });
  await call(seat, 'entity_write', { spec: 'Probe:a', prop: 'x', value: 1 });
  const probe = async () => call(seat, 'run_cliff', { code: "${'Probe:a'}['view']" });
  for (let i = 0; i < 100 && !(await probe()).includes(view1); i++) await sleep(150);
  assert.ok((await probe()).includes(view1), `the seat reads the page's view: ${await probe()}`);
  const answered = () => a.link.filter((x) => JSON.parse(x.body).res).length;                // the page's answers to the seat's writes
  const answers0 = answered();
  await call(seat, 'run_cliff', { code: `('${ns}::Shell:main').view = 'now'` });
  for (let i = 0; i < 100 && answered() === answers0; i++) await sleep(100);                    // the page has taken the write (it answers each): only then does the person click
  assert.ok(answered() > answers0, 'the page answered the write');
  for (let i = 0; i < 100 && !(await probe()).includes('now'); i++) await sleep(150);
  assert.ok((await probe()).includes('now'), `the seat reads what it wrote: ${await probe()}`);
  await a.ev(`document.querySelector('[data-key="DomNode:shell:nav:other"]').dispatchEvent(new MouseEvent('click', {bubbles: true}))`);   // the person clicks: the page's own write
  for (let i = 0; i < 100 && !(await probe()).includes('other'); i++) await sleep(150);
  assert.ok((await probe()).includes('other'), `the seat reads what the person did: ${await probe()}`);

  // 6c. THE SEAT LISTS AND QUERIES THE PAGE: `instances('<ns>::Class')` is the page's own entities of that class (the real wasm engine lists them), and a query is a list and reads of its members
  await call(seat, 'entity_write', { spec: 'Pack:listp', prop: 'text', value: `PACK listp 1\nLister.navs getter: instances('${ns}::Nav')\nLister.active getter: [x for x in instances('${ns}::Nav') if \${x}['active'] == True]\n` });
  await call(seat, 'entity_write', { spec: 'Lister:a', prop: 'x', value: 1 });
  const asked = async (prop) => call(seat, 'run_cliff', { code: `\${'Lister:a'}['${prop}']` });
  for (let i = 0; i < 100 && !(await asked('navs')).includes(`${ns}::Nav:`); i++) await sleep(150);
  const navs = await asked('navs');
  assert.ok(navs.includes(`${ns}::Nav:other`), `the page's views, listed from the seat: ${navs}`);
  for (let i = 0; i < 100 && !(await asked('active')).includes(`${ns}::Nav:`); i++) await sleep(150);
  assert.ok((await asked('active')).includes(`${ns}::Nav:other`), `a query: the view in front: ${await asked('active')}`);

  // 6d. THE SEAT MAKES, READS AND DESTROYS AN ENTITY OF THE PAGE, AND ASKS FOR ITS NAMES: a constructor and `= None` aimed at the page's namespace go to the page (the real wasm engine makes and drops it),
  //     `meta` is what the page's engine says of an entity
  await call(seat, 'run_cliff', { code: `('${ns}::Note:made') = Note(text: 'hi')` });
  const note = async () => call(seat, 'run_cliff', { code: `\${'${ns}::Note:made'}['text']` });
  for (let i = 0; i < 100 && !(await note()).includes('hi'); i++) await sleep(150);
  assert.ok((await note()).includes('hi'), `the entity the seat made in the page, read back from the page: ${await note()}`);
  assert.equal(await a.ev(`window.MEMBRANE_PAGE.get('Note:made').text`), 'hi', 'it is in the page\'s own engine');
  const names = async () => call(seat, 'run_cliff', { code: `meta('${ns}::Shell:main')` });
  for (let i = 0; i < 100 && !(await names()).includes('view'); i++) await sleep(150);
  assert.ok((await names()).includes('view') && (await names()).includes('Shell'), `the page's names of its entity: ${await names()}`);
  await call(seat, 'run_cliff', { code: `('${ns}::Note:made') = None` });
  for (let i = 0; i < 100 && !(await note()).includes('absent'); i++) await sleep(150);
  assert.ok((await note()).includes('absent'), `the entity the seat destroyed is gone for the seat too: ${await note()}`);
  assert.equal(await a.ev(`window.MEMBRANE_PAGE.get('Note:made')`), null, 'and gone from the page\'s engine');

  // 6e. A HIDDEN TAB IS STILL REACHED: the seat reads and writes the page while it is in the background (the tab keeps its held poll; the seat sends it no value)
  await a.ev(`Object.defineProperty(document, 'hidden', {value: true, configurable: true}); document.dispatchEvent(new Event('visibilitychange'))`);
  await sleep(1200);
  await call(seat, 'run_cliff', { code: `('${ns}::Note:bg') = Note(text: 'while hidden')` });
  const bg = async () => call(seat, 'run_cliff', { code: `\${'${ns}::Note:bg'}['text']` });
  for (let i = 0; i < 100 && !(await bg()).includes('while hidden'); i++) await sleep(150);
  assert.ok((await bg()).includes('while hidden'), `the seat made an entity in a hidden tab and read it back: ${await bg()}`);
  await call(seat, 'run_cliff', { code: `('${ns}::Note:bg') = None` });
  await a.ev(`Object.defineProperty(document, 'hidden', {value: false, configurable: true}); document.dispatchEvent(new Event('visibilitychange'))`);

  // 6. no script error
  for (const t of [a, b, c]) assert.deepEqual(t.errors, [], 'no script error');
  console.log('link page: ok');
} catch (e) { console.error(e); code = 1; }
for (const w of open) try { w.close(); } catch {}
br.kill(); seat.stop(); seat2.stop(); rmSync(otherDir, { recursive: true, force: true });
await sleep(200); rmSync(prof, { recursive: true, force: true, maxRetries: 50, retryDelay: 200 });
process.exit(code);
