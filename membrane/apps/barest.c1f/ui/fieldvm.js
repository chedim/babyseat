// The field engine in the page: the same Rust VM as the seat (getters, setters, `.c1f` packs, imports), compiled
// to WebAssembly (fieldvm_core.js / fieldvm_core_bg.wasm, built by scripts/build_wasm.sh).
//
// The DOM is a mount of the field: every `DomNode:<key>` entity is an element, keyed by its id.
//   tag     the element's tag (any tag; `div` when none), set when the element is made
//   text    its text (textContent); `innerHTML` is the element's property like any other
//   parent  the DomNode it sits in (the mount's root when empty)
//   class, title, hidden, style, src, href, onclick ...: any other property is the element's own property, or its attribute (no table, nothing refused)
//   scene: on a canvas, the page's 3D view (scene.js) draws {peers: [{id, title, n, bad, sub}], edges: [{a, b, w}], pulses: [{k, a, b}], follow}; `avoid` names the DomNode whose box nothing is drawn under; a click on a peer is written back as `picked` {id, time}.
//   ship: on a canvas, the page's project-as-a-ship (ship_canvas.js) draws {mods: [{n, l, k, s, i, u, w, d}], sel, pick} in 3D; the part under the pointer is written back as `hovered` {id, time} only when it changes (id null: none); a double-click on a part is written back as `opened` {id, time}; a press on a part is written back as `picked` {id: the module's name, time} (id null: empty space); null clears it
//   head: on a canvas, the page's head (head_canvas.js) draws {K, ck, W, H, vb, P, yaw, pitch, fill}: the character's constants, its grid, the pose and the turn a pack decided; null clears it
//   measure: true makes the host report the element's box as `size` {w, h} (whole pixels) when it is first seen and each time it changes (a ResizeObserver); false stops it
//   value, focused: a pack's write sets the element's value / focus (no echo; the user's caret is not clobbered)
// Any tag is an element (svg and math start their namespace, their children inherit it). `call` / `get` / `set` / `listen` on a DomNode or on a `Js:` entity reach the element's methods and any JavaScript object (below).
// Events are written back: pointerdown/pointermove (button held)/pointerup -> `pointer` {type, x, y, w, h, buttons, time} (x, y in the element's box); wheel (on an `svg` element only: the browser scrolls everything else natively) -> `wheel` {dy, x, y, w, h, time}; click -> `clicked` (time); input -> `value`; submit -> `submitted` (time); keydown ->
// `key` {key, shift, ctrl, composing, time}; focus/blur -> `focused` (bool); scroll -> `scroll` {top, height, client}.
// A pack writes `scroll` {top: n} or 'end' to scroll an element (applied after the round's other writes; the measured scroll is written back).
// `before` (a sibling DomNode eid) puts a node above that sibling; writing it again moves the node. A round's DOM writes are applied together, in one frame.
// A pack's `retire = true` on any entity removes it from the engine (as the seat's does); a DomNode's element leaves the page with the elements under it.
// Explicit drivers, called by the mount: `run_clock(ms)` / `stop_clock()` tick the field; `track_hidden()` keeps `Conn:page.hidden` (bool).
//
// The page's own DOM links in too (`link`): each element of the page (open shadow roots included) is a
// `DomNode:page:#<id>` entity (`DomNode:page:<n>` without an id) with page=true and its tag, parent, id, direct text
// and allow-listed attributes, kept in step as the page changes (an element that appears is born whole, a change is a
// write, a removal leaves the field). Packs read it, place their nodes in it (parent = a page node) and write to it.
//
// Data enters as writes (`feed`): an entity is made empty, then each field is written, so the views' setters
// fire on it (a birth's own getters compute silently, as everywhere).
import init, { Field } from './fieldvm_core.js';
import { WASM_VERSION } from './fieldvm_version.js';
import { Scene } from './scene.js';
import { HeadCanvas } from './head_canvas.js';
import { ShipCanvas } from './ship_canvas.js';
import { ChatHide } from './chat_hide.js';

export const DOM_PACK = "PACK dom 1\n-- the page's DOM as entities: DomNode:<key>\nDomNode.tag getter: this.tag or 'div'\n";

export const FETCH_PACK = "PACK fetch 1\nRESIDENT Fetch\n-- THE OUTBOUND HTTP DRIVER's class (cliffvm:src/fetch.rs): `Fetch:<x>.request = {id, url, ...}` is the effect, `request_result` the receipt\n-- ({id, status, rc, head, http_status, headers, body}). A pack that makes a call IMPORTs this pack and adds its own getters/setters.\nFetch.kind getter: 'fetch'\n";

// THE DOM IS REFLECTED, NOT FILTERED (operator, 2026-11-30: "the model should be able to do through cliff anything that JS can"): a DomNode is any element, every property of it is the element's own
// property (or its attribute where it has none), a method is a write (`call`), an object a method returns is an entity (`Js:h<n>`), an event is a write (`listen`). There is no table of tags or
// attributes and nothing is refused. What a pack may do in the page is what JavaScript may do: the authority of the page (its cookie, its seat token) is the page's, not a list's.
const HTML_NS = 'http://www.w3.org/1999/xhtml', SVG_NS = 'http://www.w3.org/2000/svg', MML_NS = 'http://www.w3.org/1998/Math/MathML';
const VALUE_TAGS = new Set(['input', 'textarea', 'select']);          // `value` is a property there
// the properties the HOST owns on a DomNode (a pack's write of one is no element property): what the host reads, and what it writes back
const HOST_PROPS = new Set(['tag', 'parent', 'before', 'text', 'reload', 'copy', 'focused', 'scroll', 'call', 'get', 'set', 'listen', 'event', 'call_result', 'get_result', 'set_result', 'listen_result',
  'clicked', 'submitted', 'key', 'pointer', 'wheel', 'error', 'retire', 'measure', 'size', 'scene', 'head', 'ship', 'avoid', 'picked', 'hovered', 'opened', 'flagged']);
const JS = 'Js:';
const JS_VERBS = new Set(['call', 'get', 'set', 'listen']);

// ---- THE GRAPH LINK, SLICE 1 (#1143, docs/graph-link.md): what this page can do, told to the seat (link_view.c1f writes it as `Vm:<ns>.caps`). Read from what the host really holds, never hand-written. ----
/** A pack's header facts: `PACK <name> <major>` and its `IMPORT <name> <major>` lines, in order. */
export function pack_facts(src) {
  const text = String(src), head = /^PACK\s+(\S+)\s+(\d+)/m.exec(text);
  const imports = [...text.matchAll(/^IMPORT\s+(\S+)\s+(\d+)/gm)].map(m => ({ pack: m[1], major: Number(m[2]) }));
  return { pack: head ? head[1] : null, major: head ? Number(head[2]) : null, imports };
}
/** The transitive closure of a pack's imports over the packs given ({name: pack_facts}): every {pack, major} it needs, in discovery order, itself left out. A pack nobody loaded is still named (it is needed). */
export function closure(name, facts) {
  const out = [], seen = new Set([name]), todo = [...(facts[name] ? facts[name].imports : [])];
  while (todo.length) {
    const i = todo.shift();
    if (seen.has(i.pack)) continue;
    seen.add(i.pack); out.push(i);
    if (facts[i.pack]) todo.push(...facts[i.pack].imports);
  }
  return out;
}
/** Which VMs may run a pack: those whose `provides` ({pack, major} list) hold every pack of its closure. `vms` is {name: provides}. Returns {vms: [names], conflict: [...]}: when NO single VM can,
 *  `conflict` is {vm: [the packs of the closure it lacks]}, so a refusal can name the imports that cannot meet (docs/graph-link.md, "Placement by imports"). */
