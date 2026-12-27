# stage: a step the model's intelligence moves into (first slice, #1143)

Built (this slice): the pack `membrane/packs/stage.c1f` (the name `stage` is a proposal, not approved), the hook in `mind` that lets a stage take a case, and `seat-tests/tests/stage_1143.rs` (in-process, FAKE model: nothing is inferred). Design context: docs/mind.md and docs/time.md.

The idea (the operator's, 12-27): what the model needs to know about a process lives in the pipeline, not in the model. A **stage** is an ordinary class: a getter that looks back (what is in hand, what the model is shown), ONE model call, a setter that looks forward (what the answer does), and a getter that says whether the step worked. The strong model writes a stage once, after a case that no stage fits has woken it; a small model then runs it every time. Nothing here is a router or a registry: a stage is found the way every class is, and what one stage writes is what the next stage's `when` reads.

## The base class `Stage`
`Stage:<name>` is an entity of class `Stage`; a stage is made by writing a class of its own (`define`, docs/mind.md) and adopting that entity. The model's class comes first in the entity's class list and `Stage` behind it, so the model overrides only what changes and `super.<prop>` reaches the base, as for every class it makes (docs/cliffvm.md, "multi-class": the class list is searched nearest first, the first `WHEN` that holds wins, an `ELSE` ends the search).

| property | kind | the base gives | a stage overrides it to say |
|---|---|---|---|
| `hand` | getter | the case `mind` has chosen to ask next (`Mind:main.cand`) | (not overridden: the case in hand) |
| `when` | getter | `False`: the base takes nothing | whether this stage takes the case in hand (read `hand`: `${this.hand}['kind']`, `['target']`, `['reason']`) |
| `page` | getter | the plain case page of `mind` (`Case.view`) | what the model is shown for this step |
| `answer` | property | written by `mind` with `{text, case}` when the model's answer arrives | (a stage's setter on `answer` is its `apply`) |
| `apply` | setter on `answer` | none: a stage with no setter does nothing with the answer | the writes the answer makes |
| `done` | getter | `None` until there is an answer, then an `Error` saying the stage has no check | `True` when the step worked, else `Error('<why>')` |

`done` is the check, written by the stage. A `done` that falls through is not a null: it is `Error(<reason>)`, so the stage entity carries the class `Error` and `failed['done']`, and `mind`'s own finder opens a case for it (docs/mind.md, "Cases": an entity of class `Error`) that wakes the strong model. Nothing new makes that case.

## How `mind` uses it
`Mind.stage` is the stage that takes the case in hand: among the `Stage` entities whose `when` holds, the first by entity id (a proposal, not approved: see "Not decided"). A stage whose `when` or `page` is an `Error` is skipped (it shows up as a case of its own; it never stops `mind` from asking). `Mind.want` carries the stage's `page` in place of the case's view (the case's view is still what `sent` compares, so a case is not asked twice in the same view). The ask is `mind`'s own: ONE `LlmRequest`, the server and settings of `Chat:main`, the same seven tool entities, so a stage's model can still `query`, `read`, `write` and `run`. When the answer arrives (and is not an error) `mind` writes `answer` of the stage that was asked, `{text, case}`, and the stage's setter on `answer` runs its writes. The calls the answer made (tool calls) go through `mind`'s `Call` entities as before.

## An example (a class the model would define; c1f)
```
IMPORT stage 1
IMPORT shop 1
FixBox.when getter: ${this.hand}['kind'] == 'error' and ${this.hand}['target'] == 'Box:1'
FixBox.page getter: 'Box:1 cannot price: its count n is 0. Answer with the count, a number, and nothing else.'
FixBox.answer on-setter fixbox-apply:
  WHEN this.answer != None:
    Box:1.n = num(strip(str(this.answer['text'])))
FixBox.done getter:
  WHEN this.answer == None: None
  ELSE WHEN ${'Box:1'}['price'] is Num: True
  ELSE: Error('fixbox: Box:1 still has no price after the answer')
```
adopted by `Stage:fixbox`. The first time such a case came, the model had no stage and was woken with the plain page; after `define` the same kind of case is asked with this page, and a small model can answer it.

## Not decided (nothing of it is built; the fork's views are in the report of the change)
- **Routing**: which stage takes a case when several `when`s hold. The class-list rule orders the classes of ONE entity; it does not choose between two entities. `Mind.stage` takes the first by entity id: a tie-break, a proposal, not approved.
- **The banner map** (standing capabilities text), **the model per stage** (a stage's own `server`; today every stage uses the chat's), **pruning unused stages**, and **what `page` shows for an unknown case beyond the plain page**.

## Tests
`seat-tests/tests/stage_1143.rs`: a stage that holds takes the case and the model is asked with its page; the answer goes through `apply` and `done` closes the step; a `done` that falls through opens a case; a subclass made by `define` in a fake answer overrides only `page` and `apply` and runs; a stage that does not hold is not asked; a stage whose `when` fails does not stop `mind`.
