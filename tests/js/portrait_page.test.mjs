// The portrait of a reply in headless Chrome, with the real stylesheet (docs/messenger.md): the face stands BESIDE the reply's bubble, to its left, level with its first line,
// small enough to read as a portrait; SHOTS=<folder> saves a PNG of the chat there.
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
  const rects = await ev(`JSON.stringify({ faces: [...document.querySelectorAll('.nv-face')].map((n) => ({ t: n.textContent, r: n.getBoundingClientRect().toJSON() })), seats: [...document.querySelectorAll('.nv-seat')].map((n) => n.getBoundingClientRect().toJSON()) })`);
  const g = JSON.parse(rects);
  if (shots) { const png = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(path.join(shots, 'portrait.png'), Buffer.from(png.result.data, 'base64')); }
  assert.equal(g.faces.length, 3); assert.equal(g.seats.length, 3);
  assert.deepEqual(g.faces.map((f) => f.t), ['ono', '-_-', 'ouo']);
  g.faces.forEach((f, i) => {
    const s = g.seats[i];
    assert.ok(f.r.x + f.r.width <= s.x + 1, `face ${i} is left of its bubble`);
    assert.ok(f.r.y < s.y + s.height && f.r.y + f.r.height > s.y, `face ${i} is level with its bubble`);
    assert.ok(f.r.width >= 24 && f.r.height >= 16, `face ${i} is big enough to read`);
  });
  console.log('ok portrait_page');
} finally { br.kill(); srv.kill(); await sleep(300); rmSync(prof, { recursive: true, force: true }); }
