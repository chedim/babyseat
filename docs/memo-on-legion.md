# Memo on the Legion

Memo, the head seat, lives on the Lenovo Legion Go (x86_64 Linux, 11 GiB of RAM, the machine that shows his face). The Mac keeps no running seat: it BUILDS (the Linux binaries), holds a cold backup of the old seat and, once the move is done, serves the 35B model as a remote worker (section "The 35B on the Mac": a design, not built); nothing more.
This page says what is built NOW; what is not done yet is under "The 35B on the Mac" (the design) and "Owed" and nowhere else.

**Status (2026-12-24): staged, NOT cut over.** The deploy, the units, the launcher and the check are built, and a copy of Memo's store ran on the Legion on port 4098 (the door answered, the peers `os`, `fs`, `legion-fs`, `legion-4b`, `legion-1b` were up, the face files were written to a scratch folder, `quick_check` was `ok`). Its round trip failed, so the Mac's seat is still Memo and `memo-seat.service` is installed but not enabled. What is in the way is under "Owed" (a model for the chat that fits the box, and the answer of the bridged model peer). Everything below says what the deploy does when those are settled.

## What runs where

| piece | where | how it starts |
|---|---|---|
| the seat (`seat-launcher`, the engine `cliffvm` 0.7.4, the packs and the page) | the Legion, `~/memo/` (`dist/` the program, `data/` the store), the door on port 4097 | `memo-seat.service` (enabled at boot) |
| the peers of the seat (`memo-os` `os`, `memo-fs` `fs`) | the Legion, children of the seat (shared-memory rings), the programs `/opt/graphlink/graphlink-os` and `-fs` that were built on the Legion (0.1.30) | the seat starts them (`scripts/legion/start_memo.py`); a peer whose program is not there is not started |
| the model peers `legion-4b` (Qwen3 4B) and `legion-1b` (Qwen3 1.7B), the OS peer `legion-os`, the file peer `legion-fs` (root `~/memo-home`, where the face files are) | the Legion, their own services (`membrama-4b`, `membrama-1b`, `graphlink-os`, `graphlink-fs`), listening on the Legion's address | enabled at boot; the seat reaches them through its `graphlink-bridge` peers `memo-legion-*` (the same names and namespaces as when the seat was on the Mac: only the address is now the Legion's own) |
| the face (`face-live.service`, the console on tty1) | the Legion | enabled at boot, and it WANTS `memo-seat.service`: the viewer that replaced the login also brings the seat up (a drop-in, `Wants=` and `After=`, never `Requires=`: the viewer starts when the seat does not) |
| builds of the Linux binaries | the Mac only | `scripts/deploy_legion.sh` fetches the pinned engine release (`CLIFFVM_VERSION`, target `x86_64-unknown-linux-gnu`); the Legion has a Rust toolchain (it built `graphlink` 0.1.30 and `membrama` itself on 2026-12-24) but the rule is that the Mac builds: a build on the Legion needs the operator's yes |
| the old seat's folder and store (cold backup) | the Mac, untouched | not running |

**The door** of the Legion's seat listens on the Legion's LAN address (`--bind`, port 4097), not on 127.0.0.1 as on the Mac: the page is opened from another machine. A page reached that way gets no cookie: it shows the sign-in screen and takes a token signed with the door secret (`docs/auth.md`); the door still answers nobody without a valid token. The staged copy (port 4098) stays on 127.0.0.1.

## What changed for Memo

