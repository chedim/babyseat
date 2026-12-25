# Memo on the Legion

Memo, the head seat, lives on the Lenovo Legion Go (x86_64 Linux, 11 GiB of RAM, the machine that shows his face). The Mac keeps no running seat: it BUILDS (the Linux binaries) and holds a cold backup of the old seat, nothing more.
This page says what is built NOW; what is not done yet is under "Owed" and nowhere else.

**Status (2026-12-24): staged, NOT cut over.** The deploy, the units, the launcher and the check are built, and a copy of Memo's store ran on the Legion on port 4098 (the door answered, the peers `os`, `fs`, `legion-fs`, `legion-4b`, `legion-1b` were up, the face files were written to a scratch folder, `quick_check` was `ok`). Its round trip failed, so the Mac's seat is still Memo and `memo-seat.service` is installed but not enabled. What is in the way is under "Owed" (a model for the chat that fits the box, and the answer of the bridged model peer). Everything below says what the deploy does when those are settled.

## What runs where

| piece | where | how it starts |
|---|---|---|
| the seat (`seat-launcher`, the engine `cliffvm` 0.7.4, the packs and the page) | the Legion, `~/memo/` (`dist/` the program, `data/` the store), the door on port 4097 | `memo-seat.service` (enabled at boot) |
| the peers of the seat (`memo-os` `os`, `memo-fs` `fs`) | the Legion, children of the seat (shared-memory rings), the programs `/opt/graphlink/graphlink-os` and `-fs` that were built on the Legion (0.1.30) | the seat starts them (`scripts/legion/start_memo.py`); a peer whose program is not there is not started |
| the model peers `legion-4b` (Qwen3 4B) and `legion-1b` (Qwen3 1.7B), the OS peer `legion-os`, the file peer `legion-fs` (root `~/memo-home`, where the face files are) | the Legion, their own services (`membrama-4b`, `membrama-1b`, `graphlink-os`, `graphlink-fs`), listening on the Legion's address | enabled at boot; the seat reaches them through its `graphlink-bridge` peers `memo-legion-*` (the same names and namespaces as when the seat was on the Mac: only the address is now the Legion's own) |
| the face (`face-live.service`, the console on tty1) | the Legion | enabled at boot, and it WANTS `memo-seat.service`: the viewer that replaced the login also brings the seat up (a drop-in, `Wants=` and `After=`, never `Requires=`: the viewer starts when the seat does not) |
| builds of the Linux binaries | the Mac only | `scripts/deploy_legion.sh` fetches the pinned engine release (`CLIFFVM_VERSION`, target `x86_64-unknown-linux-gnu`); there is no cargo on the Legion |
| the old seat's folder and store (cold backup) | the Mac, untouched | not running |

**The door** of the Legion's seat listens on the Legion's LAN address (`--bind`, port 4097), not on 127.0.0.1 as on the Mac: the page is opened from another machine. A page reached that way gets no cookie: it shows the sign-in screen and takes a token signed with the door secret (`docs/auth.md`); the door still answers nobody without a valid token. The staged copy (port 4098) stays on 127.0.0.1.

## What changed for Memo

