// The forms of Memo's development tree (docs/face-forms.md, #1143): the behaviour descriptions in membrane/packs/face-forms.json
// must separate. Invented summaries of behaviour, in other words than the descriptions, are embedded by the seat's embedder and
// matched by the rules of section 4: the candidates are the current form and its children; the nearest wins if it leads the second
// by MARGIN and is not the current form, otherwise he stays; below FLOOR he becomes the Alien. The cosine table is printed. Skips
// (exit 0) when the embedder is not reachable. One request, about 45 short strings, to an Ollama that is already running; nothing
// is pulled or loaded by this test.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const MARGIN = 0.03;                                   // proposal, not approved: set before the first run, not fitted to this check
const FLOOR = 0.45;                                    // proposal, not approved: chosen after the first run (nonsense best 0.37, weakest real fit 0.49)
const HOST = process.env.EMBED_HOST || 'http://127.0.0.1:11434';
const MODEL = process.env.EMBED_MODEL || 'mxbai-embed-large';   // the boot fact `embed_model` of the head seat

const all = JSON.parse(readFileSync(fileURLToPath(new URL('../../membrane/packs/face-forms.json', import.meta.url)), 'utf8'))
  .entities.map((e) => e.properties);
const forms = all.filter((f) => f.taken_by === 'match');           // the Alien is taken by the floor: no description is matched
assert.equal(all.filter((f) => f.taken_by === 'floor').map((f) => f.id).join(), 'alien', 'the Alien is the one form the floor takes');
const byId = Object.fromEntries(forms.map((f) => [f.id, f]));
for (const f of forms) assert.ok(f.parent === null || byId[f.parent], `${f.id}: its parent is a form`);
// every form has a head: the character of the console face that draws it (a key of the face's characters.json; docs/console-face.md 5s lists them)
const CHARACTERS = { baby: 'baby', peep: 'babytux', bux: 'tux', sage: 'vulcan', kozak: 'cossack', octopus: 'octopus', cat: 'butters', crow: 'crow', owl: 'owl', amoeba: 'amoeba', atom: 'atom', bit: 'bit', kilobit: 'kilobit', megabit: 'megabit', byte: 'byte', kilobyte: 'kilobyte', megabyte: 'megabyte',
  axolotl: 'axolotl', hedgehog: 'hedgehog', dolphin: 'dolphin', dog: 'dog', parrot: 'parrot', whale: 'whale', crystal: 'crystal', gem: 'gem', star: 'star', gas: 'gascloud' };
for (const f of forms) { assert.ok(f.head, `${f.id} has a head`); assert.equal(f.character, CHARACTERS[f.id], `${f.id}: its character`); }
assert.equal(all.find((f) => f.id === 'alien').character, 'alien', 'the Alien has a head too');
assert.equal(new Set(Object.values(CHARACTERS)).size, Object.keys(CHARACTERS).length, 'one character per form');
// the head size of the generalist line (docs/face-forms.md section 2a): proposals, not approved; only the six forms of the two lines have a scale
const SCALES = { bit: 0.32, byte: 0.42, kilobit: 0.52, kilobyte: 0.62, megabit: 0.8, megabyte: 1.0 };
for (const f of forms) assert.equal(f.scale, SCALES[f.id], `${f.id}: its head scale (undefined = full size)`);
assert.ok(SCALES.bit < SCALES.byte && SCALES.byte < SCALES.kilobit && SCALES.kilobit < SCALES.kilobyte && SCALES.kilobyte < SCALES.megabit && SCALES.megabit < SCALES.megabyte && SCALES.megabyte <= 1, 'the head grows along the ladder bit < byte < kilobit < kilobyte < megabit < megabyte and never past the box');
const children = (id) => forms.filter((f) => f.parent === id).map((f) => f.id);

