# Deploying to and wiping a running seat (Memo)

Two commands, run from a checkout, against a seat on another machine over ssh. Both are shell (the deploy is host-side); the behaviour of the seat stays in c1f. Nothing has a default: the target and every number come from the owner. No token is read by the scripts and nothing of the chat is printed (counts, ids, paths and codes only).

Target, by environment: `MEMO_HOST` (an ssh host or alias), `MEMO_UNIT` (the systemd unit), `MEMO_DIR` (the seat's folder: `dist/` the program with `packs/` and `apps/`, `data/` the store `seat.sqlite`), `MEMO_PORT` (the door) at `MEMO_DOOR_HOST` (the address the seat binds with `--bind`: a seat bound to the LAN address does not answer on 127.0.0.1). The target needs `sh`, `python3` (its `sqlite3` module: there is no sqlite3 command), `curl`, `systemctl`, `journalctl`, `ps`, and `sudo -n` for stop, start and restart. The machine that runs the scripts needs `git`.

## `scripts/memo_deploy.sh <commit> --wait <s> --quiet-for <s> --min-gap <min> --boot-wait <s> [--dry-run]`

1. Exports `membrane/packs` and `membrane/apps` of the commit (`git archive`, a clean tree) and compares the sha256 of every file with the target's `dist/packs`, `dist/apps`. Only the files that differ are sent; target files that match no file of the commit are reported and left alone. Everything else in the repository (docs, tests, ...) is not deployed.
2. `--dry-run` prints `change <path>` / `extra  <path>` lines and stops: nothing on the target is touched.
3. Refuses unless the unit's definition (`systemctl cat`) sets `PYTHONSAFEPATH=1`, and refuses when the unit's main process is younger than `--min-gap` minutes (never two restarts back to back).
4. The quiet gate: the journal table of the store (`c_journal`) must not move for `--quiet-for` seconds (no turn in flight); it is tried again until `--wait` seconds have passed, then the deploy stops with nothing touched.
5. Backups, before the first byte is changed: `dist` is copied to `dist.pre-<HHMMSS>` (`cp -a`), the store to `data/backups/seat-<HHMMSS>.sqlite` (the sqlite3 module's `backup`, consistent while the seat runs).
6. Each changed file is written as `<name>.new`, then moved over.
7. Exactly one `systemctl restart <unit>`.
8. Checks, within `--boot-wait` seconds for the door: the door answers 200 at `MEMO_DOOR_HOST:MEMO_PORT` (401 without a token counts as up); `PRAGMA quick_check` is `ok`; the target's files match the commit's; the unit is `active`; the journal since the restart has no `SIGSEGV`, `SIGABRT` or `Traceback`; `NRestarts` is 0. RSS and CPU of the main process are printed.
9. A failed check rolls back: `dist` moves to `dist.failed-<HHMMSS>`, `dist.pre-<HHMMSS>` moves back, the unit is stopped and started. The store is NOT restored (a failed boot may not have touched it; the backup path is printed): that is the owner's call.

## `scripts/memo_wipe.sh <1|2|3> --boot-wait <s> [--yes-wipe]`

There is no backup: the owner said so. The script prints the row counts of `c_field`, `c_journal`, `c_vectors` and, for scopes 2 and 3, of each key pattern, then REFUSES unless `--yes-wipe` is given.

| scope | deletes | state |
|---|---|---|
| 1 | everything: the store (`seat.sqlite`, `-wal`, `-shm`) after one stop; one start; door and `quick_check` checked. The door secret, the admin token, the peers' credentials and the packs are outside the store and stay | built |
| 2 | scope 3, plus keys `membrane::Memory:*`, `membrane::Vector:*`, `membrane::Embed:*` and every row of `c_vectors`; keeps `Setting:`, `Settings:`, `Character:`, `Voiceprint:`, `Peer:`, `Peers:` | refused: UNDECIDED |
| 3 | chat only: keys `membrane::Chat:*:message:*`, `membrane::Chat:main:time:*`, `membrane::Chat:session:*` (the row `membrane::Chat:main` stays: it holds the chat's server and settings) | refused: UNDECIDED |

**UNDECIDED (scopes 2 and 3 refuse until the owner decides):**
- the journal (`c_journal`): rows are the state, the journal is the replay; whether a wipe of rows must also trim the journal, and which of its keys belong to the chat or the memories, is not known on the code side;
- the body of `Chat:main` itself (an open request, the turn state) when the chat is wiped;
- the families `Goal:`, `ForkReport:`, `Session:`, `Person:`, `MemoryConfig:`: memory, chat or settings?
- that the keys really carry the `membrane::` namespace prefix for `Memory:`, `Vector:`, `Embed:` (seen for `Chat:` in `seat-tests/tests/chat_keys_1143.rs`): the printed counts show a pattern that matches nothing.

Tests: `tests/wrapper/test_memo_deploy.py` (a fake target: a local folder, with `ssh`, `sudo`, `systemctl`, `ps`, `curl`, `journalctl`, `sleep` stubbed on the PATH): the dry run, one restart, the minimum gap, `PYTHONSAFEPATH`, the quiet gate, the rollback, the wipe's refusals and scope 1.

Older, Legion-specific steps (build, the cutover): `docs/memo-on-legion.md`.
