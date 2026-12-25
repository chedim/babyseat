// The browser's voice client. It is deliberately plain JavaScript: the page's views stay c1f, and this file is the
// one effect that needs the browser's own APIs (microphone, speech recognition, speech synthesis). It reports to the
// seat's VoiceRoom and follows the room's lease, so the Mac and the phone never listen or speak at the same time.
//
// The microphone path is the browser's DEFAULT input: the Mac's own mic when macOS is set that way, the headset's
// when the person made the headset the system input. The room ranks the paths (mac, then phone, then headset) and
// picks who listens; the phone's better phone mic therefore beats a Mac that is stuck on a headset mic.
// Output is the browser's default output; `out` says `headset` when a headset output exists, so the room can prefer
// it while the Mac client wins a tie with the phone.
//
// One writer: a final transcript is POSTed to /membrane/chat/message with via:"web-voice". The browser does NOT speak
// its own answer directly: it watches the chat for new reactor rows and speaks them when the room says it is the
// speaker, so a reply to the phone's words is still spoken on the Mac, and never twice.

const KEY = 'graphlink.voice.client';
const ON = 'graphlink.voice.on';   // the browser's own preference: `1` when voice was on the last time (docs/console-face.md, "Voice starts only when it was on")
const LINE = { off: 'Voice is off', listening: 'Listening', phone: 'The phone is listening', follower: 'The phone has the microphone', noSr: 'This browser has no speech recognition', noMic: 'Click Start voice to allow the microphone' };

let host = null;
let running = false;
let listen = true;
let speak = true;
let speaking = false;
let listening = false;
let mic = 'mac';
let out = 'mac';
let room = '';
let heard = '';
let transcript = '';
let error = '';
let client = '';
let recognizer = null;
let micStream = null;
let micTrack = null;
let micDeviceId = '';
let defaultMic = 'mac';
let chosenMic = 'mac';
let starting = false;
let roomSeen = false;
let lastId = '';
let primed = false;
let heartbeatTimer = null;
let pollTimer = null;
const sayQueue = [];

const headset = /headset|airpods|shokz|bluetooth|beats|buds|wh-|wf-|jabra|plantronics|poly|bose|sony wh|oppo enco|freebuds/i;

/** The audio path of a device label: `mac` for the computer's own mic, `phone` for a phone, `headset` for any headset. */
export function micForLabel(label) {
  const l = String(label || '').toLowerCase();
  if (headset.test(l)) return 'headset';
  if (/(iphone|ipad|android|pixel|galaxy|\bphone\b|tablet)/.test(l) && !/(mac|book|desktop|laptop)/.test(l)) return 'phone';
  return 'mac';
}

/** The output path: any headset output is preferred; otherwise the computer's own output. */
export function outForLabels(labels) {
  return (labels || []).some((l) => headset.test(String(l || '').toLowerCase())) ? 'headset' : 'mac';
}

function feed() {
  if (!host) return;
  const note = running && listen && mic === 'headset' ? ' (system input is the headset; set the Mac mic in macOS for better input)' : '';
  const line = (error ? error : !running ? LINE.off : !listen ? LINE.follower : speaking ? 'Speaking' : listening ? LINE.listening : LINE.listening) + note;
  host.feed('VoicePage:main', 'VoicePage', {
    line, mic, out, room, running, listen, speak, listening, speaking, heard, transcript, error,
  }, true);
}

function label() {
  if (error) return error;
  if (!running) return LINE.off;
  if (!listen) return room ? LINE.follower : 'Waiting for the voice room';
  if (speaking) return 'Speaking';
  if (listening) return 'Listening';
  return LINE.listening;
}

function createRecognizer() {
  const SR = globalThis.SpeechRecognition || globalThis.webkitSpeechRecognition;
  if (!SR) { error = LINE.noSr; feed(); return null; }
  if (recognizer) return recognizer;
  recognizer = new SR();
  recognizer.continuous = true;
  recognizer.interimResults = true;
  recognizer.lang = navigator.language || 'en-US';
  recognizer.onstart = () => { listening = true; error = ''; feed(); };
  recognizer.onresult = (e) => {
    let interim = '', final = '';
    for (let i = e.resultIndex; i < e.results.length; i++) {
      const r = e.results[i];
      if (r.isFinal) final += r[0].transcript;
      else interim += r[0].transcript;
    }
    if (interim.trim()) { transcript = interim.trim(); feed(); }
    if (final.trim()) {
      transcript = final.trim();
      heard = final.trim();
      send(heard);
    }
  };
  recognizer.onerror = (e) => {
    if (e.error === 'not-allowed' || e.error === 'service-not-allowed') error = LINE.noMic;
    else if (e.error !== 'no-speech' && e.error !== 'aborted') error = 'speech: ' + e.error;
    listening = false;
    feed();
  };
  recognizer.onend = () => {
    listening = false;
    if (running && listen && !speaking) setTimeout(startListening, 400);
  };
  return recognizer;
}

