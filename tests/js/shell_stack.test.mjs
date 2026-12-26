// The centre of the page as an ACTIVITY STACK (docs/shell-activities.md; membrane/apps/barest.c1f/shell_view.c1f) on the wasm engine in Node: home is never popped, push shows an activity with its topic,
// pop goes back through the history, a nav tab resets the stack to that tab, an app overrides home by writing a `Home:<x>` entity, and the barest page (no Home) rests on `now`.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');
const T0 = 1_800_000_000;
function world(pre) {
  const f = new Field();
  f.set_pack('dom', "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n");
  f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
  f.set_pack('shell_view', read('../../membrane/apps/barest.c1f/shell_view.c1f'));
  assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the shell loads');
  const w = { f, t: T0, log: [] };
  w.flush = () => { for (;;) { const o = JSON.parse(f.drain()); w.log.push(...o.writes); const gone = o.writes.filter((x) => x.prop === 'retire' && x.new === true); for (const x of gone) f.remove(x.eid, w.t); if (!gone.length) return; } };
  w.get = (e) => JSON.parse(f.get(e)) || {};
  w.write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), w.t); w.flush(); };
  w.n = 0; w.seq = () => ++w.n;
  w.push = (view, topic) => w.write('Shell:main', 'push', { view, topic, at: w.seq() });
  w.pop = () => w.write('Shell:main', 'pop', w.seq());
  if (pre) pre(w);
  f.load('Shell:main', 'Shell', '{}'); f.load('Conn:page', 'Conn', '{}'); w.write('Conn:page', 'hidden', false); w.write('Shell:main', 'open', true);
  for (const [n, t, o] of [['now', 'Now', 5], ['a', 'A', 10], ['b', 'B', 20]]) { f.load('Nav:' + n, 'Nav', '{}'); w.write('Nav:' + n, 'title', t); w.write('Nav:' + n, 'order', o); }
  w.sh = () => w.get('Shell:main'); w.act = () => ['now', 'a', 'b'].filter((n) => w.get('Nav:' + n).active);
  return w;
}
let n = 0;
const scenario = (name, fn) => { fn(); n++; console.log('  ok', name); };

