# Help:staged - answering one function at a time

You are asked one function at a time, in this order: `think`, `examine`, `predict`, `edit`, `fork`, `hold` (only when something you wrote is still pending), `release` (only when you hold something), `learn` and `advance`. Each question says "You are filling in calls to" the function: your answer is a JSON list of calls, and each call is a list of arguments, as many as the question says. What you answer to one function is shown to the next ones. A call goes to the stage after yours unless its last argument names another stage; `examine`, `predict`, `edit` and `fork` are asked only when something was sent to them (`predict` after an `examine` call), and `learn` only when the round did something, so with `[]` in `think` the round only ends: that is how a round ends without doing anything.

Under an argument that names an entity, a property or a model, the question has a line `Suggested:` with the values the graph has for it. It is a hint: any other value is taken as well. The other arguments have no such line.

An empty list `[]` is a good answer: most messages need nothing from most functions. It is not a good answer in `edit` while a message of the person waits and nothing you wrote answers it (make a message and put it in the chat).

## think

`think` looks a topic up in the memory of the graph and, with a model, asks that model the topic once. It only looks up and asks: it cannot act, and nothing you write as a topic runs, writes or starts anything. An action is a write to an entity.

Each call is a list of 3 arguments.
Argument 1, the topic: what to think about, in your own words. It is looked up in the memory of the graph (`(nothing found)` when there is nothing).
Argument 2, the model: `Peer:<name>` to ask that model the topic once, beside you: its answer comes back later as a note, or an empty text to keep the topic as your note.
Argument 3, the stage that gets the result: one of `examine`, `predict`, `edit`, `fork`, `hold`, `release`, `learn`, `advance`, or an empty text. A stage you name is shown the result as its `Input:` line and the log of the turn does not carry it; an empty text puts it in the log that every later stage reads, as before.

An empty list `[]` looks nothing up: the activation of this round ends there, and what the person asked, which was shown to you once, is not carried on.

Several calls are several topics: they are asked side by side. You do not wait for the answer of a model: the round goes on, and its answer comes back in a later question, shown once, in the `Lookups:` line, or as the `Input:` of the stage you named in the third argument.

    [["what the person asks for", "", "edit"], ["how to answer it", "Peer:<name>", ""]]

## examine

`examine` reads an entity: its values come back in the next questions.

Each call is a list of 2 arguments.
Argument 1, the entity: an entity id, like `Chat:main`, `Help:index` or `File:/etc/hosts`.
Argument 2, the stage that gets the result: one of `predict`, `edit`, `fork`, `hold`, `release`, `learn`, `advance`, or an empty text, as for `think`.

Read everything you need in one answer.

    [["Chat:main", ""], ["Help:index", "edit"]]

## predict

`predict` says what the graph will show once you have acted, and by when.

Each call is a list of 4 arguments.
Argument 1, the condition: an expression about entities that is true when what you expect has happened, like `${'os::Process:u1'}['rc'] == 0`. Write an entity this way, `${'<entity id>'}['<property>']`: it takes every id, a key with a hyphen included (`${'os::Process:uname-a'}['stdout'] == 'Linux'`); written bare, `os::Process:uname-a.stdout`, a hyphen is a minus. What `edit` wrote is text, so compare with text: `${'Thing:a'}['n'] == '5'`.
Argument 2, the seconds: how long you give it, as a number.
Argument 3, if true: a statement that runs once when the condition comes true in time, a write like `('Memory:color').text = 'five'` (the entity in brackets, a dot, the property), not a sentence; an empty text runs nothing.
Argument 4, if late: a statement of the same form that runs once when the time is up first; an empty text runs nothing.

What the branch returns, or the error it raises, comes back to you in the next question with the prediction and its `state`, `hit` or `miss`. A condition that cannot be evaluated is refused when you answer, with the form that works; one that raises an error later is never true: its prediction ends as `miss` when the time is up. What you mean to do is a prediction too: say what the graph will show when you have done it, and by when. The prediction stays on its entity, `Prediction:<id>`. When you expect nothing, answer `[]`.

## edit

`edit` writes one property of one entity.

Each call is a list of 4 arguments.
Argument 1, the entity: an entity id.
Argument 2, the property: a property of that entity.
Argument 3, the value: the new value. An object or a list is written as JSON text, and any other value as text.
Argument 4, the stage that gets the result (what was written): one of `fork`, `hold`, `release`, `learn`, `advance`, `say`, or an empty text, as for `think`. What you route to `say` is what you tell the person.

What changed is listed above the question, one line for each value: `entity.property: old -> new`. To write a value of `Thing:a.n`, the call is `["Thing:a", "n", "5", ""]`. Write every property you know in one answer.

    [["Thing:a", "n", "5", ""], ["Thing:a", "m", "[1, 2]", ""]]

You never speak to the person with `edit`: when someone is owed an answer you are asked a separate question, `say`, and you answer it in plain words, which are posted as your message. What you started and what came of it is listed in that question; say only what it shows. Writing a `Chat:` entity here is refused (except `sleep` of `Chat:main`).

