# The batch lane: many messages, one model call, split back into scripts

`membrane/packs/batch.c1f` gathers messages — a person's, and the background lanes' — and sends them to the model as **one** call, instead of one call each. The
model answers every message with its own pair of fenced blocks (`run`, `read`), under a `===== <its id> =====` line; the batch **splits that one reply back** into
the scripts and hands each its own. It is the lever for the *number* of calls (`chat-backends.md` and the trim bound the size of each).

## The shape

- A background lane writes its message as any message and it is answered through the batch; a person's message is answered through the batch too. A goalgraph
  request/reply lane marks its message `lane = true` and is **left out**: its turn carries the verdict the lane reads back, not a reply a script writes.
- On `queued`, the gather makes a **held script** (`Scr` with `held = true`, so `Scr.first` makes no call) carrying the message's `cp` and `mid`, and marks the
  message `batched` and `scheduled` (so `chat_turn.c1f`'s `ChatMessage.plan` starts no turn of its own). The queue is the held scripts themselves, not a list on
  one entity: the engine writes a property once per round, so an appending queue and a draining clear cannot share a property.
- `Batch:pending.seq` is the flush request, a rising token. A **person's** message raises it at once; a background lane alone waits for `Cron:batch` (armed at
  boot, `@every 30s` by default). The tick raises the same token.
- The flush takes every held script not yet taken (`bm`) into a fresh `Batch:<n>`, whose ONE call is `Batch:<n>.call` (`system` = a batch preamble plus the
  single-message doctrine of the first held script, `prompt` = each message tagged with its id then that script's own prompt). The receipt lands on the batch
  (`llm_b0`, written by `packs/llm.c1f`), and the split writes each script its slice as `llm_c0`, clears `held`. From there each is an ordinary `Scr`: it runs its
  `run`, evaluates its `read`, writes its reply, and the reply lands on **its own** message's turn. They run at once, each independent of the others.

## Empty batches make no call

The drain reads the held scripts **first**; with none it writes nothing — no batch, no call. A tick is a look at the batch, never a call in itself. A batch call
that fails ends every held script with the reason, loudly (each script's turn ends `error` with that text).

## What feeds it

Any message that is not a goalgraph request/reply lane (`lane != true`): a person's message, a background lane's report (`Goal.tell`), an agent's callback (the
seat's message when an agent finishes), a watch. A person's message flushes the batch at once; the others wait for the tick.

## Requests

- `Batch:pending.add = <text>` — gather a plain text line (no message): a headless held script.
- `Batch:pending.seq` — raise it to ask for a flush.
- `Batch:pending.n` — how many batches have been sent (absent until the first).
- `Batch:<n>.holds` — the held scripts of that batch (their eids, oldest first).

## Tests

`tests/specs/batch.json`: an empty tick makes no call; boot arms the tick once; a person's message becomes a held script and flushes at once (one batch, its own
call); a background message is held but waits; a goalgraph lane is not gathered; one reply splits back into each held script (its own slice, `held` cleared).
`seat-tests/tests/batch_1143.rs`: a person's message is answered in one batch call and one reply call; two background messages go in ONE call and each is
answered.
