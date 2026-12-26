# Recall is a tool (#1143, operator 2026-12-22)

The recall is native: `cliffvm:src/recall.rs`, with the c1f pipeline it replaced removed.

## Why

The recall used to run as getters on every `SemText` whose `recall_on` was true. A getter is eager and re-evaluates when the store changes, so each armed text redid the whole search on every change of the memory. Measured on a copy of the head seat's store: boot spent 28 s of CPU on it, and one new message 12.5 s. The flag existed only to stop interpreted code from running on every text.

## The tool

`recall(ask)` is a **builtin of cliffvm**, computed where it is read and never otherwise. `ask` is a SemText eid (a message's body, a Memory note) or a text. It returns the rows, best first:
`{semtext, start, text, score, sim, overlap}`. There is no flag on a message, no setter that arms or disarms a recall, and no cached state on the texts.

Readers: the staged `recall` stage of the reactor (through the `Memory:rq-<id>` notes), the banner part (`Banner:recall`, which words the first `banner_n` rows), `Memory.associations`; all through `SemText.recall`, the one getter `recall(this.eid)`. Each reads it once, when it needs it.

## What reads it, and what it depends on

A recall reads the move log (`MoveLog:all.n`, the posting lists), the vectors, the mentions and the field states of the whole store, so a getter that calls it depends on all of them: it is re-evaluated whenever a text or a vector lands. Hence the rule: only an asked text reads a recall, and only where it is read. `SemText.assoc_source`, `assoc_line`, `reminds` and `Memory.associations` are LAZY getters (`Memory.asked` is true for every note, so an eager one would search for each of them, again at every landing: Memo's seat, 2026-12-26, 609 notes, one thread at 100%). A lazy getter does not see `clock`, so `assoc_line` reads the time from `Boot.minute` (boot.c1f). Test: `seat-tests/tests/assoc_storm_1143.rs` (120 notes, 40 landings: the evaluations of `assoc_source` stay at most the landings).

## What it computes

1. **The window.** A chat body reads the chat's texts counting back from itself through `<message>.prev` (the ask, the message before it, ... the answers included), weights `r_ratio`^k, 6 texts. Any other text is a window of itself alone.
2. **The query.** The window's texts' vectors (each the unit of the sum of the text's sentence vectors `Vector:of:<eid>:s:<start>`) summed with the window's weights. Only the vectors already made are read (the embedding queue makes a message's; a Memory note makes its own with one call to the model server, packs/mentions.c1f): a text with none yet is left out of the query, and with none at all the cosine lane is empty.
3. **The lanes.** Edge: the sentences that mention the Word / Identifier / Path entities of the window's texts, a shared entity adding (the window text's weight) x 1 / (the sentences that mention it), at most `entity_pool_max`. Cosine: the `pool` sentences whose vectors are nearest the query.
4. **The voters.** The move log (the posting lists `ml_held_by`, packs/movelog.c1f; a thing weighs log(N / its holders)) and entity recall by worldline (the `FieldState` and `FieldEpisode` of the entities nearest the query, scored by the texts' recorded moves), both over what the field (packs/field.c1f) writes.
5. **The vote.** Weighted Borda over the four ballots (`vote_depth` 20; weights `ml_weight` 2, `ent_weight` 0.75, `r_cos_weight` 0.125, `r_edge_weight` 0.125), points summed per key `<text eid>#<sentence start>`, ties by key. The ask is never a row. No score cut-off.
6. **The rerank** of the first `rerank_top` rows by the `legacy` weights of `recall:dials` over sim, inv_rank and overlap.
7. **The merge** of near duplicates, greedy: a hit is dropped when it is a near duplicate (`dup_share` 0.8 of the shorter sentence's distinct words) of a better-placed hit that was kept.

The dials stay the entity `recall:dials` (its writes guarded by the host, `cliffvm:src/recall.rs`); the numbers above are the ones in it now.

## How it is checked

`cliffvm:tests/recall_native_1143.rs` checks the pure stages (vote, rerank, merge); `seat-tests/tests/recall_native_1143.rs` builds a small field on the shipped packs and asserts the rows of each lane and of both voters (the values were first checked equal, to 1e-9, to what the c1f pipeline gave on the same fields). The packs have no `r_*` getter, no `recall_on` on a message, and the chat does not hold a turn for a recall: nothing computes a recall that nobody reads.
