# mind: the cases, and the default watcher that writes phases (#1143)

Built (this slice): the pack `membrane/packs/mind.c1f` (the name `mind` is a proposal, not approved). It sits NEXT TO the reactor: the reactor stays. It holds the cases (the pile) and the DEFAULT WATCHER, one phase (docs/phase.md); the model has no tools in it. The decision it follows is the operator's (12-27) and the design is in docs/time.md ("What the model does", "Die on error"). Tests: `seat-tests/tests/mind_1143.rs`, in-process, with a FAKE model (replies fed through `LinkVal` as in `reactor_ask_1143.rs`); no inference runs anywhere.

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

### The pile and the default watcher
The open cases are the PILE: what no phase covers. `Mind:main` (made at the start) keeps the finders and the queue (`queue`: the open cases, oldest first) and the pause after a failed answer; the model is asked by `Phase:default` (docs/phase.md, "The default watcher"), a factory whose invocations are class `Default`: one invocation per pile that was not asked yet, one at a time. A pile is asked again only when it is not the same pile (the signature of the open cases and their views is kept in the invocation's `args`); a failed answer is asked again after the pause (1, 2, 4 ... 256 s, then 900 s: the reactor's numbers, copied, proposals, not approved).

The page of an invocation says what the model has and what it is for: the pile, a line for each open case (`kind target: reason`), the first one in full, which lines are new since the last ask, the classes the model made and what the engine said of each, and the text of `Help:phase`. Its two slots are `phase` (a class text: the seat writes `Pack:<class>.text` with a `PACK <class> 1` line in front, the engine checks it and a refused text is shown in the next page) and `reply` (the answer to the person whose message is open: a `report` on `Chat:main`, named `<ms of the ask>-<invocation>`, an id that starts with the time like the person's messages; with no message open it is refused). An ask that was out when the seat restarted is lost, and the pile is asked again; an ask out to a model the chat has left is lost the same way.

The system text is the base's, 199 characters (before this change the mind's was 1605 characters and named seven tools); the page names the two slots and carries the text of `Help:phase` (1.6 thousand characters, how a phase is written); other help is the model's to read as a getter of its phase (`Help:index`, `Help:os`, `Help:files` are pages a class shows with `${'Help:os'}['text']`).

## Not built
- Auto-death, and any way to retire a class the model made (`remove` and the tombstones went with the tools). A class that fails shows up as a case, and the model writes a new class text over it.
- The pile as every uncovered getter (docs/phase.md, "Not built").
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