export function eligible(needs, vms) {
  const has = (prov, n) => prov.some(p => p.pack === n.pack && p.major === n.major);
  const ok = Object.entries(vms).filter(([, prov]) => needs.every(n => has(prov, n))).map(([v]) => v);
  if (ok.length || !needs.length) return { vms: ok, conflict: {} };
  const conflict = {};
  for (const [v, prov] of Object.entries(vms)) conflict[v] = needs.filter(n => !has(prov, n)).map(n => n.pack);
  return { vms: [], conflict };
}
/** What the page's DOM host does, as data: it reflects (any tag, any property), and the verbs it answers. A short hash of it (FNV-1a over its JSON) is a version of the mapping. */
export function dom_map_report() {
  const data = { mode: 'reflect', tags: 'any', attrs: 'any', verbs: { DomNode: [...JS_VERBS], Js: [...JS_VERBS] }, handles: 'Js:<name> (a global) or Js:h<n> (an object a call returned)', events: 'listen = [types] writes `event`' };
  let h = 0x811c9dc5;
  for (const c of JSON.stringify(data)) { h ^= c.charCodeAt(0); h = Math.imul(h, 0x01000193) >>> 0; }
  return { ...data, hash: h.toString(16).padStart(8, '0') };
}
const NODE = 'DomNode:';
const EVENTS = ['input', 'change', 'submit', 'keydown', 'focus', 'blur', 'scroll', 'pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'wheel'];
const FETCH = 'Fetch:';
const FETCH_VERBS = new Set(['GET', 'POST', 'PATCH', 'DELETE']);
const FETCH_HEADERS = new Set(['content-type', 'accept']);

export async function start(root, { packs = {}, wasm } = {}) {
  // by its content hash: the seat caches .wasm for a week, so a rebuilt loader never meets an old binary
  await init({ module_or_path: wasm || new URL(`./fieldvm_core_bg.wasm?v=${WASM_VERSION}`, import.meta.url) });
  const f = new Field();
  f.set_pack('dom', DOM_PACK);
  f.set_pack('fetch', FETCH_PACK);
  const errors = {}, sources = new Map([['dom', DOM_PACK], ['fetch', FETCH_PACK]]);
  for (const [name, src] of Object.entries(packs)) {
    try { f.set_pack(name, src); sources.set(name, src); } catch (e) { errors[name] = String(e); }
  }
  const host = new Host(f, root, errors);
  host.sources = sources;                                           // the packs that LOADED, name -> text (what `describe` reports)
  return host;
}

/**
 * THE GRAPH LINK, the host's part (#1143, docs/graph-link.md "Slice 2: built"). The engine names what the page reads of the seat (`drain()` `subs` / `unsubs`, 15b); this takes those notices,
 * posts ONE frame per flush to `/ui/link` and feeds what the seat answers (`feed_vals`, `feed_refused`). It decides nothing: the seat (cliffvm src/pagelink.rs) owns the values, the policy and the caps.
 *   - ONE frame per flush: notes are queued and sent when the schedule runs (a microtask: every flush of one task is one frame). A frame carries `n` (its counter), `ack` (the highest seat frame it applied),
 *     `hidden`, `epoch` (the seat's, last seen), `subs` / `unsubs` as [[eid, prop], ...], and `resync: true` when the page comes back from hidden.
 *   - the LONG POLL: a frame with no news is the poll, held by the seat up to its hold (25 s) and answered at once when a value is due: one request in flight while idle (the keepalive is the hold running out);
 *     news while a poll is held is a second request (the seat releases the old one with `superseded`).
 *   - a HIDDEN page says so in one frame (`hidden: true`) and keeps its held poll like any page (the seat can only reach a page through its poll: a script that reads the page must work while the tab is in the background);
 *     the seat sends a hidden page no value. Visible again, one frame with `resync`.
 *   - a changed epoch, or a reply with `reset` (the seat does not know this page: a restart, an expired lease): `link_reset()`, ack 0, the engine announces every live subscription again.
 *   - a failed POST is sent again (the SAME frame: the seat drops a duplicate by `n`) after a jitter of 0 to 3 s, growing to 30 s while it keeps failing (decision 24).
 *   - 500 replicas a page (decision 8): the 501st entity the seat sends is refused here, never fed.
 * `Link:page.up` (a page-local fact) is true while the last request was answered and the engine has the hooks; the views read it to fall back to their polls when it is not.
 * Without the engine hooks (an older wasm) the link does not start.
 */
export class Link {
  constructor(host, o = {}) {
    this.host = host; this.ns = o.ns; this.url = o.url || '/ui/link';
    this.fetch = o.fetch || ((...a) => globalThis.fetch(...a));
    this.schedule = o.schedule || ((fn) => queueMicrotask(fn));
    this.after = o.after || ((fn, ms) => setTimeout(fn, ms));
    this.random = o.random || Math.random;
    this.cap = o.max_replicas ?? 500;
    this.n = 0; this.ack = 0; this.epoch = null; this.hidden = false; this.changed = false; this.resync = false;
    this.served = new Map(); this.vals = []; this.lists = new Map(); this.metas = new Map(); this.absent = new Set();   // + the served entities known to be gone (so `gone` is said once) // + the lists served (class -> the JSON last sent) and the names served (eid -> the JSON last sent)
                          // what the seat reads of this page (eid -> the props wanted) and the values not yet sent
    this.res = []; this.verdicts = new Map();                      // the seat's writes: the verdicts not yet sent, and the verdict of each write seen (by wid), so a repeated one is answered, never applied twice
    this.subs = []; this.unsubs = []; this.inflight = 0; this.fails = 0; this.waiting = false; this.soon = false;
    this.started = false; this.held = new Set(); this.upState = undefined;
    this.follow_placed = !!o.follow_placed; this.followed = new Set(); this.waiting_packs = new Map();   // the packs placed on this page (docs/graph-link.md, section 16)
  }

  hooks() { const f = this.host.f; return ['feed_vals', 'feed_refused', 'link_reset'].every((k) => typeof f[k] === 'function'); }

  start() {
    if (!this.hooks()) return false;
    this.started = true;
    if (this.follow_placed) this.subs.push({ eid: `membrane::Placed:${this.ns}`, props: ['names'] });
    this.later(); return true;
  }

  /** The packs placed on this page: `Placed:<ns>` lists the names, `Placed:<ns>:<name>` holds a pack's text. Ask for each name's text, load what arrives while the page runs (a pack whose import comes later is tried
   *  again when another loads), and unload a name that leaves the list. */
  placed(groups) {
    const idx = `membrane::Placed:${this.ns}`, pre = idx + ':', host = this.host;
    if (!this.follow_placed || typeof host.pack !== 'function') return;
    for (const [id, props] of groups) {
      if (id === idx && Array.isArray(props.names)) {
        const names = new Set(props.names);
        for (const n of names) if (!this.followed.has(n)) { this.followed.add(n); this.subs.push({ eid: pre + n, props: ['text'] }); }
        for (const n of [...this.followed]) if (!names.has(n)) {
          this.followed.delete(n); this.waiting_packs.delete(n); this.unsubs.push({ eid: pre + n, props: ['text'] }); host.pack(n, '');
          if (typeof host.drop === 'function') { host.drop(`Nav:${n}`); host.drop(`DomNode:${n}`); }   // a view pack's tab and root node are named after it (the view-pack contract)
        }
        if (this.subs.length || this.unsubs.length) this.later();
      } else if (id.startsWith(pre) && typeof props.text === 'string') {
        this.waiting_packs.set(id.slice(pre.length), props.text);
      }
    }
    for (let more = true; more && this.waiting_packs.size;) {
      more = false;
      for (const [n, src] of [...this.waiting_packs]) if (host.pack(n, src) === null) { this.waiting_packs.delete(n); more = true; if (typeof host.rerun === 'function') host.rerun(src); }
    }
  }

  /** The engine's notices of one drain: queued, sent with the next frame. */
  note(out) {
    for (const s of out.subs || []) this.subs.push(s);
    for (const s of out.unsubs || []) this.unsubs.push(s);
    if (this.started && ((out.subs || []).length || (out.unsubs || []).length)) this.later();
  }

  /** The page's visibility: hidden says so in one frame (the poll goes on); visible sends one frame that asks for a resync. */
  visibility(hidden) {
    if (hidden === this.hidden) return;
    this.hidden = hidden;
    if (!this.started) return;
    this.changed = true; if (!hidden) this.resync = true;
    this.later();
  }

  later() { if (this.soon) return; this.soon = true; this.schedule(() => { this.soon = false; this.kick(); }); }

  kick() {
    if (!this.started || this.waiting) return;
    const news = this.subs.length || this.unsubs.length || this.changed || this.resync || this.res.length || this.vals.length;
    if (news || this.inflight === 0) this.send();
  }

  send() {
    const flat = (l) => l.flatMap((s) => (s.props || []).map((p) => [s.eid, p]));
    const frame = { v: 1, ns: this.ns, n: ++this.n, ack: this.ack, hidden: this.hidden, epoch: this.epoch ?? '', subs: flat(this.subs), unsubs: flat(this.unsubs) };
    if (this.resync) frame.resync = true;
    if (this.res.length) { frame.res = this.res; this.res = []; }
    if (this.vals.length) { frame.vals = this.vals; this.vals = []; }
    this.subs = []; this.unsubs = []; this.changed = false; this.resync = false;
    this.post(frame);
  }

  async post(frame) {
    this.inflight++;
    let ok = false;
    try {
      const r = await this.fetch(this.url, { method: 'POST', headers: { 'content-type': 'application/json' }, credentials: 'same-origin', body: JSON.stringify(frame) });
      if (!r.ok) throw new Error(`the seat answered ${r.status}`);
      const rep = await r.json();
      this.fails = 0; this.mark(true); this.apply(rep); ok = true;
    } catch (e) {
      this.fails++; this.mark(false);
      const cap = Math.min(30000, 3000 * 2 ** (this.fails - 1)), lo = this.fails > 1 ? 3000 : 0;
      this.waiting = true;
      this.after(() => { this.waiting = false; this.post(frame); }, lo + this.random() * (cap - lo));
    } finally { this.inflight--; }
    if (ok && this.inflight === 0) this.kick();
  }

  /** What the seat reads of this page's entities (`want`: [{eid, props}], ids as the page spells them): the SET the page serves. The values of what is newly wanted go in the next frame (`vals`), a missing entity as
   *  {id, gone: true}; each change after goes by `touched`. What is not wanted is never sent, and a prop that is no longer wanted stops. */
  serve(want) {
    const next = new Map(), out = [];
    for (const w of want) if (w && typeof w.eid === 'string') next.set(w.eid, new Set((Array.isArray(w.props) ? w.props : []).filter((p) => typeof p === 'string')));
    for (const [eid, props] of next) {
      const old = this.served.get(eid), fresh = [...props].filter((p) => !old || !old.has(p));
      if (old && !fresh.length) continue;
      if (eid.startsWith('#meta:')) { const id = eid.slice(6), m = this.names(id); if (fresh.includes('meta')) out.push(m === null ? { id: eid, gone: true } : { id: eid, prop: 'meta', value: m }); continue; }   // `meta('<ns>::Class:id')`: the page's own names of that entity
      if (eid.startsWith('#list:')) { if (fresh.includes('ids')) out.push({ id: eid, prop: 'ids', value: this.list(eid.slice(6)) }); continue; }   // `instances('<ns>::Class')`: the page's own entities of that class
      const obj = this.host.get(eid);
      if (obj === null || obj === undefined) { out.push({ id: eid, gone: true }); this.absent.add(eid); continue; }
      this.absent.delete(eid);
      for (const p of fresh) out.push({ id: eid, prop: p, value: obj[p] ?? null });
    }
    this.served = next;
    for (const cls of [...this.lists.keys()]) if (!next.has(`#list:${cls}`)) this.lists.delete(cls);
    for (const id of [...this.metas.keys()]) if (!next.has(`#meta:${id}`)) this.metas.delete(id);   // a list nobody asks for is not followed
    if (out.length) { this.vals.push(...out); this.later(); }
  }

  /** The ids of the page's entities of a class (what `instances('<ns>::Class')` on the seat lists), remembered so a change is noticed. */
  list(cls) { const ids = JSON.parse(this.host.f.list(cls)); this.lists.set(cls, JSON.stringify(ids)); return ids; }

  /** The names of one entity of this page (its class, parents, properties, getters, setters), null when there is none; remembered so a change is noticed. */
  names(id) { const m = JSON.parse(this.host.f.meta(id)); this.metas.set(id, JSON.stringify(m)); return m; }

  /** Entities were born or went, or got a new property: a list or the names the seat asks for are sent again when they are no longer the ones it was given. */
  refreshLists() {
    for (const [eid, props] of this.served) {                                                  // an entity the seat reads that went (said once), or came back (its values again)
      if (eid.startsWith('#')) continue;
      const obj = this.host.get(eid), was_gone = this.absent.has(eid);
      if (obj === null || obj === undefined) { if (!was_gone) { this.absent.add(eid); this.vals.push({ id: eid, gone: true }); this.later(); } continue; }
      if (was_gone) { this.absent.delete(eid); for (const p of props) this.vals.push({ id: eid, prop: p, value: obj[p] ?? null }); this.later(); }
    }
    for (const [id, last] of [...this.metas]) {
      if (!this.served.get(`#meta:${id}`)?.has('meta')) continue;
      const m = JSON.parse(this.host.f.meta(id));
      if (JSON.stringify(m) === last) continue;
      this.metas.set(id, JSON.stringify(m));
      this.vals.push(m === null ? { id: `#meta:${id}`, gone: true } : { id: `#meta:${id}`, prop: 'meta', value: m });
      this.later();
    }
    for (const [cls, last] of [...this.lists]) {
      if (!this.served.get(`#list:${cls}`)?.has('ids')) continue;
      const ids = JSON.parse(this.host.f.list(cls));
      if (JSON.stringify(ids) === last) continue;
      this.lists.set(cls, JSON.stringify(ids));
      this.vals.push({ id: `#list:${cls}`, prop: 'ids', value: ids });
      this.later();
    }
  }

  /** A property of this page's engine changed (a pack's write, the person's click, a value the seat wrote): the seat gets it when it reads it. */
  touched(eid, prop, value) {
    if (!this.served.get(eid)?.has(prop)) return;
    this.vals.push({ id: eid, prop, value: value ?? null });
    this.later();
  }

  /** The seat's writes into this page (`wr`: [{wid, id, prop, value}], ids as the page spells them, bare for its own): each is applied once as the page's own outside write,
   *  and answered by `res` in the next frame ({wid, ok: true} or {wid, refused: why}); a wid seen before is answered again with its verdict, never applied again. */
  writes(rows) {
    for (const r of Array.isArray(rows) ? rows : []) {
      if (typeof r?.wid !== 'string' || typeof r.id !== 'string' || typeof r.prop !== 'string') continue;
      let v = this.verdicts.get(r.wid);
      if (!v) {
        try {
          if (r.prop === '') {                                                                  // a birth ({cls, props}) or a death (null) of an entity of this page
            if (r.value === null) this.host.drop(r.id);
            else this.host.feed(r.id, typeof r.value?.cls === 'string' ? r.value.cls : r.id.split(':')[0], r.value?.props || {}, false);
          } else this.host.write(r.id, r.prop, r.value);
          v = { wid: r.wid, ok: true };
        }
        catch (e) { v = { wid: r.wid, refused: `refused: ${e && e.message ? e.message : e}` }; }
        this.verdicts.set(r.wid, v);
        if (this.verdicts.size > 500) this.verdicts.delete(this.verdicts.keys().next().value);
      }
      this.res.push(v);
    }
    if (this.res.length) this.later();
  }

  mark(up) { if (up === this.upState) return; this.upState = up; this.host.feed('Link:page', 'Link', { up }, true); }

  apply(rep) {
    if (rep.dup || rep.superseded) return;
    if (rep.refused) { this.host.feed('Link:page', 'Link', { note: rep.refused }, true); return; }
    const f = this.host.f, now = this.host.now();
    if (rep.reset || (this.epoch !== null && rep.epoch !== this.epoch)) {
      this.epoch = rep.epoch ?? this.epoch; this.ack = 0; this.held.clear();
      f.link_reset(); this.host.flush();
      return;
    }
    this.epoch = rep.epoch ?? this.epoch;
    const rev = rep.n, groups = new Map();
    for (const v of rep.vals || []) {
      if (typeof v.refused === 'string') { f.feed_refused(v.id, v.refused, rev, now); continue; }
      if (!this.held.has(v.id)) {
        if (this.held.size >= this.cap) { f.feed_refused(v.id, `refused: too many replicas (${this.cap} per page)`, rev, now); continue; }
        this.held.add(v.id);
      }
      if (!groups.has(v.id)) groups.set(v.id, {});
      groups.get(v.id)[v.prop] = v.value;
    }
    for (const [id, props] of groups) f.feed_vals(id, JSON.stringify(props), rev, now);
    this.placed(groups);
    this.writes(rep.wr);
    if (Array.isArray(rep.want)) this.serve(rep.want);
    if (rev > this.ack) this.ack = rev;
    this.host.flush();
  }
}

class Host {
  constructor(f, root, errors) {
    this.f = f; this.root = root; this.nodes = new Map(); this.pending = []; this.frame = 0;
    this.errors = errors;
    this.held = new Map();                // the entities the page was fed (eid -> class): a pack that loads later is shown them again (`rerun`)
    this.out = new Map();                 // W2: the Fetch in flight (or last made) per entity: {key, ctl, why}
    this.els = new WeakMap();             // element -> its entity (the page's and the packs')
    this.handles = new Map(); this.hn = 0; this.heard = new Set();   // the JS port: entity -> the object behind it, a counter for the next handle, and the (entity, event type) pairs already heard
    this.page = new Map();                // the page's own elements: entity -> element
    this.schedule = (fn) => requestAnimationFrame(fn);           // one batch per frame (a test may use a timer)
    this.timers = { set: (fn, ms) => setInterval(fn, ms), clear: (id) => clearInterval(id) };   // the clock's timer (a test may fake it)
    this.clockId = null;
  }

  /** The clock driver: ONE explicit timer that ticks the field every `ms` (the pack's `clock` rules own the periods). A second start replaces it. */
  run_clock(ms) {
    this.stop_clock(); this.clockMs = ms;
    this.clockId = this.timers.set(() => { this.f.tick(this.now()); this.flush(); }, ms);
  }

  stop_clock() {
    if (this.clockId !== null) this.timers.clear(this.clockId);
    this.clockId = null;
  }

  /** The page's visibility as a fact: `Conn:page.hidden` (bool), written now and on every `visibilitychange`. Returns the function that stops it. */
  track_hidden(doc = document) {
    const put = () => { const h = !!doc.hidden; if ((this.get('Conn:page') || {}).hidden !== h) this.feed('Conn:page', 'Conn', { hidden: h }, true); if (this.graph) this.graph.visibility(h); };
    put();
    doc.addEventListener('visibilitychange', put);
    return () => doc.removeEventListener('visibilitychange', put);
  }

  /** A printable key with nothing to take it goes to the chat (docs/shell-activities.md, "What receives a keypress"): the key is cancelled and written as `Shell:main.typed` {text, at}; the pack (now_view.c1f) brings the composer up and types it. Returns the function that stops it. */
  track_typing(doc = document) {
    const on = (ev) => {
      if (ev.defaultPrevented || ev.isComposing || ev.key.length !== 1 || ev.ctrlKey || ev.metaKey || ev.altKey || ev.buttons) return;
      const a = doc.activeElement;
      if (a && a.closest && a.closest('input, textarea, select, button, a[href], [contenteditable]:not([contenteditable=false])')) return;
      if ([...doc.querySelectorAll('dialog[open], [aria-modal=true]')].some((e) => e.getClientRects().length)) return;   // a SHOWN dialog only (a hidden one, like babycode's planned-part dialog, takes no keys)
      ev.preventDefault();
      this.feed('Shell:main', 'Shell', { typed: { text: ev.key, at: this.now() } }, true);
    };
    doc.addEventListener('keydown', on);
    return () => doc.removeEventListener('keydown', on);
  }

  now() { return Date.now() / 1000; }

  /** The page's name for the engine (`Link:page.ns` of the snapshot): told once, before any pack runs (the engine needs it to know which ids are the seat's). An older engine has no such call. */
  set_ns(ns) { this.ns = ns; if (typeof this.f.set_ns === 'function') this.f.set_ns(ns); }

  /** Start the graph link (the `Link` above): returns false when the engine has no link hooks. The page's visibility is read now; `track_hidden` keeps it after. */
  start_link(opts = {}) {
    this.graph = new Link(this, { ns: this.ns, follow_placed: true, ...opts });                // (`link(top)` below is the DOM link, an older name)
    if ((this.get('Conn:page') || {}).hidden) this.graph.visibility(true);
    return this.graph.start();
  }

  /** An entity arrives: made empty, then each field written, so the views' setters see it. */
  feed(eid, cls, props = {}, mirror = false) {
    if (this.f.get(eid) === 'null') this.f.load(eid, cls, '{}');
    this.held.set(eid, cls);
    for (const [k, v] of Object.entries(props)) this.f.write(eid, k, JSON.stringify(v ?? null), this.now());
    if (!mirror) this.fetches(Object.entries(props).map(([prop, v]) => ({ eid, prop, new: v })));   // W2: what the seat did is not asked again here
    this.flush();
  }

  /** An entity the seat removed (#1054): it leaves the page's field; what read or referenced it recalculates. */
  drop(eid) {
    this.f.remove(eid, this.now());
    this.flush();
  }

  /** An outside write (a click, a value from the seat). */
  write(eid, prop, value) {
    this.f.write(eid, prop, JSON.stringify(value ?? null), this.now());
    this.fetches([{ eid, prop, new: value }]);                    // W2: an outside write is not in drain(); a pack's is
    this.jsverbs([{ eid, prop, new: value }]);
    if (this.graph) this.graph.touched(eid, prop, value);         // and the seat reads it too
    this.flush();
  }

  /** Load or replace a pack while the page runs. */
  pack(name, src) {
    try { this.f.set_pack(name, src); this.sources.set(name, src); delete this.errors[name]; return null; }
    catch (e) { this.errors[name] = String(e); return this.errors[name]; }
  }

  /** A pack loaded or changed while the page runs: its setters have not seen what the page already holds (a setter runs when its property is written, and a pack that loads later missed the writes of the boot),
   *  so a view pack would not register or draw until something else wrote. Each entity the page was fed, of a class the pack has a setter on, is written its own current value of that property: a same-value write
   *  runs the setters, as it did when the page started. No contract of the view packs changes. */
  rerun(src) {
    const pairs = [...String(src).matchAll(/^(\w+)\.(\w+) on-setter\b/gm)].map((m) => [m[1], m[2]]);
    for (const [cls, prop] of pairs) {
      for (const [eid, c] of this.held) {
        if (c !== cls) continue;
        const cur = this.get(eid);
        if (cur && prop in cur) this.f.write(eid, prop, JSON.stringify(cur[prop] ?? null), this.now());
      }
    }
    this.flush();
  }

  get(eid) { return JSON.parse(this.f.get(eid)); }

  /** What this page can do (the graph link, slice 1): protocol, encodings, frames, the DOM allow-list, the packs it runs (`provides`, each with its `requires` = its IMPORT lines and `closure` = all it needs),
   *  the classes its engine can evaluate, limits, the host's version, and `sizes` (pack -> characters). Read from the loaded packs and the host, nothing typed by hand. */
  describe() {
    const facts = {}, sizes = {};
    for (const [n, src] of this.sources) { facts[n] = pack_facts(src); sizes[n] = String(src).length; }
    const provides = Object.entries(facts).map(([n, f]) => ({ pack: n, major: f.major, requires: f.imports, closure: closure(n, facts) }));
    return {
      protocol: 1, encodings: ['json'],
      frames: [{ frame: 'write-request', over: 'POST /mcp entity_write' }, { frame: 'poll', over: 'GET' }, { frame: 'link', over: 'POST /ui/link (long poll)' }],
      dom: dom_map_report(), provides, sizes, classes: JSON.parse(this.f.classes()),
      limits: { max_frame: 262144, subscriptions: 500, max_value: 65536 }, host_version: WASM_VERSION,
    };
  }

  flush() {
    for (;;) {
      const out = JSON.parse(this.f.drain());
      this.pending.push(...out.writes);
      if (this.graph && ((out.subs && out.subs.length) || (out.unsubs && out.unsubs.length))) this.graph.note(out);   // the link (docs/graph-link.md 15b): what the page now reads of the seat
      this.fetches(out.writes);                                   // W2: a write of Fetch:<x>.request / .abort
      for (const w of out.writes) if (w.eid === 'Shell:main' && w.prop === 'clock_ms' && Number.isFinite(w.new) && w.new > 0 && this.clockId !== null && w.new !== this.clockMs) this.run_clock(w.new);   // the pack names the clock's period (shell_view.c1f `clock_ms`)
      this.jsverbs(out.writes);                                   // a write of call / get / set / listen on a DomNode or a Js entity
      if (this.graph) { for (const w of out.writes) if (w.prop !== undefined) this.graph.touched(w.eid, w.prop, w.new); this.graph.refreshLists(); }   // what the seat reads of this page, and the lists it asks for
      const gone = out.writes.filter(w => w.prop === 'retire' && w.new === true).map(w => w.eid);
      for (const eid of gone) this.retire(eid);                   // the seat's engine removes a retired entity (docs/cliffvm.md): so does the page's; what that changes is drained again
      if (!gone.length) break;
    }
    if (!this.frame) this.frame = this.schedule(() => this.apply());
  }

  /** `retire = true` (any writer): the entity leaves the engine; a DomNode's element leaves the page, and the nodes under it are forgotten (their entities are retired by the pack that made them). */
  retire(eid) {
    this.f.remove(eid, this.now());
    this.pending = this.pending.filter(w => w.eid !== eid);       // a write the element was still owed is moot
    if (eid.startsWith(JS)) this.handles.delete(eid);              // a Js entity's object is let go
    const el = this.nodes.get(eid);
    if (!el) return;
    el.remove();
    for (const [k, e] of this.nodes) if (!e.isConnected) this.nodes.delete(k);
  }

  /** One frame: make the new elements first, then set fields (a parent may be made in the same round). */
  apply() {
    this.frame = 0;
    const ws = this.pending; this.pending = [];
    const touched = new Map();
    for (const w of ws) {
      if (!w.eid.startsWith(NODE)) continue;
      if (!touched.has(w.eid)) touched.set(w.eid, {});
      if (!w.born) touched.get(w.eid)[w.prop] = w.new;
    }
    this.made = new Set();
    for (const eid of touched.keys()) this.node(eid);
    const scrolls = [], focuses = [];
    for (const [eid, props] of touched) {
      const el = this.node(eid);
      for (const [k, v] of Object.entries(props)) {
        if (k === 'scroll') scrolls.push([el, eid, v]);          // after the round's other writes: the children it scrolls over are there
        else if (k === 'focused') focuses.push([el, eid, k, v]); // and so is an element a write of this round shows (a focus on a hidden one does nothing)
        else this.set(el, eid, k, v);
      }
    }
    for (const [el, eid, v] of scrolls) this.scroll(el, eid, v);
    for (const [el, eid, k, v] of focuses) this.set(el, eid, k, v);
    this.made = null;
  }

  /** A pack's scroll write: `{top: n}` or `'end'`. The measured scroll is written back (as the scroll event would), so the field holds what is true. */
  scroll(el, eid, v) {
    const top = v === 'end' ? el.scrollHeight : (v && typeof v === 'object' && typeof v.top === 'number' ? v.top : null);
    if (top === null) return;                                     // an event's own write ({top, height, client}) lands here too: it is not a command
    if (v && typeof v === 'object' && 'height' in v) return;
    el.scrollTop = top;
    this.event(eid, { type: 'scroll', target: el }, el);
  }

  node(eid) {
    const own = this.page.get(eid);
    if (own) return own;                                          // the page's element: the page owns its tag
    let el = this.nodes.get(eid);
    const e = this.get(eid) || {};
    const want = e.tag == null || e.tag === '' ? 'div' : String(e.tag);
    const pel = typeof e.parent === 'string' && e.parent.startsWith(NODE) && e.parent !== eid ? this.node(e.parent) : null;   // the parent's namespace is the child's
    if (el && (!this.sameTag(el, want) || el.namespaceURI !== this.nsFor(want, pel))) {   // its tag changed, or its parent arrived and gives it another namespace: a new element in its place
      const nu = this.make(want, pel, eid);
      for (const a of [...el.attributes]) nu.setAttribute(a.name, a.value);
      nu.append(...el.childNodes);
      this.els.set(nu, eid);
      el.replaceWith(nu);
      this.listen(nu, eid);
      this.nodes.set(eid, nu);
      return nu;
    }
    if (!el) {
      el = this.make(want, pel, eid);
      el.setAttribute('data-key', eid);
      this.els.set(el, eid);
      this.listen(el, eid);
      this.nodes.set(eid, el);
      if (this.made) this.made.add(eid);
      this.attach(el, e.parent, e.before);
    }
    return el;
  }

  sameTag(el, tag) { return el.localName === tag || (el.namespaceURI === HTML_NS && el.localName === tag.toLowerCase()); }

  /** The namespace of a new element: `svg` and `math` start their own (as a parser does), everything under them inherits it, a foreignObject hands its children back to HTML. */
  nsFor(tag, parent) {
    const pns = parent ? parent.namespaceURI : HTML_NS;
    return tag === 'svg' ? SVG_NS : tag === 'math' ? MML_NS : (pns !== HTML_NS && parent && parent.localName !== 'foreignObject' ? pns : HTML_NS);
  }

  /** Any tag. A name no element may have is a div and an `error` on the node. */
  make(tag, parent, eid) {
    const ns = this.nsFor(tag, parent);
    try { return document.createElementNS(ns, ns === HTML_NS ? tag.toLowerCase() : tag); }
    catch (err) { if (eid) this.f.write(eid, 'error', JSON.stringify({ tag: String(err.message || err) }), this.now()); return document.createElement('div'); }
  }

  listen(el, eid) {
    el.addEventListener('click', ev => { ev.stopPropagation(); this.write(eid, 'clicked', this.now()); });
    const zoomSurface = el.tagName.toLowerCase() === 'svg';        // a wheel is the pack's only where it zooms (an SVG scene): everywhere else the browser scrolls natively, untouched
    for (const t of EVENTS) if (t !== 'wheel' || zoomSurface) el.addEventListener(t, ev => this.event(eid, ev, el));
  }

  /** A DOM event of an element becomes a write on its DomNode (an unchanged value or flag is no write: no echo loop). */
  event(eid, ev, el) {
    if (ev.type === 'scroll' && ev.target !== el) return;
    const e = this.get(eid) || {}, same = (k, v) => JSON.stringify(e[k] ?? null) === JSON.stringify(v);
    const put = (k, v) => { if (!same(k, v)) this.write(eid, k, v); };
    if (ev.type === 'input' || ev.type === 'change') { if (ev.target === el) put('value', el.value); }
    else if (ev.type === 'submit') { ev.preventDefault(); this.write(eid, 'submitted', this.now()); }
    else if (ev.type === 'keydown') {
      if (ev.key === 'Enter' && !ev.shiftKey && el.tagName === 'TEXTAREA') ev.preventDefault();   // Enter sends; Shift+Enter is a newline
      this.write(eid, 'key', { key: ev.key, shift: ev.shiftKey, ctrl: ev.ctrlKey, composing: !!ev.isComposing, time: this.now() });
    }
    else if (ev.type === 'focus') put('focused', true);
    else if (ev.type === 'blur') put('focused', false);
    else if (ev.type === 'scroll') put('scroll', { top: el.scrollTop, height: el.scrollHeight, client: el.clientHeight });
    else if (ev.type === 'wheel') { ev.preventDefault(); const b = el.getBoundingClientRect(); this.write(eid, 'wheel', { dy: ev.deltaY, x: ev.clientX - b.left, y: ev.clientY - b.top, w: b.width, h: b.height, time: this.now() }); }
    else if (ev.type.startsWith('pointer')) {                       // a press, a move WITH a button held, a release: a hover writes nothing (the field is not flooded)
      if (ev.type === 'pointermove' && !ev.buttons) return;
      if (ev.type === 'pointerdown' && ev.target === el && el.setPointerCapture) { try { el.setPointerCapture(ev.pointerId); } catch {} }   // only a press ON the element itself captures: a press on a child (a dot in the scene) must still become that child's click; the drag goes on outside the element
      const b = el.getBoundingClientRect();
      this.write(eid, 'pointer', { type: ev.type, x: ev.clientX - b.left, y: ev.clientY - b.top, w: b.width, h: b.height, buttons: ev.buttons, time: this.now() });
    }
  }

  /** The clipboard, for a pack's `copy` write {text, at}: the text only (a string, at most 1 MB), by the async clipboard where the page may use it, else a hidden textarea and execCommand. The answer is written back on the same node as `copy_result` {ok, why?, at}: a failure is text a pack can show, never silent. */
  copy(eid, v) {
    const text = v && typeof v === 'object' && typeof v.text === 'string' ? v.text.slice(0, 1_000_000) : null;
    if (text === null) return;
    const done = (ok, why) => { this.f.write(eid, 'copy_result', JSON.stringify(ok ? { ok: true, at: this.now() } : { ok: false, why, at: this.now() }), this.now()); this.flush(); };
    const fallback = () => { const t = document.createElement('textarea'); t.value = text; t.setAttribute('readonly', ''); t.style.position = 'fixed'; t.style.opacity = '0'; document.body.appendChild(t); t.select(); let ok = false; try { ok = document.execCommand('copy'); } catch {} t.remove(); return ok; };
    if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(text).then(() => done(true), () => { if (fallback()) done(true); else done(false, 'the browser refused the clipboard'); });
    else if (fallback()) done(true); else done(false, 'the browser has no clipboard');
  }

  /** `measure`: the element's box is written back as `size` {w, h}, now and at every change; a pack that lays something out around an element reads it (the page's graph keeps clear of the conversation box). */
  measure(el, eid, on) {
    this.observers = this.observers || new Map();
    const had = this.observers.get(eid);
    if (!on) { if (had) { had.disconnect(); this.observers.delete(eid); } return; }
    if (had || typeof ResizeObserver === 'undefined') return;
    let last = '';
    const ro = new ResizeObserver(() => {
      const b = el.getBoundingClientRect(), s = { w: Math.round(b.width), h: Math.round(b.height) }, k = s.w + 'x' + s.h;
      if (k !== last) { last = k; this.write(eid, 'size', s); }
    });
    ro.observe(el); this.observers.set(eid, ro);
  }

  /** `scene` (on a canvas): the page's 3D view (scene.js) draws {peers, edges, pulses, follow}; `avoid` is the DomNode whose box nothing is drawn under (the conversation); a click on a peer is written back as `picked` {id, time}. */
  scene(el, eid, v) {
    this.scenes = this.scenes || new Map();
    let s = this.scenes.get(eid);
    if (!s) {
      s = new Scene(el, { avoid: () => { const a = (this.get(eid) || {}).avoid, n = typeof a === 'string' && this.node(a); return n ? n.getBoundingClientRect() : null; }, onpick: (id, push) => this.write(eid, 'picked', push ? { id, time: this.now(), push: true } : { id, time: this.now() }), onflag: (id) => this.write(eid, 'flagged', { id, time: this.now() }) });
      this.scenes.set(eid, s);
    }
    if (v && typeof v === 'object') s.set(v);
  }

  /** `head` (on a canvas): the page's head (head_canvas.js) draws {K, ck, W, H, vb, P, yaw, pitch, fill}, the pose a pack decided; null clears it. Nothing runs between two writes. */
  head(el, eid, v) {
    this.heads = this.heads || new Map();
    let h = this.heads.get(eid);
    if (!h) { h = new HeadCanvas(el); this.heads.set(eid, h); }
    h.set(v && typeof v === 'object' ? v : null);
  }

  /** `ship` (on a canvas): the page's project as a 3D ship (ship_canvas.js) draws {mods, sel, pick}; a click that is not a drag is written back as `picked` {id, time} (id null: empty space; `error` when the canvas cannot draw). Nothing runs between two writes. */
  ship(el, eid, v) {
    this.ships = this.ships || new Map();
    let h = this.ships.get(eid);
    if (!h) { h = new ShipCanvas(el, { onpick: (id) => this.write(eid, 'picked', { id, time: this.now() }), onhover: (id) => this.write(eid, 'hovered', { id, time: this.now() }), onopen: (id) => this.write(eid, 'opened', { id, time: this.now() }), onsub: (id) => this.write(eid, 'subpicked', { id, time: this.now() }), onclose: () => this.write(eid, 'key', { key: 'Escape', shift: false, ctrl: false, composing: false, time: this.now() }), onbulk: (id) => this.write(eid, 'bulked', { id, time: this.now() }), onbulkblock: (b) => this.write(eid, 'bulkblock', { ...b, time: this.now() }), onfail: (error) => this.write(eid, 'picked', { id: null, error, time: this.now() }), onfocus: (id) => this.write(eid, 'focused', { id, time: this.now() }), idle: { set: (f, ms) => setTimeout(f, ms), clear: (h) => clearTimeout(h) }, onpresence: (here, last) => this.write(eid, 'presence', { here, last, time: this.now() }), ontalk: () => { if (h.chat) h.chat.talk(); } }); this.ships.set(eid, h); const root = el.closest && el.closest('.nowview'); if (root && root.querySelector('.nv-main')) h.chat = new ChatHide(root, { refocus: () => { if (el.focus) el.focus(); } }); }
    h.set(v && typeof v === 'object' ? v : null);
  }

  set(el, eid, prop, v) {
    if (prop === 'scene') this.scene(el, eid, v);
    else if (prop === 'head') this.head(el, eid, v);
    else if (prop === 'ship') this.ship(el, eid, v);
    else if (prop === 'measure') this.measure(el, eid, v === true);
    else if (prop === 'text') el.textContent = v == null ? '' : String(v);
    else if (prop === 'parent') this.attach(el, v, (this.get(eid) || {}).before);
    else if (prop === 'before') { if (!(this.made && this.made.has(eid))) this.attach(el, (this.get(eid) || {}).parent, v, true); }   // a node made this round is already in place
    else if (prop === 'reload') { if (v === true) globalThis.location.reload(); }   // a pack's `reload = True`: the page is loaded again (the sign-in and sign-out screens: the seat has set or cleared the cookie)
    else if (prop === 'copy') this.copy(eid, v);                       // a pack's `copy` {text, at}: the text goes to the clipboard (the Copy button of a code block); `at` makes a second click a new value
    else if (prop === 'focused') {                                // a pack's focus(): the event that follows is no write (same value)
      if (v && document.activeElement !== el) el.focus(); else if (!v && document.activeElement === el) el.blur();
    }
    else if (prop === 'value' && VALUE_TAGS.has(el.tagName.toLowerCase())) {
      const s = v == null ? '' : String(v);
      if (el.value !== s) el.value = s;                           // the user's own text is left alone: the caret stays
    }
    else if (!HOST_PROPS.has(prop)) this.reflect(el, eid, prop, v);
  }

  /** Any other property of a DomNode is the element's: its own property where it has a writable one (HTML), else its attribute (always, in SVG and MathML). A null or false removes the attribute. Nothing is refused; a failure is the node's `error`. */
  reflect(el, eid, prop, v) {
    const attr = () => {
      if (v == null || v === false) { if (el.hasAttribute(prop)) el.removeAttribute(prop); return; }
      const sv = v === true ? '' : (typeof v === 'object' ? JSON.stringify(v) : String(v));
      if (el.getAttribute(prop) !== sv) el.setAttribute(prop, sv);          // an unchanged value is no DOM mutation
    };
    try {
      if (el.namespaceURI !== HTML_NS || (prop.startsWith('on') && typeof v === 'string') || !this.settable(el, prop)) return attr();
      const cur = el[prop], nv = v == null && typeof cur === 'string' ? '' : v;
      if (typeof cur !== typeof nv) return attr();                    // a value of another type than the property's is the attribute's (the text 'false' for spellcheck is the attribute value, not the boolean true)
      if (cur !== nv || !el.hasAttribute(prop)) el[prop] = nv;       // a property that equals its default still writes the attribute it reflects; an unchanged one is no mutation
    } catch (err) {
      try { attr(); } catch (err2) { const cur = (this.get(eid) || {}).error || {}; this.f.write(eid, 'error', JSON.stringify({ ...cur, [prop]: String(err2.message || err2) }), this.now()); }
    }
  }

  /** Does the element have a writable property of this name (a data property that is writable, or an accessor with a setter), anywhere up its prototype chain? */
  settable(el, prop) {
    if (!(prop in el)) return false;
    for (let o = el; o; o = Object.getPrototypeOf(o)) { const d = Object.getOwnPropertyDescriptor(o, prop); if (d) return !!(d.set || d.writable); }
    return false;
  }

  // ---- THE JS PORT: `call`, `get`, `set` and `listen` on a DomNode (its element) or on a `Js:` entity (a page global, `Js:window`, `Js:document`, `Js:Math`, or an object an earlier call returned, `Js:h<n>`).
  //   call   = {id, method, args}   -> `call_result` {id, ok, value | error, ms}: the method runs on that object; a Promise is awaited
  //   get    = {id, path}           -> `get_result`: the property (a dotted path)         set = {id, prop, value} -> `set_result`
  //   listen = [event types]        -> each event of that type is a write `event` {type, at, key, clientX, ...}
  // A value comes back by value when it is plain data, as its DomNode when it is an element a pack made, else as an entity `{"$ref": "Js:h<n>"}` that stands for the object (further calls and reads on it, `retire = true` lets it go).
  // An argument that is `{"$ref": eid}` is the object (or the element) behind that entity.

  jsverbs(writes) {
    for (const w of writes) {
      if (!w.eid || w.born || !JS_VERBS.has(w.prop) || w.new == null || typeof w.new !== 'object') continue;
      if (!(w.eid.startsWith(JS) || w.eid.startsWith(NODE))) continue;
      this.js(w.eid, w.prop, w.new);
    }
  }

  target(eid) {
    if (eid.startsWith(NODE)) return this.nodes.get(eid) || this.node(eid);
    if (this.handles.has(eid)) return this.handles.get(eid);
    const name = eid.slice(JS.length);
    const obj = name === 'window' || name === 'globalThis' ? globalThis : (name in globalThis ? globalThis[name] : undefined);
    if (obj != null) this.handles.set(eid, obj);
    return obj;
  }

  async js(eid, verb, req) {
    const t0 = performance.now(), id = req && !Array.isArray(req) && req.id !== undefined ? req.id : null;
    const done = (rec) => { this.f.write(eid, verb + '_result', JSON.stringify({ ...rec, id, ms: Math.round(performance.now() - t0) }), this.now()); this.flush(); };
    try {
      const obj = this.target(eid);
      if (obj == null) return done({ ok: false, error: `there is no object behind ${eid}` });
      if (verb === 'listen') { for (const t of [].concat(req)) this.hear(eid, obj, String(t)); return done({ ok: true }); }
      if (verb === 'call') {
        const fn = obj[req.method];
        if (typeof fn !== 'function') return done({ ok: false, error: `${req.method} is not a function on ${eid}` });
        return done({ ok: true, value: this.wrap(await Reflect.apply(fn, obj, (req.args || []).map(a => this.unwrap(a)))) });
      }
      if (verb === 'get') return done({ ok: true, value: this.wrap(String(req.path || '').split('.').filter(Boolean).reduce((o, k) => (o == null ? o : o[k]), obj)) });
      if (verb === 'set') { obj[req.prop] = this.unwrap(req.value); return done({ ok: true }); }
    } catch (err) { done({ ok: false, error: String(err && err.message || err) }); }
  }

  /** Plain data (no functions, no cycles, to a depth of 8) by value; an element a pack made as its DomNode; anything else becomes an entity that stands for it. */
  wrap(v) {
    if (v === undefined || v === null) return null;
    const t = typeof v;
    if (t === 'string' || t === 'boolean') return v;
    if (t === 'number') return Number.isFinite(v) ? v : String(v);
    if (t === 'bigint') return String(v);
    if (v instanceof Element && this.els.has(v)) return { $ref: this.els.get(v) };
    const plain = (x, d) => {
      if (d > 8) return undefined;
      if (x === null || ['string', 'boolean'].includes(typeof x)) return x;
      if (typeof x === 'number') return Number.isFinite(x) ? x : undefined;
      if (Array.isArray(x)) { const o = []; for (const y of x) { const q = plain(y, d + 1); if (q === undefined) return undefined; o.push(q); } return o; }
      if (x && Object.getPrototypeOf(x) === Object.prototype) { const o = {}; for (const [k, y] of Object.entries(x)) { const q = plain(y, d + 1); if (q === undefined) return undefined; o[k] = q; } return o; }
      return undefined;
    };
    const by = plain(v, 0);
    if (by !== undefined) return by;
    const eid = `${JS}h${++this.hn}`;
    this.handles.set(eid, v);
    this.f.load(eid, 'Js', JSON.stringify({ kind: (v && v.constructor && v.constructor.name) || typeof v }));
    return { $ref: eid };
  }

  unwrap(a) {
    if (Array.isArray(a)) return a.map(x => this.unwrap(x));
    if (a && typeof a === 'object') {
      if (typeof a.$ref === 'string') return this.target(a.$ref) ?? a;
      return Object.fromEntries(Object.entries(a).map(([k, x]) => [k, this.unwrap(x)]));
    }
    return a;
  }

  /** `listen`: one listener per (entity, event type); each event is a write `event` on the entity, with the fields an event of that kind has. */
  hear(eid, obj, type) {
    const key = `${eid}|${type}`;
    if (this.heard.has(key) || typeof obj.addEventListener !== 'function') return;
    this.heard.add(key);
    const FIELDS = ['key', 'code', 'button', 'buttons', 'clientX', 'clientY', 'offsetX', 'offsetY', 'deltaX', 'deltaY', 'deltaMode', 'pointerId', 'pointerType', 'pressure', 'inputType', 'data', 'detail', 'shiftKey', 'ctrlKey', 'altKey', 'metaKey', 'isComposing', 'repeat'];
    obj.addEventListener(type, (ev) => {
      const o = { type: ev.type, at: this.now() };
      for (const k of FIELDS) if (k in ev && ev[k] !== undefined && typeof ev[k] !== 'function') o[k] = ev[k];
      if (ev.target && typeof ev.target.value === 'string') o.value = ev.target.value;
      this.write(eid, 'event', o);
    });
  }

  /** Put `el` under `parent` (the mount's root when empty). `before` (a sibling DomNode eid) orders it: above that sibling. A node already in
   *  place moves only when `move` (its `before` was written), so a later write of another property never reorders the list. */
  attach(el, parent, before, move = false) {
    const p = typeof parent === 'string' && parent.startsWith(NODE) ? this.node(parent) : this.root;
    const sib = typeof before === 'string' && before.startsWith(NODE) && before !== this.els.get(el) ? this.node(before) : null;
    const there = sib && sib.parentNode === p;
    if (el.parentNode !== p) { if (there) p.insertBefore(el, sib); else p.appendChild(el); }
    else if (move && there && el.nextSibling !== sib) p.insertBefore(el, sib);
  }

  // ---- W2: the page's `Fetch` entity (#1143). A pack writes `Fetch:<x>.request = {id, url, method?, headers?, body?, timeout_s?}`; this
  // makes ONE fetch() and writes `request_result` back in the seat's shape (cliffvm:src/drivers.rs + fetch.rs: {id, status, rc, head,
  // http_status, headers, body, started, finished, ms}; a failure is {id, status:'error', rc, head: the reason, started, finished, ms}).
  // Same origin only, credentials same-origin (the admin cookie), never authorization or cookie. `abort = true` aborts the one in flight.
  // No timeout unless the request carries `timeout_s`. W3: with `stream: true` the body is read as SSE; each frame's `data` is a page-local
  // entity `Chunk:<fetch eid>:<n>` ({fetch, id, n, data, done}, the seat's Fetch Chunk), n from 1, a last `done: true` Chunk (n+1, `error` on
  // a failure or abort), then the receipt without a body. Chunks are fed as mirrors: never fetched, never sent anywhere.

  fetches(writes) {
    for (const w of writes) {
      if (!w.eid || !w.eid.startsWith(FETCH) || w.born) continue;
      if (w.prop === 'request' && w.new && typeof w.new === 'object') this.ask(w.eid, w.new);
      else if (w.prop === 'abort' && w.new === true) { const cur = this.out.get(w.eid); if (cur) cur.ctl.abort(); }
    }
  }

  /** Why a request may not go (a visible reason), or null. */
  refuse(req, origin) {
    if (typeof req.url !== 'string' || !req.url) return 'refused: the request has no url';
    let u;
    try { u = new URL(req.url, origin || undefined); } catch { return `refused: not a url: ${JSON.stringify(req.url)}`; }
    if (!origin || u.origin !== origin) return `refused: ${u.origin} is not this page's origin: the page's Fetch is same origin only`;
    const m = String(req.method ?? 'GET').toUpperCase();
    if (!FETCH_VERBS.has(m)) return `refused: method ${m} is not one of ${[...FETCH_VERBS].join(', ')}`;
    for (const h of Object.keys(req.headers || {})) if (!FETCH_HEADERS.has(h.toLowerCase())) return `refused: header ${h} is not one of ${[...FETCH_HEADERS].join(', ')}`;
    if (req.body != null && typeof req.body !== 'string') return 'refused: body is text only for now';
    if (req.timeout_s != null && !(typeof req.timeout_s === 'number' && req.timeout_s > 0)) return 'refused: timeout_s must be a positive number';
    return null;
  }

  ask(eid, req) {
    const id = req.id ?? null;
    const key = JSON.stringify(id !== null ? id : req);
    const cur = this.out.get(eid);
    if (cur && cur.key === key) return;                           // the same request again: not made twice
    const started = this.now(), t0 = Date.now();
    const round3 = (x) => Math.round(x * 1000) / 1000;
    const done = (r) => this.write(eid, 'request_result', { id, ...r, started: round3(started), finished: round3(this.now()), ms: Date.now() - t0 });
    const mine = { key, ctl: new AbortController(), why: null };
    this.out.set(eid, mine);
    const origin = this.origin !== undefined ? this.origin : (globalThis.location && globalThis.location.origin);
    const bad = this.refuse(req, origin);
    if (bad) { done({ status: 'error', rc: 2, head: bad }); return; }
    const timer = req.timeout_s != null ? setTimeout(() => { mine.why = `timeout after ${req.timeout_s} s`; mine.ctl.abort(); }, req.timeout_s * 1000) : null;
    mine.ctl.signal.addEventListener('abort', () => { mine.why = mine.why || 'aborted'; });
    const headers = {};
    for (const [k, v] of Object.entries(req.headers || {})) headers[k.toLowerCase()] = String(v);
    const init = { method: String(req.method ?? 'GET').toUpperCase(), headers, credentials: 'same-origin', signal: mine.ctl.signal };
    if (req.body != null) init.body = req.body;
    (async () => {
      try {
        const resp = await fetch(new URL(req.url, origin).href, init);
        const stream = req.stream === true && resp.body;
        const body = stream ? null : await resp.text();
        const hs = {};
        for (const [k, v] of resp.headers) hs[String(k).toLowerCase()] = v;
        const r = { status: 'ok', rc: 0, head: `${resp.status} ${resp.statusText || ''}`.trim(), http_status: resp.status, headers: hs };
        if (stream) { mine.n = 0; await this.sse(eid, id, resp.body, mine); this.chunk(eid, id, mine, '', true); }
        else r.body = body;
        done(r);
      } catch (e) {
        const why = mine.why || String((e && e.message) || e);
        if (mine.n !== undefined) this.chunk(eid, id, mine, '', true, why);
        done({ status: 'error', rc: 1, head: why });
      } finally { if (timer) clearTimeout(timer); }
    })();
  }

  /** One Chunk of a stream: a page-local entity (a mirror feed: not fetched again). `mine.n` counts them. */
  chunk(eid, id, mine, data, last = false, error) {
    const n = ++mine.n;
    const p = { fetch: eid, id, n, data, done: last };
    if (error !== undefined) p.error = error;
    this.feed(`Chunk:${eid}:${n}`, 'Chunk', p, true);
  }

  /** Read an SSE body: split on the blank line across reads (bytes decoded as a stream), one Chunk per frame that has `data`. */
  async sse(eid, id, body, mine) {
    const rd = body.getReader(), dec = new TextDecoder();
    let buf = '';
    const frames = () => {
      let m;
      while ((m = /\r\n\r\n|\n\n|\r\r/.exec(buf))) {
        const raw = buf.slice(0, m.index); buf = buf.slice(m.index + m[0].length);
        const data = [];
        for (const line of raw.split(/\r\n|\n|\r/)) {
          if (line.startsWith('data:')) data.push(line.slice(5).replace(/^ /, ''));
        }
        if (data.length) this.chunk(eid, id, mine, data.join('\n'));
      }
    };
    for (;;) {
      const { value, done } = await rd.read();
      if (done) break;
      buf += dec.decode(value, { stream: true });
      frames();
    }
  }

  /** Link the page's own DOM under `top` into the field, and keep it in step (one batch per frame). */
  link(top = document.body) {
    if (this.top) return this;
    this.top = top; this.n = 0; this.added = new Set(); this.fresh = new Set(); this.removed = false; this.linkFrame = 0;
    this.watched = new WeakSet();
    this.mo = new MutationObserver(ms => this.mutated(ms));
    const host = this, attach = Element.prototype.attachShadow;
    if (!attach.fieldvm) {                       // a shadow root made later is linked too (open ones: closed are private)
      Element.prototype.attachShadow = function (...a) { const r = attach.apply(this, a); host.later(this, true); return r; };
      Element.prototype.attachShadow.fieldvm = true;
    }
    document.addEventListener('click', ev => {   // capture: recorded even when the page stops the click
      for (const t of ev.composedPath()) {
        const eid = this.els.get(t);
        if (!eid) continue;
        if (this.page.has(eid)) this.write(eid, 'clicked', this.now());
        break;                                   // a pack's node records its own click
      }
    }, true);
    for (const t of EVENTS) document.addEventListener(t, ev => {   // the page's own form elements: the same events as writes
      const el = ev.composedPath()[0], eid = this.els.get(el);
      if (eid && this.page.has(eid) && (ev.type !== 'wheel' || el.tagName.toLowerCase() === 'svg')) this.event(eid, ev, el);
    }, true);
    this.watch(top.getRootNode() instanceof ShadowRoot ? top.getRootNode() : top);
    const now = this.now();
    this.adopt(top, now);
    this.f.settle(now);
    this.flush();
    return this;
  }

  watch(root) {
    if (this.watched.has(root)) return;
    this.watched.add(root);
    this.mo.observe(root, { subtree: true, childList: true, characterData: true, attributes: true });
  }

  later(el, subtree) {
    if (!(el instanceof Element)) return;
    (subtree ? this.added : this.fresh).add(el);
    if (!this.linkFrame) this.linkFrame = this.schedule(() => this.linked());
  }

  mutated(ms) {
    for (const m of ms) {
      if (m.type === 'childList') {
        if (m.removedNodes.length) this.removed = true;
        for (const n of m.addedNodes) this.later(n, true);
        this.later(m.target instanceof ShadowRoot ? m.target.host : m.target, false);   // its text may have changed
      } else this.later(m.type === 'characterData' ? m.target.parentElement : m.target, false);
    }
    if (this.removed && !this.linkFrame) this.linkFrame = this.schedule(() => this.linked());
  }

  /** A frame's page changes: removals leave the field, new elements are born whole, changes are written. */
  linked() {
    this.linkFrame = 0;
    const now = this.now();
    if (this.removed) {
      this.removed = false;
      for (const [eid, el] of this.page) if (!el.isConnected) { this.page.delete(eid); this.els.delete(el); this.f.remove(eid, now); }
    }
    const added = [...this.added], fresh = [...this.fresh];
    this.added.clear(); this.fresh.clear();
    let born = false;
    for (const el of added) if (el.isConnected) born = this.adopt(el, now) || born;
    for (const el of fresh) if (el.isConnected && this.page.has(this.els.get(el))) this.refresh(el, now);
    if (born) this.f.settle(now);
    this.flush();
  }

  /** An element and what is under it (its shadow root too) into the field; returns whether any was born. */
  adopt(el, now) {
    let eid = this.els.get(el);
    if (eid && !this.page.has(eid)) return false;                 // a pack's own node: the pack keeps it
    if (el !== this.top && !this.page.has(this.els.get(this.up(el)))) return false;   // outside the linked tree
    let born = false;
    if (!eid) {
      eid = this.key(el);
      this.els.set(el, eid); this.page.set(eid, el);
      this.f.load(eid, 'DomNode', JSON.stringify(this.read(el)));
      born = true;
    } else this.refresh(el, now);
    for (const c of el.children) born = this.adopt(c, now) || born;
    if (el.shadowRoot) {
      this.watch(el.shadowRoot);
      for (const c of el.shadowRoot.children) born = this.adopt(c, now) || born;
    }
    return born;
  }

  /** A known element changed: what differs from the field is written (so a pack's own write never echoes). */
  refresh(el, now) {
    const eid = this.els.get(el), m = this.get(eid) || {}, p = this.read(el);
    for (const [k, v] of Object.entries(p)) if (JSON.stringify(m[k] ?? null) !== JSON.stringify(v ?? null)) this.f.write(eid, k, JSON.stringify(v ?? null), now);
    for (const k of Object.keys(m)) if (!(k in p) && m[k] != null && !HOST_PROPS.has(k) && !['page', 'tag', 'parent', 'id', 'text'].includes(k)) this.f.write(eid, k, 'null', now);   // an attribute the element no longer has
  }

  up(el) { const p = el.parentNode; return p instanceof ShadowRoot ? p.host : p; }

  read(el) {
    const up = el === this.top ? null : this.els.get(this.up(el));
    const text = [...el.childNodes].filter(n => n.nodeType === 3).map(n => n.data).join('').trim();
    const p = { page: true, tag: el.tagName.toLowerCase(), parent: up || null, id: el.id || null, text: text || null };
    for (const a of el.getAttributeNames()) p[a] = a === 'hidden' || a === 'disabled' ? (el.hasAttribute(a) || null) : el.getAttribute(a);   // every attribute the element has: no list
    if (VALUE_TAGS.has(p.tag)) p.value = el.value;
    return p;
  }

  key(el) {
    if (el.id) {
      const k = `${NODE}page:#${el.id}`;
      if (!this.page.has(k) && this.f.get(k) === 'null') return k;
      return `${k}~${++this.n}`;                                 // ids repeat across shadow roots
    }
    let k;
    do k = `${NODE}page:${++this.n}`; while (this.f.get(k) !== 'null');
    return k;
  }
}

/**
 * Follow the seat's field: start from its snapshot (/ui/fieldvm: the seat's packs and every entity of a class
 * they declare on), then apply each `field.write` from the seat's /event stream. When the stream ends, it
 * reconnects and starts from a fresh snapshot (nothing missed). Read-only toward the seat: what the page's own
 * packs write stays in the page. `opts.packs` adds page packs (views) on top of the seat's.
 */
export async function connect(root, opts = {}) {
  const host = await start(root, { packs: {}, wasm: opts.wasm });
  if (opts.link) host.link(opts.link);                       // the page's own DOM in the field too
  const status = opts.onStatus || (() => {});
  let stopped = false;
  host.stop = () => { stopped = true; };
  const order = (e) => (e.cls === 'Goal' ? 0 : 1);           // a goal's list exists before its tasks' rows
  async function snapshot() {
    const r = await fetch('/ui/fieldvm', { credentials: 'same-origin' });
    if (!r.ok) throw new Error(`snapshot: ${r.status}`);
    const snap = await r.json();
    for (const [name, src] of Object.entries(snap.packs || {})) if (name !== 'goalgraph') host.pack(name, src);
    for (const [name, src] of Object.entries(opts.packs || {})) host.pack(name, src);
    for (const e of [...snap.entities].sort((a, b) => order(a) - order(b))) host.feed(e.eid, e.cls, e.props, true);
    status(`following ${snap.entities.length} entities`);
  }
  async function follow() {
    const r = await fetch('/ui/serve/event', { credentials: 'same-origin', headers: { Accept: 'text/event-stream' } });
    if (!r.ok || !r.body) throw new Error(`stream: ${r.status}`);
    const reader = r.body.getReader();
    const dec = new TextDecoder();
    let buf = '';
    while (!stopped) {
      const { value, done } = await reader.read();
      if (done) return;
      buf += dec.decode(value, { stream: true });
      let i;
      while ((i = buf.indexOf('\n\n')) >= 0) {
        const block = buf.slice(0, i); buf = buf.slice(i + 2);
        const data = block.split('\n').filter(l => l.startsWith('data:')).map(l => l.slice(5).trim()).join('\n');
        if (!data) continue;
        let ev; try { ev = JSON.parse(data); } catch { continue; }
        const w = ev && ev.payload && typeof ev.payload === 'object' ? ev.payload : ev;
        const e = w && { ...w, ...(w.properties || {}) };     // the seat's /event puts an event's fields in `properties`
        if (!e) continue;
        if (e.type === 'field.pack') { if (e.name !== 'goalgraph') host.pack(e.name, e.c1f); status(`pack ${e.name} reloaded`); continue; }
        if (e.type === 'field.remove') { host.drop(e.eid); continue; }   // #1054
        if (e.type !== 'field.write') continue;
        host.feed(e.eid, e.cls, e.props || { [e.prop]: e.new }, true);
      }
    }
  }
  (async () => {
    let wait = 1000;
    while (!stopped) {
      try { await snapshot(); wait = 1000; await follow(); status('stream ended: resyncing'); }
      catch (err) { status(String(err)); }
      await new Promise(res => setTimeout(res, wait));
      wait = Math.min(wait * 2, 30000);
    }
  })();
  return host;
}
