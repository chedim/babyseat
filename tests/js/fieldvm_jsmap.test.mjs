// The browser's object model as entities and methods (fieldvm.js), in headless Chrome over the DevTools protocol: any tag, any property,
// a method call as a write, a returned object as an entity, an event as a write. No allow-list.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 20000 + Math.floor(Math.random() * 1000), dbg = port + 1000;
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const prof = mkdtempSync(path.join(tmpdir(), 'fieldvm-'));
const srv = spawn('python3', ['-m', 'http.server', String(port), '--bind', '127.0.0.1'], { cwd: repo, stdio: 'ignore' });
const br = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${prof}`,
  `--remote-debugging-port=${dbg}`, 'about:blank'], { stdio: 'ignore' });
try {
  let tabs;
  for (let i = 0; i < 50 && !tabs; i++) { await sleep(200); try { const got = await (await fetch(`http://127.0.0.1:${dbg}/json`)).json(); if (Array.isArray(got) && got.some(t => t.type === "page")) tabs = got; } catch {} }
  const ws = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(r => ws.addEventListener('open', r, { once: true }));
  let id = 0; const waiting = new Map();
  ws.addEventListener('message', (m) => { const d = JSON.parse(m.data); if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } });
  const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/tests/js/fieldvm_jsmap.html` });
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
  const HTML = 'http://www.w3.org/1999/xhtml', SVG = 'http://www.w3.org/2000/svg', MML = 'http://www.w3.org/1998/Math/MathML';
  // 1. any tag, in the namespace the tag and its parent give
  assert.deepEqual(r.tags.cv, ['canvas', HTML]); assert.deepEqual(r.tags.vid, ['video', HTML]);
  assert.deepEqual(r.tags.poly, ['polygon', SVG], 'a child of an svg is made in the svg namespace');
  assert.deepEqual(r.tags.fo, ['foreignObject', SVG]); assert.deepEqual(r.tags.inFo, ['div', HTML], 'a foreignObject hands its children back to html');
  assert.deepEqual(r.tags.mi, ['mi', MML]); assert.deepEqual(r.tags.upper, ['section', HTML], 'a tag in capitals is the html tag');
  assert.deepEqual(r.cvSize, [64, 32], 'width and height of a canvas are its properties'); assert.equal(r.points, '0,0 5,0 5,5');
  assert.equal(r.stable, true, 'a node is not made again each round');
  // 2. any property
  assert.deepEqual(r.any, { color: 'red', id: 'any1', title: 'T', cls: 'a b', hidden: true, data: '1', aria: 'L', onclick: 'window.__clicked = 1', bold: 'bold', tab: '3' });
  assert.equal(r.img, true); assert.equal(r.link, 'javascript:void(0)'); assert.equal(r.refused, true, 'nothing is refused, so nothing is marked');
  assert.equal(r.shown, true); assert.equal(r.titleCleared, true);
  // 3. methods and entities
  assert.deepEqual([r.ctx.ok, r.ctx.id], [true, 'c1']); assert.match(r.ctx.ref, /^Js:h\d+$/, 'a returned object is an entity');
  assert.equal(r.fill.ok, true); assert.equal(r.fillStyle, '#ff0000'); assert.equal(r.canvasWidth, 64);
  assert.deepEqual(r.canvasIsNode, { $ref: 'DomNode:t:cv' }, 'an element the page made comes back as its DomNode');
  assert.deepEqual(r.focus, [true, true]);
  assert.equal(r.err.ok, false); assert.match(r.err.error, /noSuchMethod/); assert.equal(r.err.id, 'e1');
  assert.equal(r.max, 5); assert.equal(r.innerWidth, 'number'); assert.equal(r.list.isRef, true); assert.equal(r.listLength, 1); assert.equal(r.promise, 7);
  assert.deepEqual(r.json, { a: [1, 2], b: { c: 'd' } }, 'plain data comes back by value'); assert.deepEqual(r.byId, { $ref: 'DomNode:t:any' });
  // 4. events
  assert.deepEqual(r.events, [['keyup', 'q', null], ['dblclick', null, 3]]); assert.equal(r.winEvent, true); assert.equal(r.once, 1, 'listening twice is one listener');
  console.log('fieldvm jsmap: ok');
} finally { br.kill(); srv.kill(); await sleep(300); rmSync(prof, { recursive: true, force: true, maxRetries: 50, retryDelay: 200 }); }