scenario('the barest page (no Home) rests on now, with an empty stack, no topic and no Back', () => {
  const w = world();
  assert.equal(w.sh().view, 'now'); assert.deepEqual(w.act(), ['now']); assert.deepEqual(w.sh().stack || [], []); assert.equal(w.sh().topic ?? null, null);
  assert.equal(w.get('DomNode:shell:back').hidden, true);
});
scenario('push shows the activity with its topic; the stack is the history; Back appears', () => {
  const w = world(); w.push('b', 'T:1');
  assert.equal(w.sh().view, 'b'); assert.deepEqual(w.act(), ['b']); assert.equal(w.sh().topic, 'T:1'); assert.equal(w.sh().stack.length, 1);
  assert.equal(w.get('DomNode:shell:back').hidden, false);
  w.push('a', 'T:2'); assert.equal(w.sh().view, 'a'); assert.equal(w.sh().topic, 'T:2'); assert.equal(w.sh().stack.length, 2);
});
scenario('pop goes back through the history to home, and Back at home does nothing', () => {
  const w = world(); w.push('b', 'T:1'); w.push('a', 'T:2');
  w.pop(); assert.equal(w.sh().view, 'b'); assert.equal(w.sh().topic, 'T:1'); assert.deepEqual(w.act(), ['b']);
  w.pop(); assert.equal(w.sh().view, 'now'); assert.deepEqual(w.sh().stack, []); assert.equal(w.sh().topic ?? null, null); assert.equal(w.get('DomNode:shell:back').hidden, true);
  w.pop(); assert.equal(w.sh().view, 'now'); assert.deepEqual(w.act(), ['now']);
});
scenario('the Back button pops', () => {
  const w = world(); w.push('b', 'T:1'); w.write('DomNode:shell:back', 'clicked', w.t + 1);
  assert.equal(w.sh().view, 'now'); assert.deepEqual(w.sh().stack, []);
});
scenario('a nav tab resets the stack to that tab (the home tab too)', () => {
  const w = world(); w.push('b', 'T:1'); w.push('a', 'T:2');
  w.write('DomNode:shell:nav:b', 'clicked', w.t + 1);
  assert.equal(w.sh().view, 'b'); assert.deepEqual(w.sh().stack, []); assert.equal(w.sh().topic ?? null, null);
  w.push('a', 'T:3'); w.write('DomNode:shell:nav:now', 'clicked', w.t + 2);
  assert.equal(w.sh().view, 'now'); assert.deepEqual(w.sh().stack, []);
  w.push('b', 'T:4'); w.write('DomNode:shell:nav:b', 'clicked', w.t + 3);   // the tab of the activity shown: the activity ends, the tab's own page stays
  assert.deepEqual(w.sh().stack, []); assert.equal(w.sh().topic ?? null, null);
});
scenario('a write of view to something that is not the top empties the stack', () => {
  const w = world(); w.push('b', 'T:1'); w.write('Shell:main', 'view', 'a');
  assert.deepEqual(w.sh().stack, []); assert.deepEqual(w.act(), ['a']);
});
scenario('an app overrides home by a Home entity: the highest rank wins; it is the root of the stack', () => {
  const w = world((w) => { w.f.load('Home:ide', 'Home', JSON.stringify({ view: 'a', rank: 10 })); w.f.load('Home:other', 'Home', JSON.stringify({ view: 'b', rank: 1 })); });
  assert.equal(w.sh().view, 'a'); assert.deepEqual(w.act(), ['a']);
  w.push('now', 'T:1'); assert.equal(w.sh().view, 'now'); w.pop(); assert.equal(w.sh().view, 'a'); w.pop(); assert.equal(w.sh().view, 'a');
});
scenario('a Home that arrives after the page opened is shown when nothing is pushed', () => {
  const w = world(); assert.equal(w.sh().view, 'now'); w.f.load('Home:ide', 'Home', '{}');
  w.write('Home:ide', 'rank', 10); w.write('Home:ide', 'view', 'a');
  assert.equal(w.sh().view, 'a');
  const v = world(); v.push('b', 'T:1'); v.f.load('Home:ide', 'Home', '{}'); v.write('Home:ide', 'view', 'a'); assert.equal(v.sh().view, 'b', 'a pushed activity stays');
});
scenario('a push from a tab remembers the tab: pop returns to it, not to home', () => {
  const w = world(); w.write('DomNode:shell:nav:a', 'clicked', w.t + 1); w.push('b', 'T:1');
  assert.equal(w.sh().view, 'b'); w.pop(); assert.equal(w.sh().view, 'a'); assert.deepEqual(w.sh().stack, []); assert.equal(w.get('DomNode:shell:back').hidden, true);
  w.pop(); assert.equal(w.sh().view, 'a', 'Back with nothing pushed does nothing');
});
scenario('the card activity: shown in the centre in place of the views, no nav tab, Close / Esc / Back pop to where it was opened from', () => {
  const w = world(); w.write('DomNode:shell:nav:a', 'clicked', w.t + 1);
  w.push('card', 'T:9');
  assert.equal(w.sh().view, 'card'); assert.equal(w.sh().topic, 'T:9'); assert.deepEqual(w.act(), []); assert.equal(w.get('DomNode:shell:root')['data-card'], 'true');
  assert.equal(w.get('DomNode:shell:nav:card').tag, undefined, 'a card is not a tab'); assert.equal(w.get('DomNode:shell:panel')['data-page'], 'true');
  assert.equal(w.get('DomNode:shell:panel')['aria-hidden'], 'false');
  w.write('DomNode:shell:panelclose', 'clicked', w.t + 2);
  assert.equal(w.sh().view, 'a'); assert.deepEqual(w.act(), ['a']); assert.equal(w.get('DomNode:shell:root')['data-card'], 'false'); assert.equal(w.get('DomNode:shell:panel')['data-page'], 'false');
  w.push('card', 'T:10'); w.write('DomNode:shell:panel', 'key', { key: 'Escape', time: w.t + 3 }); assert.equal(w.sh().view, 'a');
  w.push('card', 'T:11'); w.write('DomNode:shell:back', 'clicked', w.t + 4); assert.equal(w.sh().view, 'a');
  w.push('card', 'T:12'); w.write('DomNode:shell:nav:b', 'clicked', w.t + 5); assert.equal(w.sh().view, 'b'); assert.equal(w.get('DomNode:shell:root')['data-card'], 'false', 'a tab ends the card');
});
scenario('the slide-over is still the same panel: open = true shows it as before, Close closes it', () => {
  const w = world(); w.write('Panel:detail', 'title', 'x'); w.write('Panel:detail', 'open', true);
  assert.equal(w.get('DomNode:shell:panel')['data-open'], 'true'); assert.equal(w.get('DomNode:shell:panel')['data-page'] ?? 'false', 'false');
  w.write('DomNode:shell:panelclose', 'clicked', w.t + 1); assert.equal(w.get('Panel:detail').open, false); assert.equal(w.sh().view, 'now');
});
console.log(n + ' scenarios passed');
