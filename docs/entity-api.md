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
9. **Copy a model, do not invent one.** Name the precedent: Kubernetes `Job`, `Pod` and the controller's desired state, Linux `siginfo`, WebDAV, Jira's REST resources, HAR.

## Not built yet

The target; the code is not there:

- **os peer:** a Process is still started by creating it (built 2026-12-23) and stopped by the verb writes `stop`, `signal`, `stdin` (graphlink-os, `proc.rs`). The collection of running processes and the start/stop by membership are not built.
- **jira peer:** an Issue's `comment` and transition are verb writes.
- **cliffvm effects:** `File.write`, `File.move`, `File.delete`, `Store.run`, `Fetch.request`, `SqlQuery.run`, `Command.run`, and the door's list of them (`mc_w_effect`).
- **Reads:** the first read of another graph's entity still answers `pending: ... (ask again)`; it must return the owner's answer.
