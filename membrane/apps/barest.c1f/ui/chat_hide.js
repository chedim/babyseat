// The cage's chat is hidden by default and comes on demand (docs/babyide.md, "The chat is on demand"). Hidden: only an icon in the bottom-left corner with a counter of the unread messages from the agent;
// shown: the chat box floats in the centre. The class `nv-chat-away` on the root hides the box (app.css). CONSTANTS ARE PROPOSALS, NOT APPROVED.
export const IDLE = 4000;   // ms of quiet after which a shown chat hides (never with text in the input or the pointer over the box)
const PRINTABLE_NOT_TYPING = new Set([' ', '?', '+', '=']);   // the canvas's own keys: they are not a start of typing

export class ChatHide {
  /** root: the `.nowview` element; opt: after(ms, fn) -> cancel (default setTimeout), doc (default document), observe(el, fn) (default MutationObserver) */
  constructor(root, opt = {}) {
    this.root = root; this.shown = false; this.over = false; this.cancel = null; this.unread = 0; this.seen = this.seatCount();
    this.refocus = opt.refocus || (() => {}); this.later = opt.later || ((f) => setTimeout(f, 0));
    this.after = opt.after || ((ms, f) => { const t = setTimeout(f, ms); return () => clearTimeout(t); });
    const doc = opt.doc || (typeof document !== 'undefined' ? document : null), d = root.ownerDocument;
    this.icon = d.createElement('button'); this.icon.setAttribute('type', 'button'); this.icon.setAttribute('aria-label', 'Chat'); this.icon.setAttribute('tabindex', '-1'); this.icon.className = 'nv-chat-icon'; this.icon.classList.add('nv-chat-icon');
    if (d.createElementNS) {   // the glyph: a speech bubble drawn as SVG, no text label
      const NS = 'http://www.w3.org/2000/svg', svg = d.createElementNS(NS, 'svg'), path = d.createElementNS(NS, 'path'); svg.setAttribute('viewBox', '0 0 24 24'); svg.setAttribute('aria-hidden', 'true');
      path.setAttribute('d', 'M4 4h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H10l-5 4v-4H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z'); svg.appendChild(path); this.icon.appendChild(svg);
    }
    this.icon.addEventListener('pointerdown', (e) => { if (e.preventDefault) e.preventDefault(); });   // a press on the icon does not move the focus: Space still reaches the canvas
    this.count = d.createElement('span'); this.count.className = 'nv-chat-count'; this.icon.appendChild(this.count); root.appendChild(this.icon);
    this.icon.addEventListener('click', () => this.talk());
    const m = root.querySelector('.nv-main'); if (m) {
      m.addEventListener('pointerenter', () => { this.over = true; });
      m.addEventListener('pointerleave', () => { this.over = false; this.rearm(); });
      m.addEventListener('keydown', (e) => { this.had = !!(this.input() && this.input().value); }, true);   // before the page's own handler sends and clears the draft
      m.addEventListener('keydown', (e) => { e.stopPropagation(); if (e.key === 'Escape') { this.hide(); return; } if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && this.had) { this.hide(); return; } this.rearm(); });   // Enter sends: the chat closes at once (Shift+Enter is a newline)
      m.addEventListener('submit', () => this.hide());   // the send button
    }
    this.docDown = (e) => { const t = e && e.target; if (this.shown && !(m && m.contains(t)) && !(this.icon.contains && this.icon.contains(t))) this.hide(); };
    this.typed = (e) => { const a = doc && doc.activeElement; if (!this.shown && e.key && e.key.length === 1 && !PRINTABLE_NOT_TYPING.has(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey && !(a && a.closest && a.closest('input, textarea, select, [contenteditable]'))) { this.show(); this.later(() => this.focusInput()); } };   // the page's hand-off writes the letter into the draft; the REAL focus (caret, Backspace) is ours to move: the graph's `focused` may already be true, and a same-value write does not refire
    if (doc && doc.addEventListener) { doc.addEventListener('pointerdown', this.docDown, true); doc.addEventListener('keydown', this.typed, true); }   // the typing itself is the existing auto-focus (fieldvm track_typing + now_view.c1f): this only shows the box first, so the focus is not on a hidden element
    const ex = root.querySelector('.nv-exchange'); if (ex) (opt.observe || ((el, f) => new MutationObserver(f).observe(el, { childList: true, subtree: true })))(ex, () => this.arrive());
    this.paint();
  }
  input() { return this.root.querySelector('.nv-box textarea'); }
  seatCount() { return this.root.querySelectorAll ? this.root.querySelectorAll('.nv-seat').length : 0; }
  paint() {
    this.root.classList.toggle('nv-chat-away', !this.shown); this.count.textContent = this.unread > 0 ? String(this.unread) : ''; this.icon.classList.toggle('nv-chat-new', this.unread > 0);
  }
  show() { this.shown = true; this.unread = 0; this.seen = this.seatCount(); this.paint(); this.rearm(); }
  hide() { if (this.cancel) { this.cancel(); this.cancel = null; } this.shown = false; this.over = false; const i = this.input(); if (i && i.blur) i.blur(); this.refocus(); this.seen = this.seatCount(); this.paint(); }   // the focus goes back to the canvas
  /** Space on the canvas, or the icon: open the chat on demand (the input has the focus) */
  talk() { this.show(); this.focusInput(); this.later(() => this.focusInput()); }
  /** focus the input (it is rendered now) with the caret after what is in it */
  focusInput() { const i = this.input(); if (!i || !i.focus) return; i.focus(); if (i.setSelectionRange && i.value) i.setSelectionRange(i.value.length, i.value.length); }
  /** the exchange changed: while hidden, new lines from the agent raise the counter (no auto-show) */
  arrive() { const n = this.seatCount(); if (!this.shown && n > this.seen) { this.unread += n - this.seen; this.paint(); } this.seen = n; }
  /** (re)start the quiet pause; when it ends the chat hides, unless the input has text or the pointer is over it (then it waits again) */
  rearm() {
    if (!this.shown) return; if (this.cancel) this.cancel();
    this.cancel = this.after(IDLE, () => { const i = this.input(); if (this.over || (i && i.value)) { this.rearm(); return; } this.hide(); });
  }
}
