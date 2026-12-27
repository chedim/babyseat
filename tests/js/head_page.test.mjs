// The head in voice mode in headless Chrome, with the real stylesheet (docs/console-face.md 5g, the operator's layout 2026-12-24): the mic button is where it is in the chat UI
// (the same place on the screen), the conversation and the text box are gone in voice mode, the head is above the mic, and chat mode is back when voice mode stops.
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
  await send('Page.enable');
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__lt = []; try { new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__lt.push(Math.round(e.duration)); }).observe({ type: 'longtask', buffered: true }); } catch (e) {}` });
  await send('Page.navigate', { url: `http://127.0.0.1:${port}/tests/js/head_page.html` });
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
  const near = (a, b, why) => assert.ok(Math.abs(a - b) <= 1, `${why}: ${a} vs ${b}`);
  const golden = JSON.parse(readFileSync(path.join(repo, 'tests/fixtures/face/golden.json'), 'utf8')).frames.baby;
  const shots = process.env.SHOTS || '';           // a folder: a PNG of voice mode (neutral, happy) is saved there
  const size = async (w, h) => { await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false }); await sleep(250); };
  const call = (code) => ev(`(async () => JSON.stringify((await (${code})) ?? null))()`).then((x) => JSON.parse(x));
  const colour = (c) => c === 'rgba(0, 0, 0, 0)' || c === 'transparent';
  // a frame is whatever frame the page draws: the golden of the console's renderer at this grid (the blink tick is the same face with the eyes shut)
  const sameAsConsole = (face, pose) => {
    const want = golden[face.H + ':' + pose]; assert.ok(want, `no golden frame for ${face.H} rows (${pose}): regenerate tests/fixtures/face/golden.json with GRID_H=${face.H} (gen_golden.py)`);
    assert.deepEqual({ g: face.g, a: face.a }, { g: want.g, a: want.a }, `the page's ${face.W} x ${face.H} cells are the console's, pose ${pose}`);
  };
  const sizes = [[1200, 800], [800, 900], [420, 800]]; const seen = [];
  for (const [w, h] of sizes) {
    await size(w, h);
    await call('api.voice(false)'); await call("api.mood('neutral', null)");
    const chat = await call('api.snap()');
    await call('api.voice(true)'); await sleep(300);
    const voice = await call('api.snap()'); const face = await call('api.face()');
    const tag = `${w}x${h}`;
    // chat mode: the conversation fills the column, the text box shows, the head is the backdrop
    assert.equal(chat.ex, 'flex', tag + ': chat mode shows the exchange');
    assert.notEqual(chat.head, 'none', tag + ': chat mode has the head, behind the chat');
    assert.equal(chat.ta, 'visible'); assert.equal(chat.send, 'visible');
    // voice mode: the conversation and the text box are gone, the head takes the place
    assert.equal(voice.ex, 'none', tag + ': voice mode has no exchange'); assert.equal(voice.asks, 'none');
    assert.equal(voice.ta, 'hidden'); assert.equal(voice.send, 'hidden');
    assert.notEqual(voice.head, 'none', tag + ': voice mode shows the head');
    // THE LAYOUT: the mic is at the same place on the screen in both modes, the head is above it and fills the space the conversation had
    near(voice.mic.x, chat.mic.x, tag + ' the mic x'); near(voice.mic.y, chat.mic.y, tag + ' the mic y'); near(voice.mic.w, chat.mic.w, 'the mic width'); near(voice.mic.h, chat.mic.h, 'the mic height');
    assert.ok(voice.head_rect.y + voice.head_rect.h <= voice.mic.y + 1, tag + ': the head is above the mic');
    assert.equal(face.cellsRect.w, voice.head_rect.w, tag + ': the cells take the width of the voice space'); assert.equal(face.cellsRect.h, voice.head_rect.h, tag + ': and its height');
    assert.equal(face.W * 6, face.H * 12, tag + ': the box of cells is square (a cell is 6 x 12 units)');
    // THE GRID FOLLOWS THE SPACE: about 14 px per row, W = 2 H
    const side = Math.min(voice.head_rect.w, voice.head_rect.h);
    assert.equal(face.H, Math.max(16, Math.min(80, Math.floor(side / 14))), tag + ': the rows follow the space');
    assert.equal(face.W, 2 * face.H, tag + ': a cell is twice as tall as wide');
    assert.ok(face.g.every((row) => row.length === face.W), tag + ': every row has W cells');
    assert.equal(face.tag, 'CANVAS', tag + ': the head is a canvas'); assert.ok(face.painted > 500, tag + ': and it is painted (' + face.painted + ' pixels)');
    assert.equal(face.viewBox, `0 0 ${face.W * 6} ${face.H * 12}`);
    // NO FRAME: nothing around the head draws a line, a fill, a shadow or a blur
    for (const k of ['head', 'cells', 'main']) {
      assert.ok(colour(face[k].backgroundColor), `${tag}: ${k} has no background (${face[k].backgroundColor})`); assert.equal(face[k].backgroundImage, 'none', `${tag}: ${k} image`);
      assert.equal(face[k].boxShadow, 'none', `${tag}: ${k} has no shadow`); assert.ok(face[k].backdropFilter === 'none' || face[k].backdropFilter === '', `${tag}: ${k} no blur`);
      assert.ok(face[k].borderTopStyle === 'none' || colour(face[k].borderTopColor), `${tag}: ${k} has no visible border (${face[k].borderTopStyle} ${face[k].borderTopColor})`);
      assert.equal(face[k].outlineStyle, 'none', `${tag}: ${k} has no outline`);
    }
    // THE ART IS NOT SELECTABLE AND TAKES NO INPUT (the caption under it is text and keeps its behaviour): style, select-all, and what is under the middle of the head
    assert.equal(face.input.cellsSelect, 'none', tag + ': the cells cannot be selected'); assert.equal(face.input.text, '', tag + ': the art is pixels, not text');
    assert.equal(face.input.cellsEvents, 'none', tag + ': the cells take no pointer events');
    assert.equal(face.input.cellsDrag, 'none', tag + ': the cells cannot be dragged');
    assert.equal(face.input.selHasRow, false, tag + ': select-all does not copy the art');
    assert.equal(face.input.hitInCells, false, tag + ': nothing in the cells is under the middle of the head');
    assert.equal(face.aFill.toLowerCase(), '#f2b45a', 'the accent cells are the page\'s amber');
    assert.equal(chat.main && (await call('api.face()')).main.backgroundColor !== 'rgba(0, 0, 0, 0)', false);
    await call('api.turn(0, 0)');   // the head faces front here (the idle turn is head_view.test.mjs): the golden frames are the front
    // the cells are the console's, cell for cell, at the grid the page picked (the blink tick is the neutral face with the eyes shut)
    const poses = [];
    for (let k = 0; k < 40 && !poses.length; k++) { const f = await call('api.face()'); const n = golden[f.H + ':neutral'], b = golden[f.H + ':blink']; if (n && JSON.stringify(f.g) === JSON.stringify(n.g)) poses.push('neutral'); else if (b && JSON.stringify(f.g) === JSON.stringify(b.g)) poses.push('blink'); else await sleep(100); }
    assert.ok(poses.length, `${tag}: the page's ${face.H}-row neutral face equals a golden frame of the console's renderer`);
    sameAsConsole(await call('api.face()'), poses[0]);
    seen.push(face.H);
    await call("api.mood('happy', null)"); await sleep(200);
    const happy = await call('api.face()');
    let hp = 'happy'; for (let k = 0; k < 40; k++) { const f = await call('api.face()'); if (JSON.stringify(f.g) === JSON.stringify(golden[f.H + ':happy'].g)) break; await sleep(100); }
    sameAsConsole(await call('api.face()'), hp);
    if (w === 1200) {   // nobody pins the turn: the head sweeps by itself, so the cells change within a few seconds (the idle turn)
      await call('api.clock(true)'); await call('api.turn(null, null)'); const first = JSON.stringify((await call('api.face()')).g); let moved = false;
      for (let k = 0; k < 40 && !moved; k++) { await sleep(250); moved = JSON.stringify((await call('api.face()')).g) !== first; }
      assert.ok(moved, 'the idle turn changes the cells on the page');
      // THE HEAD NEVER HOLDS THE PAGE (operator 2026-12-26: "never freeze"): seconds of idle sweep and of typing into the text box, and no long task (the engine took 400 to 1600 ms a turned frame)
      await call('(window.__lt.length = 0, document.querySelector("textarea").focus(), 0)'); const d0 = (await call('api.face()')).draws;
      for (let k = 0; k < 12; k++) { await send('Input.dispatchKeyEvent', { type: 'keyDown', text: 'a', key: 'a' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'a' }); await sleep(250); }
      const lt = await call('window.__lt'), fr = await call('api.face()');
      assert.ok(fr.draws > d0, 'the head kept turning while typing: ' + (fr.draws - d0) + ' frames'); assert.ok(fr.ms < 30, 'a turned frame is drawn in under 30 ms: ' + fr.ms);
      assert.ok(lt.every((d) => d < 100), 'no long task over 100 ms in 3 s of sweep and typing: ' + lt);
      await call('api.clock(false)'); await call('api.turn(0, 0)');
    }
    if (shots && w === 1200) {
      await sleep(150); const png = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(path.join(shots, 'voice-happy.png'), Buffer.from(png.result.data, 'base64'));
      await call("api.mood('neutral', null)"); await sleep(300); const p2 = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(path.join(shots, 'voice-neutral.png'), Buffer.from(p2.result.data, 'base64'));
    }
    // under a surround (babycode's station: `.nowview[data-surround]`) the head is not shown and nothing is drawn for it; without one it is shown and drawn
    if (w === 1200) {
      await call('api.voice(false)'); await call('api.clock(false)'); await call("api.mood('neutral', null)"); const on = await call('api.hd()'); assert.ok(on.shown && on.headVal, 'without a surround the head is shown and has its value: ' + JSON.stringify(on));
      await call("api.surround('station')"); await sleep(200); const dS = (await call('api.face()')).draws, off = await call('api.hd()'); assert.ok(!off.shown, 'under a surround the head is not shown');
      await call("api.mood('happy', null)"); await sleep(300); assert.equal((await call('api.face()')).draws, dS, 'no head frame is drawn under a surround');
      await call("api.surround(null)"); await sleep(300); const back2 = await call('api.hd()'); assert.ok(back2.shown && back2.headVal, 'the head is back without it: ' + JSON.stringify(back2));
      await call("api.mood('neutral', null)");
    }
    // voice mode off: the page is as it was
    await call('api.voice(false)'); const back = await call('api.snap()');
    assert.ok(back.ex === 'flex'); assert.notEqual(back.head, 'none'); assert.equal(back.ta, 'visible');
    near(back.mic.x, chat.mic.x, tag + ' the mic x after'); near(back.mic.y, chat.mic.y, tag + ' the mic y after');
  }
  assert.equal(r.buttons, 1, 'one mic control');
  assert.ok(new Set(seen).size >= 2, 'the three windows give at least two different grids: ' + seen);
  console.log('head_page ok, grids (rows):', seen.join(', '));
} finally { br.kill(); srv.kill(); await sleep(300); rmSync(prof, { recursive: true, force: true, maxRetries: 50, retryDelay: 200 }); }
