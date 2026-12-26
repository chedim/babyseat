# babyide: the map of the project (`membrane/apps/babyide.c1f`)

The project is a space station and this app is its map: every part (a pack, an app, a peer, the engine) as a module, the edges "who imports whom", what is being built or rebuilt, the history of each part, and babyclaude (Claude Code, the dev agent) at the module it works on. It is a c1f APP one layer above the barest app, built like `pm.c1f` (docs/pm.md): entities, getters and a page tab; it adds no tool, no peer, no route and no database. The map is not a tracker: the repository is read, and what a person or an agent writes on a module wins over what was derived.

Later the same app may grow the project decision timeline (not built).

Every number or colour marked (proposal) is a default nobody approved yet; they are listed at the end.

## What is in the folder and how it is loaded

| file | where it runs | what it is |
|---|---|---|
| `ide.c1f` | the seat | the classes, the reading of the repository, the log, the states, `IdeBoard:main.data` |
| `ide_data.c1f`, `ide_view.c1f` | the page | the one read and the Map tab |

Loaded as the pm app is (docs/pm.md): `cliffvm run <the packs of apps/barest.packs> membrane/apps/barest.c1f membrane/apps/babyide.c1f`, or by a launcher that names it. The pinned `seat-launcher` loads no app but the barest one, so the sidecar seat is started with the command above. After the seat is up, write the repository's folder once: `IdeRepo:main.root = '<absolute path of the repository>'` (modules appear), then `IdeRepo:main.refresh = 1` (any new value asks again for the log and the status of git; it needs the os peer). Without the os peer the map still shows modules, edges and docs; `IdeRepo:main.log_text` and `status_text` may be written with the text of `git log` and `git status` instead.

## The entities

