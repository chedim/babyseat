# The batch lane: many messages, one model call, split back into scripts

`membrane/packs/batch.c1f` gathers messages — a person's, and the background lanes' — and sends them to the model as **one** call, instead of one call each. The
model answers every message with its own pair of fenced blocks (`run`, `read`), under a `===== <its id> =====` line; the batch **splits that one reply back** into
the scripts and hands each its own. It is the lever for the *number* of calls (`chat-backends.md` and the trim bound the size of each).

## The shape

- A background lane writes its message as any message and it is answered through the batch; a person's message is answered through the batch too. A goalgraph
  request/reply lane marks its message `lane = true` and is **left out**: its turn carries the verdict the lane reads back, not a reply a script writes. A message
  the brain takes is left out too.
- On `queued`, the gather makes a **held script** (`Scr` with `held = true`, so `Scr.first` makes no call), carrying the message's `cp` and `mid`, and marks the
  message `batched` and `scheduled` (so `chat_turn.c1f`'s `ChatMessage.plan` starts no turn of its own). The queue is the held scripts themselves, not a list on
  one entity: the engine writes a property once per round, so an appending queue and a draining clear cannot share a property.
- The flush takes every held script not yet taken (`bm`) into a fresh `Batch:<n>`, whose ONE call is `Batch:<n>.call` (`system` = a batch preamble plus the
  single-message doctrine of the first held script, `prompt` = each message tagged with its id then that script's own prompt). The receipt lands on the batch
  (`llm_b0`, written by `packs/llm.c1f`), and the split writes each script its slice as `llm_c0`, clears `held`. From there each is an ordinary `Scr`: it runs its
  `run`, evaluates its `read`, writes its reply, and the reply lands on **its own** message's turn. They run at once, each independent of the others.

## When a flush is asked

- **A person's message** — at once, never delayed.
- **The tick** — `Cron:batch` = `@every 10s` (0.1 Hz), armed at boot; the fallback for a busy seat.
- **The upper bound** — the gather asks at once when the batch reaches **16 held scripts**, or **90,000 characters** of message text (both placeholders for the
  operator), so a burst goes before it is too big for one call.
- **The lower bound** — the gather asks at once when **nothing else is coming**: no turn running, no other message queued and not yet gathered, no batch in
  flight. A lone background event does not wait the tick.

**One call at a time**: nothing goes while a batch is in flight (holds set, not yet fanned), so the seat never stacks batch calls; when a batch clears it asks once
more, so what gathered while it was in flight goes now; the tick tries again.

The flush has **two askers** — the gather (`Batch:pending.want`) and the tick (`Batch:pending.tick`) — and they write **different** properties; a getter over both
(`Batch.poke`) fires the drain. The engine writes a property once per round, so one shared token would collide when a tick and a message fall in the same round and
the lost flush would leave the message un-answered (operator 2026-12-01: it did).

**An empty batch makes no call.** The drain reads the held scripts first; with none it writes nothing. A batch call that fails ends every held script with the
reason, loudly (each script's turn ends `error` with that text).

## The seat's name and its memory

A `Scr` never sees `ChatMessage.note` or the chat's banner assembly, so a bundled message used to be answered with only the tiny `Banner:admin:main` — it lost
`Banner:recall`, `Banner:structure` and `Banner:work`, and so seemed to forget. Now each held script's banner is **the message's whole banner**
(`ChatMessage.banner_slot`: the main banner *and* every other `Banner`) with `Your name is <name>.` on top, and the batch system prompt carries
`ChatMessage.memory_note` (the memory doctrine: "your memory IS the graph, search the ChatMessage entities, keep the banner fresh"). Both the script's `run` call
and its reply call read the banner. A headless `add` script has no message, so it uses the seat-wide banner (`Batch.banner` = the name, the main banner and every
other `Banner`).

`ChatMessage.memory_note` is `ChatMessage.note` **without the agents-only sentences** (`agent_text`). For a seat offered `run_agent` and not `run_cliff`
(`ChatMessage.agents_only`, `chat_turn.c1f`), `note` appends those sentences ("running things ... you work through agents, you do none of it yourself; you change
the graph yourself with `entity_create`/`entity_update`/`entity_write`/`entity_delete`", `chat_turn.c1f:107`). They name *tool calls a script cannot make*, so a
bundled message was told to use tools it has none of and — reading that over its own contract — answered with research and questions instead of doing the work
(operator 2026-12-01: Memo "does only read-only things"). The bare CLI, which *has* those tools, still gets the whole `note`.

## The script does the work itself, or starts an agent

A batch script is not a reporter: its `run` does the work (the doctrine in `agent.c1f`, `Scr.sys_top`/`sys_worker`/`sys_leaf`):

- **Files** — read one with `read('<path>')` in the results; change one with an `Edit:` entity (`Help:edit`): set `path`, `old`, `new`, then `apply = {id}`.
- **Commands** — `('Command:' + this.run + '-1').cmd = ...` then `.run = {id}`; builds, tests, `git` and `gh` (commit and push included) are the script's to run.
  Only a destructive or irreversible act on the person's machine (stopping or restarting their live seats, deleting data) is flagged in the reply first.
- **The graph** — `('Class:id').prop = value` creates or changes an entity (the class must be owned by a pack `agent.c1f` imports, or declared by it).
- **An agent** — for work too big for one turn or that it will not wait for:
  `('Agent:' + this.run + '-a') = Agent(title: '...', prompt: '...', n: this.run, model: this.model, banner: ${this.scr}['ban'])` then `('Agent:' + this.run + '-a').go = True`.
  It answers at once and works in a message of its own; it sees the banner but none of the conversation, so the whole task goes in `prompt`. **Only the top-level script that
  answers a person starts one**: a script that is itself working inside an agent (the message it answers has `sent_by` = `agent`) does the task itself, and the launch is refused
  (`Agent.from_agent`, `agent.c1f`) — an agent does not start another agent, so a task cannot pass agent to agent for ever (operator 2026-12-01: it cascaded into ten agents,
  each regenerating the same task). **An agent is detach-only**: it answers in a NEW callback message, never readable from the script, so a script must not put its answer in
  `read` (that waits for ever and sticks the message `queued`); to wait for a result in this turn, the script uses a **sub-script**, not an agent.

A script is ONE model turn, so a task with several steps is done by **recursion** in that one `run`: split it into its parts and give each part its own sub-script, all
started together (`Scr:...-a`, `-b`, ...), whose answers the `read` waits for; each sub-script does the same for its part. "a task with SEVERAL STEPS is done by RECURSION
... five sub-scripts, not one" (operator 2026-12-01: an agent did one `ls`/`find` and answered "blocked on time").

`agent.c1f` `IMPORT`s `edit` (so an `Edit:` from a script is allowed): a script runs under the `agent` pack, and a pack may only write a class it owns, imports, or
declares — without the import, `Edit:` was refused ("pack agent can't write Edit").

## Requests

- `Batch:pending.add = <text>` — gather a plain text line (no message): a headless held script.
- `Batch:pending.want` / `Batch:pending.tick` — raise either (their getter `poke`) to ask for a flush.
- `Batch:pending.n` — how many batches have been sent (absent until the first).
- `Batch:<n>.holds` — the held scripts of that batch (their eids, oldest first).

## Tests

`tests/specs/batch.json`: an empty tick makes no call; boot arms the tick (`@every 10s`); a person's message becomes a held script (its banner carries the name)
and flushes at once; a lone background message flushes at once; one waits while a turn is running; a goalgraph lane is not gathered; the upper bound flushes at
the sixteenth held script; nothing goes while a batch is in flight; one reply splits back into each held script; a bundled script's banner carries every other
banner (the memory); the batch's doctrine lets a script do the work itself and start agents.
`seat-tests/tests/batch_1143.rs`: a person's message is answered in one batch call and one reply call; a batched script's `run` edits a real file (through `Edit:`);
a batched script starts an agent (an `Agent` with `go`, a message of its own); the batch prompt is the memory doctrine without the agents-only tools; an agent does
not start another agent (the cascade is refused).
