# Two minds on one seat: the local window and the cloud answerer (DESIGN, not built; no branch carries it)

Status: **design from the operator's 2026-12-09 conversation. The seat class, the local publish and the cloud read are built.** Built: `membrane/packs/window.c1f` (`RESIDENT Window`, so a peer's write to `Window:main` is kept; test `seat-tests/tests/window_1143.rs`); membrama's `--loop-history` publishes its bounded window to `Window:main` (`summary`, `recent`, `at`); `graphlink-react` reads `Window:main` into a `<memory>` block of its prompt. NOT built: the signal partition (only the cloud answers), per-peer banners, the B assignee, a link-policy entry so a page may subscribe to `Window:`. It records the split of two minds behind one seat: a local model peer (`membrama`) that keeps a **constant window** into the graph, and a cloud answerer (a `graphlink-react` peer over OpenRouter or any OpenAI-compatible endpoint) that answers the person's turns by reading that window. Every number, new fact, new entity and new pack rule below is a DECISION for the operator. What the reactor is today is in [messenger.md](messenger.md); the peers are in [graph-link.md](graph-link.md); membrama's loop is in its own `docs/design.md`; the derivation and its signal feed are in [field-as-derivation.md](field-as-derivation.md).

## The two goals

1. The graph should form a **constant** LLM window into itself — a mind that is always looking at the changes, not one that wakes only per message (one-shot).
2. It should be **cheaper**: the frequent, continuous work runs where it has near-zero marginal cost (the local model), and the per-token cost is paid only for a person's answer.

Both goals point at one split: **the constant window is local; the deep, occasional answer is the cloud.** A cloud endpoint cannot hold a constant window for free — every idle beat or change is a billed call and a context re-prefill — so the affordable constant window is a local mind, and the cloud model consumes a bounded, already-distilled picture when it answers.

## Today (what this builds on)

- The seat is the world; each mind is a **peer** with its own namespace, regions, token and cursor, declared in the seat's `peers` fact and supervised by the seat ([graph-link.md](graph-link.md) section 18; a page, `graphlink-os`, `graphlink-react` are such peers).
- `graphlink-react` is the "mind": an **OpenAI-compatible** peer that reads the world's authored changes since its cursor, does one call per wake, writes the answer back (a chat message `sent_by='reactor'`, or `<run>`/`<sh>` blocks), reads `Banner:admin:main` for continuity, and marks the person's message `delivered` ([messenger.md](messenger.md); `graphlink-react` README). OpenRouter is `--base-url https://openrouter.ai/api/v1 --model <vendor/model> --key-env <var>` — no code.
- `membrama` is a local llama.cpp peer with its own `--loop` over the seat's `LogView`: a cursor over boundary-log rows, own-write filter (`link:<ns>` does not wake it), doctrine and banner read per step, tools over the link (`membrama` `docs/design.md`, "The loop"). Today the step is **stateless** (doctrine + delta, nothing carried); making it the persistent window is the sibling design ("the peer's carried state").
- A person's message stays **pending until a peer marks it `delivered`** ([messenger.md](messenger.md) sections 11–12; [cliffvm.md](cliffvm.md)). The writer of every outside write is recorded (`link:<ns>`), so a mind's writes are attributable.
- The seat has `router_on` / `Model` / `router.c1f` scaffolding for choosing a model, and the OS peer's one shell `os::Shell:main` is shared by id ([messenger.md](messenger.md) section 22).

## The split

```
person ⇄ seat (the graph, source of truth)
            ▲ read + mark delivered      ▲ read Window:main + banner, write answer
   local mind (always on)            cloud answerer (a person's turn / an escalation)
   = the constant window             = the deep, occasional call
```

- **Local (`membrama`): the constant window / mind.** Always on. Its loop holds persistent state (sink + window + summary, warm KV — the sibling design) and folds the graph's changes in continuously. It maintains memory and the working set, and continuously writes a **portable, bounded "current picture"** into the graph. It does **not** answer the person's turns.
- **Cloud (`graphlink-react` over OpenRouter): the answerer.** Wakes on a person's message (or an escalation), reads the local mind's bounded picture plus the new message, answers with one call, marks the message `delivered`. It does not try to hold the window.

## Ownership (one authority, as across processes)

