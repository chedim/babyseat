# Designing an entity API

The rules for what a class, a peer or a tool may offer (operator, 2026-12-23). The model is a declared graph, as in Kubernetes: a peer EXPOSES a graph of resources; the model EDITS that graph; the peer RECONCILES the world to match. Nothing is called.

1. **A peer exposes a graph.** Its resources are entities, and its collections are entities too (the processes the os peer runs, the issues a jira site watches). What is in the graph is what the peer makes true.
2. **Creating an entity creates an entity.** It does nothing else. A Process entity that is not in the peer's collection is only a description.
3. **Membership is the operation.** Attaching an entity to a collection the peer provides is the START (a Process attached to the running processes runs). Removing it from the collection is the STOP or INTERRUPT. There are no verbs: no `spawn`, `stop`, `signal`, `comment`, `transition`, `File.write`, `Fetch.request`.
4. **Changing is writing a property.** The peer makes reality match the state written.
5. **An act is an entity of its own** (a signal, a comment, a transition): created, attached to what it acts on, with its own `delivered` and `result`.
6. **The result is on the entity.** What happened is read as props of the entity (or of the act's own entity), never as the reply of a call.
7. **History is the journal.** Every attach, detach and write is journaled and replayable after the live entity is gone (docs/cliffvm.md). A removed entity is still in the journal; `retire` of a finished thing only forgets it.
8. **Atomic, and all entities equal.** A write returns when its owner has taken it; from then on the entity exists and reads serve. No rule names a class or a namespace: an entity of another graph behaves like a local one.
9. **Ideally, cliffvm is glue between peers.** It holds the graph, runs the packs and carries the link; it would have no drivers. Every effect on the world (files, processes, network, SQL, timers, channels) is a peer's, found in that peer's graph.
10. **No default limits (operator, 2026-12-23).** The seat is a programming language: it has no limits of its own and lets a developer shoot themselves in the foot. No default cap exists anywhere (the engine, the packs, the helps, the peers): a limit exists only when the owner sets it, and unset means unlimited. A peer's size, count and time numbers are its owner's, never a default; the seat's wiring (`wizard.c1f`) sets none of its own beyond the numbers a peer cannot start without (its link's `--slots`, `--key-cap`, `--val-cap`, and the os peer's `--out-cap`, which the program requires).
11. **Copy a model, do not invent one.** Name the precedent: Kubernetes `Job`, `Pod` and the controller's desired state, Linux `siginfo`, WebDAV, Jira's REST resources, HAR.
12. **The chat's messages are a collection, and the model answers by editing it (operator, 2026-12-24).** There is no `post`, and there is no link or unlink stage. A message is the entity `membrane::Chat:main:message:<id>` (class `ChatMessage`, named by its id): created with its `text`, it does nothing else (rule 2). The chat itself is the collection (its `members`, as `os::Processes:running` has its `members`); a message joins it when the model writes `members` of the chat, the whole new list as JSON text (the ids it has plus the new one), and that write is the delivery, the data definition `Chat.members` in `chat.c1f`: the chat then makes the message's body, its time row and its place after the last message, and stamps the reply; the list without the id takes it out of the chat. A process is the same: write `argv` of a new `os::Process:<key>`, then write `members` of `os::Processes:running`; the list without it stops it. The person's own message is born by the door as before, and the chat treats it the same way. What changes is the data: `edit` is entity, property, value. What changes the structure (a getter, a setter, a class) is a different act, the staged `learn` (pack, text), which is where a new kind of collection is defined.

## What changes across everything

Found by reading the engine's verb list (`cliffvm:src/drivers.rs` `VERBS`, 20 verbs), the peers' writable props and the door's tools. Each row: what is a call now, and the graph it becomes.

**cliffvm: the driver verbs left, and where each went.** Built (operator 2026-12-23): `File.write/move/delete` to `graphlink-fs` (`fs::File:<path>`, docs/graph-link.md 18b), `Command.run/stop` and `Channel.*` to `graphlink-os` (`os::Process:<key>` attached to `os::Processes:running`; a Channel is a Process whose input is `os::Process:<key>:stdin:<n>` acts), `Cron.arm` to `graphlink-cron` (`cron::Cron:<name>` with `at`), `Fetch.request` to `graphlink-http` (`http::Fetch:<name>`, request props at creation, the response on the same entity), `SqlQuery.run` to `graphlink-sql` (`sql::Query:<name>` with `sql`, `params`, `max_rows`; one database file per peer). Docs/graph-link.md 18d. Not moved: `Http.listen`, `Request.respond`, `.stream`, `.send`, `.end`, `.verify`, `.mint` (the inbound door is the engine's own listener) and `Store.run` (the seat's own store is not ground a peer represents).

| Verb | The graph instead |
|---|---|
| `File.write`, `File.move`, `File.delete` | `fs::File:<path>`: `content` is the file; delete the entity to delete it; a move is the entity at the new path |
| `Command.run`, `Command.stop` | `os::Process:<key>` attached to `os::Processes:running.members` runs; removed from it, it stops |
| `Channel.open`, `.send`, `.read`, `.close` | a `Process` created without `stdin` and kept running; its input is `os::Process:<key>:stdin:<n>` `{text}`; what it printed is read from the Process (`output`, `errors`) once it has ended; removing it from `os::Processes:running` ends it |
| `Cron.arm` | `cron::Cron:<name>.at` is armed; `at` null or the entity deleted disarms; `fired` is read |
| `Fetch.request` | `http::Fetch:<name>` created with the request props; the response props are read from it (HAR); http and https (rustls) |
| `SqlQuery.run` | `sql::Query:<name>` created with `sql`, `params`, `max_rows`; `rows`, `rows_affected`, `status` are read from it |
| `Http.listen`, `Request.*` | not moved: a `Listener` in the live listeners, a `Request`'s `response` property, chunk entities (design) |

The seat's c1f handles over them (`Fetch:<x>.send`, `SqlQuery:<x>.send`, `Cron:<x>` in `packs/fetch.c1f`, `sql.c1f`, `cron.c1f`) keep the old receipts (`request_result`, `run_result`, `fired`) as props written when the peer's entity says it is over; they make the entity, they call nothing.

**graphlink-os:** `Process.spawn`/`stop`/`signal`/`stdin` become: a Process attached to the running processes starts, removal stops; a signal is a `Signal` entity attached to the process; stdin is a stream entity attached to it. `<verb>_result` props go.

**graphlink-jira:** an Issue's `comment` and transition become `Comment` and `Transition` entities attached to the issue (Jira's REST resources). `Site` `retire` becomes removal.

