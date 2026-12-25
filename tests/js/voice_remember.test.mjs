// The page's voice client starts after a load ONLY if voice was on the last time (docs/console-face.md, "Voice starts only when it was on"):
// the browser preference `graphlink.voice.on` in localStorage, written by the mic button's toggle at the moment of the click. A first load and a page
// last used with text only never ask for the microphone, never open it and never start the voice client (counted by what the stub browser was asked, never by time or text).
import assert from 'node:assert/strict';

const KEY = 'graphlink.voice.on';
const url = (n) => new URL(`../../membrane/apps/barest.c1f/ui/voice.js?load=${n}`, import.meta.url).href;
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
const store = new Map();
const calls = { gum: 0 };
let gumFails = false;
const handlers = {};
const def = (k, v) => Object.defineProperty(globalThis, k, { value: v, configurable: true, writable: true });
def('localStorage', { getItem: (k) => (store.has(k) ? store.get(k) : null), setItem: (k, v) => { store.set(k, String(v)); } });
const track = { label: 'Built-in Microphone', stop() {} };
def('navigator', { mediaDevices: {
  getUserMedia: async () => { calls.gum++; if (gumFails) throw new Error('NotAllowedError'); return { getAudioTracks: () => [track], getTracks: () => [track] }; },
  enumerateDevices: async () => [{ kind: 'audioinput', deviceId: 'd1', label: 'Built-in Microphone' }, { kind: 'audiooutput', deviceId: 'o1', label: 'Speakers' }],
} });
def('addEventListener', (type, fn) => { (handlers[type] ||= []).push(fn); });
def('speechSynthesis', { cancel() {}, speak() {}, getVoices: () => [] });
def('fetch', async () => ({ ok: true, status: 200, json: async () => ({ listen: true, speak: true, mic: { client: '' } }) }));

let n = 0;
async function load() {      // a fresh page: a new module instance (its own state), the SAME localStorage
  for (const k of Object.keys(handlers)) delete handlers[k];
  calls.gum = 0;
  const m = await import(url(++n));
  const fed = [];
  const api = m.startVoice({ feed: (...a) => fed.push(a) });
  await sleep(700);        // longer than the page's own 250 ms start timer
  return { api, fed };
}
const gesture = async () => { for (const t of ['pointerdown', 'keydown']) for (const f of handlers[t] || []) f(); await sleep(300); };

// 1. the first load ever: voice is OFF: no microphone is asked for, not even by the first click or key anywhere
{
  const { api } = await load();
  await gesture();
  assert.equal(calls.gum, 0, 'first load: the microphone was asked for');
  assert.equal(api.state().running, false, 'first load: voice is running');
  assert.equal(store.has(KEY), false, 'first load: nothing remembered yet');
}
// 2. the mic button's toggle starts it and REMEMBERS on at the click
{
  const { api } = await load();
  api.toggle();
  await sleep(500);
  assert.equal(store.get(KEY), '1', 'the toggle that starts voice remembers on');
  assert.ok(calls.gum >= 1, 'the toggle asks for the microphone');
  assert.equal(api.state().running, true);
}
// 3. a reload after it was on: voice starts by itself
{
  const { api } = await load();
  assert.ok(calls.gum >= 1, 'remembered on: the page asks for the microphone after the load');
  assert.equal(api.state().running, true, 'remembered on: voice runs after the load');
  // 4. the toggle that stops it remembers off at the click
  api.toggle();
  await sleep(200);
  assert.equal(store.get(KEY), '0', 'the toggle that stops voice remembers off');
  assert.equal(api.state().running, false);
}
// 5. a reload after it was turned off: no microphone, no start, not even on a click or key
{
  const { api } = await load();
  await gesture();
  assert.equal(calls.gum, 0, 'remembered off: the microphone was asked for');
  assert.equal(api.state().running, false, 'remembered off: voice is running');
}
// 6. a start that FAILS (permission refused) does not turn the remembered state off
{
  store.set(KEY, '0');
  gumFails = true;
  const { api } = await load();
  api.toggle();
  await sleep(500);
  assert.equal(api.state().running, false, 'a refused microphone leaves voice off');
  assert.equal(store.get(KEY), '1', 'the click asked for voice: the remembered state stays on until the person turns it off');
  gumFails = false;
}
console.log('voice remember: ok');
process.exit(0);