- **The brain is smaller and quicker.** The Mac ran Qwen4-35B-A3B (31 GB, a Mac with 32 GB: the stalls of 2026-12-24 came from that). The Legion has 11 GiB for the model, the seat and the face together, so the chat is answered by Qwen3 4B Q4. Two ways were tried and neither is settled: (a) the seat's own model peer (`MEMO_MODEL`, namespace `membrama` as on the Mac, the program `/opt/membrama/membrama`): a second model does not fit next to the two that the services `membrama-4b` and `-1b` keep loaded (with both loaded `free` shows about 4 GB available, and a staged seat plus a third model took it to under 1 GB); (b) the existing `legion-4b` service reached through its bridge, with `Chat:main.server = legion-4b`: the request goes through and the peer answers, but with an error or very late, because the chat's prompt is longer than the model's context. This was reproduced on the Mac with the same bridge, the same seat and a 0.6B model behind `membrama serve --listen`, with a logging proxy between them: the peer sends its `sub` of `membrane::LlmRequest:` on connect, the bridge relays it, the seat's request arrives, and the reply in `legion-4b::Reply:<rid>` is `state: error`, `decode: Decode Error 1: NoKvCacheSlot` at a context of 4096 and `state: done` at 16384. So the transport is not the fault: the prompt is. The `membrama` build on the Legion (14:52) refuses nothing before it reads: an oversized prompt costs a full prefill first (`membrama` commit `be291b4` refuses it at once, with both sizes in the error; it is not built for the Legion), and the 4B service logs no request either way.
- **The chat's model is a field value, not a pack constant.** The move writes `Chat:main.server = legion-4b` once, through the door, after the cutover (`scripts/deploy_legion.sh cutover`).
- **The seat's memory budget** (`memory_budget_mb`) is 3072 on the Legion (12288 on the Mac): a proposal, not approved, sized to the 3 GB `MemoryHigh` of `memo-seat.service`.
- **Peers `cron` and `http` are built on the Mac** for the Legion (section above) and started by the seat; `lsp` is not carried over (no pack reads it). `os` and `fs` are the programs installed on the Legion (0.1.30).
- **Embeddings** (the vector of each sentence, `packs/embed.c1f`) still ask an Ollama at `seat_backend`: there is none on the Legion, so the seat asks the Ollama of the Mac (`MEMO_EMBED_BACKEND`, the Mac's address). While the Mac is off, the embedding queue says `stuck` with its reason (the pack's own state: nothing is lost, the sentences wait). See Owed.
- **The 35B** stays on the Mac as a model file only; it is not a peer (see Owed).

## Building the Linux programs on the Mac

The release has no peer programs attached, so the Linux x86_64 peers the seat needs (`graphlink-cron` and `graphlink-http`, version `GRAPHLINK_VERSION`) are built on the Mac, static, for the target `x86_64-unknown-linux-musl`: `cargo install graphlink-<peer> --version "$(cat GRAPHLINK_VERSION)" --locked --target x86_64-unknown-linux-musl --root <dir>`, run with rustup's own `cargo` and `RUSTC` (`rustup which --toolchain stable cargo`): the `cargo` on the PATH of the Mac is Homebrew's, and `rustup run stable` still finds it first, so it does not see rustup's targets.
- The target's standard library is one rustup component (`rustup target add --toolchain stable x86_64-unknown-linux-musl`, 41.3 MB). With it, a pure-Rust peer links with Rust's own `rust-lld` and nothing else: that is `graphlink-cron`.
- `graphlink-http` speaks TLS through rustls and `ring`, which compiles C: for that the Mac needs a C compiler and a linker for the target, and `zig` (0.17.1 for macOS arm64, the archive checked against the sha256 of ziglang.org's `index.json`) is both. The two wrappers `scripts/legion/zigcc` and `scripts/legion/zigar` are the whole glue: `zig cc -target x86_64-linux-musl` and `zig ar`; `ZIG` names the binary. `scripts/deploy_legion.sh build` sets `CC_x86_64_unknown_linux_musl`, `AR_x86_64_unknown_linux_musl` and `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER` to them, and `-C link-self-contained=no` (zig supplies the C runtime start files: with Rust's own as well the link fails on a duplicate `_start_c`). `ZIG` must name the binary.
- The seat needs no `graphlink-lsp`: no pack reads an `lsp` namespace, so the `memo-lsp` peer of the Mac's launcher is not carried over.
- One build at a time, under `nice -n 15`, and not while the Mac's memory that can be reclaimed (free, inactive, purgeable) is under 1 GB (`vm_stat`): the Mac's seat holds the 35B model.

## Deploying (one command)

`scripts/deploy_legion.sh <step>`, run on the Mac; `LEGION` names the ssh host (an alias in `~/.ssh/config`), `MEMO_EMBED_BACKEND` the Mac's Ollama address.

