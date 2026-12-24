// The head in voice mode in headless Chrome, with the real stylesheet (docs/console-face.md 5g, the operator's layout 2026-12-24): the mic button is where it is in the chat UI
// (the same place on the screen), the conversation and the text box are gone in voice mode, the head is above the mic, and chat mode is back when voice mode stops.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 21000 + Math.floor(Math.random() * 1000), dbg = port + 1000;
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const prof = mkdtempSync(path.join(tmpdir(), 'headpage-'));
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
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/tests/js/head_page.html` });
  let r;
  for (let i = 0; i < 150; i++) {
    await sleep(200);
    const v = await send('Runtime.evaluate', { expression: "document.getElementById('result')?.textContent || ''", returnByValue: true });
    const t = v.result?.result?.value || '';
    if (t.startsWith('{') && JSON.parse(t).done) { r = JSON.parse(t); break; }
  }
  ws.close();
  if (process.env.SHOW) console.log(JSON.stringify(r, null, 1));
  assert.ok(r, 'the page never finished');
  assert.equal(r.error, undefined, r.error);
  assert.deepEqual(r.errors, {});
  const near = (a, b, why) => assert.ok(Math.abs(a - b) <= 1, `${why}: ${a} vs ${b}`);

  // chat mode: the conversation fills the column, the text box shows, no head
  assert.equal(r.chat.ex, 'flex', 'chat mode shows the exchange');
  assert.equal(r.chat.head, 'none', 'chat mode has no head');
  assert.equal(r.chat.ta, 'visible'); assert.equal(r.chat.send, 'visible');
  assert.notEqual(r.chat.micShown, 'none', 'the mic shows');
  // voice mode: the conversation and the text box are gone, the head takes the place
  assert.equal(r.voice.ex, 'none', 'voice mode has no exchange'); assert.equal(r.voice.asks, 'none', 'voice mode has no open cards');
  assert.equal(r.voice.ta, 'hidden', 'voice mode has no text box'); assert.equal(r.voice.send, 'hidden', 'voice mode has no Send');
  assert.notEqual(r.voice.head, 'none', 'voice mode shows the head');
  assert.ok(r.voice.head_rect.h > 150, 'the head has room');
  // THE LAYOUT: the mic is at the same place on the screen in both modes, the head is above it
  near(r.voice.mic.x, r.chat.mic.x, 'the mic x'); near(r.voice.mic.y, r.chat.mic.y, 'the mic y');
  near(r.voice.mic.w, r.chat.mic.w, 'the mic width'); near(r.voice.mic.h, r.chat.mic.h, 'the mic height');
  assert.ok(r.voice.head_rect.y + r.voice.head_rect.h <= r.voice.mic.y + 1, 'the head is above the mic');
  assert.equal(r.buttons, 1, 'one mic control');
  assert.equal(r.svg, 'http://www.w3.org/2000/svg', 'the head is an svg');
  // voice mode off: the page is as it was
  assert.equal(r.back.ex, 'flex'); assert.equal(r.back.head, 'none'); assert.equal(r.back.ta, 'visible');
  near(r.back.mic.x, r.chat.mic.x, 'the mic x after'); near(r.back.mic.y, r.chat.mic.y, 'the mic y after');
  console.log('head_page ok');
} finally { br.kill(); srv.kill(); await sleep(300); rmSync(prof, { recursive: true, force: true, maxRetries: 50, retryDelay: 200 }); }
