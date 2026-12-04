// MARKDOWN in the REAL page (#1143): a private cliffvm barest seat (own store, own port) with a REACTOR STAND-IN (it answers a message by writing a reply message: a markdown document holding every construct and an attack on
// the page), and the page in headless Chrome over the DevTools protocol. What is asserted (counts and structure, never time):
//   1. the answer is DOM: headings, a code block with its language and a Copy button, a quote in a quote, a list nested three deep, an ordered list, a table, bold/italic/strike/code/links; the person's own message too;
//   2. the attack is inert text: no script or img element in the answer, `window.__pwned` stays undefined, no javascript: href, every link is http(s) and opens in a new tab with noopener;
//   3. Copy puts the code body on the clipboard (the browser's writeText is stubbed to record it); 4. wide code and tables scroll inside themselves, a long message is cut with Show all; 5. no script error. SHOTS=<dir> saves screenshots (dark, light, phone width).
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync, rmSync, existsSync, writeFileSync, chmodSync, readFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const bin = process.env.CLIFFVM || path.join(process.env.CLIFFVM_DIST || '', 'bin', 'cliffvm');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
if (!existsSync(bin)) { console.log(`shell page: skipped, no cliffvm at ${bin} (build it, or set CLIFFVM)`); process.exit(0); }
if (!existsSync(chrome)) { console.log(`shell page: skipped, no Chrome at ${chrome} (set CHROME)`); process.exit(0); }

// The REACTOR STAND-IN (#1143): the chat is a passive messenger; the reactor (graphlink-react) answers by WRITING. This loop plays it: for each person's message not yet delivered whose reply `gate(text)` allows
// (a string: the reply text), it writes the three lines of the contract through the MCP door: the reply message (text, sent_by 'reactor') and the `delivered` mark on the person's message.
function reactor(seat, gate) {
  const mcp = async (tool, args) => (await fetch(`${seat.url}/mcp`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } }) })).json();
  const done = new Set(); let stopped = false;
  (async () => {
    while (!stopped) {
      try {
        const rows = await (await fetch(`${seat.url}/membrane/chat/messages?limit=200`, { signal: AbortSignal.timeout(10000) })).json();
        for (const r of Array.isArray(rows) ? rows : rows.messages || []) {
          if (r.sent_by || r.delivered === true || done.has(r.id)) continue;
          const reply = gate(r.text); if (typeof reply !== 'string') continue;
          done.add(r.id);
          const E = (id) => `membrane::Chat:main:message:${id}`;
          await mcp('entity_write', { spec: E(r.id + '-r1'), prop: 'text', value: reply });
          await mcp('entity_write', { spec: E(r.id + '-r1'), prop: 'sent_by', value: 'reactor' });
          await mcp('entity_write', { spec: E(r.id), prop: 'delivered', value: true });
        }
      } catch {}
      await new Promise((r) => setTimeout(r, 150));
    }
  })();
  return { stop: () => { stopped = true; } };
}
const tagOf = (p) => [...p].map((c) => (/[A-Za-z0-9]/.test(c) ? c : '_')).join('').slice(0, 40);

