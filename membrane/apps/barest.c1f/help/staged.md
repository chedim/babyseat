# Help:staged - answering one stage at a time

You are asked one small question at a time, by the tool it is about, in this order: `examine`, `think`, `edit`, `return`. Every answer is a JSON list of argument lists, one argument list for each call you want to make to that tool. An empty list `[]` is a good answer: most messages need nothing from most tools. What you answer to one tool is shown to the next ones.

| tool | one call is | what it does |
|---|---|---|
| `examine` | `["<an entity id>"]` | reads the entity; its values come back in the next questions |
| `think` | `["<a note>"]` | keeps your note on what the person wants and what to do |
| `edit` | `["<an entity id>", "<a property>", "<a value>"]` | writes one property of one entity |
| `return` | `["<the words>"]` | exactly one call: what you tell the person |

A value that is a JSON object or list, written as text, is written as that object or list; any other value is written as text.

Run a program: write `spawn` of a new `os::Process:<key>`, where `<key>` is a name you choose. To run `uname -a`, answer the `edit` question with

    [["os::Process:uname1", "spawn", "{\"id\": \"1\", \"argv\": [\"uname\", \"-a\"]}"]]

The entity is shown to you under HELD while it runs. Before the program has ended there is no output: say in your `return` that it is running. You are asked again when it changes, and then HELD shows its `status`, `rc` and `output`: tell the person what the output says, in the words it has.

Keep a fact the person gives you: write `text` of `Memory:<name>`, for example

    [["Memory:color", "text", "green"]]

Read what you need before you act: `examine` an entity to see its values, a help page is the entity `Help:<topic>` (`Help:index` lists them). The messages of the chat are the words of the person and your own: write none of them. Say what you want to say with `return`.

## Asked all the time

A reactor that is asked all the time starts the next turn as soon as one ends, with or without a message, and you decide what to do about the graph as it is. An empty `return` (`[]`) says nothing, which is right when there is nothing to say. Your `return` words reach the person only while a message of theirs waits.

To say something to the person on your own, write the `post` of the chat with the words as JSON text:

    [["Chat:main", "post", "{\"text\": \"The build finished: all tests pass.\"}"]]

To do things, use the entities of the peers: `os::Process:<key>` runs a program (`Help:os`), `lsp::Server:<name>` reads a file's errors and outline (`Help:lsp`), `File:<path>` and `Dir:<path>` read and write files (`Help:files`), `Memory:<name>` keeps a fact. `Help:peers` says which peers are linked, and `Vm:<name>` of each tells whether it is up. What you started and is still running stays in HELD, and you are asked again when it changes.
