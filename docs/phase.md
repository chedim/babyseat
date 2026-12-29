# phase: a class the model writes; every entity of it is one model call (#1143)

Status: **built on `main` (first slice)** (operator, 2026-12-27: "a model should define a phase as a class that extends Phase: the getters of that class are what the watcher sees and the setters what the watcher writes; every entity of that class is one watcher invocation"; "the model calls phases by creating entities"; "the tools would go entirely in that mode"). Pack `membrane/packs/phase.c1f` (the base) and `membrane/packs/mind.c1f` (the default watcher); tests `seat-tests/tests/phase_1143.rs` (in-process, FAKE model: nothing is inferred). The names `phase` and `Default` are proposals, not approved. Context: docs/mind.md, docs/time.md, docs/stage-machine.md (the old stage table, which this replaces for the mind: routing is construction here).

## The idea
A **phase** is a bridge across time between getters and setters. A class that extends `Phase`:
- its **getters** are what the watcher sees: the past and the present; their values, printed, are the page (`IN`);
- its **setters** are what the watcher writes: the future; each setter's property is a slot the model fills (`OUT`, with the type of its `PROP` line), and the model's answer is the return value of the function: one JSON object whose keys are the slot names;
- **one model call** sits between them.

**An entity of the class is one invocation**: one page, one ask, one set of writes. It stays afterwards as the record of that run. **To call a phase, make an entity of its class** (`Reply:<key> = Reply(args: {...})`); the constructor's `args` are the arguments and the class's getters read them (`this.args['text']`). Routing and hand-off ARE construction: a setter of one phase makes an entity of the next phase's class, and nothing is written for the seat to route (no `input`, no `exits`, no target argument). A file or a peer's entity is the same port seen from the other side: its getters are what comes in (world to model), its setters what goes out (model to world).

## The base class `Phase` (what a model's class inherits)
The model's class stands in front of `Phase` in the entity's class list (`parents: ['cls:<class>', 'cls:phase']`), so it overrides only what it names and `super.<prop>` reaches the base.

| property | kind | what it is |
|---|---|---|
| `slots` | getter | the setters of the entity's classes, less the base's own: the slots the model may set |
| `ins`, `outs`, `page` | getters | `IN` (each getter of the model's class and its value), `OUT` (each slot and its type), and the page: `PHASE <class>` + `IN` + `OUT` |
| `state` | getter | `idle` (not asked), `asking` (its request exists and is to the model the chat has now), `lost` (the request is gone: the seat restarted, or the chat's model changed), `answered` |
| `want`, ask setter | getter, setter | an `idle` invocation of a seat that has a model, is not paused and whose peer is up makes ONE `LlmRequest`: the short system text and the page; no tools in the request |
| `got`, answer setter | getter, setter | the answer is the function's return value: ONE JSON object in the reply text whose keys are OUT names and whose values are the values (a key left out stays as it is); the seat writes `this.<slot> = value` for each key (the class's own setter on it is the phase's `apply`; a value of the wrong type is refused by the `PROP` check as any write); a key that is no slot is kept in `bad`; a reply `{"error": "<why>"}` RAISES: no slot is written and the step fails with that reason (the base getter `could` is `Error('<why>')`, a getter of its own that a phase's `done` does not hide, so it is an uncovered failure with the model's own words, in the pile); a reply that is no JSON object is an error on the invocation; the request and its messages are retired once the answer is read |
| `done` | getter | `True` once answered without error, else null; a phase says in its own `done` how its step is known to have worked: a `done` that falls through as an `Error` is an uncovered failure like any (it is in the pile, below) |
| `situations`, make setter | getter, setter | on a FACTORY entity (`factory: True`, made when the class is defined): the situations that need a run, each `{key, args}`; the setter makes one invocation `<Class>:<key>` per situation that has none yet (as `Mind.fresh` does for cases) |

A lost invocation is retired and the situation is constructed again: nothing is waiting on a request that died with the seat (the restart-tolerance of the mind, kept).

## The default watcher (`Default`, in mind.c1f)
The slots `phase`, `expect`, `within` and what the seat does with them belong to the class `Define` (mind.c1f): `Default` and the chat's `ChatReply` (docs/messenger.md) both extend it, so there is one mechanism and one page text for the slots (`Default.slotdoc`). The invocations of a factory take the factory's own class list.

The one phase the seat ships. `Phase:default` is its factory. Its invocation reads the PILE: the open cases (kinds `error`, `future`, `refused`, `message`: docs/mind.md) with a line for each (`kind target: reason`), the first one in full (its page, with the definition of the failing property), which lines are new since the last ask, the classes the model has made and what the engine said of each. Its slots:
- `expect` (a Python expression over the graph, true once the class works) and `within` (the whole seconds it is given): the prediction every `phase` answer carries; docs/mind.md, "Predictions".
- `phase` (object): `{class, text}`: the model's class, written in PYTHON (cliffvm:docs/python-c1f.md: a class that extends `Phase`, an annotation for each property, `@property` for a getter, `@on_set('prop')` for a setter). The class and its pack share the name. The seat transpiles `text` with `py_to_c1f`: a refused text is the refusal of the class (line and column in the model's Python, the rewrite that works), told in the next page like any refusal of the engine; an accepted one is c1f, and the seat writes `Pack:<class>.text` (`PACK <class> 1`, an `IMPORT` for each pack of the seat, then the c1f), the engine checks it, and makes the factory entity `Phase:<class>`. A `self.<name>` that nothing defines (not the class's own, not a name of `Phase` or `Entity` that the engine lists as `Default.known`, not a name the VM provides) is refused with the nearest names, and a read of a property of a getter that returns an id text (`self.chat.unanswered`) says `entity(self.chat).unanswered`. A field the class declares (a slot the model fills in for a run) that nothing in the class reads is refused (`an @on_set('<field>') acts on what the model fills in`), and so is an `entity('<text>')` whose text is no id (`Chat_main`) or names a class that does not exist (the host's `meta` and `structure` answer). The classes of the seat's packs are not replaced.
- The model READS Python too: a class of its own that the page shows (the class it made, the pack of a failing getter) is `c1f_to_py` of its c1f, or the Python as it was written. A case stays what it was: a line of state (`Box:1.failed = {...}`, `Pack:<Class>.error = "..."`), because `c1f_to_py` renders packs, not single statements. The page adds, in the `phase` slot line, the technology the Python may use, `Pydantic, Django ORM, APScheduler`, and the sentence "The Python here is the seat's own, with quirks of its own: learn them from what it answers."

**The default watcher's own `{"error": why}`** is the model saying a case is not its to fix: the reason stays on the run (`Phase:Default:<w>.raised`) and the pile gets no case of it (a phase of the model's own, that raises, still makes a case the default watcher is shown). The same pile is not asked again. The same holds for the `Teach` phase (docs/mind.md, "What a case teaches"): its refusal is no case.

