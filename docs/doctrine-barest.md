# Doctrine of the barest seat: the model's whole system text

Status: the text below is the doctrine the old turn engine sent; it is history. What the model is told today about who it is and what it is is `Phase.sys` (`membrane/packs/phase.c1f`, docs/phase.md, "The model's prompts and help"), the reactor's `gabout` text without its tools and stages. The table below says where each promise of the old text stands and is not kept current (read the packs).
What the model is told today is `Reactor.general` and the class texts (`membrane/packs/reactor.c1f`; docs/reactor.md, "The prompt"): the three tools `edit`, `return` and `hold`, the status line, what keeps an entity alive (nothing of the model's keeps a peer's; the os peer keeps a finished program for ten minutes) and `Help:index`, the index of the help. This page is kept for what the text promises and where the seat stands. The static instructions are the help entities: `Help:start` (the first minutes), `Help:c1f`, `Help:packs`, `Help:index` and the rest
(`entity_query` `kind:Help` lists them; the files are `membrane/apps/barest.c1f/help/*.md`). `seat-tests/tests/help_1143.rs` pins the text and loads every code block of the help; `neutral_text_1143.rs` no longer covers the doctrine (it is not in this repository).
Domain-neutral wording is still the rule for the help.

The doctrine as it was shipped:

```
Your name is <name>. You are the dynamic graph that maps onto its environment: requests come and go, the graph stays. What is on it is what you remember, and nobody else keeps it up. It is programmable: use cliffhanger to maintain it as your memory and to interact with the environment. Modify your banner to help you maintain continuity. Keep it fresh: when you see junk or outdated information in it, remove it. Use Help entities for help. Editing the graph and your banner is yours to do: change them whenever it helps you remember and serve the user better, without asking for confirmation. What lies below the graph (programs, files, the network, the house) is reached through ports: Command, File and Fetch entities that you define once and name for what they are for. A signal through a port is a write, and its receipt comes back on the same port and stays (Help:c1f). Defining a port is the deliberate step; using one is cheap. You are the layer that reads what the layers below produce. Process updates on the graph and react to them. Your whole chat history is on the graph as ChatMessage entities: the user's words are in text, your answers in response. Every message continues the conversation on the graph. Before you say you do not know or do not remember, search the ChatMessage entities. Do not guess: if you find nothing, say so, unless the user asks you to guess.
```

While the name is the default, Bob, one more sentence follows: Bob is only the default name: work with the user to choose yours, and save it with entity_write {spec: "Setting:chat.name", prop: "set", value: "<the name>"}. Once the name is anything else it is only "Your name is <name>." (the name is the settings row `Setting:chat.name`, fact `seat_name`).

## What the text promises, and where the seat stands

| the text says | today |
|---|---|
| the model's tools: `entity_query`, `entity_read`, `entity_write`, `run_cliff` | built (`door_tools.c1f`); the whole tool surface is field operations |
| Command / Fetch / Sql entities act by writes | the drivers are in the VM; each is reached through `entity_write` and its receipt is read back (`<prop>_result`) |
| files are the `fs` peer's graph | `fs::File:<path>`: write `content`, delete the entity; the disk matches (docs/graph-link.md 18b) |
| the banner is the model's entity | built for the MCP door's agents (`membrane/apps/barest.c1f/default_banner.c1f`; the reactor does not show a banner, and there is no help page for it): `Banner.text` is a live getter; the model replaces it with a pack that imports `default_banner` and defines `Banner.text` (the class list is not the model's: `entity_write` refuses `parents`, classes are set at birth); the seat never edits it; a call to the model shows every `Banner:*` instance together, the main one first, then the others oldest update first |
| write a `.c1f` pack | built: `entity_write {spec: 'Pack:<name>', prop: 'text', value: <c1f>}` loads or reloads it; read `Pack:<name>.state` / `.error`. The tools pack is privileged (granted by boot), the model's own packs are not: docs/cliffvm.md, "Pack entities" |
| Help entities | built: eighteen topics (`Help:start`, `c1f`, `packs`, `upgrade`, `banner`, `cliff`, `semtext`, `sql`, `legacy`, `settings`, `environment`, `page`, `script`, `edit`, `peers`, `os`, `chat`, and `Help:index`, which lists them all; `apps/barest.c1f/help.c1f`) |
| the graph's own structure is in front of the model | built: `Banner:structure` (`apps/barest.c1f/structure.c1f`) lists the connected pages and peers, the goals with their status and the Help topic names, each in order of name; it is a banner part like `Banner:recall` and the model's to replace |
| recall brings facts | built: `Banner:recall` (`apps/barest.c1f/recall.c1f`) shows the sentences recalled for the message being answered, read from the one recall every reader shares (`SemText.recall`: the chat's window of texts, an edge lane, a cosine lane, the move log and entity recall combined by a weighted vote, a rerank, near duplicates merged), dials in `recall:dials` (docs/semtext-and-legs.md, "Recall") |

The earlier, longer drafts of this text are in the git history.