- **The window has one owner: the local mind.** Two peers must not both maintain it — that is the cross-peer form of the "two states in sync" divergence: two growing authorities that can disagree and cannot be reconciled cheaply. The cloud answerer is a **consumer**, never a co-owner.
- **Continuity (the banner) is the local mind's** in this design; the cloud answerer reads it and does not write it. (If the two must each keep notes, use per-peer banners `Banner:<peer>` rather than a shared `Banner:admin:main`.)
- Cross-engine note: **KV cannot be shared** — a llama.cpp sequence is valid for one model and context only. So the shared window is **text/entities, not a KV**; that is what makes it portable between a local model and a cloud model.

## The portable window artifact

- One entity, `Window:main` (the class `Window` is built: `membrane/packs/window.c1f`, `RESIDENT`, props `summary`/`recent`/`working_set`/`at`; a peer's write is kept), written continuously by the local mind: a **bounded** current picture — the working set (hot entities, newest first), a rolling summary of older turns, and the recent raw turns. It is the "constant window" made a first-class node; the graph literally forms a window into itself.
- The cloud answerer reads it each turn as part of its prompt (it already reads the banner and the authored changes). Recent raw turns plus the local summary keep the prompt **small and prefix-cacheable**; the cloud never re-ingests the whole history.
- Bounded by construction: the local mind summarizes what rolls out (the cold tier, [protocol-compression.md](protocol-compression.md)), so `Window:main` stays within the cell/value caps and within the cloud model's context.
- Alternative weighed: ride it on `Banner:admin:main.words`. Rejected as the default because the banner is the answerer's own continuity; a separate `Window:main` keeps the window's owner (local) distinct from the answer text.

## Signal partition (so they cannot double-answer)

- The **cloud answerer subscribes to the answering signal** (`Vm:<ns>.unprocessed` / the person's message) and is the only mind that answers and marks `delivered`.
- The **local mind does not subscribe to the answering lane**; it subscribes to changes for memory upkeep and to its own work. Because it is structurally not on the answering signal, the double-answer race disappears — the partition is by signal and ownership, not by hope.
- Both may use `os::Shell:main`, each by its own id (the reactor already does); the local mind's writes go to the working set / `Window:main`, not to the chat.
- Every mind's writes carry its writer label (`link:<ns>`); the chat can show which mind wrote a message (provenance).

## Cost levers this gives

1. Continuous folding/summary/draft → local (near-zero marginal).
2. Cloud prompt bounded and prefix-cached ([protocol-compression.md](protocol-compression.md) measured about 95% input-cache hits); the local mind maintains the summary so the cloud never re-ingests history.
3. Cloud only on a person's turn or an escalation; the built-but-off `reasoning.effort` dial ([protocol-compression.md](protocol-compression.md) section 47) sets low effort for routine, high for hard.
4. Later (deferred): the local mind answers the easy turns and escalates the hard ones — the largest saver, but it needs an assignee/router and a quality bar.

## Risks

- The local summary gates the cloud answer's quality; keep the recent raw turns in the cloud's window and summarize only the older context.
- Two models resident (RAM/GPU) and the coordination above.
- Latency: the local loop plus an occasional cloud call — fine, since the cloud is not on the hot path.

## Path (A now, B later)

- **A (this page): cloud answers; local owns the window and the background.** No assignee needed; the split is by signal and ownership.
- **B (deferred): the local mind answers the easy turns and escalates the hard ones to the cloud.** Needs the assignee/claim (a c1f setter on the message; first-writer-wins, not last) and a measured quality bar. Chosen only if cloud spend is still the problem after A.
- **C (rejected): one reactor drives both backends.** The nicest single-loop story, the largest change, and it does not by itself serve goal 2.

## Decisions taken (this page)

1. **A now**: the cloud answerer is the sole answerer; the local mind owns the constant window and the background.
2. **A dedicated `Window:main` entity** (not the banner) as the portable window.
3. **The local mind owns continuity** (window and banner); the cloud answerer reads it.

## Not built / open

- Built: the seat class (`window.c1f`, `window_1143.rs`); membrama's `--loop-history` publishing `Window:main`; graphlink-react reading it into `<memory>`. Not built: the signal partition (only the cloud answers); per-peer banners; the B assignee (local-first + escalation); a link-policy entry so a page may subscribe to `Window:`.
- Open decisions: the `Window:main` shape and caps; the local summary method; the signal the local mind subscribes to for upkeep; whether the person can address a specific mind.

## Tests (none yet)

When built: the local mind writes `Window:main` and the cloud answerer's prompt carries it; a person's message wakes only the cloud answerer (the local mind's write to `Window:main` does not mark it delivered); a restart of either peer loses no window beyond what the graph holds.
