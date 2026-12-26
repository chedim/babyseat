// The ship as the home of the page, in headless Chrome on the real host and the real stylesheet (docs/babyide.md, "The ship"): the home is the ship drawn on a real canvas (pixels, a frame well under a long task), a real
// click on a part pushes the component page (the chat with the module as its topic, its reference in the draft), Back returns to the ship, a drag orbits and is not a click, and at rest nothing runs (no long task, no frames).
// The modules are this repository's own (packs and apps, read from the tree). SHOTS=<folder> saves a PNG of the ship and of the component page.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 22000 + Math.floor(Math.random() * 1000), dbg = port + 1000;
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const prof = mkdtempSync(path.join(tmpdir(), 'shippage-'));
// the modules of this tree: a pack per membrane/packs/*.c1f, an app per membrane/apps/*.c1f folder, the engine; the edges are the IMPORT lines
const mods = []; const names = new Set();
const imports = (src) => [...src.matchAll(/^IMPORT\s+(\S+)/gm)].map((m) => m[1]);
for (const f of readdirSync(path.join(repo, 'membrane/packs')).filter((x) => x.endsWith('.c1f'))) { const n = f.slice(0, -4); names.add(n); mods.push({ name: n, kind: 'pack', layer: 1, imports: imports(readFileSync(path.join(repo, 'membrane/packs', f), 'utf8')) }); }
for (const d of readdirSync(path.join(repo, 'membrane/apps')).filter((x) => x.endsWith('.c1f'))) {
  const n = d.slice(0, -4); names.add(n); const src = readdirSync(path.join(repo, 'membrane/apps', d)).filter((x) => x.endsWith('.c1f')).map((x) => readFileSync(path.join(repo, 'membrane/apps', d, x), 'utf8')).join('\n');
  mods.push({ name: n, kind: 'app', layer: 2, imports: imports(src) });
}
for (const n of ['cliffvm', 'graphlink-fs', 'graphlink-os', 'graphlink-http']) { names.add(n); mods.push({ name: n, kind: n === 'cliffvm' ? 'engine' : 'peer', layer: 0, imports: [] }); }
const STATES = ['stable', 'stable', 'stable', 'under construction', 'being rebuilt', 'parked'];
for (const [i, m] of mods.entries()) { m.imports = [...new Set(m.imports.map((x) => (names.has(x) ? x : 'cliffvm')).filter((x) => x !== m.name))]; m.state = STATES[i % STATES.length]; m.note = ''; m.branch = ''; m.since = null; m.doc = null; m.commits = [{ h: 'abc123', s: 'a commit of ' + m.name, at: 1 }]; m.worked_by = []; }
for (const m of mods) m.used_by = mods.filter((x) => x.imports.includes(m.name)).map((x) => x.name);
mods.find((m) => m.name === 'babyide').worked_by = ['babyclaude'];
const DATA = { states: ['stable', 'under construction', 'being rebuilt', 'parked'], workers: [], modules: mods };

