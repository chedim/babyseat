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
  for (let i = 0; i < 100 && (await ev("[...document.querySelectorAll('.nv-face:not([hidden])')].filter((n) => n.querySelectorAll('text').length === 32).length")) < 3; i++) await sleep(100);
  const rects = await ev(`JSON.stringify({ faces: [...document.querySelectorAll('.nv-face:not([hidden])')].map((n) => ({ t: n.querySelectorAll('text').length, r: n.getBoundingClientRect().toJSON() })), seats: [...document.querySelectorAll('.nv-seat')].map((n) => n.getBoundingClientRect().toJSON()) })`);
  const g = JSON.parse(rects);
  if (shots) { const png = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(path.join(shots, 'portrait.png'), Buffer.from(png.result.data, 'base64')); }
  assert.equal(g.faces.length, 3); assert.equal(g.seats.length, 3);
    g.faces.forEach((f, i) => {
    assert.equal(f.t, 32, `face ${i}: sixteen rows of two layers of text`);
    const s = g.seats[i];
    assert.ok(f.r.x + f.r.width <= s.x + 1, `face ${i} is left of its bubble`);
    assert.ok(f.r.y < s.y + s.height && f.r.y + f.r.height > s.y, `face ${i} is level with its bubble`);
    assert.ok(f.r.width >= 48 && f.r.height >= 48, `face ${i} is big enough to read`);
  });
  // THE COST, measured: 20 replies of five moods; the time from the write to the last portrait painted, the DOM it holds, and the main thread's long tasks over three idle seconds
  const longs = async (ms) => ev(`new Promise((res) => { let sum = 0, n = 0; const o = new PerformanceObserver((l) => { for (const e of l.getEntries()) { sum += e.duration; n++; } }); o.observe({ entryTypes: ['longtask'] }); setTimeout(() => { o.disconnect(); res(JSON.stringify({ sum, n })); }, ${ms}); })`).then(JSON.parse);
  const idle3 = await longs(3000);
  const words = ['neutral', 'happy', 'worried', 'curious', 'excited'];
  const rows = [{ id: 'b-0', text: 'hello', sent_by: '', at: 1797922000 }, ...Array.from({ length: 20 }, (_, i) => ({ id: 'b-' + (i + 1), text: '', response: 'Answer number ' + (i + 1), sent_by: 'reactor', at: 1797922001 + i, mood: words[i % 5] }))];
  await ev(`window.__t = performance.now(); api.chat(${JSON.stringify(rows)}); 0`);
  let t0 = -1;
  for (let i = 0; i < 300 && t0 < 0; i++) { await sleep(50); const done = await ev("document.querySelectorAll('.nv-face:not([hidden])').length >= 20 && [...document.querySelectorAll('.nv-face:not([hidden])')].every((n) => n.querySelectorAll('text').length === 32 && [...n.querySelectorAll('text')].some((x) => x.textContent.trim() !== ''))"); if (done) t0 = await ev('performance.now() - window.__t'); }
  assert.ok(t0 >= 0, '20 portraits were not drawn in 15 s: ' + await ev("[...document.querySelectorAll('.nv-face:not([hidden])')].map((n) => n.dataset.key.slice(14) + ':' + n.querySelectorAll('text').length + ':' + [...n.querySelectorAll('text')].filter((x) => x.textContent.trim() !== '').length).join(' ')"));
  const dom = await ev("document.querySelectorAll('*').length");
  const faceNodes = await ev("document.querySelectorAll('.nv-face:not([hidden]), .nv-face:not([hidden]) *').length");
  const idle20 = await longs(3000);
  const t1 = await ev(`(async () => { const t = performance.now(); api.mood('surprised'); await new Promise((r) => setTimeout(r, 0)); while (![...document.querySelectorAll('.nv-face:not([hidden])')].pop().querySelector('text').getAttribute('data-x') && false) break; await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); return performance.now() - t; })()`);
  if (shots) { const png = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(path.join(shots, 'portrait-head-20.png'), Buffer.from(png.result.data, 'base64')); }
  console.log(`portrait cost: 20 replies drawn in ${Math.round(t0)} ms; DOM ${dom} nodes (${faceNodes} in the portraits); long tasks over 3 idle s: ${JSON.stringify(idle3)} with 3 replies, ${JSON.stringify(idle20)} with 20; a new mood of the newest ${Math.round(t1)} ms`);
  assert.ok(idle20.sum <= idle3.sum + 100, 'the idle chat does not cost more with 20 portraits than with 3');
  // THE CUT (docs/messenger.md, "The window"): a person writes, the window keeps fewer messages, and every head still on the page belongs to a message still on the page
  const keep = [{ id: 'b-0', text: 'hello', sent_by: '', at: 1797922000 }, ...rows.slice(1, 4), { id: 'b-p', text: 'a boop', sent_by: '', at: 1797922100 }];
  await ev(`api.chat(${JSON.stringify(keep)}); 0`);
  await sleep(1500);
  const orphans = JSON.parse(await ev(`JSON.stringify({ items: [...document.querySelectorAll('[data-key^="DomNode:now:i:"]')].map((n) => n.dataset.key), faces: [...document.querySelectorAll('[data-key^="DomNode:now:f:"]')].map((n) => n.dataset.key).filter((k) => /^DomNode:now:f:[0-9]+$/.test(k)) })`));
  const live = new Set(orphans.items.map((k) => k.slice('DomNode:now:i:'.length)));
  const stray = orphans.faces.filter((k) => !live.has(k.slice('DomNode:now:f:'.length)));
  assert.deepEqual(stray, [], 'a head of a message that is gone stayed on the page: ' + JSON.stringify(stray));
  await ev(`api.chat(${JSON.stringify([...keep, { ...rows[5], id: 'b-q', at: 1797922200 }])}); 0`);
  for (let i = 0; i < 60 && (await ev("document.querySelectorAll('.nv-face:not([hidden])').length")) < 1; i++) await sleep(100);
  assert.ok((await ev("document.querySelectorAll('.nv-face:not([hidden])').length")) >= 1, 'the head of the reply that follows the cut is drawn');
  console.log('ok portrait_page');
} finally { br.kill(); srv.kill(); await sleep(300); rmSync(prof, { recursive: true, force: true }); }