**One ask at a time**: a new Default invocation is made when none is `asking` and the pile is not the one already asked (the pile's signature is kept in the invocation's `args`, so a case the model could not close is not asked again in the same view); while an ask is out the pile grows, and the next page shows everything that moved since. A failed answer is asked again after a pause of 1, 2, 4 ... 256 s, then 900 s (the reactor's numbers, copied: proposals, not approved).

A phase the model wrote covers its kind from then on: its factory makes an invocation for each situation the class lists, and the pile no longer holds them (the case closes when its property stops failing), so the default watcher is asked only about what no phase covers.

## No tools
In this mode the model has no `query`, `read`, `write`, `run`, `say`, `define`, `remove`: it gets a page and returns values for the slots of that page: its answer is the return value of the function, one JSON object, and nothing in the request is a tool. What a tool did is now a slot: `define` is the slot `phase` of the default watcher, `write` the setter of any phase that writes a property, `read`/`query` a getter in the page of the phase that needs them. `remove` and the tombstones are gone (pruning is not decided).

## The model's prompts
The system text of a phase (`Phase.sys`) says who the model is and what it is (the graph's name from `Setting:chat.name`, a self-modifying programmable dynamic graph that works as a symbiont for its user, with its peers) and what a step is (IN, OUT, one JSON object); the page says what this phase is for. It is the `gabout` text of the reactor, with the reactor's tools and stages left out. There are no help pages: the seat ships none (operator, 2026-12-28: "remove all help pages").

## Time
A phase that has to wait writes a `Future` (docs/time.md) from a setter; the `Future` fires and its write lands on a slot or makes an entity. `done` is a getter that can be an `Error` after a deadline.

## Facts of the engine this stands on (each has a test in phase_1143.rs or mind_1143.rs)
- A getter lists the slots of an entity's classes and their types: `meta(this.eid)['setters']` (the `prop` of each) and `meta(this.eid)['types']`; no engine change.
- One getter reads a whole class (`instances('Cls')`); the engine does not report "what changed since the last ask" (that is the head peer's `CHANGED`), so the page keeps a snapshot written at ask time and diffs it (the default watcher keeps the ids of its last pile in the invocation's `args`).
- The first word of an entity's id names the pack that may write it: a factory (pack `phase`) makes `Phase:<class>:<key>`, never `<class>:<key>`; a model's own class makes its own entities (`('Next:' + k) = Next(...)`).
- The class list of a new entity is set in a second statement (`<id>.parents = [...]`); `parents` in the constructor is not applied in the same run.
- A setter sees the getters as they were before its own write, so an answer's work is done by a setter on a getter (`Default.job`, `Default.problem`), not on the slot itself; and the answer's calls are written one run after the record of the answer (`calls`), so a slot that refuses a value (a wrong type) undoes that run only.
- A getter that a page builds on is written inline in the page where a separate getter showed a stale value at the moment of the ask (`Default.fresh_lines` was inlined): a quirk, not understood, so the tests read the text the model was shown.

## Decisions taken in the build (each is the operator's to change; nothing here is approved)
1. **Who makes the first entity of a phase from the graph**: the factory's `situations` getter, written by the model in the class, and the make setter. (Lean taken: as `Mind.fresh` makes cases.)
2. **One ask out per phase** (an invocation has at most one request); the default watcher is also one at a time, since it is one invocation at a time.
3. **`when` is gone**: which situations a phase covers is its `situations` getter. **`done`** is a getter of the class, `True` once answered by default.
4. **The pile keeps the finders** of docs/mind.md (`error`, `future`, `refused`, `message`) rather than a global scan of `meta(eid)['uncovered']`: `meta` is per entity, a scan of every entity of the seat on each change is not proven cheap, and the four finders already name the reason of each failure. A message is not a failed getter yet (the chat keeps `unanswered`, a list for the mind).

## Not built
- The pile as the uncovered getters of every entity (any value that moved, not only failures): needs a cheap way to ask the engine for the uncovered set of all classes, and a size for the page.
- The model of a phase (its own `server`: today every invocation uses the chat's).
- Pruning phases that are never asked or whose `done` keeps failing.
- Phases owned by a peer (docs: a peer's namespace may own a class; whether a class can cross is not checked).
- The `Phase` page's `CHANGED` lines for a phase other than the default watcher.

## Tests
`seat-tests/tests/phase_1143.rs`: the two engine facts the design stands on (a getter lists the slots and types of a class; one getter reads a whole class and a snapshot says what moved); an invocation is asked once with its page and one tool per slot; the answer writes the slots and the class's setter runs; a wrong type is refused; a factory makes one invocation per situation and not twice; a lost invocation is made again; the default watcher shows the pile, new lines, and writes a class from the slot `phase` and a reply from `reply`; a phase the model wrote takes its kind and the pile no longer shows it; no tool is offered; a hand-off makes an entity of the next class.

## The peers are the index (operator, 2026-12-27)
A peer says what it offers with one property of its own `Peer:<name>` entity: `purpose` (one short sentence). The page of the default watcher lists EVERY `Peer`, under `PEERS`: the map of the peers (operator, 12-28: "the default watcher should be getting the map of the peers"). A peer that wrote a `purpose` is listed as `<name>: <purpose>, see <help>`, one that wrote none by its name. There is no second class (an earlier draft had a `Beacon` class; it repeated the name and the link state `Peer` already has, and `Peer.up` already says whether the peer is there). A peer writes `purpose` and `help` once, when it connects. No `purpose` is written by this change. A peer that ships phases also writes `phases` (the class names, e.g. `['ChatReply']`), and its line on the page ends with them: `<name>: <purpose> [phases: ChatReply]` (a peer with no `purpose`: `<name> [phases: ...]`); a peer with none has no such ending.

**A peer may ship the phase for its own situations** (operator, 2026-12-28: "sounds like an interesting solution"): the chat answers its person's messages through `ChatReply` (docs/messenger.md), a class of the pack `chatreply` made at boot by its own factory; the pack writes `Peer:chat.phases = ['ChatReply']`, so the page names it beside the chat's purpose. The watcher is for what no phase covers; it is asked about a message only when that phase failed.

**The page fits the model** (operator, 2026-12-28). The room is the limit of the model asked (`Peer:<server>.limit`, in characters; a peer that announces none has none, and nothing is cut). The fixed part of the page (purpose, peers, made classes, help, the slot) stays whole; the first case, the pile and what is new share the rest equally, and a line over its share is cut at it with `clip` (its kind and target stay at the start). The share is a proposal, not approved. It is worked out once for a page, not once for each line: the page costs the same few steps for every line of the pile, so a pile of any size fits the engine's evaluation budget. A chain of refusals is not carried whole: a reply the chat cannot post is a `ChatRefusal:<id>` link (its `text`, `since`, the messages that `waiting`, `at`, and the link `prev` before it; `summary` tells the chain), the refusal's reason names it, and a class the model writes reads the link it needs in a getter.