// the shape of the tree (docs/face-forms.md section 2): ONE root, Bit; under it the two robot lines, Amoeba (everything alive) and Atom (the elementals);
// under Amoeba the animals, Peep and Baby, and under Baby the humanoids Sage and Kozak; Alien is outside; 28 forms. Needs no embedder, so it runs even when the check below is skipped.
const kids = (id) => children(id).sort().join();
assert.equal(forms.length + 1, 28, '28 forms with the Alien');
assert.deepEqual(forms.filter((f) => f.parent === null).map((f) => f.id), ['bit'], 'one root: Bit');
for (const f of forms) {                                             // every chain of parents ends at Bit, and none is a cycle
  const seen = new Set(); let x = f;
  while (x.parent !== null) { assert.ok(!seen.has(x.id), `${f.id}: no cycle`); seen.add(x.id); x = byId[x.parent]; }
  assert.equal(x.id, 'bit', `${f.id}: its chain of parents ends at Bit`);
}
assert.equal(byId.baby.parent, 'amoeba', 'Baby comes after Amoeba');
assert.equal(kids('baby'), 'kozak,sage', 'the humanoids hang under Baby');
assert.equal(kids('bit'), 'amoeba,atom,byte,kilobit', 'under Bit: the two robot lines, Amoeba and Atom');
assert.equal(kids('kilobit'), 'megabit'); assert.equal(kids('byte'), 'kilobyte'); assert.equal(kids('kilobyte'), 'megabyte');
assert.equal(kids('amoeba'), 'axolotl,baby,cat,crow,hedgehog,octopus,owl,peep', 'everything alive is under Amoeba: the animals, Peep and Baby');
assert.equal(kids('peep'), 'bux,dog,dolphin,parrot'); assert.equal(kids('sage'), 'whale');
assert.equal(kids('atom'), 'crystal,gas', 'the elementals are under Atom'); assert.equal(kids('gas'), 'star'); assert.equal(kids('crystal'), 'gem');
for (const id of ['kozak', 'octopus', 'whale', 'star', 'gem']) assert.equal(kids(id), '', `${id} has no children`);

