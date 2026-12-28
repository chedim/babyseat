# mind: a model woken only by cases, editing the graph with two verbs (first slice, #1143)

Built (this slice): the pack `membrane/packs/mind.c1f` (the name `mind` is a proposal, not approved). It sits NEXT TO the reactor: the reactor stays, nothing is removed or switched, Memo is not touched. The decision it follows is the operator's (12-27) and the design is in docs/time.md ("What the model does", "Die on error"). Tests: `seat-tests/tests/mind_1143.rs`, in-process, with a FAKE model (replies fed through `LinkVal` as in `reactor_ask_1143.rs`); no inference runs anywhere.

## What exists now

### Cases
A `Case:<key>` is an entity per thing that needs the model; its key is the kind's letter (`e`, `f`, `r`, `m`), the target with `:` as `-`, and for an `error` case the property: `Case:e-Box-1-price`, `Case:f-Future-f1`, `Case:r-Lamp-1`, `Case:m-<message id>`. It carries `kind`, `target`, `prop` (an `error` case), `at` (when it was opened) and these getters: `open`, `reason`, `definition`, `record`, `neighbours`, `did`, and `view` (the text the model reads). Cases are plain entities, so BabyCode can show them. A case is closed when its target stops failing or its message is answered; there is no dismiss verb. The same target that fails again opens the same case again.

| kind | opened by | closed when |
|---|---|---|
| `error` | an entity of class `Error` (`instances('Error')`): one case per property in its `failed`, the reason is `failed[prop]` | that property is no longer in `failed` |
| `future` | a `Future` whose `state` is `failed` (the reason is its `reason`) | the Future is not `failed` (a Future never runs again once failed, so this case stays open; it is shown once and not asked again while its view is the same) |
| `refused` | an entity that carries `refused` and is not itself an `Error` (an entity whose property failed carries a receipt too, and is the `error` case), a write that was refused (below) | `refused` is cleared |
| `message` | a person's message in `Chat:main.unanswered` | it is no longer there (the chat answered it) |

What the `refused` finder can and cannot see. It reads `refused` of every LOADED entity (`instances('Entity')`), except `Future`, `Request` and `Case`. A receipt is written without waking its readers, so the finder is read again once a minute (`Mind.tick`, a proposal, not approved); a refusal is seen within that minute. An entity the engine has evicted from memory, a receipt that was cleared in between, and the refusals of a peer's entities are not seen. A refused PACK text is not a case of its own: it comes back to the model as the result of its `define` (below).

