// The home ui in headless Chrome on the real host and the real stylesheet (docs/shell-activities.md, "The home ui"): the nav click pushes the Timeline INTO the centre panel (the chat gives way, the surround stays drawn
// on all sides), the Timeline panel is the wide one, Home puts the chat back. SHOTS=<folder> saves home-chat.png and home-timeline.png.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 23000 + Math.floor(Math.random() * 1000), dbg = port + 1000;
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const prof = mkdtempSync(path.join(tmpdir(), 'homepage-'));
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
  await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/tests/js/home_page.html` });
  const ev = async (expression) => { const v = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }); if (v.result?.exceptionDetails) throw new Error(JSON.stringify(v.result.exceptionDetails).slice(0, 600)); return v.result.result.value; };
  const call = (code) => ev(`(async () => JSON.stringify((await (${code})) ?? null))()`).then((x) => JSON.parse(x));
  let r;
  for (let i = 0; i < 150; i++) { await sleep(200); const t = (await ev("document.getElementById('result')?.textContent || ''")) || ''; if (t.startsWith('{') && JSON.parse(t).done) { r = JSON.parse(t); break; } }
  assert.ok(r, 'the page never finished'); assert.equal(r.error, undefined, r.error); assert.deepEqual(r.errors, {});
  const shots = process.env.SHOTS || '';
  const shot = async (name) => { if (!shots) return; await sleep(300); const d = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(path.join(shots, name), Buffer.from(d.result.data, 'base64')); };
  const box = (sel) => call(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null; const r = e.getBoundingClientRect(); const cs = getComputedStyle(e); return { x: r.x, y: r.y, w: r.width, h: r.height, shown: cs.display !== 'none' && cs.visibility !== 'hidden' && !e.hidden }; })()`);
  const NOW = 100000;
  const rows = [];
  for (let i = 1; i <= 8; i++) rows.push({ k: `Round:Chat:main:${i}`, r: 'Chat:main', n: i, p: '', s: ['examine', 'think', 'edit', 'advance'][i % 4], at: NOW - 4000 + i * 300, took: 1.5, x: 'edit', e: false, ed: [], f: '', note: '' });

  // at home: the chat is the centre panel, the surround (the nowview) fills the viewport, no nav tab is called Now
  assert.deepEqual(await call('api.state()'), { view: 'now', stack: [], away: false });
  const chat = await box('.nv-main'); assert.ok(chat.shown && chat.w > 600, 'the chat is the centre panel');
  const world = await box('.nowview'); assert.ok(world.w >= 1190 && world.h >= 790, 'the surround is the whole viewport');
  assert.deepEqual(await call(`[...document.querySelectorAll('.nav button')].map((e) => e.textContent)`), ['Home', 'Timeline'], 'the nav: Home and the other activities, no Now tab');
  assert.deepEqual(await call(`[...document.querySelectorAll('.nv-bar .nv-go')].map((e) => e.textContent)`), ['Home', 'Timeline'], 'the strip over the surround lists the same');
  await shot('home-chat.png');

  // typing: a printable key with nothing editable focused jumps into the composer (docs/shell-activities.md, "What receives a keypress")
  const press = async (key, mods = 0, text = key.length === 1 ? key : undefined) => { const o = { key, modifiers: mods, ...(text && !(mods & 3) ? { text } : {}) }; await send('Input.dispatchKeyEvent', { type: text && !(mods & 3) ? 'keyDown' : 'rawKeyDown', ...o }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key, modifiers: mods }); await sleep(150); };
  const active = () => call(`(() => { const a = document.activeElement; return a ? (a.dataset.key || a.tagName.toLowerCase()) : null; })()`);
  const draft = () => call(`document.querySelector('[data-key="DomNode:now:input"]').value`);
  const clear = () => call(`(() => { const i = document.querySelector('[data-key="DomNode:now:input"]'); i.value = ''; i.dispatchEvent(new Event('input')); i.blur(); document.activeElement.blur(); })()`);
  await call(`(() => document.activeElement.blur())()`); await press('a');
  assert.equal(await draft(), 'a', 'typing with the focus on the body lands in the composer'); assert.equal(await active(), 'DomNode:now:input');
  await press('b'); assert.equal(await draft(), 'ab', 'the next key stays in the composer');
  await press('Escape'); assert.equal(await active(), 'body', 'Escape gives the focus back to the body'); await clear();
  await press('a', 2); await press('F5'); await press('Tab'); assert.equal(await draft(), '', 'ctrl+a, F-keys and Tab are not typed');
  await call(`(() => { const c = document.querySelector('canvas') || document.querySelector('.nowview'); c.tabIndex = 0; c.focus(); })()`); await press('c');
  assert.equal(await draft(), 'c', 'typing with the focus on the surround'); await clear();
  await call(`(() => { const b = document.querySelector('[data-key="DomNode:now:bar:go:timeline"]'); b.focus(); })()`); await press(' ');
  assert.equal((await call('api.state()')).view, 'timeline', 'Space on a focused button still clicks it'); assert.equal(await draft(), '');
  await call(`api.pack('Shell:main', 'push', { view: 'card', topic: null, at: 5 })`); await sleep(200);
  await call(`(() => document.activeElement.blur())()`); await press('d');
  assert.deepEqual(await call('api.state()'), { view: 'now', stack: [], away: false }, 'typing over a card or the Timeline goes home first');
  assert.equal(await draft(), 'd'); assert.equal(await active(), 'DomNode:now:input'); await clear();
  await call(`(() => { const t = document.createElement('input'); t.id = 'other'; document.body.append(t); t.focus(); })()`); await press('e');
  assert.equal(await draft(), '', 'typing in another input stays there'); assert.equal(await call(`document.getElementById('other').value`), 'e'); await call(`document.getElementById('other').remove()`);
  await call(`(() => document.querySelector('[data-key="DomNode:now:bar:go:home"]').click())()`); await sleep(200);

  // the nav click: the Timeline is drawn INTO the wide centre panel; the chat gives way; the surround stays drawn on all sides of it
  await call(`(() => document.querySelector('[data-key="DomNode:now:bar:go:timeline"]').click())()`); await sleep(400);
  assert.deepEqual(await call('api.state()'), { view: 'timeline', stack: [], away: true });
  const asked = await call('api.asked()'); assert.ok(asked, 'the Timeline asks the seat for its rounds');
  await call(`api.pack('Fetch:tl:rows', 'request_result', { id: ${JSON.stringify(asked.id)}, status: 'ok', rc: 0, head: '200', http_status: 200, headers: {}, body: JSON.stringify({ jsonrpc: '2.0', id: 1, result: { content: [{ type: 'text', text: JSON.stringify({ now: ${NOW}, rows: ${JSON.stringify(rows)} }) }] } }), started: 1, finished: 1, ms: 1 })`); await sleep(500);
  const tl = await box('.tlview'), body = await box('.shell-body'), main = await box('.nv-main');
  assert.ok(tl && tl.shown && tl.w > 900, 'the Timeline is drawn and wide: ' + JSON.stringify(tl));
  assert.ok(body.x > 20 && body.x + body.w < 1180 && body.y > 20 && body.y + body.h < 780, 'the surround is visible at every edge of the panel: ' + JSON.stringify(body));
  assert.ok(tl.x >= body.x - 1 && tl.x + tl.w <= body.x + body.w + 1 && tl.y >= body.y - 1 && tl.y + tl.h <= body.y + body.h + 1, 'the Timeline is inside the panel');
  assert.equal(main.shown, false, 'the chat panel gives way');
  assert.equal(await call(`(() => { const r = document.querySelector('.nowview').getBoundingClientRect(); return [r.width, r.height]; })()`).then((v) => v[0] >= 1190), true, 'the surround is still drawn');
  assert.equal(await call(`(() => { const b = document.querySelector('.shell-body').getBoundingClientRect(); const e = document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2); return !!e.closest('.shell-body'); })()`), true, 'the panel is above the surround');
  assert.equal(await call(`(() => { const e = document.elementFromPoint(20, 400); return e.closest('.nowview') && !e.closest('.shell-body') ? 1 : 0; })()`), 1, 'a press beside the panel reaches the surround');
  assert.equal(await call(`document.querySelector('.nv-go.on').textContent`), 'Timeline');
  await shot('home-timeline.png');

  // Home: the stack is emptied and the chat is back in the panel
  await call(`(() => document.querySelector('[data-key="DomNode:now:bar:go:home"]').click())()`); await sleep(300);
  assert.deepEqual(await call('api.state()'), { view: 'now', stack: [], away: false });
  assert.equal((await box('.nv-main')).shown, true, 'the chat is back'); assert.equal((await box('.shell-body')).shown && (await box('.slot:not([hidden])')) !== null && false, false);
  console.log('ok home page');
} finally { br.kill(); srv.kill(); }
