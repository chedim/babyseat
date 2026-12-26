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

## The page: the Map tab

`Nav:ide` ("Map", order 32 (proposal)); page packs that `IMPORT dom` (the door sends them to the page with the barest app's own). On the shell's tick, while the tab is in front, one `run_cliff` of the door reads `IdeBoard:main.data` (`{modules, workers, states}`); nothing else reads and nothing is written to the seat. The page draws when the data or a pick changes: there is no animation loop, and a read that brings the same data writes nothing.

- Three decks (`Bridge · apps`, `Decks · packs`, `Engine room · engine and peers`), a node per module, coloured by state: solid border stable, thick `--accent` border under construction, thick double `--bad` border being rebuilt, dashed and faded parked (a state is never colour alone: the legend says it, and the card says it in words).
- The buttons above the decks are the filter by state (with the counts) and the legend.
- A click on a node opens the shell's detail panel with the card: State, Note, Branch, Since, Imports, Imported by, Docs, Working here, Last commits; the node is marked, what it imports gets a green outline and what imports it a dotted one. (Edges are shown by this marking and not by drawn lines: a line per edge needs a canvas, and the page was just made light.)

### What is missing: the chat box

The page has no chat box that posts as babyclaude. A message is the named participant's only when the token of the post carries its key (docs/messenger.md, "A named participant in the chat": `cliffvm token mint --sub claude-code`); the page posts with the person's token, so a box on the page would post as the person. A box would need the page to hold a second token (a decision about secrets on the page), so none is built. babyclaude posts as itself from the command line with its own token.

## Tests

- `seat-tests/tests/ide_1143.rs`: a fixture tree (modules, edges, the built-in rule, states, the written status winning, history by module, docs, babyclaude's `on`, the board's `data`) and this repository (`pm` is an app that imports `boot`).
- `tests/js/ide_view.test.mjs`: the page packs on the wasm engine (the tab, the read, decks and colours, babyclaude, the filter, the card and the marks, a failed read, no redraw for the same data).

Not run: the os peer's Process really printing the log (the test writes `log_text`/`status_text`), the app started by `cliffvm run` with a door, a real browser.

## The proposals (none is approved)

| what | proposal |
|---|---|
| the log's window | 300 commits |
| the tab | `Map`, order 32 |
| the states | `stable`, `under construction`, `being rebuilt`, `parked`; a change not committed is `under construction` |
| the look | the borders above; `--accent` for under construction, `--bad` for being rebuilt, green and dotted outlines for the edges |
| the deck names | `Bridge`, `Decks`, `Engine room` |
| the card's five last commits | 5 |
| the engine and peer list | the ones named in AGENTS.md and `membrama` |
