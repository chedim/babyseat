# Settings: the rows, the write door and the feed (BUILT, #1143)

Status: built and tested. The server side is `membrane/packs/settings.c1f` (tests `seat-tests/tests/settings_1143.rs`, the model's page `Help:settings`). The page has no Settings window: the Now page is the only
interface of the page (docs/ui-rebuild-plan.md), and a setting changes through the write door below (`entity_write` of `Setting:<id>.set`, by the model or by a person's tool, docs/entity-api.md). The only window
that writes settings is the first-run window (below), for the chat's model and the name. The design questions this page once carried were answered by the operator on 2026-11-14 and are recorded as the rules below.

## Rules

- Everyone who has access is the admin (no users in this release: docs/auth.md). The rows are the same for everyone: no admin-only variant, no per-person or per-device setting. Who may do what, per person and group, is a design: docs/permissions.md (not built).
- A write the seat refuses for its VALUE (a number out of its range, a bad name) is shown as text, with its reason, in place; nothing is hidden or clamped. A write with no verified token is a `401` and changes nothing.
- No secret is ever shown. A key or token appears only by the NAME of its environment variable or as a path or a yes/no (`anthropic_key_set`).
- A setting that nothing reads is not shown: `cortex`, `workers`, the sign-in picks of the minds, `think`, `self_cpu_share`, `code_runs_keep` (stored by `POST /membrane/options` and read by nothing), pause/loops controls, per-person voice,
  quota (out of the release), and the page's own constants (`shell_status_ms`, `shell_panel_chars`, `field_window`, `field_poll_ms`). Everything the launcher tells (`--fact`) is launch-only: `Boot` is VIRTUAL (docs/cliffvm.md "Storage modes"), so it comes back from the launch line on every start.

## The rows (what `settings.c1f` declares)

`Setting:<group>.<key>` is one RESIDENT entity per setting. A row is data (`group`, `key`, `label`, `help`, `kind`, `live`, `order`, `default`, `min`, `max`, `whole`, `unit`, `how`, `fact`, `owner` + `owner_prop`) and a getter `current`
over the one place the value lives, so nothing drifts. `kind` is `text | model | number | list | allowlist` (editable; `model` is the chat's model: a dropdown of the models the seat lists, `choices` in the feed) or `readonly` (shown, never written, `how` says what changes it); `live` is `live` (in force at once) or `restart`.

| group | rows | where the value lives | change |
|---|---|---|---|
| Model | `model.chat` (the model that answers: a dropdown of the local Ollama's chat models; none until picked; a set name that is not listed stays as an option marked not available) | `Minds:seat.loops` | live |
| | `model.default`, `model.list`, `model.cloud` (fact `cloud_models`), `model.signin` (fact `chat_auth`: `api_key` or `login`), `model.cli` (fact `chat_claude_bin`) | the launch | read-only, restart |
| Chat | `chat.name` (fact `seat_name`, default Bob: the doctrine's "Your name is ...", docs/doctrine-barest.md; one line of at most 120 characters) (`chat.max_steps` and `chat.timeout` are still rows, facts `chat_max_turns` and `chat_turn_timeout_s`; nothing reads them on `main`: the turn engine is gone) | the row's own `value` (journalled, survives a restart) | live |
| Voice | `voice.speak` (text, live, default empty = the `audio` channel cannot deliver: nothing is spoken; a voice name of the speech peer, `memo`, `ljspeech` or `bit`, is the voice a reply is spoken in when the person last used the `audio` channel; docs/voice-presence.md 12c) | the row's own `value` | live |
| Map | `map.hidden`, `map.hidden_prefix` (lists), `map.window` (default 150, 1 to 10000), `map.poll_ms` (default 2000, 200 to 600000); `map.fade_s` (read-only) | the row's own `value` | live; the Map rows are hidden in the feed while the field view is disabled |
| Home | `home.allow` (one `HaAllow:<name>` entry per name: `services`, `entities`; default deny) | `HaAllow:<name>` | live |
| Import | `import.sources` (`SqlSource:<name>`: `ro` or `rw`), `import.embeddings` ("Sentence vectors": `Embed:queue.line`, how many texts have their vectors or why the queue waits; fact `embed_model` names the model, default `mxbai-embed-large`; `packs/embed.c1f`) | the launch, `SqlSource`, `Embed:queue` | read-only, restart |
| Access | `access.token_life` (fact `admin_token_ttl_s`, 30 days), `access.token_file` (path only), `access.mode` (tokens required / open), `access.port` | the launch | read-only, restart |
| Limits | `limits.command_timeout_s` (120), `effect_workers` (4), `warm_rows` (1000), `memory_budget_mb`, `unload_soft`, `unload_hard`, `unload_batch`, `eval_stats` (on), `eval_stats_window_s` (10) | the launch | read-only, restart |

`Setting` is in the default hidden classes of the map (Message, SemText, Span, Request, DomNode, View, Fetch, Setting). The settings pack is granted privilege in `boot.c1f` (as `door_tools` and `unload` are) because it writes
`Minds` and `HaAllow`, classes of packs the barest seat does not always load; the surface snapshot shows the grant.

## The one write door

`Setting:<group>.<key>.set = <value>`, written by one `POST /mcp` `tools/call` `entity_write`. The setter checks the value (each arm refuses with its reason); a good value is written to its owner and `applied` says when
(`refused` is cleared); a bad one writes `refused = <reason>` and NOTHING else. The reply of the write carries the reactions, so the page sees `refused` at once. The readers (`door_fieldvm.c1f`; `chat_turn.c1f` before the flat chat) read `Setting:*.current` first, then the launch fact,
then the pack's own default. `GET /ui/fieldvm/active` with no `m` uses `map.window` (default 150); an `m` that is named but is not a number of at least 1 is a 400. Who wrote a value is NOT recorded (no users).

## The feed (`GET /ui/settings`) and the write

- **Feed.** The browser VM cannot read entities, so `settings.c1f` answers `GET /ui/settings`: `{settings: [row, ...]}` in the order of the groups, each row `id, group, key, label, help, kind, live, order, default, min, max, whole, unit, how, hidden`
  and what is true now (`current`, `refused`, `applied`); the model row also carries `choices` (the model list: the backend's chat models and the rungs the seat runs; the feed asks the backend for its tags, as `GET /v1/models` does, so the list is there without anything else asking first; an embedding model is not a chat choice; a seat with no backend address lists only its rungs, or nothing). Nothing in it is a secret (tested with a key, a url password, the door secret and the admin key on the seat).
- **Write.** One `entity_write` of `Setting:<id>.set` per Save. A 2xx means the seat took it: the rows are read back (`GET /ui/settings`): `refused` is empty and `current` is the value, or `refused` is the seat's reason and the value in force is unchanged.
  A refusal of the call itself (a failure, a timeout, a `401`) is the call's own error. Nothing clamps a value; a text that is no number goes as typed, so the seat's reason names it.
- **Not in the feed:** the dead settings above, any secret, who changed a value, token minting (`cliffvm token mint` is the command line), `rw` for a SQL source.

## Not built

Live host limits (a verb for the command timeout, the worker count, the memory lines), minting tokens, recording who changed a value, and the minds' settings that nothing reads. They return only when something reads them.

## The first-run window (`membrane/apps/barest.c1f/firstrun_view.c1f`)

The feed `GET /ui/settings` says per row whether it is `chosen` (`Setting.chosen`: the chat's model is in force; the name was set by a person, by `--fact seat_name` or by an imported old name: the default Bob is not a choice). The page reads it at every load and opens a window
while the model or the name is not chosen (a function of those two values, no "first run" flag): a dropdown of the listed models and a name field (prefilled when a name is chosen already; an empty name keeps the window open). One submit writes both
through the rows' own door (`entity_write` of `Setting:model.chat.set` and `Setting:chat.name.set`); the seat's reason for a refusal is shown in the window. With no model listed it says how to pull one (`ollama pull <name>`) and has *Refresh*.
Tests: `tests/js/firstrun_view.test.mjs` (the page side), `seat-tests/tests/ollama_default_1143.rs` (the seat side).

## Components (Phase 1a, read-only; `membrane/packs/components.c1f`)

The seat starts with the chat and the configurator; the programs that add abilities (`graphlink-claude`, ...) live next to the seat's binary. At start the pack lists that folder and keeps one `Component:<name>` entity per executable `graphlink-*` file.

- `Component:<name>`: `binary` (`graphlink-<name>`), `ns` (the name, the namespace of the peer's `Vm:<ns>`), `autoload` (a flag kept on the graph, false until set).
- `state` is a getter over one source, `Vm:<ns>.link`: `up` (the peer said hello), `gone` (it closed), `available` (no such Vm: the program exists, nothing is attached).
- Settings: the group `components` has three READ-ONLY rows: `components.list` (name, state, autoload of each Component), `components.add` and `components.remove`.
- Loading and unloading at run time is not done from a page: a peer is the entity `Peer:<name>` (docs/graph-link.md, section 18); writing `Component.load` or `.unload` only sets `refused` with that way.
- Tests: `tests/specs/components.json`, `tests/specs/components_settings.json`.
