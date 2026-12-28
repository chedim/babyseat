# phase (the operator's "stage"): a step the model's intelligence moves into (first slice, #1143)

Built (this slice): the pack `membrane/packs/phase.c1f` (the name `phase` is a proposal, not approved), the hook in `mind` that lets a phase take a case, and `seat-tests/tests/phase_1143.rs` (in-process, FAKE model: nothing is inferred). The class is `Phase`, not `Stage`: `Stage:<name>` is the reactor's table of stages (docs/stage-machine.md), a different thing; the name `Phase` is a proposal, not approved. Design context: docs/mind.md and docs/time.md.

The idea (the operator's, 12-27): what the model needs to know about a process lives in the pipeline, not in the model. A **phase** is an ordinary class: a getter that looks back (what is in hand, what the model is shown), ONE model call, a setter that looks forward (what the answer does), and a getter that says whether the step worked. The strong model writes a phase once, after a case that no phase fits has woken it; a small model then runs it every time. Nothing here is a router or a registry: a phase is found the way every class is, and what one phase writes is what the next phase's `when` reads.

## Design, not built (operator, 2026-12-27): a phase is a temporal bridge from getters to setters

Status: design, branch `main` (the routing paragraph was corrected 12-27: the first draft dropped the target argument by mistake). What is below this section is the first slice that IS built (a class with `when`, `page`, `answer`, `done`); this design replaces it, and the built slice goes when this one is built.

A **phase** is a bridge across time between two sets:
- **`reads`**: a set of getters. They are the past and the present; their current values are the page the model is shown.
- **`writes`**: a set of setters. They are the future; their signatures are what the model fills in, and its answer is calls on them.
- **The bridge**: ONE model call, from the values of `reads` to calls on `writes`.

A phase has no code of its own and no free `answer` text to parse: it says what is looked at and what may be done, and the page is rendered from those two lists. The model writes a phase by choosing the two lists (the index of what the graph can do is the list of its setters and getters, and a phase is made of them).

**Routing is the old one, and delivery is free.** As in docs/stage-machine.md, every call of a phase carries its last argument: the phase that receives its result (empty = the phase's `default`), one of the phase's `exits`. What cliffhanger makes free is the delivery: the result is an ordinary write onto the target phase's `input`, a setter of the target runs on it, and that is all (no seat code that routes). A phase nothing was written to is not asked.

**No tools.** In this mode the model has no `query`/`read`/`write`/`run`/`say`/`define`; it gets a page and answers with calls on the `writes` of the phase. Writing a new phase is itself a phase (its setter makes a phase), the first one the pack ships: it takes any case no phase takes. The reply to a person is a setter on the chat in some phase's `writes`, not a tool.

**Cases.** A case stays the entity that `mind` makes from a failed property (docs/mind.md); the open decisions are below.

**Not decided** (each is the operator's): what `when` is (my lean: the getters of `reads` hold); what `done` is (a getter among the reads that the setters change); how a set of cases becomes one page (a phase reads all open cases its `when` holds for: one ask per wake, not per case); whether an unhandled kind wakes the strong model at all; the one model per phase.

## The base class `Phase`
`Phase:<name>` is an entity of class `Phase`; a phase is made by writing a class of its own (`define`, docs/mind.md) and adopting that entity. The model's class comes first in the entity's class list and `Phase` behind it, so the model overrides only what changes and `super.<prop>` reaches the base, as for every class it makes (docs/cliffvm.md, "multi-class": the class list is searched nearest first, the first `WHEN` that holds wins, an `ELSE` ends the search).

| property | kind | the base gives | a phase overrides it to say |
|---|---|---|---|
| `hand` | getter | the case `mind` has chosen to ask next (`Mind:main.cand`) | (not overridden: the case in hand) |
| `when` | getter | `False`: the base takes nothing | whether this phase takes the case in hand (read `hand`: `${this.hand}['kind']`, `['target']`, `['reason']`) |
| `page` | getter | the plain case page of `mind` (`Case.view`) | what the model is shown for this step |
| `answer` | property | written by `mind` with `{text, case}` when the model's answer arrives | (a phase's setter on `answer` is its `apply`) |
| `apply` | setter on `answer` | none: a phase with no setter does nothing with the answer | the writes the answer makes |
| `done` | getter | `None` until there is an answer, then an `Error` saying the phase has no check | `True` when the step worked, else `Error('<why>')` |

`done` is the check, written by the phase. A `done` that falls through is not a null: it is `Error(<reason>)`, so the phase entity carries the class `Error` and `failed['done']`, and `mind`'s own finder opens a case for it (docs/mind.md, "Cases": an entity of class `Error`) that wakes the strong model. Nothing new makes that case.

## How `mind` uses it
`Mind.phase` is the phase that takes the case in hand: among the `Phase` entities whose `when` holds, the first by entity id (a proposal, not approved: see "Not decided"). A phase whose `when` or `page` is an `Error` is skipped (it shows up as a case of its own; it never stops `mind` from asking). `Mind.want` carries the phase's `page` in place of the case's view (the case's view is still what `sent` compares, so a case is not asked twice in the same view). The ask is `mind`'s own: ONE `LlmRequest`, the server and settings of `Chat:main`, the same seven tool entities, so a phase's model can still `query`, `read`, `write` and `run`. When the answer arrives (and is not an error) `mind` writes `answer` of the phase that was asked, `{text, case}`, and the phase's setter on `answer` runs its writes. The calls the answer made (tool calls) go through `mind`'s `Call` entities as before.

## An example (a class the model would define; c1f)
```
IMPORT phase 1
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
adopted by `Phase:fixbox`. The first time such a case came, the model had no phase and was woken with the plain page; after `define` the same kind of case is asked with this page, and a small model can answer it.

## Not decided (nothing of it is built; the fork's views are in the report of the change)
- **Routing**: which phase takes a case when several `when`s hold. The class-list rule orders the classes of ONE entity; it does not choose between two entities. `Mind.phase` takes the first by entity id: a tie-break, a proposal, not approved.
- **The banner map** (standing capabilities text), **the model per phase** (a phase's own `server`; today every phase uses the chat's), **pruning unused phases**, and **what `page` shows for an unknown case beyond the plain page**.

## Tests
`seat-tests/tests/phase_1143.rs`: a phase that holds takes the case and the model is asked with its page; the answer goes through `apply` and `done` closes the step; a `done` that falls through opens a case; a subclass made by `define` in a fake answer overrides only `page` and `apply` and runs; a phase that does not hold is not asked; a phase whose `when` fails does not stop `mind`.