// from: the form he is now; want: the form he must be after the match ('stay' = the same form, 'alien' = taken by the floor,
// null = printed and not asserted: it records a finding of docs/face-forms.md section 5: a routine-keeper at Bit stays at Bit, and an odd
// behaviour told in the vocabulary of the summaries stays near some form, so the floor takes only what is far from every form)
const CASES = [
  { name: 'grown toward people', from: 'amoeba', want: null, text: 'He began to ask a great many questions and tried his hand at a little of everything, reading, writing and chatting in turn, with nothing leading yet.' },
  { name: 'talker',        from: 'amoeba',     want: 'peep',    text: 'Most days he was in conversation with many different people, answered within seconds, welcomed newcomers by name and recalled what each of them had asked before.' },
  { name: 'recluse',       from: 'amoeba',     want: 'hedgehog', text: 'Each time he was told no he went quiet for a long while; he did very little, only in small careful steps, and seldom came out at all.' },
  { name: 'self-healer',   from: 'amoeba',     want: 'axolotl', text: 'Things kept going wrong, a crash here and a failed job there, and every time he started over cleanly and was back to normal at once, still behaving like a newcomer.' },
  { name: 'nonsense',      from: 'bit',     want: 'alien',   text: 'The quick brown fox sent a tax invoice for turnips on a purple Thursday.' },
  { name: 'moon tides',   from: 'bit',     want: 'alien',   text: 'He measured the tides on the moon with a ruler made of cheese and sang to the chairs.' },
  { name: 'odd mix @bit',  from: 'bit',     want: null,      text: 'Every day he sat facing a wall in total silence for eleven minutes, then sent one enormous message shaped like a spiral, then deleted it and hummed.' },
  { name: 'routine @bit',  from: 'bit',     want: null,      text: 'He did the same few chores at the same hours each day and little else.' },
  { name: 'machine',       from: 'bit',     want: 'stay',     text: 'He took one unit of work at a time and did it the same exact way every time: ran the same command on the same file, checked the result, moved on to the next unit, and never improvised.' },
  { name: 'reacts',        from: 'bit',     want: 'amoeba',  text: 'No two days were alike: he drifted toward whoever and whatever gave him something to work on, pulled back from what went badly, and changed how he behaved to suit the company he was in.' },
  { name: 'touched',       from: 'bit',     want: 'atom',    text: 'He did nothing at all until something touched him, then made one small reaction, a single tiny change of state, and went back to rest; almost nothing else happened.' },
  { name: 'routine',       from: 'peep',    want: 'bux', text: 'Every morning at the same time he did the same chores, and again every evening, always in the same order, checking the same handful of things and almost never deviating.' },
  { name: 'still chatty',  from: 'peep',    want: 'stay',    text: 'More of the same talkative days: new faces, greetings, quick friendly answers, and nothing regular about when.' },
  { name: 'quick pinger',  from: 'peep',    want: 'dolphin', text: 'He spent the days in rapid little exchanges, dozens of short messages a minute, trying ideas out on the spot just to see what would happen.' },
  { name: 'fetcher',       from: 'peep',    want: 'dog',     text: 'Whenever someone asked for something he did it immediately, brought back the result and waited for the next request, never leaving his person\'s side.' },
  { name: 'echoer',        from: 'peep',    want: 'parrot',  text: 'He kept repeating the expressions people used around him, copying their turns of phrase, and added new words to his talk every day.' },
  { name: 'reader',        from: 'baby',  want: 'sage',    text: 'He spent his days going through documents and notes, pondering, and posed many questions; he set down very little in writing and nobody ever said no to him.' },
  { name: 'doer',          from: 'baby',  want: 'kozak',   text: 'He built things all day: edited files, started programs, repaired what broke and kept going from one command to the next, whatever the pushback.' },
  { name: 'balanced',      from: 'baby',  want: 'stay',    text: 'A little of everything again: some chatting, some reading, some writing of files, some commands, and no kind of work ahead of the others.' },
  { name: 'reader+doer',   from: 'baby',  want: 'stay',    text: 'Half his time went on reading and reflecting, the other half on changing files and running commands, evenly split.' },
  { name: 'night watcher', from: 'amoeba',  want: 'owl',     text: 'He was up through the night watching the instruments and the logs, and sent a warning only when one reading looked off.' },
  { name: 'parallel',      from: 'amoeba',  want: 'octopus', text: 'He ran many jobs side by side, passing parts of each to helper programs and tools, and changed his plan whenever the situation shifted.' },
  { name: 'wanderer',      from: 'amoeba',  want: 'cat',     text: 'He did his own thing whenever he liked, ignored half of what he was asked, poked around out of curiosity when things were quiet, and napped for hours.' },
  { name: 'puzzle solver', from: 'amoeba',  want: 'crow',    text: 'He found clever ways to reach goals with whatever tools were around, and remembered exactly who had asked what and where each thing had been put.' },
  { name: 'elder',         from: 'sage',    want: 'whale',   text: 'After a very long life he held more memory than anyone, did almost nothing and said little, but when he spoke it was long and drew on everything he had seen.' },
  { name: 'rule keeper',   from: 'atom',    want: 'crystal', text: 'He followed the rules to the letter, took each step exactly as before, never once made a mistake, and was no different from one season to the next.' },
  { name: 'sprawl',        from: 'atom', want: 'gas',     text: 'His work was scattered across a dozen machines and a score of other programs, nothing in charge of it, drifting from one thing to the next.' },
  { name: 'producer',      from: 'gas',   want: 'star',    text: 'He turned out a steady flood of files and results all day, sent much of it to the seats nearby, and now and then a sudden huge burst.' },
  { name: 'sought out',    from: 'crystal', want: 'gem',     text: 'After years of keeping to exact rules and never once making a mistake, others came to rely on him for the one thing he did flawlessly and brought him that work from all around, while he stayed exactly as he was.' },
  { name: 'settled worker', from: 'bit',     want: 'kilobit',  text: 'After many months his work had settled into quick mixed runs: a few chats, then some files, then commands, then searches, then a timed job, each kind taking a similar share week after week and each done without fuss or mistakes.' },
  { name: 'settled stays',  from: 'kilobit', want: 'stay',     text: 'Another quiet, even week of quick mixed runs: the same kinds of work in the same balance as always, reliably done, nothing new and nothing dropped.' },
  { name: 'vast load',      from: 'kilobit', want: 'megabit',  text: 'Years in, he carried a huge and growing load day and night: hundreds of people and many other programs depended on him, he took on every new kind of job that appeared without dropping any old one, and he drew on the whole long record of what had worked.' },
  { name: 'keeper',         from: 'bit',     want: 'byte',     text: 'He spent his days writing things down: notes on each conversation, records of what he had run, and a steady tidying of it all, renaming and linking entries so he could find them again; most questions he answered straight from what he had saved.' },
  { name: 'keeper stays',   from: 'byte',    want: 'stay',     text: 'Another busy day of noting things down, filing them and linking them to the older entries, and answering from his own records.' },
  { name: 'settled keeper', from: 'byte',    want: 'kilobyte', text: 'For a long time now his week had been the same even round of writing up, filing and linking what he knew, with new entries slotted in beside old ones, and nearly every question answered from his well-ordered store.' },
  { name: 'vast keeper',    from: 'kilobyte', want: 'megabyte', text: 'Years in, his store was immense and kept growing: records of countless people and programs, filed the moment they arrived, consulted at all hours, and almost nothing ever had to be looked up elsewhere.' },
  { name: 'slow reader',    from: 'baby',     want: 'sage',     text: 'He spent his days reading through documents and notes and thinking them over slowly; he wrote very little down, and never tidied or filed what he had read.' },
  { name: 'quiet store @baby', from: 'baby',   want: null,       text: 'He held a great deal of memory and kept it close, spoke rarely and at length when he did, and otherwise let the hours pass in quiet.' },
];