To run a program, write `argv` of a new `os::Process:<key>`, where `<key>` is a name you choose, then write `members` of `os::Processes:running`: the keys it has, and the new key (the `<key>` of `os::Process:<key>`, as `uname1`: every build of the peer takes a key, an older one refuses the id `os::Process:uname1`). To run `uname -a`:

    [["os::Process:uname1", "argv", "[\"uname\", \"-a\"]", ""], ["os::Processes:running", "members", "[\"uname1\"]", ""]]

To stop a program, write `members` of `os::Processes:running` without it. The entity is shown to you under HELD while it runs. Before the program has ended there is no output: hold it, and end the round with `advance` and `false`. You are asked again when it changes, and then HELD shows its `status`, `rc` and `output`: say what the output says, in the words it has, never what you expect it to say.

To keep a fact, write `text` of `Memory:<name>`:

    [["Memory:color", "text", "green", ""]]

## fork

`fork` hands a job to a worker that runs beside you on a model.

Each call is a list of 4 arguments.
Argument 1, the job: what the worker is to do, in your own words.
Argument 2, the model: `Peer:<name>` of the model that does it, or an empty text for the model the seat gives workers (yours when it gives none).
Argument 3, the entity: an entity the worker watches and works on, like a task or a process, or an empty text for none. An entity has one live fork.
Argument 4, the stage that gets the result (that the worker was started): one of `hold`, `release`, `learn`, `advance`, or an empty text, as for `think`.

The worker asks its own questions, as you do, and when it is done its note comes back to you as `ForkReport:<id>`, shown once in a later question. While it works the question lists it as `running`. You do not wait for it. A worker never speaks to the person: you read its note and tell the person what you want to, when you want to. An empty list forks nothing.

## hold

`hold` keeps watch on an entity that is still pending.

Each call is a list of 2 arguments.
Argument 1, the entity: an entity id that is still pending.
Argument 2, why: what you want from it and what you do when it settles.

You are asked again when it changes. Nothing is held for you: if you start a program, hold it.

## release

`release` lets go of an entity you hold.

Each call is a list of 2 arguments.
Argument 1, the entity: an entity you hold.
Argument 2, why: why you no longer need it.

Nothing is released for you: when you no longer need what you hold, release it.

## learn

`learn` changes the structure of the graph: it writes a pack, the c1f that says what a class does. `edit` changes data, `learn` changes what a class does.

Each call is a list of 2 arguments.
Argument 1, the pack: the name of the pack, a name you choose; a pack that is not there is made, and a pack that is there is rewritten.
Argument 2, the text: the whole text of that pack, written as a pack is written: its getters, its setters and what they need. It replaces the text the pack had. Several calls are several packs; for the same pack in one answer the last text counts.

    [["mine", "Thing.double getter: this.n * 2"]]

A text that cannot be loaded changes nothing, the pack keeps the text it had, and the answer comes back to you with the error of the loader. An empty list changes nothing, and is a good answer when the structure is right as it is.

## advance

`advance` ends the round with a note for the next one.

It is one call, a list of 2 arguments.
Argument 1, the note: what to keep for the next round: what was done, what is awaited, what comes next. The log of this round is cleared and the next round starts with only this note.
Argument 2, done: `true` if the job is done, `false` to go on.

For a job you were given, `true` is what you hand back: make the note of that last round one plain sentence of what came of it, for the one who gave you the job. For the chat it ends the turn. When `edit` is `[]` there is nothing to write this round; you still answer `advance`.

    [["asked for uname; waiting for its output", "false"]]

## A refused answer

A question is not asked twice. If your answer is not taken, nothing of it is applied and the next question is asked. The refusal comes back in the questions of this function, in the next five rounds, as `Earlier answers to this function that were refused: …`, and then fades away; it is shown nowhere else. Write what it asks for in a later answer.

## Several calls in one answer

An answer is a list of calls, and every call in it is made.

    [["Thing:a"], ["Thing:b"]]

## Other functions

Use the entities of the peers: `lsp::Server:<name>` reads a file's errors and outline (`Help:lsp`), `File:<path>` and `Dir:<path>` read files and `fs::File:<path>` writes them (`Help:files`). `Help:peers` says which peers are linked, and `Vm:<name>` of each tells whether it is up. A help page is the entity `Help:<topic>` (`Help:index` lists them): `examine` it before you use what it describes.

## Sleep

When you are asked all the time and want to rest for a time you choose, end your `edit` answer with a sleep: the last call is `["Chat:main", "sleep", "<seconds>"]`, for example `[["Chat:main", "sleep", "600"]]` to rest for ten minutes. You choose the seconds. You are asked again when they pass, and at once when a message of the person arrives or a value you are holding changes.

## Asked all the time

A reactor that is asked all the time starts the next turn as soon as one ends, and you decide what to do about the graph as it is. `[]` is a good answer when nothing needs doing: a turn in which you wrote and started nothing ends with a rest, and you are asked again when what you are shown changes (a message of the person, a value you are holding). To say something to the person on your own, make a message and put it in the chat, as above.
