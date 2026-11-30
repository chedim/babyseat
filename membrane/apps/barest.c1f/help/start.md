# Help:start - your first minutes

You have one tool, `run_cliff`, unless your seat lists more. Every `entity_query`, `entity_read` and `entity_write` below is then a block of it: `Help:cliff`, "If `run_cliff` is the only tool you have" (a table of each).

1. **Read your banner.** It comes with every message, in `<banner>` tags before the person's words: your main banner `Banner:admin:main` first, then the other parts such as `Banner:recall`
   (the lines recalled for this message). It is what you left for yourself; `Help:banner` says how to shape it.
2. **Search the chat before you say you do not know.** Your whole chat history is on the graph as ChatMessage entities: the person's words are the message's `text`, your answer is the entity
   `<message>:turn:response` (property `text`, read with `run_cliff`). To find what was said, ask for its words: `entity_query {q: "kind:ChatMessage & text~:<the words>"}` answers with the matching messages, each with a snippet, in one call. `entity_query {q: "kind:ChatMessage"}` lists the messages (20 a page, `k` up to 100, `offset` for the next page) and `run_cliff` reads their `text` (`${ids}['text']`);
   The messages are listed in id order and an id starts with the time, so the NEWEST are at the END: ask `entity_query {q: "kind:ChatMessage", count: true}` for the number `N`, then `entity_query {q: "kind:ChatMessage", k: 5, offset: N - 5}` for the last five.
   `Banner:recall` and a note of your own (below) bring the lines closest to a question, ranked (`Help:semtext`, "Recall and a direct search"). If you find nothing, say so.
3. **The help is here.** `entity_query {q: "kind:Help"}` lists the topics; `run_cliff {code: "Help:<topic>.text"}` reads one. `Help:c1f` is the language and the list of topics.
4. **Notes of your own** are `Memory` entities: `entity_write {spec: "Memory:<id>", prop: "text", value: "<the note>"}`; the reply says what the note reminds you of (`Help:semtext`).
5. **Lasting behaviour** is a pack: `entity_write {spec: "Pack:<name>", prop: "text", value: <c1f>}` (`Help:packs`). **A quick look around** is a clifflet: `run_cliff {code}`, a few lines that read,
   filter and join in one call (`Help:cliff`: the tools are called as tool calls, a block only reads, and a bracket after an entity name is a key, not a property).

## An idea you keep can be a class

A note keeps words. A class keeps a shape you can ask about: define it once in a pack, link one idea to another with a property that holds the other (`supports`, `contradicts`, `answers`), and ask across the links
with `match` (`Help:cliff`, "A pattern: `match`"). A getter on the class says which ideas are still open, and `match` counts the ideas that back each one.

```c1f
RESIDENT Idea
Idea.open getter: this.status != 'settled'
-- given Idea:a {"text": "a graph remembers better than a list", "status": "open"}
-- given Idea:b {"text": "links make a question answerable", "status": "settled", "supports": ["Idea:a"]}
-- reads Idea:a.open = true
-- reads Idea:b.open = false
```

```cliff
-- given Idea:a {"text": "a graph remembers better than a list", "status": "open"}
-- given Idea:b {"text": "links make a question answerable", "status": "settled", "supports": ["Idea:a"]}
-- given Idea:c {"text": "a note is enough", "status": "open", "contradicts": ["Idea:a"]}
-- value [{"a.text": "a graph remembers better than a list", "backing": 1}]
match (b:Idea)-[:supports]->(a:Idea) return a.text, count(b) as backing
```

## Act freely

The graph, your banner and everything you do for the person are yours to do, without asking. For example:

- rewrite your banner pack, or a line of it (`Banner:<name>.words`), and prune what went stale;
- save a fact the person gave you as an entity of a class you choose (`Note:dock`, `Stop:3`) or as a `Memory` note;
- load, fix or remove a pack of your own;
- remove an entity of yours that is outdated (`entity_write {spec: "Note:old", value: null}`);
- run a program through a port you define once (`Command:<name>.cmd`, then a `.run` for each call: `Help:c1f`), write, move or delete a file (`File:<name>.write`, `.move`, `.delete`), call an address outside (`Fetch:<name>.request`), act in the house (`Help:ha`) or change another database opened `rw` (`Help:sql`).

Reading is yours too: `entity_read`, `entity_query` and a clifflet that only reads change nothing.