What a case carries:
- `definition`: for an `error` case, the definition of the failing property: for the first class of the target's class list that has a `Getter:<Class>:<prop>`, its pack, its layers and its expression (`Getter.expr`), and the text of the pack when the pack is the model's own (`Pack:<name>.text`; the packs of the seat's folders are files, so for them the expression is the definition). A `future` case shows the Future's `do` write and its anchor instead.
- `record`: the target's own values (every property it holds, but the failed ones, `parents`, `failed` and `refused`; a message case also leaves out `prev` and `next`, the links to the neighbouring messages: through them the model would read its own earlier replies and answer the old question again), and when the case was opened.
- `neighbours`: the entities named by the case's id and by the string values of the record that are ids of entities that exist, each with its class list (`Entity.summary`).
- `did`: what the model has already done about this case and what came of it (the next section).

### The wake
`Mind:main` (made at the start; a stored one keeps its counters, and an ask that was out when the seat stopped counts as finished at the start, because its reply died with the seat, so the case is asked again) wakes the model. It asks when a case is open, nothing is in flight (`open`: a request that exists and is to the model the chat has now; one to a model the chat has left, or one that is gone, counts as given up), the seat is not paused (`Pause:main`), the model peer is not down, and the case's `view` is not one already shown for it (`sent`, every ask is kept); an unchanged case is not asked twice. Among the cases that can be asked, the one asked fewest times goes first, among equals a person's message, and then the oldest: a case the model keeps failing does not hold a message or another case back. The model is the chat's: `Chat:main.server` and `.settings`, the same source the reactor reads; with no `server` nothing wakes. The ask is written as the reactor writes it: `membrane::LlmMsg:mind-<n>:s` (the system text) and `:0` (the case), `LlmTool:mind-<n>:<i>` and `LlmRequest:mind-<n>`, read through `llm_peer`'s `answer`. ONE request is in flight at a time (the oldest open case first), and none is written while a call of the last answer has not had its effect: a define waits until the engine accepted or refused its text. The request carries no history: the system text and the case only.

The system text says what the model has: a graph of entities whose definitions are c1f text, a case that needs it, and seven tools; and what it is for: to make the case close. It also says where the graph's own help is: `Help:<topic>` entities, `Help:index` lists them, and `run` reads a topic (`Help:os[text]` is how a program is run, `Help:files` how a file is read and written); the system text carries only this pointer and the help pages carry the rest. Its seven tools:
- `define(class, text, adopt?)`: below.
- `remove(class)`: below.
- `query(q, k?, offset?, count?)`, `read(spec)`, `write(spec, prop, value)`, `run(code)`: the door's field ops (`entity_query`, `entity_read`, `entity_write`, `run_cliff`, `packs/door_tools.c1f`) under shorter names; the door's own names do not change. Below.
- `say(text)`: the reply to the person whose message is open. It is for a message case only: asked about any other case, a `say` is refused with its reason (it comes back like any refused call) and nothing reaches the chat. Its reply is named `<ms of the ask>-<request>-<n>`, an id that starts with the time like the person's messages, so the chat and the page order it between them. It writes `report` of `Chat:main`, the reactor's own reply path (`chat.c1f`, `Chat.report`), stamped with the time of the ask, so the reply answers the messages that were there when the model was asked and no later one. With nobody waiting the chat drops it.

An answer in the state `error` is asked again the way the reactor asks again (`reactor.c1f`, `Reactor.pause`): the failed answers in a row, the next ask not before `retry_at` (1, 2, 4 ... 256 s, then 900 s: the reactor's numbers, copied, proposals, not approved), and a case view that changed ends the wait. `Mind:main.note` says why nothing is asked ("asks again at ..."). The result of a call comes back to the model in the NEXT view of the case (`did`), not in a conversation round: the request never has history. A define the engine refused shows the engine's own reason there.

### `define(class, text, adopt)`
One class, one pack of its own: the class and the pack share the name and the model never says "pack". `text` is the class's c1f text: its getters and setters, each getter ending in an `ELSE`; `super.<prop>` reaches what the entity's other classes give. The seat writes `Pack:<class>.text` (`PACK <class> 1` then the model's text), so the engine's own check runs and a refused text comes back as the result with the engine's reason while the old class keeps running. The pack of the model's class is NOT privileged (`mind` itself is: `boot.c1f` grants it, like `time`, to write `Pack:*`, the class lists and the chat's `report`; the model's packs get no grant) and a class of the model's may not take the name of a pack that is not the model's (refused with a reason: the packs of the seat, and every pack that is loaded and not in `Made`): the model never changes a base class. A line of the text that defines a property of another class is refused for the same reason (one class per define). `adopt` is a list of entity ids: each one's class list gets the class FIRST (the switch). A later `define` of the same class replaces the text; the adopters keep it. `Made:<class>` records the model's class: its text (the text that runs: what the loader last accepted), its adopters, the case it was made for, and when. `Call:<rid>-<i>` is one call of the model with what came of it (`line`: refused with the reason, loaded, done); the lines of a case's calls are its `did`.

### `remove(class)`
Removes the model's pack (`Pack:<class>.text` emptied) and drops the class from its adopters, so the base is exactly as before. It leaves a tombstone `Tomb:<class>-<ms>`: the last text, the adopters, the case in flight when it was removed (`case`, and `named` true when that case named the class: its target or its definition is the class), and when. A class that is not the model's is refused with a reason.

### `query`, `read`, `write`, `run`
The model looks at the graph and changes it with the same four operations the door gives a person; each is one `Call` like `define`, and what it did comes back the way a refused `define` does: the model does not see a result inside the ask that made the call, the result is a line of `Case.did` and the NEXT ask of the case shows it. The value is shown whole: no cap on its size, no rows dropped.
- `query(q, k?, offset?, count?)`: the entities that exist, as `entity_query` says them: `q` is `kind:<Class>`, `kind!:<Class>` and `name~:<eid prefix>` joined with `&` (a kind is the entity's own class or one of its `parents`); a row is the id and the class. With no `k` every row comes back (the door's own default of 20 and cap of 100 are the door's, not this tool's); `offset` skips rows; `count: true` says how many there are. `text~:` (the door's search in texts) is not here.
- `read(spec)`: `meta(spec)`, the index of one entity: its class, parents, property names, getter names and setter names, no value. A value is read with `run` (`<entity>[name]`).
- `write(spec, prop, value)`: sets one property, and what reacts to the write runs (a setter, a peer's graph). A write the engine refuses leaves `refused` on its target and the case system opens a case for it as for any write. A `spec` that is a `Pack:<name>` (a pack's whole text) is refused with its reason: a pack of the seat is never written, the model extends by `define`.
- `run(code)`: runs a block of c1f as the door's `run_cliff` does (`eval`): a value, or writes, the last line is the value. A block that fails is refused with the engine's reason, and the run is undone whole. `run` is not filtered: it reaches whatever the pack's privilege reaches (docs/c1f-layers.md, "Privilege"): any class, `Pack:*` texts, the peers' graphs. What it may reach is the owner's decision, not a text filter's.

### Phases
A case can be taken by a phase (docs/phase.md): a class that says which cases it takes (`when`), what the model is shown (`page`), what the answer does (a setter on `answer`) and whether the step worked (`done`). `Mind.phase` is the phase that takes the case in hand; its `page` replaces the plain case page in the ask, and the answer is written to its `answer`. With no phase the ask is as above.

## Not built
- Auto-death. A class that fails shows up as a case (its target carries `Error`, its definition is the model's class and its writer is shown with it), and the MODEL decides whether to fix or `remove` it. Zero tolerance is the design; nothing here kills a class by itself.
- The reactor's replacement in Memo, and any switch of Memo to this pack.
- A receipt-driven `Future` state (a `Future` that waits for an effect's receipt).
- A real model run: the tests play the model.
- The prompt is the slice's first text; it is to be read against a real model.

## A scratch seat from these packs (no model, so nothing wakes)
```
D=$(mktemp -d)                       # a fresh folder: nothing of any other seat
$ROOT/bin/seat-launcher --root $ROOT --store $D/seat.sqlite --data-dir $D --port 0
```
`$ROOT` is a dist folder made by `scripts/dist/fetch_cliffvm.sh` with this repo's `membrane/packs` and `membrane/apps` in it (docs/cliffvm.md, "Run a seat"). No `chat_server` fact is given and the chat has no `server`, so `Mind:main` asks no one: write a failing getter through the door (`entity_write` of `Pack:x.text`) and read `Case:*` with `entity_query kind:Case` to see the cases open. Give it a model only to run a real inference, which is not part of this slice.
