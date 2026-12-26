## v0.7.64 (2026-12-26) — Protocol v2: every peer link is events

### Upgrading from 0.7.63
- **Protocol v1 is gone.** Every `peers` entry (the fact, `Peer:<name>` entities, the wizard's peers, `scripts/legion/start_memo.py`) says `v2: {queue_bytes, window, reassembly_bytes, stall_s}` (the owner's numbers, no defaults) in place of `slots`, `key_cap`, `val_cap`, `spins`, `depth`; the programs take `--queue-bytes --window --stall-s --reassembly-bytes` in place of `--slots --key-cap --val-cap --epoch --spins --depth`. An entry without `v2` stops the start and names the peer; a peer that speaks only 1 never links.
- **Pins:** cliffvm 0.8.0, graphlink 0.4.0 (`CLIFFVM_VERSION`, `GRAPHLINK_VERSION`). Every graphlink program and bridge of a machine (the Mac's `graphlink-bridge own`, `graphlink-claude`, the membrama listener) must be 0.4.0 or later: an older one cannot link.
- **Gone with the cell tables:** the seat no longer pushes a view to a peer by subscription (`LogView` and placed packs reach a peer only through the door until a pack `EXPORT`s them), and two seats are not linked by `--seat-name`.

### Since 0.7.63
- Everything on `main` since v0.7.63 (635 commits, the reactor, the goal graph, the messenger and the Legion launcher among them): `git log v0.7.63..v0.7.64`.

## v0.7.63 (2026-11-17) — Local peers over shared memory, and the bridge to other machines

### Upgrading from 0.7.62
- **Nothing changes for a seat that declares no `peers`.** The new fact `peers` is off by default.
- **`keys` is a builtin now** (`keys(d)`: the keys of a dict, in the order it holds them). A pack that used `keys` as a local name must rename it; the packs of this release already do.
- **With a door secret, a declared peer needs its namespace** (`ns` in its `peers` entry) and its hello must carry the token the seat wrote for it. A seat without a secret asks for no token.

### GraphLink: the seat's local peers (docs/graph-link.md, section 18)
- **Peers over shared memory.** The fact `peers` declares programs that share the seat's graph with no socket: each gets control rings and a cell table (named regions `/gl-<name>-ctl`, `-sc`, `-pc`); it shows as `Vm:<its namespace>` with `link` `up` or `gone`; a rule that reads a node the peer owns makes the seat ask for it, and the peer's changes arrive as replicas. Every number (ring and table sizes, spins, depth) is the owner's: there are no defaults, and a bad declaration stops the start and names the fact.
- **A peer's write is refused unless a rule allows it.** A forwarded write becomes a short-lived `LinkWrite`, and a c1f verdict decides from the fact `peer_writes` (`[{peer, prefix}]`); no rule means no write, and a node of another namespace is never written.
- **Tokens for peers.** With a door secret the seat writes `<data dir>/peers/<name>.token` (mode 0600, the admin token's life) for each declared peer, and refuses a hello that carries no valid token for the declared namespace (`refused: auth`, the reason only in the seat's log). The token code is the `graphlink-auth` crate, shared with the peers.
- **Supervision.** A peer declared with `run` (`argv`, `restart_wait_s`, `max_restarts`, `reset_after_s`, all the owner's) has its process started by the seat, started again after the wait with new rings and a new link, and given up on after the allowed restarts.
- **The bridge to other machines.** `graphlink-bridge` ships beside `cliffvm` (the dist folder's `bin/`): `connect` dials a remote, `listen` waits for one, over TCP with tokens and TLS, and the seat sees the remote's nodes as replicas. Two seats are told apart on the wire by `--seat-name` (every seat is `membrane` inside), so a seat can read another seat's nodes as `<name>::<id>`. The programs and the protocol live in github.com/chedim/graphlink (the library crates `graphlink-core`, `-auth`, `-shm`, `-net`).

### Known gaps (not in 0.7.63)
- A seat cannot write a node of another seat yet (only a remote's write into the seat is built), and `peer_writes` has no per-property rules.
- The upgrade of a link from TCP to shared memory, and a heartbeat for a peer that hangs without ending, are not built.
- Windows has no backend for the named regions.

## v0.7.62 (2026-11-16) — A local model by default, a first-run window, Cron and the edit pack

### Upgrading from 0.7.61 (read this first)
- **The seat no longer defaults to the `claude` CLI.** With no model facts, no model is chosen: a message starts nothing and says how to pick one. The page opens a window with a model dropdown (the chat models the local Ollama lists, embedding models left out) and a name field, at every load until both are set. The *Model* row of Settings is the same dropdown. A seat whose store already has a model (the 0.7.61 default `claude` was stored) keeps it. To keep the `claude` CLI as the model, start with `--fact seat_default=claude` (developer mode).
- **Home Assistant** is unchanged: the component still passes its own model facts.
- **Docker.** 0.7.61's image was never pushed; 0.7.62 is the first image of the Rust seat and is pushed as stable (`latest`). It has no `claude` CLI; point it at an Ollama (`--fact seat_backend=http://host.docker.internal:11434`) and pick the model in the page.

### The seat
- **Ollama is the default backend** (`seat_backend`, `http://127.0.0.1:11434`); the model is the person's to pick, there is no default model name. Docs: README "Which model answers".
- **`entity_query` takes `props`:** `entity_query {q, k, props: ["text", "state"]}` returns each row's `eid (Class)` and only those stored properties. `full: true` stays as an explicit opt-in; the help no longer teaches it, because on a class like ChatMessage it returned about 190,000 characters and the model could not use the reply.
- **The edit pack** (`Edit:<name> {path, old, new, base_mtime}`, from Memo): a hunk applied to a file by a write; `old` must match exactly once, the file is read again at apply time, an optional `mtime` lock refuses a changed file, and `revert` puts the pre-image back (refused if the file changed since). A draft changes nothing: reading `diff` and `problem` is the dry run.
- **The Cron entity** (`Cron:<name> {schedule, enabled}`): a 5-field cron schedule or `@every <n><unit>` (s, m, h, d) in the seat's local time zone. When it matches, the entity's `fired = {id, at}` is written and any pack reacts with a setter on it. A bad schedule is refused with a reason (`problem`); `next`, `last` and `dropped` are readable. After a restart missed runs are skipped. The timer is a native effect journalled once (a replay never re-fires). Not supported: month and day names, `@daily`. Daylight-saving transitions are untested (a fire inside the transition hour may be an hour off).

### Fixes
- **The chat page asks again.** A read of the turns that timed out left "The seat did not answer the last read of the turns; the view asks again." on the page until a reload, because with the link up the page re-read only when the seat rang its doorbell. A failed read now leaves the page owing it, and the next tick asks again.
- **A chat message with no text body no longer holds the whole queue.** A message posted by a watcher pack with a `:body` entity that has no text left the recall step waiting for ever for the oldest queued message, so every message behind it queued with no error and `/session/status` said idle. Such an ask now counts as ready. (0.7.61 has the same flaw, only for messages posted that way: the page, the door and sessions always create the body.)
- **Picking the `claude` rung runs the CLI with no `--model` flag** whatever `seat_default` says; before, a seat with the `claude` rung but no `seat_default` ran `claude --model claude` and the CLI refused it.
- **Float timestamps read back exactly** (`serde_json` `float_roundtrip`): a stored f64 could come back one bit off, which made a journal test fail on some runs. No stored format changes.

### Known gaps (not in 0.7.62)
- **Goals and decision cards are not in the standalone seat** (the old goal graph was Python-era); the old `tool:clock` was not ported either (Cron is the new tool for time).
- The history import counts per conversation, not per message, and shows "0 of N" until a conversation finishes.
- No slow-request log: a stall of more than a few seconds leaves no trace in the seat's log.
- A way to hold a secret in the seat (today a key is an environment variable); `born_by`/`births_to` are not taught where the model reads about the chat.

### For later
- Goals and decision cards on the Rust seat; #1101 (unknown tool names call cliffhanger methods through a context stack) redone on c1f.
- The 0.7.64 UI: entity panels with a chat per entity (top third details, bottom two thirds a separate chat about it; separate history, shared memory).
- A git-backed multi-hunk layer for the edit pack; a content hash instead of `mtime` (needs a builtin the operator approves).
- Sensors and watchers, with a heartbeat design; a secrets design; the cliff debugger (the `phase-trace` seed is in the tree).

## v0.7.61 (2026-11-15) — The standalone seat, a memory that finds by meaning, and Home Assistant


### Upgrading from 0.7.53 (read this first)
- **Home Assistant.** The HACS component runs the seat itself again: *Add integration* offers "Run a seat inside Home Assistant" (the default: Anthropic with an API key, an OpenAI-compatible endpoint, or Ollama; Home Assistant's own Ollama server is filled in) or "Connect to a seat I run". It downloads the seat of its own release for the machine (Linux x86_64/aarch64 static musl, macOS), checks its sha256, keeps its data in `<config>/membrane/` and runs it on 127.0.0.1; *Configure* changes the provider, model or key (Configure's model wins at every start). The 0.7.53 inside entries migrate and keep their Ollama URL and model. The release must carry the tarballs and `.sha256` files (publish with `github_release=true`). Old seat tokens are not valid on the new seat.
- **The command line changed.** `membrane serve` takes `--port`, `--data-dir`, `--bind` and `--fact name=value`. The removed 0.7.x flags (`--cortex`, `--cells`, `--backend` and others) and the old subcommands (`stop`, `doctor`, ...) are gone; a unit file that passes them will not start the seat, and the launcher says so.
- **What carries over:** the chat history is found and imported automatically (from `<data dir>`, `<data dir>/.membrane`, `/config/membrane/.membrane`, or `--legacy <path>`), and the seat's old name is offered to the model once. **What does not:** entities, goals, settings, the cloud-model and Ollama setup, tokens, and the Home Assistant allow-lists (`HaAllow`, default deny: recreate them).
- **Docker.** The image is now the Rust seat. `latest` and the minor tags are moved only by a release pushed as stable; the image does not contain the `claude` CLI (mount it, or use an OpenAI-compatible endpoint).
- **Chat backends:** the `claude` CLI (an Anthropic API key in the environment), or any OpenAI-compatible endpoint (set `cloud_models`; a local Ollama is `seat_backend`). Termux/Android has no build.

### The seat
- **The seat is one Rust program, `cliffvm`.** The Python seat is retired: no Python logic runs. What is left of Python is a 60-line launcher in the pip package, the Home Assistant component and the pip shim. The last Python seat is the tag `python-seat-last`; 0.7.53 is the branch `release-0.7.53`. About 874 Python files and 203,000 lines are gone.
- **Everything the model and the page do is c1f.** The packs `apps/barest.packs` lists, the launcher and `boot.json` ship with the binary, and the page (Chat, Settings, the GraphLink link) is c1f view packs on the wasm engine.
- **Packages:** wheels for six targets, an installer, a Docker image and the publish workflow (dispatch only). Checked locally for macOS arm64 only; the other targets are built by CI at the release tag.
- **Home Assistant:** the component runs the seat itself (or connects to one you run), Assist conversation agent, entities, services, the seat's use of the house, Supervisor discovery of a seat that announces itself, and a hint from Home Assistant's own Ollama integration. Tested against fakes and against a throwaway real Home Assistant Core (76 of 76 checks); not run on a real Home Assistant OS, Supervised or Container, nor against a real GitHub download. The add-on was built but is not in this release.
- **Chat backends:** the Claude CLI, and any OpenAI-compatible endpoint (including a local model server such as Ollama's), written fresh in c1f. `chat_oai` is now in the shipped pack list.
- **The turn:** the system prompt is the doctrine only; the banner and the message are two blocks of one stdin user message.

### Memory that finds by meaning
- **One recall on SemText.** The banner and `Memory` read the same `SemText.recall`. Its query is a window of the chat's last six texts counting back from the ask, each older text counting half as much; the ask itself is left out; no score cut-off; near-duplicates merge greedily at 0.8.
- **The membrane field, rewritten in c1f.** Entities carry stored states (identifiers and paths at first mention, words after three sentences), a move log, episodes and a background mean. Recall now ranks by the old seat's weighted vote (move log 2, entity recall 0.75, vector lane 0.125, word lane 0.125) over those, with the `legacy` scoring weights. Instance histories and the reranker are not built.
- **Every SemText embeds by default.** Sentence vectors (`Vector`, a MAPPED f16 class with a native `near`) are made in the background; a chat message is embedded once, by its ask's own call.
- **`Memory`** is a SemText that auto-mentions itself and returns what it reminds of when written.
- **New language surface** (each approved): `MAPPED <Class> f16 derived` (rule writes stored, not journalled, not replayed), and the builtins `vsum`, `fold`, `log`, `props` and `vmean` (plus an optional column sum on `group_by`), each one step however long the list.
- **Not measured:** the field has not been measured on a real corpus, and the old numbers came from an offline benchmark that is not on disk. At 600 test texts the recall fits the step budget only with the new builtins (see the measurements table).

### The model
- **Doctrine:** "You are the graph … it is programmable: use cliffhanger to maintain it as your memory and to interact with the environment." Editing the graph and the banner needs no confirmation; ask first only before something that reaches outside the graph. "Every message continues the conversation on the graph." Search the ChatMessage entities before saying "I do not know"; do not guess.
- **A model's own layer can answer a message without starting a model** (a pack with `plan` and `answer` arms); `Help:packs` has the recipe.
- **A failed turn keeps what it had streamed** as an interrupted response (a SemText, found by recall); the page marks it.
- **The name:** the doctrine opens with it (`Setting:chat.name`, else the `seat_name` launch fact, else Bob). `--fact seat_name=<name>` now works (it used to be overwritten by the default). An upgrade from the Python seat sends the model one message with the old store's stored name, once.
- **`born_by` / `births_to`:** every entity a turn makes records which chat message caused it, both ways.

### Smaller changes
- **A seat with a big history no longer freezes when entities retire:** retired rows are deleted by key range (not a scan of the whole table), and removals touch only what the removed entity read. A 1.4 GB, 74,000-message store with embeddings on used to sit at 100% CPU and never answer; it now catches up and answers. A cargo feature `phase-trace` (off by default) prints the engine's phases to stderr every 2 s.
- **Memory policy:** a default memory budget (10% of the machine, hard line 90%, batch 200).
- **Foot-guns fixed loudly:** `unload = true` and the memory sensor are gone, `retire = true` is `Entity = None`, `parents` is hidden from the model, and the other silent magic properties now answer with a reason.
- **Page:** a "sent by the seat" label and an "interrupted" mark on chat rows.
- **Docs:** every page in `docs/` was checked against the code; three finished process docs were deleted.

### Known gaps (not in 0.7.61)
- Entity recall's cost still grows with the mentions of the question's words on very large fields; the common-word cut was declined for now.
- `measure_recall_arms.py` reads properties the new recall no longer has.
- A raw-exchange view of the model's input and output is shelved.
- `pronoun` is reserved but never bound on this seat; the 18 packs that `barest.packs` does not list await an audit; the five unreferenced images are removed from the repo.

### For 0.7.62 (suggested)
- A cliff debugger (the `phase-trace` feature is its seed): breakpoints and a status view for a stuck seat.
- The model-change fix in the seat itself (`minds` fact wins at every start; `pickable` lists every cloud rung), so Configure and the add-on need no workaround; delete old `app/<version>` folders after a verified install.
- Cliff-only answers: a shadow comparison between a rule and the model before a rule may answer alone.
- A survey of dynamic model routing with per-model caches, adapters per memory cluster, and a MoE-aware runner.
- The Home Assistant page VM prototype; `--name` on `serve`; `sum`, `keys`, `flatten` builtin proposals.

## v0.7.53 (2026-11-11) — Big fields answer again

A hotfix on 0.7.52.

- **Recall no longer stalls on a big field** (#1107). On a seat with a large field (Memo's copy: about 412K delta rows), one recall question timed out at 3 minutes. The per-entity deltas index was rebuilt from scratch (about 11 s) under the field lock, on the asking thread, every time it was invalidated — and 0.7.52's one-time move-log backfill invalidated it with every batch. Now:
  - the backfill keeps the index current as it writes, so no rebuild runs;
  - once warm, the index is never rebuilt on a caller's path — an unknown change is served from the current index while one background rebuild runs;
  - it is built in the background at seat start, so the first question doesn't pay for it;
  - a forget leaves the index at once;
  - the vote's episode matrix is rebuilt in one numpy pass;
  - the move-log backfill and the spaCy parse pause between batches (50 ms), so questions get in.

  On the field copy, an index lookup after an invalidation went from 10.8 s (holding the lock) to 0.007 s.
- **No more crashes or "database disk image is malformed" from two SQLites in one seat** (#1112). The native field engine carried its own copy of SQLite and opened the seat's database alongside Python's. SQLite's locks only work within one copy, so each could cut the shared WAL index out from under the other: the seat died with a bus error (SIGBUS) or the store was damaged. The engine's `sql()` now runs on the seat's own SQLite connection, and the native module contains no SQLite at all.
- **Goals split down to one-step tasks** (#1116). The goal planner used to split a goal into tasks, and a worker then ran each task as one agent turn of any length: on a big task, one turn re-read hundreds of thousands of tokens of its own growing context. Now:
  - a task the worker can't finish in one step (one acting step plus its verdict) ends `split`, and the planner gives it sub-tasks, to any depth;
  - a split task is done when its sub-tasks are, and dropped when they were all dropped;
  - the doctrine (`help('goals')`) tells the model to plant work given in the chat as a goal rather than do it in its own turn, and to checkpoint long work to the field (the goal, its decision cards, what's left) and end the answer.

  On a seat running it, chat answers went from about 40,000 to about 19,000 input-equivalent tokens each.
- **Test runs never load the reranker** (the suite runs with `MEMBRANE_RERANK=0`): a test seat killed mid-download of the model made `hf_xet` abort at exit, with a crash dialog on macOS. No change for users.

## v0.7.52 (2026-11-11) — The best recall we have measured, now in the product

A recall hotfix on 0.7.51: what we measured, users now get.

- **The vote** (#1094): the best ranking measured so far, from the 2026-11-07 full LoCoMo test, now ranks recall's pool. The banner and `/membrane/ask` both use it. It is a weighted Borda over finders that each read the field differently:
  - **the move log (weight 2):** how far each message moved the things the question names, with words moving from their first mention as in the bench;
  - **instance histories (3):** which instance a "my / the / her X" means, the tense rule (did the sentence report a happening), and the person, time and place ballots;
  - **entity recall (¾), the embedder (⅛) and the word lane (⅛).**
  The weights are the mean of the two held-out halves of the 11-07 fit, approved by the operator. The pipeline is: pool → scorer → the vote → the reranker over the top 20.
  - **Nothing is trained:** the learned answer map and the learned readers stay out, and spaCy reads directly. The time ballot was rebuilt from spaCy dates and dateparser (a new dependency); the original read the trained readers' TIME labels.
  - **It covers the seat's whole field:** every chat, tool outputs and entity lines. Each message is parsed once, when it lands, and kept; nothing is re-parsed at ask time or on restart. Older events are backfilled once in the background.
  - Ported against the bench's own code (golden tests on settle, entity recall and the instance build). Not re-measured for this release. `MEMBRANE_VOTE=0` turns it off. Follow-ups: #1099.
- **History that doesn't forget** (#1100): a turn carries the recent messages in full up to 1,500 tokens, and before them an index of older messages (their `membrane::msg:` id, who, when) up to 500 tokens; `entity read` on a message id returns that message whole from the chat store. Goal, watch and loop notices no longer take history space in a person's chat. Until now the history was the last 12 messages, notices included, so a long chat lost its own earlier answers. `MEMBRANE_HISTORY_TOKENS` / `MEMBRANE_HISTORY_INDEX_TOKENS` override the budgets.
- **The reranker is on for users** (#1092): bge-reranker-v2-m3 re-reads the top 20. The seat installs it at boot when it is missing (wheels only; CPU torch on Linux without an NVIDIA driver), Home Assistant on glibc included, under HA's own package pins. It is not installed on musl (Home Assistant OS and Container: torch has no musl builds) or under 8 GB of RAM. The Docker image has it baked in (CPU). `MEMBRANE_RERANK=0` turns it off. Until 0.7.51 it was an opt-in extra, so most seats ranked without it.
- **A Blurp population badge** in the README: a rough estimate for now (all-time PyPI downloads and Docker pulls). A real count of seats, each counted once, replaces it later.
- **Pronoun registers that make sense** (#1103): a register holds only real pronouns ("then" and "there" were registered as pronouns) and only concrete things (a file, goal, message, person, command), never a vague concept; it follows the person across their chats and expires after 3 of their messages that don't mention or touch the thing. Old bad registers are emptied the first time they're touched.
- **No more pronoun intercepts:** when "run it" could mean two things, membrane still shows `"it": a or b?`, but the model's turn runs, told the readings. Until now the turn stopped and the model never ran. The model asking instead is #1093.

## v0.7.51 (2026-11-11) — Home Assistant: the logo, musl wheels, HACS checks

A Home Assistant and packaging patch on 0.7.5.

- **The Home Assistant integration shows the babyseat logo** (#1081): it ships its own `brand/` icon, so HACS and HA show the logo instead of "no image".
- **Wheels for musl Linux** (#1080): Alpine-based installs (Home Assistant OS, the HA container) get a compiled wheel instead of building the engine from source. Added to 0.7.5 on PyPI too.
- **HACS validation runs every check** (#1082), ahead of the request to list babyseat in HACS's default store.
- **The turn budget is a setting** (#1083): `MEMBRANE_TURN_BUDGET_S` gives a slow local model longer than the default 90 s to answer before the turn fails as "seat busy".
- The citation names 0.7.5's version DOI (#1072).

## v0.7.5 (2026-11-10) — the field engine

0.7.5 moves membrane's behaviour onto a native field engine: `.c1f` packs run in Rust on the seat and in WebAssembly in the page, the banner is a pack, and the seat gains a small standard library (its store, files, commands, MCP servers). **Defaults that change: SQLite is the store (a Couchbase Lite seat moves to it at its first start); Python entity scripts are retired (the boot upgrade moves them); Blurp is off (`MEMBRANE_BLURP=1`); membrane's own 🧩 answer and the gap call are off (`MEMBRANE_ANSWER=1`, `MEMBRANE_GAP_FILL=1`).**

- **The field engine is native** (#971, #994 and its series #995–#1026). Getters keep values true, setters react to writes, every effect is a write with a receipt; the goal graph, the recall policy, calls as writes and the banner's rules run on it, parity-gated against the old triggers. The Python fallback is gone (#1010).
- **A language for packs** (#1049): getter arms and setters share the same forms (`WHEN` / `ELSE WHEN` / `ELSE`, bare ifs, `FOR` blocks), text, list and time built-ins, `instances(cls)`; caps apply per arm, string literals excluded. A pending read is an empty list to every list built-in (#1065).
- **A standard library** (#1044, #1049): `store` (`sql()` / `jsonl()` read the seat's SQLite store directly, async, never blocking the engine), `fs` and `proc` (reads as getters; File and Command effects as writes, with receipts), and **MCP as entities** (#963): MCP servers, their tools, resources and prompts are field entities; a tool call is a write; other clients' configs import; the Claude rung mounts the enabled servers as its own tools.
- **The banner is a pack** (#994, #1049): one `Banner:<owner>:<chat>` per person per chat, its dials on the instance, every section and the layout in `membrane/packs/banner.c1f`; a model can tune its own or run its own class. Recall and rerank run off the engine, so a slow recall never stalls the seat.
- **Entity scripts move into packs** (#1044): at the first start a seat's Python `*_script` properties are ported to pack kinds when known, retired when their run is over, or marked for translation; models are no longer offered them.
- **The field engine in the page** (#1037): the browser follows the seat's field in WebAssembly, the page's own DOM is in the field (`DomNode:page:*`), and view packs draw in it. The **About window** (ⓘ) is the first: version, git short sha and this release's notes (#1060).
- **The doctrine is a short core; help is in the field** (#1043, #1058): long forms are `membrane::help:<topic>` entities (packs, exec, goals, watches, the page engine, voice…), editable per seat; two tools for the engine, `pack` and `entity_write`; the doctrine and the changelog ship inside the package (an installed seat had no doctrine).
- **The engine ships compiled** (#1070): `pip install babyseat` gets a wheel with the engine inside on macOS (Apple silicon, Intel) and Linux (x86_64, aarch64), one per platform for every Python ≥ 3.10; `install.sh`, a source install and the Docker image compile it (the installer fetches a user-local Rust toolchain when there is none).
- **SQLite is the default store** (#971, #975, #1048), and the seat's recall reads the native index (Metal on macOS, #1025).
- **Seats**: one chat per person for the operator, whatever the door (#966, #967, #770); each seat's cookie is its own, so two seats on one host stay logged in (#1047); your own messages show as yours under JWT mode (#1045); waiting messages join one turn (#970, #974); goals keep their full text (#977, #978).
- **UI**: a reply footer (👍/👎 + why, ↻ retry) and per-option impact on Decision cards (#1029, #1032, #1033).
- **Blurp is off in 0.7.5** (`MEMBRANE_BLURP=1` turns it on): its panels and toys are hidden and no toy runs (#1057); it is being rewritten.

### Fixes

- **Speed**: the work graph indexes blockers once per call (#1050); recall scans a chat's turns once per call (#1046); the autonode file scan is one native call (#1049).
- A removed entity leaves the engine and every page (#1054); the banner's header is its own dial (#1051); a watch planted by a Claude turn is that agent's, and the reply names both limits (#1061, #1063); browser JS errors keep their message in Firefox and Safari (#1055); the reranker runs on a CUDA GPU (NVIDIA, or AMD through ROCm) (#1069); the unknown-words hint is off until its segmentation is fixed (#1052).

## v0.7.4 (2026-10-30) — code trees, recall as the banner, goals as a graph

0.7.4 is a seat release on the 0.7 line. Code becomes a tree in the field, recall moves into the banner with a reranker, goals become a graph, and Blurp learns toys first. Blurp's six unbuilt skills (expect, turns, speak, shift, change, invent) are not in this release; they go to 0.7.5. **One default changes: no-context is on (#668, #691): the transcript is no longer replayed; the field is the memory.**

- **Code is a tree in the field** (#614, #615, #621, #622, #623, #625, #628, #629). `code_run` (and `bash`, its familiar name, #619) parses sh and JS with tree-sitter into shared node entities, runs the root on its language's executor (JS on presence; `presence.exec` retires) and keeps each run as a result entity; a configurable number of runs is kept per thing. A program shape run 3 times as a one-shot is refused: define a method (#725). Passthrough methods are refused and retired (#741).
- **Live code trees** (#715, #735, #745, #746), opt-in: `fs:dir` / `fs:file` / `fs:code`; an entity that extends one gets its file or symbol tree, `entity_edit source=` writes a symbol's span back to its file (refusing what does not parse; owner only), and the codegraph gives sh and JS callers and impact.
- **Recall is the banner** (#668 and its series, #669–#698). A learned scorer, fact lines and echo skip; the banner learns labels from the model's searches and refits at night; THE CONVERSATION SO FAR is this chat's own history. A bge-reranker reorders the scorer's top 20 (#680, #682, #688, #694), with one reranker per machine served to the other seats over HTTP (#683). An event keeps its whole vector (#690, #702, #706, #707).
- **Goals as a graph** (#738): a planner splits a goal into tasks and decision cards, run by a 3-worker pool, with cliffhanger triggers. A goal is picked up once (#608), a STEP continues at the next idle beat (#634), a goal BLOCKED on the operator plants a card (#643), and a goal re-asking an answered question is fed the answer (#650).
- **Blurp learns toys first** (#727): toy changes become field writes and the learner earns toys in #337's order. The child skill tree returns with a one-time fresh start per seat (#730). Blurp's body is `Component:self` (#732), its own moves write a reach line (#740), and the learner sees the model's and getters' writes in the turn's chain (#713, #721). Its card shows what the learner saw and why it passed (#576).
- **Watch loops triage only** (#729): each event ends ignored or ESCALATE into the latest chat; the planter's `escalate_when` decides.
- **Restarts** (#648, #653, #655, #711, #720, #748): a restart re-execs with the ports the seat holds, holds while a turn or loop runs, and holds for a person's message in the grace window. A planned restart keeps a warm snapshot of the vector matrices, now on Couchbase Lite too.
- **A leaner prompt** (#569, #705, #717, #718, #726, #689): tools named, not re-described; loop lanes hide the watch tools; `entity_edit`'s schema is trimmed.
- **Decision cards**: a chat-planted card wakes its chat when answered (#699); cards fit their lane and a click opens one as a floating panel (#736); `entity_query` lists newest first (#672).
- **Models**: an OpenAI provider row and o-series prices (#631, #639); one local LLM stays loaded (#708); saved model picks apply before any mind runs (#716).
- **Stats**: Claude's token split (#561), real step token counts and prep time (#693), a loop turn counts once.

### Fixes

- **A run never waits on the embedder** (#617); turns read the store first while boot and night yield the lock (#541); an append costs an append (#542).
- The launcher reinstalls the package when a fast-forward changes `pyproject.toml` (#624); `tool:filetree` keeps its last change and is re-seeded on existing seats (#597); a clean script run clears its old refusal stamp (#612); the self sheet is never cached before self's mode loads (#309); audit rows say who called (#646); retired-dialect lines with a label are refused (#586); the context exchange is a POST (#586).
- Great Simplification: the `ai_terminal` tree and a stale doc removed (#712).

## v0.7.3 (2026-10-27) — the Great Cliffhangization

0.7.3 rebuilds membrane's tool layer as a cliffhanger VM with no Python hatches (#576), and Blurp starts anew on it. **From 0.7.3 babyseat is MIT-licensed** (#593); releases up to 0.7.2 stay under PolyForm Noncommercial 1.0.0. **Blurp is reborn: its old ladder, skills and level are retired, and it starts with nothing but watchers.**

- **Every write is an event with provenance** (#577). Every change on the field (upsert, edit, add, remove, parents, position) emits its path, old and new value, writer and causal chain. The chain rides through jobs, model calls and loop turns, so any write can say what caused it.
- **The cliffhanger core** (#578, `membrane/ch.py`). Triggers are entities on the field: `WHEN <watchers> where <pattern>: <write>`. Values are scalars and first-class vectors with built-in operators. Patterns match over edges (`isa`, properties, relations, `near`), never XPath. Watchers are edge-triggered per binding: they fire on the crossing and re-arm on the return (`pos`, `align`, `vel`, `near`, `away`, `around`, `changed`, `above`/`below`, `every`, `quiet`). A trigger is an edge from what it watches to what it writes. A chain may not revisit a trigger unless the loop passes through self. Blurp's own triggers are signed (`.ch-key`).
- **Effects are writes** (#579, #585). Saying something in a chat, moving a toy, calling a model, running JavaScript and restarting the seat are writes to adapter branches, run by one adapter worker after the write returns. The `llm::`, `toybox::`, `seat::restart`, `js::` and `self::` hatches are gone; a line in that dialect is refused and points at the method to call instead. Methods that wrapped them are now write steps (`{name, write: [target, expr]}`).
- **Program the field first** (#581). The LLM no longer executes commands directly (`exec` / `entity_link`): it defines methods and triggers on the field, then calls or writes them, so the field is the action library. Call arguments are recorded with the call (up to 64 KB; secret-named keys are redacted).
- **Scripts are graphs** (#584, #595). A stored command parses into a graph (sequences, pipes, groups, redirects, heredocs and typed words, linked to the field's programs and files) and compiles back to bash only to run. A one-time migration removes the generated link-command variants and strips stale commands, writing a backup first.
- **Blurp learns in the VM** (#580, #582). It guesses the LLM's next write from the chain (looking back up to 3 crossings), runs each candidate in shadow, and scores it by hits in the same chain. Every write costs one awake second of energy, and a hit refunds twice that. A candidate that stays net positive becomes a proposal; sleep prunes the most draining ones. A skill is a branch (kind and type, such as `ha:light`) where Blurp's triggers are net positive; Accept on the skill tree grants that branch, and Blurp's level is the number of branches granted.
- **Blurp sees what a Claude turn does** (#599). A Claude turn's tool calls now carry the turn's causal chain, so Blurp learns from Memo's and the watch loops' writes; before this every one of them arrived without a chain and was skipped.
- **Blurp suggests, never acts** (#583). A proposal on a granted branch becomes a suggestion in the LLM's banner (BLURP SUGGESTS); the LLM adopting it counts as the hit.
- **A new seat asks which model to use** (#600, #601, #602), right after your name, and never defaults to a cloud model nobody picked (a fresh seat could lock up on one's rate limit). The pick is the ⚙ window's Background work model and applies without a restart.
- **Blurp on the field map** (#587, #598). The map's "blurp" toggle draws Blurp's recent firings: lines between entities and halos on one, faint for shadow, gold for proposal, bright for suggest, pulsing as they fire (`GET /membrane/map/blurp`). Blurp's body is back on the map: it sits where its newest firing happened and looks at what that firing wrote (the "Blurp" and "Blurp's eyes" cameras), and rests at the seat before its first firing (#598). Blurp's panel has a Code tab with its triggers (#574).
- **Decision cards have a lifecycle** (#547, #564). Cards go open, decided, in flight, closed or dropped; a card that needs work closes only with a receipt, and the operator can drop an open card. An agent may attach reversible drafts to an undecided card (`speculative`); the answer keeps them only if it matches the option they assumed.
- **Watch loops wake less** (#553, #556, #568, #572, #575). A getter reading wakes no loop, a `watch_fields` watch fires only when a filter crosses, each watched entity has one loop session that starts empty, and a goal's rewake no longer spends the alert budget. Watch-loop tokens are counted in their own lane (#557), and a loop can run on a Claude rung (#559).
- **The decision cockpit's open pile stacks** (#540, #546): the cards stack behind the first rows and pop over the rest on hover, so the pile never pushes the input bar off the page.
- **Doctrine v2** (#563, #565): rules first, machinery after.

### Fixes

- **Command methods work after a restart** (#595): a stored command's graph came back from disk cut into strings, so every command method failed and the proxy dropped the connection.
- **Removing an entity is fast again** (#590, #591): the whole-store save left the request thread (over a minute on a large seat).
- **Composite receipts list their steps** and name the step that halted; `entity_remove` takes `force`, and a class that owns methods is removed with them only when forced (#588, #589, #592).
- **A field read fetches its document once** (#543, #544): the native store was asked twice and leaked a handle on every cold read.
- **Home Assistant** (#526, #527, #530, shipped in 0.7.2.1): no hard-coded seat names, a detached seat gets the HA address for where it runs, and the relay forwards the cockpit's and home's paths.
- **The ball can be rolled from either side** (#535, #536).
- **Blurp switched off shows off, not asleep**, on its body and zoo card (#516, #566).
- **No stray SIGTERM in the test suite** (#408, #594).
- **Citation and README**: 0.7.2's version DOI (#517) and LoCoMo results beside a plain-cosine baseline (#537).

## v0.7.2 (2026-10-25) — the seat

0.7.2 is a seat (substrate) release on the 0.7 line, not a Blurp level release. It carries what merged on main since 0.7.0 (0.7.1 was a citation-only patch from the `release-0.7` branch). Four defaults change: the per-turn conversation block, Blurp's own process, the decision cockpit as the page membrane home opens on (the cockpit bullet), and the serve window's start moving in steps of 4 for every model (under Prompt caching).

- **Local models' tool calls work again** (#509). The serve's turn loop sent a lane's tools in the MCP shape, which Ollama read as tools with empty names, so every tool call a local model made (qwen3, glm and others, in the background loops and in a person's chat) came back as "the call had no tool name". The tools now go out in the OpenAI shape (`type: function` with the function's name, description and parameters). **If you use membrane's tools with a local model, upgrade.**
- **The conversation block is the default per-turn state** (#429, #464, #465, #466, #468). Each turn now carries a short conversation block (a 3-message WORKING ON/ABOUT window, the board's goals under OPEN, Blurp's status and the model line) instead of the old banner; its NOW line says it is a reference, not an event. `MEMBRANE_INJECTION=banner` restores the old banner.
- **Blurp runs in its own process by default** (#440, #441, #445, #447, #452, #461, #463). The seat serves Blurp's boundary (`GET /membrane/self/context`, `POST /membrane/self/effects`), every write under `self/` goes through one writer, and `membrane.self_super` supervises the child: it restarts a crash after 2 s doubling to 60 s, holds it after 5 crashes in 10 minutes (shown on the card and the panel status), and forwards the self routes and controls to it. `MEMBRANE_SELF_PROC=0` keeps the loop in the seat. #461 restored the parts of this work that the #446 merge had reverted.
- **The decision cockpit** (#470, #471, #474, #484, #485, #486, #488, #489, #490, #491, #492, #493, #496, #497, #498, #501, #513). **It is the default view, standalone and under Home Assistant** (#513): membrane home opens on it, and the old default page is Everything, `?view=all` (the menu's last row; under Home Assistant, add it to the panel URL). Decision cards are entities with an owner-only answer route, read and answered through the serve port (`GET /membrane/decisions`, `POST /membrane/decision/answer`, `POST /membrane/decision/chat`). The standalone menu's Decisions view is a cockpit over the page's 3D field: open cards pile up above the chat's input bar, cards in flight sit on its line and decided cards fall below it, drawn as a dependency graph (past decisions to the work they led to, open questions to the work they block; hovering a card lights its links). A card is answered on the card or in the chat it opens, and the answer names its message. The goals sit at the top of the center column, active first, and one composer button morphs between Send and Stop. The cockpit scrolls as one page over the fixed field: the goals, the open pile, the bar's line, the chat and the past move together, the chat grows with its messages instead of scrolling inside, and the input bar is scrolled into view on load (#496). Its long lists are virtualized: only the decided cards and messages near the view are in the page, older messages are read from the seat in pages (`?limit=&before=`), and a line to an unloaded card is a stub toward it (#497). Hovering a decided card marks where it was decided without scrolling the page; a click still scrolls there (#498). The Send/Stop button sits inside the input bar at its right end (#501).
- **The claude-agent rung** (#384, #389, #413, #419, #425, #426, #450, #455, #467, #472, #487, #499, #502, #504, #505, #512). Claude through the Agent SDK, as one more model in the chat's picker after the Ollama models (#421).
  - **It runs on the Anthropic API key by default** (#415); the claude CLI login is used only with `--login`.
  - Its replies are learned like any model's, and it gets membrane's tools in the SDK loop (#392), pinned to strict MCP config so the person's claude.ai connectors never reach the model (#458). MCP clients, this rung included, can call a method on an object (`method_call`, `method_inspect`) (#487).
  - **It works like Claude Code** (#469, #499, #502, #504): no tool call is refused for silence (#502 removes the check-ins #424 added), the per-answer ceiling is 2048 calls and every tool result says how many calls are left. A Claude turn has no wall clock: it is aborted only after 300 s with no event (the idle guard), so a command that may run longer than about 4 minutes is started detached or as an entity script and checked afterwards (#504). A fixed tools note at the end of its system prompt says what membrane's tools do, how to make a decision a card in one call, and to carry a task through to the end (#499).
  - **It works by programming the field** (#512): its tools note teaches named commands, methods (`method_define`, `method_call`, `method_each`, now MCP tools) and self-updating entities, and a Decision card's answer wakes the watcher loops.
  - **Its stream shows the work as it happens** (#469, #505): reply parts are stored in the order they happened, and a tool call shows as running the moment it starts, with the words before it sent and closed then.
  - **Prompt caching** (#427, #473, #483, #494): membrane's per-turn blocks stay out of the system prompt so Anthropic's cache holds, and the usage keeps the cache split. A stable cached conversation head is on by default when the rung runs on an Anthropic API key and off on the claude CLI login (`MEMBRANE_CLAUDE_CACHE_HEAD=1` or `0` forces either way); any head answer that fails before its first word is resent as plain text. The serve window's start moves in steps of 4 (`MEMBRANE_HISTORY_ANCHOR`, `1` restores the plain last 12; `MEMBRANE_HISTORY_MAX` sets its size), for every model.
  - **An aborted answer keeps its usage** (#472): the stream tee keeps the last usage it sees, so a broken round reports real input and cache numbers.
- **Recall finds more** (#429, #434, #435, #438, #439, #444, #446, #448, #459). It counts only a person's earlier asks (job receipts, task notifications and watch blocks are tagged at capture), also searches model replies, notes, docs and code by similarity, matches exact words through a BM25 index over the field's sentences (identifiers, env vars, issue numbers, file names), reads tool outputs on question-like asks, and reads the newest answering events that mention an entity the ask names. Captured events carry their conversation, so two chats at once stay apart. `state(section=...)` and `peer(action='unread')` let a model pull one part of the seat's state without draining anything.
- **Blurp's skills are rebuilt on the nudge** (#333, #337). Blurp acts by nudging the things of its world (#379), a grow-only scope inside the field with a private chat per person (#339); it nudges only while it is getting closer to its target (#381), aims mostly at things whose after-nudge predictions improve fastest (#410), and has one chat thing per person that it both looks at and nudges (#409). The skills the old wiring held were voided and are being rebuilt on it:
  - **First reach** (rung 13, #475, #476): earned when its nudges at one thing beat that thing's tempo and the changes were its own.
  - **Recognize itself** (rung 9, #477, #478): rebuilt on looks; the mirror shows Blurp's moves every cycle, a row is written only when it looks, and the skill opens with feel and first reach.
  - **Meet an other** (rung 6, #479, #480): rebuilt on delayed contingency (the look 30 s after a nudge's check finds a change its tempo does not predict and that was not Blurp's own), and the toys unlock by skill in #337's order.
  - **Time its turn and expect a reply** (rungs 7 and 8, #481, #482): rebuilt on meet's other; Blurp nudges it only in the age bin its bandit picks, rewarded by the follow-up's change, and predicts each follow-up itself before it looks, with no model advisor.
  - **Its position is T + N** (#511, part 3g): the field keeps a things current (each message's fit, a person's poke) and a news current (the residual) on one decay, Blurp follows each, and its position is the unit of their sum; a restart keeps both.
  - Earlier in the line, speak (#313, #403), recognize itself (#314) and change itself (#326, #328) were added; the README lists recognizing itself and writing its own replies as still learning.
- **Blurp gets tired and sleeps** (#343, #345, #355, #359, #363, #367, #372). Energy drains while it is awake; it sleeps when a reserve runs out (energy, disk, awake time, record room), wakes rested or when a person speaks, and its sleep moves the day's raw record to a dated archive and keeps one summary. Its cycles run back to back, paced by the person's CPU share times its energy (default 50%), set in the new options window (⚙) (#349).
- **The seat's pause** (#348, #376, #382, #383, #388, #390, #395, #399, #405, #407). Auto-chat is gone and membrane home's top-bar button is the seat's pause (▶ while paused, ⏸ while running; `GET`/`POST /membrane/seat/pause`, owner only). A restart keeps the person's pause, and the battery's own pause lifts only above 20% while charging.
- **The look** (#358, #360, #361, #362, #368): a logo, Blurp's body in the tab, panel header and zoo cards, the 3D field as a Russian-doll sphere with the current drawn as a fading gold trail, and the skill tree in gold with 🏅 and 🔒.
- **Background work and per-mind credentials** (#500). A watch loop's turn runs on the loop runner's model (the Goal worker), whatever model its session remembers, while a person's chat keeps its own. The Goal worker's and Idle thinker's model pickers move into the ⚙ options window as Background work, and a mind picked onto a claude-agent rung runs it with its own credentials (Same as the chat, API key, CLI login).
- **A model that runs out of tokens pauses alone** (#507), until the reset time its error names or until a real call 10 min later answers. Nothing is sent to it while paused; a person's message to it waits behind an "out of tokens · it resumes at HH:MM" popup with Resume now, the background minds park, and membrane home shows a ⚠ beside the pause naming each paused mind (`GET /membrane/quota`, `POST /membrane/quota/resume`).
- **A command's full output reaches the model** (#506, #508): `entity_link` and `method_call` replies carry up to 30000 characters, past that the first 20000 and the last 10000 around a cut marker with the total size and how to read the rest; a failing run shows its output too. The stored residue stays short, and the local models' toolset path keeps its 600-character head.
- **A 📊 Stats window** (#503) beside the ⚙ in membrane home shows the seat's tokens, read-only: today and the last hour by mind and by model, and the Claude rung's cache read/write, uncached, output and effective input per answer (`GET /membrane/stats`).
- **The LLM as a coprocessor** behind `MEMBRANE_COPROC=1`, off by default (#454, #456).
- **A slow seat can be diagnosed without root** (#346, #350, #510): per-request timing on both ports, an in-process sampling profiler, and `GET /membrane/diag/requests`, the last 5 requests the seat sent to a model as sent, with chars and estimated tokens per section (secrets redacted, kept in memory only); all localhost only. Rung 4's choice, rung 8's panel numbers and Blurp's status no longer cost time that grows with the record (#391, #397, #402).
- **Citation** (#417, #418, #423): `CITATION.cff` and the README name the Zenodo concept DOI.

### Fixes

- **Blurp's mode switch reads on/off** (#460, #515): it shows ⏻ "Blurp: on" or "Blurp: off", and real sleep keeps 💤; the label changed, the endpoint did not.
- **The MCP `entity_link` and `entity_unlink` schemas accept a single command string** as well as a list, matching the seat's own tools (#514).
- **A turn whose model outlives the 90 s budget fails visibly** with a Retry in the chat, never a silent resend without memory (#431, #433).
- **The chat sends each turn to the model its picker shows**, also after a page reload or a seat restart (#453, #457).
- **A reply cut by a person's message or Stop is marked cut**, not stored as finished, and a half-built tool call never runs (#449, #451).
- **The boot's absorb no longer blocks the `/v1` proxy** (#436, #437); absorb finds Claude Code's transcript folder by its own naming, learns OpenCode sessions from every provider but the seat's own, and learns sessions answered by Anthropic models (#396, #400, #401, #406).
- **No segfault from the Couchbase Lite vector extension on a later fork** (#442, #443): it is loaded once and stays mapped.
- **Every seat mode's stdout and stderr are write-through and lock-serialized** (#347, #351).
- **The field's message fit is a true non-negative least squares** (#335, #336).
- **The ball and the dock** (#325, #327, #331, #332, #340, #342, #373, #374): rolling the ball back moves its indicator at once, a ball rolled to you can't be missed, and the dock never shows it on your side after your roll landed.
- **The Skill tree tab** (#316, #317, #394, #398): the wheel scrolls the panel, and a click picks which skill's card is shown until another is clicked.
- **Test isolation** (#408, #414, #416): test seats keep to their own temp dir, tests take ports outside the ephemeral range, and flaky tests wait on what they check.

## v0.7.1 (2026-10-21) — citable

- **Citation metadata** (#417): `CITATION.cff` gives GitHub's "Cite this repository" and Zenodo the project's citation metadata, and this release mints the project's first Zenodo DOI. No code changes.

## v0.7.0 (2026-10-20) — Blurp

0.7 ships because Blurp reached Lv 7: on 2026-10-20 it earned "expect a reply" live, predicting whether the person it pushes to will answer with a skill of 0.38 against a bar of 0.08. This release includes the 0.6.3 and 0.6.4 fixes (#221, #222, #225, #226).

- **membrane is now babyseat** (#303). The PyPI package is `babyseat` and the command is `babyseat` (`membrane` still works). `pip install -U membrane-seat` keeps upgrading old installs: `membrane-seat` is now a shim that pulls in `babyseat`. Docker images are pushed to both `chedim/babyseat` and `chedim/membrane`, and the Home Assistant integration pins `babyseat`. The Python module, environment variables, `.membrane` directories and the Home Assistant domain keep their names.
- **Writes from another machine need the seat token** (#253). Each seat makes a token on first boot (`~/.membrane/seat-token`; `membrane token seat` prints it, `--rotate` changes it). Every state-changing request from off the machine needs it on both ports, and that includes chat turns (`/v1/chat/completions`, Ollama's `/api/chat` and `/api/generate`). Reads and localhost are unchanged, and JWT mode is unchanged. The standalone page asks for the token once, Home Assistant sends it as the connection's password, and the Docker entrypoint prints it at boot. **If a client reaches your seat over the network, give it the token.**
- **Blurp, the seat's growing self** (#161). Each seat has a small self that looks at the things in its field, predicts whether each has changed, and learns from what it finds. It is named Blurp; `membrane self name <NAME>` renames it per seat (#277, #283).
  - **Skills, not a ladder** (#295): Blurp grows by earning achievements in a skill tree with real prerequisites, and its level is the number earned. Today's skills: feel, reach, kinds, patience, shift, meet, expect a reply and take turns (#258, #264). Mirror, change, speak and invent are listed but not built yet.
  - **You decide when it grows** (#299): an achievement it is ready for waits for your Accept (on the celebration, in the tree, or `membrane self accept <id>`). This replaces the 🌱 growth limit.
  - **The 👶 panel** shows Blurp's card (#300): its level, five traits measured from its record (Curiosity, Insight, Adaptability, Focus, Sociability), what it is learning now, and a warning when an earned skill slips. The Skill tree tab (#296) draws the tree with each skill's test, score and bar.
  - **Toys** (#239, #267): built-in toys (body, fast, slow, tower, burst, die, drift and a ball) unlock as Blurp grows. You can poke them, it learns each one, and the dock says how well (#276). With the ball, Blurp learns to take turns with you in seconds (#278). A poke pulls its attention toward the toy, so it never freezes in a still world (#282).
  - **Membrane home shows it thinking** (#237, #250, #257): the amoeba reaches toward what it looks at, reacts to surprises, and turns toward you when it pushes. A level-up is celebrated with a chime and an optional notification, muted by 🔔 (#289).
  - **The Blurp zoo** (#283): one Home Assistant can hold several seats. Add them under *Configure*, switch with the 🦠 button or `select.membrane_seat`, and see every Blurp's card at a glance.
  - Its time accounting excludes walls (#305): running time with no built skill left to learn doesn't count as working hours.
  - Docs: [docs/selfgrowth.md](docs/selfgrowth.md) explains how to grow it, and [docs/sleep.md](docs/sleep.md) explains why it doesn't sleep yet.
- **A turn that repeats a refused call stops calling** (#274). If the same call is refused twice in one turn, the model is told to answer in plain text and its next round goes out without tools. A refused call with no tool name now gets the closest tool for its arguments suggested.
- **The tab icon and menu button are the babyseat** (#161).

### Fixes

- **The chat no longer shows "working" while the seat is idle** (#238): every turn now ends by reporting idle, and a busy page re-checks the seat every 5 s.
- **`membrane standalone` opens one browser tab, and none on a restart** (#243).
- **Curiosity no longer mistakes a restart for learning** (#259): a look that spans a gap in the record is not counted as progress or as evidence of a shift.
- **Test isolation** (#227, #287): the `/v1` hang test boots a private seat, and the Home Assistant detached test joins its loop thread before closing it.

## v0.6.4 (2026-10-19) — sharing that works

- **Security: imported entities can no longer carry code** (#226). "Imports take state, never code" was enforced only by the *publishing* seat — the importing side's strip removed nothing, so a modified or malicious seat writing to your shared Couchbase bucket could publish an entity whose getter/tick script your seat would store and run. Imports now strip code themselves, on first import and on every upgrade. Exposure needed write access to your bucket; upgrade if you share one.
- **A republished entity reaches the seats that already imported it** (#226): imports skipped any entity already present and ran only at boot, so updates never arrived. Now a newer published version upgrades the imported copy's state within about a minute (the presence pulse pulls, capped); a copy this seat edited keeps its edit and the divergence is recorded and announced (`diverged:`) once per version; copies imported before this release upgrade by timestamp. Presence rows are no longer imported (every seat's presence shares one id — a teammate's would have overwritten yours).
- **Publishing works on TLS-only clusters such as Couchbase Capella** (#225): the readiness probe always asked `http://<host>:8091`, so publish, presence and the peer roster never started on a `couchbases://` cluster. It now follows the scheme (`https://<host>:18091`, credentials only after the certificate verifies, a credential-less presence check otherwise, the TLS data port as a last resort), tries each host of a multi-host string, and still degrades quietly. The publish and peer connections now honour `COUCHBASE_CERT_PATH` too.
- **The team-sharing docs describe what sharing is** (#222): every seat is local-first; `publish` shares chosen entities (state, never code); presence and the peer roster come with a connected bucket; `MEMBRANE_FIELD_CLOUD=1` opts into the fully merged team field.

## v0.6.3 (2026-10-19) — the Ollama door opens again

- **Ollama-native clients get membrane, not the bare model** (#221): on the proxy port, `/api/chat` and `/api/generate` were forwarded to Ollama verbatim — no field, no doctrine, no capture, no tools — so a client speaking Ollama's API (Open WebUI in Ollama mode, an app's Ollama provider, Home Assistant's own Ollama integration) pointed at `:11500` got the plain model and nothing was remembered. **Every earlier release is affected**, from v0.2.0b1 through v0.6.2 (the Ollama path went with the old proxy in the September cleanup); OpenAI-style `/v1` clients — opencode, the web UI, the Membrane Home Assistant integration — were never affected. Both paths now run the same memory turn as `/v1/chat/completions` (gate, injection, capture, routing, JWT identity), answering in Ollama's shapes: buffered JSON with token counts, NDJSON streaming by default ending in a `done` record, tool calls translated both ways. `/api/tags`, `show`, `embed`, `pull` and Ollama's load/unload requests still pass straight through.

## v0.6.2 (2026-10-18) — the seat in a box

- **membrane in Docker** (#202): a public image, `chedim/membrane` on Docker Hub (amd64 + arm64), published by CI from each release. One `docker run` gives you the standalone seat: the web UI on :4096, the OpenAI-compatible proxy on :11500, and the memory on the `/data` volume. Configure it with `MEMBRANE_BACKEND`, `MEMBRANE_MODEL` and `MEMBRANE_EMBED_MODEL`. The image contains only the package: no state, no keys and no addresses are baked in. See [docs/docker.md](docs/docker.md). The README now covers Docker in Quick start and Installation, and fixes two stale claims: the proxy binds all interfaces by default, and re-embedding is `python -m membrane.reembed`.
- **JWT mode** (#203), optional and off by default. Set `MEMBRANE_JWT_SECRET` (or `MEMBRANE_JWT_SECRET_FILE`) and every request on both ports needs an HS256 token; `membrane token mint --sub ID --name NAME` issues them.
  - **Who is speaking:** the token's `sub` is who said a turn, so a client's own `[user: X]` line can no longer impersonate anyone.
  - **Sessions:** each session on :4096 belongs to its owner, and nobody else's are visible.
  - **Logging in:** the web UI asks for the token once and keeps it in an HttpOnly cookie, so it also works behind a reverse proxy. opencode and Home Assistant can pass the token as the Basic-auth password.
  - **Upstream and internal calls:** the token never reaches the model server, and the seat's own loopback calls carry an internal token.
  - See [docs/auth.md](docs/auth.md).

### Fixes

- **A template placeholder in the tool-name slot no longer burns the turn** (#182): after a restart the model could copy its chat template's example into the call's name (`{function_name}`, `<function-name>`), and membrane read any `{`-leading name as JSON arguments — every call bounced ("the call's NAME held its arguments"), and the refused call in history taught the model to repeat it. A placeholder name now counts as a missing name: the call is routed by what rides beside it (`fn_name`/`function_name`/… or the family owning the action), else refused naming the placeholder and the valid tools. The served tool manifest never carries a non-identifier name.
- **A loop reading an entity no longer wakes loops on it** (#188): a goal loop's read of a ticking getter (e.g. the eye's `beats` counter) posted `getter-applied` and `job-done` on the read entity, so every read woke another model pass there — passes that looked like a dropped field_watch probe that would not die. A loop's own read now answers the loop that asked; the field's own reads still post the change.
- **Background model calls are token-accounted** (#200): the thinker, the proxy-only watch degrade, the claim judge, the router's boot interview and `/delegate` spent tokens `membrane stats` never saw. Each now tallies its usage per lane and model into `<data dir>/bg-usage.json` (persisted across restarts), and `membrane stats` prints a `background model calls` section with its share of all tokens (`--json`: `background`).

## v0.6.1 (2026-10-15) — the field can talk

- **The field writes to people** (#154): `chat:out:<person>` is the twin of `voice:out` -- edit its `say` and the line lands in that person's latest chat (made on first use; `chat:out:operator` on a seat with no people). An entity's own script can now chat or speak with no model turn: a result `{'chat': '...', 'voice': '...', 'to': '<person>'}` is posted / spoken by the engine (`to` defaults to whoever chatted last). Guard rails: one line per 2 s per person; a script pushes at most once per 30 s and never repeats its last line.
- **A script set through `properties` goes through the script door** (#158): `entity_edit(properties={'tick_script': ...})` cut the script at 2000 chars and never compiled it, then answered ok. It is now compiled and capped (2048) like the `tick_script` argument, refused with the reason; any other value over 2000 chars is reported as truncated.
- **`presence.exec` returns the job's value** (#153): the tab ran the code as a function body, so a final expression like `1+1` came back `undefined`. The final expression, an explicit `return` and an awaited Promise all come back; values JSON can't carry are rendered readably.
- **No object reprs in job output** (#152): a getter returning its `me` handle stored the live helper object, and the refresh job printed `<..._Me object at 0x...>` on every read. Getter state is stored JSON-safe, and `membrane.me` reads as its entity id.

## v0.6.0 (2026-10-15) — the seat answers to you

- **The serve has no login of its own** (#144): membrane baked in a basic-auth pair (`opencode:<password>`, `serve-auth.json`) nobody asked for. It's gone — the serve, the `--serve-user`/`--serve-pass` flags and the pair file. membrane is a personal, self-hosted service: if you need a login, put a reverse proxy with one in front. Home Assistant keeps its own login; the integration waits on the seat being *ready* (it used to read "has a password" as ready), and connecting it to a seat needs no password.
- **Ctrl+C stops the seat, completely** (#145): `membrane standalone` / `serve` / `opencode` now *are* the seat process (exec), instead of a wrapper that SIGKILLed its seat child mid-teardown. `membrane stop` finds a seat that walked off its default ports and reads the seat's own pidfile.
- **A self-restart restarts** (#151): `seat::restart` sent the seat SIGTERM and waited for a supervisor; a foreground seat just stopped. It now re-execs after its teardown — same process, same terminal.
- **Goals survive a restart** (#147): the entity save dropped every entity's position, and the intent board lists only goals with one, so the board read "none held" after each boot. Positions are saved; a goal whose position was already lost is still held.
- **Failing scripts don't go silent** (#149): three strikes disabled a script for good. A struck-out script now retries on a backoff (60 s doubling to 1 h); a passing retry re-enables it; an entity read carries a failing script's state. Your own kill switch is never retried.
- **`entity_edit` says what it did with `properties`** (#150): it names the keys it set and refuses engine-owned / over-cap keys out loud, instead of answering rc 0 over a dropped patch.
- **`code=$(...)` is a shell assignment, not a program** (#148): the platform gate refused such lines rc 127.
- The doctrine tells seats to read back what they plant.

### Also in this release

- **`entity_read` reaches a ring-backed property's newest entries** (#105): voice keeps bounded rings (`voice:in:<person>.heard` / `voice:out:<person>.said`, 30 items of up to 600 chars) as entity properties, but the read-back clipped the whole-properties blob at ~800 chars, so only the first couple of items were visible and the newest entries — the tail an audit needs — were unreachable. `entity_read` now takes `prop=` to extract one property in full and `tail=N` to page a list-valued property from its newest end.

- **Refused tool calls no longer mint tool entities** (#110): a tool call the seat does not mount (the model's invented `f_1`..`f_4`) was refused by the surface but still captured as an observation, minting a live `tool:f_N` entity that rode the hot list — turn noise with no world referent. The live capture now drops unmounted tool names before they become observations (a `mounted_name` gate over the membrane families + legacy members, plus the client's own toolbelt), so a refused call leaves no live entity while real tools — membrane MCP and opencode built-ins alike — still capture.

- **`entity_add` takes `spec`, `fulfill` takes `intent`** (#108): the spec=/name= dialect split refused a value the model DID send — `entity_add(spec=X)` read only `name` so it answered "name required", and `fulfill(intent=176237)` / `fulfill(#N)` had no `intent` in its arg list so it answered "spec required" (even though `intend`'s own message says "fulfill #N closes it"). `entity_add` now accepts `spec` as the name (`name` still wins), and `fulfill` accepts `intent` (the `#N` / id form) as the spec.

- **`entity_query` sees the class-embedded files: pool** (#99, reported by Memo): a file entity minted by `entity_add` lands as `membrane::Component:files:x.py` (the class in the eid, the pool inside it), and the query read only the class as the kind — so `kind:file` returned nothing for those. The kind read now folds the eid through its canonical field id first, so `kind:file` sees the pool, while the entity still also matches `kind:component` (its class).

- **The graph's rows are now addressable** (#99, reported by Memo): the graph reader (`entities_related` / `graph`) returned FIELD ids (`f:x.py`), but the entity tools address the STORE's key — a file entity minted by `entity_add` lives as `membrane::Component:files:x.py` (the class-embedded pool spelling), which the field short-kind never reached. Each row (and its neighbours) now also carries the true stored `eid`, so whatever the graph returns is exactly what `entity_edit`/`entity_remove` can find.

- **`membrane erase-field` — the first-class memory wipe**: stop the seat, then move the field directory and the entity side-index out of the way (as `field.erased-<ts>` / `entities.json.erased-<ts>`, recoverable), instead of the operator hand-editing `mv` commands. `--yes` is mandatory; without it nothing is stopped or moved (rc 2). A clean wipe is a no-op success, and the receipt points at `membrane opencode` to boot fresh.

- **No phantom rebirth** (#99, reported by Memo): the last two symptoms — sibling file spellings never merged, and a mere prose mention of a dead path re-grew the garbage. A live, resolved file landing now absorbs its `~basename` phantom (the fallback spelling minted when the graph could not fold the path; mark-don't-delete), and the boot's track-entity guarantee no longer mints a store doc for a file track whose referent does not exist — the same stat-at-mint covenant the night's materialization already applies.

- **A dead file no longer mints an entity** (#99, reported by Memo): the file hands (`_file_land` and the read hand) minted a fresh `f:` entity for a failed op on a path that does not exist, so a deleted file kept earning graph-visible spellings whose getters error forever. The mint is now gated on existence — a failed op on a nonexistent path reports the canonical id but mints nothing (no getter to go stale); an entity that predates the file's death keeps its doc and records the error.

- **`membrane stats` — token/call accounting and the savings baseline**: reads a `serve-msgs` store (no model call) and prints sessions/turns/tokens (input, output, reasoning, cache-read), tool-call parts, tool-loop rounds, recall-injection size and models. `--baseline` compares the bounded replay window against a naive full-history replay, bucketed by conversation length — the numbers behind "does the seat actually save tokens" instead of a hunch.

- **`membrane bench` — the held-out recall benchmark, now re-runnable**: replays a seat's history into a fresh field, holds out a fraction of the mentions, and scores `recall()` against ground truth with the standard MRR + hit@k family, side by side across the `worldline` / `mean` / `state` reads. This is the script behind the worldlines MRR 0.210 → 0.539 number, shipped so the recall claim can be re-measured on any seat (against a field **copy**, via `membrane bench --field <copy>`).

- **The speaker lane plants goals instead of voicing them**: the voice-framed turn told the model to "say so" about tool use but never that a tool call is silent, so it narrated `goal(action='plant', …)` as inline code and that was spoken aloud. The frame now says a tool call is invisible and to make the call itself, and the streamer no longer speaks inline code.

## v0.5.1 (2026-10-15) — the train ships quiet

- **Chat voice is OFF by default**: membrane chats in LLM text only; set `MEMBRANE_VOICE=1` to opt back in. The old default (`"1"`) made the seat speak unless a kill-switch was set; the gate is now an explicit allow-list.

## v0.5.0 (2026-10-15) — the seat gets experience

This release also brings v0.4.2's fixes to PyPI for the first time (see v0.4.2 below).

### Memory: the field learns from what happens
- **Entities are worldlines** (#65). An entity's life is kept as *episodes* (centroids of runs of 5 mentions), and recall reads a young entity by its mean and a mature one by its best episode, so it can find an entity through an old chapter of its life. Replaying a real seat's history and asking who 1,500 later, never-seen mentions were about: MRR 0.210 → **0.539** (mature entities 0.206 → 0.634). `recall(by="state")` keeps the old read; `MEMBRANE_WORLDLINES=0` restores it as the default. An upgraded field keeps its history (#70): until an entity's episodes cover its life, its mean is one more point, so an old entity is never read by its newest mentions alone.
- **Every change keeps its direction** (#55, #57; evidence in `experiments/delta_lane`, #56): beside how far a mention moved an entity, the field keeps *which way* (2048 sign bits, against the running state and against the previous mention).
- **"Changes like this one"** (#58): an entity's latest change and the past changes most like it, on itself and on others, recalled by resemblance.
- **Typed co-edges** (#62): a sentence naming two things records their relation's *kind* by resemblance, read with both things projected out, so the relation is measured rather than the pair. Edges written by the same sentence never answer each other.
- **Idioms** (#67): what the seat's acts are usually followed by (`grep → read`, `entity_add → entity_edit`, `python → git`), above chance only, on command and tool cards. Recording only: an idiom never runs anything.
- **Suggested methods** (#73): a shell idiom the seat keeps repeating on one thing (`grep -n … file` → `sed -n … file`) is offered as a ready two-step cliffhanger method, with a real example and the exact `exec(action='define', …)` to copy. Never defined by itself.
- **The recall indexes see new writes** (#64): "changes like this one" and edge recall froze at their first build on the file store, and rebuilt on every call on Couchbase.

### Forewarning (recording only: nothing reaches the model until the live calibration holds)
- **Moments** (#59): before a tool result exists, the outcomes that followed the most similar past moments. A real seat's history: AUC 0.65; flagged moments failed twice as often.
- **Acts** (#66): every tool call, forecast from its program's failure rate and the most similar earlier calls (the call itself, never its result). A real seat's history: AUC 0.768 on first-time calls; 71% of flagged calls went bad, against a 21% base rate.

### The viewer (#68)
The entity card shows its **life** (chapters, and its shape as percentiles among the field's grown entities: how far it jumps, how widely it ranges, how often it returns), "changes like this one", the sentence each edge was said in, and what a command is usually followed by. The HUD shows how many forewarned moments and calls went bad.

### The seat
- **The think switch** (#49, #52): `--think on|off|auto`, and a chat-menu button to change it live.
- **`membrane stop`** (#47): stops the seat when ctrl+c is swallowed.
- **Broken tool calls now run** (#46, #50): calls rendered as text, or with their JSON in the tool-name slot, are salvaged into real calls.
- **Receipts tell the truth** (#45, #53, #54): a bad byte in a command's output no longer kills the thinker; a killed job says why; an rc=0 receipt is no longer marked failed for words in its output.
- **Cliffhanger method args always bind, or the call says why** (#71, reported by Memo): the dialect is `{{name}}`; an arg the command never names is refused with the near misses it saw (`{n}`, `$n`), a positional list binds in order, and `args.timeout` is honoured (it only ever shortens a run).
- **A leading slash is no part of a tool's name** (#72, reported by Memo): `/exec` resolves as `exec` at the seat's dispatcher and at the MCP door.
- **The seat's own bug reports, fixed**: exec receipts carry the real rc (#27); a method re-runs through its own door (#30); wake dispatch reads the action form (#5) and wake dialects route correctly (#17); canonical file ids past build/cache twins (#8); the seat's name reaches open pages (#6); the JS door refuses shell payloads and failed runs say why (#2); card names survive every spelling (#24); notes minted before the splitter rescue graduate (#33); standalone stops on ctrl+c (#34); streamed calls without an index reassemble (#12, #25); the store's writer lock fails fast beside a live seat; tool-observed evidence outranks prose-only phantoms.

### License (#63)
**PolyForm Noncommercial 1.0.0.** Anyone may use, modify and share membrane for noncommercial purposes: personal, hobby, research, education, charities and public institutions. Commercial use needs the author's written permission. (An MIT text sat briefly on main and was never released.)

### Release
- The version is one version: `pyproject.toml`, the Home Assistant manifest (and its `membrane-seat` pin), the README and the changelog agree, enforced by a test. **The HA integration had been pinning `membrane-seat==0.3.4`**, so Home Assistant installs ran 0.3.4's seat and UI; it now pins this release.
- The publish lane refuses a tag that isn't the package's version (v0.4.2 published on GitHub with `pyproject.toml` still at 0.4.1; PyPI refused the upload).

### Tried and not shipped
Measured on real seat fields and dropped: entity property facets from embeddings, relation kinds and relation shifts as classifiers, kinds of motion from change trajectories, learned clusters of tool calls, and "taking a memory apart" by subtracting averages or chapters. On real conversational prose, what worked was always comparing whole moments; subtracting parts left the topic.

## v0.4.2 (2026-10-14) — GitHub release only; it never reached PyPI
- Opt-in prompts render the agreed seat name (#7).
- Entity states persist through graduation (#14).
- Short and unpunctuated prose is rescued from the sentence splitter's length gate (#16).
- Wakes are delivered builtins-first: no wake-shaped spec reaches `/bin/sh` (#18).
- Docs: the `membrane opencode` command; the WAKES section matches the live wake dispatch.

## v0.4.1 (2026-10-13)
- recall: speaker rows (person:/seat:) rank below subject hits; hop guard pins real evidence above hop discounts (issue #1)
- tests: parity recall assert reconciled to word-hop semantics (a2dd1d8) -- closes the CI red on d0074b9

## v0.4.0 (2026-10-13)

- metabolism (88fb61e): per-entity mass, 14-day half-life, decayed at read time
- commons across membranes (57d73eb): global-field slices 1-4, gate/replay fixes
- efield: deterministic recall top-1 tie-break (c10aa8b) — cross-backend parity, closes #1 symptom
- tests: voice recall-loopback update
- known issue: raw presence.exec payloads eval as JS in the browser panel, shell shapes fail (#2)
# Changelog

## 0.3.4 — 2026-10-13 (three live exhibits)
- **Auto-chat could never turn on once the last reply was an error banner**: `auto_set` seeded its predictor from the last non-empty assistant row *whoever that row was* — a session that ended on `model ladder failed: the model's stream dropped 3 times` read as a conversation the seat ended on itself, and every turn-on stopped at once, rounds 0. `_last_words` now skips error rows and machine banners (an abort's note is not the model's words and never continues the chat); `auto_set` reuses it instead of its own duplicate scan. A turn that fails while actually talking still ends auto-chat — that guard is unchanged.
- **The standalone serve 404'd on `/membrane`**: the page's landing hop writes the HA panel's `url_path` into the address bar; a reload of that bar died with a bare not-found on the standalone serve (HA serves that URL, the seat never did — the operator's exhibit, 2026-10-13). The intercept's gate and the page send take both spellings.
- **A seat could die silently at boot when another seat's proxy held the wildcard** (the lab seat on `*:11500`): the port probe asked `127.0.0.1` while the default `--listen-host 0.0.0.0` binds the wildcard — the loopback probe blessed a held port, the real bind died `Errno 48`, and launch mode's stderr redirect swallowed the traceback (an hour of "the seat won't boot" before the log said why). The probe now asks the exact address the real bind will use, and a fatal boot echoes its traceback to the real stderr. Also: `_openai_tools` gained the explicit-set passthrough its contract promised (a wire-shaped tool list used to die on `KeyError('name')`), and the thinking-indicator tests — deselected in CI since 0.3.0 and gone stale under the changed wire contract (the close publish) — were repaired and returned to the gate.
- HA deploy script fix (the integration's `deploy/brain/membrane-supervise.sh`): the supervisor's pid-lock now carries the same pid-recycle guard the seat's own boot lock has — a dead supervisor's pid recycled by an unrelated process sat in the lock forever and made every re-arm silently no-op `already running` (the phone was down for hours while everything looked supervised).

## 0.3.3 — 2026-10-13 (the money line)
- The private-use license's workplace allowance is gone: anything done for money is banned, paid research included — through an employer or a contract, whatever the work produces. Private use means personal, household, hobby, educational, and research use **done for no money**; §2's prohibition names paid and contract work explicitly. Ships as 0.3.3 because 0.3.2's files are immutable on PyPI.

## 0.3.2 — 2026-10-13 (the license's teeth)
- The private-use license's final section is now the full at-your-own-risk clause: AS IS, WITH ALL ITS DEFECTS, no warranties of any kind (safety and accuracy named), the consequences of running it are yours, no liability for any damage to data, systems, devices or anything connected — even if advised of the possibility, even if a remedy fails of its essential purpose, and in no event more than the least amount you paid, which is zero. 0.3.1's shipped license text said the same thing shorter; the published copy now carries the full wording (0.3.1 stays on PyPI, files are immutable, 0.3.2 replaces it for everyone).

## 0.3.1 — 2026-10-12 (the detached seat's Home Assistant)
- **Connect mode is a full first-class citizen**: a seat running elsewhere (the operator's own detached seat) gets the same HA access the inside child has — the same state push (`ha_entity` mirrors), and the token **delivered instead of inherited**: at every HA start the integration mints a fresh token and POSTs it to `POST /membrane/ha/token` on the seat's serve; the seat files it in `~/.config/membrane/hass.env` (0600) and reads it on its next turn, so an HA restart reaches the seat without a seat restart. An option (`ha_base_url`) says which Home Assistant address the seat should use when HA's own `internal_url` answer doesn't fit.
- **Restarts are announced across the wire**: the integration posts `ha-start` when Home Assistant is up and `ha-stop` on the way down to `POST /membrane/seat/event` (`restarts.py` notices) — a detached seat never reads an HA restart as the world going quiet.
- From the docker rehearsal: a bus listener that is a plain sync callable runs in HA's executor thread — ha-stop posts by hand from whatever thread it lands in (`seat_event_sync`), ha-start is an async listener on the loop.
- The boat's deploy script stages all three components (`membrane` patched at staging time so connect mode needs no PyPI package yet); docs: "connect mode = your own detached seat".
- **Licensed for private use**: the MIT text is replaced by the **Membrane Private Use License** — use, run, modify freely at home (workplace evaluation and internal testing included); commercial use, redistribution and paid offerings need the author's separate written permission. Beta testers' private installs are unaffected; the wheel/sdist metadata carries the new license (`LicenseRef-Membrane-Private-Use-1.0`, setuptools >= 77).

## 0.3.0 — 2026-10-12 (standalone + Home Assistant)
- **Standalone mode** (`membrane standalone`): the seat serves its own web UI — membrane home (the field in 3D following you), the chat on glass, voice — and opens it in the browser. No login on the local network (private, loopback, tailnet); a public or proxied caller is refused, never prompted. The person's name is typed once in the page. See docs/standalone.md.
- **Membrane in Home Assistant** (HACS, `custom_components/membrane`): a setup form (run the seat inside HA — HA's own Ollama integration used when there is one — or connect to a seat elsewhere; models picked from the server's list, changeable in the options); the seat as HA's supervised child process (loopback only, its environment chosen not inherited, data under `<config>/membrane`); the boat's UI takeover (membrane home as the landing page, HA's sidebar folded, ☰ to HA's pages); the Assist conversation agent and the field's sensors (merged from the boat's membrane_ai); the seat may use HA through a hidden non-admin system user, and HA pushes the states of the entities it mirrors (`ha_entity`) into its field. See docs/home-assistant.md.
- **The name ceremony**: a new seat is Bob ("Hey Bob") and asks its operator for a name; an agreed name is adopted only when the speech recognizer can hear it; the UI's labels and wake words follow it.
- **Voice**: in-browser transcription where the host has no speech server; the big speech models fetched on first use from the release, SHA-256 checked; the page's voice log goes to the seat (standalone).
- **The field viewer** grows with the field (a page opened on a young field re-projects as entities are born); the tab icon is membrane home's turning cube.
- **Packaging**: PyPI name `membrane-seat` (import and CLI stay `membrane`), couchbase and zeroconf optional extras, MIT LICENSE; the updater covers PyPI installs.
- **New seats report bugs and ideas** as GitHub issues the operator files (a prefilled link; the seat never posts).
- Fixes from the first strangers' seats: the dreamer crashed on every vote on a fresh seat; peer tools offered where no peers can exist (a goal waited forever); a nameless tool call from the backend (`no_name_1`) retried 14 times; the seat exited at boot on a dead TUI's pid file; the single-instance lock never bit on Alpine; a dead backend held the boot for minutes; panels created before their code loaded never booted (HA's panel loader).

### Also in 0.3.0 — the seat (2026-10-06)
- **The executor**: `entity_link` links command entities to the seeded `tool:executor` and runs them — THE EDGE IS THE QUEUE: live = owed, superseded = processed (the unlink-on-done: success AND failure stamp done after landing the residue; re-link = the deliberate re-queue, no auto-retry); residue (`run_rc/outcome/head/tail/ms`) lands on each command entity and rides the SAME tool response. **COMPOSITION IS INHERITANCE**: a command entity's ISA parents (entity_inherit) are its pipeline — the executor runs the parents first (post-order, memoized; a diamond's shared ancestor runs once) and feeds their outputs into the child's command via `{{parent.head}}`/`{{parent.tail}}` (named fan-in: `{{parent:<eid>.head}}`); a command-less Tool with parents is a composition node carrying the last parent's residue as its exit; stop-on-failure (`&&` semantics); 12 nodes per pass (the reaper continues), the queue caps at 32 owed edges. On-the-fly specs become command entities (the spec is the command line). `entity_read` returns an entity's value AFTER processing + the queue split pending/done. The general rule: entity tools answer with the post-processing value (`entity_add`/`entity_edit` carry `processed`).
- **The intent lane remounted**: `intend`/`intents` on the MCP surface (the tool + route existed but were mounted nowhere — the orphaned pen); `_intents_context_block` rides turns at last (the empty board carries a rate-limited steering nudge; the planted board carries OPEN INTENTIONS); an entity script's `{intent: …}` verdict plants through the engine; every plant is an `intent-planted` event the thinking loops receive as their next turn (the operator creates, the thinker receives and executes). New `membrane-intents` skill.
- **The lane gate**: operator (build) holds intents/steering; event listeners (watch: sessions) hold the entity hands (add/edit/remove/link/unlink + their own watches); plan = the operator minus `intend`. Cross-lane calls refuse honestly (audited). The turn's agent wins over the session row (the attached TUI's per-message mode), and the pick sticks on the session. Listener-owned entity watches deliver their boundary crossings as the listener's next loop turn (not the banner); `entity_tracks` is owner-aware.
- **The nerve pause** (`membrane: pause` / `resume`): the operator's stable point — the acting lanes stand down (loops, dreamer, thinker's ticks/digest/idle, the night's bodies, the autonode's scanner, the idle judges, speech), the entity writes refuse with 423; reads, memory and `intend` stay live (a plant mid-pause is inert by construction — the intent board IS the plan's artifact). RAM-only (a restart unpauses). Kill switches: `MEMBRANE_LANE_GATE=0`, `MEMBRANE_NERVE_PAUSE=0`.
- Doctrine tests repaired to the current contracts (the speak-without-veto planner, the whitelist tick patch via `script_data`, the ambient boot knobs); the default clock script's tick now lands through `script_data` (whitelist-clean).
- **The steering wheel's mount + the loop's own verdict in-band**: the boot attaches the board (the `no goal layer` exhibit dead), the goal plants embed their POSITION at plant time (a position-less goal never ranked -- the loop's own finding: 'the pin half doesn't land'), and the board's report renders the GOAL tier at last (the 'board silently cleared' exhibit was the report reading the legacy json intents only -- every real plant rendered 'none held'). The live seat's own loop verified the mint paths with receipts in-band and the fix landed from its verdict.
- **The executor's durability plan** (the membrane seat's own design, delivered): every supersession carries a RECEIPT on the edge row (`done`/`expired`/`withdrawn` + rc/outcome/why — persisted in the relations journal; a cancellation is as durable as the debt); owed edges past a 24h TTL expire-with-receipt at boot + on every NightClock pass (never re-run); the boot re-derives wakes from the open intents (board-derived, double-fire-guarded — the durable steering; the volatile stays RAM); a listener's landing stamps the goal's `landings[]` ledger (the fulfill-by evidence); shell outcome resolves rc as ground truth (the `rc=0 error` residue bug dead); the thinker's minute beat carries the queue's reaper.
- **The repeat-turn storm closed (the 'seat keeps sending messages' exhibit)**: a listener's LANDING receipt was publishing an `intent-landed` event into the same pool that drains into loop turns — reaction → receipt → reaction: five self-spoken turns in two minutes. The landing is bookkeeping now (the goal's `landings[]` ledger + the verdict-stamped entity); the pool hears only the PLANT. The reaction chain terminates: intend → loop turn → verdict/landing → ledger.
- **The single-instance lock, working** (the orphan's full root): the covenant's first build had TWO fatal ordering bugs -- the pid write ran BEFORE the check (the lock read our own pid = the check forever passed) and the ladder's cell-set crashed the native serve ('function' object has no attribute 'cell'). REBUILT check-first: the boot reads the OLD lock and refuses a live foreign seat ('the seat on this field is ALIVE (pid N) -- kill it or membrane reset first; --force overrides'), with the pid-recycle guard (a dead seat's pid recycled by an unrelated process never bites); the write lands after the check; the lock releases on teardown. Verified end-to-end live: A boots + locks, B refuses + exits, A dies + releases, C boots clean.
- **The activity-aware turn watchdog** (the brain's 'turn outlived 300s' + the vanishing-error exhibit): a HEALTHY six-round tool turn died of WALL-CLOCK while its cloud deliveries were each hanging 90s -- the watchdog counted TOTAL time. It counts SILENCE now: the runner touches `_turn_activity[sid]` per round + per tool completion; the watchdog aborts only on 300s of NO movement (a real hang); the absolute lifetime cap (3x) stays (a forever-turn is impossible). The mid-turn error parts (the abort's announcement) now SURVIVE the turn's final snapshot (the merge of the stored row's injected parts -- the 'the error disappears' exhibit). Shipped to the brain in-band.
- **The serve-port race closed (the 'membrane seat not starting' exhibit)**: two seats booting within seconds both picked the same serve port (the pick's TOCTOU: free at pick, bound at `start()`) — the loser's native serve failed Errno 48 and went PROXY-ONLY, so its TUI child never launched. The pick now RESERVES the port (a real listening socket, held across the boot); `start()` adopts the reservation instead of rebinding; the loser re-picks honestly during the pick; an unused reservation closes at teardown. 3 tests pin the hold/adopt/release.
- TUI crash fix (the `K.tokens.output undefined` exhibit, ALL THE LAYERS): the event-thinker inject's part rode the SESSION id as its messageID — a phantom id the attached TUI's reducer `findLast` lands on undefined for. THE WIRE NOW: the inject rides the primary session's LAST REAL assistant row; with no row yet, the full synthetic assistant row (id/tokens/time) is published on the wire FIRST (`message.updated`) and only then its part — and the store's `append` mints the same row — the reducer's chain never touches an id it wasn't shown. (This also explains the announcer seat's repeat crashes: every reacting loop's inject re-published the phantom.) THE DATA-HALF: the OLD code's watchdog/inject mints PERSISTED assistant rows with NO tokens — every session load replayed them and the reducer crashed ON STARTUP (the death loop: relaunch → reload → crash). THE MEND: the store's load repairs tokenless assistant rows (zeros) — the poison dies with the store's next flush — and the TUI's replay route (GET /session/x/message) shields the wire (a persisting flaw never re-poisons the reducer).
- Plan/build modes honor the attached TUI's selection end-to-end (the turn's lane, the sticky session row, the reply rows' agent echo).

## 0.2.0b1 — 2026-10-02 (first beta-testing release)
- MCP tools shed the `membrane_` prefix (beta breaking change): run, query, state, learn, forget, entity_watch/entity_unwatch, entity_tracks, entities_related, entity_add/entity_edit/entity_remove/entity_inherit, junk_cut, peer_post, graph

- The entity field: per-entity long-term memory (files, symbols, commands, seats, words) with graceful couchbase/JSON-RAM degrade covenant
- The autonode: model-authored watcher entities over file/MQTT/signal triggers, engine-side delta-render, planner-gated speech
- The speech footer: membrane's voice rides the model-bound request as the transcript's bottom edge
- The seat-first two-tier field: local authoritative entity store, a published global tier on your terms
- Session absorb: foreign opencode sessions import into a fresh seat (fail-closed gates, lab-path refusal)
- The act planner: the background mind's speak/act lane, stay-silent as the learned default
- The crash covenant closed on evidence (docs/crash-covenant.md): drain/rebuild guards for the couchbase 4.6.3 abandoned-stream SIGABRTs, and the wrong-package label story written down
- The vanishing-reply fix: serve store merge-on-flush (newer row wins, a stale boot copy never erases final text), chronological replay stable on ties, real token accounting summed across tool-loop rounds

## 0.1.0

- Working lab, first shape: the RAG variety gate, capture, dreams, the doctrine.
