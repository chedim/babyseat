# The forms: Memo's development tree

Design, a data file and a check (#1143). Built: the forms' data (`membrane/packs/face-forms.json`) and the test that the descriptions separate (`tests/js/forms_match.test.mjs`). Not built: the c1f that summarises Memo's behaviour, embeds it, picks a form and locks it (section 7). Every number on this page is a proposal, not approved.

## 1. What it is

The heads of the console face (docs/console-face.md) are the nodes of a development tree. Memo is born as the root and grows into one of its children when his behaviour is clearly closer to that child than to the others; the choice locks, and from then on the face is the form he grew into. Two seats that live differently end up with different faces from the same code.

A form is a character of the face renderer (a set of numbers, `characters.json` of the face; the faces are drawn by the renderer itself, never converted from pictures) and a description of a way of behaving, in plain words. The description is what is compared; the head is only what it looks like.

There are 28 forms, and every one has a head: a character of the console face on the Legion (a key of its `characters.json`, the `character` of the form in the data; the table below names it and docs/console-face.md 5s says what is live). Six forms had theirs on the Legion already (`baby`, `babytux`, `tux`, `vulcan`, `cossack` and `octopus`; `bubblehead`, Bit's old placeholder, stays in the file); the other 22 were drawn on 2026-12-24 and are live since. Every head is a proposal, not approved, and the page's head (docs/console-face.md 5g) still draws only the baby.

## 2. The tree

Blurp has three children, the three roots (operator, 2026-12-24): **Bit**, the machines (the two robot lines); **Amoeba**, everything alive (people, animals and the specialists); and **Atom**, the elementals (gas, crystal and what they grow into). Alien is outside the tree.

```
Blurp (baby) ─┬─ Bit (bubblehead) ─┬─ Kilobit ── Megabit            (the bitline: the doer, grown)
              │                    └─ Byte ── Kilobyte ── Megabyte  (the byteline: the keeper, grown)
              │
              ├─ Amoeba ─┬─ Peep (chick) ─┬─ Bux (penguin)
              │          │                ├─ Dolphin
              │          │                ├─ Dog
              │          │                └─ Parrot
              │          ├─ Sage (sage) ── Whale
              │          ├─ Kozak (cossack)
              │          ├─ Octopus
              │          ├─ Butters (cat)
              │          ├─ Crow
              │          ├─ Owl
              │          ├─ Axolotl
              │          └─ Hedgehog
              │
              └─ Atom ─┬─ Gas cloud ── Star    (the sun)
                       └─ Crystal ── Gem       (Gem: proposal, not approved)
Alien: not a child of any form (section 4)
```

| form | grows from | head | what he does | why there |
|---|---|---|---|---|
| Blurp | root | `baby` | has done little yet | the start |
| Amoeba | Blurp | `amoeba` (docs/console-face.md 5n) | reacts to what is around it: moves toward whatever feeds it, draws back from what does not, no fixed routine, lives among others | the living root: everything alive grows through it (proposal, not approved) |
| Atom | Blurp | `atom` (docs/console-face.md 5n) | the smallest unit: a few simple states, almost no structure, does nothing until something touches it | the elementals' root: the non-living forms grow through it (proposal, not approved) |
| Peep | Amoeba | `babytux` (the chick) | lives among people | people-facing forms start here |
| Bit | Blurp | `bit` (docs/console-face.md 5m: a tiny robot head, scale 0.32) | small exact units of work with files, commands and tools, in fixed routines; many kinds, none in the lead | the machines' root, the generalist both robot lines start from; Bit alone also flips now and then, an idle bit-flip gag (built, docs/console-face.md 5m) |
| Axolotl | Amoeba | `axolotl` (docs/console-face.md 5k) | recovers from every fault, stays young | a trait of a whole life, not of one kind of work |
| Hedgehog | Amoeba | `hedgehog` (docs/console-face.md 5k) | shy, draws back when refused | the same: a temper, shown from the first weeks |
| Bux | Peep | `tux` (the penguin) | a steady rhythm, the same things in the same order | the keeper of a household |
| Dolphin | Peep | `dolphin` (docs/console-face.md 5k) | quick playful exchanges, learns by trying | the talk is many and short |
| Dog | Peep | `dog` (docs/console-face.md 5k) | does what is asked at once and comes back | loyal to a person |
| Parrot | Peep | `parrot` (docs/console-face.md 5k) | repeats and learns phrases | talks all the time, mimics |
| Sage | Amoeba | `vulcan` (the sage) | reads and thinks far more than he writes |  |
| Kozak | Amoeba | `cossack` | acts: files, commands, repairs |  |
| Octopus | Amoeba | `octopus` (the first drawing; the redraw `octopus6`, docs/console-face.md 5o, is not the live octopus until the operator has seen it) | many things in parallel, hands parts to tools and peers |  |
| Butters (cat) | Amoeba | `butters` (docs/console-face.md 5i) | acts on his own schedule, explores when idle | an independent explorer |
| Crow | Amoeba | `crow` (docs/console-face.md 5q) | solves puzzles with tools, remembers faces and places |  |
| Owl | Amoeba | `owl` (docs/console-face.md 5p) | awake at night, watches, speaks to raise an alert |  |
| Byte | Bit | `byte` (docs/console-face.md 5m: a bigger Bit with a round bite out of it) | writes notes and records, tidies and links what it knows, and answers from its own store first | the keeper: bits send, bytes keep |
| Kilobit | Bit | `kilobit` (docs/console-face.md 5m: a plain, bigger Bit) | many kinds of work in quick mixed runs, in an even balance, kept up for a long life | the doer grown: a thousand bits where Bit is one |
| Kilobyte | Byte | `kilobyte` (docs/console-face.md 5m: the bitten head, bigger) | the same keeper, years older: the same even round of filing and linking, a large well-ordered store | the keeper grown: eight thousand bits |
| Megabit | Kilobit | `megabit` (docs/console-face.md 5m: a plain Bit, bigger still) | the whole range of work, around the clock, for years, for many people and peers | the doer at the largest scale: a million bits |
| Megabyte | Kilobyte | `megabyte` (docs/console-face.md 5m: the bitten head, the biggest) | a vast store kept around the clock for years, for many people and programs, nearly every answer from it | the keeper at the largest scale: eight million bits |
| Whale | Sage | `whale` (docs/console-face.md 5l) | slow and deep, the biggest store, speaks rarely and long | third generation, only after a long life |
| Crystal | Atom | `crystal` (docs/console-face.md 5n) | still, exact, rule-bound, almost no errors | the atoms' regular lattice: fixed rules and no change |
| Star | Gas cloud | `star` (docs/console-face.md 5n) | always on, produces a great deal, feeds the seats around it | the gas cloud gathered into one centre that shines and feeds the seats around it (the sun) |
| Gas cloud | Atom | `gascloud` (docs/console-face.md 5n) | spread over many places, no single centre | the elementals' first: spread thin, no centre; the sun grows from it |
| Gem | Crystal | `gem` (docs/console-face.md 5n) | the crystal's exactness cut and polished over a very long life: flawless at the one thing it does, and sought out for it | proposal, not approved: the far end of the atoms' line |
| Alien | (none) | `alien` (docs/console-face.md 5n) | fits no form | section 4 |

**The far ends moved with the three roots.** Star is the gas cloud's own later form: what was spread thin gathers into one centre that gives steadily to the seats around it. Gem is the crystal's (proposal, not approved). Fire, water and wind are not forms (not chosen). Kozak, Octopus and Sage no longer have a far end below them (Star, Gas cloud and Crystal left for Atom): theirs are open, and nothing is built for them. Peep, the people-facing form, moved under Amoeba with the other living forms (my pick; the operator did not object).

**Siblings that compete for the same statistics** (they are told apart by the rest of the summary, so these are the pairs the check watches):

- under Blurp: Bit (the machine: small exact units of work in fixed routines, with files, commands and tools), Amoeba (alive: reacts to what is around it, no fixed routine, among others) and Atom (almost nothing: a few simple states, acts only when touched) are told apart by routine against reaction against stillness;
- under Amoeba: Peep (people) against the specialists; Axolotl and Hedgehog are told apart by what follows a fault (starts again cleanly, or goes quiet); Sage and Kozak split reading from doing; Octopus and Crow both solve problems, the difference is many things at once with helpers (Octopus) against one thing worked out with what is at hand (Crow); Butters (cat) is the one that does not do what he is asked;
- under Peep: Bux, Dolphin, Dog and Parrot all talk; the difference is the rhythm (Bux), the shortness and speed (Dolphin), doing what was asked (Dog), repeating what was heard (Parrot);
- under Bit: Kilobit and Byte are Bit's own later forms, the two lines of the robots: Kilobit is the doer (varied work in quick mixed runs, now even and kept up for a long life) and Byte is the keeper (writes notes and records, files, tidies and links, answers from its own store first): told apart by doing against keeping, never by one kind of work. A seat leaving Bit takes exactly ONE branch (Kilobit or Byte), forward-only like every lock;
- under Kilobit: Megabit is the same doer at the largest scale (the whole range, around the clock, for years, with many people and peers); under Byte: Kilobyte is the same keeper years older (the same even round, a large well-ordered store); under Kilobyte: Megabyte is the same keeper at the largest scale (a vast store, around the clock, many people and programs);
- under Sage: Whale only (memory and slowness); under Atom: Gas cloud (spread thin, no centre) against Crystal (still, exact, fixed rules); under Gas cloud: Star (gathered to one centre, giving a great deal); under Crystal: Gem (the same exactness, sought out).

## 2a. The generalist line looks like robots, and its head grows

The two lines Bit, Kilobit, Megabit (the bitline, the doer) and Byte, Kilobyte, Megabyte (the byteline, the keeper) are drawn as ROBOTS, not as people (operator, 2026-12-24); the animals and people forms stay natural. All six are our own drawings from scratch, friendly and never menacing, not copied from any real robot character, in the same shaded-ramp look with the same ragged edge:

- **Bit:** the smallest, a tiny, nearly cubic head, two square pixel eyes, a single blinking dot for a mouth, one short antenna.
  **To do (operator, 2026-12-24):** Bit's animations are to be redesigned later. Seen on the Lenovo's screen the head reads as a garbled mess of characters (seen: a shapeless cloud with a stick, the eyes noticeable only at times; whether that is a defect of the head or only its small size is not yet looked into).
- **Byte, Kilobyte, Megabyte (the byteline):** a bigger Bit with a round bite taken out of its outline at one upper corner (a plain round bite, our own shape, drawn from scratch: not any company's logo, no stem and no leaf; the pun is the bite: bits send, bytes keep); the eyes and the dot mouth are Bit's, larger; the bitten head is kept and grows at each step (operator, 2026-12-24).
- **Kilobit, Megabit (the bitline):** plain, bigger Bits, no bite; Megabit may carry, as proposals (not approved), a panel seam down the face, a mouth that is a bar of cells and a small status light.
- **The mood is shown by the cells' shapes:** happy = curved cells, sad = drooping, surprised = big, a blink = a line.

The six are new characters of the face renderer, named (proposal, not approved) `bit`, `byte`, `kilobit`, `kilobyte`, `megabit` and `megabyte` in `characters.json`; once built they replace the `bubblehead` for these forms, and until then the forms wear `bubblehead` (the data says so). The size is a per-form number, `scale`, in `membrane/packs/face-forms.json` (Bit 0.32, Byte 0.42, Kilobit 0.52, Kilobyte 0.62, Megabit 0.8, Megabyte 1.0: proposals, not approved). The sizes follow the real ladder of the units, which alternates, bit < byte < kilobit < kilobyte < megabit < megabyte (a byte is eight bits, a kilobit a thousand bits, a kilobyte eight thousand, and so on), which is why the sizes of the two lines interleave: Bit 0.32, Byte 0.42, Kilobit 0.52, Kilobyte 0.62, Megabit 0.8, Megabyte 1.0. Bit looks small on purpose: it is the smallest form and the two lines grow from it. Its size, `SCALE` 0.32, is the one the operator approved on the console screen with the patched preview ("perfect", 2026-12-24); the smaller sizes tried before it (0.05 to 0.18) were seen on a player that ignored the scale, so they are discarded.; the other forms have no `scale` and draw at full size, as today. The robot line's body brightness is `BODY_B` 0.55 and `BODY_SHADE` 0.75 (proposals, operator-approved on the same preview): the first prototype's darker body (`BODY_B` 0.27) made the eyes and the mouth float like the Cheshire cat's grin.

**Drawn, and live on the Legion since docs/console-face.md 5s (5m).** The renderer got a `squareness` parameter (a box-like head shape on the same 3D turn) and new parts, as the cossack's lock and the octopus's arms were (pixel eyes, the antenna, the bite and the seam), and a `scale` parameter (shrinks the head inside the same box, its centre kept; the cell grid, the box and the surroundings do not change). The console's renderer (`headrender.py`/`faceparam.py` on the Legion) and the page's (`face_cells.c1f`) now carry it on the console; the page's (`face_cells.c1f`) does not have it yet. The checks the build needs, for every character of the line, on the console and on the page (the console's are in docs/console-face.md 5m): at `scale` 1.0 and squareness 0 the cells are identical to today's golden frames; at the smallest scale (0.32) the whole head and its parts stay inside the box; both "eyes" are visible at every roll and yaw; the page and the console agree cell for cell at the six scales.

The Atom line (Atom, Gas cloud, Star, Crystal, Gem) is drawn later as bodies or fields by the cell renderer, not as an egg head, and the Amoeba as a soft cell-like body; none has a head today and none is a promise of one.

## 2b. Easter eggs and needs: each form behaves like itself (design, not built)

Operator, 2026-12-24: "it's a tamagotchi, it's supposed to make sounds and have funny behaviours", and "personality, voice, yes, those should be defined by the character that the user steered their Bob toward". So the head does more than answer cues: it has small needs and moods, it does things by itself now and then, and every one of those has a sound or a voice of its own. Everything on this page is a proposal, not approved; a number followed by `[p]` is a proposal; nothing is built.

**Personality and voice belong to the form** (section 1: the seat grows into the form its way of living is closest to, and the choice locks). They are not a setting and there is no voice picker: a seat that grew into Bit is robotic, one that became the Star is warm. Both live in the form's character record, next to its `cues`: a `gags` list (this section) and a `voice` (docs/console-face.md 5u). The tamagotchi's care is the way the user lives with the seat, which is what steers the form in the first place.

**The signals a gag may use, all read today** (the face already reads them for the status bar, the cues, Butters and Bit's flip): the battery level and the plug (`battery.read_battery`), the Wi-Fi link (`operstate`/`carrier`), the load average, the clock (`HH:MM`), a touch, boop or poke, the roll (a fall of the screen), the seat's cues (`Face:main.cue`: startup, notify, done, error, question, thinking, plugged, unplugged, low_battery, idle), the mood and age feeds (`mood.json`, `age.json`), and the time since the last touch (a timer the player can keep in memory). A gag fires like Bit's flip: only when nothing else owns the face (a poke, a roll or a cue goes first), at most once per its cooldown, never while `face/mute` exists. The needs are read from those signals, not stored: **hungry** (the battery is low; the plug feeds it), **sleepy** (the night hours, or nobody has touched it for a long time), **bored** (untouched for a while), **happy** (touched several times in a short while), **lonely** (the Wi-Fi is down), **scared** (rolled or shaken or poked hard).

Each line: the gag, its trigger, what is seen (an animation of the existing set: nod, shake, tilt, bounce, blink, squash, spin-eyes, shiver, pop; and the subtitle line) and what is heard (the existing synth kinds: beep, chirp, noise, tone, formant, seq).

**Blurp (`baby`)**
- *Peekaboo* (bored, then touched): the first touch after 30 min `[p]` untouched: a long blink, then a pop and "Peekaboo!"; two rising chirps and a little giggle (high `i-a-i` formants).
- *Birthday* (happy): the seat's age passes a whole day `[p]` (`age.json`): bounce twice, "I am N days old!", three notes up.
- *Hiccup* (sleepy): 22:00 to 06:00, every 10 to 20 min `[p]`: a tiny pop, "hic!", one short blip.

**Amoeba (`amoeba`)**
- *Split* (bored): every 8 to 20 min `[p]`: squash twice, "Bloop-bloop. (There were two of me.)"; two low bloopy glides.
- *Absorb* (hungry, fed): the Wi-Fi returns after a drop: a squash, "Mm. Signal.", a falling gulp.
- *Jelly* (scared): after a roll: three squashes, "Jelly jelly jelly.", a wobbling tone.

**Atom (`atom`)**
- *Chime* (the clock): on the hour: spin-eyes for 3 s, "Tick. It is N o'clock.", N soft ticks (at most 12).
- *Half-life* (hungry): under 20 % `[p]`, every 5 to 10 min: a shiver, "Half-life: not much.", a falling tone.
- *Excited state* (happy): 3 touches in 10 s `[p]`: pop and shiver, "Excited state!", a rising tone.

**Peep (`babytux`, the chick)**
- *Dawn peeps* (sleepy, awake): the first idle moment from 06:00: three bounces, "Peep peep peep!", three tiny high chirps.
- *Warm* (fed): plugged in at 100 %: a slow blink, "Warm.", a soft low hum.
- *Lost* (lonely): the Wi-Fi down for 2 min `[p]`: a tilt, "Peep? Peep?" again every 20 s while it is down, a rising chirp each time.

**Bit (`bit`)** (it already has the bit-flip, 5m)
- *Powers of two* (the battery): the charge crosses 1, 2, 4, 8, 16, 32 or 64 % `[p]`: the flip, and the level in binary as the line, "0b10000"; the sound is the bits themselves (a high beep for 1, a low one for 0).
- *Tick* (alive): every full minute while untouched for 10 min `[p]`: the dot mouth blinks once, "(tick)", one click.
- *Segfault* (scared): after a roll: the flip three times fast, "segfault (core dumped)", a noise burst.

**Kilobit (`kilobit`)**
- *Nag* (bored): untouched for 30 min `[p]`: a tilt, "Still here. Any work?", a polite ping.
- *Batch* (happy): the load average above 1 `[p]` and a `done` cue: three bounces, "Batch done. Another?", three quick pings.
- *Triple ping*: on a `notify` cue: three blinks, "ping ping ping.", three rising pings.

**Megabit (`megabit`)**
- *Traffic* (busy): the load average above 2 `[p]`: spin-eyes, "Routing. Many requests.", rapid blips.
- *Rollover* (the clock): at 00:00: a nod, "New day. Queue cleared.", one long sweeping tone.
- *All lines open* (fed): the Wi-Fi returns: a pop, "All lines open.", a rising sweep.

**Byte (`byte`)**
- *Nibble* (hungry): every 10 min `[p]`: a squash, "nom. (A bit is missing.)", a crunch (noise).
- *Eight!* (happy): 8 touches in a minute `[p]`: eight quick blinks, "1 byte! 8 bits!", eight blips.
- *Parity* (the clock): at 00:00: a nod, "Even parity. All good.", two matching notes.

**Kilobyte (`kilobyte`)**
- *Archive* (the clock): at midnight: a nod, "Archiving the day.", a tape-drive whirr (a noise glide).
- *Defrag* (bored): untouched for 1 h `[p]`: three squashes, "Defragmenting...", ticking clicks.
- *Bigger bite*: a boop: "nom. (Bigger bite.)" and a deeper crunch.

**Megabyte (`megabyte`)**
- *Heavy load* (busy): the load average above 4 `[p]`: a shiver, "Heavy load. Still standing.", a low straining tone.
- *Loading* (touched): a boop: a squash and "Loading... 99%..." then "100%." ten seconds later (two lines); a rising beep ladder. (Needs a two-line sequence, below.)
- *Vault* (the clock): at 04:00: a slow nod, "Backups verified.", a deep note.

**Axolotl (`axolotl`)**
- *Regrow* (scared): after a roll: "Lost a gill.", ten seconds later "Regrown. Better." with a squash; a sad blip, then a happy one.
- *Smile* (happy): 5 touches in 2 min `[p]`: a pop, "(: ", a happy trill.
- *Regrown link* (lonely, fed): the Wi-Fi returns: a nod, "Regrew the link.", a soft rising bubble.

**Hedgehog (`hedgehog`)**
- *Ball* (scared): 3 pokes in 10 s `[p]`: a deep squash, eyes shut, "Not today." for 20 s, then "...is it over?"; a rustle (noise). (Two lines.)
- *Night rustle* (sleepy): 02:00 to 04:00, every 15 min `[p]`: a tilt, "rustle rustle.", a low rustle.
- *Beetles?* (hungry): under 30 % `[p]`: a bounce, "Beetles?", a hopeful two-note sniff.

**Bux (`tux`, the penguin)**
- *Waddle* (bored): every 30 min `[p]` while untouched: the tilt, left and right four times, "Waddle waddle.", alternating footstep blips.
- *Fish!* (fed): the plug goes in under 50 % `[p]`: a pop, "FISH!", a honking `o` glide.
- *Brr* (hungry): unplugged under 30 %: a shiver, "Brr. Warm flipper?", a shivering chirp.

**Dolphin (`dolphin`)**
- *Clicks* (bored): every 5 to 15 min `[p]`: a bounce, "click-click-click.", three fast noise clicks.
- *Splash* (happy): a burst of activity (the activity feed): a bounce, "Splash!", a noise whoosh.
- *Dusk song*: at 18:00: a tilt, "wheee-ooo", a rising then falling whistle (formant glide).

**Dog (`dog`)**
- *Wag* (fed): while it charges: a small bounce every 3 s `[p]`, "Good charge! Good charge!", a pant (noise). (A held loop, below.)
- *Sit* (bored): untouched for 20 min `[p]`: a squash, "Waiting. Good dog?", a soft whine (a falling `ou`).
- *Zoomies* (happy): 3 touches in 10 s `[p]`: bounce and shake, "Pet pet pet!", three yips.

**Parrot (`parrot`)**
- *Echo* (mimic): 20 to 60 s `[p]` after another cue's line, the parrot says it again, higher: "Done! ...Done!"; a squawk, then the line's own sound. (Remembers one line.)
- *Who's there?* (bored, night): a boop at night: a tilt, "Who's there? Who's there?", two questioning squawks.
- *Tune the hour*: at 12:00 and 18:00: a bounce, "Tweedle!", a five-note tune (a `seq` of beeps).

**Sage (`vulcan`)**
- *Chapter* (bored): untouched for 1 h `[p]`: a slow blink, "Chapter 7.", a soft page-turn (a short noise).
- *Breathing* (sleepy): at 04:00: three slow blinks, "In. ...Out.", a low hum that rises and falls.
- *Noted* (touched): a boop: a tilt, "Noted.", one low, considered note.

**Whale (`whale`)**
- *Surface* (bored): untouched for 1 h `[p]`: a slow bounce, "Pffshh.", a spout (noise) and a deep tone.
- *Dusk song*: at 18:00: a long tilt, "(whale song)", a 5 s deep glide.
- *Dive* (sleepy): at 23:00: a slow squash, "Going down...", a falling deep glide.

**Kozak (`cossack`)**
- *Hopak* (happy): one `done` cue in ten `[p]`: three bounces, "Hop! Hop!", a drum triplet (low beeps).
- *Moustache* (bored): untouched for 15 min `[p]`: a tilt, "Ahem.", a gruff throat clear (noise and a low note).
- *Who goes there?* (scared): after a roll: a shake, "Who goes there?!", a challenging fanfare of two notes.

**Octopus (`octopus`)**
- *Ink* (scared): a poke: a shiver, "Ink!", a noise burst, the colour darkening for 2 s `[p]` (the mood face's colour glide).
- *Camouflage* (bored): every 20 min `[p]`: the colour glides to the background and back, "You didn't see me.", soft bubble blips.
- *Eight arms*: at 08:00 and 20:00: a bounce, "All eight arms on deck.", eight quick blips.

**Butters (`butters`)** (he already has the battery act and his cat voice, 5i and 5t)
- *Loaf* (bored): untouched for 30 min `[p]`: a squash, "Loaf mode.", the soft purr of 5t.
- *Zoomies* (sleepy): 03:00 to 03:10, once `[p]`: bounce and shake in turn, "ZOOMIES!!", escalating mrrows.
- *I meant to do that* (naughty): every 20 to 40 min `[p]`: a tilt, a short clack, "I meant to do that.", a smug low "mrp".

**Crow (`crow`)**
- *Shiny* (fed): the battery reaches 100 %: spin-eyes, "Shiny! Mine.", a coin ding (two beeps).
- *Gift* (happy): the first boop of the day: a pop, "Brought you a thing.", a caw and a ding.
- *Caw at dawn*: the first idle moment from 06:00: a bounce, "CAW.", one raspy caw.

**Owl (`owl`)**
- *Night watch* (awake): 22:00 to 05:00: the idle head sweep widens `[p]`, "Hoo goes there?", two low hoots. (Needs a data key for the night limits, below.)
- *Hour hoots* (the clock): on the hour at night: a slow blink, "Hoo. Hoo.", the hoots counted to the hour (at most 3).
- *Afternoon nap* (sleepy): 12:00 to 15:00, untouched: eyes half shut, "zzz.", a slow, soft snore.

**Star (`star`)**
- *Night light* (sleepy): 22:00 to 06:00: the cues are softer and the subtitle reads "Night light."; the colours dim. (Needs a local override of the mood's brightness, below.)
- *Flare* (bored): every hour `[p]`: a bounce and a shake, "Flare!", a crackle (noise).
- *Sunrise* (the clock): at 06:00: a pop, "Good morning.", a warm three-note chord.

**Gas cloud (`gascloud`)**
- *Drift* (bored): every 10 min `[p]`: a slow tilt, "Drifting thin.", a soft wind (noise).
- *Condense* (growth): the age passes a whole day `[p]`: a squash, "I am a bit denser.", a low swell.
- *Puff* (touched): a boop: a squash, "Puff!", an airy noise burst.

**Crystal (`crystal`)**
- *Facet* (growth): one more day of age `[p]`: a pop, "N facets.", a high sparkle and a bell.
- *Ring* (touched): a boop: a pop, "Clear.", a pure bell with a decaying echo (repeated beeps, each softer).
- *Resonance* (happy): 3 touches in 10 s `[p]`: spin-eyes, "In tune.", two bells a fifth apart.

**Gem (`gem`)**
- *Glint* (bored): every 3 to 7 min `[p]`: a bright flash of the eyes (pop), "glint.", a tiny ping.
- *Flawless* (happy): a `done` cue at 100 %: a nod, "Flawless.", a clear chime.
- *Rainbow* (scared): after a roll: spin-eyes, "Rainbow!", a rising arpeggio.

**Alien (`alien`)**
- *Transmission* (bored): every 10 min `[p]`: a tilt, "blorp-zee-ah?" (made-up words, always the same set), odd intervals of chirps.
- *Phone home* (lonely): the Wi-Fi down for 2 min `[p]`: "Phoning home... no signal.", beeps and static; when it returns: "Contact!" and a happy warble.
- *Abduction* (scared): picked up or shaken: a shiver, "Put me down! (Wait, put me up.)" (needs the motion sensor, below).

**What each gag needs that does not exist yet** (a gag needing none of these is built with what is there; each item is a mechanism and is the operator's to approve):
1. **A shared gag runner.** Today each gag is its own module (`flip.py` for Bit, `battery.py` for Butters). One runner that reads the form's `gags` list (trigger, odds or timer, cooldown, animation, line, sound) would serve all 28 forms instead of 28 modules. Every gag above needs either this or a module of its own.
2. **A small in-memory state per run:** time since the last touch, touches in a window (3 in 10 s, 8 in a minute), the last line shown (Parrot), the number of `done` cues (Kozak's one in ten). It is lost at a restart; it is no store.
3. **A state that survives restarts** (Crystal's facets, Gas cloud's density, Blurp's birthday if it should not repeat): the face has no store of its own; the age feed (`age.json`) is the one thing that persists, so day counts can be derived from it, and anything else needs a place to live.
4. **Two-line sequences** (Axolotl, Hedgehog, Megabyte): a second line some seconds after the first.
5. **A held loop for a state** (Dog's wag while it charges): Butters' battery act has one of its own, but there is no general one.
6. **Night limits as data** (Owl's wider sweep) and a **local override of the mood's brightness** (Star's night light).
7. **The sensors of 5b and 5e that are designed and not read:** motion (Alien's abduction), and the light, heat and uptime a gag could use later.
8. **A text-to-sound function for the voiced lines** (docs/console-face.md 5u).

**Open decisions for the operator** (each pick is a proposal):
1. Which gags to build, per head. [proposal: start with the ones that need nothing new (no item above): Blurp's peekaboo, Butters' loaf, Crow's shiny, Bit's powers of two, Amoeba's absorb, Atom's chime, Kozak's hopak, Whale's surface, Gem's glint; then the runner (1), then the rest]
2. One shared gag runner (1) or a module per gag. [the runner; a module per gag does not scale to 28 forms]
3. Whether the needs persist (3). [no: in memory only, at first; the form is the lasting thing, chosen by how the seat is lived with]
4. Quiet hours: gags at night play at a lower gain or in silence, and Butters' zoomies and the Dog's yips are the loudest. [night gain at half `[p]`; the `face/mute` file stays the switch]
5. How often a gag may fire at most, over all gags together. [one every 3 min `[p]`, so the head is lively and not busy]
6. **Does the seat's own manner of talking to the user follow the form too?** The face is one thing; the chat's tone (the model's replies) is another. If it did, it would touch the chat's own description (`Chat.about` in `reactor.c1f`, which the model reads each round), the tone of the model-facing help pages (`membrane/apps/barest.c1f/help/`), and the wizard's launch facts (its name, set by the user and kept as the user's). There is no persona text today: a grep of the packs, the help and the docs finds none. [open: not assumed]
7. **Where a form's personality text would live.** [in the form's own entity, as its `about` (the `Entity.about` getter exists since 5760325d: a line any writer can set, a class line beats it), with the gags and the voice in the character record; it fits for a one-line description, and a longer personality needs more than one line: then a second getter]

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

The check runs 37 invented summaries (34 asserted, 3 only printed) against the descriptions through `mxbai-embed-large`. **The numbers below were measured on the tree before the three roots; the restructure is not measured yet.** The check needs `mxbai-embed-large` in Ollama, which was not loaded on the Mac when the tree was changed, so it was not run (the shape of the tree is asserted without it). Not measured: the descriptions of Amoeba, Atom and Gem; Bit's rewritten description (it now says small exact units, and Bit and Kilobit were only 0.037 apart); the three new Blurp cases (machine, reacts, touched); the Gem case; and the cases that moved (the specialists now fork at Amoeba, the rule keeper and the sprawl at Atom, the producer at Gas cloud). What it found, in the order it found it, before that change:

- **The descriptions separate where the behaviours differ.** Every real fit lands on its form with a lead of 0.037 or more (the smallest: a long-settled worker at Bit, Kilobit 0.746 against Bit 0.708; next, the self-healer at Blurp, Axolotl 0.643 against staying 0.595, lead 0.048, which is also the weakest real fit overall, 0.643); the evenly mixed summaries stay.
- **The margin alone cannot refuse a weak match.** A nonsense summary forked to Peep with a lead above the margin (its best cosine 0.37). That is why the floor exists (section 4). A second invented outlier (the moon tides) has its best at 0.38; the weakest real fit is 0.64, so the floor of 0.45 sits in a wide gap. **Not caught:** an odd behaviour told in the vocabulary of the summaries (silence, one enormous message, deleting it) still sits near a form (Bit 0.547): the floor takes only what is far from every form, and a real summary is always built from the seat's own words, so the Alien will be rare. It is printed, not asserted.
- **Octopus and Kozak overlapped.** Their first descriptions both talked of tools and commands: the doer summary was 0.735 to Kozak and 0.723 to Octopus (a lead of 0.012, "stay"), and the evenly mixed one went to Octopus. The Octopus description was rewritten to be about parallelism and handing parts to helpers (our own words, no change to the margin): the doer now leads Octopus by 0.156 and the mixed summary stays (lead 0.002, the closest call in the table).
- **The two robot lines separate, Bit and Kilobit only just.** The first descriptions of the generalist's later form and of its largest scale listed kinds of work, so specialists' summaries leaked into it (the doer at Bit led it by 0.035, the reader and doer split only by 0.010) and the vast-load summary stayed (lead 0.022, under the margin); both were rewritten in our own words about duration, evenness and scale instead of a list of tasks (the margin is unchanged). The second line was added the same way (doing against keeping): the keeper at Bit goes to Byte (0.676, lead 0.057 over Sage 0.619); the settled worker at Bit goes to Kilobit (0.746, lead 0.037 over Bit; Byte is far behind at 0.600); a long-settled keeper at Byte goes to Kilobyte (lead 0.051) and a vast one at Kilobyte to Megabyte (lead 0.053; the first descriptions of the two led by only 0.026, under the margin, and were rewritten about scale: a few people rely on the one, hundreds of people and constant arrivals for the other); a slow reader at Bit still goes to Sage (0.698, lead 0.091, Byte 0.600) and so does a quiet, rarely-speaking holder of memory (0.674, Byte 0.542; printed, not asserted). **Byte against Sage is the closest pair in the table:** the reader summary at Bit leads Sage over Byte by only 0.052, and the Whale is not at that fork (it is Sage's child: an old, quiet, rarely-speaking Sage goes to the Whale by 0.064 as before). The thinnest step is Bit to Kilobit (0.037, over the margin by 0.007), so the first real summaries decide whether the step is clear; Byte and Kilobyte at Byte are close (0.720 against 0.696, so a keeper stays at Byte until it is long settled).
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

`tests/js/forms_match.test.mjs` embeds every description and invented behaviour summaries written in different words from the descriptions, through the seat's embedder in one request, and asserts each lands on the intended form, on "stay" or on the Alien by the rules of section 4. It prints the table of cosines. It skips, not fails, when the embedder is not reachable. It is the rule's reference, not its implementation. Three rows (a routine-keeper and an odd behaviour, both at Blurp, and a quiet store-holder at Amoeba) are printed and not asserted: they record findings of section 5.

Not built: the getter that writes the summary from the journal, the embedding and the match in c1f, `Face:main.line` (the locked forms with their reasons), the age gate, the operator's reset, the heads of the 22 forms that have none.

## 8. Credits and cautions

Labels and the stories behind them (public domain, history or real animals and places; inspiration only, never likenesses):

- Blurp: the name the project gave the seat's self (#277), the root of the tree; its story seed is the puppet who becomes real (Collodi, *Pinocchio*, 1883).
- Bit, Byte, Kilobit, Kilobyte, Megabit, Megabyte: the units of information, a bit, a byte of eight bits, and the thousands and millions of each; no individual (the tree's joke: the doer grows as a count of bits does, the keeper as a count of bytes).
- Bux: Joshua Slocum, the first to sail round the world alone.
- Dolphin: Pelorus Jack, the dolphin that guided ships through a New Zealand strait from 1888 to 1912; the old tale of Arion.
- Whale: Old Tom, the orca of Eden; not the whale of *Moby-Dick*, whose temper is the opposite.
- Octopus: Inky, the octopus that escaped from a New Zealand aquarium in 2016; the Kraken of folklore is its grand cousin.
- Dog: Hachiko and Greyfriars Bobby, real dogs known for their faithfulness.
- Butters (id `cat`): named after the operator's own tuxedo cat, who has one eye; Mrs Chippy, the ship's cat of the *Endurance*, and Unsinkable Sam are the credit of the form.
- Parrot: Alex, the grey parrot who learned concepts.
- Crow: Huginn and Muninn, thought and memory (Norse myth); Poe's *The Raven* is public domain, an idea only.
- Axolotl, Hedgehog: the animals themselves; no individual.
- Sage: Hryhorii Skovoroda, the wandering philosopher.
- Kozak: Ivan Sirko, a Zaporozhian cossack leader.
- Owl: the owl of Athena.
- Crystal: the crystals of the Naica caves.
- Gas cloud: the Orion Nebula.
- Star: Polaris, the navigator's star; Sirius, the dog star.
- Amoeba: the amoeba itself, a single cell that moves toward food; no individual.
- Atom: the atom, the smallest piece of an element; the old Greek word means uncuttable (an idea only, public domain).
- Gem: the cut and polished stone; no individual (proposal, not approved).
- Alien: strangeness only; the Martians of H. G. Wells are public domain and an idea only.

Not used, on purpose: characters whose rights are live or whose old versions only are free (Peter Pan, Winnie-the-Pooh, Steamboat Willie, anything Disney made). The Star Trek name is not used in public: the character `vulcan` ships as `sage`. This page is not legal advice; check a name before it is published.

## 9. Open decisions for the operator

1. Bux under Peep or under Amoeba (section 5; Peep moved under Amoeba with the living forms). [under Amoeba, next to Axolotl and Hedgehog: a routine is a temper of the whole life, not a kind of company]
2. The robot heads of the two lines and their size. [decided: robots, our own drawing; the bitline Bit, Kilobit, Megabit and the byteline Byte, Kilobyte, Megabyte, the bite is Byte's; proposal, not approved: `scale` Bit 0.32, Byte 0.42, Kilobit 0.52, Kilobyte 0.62, Megabit 0.8, Megabyte 1.0 and the names `bit`, `byte`, `kilobit`, `kilobyte`, `megabit`, `megabyte`; none of it is built (section 2a)]
3. `MARGIN` 0.03, `FLOOR` 0.45, the ages 2,000 and 20,000 journal rows. [proposals; to be set from the first week of real summaries]
4. Whether a form without a head can be taken at all. [no: not a candidate until it has a head]
5. Whether the Alien can be left again once taken. [no: forward-only like every lock; the operator's reset is the way back]
6. Amoeba and Atom have no head, and a form without a head is not a candidate in the seat (decision 4): until the Amoeba has a head, no living form can be reached (Peep, Bux, Sage and Kozak have heads, but they sit behind it), and until the Atom has one, the elementals cannot. [my pick: draw the Amoeba first, then the Atom; the match and the lock stay as they are. Proposal, not approved]
7. Peep under Amoeba, and Gem under Crystal, with no fire, water or wind. [Peep under Amoeba is my pick, the operator did not object; Gem is a proposal, not approved; fire, water and wind are not chosen]
8. The far ends below Sage, Kozak and Octopus, now that Crystal, Star and Gas cloud left them for Atom. [open: nothing is built or proposed for them]
9. The easter eggs, the needs and the personality of each form, and whether the seat's chat tone follows the form (section 2b, its decisions 1 to 7; the voice is docs/console-face.md 5u). [open: the picks are in those sections]
