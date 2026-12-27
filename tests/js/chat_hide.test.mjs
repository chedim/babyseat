// the chat is hidden by default and comes on demand in the cage (docs/babyide.md, "The chat is on demand"): a state machine on a minimal DOM and a fake clock
import assert from 'node:assert/strict';
import { ChatHide, IDLE } from '../../membrane/apps/barest.c1f/ui/chat_hide.js';

class El {
  constructor(tag = 'div') { this.tag = tag; this.kids = []; this.on = {}; this.cls = new Set(); this.value = ''; this.text = ''; this.focused = false; this.attrs = {}; this.classList = { toggle: (c, f) => { f ? this.cls.add(c) : this.cls.delete(c); }, contains: (c) => this.cls.has(c), add: (c) => this.cls.add(c) }; }
  addEventListener(t, f) { (this.on[t] = this.on[t] || []).push(f); }
  fire(t, e = {}) { for (const f of this.on[t] || []) f({ target: this, preventDefault() {}, stopPropagation() {}, ...e }); }
  appendChild(k) { this.kids.push(k); k.parent = this; return k; }
  contains(o) { for (let e = o; e; e = e.parent) if (e === this) return true; return false; }
  focus() { this.focused = true; } blur() { this.focused = false; }
  querySelectorAll(q) { return q === '.nv-seat' ? this.seat : []; }
  querySelector(q) { return q === '.nv-box textarea' ? this.input : q === '.nv-main' ? this.main : q === '.nv-exchange' ? this.ex : null; }
  setAttribute(k, v) { this.attrs[k] = v; }
}
function rig() {
  const root = new El(), doc = new El(); doc.activeElement = null; root.seat = []; root.main = root.appendChild(new El()); root.ex = root.main.appendChild(new El()); root.input = root.main.appendChild(new El('textarea')); root.ownerDocument = { createElement: (t) => new El(t) };
  let now = 0; const timers = []; const after = (ms, f) => { const t = { at: now + ms, f }; timers.push(t); return () => { t.dead = true; }; };
  const advance = (ms) => { const end = now + ms; for (;;) { const t = timers.filter((x) => !x.dead && x.at <= end).sort((a, b) => a.at - b.at)[0]; if (!t) break; now = t.at; t.dead = true; t.f(); } now = end; };
  const agent = () => { root.seat.push(new El()); root.ex.arrived(); };
  const laters = []; const ch = new ChatHide(root, { after, doc, later: (f) => laters.push(f), observe: (el, f) => { el.arrived = f; } });
  return { root, ch, advance, agent, doc, icon: ch.icon, laters };
}
let n = 0; const scenario = (name, f) => { f(); n++; };

