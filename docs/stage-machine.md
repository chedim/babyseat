# The data routes itself: stages as a table the model steers

Status: design; **slices 1 and 2 are built** (`think` and `examine` carry the target; a stage nothing was sent to is skipped; see "First build slice" and "Second build slice"), the rest is not built; branch `main` (operator, 2026-12-26). What is built is the fixed order of docs/reactor.md: `think`, `examine`, `predict`, `edit`, `fork`, `learn`, `advance`, with `hold` and `release` between, and `say` as a jump-in when someone is owed an answer, after which the next stage is `think` and the person's message is carried into that `think` only. This page changes who decides where a result goes, not what a stage is.

## The idea

Every call a stage makes has **one more argument, its last: the stage that receives its result**. The stages keep looping as they do; the data says where it goes.

- **The argument line.** The question of a stage lists the allowed targets of the calls it makes, as the model's only choices, and says what empty means. The exact wording, for `think`:
  `Argument 3, the stage that gets the result: one of examine, edit. Empty is examine.`
  and the worked answer shows it: `["<the topic>", "<a model>", "examine"]`. For `edit` (which has three arguments now): `Argument 4, the stage that gets the result: one of fork, learn. Empty is fork.` The word is one of a short list the question prints; nothing else is accepted.
- **No target is the default.** An empty last argument is the default of the stage that is calling, which is the next stage in today's order. A model that never writes the argument makes today's loop exactly, so a small model keeps it.
- **The seat routes.** When a stage is answered the seat writes each call's result onto the target stage's input, an entity operation (`Stage:<name>.input` takes the entry: which stage and call it came from, and the result: the entry the turn log already makes for it, `wrote`, `read`, the note of a think, the prediction id, the fork's note when it comes). The question of the target shows its input as `Input:` lines and the input is consumed (cleared) when that stage has been answered. A stage is shown its input, not the whole log of the turn: the data goes where it was sent.
- **The seat enforces.** A target that is not in the list of the calling stage refuses the whole answer, nothing of it is applied, and the refusal says `the stage that gets the result is one of: <list>`; it is kept in `smist` like any refused answer (docs/reactor.md, "A refused answer is not asked again").
- **The table is plain data.** `Stage:<name>` has `exits` (the stages a result of its calls may go to), `default` (one of them: today's successor). There is no `always`: a stage is asked only when data was routed to it, or when it is a feeder-less end of the loop (see "A stage nobody sends to"). The table that reproduces today's order: `think` exits `[examine, edit]` default `examine`; `examine` `[predict, edit]` default `predict`; `predict` `[edit]`; `edit` `[fork, learn]` default `fork`; `fork` `[hold, learn]`; `hold` `[release, learn]`; `release` `[learn]`; `learn` `[advance]`; `advance` `[end]`. With every target empty, nothing changes.
- **No self-targets, no repeats.** A stage does not name itself, and a stage already visited in this loop is not offered again, unless the table lists it in the `exits` of the stage that is calling. Cycle safety is a rule about the table, with no counter. (Operator: "no looping here".)

## What happens to the stage loop

It stays, as the **default path**: the defaults of the table are today's order, and a round that routes nothing is today's round. What routing adds is a way to send a result past the next stage (`think` to `edit`) and to feed a stage that is not next.

## A stage nobody sends to (the "unpopular kids")

No stage is forced. A stage is asked only when data was routed to it; what feeds each one is data, not a rule of the loop:

- **A stage with nothing routed to it is skipped.** `predict` is fed by the default of `examine` (or an explicit target) and by nothing else. `learn` is fed by the end of the round: when the round did something (any stage made a call), the seat feeds `learn` with the round's log; a round that did nothing feeds nothing and `learn` is skipped. (Open: whether `think` should list `predict` among its exits, so that a model may predict without reading first.)
- **The two ends of the loop.** `think` is where a loop starts: its input is the carried message or the job. `advance` is where it ends (it writes the note and says whether the job is done, which a worker's caller reads), so it is asked at the end of every loop whatever was routed: it is the `end` of the table.
- **The table must feed every stage.** A table in which a stage has no incoming default or feeder (no stage lists it as a `default`, and it is not fed by the end of the round) is refused when it is loaded or written: nobody could ever reach it. This is the check for the day the model can edit the table.

## `end` and `advance`

`end` is a target that finishes the loop with the routed result as the loop's note. Only the stages whose `exits` list it may name it. In the first table that is `advance` alone, so `advance` stays what it is now, the stage that writes the note and says whether the job is done (a worker's caller reads exactly that), and is reached by routing like any other; what changes is that `end` is the word for "leave", not a separate mechanism. Merging `advance` into the stage that routes to `end` is possible later and is decision 11.

## Several targets for one result (fan-out)

The pick for the first build: **one target per call**. To send a result to two stages, make two calls (one per target). The list form, `["examine", "edit"]` as the last argument, is allowed later; the operator's word is that a list wrap is fine if the models take it. The risk of fan-out is double work (two stages acting on the same result, two writes of one property in one round, which the engine refuses) and starvation of ordering, so it waits.

## `say` and the carried message

Design, not built (branch `main`, operator 2026-12-26): **`say` is a routing target.** Today `say` is outside the table: when someone is owed an answer the next stage is `say` whatever the table says, and the check `Reactor.sdue` (a person's message is waiting, or `scame`: what the chat started has come back and was not said) decides it. Routed, it works like every other stage:

- **A result routed to `say` is its input**: "tell the person this" (the seat writes it to `Reactor.sinput['say']`, shown as `Input:` lines in the `say` question). Only `edit` and `advance` list `say` among their `exits`, so those are the stages that may name it as the target of a call. A result that came back (a settled held entity, the note of a fork) is routed to `say` by the seat itself, the same operation, so the `scame` check goes: nothing is "not said yet" by a special rule, it is input that was sent and not answered.
- **A worker can never target `say`.** The note of a worker goes to its caller (`report_to`); the caller may route that note to `say` like any result. A worker's table has no `say` in any `exits`, and the seat refuses a worker's answer that names it.
- **`say` stays a jump-in when a person waits.** A person's message is owed an answer whatever the loop is doing, so while `Chat.unanswered` is not empty the next stage is `say` first (as built), and the message is its input. After `say` the next stage is `think`, as built, and the person's message is carried into that `think` only.
- **What changes about `Chat.report`**: nothing in the chat pack. It stays the one reply-post setter (the seat writes `report` from the words of `say`; the setter stamps it with the time of the question and chains it). What changes is who may cause a `say`: input routed to it, not the `scame` getter.


## What a small model sees

The extra argument is one word from a short list printed in the question, and empty is allowed everywhere. A stage with only one allowed target prints no argument line (decision 2). A model that ignores the argument runs the loop it runs today.

## Later: stages that are ready run in parallel, and on other machines

Design, not built, and **not in the first slice**.

**In parallel.** "Like hyperthreading": when the data says several stages have input waiting, the seat may ask them on different model peers at once, the peers being execution units (`say` on its own peer needs no jump then: it is just a stage that is ready). Hazards: (1) the one write per property per round rule bites more, since two stages answered in the same round may write the same property; (2) an ordering such as `predict` before `edit` must be a table rule (a stage that must wait for another lists it), not luck; (3) capacity is the peer's slots (`membrama --slots`), so the seat must not ask more stages at once than the peers can hold.

**On other machines.** A routed stage's input is an entity (`Stage:<name>.input`), so a stage can be run by another machine that sees that entity. A worker is already this in part (`fork` with `work_server` on another machine's peer); but today only the **model calls** are remote, and the seat, the graph and the stage logic stay on one seat. Running a stage elsewhere needs: (a) a shared view of the routed input entities across seats, which is the graph link (docs/graph-link.md): the other machine is a VM with its own namespace (`<ns>::`), follows the entities the seat allows by prefix (`LinkAllow:<name>` entities, for instance `Stage:`), holds replicas that are not authoritative, and writes its result in its own namespace, which the seat reads as a foreign entity (`pending` until the owner answers); (b) one authoritative owner for each entity: the seat for the chat, the messages, the table and the inputs, the other machine for what it writes in its own namespace; a stage's result is a write of the machine that ran it and the seat routes it from there; (c) the one-write-per-property-per-round rule held on the seat for what it owns, and a stage run elsewhere answering through a value of its own namespace; (d) the table says which stage runs where (a field of the stage entity, like a model slot). It **stays one seat plus remote model peers** until routing is built and proven, sequentially and then in parallel.

What must be true first, for both: sequential routing is built, proven on the scripted model, and used on a live seat.

## First build slice (BUILT)

Only `think` and `examine` carry a target: `think` (3 arguments: topic, model, target) may name `examine` or `edit`, `examine` (2 arguments: entity, target) `predict` or `edit`; the allowed targets and the default of each are the getter `Reactor.sexits` (the table as entities, `Stage:<name>`, is a later slice). A call with a target is **not** put in the log of the turn: the seat writes its result to the input of the target stage, which is a property of the reactor (`Reactor.sinput`, stage name to the list of entries; one reactor has its own, so a worker's input is not the chat's), the target's question shows it as `Input:` lines, and it is cleared when that stage has been answered (or when the round ends). A call with no target is as today (in the log every later stage reads). A target that is not in the list refuses the whole answer, naming the list. The result of a `think` call is `think <topic>` (and the model asked, when there is one); of an `examine` call the values of the entity at that moment (its entity is still watched, so its later changes arrive as `CHANGED` lines to every stage). The order of the stages is unchanged: the target only routes the data. `[]` as the answer of a `think` ends the activation and clears the carried message.

## Second build slice (BUILT)

A stage is asked only when something was sent to it. A call is sent to its explicit target or, with an empty target, to the `default` of its stage; a refused answer is sent to the default too (the loop goes on, as today, and the model sees the refusal); a stage that made no call sends nothing (so `think []` sends nothing). The reactor keeps the stages sent to in this loop in `Reactor.sfed` (the getter `Reactor.sdefaults` holds the defaults that are built: `think` to `examine`, `examine` to `predict`, `predict` to `edit`, `edit` to `fork`). After a stage the next one is the first later stage that is fed (`examine`, `predict`, `edit`, `fork`), then `hold` and `release` as today (a pending write, a held entity), then `learn` when the round did something (a stage made a call, or something was sent), and `advance` always. The ends of the loop are not skipped: `think` starts it and `advance` ends it. `edit` is not forced, by the operator ("why would we ask edit if nothing directed data into it?"), nor is `predict` or `learn`. A loop whose `think` answered `[]` asks only `advance`: nothing acts in it. The table as `Stage:<name>` entities is a later slice; `sdefaults` is a getter of the reactor until then.

## Open decisions

Numbers are stable: 1 and 5 of the first version are dead (the answer no longer names the next stage in one field; `advance` is no longer the only way to leave, see 11).

2. **When a stage has only one allowed target, is the argument shown?** Example: `learn` can only go to `advance`. Pick: no argument line and no argument (the call keeps its arity), so the question of a small model does not grow.
3. **May a stage target itself?** Example: `examine` naming `examine` to read once more. Pick: no, by default; a table entry may allow it (operator: "no looping here").
4. **Do `hold` and `release` stay conditional?** Example: nothing is held, so `hold` is not asked. Pick: yes, as now: they are exits of `fork` that the seat offers only when something is pending or held (it already knows), so the table is the same for every seat.
6. **Who may rewrite the table?** Example: the model writes `exits` of `edit` to add `examine`. Pick: nobody in the first build (read-only to the model); later through the same write path as any entity, with the check "every stage has an incoming default".
7. **A refused target: does the round go on with the default?** Example: the model names `predict` from `edit`. Pick: no. The answer is refused as a whole, the stage is asked again once with the list, like any refused answer; one wrong word does not silently become the default.
8. **Does the person's message follow the table?** Example: "run uname" answered by `say`. Pick: it is routed to `think` as input and shown only there (as built), and a person who waits makes `say` the next stage whatever the table says; but `say` is a routing target (design, not built): input routed to it, from `edit` or `advance` only, is what it tells the person.
9. **What exactly is "the result" of a call that the target receives?** Example: `think` routes to `edit`; `edit` should get the note, not the log. Pick: the entry the turn log already makes for that call (`wrote`, `read`, the think's note, the prediction id, a fork's note when it comes); no new format.
10. **Is a stage with nothing routed to it skipped?** Operator: yes, nothing is forced; `predict` is fed by `examine`, `learn` by the end of a round that did something, `think` starts and `advance` ends the loop.
11. **What does `advance` become?** Example: a worker ends its job with the note and `true`. Pick: it stays a stage whose only exit is `end`, so its note and `done` are what they are; merging it into the stage that routes to `end` is later and needs the note's `done` to move with it.
12. **Fan-out: one result to several stages?** Example: a `think` note wanted by both `edit` and `learn`. Pick: one target per call in the first build (two calls make two sends); the list form later, if the models take it.
13. **Is a table where a stage can never be reached refused?** Example: the model removes `learn` from every `exits`. Pick: yes, when the table is written or loaded: every stage must be the `default` of some stage or be fed by the end of the round, or the write is refused naming the stage.
