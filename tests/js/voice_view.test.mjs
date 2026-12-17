// The voice bar as a c1f view pack (membrane/apps/barest.c1f/voice_view.c1f), on the wasm engine in Node: the page's VM with
// `dom`, `fetch`, `shell_view` and `voice_view`. The test plays the host (a DomNode click is a write) and feeds the `VoicePage`
// state that ui/voice.js writes. Asserted: the bar, its one button, the state it draws, and the call into `Js:GraphLinkVoice`.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const DOM = "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n";
const PACKS = { shell_view: read('../../membrane/apps/barest.c1f/shell_view.c1f'), voice_view: read('../../membrane/apps/barest.c1f/voice_view.c1f') };

const T0 = 1_000_000;
const f = new Field();
f.set_pack('dom', DOM); f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
for (const [n, s] of Object.entries(PACKS)) f.set_pack(n, s);
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the packs load');

let t = T0, log = [];
const flush = () => { const o = JSON.parse(f.drain()); log.push(...o.writes); return o.writes; };
const get = (e) => JSON.parse(f.get(e));
const feed = (e, cls, props) => { if (f.get(e) === 'null') f.load(e, cls, '{}'); for (const [k, v] of Object.entries(props)) f.write(e, k, JSON.stringify(v ?? null), t); return flush(); };
const write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), t); return flush(); };

feed('Shell:main', 'Shell', { view: 'chat' });
feed('Shell:main', 'Shell', { open: true });

const bar = get('DomNode:voice');
assert.equal(bar.parent, 'DomNode:shell:root');
assert.equal(bar.class, 'voicebar');
assert.equal(get('DomNode:voice:toggle').text, 'Start voice');
assert.equal(get('DomNode:voice:line').text, 'Voice is off');
assert.equal(get('DomNode:voice:mic').text, 'mic: —');
assert.equal(get('DomNode:voice:out').text, 'out: —');
assert.equal(get('DomNode:voice:room').text, 'room: —');

feed('VoicePage:main', 'VoicePage', { line: 'Listening', running: true, mic: 'mac', out: 'headset', room: 'mic', listen: true, speak: true, listening: true });
assert.equal(get('DomNode:voice:toggle').text, 'Stop voice');
assert.equal(get('DomNode:voice:line').text, 'Listening');
assert.equal(get('DomNode:voice:mic').text, 'mic: mac');
assert.equal(get('DomNode:voice:out').text, 'out: headset');
assert.equal(get('DomNode:voice:room').text, 'room: mic');

log = [];
write('DomNode:voice:toggle', 'clicked', t);
const call = log.find((w) => w.eid === 'Js:GraphLinkVoice' && w.prop === 'call');
assert.ok(call, 'a click calls the page global');
assert.equal(call.new.method, 'toggle');

feed('VoicePage:main', 'VoicePage', { line: 'The phone is listening', running: true, mic: 'headset', out: 'headset', room: 'phone', listen: false, speak: false, listening: false });
assert.equal(get('DomNode:voice:line').text, 'The phone is listening');
assert.equal(get('DomNode:voice:mic').text, 'mic: headset');
assert.equal(get('DomNode:voice:room').text, 'room: phone');

console.log('voice_view: ok');