1. `build` — fetches `cliffvm-<CLIFFVM_VERSION>-x86_64-unknown-linux-gnu` from the project's GitHub release (the checksum and the manifest are checked by `scripts/dist/fetch_cliffvm.sh`; only `cliffvm`, `seat-launcher` and `graphlink-bridge` of it are used: the others it builds are for the Mac), and takes `membrane/packs` and `membrane/apps` from `git archive HEAD` (never from the working tree: a deploy is what is committed).
2. `push` — copies them to `~/memo/dist/` on the Legion (the previous `dist/` is kept as `dist.pre-<time>`), installs the unit `scripts/legion/memo-seat.service` (not enabled: the cutover enables it and installs `scripts/legion/face-live-memo.conf` as a drop-in of `face-live.service`, so that a restart of the viewer cannot start a seat before the cutover).
3. `stage` — copies a consistent snapshot of the Mac's store (`sqlite3 .backup`, never the live file's bytes) and the peer credentials to `~/memo/stage/` and starts a second seat on port 4098 (`MEMO_STAGE=1`: the face files go to a scratch folder, never to the real face), for the checks.
4. `cutover` — waits until the Mac's seat is quiet, stops it by the pids of its own processes, takes the final snapshot, replaces the Legion's store with it (the staged one is kept as `data.pre-<time>`), starts `memo-seat.service` on port 4097, writes `Chat:main.server`, and runs the check.
5. `update` — what every later deploy is: `build`, `push`, `systemctl restart memo-seat` after the check that no person's turn is busy.

The data folder of the Legion's seat is `~/memo/data` (`seat.sqlite`, `admin.token`, `door.secret`, `peers/`). The door secret is the same file as the Mac's (copied, mode 600, never printed or committed), so the page's sign-in cookie keeps working at the new address; the admin token is written new at every start of a seat (`docs/auth.md`), on the Legion in `~/memo/data/admin.token`, mode 600.

## Checking

`scripts/legion/check_memo.sh <host> <port>` (runs from the Mac or on the Legion; the token is read from `MEMO_TOKEN_FILE`) asks the door, nothing else: the door answers; `Chat:main` exists and names its server; the peers `os`, `fs`, `legion-os`, `legion-fs`, `legion-4b`, `legion-1b` are up; the face files are fresh (written in the last 30 s: a number that is a proposal, not approved); the journal's rows are counted; `quick_check` of the store is `ok`. It exits non-zero at the first failure and says which. `scripts/deploy_legion.sh` runs it after `stage` and `cutover`.

## Backing up

The store is one SQLite file (about 10 MB). `sqlite3 ~/memo/data/seat.sqlite ".backup <path>"` takes a consistent copy while the seat runs; keep the copy off the Legion. The cold backup of the Mac's old store is `.membrane-i` of the Mac, and it is left as it was at the cutover.

## Rolling back

1. On the Legion: `sudo systemctl stop memo-seat` (the face keeps showing its last mood).
2. On the Mac: start the old seat from its backup, `dist/seat-head/restart.sh` (it uses `.membrane-i`, which the cutover did not change). Whatever Memo learned on the Legion after the cutover is in `~/memo/data/seat.sqlite`; copy it off before deciding.
3. The face files are written by whichever seat runs: with the Mac's seat up again, `face_ns` still reaches the Legion's file peer.

## Owed

- A reboot test of the whole chain (`systemd-analyze verify` and a `systemctl restart face-live` were run, not a reboot).
- A model for Memo's chat that answers and fits: either `membrama-4b` stops and the seat's own peer takes the 4B (a change of what runs on the Legion that needs the operator's yes), or the prompt of the chat (the chat-stage work) is made to fit the 4B's context (8192) and `membrama` of `be291b4` is built for the Legion.
- The chat on Claude (the key comes from the seat's environment; see `docs/voice-presence.md` and the chat-stage design for what it needs).
- The 35B as a remote peer of the Legion's Memo (`memo-mac-35b`, a `graphlink-bridge` to the Mac's membrama) for background work while the Mac is up: not built.
- An embedder on the Legion (installing Ollama or serving embeddings from `membrama` is a download: it needs the operator's yes); today the embeddings ask the Mac's Ollama through the `http` peer, so they wait while the Mac is off.
