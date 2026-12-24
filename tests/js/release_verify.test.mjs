// RELEASE VERIFICATION, the browser side (#1143, docs/release-verification.md items 2 and 3): the page of a STRICT seat (the release launcher scripts/seat: the door secret, the admin cookie), in
// headless Chrome over the DevTools protocol, with a REACTOR STAND-IN answering the chat (it writes the reply message and the `delivered` mark through the admin token; no model, no network), a free port, its own data folder. Asserted:
//   1. the page fetched from loopback is given its admin cookie (HttpOnly, SameSite=Strict, Path=/, this seat's name, a token of the admin signed with the seat's secret, no script can read it) and THEN works:
//      the chat (a message, its answer, the history after a reload) and the settings (read the feed, write one through the door, the seat holds it); no secret and no token is on the page;
//   2. the same page through the machine's LAN address (a seat started with --bind 0.0.0.0: scripts/seat has no --bind) gets NO cookie; the protected routes are 401 with the plain text reason;
//      the page shows the SIGN-IN CARD (login_view.c1f, in c1f): a wrong token shows the seat's reason, the right one (read from admin.token) signs in and the chat works, Sign out brings the card back;
//   3. NO USERS (operator 2026-11-14): a token with the sub `bob` logs in the same way and IS THE ADMIN: the page is told the admin, the chat works and is THE chat (his message shows in the
//      admin's history), no Person is made, settings read, and a settings write is APPLIED (it was refused `for the owner` before); the seat holds it.
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { createHmac } from 'node:crypto';
import { networkInterfaces } from 'node:os';
import { mkdtempSync, rmSync, existsSync, writeFileSync, chmodSync, readFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const bin = process.env.CLIFFVM || path.join(process.env.CLIFFVM_DIST || '', 'bin', 'cliffvm');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
if (!existsSync(bin)) { console.log(`release verify: skipped, no cliffvm at ${bin} (build it, or set CLIFFVM)`); process.exit(0); }
if (!existsSync(chrome)) { console.log(`release verify: skipped, no Chrome at ${chrome} (set CHROME)`); process.exit(0); }

// The REACTOR STAND-IN (#1143): the chat is a passive messenger; the reactor (graphlink-react) answers by WRITING. This loop plays it: for each person's message not yet delivered whose reply `gate(text)` allows
// (a string: the reply text), it writes the three lines of the contract through the MCP door: the reply message (text, sent_by 'reactor') and the `delivered` mark on the person's message.
function reactor(seat, gate, token = () => null) {
  seat = { url: `http://127.0.0.1:${seat.port}` };
  const hdr = () => ({ 'content-type': 'application/json', ...(token() ? { authorization: `Bearer ${token()}` } : {}) });
  const mcp = async (tool, args) => (await fetch(`${seat.url}/mcp`, { method: 'POST', headers: hdr(), body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } }) })).json();
  const done = new Set(); let stopped = false;
  (async () => {
    while (!stopped) {
      try {
        const rows = await (await fetch(`${seat.url}/membrane/chat/messages?limit=200`, { headers: hdr(), signal: AbortSignal.timeout(10000) })).json();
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
const lan = Object.values(networkInterfaces()).flat().find((i) => i && i.family === 'IPv4' && !i.internal)?.address;
const dirs = []; const children = [];
let nseat = 0;
function folder() { const d = mkdtempSync(path.join(tmpdir(), 'release-verify-')); dirs.push(d); return d; }
// the release launcher: strict door, loopback only
function launcher() {
  const dir = folder(); const port = 25000 + Math.floor(Math.random() * 900) + 11 * nseat++;
  const child = spawn('sh', [path.join(repo, 'scripts/seat'), '--data-dir', dir, '--port', String(port), '--fact', 'seat_backend=http://127.0.0.1:9', '--fact', 'seat_default=claude', '--fact', 'seat_name=Rosie', '--fact', 'chat_poll_timeout_s=2'], { cwd: repo, stdio: 'ignore', env: { ...process.env, CLIFFVM: bin } });
  children.push(child);
  return { dir, port, child };
}
// the same seat on every interface (what `cliffvm run --bind 0.0.0.0` does; scripts/seat passes no --bind)
function lanSeat() {
  const dir = folder(); const port = 25000 + Math.floor(Math.random() * 900) + 11 * nseat++;
  const packs = readFileSync(path.join(repo, 'membrane/apps/barest.packs'), 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#')).map((n) => `membrane/packs/${n}.c1f`);
  const child = spawn(bin, ['run', ...packs, 'membrane/apps/barest.c1f', '--store', path.join(dir, 'seat.sqlite'), '--port', String(port), '--ui-dir', 'membrane/ui', '--bind', '0.0.0.0',
    '--fact', `door_secret_file=${path.join(dir, 'door.secret')}`, '--fact', `seat_data_dir=${dir}`, '--fact', 'minds={"loops":"claude","cortex":"claude","workers":"claude","seat_default":"claude"}', '--fact', 'seat_name=Rosie', '--fact', 'chat_poll_timeout_s=2'], { cwd: repo, stdio: 'ignore', env: process.env });
  children.push(child);
  return { dir, port, child };
}
const admin = (s) => readFileSync(path.join(s.dir, 'admin.token'), 'utf8').trim();
const secret = (s) => readFileSync(path.join(s.dir, 'door.secret'), 'utf8').trim();
const mint = (s, sub, name) => spawnSync(bin, ['token', 'mint', '--sub', sub, '--name', name, '--ttl', '1h', '--secret-file', path.join(s.dir, 'door.secret')], { encoding: 'utf8' }).stdout.trim();
async function up(s, host = '127.0.0.1') { for (let i = 0; i < 300; i++) { try { if ((await fetch(`http://${host}:${s.port}/`)).ok) return; } catch {} await sleep(200); } throw new Error('the seat did not come up'); }
const rpc = async (s, tok, tool, args) => (await (await fetch(`http://127.0.0.1:${s.port}/mcp`, { method: 'POST', headers: { 'content-type': 'application/json', authorization: `Bearer ${tok}` }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } }) })).json())?.result?.content?.[0]?.text;

let dbgPort = 26000 + Math.floor(Math.random() * 500);
async function browser() {
  const prof = mkdtempSync(path.join(tmpdir(), 'release-verify-prof-')); dirs.push(prof);
  const dbg = dbgPort++;
  const br = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${prof}`, `--remote-debugging-port=${dbg}`, 'about:blank'], { stdio: 'ignore' });
  children.push(br);
  let tabs;
  for (let i = 0; i < 50 && !tabs; i++) { await sleep(200); try { const got = await (await fetch(`http://127.0.0.1:${dbg}/json`)).json(); if (Array.isArray(got) && got.some(t => t.type === "page")) tabs = got; } catch {} }
  const ws = new WebSocket(tabs.find((t) => t.type === 'page').webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener('open', r, { once: true }));
  let id = 0; const waiting = new Map(); const b = { errors: [], statuses: [] };
  ws.addEventListener('message', (m) => {
    const d = JSON.parse(m.data);
    if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); return; }
    const p = d.params || {};
    if (d.method === 'Runtime.exceptionThrown') b.errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text);
    else if (d.method === 'Network.responseReceived') b.statuses.push(`${p.response.status} ${new URL(p.response.url).pathname}`);
  });
  const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Runtime.enable'); await send('Page.enable'); await send('Network.enable');
  b.send = send;
  b.ev = async (expr) => { const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true }); return r.result?.result?.value; };
  b.until = async (expr, what, ms = 25000) => { const t0 = Date.now(); for (;;) { const v = await b.ev(expr); if (v) return v; if (Date.now() - t0 > ms) throw new Error(`timed out waiting for ${what} (last: ${JSON.stringify(v)}; responses: ${b.statuses.slice(-8).join(', ')})`); await sleep(100); } };
  b.open = async (u) => { b.statuses.length = 0; await send('Page.navigate', { url: u }); };
  b.cookies = async (url) => (await send('Network.getCookies', { urls: [url] })).result.cookies;
  b.fill = async (sel, text) => { await b.ev(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); e.focus(); e.select(); })()`); await send('Input.insertText', { text }); };
  b.type = async (text) => { await b.ev(`document.querySelector('[data-key="DomNode:now:input"]').focus()`); await send('Input.insertText', { text }); };
  b.key = (key, code, vk, text) => send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, ...(text ? { text } : {}) });
  b.enter = () => b.key('Enter', 'Enter', 13, '\r');
  b.press = async (sel) => {
    await b.ev(`document.querySelector(${JSON.stringify(sel)}).scrollIntoView({ block: 'center' })`);
    const [x, y] = await b.ev(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
    for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, buttons: type === 'mousePressed' ? 1 : 0 });
  };
  b.close = async () => { ws.close(); br.kill(); await sleep(200); };
  return b;
}
const Q = (sel) => `document.querySelector(${JSON.stringify(sel)})`;
// the page has no Settings window: a setting is read and written through the seat's feed and the write door, with the page's own credential (its cookie)
const feedOf = `fetch('/ui/settings').then((r) => r.json()).then((j) => (j.settings.find((x) => x.id === 'chat.max_steps') || {}).current)`;
const writeOf = (v) => `fetch('/mcp', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'entity_write', arguments: { spec: 'Setting:chat.max_steps', prop: 'set', value: ${v} } } }) }).then((r) => r.status)`;
const textOf = (sel) => `((${Q(sel)} || {}).textContent || '')`;
// the Now page draws the exchange (the person's last words and the answer) inside `.nv-exchange`
const answers = `[...document.querySelectorAll('.nv-exchange *')].map((e) => e.textContent)`;
const b64u = (buf) => Buffer.from(buf).toString('base64url');
const claimsOf = (jwt) => JSON.parse(Buffer.from(jwt.split('.')[1], 'base64url').toString());
const signedBy = (jwt, key) => b64u(createHmac('sha256', key).update(jwt.split('.').slice(0, 2).join('.')).digest()) === jwt.split('.')[2];

const SHOT_DIR = process.env.LOGIN_SHOTS || null;      // set it to keep the card's screenshots (dark, light, phone) of the sign-in screen
const A = launcher(), B = lan ? lanSeat() : null;
const answer = (text) => 'Final answer to: ' + text;
const reactors = [reactor(A, answer, () => { try { return admin(A); } catch { return null; } })];
if (B) reactors.push(reactor(B, answer, () => { try { return admin(B); } catch { return null; } }));
const b = await browser();
let gaps = [];
async function shots(tag) {
  if (!SHOT_DIR) return;
  for (const [name, w, h, mobile, scheme] of [['dark', 1100, 760, false, 'dark'], ['light', 1100, 760, false, 'light'], ['phone', 390, 760, true, 'dark']]) {
    await b.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile });
    await b.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }] });
    await sleep(250);
    if (mobile) assert.ok(await b.ev(`document.documentElement.scrollWidth <= window.innerWidth`), 'no horizontal scroll at phone width');
    writeFileSync(path.join(SHOT_DIR, `login-${tag}-${name}.png`), Buffer.from((await b.send('Page.captureScreenshot', { format: 'png' })).result.data, 'base64'));
  }
  await b.send('Emulation.setDeviceMetricsOverride', { width: 1100, height: 760, deviceScaleFactor: 1, mobile: false });
  await b.send('Emulation.setEmulatedMedia', { features: [] });
}
try {
  await Promise.all([up(A), B ? up(B, lan) : null]);
  await b.send('Emulation.setDeviceMetricsOverride', { width: 1100, height: 760, deviceScaleFactor: 1, mobile: false });
  const urlA = `http://127.0.0.1:${A.port}`;

  // 1. the loopback page: the admin cookie, then a working page
  assert.equal((await b.cookies(urlA)).length, 0, 'a fresh browser holds no cookie');
  await b.open(`${urlA}/`);
  await b.until(Q('[data-key="DomNode:now:input"]'), 'the Now composer');
  const cks = (await b.cookies(urlA)).filter((c) => c.name.startsWith('membrane_jwt_'));
  assert.equal(cks.length, 1, 'the page was given ONE cookie');
  const ck = cks[0];
  assert.match(ck.name, /^membrane_jwt_[0-9a-f]{8}$/);
  assert.equal(ck.httpOnly, true, 'HttpOnly'); assert.equal(ck.sameSite, 'Strict', 'SameSite=Strict'); assert.equal(ck.path, '/'); assert.equal(ck.secure, false, 'plain http: not Secure');
  assert.ok(ck.expires > Date.now() / 1000 + 6 * 86400 && ck.expires < Date.now() / 1000 + 8 * 86400, 'seven days');
  assert.ok(signedBy(ck.value, secret(A)), 'a token signed with this seat\'s secret'); assert.equal(claimsOf(ck.value).sub, 'admin');
  assert.equal(await b.ev(`document.cookie`), '', 'no script of the page can read it');
  // chat: a message and its answer, then the history after a reload
  await b.type('hello release'); await b.enter();
  await b.until(`${answers}.includes('Final answer to: hello release')`, 'the answer');
  {   // the answer is the reactor's own message and the person's message carries the delivered mark (the page did not make either)
    const hist = await (await fetch(`${urlA}/membrane/chat/messages?limit=50`, { headers: { authorization: `Bearer ${admin(A)}` } })).json();
    const rows = Array.isArray(hist) ? hist : hist.messages;
    const mine = rows.find((r) => r.text === 'hello release'), reply = rows.find((r) => r.response === 'Final answer to: hello release');
    assert.ok(mine && String(mine.delivered) === 'true' || mine && String(mine.delivered) === 'True', `the person's message is marked delivered: ${JSON.stringify(mine)}`);
    assert.equal(reply && reply.sent_by, 'reactor', 'the answer is a message written by the reactor');
  }
  await b.open(`${urlA}/`);
  await b.until(`${answers}.includes('Final answer to: hello release')`, 'the history after a reload (the cookie, not a new one, opens it)');
  assert.ok(b.statuses.every((s) => !s.startsWith('401 ')), `no 401 on the page's own calls: ${b.statuses.filter((s) => s.startsWith('401'))}`);
  // settings: read, write one, the seat holds it (through the feed and the write door, as the page's own calls)
  assert.equal(await b.ev(feedOf), 2048, 'read');
  assert.equal(await b.ev(writeOf(41)), 200, 'the write went');
  assert.equal(await b.ev(feedOf), 41, 'the write applied');
  assert.equal(await rpc(A, admin(A), 'run_cliff', { code: "${'" + 'Setting:chat.max_steps' + "'}['current']" }), '41', 'the seat holds it');
  const html = await b.ev(`document.documentElement.outerHTML + ' ' + document.body.innerText`);
  for (const s of [admin(A), secret(A), ck.value]) assert.ok(!html.includes(s), 'the page shows no token and no secret');
  assert.deepEqual(b.errors, [], 'no script error (loopback)');

  if (!B) { console.log('release verify: the LAN part is skipped (no non-loopback IPv4 address on this machine)'); }
  else {
    // 2. the LAN page: no cookie, /ui/fieldvm is 401 in plain text, and the page shows the SIGN-IN CARD (login_view.c1f, a c1f pack served without a token); the token typed there is the way in
    const urlB = `http://${lan}:${B.port}`;
    const IN = '[data-key="DomNode:login:input"]', SEND = '[data-key="DomNode:login:send"]', ERR = '[data-key="DomNode:login:err"]';
    assert.equal(await b.ev(`document.querySelector('[data-key="DomNode:login:input"]')`), null, 'loopback: no card (the page went straight to the Now page)');
    await b.open(`${urlB}/`);
    await b.until(Q(IN), 'the sign-in card');
    assert.equal(await b.ev(`document.getElementById('boot')`), null, 'no plain error text: the card is the answer to a 401');
    assert.equal(await b.ev(textOf('[data-key="DomNode:login:title"]')), 'babyseat');
    assert.equal(await b.ev(`${Q(IN)}.type + '|' + ${Q(IN)}.name + '|' + ${Q(IN)}.getAttribute('aria-label') + '|' + ${Q(IN)}.autocomplete + '|' + ${Q(IN)}.spellcheck + '|' + ${Q(IN)}.inputMode`), 'password|token|Access token|off|false|none');
    assert.equal(await b.ev(`document.activeElement === ${Q(IN)}`), true, 'focus is on the box at load');
    assert.equal(await b.ev(`${Q(ERR)}.getAttribute('aria-live')`), 'assertive');
    assert.match(await b.ev(textOf('[data-key="DomNode:login:label"]')), /^Access token/, 'a visible label');
    assert.equal(await b.ev(`document.querySelector('[data-key="DomNode:now:input"]')`), null, 'no Now page behind the card');
    assert.equal((await b.cookies(urlB)).filter((c) => c.name.startsWith('membrane_jwt')).length, 0, 'the page over the LAN address got NO cookie');
    for (const p of ['/ui/fieldvm', '/membrane/chat/messages', '/ui/settings', '/mcp', '/ui/www/now_view.c1f']) {
      assert.equal(await b.ev(`fetch(${JSON.stringify(p)}).then((r) => r.status)`), p === '/ui/www/now_view.c1f' ? 404 : 401, `${p} from the page`);
    }
    assert.equal(await b.ev(`fetch('/ui/www/login_view.c1f').then((r) => r.status)`), 200, 'the sign-in pack is public');
    assert.equal(await b.ev(`fetch('/membrane/chat/messages').then((r) => r.text())`), '{"error":{"message":"missing or invalid token","type":"unauthorized"}}', 'the reason, in text');
    await shots('card');
    // a wrong token: the seat's own reason beside the form, the page stays, no cookie, the box empty
    await b.fill(IN, 'not-the-token'); await b.enter();
    await b.until(`${textOf(ERR)} === 'missing or invalid token'`, 'the seat\'s reason beside the form');
    assert.ok(await b.ev(Q(IN)), 'the card stays'); assert.equal(await b.ev(`${Q(IN)}.value`), '', 'the wrong token is not left in the box');
    assert.equal((await b.cookies(urlB)).filter((c) => c.name.startsWith('membrane_jwt')).length, 0, 'still no cookie');
    assert.equal(await b.ev(`document.activeElement === ${Q(IN)}`), true, 'the box is usable again');
    await shots('wrong');
    // the right token (read from the seat's own admin.token by this test): the Sign in BUTTON, then the page reloads and runs
    const tok = admin(B);
    await b.fill(IN, tok); await b.press(SEND);
    await b.until(Q('[data-key="DomNode:now:input"]'), 'the chat after sign in');
    assert.equal(await b.ev(`location.href`), `${urlB}/`, 'the token is in no URL');
    const lc = (await b.cookies(urlB)).filter((c) => c.name.startsWith('membrane_jwt'));
    assert.equal(lc.length, 1); assert.equal(lc[0].httpOnly, true); assert.equal(lc[0].sameSite, 'Strict'); assert.equal(await b.ev(`document.cookie`), '');
    assert.equal(await b.ev(`document.getElementById('boot')`), null); assert.equal(await b.ev(`document.querySelector('[data-key="DomNode:login:input"]')`), null, 'no card once signed in');
    const page = await b.ev(`document.documentElement.outerHTML + ' ' + document.body.innerText + ' ' + JSON.stringify(Object.entries(localStorage)) + JSON.stringify(Object.entries(sessionStorage))`);
    for (const t of [tok, lc[0].value]) assert.ok(!page.includes(t), 'no token in the DOM or in the page\'s storage');
    await b.type('hello from the card'); await b.enter();
    await b.until(`${answers}.includes('Final answer to: hello from the card')`, 'the chat works after sign in');
    // SIGN OUT in the shell's bar: the cookie goes, the card returns
    await b.until(`${Q('[data-key="DomNode:shell:signout"]')} && !${Q('[data-key="DomNode:shell:signout"]')}.hidden`, 'the Sign out button');
    await b.press('[data-key="DomNode:shell:signout"]');
    await b.until(Q(IN), 'the card again after Sign out');
    assert.equal((await b.cookies(urlB)).filter((c) => c.name.startsWith('membrane_jwt')).length, 0, 'the cookie is cleared');
    assert.equal(await b.ev(`fetch('/membrane/chat/messages').then((r) => r.status)`), 401);
    await b.open(`${urlB}/`); await b.until(Q(IN), 'the card after a plain reload');
    // the card in the other themes and at a phone width (screenshots; the card's own box stays inside the page)
    await shots('card-after-signout');

    // 3. no users: a token with the sub bob through the same login; the page is THE chat and bob is the admin
    const bob = mint(B, 'bob', 'Bob');
    assert.equal(await b.ev(`fetch('/ui/logout', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' }).then((r) => r.status)`), 200);
    assert.equal(await b.ev(`fetch('/ui/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ token: ${JSON.stringify(bob)} }) }).then((r) => r.status)`), 200);
    await b.open(`${urlB}/`);
    await b.until(Q('[data-key="DomNode:now:input"]'), 'the chat for bob');
    assert.equal(await b.ev(`fetch('/ui/conf').then((r) => r.json()).then((j) => j.who.sub)`), 'admin', 'the page is the admin\'s, whatever the token\'s sub says');
    await b.type('hello from bob'); await b.enter();
    await b.until(`${answers}.includes('Final answer to: hello from bob')`, 'bob\'s answer');
    assert.doesNotMatch(await rpc(B, admin(B), 'entity_query', { q: 'kind:Person' }), /Person:/, 'no users: no Person is made');
    const hist = await (await fetch(`http://127.0.0.1:${B.port}/membrane/chat/messages`, { headers: { authorization: `Bearer ${admin(B)}` } })).text();
    assert.ok(hist.includes('hello from bob'), 'his message is in THE chat the admin reads');
    assert.equal(await b.ev(feedOf), 2048, 'settings read for bob');
    assert.equal(await b.ev(writeOf(9)), 200, 'the write is applied, nothing refuses bob');
    assert.equal(await b.ev(feedOf), 9);
    assert.equal(await rpc(B, admin(B), 'run_cliff', { code: "${'" + 'Setting:chat.max_steps' + "'}['current']" }), '9', 'the seat holds it: bob is the admin');
  }
  for (const g of gaps) console.log(`release verify: GAP: ${g}`);
  console.log('release verify: ok');
} finally {
  for (const r of reactors) r.stop();
  await b.close();
  for (const c of children) { try { c.kill(); } catch {} }
  for (const d of dirs) rmSync(d, { recursive: true, force: true });
}