**graphlink-react, graphlink-selfdev:** `run`, `call`, `ask` writes (`code`, `doing`, `woke`, `lastchat`) become entities attached to the thing they act on.

**The door and the model's tools** (`door_tools.c1f`, the reactor's frame tools)
- `entity_write` writes properties and attaches/removes members; it holds no list of effects and waits for no receipt: it answers when the owner has taken the write (`outbox`, rule 8).
- `run_cliff` runs code: a call. It stays only as the operator's tool, not as the model's way to act; the model acts by editing the graph.

**Packs and helps:** every pack reads the entity's own props (`edit.c1f` reads `fs::File`, `embed.c1f`, `llm.c1f`, `router.c1f` and `mentions.c1f` read the receipt of a `Fetch` handle written from `http::Fetch`, `cron.c1f` reads `cron::Cron`, `sql.c1f` reads `sql::Query`); `help/os.md`, `help/c1f.md`, `help/sql.md`, `docs/cliffvm.md` and `docs/graph-link.md` say so.

**Order:** the mechanism first (a peer's collection of members, and reconcile on attach/remove, in cliffvm and the link); then peer by peer, each docs, then tests, then code: os, jira, then the cliffvm effects, then the door.

## What is built

- The os, fs, cron, http and sql peers (graphlink 0.4.0, cliffvm 0.8.0) serve the graphs above; the wizard makes `Peer:os`, `Peer:fs`, `Peer:cron`, `Peer:http` and, with the fact `sql_db`, `Peer:sql`; `scripts/dist/fetch_cliffvm.sh` puts these five and `graphlink-claude` beside the engine (`voice` and `speech` when `GRAPHLINK_PEERS` names them).
- The door holds a write until its owner has answered (rule 8, `outbox`), and a read of another graph's entity waits for its owner (a getter that reads a pending value reads null until it arrives; `pending_s` is an opt-in fact): `entity_read` no longer answers `pending ... ask again`.
- The engine's verbs for these effects are removed in cliffvm; the packs no longer depend on them.
- The door sends a write to another graph's entity to its owner as it is spelled: an id with a namespace (`<ns>::<Class>:<key>`) is used as written, and only a bare id is looked up (its `membrane::` twin), so a write to an entity its owner does not hold yet (a file, a process) is carried at once and returns when the owner answers; it never waits for the owner to say the entity exists, which an owner does not (a subscription to an id that is not there stays silent, docs/events-v2.md). This holds for `entity_write` and `entity_create`, `entity_update`, `entity_delete`.

## Acts as the four operations (design, not built; operator, 2026-12-24)

The graph is the representation of the world, and every act of the model is one of four operations on entities: **create** an entity, **attach** an entity to a collection, **delete** an entity, **edit** an entity (write a property). Every read is a property read. A name that is a verb (`signal`, `append`, `close`, `read`) is debt: the thing it asks for must be one of the four, or it is an open question below. **The peers still do what they do today until the operator approves this design;** this section changes nothing in the code.

**The verb-named acts the peers have today (names only):**
- **os:** `os::Process:<key>:signal:<n>` `{signo}` (sends the signal to the program's group) and `os::Process:<key>:stdin:<n>` `{text}` (feeds a line); each says `delivered` and `result` on itself.
- **fs:** `fs::File:<path>:append:<n>` `{text}` (adds the text to the end of the file).
- **cron, http, sql, jira:** none.

**os, each capability as one of the four:**

| Capability | The model does | The peer, on seeing it |
|---|---|---|
| start a program | **create** `os::Process:<key>` (its props), then **attach** the key to `os::Processes:running.members` | starts it (built) |
| kill a program | **detach** the key from `os::Processes:running.members` (an edit of the collection) | SIGKILLs its group, the Process stays readable (built) |
| change a limit (timeout) | **edit** `timeout_s` of the Process | the peer's clock uses the new value (today only before the start: a running program's `timeout_s` is not edited) |
| feed input | **create** an input entity under the Process (today `Process:<key>:stdin:<n>` with `text`): the entity IS the input, no verb in it | writes its text to the program's input; what happened is read on the same entity (`delivered`, `result`: reads, built) |
| close the input | **delete** the input stream: the Process's stdin as an entity (`Process:<key>:stdin`, which the inputs above are attached to) that exists while the input is open | the program sees end of input; not built: today input is closed at creation (`stdin` given) or never |
| read output as it comes | **nothing**: a read of `output` and `errors` | publishes them as they grow, bounded by the owner's cap; today they are withheld while the program runs (it publishes `wait_s` instead) |
| end it politely (SIGTERM, then it leaves by itself) | open question (below) | |
| any other signal (SIGHUP, SIGUSR1, SIGSTOP/SIGCONT) | open question (below) | |

**fs:** `append` is **edit** `content` of the File to the whole new text, or **create** a chunk entity attached to the File (`File:<path>:chunk:<n>` `{text}`); the second is what `append` already is, with a noun for a name. Which one is the operator's.

**Open questions (a capability the four operations do not express without a mechanism the operator has not approved):**
1. **A polite signal against a kill.** Detaching is the one stop and it is SIGKILL. A second collection (`os::Processes:stopping`, attach = ask it to end, the program leaves `running` when it exits) is expressible, but it is a mechanism of its own.
2. **Arbitrary signals.** Nothing in create/attach/delete/edit says "SIGHUP"; either the peer does not offer them, or a Process property (`signal`, an edit) does, which is a verb field.
3. **Incremental reads while running.** The seat reads `pending` for what a running program has not produced; publishing a growing `output` is a republish per change (churn on the link), a cost to measure before it is chosen.

## Not built yet

- A peer that restarts forgets its in-flight state (a cron peer its armed timers, the http peer its requests); the seat does not yet plan or send again on the link coming back.
- `Http.listen` and the `Request` verbs (the inbound door), `Store.run`.