const srv = spawn('python3', ['-m', 'http.server', String(port), '--bind', '127.0.0.1'], { cwd: repo, stdio: 'ignore' });
const br = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', `--user-data-dir=${prof}`, '--window-size=1200,800', `--remote-debugging-port=${dbg}`, 'about:blank'], { stdio: 'ignore' });
try {
  let tabs;
  for (let i = 0; i < 50 && !tabs; i++) { await sleep(200); try { const got = await (await fetch(`http://127.0.0.1:${dbg}/json`)).json(); if (Array.isArray(got) && got.some(t => t.type === 'page')) tabs = got; } catch {} }
  const ws = new WebSocket(tabs.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(r => ws.addEventListener('open', r, { once: true }));
  let id = 0; const waiting = new Map();
  ws.addEventListener('message', (m) => { const d = JSON.parse(m.data); if (waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } });
  const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Page.enable');
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__lt = []; try { new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__lt.push(Math.round(e.duration)); }).observe({ type: 'longtask', buffered: true }); } catch {}` });
  await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/tests/js/ship_page.html` });
  const ev = async (expression) => { const v = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }); if (v.result?.exceptionDetails) throw new Error(JSON.stringify(v.result.exceptionDetails).slice(0, 600)); return v.result?.result?.value; };
  const call = (code) => ev(`(async () => JSON.stringify((await (${code})) ?? null))()`).then((x) => JSON.parse(x));
  let r;
  for (let i = 0; i < 150; i++) { await sleep(200); const t = (await ev("document.getElementById('result')?.textContent || ''")) || ''; if (t.startsWith('{') && JSON.parse(t).done) { r = JSON.parse(t); break; } }
  assert.ok(r, 'the page never finished'); assert.equal(r.error, undefined, r.error); assert.deepEqual(r.errors, {});
  const shots = process.env.SHOTS || '';
  const shot = async (name) => { if (!shots) return; const d = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(path.join(shots, name), Buffer.from(d.result.data, 'base64')); };
  const mouse = async (type, x, y, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1, ...extra });

  assert.equal((await call('api.state()')).view, 'ship', 'the ship is home');
  await call(`api.feed(${JSON.stringify(DATA)})`); await sleep(300);
  const info = await call(`(() => { const s = api.ship(); const cv = document.querySelector('canvas.ide-cv'); const r = cv.getBoundingClientRect(); const c = cv.getContext('2d'); const d = c.getImageData(0, 0, cv.width, cv.height).data; let lit = 0; for (let i = 0; i < d.length; i += 4) if (d[i] + d[i + 1] + d[i + 2] > 120) lit++; return { rect: [r.x, r.y, r.width, r.height], lit, last: s.last, parts: s.built.parts.length, hits: s.hits.length }; })()`);
  assert.ok(info.parts >= 40, 'the repository gives many parts: ' + info.parts); assert.ok(info.lit > 5000, 'the ship is drawn: ' + info.lit + ' lit pixels'); assert.ok(info.rect[2] > 600 && info.rect[3] > 300, 'the canvas has room');
  console.log(`    ${info.parts} parts, ${info.last.faces} faces, a frame ${info.last.ms.toFixed(1)} ms (real canvas, ${info.last.W}x${info.last.H})`);
  assert.ok(info.last.ms < 50, 'a frame is under a long task');
  await shot('ship.png');

  // a click (a press that is not a drag) on a part: find the front-most face of a part, on the screen
  const at = await call(`(() => { const s = api.ship(), h = s.hits[s.hits.length - 1], p = h.poly; let x = 0, y = 0; for (let i = 0; i < p.length; i += 2) { x += p[i]; y += p[i + 1]; } x /= p.length / 2; y /= p.length / 2; return { x, y, mi: h.mi, name: s.built.parts[h.mi].m.n, pick: s.pickAt(x, y) }; })()`);
  assert.equal(at.pick, at.mi);
  const R = info.rect, X = R[0] + at.x, Y = R[1] + at.y;
  await mouse('mouseMoved', X, Y, { buttons: 0 }); await sleep(120);
  const hv = await call('api.ship().hover'); assert.equal(hv, at.mi, 'the part under the pointer is lit');
  await mouse('mousePressed', X, Y); await mouse('mouseReleased', X, Y); await sleep(250);
  let st = await call('api.state()');
  assert.equal(st.view, 'now', 'the component page is the Now page'); assert.equal(st.topic, 'IdeModule:' + at.name); assert.equal(st.stack.length, 1); assert.equal(st.back, true);
  const tp = await call('api.topic()'); assert.equal(tp.hidden, false); assert.match(tp.text, new RegExp(at.name.replace(/[-.]/g, '.'))); assert.equal(tp.draft, 'IdeModule:' + at.name + ' ');
  await shot('component.png');
  await call("(() => document.querySelector('button.back').click())()"); await sleep(250);
  st = await call('api.state()'); assert.equal(st.view, 'ship'); assert.equal(st.stack.length, 0); assert.equal((await call('api.topic()')).draft, '');

  // a drag turns the ship and is not a click
  const yaw0 = await call('api.ship().cam.yaw');
  await mouse('mousePressed', R[0] + 200, R[1] + 150); for (let i = 1; i <= 8; i++) await mouse('mouseMoved', R[0] + 200 + i * 20, R[1] + 150); await mouse('mouseReleased', R[0] + 360, R[1] + 150); await sleep(250);
  assert.notEqual(await call('api.ship().cam.yaw'), yaw0, 'the drag turned it'); assert.equal((await call('api.state()')).view, 'ship', 'a drag opens nothing');
  await shot('ship-turned.png');
  // at rest: no long task, and no frame is drawn while nothing changes
  await sleep(300); const d0 = await call('api.ship().last'); await sleep(2500); const d1 = await call('api.ship().last');
  assert.deepEqual(d0, d1, 'at rest nothing is drawn'); assert.equal((await call('window.__lt')).filter((x) => x > 50).length, 0, 'no long task over 50 ms: ' + JSON.stringify(await call('window.__lt')));
  console.log('ok ship page');
} finally { br.kill(); srv.kill(); }