async function openMic() {
  if (micTrack && micTrack.readyState === 'live') return micTrack;
  const audio = { echoCancellation: true, noiseSuppression: true, autoGainControl: true };
  if (micDeviceId) audio.deviceId = { exact: micDeviceId };
  micStream = await navigator.mediaDevices.getUserMedia({ audio });
  micTrack = micStream.getAudioTracks()[0] || null;
  if (micTrack?.label) chosenMic = micForLabel(micTrack.label);
  return micTrack;
}

function startListening() {
  if (!running || !listen || speaking || starting) return;
  const r = createRecognizer();
  if (!r) return;
  starting = true;
  openMic().then((track) => {
    let usedTrack = false;
    try {
      // Only engines whose start() takes an argument can be pointed at the chosen device. Chrome's start() is
      // length 0 and always uses the system default; reporting the chosen device there would lie, so report the
      // default instead (the room then ranks a headset default behind the phone).
      if (track && r.start.length >= 1) { r.start(track); usedTrack = true; }
      else r.start();
    } catch (_) {
      try { r.start(); } catch (_) { /* already started */ }
    }
    mic = usedTrack ? chosenMic : defaultMic;
    starting = false;
    feed();
  }).catch(() => {
    starting = false;
    error = LINE.noMic;
    feed();
  });
}

function stopRecognizer() {
  listening = false;
  try { recognizer?.abort(); } catch (_) {}
}

async function probe() {
  try {
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) { error = LINE.noMic; return false; }
    const first = await navigator.mediaDevices.getUserMedia({ audio: true });
    const firstTrack = first.getAudioTracks()[0];
    defaultMic = firstTrack?.label ? micForLabel(firstTrack.label) : 'mac';
    first.getTracks().forEach((t) => t.stop());
    const devices = await navigator.mediaDevices.enumerateDevices();
    const inputs = devices.filter((d) => d.kind === 'audioinput' && d.deviceId);
    // Prefer the computer's own microphone over a headset's, even when macOS made the headset the default input.
    const preferred = inputs.find((d) => micForLabel(d.label) === 'mac') || inputs.find((d) => micForLabel(d.label) === 'phone') || inputs[0];
    micDeviceId = preferred?.deviceId || '';
    chosenMic = preferred?.label ? micForLabel(preferred.label) : defaultMic;
    mic = defaultMic;   // what SpeechRecognition actually hears unless it accepts the chosen track
    out = outForLabels(devices.filter((d) => d.kind === 'audiooutput').map((d) => d.label));
    await openMic();
    return true;
  } catch (e) {
    error = LINE.noMic;
    return false;
  }
}

async function fetchT(url, opts, ms) {
  const c = new AbortController();
  const t = setTimeout(() => c.abort(), ms);
  try { return await fetch(url, { ...opts, signal: c.signal }); }
  finally { clearTimeout(t); }
}

async function heartbeat() {
  if (!running) return;
  const body = { client, kind: 'web', mic, out, listening: listening && !speaking };
  try {
    const r = await fetchT('/membrane/voice/room', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'content-type': 'application/json' }, body: JSON.stringify(body),
    }, 4000);
    if (r.status === 404) { roomSeen = true; listen = true; speak = true; room = 'no room'; feed(); return; }
    if (!r.ok) throw new Error('voice room ' + r.status);
    const j = await r.json();
    roomSeen = true;
    listen = j.listen !== false;
    speak = j.speak !== false;
    if (!speak) {
      sayQueue.length = 0;
      if (speaking) { try { speechSynthesis.cancel(); } catch (_) {} speaking = false; }
    }
    room = j.mic?.client === client ? 'mic' : j.mic?.client ? 'phone' : '';
    if (!listen && listening) stopRecognizer();
    else if (listen && !listening && !speaking) startListening();
    if (error === LINE.noSr || error === LINE.noMic) error = '';
    feed();
  } catch (e) {
    // A transient failure must not turn a FOLLOWER into a second listener (that duplicated every spoken ask).
    // Only a page that never reached a room falls back to listening on its own.
    if (!roomSeen) { listen = true; speak = true; room = ''; }
    feed();
  }
}

async function send(text) {
  transcript = text;
  feed();
  try {
    await heartbeat();
    if (!listen) { feed(); return; }
    const r = await fetch('/membrane/chat/message', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ text, via: 'web-voice' }),
    });
    if (!r.ok) throw new Error('chat ' + r.status);
    feed();
  } catch (e) {
    error = 'The message did not reach the seat: ' + (e.message || e);
    feed();
  }
}

