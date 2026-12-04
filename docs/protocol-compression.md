# The seat as a protocol compressor: more information through a smaller channel

**Branch `turn-cut` note:** the measurements below are of the old in-seat turn engine (`chat_oai.c1f`, `run_agent`, the claude CLI), all gone from this repository; they are history. The reactor (graphlink) is the new place where a call to the model is made.


Status: **a design frame, partly built.** It says which parts of the seat already work this way (with the code), what was measured on a live seat on 2026-11-30, and what is only proposed. A part that is proposed says so. Every number below is a decision or a measurement of one machine, not a promise.

## The frame

The channel is the model's token interface: narrow, priced per token, and paid again on every call (a call resends its context). The graph is the **shared table** both ends hold: the model reads it and writes it, and the world below it (programs, files, the network) is reached through it. A message can then carry a *reference* to something both ends already have instead of restating it, the way a header-compression table in a web protocol sends an index instead of a header. The goal is the ratio

    compression ratio = tokens a plain agent runner needs for the same task / tokens the seat needs

Everything that follows is one of: a table entry (define once), a reference (call by name), a delta (send what changed), or a way to keep the table consistent at both ends.

## What is built, and which part of the frame it is

| piece | what it does for the channel | where |
|---|---|---|
| a getter, a method, a port (`Command`, `Channel`) | a table entry: defined once, then a short reference (`entity_read X.report`, `Command:git.run {args}`) | `Help:c1f`, `proc.c1f`, `cliffvm:src/channel.rs` |
| `Channel` | a port that stays open: state lives in the program, so a send carries only the new input and a receipt only the new output | `docs/cliffvm.md`, "Channels" |
| `match` with `count`, `collect`, `sum`, grouping | the question travels, not the rows | `docs/cliffvm.md`, "`match`" |
| a verb | a table entry with a name: a read verb is a getter, a do verb a setter in front of a port, and it describes itself; a convention taught in `Help:c1f` ("Verbs: a shortcut you name"), no class or pack ships for it | `Help:c1f` |
| a cached lazy getter (`lazy cached`) | a table entry kept consistent: a change of anything it read drops it, and the next read computes it again | `docs/cliffvm.md`, "Lazy getters" |
| the banner and recall | the history, compressed and lossy: what is kept is the lines closest to the ask | `Help:banner`, `Help:semtext` |
| unloading from memory | the table's hot part kept small (memory only; nothing on disk is aged out) | `docs/cliffvm.md`, "EAGER UNLOAD" |

Consistency is the part that makes the rest safe: a reference to a stale entry corrupts the message, so a cached value must be dropped when what it read changes. That is why a cached getter keeps its read set and why the unload rule is "nothing a getter kept is wrong after an unload".

## What was measured (one seat, 2026-11-30)

From the stored turns of one live seat (2,789 turns with usage; the call counts and the split below are the turns that record them). Estimates are by characters, about 3.2 per token for call arguments and 4 for text.

- Input per model call: median 4.3k tokens, mean 6k to 8k, p90 11k to 16k. The seat does not resend history, so a call is a small part of what a runner that resends the whole transcript would send. (An earlier version of this note said the seat records no cached tokens and so pays full price for its input. That was wrong for the provider measured below: the seat did not keep the count. It keeps it now.)
- A turn is calls times context: the median turn makes 2 calls and the p90 turn 23, the largest 122 (2.2M input tokens in one turn).
- Output per model call: median 69 tokens over all turns, 915 over the latest 150. Of the recorded output of those 150 turns, about 10% is tool-call arguments, 4% is the final answer and 86% is neither. That 86% is hidden reasoning, narration between calls, or both; the turn did not record which.
- A reference is cheap and a brief is not: a read by a defined getter is about 21 tokens of arguments, a `run_agent` brief about 550.

One live turn measured directly from its stored reply streams (46 rounds, one provider): of the 64,760 completion tokens the endpoint reported, 55,921 were reasoning (86%, which confirms the estimate above); tool-call arguments were about 6% of the streamed characters and no visible text was streamed between calls. Of the 941,712 prompt tokens, 898,777 (95%) were served from the provider's cache. So within a turn the input is mostly cheap, and the output, mostly reasoning, is the cost to act on.

The `reasoning_tokens` and `cached_tokens` an endpoint reports are now kept on a turn beside `input_tokens` and `output_tokens` (`chat_oai.c1f`, `ChatRound.usage_out`; each field is absent when the endpoint does not report it). Each round keeps its own numbers too (`used` on the round row), so the per-round shape of the reasoning can be measured: the first live measurement above could not be split by round, because the reply streams are collected when a turn ends.

## What is proposed, and what is built but off

Each is a decision for the operator; the numbers in them are not chosen.

1. **A reasoning-effort setting (built, off).** A model's `cloud_models` entry may carry `reasoning` (any JSON, for example `{"effort": "low"}`); it goes into the request unchanged, and with none the request has no such field. Which value, for which turns, and what it does to quality and cost are not measured and are the operator's decision.
2. **Send deltas, not snapshots.** The banner is a full snapshot with every message. Within a turn the provider's cache covers it (95% hits above); across turns the hit rate is not measured, and this item waits for that measurement.
3. **A bound on a receipt.** A command keeps its whole output for ever (the seat's own measurement, reported by the model that runs on it and not re-checked: 5 rows were 512 MB of 524 MB of command bodies). A channel receipt is bounded by its buffer (4096 KB, flagged), which is still large for a row that is stored.
4. **A cold tier.** The store keeps everything verbatim and nothing on disk is aged out. Past some age a large receipt could keep its head, its tail and its size, a closed chat could be summarised, and the vectors of old texts could be dropped or quantised.
5. **No bound on the cached-getter store.** What a `lazy cached` getter keeps is dropped when its inputs change or its entity leaves the engine; nothing else limits it.

## What this does not cover

Reasoning is the decoder's own cost: no table shrinks it. A message that must say something new costs what it costs. The frame is about everything that is not new.
