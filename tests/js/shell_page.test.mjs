// The WHOLE barest page as c1f, END TO END (#1143): a REAL private cliffvm barest seat (the shipped packs + the barest app + the page's ui folder, own store, own port)
// and the page in headless Chrome over the DevTools protocol. What is asserted:
//   1. the page is the bootstrap + the shell: the nav (Now, Field, Settings), the status line, the Now page by default; Settings is the settings view; screenshots of each view;
//   7. the field view opens lazily, a click on a node slides the detail panel over the field (id, class, properties, edges), a click outside / Esc / Close closes it;
//   8. no script error. SHOTS=<dir> saves a screenshot of each view.
// (the conversation itself is tests/js/now_view.test.mjs and now_form.test.mjs; the chat tab and its poll timers are gone with it)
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
  let id = 0; const waiting = new Map(); const b = { errors: [], calls: [] };
  ws.addEventListener('message', (m) => {
    const d = JSON.parse(m.data);
    if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); return; }
    const p = d.params || {};
    if (d.method === 'Runtime.exceptionThrown') b.errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text);
    else if (d.method === 'Runtime.consoleAPICalled' && p.type === 'error') b.errors.push('console.error: ' + (p.args || []).map((a) => a.value ?? a.description).join(' '));
    else if (d.method === 'Fetch.requestPaused') {
      const u = new URL(p.request.url), key = `${p.request.method} ${u.pathname}`;
      b.calls.push(key);
      // the graph link is refused here: the page has none and polls (the link is tests/js/link_page.test.mjs)
      if (u.pathname === '/ui/link') { send('Fetch.failRequest', { requestId: p.requestId, errorReason: 'Failed' }); return; }
      send('Fetch.continueRequest', { requestId: p.requestId });
    }
  });
  const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Runtime.enable'); await send('Page.enable');
  await send('Fetch.enable', { patterns: [{ urlPattern: '*/ui/link' }] });
  b.send = send;
  b.ev = async (expr) => { const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true }); return r.result?.result?.value; };
  b.until = async (expr, what, ms = 20000) => { const t0 = Date.now(); for (;;) { const v = await b.ev(expr); if (v) return v; if (Date.now() - t0 > ms) throw new Error(`timed out waiting for ${what} (last: ${JSON.stringify(v)})`); await sleep(100); } };
  b.open = async (url) => { await send('Page.navigate', { url }); };
  b.key = (key, code, vk, text) => send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, ...(text ? { text } : {}) });
  b.size = (w, h, mobile = false) => send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile });
  b.shot = async (name) => { if (!process.env.SHOTS) return; mkdirSync(process.env.SHOTS, { recursive: true }); await sleep(450); writeFileSync(path.join(process.env.SHOTS, name + '.png'), Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).result.data, 'base64')); };
  b.close = async () => { ws.close(); br.kill(); await sleep(200); rmSync(prof, { recursive: true, force: true, maxRetries: 50, retryDelay: 200 }); };
  return b;
}
const K = (k) => `[data-key="${k}"]`;
const Q = (sel) => `document.querySelector(${JSON.stringify(sel)})`;
const textOf = (sel) => `((${Q(sel)} || {}).textContent || '')`;
const click = (sel) => `${Q(sel)}.dispatchEvent(new MouseEvent('click', {bubbles: true}))`;

