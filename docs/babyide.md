# babyide: the map of the project (`membrane/apps/babyide.c1f`)

The project is a ship and this app is its map: every part (a pack, an app, a peer, the engine) as a module, the edges "who imports whom", what is being built or rebuilt, the history of each part, and babyclaude (Claude Code, the dev agent) at the module it works on. It is a c1f APP one layer above the barest app, built like `pm.c1f` (docs/pm.md): entities, getters and a page tab; it adds no tool, no peer, no route and no database. The map is not a tracker: the repository is read, and what a person or an agent writes on a module wins over what was derived.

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
- **Layers (the decks).** engine and peers at the bottom (the engine room), packs in the middle, apps on top (the bridge).
- **State.** `state` is the written `status` (`stable`, `under construction`, `being rebuilt`, `parked`) if there is one; otherwise `under construction` when `git status` shows a change not committed in a file of the module, else `stable`. `being rebuilt` and `parked` only come from a write, because nothing in the tree says them: AGENTS.md asks that something in progress says so and names its branch, and that is the `status`, `note` and `branch` of its module. Not built: reading the state from the docs pages.
- **History.** `IdeRepo.commits` reads the text `git log --name-only -n 300 --format=@@@%h|%at|%s` that the os peer's Process `ide-log-<refresh>` printed; each commit is an `IdeCommit` and belongs to the modules whose files it touched (`membrane/packs/x...`, `membrane/apps/x.c1f/...`). `commits` of a module are newest first; `since` is the written one, else the oldest commit the log holds (the log is cut at 300 commits: a module older than that says its oldest one in the window).
- **Docs.** `doc` is `docs/<name>.md` when that file exists.
- **babyclaude.** A node shows `◆ babyclaude` beside the module `IdeWorker:claude-code.on` names.

## The page: the ship (home), the component page, the Map tab

