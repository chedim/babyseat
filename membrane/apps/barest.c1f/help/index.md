# Help:index - the help topics

Each topic is an entity, `Help:<topic>`: examine `Help:<topic>.text` to read it (`Help:<topic>` alone names what it holds). Read only the topic you need; the pages are long.

The machine is reached through entities: a file is `File:<path>`, a folder `Dir:<path>`, a program `os::Process:<key>`. `Path:path:…` is only a note that a path was written in a message, never the file: read `File:<path>`. What you want to do, and the entity for it:

| you want to | do |
|---|---|
| read a file | examine `File:<path>`, read `content` |
| list a folder | examine `Dir:<path>`, read `names` (`entries` has the `File:` or `Dir:` of each name) |
| change a file | edit `fs::File:<path>` and return its `content` (`Help:files`), or a hunk (`Help:edit`) |
| read a file's errors and outline from a language server | create `lsp::Server:<name>` and `lsp::Doc:<path>`, read the Doc (`Help:lsp`) |
| run a program | make `os::Process:<key>` with its `argv`, then attach it to `os::Processes:running` (`Help:os`) |
| keep a fact | edit `Memory:<name>` and return its `text` |
| find what was said or kept | `recall` |
| make the face react (a finished task, an error, a question) | write one name to `Face:main.cue` (`Help:face`) |
| read a help page | examine `Help:<topic>.text` |

If what you want is not in this table, it is an entity of a pack: read `Help:packs`, or define it.

- `Help:start` - the first minutes: what to read on arrival, when to act and when to ask
- `Help:c1f` - the language of the field (cliffhanger, c1f): getters, setters, entities
- `Help:packs` - writing and loading a pack
- `Help:semtext` - a text read by its sentences, words and the things it mentions
- `Help:sql` - a second SQLite file read and written as entities
- `Help:settings` - the settings of the seat: what is shown, what one write changes
- `Help:environment` - the environment variables of the seat
- `Help:page` - the page the person talks through
- `Help:edit` - a change to a file by a hunk (apply, revert)
- `Help:peers` - the programs and seats linked to this one: how they show up, how to read their nodes
- `Help:files` - files and folders as entities (`File:<path>`, `Dir:<path>`): read a file, list a folder; `fs::File:<path>` writes, moves, deletes
- `Help:os` - the os peer and its `Process` entities: programs started by argv
- `Help:lsp` - the lsp peer: a language server's errors and outline for a file, as entities
- `Help:chat` - the chat and how it is answered
- `Help:staged` - how to answer when you are asked one small question at a time, one tool at a time
- `Help:face` - the seat's face: make it react to a moment (done, error, question) with one write
- `Help:voice` - people who speak through a microphone: who they are, strangers and introductions, what to answer
- `Help:phase` - writing a phase: a class whose getters are what you see and whose setters are what you write, every entity of it one run
