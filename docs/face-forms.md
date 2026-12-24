# The forms: Memo's development tree

Design, a data file and a check (#1143). Built: the forms' data (`membrane/packs/face-forms.json`) and the test that the descriptions separate (`tests/js/forms_match.test.mjs`). Not built: the c1f that summarises Memo's behaviour, embeds it, picks a form and locks it (section 7). Every number on this page is a proposal, not approved.

## 1. What it is

The heads of the console face (docs/console-face.md) are the nodes of a development tree. Memo is born as the root and grows into one of its children when his behaviour is clearly closer to that child than to the others; the choice locks, and from then on the face is the form he grew into. Two seats that live differently end up with different faces from the same code.

A form is a character of the face renderer (a set of numbers, `characters.json` of the face; the faces are drawn by the renderer itself, never converted from pictures) and a description of a way of behaving, in plain words. The description is what is compared; the head is only what it looks like.

There are 22 forms. Six have a head of their own today (the Legion's characters `baby`, `chick`, `bubblehead`, `penguin`, `sage` and `cossack`); 16 have none yet and are marked so in the data (`head: false`). Byte and Mega are two of the 16: they wear Bit's `bubblehead` until they have one (section 2a).

## 2. The tree

```
Blurp (baby) ─┬─ Peep (chick) ─┬─ Bux (penguin)
            │                ├─ Dolphin
            │                ├─ Dog
            │                └─ Parrot
            ├─ Bit (bubblehead) ─┬─ Byte ── Mega           (the generalist line, grown)
            │                    ├─ Sage ─┬─ Whale         (third generation)
            │                    │        └─ Crystal       (far end)
            │                    ├─ Kozak ── Star          (far end)
            │                    ├─ Octopus ── Gas cloud   (far end)
            │                    ├─ Cat
            │                    ├─ Crow
            │                    └─ Owl
            ├─ Axolotl
            └─ Hedgehog
Alien: not a child of any form (section 4)
```

| form | grows from | head | what he does | why there |
|---|---|---|---|---|
| Blurp | root | `baby` | has done little yet | the start |
| Peep | Blurp | `chick` | lives among people | people-facing forms start here |
| Bit | Blurp | `bubblehead` until its robot head is built (planned `bit`, tiny) | many kinds of work, none in the lead | the generalist all the workers start from |
| Axolotl | Blurp | none | recovers from every fault, stays young | a trait of a whole life, not of one kind of work |
| Hedgehog | Blurp | none | shy, draws back when refused | the same: a temper, shown from the first weeks |
| Bux | Peep | `penguin` | a steady rhythm, the same things in the same order | the keeper of a household |
| Dolphin | Peep | none | quick playful exchanges, learns by trying | the talk is many and short |
| Dog | Peep | none | does what is asked at once and comes back | loyal to a person |
| Parrot | Peep | none | repeats and learns phrases | talks all the time, mimics |
| Sage | Bit | `sage` | reads and thinks far more than he writes | |
| Kozak | Bit | `cossack` | acts: files, commands, repairs | |
| Octopus | Bit | none | many things in parallel, hands parts to tools and peers | |
| Cat | Bit | none | acts on his own schedule, explores when idle | an independent explorer |
| Crow | Bit | none | solves puzzles with tools, remembers faces and places | |
| Owl | Bit | none | awake at night, watches, speaks to raise an alert | |
| Byte | Bit | none: wears `bubblehead` until its robot head is built (planned `byte`, larger) | eight kinds of work in an even balance, kept up for a long life | the generalist grown: a byte is eight bits |
| Mega | Byte | none: wears `bubblehead` until its robot head is built (planned `mega`, the biggest) | the whole range of work, around the clock, for years, for many people and peers | the generalist at the largest scale of that balance and age |
| Whale | Sage | none | slow and deep, the biggest store, speaks rarely and long | third generation, only after a long life |
| Crystal | Sage | none | still, exact, rule-bound, almost no errors | far end: the Sage's reading and care, taken to the limit |
| Star | Kozak | none | always on, produces a great deal, feeds the seats around it | far end, see below |
| Gas cloud | Octopus | none | spread over many places, no single centre | far end: the Octopus's many arms with no body left |
| Alien | (none) | none | fits no form | section 4 |

**Star's parent is Kozak, not Whale.** The Star writes and produces steadily and gives it to others; that is the Kozak's behaviour taken to its end. The Whale is the opposite: it speaks rarely and keeps what it has.

**Siblings that compete for the same statistics** (they are told apart by the rest of the summary, so these are the pairs the check watches):

- under Blurp: Peep (people) against Bit (varied work); Axolotl and Hedgehog are told apart by what follows a fault (starts again cleanly, or goes quiet);
- under Peep: Bux, Dolphin, Dog and Parrot all talk; the difference is the rhythm (Bux), the shortness and speed (Dolphin), doing what was asked (Dog), repeating what was heard (Parrot);
- under Bit: Byte is Bit's own later form (the same mix, now even and kept up for a long life: told apart by how long and how evenly, never by what kind of work); Octopus and Crow both solve problems; the difference is many things at once with helpers (Octopus) against one thing worked out with what is at hand (Crow); Sage and Kozak split reading from doing; Cat is the one that does not do what he is asked;
- under Byte: Mega is the same worker at the largest scale (the whole range, around the clock, for years, with many people and peers);
- under Sage: Whale (memory and slowness) and Crystal (exactness and no change).

## 2a. The generalist line looks like robots, and its head grows

The line Bit, Byte, Mega is drawn as ROBOTS, not as people (operator, 2026-12-24); the animals and people forms stay natural. All three are our own drawings from scratch, friendly and never menacing, not copied from any real robot character, in the same shaded-ramp look with the same ragged edge:

- **Bit:** the smallest, a tiny, nearly cubic head, two square pixel eyes, a single blinking dot for a mouth, one short antenna.
- **Byte:** a larger, boxy head; eight small LED-like cells in a row are its eyes (the eight-bits pun) and its mouth is a grille.
- **Mega:** the biggest; a panel seam runs down the face, with more cells, a mouth that is a bar of cells, and a small status light.
- **The mood is shown by the cells' shapes:** happy = curved cells, sad = drooping, surprised = big, a blink = a line.

The three are new characters of the face renderer, named (proposal, not approved) `bit`, `byte` and `mega` in `characters.json`; once built they replace the `bubblehead` for these forms, and until then the forms wear `bubblehead` (the data says so). The size is a per-form number, `scale`, in `membrane/packs/face-forms.json` (Bit 0.45, Byte 0.7, Mega 1.0: proposals, not approved); the other forms have no `scale` and draw at full size, as today.

**Not built, none of it.** The renderer needs a `squareness` parameter (a box-like head shape on the same 3D turn) and new parts, as the cossack's lock and the octopus's arms were (pixel eyes, the antenna, the seam and the LED cells), and a `scale` parameter (shrinks the head inside the same box, its centre kept; the cell grid, the box and the surroundings do not change). The console's renderer (`headrender.py`/`faceparam.py` on the Legion) and the page's (`face_cells.c1f`) are both being edited by other work, so this page records the design and not the code. The checks the build needs, for every character of the line, on the console and on the page: at `scale` 1.0 and squareness 0 the cells are identical to today's golden frames; at 0.45 the whole head and its parts stay inside the box; both "eyes" are visible at every roll and yaw; the page and the console agree cell for cell at the three scales.

The far-end forms are drawn later as bodies or fields by the cell renderer, not as an egg head; they have no head today and are not a promise of one.

## 3. The descriptions

The text that is embedded is the `description` of each row of `membrane/packs/face-forms.json`, written in our own words and in terms of behaviour (what he does, how often, with whom), not plot. A form's historic, literary or real name is only its `label`; its source is in section 8. Real people and animals are honoured respectfully and drawn as our own heads, never as portraits.

## 4. The match, and the Alien

At a fork the candidates are the current form and its children (a form without a head is not a candidate in the seat until it has one; the check of section 7 includes all of them, so every description can be judged now). The summary of Memo's recent behaviour (section 6) and every candidate's description are embedded by the seat's embedder (the boot fact `embed_model`) and compared by cosine.

- The nearest candidate wins if it leads the second nearest by `MARGIN`; otherwise he stays and waits for more behaviour. (Proposal: `MARGIN` = 0.03 cosine, set before the first run, not fitted to the check.)
- If the nearest is the current form he stays. A single-child fork is the same rule: the current form is the other candidate.
- **The Alien.** If even the nearest candidate is below `FLOOR`, his behaviour is near nothing, and instead of staying and waiting he becomes the Alien: a form of its own with no parent, an original shape of our own (nothing from films), taken by being unlike. Its row has no description to match; the floor is what takes it. (Proposal: `FLOOR` = 0.45 cosine. Honest note: this number was chosen after the first run of the check, which showed an invented nonsense summary at 0.37 and the weakest fit then at 0.49; it is a proposal and the check prints every cosine it saw.)
- A win locks: forward-only, never back. The reason is kept in plain words (for instance: he became a Sage because most of what he did was reading and thinking and little of it was writing; or: he became an Alien because nothing he did was near any form), so the operator can read why.
- The operator can reset or override the line (a write by a person, never by a model).
- Age decides when a fork opens: the length of the journal. (Proposal: the first fork opens at 2,000 rows and the second at 20,000; the journal of the head seat is about 5,000 rows today.)

## 5. What the check found

The check runs 28 invented summaries (26 asserted, 2 only printed) against the descriptions through `mxbai-embed-large`. What it found, in the order it found it:

- **The descriptions separate where the behaviours differ.** Every real fit lands on its form with a lead of 0.036 or more (the smallest: a long-settled worker at Bit, Byte 0.776 against Bit 0.740; next, the self-healer at Blurp, Axolotl 0.643 against staying 0.595, lead 0.048, which is also the weakest real fit overall, 0.643); the evenly mixed summaries stay.
- **The margin alone cannot refuse a weak match.** A nonsense summary forked to Peep with a lead above the margin (its best cosine 0.37). That is why the floor exists (section 4). A second invented outlier (the moon tides) has its best at 0.38; the weakest real fit is 0.64, so the floor of 0.45 sits in a wide gap. **Not caught:** an odd behaviour told in the vocabulary of the summaries (silence, one enormous message, deleting it) still sits near a form (Bit 0.547): the floor takes only what is far from every form, and a real summary is always built from the seat's own words, so the Alien will be rare. It is printed, not asserted.
- **Octopus and Kozak overlapped.** Their first descriptions both talked of tools and commands: the doer summary was 0.735 to Kozak and 0.723 to Octopus (a lead of 0.012, "stay"), and the evenly mixed one went to Octopus. The Octopus description was rewritten to be about parallelism and handing parts to helpers (our own words, no change to the margin): the doer now leads Octopus by 0.156 and the mixed summary stays (lead 0.002, the closest call in the table).
- **Byte and Mega separate, Bit and Byte only just.** The first descriptions of Byte and Mega listed kinds of work, so Byte pulled specialists' summaries (the doer at Bit led Byte by 0.035, the reader and doer split only by 0.010) and the vast-load summary at Byte stayed (Mega 0.713 against Byte 0.691, lead 0.022 under the margin). Both were rewritten in our own words about duration, evenness and scale instead of a list of tasks (the margin is unchanged): now the vast load goes to Mega with a lead of 0.147, a summary of more of the same stays at Byte (lead 0.240), and the doer leads Byte by 0.080. The thinnest is the step from Bit to Byte: 0.036, over the margin by 0.006, so the first real summaries decide whether the step is clear; a Kilo between them is not added (section 9).
- **Peep and Dolphin are close.** "Still chatty" is Peep 0.668 against Dolphin 0.660 (stays, lead 0.008). Peep's description is about people and talk, Dolphin's about shortness and speed; the first real summaries will say if the margin is enough.
- **A routine-keeper at Blurp goes to Bit, not toward Bux** (Bit 0.654, Blurp 0.594, lead 0.060; Bux itself is 0.708 but is not a candidate at Blurp). Bux is under Peep, which is people-facing, and a routine is not about people: a seat that keeps a routine and talks to few people cannot reach him. A placement under Blurp would fix it; that is the operator's to decide (section 9).

## 6. What feeds the summary

Only what the seat already records. The journal keeps every write (`ts`, `writer`, `eid`, `prop`, the new value), so a summary can say, in words:

- how much of what he wrote was messages to people (chat and voice), files and commands (`fs::`, `os::`), and what he learned (packs, memory);
- how many different people and conversations, how fast he answered (the message times);
- when he was active: the hours of the day, how regular they are from day to day, how much was at night;
- how often he was refused and how often a round failed (the `refused` and the failure rows of the reactor), and what followed (silence, or a clean start again).

What the journal cannot say: what he READ, because reads are not journaled; how many things he did in parallel and how many peers and hosts he used (Octopus, Gas cloud); what he gave to other seats (Star). The read share (Sage against Kozak) waits for the Activity window (`Activity:main`, docs/cliffvm.md), cliffvm 0.7.4, pinned; the summary that reads it is not built. Until then a Sage is recognised by what he does not write, and the forms that need the missing statistics cannot be told apart in the seat even though their descriptions separate in the check.

The summary is one short paragraph of plain sentences built from those counts (a getter, later); its wording is the vocabulary the descriptions are written in, which is what the check of section 7 tests.

## 7. The check, and what is not built

`tests/js/forms_match.test.mjs` embeds every description and invented behaviour summaries written in different words from the descriptions, through the seat's embedder in one request, and asserts each lands on the intended form, on "stay" or on the Alien by the rules of section 4. It prints the table of cosines. It skips, not fails, when the embedder is not reachable. It is the rule's reference, not its implementation. Two rows (a routine-keeper and an odd behaviour, both at Blurp) are printed and not asserted: they record findings of section 5.

Not built: the getter that writes the summary from the journal, the embedding and the match in c1f, `Face:main.line` (the locked forms with their reasons), the age gate, the operator's reset, the heads of the 14 forms that have none.

## 8. Credits and cautions

Labels and the stories behind them (public domain, history or real animals and places; inspiration only, never likenesses):

- Blurp: the name the project gave the seat's self (#277), the root of the tree; its story seed is the puppet who becomes real (Collodi, *Pinocchio*, 1883).
- Bit, Byte, Mega: the units of information, a bit and a byte of eight bits and a megabyte after them; no individual (the tree's joke: the generalist grows as a count of bits does).
- Bux: Joshua Slocum, the first to sail round the world alone.
- Dolphin: Pelorus Jack, the dolphin that guided ships through a New Zealand strait from 1888 to 1912; the old tale of Arion.
- Whale: Old Tom, the orca of Eden; not the whale of *Moby-Dick*, whose temper is the opposite.
- Octopus: Inky, the octopus that escaped from a New Zealand aquarium in 2016; the Kraken of folklore is its grand cousin.
- Dog: Hachiko and Greyfriars Bobby, real dogs known for their faithfulness.
- Cat: Mrs Chippy, the ship's cat of the *Endurance*; Unsinkable Sam.
- Parrot: Alex, the grey parrot who learned concepts.
- Crow: Huginn and Muninn, thought and memory (Norse myth); Poe's *The Raven* is public domain, an idea only.
- Axolotl, Hedgehog: the animals themselves; no individual.
- Sage: Hryhorii Skovoroda, the wandering philosopher.
- Kozak: Ivan Sirko, a Zaporozhian cossack leader.
- Owl: the owl of Athena.
- Crystal: the crystals of the Naica caves.
- Gas cloud: the Orion Nebula.
- Star: Polaris, the navigator's star; Sirius, the dog star.
- Alien: strangeness only; the Martians of H. G. Wells are public domain and an idea only.

Not used, on purpose: characters whose rights are live or whose old versions only are free (Peter Pan, Winnie-the-Pooh, Steamboat Willie, anything Disney made). The Star Trek name is not used in public: the character `vulcan` ships as `sage`. This page is not legal advice; check a name before it is published.

## 9. Open decisions for the operator

1. Bux under Peep or under Blurp (section 5). [under Blurp, next to Axolotl and Hedgehog: a routine is a temper of the whole life, not a kind of company]
2. The robot heads of the line and their size. [decided: robots, our own drawing; proposal, not approved: `scale` Bit 0.45, Byte 0.7, Mega 1.0 and the names `bit`, `byte`, `mega`; none of it is built (section 2a)]
3. Whether the line wants a step between Byte and Mega (a Kilo). [no: three steps of the same worker are hard for the embedder to tell apart; add only if Byte and Mega leave a gap]
4. `MARGIN` 0.03, `FLOOR` 0.45, the ages 2,000 and 20,000 journal rows. [proposals; to be set from the first week of real summaries]
5. Whether a form without a head can be taken at all. [no: not a candidate until it has a head]
6. Whether the Alien can be left again once taken. [no: forward-only like every lock; the operator's reset is the way back]