scenario('hidden by default: only an icon in the corner, the box away, no counter', () => {
  const { root, ch } = rig(); assert.equal(ch.shown, false); assert.ok(root.cls.has('nv-chat-away')); assert.equal(ch.icon.tag, 'button'); assert.equal(ch.icon.text, '', 'no text label: the glyph is drawn'); assert.equal(ch.icon.attrs.tabindex, '-1', 'it never takes the focus'); assert.ok(ch.icon.cls.has('nv-chat-icon')); assert.equal(ch.count.textContent, '', 'no count at 0');
});
scenario('a typed letter shows the box first (the existing auto-focus then puts it in the input); the canvas keys do not', () => {
  const { root, ch, doc } = rig(); doc.fire('keydown', { key: ' ' }); doc.fire('keydown', { key: '?' }); doc.fire('keydown', { key: 'ArrowUp' }); assert.equal(ch.shown, false, 'space, ?, arrows are the canvas keys'); doc.fire('keydown', { key: 'h' }); assert.equal(ch.shown, true); assert.ok(!root.cls.has('nv-chat-away'));
});
scenario('typing in an input of the page does not open the chat', () => {
  const { ch, doc } = rig(); doc.activeElement = { closest: () => ({}) }; doc.fire('keydown', { key: 'h' }); assert.equal(ch.shown, false);
});
scenario('Space (talk) and the icon open it with the focus in the input', () => {
  const a = rig(); a.ch.talk(); assert.equal(a.ch.shown, true); assert.equal(a.root.input.focused, true); const b = rig(); b.icon.fire('click'); assert.equal(b.ch.shown, true); assert.equal(b.root.input.focused, true);
});
scenario('agent lines while hidden only raise the counter (no auto-show); opening resets it', () => {
  const { ch, agent } = rig(); agent(); agent(); assert.equal(ch.shown, false); assert.equal(ch.count.textContent, '2'); assert.ok(ch.icon.cls.has('nv-chat-new')); ch.talk(); assert.equal(ch.count.textContent, '', 'reset on open'); agent(); assert.equal(ch.count.textContent, '', 'shown: nothing is unread');
});
scenario('Escape hides it and returns the focus; a click outside hides, inside does not', () => {
  const { root, ch } = rig(); ch.talk(); root.main.fire('keydown', { key: 'Escape' }); assert.equal(ch.shown, false); assert.equal(root.input.focused, false);
  ch.talk(); ch.docDown({ target: root.input }); assert.equal(ch.shown, true); ch.docDown({ target: new El() }); assert.equal(ch.shown, false);
});
scenario('hides after a quiet pause; never with text or the pointer over it; a keystroke restarts the pause', () => {
  const { root, ch, advance } = rig(); ch.talk(); advance(IDLE - 1); assert.equal(ch.shown, true); advance(2); assert.equal(ch.shown, false);
  ch.talk(); root.input.value = 'hello'; advance(IDLE * 3); assert.equal(ch.shown, true, 'text keeps it'); root.input.value = ''; root.main.fire('pointerenter'); advance(IDLE * 3); assert.equal(ch.shown, true, 'the pointer keeps it'); root.main.fire('pointerleave'); advance(IDLE - 1); root.main.fire('keydown', { key: 'a' }); advance(IDLE - 1); assert.equal(ch.shown, true); advance(2); assert.equal(ch.shown, false);
});
scenario('keys typed in the chat do not reach the canvas', () => {
  const { root, ch } = rig(); ch.talk(); let stopped = false; root.main.fire('keydown', { key: 'x', stopPropagation() { stopped = true; } }); assert.ok(stopped);
});
scenario('sending closes the chat at once (Enter with text, or the send button); Shift+Enter, Enter on an empty input do not; replies then only count; a typed letter opens it again', () => {
  const { root, ch, agent, doc } = rig(); ch.talk(); root.input.value = 'hi'; root.main.fire('keydown', { key: 'Enter', shiftKey: true }); assert.equal(ch.shown, true, 'Shift+Enter is a newline');
  root.input.value = ''; root.main.fire('keydown', { key: 'Enter' }); assert.equal(ch.shown, true, 'nothing to send');
  root.input.value = 'hi'; root.main.fire('keydown', { key: 'Enter' }); assert.equal(ch.shown, false, 'Enter sends and hides'); root.input.value = ''; agent(); assert.equal(ch.count.textContent, '1', 'the reply raises the counter'); doc.fire('keydown', { key: 'q' }); assert.equal(ch.shown, true, 'a letter opens it again'); assert.equal(ch.count.textContent, '');
  ch.talk(); root.input.value = 'again'; root.main.fire('submit'); assert.equal(ch.shown, false, 'the send button hides');
});
scenario('opening by a typed letter moves the REAL focus into the input (caret at the end) once it is shown, even if nothing else would', () => {
  const { root, ch, doc, laters } = rig(); root.input.value = 'q'; let caret = null; root.input.setSelectionRange = (a, b) => { caret = [a, b]; }; doc.fire('keydown', { key: 'q' }); assert.equal(ch.shown, true); laters.splice(0).forEach((f) => f()); assert.equal(root.input.focused, true, 'focus is in the input'); assert.deepEqual(caret, [1, 1], 'the caret is after the letter');
});
scenario('hiding gives the focus back to the canvas', () => {
  let back = 0; const r = rig(); r.ch.refocus = () => back++; r.ch.talk(); r.ch.hide(); assert.equal(back, 1);
});
console.log(n + ' scenarios passed');
