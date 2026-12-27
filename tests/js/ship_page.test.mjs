// The station around the home panel, in headless Chrome on the real host and the real stylesheet (docs/babyide.md, "The station"): the surround is the station drawn on a real canvas (pixels, a frame well under a long task), the centre panel (the chat)
// floats over it with the station visible on all sides; a real click on a part pushes the component page into the SAME panel (the composer stays empty), Back pops, a drag outside the panel orbits and is not a click, a drag that starts inside the
// panel does not turn the station, and at rest nothing runs (no long task, no frames).
// The modules are this repository's own (packs and apps, read from the tree). SHOTS=<folder> saves station.png, station-selected.png and component.png.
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
const classesOf = (src) => { const m = new Map(); for (const l of src.split('\n')) { const x = /^([A-Z]\w*)\.(\w+) (getter|on-setter)/.exec(l); if (x) { if (!m.has(x[1])) m.set(x[1], new Set()); m.get(x[1]).add(x[2]); } } return [...m].map(([n, g]) => ({ n, g: [...g] })); };
const imports = (src) => [...src.matchAll(/^IMPORT\s+(\S+)/gm)].map((m) => m[1]);
for (const f of readdirSync(path.join(repo, 'membrane/packs')).filter((x) => x.endsWith('.c1f'))) { const n = f.slice(0, -4); names.add(n); mods.push({ name: n, kind: 'pack', layer: 1, imports: imports(readFileSync(path.join(repo, 'membrane/packs', f), 'utf8')), classes: classesOf(readFileSync(path.join(repo, 'membrane/packs', f), 'utf8')) }); }
for (const d of readdirSync(path.join(repo, 'membrane/apps')).filter((x) => x.endsWith('.c1f'))) {
  const n = d.slice(0, -4); names.add(n); const src = readdirSync(path.join(repo, 'membrane/apps', d)).filter((x) => x.endsWith('.c1f')).map((x) => readFileSync(path.join(repo, 'membrane/apps', d, x), 'utf8')).join('\n');
  mods.push({ name: n, kind: 'app', layer: 2, imports: imports(src), classes: classesOf(src) });
}
for (const n of ['cliffvm', 'graphlink-fs', 'graphlink-os', 'graphlink-http']) { names.add(n); mods.push({ name: n, kind: n === 'cliffvm' ? 'engine' : 'peer', layer: 0, imports: [] }); }
const STATES = ['shipping', 'shipping', 'stable', 'stable', 'under construction', 'being rebuilt', 'parked'];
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

  assert.equal((await call('api.state()')).view, 'now', 'the chat is home');
  await call(`api.feed(${JSON.stringify(DATA)})`); await sleep(400);
  assert.equal(await call('api.ship().built.style'), 'cage', 'a fresh page opens in the cage'); await call(`(() => api.pack('NowView:main', 'surround', 'station'))()`); await sleep(500);   // the station tests below start from the outside look
  let cageFs = null;
  let ltFeed = await call('window.__lt.slice()'); assert.ok(ltFeed.every((x) => x < 250), 'laying out the station (a derived camera, 76 rooms) is one task under 250 ms: ' + ltFeed);
  const main = await call(`(() => { const r = document.querySelector('.nv-main').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()`);
  const inMain = (x, y) => x > main[0] && x < main[0] + main[2] && y > main[1] && y < main[1] + main[3];
  const info = await call(`(() => { const s = api.ship(); const cv = document.querySelector('canvas.ide-station'); const r = cv.getBoundingClientRect(); const c = cv.getContext('2d'); const d = c.getImageData(0, 0, cv.width, cv.height).data; let lit = 0; for (let i = 0; i < d.length; i += 4) if (d[i] + d[i + 1] + d[i + 2] > 120) lit++; return { rect: [r.x, r.y, r.width, r.height], lit, last: s.last, parts: s.built.parts.length, hits: s.hits.length }; })()`);
  assert.ok(info.parts >= 40, 'the repository gives many parts: ' + info.parts); assert.ok(info.lit > 5000, 'the station is drawn: ' + info.lit + ' lit pixels'); assert.ok(info.rect[2] >= 1150 && info.rect[3] >= 750, 'the canvas is the whole viewport: ' + info.rect); assert.ok(main[2] < info.rect[2] * 0.7 && main[3] < info.rect[3] * 0.8, 'the panel leaves the station visible around it: ' + main);
  console.log(`    ${info.parts} parts, ${info.last.faces} faces, a frame ${info.last.ms.toFixed(1)} ms (real canvas, ${info.last.W}x${info.last.H})`);
  assert.ok(info.last.ms < 50, 'a frame is under a long task');
  await shot('centre.png');
  const eye0 = await call('(() => { const s = api.ship(); return { dist: s.cam.dist, inside: s.inside(), fov: s.cam.fov }; })()'); assert.equal(eye0.dist, 0, 'the default camera stands in the centre'); assert.ok(eye0.inside && Math.abs(eye0.fov - 1.2) < 1e-9);
  // the OUTSIDE camera (the fitted one: the old orbit view) for the rest: the clearance of the panel and the picking are its guarantees
  await call(`(() => { const s = api.ship(), d1 = 0.03 * s.built.radius; s.touched = true; s.cam = { ...s.fit, u: 1 + Math.log(s.fit.dist / d1) / Math.log((3 * s.fit.dist) / d1) }; s.draw(); })()`); await sleep(200);
  await shot('outside.png'); await shot('station.png');
  // the core is empty on the real page too: no room's drawn faces touch the middle 50% of the centre panel's box (the drawn polygons, not a model of them)
  const behind = await call(`(() => { const s = api.ship(), pr = document.querySelector('.nv-main').getBoundingClientRect(), r = { left: pr.left + pr.width / 4, right: pr.right - pr.width / 4, top: pr.top + pr.height / 4, bottom: pr.bottom - pr.height / 4 }, c = document.querySelector('canvas.ide-station').getBoundingClientRect(); const out = []; for (const h of s.hits) { let x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9; for (let i = 0; i < h.poly.length; i += 2) { x0 = Math.min(x0, h.poly[i] + c.x); x1 = Math.max(x1, h.poly[i] + c.x); y0 = Math.min(y0, h.poly[i + 1] + c.y); y1 = Math.max(y1, h.poly[i + 1] + c.y); } if (x0 < r.right && x1 > r.left && y0 < r.bottom && y1 > r.top) out.push(s.built.parts[h.mi].m.n); } return [...new Set(out)]; })()`);
  assert.deepEqual(behind, [], 'no room is drawn behind the middle 50% of the centre panel: ' + behind);

  // a click (a press that is not a drag) on a part that is not behind the panel: the front-most face of such a part, on the screen
  const hitsAll = await call(`(() => { const s = api.ship(); return s.hits.map((h) => { const p = h.poly; let x = 0, y = 0; for (let i = 0; i < p.length; i += 2) { x += p[i]; y += p[i + 1]; } return { x: x / (p.length / 2), y: y / (p.length / 2), mi: h.mi, name: s.built.parts[h.mi].m.n, pick: s.pickAt(x / (p.length / 2), y / (p.length / 2)) }; }); })()`);
  const deg = (n) => { const m = mods.find((x) => x.name === n); return m.imports.length + m.used_by.length; };
  const at = hitsAll.filter((h) => h.pick === h.mi && !inMain(h.x + info.rect[0], h.y + info.rect[1])).sort((a, b) => deg(b.name) - deg(a.name))[0];
  assert.ok(at, 'a part is visible beside the panel');
  const R = info.rect, X = R[0] + at.x, Y = R[1] + at.y;
  await mouse('mouseMoved', X, Y, { buttons: 0 }); await sleep(120);
  const hv = await call('api.ship().hover'); assert.equal(hv, at.mi, 'the part under the pointer is lit');
  const tip = await call(`(() => { const t = document.querySelector('[role=tooltip]'); if (!t) return null; const r = t.getBoundingClientRect(); return { hidden: t.hidden, shown: getComputedStyle(t).display !== 'none', pe: getComputedStyle(t).pointerEvents, text: t.textContent, x: r.left, y: r.top, w: r.width, h: r.height, vw: innerWidth, vh: innerHeight, hover: api.get('Station:main').hover, desc: !!document.querySelector('canvas.ide-station').getAttribute('aria-describedby') }; })()`);
  assert.ok(tip && tip.shown && !tip.hidden, 'the tooltip is shown on hover'); assert.equal(tip.pe, 'none'); assert.ok(tip.text.startsWith(at.name), tip.text); assert.match(tip.text, /State: .*\nImports: \d+\nImported by: \d+/);
  assert.ok(tip.x >= 0 && tip.y >= 0 && tip.x + tip.w <= tip.vw && tip.y + tip.h <= tip.vh, 'inside the viewport'); assert.equal(tip.hover, at.name, 'Station:main.hover'); assert.ok(tip.desc);
  await shot('tooltip.png');
  // a single click SELECTS (the details on the stack, the camera where it was); a second click on it unselects
  const cam0 = await call('JSON.stringify(api.ship().cam)'); await mouse('mousePressed', X, Y); await mouse('mouseReleased', X, Y); await sleep(250);
  let st = await call('api.state()'); assert.equal(st.stack.length, 1, 'a click selects: the details page is on the stack'); assert.equal(await call('api.ship().v.sel'), at.name, 'the part is selected'); assert.equal(await call('JSON.stringify(api.ship().cam)'), cam0, 'and the camera does not move');
  await mouse('mousePressed', X, Y); await mouse('mouseReleased', X, Y); await sleep(250); st = await call('api.state()'); assert.equal(st.stack.length, 0, 'a click on the selected tile unselects'); assert.equal(await call('api.ship().v.sel'), null);
  // the double-click is the one action: a part with classes is entered (its classes are the rooms, Back and Escape leave), the others open their component page; the list of parts reaches the page without the canvas
  const hasCl = mods.find((m) => m.name === at.name).classes.length > 0;
  const dbl = async () => { await mouse('mouseMoved', X, Y, { buttons: 0 }); await mouse('mousePressed', X, Y, { clickCount: 1 }); await mouse('mouseReleased', X, Y, { clickCount: 1 }); await mouse('mousePressed', X, Y, { clickCount: 2 }); await mouse('mouseReleased', X, Y, { clickCount: 2 }); await sleep(500); };
  await dbl();
  if (hasCl) {
    st = await call('api.state()'); assert.equal(st.topic, 'IdeIn:' + at.name); assert.equal(st.back, true, 'the shell\'s Back is shown inside');
    const inside = await call('api.ship().v.mods.map((m) => m.n)'); assert.deepEqual(inside, mods.find((m) => m.name === at.name).classes.map((c) => c.n), 'the classes are the rooms');
    await shot('inside-map.png');
    await call(`(() => api.pack('DomNode:ide:ship', 'key', { key: 'Escape', time: 1 }))()`); await sleep(400); st = await call('api.state()'); assert.equal(st.topic, 'IdeModule:' + at.name, 'Escape leaves the part (back to selected)'); await call(`(() => api.pack('DomNode:ide:ship', 'key', { key: 'Escape', time: 2 }))()`); await sleep(400); st = await call('api.state()'); assert.equal(st.stack.length, 0, 'the next Escape unselects');
    await call(`(() => api.pack('IdeView:main', 'hit', { n: '${at.name}', t: 5 }))()`); await sleep(300);   // the list of parts: the same write as its button
  }
  st = await call('api.state()');
  assert.equal(st.view, 'now', 'the component page is in the same centre panel'); assert.equal(st.topic, 'IdeModule:' + at.name); assert.equal(st.stack.length, 1); assert.equal(st.back, true);
  const tp = await call(`(() => ({ panel: !!document.querySelector('.ide-topic'), draft: document.querySelector('.nv-box textarea').value }))()`); assert.equal(tp.panel, false, 'no details panel exists: the facts are the hat'); assert.ok(!tp.draft, 'the composer stays empty');
  await shot('component.png'); await shot('popout.png'); await shot('station-selected.png');
  // the Look group holds the Grid chip alone
  const sw = await call(`(() => [...document.querySelectorAll('.ide-corner [role=group] button')].map((b) => [b.textContent, b.getAttribute('aria-pressed')]))()`); assert.deepEqual(sw, [['Grid', 'false']]);
  await call(`(() => api.pack('NowView:main', 'surround', 'building'))()`); await sleep(500); assert.equal(await call('api.ship().built.style'), 'building');
  await shot('switch.png');
  const gp = await call(`(() => { const b = document.querySelector('.ide-corner button[aria-pressed]:not([role]):not(.on)'); const g = [...document.querySelectorAll('.ide-corner button')].find((x) => x.textContent === 'Grid'); const r = g.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, p: g.getAttribute('aria-pressed') }; })()`); assert.equal(gp.p, 'false');
  assert.equal(await call('api.ship().built.frame.faces.some((f) => f.ghost)'), false, 'the grid is off by default, in the building too');
  await mouse('mouseMoved', gp.x, gp.y, { buttons: 0 }); await mouse('mousePressed', gp.x, gp.y); await mouse('mouseReleased', gp.x, gp.y); await sleep(400);
  assert.equal(await call('api.ship().built.frame.faces.some((f) => f.ghost)'), true, 'a click on Grid draws it'); await shot('grid.png');
  await mouse('mousePressed', gp.x, gp.y); await mouse('mouseReleased', gp.x, gp.y); await sleep(300); assert.equal(await call('api.ship().built.frame.faces.some((f) => f.ghost)'), false, 'and a second click takes it off'); await call(`(() => api.pack('NowView:main', 'surround', 'station'))()`); await sleep(400);
  // the centre camera again, turned: a real drag turns the head and leaves the eye; the wheel changes the field of view only
  await call(`(() => { const s = api.ship(); s.cam = s.centre(); s.touched = true; s.draw(); })()`); await sleep(200);
  const inside = await call('({ inside: api.ship().inside(), ms: api.ship().last.ms, faces: api.ship().last.faces })'); assert.ok(inside.inside && inside.faces > 20, 'the centre draws faces: ' + JSON.stringify(inside)); assert.ok(inside.ms < 40, 'a frame from the centre is under 40 ms: ' + inside.ms);
  console.log('    centre: ' + inside.faces + ' faces, a frame ' + inside.ms.toFixed(1) + ' ms');
  const yawC = await call("api.ship().cam.yaw"); await mouse("mousePressed", 700, 80); for (let i = 1; i <= 8; i++) await mouse('mouseMoved', 700 + i * 20, 80); await mouse('mouseReleased', 860, 80); await sleep(200);
  assert.notEqual(await call("api.ship().cam.yaw"), yawC, "a drag turns the head"); assert.equal(await call('api.ship().cam.dist'), 0, 'the eye stays');
  const f0 = await call('api.ship().cam.fov'); await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: 700, y: 80, deltaX: 0, deltaY: -200 }); await sleep(200); assert.ok((await call('api.ship().cam.fov')) < f0, 'the wheel narrows the view'); assert.equal(await call('api.ship().cam.dist'), 0);
  await shot('centre-turned.png');
  await call(`(() => { const s = api.ship(); const d1 = 0.03 * s.built.radius; s.cam = { ...s.fit, u: 1 + Math.log(s.fit.dist / d1) / Math.log((3 * s.fit.dist) / d1) }; s.draw(); })()`); await sleep(200); assert.equal(await call('api.ship().inside()'), false);
  // the style of the surround is chosen from the graph: writing NowView:main.surround redraws the same canvas as the building, with no restart and the selection kept; an unknown value is the station
  await call(`(() => api.pack('NowView:main', 'surround', 'building'))()`); await sleep(500);
  assert.equal(await call('api.ship().v.style'), 'building'); assert.equal(await call('api.ship().built.style'), 'building'); assert.equal(await call('api.ship().v.sel'), at.name, 'the selection stays'); assert.equal((await call('api.state()')).topic, 'IdeModule:' + at.name, 'and the component page stays');
  const bi = await call(`(() => { const s = api.ship(); return { ms: s.last.ms, faces: s.last.faces, floors: Math.max(...s.built.parts.map((p) => s.built.lay[p.m.n].k)) + 1 }; })()`); console.log(`    building: ${bi.faces} faces, a frame ${bi.ms.toFixed(1)} ms, ${bi.floors} floors`);
  await shot('building.png');
  await call(`(() => api.pack('NowView:main', 'surround', 'cage'))()`); await sleep(500);
  assert.equal(await call('api.ship().built.style'), 'cage'); assert.equal(await call('api.ship().inside()'), true, 'the cage starts at the centre');
  const cu = await call(`(() => { const s = api.ship(); return { ms: s.last.ms, faces: s.last.faces, n: s.built.parts.length }; })()`); console.log(`    cage: ${cu.n} parts, ${cu.faces} faces, a frame ${cu.ms.toFixed(1)} ms`); assert.ok(cu.ms < 40);
  await shot('cage1.png');
  await call(`(() => { const s = api.ship(); s.rafKeep = s.raf; s.raf = () => {}; s.set({ ...s.v, mods: s.v.mods.slice(0, 12), depth: 1 }); s.peel.i = 6; s.draw(); })()`); await sleep(100); await shot('peel.png');
  assert.equal(await call('(() => { const s = api.ship(); return [s.cam.dist, s.cam.fov === s.built.fov]; })()').then((x) => JSON.stringify(x)), '[0,true]', 'mid-step the eye is at the origin and the field of view is the wall-fitting one');
  await call(`(() => { const s = api.ship(); s.raf = s.rafKeep; s.peel = null; s.set({ ...s.v, mods: s.v.mods, depth: 0 }); })()`);
  await call(`document.querySelector('.ide-plus').click()`); await sleep(300);
  assert.equal(await call(`(() => { const d = document.querySelector('.ide-dlg-bg'); const r = d.querySelector('[role=dialog]').getBoundingClientRect(); return [d.hidden, Math.abs(r.left + r.width / 2 - innerWidth / 2) < 4]; })()`).then((x) => JSON.stringify(x)), '[false,true]', 'the + button opens the dialog, centred'); await sleep(150); await shot('plus.png');
  await call(`document.querySelector('.ide-dlg-bg [role=dialog] button').click()`); await sleep(300); assert.equal(await call(`document.querySelector('.ide-dlg-bg').hidden`), true, 'cancel closes it');
  await call(`(() => { const s = api.ship(); s.rafKeep = s.raf; s.key({ key: 'ArrowRight', preventDefault() {} }); s.key({ key: 'ArrowRight', preventDefault() {} }); s.draw(); })()`); await sleep(100); await shot('depnav.png');
  assert.ok(await call(`(() => { const s = api.ship(); return !!s.dep; })()`), 'the arrows entered the dependency mode'); await call(`(() => { const s = api.ship(); s.dep = null; })()`);
  const lv = (d, k, names) => call(`(() => { const s = api.ship(); const m = ${JSON.stringify(names)}.map((n, i) => ({ n, l: 1, k: ${JSON.stringify(k)}, s: 'stable', i: [], u: [], w: false, tip: [n] })); s.raf = () => {}; s.set({ mods: m, sel: null, pick: null, depth: ${d}, style: 'cage', grid: false }); s.peel = null; s.draw(); })()`);
  await lv(1, 'class', ['IdeModule', 'IdeCommit', 'IdeWorker', 'IdeRepo', 'IdeBoard', 'IdePlan']); await sleep(100); await shot('cage2.png');
  await lv(2, 'prop', ['name', 'kind', 'path', 'state', 'layer', 'imports', 'used_by', 'worked_by', 'doc', 'dirty', 'commits', 'classes']); await sleep(100); await shot('cage3.png');
  const cg = await call(`(() => { const r = (q) => { const e = document.querySelector(q); if (!e) return null; const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom, d: getComputedStyle(e).display }; }; const m = r('.nv-main'), ic = r('.nv-chat-icon'), vis = getComputedStyle(document.querySelector('.nv-main')).visibility, c = r('.ide-corner'), W = innerWidth, H = innerHeight, top = document.elementFromPoint(W / 2, H / 2); return { m, ic, vis, c, W, H, centre: top && top.className, canvas: top && top.tagName }; })()`);
  assert.equal(cg.vis, 'hidden', 'the chat is hidden by default'); assert.ok(cg.ic && cg.ic.l < 40 && cg.ic.b > cg.H - 40 && cg.ic.r < cg.W * 0.2, 'the chat icon is a rectangle in the bottom-left corner: ' + JSON.stringify(cg.ic)); assert.equal(cg.canvas, 'CANVAS', 'the middle of the screen is the canvas, not the chat: ' + cg.centre);
  assert.equal(cg.c && cg.c.d, 'none', 'the legend, Look, Grid and the filter chips are not shown in the cage view');
  const cgx = await call(`(() => { const r = (q) => { const e = document.querySelector(q); if (!e) return null; const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom, w: b.width, h: b.height, d: getComputedStyle(e).display, fs: getComputedStyle(e).fontSize }; }; return { nav: r('.bar .nav'), rail: r('.nv-rail'), main: r('.nv-main'), topic: r('.ide-topic'), crumb: r('.ide-crumb'), ta: r('.nv-box textarea'), W: innerWidth, H: innerHeight }; })()`);
  { const vis = await call(`[...document.querySelectorAll('button')].filter((b) => ['Home', 'Timeline', 'Map'].includes(b.textContent.trim()) && b.getClientRects().length > 0).map((b) => b.textContent + '@' + (b.parentElement.className || b.parentElement.tagName))`); assert.deepEqual(vis, [], 'no Home / Timeline / Map button is visible in the cage view: ' + vis); }
  assert.equal(cgx.nav.d, 'none', 'no Home / Timeline / Map tabs in the cage view'); assert.ok(cgx.rail && cgx.rail.d !== 'none' && cgx.rail.b <= cgx.H && cgx.rail.t >= 0.6 * cgx.H && cgx.rail.r <= cgx.W && cgx.rail.l >= 80, 'the right-now feed is a strip along the bottom edge, right of the chat icon: ' + JSON.stringify(cgx.rail));
  cageFs = cgx.ta && cgx.ta.fs;
  { const rl = await call(`(() => { const rail = document.querySelector('.nv-rail'), rh = document.querySelector('.nv-rh'), evs = [...document.querySelectorAll('.nv-rail .nv-ev')], cs = getComputedStyle(rail), r = rail.getBoundingClientRect(); const kids = [...rail.children].filter((e) => getComputedStyle(e).display !== 'none'); const need = Math.max(0, ...kids.map((e) => e.scrollWidth)); return { rh: rh ? getComputedStyle(rh).display : 'absent', bg: cs.backgroundColor, bd: cs.borderTopWidth, w: r.width, W: innerWidth, need, evBg: evs.map((e) => getComputedStyle(e).backgroundColor), axis: evs.map((e) => { const c = getComputedStyle(e), b = getComputedStyle(e, '::before'); return { w: c.borderRightWidth, st: c.borderRightStyle, col: c.borderRightColor, dot: b.display, dw: b.width }; }), n: evs.length }; })()`);
    assert.ok(rl.rh === 'none' || rl.rh === 'absent', 'the right-now header is not rendered in the cage: ' + JSON.stringify(rl)); assert.ok(rl.bg === 'rgba(0, 0, 0, 0)' || rl.bg === 'transparent', 'the strip container has no backdrop band: ' + rl.bg); assert.equal(rl.bd, '0px', 'and no border band'); assert.ok(rl.w <= rl.need + 40 && rl.w < rl.W * 0.7, 'its width is its content, not the window: ' + JSON.stringify(rl)); assert.ok(rl.axis.every((x) => x.w === '1px' && x.st === 'solid' && x.col !== 'rgba(0, 0, 0, 0)'), 'every entry sits on the thin vertical AXIS (its right border, a visible colour): ' + JSON.stringify(rl.axis[0])); assert.ok(rl.axis.every((x) => x.dot !== 'none' && parseFloat(x.dw) > 0), 'and has its dot on it'); assert.ok(rl.n === 0 || rl.evBg.every((b) => b !== 'rgba(0, 0, 0, 0)'), 'every entry has its own background: ' + rl.evBg); }
  assert.equal(await call(`!!document.querySelector('.ide-topic')`), false, 'no details panel DOM: the selected part pops out on the grid instead');
  // the canvas stays glued to its container at every size, density and after a resize: its box is the container's box, its bitmap is that box times the density, and a point on a drawn tile is that tile for the pointer
  await lv(0, 'pack', Array.from({ length: 80 }, (_, i) => 'mod' + String(i).padStart(2, '0'))); await sleep(100);   // level 1 with many tiles
  for (const [w, h, dpr] of [[1400, 900, 1], [1100, 800, 1], [900, 600, 1], [1200, 800, 2], [1000, 700, 1], [1440, 900, 2], [1728, 1117, 2], [2560, 1440, 1], [2560, 1080, 1], [3440, 1440, 1], [900, 1200, 1], [1400, 900, 1]]) {
    await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: dpr, mobile: false }); await sleep(500);
    await call(`(() => { api.ship().draw(); })()`); await sleep(100);
    const g = await call(`(() => { const cv = document.querySelector('canvas.ide-station'), r = cv.getBoundingClientRect(), p = (cv.closest('.nv-world') || cv.parentElement).getBoundingClientRect(), s = api.ship(); let pt = null; for (const hh of s.hits) { if (hh.mi < 0) continue; const xs = hh.poly.filter((_, i) => !(i % 2)), ys = hh.poly.filter((_, i) => i % 2), x = (Math.min(...xs) + Math.max(...xs)) / 2, y = (Math.min(...ys) + Math.max(...ys)) / 2, el = document.elementFromPoint(r.left + x, r.top + y); if (el === cv && s.pickAt(x, y) === hh.mi) { pt = { x: r.left + x, y: r.top + y, mi: hh.mi }; break; } } return { box: [r.left, r.top, r.width, r.height], par: [p.left, p.top, p.width, p.height], bmp: [cv.width, cv.height], dpr: devicePixelRatio, W: innerWidth, H: innerHeight, pt }; })()`);
    const ext = await call(`(() => { const s = api.ship(), cv = document.querySelector('canvas.ide-station'); let x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9; for (const h of s.hits) for (let i = 0; i < h.poly.length; i += 2) { x0 = Math.min(x0, h.poly[i]); x1 = Math.max(x1, h.poly[i]); y0 = Math.min(y0, h.poly[i + 1]); y1 = Math.max(y1, h.poly[i + 1]); } const f = s.hits.filter((h) => h.mi >= 0), fx = [Math.min(...f.map((h) => Math.min(...h.poly.filter((_, i) => !(i % 2))))), Math.max(...f.map((h) => Math.max(...h.poly.filter((_, i) => !(i % 2)))))]; return { x0, x1, y0, y1, W: cv.clientWidth, H: cv.clientHeight, fx, last: s.last && [s.last.W, s.last.H] }; })()`);
    assert.ok(Math.abs(ext.last[0] - ext.W) < 1.5 && Math.abs(ext.last[1] - ext.H) < 1.5, 'the picture is the whole canvas: the last frame was drawn at its CSS size (the projection centre is the window centre): ' + JSON.stringify(ext)); assert.equal(await call(`getComputedStyle(document.querySelector('canvas.ide-station')).paddingLeft`), '0px', 'no column is reserved');
    { const anc = await call(`(() => { const out = []; for (let e = document.querySelector('canvas.ide-station'); e && e !== document.documentElement; e = e.parentElement) { const b = e.getBoundingClientRect(), cs = getComputedStyle(e); out.push([e.tagName, Math.round(b.left), Math.round(b.top), parseFloat(cs.paddingLeft) || 0, parseFloat(cs.marginLeft) || 0]); } return out; })()`); assert.ok(anc.every((q) => q[1] === 0 && q[3] === 0 && q[4] === 0 && q[2] === 0), 'no ancestor of the canvas gives it a left offset, padding or margin (the details panel and the chat are overlays): ' + JSON.stringify(anc)); }
    { const sq = await call(`(() => { const s = api.ship(), cv = document.querySelector('canvas.ide-station'), cs = getComputedStyle(cv); let best = null; for (const h of s.hits) { if (h.mi < 0) continue; const xs = h.poly.filter((_, i) => !(i % 2)), ys = h.poly.filter((_, i) => i % 2), w = Math.max(...xs) - Math.min(...xs), hh = Math.max(...ys) - Math.min(...ys), d = Math.hypot((Math.min(...xs) + Math.max(...xs)) / 2 - cv.clientWidth / 2, (Math.min(...ys) + Math.max(...ys)) / 2 - cv.clientHeight / 2); const q = s.built.lay[s.built.parts[h.mi].m.n]; if (q && Math.abs(q.z + 10) < 1e-6 && hh > 0 && d < 0.5 * cv.clientWidth && (!best || w * hh > best.w * best.h)) best = { d, w, h: hh }; } return { box: parseFloat(cs.width), rect: cv.getBoundingClientRect().width, best }; })()`); assert.ok(Math.abs(sq.box - sq.rect) < 1.5, 'the bitmap is not squeezed into a padded content box: ' + JSON.stringify(sq)); assert.ok(sq.best && Math.abs(sq.best.w / sq.best.h - 1) < 0.05, 'a front wall tile is square on the screen (not squeezed): ' + JSON.stringify(sq)); }
    { const px = await call(`(() => { const cv = document.querySelector('canvas.ide-station'), c = cv.getContext('2d'), d = cv.width / cv.clientWidth, at = (x, y) => Array.from(c.getImageData(Math.round(x * d), Math.round(y * d), 1, 1).data.slice(0, 3)), W = cv.clientWidth, H = cv.clientHeight, bg = (p) => Math.abs(p[0] - 10) + Math.abs(p[1] - 15) + Math.abs(p[2] - 22) < 4; let l = false, r = false; for (let y = 0.15 * H; y < 0.85 * H; y += 8) { for (const x of [3, 0.02 * W]) if (!bg(at(x, y))) l = true; for (const x of [W - 4, 0.98 * W]) if (!bg(at(x, y))) r = true; } let lc = 0, rc = 0, n = 0; for (let y = 0.1 * H; y < 0.9 * H; y += 8) { n++; if (!bg(at(0.02 * W, y))) lc++; if (!bg(at(0.98 * W, y))) rc++; } return { l, r, lc: lc / n, rc: rc / n }; })()`); assert.ok(px.l && px.r && px.lc > 0.5 && px.rc > 0.5, 'the left wall is drawn at the left edge of the window and the right wall at the right edge: ' + JSON.stringify(px)); }
    //console.log('   ', w + 'x' + h + '@' + dpr, JSON.stringify(ext));
    const tag = w + 'x' + h + '@' + dpr + ' ' + JSON.stringify(g);
    assert.ok(g.box.every((v, i) => Math.abs(v - [0, 0, g.W, g.H][i]) < 2), 'the canvas is the whole window (the chat, details and the strip overlay it): ' + tag);
 assert.ok(Math.abs(g.bmp[0] - g.box[2] * g.dpr) <= 1 && Math.abs(g.bmp[1] - g.box[3] * g.dpr) <= 1, 'the bitmap is the box times the density: ' + tag);
    assert.ok(g.box[0] >= -1 && g.box[1] >= -1 && g.box[0] + g.box[2] <= g.W + 1 && g.box[1] + g.box[3] <= g.H + 1, 'the canvas is inside the window: ' + tag); assert.ok(g.pt, 'a drawn tile is under a canvas point: ' + tag);
    await mouse('mouseMoved', g.pt.x, g.pt.y, { buttons: 0 }); await sleep(150); assert.equal(await call('api.ship().hover'), g.pt.mi, 'the pointer over a drawn tile hovers that tile: ' + tag);
    { const rt = await call(`(() => { const s = api.ship(), cv = document.querySelector('canvas.ide-station'), r = cv.getBoundingClientRect(); for (const hh of s.hits) { if (hh.mi < 0) continue; const q = s.built.lay[s.built.parts[hh.mi].m.n]; if (!q || Math.abs(q.x - 10) > 1e-6) continue; const xs = hh.poly.filter((_, i) => !(i % 2)), ys = hh.poly.filter((_, i) => i % 2), x = (Math.min(...xs) + Math.max(...xs)) / 2, y = (Math.min(...ys) + Math.max(...ys)) / 2; if (x > 4 && x < cv.clientWidth - 4 && y > 4 && y < cv.clientHeight - 4 && document.elementFromPoint(r.left + x, r.top + y) === cv && s.pickAt(x, y) === hh.mi) return { x: r.left + x, y: r.top + y, mi: hh.mi }; } return null; })()`);
      if (rt) { await mouse('mouseMoved', rt.x, rt.y, { buttons: 0 }); await sleep(150); assert.equal(await call('api.ship().hover'), rt.mi, 'the pointer over a drawn right-wall tile hovers that tile: ' + tag); }
      const em = await call(`(() => { const s = api.ship(), cv = document.querySelector('canvas.ide-station'), r = cv.getBoundingClientRect(); for (let y = 6; y < cv.clientHeight; y += 23) for (let x = 6; x < cv.clientWidth; x += 29) if (s.pickAt(x, y) < 0 && document.elementFromPoint(r.left + x, r.top + y) === cv) return { x: r.left + x, y: r.top + y }; return null; })()`);
      assert.ok(em, 'there is a point on no tile'); await mouse('mouseMoved', em.x, em.y, { buttons: 0 }); await sleep(150); assert.equal(await call('api.ship().hover'), -1, 'a point on no tile hovers nothing: ' + tag); }
    { const cov = await call(`(() => { const s = api.ship(), cv = document.querySelector('canvas.ide-station'), r = cv.getBoundingClientRect(), bad = []; for (const h of s.hits) { if (h.grp == null && h.mi < 0) continue; const xs = h.poly.filter((_, i) => !(i % 2)), ys = h.poly.filter((_, i) => i % 2), x = r.left + (Math.min(...xs) + Math.max(...xs)) / 2, y = r.top + (Math.min(...ys) + Math.max(...ys)) / 2; if (x < 0 || y < 0 || x > innerWidth || y > innerHeight) continue; const e = document.elementFromPoint(x, y); if (e !== cv && !e.closest('.nv-rail')) bad.push([h.grp, h.mi, e.className]); } return bad; })()`); assert.deepEqual(cov, [], 'the hidden chat and its icon cover no list or grid tile: ' + tag); }
    await shot('size-' + w + 'x' + h + '-' + dpr + '.png');
  }
  { // the selected part pops out of its grid in the cage: a hat of info cells (docs/babyide.md, "The selected part pops out"); the picture is the REAL page
    await send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false }); await sleep(300);
    await call(`(() => api.pack('NowView:main', 'surround', 'cage'))()`); await sleep(500); await call(`(() => { const s = api.ship(); s.raf = (f) => requestAnimationFrame(f); s.pending = false; s.invalidate(); })()`);
    await call(`(() => api.pack('IdeView:main', 'hit', { n: ${JSON.stringify(at.name)}, t: 60 }))()`); await sleep(500);
    if ((await call('JSON.parse(window.__host.f.get("IdeView:main")).sel')) !== at.name) { await call(`(() => api.pack('IdeView:main', 'hit', { n: ${JSON.stringify(at.name)}, t: 61 }))()`); await sleep(500); }   // a hit on the selected part would unselect it
    await call(`(() => { const s = api.ship(), v = JSON.parse(window.__host.f.get('DomNode:ide:ship')).ship; v.sub = { mods: Array.from({ length: 69 }, (_, i) => ({ n: 'a_long_member_name_' + i, l: 1, k: i % 3 ? 'getter' : 'setter', s: 'stable', i: [], u: [], w: false })), structure: { groups: [{ key: 'all', label: 'All' }] }, sel: null, info: { cells: [{ t: 'x' }] } }; s.set(v); s.pending = false; s.invalidate(); })()`); await sleep(900);
    const po = await call(`(() => { const s = api.ship(); const hat = s.hits.filter((h) => h.hat), cells = s.hits.filter((h) => h.cell !== undefined), g = s.popGeo; return { style: s.built.style, sel: s.v.sel, k: s.popK, hat: hat.length, cells: cells.length, deps: cells.filter((c) => c.dep).length, panel: !!document.querySelector('.ide-topic'), nearer: g ? g.hats[0].hat[0][2] > g.tile[0][2] || Math.abs(g.hats[0].hat[0][0]) < Math.abs(g.tile[0][0]) : null }; })()`);
    assert.equal(po.style, 'cage'); assert.equal(po.sel, at.name); assert.ok(po.k === 1 && po.hat >= 1 && po.cells >= 8 && po.nearer, 'the selected part popped out with its cells: ' + JSON.stringify(po)); assert.equal(po.panel, false, 'and there is no details panel'); await shot('popout.png'); await shot('popsub.png');
    await call(`(() => api.pack('DomNode:ide:ship', 'key', { key: 'Escape', time: 70 }))()`); await sleep(900); assert.equal(await call('api.ship().popK'), 0, 'Escape retracts the drawer'); assert.equal(await call('api.ship().hits.some((h) => h.hat)'), false);
  }
  await send('Emulation.setDeviceMetricsOverride', { width: 900, height: 600, deviceScaleFactor: 1, mobile: false }); await sleep(300);
  { const m9 = await call(`(() => { const b = document.querySelector('.nv-main').getBoundingClientRect(); return [b.width, b.height, innerWidth, innerHeight]; })()`); assert.ok(m9[0] >= 0.3 * m9[2] && m9[1] >= 0.4 * m9[3], 'the chat box in proportion at 900x600: ' + m9); }
  await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false }); await sleep(300);
  { const key = async (k, text) => { await send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, text }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: k }); await sleep(250); };
    await call(`(() => { const s = api.ship(); s.menu = { g: 1, p: 0 }; s.invalidate(); })()`); await sleep(300); assert.equal(await call('api.ship().menu.g'), 1);
    const vis = () => call(`(() => { const m = document.querySelector('.nv-main'), cs = getComputedStyle(m), r = m.getBoundingClientRect(); return { v: cs.visibility, rect: [r.left, r.top, r.right, r.bottom], W: innerWidth, H: innerHeight, focus: document.activeElement && document.activeElement.tagName, val: document.querySelector('.nv-box textarea').value, count: document.querySelector('.nv-chat-count').textContent }; })()`);
    const canv = () => call(`document.querySelector('canvas.ide-station').focus()`);
    await canv(); let c0 = await vis(); assert.equal(c0.v, 'hidden', 'the chat is hidden by default'); assert.equal(c0.val, '');
    await key(' ', ' '); await sleep(400); let c1 = await vis(); assert.equal(c1.v, 'visible', 'Space opens the chat'); assert.equal(c1.focus, 'TEXTAREA', 'with the focus in the input'); assert.equal(await call('api.ship().menu.g'), 1, 'and moves nothing'); assert.equal(c1.val, '', 'the space itself is not typed');
    { const cx = (c1.rect[0] + c1.rect[2]) / 2, cy = (c1.rect[1] + c1.rect[3]) / 2; assert.ok(Math.abs(cx - c1.W / 2) < 3 && Math.abs(cy - c1.H / 2) < 3, 'the open chat is centred: ' + JSON.stringify(c1.rect)); assert.ok(c1.rect[2] - c1.rect[0] >= 0.3 * c1.W && c1.rect[3] - c1.rect[1] >= 0.35 * c1.H, 'a wide column: ' + JSON.stringify(c1.rect)); }
    await key(' ', ' '); assert.equal((await vis()).val, ' ', 'a space in the chat is a space'); await call(`(() => { const t = document.querySelector('.nv-box textarea'); t.value = ''; t.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape' }); await sleep(400); assert.equal((await vis()).v, 'hidden', 'Escape hides it');
    await canv(); await key('q', 'q'); await sleep(600); const c2 = await vis(); assert.equal(c2.v, 'visible', 'a typed letter opens the chat'); assert.equal(c2.val, 'q', 'with that letter in the input (the first character is not lost)');
    assert.equal(c2.focus, 'TEXTAREA', 'the real focus is in the input (a caret), not on the canvas'); await call(`(() => { const s = api.ship(); s.menu = { g: 1, p: 0 }; s.invalidate(); })()`);
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 }); await sleep(300); const c3 = await vis(); assert.equal(c3.val, '', 'Backspace edits the input'); assert.equal(await call('api.ship().menu.g'), 1, 'and is not home'); assert.equal(c3.focus, 'TEXTAREA');
    await key('z', 'z'); await sleep(200); assert.equal((await vis()).val, 'z', 'typing goes on in the input'); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await sleep(500); assert.equal((await vis()).v, 'hidden', 'Enter sends and the chat hides');
    await call(`(() => { const t = document.querySelector('.nv-box textarea'); t.value = ''; t.dispatchEvent(new Event('input', { bubbles: true })); })()`); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape' }); await sleep(400);
    // the arrow keys reach the canvas whichever element has the focus (real key events): the body (nothing clicked), after a click on a tile, after the chat opened and hid (Escape) and after a send, and not while the shown chat input has the focus
    const arrow = async (name, code) => { await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: name, code: name, windowsVirtualKeyCode: code }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: name, code: name, windowsVirtualKeyCode: code }); await sleep(450); };
    const menu = () => call('JSON.stringify(api.ship().menu)'), blurAll = () => call('(() => { document.activeElement && document.activeElement.blur && document.activeElement.blur(); return document.activeElement.tagName; })()');
    const FR = () => call('JSON.stringify({ g: api.ship().menu.g, p: api.ship().menu.p, c: api.ship().frame.c, r: api.ship().frame.r, l: !!api.ship().listFocus })'), setF = (g, p, c, r) => call(`(() => { const s = api.ship(); s.menu = { g: ${g}, p: ${p} }; s.frame = { c: ${c}, r: ${r} }; s.listFocus = false; s.tape = null; s.invalidate(); })()`);
    const steps = async (tag) => { await setF(1, 0, 0, 0); await sleep(300); const f = async () => JSON.parse(await FR());
      await arrow('ArrowRight', 39); let x = await f(); assert.deepEqual([x.p, x.c, x.r], [0, 1, 0], tag + ': ArrowRight moves the frame one tile'); await arrow('ArrowDown', 40); x = await f(); assert.deepEqual([x.g, x.c, x.r], [1, 1, 1], tag + ': ArrowDown moves it down, no group change'); await arrow('ArrowLeft', 37); await arrow('ArrowUp', 38); x = await f(); assert.deepEqual([x.c, x.r, x.p], [0, 0, 0], tag + ': left and up move it back');
      await setF(1, 0, 5, 0); await arrow('ArrowRight', 39); x = await f(); assert.deepEqual([x.p, x.c], [1, 0], tag + ': right at the last column flips the page'); await arrow('ArrowLeft', 37); x = await f(); assert.deepEqual([x.p, x.c], [0, 5], tag + ': left at the first column flips back');
      await setF(1, 0, 0, 0); await arrow('ArrowLeft', 37); x = await f(); assert.equal(x.l, true, tag + ': left of page 1 column 1 is the list'); await arrow('ArrowDown', 40); x = await f(); assert.equal(x.g, 2, tag + ': down on the list steps the group'); await arrow('ArrowUp', 38); x = await f(); assert.equal(x.g, 1); await arrow('ArrowRight', 39); x = await f(); assert.equal(x.l, false, tag + ': right returns to the grid'); };
    assert.equal(await blurAll(), 'BODY');
    await key(' ', ' '); await sleep(400); { const c = await vis(); assert.equal(c.v, 'visible', 'Space with nothing focused opens the chat'); assert.equal(c.focus, 'TEXTAREA', 'and focuses its input'); assert.equal(c.val, '', 'the space is not typed'); }
    await key(' ', ' '); assert.equal((await vis()).val, ' ', 'a space in the open input is a space'); await call(`(() => { const t = document.querySelector('.nv-box textarea'); t.value = ''; t.dispatchEvent(new Event('input', { bubbles: true })); })()`); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape' }); await sleep(500); await blurAll();
    { const ic = await call(`(() => { const e = document.querySelector('.nv-chat-icon'), cs = getComputedStyle(e), r = e.getBoundingClientRect(), n = e.querySelector('.nv-chat-count'); return { ap: cs.appearance, bg: cs.backgroundColor, w: r.width, h: r.height, text: e.textContent, path: !!e.querySelector('svg path'), tab: e.getAttribute('tabindex'), badge: n ? getComputedStyle(n).display : 'absent' }; })()`); assert.ok(ic.ap === 'none' && ic.bg !== 'rgba(0, 0, 0, 0)', 'the chat control has no default button chrome: ' + JSON.stringify(ic)); assert.ok(ic.path && ic.text === '', 'a drawn glyph and no text label'); assert.ok(Math.abs(ic.w - ic.h) < 1 && ic.w >= 48 && ic.w <= 80, 'a square tile of about one cell'); assert.equal(ic.tab, '-1'); assert.equal(ic.badge, 'none', 'the badge is hidden at 0'); }
    await steps('nothing focused');
    await setF(1, 0, 2, 0); await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await sleep(500); { const sel = await call('api.ship().v.sel'), fn = await call('api.ship().frameName()'); assert.ok(sel && sel === fn, 'Enter selects the framed tile: ' + sel + ' / ' + fn); } await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape' }); await sleep(500);
    { const c = await call(`(() => { const s = api.ship(), r = document.querySelector('canvas.ide-station').getBoundingClientRect(), h = s.hits.find((x) => x.mi >= 0); const xs = h.poly.filter((_, i) => !(i % 2)), ys = h.poly.filter((_, i) => i % 2); return { x: r.left + (Math.min(...xs) + Math.max(...xs)) / 2, y: r.top + (Math.min(...ys) + Math.max(...ys)) / 2 }; })()`); await mouse('mouseMoved', c.x, c.y, { buttons: 0 }); await mouse('mousePressed', c.x, c.y, { buttons: 1, button: 'left', clickCount: 1 }); await mouse('mouseReleased', c.x, c.y, { buttons: 0, button: 'left', clickCount: 1 }); await sleep(500); assert.equal(await call('document.activeElement.tagName'), 'CANVAS', 'a press gives the canvas the focus'); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape' }); await sleep(600); }   // Escape unselects (a selected part makes the arrows its dependency walk)
    await call('(() => { document.activeElement.blur(); })()'); await steps('after a click on a tile'); await call(`(() => { document.querySelector('canvas.ide-station').focus(); })()`);
    await key('z', 'z'); await sleep(300); assert.equal((await vis()).v, 'visible'); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape' }); await sleep(500); assert.equal((await vis()).v, 'hidden'); await steps('after the chat opened and hid');
    { const o = await call(`(() => { const a = document.activeElement, c = getComputedStyle(document.querySelector('canvas.ide-station')); return { tag: a.tagName, st: c.outlineStyle, w: c.outlineWidth }; })()`); assert.equal(o.tag, 'CANVAS', 'the hiding chat gives the focus to the canvas'); assert.ok(o.st === 'none' || o.w === '0px', 'and the canvas draws no focus ring: ' + JSON.stringify(o)); }
    await call(`(() => { const t = document.querySelector('.nv-box textarea'); t.value = ''; t.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await key('z', 'z'); await sleep(300); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await sleep(500); assert.equal((await vis()).v, 'hidden', 'sent: hidden'); await steps('after a send');
    await key('z', 'z'); await sleep(300); assert.equal((await vis()).focus, 'TEXTAREA'); await setF(1, 0, 0, 0); await arrow('ArrowRight', 39); assert.equal(JSON.parse(await FR()).c, 0, 'with the chat open the arrows are the input\'s'); await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape' }); await sleep(500); await call(`(() => { const t = document.querySelector('.nv-box textarea'); t.value = ''; t.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await canv(); await key('Backspace'); await sleep(500); assert.equal(await call('api.ship().menu.g'), 0, 'Backspace on the focused canvas goes home: the first group'); assert.equal((await vis()).v, 'hidden', 'and opens no chat'); }
  await call(`(() => api.pack('NowView:main', 'surround', 'nonsense'))()`); await sleep(400);
  assert.equal(await call('api.ship().built.style'), 'cage', 'an unknown style is the default, the cage'); await call(`(() => api.pack('NowView:main', 'surround', 'station'))()`); await sleep(500);
  { const fsS = await call(`getComputedStyle(document.querySelector('.nv-box textarea')).fontSize`); assert.equal(fsS, cageFs, 'the chat text is the same size in the cage and in the station'); }
  { const mm = await call(`(() => { const b = document.querySelector('.nv-main').getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2, innerWidth / 2, innerHeight / 2]; })()`); assert.ok(Math.abs(mm[0] - mm[2]) < 4 && Math.abs(mm[1] - mm[3]) < 4, 'the station keeps the centre panel'); assert.notEqual(await call(`getComputedStyle(document.querySelector('.ide-corner')).display`), 'none', 'and its corner'); } 
  ltFeed = await call('window.__lt.slice()'); assert.ok(ltFeed.every((x) => x < 400), 'laying out another style is one task under 400 ms: ' + ltFeed);
  const main2 = await call(`(() => { const r = document.querySelector('.nv-main').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()`); assert.deepEqual(main2, main, 'the panel is the same box');
  assert.ok((await call('api.ship().last')).W >= 1150, 'the station stays drawn around it');
  await call("(() => document.querySelector('button.back').click())()"); await sleep(250);
  st = await call('api.state()'); assert.equal(st.view, 'now'); assert.equal(st.stack.length, 0); assert.equal(await call(`document.querySelector('.nv-box textarea').value`), '');

  // a drag that starts on the panel's content (the composer) does not turn the station; one that starts beside it does, and is not a click
  const yaw0 = await call('api.ship().cam.yaw'), cmp = await call(`(() => { const r = document.querySelector('.nv-composer').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`), cx = cmp[0], cy = cmp[1];
  await mouse('mousePressed', cx, cy); for (let i = 1; i <= 8; i++) await mouse('mouseMoved', cx + i * 10, cy); await mouse('mouseReleased', cx + 80, cy); await sleep(200);
  assert.equal(await call('api.ship().cam.yaw'), yaw0, 'the panel does not pass its drags to the station');
  const bx = 40, by = 400; assert.ok(!inMain(bx, by));
  await mouse('mousePressed', bx, by); for (let i = 1; i <= 8; i++) await mouse('mouseMoved', bx + i * 20, by); await mouse('mouseReleased', bx + 160, by); await sleep(250);
  assert.notEqual(await call('api.ship().cam.yaw'), yaw0, 'the drag turned it'); assert.equal((await call('api.state()')).stack.length, 0, 'a drag opens nothing');
  await shot('station-turned.png');
  // readability over the drawing: the chat bubbles, the status line and the composer each sit on their own backing (the page's own surface colour, semi-opaque, blurred): the text colour against that backing composited over the BRIGHTEST backdrop (white) is at least WCAG AA 4.5:1, whatever is drawn behind
  const contrast = await call(`(() => {
    const ex = document.querySelector('.nv-exchange'); const mk = (c, t) => { const d = document.createElement('div'); d.className = c; d.textContent = t; ex.appendChild(d); return d; };
    const els = { seat: mk('nv-seat', 'an answer'), me: mk('nv-me', 'a question'), st: mk('nv-st', 'Answered'), box: document.querySelector('.nv-box textarea') };
    const cx = document.createElement('canvas').getContext('2d', { willReadFrequently: true }); cx.canvas.width = cx.canvas.height = 1;
    const rgba = (c) => { cx.clearRect(0, 0, 1, 1); cx.fillStyle = 'rgba(0,0,0,0)'; cx.fillStyle = c; cx.fillRect(0, 0, 1, 1); const d = cx.getImageData(0, 0, 1, 1).data; return { r: d[0], g: d[1], b: d[2], a: d[3] / 255 }; };
    const lum = ({ r, g, b }) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
    const out = {};
    for (const [k, e] of Object.entries(els)) {
      const cs = getComputedStyle(e), bg = rgba(cs.backgroundColor), fg = rgba(cs.color);
      const over = (c) => ({ r: c.r * bg.a + 255 * (1 - bg.a), g: c.g * bg.a + 255 * (1 - bg.a), b: c.b * bg.a + 255 * (1 - bg.a) });
      const back = over(bg); const bgc = { r: bg.r * bg.a + 255 * (1 - bg.a), g: bg.g * bg.a + 255 * (1 - bg.a), b: bg.b * bg.a + 255 * (1 - bg.a) };
      const l1 = lum(fg), l2 = lum(bgc); out[k] = { alpha: bg.a, blur: cs.backdropFilter || cs.webkitBackdropFilter, ratio: (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05) };
    }
    return out;
  })()`);
  for (const [k, c] of Object.entries(contrast)) { assert.ok(c.alpha >= 0.8, k + ' has its own backing, alpha ' + c.alpha); assert.match(String(c.blur), /blur/, k + ' blurs what is behind it'); assert.ok(c.ratio >= 4.5, k + ' text contrast over a bright backdrop ' + c.ratio.toFixed(2)); }
  const wheel = (x, y, dy) => send('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX: 0, deltaY: dy });
  await call(`(() => { const s = api.ship(), d1 = 0.03 * s.built.radius; s.touched = true; s.cam = { ...s.fit, u: 1 + Math.log(s.fit.dist / d1) / Math.log((3 * s.fit.dist) / d1) }; s.draw(); })()`); await sleep(200);   // (a style change refits to the centre)
  // what receives pointer events (docs/shell-activities.md): over the panel a wheel scrolls the panel's own content and the station does not zoom; over the surround it zooms; a part beside the panel is under the pointer (the canvas is the element there)
  // the panel is invisible where it has no content: the character (the head's box, as head_view.c1f draws it: the whole panel, behind the chat) and the empty chat list let a press, a drag and a wheel through to the station
  await call(`(() => { const m = document.querySelector('.nv-main'); const h = document.createElement('div'); h.className = 'nv-head'; m.insertBefore(h, m.firstChild); return 1; })()`);
  const mid = [main[0] + main[2] / 2, main[1] + main[3] / 2];
  assert.match(String(await call(`(() => { const e = document.elementFromPoint(${mid[0]}, ${mid[1]}); return e && e.className; })()`)), /ide-station/, 'the empty middle of the panel is the station, not an invisible box');
  const hitsNow = await call(`(() => { const s = api.ship(); return s.hits.map((h) => { const p = h.poly; let x = 0, y = 0; for (let i = 0; i < p.length; i += 2) { x += p[i]; y += p[i + 1]; } return { x: x / (p.length / 2), y: y / (p.length / 2), mi: h.mi, name: s.built.parts[h.mi].m.n, pick: s.pickAt(x / (p.length / 2), y / (p.length / 2)) }; }); })()`);
  const under = hitsNow.find((h) => h.pick === h.mi && inMain(h.x + info.rect[0], h.y + info.rect[1]));
  if (under) { const ux = info.rect[0] + under.x, uy = info.rect[1] + under.y; await mouse('mouseMoved', ux, uy, { buttons: 0 }); await sleep(120); assert.equal(await call('api.ship().hover'), under.mi, 'a part under the empty panel is under the pointer'); }
  const z0 = await call('api.ship().cam.dist'); await wheel(mid[0], mid[1], 240); await sleep(250);
  assert.notEqual(await call('api.ship().cam.dist'), z0, 'a wheel over the empty panel zooms the station');
  await call(`(() => { const ex = document.querySelector('.nv-exchange'); for (let i = 0; i < 80; i++) { const d = document.createElement('div'); d.textContent = 'line ' + i; d.style.minHeight = '30px'; ex.appendChild(d); } return ex.scrollHeight; })()`);
  const exb = await call(`(() => { const r = document.querySelector('.nv-exchange').getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()`);
  assert.ok(exb[3] > 100, 'the chat list has a box: ' + exb);
  const lines = await call(`(() => [...document.querySelectorAll('.nv-exchange > div')].map((d) => d.getBoundingClientRect()).filter((r) => r.y > ${exb[1]} + 5 && r.y + r.height < ${exb[1] + exb[3]} - 5).map((r) => [r.x + r.width / 2, r.y + r.height / 2]))()`);
  assert.ok(lines.length >= 3, 'lines are in the chat list: ' + lines.length);
  for (const [px, py] of lines) assert.match(String(await call(`(() => { const e = document.elementFromPoint(${px}, ${py}); return e && e.closest('.nv-main') ? 'in-main' : 'outside:' + e.className; })()`)), /in-main/, 'a chat line takes the pointer');
  const wx = lines[0][0], wy = lines[0][1], dist0 = await call('api.ship().cam.dist'), s0 = await call(`document.querySelector('.nv-exchange').scrollTop`);
  await wheel(wx, wy, -240); await sleep(250);
  assert.notEqual(await call(`document.querySelector('.nv-exchange').scrollTop`), s0, 'the wheel over the panel scrolls the panel');
  assert.equal(await call('api.ship().cam.dist'), dist0, 'and does not zoom the station');
  await wheel(40, 400, 240); await sleep(250);
  assert.notEqual(await call('api.ship().cam.dist'), dist0, 'a wheel over the surround zooms the station');
  const ct = await call(`(() => { const e = document.elementFromPoint(${X}, ${Y}); return e && e.className; })()`);
  assert.match(String(ct), /ide-station/, 'a part beside the panel is under the canvas: ' + ct);
  // at rest: no long task, and no frame is drawn while nothing changes
  await sleep(300); const d0 = await call('api.ship().last'); await sleep(2500); const d1 = await call('api.ship().last');
  assert.deepEqual(d0, d1, 'at rest nothing is drawn'); assert.equal((await call('window.__lt')).length, ltFeed.length, 'no long task at rest, after the one that laid the station out: ' + JSON.stringify(await call('window.__lt')));
  console.log('ok ship page');
} finally { br.kill(); srv.kill(); }
