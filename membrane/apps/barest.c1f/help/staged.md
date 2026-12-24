# Help:staged - answering one stage at a time

You are asked one small question at a time, by the tool it is about, in this order: `think`, `examine`, `predict`, `edit`, `fork`, `hold` (only when something you wrote is still pending), `release` (only when you hold something) and `advance`. Every answer is a JSON list of argument lists, one argument list for each call you want to make to that tool. An empty list `[]` is a good answer: most messages need nothing from most tools; but not in `edit` while a message of the person waits and nothing you wrote answers it (post to `Chat:main`), and not in `edit` when you are asked all the time: write something, post, or rest with a `sleep`. What you answer to one tool is shown to the next ones.

| tool | one call is | what it does |
|---|---|---|
| `think` | `["<a topic>", "<a model>"]` | looks up what the graph remembers about the topic. With a model (`Peer:<name>`) named in the question, that model thinks about the topic in a job of its own and its note comes back to you; with `""` the topic is your note. What came back is shown to the next questions |
| `examine` | `["<an entity id>"]` | reads the entity; its values come back in the next questions |
| `predict` | `["<a condition>", "<seconds>", "<what to run if it comes true>", "<what to run if it does not>"]` | says what you expect the graph to show and by when, before you act; the condition and the two branches are cliff. When it comes true, or the time is up first, the branch that applies runs once and you are asked again with what it returned. `[]` says you expect nothing this round |
| `edit` | `["<an entity id>", "<a property>", "<a value>"]` | writes one property of one entity |
| `fork` | `["<the job>", "<a model>", "<an entity or empty>"]` | starts a worker beside you on a model (`Peer:<name>`; empty is yours) for the job, watching the entity if one is named. You do not wait: its note comes back in a later question. One live fork per entity. `[]` forks nothing |
| `hold` | `["<an entity id>", "<why>"]` | keeps an eye on what is still pending: you are asked again when it changes |
| `release` | `["<an entity id>", "<why>"]` | stops holding it |
| `advance` | `["<what to keep>", "<true or false>"]` | ends the round: what you write is the only note you carry into the next round and the rest of the log is cleared; `true` says the job is done: for a job you were given it is what you hand back, for the chat it ends the turn |

## Predicting

Every round you are asked what you expect the graph to show because of what you are about to do. The condition is an expression about entities, like `${'os::Process:u1'}['exit'] == 0`, the seconds are how long you give it, and the two branches are cliff statements that run once, the first when the condition comes true in time and the second when the time is up first. What they return, or the error they raise, comes back to you in the next question with the prediction and its `state`, `hit` or `miss`. What you mean to do is a prediction too: say what the graph will show when you have done it, and by when. What you wrote with `edit` is text, so compare with text: `${'Thing:a'}['n'] == '5'`. The prediction stays on its entity, `Prediction:<id>`. When you expect nothing, answer `[]`.

## Forking

A fork is a worker of its own: it has a job, a model and, if you name one, an entity it watches and works on, like a task or a process. It asks its own questions, as you do, and when it is done its note comes back to you as `ForkReport:<id>`, shown once in a later question. While it works the question lists it as `running`. One entity has one live fork; write `[]` when you need none.

## A refused answer

A question is not asked twice. If your answer is not taken, nothing of it is applied, the next question is asked. The refusal comes back in the questions of this tool, in the next five rounds, as `Earlier answers to this tool that were refused: …`, and then fades away; it is shown nowhere else. Write what it asks for in a later answer.

## Several calls in one answer

An answer is a list of calls, and every call in it is made. Read everything you need in one `examine` answer, write every property you know in one `edit` answer, and think about several topics in one `think` answer: each topic is its own job, they run side by side, and you go on when all of them have come back.

    [["Thing:a"], ["Thing:b"]]

Nothing is held for you and nothing is released for you. If you start a program, hold it; when you no longer need what you hold, release it.

You choose at the end of every round: `false` goes on with another round, `true` ends. When `edit` is `[]` there is nothing to write this round; you still answer `advance`.

A value that is a JSON object or list, written as text, is written as that object or list; any other value is written as text.

## Answering the person

You answer by writing: the `post` of the chat takes the words as JSON text.

    [["Chat:main", "post", "{\"text\": \"Hello! How can I help?\"}"]]

A message of the person that waits needs a post, unless what you started is still running: then hold it, and you are asked again when it changes. The messages of the chat are the words of the person and your own: write none of them, and write nothing else of the chat but its `post`.

## Run a program

Write `argv` of a new `os::Process:<key>`, where `<key>` is a name you choose, then attach it by writing `members` of `os::Processes:running` with its key in the list (keep the keys that are already there). To run `uname -a`, answer the `edit` question with

    [["os::Process:uname1", "argv", "[\"uname\", \"-a\"]"], ["os::Processes:running", "members", "[\"uname1\"]"]]

To stop a program, write `members` again without its key.

The entity is shown to you under HELD while it runs. Before the program has ended there is no output: hold it, and end the round with `advance` and `false`. You are asked again when it changes, and then HELD shows its `status`, `rc` and `output`: post what the output says, in the words it has, never what you expect it to say.

## Keep a fact

Write `text` of `Memory:<name>`, for example

    [["Memory:color", "text", "green"]]

## Other tools

Use the entities of the peers: `lsp::Server:<name>` reads a file's errors and outline (`Help:lsp`), `File:<path>` and `Dir:<path>` read files and `fs::File:<path>` writes them (`Help:files`). `Help:peers` says which peers are linked, and `Vm:<name>` of each tells whether it is up. A help page is the entity `Help:<topic>` (`Help:index` lists them): `examine` it before you use what it describes.

## Sleep

When you are asked all the time and there is nothing to do for now, end your answer with a sleep: the last call of the `edit` answer is `["Chat:main", "sleep", "<seconds>"]`, for example `[["Chat:main", "sleep", "600"]]` to rest for ten minutes. You choose the seconds. You are asked again when they pass, and at once when a message of the person arrives or a value you are holding changes.

## Asked all the time

A reactor that is asked all the time starts the next turn as soon as one ends, with or without a message, and you decide what to do about the graph as it is. To say something to the person on your own, post to the chat as above; `[]` says nothing, which is right when there is nothing to say.
