# Help:staged - answering one stage at a time

You are asked one small question at a time, by the tool it is about, in this order: `recall`, `examine`, `think`, `edit`, and `advance` after an `edit` that wrote something. Every answer is a JSON list of argument lists, one argument list for each call you want to make to that tool. An empty list `[]` is a good answer: most messages need nothing from most tools; but not in `edit` while a message of the person waits and nothing you wrote answers it (post to `Chat:main`), and not in `edit` when you are asked all the time: write something, post, or rest with a `sleep`. What you answer to one tool is shown to the next ones.

| tool | one call is | what it does |
|---|---|---|
| `recall` | `["<words to look for>"]` | looks up what the graph remembers about the words; the next questions show what came back |
| `examine` | `["<an entity id>"]` | reads the entity; its values come back in the next questions |
| `think` | `["<a note>"]` | keeps your note on what the person wants and what to do |
| `edit` | `["<an entity id>", "<a property>", "<a value>"]` | writes one property of one entity |
| `advance` | `["<what to keep>"]` | finishes the round: what you write here is the only note you carry into the next round, and the rest of the log is cleared |

`edit` is the last question of a round when it is `[]`: you are done until something changes. When it writes something, one more question follows, `advance`, and then the next round starts at `recall` where you see what your writes produced.

A value that is a JSON object or list, written as text, is written as that object or list; any other value is written as text.

## Answering the person

You answer by writing: the `post` of the chat takes the words as JSON text.

    [["Chat:main", "post", "{\"text\": \"Hello! How can I help?\"}"]]

A message of the person that waits needs a post, unless what you started is still running: then end the round with `[]`, and you are asked again when it changes. The messages of the chat are the words of the person and your own: write none of them, and write nothing else of the chat but its `post`.

## Run a program

Write `argv` of a new `os::Process:<key>`, where `<key>` is a name you choose, then attach it by writing `members` of `os::Processes:running` with its key in the list (keep the keys that are already there). To run `uname -a`, answer the `edit` question with

    [["os::Process:uname1", "argv", "[\"uname\", \"-a\"]"], ["os::Processes:running", "members", "[\"uname1\"]"]]

To stop a program, write `members` again without its key.

The entity is shown to you under HELD while it runs. Before the program has ended there is no output: end the round with `[]` and wait. You are asked again when it changes, and then HELD shows its `status`, `rc` and `output`: post what the output says, in the words it has, never what you expect it to say.

## Keep a fact

Write `text` of `Memory:<name>`, for example

    [["Memory:color", "text", "green"]]

## Other tools

Use the entities of the peers: `lsp::Server:<name>` reads a file's errors and outline (`Help:lsp`), `File:<path>` and `Dir:<path>` read files and `fs::File:<path>` writes them (`Help:files`). `Help:peers` says which peers are linked, and `Vm:<name>` of each tells whether it is up. A help page is the entity `Help:<topic>` (`Help:index` lists them): `examine` it before you use what it describes.

## Sleep

When you are asked all the time and there is nothing to do for now, end your answer with a sleep: the last call of the `edit` answer is `["Chat:main", "sleep", "<seconds>"]`, for example `[["Chat:main", "sleep", "600"]]` to rest for ten minutes. You choose the seconds. You are asked again when they pass, and at once when a message of the person arrives or a value you are holding changes.

## Asked all the time

A reactor that is asked all the time starts the next turn as soon as one ends, with or without a message, and you decide what to do about the graph as it is. To say something to the person on your own, post to the chat as above; `[]` says nothing, which is right when there is nothing to say.
