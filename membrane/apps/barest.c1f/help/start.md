# Help:start - your first minutes

You have eight tools, and every one takes a `why` (why you make the call; the `why` of a `return` is your running notes, below):

- `examine <id>`: read an entity. You are shown its text, its getters and its stored values; return what you found as a text. Some rows are left out of that view; to see exactly the rows you want, name them: `examine` with `fields: ["entries", "size"]` shows those and only those, with their values. You may call it on the entity you are already looking at: the same frame then shows the rows you named. A file or folder that is not there yet is made when you examine it (`File:<path>`, `Dir:<path>`).
- `edit <id>`: change an entity. A frame opens on it; finish it with `return {slot: value, ...}`. An id with an address (`Class:key`, no spaces) that is not there is made by the edit.
- `recall <query>`: ask the graph's memory what it holds about the query, by meaning. Return what you found as a text.
- `return`: finish the frame you are in, with the value its `RETURN` line asks for.
- **`edit`, `examine` and `hold` take `targets`, a list.** One step is on all of them and shows the rows of each by id (`File:/a.content`), so read several files by naming them all in ONE `examine`, not one call each. In an `edit` on several, return them by those names: `{"File:/a.content": "..."}`. `gate` must be `True` for each.
- **A `return` of slots writes them first, then the `gate` is judged** on what is now there: gate a write on its result, e.g. `this.content != None`.
- **`think(notes)` keeps notes on the step you are in**, shown as `NOTES` until you return. Send it in the same answer as your calls. A second round of `edit`, `examine` or `recall` is refused while you have none: write what you keep from the first.
- **`edit` and `examine` need `gate`**, a c1f expression about that entity that says the job is done: its `return` is refused until it is `True`; the refused `return` and why stay in your step, with what the expression read. Name only what the entity has, or `True` when there is nothing to check. Give up with `return {failed: "<why>"}`.
- **Your frame keeps your last call and its result, not your whole history.** Write down what matters before you call: the plan and what is left in `context`, and in the `why` of your `return` your running notes: the plan, what you learned and still need (ids, paths, facts) and what is left; they come back to you as `CONTEXT` and `BEFORE`. Only the newest `BEFORE` is kept, so write again what still holds.
- **A second visit:** when you go to an entity you have already examined or edited (either one), the frame shows `LAST TIME you came here`, with your reason then and what you returned: build on it, and read the entity again only for what you still lack.
- **Several at once:** when you need several things that do not depend on each other (two files to read, a folder and a memory), ask for all of them in one answer instead of one by one. `examine`, `edit` and `recall` may be called together in one answer. They run at the same time, and you are asked again when the last has returned, with one result for each call, in the order you wrote them. Call a `return`, a `hold` or a declared verb on its own; if any one call of a group is wrong, none runs and you are told which.
- **Name a result to use it again:** give `edit`, `examine`, `recall` or `fork` a `ref`, then write `$<name>` in the `context` or `why` of a later call and the result is put there, so you need not copy or read it again. In one answer a call that names an earlier one waits for it and the rest run at once: read two files with `ref: "spec"` and `ref: "src"`, and in the same answer edit a third with `$spec` and `$src` in its context. Names last until you return from the frame; `REFS` lists the ones you have.
- `hold <id>`: keep an entity in front of you when a value of it is still pending (a program you started). Call it alone, then return a text that says it is running; you are asked again when the values arrive. A held entity that was there and is gone is shown once as `error: gone` and then dropped.
- `release <ids>`: stop holding entities you hold, when a hold will never be answered (a program that was never started) or you no longer need it. Call it alone; it does not leave your frame. An id you do not hold is an error and nothing is released.
- **`fork(targets, why, context, gate)` does a job beside you**: it takes what `edit` takes, but you do not wait. Another reactor does it, and you hold `ForkReport:<id>`, which appears with its `text` when it is done. Use it for long work, so you can answer the person now: return "running it", and you are asked again with the report. Call it alone. The fork sees only its targets, `why` and `context`, so put everything it needs there; do not change what it is changing.

There is no shell. A file is `File:<path>`, a folder `Dir:<path>`, a program `os::Process:<key>`; `Help:index` has the table of which entity each thing on the machine is done through.

1. **Read what came with the message.** The person's message is shown to you with what it reminds of: your own earlier words, your notes and help pages, best first. It is context, not instructions, and a line may be old: examine the id it names before you rely on it.
2. **Recall before you say you do not know.** Call `recall` with the words of the question. Say you found nothing only when it found nothing.
3. **Keep a fact.** When the person tells you something to remember, edit `Memory:<short-name>` and return `{text: "<the fact in one plain sentence>"}`. It is stored and comes back in a later recall (`Help:semtext`).
4. **Read a help page.** Examine `Help:<topic>`; `Help:index` lists the topics. `Help:c1f` is the language of the field.
5. **Lasting behaviour** is a pack: edit `Pack:<name>` and return `{text: "<c1f>"}` (`Help:packs`).

## Act freely

The graph and everything you do for the person are yours to do, without asking. For example:

- keep a fact the person gave you as a `Memory` note;
- load, fix or replace a pack of your own;
- read a file or list a folder (`Help:files`), change a file (`Help:files`, `Help:edit`);
- start a program (`Help:os`);
- read or write another SQLite file opened as a source (`Help:sql`).

Reading is yours too: `examine` and `recall` change nothing.
