# Documentation index

Every page here describes what the code does at 0.7.64 (`cliffvm`, the Rust seat). Pages for things that are gone (the 0.7 Python seat, the old page, Blurp, the quota and self features) were removed; they are in git and the 0.7.53 tag.
A path written `cliffvm:<path>` is a file of the engine's repository, github.com/chedim/cliffvm (the release `CLIFFVM_VERSION` names). Anything in progress says so on its page and names its branch. The README at the root has the install and the quick start.

## If you use babyseat (user)

| page | what it is |
|---|---|
| [../README.md](../README.md) | what it is, install, the quick start, which model answers (Ollama first), Home Assistant, upgrading from the Python seat |
| [home-assistant.md](home-assistant.md) | the HACS integration: the seat run inside Home Assistant (download, checks, process, provider), connecting to a seat, Assist, entities, services, the seat's use of the house, the token, reauth, upgrading from 0.7.53 |

## If you run a seat (operator)

| page | what it is |
|---|---|
| [auth.md](auth.md) | who may talk to the seat: no users, every valid token is the admin, the secret and token files, the page cookie and its host check, the claude CLI's credential (developer mode) |
| [cliffvm.md](cliffvm.md) | the reference: `seat-launcher` and `run`, facts, the data folder, the dist folder, the door's routes, the chat turn, storage modes, packs the model loads, the history cutover |
| [settings-groups.md](settings-groups.md) | the settings rows: every row, the one write door, the feed, the first-use wizard (a pointer), what is launch-only; the read-only Components list (Phase 1a) |
| [memo-on-legion.md](memo-on-legion.md) | where Memo's seat runs (the Legion, started at boot by the viewer), what runs where, the one deploy command, the check, backing up, rolling back, the black box (a recorder of the temperatures, the battery and the charger for a hard power-off), what is owed |
| [memo-deploy.md](memo-deploy.md) | deploying the packs of a commit to a running seat over ssh (`scripts/memo_deploy.sh`: only the files that differ, the quiet gate, backups, one restart, the checks, the rollback) and wiping its memory (`scripts/memo_wipe.sh`: scope 1 built; scopes 2 and 3 UNDECIDED) |
| [peer-delivery.md](peer-delivery.md) | programs on machines as entities: the supervisor per machine, health from the link, a pull checked against the entity's checksum, credentials by file name, the owner-bridge rule, the open decisions (design, not built) |
| [rosie-migration.md](rosie-migration.md) | moving a Rosie-era seat to this build: the chat history rewrite (in progress) |
| [release-verification.md](release-verification.md) | the auth checklist: what was proved by which test |
| [packaging-plan.md](packaging-plan.md) | packaging and the launcher: what is decided, built and in progress (wheels, installer, image) |

## If you change the code (developer)

