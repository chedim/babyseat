# The stages as a state machine the model steers

Status: design, not built (branch `reactor-doc`; operator, 2026-12-26). What is built is the fixed order of docs/reactor.md: `think`, `examine`, `predict`, `edit`, `fork`, `learn`, `advance`, with `hold` and `release` between, and `say` as a jump-in when someone is owed an answer, followed by `think`. This page changes who picks the next stage, not what a stage is.

## The idea

Each stage **offers the model only its allowed exits**, and the model names one of them at the end of its answer. The seat enforces the list: an answer that names a stage that is not offered is refused, with the list in the refusal. The table of stages and exits is plain data, entities the model can read.

- **A stage entity.** `Stage:<name>` has `exits` (the stages that may follow it, in order) and `default` (the first of them: today's successor). The table that reproduces today's order: `think` exits `[examine]`, `examine` `[predict]`, `predict` `[edit]`, `edit` `[fork]`, `fork` `[hold, learn]`, `hold` `[release, learn]`, `release` `[learn]`, `learn` `[advance]`, `advance` `[think]`. With this table nothing changes.
- **The question lists the exits.** The last line of a stage's question is `Next stage (one of: <exits>; empty is <default>):`. It is the model's only choice, so a small model has one short list, and a table with one exit shows no line at all.
- **The answer carries one small field.** The answer of a stage is the list of calls as now plus one optional text after it, the next stage's name; empty (or absent) is the default. The seat reads it after it has taken the calls.
- **The seat enforces.** A name that is not in `exits` of the stage is a refused answer: nothing of it is applied, and the refusal says `the next stage is one of: <exits>`. This is the same kind of refusal as a malformed answer (docs/reactor.md, "A refused answer is not asked again"): it is told in the next question of that stage, kept in `smist`.
- **Restricting is the safety.** Because a stage only ever offers a few exits, `predict` before `edit` stays when `edit` is not an exit of `think` or `examine`: the model cannot skip the stage that says what it expects before it acts. Which stages may be skipped is a property of the table, not a rule in the code.
- **`say` stays a jump-in.** When someone is owed an answer the next stage is `say` whatever the table says, and after it `think` (docs/reactor.md, "A person who writes is answered at the next stage"): the person is never made to wait for a model that chose a long path. `say` has no exits of its own.
- **Loop safety is a rule about the table.** A stage already visited in the loop is not offered again unless the table lists it as an exit of the stage that is current (a repeat, like `examine` after `examine`, is therefore a table entry and not a model whim). The loop ends at `advance`, as now.
- **What changes for a small model.** Nothing: it leaves the field empty, the default is today's order, and a table with one exit per stage asks it nothing more. A larger model may use the exits it is offered: `think` to `edit` where the table allows it, `examine` again where it allows it.

## What is data and what is code

The table is entities (`Stage:<name>`), read by the question and by the refusal; the loader of the next stage is a getter over them (`Reactor.snext`: the named exit when it is offered, else the default). Reprogramming the table (the model writing `exits` of a stage) is **later and flagged**: it is the same power as editing the loop itself, and it would go through the same write path as any entity, with its own refusal (a table with a stage that has no way to `advance` is refused).

## Open decisions

1. **Where does the answer name the next stage?** The pick: one extra text after the list of calls, in the same JSON answer, `[[calls...], "<stage>"]`. The other way is a call of its own (`["next", "<stage>"]`) in the list; it is easier for the model and harder to refuse separately. The pick keeps the calls untouched.
2. **What is offered when the table has one exit?** The pick: nothing (no line), so a small model's question does not grow.
3. **May a stage exit to itself?** The pick: no by default (a repeat is a table entry that names the stage in its own `exits`, off in the first table), so a model cannot hold the loop on one stage.
4. **Do `hold` and `release` stay conditional?** The pick: yes, as now: they are exits of `fork` that the seat offers only when something is pending or held (the table lists them; the seat filters by the condition it already has), so the table stays the same for every seat.
5. **Does `advance` stay the only way to end the loop?** The pick: yes. `advance` with `true` ends it as now; no other stage lists an exit to the end.
6. **Who may rewrite the table?** The pick: nobody in the first build (read-only to the model); reprogramming is a later step with the check named above.
7. **A refused exit: does the round continue with the default?** The pick: no. The answer is refused as a whole and the stage is asked again once with the refusal, like any refused answer; one wrong name does not silently become the default.
8. **Does the person's message follow the table?** The pick: the carried message is shown to the `think` after `say` as now (docs/reactor.md), whatever the table says of `say`; `say` is outside the table.
