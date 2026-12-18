# The Reactor class: the reactive I

Status: in progress on the branch `reactor-doc` (operator, 2026-12-17 and 2026-12-18). BUILT in `membrane/packs/reactor.c1f` (specs `tests/specs/reactor.json`): the stack, `edit` (`picks`), the reply, `IN`, `OUT` and `SET` with `old -> new` (IN and OUT are tested on a host, `seat-tests/tests/reactor_in_out_1143.rs`), a reasoned ref to a missing entity. a pack as a target (`seat-tests/tests/reactor_in_out_1143.rs`). NOT built: the peer that asks the model, the pack list entry. The earlier build is on the branch `i-editor` (`membrane/packs/head.c1f`) and carries pieces that were never asked for; this page is the design to build from.

An entity that carries the class `Reactor` is served by a model: the entity is "reactive". It is the same idea as `I`, for any entity.

## What the model gets

ONE target at a time, serialized, and nothing else. The target starts as the reactor entity itself.

- **An entity** is shown as `IN` (its getters: what flows into the model), `OUT` (its setters: the slots the model fills, with the setter's comment) and `SET` (its stored values). A field that changed since the model was last asked (`turn_at` stamps `seen`) is listed again on a `CHANGED` line as `[name, "old -> new"]`, so the model sees what moved.
- **A class** is its pack: the target `Pack:<name>` (docs/cliffvm.md, "Pack entities"), shown as `SET` of `text` (the c1f), `loaded` and `error` (the loader's reason, kept while the old text still runs). A reply `[["text", "<c1f>"]]` loads it.
- The model is asked when what it is shown changes, and only then: an idle reactor costs nothing.

## What the model answers

Its whole reply is the target changed: a list of `[slot, value]`. An empty reply means unchanged. A class is a pack text; it is compiled, and a refused text shows as `error` on the next turn (`CHANGED`), until it compiles or the reply is empty. There is no loop guard; pausing the seat is the stop.

## The one tool: `edit(target, context)`

`edit` switches the target. Edits stack like method calls: each `edit` pushes a frame `{target, context}` on the reactor's `stack`; an applied reply or an empty reply pops to the frame below. The reactor entity is the bottom frame. `context` is a note the model writes to itself, shown at the top of the turn.

## A reasoned ref in a field creates

A field of the target (the reactor entity itself, or any entity it is editing) holds a reasoned ref: `{"$ref": "<eid>", "why": "<what it is for>"}` (docs/cliffvm.md, "reasoned reference"), or a list of them. When `<eid>` does not exist (`absent`) or has not answered yet (`pending`), the ref opens create mode on it: a frame with the ref's `why` as its context is pushed (the last one listed ends on top). The model answers on that frame with its `[slot, value]` list, and the entity exists when that write is accepted. Opening the frame makes nothing; a ref to what exists opens nothing.

The ref is the only link: nothing is written on the created entity, and a reference holds what it points at alive. A ref in a field is shown with the state of what it points at (`absent`, `pending`, or its values) and its `why`, so the model sees the entities it asked for and sees them change.

## What is not here

No `FOLLOWING`, no `told` marker, no registry of reactor ids, no `Talk` or `Work`: they were added to the first build without being asked. The numbers (stack depth, sizes of what a reply may write) are the operator's to set; none is set here.

## Where it runs

A peer serves the reactors, with its own peer pack (docs/c1f-layers.md, "A peer pack"): `NS head`, `IMPORT` of the seat pack it reads, `EXPORT Reactor`. The behaviour (the prompt, the stack, applying a reply) is c1f; the peer only carries the model call.
