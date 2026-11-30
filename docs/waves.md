# Wavelink: getters as a wave, setters as transactions (DESIGN, not built; #1143)

Status: **design from the operator's 2026-11-15 conversation. Nothing here is built except step 2 of the build order (section 5d: the serial engine can record what each setter reads and writes; section 5e: getters evaluated ahead on threads, equal to the serial engine and measured not to pay; cliffvm branch `reconcile`, uncommitted, 2026-11-30).** Every number, new builtin and new native piece below is a DECISION for the operator.
What the engine does today is in [cliffhanger-fields.md](cliffhanger-fields.md) (rules 2 to 9 of section 2); this page says what could change and why it is written down: so that a later parallel engine
and [graph-link.md](graph-link.md) are built to fit each other.

**Wavelink** (the operator's name, 2026-11-16) is the algorithm the threads of ONE VM would use: level-by-level getter waves, setter frontiers merged in the serial order, a conflict check, losers bumped to the next frontier (sections 2 to 4). It runs on shared memory and gives exactly the serial engine's result. Between VMs the protocol is GraphLink ([graph-link.md](graph-link.md)):

| Scale | Mechanism | Consistency | State |
|---|---|---|---|
| inside one VM (threads) | wavelink | exact: equal to the serial engine | shared memory, no copies |
| between VMs (processes, devices, machines, or threads kept isolated on purpose) | GraphLink | eventual: a foreign read is `pending` first | replicas copied over frames |

There is no third layer: threads of one process need no messages. A thread that must stay isolated is a GraphLink peer over the in-memory pipe.

## 1. What is true today (from cliffhanger-fields.md)

- The engine is ONE thread. Drivers run on their own threads and hand results back as outside writes in a later round.
- Each outside write starts one round. In a round every downstream getter recalculates at most once, in dependency order; the edge that closes a cycle reads the previous value (rule 8).
- A write whose value is unchanged fires nothing: early cutoff stops the wave (rule 5).
- Setters run in added order; `set` setters before the store, `on` setters after it (rules 6 and 7). A setter chain that returns to a field already written in the chain is refused (rule 8).
- A getter writes only its own cell and cannot call a setter. An effect is a write of a verb property on a driver entity; its result comes back as a receipt write.

## 2. The picture

A write changes one cell. The cells that read it are the next level and are recomputed together, then the cells that read those, level by level up the dependency graph: a **wave**.
- It dies where nothing changes (early cutoff), so most waves are small.
- It touches only cells reached along the recorded read edges.
- Cells in one level do not depend on each other, so a level can run in parallel. Setters start new waves, so a round is a cascade: setters, a getter wave, the setters that wave triggered, another wave, until nothing is left.

## 3. Getters are views, setters are transactions

- A **getter** is a rule triggered by a change in a cell it read. It writes only its own cell. Evaluating a level in parallel cannot change what another getter of that level reads, so a level needs no conflict check.
- A **setter** is a rule triggered by a write to a named cell. It reads a settled state and produces a set of writes, effects included, that commit **together or not at all**: a transaction.
- Neither is called. There is no call stack and no return value; the program is a graph of rules that fire when something they depend on changes. A getter is the restricted case: one cell written. Only setters can lose a conflict.
- A cascade is a chain of transactions, not one big one. Nothing makes the whole chain atomic; an atomic cascade would be a new feature.
- The journal is the write-ahead log and replay is recovery. `born_by` is the provenance of a row: which transaction made it.

## 4. The setter frontier (design)

1. The setters triggered by a step form a **frontier**. They run in parallel, each against the state settled at the start of the step, and each records what it read and what it wants to write.
2. In the fixed serial order of today (level, entity, setter index) the frontier is checked: a setter **loses** when an earlier, committed setter's writes, or the getters those writes would dirty, are in its reads. The check follows the recorded read edges one step, so it is a lookup and not a recomputation.
3. A loser's writes are dropped, effects included, and it is bumped to the **next frontier**. It re-runs from the start for the same trigger, with its `WHEN` checked again on the settled values; it may now do nothing. It goes first in that frontier, ahead of newly triggered setters.
4. The winners' writes are applied, the getter wave runs, then the next frontier.

Properties: the first setter in the order never loses, so there is progress and no starvation. Two setters that dirty the same getter without reading it do not conflict; the getter is recomputed once after both. A setter triggered twice in a frontier runs once.
The result must equal the serial engine's, and that is a test: run both engines on the same journals and require identical state.

**Effects need no rule of their own.** An effect is a write on a driver entity, part of the setter's write set. A bumped setter loses it with the rest, so nothing starts; the host starts the real work when the writes commit. The receipt and chunks come back as ordinary writes through the same rules. Replay uses recorded receipts, so a run that never committed leaves nothing in the journal.

## 5. What would stay serial, and what is not checked

- **Off-engine reads.** `sql(...)`, `recall` and `rerank` register a request when evaluated and read `None` until rows land. Parallel evaluation needs that table to be thread-safe, or those getters stay on the serial path.
- **The clock.** A getter that reads the time reads the round's one timestamp, so parallel workers must share it.
- **Hot cells:** setters writing one cell (a counter, the banner) always conflict.
- **Not checked:** (read in the code on 2026-11-30, section 5c: the serial engine interleaves, and the frontier has to reproduce that).
- **Pipelining** (the next wave trailing the first by a level, with a few versions per cell) is a later optimisation. The first version is one wave at a time, parallel inside a level.

## 5b. Wavelink across processes: a leader and workers (a later shape, not built)

Two owners of one namespace are not possible (ownership is one VM per namespace). What is possible is one OWNER and workers: the leader owns the namespace, applies every write and keeps the serial order and the journal; a worker holds replicas of what it reads (its demand-driven subscriptions) and evaluates a frontier's rules against the settled state, returning each rule's read set and proposed writes; the leader merges them in the fixed order, runs the conflict check, drops and bumps the losers and applies the winners. The result still equals the serial engine's. A worker never starts an effect: only the leader commits. It costs a round trip per frontier and replicas to keep current, so it pays across processes or machines, not between threads of one process, where shared memory is cheaper. It needs a task op and a result op in the frame spec (the `wr` and `res` of docs/frames.md are forwarded writes, a different thing): a protocol decision for the operator.

## 5c. What the serial engine does today, read from the code (2026-11-30, `cliffvm:src/fields.rs`; nothing here is built or changed)

This is the order the frontier of section 4 must reproduce. The functions are `react`, `run`, `step`, `emit_as`, `emit_getter`, `compute`, `mark_key_with`.

1. **One queue, then one getter.** `run` loops: while the FIFO `work` queue holds a write, `step` it; only when it is empty, take the FIRST key of the global `dirty` set (a `BTreeSet` ordered by (getter level, entity id, getter index)), compute that ONE getter, and if its value changed write it (the write joins `work`); go back to the queue. So the setters a getter's value triggers run, and their whole cascade drains, BEFORE the next dirty getter is computed.
2. **A write is stored at once, its consequences later.** `emit_as` drops an equal value (early cutoff), refuses a second write of the same (entity, property) in one round (the loop rule; driver verbs are exempt), applies the value to `core` now (`core.hear`), and queues the write. `step` then marks the readers dirty (`mark_key_with`: `deps` gives the getters), starts a driver effect (`driver_effect`, in queue order), and runs the setters. A setter therefore sees the getters as they were BEFORE its write: they are only dirty. The one exception is an entity a write has just loaded from the store (`compute_dirty_of`: its getters are computed first).
3. **Setters.** The matching setters run in the order they were added; each picks its first true `WHEN` branch and runs its statements in order. Each statement's write is stored at once, so the next statement sees it; its consequences (other setters, dirty getters) wait in the queue. **A setter is not atomic today:** an error in the middle leaves the writes made before it and records a `refused` receipt (Memo, 2026-11-29: `oai-next` wrote some tool rows, then hit its step budget; the rows stayed and the next round was never made).
4. **The order is not level by level.** A setter fired by a level-L getter can dirty a getter of a lower level; the `BTreeSet` takes it BEFORE the rest of level L. And a getter computed after a sibling's setter chain reads what that chain wrote. So "a level can run in parallel and needs no conflict check" (section 3) holds for the getters' own computation, but equality with the serial engine needs the check for getters too: a getter must lose to an earlier same-level getter's setter chain when it read something that chain wrote.
5. **What is recorded.** Getters record their reads (`reads`: (entity, getter) to the cells it read; `deps` the other way); setters record NOTHING, so the setter read set of section 4 is new work in `run_writes` and the expression evaluator.
6. **State a parallel engine must make safe or keep serial:** `core.docs` (the entities), `dirty`, `deps`/`reads`, `visited`/`claimed`/`flips` (the loop rule), the write counter `seq` and the `out` feed (the journal), `late` and `deferred` (writes made during a compute and results settled at the end of the round), and the memory policy's `sleeping`/`woken`/`loaded`. The off-engine reads of section 5 (`sql`, `recall`) register a request in `core` while a getter runs.
7. **Where the evaluation time is today** (`Stats:eval` on Memo, 2026-11-29, a 231 s window of the churn the memory policy caused): `Word.edge_rows` 35 s, `SemText.field_rows` 25 s, `ChatMessage.oc_fin_parts` 14 s, `SemText.r_edge` 6 s, `SemText.ctx_vecs` 3 s: all getters, about 3,200 to 4,700 independent per-entity instances each. That is the shape a parallel level helps; setters were a small part.

## 5d. Built: the serial engine records what each setter read and wrote (step 2 of the build order; 2026-11-30)

`Fields::record_setters` (off by default; `Host::set_record_setters(bool)`). When it is on, `step` opens a window around every setter run (its `WHEN` branch choice and its statements) and keeps one `SetterRecord` per run: the entity and the property that triggered it, the setter's name and pack, the sequence number of the triggering write, whether a branch held (`ran`), the **reads** and the **writes**. `Host::take_setter_records()` hands over the records made so far, in the order the setters ran.
- **Reads** are what the evaluator's plain world (`View` in `vm.rs`) was asked while the window was open: an attribute (`Core::rec_read`), the references to an entity, a class test (read as the entity's `parents`), `meta`, and `instances(<class>)` (read as the class). A getter evaluated lazily inside the setter counts too. Off-engine reads (`sql`, `fs`) are not recorded: a setter cannot read them.
- **Writes** are every value the setter stored (`emit_as`, which a retire and a constructor's properties also use) and every birth, written as (entity, `#born`).
- **Cost off:** one flag test per read. **Effect on results:** none; `tests/setter_record_1143.rs` runs one scenario with recording on and off and requires the same state and the same journal (the `ts` of a line is the wall clock and is left out).
- **Getter records** (`GetterRecord`, `Host::take_getter_records()`, the same switch): one per getter compute, with its level, how many dirty getters of that level there were when it was taken, its time, whether the value changed, and an `order` counter shared with the setter records (and `round`, `phase`, `depth` on the setter records: a frontier is the setters of one (round, phase, depth)).
- **A seat writes them out:** the boot fact `record_setters_file=<path>` switches recording on and appends one JSON line per record. The analysis is a script (not in the repo): frontiers by size, would-be losers by the rule of section 4, getter batches (same level, no setter between) and the ideal time on P cores.
- **Not built:** the conflict check (section 4) and threads. The records are what a check would read.

### What the records showed (2026-11-29, two workloads; the numbers are dated data, not a promise)

1. **A chat turn on the shipped packs** (a fake model, 8 rounds of 4 tool calls): 836 setter runs in 726 frontiers; **87% of the frontiers hold one setter**, the largest holds 6, no setter would lose (a lower bound: the check follows direct reads only). The whole turn's getter time is 0.11 s. Setters in a turn are a nearly sequential chain.
2. **The first 75 s of a seat booted on Memo's store** (100% of a core): 77 setter runs (26 frontiers, one would lose: `launcher-minds` writes `Boot:seat.minds`, `router-minds` reads it) and **268,582 getter computes, 28.6 s**. 96% of the getter time is in batches of two or more (same level, no setter between), the largest batch 19,746 computes. But the **ideal speedup is 1.5x on 2 cores, 1.7x on 8 and 1.7x on 64**: the time is skewed. One compute (`Word.edge_rows` of `Word:lemma:the`) is 3.2 s, 11% of all getter time; 23 computes of 100 ms or more hold 33%. By getter: `Word.edge_rows` 9.3 s, `SemText.field_rows` 7.2 s, `ChatMessage.oc_fin_parts` 4.0 s, `SemText.r_edge` 1.3 s, `SemText.ctx_vecs` 1.2 s.
3. **Why `edge_rows` of a common word is slow:** `mentions.c1f` builds one JSON row per sentence that mentions the entity, again whenever that list changes, so for a word said in thousands of sentences each new sentence costs a rebuild linear in the count (quadratic while a store loads). The pack's own comment flags "whether very common entities should be skipped by a cut" for the operator; its weight is `1 / count`, so a very common word adds almost nothing to a score.
4. **What this says about the design:** parallel setters are not where the time is; parallel getters can give about 1.7x on this workload at most, until the few hub getters are made cheaper; making `edge_rows` incremental or cut is a larger and simpler gain than threads.

## 5e. Built, and measured not to pay: getters evaluated ahead on threads (2026-11-30; cliffvm branch `reconcile`, uncommitted; OFF by default)

**What it is.** With the boot fact `getter_threads` > 1 (and `getter_prefetch_min_us`, default 1000), when the engine takes a dirty getter it also evaluates the getters behind it on that many threads, against the state of the moment, and keeps each evaluation with the mutation counter (`Core::version`) and the cells it read. The loop still takes the getters in the serial order (`BTreeSet` of level, entity, getter); when it reaches one that has a kept evaluation it uses it if `Fields::spec_valid` says nothing it depends on changed since, else it evaluates as before. The order and every commit stay serial (`commit_eval`, the one place a getter's result enters the engine, now shared by both paths), so the result is the serial engine's by construction and by test.
- **Validity.** Every mutation of the entities bumps `Core::version`; a getter's own commit is counted, any other bump (a setter, a load, a removal) drops every kept evaluation. A cell a commit wrote (including the `failed` and `parents` it may write, and the getter's own cell even when its value did not change: a null's reason) drops an evaluation that read it. The reads that are not one cell have their own trigger: `instances` a write of `parents`, `referencing(x, 'prop')` a write of that property, `near` a write of the vector property; `sql` and the clock do not change inside a run. A read that found a stored entity missing keeps nothing; the serial path loads it.
- **What had to become thread-safe.** `Core` is `Sync`: the entity's LRU stamp and the clocks are atomics, the sets and caches a read writes (`wanted`, `foreign_reads`, `ref_ix`, `inst_cache`, the parse cache) are behind `Locked` (a mutex that reads like the `RefCell` it replaced), the lazy-getter memo is per thread, `Host` requires `Sync`. `Fields::evaluate` reads through `&Core` and returns an `Evaluated`; `compute` is `evaluate` (retried after a load) then `commit_eval`.
- **Proof.** `tests/eval_parallel_1143.rs` runs one scenario (batches of independent getters, getters reading one another, setters fired by a getter's value writing a cell other getters read) on the serial engine and on 2, 3 and 8 threads: the state is equal after every step and the journals are equal; 2,061 evaluations were made ahead, 1,756 used, 305 dropped as stale, and with the validation broken on purpose the test fails at the first step. `CLIFFVM_GETTER_THREADS=4 CLIFFVM_PREFETCH_MIN_US=0` (test only, read by `Host::open`) turns the threads on in every host a process opens: the WHOLE engine suite (551 tests) and the real-pack seat suites give the same results with them on as off. `CLIFFVM_PAR_LOG` prints the counters from the engine.
- **The measurement says it does not pay** (the first 75 s of a seat booted on Memo's store, 12 cores): serial settles in 27 s of CPU; 2 threads 39 s wall, 41 s CPU; 4 threads 47 s wall, 61 s CPU; 8 threads 87 s wall, 176 s CPU; with `getter_prefetch_min_us` 5,000 / 20,000 the 4-thread boot still takes 48 / 44 s, and at 100,000 (almost nothing is parallel) it equals the serial one. The guesses are right (31,264 evaluations made ahead, 30,984 used, 280 stale: 0.9%); the loss is elsewhere. Two shared writes in every read and every allocation were found and removed (the LRU clock advanced on every attribute read, now read-only on the evaluating threads; the counting allocator's four atomics per allocation, now sharded per thread): they took the 4-thread boot from 96 s to 61 s of CPU. What is left, from a stack sample: the main thread waits at the join for the slowest evaluation (`semaphore_wait_trap`: the batches are one heavy getter among cheap ones, section 5c item 7), blocks allocated on a worker are freed on the main thread (`_xzm_free`), and the thread start and join of each batch.
- **So:** the machinery is correct and equal to the serial engine, and is left off. The serial work paid: the three getter fixes and the fast hasher took a boot from over 75 s at 100% of a core to about 28 s of CPU. What a parallel engine would need first, if it is ever wanted: a persistent pool (no start and join per batch), results that are not freed on another thread than they were made on, and batches that are not one heavy getter and its cheap neighbours.

## 6. What this means for graph-link

Written here so the link and the engine are built to fit; none of it is decided (decisions at the end).
- **A frame is a round boundary.** The link already sends one frame per peer at the end of a round and takes answers as outside writes in a later one (graph-link.md section 4). A parallel engine keeps that: frames are cut between rounds, never inside a frontier.
- **A forwarded `wr` is a remote transaction.** The owner applies it as an outside write, and its `res` should mean "committed". If `res` carries the node's revision `r`, the client knows when its replica shows the write (graph-link.md has no stated order between `res` and the following `val`).
- **The order of `val`s is the owner's wave order,** and `val`s of one round coalesce to the latest value per node.
- **The library stays sans-I/O** (`graphlink-core`, github.com/chedim/graphlink): it holds no threads and no locks, its state belongs to the engine thread, and transports are threads that only move frames. A parallel engine changes nothing for it.
- **A peer is a root namespace with its own engine.** A device or a driver process has its own rounds; the link joins two round machines and never shares a transaction between them.

## 7. Decisions for the operator

1. Is the rule "a setter's writes happen together or not at all" the sentence the model's help should carry? Not written into help yet.
2. Build order if this is ever built: read how the serial engine orders getters between setters (section 5), then a frontier that runs serially but records read and write sets, then the conflict check with the journal-equality test, and only then threads. No thread before the test.
3. `res` carrying `r` and the frame boundary rule of section 6 go into the graphlink frame spec; neither is added until the operator agrees.
4. Getters between setters (section 5c, item 4): the serial engine computes one getter, drains the setters it triggers, then the next, so a getter can read what an earlier same-level getter's setter chain wrote. Is the rule "a getter loses to an earlier getter's setter chain when it read what the chain wrote" the right way to keep equality, or should the first version keep getters serial and only parallelise the pure per-entity getters (a getter that reads nothing a setter writes)? [the second: it is the shape of the measured cost, and it needs no new rule]
5. Atomic setters (section 5c, item 3): today an erroring setter keeps its earlier writes. The frontier drops a LOSER's writes entirely. Does the serial engine become atomic first (an error undoes the setter's writes), or does the frontier keep today's partial application for errors? [first make the serial engine atomic, with the journal-equality test; it also removes the quiet half-done turns]
