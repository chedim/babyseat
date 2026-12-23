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
10. **Copy a model, do not invent one.** Name the precedent: Kubernetes `Job`, `Pod` and the controller's desired state, Linux `siginfo`, WebDAV, Jira's REST resources, HAR.

## What changes across everything

Found by reading the engine's verb list (`cliffvm:src/drivers.rs` `VERBS`, 20 verbs), the peers' writable props and the door's tools. Each row: what is a call now, and the graph it becomes.

**cliffvm: the 20 driver verbs** (a write of the verb runs an effect) leave cliffvm over time, as peers take them (`src/drivers.rs, `fetch.rs`, `http.rs`, the Command, Channel, Cron, Store and SqlQuery code). Each group goes to the peer that owns that part of the world: `File` to `graphlink-fs` (built; the verbs are removed from cliffvm and the packs write `fs::File:<path>`, docs/graph-link.md 18b), `Command` and `Channel` to `graphlink-os`, `Cron` to a timer peer, `Http`, `Request` and `Fetch` to a network peer, `SqlQuery` and `Store` to a database peer. The graph each exposes:

| Verb now | The graph instead |
|---|---|
| `File.write`, `File.move`, `File.delete` | A `File` entity's `content` property is the file; the driver writes the file to match. Delete the entity to delete the file; a move is the entity at the new path (WebDAV) |
| `Command.run`, `Command.stop` | A `Command` attached to the running commands runs; removed from it, it stops |
| `Channel.open`, `.send`, `.read`, `.close` | A `Channel` in the open channels is open; messages are entities attached to it; closing is removal |
| `Cron.arm` | A `Cron` in the armed crons is armed; removal disarms it |
| `Http.listen`, `Request.respond`, `.stream`, `.send`, `.end`, `.verify`, `.mint` | A `Listener` in the live listeners listens; a `Request`'s `response` property is the answer; stream chunks are entities attached to the response (the `Chunk` entities already are) |
| `Fetch.request`, `SqlQuery.run`, `Store.run` | A `Fetch`, `SqlQuery` or store statement attached to the in-flight list runs; its `response` or `rows` are read from it (HAR for `Fetch`) |

**graphlink-os:** `Process.spawn`/`stop`/`signal`/`stdin` become: a Process attached to the running processes starts, removal stops; a signal is a `Signal` entity attached to the process; stdin is a stream entity attached to it. `<verb>_result` props go.

**graphlink-jira:** an Issue's `comment` and transition become `Comment` and `Transition` entities attached to the issue (Jira's REST resources). `Site` `retire` becomes removal.

**graphlink-react, graphlink-selfdev:** `run`, `call`, `ask` writes (`code`, `doing`, `woke`, `lastchat`) become entities attached to the thing they act on.

**The door and the model's tools** (`door_tools.c1f`, the reactor's frame tools)
- `entity_write` of a verb prop (`File.write`, `Process.spawn`) is gone with the verbs; `entity_write` keeps writing properties and attaching/removing members. Its list of effects (`mc_w_effect`) goes.
- `run_cliff` runs code: a call. It stays only as the operator's tool, not as the model's way to act; the model acts by editing the graph.
- Every tool answers when its owner has taken the write; a peer's entity is an entity (rule 8).

**Packs and helps:** every pack that writes a verb and reads `<verb>_result` (`edit.c1f` `File.write_result`, `embed.c1f` and `llm.c1f` `request_result`) reads the entity's own props; `help/os.md`, `help/index.md`, `help/staged.md`, `docs/cliffvm.md` (the "Verb signatures" section and the effects), `docs/graph-link.md` change with each piece, in the same commit as its code.

**Order:** the mechanism first (a peer's collection of members, and reconcile on attach/remove, in cliffvm and the link); then peer by peer, each docs, then tests, then code: os, jira, then the cliffvm effects, then the door.

## Not built yet

The target; the code is not there. Built so far: the os peer starts a Process on creation (to be replaced by membership), and the door holds a write until its owner has answered (rule 8, `outbox`).

- Everything in the table above.
- **Reads:** the first read of another graph's entity still answers `pending: ... (ask again)`; it must return the owner's answer.
