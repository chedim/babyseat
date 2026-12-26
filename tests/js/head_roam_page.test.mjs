// The backdrop head keeps clear of the newest group (docs/messenger.md, "The head keeps clear of the newest group"), in headless Chrome with the real stylesheet and the page's clock stubbed: a group of Memo's sends it
// to the right, a group of the person's to the left, it never sits behind the newest group's bubbles, and after the quiet time it is at the centre again.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 22000 + Math.floor(Math.random() * 1000), dbg = port + 1000;
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const prof = mkdtempSync(path.join(tmpdir(), 'headroam-'));
const srv = spawn('python3', ['-m', 'http.server', String(port), '--bind', '127.0.0.1'], { cwd: repo, stdio: 'ignore' });
const br = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${prof}`, '--window-size=1100,800', `--remote-debugging-port=${dbg}`, 'about:blank'], { stdio: 'ignore' });
try {
  let tabs;
  for (let i = 0; i < 50 && !tabs; i++) { await sleep(200); try { const got = await (await fetch(`http://127.0.0.1:${dbg}/json`)).json(); if (Array.isArray(got) && got.some(t => t.type === 'page')) tabs = got; } catch {} }
  const ws = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(r => ws.addEventListener('open', r, { once: true }));
  let id = 0; const waiting = new Map();
  ws.addEventListener('message', (m) => { const d = JSON.parse(m.data); if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } });
  const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/tests/js/head_roam_page.html` });
  const ev = async (expression) => { const v = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }); if (v.result?.exceptionDetails) throw new Error(JSON.stringify(v.result.exceptionDetails).slice(0, 600)); return v.result?.result?.value; };
  let r;
  for (let i = 0; i < 150; i++) { await sleep(200); const t = (await ev("document.getElementById('result')?.textContent || ''")) || ''; if (t.startsWith('{') && JSON.parse(t).done) { r = JSON.parse(t); break; } }
  assert.ok(r, 'the page never finished'); assert.equal(r.error, undefined, r.error);
  const waitFor = async (expr, what) => { for (let i = 0; i < 100; i++) { if (await ev(expr)) return; await sleep(50); } assert.fail('never: ' + what); };
  const row = (id, who, text, at) => who === 'me' ? { id, text, sent_by: '', at } : { id, text: '', response: text, sent_by: 'reactor', at };
  // where the art is (the head's centred square) and where the newest group's bubbles are, in px of the page
  const geo = async () => JSON.parse(await ev(`JSON.stringify((() => { const h = document.querySelector('.nv-head').getBoundingClientRect(), side = Math.min(h.width, h.height);
    const art = { left: h.x + h.width / 2 - side / 2, right: h.x + h.width / 2 + side / 2, cx: h.x + h.width / 2 };
    const nw = document.querySelector('.nv-g.nv-new'); const bs = nw ? [...nw.querySelectorAll('.nv-seat, .nv-me')].map((b) => b.getBoundingClientRect()) : [];
    const col = document.querySelector('[data-key="DomNode:now:main"]').getBoundingClientRect();
    return { art, col: { x: col.x, w: col.width }, left: bs.length ? Math.min(...bs.map((b) => b.left)) : null, right: bs.length ? Math.max(...bs.map((b) => b.right)) : null, screen: innerWidth }; })())`));
  const put = async (rows, t) => { await ev(`api.at(${t}); api.chat(${JSON.stringify(rows)}); 0`); await waitFor(`[...document.querySelectorAll('.nv-seat, .nv-me')].length >= ${Math.min(rows.length, 2)}`, 'the bubbles'); await sleep(400); await ev(`api.at(${t + 0.1}); 0`); await sleep(300); return geo(); };

  await ev('api.at(0); 0'); await sleep(300);
  const idle = await geo();
  const colMid = idle.col.x + idle.col.w / 2;
  assert.ok(Math.abs(idle.art.cx - colMid) <= 1, 'idle: the head is at the centre of the column: ' + idle.art.cx + ' against ' + colMid);

  // Memo's group: the empty side next to it is the right; the head is clear of its bubbles, at least the reach (25% of the screen) from the centre
  const m = await put([row('c-1', 'seat', 'Hello, I am here.', 1797923001)], 1);
  assert.ok(m.art.cx > colMid + 0.25 * m.screen - 2, `Memo's group sends the head to the right by the reach: ${m.art.cx - colMid}`);
  assert.ok(m.art.left >= m.right - 1, `the head is not behind Memo's bubble: art from ${m.art.left}, bubble to ${m.right}`);

  // the person's group (a new group, so the newest): the head crosses to the left, clear of it
  const p = await put([row('c-1', 'seat', 'Hello, I am here.', 1797923001), row('c-2', 'me', 'Hi Memo', 1797923002)], 3);
  assert.ok(p.art.cx < colMid - 0.25 * p.screen + 2, `the person's group sends the head to the left by the reach: ${p.art.cx - colMid}`);
  assert.ok(p.art.right <= p.left + 1, `the head is not behind the person's bubble: art to ${p.art.right}, bubble from ${p.left}`);

  // a long bubble pushes it further than the reach (it never sits behind the newest bubble): the head keeps clear of a bubble as wide as the column allows
  const long = await put([row('c-1', 'seat', 'Hello, I am here.', 1797923001), row('c-2', 'me', 'Hi Memo', 1797923002), row('c-3', 'seat', 'A long answer, '.repeat(30), 1797923003)], 5);
  assert.ok(long.art.cx > colMid && long.art.left >= long.right - 1, `a wide bubble of Memo's: the head is clear of it: art from ${long.art.left}, bubble to ${long.right}`);

  // the quiet time (20 s): not yet at 19 s, home after 20
  await ev('api.at(24); 0'); await sleep(300);
  assert.ok(Math.abs((await geo()).art.cx - colMid) > 10, 'still away just before the quiet time');
  await ev('api.at(26); 0'); await sleep(300);
  const home = await geo();
  assert.ok(Math.abs(home.art.cx - colMid) <= 1, 'after the quiet time the head is at the centre again: ' + home.art.cx);
  console.log('ok head_roam_page');
} finally { br.kill(); srv.kill(); }
process.exit(0);