const seat = startSeat({ facts: ['field_window=40'], apps: ['membrane/apps/field.c1f'] });
const bare = startSeat();
const b = await browser();
const call = async (s, tool, args) => (await (await fetch(`${s.url}/mcp`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } }) })).json());
const status = textOf(K('DomNode:shell:status'));
try {
  await Promise.all([up(seat), up(bare)]);
  await b.size(1100, 680);

  // 1. the bootstrap and the shell
  const html = await (await fetch(`${seat.url}/`)).text();
  assert.ok(html.includes('id="app"') && html.includes('boot.js') && !html.includes('<canvas') && html.length < 700, 'index.html is a bootstrap');
  await b.open(`${seat.url}/`);
  await b.until(Q(K('DomNode:now:input')), 'the Now composer (the Now page is the default)');
  assert.equal(await b.ev(`!!document.getElementById('boot')`), false, 'the boot text is gone');
  await b.until(`JSON.stringify([...document.querySelectorAll('.nav button')].map((e) => e.textContent)) === '["Now","Field","Settings"]'`, 'the nav: Now, Field, Settings');
  assert.equal(await b.ev(`document.querySelector('.nav [aria-current="page"]').textContent`), 'Now');
  await b.until(`/^connected · idle$/.test(${status})`, 'the status line says connected and idle');
  assert.equal(await b.ev(`window.MEMBRANE_PAGE.clockId !== null`), true, 'the page runs the clock');
  await b.shot('now');

  // 7. the field: lazy, the detail panel over the field, closed by click-out / Esc / Close; the Now page is covered by the field, not unmounted
  for (const e of ['Zed:a', 'Zed:a:x', 'Zed:b']) await call(seat, 'entity_write', { spec: e, prop: 'note', value: 'x'.repeat(450) });
  assert.equal(await b.ev(`!!${Q(K('DomNode:f:root'))}`), false, 'the field view is not drawn until it is shown');
  await b.ev(click(K('DomNode:shell:nav:field')));
  await b.until(`document.querySelectorAll('.fdots circle').length >= 3`, 'the field draws');
  assert.equal(await b.ev(`${Q(K('DomNode:shell:slot:now'))}.hidden`), true);
  await b.shot('field');
  assert.equal(await b.ev(`${Q('.panel')}.getAttribute('data-open')`), 'false');
  //   a REAL mouse press and release on a dot selects it (the press must not be captured by the scene), and a drag that moved does not select the dot it ends on
  const mouse = (type, x, y, extra = {}) => b.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...extra });
  const hitOf = async (id) => b.ev(`(() => { const r = ${Q(K('DomNode:f:h:' + id))}.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
  const topAt = (p) => b.ev(`document.elementFromPoint(${p[0]}, ${p[1]}).getAttribute('data-key').replace(/^DomNode:f:[ch]:/, '')`);
  const sel = () => b.ev(`window.MEMBRANE_PAGE.get('Scene:field').selected`);
  let hp = await hitOf('Zed:a'); const top = await topAt(hp);
  await mouse('mousePressed', hp[0], hp[1], { buttons: 1 }); await mouse('mouseMoved', hp[0] + 40, hp[1] + 5, { buttons: 1 }); await mouse('mouseReleased', hp[0] + 40, hp[1] + 5);
  await sleep(300);
  assert.ok((await sel()) == null && (await b.ev(`${Q('.panel')}.getAttribute('data-open')`)) === 'false', 'a drag that moved selects nothing');
  //   the field is live (a write of the seat moves or adds a dot between the measure and the press): the press is made on the dot found at that very moment, and the check is that the SELECTED dot is the one that was under the mouse at the press; a press that lands while a dot moved is repeated (a bounded number of times)
  let clicked = false;
  for (let tries = 0; tries < 6 && !clicked; tries++) {
    hp = await hitOf(top);
    const under = await topAt(hp);
    await mouse('mousePressed', hp[0], hp[1], { buttons: 1 }); await mouse('mouseReleased', hp[0], hp[1]);
    await b.until(`${Q('.panel')}.getAttribute('data-open') === 'true'`, 'a real click on a dot opens the panel');
    const got = await sel();
    if (got === under || got === top) clicked = true;
    else { await b.key('Escape', 'Escape', 27); await b.until(`${Q('.panel')}.getAttribute('data-open') === 'false'`, 'a missed press is closed again'); }
  }
  assert.ok(clicked, 'the dot under the mouse is the selected one');
  await b.key('Escape', 'Escape', 27);
  await b.until(`${Q('.panel')}.getAttribute('data-open') === 'false'`, 'Esc closes it');
  await b.ev(click(K('DomNode:f:c:Zed:a')));
  await b.until(`${Q('.panel')}.getAttribute('data-open') === 'true'`, 'the panel opens on a click on a node');
  assert.equal(await b.ev(`${Q('.panel h2')}.textContent`), 'Zed:a');
  await b.until(`/^Zed · Zed:a/.test(${textOf('.panelsub')})`, 'the class in the sub line');
  await b.until(`[...document.querySelectorAll('.panelrows li.link')].some((e) => e.textContent === 'child · Zed:a:x')`, 'the edges: a child link');
  await b.until(`!!${Q('.panelrows li.prop .v')}`, 'the properties');
  assert.ok((await b.ev(textOf('.panelrows li.prop .v'))).length < 450 && /…$/.test(await b.ev(textOf('.panelrows li.prop .v'))), 'a long value is cut');
  assert.deepEqual(await b.ev(`[...document.querySelectorAll('.panelrows li')].map((l) => l.className)`), ['head', 'prop', 'head', 'link'], 'properties first (the stored ones: a getter\'s value is not stored, #1143), then the edges, whatever answered first');
  await b.ev(click('.panelrows li.prop .more'));
  await b.until(`${textOf('.panelrows li.prop .v')} === 'x'.repeat(450)`, 'Show all expands the whole value');
  assert.equal(await b.ev(`document.activeElement === ${Q('.panel')} || ${Q('.panel')}.contains(document.activeElement)`), true, 'the panel takes the focus');
  await b.shot('field-panel');
  await b.ev(click('.panelrows li.link'));                           // the first link row: re-selects that entity
  await b.until(`/^Zed:/.test(${textOf('.panel h2')}) && ${textOf('.panel h2')} !== 'Zed:a'`, 'a click on an edge row re-selects');
  //   close by a click OUTSIDE (the scrim), by Esc, by Close
  await b.ev(click('.scrim'));
  await b.until(`${Q('.panel')}.getAttribute('data-open') === 'false'`, 'the scrim closes the panel');
  await b.ev(click(K('DomNode:f:c:Zed:b')));
  await b.until(`${Q('.panel')}.getAttribute('data-open') === 'true'`, 'opens again');
  await b.key('Escape', 'Escape', 27);
  await b.until(`${Q('.panel')}.getAttribute('data-open') === 'false'`, 'Esc closes the panel');
  await b.ev(click(K('DomNode:f:c:Zed:b')));
  await b.until(`${Q('.panel')}.getAttribute('data-open') === 'true'`, 'opens a third time');
  await b.ev(click(K('DomNode:shell:panelclose')));
  await b.until(`${Q('.panel')}.getAttribute('data-open') === 'false'`, 'Close closes the panel');
  assert.ok((await b.ev(`window.MEMBRANE_PAGE.get('Scene:field').selected`)) == null, 'closing clears the selection');
  //   the Now page is covered by the field while it is shown, not unmounted
  await b.ev(click(K('DomNode:shell:nav:now')));
  await b.until(`${Q(K('DomNode:shell:slot:now'))}.hidden === false`, 'back on the Now page');
  assert.equal(await b.ev(`!!${Q(K('DomNode:now:input'))}`), true, 'the Now page is still mounted');

  // Settings: the settings view fills the slot (tests/js/settings_page.test.mjs drives it)
  await b.ev(click(K('DomNode:shell:nav:settings')));
  await b.until(`!!${Q('.setview .setrow')} && !${Q(K('DomNode:shell:slot:settings'))}.hidden && ${Q(K('DomNode:shell:slot:settings:empty'))}.hidden`, 'the Settings view (the placeholder is gone)');
  await b.shot('settings');
  await b.ev(click(K('DomNode:shell:theme')));
  await b.until(`document.documentElement.getAttribute('data-theme') === 'light'`, 'the theme button sets data-theme on <html>');
  await b.shot('settings-light');
  await b.size(390, 760, true);
  await b.ev(click(K('DomNode:shell:nav:now')));
  await b.shot('now-mobile');
  assert.equal(await b.ev(`document.documentElement.scrollWidth <= window.innerWidth`), true, 'no horizontal scroll at phone width');

  // the default launch has NO field view (operator 2026-11-14): the nav is Now and Settings, no Field button, no slot of it, no request of its feed
  await b.size(1100, 680);
  await b.open(`${bare.url}/`);
  await b.until(Q(K('DomNode:now:input')), 'the default seat Now page');
  assert.deepEqual(await b.ev(`[...document.querySelectorAll('.nav button')].map((e) => e.textContent)`), ['Now', 'Settings'], 'no Field tab');
  assert.equal(await b.ev(`!!${Q(K('DomNode:shell:nav:field'))} || !!${Q(K('DomNode:shell:slot:field'))} || !!${Q(K('DomNode:f:root'))}`), false, 'no Field node, no empty slot');
  assert.equal(await b.ev(`performance.getEntriesByType('resource').filter((r) => /fieldvm\\/(active|events|edges|entity)/.test(r.name)).length`), 0, 'no request of the field feed');
  assert.deepEqual(b.errors, [], 'no script error in the page');
  console.log('shell page: ok');
} finally { await b.close(); seat.stop(); bare.stop(); }
