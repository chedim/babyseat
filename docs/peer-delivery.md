# Peer delivery: programs on machines as entities

**Status: design, not built (branch `main`).** Nothing on this page exists yet except where it says so. Written 2026-12-25 after the night the seat moved to the Legion (`docs/memo-on-legion.md`). Every number and name here is a proposal, not approved.

## Why

What went wrong that night, all of it by hand:

- **Programs started by hand with `nohup` have no owner.** A bridge and its peer, started on the Mac for the Legion's seat to reach, were gone within the half hour; nobody was told, and the pid files were then overwritten by a later start.
- **The seat's "started again every 30 s" is false for a killed bridge.** The Legion's bridge to the Mac was killed by its pid; the seat started it again, and the new process ended at once on `cannot attach the seat's cell table: cannot open region` every 30 s, with `Vm:mac-35b` `gone` until the seat itself restarted (`docs/memo-on-legion.md`, found, not fixed; the fix is the seat's, `cliffvm:src/peers.rs`).
- **The wrong build ran.** A peer built without TLS (`--tls-dir` refused), a bridge older than the owner mode (`graphlink-bridge own`), a peer built from a source nobody recorded: each found by trying it.
- **Certificates, tokens and secrets were copied by hand** between machines, and a token has a life: the speech peer's, minted for 30 days on 2026-12-25, ends about 2027-01-24, and nothing says so.

## The shape

**A program on a machine is an entity.** It says what runs, where, and with what: nothing about it lives only in a shell history, a unit file or a launch plist that somebody wrote.

| property | what it holds |
|---|---|
| `machine` | the machine that runs it |
| `binary`, `version`, `sha256` | the program's name, the release or commit it is built from, and the checksum of the file that must be run |
| `argv` | the flags, as a list (no secret in it) |
| `regions` | the ring numbers (`slots`, `key-cap`, `val-cap`, `epoch`, `spins`, `depth`, `ring`): the peer and its bridge must agree, so they are written once and both read them |
| `secret`, `cert`, `token` | the NAMES of the files on the machine (never their content) and the day a token ends |
| `again` | the seconds between two starts and how many (the seat's `run` fact has these today) |

The class and property names are proposals (decision 1).

**A supervisor per machine runs exactly what the entities say, and starts it again.** launchd on the Mac, systemd on the Legion; nothing new is written in Python or in a new program. The seat renders the unit or the plist from the entity into a file through the machine's file peer, and loads it through the machine's OS peer (`daemon-reload`, `launchctl bootstrap`): both peers exist (`docs/memo-on-legion.md`). What the supervisor runs is what the entity says; a program that is not an entity is not run by it.

**Health is the link state, written back to the graph.** `Vm:<ns>.link` is already `up` or `gone` for every peer the seat reaches. A getter on the program entity reads it (`up`, `gone`, or `never` for one that has not connected), and a peer that is down is visible where the person looks: the page's components list (`docs/settings-groups.md`) and one chat line when it has been `gone` for more than an owner's number of seconds.

**Delivery is a pull, and a checksum that does not match the entity is refused.** The machine fetches the file the entity names, checks its sha256 against `sha256`, and does not run it on a mismatch; a file already there with the right checksum is not fetched again. This is `scripts/dist/fetch_cliffvm.sh`: the tarball's `.sha256`, then its `MANIFEST.sha256` file by file, then its `VERSION`, and nothing left behind when a check fails.

**Credentials stay out of the graph.** The link's secret is a file of 64 hex characters on the owner's machine (mode 600); a token is minted from it (`graphlink token mint --secret-file <file> --sub <sub> --ns <ns> --ttl <seconds>`), copied to the connecting machine, and carries its own end. The entity holds file names and the day a token ends, never a value. A getter `token_days_left` is shown with the peer, so an ending token is a number on the page and not a night spent finding out.

**The owner-bridge rule.** Peers are shared-memory programs; bridges carry the TCP (`docs/tcp-peers.md` in graphlink). On the machine that runs the peer, `graphlink-bridge own` makes the rings and listens (TLS, a secret); on the seat's machine, `graphlink-bridge connect` dials it. A peer is the same program on either side of that. Today several peers also carry a TCP listener of their own (`--listen`: `graphlink-os`, `graphlink-fs`, `graphlink-speech`, `graphlink-voice`, `membrama`): that is the debt, and decision 6 says how it goes.

## What a machine needs to join

One supervisor (launchd or systemd, already there), the bridge binary, the binary of each peer it serves, and a secret file per link. Then its programs are entities, and the supervisor runs them. The first install of those pieces is by hand, once, from the steps in this page's decision 9; every later change is an entity write.

## Rollback

An entity keeps the version and checksum it had before (`was`). Writing them back makes the supervisor run the previous file, which is still on the machine beside the new one (a binary is kept under its checksum, never overwritten). A program that cannot be fetched or fails its checksum leaves the previous one running.

## Open decisions

1. **The class and where it lives.** `Peer:<ns>` already is a model peer's settings entity (`staged`, `continuous`), so a program entity cannot reuse it. Example: `Program:legion:graphlink-os` next to `Peer:legion-os`. **Pick:** a new class `Program`, one entity per program per machine, named `Program:<machine>:<name>`.
2. **How a machine's supervisor learns what to run.** (a) The seat renders the unit or plist into a file through the machine's file peer and reloads through its OS peer; nothing new is installed. (b) A small agent on each machine reads the entities itself. Example: changing `argv` of the Mac's bridge rewrites its plist and restarts it under (a). **Pick:** (a): no new program, only the two peers every machine already has.
3. **Where binaries are pulled from.** (a) GitHub release assets of graphlink, per target, with a `.sha256` like cliffvm's. (b) The build machine serves them through its file peer. Example: the Legion's bridge of tonight came from a Mac cross-build that needed a C linker; with (a) it is a download with a checksum. **Pick:** (a), the same fetch script shape; until the release exists, a machine builds and records the checksum in the entity.
4. **A token's life and its renewal.** The speech peer's token ends in 30 days; the `mac-35b` one was minted for one year (a proposal). Example: on 2027-01-24 the Legion's bridge to the speech peer is refused with `refused: auth` and Memo stops speaking. **Pick:** one year for links inside the house, a `token_days_left` shown on the page, and a renewal that is one entity write that mints a new token and installs it; the number of days is the owner's.
5. **One `own` bridge per peer, or one for many.** `graphlink-bridge own` takes one `--peer` today. Example: the Mac serves the 35B and could serve a second peer, which means a second bridge process on a second port. **Pick:** one per peer: each has its own rings, secret and restart, and a dead one takes down only itself.
6. **How the peers' own `--listen` retires.** Example: `graphlink-os serve --listen` works today on the Legion, so it stays until the Legion runs `graphlink-bridge own` for it. **Pick:** one peer at a time, after its machine has the bridge pair running under the supervisor and the seat reaches it through `connect`; its tests move to the bridge; the shared `graphlink-net` owner code (`TcpOwner`) is what `own` uses; `membrama` last, because it is the one that loads a 35B model.
7. **Who restarts what.** The seat already supervises the bridges it starts (`run` in the `peers` fact) and gives up after `max_restarts`; a machine's supervisor would restart the programs that serve the seat. Example: the Legion's bridge to the Mac is the seat's, the Mac's `own` bridge is launchd's. **Pick:** keep the split, and fix the seat's killed-bridge bug first (the new process must attach a cell table that still exists), because no design helps while a restarted bridge cannot attach.
8. **What a down peer shows.** Example: the Mac's bridge goes `gone` at 03:10. **Pick:** a row in the components list from the first minute, and one chat line only after it has been `gone` for more than an owner's number of seconds (no number is set here), so a sleeping Mac does not talk all night.
9. **The first install on a new machine.** Example: the Mac today has a bridge binary in a folder under `~` that nobody recorded. **Pick:** a written list of steps (put the bridge and the OS and file peers in place, make the secret, load the two units) and no script until a second machine really joins, so the script is written from two cases and not one.

## Why a peer stops answering: the transport must tidy itself (design, not built, branch `main`)

2026-12-25: the chat sat 20 minutes on one model question. The Mac's `graphlink-bridge own` logged `cannot publish "...LlmRequest:...-284..." yet: the table is full (8192 slots)` 7.9 million times (a 1 GB log), then `accept: Invalid argument` and exited; the 35B was idle (the request never reached it). Restarting things only hid it. The rule behind the fixes (operator): **a message is delivered, then it is gone.** The peer that reads what is meant for it tidies it up; a bigger table only delays the day it fills, so none is proposed.

**What the code does today** (read, not run; where it could not be shown it says so):

- **Who frees what.** A table has ONE writer, its owner (`graphlink:docs/shared-memory.md` section 1), so a consumer cannot erase a key. "The consumer frees" is therefore two steps the code already has: the consumer says it saw a removal (`Reclaim::after`: an ack cell in its own table), and the owner reuses the slot. The seat retires its request nodes once the answer is taken (`membrane/packs/reactor.c1f` 244-249, 482-484); the model peer retires the reply and chunks of a retired request (`membrama` `src/peer.rs`, commit c9c3728, test `tests/reclaim.rs`) and acknowledges the seat's removals. The seat's table side tombstones a retired node's props as well as the node (`cliffvm:src/peers.rs` 893-905, "its props too, not only its node cell").
- **The leak (the root cause of the full table).** The bridge's inward side tombstones the node cell only: `graphlink-bridge/src/lib.rs` 164, `ValBody::Gone => self.put(ekey, ..., Gone, ...)`, while `Props` puts the node cell AND every prop cell (158-161). A retired request therefore frees one slot and keeps about all the rest `Live` for the life of the table. The bridge started 01:22; the table was full at request 284: about 29 slots a request, none ever returned (8192 / 284). The Lenovo store held only 2 requests and 4 messages, so the seat does retire; the slots were lost in the bridge. Not run: the same count on a fresh table with the fix.
- **Does the bridge forward deletes both ways?** Yes at node level (`lib.rs` 250-273 sends `gone` for a node that is not live; 164 receives it), but see the leak above: the receiving side frees one cell of the node.
- **The log and the bridge's death.** `Published::retry` (`lib.rs` 152) takes the pending map, so `put` finds the key absent and logs it again at every retry (every 5 ms): 7.9 million lines. `lib.rs` 350: any `accept` error is `fail(...)`, which exits the whole bridge; on macOS a connection reset before `accept` returns `EINVAL`, so one dropped client ended an `own` bridge that is meant to serve one remote after another. Whether the full table caused the error: not shown; it did not need to.
- **The `-sc` region (cliffvm).** `fresh_rings` (`peers.rs` 564) remakes `-ctl` and keeps the seat's table ("it is the seat's"); a bridge `connect` attaches `-sc` once at start and exits when it is missing (`lib.rs` 417). The Lenovo log said `cannot open region /gl-memo-mac-35b-sc` 16 times, then the link came back with no seat restart. Who removed or never made the region: NOT established (no process of the seat removes `-sc` after its start: `remove_region` is called at `peers.rs` 372 and 566 only). Needs a look on the Lenovo while it happens.
- **The question that was never asked again (the seat).** The rule exists (`docs/reactor.md` "A question the peer never took is asked again"; `reactor.c1f` `slost`, `sgo`, 542-549), but its test forges the input (`reactor_staged_1143.rs` 176-187 writes `asked_at = 1.0` and never lets the clock pass 120), so nothing shows that the clock alone re-asks. And `Vm:mac-35b.link` read `up` since 01:30:15 across a seat restart at 02:17 while no bridge was attached (its `updated` is older than the boot; `Vm:legion-voice`, new, was written at 02:17:12): the stored `up` of a peer is not reset when the seat starts, so `sgo` (`Vm:<ns>.link == 'up'`) kept asking a peer that was not there.

**The fixes, each with the test that must fail first, and where it belongs:**

1. **Bridge frees every cell of a gone node** (graphlink, `graphlink-bridge/src/lib.rs` `val`). Test (`graphlink-bridge/tests/bridge.rs`, with the shape of the one at 560): a table of N slots takes 10 x N create-and-retire cycles of a 6-prop node, the fake reader acknowledging, and never says "table is full". End-to-end twin: the `own` bridge with a fake peer. Also no new rule for the peers: the consumer's part is already the ack.
2. **A request key still there is an unanswered request.** With 1, a leftover `LlmRequest` key is data, not noise: the peer's answer is the delivery mark, the seat retires the request on it (as now), so what stays is what was not delivered. The re-ask (item 5) reads that; no timer is added to it.
3. **The log says it once** (graphlink `lib.rs` `retry`/`put`): test that a cell that cannot be published logs one line for the key however many retries (count lines).
4. **A failed `accept` does not end an `own` bridge** (graphlink `lib.rs` 350): test that an `own` bridge whose client resets before `accept` serves the next remote (the test of `own.rs` with a reset client).
5. **The seat's stored link is not trusted at start, and a question to a peer that went away is asked again** (membrane c1f, `Reactor.sup`/`slost`; with cliffvm if the link value is written there): tests in `reactor_staged_1143.rs`: (a) a seat that starts with `Vm:<ns>.link = up` in its store asks nothing of that peer until the peer's hello; (b) the clock alone (no write of `asked_at`) passes the documented 120 seconds and the question is asked again (the number is the existing documented one, not a new one); (c) a peer whose link goes down and up again (a new epoch) gets its open question again at once, as `eb7c5655` does for a changed slot.
6. **`-sc` is made again if it is gone** (cliffvm `fresh_rings`, the smallest change: when the region no longer exists, make the table again with the declared numbers) **and a `connect` bridge that finds no table waits instead of exiting** (graphlink). Tests: `peers_1143.rs`: remove the region by hand, restart the peer's process, the new bridge attaches. Not before the cause is shown (see above).

**Order:** 1 (stops the leak: one place, graphlink), 3 and 4 (the same file, small), 5 (the seat stops waiting on a dead peer), then 6 once the cause of the missing region is shown. Releases in the order graphlink, cliffvm, babyseat, membrama (as `shared-memory.md` 4b says); the Mac `own` bridge is replaced by the new graphlink build. Nothing here is built.

### A healthy graph has no leftovers: whoever makes an entity owns its removal (design, not built, branch `main`)

Operator, 2026-12-25: "there shouldn't really be any leftovers on a healthy graph." The night had three of the same kind: the bridge's cells of a retired request (above), the stored `Vm:mac-35b.link = up` of a bridge that was gone (item 5), and `Peer:mac-claude`, the entity of a peer that was dropped. A `think` lookup was sent to it, nothing answered, and the seat ended it after its 120 seconds.

The rule: **an entity lives exactly as long as the thing that provides it.** For a peer: `Peer:<x>` is made from the `Program` entity (or the launch fact) that provides the peer, and it goes when that does. At the seat's start, a `Peer:` with no provider is retired, so a peer that was dropped cannot be offered to a model as a place to ask (the `Suggested:` of `think` and `fork` reads the peers; it lists only a peer whose `Vm:<ns>.link` is `up`). The test that must fail first (`peers_1143.rs`): a store holding `Peer:x` with no launch fact starts, and `Peer:x` is gone and not in the suggestions. Not built; until it is, a dropped peer's entity is removed by hand.
