# mind: the cases, and the default watcher that writes phases (#1143)

Built (this slice): the pack `membrane/packs/mind.c1f` (the name `mind` is a proposal, not approved). It sits NEXT TO the reactor: the reactor stays. It holds the cases (the pile) and the DEFAULT WATCHER, one phase (docs/phase.md); the model has no tools in it. The decision it follows is the operator's (12-27) and the design is in docs/time.md ("What the model does", "Die on error"). Tests: `seat-tests/tests/mind_1143.rs`, in-process, with a FAKE model (replies fed through `LinkVal` as in `reactor_ask_1143.rs`); no inference runs anywhere.

## What exists now

### Cases
A `Case:<key>` is an entity per thing that needs the model; its key is the kind's letter (`e`, `f`, `r`, `m`), the target with `:` as `-`, and for an `error` case the property: `Case:e-Box-1-price`, `Case:f-Future-f1`, `Case:r-Lamp-1`, `Case:m-<message id>`. It carries `kind`, `target`, `prop` (an `error` case), `at` (when it was opened) and these getters: `open`, `reason`, `line` and `view` (the text the model reads). Cases are plain entities, so BabyCode can show them. The text the model reads (`view`) is cliffhanger source, no prose: a `message` case is the constructor line of its target (`membrane::Chat:main:message:<id> = ChatMessage(text: "...", at: ..., via: "...")`); an `error` case is the text of the pack when it is the model's own, then the state line (`Phase:<Class>.failed = {"<prop>": "<reason>"}`); a `refused` case is the constructor line of its target, then `<target>.refused = "<reason>"`; a `future` case is its constructor line, then `<target>.reason = "<reason>"`. The line of the case in the pile (`line`) is its state line, or for a message its constructor line. A message case has no reason. A case is closed when its target stops failing or its message is answered; there is no dismiss verb. The same target that fails again opens the same case again.

| kind | opened by | closed when |
|---|---|---|
| `error` | an entity of class `Error` (`instances('Error')`): one case per property in its `failed`, the reason is `failed[prop]` | that property is no longer in `failed` |
| `future` | a `Future` whose `state` is `failed` (the reason is its `reason`) | the Future is not `failed` (a Future never runs again once failed, so this case stays open; it is shown once and not asked again while its view is the same) |
| `refused` | an entity that carries `refused` and is not itself an `Error` (an entity whose property failed carries a receipt too, and is the `error` case), a write that was refused (below) | `refused` is cleared |
| `message` | a person's message in `Chat:main.unanswered` | it is no longer there (the chat answered it) |

What the `refused` finder can and cannot see. It reads `refused` of every LOADED entity (`instances('Entity')`), except `Future`, `Request` and `Case`. A receipt is written without waking its readers, so the finder is read again once a minute (`Mind.tick`, a proposal, not approved); a refusal is seen within that minute. An entity the engine has evicted from memory, a receipt that was cleared in between, and the refusals of a peer's entities are not seen. A refused PACK text is not a case of its own: it comes back to the model as the result of its `define` (below).

What a case carries: the Python of the model's own pack that holds the failing getter (`pack_text`: `c1f_to_py` of its c1f, less the `PACK` and `IMPORT` lines the seat wrote), the target's own values (every property it holds but `parents`, `failed` and `refused`; a message case also leaves out `prev` and `next`, the links to the neighbouring messages: through them the model would read its own earlier replies and answer the old question again), and the lines above.

### The pile and the default watcher
The open cases are the PILE: what no phase covers. `Mind:main` (made at the start) keeps the finders and the queue (`queue`: the open cases, oldest first) and the pause after a failed answer; the model is asked by `Phase:default` (docs/phase.md, "The default watcher"), a factory whose invocations are class `Default`: one invocation per pile that was not asked yet, one at a time. A pile is asked again only when it is not the same pile (the signature of the open cases and their views is kept in the invocation's `args`); a failed answer is asked again after the pause (1, 2, 4 ... 256 s, then 900 s: the reactor's numbers, copied, proposals, not approved).

The page of an invocation says what the model has and what it is for: the pile, a line for each open case (`kind target: reason`), the first one in full, which lines are new since the last ask, the classes the model made and what the engine said of each, as source (a refused text is the class as the model wrote it, in Python, then `Pack:<class>.error = "<reason>"`; a class that loaded is `Pack:<class>.loaded = True`). Its one slot is `phase` (a class in Python: the seat transpiles it, writes `Pack:<class>.text` with a `PACK <class> 1` line and the `IMPORT`s in front, the engine checks it; a text the transpiler refused, or the engine, is shown in the next page with the reason): the default watcher only defines. An ask that was out when the seat restarted is lost, and the pile is asked again; an ask out to a model the chat has left is lost the same way.

The system text is the base's, 199 characters (before this change the mind's was 1605 characters and named seven tools); the page names the two slots. There are no help pages.

### What a case teaches
An `error` case of the model's own making (its target is of a class the model made, `Made:`) is not shown to the default watcher at once. It first goes through ONE phase, `Phase:teach` (class `Teach`, packs/mind.c1f): one invocation for each such case (`Phase:Teach:<case key>`), whose page is the case as source (`view`) and whose one slot is `lesson` (text). A setter on `lesson` makes the `SemText` `Lesson:<case key>` from it, and only then is the case in `Mind.queue` (a case that was taught, or whose Teach run was answered in any way, is queued: a refusal of the Teach run does not hold the case back). A class the engine refused (`Made:<class>` with an `error`, or a text with a `problem`) is taught the same way, one `Teach` invocation for each refusal (`Phase:Teach:x-<class>-<the time it was made>`, a new refusal of the class is a new run), whose page is the class as the model wrote it (Python) and the `Pack:<Class>.error = "<reason>"` line; the refusal is not part of `Mind.sig` (the pile is not asked again about it) until its lesson is written or its Teach run was answered in any way. Errors of the engine's own getters (`Request.*`) and every other kind are queued at once. The default watcher's page then carries, under the first case, the lessons nearest it: the first case's source is the text of the `SemText` `CaseBody:main`, and its `recall` rows that are lessons (`Lesson:*`) are the lines under `LESSONS`. A class answered again under the same name has its `Made` written again (the text, the refusal, the time), so its line shows the latest refusal and the pile is asked again.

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
