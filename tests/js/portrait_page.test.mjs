// The chat on the Now page in headless Chrome, with the real stylesheet (docs/messenger.md, "The chat on the Now page"): one head behind the chat, the groups by sender,
// the window of two groups, the frameless chat, the paused backdrop. SHOTS=<folder> saves PNGs of the chat there.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync, rmSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 21000 + Math.floor(Math.random() * 1000), dbg = port + 1000;
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const prof = mkdtempSync(path.join(tmpdir(), 'portraitpage-'));
const srv = spawn('python3', ['-m', 'http.server', String(port), '--bind', '127.0.0.1'], { cwd: repo, stdio: 'ignore' });
const br = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${prof}`, '--window-size=1100,800',
  `--remote-debugging-port=${dbg}`, 'about:blank'], { stdio: 'ignore' });
try {
  let tabs;
  for (let i = 0; i < 50 && !tabs; i++) { await sleep(200); try { const got = await (await fetch(`http://127.0.0.1:${dbg}/json`)).json(); if (Array.isArray(got) && got.some(t => t.type === 'page')) tabs = got; } catch {} }
  const ws = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(r => ws.addEventListener('open', r, { once: true }));
  let id = 0; const waiting = new Map();
  ws.addEventListener('message', (m) => { const d = JSON.parse(m.data); if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } });
  const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/tests/js/portrait_page.html` });
  const ev = async (expression) => { const v = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }); if (v.result?.exceptionDetails) throw new Error(JSON.stringify(v.result.exceptionDetails).slice(0, 600)); return v.result?.result?.value; };
  let r;
  for (let i = 0; i < 150; i++) {
    await sleep(200);
    const t = (await ev("document.getElementById('result')?.textContent || ''")) || '';
    if (t.startsWith('{') && JSON.parse(t).done) { r = JSON.parse(t); break; }
  }
  assert.ok(r, 'the page never finished');
  assert.equal(r.error, undefined, r.error);
  assert.deepEqual(r.errors, {});
  const shots = process.env.SHOTS || '';
  const snap = (name) => shots && send('Page.captureScreenshot', { format: 'png' }).then((png) => writeFileSync(path.join(shots, name), Buffer.from(png.result.data, 'base64')));
  const waitFor = async (expr, what) => { for (let i = 0; i < 100; i++) { if (await ev(expr)) return; await sleep(50); } assert.fail('never: ' + what); };
  // the view: for each slot, hidden, the bubbles it holds (the messages' own words), its place on the screen
  const view = async () => JSON.parse(await ev(`JSON.stringify(Object.fromEntries(['seat', 'me'].map((w) => { const n = document.querySelector('[data-key="DomNode:now:g:' + w + '"]'); if (!n) return [w, null]; const cs = getComputedStyle(n); const r = n.getBoundingClientRect();
    return [w, { shown: cs.display !== 'none', order: Number(cs.order), y: r.y, bubbles: [...n.querySelectorAll('.nv-seat, .nv-me')].map((b) => b.textContent.trim()), bx: [...n.querySelectorAll('.nv-seat, .nv-me')].map((b) => b.getBoundingClientRect().toJSON()) }]; })))`));
  const shown = (v) => ({ old: Object.values(v).filter((s) => s && s.shown).sort((a, b) => a.y - b.y).map((s) => s.bubbles) });
  const row = (id, who, text, at) => who === 'me' ? { id, text, sent_by: '', at } : { id, text: '', response: text, sent_by: 'reactor', at };
  const A = row('c-1', 'me', 'A', 1797923001), B = row('c-2', 'me', 'B', 1797923002), C = row('c-3', 'seat', 'C', 1797923003), D = row('c-4', 'seat', 'D', 1797923004), E = row('c-5', 'me', 'E', 1797923005), F = row('c-6', 'seat', 'F', 1797923006);
  const put = async (rows, then) => { await ev(`api.chat(${JSON.stringify(rows)}); 0`); await waitFor(`[...document.querySelectorAll('.nv-seat, .nv-me')].map((b) => b.textContent.trim()).join('') !== ''`, 'the bubbles'); await sleep(250); return view(); };

  // ONE portrait: a single head on the whole page, behind the chat, drawn as the real head (rows of text); none beside a message
  assert.equal(await ev("document.querySelectorAll('.nv-head').length"), 1, 'one head on the page');
  assert.equal(await ev("document.querySelectorAll('.nv-face, [data-key^=\"DomNode:now:f:\"]').length"), 0, 'no portrait beside a message');
  await waitFor("!!(window.__host.heads && window.__host.heads.get('DomNode:now:head:cells') && window.__host.heads.get('DomNode:now:head:cells').last)", 'the head is drawn');
  const geo = JSON.parse(await ev("JSON.stringify({ head: document.querySelector('.nv-head').getBoundingClientRect().toJSON(), main: document.querySelector('[data-key=\"DomNode:now:main\"]').getBoundingClientRect().toJSON(), bs: getComputedStyle(document.querySelector('[data-key=\"DomNode:now:main\"]')).boxShadow, bw: getComputedStyle(document.querySelector('[data-key=\"DomNode:now:main\"]')).borderTopWidth, bg: getComputedStyle(document.querySelector('[data-key=\"DomNode:now:main\"]')).backgroundColor })"));
  assert.ok(geo.head.width >= 200 && geo.head.height >= 200, 'the head is large: ' + JSON.stringify(geo.head));
  assert.ok(geo.head.x < geo.main.x + geo.main.width && geo.head.x + geo.head.width > geo.main.x && geo.head.y < geo.main.y + geo.main.height && geo.head.y + geo.head.height > geo.main.y, 'the head is behind the chat');
  assert.equal(geo.bs, 'none', 'no glow box'); assert.equal(geo.bw, '0px', 'no frame'); assert.ok(geo.bg === 'rgba(0, 0, 0, 0)' || geo.bg === 'transparent', 'no card: ' + geo.bg);

  // THE GROUPS AND THE TWO-SLOT WINDOW (the operator's example): A, B from the person; C, D from Memo; E the person; F Memo
  let v = await put([A, B]);
  assert.deepEqual(shown(v).old, [['A', 'B']], 'A, B: one group (AB)');
  assert.equal(v.seat.shown, false, 'Memo has no group yet');
  v = await put([A, B, C]);
  assert.deepEqual(shown(v).old, [['A', 'B'], ['C']], 'C closes AB and opens C, under it');
  assert.ok(v.me.y < v.seat.y, 'the older group above, the newer below');
  assert.ok(v.seat.bx[0].x < v.me.bx[0].x, 'Memo on the left, the person on the right');
  v = await put([A, B, C, D]);
  assert.deepEqual(shown(v).old, [['A', 'B'], ['C', 'D']], 'D joins C');
  snap('portrait-chat.png');
  v = await put([A, B, C, D, E]);
  assert.deepEqual(shown(v).old, [['C', 'D'], ['E']], 'E opens a group and bumps AB out of the view');
  assert.ok(v.seat.y < v.me.y, 'the order follows the newest');
  v = await put([A, B, C, D, E, F]);
  assert.deepEqual(shown(v).old, [['E'], ['F']], 'F opens a group and bumps CD out of the view');
  snap('portrait-chat-ef.png');

  // PAUSED: the same head, darker
  const op = () => ev("Number(getComputedStyle(document.querySelector('.nv-head')).opacity)");
  const live = await op();
  await ev("api.pause(true); 0"); await sleep(900);
  const dim = await op();
  assert.ok(live > 0 && live < 1, 'the backdrop is dimmed: ' + live);
  assert.ok(dim < live, `paused is darker than running: ${dim} < ${live}`);
  snap('portrait-paused.png');
  await ev("api.pause(false); 0"); await sleep(900);
  assert.equal(await op(), live, 'running again');
  // CLICKS change nothing of the backdrop (operator 2026-12-26: it went faint after the first click): a click on the page, on the head, in the composer
  const click = async (x, y) => { for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }); await sleep(300); };
  const box = JSON.parse(await ev("JSON.stringify(document.querySelector('.nv-head').getBoundingClientRect())"));
  for (const [x, y] of [[40, 300], [box.x + box.width / 2, box.y + box.height / 2], [box.x + box.width / 2, box.y + box.height - 30]]) { await click(x, y); await sleep(700); assert.equal(await op(), live, `after a click at ${Math.round(x)},${Math.round(y)} the backdrop is as it was`); assert.doesNotMatch(await ev("document.querySelector('.nv-head').className"), /nv-paused|nv-voice/); }
  assert.ok(live >= 0.8 && dim >= 0.45, `the paused backdrop is darker but visible: ${dim} of ${live}`);
  assert.deepEqual(r.errors, {});
  console.log('ok portrait_page');
} finally { br.kill(); srv.kill(); await sleep(300); rmSync(prof, { recursive: true, force: true }); }
