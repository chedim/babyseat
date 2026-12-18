# The Reactor class: the reactive I

Status: designed (operator, 2026-12-17 and 2026-12-18), NOT built. In progress on the branch `reactor-doc`. The earlier build is on the branch `i-editor` (`membrane/packs/head.c1f`) and carries pieces that were never asked for; this page is the design to build from.

An entity that carries the class `Reactor` is served by a model: the entity is "reactive". It is the same idea as `I`, for any entity.

## What the model gets

ONE target at a time, serialized, and nothing else. The target starts as the reactor entity itself.

- **An entity** is shown as `IN` (its getters: what flows into the model), `OUT` (its setters: the slots the model fills, with the setter's comment) and `SET` (its stored values). Every field also shows its last change as `old -> new`, so the model sees what moved since it last looked.
- **A class** is shown as its getters and setters (one class per pack, `Pack:<Class>`).
- The model is asked when what it is shown changes, and only then: an idle reactor costs nothing.

## What the model answers

Its whole reply is the target changed: a list of `[slot, value]`. An empty reply means unchanged. A class is a pack text; it is compiled and the errors go back to the model until it compiles or the reply is empty. There is no loop guard; pausing the seat is the stop.

## The one tool: `edit(target, context)`

`edit` switches the target. Edits stack like method calls: each `edit` pushes a frame `{target, context}` on the reactor's `stack`; an applied reply or an empty reply pops to the frame below. The reactor entity is the bottom frame. `context` is a note the model writes to itself, shown at the top of the turn.

## A reasoned ref in a field of the reactor creates

The reactor entity holds a reasoned ref in one of its own fields: `{"$ref": "<eid>", "why": "<what it is for>"}` (docs/cliffvm.md, "reasoned reference"). When `<eid>` does not exist, the ref reads `absent`; that makes the missing entity the model's next target, with the `why` as its context, and the model creates it by answering with its `[slot, value]` list. The ref is the only link: nothing is written on the created entity, and the reactor holds what it points at alive.

A ref in a field is shown with the state of what it points at (`absent`, `pending`, or its values) and its `why`, so the model sees the entities it asked for and sees them change.

## What is not here

No `FOLLOWING`, no `told` marker, no registry of reactor ids, no `Talk` or `Work`: they were added to the first build without being asked. The numbers (stack depth, sizes of what a reply may write) are the operator's to set; none is set here.

## Where it runs

A peer serves the reactors, with its own peer pack (docs/c1f-layers.md, "A peer pack"): `NS head`, `IMPORT` of the seat pack it reads, `EXPORT Reactor`. The behaviour (the prompt, the stack, applying a reply) is c1f; the peer only carries the model call.
