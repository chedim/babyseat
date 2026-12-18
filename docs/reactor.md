# The Reactor class: the reactive I

Status: in progress on the branch `reactor-doc` (operator, 2026-12-17 and 2026-12-18). BUILT in `membrane/packs/reactor.c1f` (specs `tests/specs/reactor.json`): the stack, `edit` (`picks`), the reply, `IN`, `OUT` and `SET` with `old -> new` (IN and OUT are tested on a host, `seat-tests/tests/reactor_in_out_1143.rs`), a reasoned ref to a missing entity, a pack as a target (same test file), and the ask through the model peers (`llm_peer`; `seat-tests/tests/reactor_ask_1143.rs`). NOT built: the pack list entry. The earlier build is on the branch `i-editor` (`membrane/packs/head.c1f`) and carries pieces that were never asked for; this page is the design to build from.

An entity that carries the class `Reactor` is served by a model: the entity is "reactive". It is the same idea as `I`, for any entity.

## What the model gets

ONE target at a time, serialized, and nothing else. The target starts as the reactor entity itself.

- **An entity** is shown as `IN` (its getters: what flows into the model), `OUT` (its setters: the slots the model fills, with the setter's comment) and `SET` (its stored values). A field that changed since the model was last asked (`turn_at` stamps `seen`) is listed again on a `CHANGED` line as `[name, "old -> new"]`, so the model sees what moved.
- **A class** is its pack: the target `Pack:<name>` (docs/cliffvm.md, "Pack entities"), shown as `SET` of `text` (the c1f), `loaded` and `error` (the loader's reason, kept while the old text still runs). A reply `[["text", "<c1f>"]]` loads it. A pack target also shows `HELP`: the text of `Help:c1f`, how to write c1f, so the model knows the language it is writing.
- The model is asked when what it is shown changes, and only then: an idle reactor costs nothing.

A chat is a Reactor by carrying the class (`parents` has `cls:reactor`): its `IN` then holds `unanswered`, the text of the last person message while it is unanswered (empty once it is answered, so the model is not asked about its own reply).

## What the model answers

Its whole reply is the target changed: a list of `[slot, value]`. An empty reply means unchanged. A class is a pack text; it is compiled, and a refused text shows as `error` on the next turn (`CHANGED`), until it compiles or the reply is empty. There is no loop guard; pausing the seat is the stop.

A reply that is not a list of `[slot, value]` pairs (a JSON object, a number, prose) applies nothing and counts as an empty reply: the round closes and the frame pops. The reactor never stays open on an answer it cannot use. The model is told: the next prompt carries a line `YOUR LAST ANSWER COULD NOT BE USED (it must be a list of [slot, value] pairs or a call of edit to a different entity): <what it wrote>`, and a prompt that carries it differs from the one before, so the model is asked again. The line goes with the next applied answer (usable or `[]`). An answer that is empty, a list of pairs, or has a call of `edit` to a DIFFERENT entity than the target is usable; a call of `edit` to the target itself pushes nothing and is unusable.

A property that appears on the target after the model was asked (the first message of a chat that had none) is a change like any other: it shows in the values and the model is asked again.

The engine's own `refused` note (written on an entity when one of its writes is refused) is the reactor's machinery too: it is not shown to the model, so a refused write does not change what is shown and never asks again.

## The one tool: `edit(target, context)`

The prompt's `TARGET` line says the model is editing that entity now: it answers with that entity's slots, and calls `edit` only to go to a different one.

The ask offers it to the model as a function tool (`LlmTool:<rid>:0`, listed in the request's `tools`; `target` and `context` are strings). The answer's `tool_calls` hold the model's calls, each `{name, arguments}` (`arguments` an object or its JSON text): every call named `edit` pushes a frame `{t: target, c: context}`, in the order given, after the frame that was answered is popped; the reply's text, if any, is still applied to the target it was about. A call of another name is ignored. The tool node is retired with the round.

`edit` switches the target. Edits stack like method calls: each `edit` pushes a frame `{target, context}` on the reactor's `stack`; an applied reply or an empty reply pops to the frame below. The reactor entity is the bottom frame. `context` is a note the model writes to itself, shown at the top of the turn.

## A reasoned ref in a field creates

A field of the target (the reactor entity itself, or any entity it is editing) holds a reasoned ref: `{"$ref": "<eid>", "why": "<what it is for>"}` (docs/cliffvm.md, "reasoned reference"), or a list of them. When `<eid>` does not exist (`absent`) or has not answered yet (`pending`), the ref opens create mode on it: a frame with the ref's `why` as its context is pushed (the last one listed ends on top). The model answers on that frame with its `[slot, value]` list, and the entity exists when that write is accepted. Opening the frame makes nothing; a ref to what exists opens nothing.

The ref is the only link: nothing is written on the created entity, and a reference holds what it points at alive. A ref in a field is shown with the state of what it points at (`absent`, `pending`, or its values) and its `why`, so the model sees the entities it asked for and sees them change.

## What is not here

No `FOLLOWING`, no `told` marker, no registry of reactor ids, no `Talk` or `Work`: they were added to the first build without being asked. The numbers (stack depth, sizes of what a reply may write) are the operator's to set; none is set here.

## Where it runs

The Reactor asks the model through the model peers (`graphlink-claude`, `-openai`, `-anthropic`), by the pack `llm_peer` (the seat reads the peer's reply and keeps one answer on the request). It has no peer of its own. `Reactor.server` is the namespace of the model peer; the owner sets it, there is no default. The owner's three fields (`server`, `settings`, `how`) are not part of what the model is shown. `Reactor.how` is the instruction the model is given with every request, as a `system` message before the prompt (what a reply looks like, what the entity is for): the owner's text, none when it is not set. `Reactor.settings` is what the model peer needs with every request (`max_new`, for `membrama`): the owner's, copied onto the request unchanged, no default.

When what the model is shown changes (the target, the note or the stored values; not the `CHANGED` line), the Reactor writes `LlmMsg:<rid>:0` (`role` user, `content` the prompt) and `LlmRequest:<rid>` (`server`, `messages`) and keeps the id as `open`. While a request is `open` nothing more is asked. The answer of the request (`LlmRequest.answer`, state `done`) is the reply: it is applied as above, the request and its message are retired and `open` is cleared; the next change asks again. An answer in the state `error` is not a reply: it stays on the request, which stays open.
