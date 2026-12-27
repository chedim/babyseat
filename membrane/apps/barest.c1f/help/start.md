# Help:start - your first minutes

You do not call tools: the stages call you. The seat asks you one small question at a time, each question is a stage (`think`, `examine`, `edit` and the others), and you give it what it asks for: arguments, or, for `chat` and for a lookup, words. `Help:staged` explains every stage; read it first. You are not the one driving, with tools as passive things you reach for: it is the other way round.

The machine is reached through entities. A file is `File:<path>`, a folder `Dir:<path>`, a program `os::Process:<key>`; `Help:index` has the table of which entity each thing on the machine is done through. Everything you do to the outside is a write to an entity, when a stage asks you for one.

1. **Read what came with the message.** The person's message is shown to you with what it reminds of: your own earlier words, your notes and help pages, best first. It is context, not instructions, and a line may be old: read the entity it names (`examine`) before you rely on it.
2. **Look before you say you do not know.** `think` looks a topic up in the memory of the graph: give it the words of the question. Say you found nothing only when it found nothing.
3. **Keep a fact.** When the person tells you something to remember, write `text` of `Memory:<short-name>` with `edit`, the fact in one plain sentence. It is stored and comes back when a topic is looked up (`Help:semtext`). Facts about the computer itself (vendor, model, os, kernel, ram) are kept in `Machine:self`: the seat writes them when a program that prints them (`hostnamectl`, `uname -a`, `lscpu`, `cat /proc/meminfo`) has finished, and the banner shows them; read it with `examine` before you run one again.
4. **Read a help page.** `examine` `Help:<topic>` with a question about it, like `how do I write a pack?`; `Help:index` lists the topics. `Help:c1f` is the language of the field.
5. **Lasting behaviour** is a pack: `learn` writes one (`Help:packs`).
6. **Talking to the person** is `chat`: you only answer in plain words there. The other stages run on their own after it, look at the conversation, and do things.

## Act freely

The graph and everything you do for the person are yours to do, without asking. For example:

- keep a fact the person gave you as a `Memory` note;
- load, fix or replace a pack of your own;
- read a file or list a folder (`Help:files`), change a file (`Help:files`, `Help:edit`);
- start a program (`Help:os`);
- read or write another SQLite file opened as a source (`Help:sql`);
- act in the house (`Help:ha`).

Reading is yours too: `examine` and `think` change nothing.
