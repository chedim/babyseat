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
- **Decided, not yet built in the pack (operator, 12-27).** A pending Future FOLLOWS its anchor (built). A run missed while the seat was down FAILS with the reason "its time passed while the seat was down" and nothing is caught up in the engine: the woken model writes a new Future if it still matters (built). The states become `scheduled` (waiting for its time), `queued` (delivered to the peer), `pending` (the peer sent the change to the outside thing and waits for the answer: the engine's meaning of pending), `done` (the response arrived; a synchronous effect goes from queued straight to done), `failed`, `cancelled`. The peer owns queued, pending and done; a peer whose link is gone fails its in-flight Futures with that reason; a receipt deadline is optional and written by the Future's author as an offset from its queued moment; there are no heartbeats. The pack today still calls the wait for its time `pending`, has no `queued`, and reads `done` as "the engine accepted the write"; whether today's peers write these states on a payload target is not checked.
- **Not built, of this slice.** Everything under "Design, not built" below. Tests: `seat-tests/tests/time_1143.rs` (fast, on a fake clock and a played peer: the real peer is `cron_peer_1143.rs`'s). The name of the peer entity (`cron::Cron:future:<id>`) shares the peer's `Cron:` namespace with the seat's own `Cron:` entities.

## Design, not built

The rest of this page is the design agreed on 12-27 (decided points say so); the Future above is its first slice.

## What the model does

The model is asleep until a **case** wakes it. A case is an `ELSE` that fired (a getter returned an absent with a reason), a refused write, or a hypothesis that failed. The wake brings the case, the definition involved, its record, the neighbouring entities and the nearby failed hypotheses, and nothing else. The model answers with ordinary tool calls:

- `define`: write or replace a getter, a setter or a class (one verb). Every getter and setter ends in an `ELSE` that carries the case as its reason. A reply to a person is a setter; a check is a getter. A class is a declaration (the types of its properties); a bad declaration is refused on the spot, in the tool result, with its reason, and a write against a class that is refused at run time is a case that names the class and the writer (the model decides which to fix). A class has no `ELSE` of its own.
- `remove`: delete one. The deleted definition stays as a failed hypothesis.
- a position (`seek`, below) instead of a separate look or schedule verb.

A case is closed by editing or removing; there is no dismiss verb. A new action gets a second call that writes its check (a getter over the receipt) without seeing the action's body.

## Getters look back, setters look forward

A getter derives from what is: it reads the past and the present. A setter makes what comes: it changes the graph or the world. A **prediction** is the one getter that faces forward: an ordinary getter that reads its observation property and carries a one-shot schedule at its deadline. While the observation is absent it is pending (an absent with a reason); when the schedule fires and the observation is still absent, the getter falls into its `ELSE`, and that is the verdict. The engine needs no pending form of its own for this. A getter that cannot fail is a pipe (it derives and says nothing); a prediction that cannot fail is a pipe posing as a valve and is refused.

## Three layers

| layer | what | rule |
|---|---|---|
| observations | receipts, probe results, messages, a person's remarks, the delivery of a reply to the chat | append-only, never overridden (the langolier may coarsen and finally forget them, never rewrite) |
| explanations | getters | may be rewritten at any time; the log is folded through the new getter again |
| predictions | future entries and failed hypotheses | editable until they resolve; a cancelled future stays as a failed hypothesis |

A reply has three states: written (a pending intention, still editable or cancellable), delivered (the delivery to the chat is the observation that fixes it) and read (a person's reaction, a further observation). Effect receipts are observations, so they must be journalled (decided; today they are derived writes and are NOT in the journal: a change in cliffvm).

## Die on error

A definition that falls through dies at that moment and leaves a tombstone: its definition and the case that killed it. The tombstone wakes the model, which writes the next version or a variant. Zero tolerance: one bad observation kills a rule (decided). Rules that keep holding live on. Defences against a rule that cannot fail: a prediction must be able to fail; a write nothing reads is flagged; a rule cannot consume error objects, only the model or a person clears one.

## Time

**The schedule line** (cliffvm 0.8.5; the full reading is docs/cliffvm.md, "Time, references and the schedule line"). A getter or a setter may end with an optional schedule line, part of the definition's own text: rewriting the definition arms it again, removing it disarms it; without a line it never runs on a clock. The engine arms every scheduled definition from the definition itself at start.

```
offset 4s after time(ref(Boot:main.started))   -- 4 s after that moment, once (getter or setter)
every 1h                                       -- recurring, a grid of the duration
every 0 9 * * 1-5                              -- a cron string: the next matching second, again after each fire
```

`offset <duration> before <anchor>` is refused for both kinds, with its reason (a getter: reading the past is not built yet; a setter: it cannot act in the past). `every <text>` is a cron string unless the text is one `<n><unit>` token (the grid). The cron string is armed through the builtin `cron_next`; late slots are skipped, none queued, and a restart arms the next matching second.

A cron string is the calendar form. The anchor is any time expression (an expression that gives epoch seconds): a property's change time (`time(ref(this.p))`), a receipt's arrival, the calendar, or such as `min(A + 4s, B + 5s)`; there are no boolean operators on offsets (the booleans live in the condition). A definition without an offset is offset zero after its own trigger. The schedule line arms to one absolute epoch second; an unresolved anchor leaves it unarmed.

**Times in the field language** (cliffvm 0.8.5): `time()` is the current time in the view being read (`clock` stays); `time(ref(this.beats))` is the time that property last changed (a same-value write is not a change; a getter's value counts when it flips; null with a reason before a first value); `time(text)` parses a small grammar (an ISO date and time, a signed duration, `now`); `time(number)` is milliseconds relative to now. `ref(path)` makes a reference to a property and `ref of <type>` is the same concept on the declaring side (spelled like `list of <type>`); a stored reference is the text `Entity:id.prop`. Not built, with the time index: `after(tm, ref)` and `before(tm, ref)` (the first change after, the last change before a moment; strict) and `at(ref, tm)`.

**Seek.** The model carries a cursor on the timeline and slides it. A wake starts with the cursor on the case's own time. A bare offset (`seek(-5m)`) slides from the cursor's last position; a named anchor is stable; `seek(now)` returns to the live graph. A seeked view is a second read-only graph (a fork) built for that wake and dropped when it ends; it never moves the live graph or another reader's view, and it fires no effects. Sliding forward folds pending future entries in without running them. A time index over the journal, keyed by (entity, property, journal order), answers "this property at T" without replay: measured at a million journal lines, a lookup is about 1.25 us, building the index 0.32 s (plus about 1 s to read the journal), 156 bytes per line, against 23.6 s for replay from line 0. Because the journal's order is not guaranteed to follow its timestamps (the clock can be set back), the index keys on the order and keeps the highest timestamp seen so far as the cut.

**Future entries.** The graph is extended into the future: an entry is a value change, a getter activation or a setter write dated later than now. The `Future` above is the first slice. An external effect in the future is pending until its receipt arrives, then done; a failure or a passed deadline resolves it to its `ELSE`. **open:** the representation of the other future entries (a held value change or a getter activation) and the what-if run with no effects.

## Forgetting (the langolier)

One number drives it: the disk budget, set by the owner; unset, nothing is eaten. When the journal and its index pass the budget, the langolier COARSENS the past: a property's oldest entries merge into coarser time buckets (the last value per bucket), then buckets merge again; only a stretch that is already coarsest and still over budget is deleted, which is real deletion. The order is decided (approved 12-27): a stretch ranks by its age divided by one plus the number of getters that read what is in it, and the highest rank is coarsened first, so protection by use slows the loss and gives way under pressure. A floor: nothing newer than the oldest open prediction is coarsened. What was eaten leaves a marker ("coarsened to X from Y", "forgotten before Z") so a seek knows its horizon and a blurry answer is never read as a precise one; each property keeps its last entry before the horizon as its base value.

## What the engine has and lacks (cliffvm 0.8.5)

Has: an absent with a reason (`Absent:`, `why`), the class `Error` that wakes readers, `Pending:` for foreign reads with an optional wall-time timeout, a journal of outside writes (`Born`, `Write` with `ts`), `Host::replay` into a separate host, an injectable clock, `<entity>.updated` per entity, `Getter:` and `Setter:` entities with their reads, typed declarations (`text`, `number`, `bool`, `object`, `list of <type>`, `ref of <type>`, a class name), the schedule line on a definition, `time(...)`, `ref(...)`, `cron_next`, and driver receipts in the journal (writer `host:driver:<verb>`; the refusal stays derived; the writer name is a proposal).

Lacks: the time index; the langolier; a held future-dated entry and a read-only host rule with a what-if run that fires no effects; cron timers are the peer's memory and the seat re-plans them at boot. A past view is wrong for what the journal does not hold: peer replicas (RAM only), pack files edited since (unless written through the journal), and virtual-class entities (a virtual `Http`/`Request` keeps no receipts either).

## Open points, in the order they are decided

Decided: a prediction is a getter plus a one-shot schedule; follow (not lock); a missed run fails with its reason; the Future states above; the time functions, `ref` and the time index; receipts are journalled; the langolier's order and floor; a class is defined with the same verb.

Not yet: the representation of the other future entries and the what-if run with no effects; the `scheduled`/`queued` rename and the peers' transitions in the time pack (a read of the peer protocol first); which parts stay in packs and which go to cliffvm beyond the above; whether `clock` is retired in favour of `time()`; the model's wake (the driver that calls an inference peer) and the switch of Memo, which needs the owner's yes and the scope of the wipe.
