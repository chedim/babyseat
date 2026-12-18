# The Reactor class: the reactive I

Status: in progress on the branch `reactor-doc` (operator, 2026-12-17 and 2026-12-18). BUILT in `membrane/packs/reactor.c1f` (specs `tests/specs/reactor.json`): the stack, `edit` and `return`, `IN`, `OUT` and `SET` with `old -> new` (IN and OUT are tested on a host, `seat-tests/tests/reactor_in_out_1143.rs`), a reasoned ref to a missing entity, a pack as a target (same test file), and the ask through the model peers (`llm_peer`; `seat-tests/tests/reactor_ask_1143.rs`). NOT built in the repo: the chat pack posting the entity's `report` as the chat's message (Memo's own chat pack does it with `Chat.report`; the repo's `chat.c1f` has no `post` yet), the pack list entry; the out-of-turn glue (a person's message that arrives while a turn runs). The earlier build is on the branch `i-editor` (`membrane/packs/head.c1f`) and carries pieces that were never asked for; this page is the design to build from.

An entity that carries the class `Reactor` is served by a model: the entity is "reactive". It is the same idea as `I`, for any entity.

## What the model gets

ONE target at a time, serialized, and nothing else. The target starts as the reactor entity itself.

- **An entity** is shown as `IN` (its getters: what flows into the model), `OUT` (its setters: the slots the model fills, with the setter's comment) and `SET` (its stored values). A field that changed since the model was last asked (`turn_at` stamps `seen`) is listed again on a `CHANGED` line as `[name, "old -> new"]`, so the model sees what moved.
- **A class** is its pack: the target `Pack:<name>` (docs/cliffvm.md, "Pack entities"), shown as `SET` of `text` (the c1f), `loaded` and `error` (the loader's reason, kept while the old text still runs). A reply `[["text", "<c1f>"]]` loads it. A pack target also shows `HELP`: the text of `Help:c1f`, how to write c1f, so the model knows the language it is writing.
- The model is asked when what it is shown changes, and only then: an idle reactor costs nothing.

A chat is a Reactor by carrying the class (`parents` has `cls:reactor`): its `IN` then holds `unanswered`, the text of the last person message while it is unanswered (empty once it is answered, so the model is not asked about its own reply).

## What the model answers

The model answers with a call of one of two tools, and nothing else; its text is not read. The first call of `edit` or `return` in the answer is the answer, later calls are ignored.

- **`edit(target, context)`** is a function call into another entity: it pushes a frame `{t: target, c: context}` on the reactor's `stack` and leaves the frame it was called from below it, waiting. `context` is a note the model writes to itself, shown at the top of the turn. An `edit` of the target itself pushes nothing and is unusable.
- **`return(slots, report)`** is the function's return: `slots` (an object, `{slot: value}`, may be empty) is set on the target, only for names the target holds or has a setter for (the `IN`/`OUT` it was shown: a name it does not have is never made), the frame pops, and `report` (text) is the return value. A class is a pack text; it is compiled, and a refused text shows as `error` on the next turn (`CHANGED`), until it compiles.
  - **To the caller:** each frame keeps its own conversation `m`, the messages after its first prompt. An `edit` appends the model's call to the caller's `m` (an assistant message with `tool_calls`); when the callee returns, its `report` is appended to the caller's `m` as the tool result (a `tool` message), and the caller is asked again, so the model sees its own call and what came back, like a function call.
  - **To the entity:** the bottom frame (the reactor entity itself) hands its `report` to the entity: it is written as `Reactor.report` `{id, text}`. A chat is such an entity, and the chat pack posts its `report` as the reactor's message. So a long job is one chain of calls, and only the last `report` reaches the chat.

The `return` of a frame whose slots hold a reasoned ref to something absent or pending opens create mode (below) after the pop.

An answer with no call of `edit` to a different entity and no call of `return` (prose, a list, nothing) applies nothing, pops nothing and is unusable. The model is told: the next prompt carries a line `YOUR LAST ANSWER COULD NOT BE USED (call return(slots, report) to finish, or edit(target, context) to go to a different entity): <what it wrote>`, and a prompt that carries it differs from the one before, so the model is asked again. The line goes with the next applied answer. There is no loop guard; pausing the seat is the stop.

A property that appears on the target after the model was asked (the first message of a chat that had none) is a change like any other: it shows in the values and the model is asked again.

The engine's own `refused` note (written on an entity when one of its writes is refused) is the reactor's machinery too: it is not shown to the model, so a refused write does not change what is shown and never asks again.

## The two tools

The ask sends, in order: the owner's `how` (system), the frame's prompt (user; what the target is NOW, built again at every ask), then the frame's own conversation `m`; and it offers both tools (`LlmTool:<rid>:0` is `edit`, `LlmTool:<rid>:1` is `return`, both listed in the request's `tools`). `arguments` is an object or its JSON text. The prompt's `TARGET` line says the model is editing that entity now. The messages and the tool nodes of a round are retired with it.

**The model log.** Before a round is retired, the reactor appends one line to `reactor-model.log` in the seat's folder (a `File` write with `append`, `docs/c1f-stdlib.md`): `{at, id, messages, tools, answer}`, the messages and tool specs exactly as the model got them and the raw reply (`text`, `calls`). Nothing else keeps them: the nodes are gone after the apply.

A round is asked when what the model is shown has changed since the last ask, except that the told-line of an unusable answer going away (an applied answer clears it) is not a change: a usable answer that leaves everything else as it was ends the asking.

## A reasoned ref in a field creates

A field of the target (the reactor entity itself, or any entity it is editing) holds a reasoned ref: `{"$ref": "<eid>", "why": "<what it is for>"}` (docs/cliffvm.md, "reasoned reference"), or a list of them. When `<eid>` does not exist (`absent`) or has not answered yet (`pending`), the ref opens create mode on it: a frame with the ref's `why` as its context is pushed (the last one listed ends on top). The model answers on that frame with `return(slots, report)`, and the entity exists when that write is accepted. Opening the frame makes nothing; a ref to what exists opens nothing.

The ref is the only link: nothing is written on the created entity, and a reference holds what it points at alive. A ref in a field is shown with the state of what it points at (`absent`, `pending`, or its values) and its `why`, so the model sees the entities it asked for and sees them change.

## What is not here

No `FOLLOWING`, no `told` marker, no registry of reactor ids, no `Talk` or `Work`: they were added to the first build without being asked. The numbers (stack depth, sizes of what a reply may write) are the operator's to set; none is set here.

## Where it runs

The Reactor asks the model through the model peers (`graphlink-claude`, `-openai`, `-anthropic`), by the pack `llm_peer` (the seat reads the peer's reply and keeps one answer on the request). It has no peer of its own. `Reactor.server` is the namespace of the model peer; the owner sets it, there is no default. The owner's three fields (`server`, `settings`, `how`) are not part of what the model is shown. `Reactor.disabled` is a list of the owner's other field names that do not exist for the Reactor (a chat lists its own bookkeeping, `last`, `last_reply_at`, `post`): a disabled field is not in `IN`, `SET` or `OUT`, a `return` cannot set it, and a change of it never makes the Reactor ask again. `Reactor.how` is the instruction the model is given with every request, as a `system` message before the prompt (what a reply looks like, what the entity is for): the owner's text, none when it is not set. `Reactor.settings` is what the model peer needs with every request (`max_new`, for `membrama`): the owner's, copied onto the request unchanged, no default.

When what the model is shown changes (the target, the note or the stored values; not the `CHANGED` line), the Reactor writes `LlmMsg:<rid>:0` (`role` user, `content` the prompt) and `LlmRequest:<rid>` (`server`, `messages`) and keeps the id as `open`. While a request is `open` nothing more is asked. The answer of the request (`LlmRequest.answer`, state `done`) is the reply: it is applied as above, the request and its message are retired and `open` is cleared; the next change asks again. An answer in the state `error` is not a reply: it stays on the request, which stays open.
