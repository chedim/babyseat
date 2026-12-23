# Recall is a tool (#1143, operator 2026-12-22)

**DESIGN, NOT BUILT** (this page says what the code will do; `docs/semtext-and-legs.md` says what it does now: the c1f pipeline `SemText.recall`, packs/mentions.c1f). The page changes to the present tense with the commit that builds it.

## Why

The recall runs as getters on every `SemText` whose `recall_on` is true. A getter is eager and re-evaluates when the store changes, so each armed text redoes the whole search on every change of the memory. Measured on a copy of the head seat's store: boot spent 28 s of CPU on it (`SemText.assoc_source`, 328 message bodies at 40 ms each), and one new message 12.5 s. The flag `recall_on` only exists to stop interpreted code from running on every text.

## The tool

`recall(ask)` is a **builtin of cliffvm**, computed where it is read and never otherwise. `ask` is a SemText eid (a message's body, a Memory note) or a text. It returns the rows the c1f pipeline returns now, best first:
`{semtext, start, text, score, sim, overlap}`. There is no flag on a message, no setter that arms or disarms a recall, and no cached state on the texts.

Readers: the model's `recall` call (the staged `recall` stage and the `recall` tool of the reactor), the banner part (`Banner:recall`, which words the first `banner_n` rows), `Memory.associations`. Each reads `recall(ask)` once, when it needs it.

## What it computes (the c1f pipeline, in the same order, with the same numbers)

1. **The window.** A chat body reads the chat's texts counting back from itself through `<message>.prev` (the ask, the message before it, ... the answers included), weights `r_ratio`^k, 6 texts. Any other text is a window of itself alone.
2. **The query.** The window's texts' vectors (each the unit of the sum of the text's sentence vectors `Vector:of:<eid>:s:<start>`) summed with the window's weights. The ask's own vectors come from one embedding call (the boot facts `seat_backend`, `embed_model`; 10 s limit) until its sentence vectors are made.
3. **The lanes.** Edge: the sentences that mention the Word / Identifier / Path entities of the window's texts, a shared entity adding (the window text's weight) x 1 / (the sentences that mention it), at most `entity_pool_max`. Cosine: the `pool` sentences whose vectors are nearest the query.
4. **The voters.** The move log (`movelog_votes`) and entity recall (`entity_votes`), over the field's state, episodes and move log, as their packs describe now.
5. **The vote.** Weighted Borda over the four ballots (`vote_depth` 20; weights `ml_weight` 2, `ent_weight` 0.75, `r_cos_weight` 0.125, `r_edge_weight` 0.125), points summed per key `<text eid>#<sentence start>`, ties by key. The ask is never a row. No score cut-off.
6. **The rerank** of the first `rerank_top` rows by the `legacy` weights of `recall:dials` over sim, inv_rank and overlap.
7. **The merge** of near duplicates, greedy: a hit is dropped when it is a near duplicate (`dup_share` 0.8 of the shorter sentence's distinct words) of a better-placed hit that was kept.

The dials stay the entity `recall:dials` (its writes guarded by the host, `cliffvm:src/recall.rs`); the numbers above are the ones in it now.

## How it is checked

The c1f pipeline stays until the native one answers the same: a test builds one fixture store, reads `SemText.recall` (c1f) and `recall(ask)` (native) on it and compares every row and score. The port goes lane by lane, each with that comparison, and the c1f of a lane is deleted in the commit in which its native one passes. At the end the pack has no `r_*` getter, no `recall_on`, no `ask_job` / `ask_rr` / `in_flight` and no `Chat.ask_ready` wait: the turn is not held for a recall nobody asked for.

## Migration order

1. merge, rerank, dedup (pure functions of the rows);
2. the window, the query and the cosine lane;
3. the edge lane;
4. the two field voters;
5. the readers (banner part, `Memory.associations`, the reactor's `recall` call) read the tool; the c1f pipeline and its flag are removed.