- **The brain is smaller and quicker.** The Mac ran Qwen4-35B-A3B (31 GB, a Mac with 32 GB: the stalls of 2026-12-24 came from that). The Legion has 11 GiB for the model, the seat and the face together, so the chat is answered by Qwen3 4B Q4. Two ways were tried and neither is settled: (a) the seat's own model peer (`MEMO_MODEL`, namespace `membrama` as on the Mac, the program `/opt/membrama/membrama`): a second model does not fit next to the two that the services `membrama-4b` and `-1b` keep loaded (with both loaded `free` shows about 4 GB available, and a staged seat plus a third model took it to under 1 GB); (b) the existing `legion-4b` service reached through its bridge, with `Chat:main.server = legion-4b`: the request goes through and the peer answers, but with an error or very late, because the chat's prompt is longer than the model's context. This was reproduced on the Mac with the same bridge, the same seat and a 0.6B model behind `membrama serve --listen`, with a logging proxy between them: the peer sends its `sub` of `membrane::LlmRequest:` on connect, the bridge relays it, the seat's request arrives, and the reply in `legion-4b::Reply:<rid>` is `state: error`, `decode: Decode Error 1: NoKvCacheSlot` at a context of 4096 and `state: done` at 16384. So the transport is not the fault: the prompt is. The `membrama` build on the Legion (14:52) refuses nothing before it reads: an oversized prompt costs a full prefill first (`membrama` commit `be291b4` refuses it at once, with both sizes in the error; it is not built for the Legion), and the 4B service logs no request either way.
- **The chat's model is a field value, not a pack constant.** The move writes `Chat:main.server = legion-4b` once, through the door, after the cutover (`scripts/deploy_legion.sh cutover`).
- **The seat's memory budget** (`memory_budget_mb`) is 3072 on the Legion (12288 on the Mac): a proposal, not approved, sized to the 3 GB `MemoryHigh` of `memo-seat.service`.
- **Peers `cron` and `http` are built on the Mac** for the Legion (section above) and started by the seat; `lsp` is not carried over (no pack reads it). `os` and `fs` are the programs installed on the Legion (0.1.30).
- **Embeddings** (the vector of each sentence, `packs/embed.c1f`) still ask an Ollama at `seat_backend`: there is none on the Legion, so the seat asks the Ollama of the Mac (`MEMO_EMBED_BACKEND`, the Mac's address). While the Mac is off, the embedding queue says `stuck` with its reason (the pack's own state: nothing is lost, the sentences wait). See Owed.
- **The 35B** stays on the Mac (operator, 2026-12-24); today it is a model file that the Mac's own seat runs as its child peer, and nothing on the Legion can reach it. Making it a remote worker is the design below, not built.

## The 35B on the Mac, the chat on the Legion (design; not built, no branch: this page is the only change)