| page | what it is |
|---|---|
| [porting-brief.md](porting-brief.md) | the rules for c1f and Rust work (read first) |
| [reactor.md](reactor.md) | the Reactor class, the reactive I: one target shown with `old -> new`, the `edit` stack, a reasoned ref to a missing entity creates it (designed, not built) |
| [stage-machine.md](stage-machine.md) | the data routes itself: every call names the stage that gets its result from a short allowed list, the seat enforces the list, the table of stages is plain data, the default is today's loop (designed, not built) |
| [messenger.md](messenger.md) | the chat as a flat messenger: the reactor's SIGNAL wake (`Vm:<ns>.unprocessed`/`beat`), how it answers by writing the message itself and links it into the chat's two-way list, AIAO, the recall window, the shell channel; what is gone |
| [logview.md](logview.md) | the boundary log as a view: what entered the VM (the journal's outside writes), read by a peer from its own cursor as small records, the cursor in the peer's namespace |
| [c1f-layers.md](c1f-layers.md) | apps and layers, trust by position, privilege, class ownership, storage-mode header lines |
| [app-distribution.md](app-distribution.md) | installing an app from any git address (design, not built): version = tag, pins, imports as dependencies, the "+" window, trust, open questions |
| [goalgraph.md](goalgraph.md) | the goal graph: goals, tasks, waits and cards, the plan, the planner and worker lanes as chat messages, the reflex, the report to the chat, the planner ceiling (in progress: branch `goalgraph-auto`) |
| [pm.md](pm.md) | the project manager app (`membrane/apps/pm.c1f`, one layer above the barest app): projects, tasks, milestones and sprints as entities, the status write and its refusals, the getters, the Board and Timeline tabs, Markdown and iCalendar export, the GitHub issues sync, the daily standup digest, Memo's own project, what is not built |
| [babycode.md](babycode.md) | babycode, the map of the project as a space station (`membrane/apps/babycode.c1f`, one layer above the barest app): modules read from the repository with their import edges, their state (derived, then written), their history from the git log, babyclaude at the module it works on, the Map tab |
| [time.md](time.md) | time: the `Future` entity (built: a write held until its time, `membrane/packs/time.c1f`: anchor + offset, follow, cancel, a refused write fails it, skipped after a restart) and the rest of the design (not built): a wake brings one case, the model defines or removes, die-on-error, getters look back and setters forward, seek with a forked read-only view, schedules on definitions, the langolier; the open points are listed in the order they are decided |
| [mind.md](mind.md) | mind: a model woken only by cases (a failed property, a failed Future, a refused write, an unanswered message) that edits the graph with `define` and `remove` (and `say` to the person): the first slice, `membrane/packs/mind.c1f`, tested with a fake model; auto-death, Memo's switch and a real run are not built |
| [phase.md](phase.md) | phase: the base class `Phase` (`membrane/packs/phase.c1f`): a getter that looks back (`when`, `page`), ONE model call, a setter that looks forward (`apply` on `answer`) and a check (`done`); `mind` asks with the page of the phase that takes the case; the model writes phases itself with `define`; routing, the banner map, a model per phase and pruning are not decided |
| [babyslurp.md](babyslurp.md) | the babyslurp app (`membrane/apps/babyslurp.c1f`, one layer above the barest app): sessions of other agent harnesses (Claude Code first) and the stores of old babyseats slurped into the graph as sessions and turns, the redaction, how a harness adapter is added, what is not built |
| [c1f-stdlib.md](c1f-stdlib.md) | the Request contract, boot facts, the builtins, locals, entity literals, constructors, the step budget, the contract tests |
| [c1f-error.md](c1f-error.md) | the `Error` value kind: a failure that is not a null |
| [cliffhanger-fields.md](cliffhanger-fields.md) | the field language's design: getters, setters, packs, the browser VM's host API (section 9) |
| [semtext-and-legs.md](semtext-and-legs.md) | SemText: how text becomes graph entities (the tokenizer, spans, mentions, sentence vectors, the field, entity recall by worldline, the Memory class and the banner recall are built; legs are design) |
| [recall-tool.md](recall-tool.md) | Recall as a cliffvm builtin read where it is needed, no flag on texts: what it computes and how it is checked |
| [chat-keys.md](chat-keys.md) | the chat id in the message's key and the key-range history query (history: sessions are gone, docs/messenger.md) |
| [doctrine-barest.md](doctrine-barest.md) | the doctrine (the system prompt), the banner and the message: what the model gets, and what it promises |
| [shell-activities.md](shell-activities.md) | the centre of the page as an activity stack: home, push, pop, reset, topic; an app overrides home by writing `Home:<x>` |
| [ui-rebuild-plan.md](ui-rebuild-plan.md) | the page as c1f view packs: status per slice, the shell and view-pack contract, markdown and Stop |
| [entity-api.md](entity-api.md) | the rules for designing an entity API (REST, not calls): creation starts a thing, an act is a child entity, history is the journal, every entity equal, copy a model; and what is not built yet |
| [graph-link.md](graph-link.md) | joining graphs: the page's and the seat's (slices 1 and 2 built: the page reports, the engine hooks), the seat's local peers over shared memory and the bridge to other machines (section 18, built in 0.7.64: `peers`, `peer_writes`, tokens, supervision, TLS, two seats), the rest design |
| [console-face.md](console-face.md) | the babyos UI (the text UI of a machine's console: face, graph view, status bar, toasts; the Python player is a stopgap, the Rust rewrite is the plan; the page is another surface): the console face: Memo's state as getters (`Face:main`), a text-mode face and graph on the Linux console of the host machine, the peer that paints it (built: the state getters, the feed of files and the cue write, `membrane/packs/face.c1f`; the player, its 32 heads and the cues run on the Legion, docs section 5s) |
| [face-forms.md](face-forms.md) | the forms: the heads of the console face as a development tree, each with a behaviour description; the match rule that grows Memo into the nearest form (design; built: `membrane/packs/face-forms.json` and the check `tests/js/forms_match.test.mjs`) |
| [render-orbit.md](render-orbit.md) | the `orbit` pack: the pointer samples of the render peer (`Pointer:<s>`) turn the camera, left-drag orbit and wheel zoom with the page's numbers; selection by click is not built |
| [face-renderer.md](face-renderer.md) | one face renderer for the console and the page: the heads, their animation and cues the same on both, one Rust kernel built native and as wasm, the animator as one c1f pack, the frame (cells only: each surface draws its own graph, which is part of the babyos UI), the golden parity tests and the slices (slices 0 and 1 built, the rest design) |
| [voice-presence.md](voice-presence.md) | the voice with situational awareness: the seat hears the room without a wake word, decides whether a phrase was meant for it (a small model at first, a learned head after), knows who speaks, and speaks unprompted only at set tiers, and tells it what it heard that is not speech, a bell, a dog, an alarm, with short event clips kept on the machine that heard them (section 15; design; nothing built beyond the page's push-to-talk voice) |
| graphlink's `docs/speech-peer.md` | the speaking peer `graphlink-speech`: the seat creates `Say:<key>` with the words and a voice, the peer speaks it and shows how it went on the entity (entity protocol built; engines not) |
| [sound-events.md](sound-events.md) | a later requirement: an audio-event classifier in front of the speech path, so the seat hears non-speech (barks, rain, beeps, music) and speech runs only when the audio is classified as speech (not built) |
| [permissions.md](permissions.md) | what a person may do: persons and groups like Linux (`admin`, `known`, `strangers`), the one guard where the model's writes enter the graph, the owner as recovery, optional Linux users and per-person homes (design, not built) |
| [protocol-compression.md](protocol-compression.md) | the seat as a protocol compressor: the graph as the table both ends hold, which pieces are built, what one live seat measured (input, output, reasoning), and what is proposed (deltas, an effort dial, receipt bounds, a cold tier) |
| [waves.md](waves.md) | wavelink: getters as a wave, setters as transactions, the algorithm threads of one VM would use (a design, not built), and what it means for the graph link |

## Measurements and design notes (dated; not part of the release surface)

| page | what it is |
|---|---|
| [measurements-2026-11-14.md](measurements-2026-11-14.md) | the seat measured against the 0.7 records |
| [bench-system-pilot.md](bench-system-pilot.md) | an end-to-end pilot with the model in the loop on an empty seat |
| [token-growth.md](token-growth.md) | why input tokens per turn grow on a real store |
| [field-as-derivation.md](field-as-derivation.md) | the redefinition: the field stops being a store and becomes a live projection of packs and real objects — the closure rule (park + auto-run to add, refuse + report to remove), the derivation port store, the signal feed, sources, the hot primitives, the storage; built in `cliffvm` 0.5.8 |
| [append-write.md](append-write.md) | an append write for c1f: design, not built |
| [lexicon-design.md](lexicon-design.md) | a lexicon in the graph: design, nothing built |
| [logo/README.md](logo/README.md) | the logo files |

## The model's own pages

The topics the model reads with `entity_read Help:<topic>` are files in `membrane/apps/barest.c1f/help/` (`start`, `c1f`, `packs`, `upgrade`, `banner`, `cliff`, `semtext`, `sql`, `legacy`, `ha`, `settings`, `environment`, `page`, `script`, `edit`, `peers`);
every code block in them is a test (`seat-tests/tests/help_1143.rs`).
