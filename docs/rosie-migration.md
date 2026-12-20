# Moving a Rosie-era seat to this build

In progress on the branch `reactor-doc`. The pack `membrane/packs/migrate_rosie.c1f` (`seat-tests/tests/migrate_rosie_1143.rs`) rewrites the main chat's history. Run it on a COPY of the old seat's `seat.sqlite`, never on the original.

**Why.** An old store keeps a turn as the person's message plus `<id>:turn` and `<id>:turn:response`. The chat now is one two-way list of messages (`prev`, `next`, `Chat.last`), so the model cannot walk back through the old history or read its old replies as messages.

**Not the chat page.** The page and `GET /membrane/chat/messages` show only the messages of the current run (`at >= Boot.started`), migrated or not, and of those only the last two runs (docs/messenger.md, "The window").

**What it does**, when `Migrate:rosie.go` is written and `membrane::Chat:main` has no `last`:
- every person's message of the main chat is linked, oldest first;
- every turn with a response gets a message of its own after it: `<ms of the turn's end>-p`, `sent_by: reactor`, the response's text;
- `Chat.last`, `last_person` and `last_reply_at` are set, so nothing old is waiting for an answer.

**What it leaves.** Tool calls and turn costs stay stored and are not shown. The new reply messages have no `:body`, so recall keeps the old `:turn:response:body` and does not get a second copy. Sessions, stored commands and scheduled jobs are not touched.
