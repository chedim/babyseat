# Help:babyslurp - sessions of other harnesses and old seats into this graph

Nothing is read until a source exists and its `go` is written. A source is an entity: `Slurp:claude-code` (Claude Code's sessions, the folder `~/.claude/projects`) or `Slurp:babyseat:<name>` (an old seat's store, read through the sql peer whose namespace is its `ns`).

Write `Slurp:claude-code.go` with any new value (a number that grows, the time) and the sessions appear as `SlurpSession:claude-code:<uuid>` with turns `SlurpTurn:...` in order (`prev`, `next`, `n`, `role`, `at`, `text`); write `go` again to read what was added since. `projects` (a list of folder names) limits it, `batch` is the lines read per round, `max_bytes` skips a file that is too large (`SlurpSession.state` says why).

Secrets are masked before anything is stored (`sk-`, `ghp_`, `Bearer ...`, `AKIA...`, private key blocks, `password=` pairs): best effort, not a guarantee. Thinking is never stored; a tool call is one short line and a result its first characters. docs/babyslurp.md has everything else.
