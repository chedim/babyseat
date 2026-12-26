# One face renderer for the console and the page

**Where this sits.** The babyos UI is the text UI of a machine's console: the face AND the graph view, the status bar and the toasts ([console-face.md](console-face.md)). Today it is the Python player on the Lenovo (a stopgap, a preview); the plan is a Rust rewrite. The crate `graphlink-face` (slices 0 and 1 built, the baby only) is the part of it that owns pose to cells and the animator, and nothing else: each surface (the console, the page, Babydroid) owns its writer, its graph and its sensors. The page (`membrane/apps/barest.c1f/ui`) is a different surface and not the babyos UI; it is a second consumer of the same crate. Babydroid (github.com/chedim/babydroid) is a third: the Android screen draws the same cell grid with the graph view and all 32 characters, fed the state and the mood by the seat over a graphlink peer (in progress, no code; the operator's decision of 2026-12-25).

**Status: slices 0 and 1 built (#1143); the rest is design.** The reference renderer is in the graphlink repository (`graphlink-face/reference/`, slice 0) and the crate `graphlink-face` draws the baby, flat and turned, cell for cell equal to the goldens (slice 1). Nothing consumes the crate yet: the page and the console still run what section 2 describes. Operator, 2026-12-24: "animational parity between babyseat and babyos", and the page keeps its click boop.

## 1. Goals, and what is not a goal

**Goal: parity for FACES.** The same character, drawn the same, moving the same, on the Legion console (babyos) and on the page (babyseat): the heads (`characters.json`, 32 characters), the pose and its animations (blink, mouth, the turn and its ease, the idle sweep, the roll, the rear view, Bit's flip, Butters' battery behaviour, the effects of the elements), and the cues (docs/console-face.md 5j: the animation and the subtitle of a cue; its sound is a later slice, section 8). A new character is data in `characters.json`, drawn on both surfaces without new code on either.

**Not a goal (operator, 2026-12-24: "parity for faces tho, not for the graph rendering style"):**

- **The graph view is part of the babyos UI, but not of this renderer (the crate).** The console draws its graph its own way and the page draws its graph its own way; neither follows the other. The renderer draws the face and nothing else, and **the frame format of section 4 carries no graph content** (no node, no edge, no entity id, no text of the world).
- **The roll and fall animation's rule that the graph stays fixed in the room while the text and the UI follow the screen is the console's own concern** (docs/console-face.md 5b). The renderer takes the roll angle as ONE input of the head's pose and draws the face rolled; what the rest of the screen does with the same angle is not its business.
- No camera, no gaze tracking of a real person, and no 3D of anything but heads.
- The colours: each surface maps a cell's brightness to its own colours (the console's 16-slot ramp, the page's mood tint, section 4).

## 2. What exists now (read, not assumed)

- **The console.** A Python program on the Legion, `~/face/` (`live_player.py`, `faceparam.py`, `headrender.py`, `fx.py`, `rear.py`, `battery.py`, `flip.py`, `scaled.py`, `cue.py`, `voice.py`, `characters.json`), run by `face-live.service` (docs/console-face.md 5s). Its render takes about 12 to 23 ms a frame at the console's size (journal lines of the player). **docs/console-face.md section 3 describes a Rust console peer with the drawing rules in c1f; that is not what runs.**
- **The Python is the spec, and it is in the graphlink repository since slice 0:** `graphlink-face/reference/` is a frozen copy of the Legion's `~/face/` (the renderer, the player and `characters.json`), `graphlink-face/golden/` its output and the generators, and `golden/check.sh` proves the two say the same. The membrane repository keeps its own copies of `characters.json`, `base.json`, `golden.json` and `golden3d.json` (`tests/fixtures/face/`) for the page's tests; they equal the graphlink ones for the baby and are replaced by the crate's output at slice 4. The live files are still the Legion's `~/face/` until slice 6.
- **The page.** A JavaScript port of the renderer for the baby and Bit (docs/console-face.md 5g): `ui/head_canvas.js` is `faceparam.py` and `headrender.py`'s 3D turn, drawing on a canvas, `face_chars.c1f` the data, `head_view.c1f` the layout, the pose, the idle sweep and the boop (the engine decides, the browser draws). It is cell-for-cell equal to the console at fixed poses (`tests/fixtures/face/golden.json`, `golden3d.json`, `tests/js/head_canvas.test.mjs`), and cheap: a turned frame costs about 0.3 s at 28 rows and up to 5.5 s at 80 rows in the wasm engine, which is why the page's sweep is slow and small (14 and 6 degrees).
- **The page's transport** is the long poll `POST /ui/link` (docs/graph-link.md 15c): state, not events, the latest value of a subscribed entity wins, no WebSocket; the door's policy (`LinkAllow:<name>` prefixes) decides which entities it serves.

**The parity gap, from the docs** (what the console has that the page lacks):

| | console | page |
|---|---|---|
| characters | 32 | the baby only (the others fall back to the baby) |
| the turn | eased (`HEAD_TAU`, `HEAD_BACK_TAU`), turns toward Memo's activity pulses after `IDLE_TURN_S`, to the touch | a fixed sweep, no ease, no turn toward activity or the pointer |
| the pose | blends of the nearest moods, irregular blinks | the nearest mood's pose at once, a blink every ten seconds, the mouth in a fixed pattern |
| roll, rear view, flip, battery, effects, scale | built (5h to 5s) | none |
| cues | animation, subtitle, sound | none |
| the boop | on touch (`boops`) | on click or touch (the baby's ten): **kept** |

## 3. The design: two layers, one source for each

The face is two jobs, and parity needs each of them to have ONE source:

1. **The kernel: pose to cells.** A pure, deterministic function: (the character's constants, the pose, yaw, pitch, roll, the grid size, the integer clock for the dither, the effect state) to the rows of the frame. This is the heavy part (per-cell floating point math), the part the c1f port is too slow for, and the part where "the same cell" is an exact claim.
2. **The animator: state over time to pose.** The rules that turn Memo's state (the mood, speaking, activity pulses, touch, orientation, battery, cue events) and a clock into the pose and the effect state of each tick: the ease, the idle schedule, the blink, the mouth, the flip's timing, the battery's states, a cue's animation. This is cheap (a few numbers a tick) and it is where most of the parity gap of section 2 is.

**The proposal (decisions 1 and 2, section 9):**

- **The kernel is ONE Rust crate, `graphlink-face`, built twice from the same source:** native for the Legion's console player and `wasm32-unknown-unknown` for the page, which loads it next to the engine (the page already loads the engine's wasm, `scripts/build_wasm.sh`). No frame crosses the network: the page sends the kernel a few numbers and gets its rows back in the browser.
- **The animator is c1f,** one pack both surfaces run, which is what the repository's rule says (behaviour is c1f, Rust is only the host: docs/porting-brief.md; docs/console-face.md section 3 said the same of the console). The page runs it in its engine (`head_view.c1f` today holds the baby's slice of it). The console player runs it through the peers' clifflet runner (docs/graph-link.md 19), **to check: that the runner can host a per-tick pack at 30 ticks a second.** If it cannot, the animator for the console is the open problem of slice 5 and decision 1's alternative (the animator in the Rust crate as well) is the fallback; that deviates from the rule and needs the operator's yes.

**The alternative the proposal turns down (decision 2): a peer that renders and publishes frames,** both surfaces drawing what they receive. The existing path carries it, with no new transport: the peer publishes the latest frame of each subscriber as one entity value, `LinkAllow` names its prefix, and the page's long poll delivers the latest (a slow page skips frames: state, not events). Why it is the second choice: **bandwidth and a round trip per frame.** A frame at the page's largest grid (80 rows by 160 columns, section 4) is 12,800 cells, about 25 KB with a layer byte per cell; at the console's 30 frames a second that would be 750 KB/s per viewer, and at the 10 a second a page might take it is 250 KB/s through the seat's door for each open page, to draw what the browser can compute in a few milliseconds from a dozen numbers. Row diffs cut it (a still face changes a few rows) but add state to both ends. The wasm kernel sends nothing. Every figure here is an estimate, not a measurement (decision 6).

## 4. The frame

What the kernel returns, and what the console player draws, and what the golden tests compare. **Only the face.**

```
Frame {
  cols, rows            -- the grid this frame was drawn for (the surface asks for its own size; any size is allowed: the unit coordinates are -1..1)
  glyph[rows][cols]     -- 0..15, the index in the 16-glyph ramp ( .'`:-~=+*oxX#%@): the brightness of the cell
  layer[rows][cols]     -- 0 the head, 1 the accent cells (cheeks, the effects' glow); the surface colours each layer
  subtitle              -- the line under the head: a boop, a cue's line, a battery line, the status line the surface chose
  events[]              -- cue events for the surface to act on: {cue, sound: <recipe id>}; the sound is played by the surface (section 8)
}
```

- **A cell is a brightness and a layer, never a colour.** The console turns the brightness into one of the 16 palette slots (green for the head, amber for the accent); the page tints the head with the mood's dials and draws the accent cells in `--warn`. This is why one frame serves both.
- **The grid is the subscriber's.** The console asks for what `stty size` gives, the page for `H = clamp(floor(S / 14), 16, 80)` rows and `2 H` columns (docs/console-face.md 5g; the numbers are proposals there already). A resize is a new call.
- **Deterministic.** The dither is the integer hash `rnd(i, j)`; nothing reads the clock but the integer the caller passes; the same input gives the same cells on any machine, which is what a golden frame needs.

## 5. What is shared and what stays per surface

| shared (one source) | stays per surface |
|---|---|
| `characters.json` and `base.json` (the data: also the `boops`, `cues`, effect constants) | the grid and the colours (section 4) |
| the kernel (`graphlink-face`) | the sensors that feed the animator: the console's orientation, battery, touch and backlight; the page's pointer, window size and voice state |
| the animator (c1f), the same pack | the roll and fall of the rest of the screen, and everything about the graph (section 1) |
| the frame format | the sound output (Lenovo speakers; the browser's audio): section 8 |
| the cue list and each character's cue pack (data) | the layout: the console's whole screen, the page's box in voice mode |

**The characters are entities of the graph (operator, 2026-12-25: "I think the character should be an entity on the graph"; in progress: local commits on `main`).** `Character:<name>` for each of the 32 records of `characters.json` and `FaceData:main.base` for the vulcan: one source for the three surfaces (the Lenovo console, the page, babydroid), which until now each had their own (the console's folder file, the page's baby-only hand data, the app's baby). `Face:main.shown` names the one that is drawn; the console is sent the name in a file, the page and a babydroid app read the entity. The two generated packs (the page's, with the characters its cells draw; the seat's, with all of them), the generator and the tests are in docs/console-face.md, 5g, "The character is DATA, one source".

**The paused cue and the dim (operator, 2026-12-25; in progress: local commits on `main`, built for the console player only; every number is a proposal, not approved).** Two states of the machine change how every character looks, and each surface reads them the same way, so the characters can be swapped:

- **Paused: the head turns its back.** The input is the seat's pause (`Pause:main.paused`), carried to the console in the `paused` of `GET /membrane/face` (docs/console-face.md, 5f). The animator turns the head to the back in `BACK_TURN_S` (0.8 s, a proposal) and the same way home; the back is the head with the face taken off (`rear.head_back`). A muted microphone is not this: it shows the mic button only.
- **A low volume dims the screen, never to black.** The input is the system volume; at or below `VOLUME_DIM_BELOW` (20 %, a proposal) the screen is drawn in the faint step of every style, the step the light sensor's dark already uses, and the two are combined as one step, never stacked (docs/console-face.md, 5w). A surface with no system volume of its own does not dim for it.
- **Where the cue lives.** Both are rules of the animator (state to pose and effect state), not of the kernel and not of one character: no key of `characters.json` carries them, and the kernel's goldens do not change. Until the animator is the one c1f pack (slice 5), the rules live in the reference's `rear.back_turn` and `volume.dim`, and the page (`head_view.c1f`) has neither: **the page has no rear view yet (only the baby's head turns there), so a paused seat shows on the page as the status bar's grey dot (`.nv-bar.paused`) and nothing more**; babydroid takes the rules with the animator.

## 6. Slices, each with its failing test first

0. **The spec in git. Done.** Put the Python renderer (`faceparam.py`, `headrender.py`, `fx.py`, `rear.py`, `flip.py`, `scaled.py`, with `characters.json`, `base.json`) under version control in the graphlink repository (`graphlink-face/reference/`, decision 3), and make the golden generators read it there. *Test:* regenerating `golden.json` and `golden3d.json` from the repository copy equals the committed goldens (`graphlink-face/golden/check.sh`; they also equal membrane's `tests/fixtures/face/` ones byte for byte). The membrane generators were not changed: they read `FACEDIR`, which now can be the repository copy.
1. **The kernel for the baby, native. Done.** The parametric head, 2D and the 3D turn. *Test:* the Rust frames equal `golden.json` and `golden3d.json` cell for cell (the 48 frames of 28 and 60 rows), red until the port exists (it was: about a tenth of the cells differed against an empty kernel; it is green with 215,248 of 215,248 flat cells and 330,752 of 330,752 turned cells equal, no tolerance). The kernel's own `sin` and `cos` are the fdlibm kernels; `sqrt` is IEEE-exact so `f64::sqrt` is the same everywhere; `exp` is not needed yet. A character that sets a constant of a part not ported yet is refused by name (`Params::load`), so slice 2 removes those names one by one.
2. **All 32 characters.** *Test:* new goldens, every character at fixed poses and two sizes (`gen_golden_all.py`, the reference's output), equal cell for cell.
3. **The rest of the head:** effects, the rear view, the roll, the scale, the flip's inversion. *Test:* goldens per feature, the same way.
4. **The kernel as wasm in the page.** `scripts/build_wasm.sh` builds the second module; the page draws the baby, then every character, from it. *Test:* `tests/js/head_canvas.test.mjs` asserts the page's rows equal the same goldens; the page's JavaScript renderer (`ui/head_canvas.js`) is replaced by the kernel once they pass. The turn's speed and size limits of 5g (14 and 6 degrees) are reconsidered then: they were set by the cost of a frame.
5. **The animator as one c1f pack.** The page's `HeadView` rules, the console's ease, idle schedule, blinks, the flip and the cue animations in ONE pack, consumed by the page first and then by the console peer. *Test:* a scripted input sequence (mood changes, activity pulses, a cue, a poke) produces the same pose sequence from the pack on both hosts.
6. **The console consumes it.** The Rust player replaces `live_player.py` (kernel + the animator pack + the sensors + the sound player). *Test:* the player's frames over a scripted day equal the Python's, then the Python and `ui/head_canvas.js`'s remains are removed: **dead code goes** (the fallbacks live only until the goldens pass for all 32 characters and the operator has watched both surfaces; decision 7).

## 7. Risks

- **The Python is the spec and lives only on the Legion.** Until slice 0, a Legion disk failure loses the specification of 32 characters. This slice comes first for that reason alone.
- **Floating point.** Python's `math` uses the platform's libm; Rust's `f64` does too, but `sin`, `cos`, `exp` and `sqrt` can differ in the last bit between libms, and a last-bit difference can flip a cell at a threshold. The page's c1f port already uses Taylor series and Newton steps (the engine has no libm) and matched the goldens cell for cell. Proposal (decision 4): the crate implements its own `sin`, `cos`, `exp` and `sqrt`, so the native and the wasm builds are bit-identical; parity with the Python is then checked by the goldens, and a cell that differs is a finding, not a tolerance.
- **The build.** The crate has no C dependency, so the Legion build is a static musl cross-build from the Mac with the zig toolchain of `scripts/legion/` (the way the cron and http peers are built); the wasm build needs the `wasm32-unknown-unknown` target and `wasm-pack`, which the engine's build uses (`scripts/build_wasm.sh`): installing either is a download the operator approves first.
- **The animator on the console** (section 3): whether the clifflet runner can hold a 30-tick-a-second pack is unmeasured.
- **Size of the page's wasm** and the cost of loading it with the engine: unmeasured; the engine's own wasm is the comparison.

## 8. Sound

A cue's sound is a recipe (docs/console-face.md 5j: `beep`, `chirp`, `noise`, `tone`, `formant`, `seq`), rendered today by `voice.py` and played through `aplay`. The frame carries the cue event; **the surface plays it.** The Lenovo plays through its speakers, as now. The page plays through the browser's audio, which needs a user gesture: the voice mode's microphone button is one, so the page may play cue sounds after it has been pressed once, and **not before** (decision 5: off by default, one switch). Parity of the synth means the same recipes rendered the same on both: a second Rust kernel in the same crate, native and wasm, as a later slice after 6; until then the page shows a cue's animation and subtitle and plays no sound.

## 9. Open decisions for the operator (all proposals, none approved; my pick in brackets)

1. **What is shared.** The kernel in Rust, and the animator in c1f. [yes; if the runner cannot host the animator on the console, come back before moving it into Rust, since that deviates from "behaviour is c1f"]
2. **How the page gets its cells.** The kernel as wasm in the page, no frames over the network, over a peer that streams frames. [wasm in the page]
3. **Where the Python spec goes now.** Into the graphlink repository as `graphlink-face/reference/`, ahead of everything. [yes, first]
4. **The maths.** The crate's own `sin`, `cos`, `exp`, `sqrt`, so both builds are bit-identical. [yes]
5. **Sound on the page.** Off until the voice button has been pressed once; a mute switch as on the console. [yes]
6. **The page's grid limits (16 to 80 rows, about 14 px a row) and its sweep (14 and 6 degrees, half-second steps).** Kept for now, raised after slice 4 when a frame is cheap. [kept, then measured]
7. **When the Python and the c1f rasteriser go.** After the goldens pass for all 32 characters and the operator has watched both surfaces for a day. [yes]
8. **The crate and its name.** `graphlink-face` in the graphlink repository, a library with a native player binary and a wasm build. [yes]
