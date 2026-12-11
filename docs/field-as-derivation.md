# The field is a derivation, not a store

Status: **built** — the engine landed in `cliffvm` 0.5.8 (merged to `main` via PR #59, over graphlink 0.1.29). This page is the spec for the redefinition of the engine
(`cliffvm`): the field stops being a table of stored entities and becomes a **live, reactive projection** of its *definitions*
(packs) and the **real objects** the seat reaches (files, folders, processes, databases). (The `chat-rekey` branch it superseded is gone.)

Goal, in the operator's words: a **cheaper Memo** — spend model tokens to *author* memory (getters/setters), and let the
engine *compute* it for free; keep the model's per-turn surface terse; run a cheaper model because the memory does the work.

## The invariant

- **Definitions are packs.** A pack (a `.c1f` file) declares classes, getters and setters — the graph's structure and its
  behaviour. Packs are the only **persisted entities**.
- **Data are real objects.** Files, folders, processes and databases are the data; a **source** exposes each as entities with
  a change feed. The field does not copy them — it projects them.
- **The field is a projection.** Every property value is **computed** (a getter); the value cache is **memoization only**.
  Nothing per-entity is persisted.
- **Transient values are ephemeral.** A peer's status, a `delivered` mark, an in-flight receipt live **in memory only**;
  a restart loses them (the reactor re-answers; a receipt is re-asked).
- **Entities exist by declaration or discovery.** A pack declares a class; a source surfaces an object. There is no stored row.

## The closure rule (the graph is closed under dependency)

c1f reads are statically visible (that is how getter ordering is already computed — `cliffvm:src/infer.rs`, `plan.rs`), so the
engine can keep the set of loaded getters/setters **closed under dependency**, in both directions, and let the **model** resolve
violations. The engine never silently destroys.

- **Add.** A getter/setter enters the graph only if **every statically-referenced definition already exists** (builtins and
  host functions are exempt). Otherwise the ask is **parked**, the engine reports the **missing names**, and the ask **auto-runs
  when the definitions land** (the model writes them as packs). Parked asks are ephemeral. The **write side** is the twin: a
  setter writing `this.<prop>` needs a **home** (a getter or a setter that defines `<prop>`) — with none the pack is parked and
  the missing homes are named (`cliffvm:src/fields.rs` `pack_undefined_reads`/`pack_undefined_writes`). The engine's own packs
  (`register_boot_pack`: the dist files, and the built-in `translate::GOALGRAPH_CH`) are exempt, so the shipped seat boots.
- **Remove.** A definition leaves the graph only if **nothing references it**. Otherwise the operation is **refused** and the
  engine reports the **full transitive dependent set**; the model either removes the references or aborts. **No cascade.**
- **Scope:** definitions only — getters, setters, packs. Entity retirement keeps its own ownership (`colon` path) and `$ref`
  semantics, unchanged.
- **Redefinition** is a remove followed by an add: it passes both checks.

### Dynamic reads and writes

A dynamically-computed target (`${x}['n']`, `prop(e, name)`, a computed write target) cannot be checked statically. At
**runtime**, if the name is **undefined**, the engine **aborts the uncommitted round and reports** — no partial effect lands,
because c1f collects writes and commits them at the round's end. A write under this model is unambiguously a **setter
invocation** (there are no stored data properties), so reads and writes share one rule.

### The inbox (how a peer is handed work)

A peer that does work (the reactor, the mind) is handed it by **the graph appending to the peer's own node**: a setter (or a
clifflet) writes `<peer-ns>::Unprocessed.add = value`; the write is **foreign**, so the engine's forward path carries it to the
peer (`cliffvm:src/fields.rs` `forward`), which accumulates the values in Rust and **drains the batch on its own cadence** into
one call. Nothing of the batch is a getter: the peer owns the state. This is the flat chat's loop — a person's message appends,
the mind drains, and its answer is its program's **value** -- the seat's runner (`membrane/packs/door_tools.c1f`, `cliff-peer-speak`) constructs the real entity (`ChatMessage`) from that value in the same round, so the model never computes an id (docs/messenger.md).

## Sources
A **source** is a driver that exposes a real-object type as entities **in a namespace it owns** and publishes a **change feed**:
an external change marks the projection's dependents dirty exactly like an internal write. The first source is the
**filesystem** (files and folders); later a process source and a database source.

**Peers are sources.** A graph-linked seat exposes its **real objects** as entities over the link; there is **no shared stored
graph** — "shared graph" becomes "a peer is a source of real objects."

## Signals (the reactive channel)

The engine keeps a **signal log**: an entry `{seq, eid, cls, prop, value, by}` each time an **uncovered getter** — a declared getter
no other getter and no setter reads — reevaluates to a new value (`cliffvm:src/fields.rs`, `uncovered` + `sink_log`). These are the
**unconsumed derivations**: a value the model computed that nothing handles. `by` is the **cause** (the round-origin writer), so a
reader can ignore the signals its own writes caused.

