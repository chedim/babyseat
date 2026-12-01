# The batch lane: many background events, one model turn

`membrane/packs/batch.c1f` gathers background events and sends them to the model as **one** turn on a schedule, instead of each starting a turn of its own. It is the lever for the *number* of calls, not the size of each (`chat-backends.md` and the trim bound the size).

## The shape

- `Batch:pending` (class `Batch`, owned by `batch.c1f`) is the gathered set.
  - `Batch:pending.add = <text>` — gather one line. Any pack, or the model (`entity_write {spec: "Batch:pending", prop: "add", value: "..."}`), may write it; the write clears itself so the same line is not gathered twice.
  - `Batch:pending.items` — the list gathered and not yet sent (oldest first); `count` and `digest` (the lines joined) read it.
  - `Batch:pending.n` / `last_msg` / `last_text` — how many batches have gone out, and the last one's message and body (absent until the first).
- `Cron:batch` is the tick: standard cron or `@every <n><unit>` (`cron.c1f`). The drain is the setter `Cron.fired on-setter batch-drain` guarded by `this.eid == 'Cron:batch'`.

## Empty batches make no call

The drain's guard reads the pending list **first** (`len(prop('Batch:pending', 'items') or []) > 0`). A tick with nothing gathered writes **nothing** — no message, no turn, no model request. A tick is a look at the batch, never a call.

## When it is not empty

The drain posts ONE message in the main chat (`membrane::Chat:main:message:<clock>-<n>`, text `since the last batch (n):` then the digest), with its `turn` and `queued` written as any door message (`chat.c1f`), so `chat_turn.c1f` answers it like any other turn. The model acts on it through `run_cliff`. The pending list is cleared as the message is posted.

## What feeds it

A background lane marks its message `scheduled = true`. Such a message starts **no** turn of its own (`chat_turn.c1f` `ChatMessage.plan` skips it); when it is queued, `batch.c1f`'s `ChatMessage.queued on-setter batch-enqueue` gathers its text (`[<sent_by>] <text>`) and sets `batched`, so the tick above sends it in the one turn. The goal graph's report-to-chat (`Goal.tell`) and an agent's answer are marked; a person's message carries no mark, so it still starts its own turn — batching never delays a reply. A request/reply lane (goalgraph's planner and worker) reads its answer back from **its own** message's turn, so it is not marked until the batch routes each answer back to its source.

## Tests

`tests/specs/batch.json`: an empty tick makes no call and leaves the batch untouched; a tick with lines sends one message carrying them and clears the batch; a tick for another cron does nothing; `add` appends; boot arms the tick once; a `scheduled` lane message is gathered and not turned; a person's message is not gathered.