function speakNow(text) {
  const t = String(text || '').trim();
  if (!t || !('speechSynthesis' in globalThis)) return;
  sayQueue.push(t);
  pumpSpeech();
}

// One utterance at a time: a batch of new chat rows is queued, not flushed, so the end of one answer is never cut
// off by the start of the next (the old `cancel()` before every row swallowed half of a long reply).
function pumpSpeech() {
  if (!speak) { sayQueue.length = 0; return; }
  if (speaking || sayQueue.length === 0) return;
  const t = sayQueue.shift();
  speaking = true;
  stopRecognizer();
  feed();
  const u = new SpeechSynthesisUtterance(t);
  u.lang = navigator.language || 'en-US';
  const done = () => {
    speaking = false;
    if (sayQueue.length > 0) { setTimeout(pumpSpeech, 120); feed(); return; }
    if (running && listen) setTimeout(startListening, 300);
    feed();
  };
  u.onend = done;
  u.onerror = done;
  try { speechSynthesis.speak(u); } catch (_) { done(); }
}

async function pollChat() {
  if (!running) return;
  try {
    const r = await fetchT('/membrane/chat/messages?limit=10', { credentials: 'same-origin' }, 5000);
    if (!r.ok) return;
    const j = await r.json();
    const rows = Array.isArray(j.messages) ? j.messages : [];
    let newest = lastId;
    for (const m of rows) {
      const id = String(m && m.id || '');
      const text = String(m && m.response || '').trim();
      if (!id || !text) continue;
      if (!primed) { newest = id; continue; }
      if (id <= lastId) continue;
      if (speak) speakNow(text);
      newest = id;
    }
    lastId = newest;
    primed = true;
  } catch (_) {}
}

async function start() {
  if (running) return;
  running = true;
  error = '';
  client = clientName();
  const ok = await probe();
  if (!ok) { running = false; feed(); return; }
  feed();
  await heartbeat();
  if (running && listen) startListening();
  pollChat();
}

function stop() {
  running = false;
  speaking = false;
  listening = false;
  sayQueue.length = 0;
  stopRecognizer();
  try { micTrack?.stop(); } catch (_) {}
  micTrack = null; micStream = null;
  try { speechSynthesis.cancel(); } catch (_) {}
  // Tell the room at once that this client is no longer a microphone or a speaker. Its heartbeat would have kept
  // it live for 20 s, and the phone would have stayed silent waiting for a page that is no longer listening.
  if (client) {
    fetch('/membrane/voice/room', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ client, kind: 'web', mic: '', out: '', listening: false }),
    }).catch(() => {});
  }
  feed();
}

function clientName() {
  let id = '';
  try { id = localStorage.getItem(KEY) || ''; } catch (_) {}
  if (!id) {
    id = 'web-' + Math.random().toString(36).slice(2, 10);
    try { localStorage.setItem(KEY, id); } catch (_) {}
  }
  return id;
}

/** Whether voice was on the last time this browser used the page. Absent (a first load) or anything else is off. */
function remembered() {
  try { return localStorage.getItem(ON) === '1'; } catch (_) { return false; }
}

/** The person turned voice on or off: keep it for the next load. A start that fails does not call this. */
function remember(on) {
  try { localStorage.setItem(ON, on ? '1' : '0'); } catch (_) {}
}

/** Boot calls this once the host is ready. It starts the microphone by itself only when voice was on the last time. */
export function startVoice(h) {
  host = h;
  feed();
  if (!heartbeatTimer) heartbeatTimer = setInterval(() => { if (running) heartbeat(); }, 2000);
  if (!pollTimer) pollTimer = setInterval(() => { if (running) pollChat(); }, 2000);
  globalThis.GraphLinkVoice = {
    start() { remember(true); return start(); },
    stop() { remember(false); stop(); },
    toggle() { if (running) { remember(false); stop(); } else { remember(true); start(); } },
    state() { return { running, listen, speak, listening, speaking, mic, out, room, heard, transcript, error }; },
    speak: (text) => speakNow(text),
  };
  // Voice was on the last time: start by itself once ready. A browser that requires a gesture for the
  // permission keeps the button, and the first click or key anywhere starts it. When it was off (or this is the
  // first load) nothing here asks for the microphone: only the mic button does.
  if (remembered()) {
    setTimeout(() => { if (!running) start().catch(() => {}); }, 250);
    const kick = () => { if (!running && remembered()) start().catch(() => {}); };
    addEventListener('pointerdown', kick, { once: true, capture: true });
    addEventListener('keydown', kick, { once: true, capture: true });
  }
  return globalThis.GraphLinkVoice;
}