The channel is in the **graph link** (`github.com/chedim/graphlink`, `docs/frames.md`), not field entities: a peer subscribes with
`signals` (from the last `seq` it acked), the owner pushes one `signal` op per change, the peer consumes and `ack`s. It is
**one-shot** (an acked signal is dropped) and **at-least-once per subscribed client** (un-acked signals are re-sent). A mind
subscribes to wake on the derivations it left unhandled, instead of on every raw change of the feed. The reactor
(`graphlink-react`) subscribes; a **non-own** signal (its `by` not the mind's own label) wakes it like a graph change.

## Hot primitives (engine-shipped)

To keep model-authored recall cheap, the engine ships a small set of **inferred, built-on-ask, incrementally maintained**
access primitives (the pattern `referencing`/`ref_ix` already uses — `cliffvm:src/vm.rs`):

`instances(cls)`, `referencing(e, prop)`, **`ordered(cls, prop, dir, range|limit)`** (range/limit pushdown),
**`by_value(cls, prop, value)`**, **`count_by`/`sum_by`**, `changes(since)`, vectors/recall.

No declarations: a primitive is built when a getter first asks, kept current on write, and persisted only if the model wants.
Everything the engine does not ship, the model defines through the **add** rule.

## Storage

- **Packs** — a **file per pack** (`membrane/packs/<name>.c1f`), the same shape the shipped packs have; a model-written pack is
  a `Pack` entity whose `text` persists to its file. (Apps stay **directories**, `membrane/apps/<name>.c1f/` — packs are files,
  apps are dirs.)
- **Chat** — **one append-only file**, with an **in-memory index** built at boot; edits and marks (`delivered`) are appended
  events folded into the index. Crash-safety is ours (an fsync policy). This is the chat's natural shape (a log) and keeps the
  stack SQLite-free.
- **Everything else** — real objects, discovered by sources and exposed as entities.

## What goes, what arrives, what stays

- **Removed.** Stored properties; `c_field`'s property persistence; the `writers`/`updated`/`born_by` rows;
  `load_stored_entities` (`cliffvm:src/cli.rs`); the property journal (`c_journal` `Line::Write`); `sql()` and its (≈45) pack
  sites; the persistence storage modes; the warm-boot / lazy-row load.
- **Added.** Sources + change feed; the closure/request machinery; park-and-auto-run; the hot primitives; the in-memory value
  cache with eviction.
- **Unchanged.** Getters/setters, rounds, early cutoff, the dependency graph; classes and `parents`; `$ref` and colon-path
  ownership; the class and reverse-ref indices; vectors/recall; the step budget; reasoned nulls; packs; the effect drivers
  (`Command`, `File`, `Fetch`, `Cron`, `Http`).

## Engine change map (`cliffvm`)

| file | change |
|---|---|
| `vm.rs` | properties become computed; drop the persisted-property fields; `updated`/`born_by` become in-memory; keep `inst_cache`/`ref_ix`/vectors |
| `fields.rs` | storage modes collapse to *virtual vs derived + cache*; the closure check hooks pack load; retire/ownership unchanged |
| `expr.rs`, `infer.rs` | reverse-dependents derived from the read graph; park/refuse machinery; drop `sql`; add the hot primitives |
| `host.rs` | remove property persistence, `load_stored_entities`, the property journal; boot = load packs + discover sources + recompute; retire the field SQLite store |
| `cli.rs` | boot without stored entities; source discovery; pack-file loading |
| `sqldrv.rs` | kept only as an external-object source (not the field store) |
| packs | rewrite the `sql()` sites onto primitives / file-backed getters |

## Build: one phase, TDD, a fresh Memo

One phase, no data migration: **discard the existing `seat-memo` store** and rebuild the seat from the new packs and real
objects. Each slice is **red → green** before the next.

1. Property persistence deleted; `sql()`-free specs; assert nothing per-entity persists.
2. Closure: add (park + auto-run, missing list); remove (refuse + transitive set); dynamic read/write round-abort; no cascade.
3. Filesystem source + change feed; an external change dirties dependents.
4. Hot primitives (incremental, pushdown, budget-aware).
5. Chat on the append-only log; the reactor and peers on sources.
6. Boot recomputes the projection from packs + sources; `MAPPED`/warm-boot removed.
7. Docs: `docs/cliffvm.md`, `docs/c1f-stdlib.md`, `docs/porting-brief.md` (rule 3 changes: the store goes), and the model's
   help topics.

## Dropped

The `chat-rekey` branch and its tests are dropped: without stored message keys, the reactor writes a **real** message and the
chat is ordered by the object's own time, not by a key that encodes it.
