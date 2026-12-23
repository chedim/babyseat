# Designing an entity API

The rules for what a class, a peer or a tool may offer. They come from the operator's decisions (2026-12-23); the model is REST: resources whose state is the interface, not remote calls.

1. **Entities, not calls.** There are no verbs (`spawn`, `stop`, `signal`, `comment`, `transition`, `File.write`, `Fetch.request`). A thing is made, read, changed or forgotten as an entity.
2. **Creating an entity starts the thing.** The entity's props are the arguments (`os::Process:<key>` with `{id, argv, ...}` runs the program). There is no separate "start".
3. **Changing is writing a property.** The owner makes reality match the state written.
4. **An act on a thing is an entity of its own**, a child of the thing (`os::Process:<key>:signal:<n>` with `{signo}`), with its own `delivered` and `result`. Its life is bound to its parent (the colon path, docs/cliffvm.md).
5. **Stopping is not deleting.** A stop is a signal entity; the thing stays, with `status`, `rc` and `output`. Deleting means FORGET: the cleanup of a finished thing (`retire`).
6. **History is the journal.** Every creation and write is journaled and replayable after the live entity is gone (docs/cliffvm.md); a design never needs a delete or a `<verb>_result` to keep a record.
7. **The result is on the entity.** What happened is read as props of the same entity (or of the act's own entity), not as a reply to a call.
8. **Atomic, and all entities equal.** A write or a creation returns when its owner has taken it, and from then on the entity exists and reads serve. No rule names a class or a namespace: an entity of another graph (`os::`, `jira::`) behaves like a local one.
9. **Copy a model, do not invent one.** A class or shape has a precedent: Kubernetes `Job`, `Pod` and `Eviction` (a subresource created to ask), Linux `siginfo`, WebDAV (`PUT`, `MOVE`, `DELETE`), Jira's REST resources (`/issue/{id}/comment`, `/transitions`), HAR. Name the precedent in the class's doc.

## Not built yet

Written down as the target; the code is not there:

- **os peer:** `stop`, `signal` and `stdin` are still verb writes on `Process` (graphlink-os, `proc.rs`). Creating `Process` as the spawn is built.
- **jira peer:** an Issue's `comment` and transition are verb writes.
- **cliffvm effects:** `File.write`, `File.move`, `File.delete`, `Store.run`, `Fetch.request`, `SqlQuery.run`, `Command.run`, and the door's list of them (`mc_w_effect`).
- **Reads:** the first read of another graph's entity still answers `pending: ... (ask again)`; it must return the owner's answer.
