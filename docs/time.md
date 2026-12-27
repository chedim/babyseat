# time: the model's view of the graph over time (the Future is built, the rest is design)

Built: the `Future` entity (the next section). Everything after it is the design agreed with the operator in the 12-27 session, written in one place, and is **not built**; each open point is marked **open** and is decided one at a time. Every number or rule marked (proposal) is not approved. The engine parts live in cliffvm (github.com/chedim/cliffvm): a change to them is made and released there.

## Built: `Future:<id>`, a write held until its time (`membrane/packs/time.c1f`, #1143)

A `Future` is one write that waits for a second and then runs once. The pack is in `membrane/apps/barest.packs` next to `cron` and uses the cron peer the way `cron.c1f` does (docs/cliffvm.md, "Cron"): it writes the planned second as `at` of the peer's entity `cron::Cron:future:<id>` and reads the peer's `fired` back. No Rust, no new peer, no model call.

`Future:<id> {offset, after, do}`:
- `offset`: a whole number (0 or more) and a unit `s`, `m`, `h` or `d`: `4s`, `10m`, `1h`.
- `after`: the anchor. An epoch second, or the id of another Future (`Future:a`), whose time is the anchor.
- `do`: the payload, one write `{entity, prop, value}`.

Reads:
- `at`: the one epoch second it is armed for, the anchor's time plus the offset. It is null with a reason (`why(at)`) while it has none: no anchor yet, an anchor with no time, a refused Future, a cancelled or skipped one. The getter is the plan: when the anchor moves, `at` moves and the timer is armed again for it (a pending Future FOLLOWS its anchor). Once a Future has fired its `at` is the second it fired for and never moves again.
- `state`: `pending`, `done`, `failed` or `cancelled`. `reason`: why it failed, was cancelled, or is not armed. `problem`: why it can never be armed (a bad offset, no anchor, an anchor that is not a number or a Future, no payload, a cycle), a text or null.
- Writing `state = 'cancelled'` cancels a pending Future: it is disarmed and the entity STAYS, as a record (a failed hypothesis is never deleted). A Future that has already fired stays as it ended (the write is ignored).

The flow: a Future is written, `at` is planned and written to the peer; when the peer says `fired`, a setter of its own runs the payload write and records it. The payload runs in a setter run that is atomic (docs/cliffvm.md, "A setter run is atomic"): when the engine refuses the write (a value of the wrong type for a declared property, a property that is read-only), the whole run is undone, `ran` stays unset, and `state` is `failed` with the refusal as `reason` (the receipt is on the Future, or on the target entity for a type refusal). A refused write is never swallowed. The pack is PRIVILEGED (operator, 2026-12-27; `boot.c1f` grants it at the start, like `door_tools`), so the payload may write an entity of any class.

