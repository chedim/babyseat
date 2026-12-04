# The chat is a messenger (#1143, branch `turn-cut`)

Status: built on branch `turn-cut` (not merged); the reactor side lives in the graphlink repository (`graphlink-react`, branch `mind-as-peer`; `graphlink-os`, branch `osgraph/reactive`; both unreleased and not yet run against a live seat).

The chat of the seat is an ICQ-style messenger: ONE flat list of messages, `membrane::Chat:main:message:<id>`. A message is `text`, `sent_by`, `at`, a place in a two-way list (`prev`, `next`, and `Chat:main.last`) and a `delivered` mark.
It controls nothing. There is no turn, no response, no tool row, and nothing in the seat starts a model or a program for a message. The page looks as before; only how it works changed.

## The contract

- A person's message (`POST /membrane/chat/message`) is born with no `sent_by` and no mark: it is PENDING (`Chat.pending` is `delivered != True`) and the page shows it as `queued`.
- Whoever answers is the reactor, a graphlink peer. It reads the seat's change feed (`Op::Changes`), reads the pending messages, and writes through the seat's clifflet runner. Its schedule is its own (`Cron:react`, every 10 s, forced at once by a person's message: graphlink repository).
- **Each side marks what it was given.** The reactor writes `delivered = True` on a message babyseat created. Babyseat writes `delivered` on a message the reactor created, when it adopts it.
- **The reactor answers by writing a new message**, three lines: `('membrane::Chat:main:message:<id>-r<n>').text = ...`, `.sent_by = 'reactor'`, and `(<the person's message>).delivered = True` (`<id>` is the person's id, `<n>` counts the answers to it).
- **Adopt.** An entity written by a peer is born under the class `Chat`, not `ChatMessage`. `Chat.adopt` (a getter: `sent_by == 'reactor'`, has `text`, not yet adopted, a key under `Chat:main:message:`) fires `chat-adopt`: it re-creates the message as a ChatMessage with `delivered: True`,
  links it last in the two-way list (`prev`, `next`, `Chat:main.last`) and gives it a time row (`ChatLine`). From then on it is an ordinary message.
- **The page rows** keep the legacy shape: `Chat.flat` is the `page_view`/`history_view`/`stream_view`: a person's message has `text` (`state` `queued` while pending, then `done`), any other has `response`. `tools` is empty and `turn` is null. `GET /membrane/chat/messages` is the flat history; the abort route answers 200 and does nothing.

Tests: `seat-tests/tests/chat_messenger_1143.rs` (born pending and no turn entity; the reactor's mark; a reactor message joins the chat and babyseat marks it; the history is a flat list with no tool rows) and `loop_chat_1143.rs` (the runner a peer writes through). The code is `membrane/packs/chat.c1f`.

## The shell channel

The model's shell is not a command per call. `os::Shell:main` is ONE long-lived bash owned by the `graphlink-os` peer: the model writes `.cmd`; the shell keeps its state (working directory, variables) between lines and publishes `.out`, `.err`, `.rc` and `.alive`.
A shell that died is opened again by the next write (graphlink repository: `graphlink-os/tests/shell.rs`). Results arrive as ephemeral entities that the batch removes after it has sent them to the model: begun (receipt delivery), not finished.

## What is gone (not built again here)

The in-seat turn engine (`chat_turn`), the backends (claude CLI, OpenAI-compatible, membrama), agents, the batch lane, watches, the opencode-style session door and the import of the previous seat's chat history. Doctrine moved into the reactor's prompt, in graphlink.
Anything of these that comes back is a graphlink module or a rewrite.
