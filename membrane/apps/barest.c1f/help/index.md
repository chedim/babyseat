# Help:index - the help topics

Each topic is an entity, `Help:<topic>`: examine it to read its `text`. Read only the topic you need; the pages are long.

There is no shell, and no `Path`, `ls` or `cat`: the machine is reached through entities only. What you want to do, and the entity for it:

| you want to | do |
|---|---|
| read a file | examine `File:<path>`, read `text` |
| list a folder | examine `Dir:<path>`, read `names` (`entries` has size and kind) |
| change a file | a write on `File:<path>` (`Help:files`) or a hunk (`Help:edit`) |
| run a program | edit `os::Process:<key>` and return its `spawn` (`Help:os`) |
| keep a fact | edit `Memory:<name>` and return its `text` |
| find what was said or kept | `recall` |
| read a help page | examine `Help:<topic>` |

If what you want is not in this table, it is an entity of a pack: read `Help:packs`, or define it.

- `Help:start` - the first minutes: what to read on arrival, when to act and when to ask
- `Help:c1f` - the language of the field (cliffhanger, c1f): getters, setters, entities
- `Help:packs` - writing and loading a pack
- `Help:banner` - your banner
- `Help:cliff` - a block of the language run in one call
- `Help:semtext` - a text read by its sentences, words and the things it mentions
- `Help:sql` - a second SQLite file read and written as entities
- `Help:legacy` - the previous store as a read-only SQL source
- `Help:settings` - the settings of the seat: what is shown, what one write changes
- `Help:environment` - the environment variables of the seat
- `Help:page` - the page the person talks through
- `Help:edit` - a change to a file by a hunk (apply, revert)
- `Help:peers` - the programs and seats linked to this one: how they show up, how to read their nodes
- `Help:files` - files and folders as entities (`File:<path>`, `Dir:<path>`): read a file, list a folder, write, move, delete
- `Help:os` - the os peer and its `Process` entities: programs started by argv
- `Help:chat` - the chat and how it is answered
- `Help:script` - worked examples of an answer written as a script
- `Help:upgrade` - what is new