const packs = readFileSync(path.join(repo, 'membrane/apps/barest.packs'), 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#')).map((n) => `membrane/packs/${n}.c1f`);
let nseat = 0;
// `apps`: more app folders after barest.c1f (the field view is the app folder membrane/apps/field.c1f: DISABLED in the default launch, operator 2026-11-14; a test of the field view loads it here)
function startSeat({ facts = [], apps = [] } = {}) {
  const port = 22000 + Math.floor(Math.random() * 1000) + 7 * nseat++;
  const dir = mkdtempSync(path.join(tmpdir(), 'shell-page-'));
  const args = ['run', ...packs, 'membrane/apps/barest.c1f', ...apps, '--store', path.join(dir, 'field.sqlite3'), '--port', String(port), '--fact', 'minds={"loops":"claude","cortex":"claude","workers":"claude","seat_default":"claude"}', '--fact', 'seat_name=Rosie',
    ...facts.flatMap((f) => ['--fact', f])];
  const env = { ...process.env, ANTHROPIC_API_KEY: 'sk-ant-harness-default-0000' };
  const child = spawn(bin, args, { cwd: repo, stdio: 'ignore', env });
  return { port, dir, child, url: `http://127.0.0.1:${port}`, stop: () => { child.kill(); rmSync(dir, { recursive: true, force: true }); } };
}
async function up(seat) { for (let i = 0; i < 150; i++) { try { if ((await fetch(`${seat.url}/`)).ok) return; } catch {} await sleep(200); } throw new Error('the seat did not come up'); }

let dbgPort = 23000 + Math.floor(Math.random() * 500);
async function browser() {
  const prof = mkdtempSync(path.join(tmpdir(), 'shell-page-prof-'));
  const dbg = dbgPort++;
  const br = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${prof}`, `--remote-debugging-port=${dbg}`, 'about:blank'], { stdio: 'ignore' });
  let tabs;
  for (let i = 0; i < 50 && !tabs; i++) { await sleep(200); try { const got = await (await fetch(`http://127.0.0.1:${dbg}/json`)).json(); if (Array.isArray(got) && got.some(t => t.type === "page")) tabs = got; } catch {} }
  const ws = new WebSocket(tabs.find((t) => t.type === 'page').webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener('open', r, { once: true }));
  let id = 0; const waiting = new Map(); const b = { errors: [], posts: [], paused: [], calls: [], hook: null };
  ws.addEventListener('message', (m) => {
    const d = JSON.parse(m.data);
    if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); return; }
    const p = d.params || {};
    if (d.method === 'Runtime.exceptionThrown') b.errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text);
    else if (d.method === 'Runtime.consoleAPICalled' && p.type === 'error') b.errors.push('console.error: ' + (p.args || []).map((a) => a.value ?? a.description).join(' '));
    else if (d.method === 'Fetch.requestPaused') {
      const u = new URL(p.request.url), key = `${p.request.method} ${u.pathname}`;
      b.calls.push(key);
      if (p.request.method === 'POST' && u.pathname === '/membrane/chat/message') b.posts.push(p.request.postData);
      const act = b.hook && b.hook(key, p.request);                 // 'fail' | 'hold' | undefined
      if (act === 'fail') { send('Fetch.failRequest', { requestId: p.requestId, errorReason: 'Failed' }); return; }
      if (act === 'hold') { b.paused.push(p.requestId); return; }
      send('Fetch.continueRequest', { requestId: p.requestId });
    }
  });
  const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Runtime.enable'); await send('Page.enable');
  await send('Fetch.enable', { patterns: [{ urlPattern: '*/membrane/chat/*' }, { urlPattern: '*/session*' }] });
  b.send = send;
  b.ev = async (expr) => { const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true }); return r.result?.result?.value; };
  b.until = async (expr, what, ms = 20000) => { const t0 = Date.now(); for (;;) { const v = await b.ev(expr); if (v) return v; if (Date.now() - t0 > ms) throw new Error(`timed out waiting for ${what} (last: ${JSON.stringify(v)})`); await sleep(100); } };
  b.open = async (url) => { await send('Page.navigate', { url }); };
  b.type = async (text) => { await b.ev(`document.querySelector('[data-key="DomNode:chat:input"]').focus()`); await send('Input.insertText', { text }); };
  b.key = (key, code, vk, text) => send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, ...(text ? { text } : {}) });
  b.enter = () => b.key('Enter', 'Enter', 13, '\r');
  b.release = async () => { for (const rid of b.paused.splice(0)) await send('Fetch.continueRequest', { requestId: rid }); };
  b.size = (w, h, mobile = false) => send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile });
  b.shot = async (name) => { if (!process.env.SHOTS) return; mkdirSync(process.env.SHOTS, { recursive: true }); await sleep(450); writeFileSync(path.join(process.env.SHOTS, name + '.png'), Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).result.data, 'base64')); };
  b.close = async () => { ws.close(); br.kill(); await sleep(200); rmSync(prof, { recursive: true, force: true, maxRetries: 50, retryDelay: 200 }); };
  return b;
}
const K = (k) => `[data-key="${k}"]`;
const Q = (sel) => `document.querySelector(${JSON.stringify(sel)})`;
const textOf = (sel) => `((${Q(sel)} || {}).textContent || '')`;
const click = (sel) => `${Q(sel)}.dispatchEvent(new MouseEvent('click', {bubbles: true}))`;
const answers = `[...document.querySelectorAll('[data-key$=":ans"]')].map((e) => e.textContent)`;


