// The page's bootstrap, the only JavaScript of the barest page besides the shared host (fieldvm.js, next to this file: the DOM mount, the event capture, Fetch/SSE, the clock).
// Everything the person sees is c1f: the view packs of this folder (shell_view.c1f, now_view.c1f; field_view.c1f lives in the extra app apps/field.c1f) run in the page's field engine (WebAssembly).
// This file starts the engine, hands it the seat's packs and facts (`GET /ui/fieldvm`), gives the shell its DOM mount and the page's <html> element, starts the clock, and says
// in plain text when any of that fails (nothing fails silently).
import { start } from './fieldvm.js';
import { startVoice } from './voice.js';

const CLOCK_MS = 100;                       // the page's clock starts at 100 ms; then the shell pack names its period (`Shell:main.clock_ms`, shell_view.c1f) and the host re-arms the timer (fieldvm.js flush)
const app = document.getElementById('app');

function say(text) {
  let p = document.getElementById('boot');
  if (!p) { p = document.createElement('p'); p.id = 'boot'; p.setAttribute('role', 'alert'); document.body.prepend(p); }
  p.setAttribute('role', 'alert');
  p.textContent = text;
}
window.addEventListener('error', (e) => say('The page hit an error: ' + (e.message || e.error)));
window.addEventListener('unhandledrejection', (e) => say('The page hit an error: ' + ((e.reason && e.reason.message) || e.reason)));

// packs that import another pack load after it: a pack that fails is tried again until a round loads none more (what is left is an error, shown by the shell)
function loadPacks(host, packs) {
  let todo = Object.entries(packs);
  for (let more = true; more && todo.length;) {
    const left = [];
    for (const [name, src] of todo) if (host.pack(name, src)) left.push([name, src]);
    more = left.length < todo.length;
    todo = left;
  }
}

// THE PAGE'S OWN FACTS for the graph link (docs/graph-link.md, slice 1): read from the host (what it loaded, the DOM allow-list, its version), plus the device and width classes.
// The width class is written again when the page crosses WIDE_PX (a decision: 700, the value tried); nothing else here runs on a timer.
const WIDE_PX = 700;
function link_facts(host) {
  const ua = navigator.userAgentData && typeof navigator.userAgentData.mobile === 'boolean' ? navigator.userAgentData.mobile : /Mobi|Android|iPhone|iPad/.test(navigator.userAgent);
  const wide = window.matchMedia(`(min-width: ${WIDE_PX}px)`);
  const put = () => host.feed('Host:page', 'Host', { width: wide.matches ? 'wide' : 'narrow' }, true);
  host.feed('Host:page', 'Host', { ...host.describe(), device: ua ? 'mobile' : 'desktop' }, true);
  put();
  wide.addEventListener('change', put);
}

async function sign_in() {
  const r = await fetch('/ui/www/login_view.c1f', { credentials: 'same-origin' });
  if (!r.ok) throw new Error(`the seat's /ui/fieldvm answered 401 and its sign-in screen answered ${r.status}`);
  const mount = document.createElement('div');
  mount.id = 'mount';
  const host = await start(mount);
  loadPacks(host, { login_view: await r.text() });
  host.feed('Login:main', 'Login', { open: true }, true);
  app.replaceChildren(mount);
  host.run_clock(CLOCK_MS);
  window.MEMBRANE_PAGE = host;
}

(async () => {
  const r = await fetch('/ui/fieldvm', { credentials: 'same-origin' });
  if (r.status === 401) return sign_in();                              // no cookie for this machine: the sign-in screen (login_view.c1f, public), a pack of its own
  if (!r.ok) throw new Error(`the seat's /ui/fieldvm answered ${r.status}`);
  const snap = await r.json();
  const mount = document.createElement('div');
  mount.id = 'mount';
  const host = await start(mount);
  if (snap.page) host.set_ns(snap.page);                              // the page's name for the engine: ids with another `<ns>::` prefix are the seat's (docs/graph-link.md 15b)
  loadPacks(host, snap.packs || {});
  for (const e of snap.entities || []) host.feed(e.eid, e.cls, e.props, true);
  host.page.set('DomNode:page:html', document.documentElement);     // the theme: the shell writes `data-theme` on it (an allow-listed attribute)
  host.track_typing();                                                // a printable key with nothing to take it goes to the composer (Shell:main.typed, now_view.c1f)
  host.track_hidden();                                                // Conn:page.hidden: the polls pause in a hidden tab
  link_facts(host);                                                   // Host:page: what the page holds, for the link pack (link_view.c1f) to tell the seat
  host.feed('Shell:main', 'Shell', { tz: -new Date().getTimezoneOffset() * 60, load_errors: host.errors }, true);
  host.feed('Shell:main', 'Shell', { open: true }, true);
  app.replaceChildren(mount);
  host.run_clock(CLOCK_MS);
  host.start_link();                                                  // the graph link (fieldvm.js `Link`): subscriptions of the seat's values, one frame per flush to /ui/link; it does not start on an engine without the hooks
  window.MEMBRANE_PAGE = host;                                        // for tests and the console
  startVoice(host);                                                   // the browser's voice client (ui/voice.js): the Mic bar and the VoicePage entity
})().catch((e) => say('The page could not start: ' + (e && e.message ? e.message : e)));