- **Cycles.** Anchors that lead back to the Future itself (`a` after `b` after `a`, or a Future after itself) are refused: `problem` names the ring, `at` is null, nothing is armed. Breaking the ring (writing another `after`) arms them again. The walk along the anchors is as long as there are Futures, never longer.
- **A Future that has fired never moves.** Rewriting its `after` or `offset` changes nothing; what hangs on it keeps its time.
- **Restart.** The peer's timers are RAM. At the seat's start (`future-boot`) every pending Future whose time has already passed is SKIPPED, as cron does: it is `failed` with the reason "its time passed while the seat was down" (a record, not a silent loss), and nothing is caught up. The others are armed again.
- **Not built, of this slice.** An external effect is not held `pending` until its receipt arrives: `done` means the payload write was accepted by the engine (for a write to a peer's entity, handed to its link), not that the peer's effect finished. What the engine offers today is the peer's own receipt properties on its entity (`status`, `rc`) and `Pending` for foreign reads; a Future that waits for one is not built. Also not built, and untouched: `before` (reading the past), `seek`, the langolier, a schedule field on getter and setter definitions, anchors on a property's last write (the engine has no per-property time), a getter's own pending, any model call, catch-up of a missed run.
- **Open, not decided by the operator.** (1) Follow or lock at arming: built is follow (the simplest: `at` is a getter), a lock would copy the anchor's time when the Future is armed. (2) Catch-up of a run missed while the seat was down: skipped today. (3) (decided: the pack is privileged, so a Future's payload is a write of any class.) (4) The name of the peer entity (`cron::Cron:future:<id>`) shares the peer's `Cron:` namespace with the seat's own `Cron:` entities. Tests: `seat-tests/tests/time_1143.rs` (fast, on a fake clock and a played peer: the real peer is `cron_peer_1143.rs`'s).

## Design, not built

The rest of this page is the design; the Future above is its first slice.

## What the model does

The model is asleep until a **case** wakes it. A case is an `ELSE` that fired (a getter returned an absent with a reason) or a hypothesis that failed. The wake brings the case, the definition involved, its record, the neighbouring entities and the nearby failed hypotheses, and nothing else. The model answers with ordinary tool calls:

- `define`: write or replace a getter or a setter. Every definition ends in an `ELSE` that carries the case as its reason. A reply to a person is a setter; a check is a getter.
- `remove`: delete one. The deleted definition stays as a failed hypothesis.
- a position (`seek`, below) instead of a separate look or schedule verb.

A case is closed by editing or removing; there is no dismiss verb. A new action gets a second call that writes its check (a getter over the receipt) without seeing the action's body.

## Getters look back, setters look forward

A getter derives from what is: it reads the past and the present. A setter makes what comes: it changes the graph or the world. A **prediction** is the one getter that faces forward: an ordinary getter that reads its observation property and carries a one-shot schedule at its deadline. While the observation is absent it is pending (an absent with a reason); when the schedule fires and the observation is still absent, the getter falls into its `ELSE`, and that is the verdict. The engine needs no pending form of its own for this. A getter that cannot fail is a pipe (it derives and says nothing); a prediction that cannot fail is a pipe posing as a valve and is refused.

## Three layers

| layer | what | rule |
|---|---|---|
| observations | receipts, probe results, messages, a person's remarks, the delivery of a reply to the chat | append-only, never overridden |
| explanations | getters | may be rewritten at any time; the log is folded through the new getter again |
| predictions | future entries and failed hypotheses | editable until they resolve; a cancelled future stays as a failed hypothesis |

A reply has three states: written (a pending intention, still editable or cancellable), delivered (the delivery to the chat is the observation that fixes it) and read (a person's reaction, a further observation).

## Die on error

A definition that falls through dies at that moment and leaves a tombstone: its definition and the case that killed it. The tombstone wakes the model, which writes the next version or a variant. Zero tolerance: one bad observation kills a rule. Rules that keep holding live on. Defences against a rule that cannot fail: a prediction must be able to fail; a write nothing reads is flagged; a rule cannot consume error objects, only the model or a person clears one.

## Time

**Schedule on a definition.** A getter or a setter may carry an optional schedule; without one it never runs on a clock. Two forms arm to one absolute time:

- a cron string for a calendar pattern;
- a duration plus an anchor for a relative one (the anchor is the creation, the last run, or a named moment such as a property's last write). The engine turns it into one absolute "at T" when it arms.

The engine arms every scheduled definition from the definition itself at start, so a schedule dies with its definition. **open:** a run that came due while the seat was down is skipped today; whether a definition may ask for one catch-up run.

**Seek.** The model carries a cursor on the timeline and slides it. A wake starts with the cursor on the case's own time. A bare offset (`seek(-5m)`) slides from the cursor's last position; a named anchor is stable; `seek(now)` returns to the live graph. A seeked view is a second read-only graph (a fork) built for that wake and dropped when it ends; it never moves the live graph or another reader's view, and it fires no effects. Sliding forward folds pending future entries in without running them.

**Future entries.** The graph is extended into the future: an entry is a value change, a getter activation or a setter write dated later than now. An external effect in the future is pending until its receipt arrives, then done; a failure or a passed deadline resolves it to its `ELSE`. **open:** the representation of a future entry.

## Forgetting (the langolier)

One number drives it: the disk budget, set by the owner; unset, nothing is eaten. When the journal passes the budget, the oldest, finest detail is folded into the next coarser level, then deleted; this is real deletion. Age decides the order, with protection: an observation that more getters read is eaten later, and the protection yields to disk pressure. What was eaten leaves a marker ("forgotten before X, resolution Y") so a seek knows its horizon and a blurry answer is never read as a precise one. Replay then starts from the oldest remaining snapshot. **open (proposal, not approved):** the weighing of age against use (rank by age divided by one plus the number of readers, eat from the top), and a floor: nothing newer than the oldest open prediction is eaten.

## What the engine has and lacks (cliffvm 0.8.4)

Has: an absent with a reason (`Absent:`, `why`), the class `Error` that wakes readers, `Pending:` for foreign reads with an optional wall-time timeout, a journal of outside writes (`Born`, `Write` with `ts`), `Host::replay` into a separate host, an injectable clock, `<entity>.updated` per entity, `Getter:` and `Setter:` entities with their reads.

Lacks: the schedule as a field of a definition (which a prediction needs); a held future-dated entry; a getter or builtin that reads the journal or a past time (a builtin sees one read-only core); a read-only host rule and a what-if run with no effects; snapshots and any measurement of replay time (replay always starts at line 0); a per-property last-write time; the schedule as part of a definition (cron timers are the peer's memory and the seat re-plans them at boot).

A past view is wrong for what the journal does not hold: effect receipts, peer replicas, pack files edited since (unless written through the journal) and virtual-class entities. **open:** what a snapshot must keep so that observed receipts survive.

## Open points, in the order they are decided

1. (decided: a prediction is a getter plus a one-shot schedule at its deadline.)
2. The representation of a future entry and the what-if run with no effects.
3. What a snapshot keeps (receipts and observations).
4. The weighing of age against use, and the floor for open predictions.
5. Catch-up after a restart.
6. Replay cost: measure it before choosing snapshot spacing.
7. Where a new kind of thing (a class) fits, if it is neither a getter nor a setter.
8. Which parts go in cliffvm and which stay in packs.