Operator, 2026-12-24: the 35B stays on the Mac. The Legion answers the person with its own small model and sends the heavy work to the Mac's 35B as a remote model peer. No new mechanism: the chat stage's two model slots (`Chat:main.server`, `Chat:main.work_server`, docs/reactor.md) and the TCP peer that `membrama` already has (`membrama serve --listen`, membrama's `docs/design.md` "Over TCP") and that the seat reaches through `graphlink-bridge connect` like the Legion's own services.

```
the Legion (12 GiB, x86_64)                               the Mac (32 GiB, arm64)
┌──────────────────────────────────────────────┐          ┌─────────────────────────────────────┐
│ memo-seat (door 4097; the chat stage)        │          │ NO seat                             │
│   Chat:main.server      = legion-4b ─────────┼─ bridge ─┤                                     │
│   Chat:main.work_server = mac-35b   ─────────┼─ bridge ─▶ membrama serve --listen             │
│ membrama-4b  7011 (Qwen3 4B, ctx 8192, Vulkan)│          │   --ns mac-35b, the 35B, ctx 16384  │
│ membrama-1b  7012   graphlink-os 7001         │          │ Ollama (the embeddings, as today)   │
│ graphlink-fs 7002   face-live (tty1)          │          └─────────────────────────────────────┘
└──────────────────────────────────────────────┘
```

**Roles.** The chat (it talks to the person, top level only) runs on `legion-4b`: `~/models/Qwen3-4B-Q4_K_M.gguf` (2,497,280,256 bytes), `--n-ctx 8192`, on the iGPU through Vulkan (the Ryzen Z1 Extreme, driver RADV). The workers (every fork and `think` the chat starts) run on `mac-35b`: the Qwen4-35B-A3B Q3_K_XL gguf the Mac runs today, context 16384 (the Mac's value, a proposal). `legion-1b` (`Qwen3-1.7B-Q8_0.gguf`, 1,834,426,016 bytes) stays as it is. Ports are the existing series of the Legion's services (`os` 7001, `fs` 7002, `4b` 7011, `1b` 7012); the Mac's listener takes 7013 (a proposal, not approved).

**What is reused, untested across two machines.** A worker whose model peer has no `entry` ends when its question is not taken in 120 seconds, and its note names the model (commit `574456bb`, docs/reactor.md): so a Mac that sleeps or is off costs the workers (they end with that note, the chat tells the person) and not the chat, which answers on the 4B. That rule was tested with a peer the seat does not run; it is expected, and not yet shown, that a bridge whose far end is off leaves the peer without an `entry`. Whether the bridge keeps retrying while the Mac is off or the seat must be restarted is open (`start_memo.py` gives every peer `restart_wait_s` 5 and `max_restarts` 60): step 4 below finds out.

**Does the chat's prompt fit the 4B?** One measured request of the chat stage (Mac seat, 2026-12-24 20:22, request `Chat-main-4439`): 11,221 characters (the system message 1,636 and the user message 9,585), about 2,800 to 3,700 tokens at 3 to 4 characters a token (an estimate: nothing tokenized it). That leaves 4,000 tokens or more of the 8192 for the answer, so it fits, with one sample and a seat that was in a loop when it was taken. `Chat:main.settings.max_new` is 8192 today, the whole context: the answer cannot use it, so the 4B's chat needs a smaller `max_new` (2048, a proposal). Without the `membrama` build of `be291b4` a prompt that does not fit costs a full prefill before it fails (section "What changed").

**The Mac's listener** (not built). `membrama serve --listen <the Mac's LAN address>:7013 --ns mac-35b --model <the 35B gguf> --n-ctx 16384 --val-cap 65536 --bank-cap 1048576 --max-banks 0 --secret-file <file> --tls-dir <dir> --tls-san <name>`: an address that is not loopback needs the secret file; the certificate is self-signed and made in `<dir>` at the first run. The Legion's seat gets one more bridge in `scripts/legion/start_memo.py` (`bridge("mac-35b", 7013, 65536)`, with the Mac's certificate and the remote token copied to `~/memo/data/peers/` once, mode 600, never printed or committed: docs/auth.md). The Mac starts it at login and restarts it when it fails, by a LaunchAgent (proposed; installing one is a persistent setting on the Mac and needs the operator's yes); it does not keep the Mac awake.

**Can `membrama` for the Legion be built on the Mac?** (read-only findings)
- The `membrama` in the repo has the GPU backend off (`default-features = false`; `metal` only on macOS). The one on the Legion links `libvulkan.so.1` and `libstdc++`, and was built there from a copy whose `Cargo.toml` has `features = ["vulkan", "common"]` and whose `cli.rs`, `main.rs` and `peer.rs` differ from the repo's commit `5795028`: it cannot be rebuilt from the repo today.
- A Vulkan build cannot be the static musl build the peers are: it loads `libvulkan` at run time, so the target is glibc (`x86_64-unknown-linux-gnu`). On the Mac that needs `zig cc` for the target (the wrappers exist for musl), the Vulkan headers, `glslc` and a `libvulkan` to link; `llama-cpp-sys-2` compiles ggml's Vulkan shaders. Possible in principle; not tried.
- A CPU-only build (no Vulkan) cross-builds more simply, but the 4B's prompt read is then several times slower than on the iGPU (my estimate, 3 to 5 times; not measured). A chat prompt of about 3,000 tokens would take tens of seconds.
- The Legion itself has `cargo`, `gcc`, `glslc` and the build folder of `membrama`; the ggml objects are cached there, so a build after a source change recompiles `membrama` and not llama.cpp (minutes; not timed). It runs next to the loaded 4B and 1.7B services (about 4 GB available): a build on the Legion needs the operator's yes.
- Either way the Mac's own `membrama` (`dist/seat-head/bin/membrama`, 02:44) predates `be291b4` and is rebuilt for the listener.

**Steps, in order, each with its check.**
1. Make the repo the source of the Legion's binary: commit a `vulkan` feature (Linux) to `membrama`'s `Cargo.toml`, and decide each of the three differing files (keep, or drop). Check: the Legion's tree and the repo's give no diff.
2. Build `membrama` at `be291b4` and later, for the Legion (the operator chooses where, see the decisions) and for the Mac. Check: `a_prompt_longer_than_the_context_fails_before_the_model_reads_any_of_it` passes on the Mac; on the Legion an oversized prompt fails at once with both sizes (a model run on the Legion: it needs the operator's yes).
3. Swap `/opt/membrama/membrama` (the old one kept as `.pre-<time>`) and restart `membrama-4b` once. Check: `Vm:legion-4b` is up through the staged seat (port 4098); a normal chat message is answered by it, and the time is written down.
4. Prove the Mac's listener with a small model first: the Mac's seat holds the 35B (19 GB), which cannot be loaded twice. Run a 0.6B behind `--listen` on the Mac, reach it from the staged seat through `memo-mac-35b`, set `work_server`, and have a worker answered. Check: `Vm:mac-35b` is up; the worker answers; with the Mac's listener stopped the worker ends in 120 s with the note naming the model, the chat still answers on the 4B, and the bridge's behaviour when the far end is off is written down here.
5. Staged round trip with `Chat:main.server = legion-4b`, `work_server = mac-35b` and `max_new` 2048: `MEMO_ROUNDTRIP=legion-4b scripts/legion/check_memo.sh 4098 os fs legion-os legion-fs legion-4b legion-1b cron http mac-35b`. Check: it passes, and `free` on the Legion with the staged seat running is written down (nobody has measured it).
6. Cutover, `scripts/deploy_legion.sh cutover`: a snapshot of the Mac's store taken just before (`sqlite3 .backup`), the Mac's seat stopped, the Mac's listener started with the real 35B, `memo-seat.service` started, `Chat:main.server` and `work_server` written once through the door (the chat's own configuration has no launch fact: `docs/messenger.md`). Check: `check_memo.sh 4097` with the round trip, and one question that starts a fork on the 35B.
7. Afterwards: enable the face drop-in, then a reboot of the Legion and of the Mac, each time checking that the other side reconnects without a hand.

**Where Memo's data is after the move.** On the Legion: `~/memo/data/` (`seat.sqlite` with its `-wal` and `-shm`, `admin.token`, `door.secret`, `peers/`). Backups are `sqlite3 ... ".backup <path>"` copies kept off the Legion. The store that moves is today's: erased on 2026-12-24 at 20:23 and configured (a fresh store with the chat set up); the old history is the Mac's `.membrane-i/seat.sqlite.pre-erase5` (about 10 MB, 1,056 entities) and does not move. The Mac's `.membrane-i` stays as it was at the cutover, not running, and is what "Rolling back" starts from.

**Risks.** (1) The Mac sleeps or is off: workers end with a note, the chat works, the embeddings wait. (2) The Mac's LAN address changes: the bridge dials a stale address; a reserved address on the router, or the Mac's `.local` name with `--tls-san` (untested). (3) The token and certificate are on the LAN: the listener checks every hello against the secret and the bridge pins the certificate; rotating means copying a new secret. (4) The Legion's 12 GiB: with the 4B and 1.7B loaded, the face, the peers and some scratch work, about 4 GB were available (measured 2026-12-24); the seat's own use there is unmeasured outside the staged run (step 5), and the voice peer (disabled) would add its models. (5) The chat on the 4B is a smaller brain than the 35B the person talks to today.

**Proposals, not approved:** port 7013; context 16384 for the 35B; `max_new` 2048 for the chat; the LaunchAgent; a vulkan feature in `membrama`'s `Cargo.toml`; which machine builds `membrama` for the Legion.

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
- A model for Memo's chat that answers and fits: the design is "The 35B on the Mac" above (the chat on `legion-4b` with `membrama` of `be291b4` built for the Legion, the chat prompt measured to fit once, `max_new` lowered); the seat's own 4B peer instead of `membrama-4b` is not the plan.
- The chat on Claude (the key comes from the seat's environment; see `docs/voice-presence.md` and the chat-stage design for what it needs).
- The 35B as a remote peer of the Legion's Memo (`mac-35b`, a `graphlink-bridge` to a `membrama serve --listen` on the Mac): the design above, steps 1 to 7; nothing of it is built.
- An embedder on the Legion (installing Ollama or serving embeddings from `membrama` is a download: it needs the operator's yes); today the embeddings ask the Mac's Ollama through the `http` peer, so they wait while the Mac is off.
