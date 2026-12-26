# babyslurp: sessions of other agent harnesses and old seats, slurped into the graph

`membrane/apps/babyslurp.c1f` is an app, one layer above the barest app (docs/c1f-layers.md). It reads the sessions that OTHER agent harnesses keep on disk, and the stores of OLD babyseats, and writes them as entities of the seat that loads it, so recall (docs/semtext-and-legs.md) finds what was said there. It reads; it never changes its source. Nothing here runs by itself: no `Slurp:<x>` entity, no slurp. The numbers below are PROPOSALS (every one is a property you can write on the source).

**The old seat's private chat stays on this machine.** A seat is slurped into a NEW graph while its old store stays untouched, a non-destructive alternative to migrating the history in place (docs/rosie-migration.md rewrites the chat of the seat itself). Pick the target seat with care: a person's private chat must not land in another person's graph (the default target for the operator's own sessions is the sidecar seat, not Memo's).

## The shapes

| entity | what it is |
|---|---|
| `Slurp:<harness>` or `Slurp:babyseat:<name>` | the SOURCE: where to read, and what to do (props below) |
| `SlurpSession:<harness>:<id>` | one session: `project`, `cwd`, `branch`, `started`, `ended`, `turns`, `title` (the first user turn's first 80 characters), `members` (its turns' ids in order), `pos` (where the next slurp goes on) |
| `SlurpTurn:<harness>:<id>:<line id>` | one turn: `session`, `n` (1, 2, ... in the session), `role` (`user` `assistant` `tool` for a harness, `person` `seat` `note` for an old seat), `at`, `prev`, `next`, `text` (a getter: the body's text) |
| `SlurpBody:<harness>:<id>:<line id>` | the turn's text as a `SemText`: the seat's own embed queue gives it sentence vectors and recall finds it (no recall of its own is built) |

A turn's text holds only what was said: plain text blocks; a tool call is one line `tool: <name> <its short argument>` (the command, the path, the pattern ... first 120 characters); a tool result is `result: <first 300 characters>`; a text part is cut at 3000 characters; thinking blocks, images, attachments, summaries, `isMeta` and sidechain lines are not stored. A line with nothing left makes no turn.

## Redaction (best effort)

Before ANY text is stored, one getter (`SlurpSession.secrets`, `membrane/apps/babyslurp.c1f/slurp.c1f`) lists what to mask and every stored text has each of them replaced by `***`; the cut of a tool line is made AFTER the masking. It is whitespace-word based (c1f has no regex), so it is NOT a guarantee. What it masks (PROPOSALS):
- a word that starts (after at most two punctuation characters) with `sk-` `ghp_` `gho_` `ghu_` `ghs_` `ghr_` `github_pat_` `xoxb-` `xoxp-` `AKIA` `ASIA` `AIza` and is at least 20 characters long;
- the word after `Bearer`;
- `NAME=value` where the name holds `password` `passwd` `secret` `token` `api_key` `apikey` `api-key` `authorization` `credential` `private_key`, the value at least 8 characters (the name stays: `API_KEY=***`), and the word after such a name written with a `:` or `=` at its end (`"password": "..."`);
- every line from `-----BEGIN ... PRIVATE KEY-----` to `-----END ... PRIVATE KEY-----`.
A secret shorter than 8 characters, or split by spaces, is not found. Do not slurp what you would not paste.

## Claude Code (`Slurp:claude-code`)

Claude Code keeps a session as `<root>/<project folder>/<session uuid>.jsonl`, one JSON object a line (`type` `user` `assistant` ..., `message.content` a text or blocks, `timestamp`, `uuid`, `cwd`, `gitBranch`). Props of the source:

| prop | meaning (default) |
|---|---|
| `root` | the projects folder (`~/.claude/projects`) |
| `projects` | the project folders to read, a list of names (all of them) |
| `batch` | lines read per round, one round a second (5: a round has a step budget, docs/c1f-stdlib.md, and a session is read at 5 lines a second) |
| `text_chars` `tool_chars` `arg_chars` | the cuts of a text part, a result, a call's argument (3000, 300, 120); the text is cut 100 characters after the cut BEFORE the masking, so a secret that starts inside the cut is whole |
| `window` | the bytes read from a session file in one round (1000000: a PROPOSAL, not approved). A line longer than the window doubles the session's own window until the line fits |
| `go` | write any NEW value: the folders are listed and every file read again; nothing happens before the first write |

Folders are read as `Dir:`, a session file by the ranged `read(path, pos, window)` (docs/c1f-stdlib.md), so a file of any size is read piece by piece and never whole. A session is slurped in rounds of `batch` lines, one round on each beat of the clock (a setter chain does not come back to a field it wrote in the same round, docs/cliffhanger-fields.md rule 8): each round reads `window` bytes from `pos` and writes its turns and then `pos`, the number of BYTES of the file already taken (a line is taken when its newline was read; a half-written last line, or the line the window cuts, waits). When the window holds no whole line, the session's own `win` doubles and the round is read again. A later `go` reads only the lines after `pos`: an appended line adds one turn. A file shorter than `pos`, or whose first 200 bytes are not the ones taken at the first round, was rewritten: its turns are removed and the session starts again. A file edited in the middle with the same start is not noticed. Idempotent: a line is the turn `<session>:<its uuid>`, and a turn already in `members` is never written again.
Sessions of subagents (`<uuid>/subagents/*.jsonl`) are not read.

## An old babyseat (`Slurp:babyseat:<name>`)

An old seat's data is a SQLite file `seat.sqlite` (`c_field(k, body JSON ...)`, no schema version). It is read through a SQL PEER that the target seat declares at its start (the `peers` fact, `graphlink-sql serve --db <old seat.sqlite> --mode ro`, namespace of your choice: `--mode ro` opens the file immutable, SQLite writes nothing and takes no lock, so the source is byte for byte what it was; the old seat must not be running). The source says `ns` (that namespace) and writes `go`. Props: `ns`, `chat` (`main`), `batch` (messages a page and a round, 5), `go`. Peers see a file once: the old seat must be stopped while it is read, and a later change to its file is read after the peer is started again.
Two sessions are made: `SlurpSession:babyseat:<name>` (the chat) and `SlurpSession:babyseat:<name>-notes` (the `Memory` entities, role `note`). The chat reads BOTH old shapes (docs/rosie-migration.md): a message `membrane::Chat:<chat>:message:<id>` with `:turn` and `:turn:response` children becomes a `person` turn and a `seat` turn (at the turn's end), and a message of the new linked-list shape becomes one turn (`seat` when `sent_by` is `reactor`, else `person`); a reply that the migration already made a message of (`<ms>-p`) is not made twice. Paged by the message's `at` (`pos`), a page of `batch`; a re-slurp asks `at >= pos` and writes only what is not in `members`. Notes are paged by key the same way (`pos` is the last key). Not copied: vectors (the target embeds again), packs, settings, peer configs, commands, tool calls and costs.

## A new harness

One more getter, `SlurpSession.parse_<harness>`, and one arm `SlurpSession.raw getter WHEN this.h == '<harness>': this.parse_<harness>` in a pack above `slurp`. The getter returns null (nothing to do now), `{reset: true}` (the source was rewritten: remove the session's turns and start again), or `{rows, pos, more?}`: `pos` is where the next call goes on (a number of the harness's own), `more` says to ask again at once, and `rows` is a list of `{id, role, at, parts: [{kind: 'text'|'call'|'result', name?, text}], cwd?, branch?}` (`id`: the source's own id of the line, the same every time; `parts` are RAW: the masking and the cuts are the core's). The core numbers the turns (`n`), links them, masks, writes. The two adapters are `slurp_claude.c1f` and `slurp_babyseat.c1f`; opencode, codex, aider and gemini-cli are not built.

## Not built yet (what is missing)
- Polling. `Cron:<x>.fired` could write `go` (the pm app's standup does the same with a chat message), but the sidecar seat declares no cron peer; with one, `Cron.fired on-setter` writing `Slurp:<x>.go` is the whole job. Until then a person or Claude writes `go`.
- Loading the app on a `seat-launcher` seat: the launcher loads only the barest app. A seat started with `cliffvm run <packs> membrane/apps/barest.c1f membrane/apps/babyslurp.c1f` has it; on a launcher seat the packs are written to `Pack:<name>` (Help:packs).
- Other harnesses, a sessions filter by date, the `ai-title` line of Claude Code as the title.

## Tests
`seat-tests/tests/slurp_1143.rs` (Claude Code on synthetic fixtures, in-process), `seat-tests/tests/slurp_babyseat_1143.rs` (a synthetic old-shape sqlite file read by the REAL `graphlink-sql` peer of the dist, the file hashed before and after).