const MD_ANSWER = `# Heading one
## Heading two
### Heading three
#### Heading four

A paragraph with **bold**, *italic*, ~~struck~~, \`inline code\`, a [link](https://example.com/page) and a bare https://example.org/x. Second line of the same paragraph.

> a quote with **bold**
> > a quote inside a quote

---

- bullet one
- bullet two
  - nested a
    - nested deeper
  - nested b
- bullet three

1. first
2. second
   - mixed inside

| name | value |
|------|:-----:|
| one  | \`1\`   |
| two  | **2** |

\`\`\`python
def hello():
    return "world"
\`\`\`

~~~js
console.log(1)
~~~

<script>window.__pwned = 1</script>
<img src=x onerror="window.__pwned = 2">
[evil](javascript:window.__pwned=3) done`;
const seat = startSeat({ facts: ['chat_poll_timeout_s=2'] });
const WIDE = '```text\n' + 'x'.repeat(300) + '\n```\n\n| ' + Array.from({ length: 12 }, (_, i) => 'column ' + i).join(' | ') + ' |\n|' + '---|'.repeat(12) + '\n| ' + Array.from({ length: 12 }, (_, i) => 'value number ' + i).join(' | ') + ' |\n';
const BIG = Array.from({ length: 400 }, (_, i) => `Paragraph number ${i} of a very long answer.`).join('\n\n');
const re = reactor(seat, (text) => (text === 'wide' ? WIDE : text === 'big' ? BIG : MD_ANSWER));
const b = await browser();
// a flat chat: a person's message row has an empty hidden answer bubble; the reply is the row whose bubble shows
const ans = '[data-key$=":ans"]:not([hidden]) [data-key$=":ans:md"]';
const count = (sel) => b.ev(`document.querySelectorAll(${JSON.stringify(sel)}).length`);
try {
  await up(seat);
  await b.size(1000, 1400);
  await b.open(`${seat.url}/`);
  await b.until(Q(K('DomNode:chat:input')), 'the chat composer');
  await b.type('## show me everything'); await b.enter();
  await b.until(`${Q(ans + ' pre')}`, 'the answer is markdown (a code block is there)');
  await b.until(`${Q('[data-key$=":me:md"] h4')}`, 'the person\'s own message is markdown too (the old page rendered both)');

  // 1. structure
  assert.deepEqual(await b.ev(`[...document.querySelectorAll('${ans} h3, ${ans} h4, ${ans} h5, ${ans} h6')].map((e) => e.tagName + ':' + e.textContent)`), ['H3:Heading one', 'H4:Heading two', 'H5:Heading three', 'H6:Heading four']);
  assert.equal(await count(ans + ' pre'), 2, 'a ``` and a ~~~ block');
  assert.deepEqual(await b.ev(`[...document.querySelectorAll('${ans} pre')].map((p) => [p.getAttribute('data-lang'), p.querySelector('.md-lang').textContent, p.querySelector('.md-copy').textContent, p.querySelector('code.md-codebody').textContent])`),
    [['python', 'python', 'Copy', 'def hello():\n    return "world"'], ['js', 'js', 'Copy', 'console.log(1)']]);
  assert.equal(await count(ans + ' blockquote blockquote'), 1, 'a quote in a quote');
  assert.equal(await count(ans + ' hr'), 1);
  assert.equal(await count(ans + ' ul ul ul'), 1, 'a list nested three deep');
  assert.equal(await count(ans + ' ol'), 1); assert.equal(await count(ans + ' ol ul'), 1, 'a bullet inside a numbered item');
  assert.equal(await count(ans + ' table th'), 2); assert.equal(await count(ans + ' table td'), 4);
  assert.equal(await count(ans + ' strong, ' + ans + ' .md-b'), 3, 'bold: in the quote, the paragraph and a cell');
  assert.equal(await count(ans + ' .md-i'), 1); assert.equal(await count(ans + ' .md-s'), 1);
  assert.equal(await count(ans + ' code.md-code'), 2, 'inline code: the paragraph and a cell');
  assert.deepEqual(await b.ev(`[...document.querySelectorAll('${ans} a')].map((a) => [a.textContent, a.getAttribute('href'), a.getAttribute('target'), a.getAttribute('rel')])`),
    [['link', 'https://example.com/page', '_blank', 'noopener noreferrer'], ['https://example.org/x', 'https://example.org/x', '_blank', 'noopener noreferrer']]);

  assert.deepEqual(await b.ev(`[...document.querySelector('${ans}').querySelectorAll('h3,h4,h5,h6,p,ul,ol,table,blockquote,hr,pre')].filter((e) => !e.parentElement.closest('li.md-li, blockquote, table')).map((e) => e.tagName)`),
    ['H3', 'H4', 'H5', 'H6', 'P', 'BLOCKQUOTE', 'HR', 'UL', 'OL', 'TABLE', 'PRE', 'PRE', 'P'], 'the blocks are in the order of the text');

  // 2. the attack is text
  assert.equal(await b.ev(`typeof window.__pwned`), 'undefined', 'no script ran');
  assert.equal(await count(ans + ' script, ' + ans + ' img, ' + ans + ' iframe'), 0);
  assert.equal(await count(ans + ' [href^="javascript"], ' + ans + ' [onerror]'), 0);
  const txt = await b.ev(`${Q(ans)}.textContent`);
  assert.ok(txt.includes('<script>window.__pwned = 1</script>') && txt.includes('<img src=x onerror="window.__pwned = 2">') && txt.includes('[evil](javascript:window.__pwned=3) done'), 'the attack is shown as text');

  // screenshots: dark, light, phone
  await b.ev(`document.documentElement.setAttribute('data-theme', 'dark')`); await b.shot('markdown-dark');
  await b.ev(`document.documentElement.setAttribute('data-theme', 'light')`); await b.shot('markdown-light');
  await b.size(390, 900, true); await b.shot('markdown-phone');
  assert.equal(await b.ev(`document.documentElement.scrollWidth <= window.innerWidth`), true, 'no horizontal scroll at phone width');
  await b.size(1000, 900);

  // 3. Copy: the browser's writeText is stubbed to record the text; the answer is the button's text AND a polite live region; it goes back after a while; a refusal is visible text
  await b.ev(`window.__copied = []; window.__refuse = false; Object.defineProperty(navigator, 'clipboard', { value: { writeText: (t) => window.__refuse ? Promise.reject(new Error('no')) : (window.__copied.push(t), Promise.resolve()) }, configurable: true }); document.execCommand = () => false`);
  const copyBtn = `document.querySelectorAll('${ans} .md-copy')[0]`, liveEl = `document.querySelectorAll('${ans} .md-live')[0]`;
  assert.equal(await b.ev(`${copyBtn}.getAttribute('aria-label')`), 'Copy code'); assert.equal(await b.ev(`${liveEl}.getAttribute('aria-live') + '/' + ${liveEl}.getAttribute('role')`), 'polite/status');
  await b.ev(`${copyBtn}.dispatchEvent(new MouseEvent('click', {bubbles: true}))`);
  await b.until(`window.__copied.length === 1`, 'the clipboard got the text');
  assert.deepEqual(await b.ev(`window.__copied`), ['def hello():\n    return "world"']);
  await b.until(`${copyBtn}.textContent === 'Copied' && ${liveEl}.textContent === 'Copied'`, 'Copied is shown and announced');
  assert.equal(await b.ev(`document.querySelectorAll('${ans} .md-copy')[1].textContent`), 'Copy', 'only that block');
  await b.shot('copied');
  await b.until(`${copyBtn}.textContent === 'Copy' && ${liveEl}.textContent === ''`, 'it goes back to Copy and the announcement is cleared', 8000);
  await b.ev(`window.__refuse = true`);
  await b.ev(`${copyBtn}.dispatchEvent(new MouseEvent('click', {bubbles: true}))`);
  await b.until(`${copyBtn}.textContent === 'Copy failed' && /^Copy failed: /.test(${liveEl}.textContent)`, 'a refusal is visible text and announced');
  await b.shot('copy-failed');
  await b.until(`${copyBtn}.textContent === 'Copy'`, 'and goes back', 8000);
  await b.ev(`window.__refuse = false`);

  // (b) shrinking: the nodes of a text that shrank are gone (the same count and markup as before it grew)
  const mdEl = `document.querySelector('${ans}')`;
  const eid = await b.ev(`'Md:' + ${mdEl}.closest('li').getAttribute('data-key').replace('DomNode:chat:row:', '') + ':ans'`);
  const html0 = await b.ev(`${mdEl}.innerHTML`), n0 = await b.ev(`${mdEl}.querySelectorAll('*').length`), src0 = await b.ev(`window.MEMBRANE_PAGE.get(${JSON.stringify(eid)}).src`);
  const GROW = '\n\n- more\n  - deeper\n\n> q\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n' + '`'.repeat(3) + 'js\nx\n' + '`'.repeat(3) + '\n\ntail';
  await b.ev(`window.MEMBRANE_PAGE.write(${JSON.stringify(eid)}, 'src', ${JSON.stringify(src0 + GROW)})`);
  await b.until(`${mdEl}.querySelectorAll('*').length > ${n0} + 15`, 'it grew');
  await b.ev(`window.MEMBRANE_PAGE.write(${JSON.stringify(eid)}, 'src', ${JSON.stringify(src0)})`);
  await b.until(`${mdEl}.querySelectorAll('*').length === ${n0}`, 'it is back to the same number of elements');
  assert.equal(await b.ev(`${mdEl}.innerHTML.replace(/ aria-live="polite"/g, '')`), html0.replace(/ aria-live="polite"/g, ''), 'and the same markup');

  // 4. accessibility of the new elements: a wide code block and a wide table scroll as labelled, focusable regions; nothing makes the page scroll sideways
  await b.size(390, 900, true);
  await b.type('wide'); await b.enter();
  await b.until(`document.querySelectorAll('.md-tablewrap').length >= 1 && [...document.querySelectorAll('[data-key$=":ans"]:not([hidden])')].pop().textContent.includes('value number 11')`, 'the wide answer');
  const lastAns = `[...document.querySelectorAll('${ans}')].pop()`;
  assert.deepEqual(await b.ev(`(() => { const c = ${lastAns}.querySelector('.md-codebody'), t = ${lastAns}.querySelector('.md-tablewrap'); return [c.getAttribute('tabindex'), c.getAttribute('role'), c.getAttribute('aria-label'), c.scrollWidth > c.clientWidth, t.getAttribute('tabindex'), t.getAttribute('role'), t.getAttribute('aria-label'), t.scrollWidth > t.clientWidth]; })()`),
    ['0', 'region', 'text code', true, '0', 'region', 'table', true], 'both scroll sideways inside themselves and are keyboard focusable, labelled');
  assert.equal(await b.ev(`document.documentElement.scrollWidth <= window.innerWidth`), true, 'the page itself does not scroll sideways at phone width');
  await b.ev(`${lastAns}.querySelector('.md-codebody').focus()`);
  assert.equal(await b.ev(`document.activeElement.className`), 'md-codebody', 'the code block takes the focus');
  assert.equal(await b.ev(`getComputedStyle(document.activeElement).outlineStyle !== 'none' && document.activeElement.matches(':focus-visible')`), true, 'with a visible ring');
  await b.shot('wide-phone');
  await b.size(1000, 900);
  //   reduced motion: the slide-over panel's transitions and any smooth scroll are off
  await b.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
  assert.equal(await b.ev(`getComputedStyle(document.querySelector('.panel')).transitionDuration`), '0s', 'prefers-reduced-motion: reduce turns transitions off');
  await b.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }] });

  // 5. a long message: "Show all (N more characters)" is a real button, reachable and operable by the keyboard, and expands in place (the scroll position stays)
  await b.type('big'); await b.enter();
  await b.until(`!!document.querySelector('.md-showall')`, 'the long answer is cut with a Show all button');
  assert.equal(await b.ev(`document.querySelector('.md-showall').tagName + '/' + document.querySelector('.md-showall').getAttribute('type')`), 'BUTTON/button');
  assert.match(await b.ev(`document.querySelector('.md-showall').textContent`), /^Show all \(\d+ more characters\)$/);
  await b.ev(`document.querySelector('.md-showall').scrollIntoView({block: 'center'})`);
  const top0 = await b.ev(`document.querySelector('[data-key="DomNode:chat:log"]').scrollTop`);
  assert.ok(top0 > 0, 'the log is scrolled');
  await b.shot('showall-before');
  await b.ev(`document.querySelector('.md-showall').focus()`); await b.key('Enter', 'Enter', 13, '\r');
  await b.until(`!document.querySelector('.md-showall')`, 'the button is gone: everything is there');
  assert.equal(await b.ev(`[...document.querySelectorAll('${ans}')].pop().textContent.includes('Paragraph number 399 of a very long answer.')`), true, 'the whole answer is parsed in place');
  assert.equal(await b.ev(`document.querySelector('[data-key="DomNode:chat:log"]').scrollTop`), top0, 'the scroll position did not move');
  await b.shot('showall-after');

  assert.deepEqual(b.errors, [], 'no script error in the page');
  console.log('markdown page: ok');
} finally { re.stop(); await b.close(); seat.stop(); }
