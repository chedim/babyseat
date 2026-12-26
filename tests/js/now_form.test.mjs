// The Now page's input slot (docs/messenger.md, "The input slot"): an open form from the history read is drawn in the place of the text box,
// the mic and Send stay in the same row, Send submits the form as ONE POST {text, form, answer}, and with no form the text box is back.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { initSync, Field } from '../../membrane/apps/barest.c1f/ui/fieldvm_core.js';

const ui = new URL('../../membrane/apps/barest.c1f/ui/', import.meta.url);
initSync({ module: readFileSync(fileURLToPath(new URL('fieldvm_core_bg.wasm', ui))) });
const read = (p) => readFileSync(fileURLToPath(new URL(p, import.meta.url)), 'utf8');

const f = new Field();
f.set_pack('dom', "PACK dom 1\nDomNode.tag getter: this.tag or 'div'\n");
f.set_pack('fetch', read('../../membrane/packs/fetch.c1f'));
f.set_pack('shell_view', read('../../membrane/apps/barest.c1f/shell_view.c1f'));
f.set_pack('now_view', read('../../membrane/apps/barest.c1f/now_view.c1f'));
assert.deepEqual(JSON.parse(f.pack_errors()), {}, 'the view loads');

let t = 1000;
const get = (e) => JSON.parse(f.get(e)) || {};
const write = (e, p, v) => { f.write(e, p, JSON.stringify(v ?? null), t); return JSON.parse(f.drain()).writes; };
f.load('Shell:main', 'Shell', '{}'); f.load('NowView:main', 'NowView', '{}'); f.load('Fetch:now:chat', 'Fetch', '{}'); f.load('Fetch:now:send', 'Fetch', '{}');
write('Shell:main', 'open', true);

const FORM = { eid: 'membrane::Form:ask1', title: 'Pick a model', submit: 'Save', fields: [
  { name: 'model', label: 'Model', kind: 'select', options: ['qwen3:8b', 'qwen3:1.7b'] },
  { name: 'name', label: 'Name' }] };
const answerRead = (input, name) => {
  const id = (get('Fetch:now:chat').request || {}).id || 'now-c-1';
  write('Fetch:now:chat', 'request', { id, url: '/membrane/chat/messages?limit=20', timeout_s: 30 });
  write('Fetch:now:chat', 'request_result', { id: (get('Fetch:now:chat').request || {}).id, status: 'ok', rc: 0, head: '200', http_status: 200, headers: {},
    body: JSON.stringify({ messages: [], more: false, next: null, input, name }), started: t, finished: t, ms: 1 });
};

// the text box is there while no form is open
assert.equal(get('DomNode:now:input').hidden === true, false, 'the text box shows with no form');

answerRead(FORM);
assert.equal(get('DomNode:now:input').hidden, true, 'the text box gives its place to the form');
const fv = get('DomNode:now:fv');
assert.equal(fv.hidden, false, 'the form shows');
assert.equal(fv.parent, 'DomNode:now:box', 'the form is in the box, where the text box was');
// the mic and Send do not move
assert.equal(get('DomNode:now:mic').parent, 'DomNode:now:box');
assert.equal(get('DomNode:now:send').parent, 'DomNode:now:box');
assert.equal(get('DomNode:now:send').hidden === true, false, 'Send stays');
assert.equal(get('DomNode:now:fv:model').tag, 'select');
assert.equal(get('DomNode:now:fv:model:o:qwen3:1.7b').text, 'qwen3:1.7b');
assert.equal(get('DomNode:now:fv:name').tag, 'input');

// Send submits the form: one POST with the answer
write('DomNode:now:fv:model', 'value', 'qwen3:1.7b');
write('DomNode:now:fv:name', 'value', 'Bob');
write('DomNode:now:form', 'submitted', 1);
const req = get('Fetch:now:send').request;
assert.ok(req, 'a POST went out');
const body = JSON.parse(req.body);
assert.equal(body.text, 'Model: qwen3:1.7b, Name: Bob');
assert.equal(body.form, 'membrane::Form:ask1');
assert.deepEqual(body.answer, [{ name: 'model', label: 'Model', value: 'qwen3:1.7b' }, { name: 'name', label: 'Name', value: 'Bob' }]);

// the seat clears the slot: the text box is back
write('Fetch:now:send', 'request_result', { id: req.id, status: 'ok', rc: 0, head: '202', http_status: 202, headers: {}, body: JSON.stringify({ id: '1-1' }), started: t, finished: t, ms: 1 });
answerRead(null);
assert.equal(get('DomNode:now:input').hidden === true, false, 'the text box is back');
assert.equal(get('DomNode:now:fv').hidden, true, 'the form is gone');
// the page names the seat by its name, Bob until the read says otherwise (never a hardcoded other name)
assert.equal(get('NowView:main').who, 'Bob');
answerRead(null, 'Bobzard');
assert.equal(get('NowView:main').who, 'Bobzard');
assert.equal(get('DomNode:now:bar:n').text, 'Bobzard');
// the wizard (Form:wizard in Chat:main.input, membrane/packs/wizard.c1f) is the only first-run ask: the page has no first-run window of its own
import { existsSync, readdirSync } from 'node:fs';
const app = fileURLToPath(new URL('../../membrane/apps/barest.c1f/', import.meta.url));
assert.equal(existsSync(app + 'firstrun_view.c1f'), false, 'no first-run window pack');
assert.ok(!readdirSync(app).some((x) => /firstrun/.test(x)), 'no first-run file in the app');
assert.ok(!/frwin|frback|firstrun/.test(read('../../membrane/apps/barest.c1f/ui/app.css')), 'no first-run css');
console.log('ok now_form');