| class | id | what it is |
|---|---|---|
| `IdeModule` | `IdeModule:<name>` | one part. Made once from the repository; `kind` (`engine` `peer` `pack` `app`), `path`. Written by people or agents: `status`, `note`, `branch`, `since` |
| `IdeCommit` | `IdeCommit:<hash>` | one commit of the log: `at`, `subject`, `files` |
| `IdeWorker` | `IdeWorker:<key>` | somebody working: `name`, `on` (the module's id, written by the worker). `IdeWorker:claude-code` is made when the seat starts, `name` `babyclaude`, `voice` `Voiceprint:claude-code` |
| `IdeRepo` | `IdeRepo:main` | `root`, `refresh`, `log_text`, `status_text` |
| `IdeBoard` | `IdeBoard:main` | `data`, the one read of the page |

### Where each fact comes from

- **Modules.** `membrane/packs/<x>.c1f` is the pack `x`; a folder `membrane/apps/<x>.c1f/` is the app `x`; `cliffvm`, `membrama` (the engine) and `graphlink-fs/-os/-cron/-http/-sql/-claude` (the peers of AGENTS.md) are listed in the pack itself, since they are other repositories. Read through the fs pack (`Dir:` and `File:`), natively.
- **Edges.** The `IMPORT <name> <v>` lines of a pack, or of every `.c1f` file of an app's folder. A name that is a module is the edge; a name of a file of the app's own folder is not an edge; any other name is a pack the engine builds in, and the edge goes to `cliffvm`. `used_by` is the reverse.
- **Kinds.** the engine, the peers, the packs and the apps are the four kinds of the station (`kind`; the layer `l` 0, 1, 2 stands in when a module has no kind).
- **State.** `state` is the written `status` (`stable`, `under construction`, `being rebuilt`, `parked`) if there is one; otherwise `under construction` when `git status` shows a change not committed in a file of the module, else `stable`. `being rebuilt` and `parked` only come from a write, because nothing in the tree says them: AGENTS.md asks that something in progress says so and names its branch, and that is the `status`, `note` and `branch` of its module. Not built: reading the state from the docs pages.
- **History.** `IdeRepo.commits` reads the text `git log --name-only -n 300 --format=@@@%h|%at|%s` that the os peer's Process `ide-log-<refresh>` printed; each commit is an `IdeCommit` and belongs to the modules whose files it touched (`membrane/packs/x...`, `membrane/apps/x.c1f/...`). `commits` of a module are newest first; `since` is the written one, else the oldest commit the log holds (the log is cut at 300 commits: a module older than that says its oldest one in the window).
- **Docs.** `doc` is `docs/<name>.md` when that file exists.
- **babyclaude.** A node shows `◆ babyclaude` beside the module `IdeWorker:claude-code.on` names.

## The page: the station around the chat (the home ui), the component page, the Map tab

babyide uses the home layout (docs/shell-activities.md, "The home ui"): the 3D STATION is the full-viewport surround, the chat is the centre panel floating over it with the station visible on all sides; home is the chat (babyide writes no `Home`). The app writes `NowView:main.surround = 'station'` once the Now page is drawn; the old Ship tab and the ship as home are gone. Naming: the files, the class and the host hook keep the name `ship` (`ui/ship_canvas.js`, `ShipCanvas`, the `ship` value of the canvas, `DomNode:ide:ship`): renaming them is large and changes nothing. Page packs `IMPORT dom`. While the Now page is shown or the Map tab is in front, on the shell's tick, one `run_cliff` of the door reads `IdeBoard:main.data` (`{modules, workers, states}`); nothing else reads and nothing is written to the seat.

### The station

`ide_view.c1f` writes ONE value, `ship` `{mods, sel, pick}`, to a canvas (`DomNode:ide:ship`, class `nv-world`, under the centre panel); `ui/ship_canvas.js` draws it and nothing else (the host hook `ship` of `ui/fieldvm.js`: a press that is not a drag comes back as `picked` `{id, time}`, `id` none for empty space). It is real 3D on a plain 2D canvas: a perspective projection, faces sorted far to near, flat shading, no library and no WebGL; a frame takes a few milliseconds. There is no loop at rest: a frame is drawn when the value changes and one frame per change of the view (a drag, the wheel, a change of the part under the pointer); a hidden page draws nothing and draws once when shown again. The centre panel covers its own box only: a drag or a click outside it reaches the canvas. A press on the canvas owns the pointer until it ends: the canvas captures the pointer, the press is not left to the browser (no text selection starts), any selection is cleared, and the page's `user-select` is `none` for the length of the drag, so a drag that crosses the panel or the corner text turns the station and selects nothing; the release, a cancelled pointer, a lost capture, the window losing focus and the page hiding all give the selection back. A press that starts inside the panel is the panel's and never turns the station.

- **Shape.** A BLOCKY STATION of rooms and corridors (the Skeld of Among Us, not a ring): every module is a ROOM, a flat box with a lit window strip and a door notch on the wall that faces its corridor, and the rooms sit in 3D CELLS of a coarse grid (a cell is 3.2 units, 3 floors 3.4 units apart; a room on an upper floor stands on a thin column). No spire, no dome, no pitched roof: every face of the station is a flat rectangle on an axis (a vent on a roof and the open panels of a room being rebuilt are the only extras).
- **The empty core.** The centre panel's footprint is a HOLE in the station and nothing else is reserved. A cell (on every floor) is in the hole when its projected box (from the ground up to its floor's tallest room and a crane) touches the panel's rectangle on a reference screen (1200 x 800 px, the panel 700 x 544 px, a 4 px margin) at the station's default camera, so at the default camera no room is drawn behind the panel. The hole does not depend on the window of the moment (a resize moves no room). There is no ring road: a short corridor stub runs from a room into the hole's edge when it touches it.
- **The layout follows the project's architecture** (computed from the import edges the page already reads: `imports` of each module; nothing new is loaded). In plain words: the modules that everything stands on are the lowest floor, and what imports them sits above them, next to them.
  - **Floors = import depth.** A module that imports nothing is on floor 0. A module that imports others is one floor above the highest module it imports (the longest path down the import graph); floors stop at the third (a deeper module shares the top floor). A cycle is cut deterministically: the modules are visited in the order of their names, their imports in the order of theirs, and an import of a module that is still being visited (it closes the cycle) is left out. So the engine and the peers (they import nothing) and the base packs form the lowest floor, the packs built on them the middle one, the apps and views on top.
  - **Next to what it imports.** The modules are placed floor by floor (floor 0 first), each in the free cell of its floor with the lowest cost: the cell's distance from the panel (the cells nearest the panel first: the mass grows in shells around it on all sides, and the shells of every floor are the same ring on the plan), a pull towards the module it imports (the one on the highest floor, then the most imported, then by name; the pull counts up to 3 cells, beyond that every cell of the shell is as good) so an import is a short corridor or a short cable, a slight pull to the kind's side of the panel (engine south, peers north, packs east, apps west; the kind of a module is only this mild pull and never a wall), and a tie-break from a hash of the name and the cell. A short corridor (a thin box) joins a room to the touching room (or the hole's edge) on its floor, the module it imports first.
  - **Stable.** A module keeps its place unless the floors or the order of the modules before it change: the fraction of the rooms that keep their cell when one pack is added is in the tests (it was 100% on the test set).
- **The default camera is derived.** A three-quarter view (yaw 0, pitch 0.95, field of view 0.4 rad: nearly parallel). Its distance is the smallest of a ladder (40 units, each step 1.12 times the one before) at which the layout, with the hole of that very distance, has every cell inside the reference screen (24 px margin): the zoom range of the wheel is from 0.3 to 3 times that distance. The same data gives the same camera; a person's own orbit or zoom is kept when the data changes. Laying a station out is one task of about 60 ms the first time (not at rest).
- **Rooms, generated, no model.** The footprint and the height from a hash of the name; the size from how connected it is (`imports + importers`; `d`, the lines of its files, when the data has it: it has none yet). The engine's room has two nozzle blocks on its far side.
- **State on the hull.** stable: a lit window strip; under construction: a half strip, scaffolding and a crane with an orange lamp; being rebuilt: open panels (a dark recess edged in red, two flaps); parked: a dark hull with no light. The state's colour is the accent (never colour alone: the legend and the card say it in words).
- **Names.** A room shows its module name as text on the canvas (facing the screen, on a dark backing) only for the 14 rooms that look biggest on the screen (the room's size over its distance), on screen, and never over another name (a name that would overlap one already placed is left out); the selected and the hovered room always show theirs, the hovered one with its state.
- **Pipes (the imports).** A cable runs from room to room over the roofs along the grid lines (up from the roof, along x then z or z then x, down into the other roof). A cable's ARROWHEAD points at the module that is imported. Only a SELECTED room has arrows: its imports are thick green cables ending in an arrowhead at the imported room, its importers thick blue cables ending in an arrowhead at the selected room; the other cables dim. With nothing selected the cables are thin and faint, and only the 24 shortest are drawn (no hairball); the room under the pointer lights its own cables faintly (no arrows). The module card lists the same links by name (Imports, Imported by).
- **Marks (a hook, empty today).** The value may carry `marks`, a list per module name (`{<module>: [...]}`); the canvas hands each room its list and draws nothing for it yet (a later task puts the activity pods and commit pulses there).
- **babyclaude** is a small cyan pod (a box with a lit cap) docked on the roof of the room it works on, with a tether.
- **Use.** Drag to turn, wheel to zoom, arrow keys and `+` `-` on the focused canvas; the part under the pointer is lit and named. In the corner of the page (`DomNode:ide:sroot`, bottom left): the filter by state (the others dim), the legend, and `The parts as a list (keyboard)`, the same parts as buttons. A canvas that cannot draw says so in the corner note (the chat stays).

### The component page

A click that is not a drag on a part (or on its button in the list) PUSHES an activity: `Shell:main.push = {view: 'now', topic: 'IdeModule:<name>'}`. The centre panel then shows the module's card (State, Note, Branch, Imports, Imported by, Docs, Working here, Last commits) above the chat; the composer stays empty (the selection is graph state, `IdeView.sel` and the stack's topic, which the other side reads from the graph; nothing is written into the draft), while the station stays drawn around the panel with the part highlighted. Back (the bar's, or the card's Close) pops and the card goes; the part stays selected on the station.

**What clears the selection.** The dim of the station is a function of two values, `IdeView.sel` and the filter `pick`; nothing else dims. `sel` is set by a click on a part or its button in the list and by a node of the Map tab; it is cleared by: a click on empty space; the Close, Back or Esc of the card a node of the Map tab pushed (the stack no longer ends in a card); the person leaving the home for another tab (a push keeps it, so Back finds the part marked); and the part leaving the data. The filter is cleared by the `All` button.

### The Map tab (the deck view)

The older view stays as the fallback: three decks (`Bridge · apps`, `Decks · packs`, `Engine room · engine and peers`; the deck view keeps those names), a node per module, coloured by state: solid border stable, thick `--accent` border under construction, thick double `--bad` border being rebuilt, dashed and faded parked. The buttons above the decks are the filter by state (with the counts) and the legend. A click on a node opens the shell's detail panel with the card, marks the node, what it imports (green outline) and what imports it (dotted).

### What is missing: the chat box

The page has no chat box that posts as babyclaude. A message is the named participant's only when the token of the post carries its key (docs/messenger.md, "A named participant in the chat": `cliffvm token mint --sub claude-code`); the page posts with the person's token, so a box on the page would post as the person. A box would need the page to hold a second token (a decision about secrets on the page), so none is built. babyclaude posts as itself from the command line with its own token.

## Tests

- `seat-tests/tests/ide_1143.rs`: a fixture tree (modules, edges, the built-in rule, states, the written status winning, history by module, docs, babyclaude's `on`, the board's `data`) and this repository (`pm` is an app that imports `boot`).
- `tests/js/ide_view.test.mjs`: the page packs on the wasm engine (the tabs, the read, decks and colours, babyclaude, the filter, the card and the marks, a failed read, no redraw for the same data; the station behind the chat, its one value, a click that pushes the component page with the topic and an empty composer, Back, empty space, the list, the canvas that cannot draw).
- `tests/js/ship_canvas.test.mjs`: the station's parts (deterministic, from the data; the floors by import depth and the cycle cut, a module next to what it imports (measured), the core hole is empty at the derived camera; the layout keeps a place, measured as a fraction; the camera is derived from the cells; the state on the hull; only flat axis-aligned faces; the cables, the arrows only for a selection, the nearest names only; the marks hook), picking in a fixed camera, hover, a drag that is not a click, a hidden page, no timer, a frame's time.
- `tests/js/ship_page.test.mjs`: headless Chrome on the real host and stylesheet, this repository's own modules: the station on a real canvas around the real centre panel (a frame about 4 ms), a real click on a part pushes the component page into the panel, a press beside the panel orbits and the panel's own box does not, no room is drawn behind the panel, Back, no long task over 50 ms at rest. `SHOTS=<folder>` saves station.png, station-selected.png and component.png.
- `tests/js/shell_stack.test.mjs`: the activity stack (docs/shell-activities.md).

Not run: the os peer's Process really printing the log (the test writes `log_text`/`status_text`), the app started by `cliffvm run` with a door; the real page is tested with the data written to `IdeData:main` (not read through a seat).

## The proposals (none is approved)

| what | proposal |
|---|---|
| the log's window | 300 commits |
| the tab | `Map`, order 32 |
| the states | `stable`, `under construction`, `being rebuilt`, `parked`; a change not committed is `under construction` |
| the look (deck view) | the borders above; `--accent` for under construction, `--bad` for being rebuilt, green and dotted outlines for the edges |
| the station | PROPOSAL, NOT APPROVED: a cell 3.2 units; 3 floors 3.4 apart; the tallest room 3.0; the reference screen 1200 x 800 with the panel 700 x 544 and a 4 px margin for the hole; rooms take 0.3 to 0.8 of a cell; the cost of a cell (1.6 per shell, a pull of 0.6 per cell up to 3 to the module it imports, 0.4 per step of the kind's side, a tie-break below 0.9); 14 names, spaced; 24 thin cables with nothing selected; the cable lanes 1 to 2 units over the highest roof; the accents `#6ee7a0` stable, `#f2b45a` under construction, `#ff7a70` being rebuilt, `#8a97a8` parked, green `#6ee7a0` imports and blue `#7cc4ff` importers; the camera (yaw 0, pitch 0.95, field of view 0.4 rad, a ladder from 40 units by 1.12, a 24 px margin, the wheel from 0.3 to 3 times the fitted distance); a drag counts from 4 px |
| the deck names | `Bridge`, `Decks`, `Engine room` |
| the card's five last commits | 5 |
| the engine and peer list | the ones named in AGENTS.md and `membrama` |

## Readability over the drawing

Text never sits directly on the station: over a surround (`.nowview[data-surround]`) the chat bubbles (`.nv-seat`, `.nv-me`), the status line (`.nv-st`), the component card (`.ide-topic`) and the composer's text box each have their own backing, the page's own surface colour `--panel` (a semi-opaque dark, alpha .82) with `backdrop-filter: blur(8px)`; a browser without `backdrop-filter` gets the surround's own solid colour instead. The bubbles keep their speaker tint over the backing. The panel itself stays invisible where it has no content and the pointer rules are unchanged (docs/shell-activities.md). **PROPOSALS, NOT APPROVED:** the backing opacity (.82, the value of `--panel`) and the blur radius (8 px). Test: `tests/js/ship_page.test.mjs` (the backing's alpha is at least .8, it blurs, and the text colour against it over a white backdrop is at least 4.5:1, WCAG AA).
