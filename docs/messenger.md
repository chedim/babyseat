# The chat is a messenger (#1143)

Status: built; merged to `main` (PR #1253). The reactor side is `graphlink-react` (graphlink 0.1.29, released; branch `signal-channel` merged); the OS peer is `graphlink-os`; both run against a live seat.

The chat of the seat is an ICQ-style messenger: ONE flat list of messages, `membrane::Chat:main:message:<id>`. A message is `text`, `sent_by`, `at`, a place in a two-way list (`prev`, `next`, and `Chat:main.last`) and a time row (`ChatLine`).
It controls nothing. There is no turn, no response, no tool row, and nothing in the seat starts a model or a program for a message. The page looks as before; only how it works changed.

## The contract

- A person's message (`POST /membrane/chat/message`) is born with no `sent_by` (it is the person's), a `:body` SemText (`mention`, `recall_on` armed) and a `ChatLine` time row; the chat setter points `Chat:main.last_person` at it. Nothing starts a model for it.
- Whoever answers is the reactor, a graphlink peer. It does **not** subscribe to the chat: it reacts to the SIGNAL of the uncovered getter `Vm:<ns>.unprocessed` (the last PERSON message as `{eid, text, sent_by, at}`), which is the newest of `Chat:main.unanswered` (the chat's own getter: a list of the person's messages since the chat last spoke, oldest first, so a Reactor that is the chat sees them all in `IN`), to `Vm:<ns>.beat` (the current minute) and to `Vm:<ns>.recall` (the `SemText.recall` of that message). Its schedule is its own (a feed poll for its own work plus the signals: graphlink repository).
- **The reactor answers by writing the message itself**, in the same round: the ChatMessage `membrane::Chat:main:message:<ms>-r<n>` (`sent_by: 'reactor'`, its `at` stamped with its question's `at` + 1 ms, so a slow answer sorts UNDER its question instead of after the next message), its `:body` SemText (+ `mention`), its `ChatLine` time row, and it LINKS the new message into the chat's two-way list (`prev`, `next`, `Chat:main.last`) exactly as the chat setter links a person's. There is no `Chat.send` setter and nothing to adopt: the reactor builds the real message.
- **AIAO (all in, all out).** The window is ONE batch: every waiting person message is shown and answered together (one `Chat:main.send` line each), the batch snapshot is what went IN, and only those are marked answered. A reply that is work only (`<sh>`/`<run>`, no send) marks nothing -- a waiting message is never swallowed by an unrelated reply and never double-answered.
- **The window** is the recall (the `SemText.recall` of the last person message -- its window walks the chat's two-way list, so it carries the conversation, not just the single ask), the mind's banner (`Banner:admin:main.words`), the waiting messages and the changed rows; the mind's own `<sh>`/`<run>` answers come back once in the next window.
- **The page rows** keep the legacy shape: `Chat.flat` is the `page_view`/`history_view`/`stream_view` (flat: `text` for the person, `response` for the seat; `state` `done`, `tools` empty, `turn` null). `GET /membrane/chat/messages` is the flat history; the abort route answers 200 and does nothing. The page follows it over the link (`membrane::ChatView:main.rows`), with no doorbell poll.

Tests: `seat-tests/tests/chat_messenger_1143.rs` (born pending and no turn entity; the reactor's mark; a reactor message joins the chat and babyseat marks it; the history is a flat list with no tool rows) and `loop_chat_1143.rs` (the runner a peer writes through). The code is `membrane/packs/chat.c1f`.

## The shell channel

The model's shell is not a command per call. `os::Shell:main` is ONE long-lived bash owned by the `graphlink-os` peer (graphlink repository; released): the seat (or a clifflet the seat runs) writes `.cmd` (a text, or `{id, text}`), the shell keeps its state (working directory, variables) between lines, and the peer publishes the answer of the last line as ONE cell `.done` = `{id, seq, out, err, rc}` (also `.out`, `.err`, `.rc`; `.alive`). A shell that died answers its line and is opened again by the next write.
The reactor (`graphlink-react`) is a peer of the seat, not of the OS peer, so it reaches the shell the way the seat does: its `<sh>cmd</sh>` blocks become clifflets (`membrane::Cliff:<ns>:...`) that write `.cmd` and read `.done` and the OS peer's link (`Vm:<os ns>`); the answer goes into its next window once, and every clifflet is retired when it has answered, so nothing of the shell stays in the graph.
Its options `--os-ns` (the OS peer's namespace) and, for the OS peer, `--shell-cap` (the most bytes of one line's stdout, and of its stderr, that are published) have no default: the seat's `peers` fact names the programs and their numbers (one entry per peer, `grants: ["*"]` for both; the tables need room: a trial ran with 2048 slots for the reactor and 4096 for the OS peer, 4096-byte values, and a 64-slot table filled up). Tests: `graphlink-os/tests/shell.rs`, `graphlink-react/tests/sh.rs` and `window.rs` (graphlink repository).
Not built: interrupting a line that never ends (a reader waits for it, and the OS peer's later lines queue behind it), partial output of a line that is still running, retiring the clifflets of the model's own `<run>` blocks.

## What is gone (not built again here)

The in-seat turn engine (`chat_turn`), the backends (claude CLI, OpenAI-compatible, membrama), agents, the batch lane, watches, the opencode-style session door and the import of the previous seat's chat history. Doctrine moved into the reactor's prompt, in graphlink.
Anything of these that comes back is a graphlink module or a rewrite.

## The window

The page and `GET /membrane/chat/messages` show the messages of the current run (`at >= Boot.started`), and of those the **last two runs**. A run is consecutive messages of one side: the person's (`sent_by` empty) or the reactor's. With `I` a person's message, `M` a message of the reactor and `?` the reactor working, the page shows, in time order: `()`, `(I ?)`, `(I M)`, then a new `I` gives `(M I ?)` (the earlier `I` is out: a message that comes after the other side's pushes out the earlier ones of its own side), the answer gives `(I M)`, a follow-up `(I M M)` (the reactor's follow-ups append, they never replace), then `(M M I ?)`, `(M M I I ?)`, `(I I M)`. The rule: the window starts after the newest message of the last run's side that is older than the previous run; with one run, or none, it holds everything. The older messages stay in the field.

## The input slot

The box where the person types can hold a form for one turn. A form is a `Form` entity (`title`, `fields`, `submit`, and `answer` once answered) and the slot is `Chat:main.input`, the eid of the form (None: the text box). A field is `{name, label, kind, options}`; `kind` is `text` (the default) or `select` (`options` is a list of words).

The Now page draws the open form in the place of the text box. The mic and Send buttons do not move: they stay in the same row whatever is in the slot, and Send submits the form. A "type a message instead" link hides the form on that page.

A submit is one `POST /membrane/chat/message` with `{text, form, answer}`: `text` is the answer as a message of the person (`Label: value, Label: value`), so the thread reads as a conversation and the reactor gets it in `unanswered`; `answer` (a list of `{name, label, value}`, one per field; a select not touched answers its first option) is written to `Form.answer`; and the slot is cleared, so the text box is back. `GET /membrane/chat/messages` carries the seat's name as `name` (`Setting:chat.name`; the Now page shows it where it names the seat) and the open form as `input` (`{eid, title, fields, submit}`, None when the slot holds none). A form already answered is not shown. Secret fields are not built.

### The first-use wizard

A seat with no model chosen, or no name, asks for them in the input slot (`membrane/packs/wizard.c1f`, no model involved): once the seat lists at least one model (the page's first read of `/ui/settings` makes it ask the model server), it makes `Form:wizard` (title "Set up the seat", a select `model` over the listed models, a text `name`) and puts it in `Chat:main.input`. When the form is answered it writes the chosen model to `Setting:model.chat.set` and a non-empty name to `Setting:chat.name.set`, the same rows the settings window writes. The Save also connects the seat to the model: it writes `Peer:openai` (a `graphlink-openai` peer, namespace `openai`, on the model server's `/v1`, with the numbers of Memo's own peers: docs/graph-link.md, section 18), makes `Chat:main` a reactor (`parents` has `cls:reactor`) with `server` `openai` and `settings` `{model}`, so the chat answers on the model it just chose. It also connects the shell: `Peer:os` (a `graphlink-os` peer, namespace `os`, found next to the seat like the model's peer, with the numbers of Memo's own `os` peer), so the model can run commands (`os::Process:<key>`, `os::Shell:main`, `Help:os`) from the first message. A seat that restarts with a model or name still missing asks again. An API key or a Claude login is not asked here.