babyide is a custom UI: its HOME (docs/shell-activities.md) is the ship. The app writes `Home:ide` (view `ship`, rank 10) and registers `Nav:ship` ("Ship", order 3), so the page opens on the ship; the barest seat loads no such entity and keeps the chat as its home. Page packs `IMPORT dom` (the door sends them to the page with the barest app's own). While the ship or the Map tab is in front, on the shell's tick, one `run_cliff` of the door reads `IdeBoard:main.data` (`{modules, workers, states}`); nothing else reads and nothing is written to the seat.

### The ship

`ide_view.c1f` writes ONE value, `ship` `{mods, sel, pick}`, to a canvas (`DomNode:ide:ship`); `ui/ship_canvas.js` draws it and nothing else (the host hook `ship` of `ui/fieldvm.js` mirrors `head`: a press that is not a drag comes back as `picked` `{id, time}`, `id` none for empty space). It is real 3D on a plain 2D canvas: a perspective projection, faces sorted far to near, flat shading, no library and no WebGL. There is no loop at rest: a frame is drawn when the value changes and one frame per change of the view (a drag, the wheel, a change of the part under the pointer); a hidden page draws nothing and draws once when shown again.

- **Parts, generated, no model.** Every module is a part made from its own data: the shape from a hash of its name (engines: cylinders and tanks, compartments: boxes, stacks, tanks and masts, bridge: boxes with a dome, masts, stacks), the proportions from the same hash, the size from how connected it is (`imports + importers`; `d`, the lines of its files, when the data has it: the data has none yet), the kind from its layer (the stern is the engine room: engine and peers, the middle the packs, the bow the apps).
- **Place.** A stable grid per section, a cell from the hash of the name (a module keeps its place when others come, unless two collide; past the last cell a second deck is stacked).
- **State on the hull.** stable: lit windows; under construction: scaffolding, a crane and an orange lamp; being rebuilt: open panels (a dark recess edged in red, two flaps); parked: a dark hull with no light. The state's colour is the accent (never colour alone: the legend and the card say it in words).
- **Pipes.** Every import is a faint line over the ship; with a part selected its imports are lit green and its importers blue, the rest dims.
- **babyclaude** is a small cyan pod hovering over the module it works on.
- **Use.** Drag to turn, wheel to zoom, arrow keys and `+` `-` on the focused canvas; the part under the pointer is lit and named (a redraw only when the part changes); the buttons above are the filter by state (the others dim); below, `The parts as a list (keyboard)` is the same parts as buttons. A canvas that cannot draw sends the page to the Now page (the deck view stays in the Map tab).

### The component page

A click that is not a drag on a part (or on its button in the list) PUSHES an activity: `Shell:main.push = {view: 'now', topic: 'IdeModule:<name>'}`. The centre then is the Now page, the chat, with the module as its topic: its card (State, Note, Branch, Imports, Imported by, Docs, Working here, Last commits) above the chat, and the draft holding the module's reference (`IdeModule:<name>`, the way a person names an entity in a message; the mention rules read it, no new message type). Back (the bar's, or the card's Close) pops to the ship, the card goes and the reference leaves the draft unless the person wrote more; the part stays selected on the ship. The Now tab is the plain chat (the stack is reset).

**What clears the selection.** The dim of the ship is a function of two values, `IdeView.sel` and the filter `pick`; nothing else dims. `sel` is set by a click on a part or its button in the list (the ship) and by a node of the Map tab; it is cleared by: a click on empty space; the Close, the scrim or Esc of the Map tab's slide-over panel; the person leaving the ship for another tab (a push keeps it, so Back finds the part marked); and the part leaving the data (it does not come back marked when the part does). The filter is cleared by the `All` button.

### The Map tab (the deck view)

The older view stays as the fallback: three decks (`Bridge · apps`, `Decks · packs`, `Engine room · engine and peers`), a node per module, coloured by state: solid border stable, thick `--accent` border under construction, thick double `--bad` border being rebuilt, dashed and faded parked. The buttons above the decks are the filter by state (with the counts) and the legend. A click on a node opens the shell's detail panel with the card, marks the node, what it imports (green outline) and what imports it (dotted).

### What is missing: the chat box

The page has no chat box that posts as babyclaude. A message is the named participant's only when the token of the post carries its key (docs/messenger.md, "A named participant in the chat": `cliffvm token mint --sub claude-code`); the page posts with the person's token, so a box on the page would post as the person. A box would need the page to hold a second token (a decision about secrets on the page), so none is built. babyclaude posts as itself from the command line with its own token.

## Tests

- `seat-tests/tests/ide_1143.rs`: a fixture tree (modules, edges, the built-in rule, states, the written status winning, history by module, docs, babyclaude's `on`, the board's `data`) and this repository (`pm` is an app that imports `boot`).
- `tests/js/ide_view.test.mjs`: the page packs on the wasm engine (the tabs, the read, decks and colours, babyclaude, the filter, the card and the marks, a failed read, no redraw for the same data; the ship as home, its one value, a click that pushes the component page with the topic and the draft, Back, empty space, the list, the canvas that cannot draw).
- `tests/js/ship_canvas.test.mjs`: the ship's parts (deterministic, from the data; the layout keeps a place; the state on the hull), picking in a fixed camera, hover, a drag that is not a click, a hidden page, no timer, a frame's time.
- `tests/js/ship_page.test.mjs`: headless Chrome on the real host and stylesheet, this repository's own modules: the ship on a real canvas (a frame about 4 ms), a real click opens the component page, Back, a drag orbits, no long task over 50 ms at rest. `SHOTS=<folder>` saves PNGs.
- `tests/js/shell_stack.test.mjs`: the activity stack (docs/shell-activities.md).

Not run: the os peer's Process really printing the log (the test writes `log_text`/`status_text`), the app started by `cliffvm run` with a door; the real page is tested with the data written to `IdeData:main` (not read through a seat).

## The proposals (none is approved)

| what | proposal |
|---|---|
| the log's window | 300 commits |
| the tab | `Map`, order 32 |
| the states | `stable`, `under construction`, `being rebuilt`, `parked`; a change not committed is `under construction` |
| the look (deck view) | the borders above; `--accent` for under construction, `--bad` for being rebuilt, green and dotted outlines for the edges |
| the ship | cell 2.4 units, sections stern 4x6, middle 8x7, bow 3x4 cells; the hash buckets (shape = hash mod the shapes of the layer, proportions from three bytes of it); size from the number of imports and importers (0.55 to 1.0 of a cell); the accents `#6ee7a0` stable, `#f2b45a` under construction, `#ff7a70` being rebuilt, `#8a97a8` parked; the hull greys; the camera (distance 50, field of view 0.8 rad, wheel 14 to 120); a drag counts from 4 px; the tab `Ship`, order 3; home rank 10 |
| the deck names | `Bridge`, `Decks`, `Engine room` |
| the card's five last commits | 5 |
| the engine and peer list | the ones named in AGENTS.md and `membrama` |