let vectors;
try {
  const r = await fetch(`${HOST}/api/embed`, { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ model: MODEL, input: [...forms.map((f) => f.description), ...CASES.map((c) => c.text)] }), signal: AbortSignal.timeout(60000) });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  vectors = (await r.json()).embeddings;
  assert.equal(vectors.length, forms.length + CASES.length);
} catch (e) {
  console.log(`SKIP forms_match: the embedder at ${HOST} (${MODEL}) is not reachable: ${e.message}`);
  process.exit(0);
}

const norm = (v) => { const n = Math.hypot(...v); return v.map((x) => x / n); };
const cos = (a, b) => a.reduce((s, x, i) => s + x * b[i], 0);
const fv = Object.fromEntries(forms.map((f, i) => [f.id, norm(vectors[i])]));
const cv = CASES.map((_, i) => norm(vectors[forms.length + i]));

// the rule of docs/face-forms.md section 4
const decide = (from, v) => {
  const ranked = [from, ...children(from)].map((id) => ({ id, c: cos(v, fv[id]) })).sort((a, b) => b.c - a.c);
  const lead = ranked[0].c - (ranked[1] ? ranked[1].c : 0);
  if (ranked[0].c < FLOOR) return { becomes: 'alien', ranked, lead };            // near nothing: the Alien, not "stay and wait"
  const becomes = ranked[0].id !== from && lead >= MARGIN ? ranked[0].id : 'stay';
  return { becomes, ranked, lead };
};

// the table: each summary against the candidates of its fork (what the operator reads), with the decision and the lead
console.log(`cosine of each summary to its fork's candidates; MARGIN ${MARGIN}, FLOOR ${FLOOR} (proposals)`);
let minWinLead = Infinity, minStayGap = Infinity, failures = [];
CASES.forEach((c, i) => {
  const d = decide(c.from, cv[i]);
  const cand = d.ranked.map((r) => `${r.id} ${r.c.toFixed(3)}`).join(', ');
  const ok = c.want === null || d.becomes === c.want;
  console.log(`${`${c.name} (${c.from})`.padEnd(24)} ${d.becomes.padEnd(9)} lead ${d.lead.toFixed(3)}  [${cand}]${c.want === null ? '   (not asserted)' : ok ? '' : '   <- WANTED ' + c.want}`);
  if (c.want !== null && c.want !== 'stay' && c.want !== 'alien' && d.becomes === c.want) minWinLead = Math.min(minWinLead, d.lead);
  if (c.want === 'stay') minStayGap = Math.min(minStayGap, Math.abs(d.lead - MARGIN));
  if (!ok) failures.push(`${c.name}: from ${c.from} became ${d.becomes}, wanted ${c.want}`);
});
const aliens = CASES.map((c, i) => ({ c, d: decide(c.from, cv[i]) })).filter((x) => x.c.want === 'alien');
console.log(`smallest lead among the form wins: ${minWinLead.toFixed(3)}; the Aliens' best cosines: ${aliens.map((x) => x.d.ranked[0].c.toFixed(3)).join(', ')}; the weakest real fit: ${Math.min(...CASES.map((c, i) => c.want && c.want !== 'alien' ? decide(c.from, cv[i]).ranked[0].c : 9)).toFixed(3)}`);

assert.deepEqual(failures, [], 'every summary lands where the descriptions were meant to send it');
console.log('forms_match: ok');
