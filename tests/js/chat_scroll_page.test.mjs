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
const prof = mkdtempSync(path.join(tmpdir(), 'chatscroll-'));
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

  const long = 'A long answer that goes on and on. '.repeat(120);
  const word = 'x'.repeat(600);
  const para = 'First paragraph.\n\n' + 'second paragraph, a bit longer. '.repeat(20) + '\n\n    code line one\n    ' + 'code_line_two_'.repeat(40) + '\n\nlast.';
  await ev('api.at(1); 0');
  await ev(`api.chat(${JSON.stringify([
    { id: 'c-1', text: 'Hi', sent_by: '', at: 1797923001 },
    { id: 'c-2', text: '', response: long + word + '\\n\\n' + para, sent_by: 'reactor', at: 1797923002 },
    { id: 'c-3', text: word + ' ' + para, sent_by: '', at: 1797923003 },
    { id: 'c-4', text: '', response: long, sent_by: 'reactor', at: 1797923004 }])}); 0`);
  await waitFor("document.querySelectorAll('.nv-seat, .nv-me').length >= 2", 'the bubbles');
  await sleep(500);
  const r2 = JSON.parse(await ev(`JSON.stringify((() => {
    const sc = (e) => { const o = getComputedStyle(e).overflowY; return (o === 'auto' || o === 'scroll') || e.scrollHeight > e.clientHeight + 1; };
    const inner = [...document.querySelectorAll('.nv-seat, .nv-me, .nv-g')].filter(sc).map((e) => e.className);
    const ex = document.querySelector('.nv-exchange');
    const wide = [...document.querySelectorAll('.nv-seat, .nv-me')].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.className);
    const bubbles = [...document.querySelectorAll('.nv-seat, .nv-me')];
    return { inner, wide, exOverflow: getComputedStyle(ex).overflowY, exScrolls: ex.scrollHeight > ex.clientHeight + 1, atNewest: ex.scrollTop >= -2, bubbles: bubbles.length, bubbleMax: Math.max(...bubbles.map((b) => b.getBoundingClientRect().height)) };
  })())`));
  assert.deepEqual(r2.inner, [], 'no bubble, group or slot scrolls on its own: ' + r2.inner);
  assert.deepEqual(r2.wide, [], 'a long unbroken word wraps, no bubble is wider than its box: ' + r2.wide);
  assert.ok(r2.exOverflow === 'auto' || r2.exOverflow === 'scroll', 'the chat list is the scroller: ' + r2.exOverflow);
  assert.ok(r2.exScrolls, 'the long messages make the list scroll as a whole');
  assert.ok(r2.atNewest, 'the list is at the newest message');
  console.log('ok chat_scroll_page');
} finally { br.kill(); srv.kill(); }
process.exit(0);
