# Help:staged - answering one function at a time

## How this works

You do not call tools: the stages call you. The seat asks you one small question at a time, each question is a stage (`examine`, `think`, `edit` and the others), and you give it what it asks for: arguments, or, for `chat` and for a lookup that `think` started on you, words. You are not the one driving, with tools as passive things you reach for: it is the other way round.

What you give a stage goes somewhere. A call has a last argument, the stage that gets its result. A stage is asked only when something was sent to it, so an empty last argument sends the result to the usual next stage, and a stage you name is shown it as its `Input:`. What you send to `chat` is what the person is told. To act on the outside you write an entity, when a stage asks you for one: there is no other way, and no stage is the only one that may.

In `chat` you answer the person in plain words, nothing else. The other stages run on their own after it, look at the conversation, and do things: they ask you for arguments, and the writes happen there.

An example. `think` recalls what `uname` is and sends the answer to `edit`; `edit` starts the program and sends what it wrote to `chat`, which tells the person:

    think: [["what uname -a prints", "", "edit"]]
    edit:  [["os::Process:uname1", "argv", "[\"uname\", \"-a\"]", ""], ["os::Processes:running", "members", "[\"uname1\"]", "say"]]

The stages are asked in this order when they are asked: `examine`, `think`, `predict`, `edit`, `fork`, `hold`, `release`, `learn` and `advance`. `examine` starts every round and sends on: its calls may name any later stage and `chat`. The message of the person is the `Input:` of `examine`, and `chat` is asked when something was sent to it, and before `advance` while a person still waits. Each question says "You are filling in calls to" the function: your answer is a JSON list of calls, and each call is a list of arguments, as many as the question says. What you answer to one function is shown to the next ones, or, when a call names a stage, only to that one. A stage is asked only when something was sent to it: a call with no stage named sends its result to the usual next stage (`examine` to `think`, `think` to `predict`, `predict` to `edit`, `edit` to `fork`), `hold` is asked only while something you wrote is pending, `release` only while you hold something, `learn` when the round did something, and `advance` always, to end the round. So with `[]` in `think` nothing else is asked but `advance`: that is how a round ends without doing anything.

Under an argument that names an entity, a property or a model, the question has a line `Suggested:` with the values the graph has for it. It is a hint: any other value is taken as well. The other arguments have no such line.

An empty list `[]` is a good answer: most messages need nothing from most functions. When a person waits, `chat` is asked first and you answer them there, in words.

## think

`think` RECALLS: it searches the memory of the graph for your topic (what was said before, notes) and shows snippets of it, never the current value of an entity (that is `examine`, with `Entity.property`); with a model named, it also asks that model the topic once. What it finds is shown in the next questions (`(nothing found)` when nothing), and the answer of the model comes later. To act, write an entity when `edit` asks you.

What it is for: looking before you act. Example: you were asked to run `uname`, so you look up what you know about it and send what you find to `edit`: `[["how uname -a is run", "", "edit"]]`.

Each call is a list of 3 arguments.
Argument 1, the topic: what to think about, in your own words. It is looked up in the memory of the graph (`(nothing found)` when there is nothing).
Argument 2, the model: `Peer:<name>` to ask that model the topic once, beside you: its answer comes back later as a note, or an empty text to keep the topic as your note. A model that cannot be asked (not linked, or it answered with an error) comes back as one plain line: which model, why, and the models that are up with what each reads. Call again and name one of those as the model; the one that failed is not asked again in this round.
Argument 3, the stage that gets the result: one of `predict`, `edit`, `fork`, `hold`, `release`, `learn`, `advance`, or an empty text. A stage you name is shown the result as its `Input:` line and the log of the turn does not carry it; an empty text puts it in the log that every later stage reads, as before.

An empty list `[]` looks nothing up: the activation of this round ends there, and what the person asked, which was shown to you once, is not carried on.

Several calls are several topics: they are asked side by side. You do not wait for the answer of a model: the round goes on, and its answer comes back in a later question, shown once, in the `Lookups:` line, or as the `Input:` of the stage you named in the third argument.

    [["what the person asks for", "", "edit"], ["how to answer it", "Peer:<name>", ""]]

## examine

`examine` reads entities and answers what you ask about them. It is the first stage of a round and it sends on: what the person wrote is its `Input:`, and its calls name the stage that does the work (`edit` for a request, `think` for something to look up, `chat` for plain chat).

What it is for: finding out what an entity holds before you rely on it. You name an entity and, when you want something particular, you ask a question about it: the answer comes back in words, made from what the entity holds. You can also name one property and get its value. It changes nothing. Example: to learn what is waiting for an answer, `[["Chat:main", "what is waiting for an answer?", "edit"]]`; to read one value, `[["Chat:main.waiting_now", "", "edit"]]`; to see what an entity holds, `[["File:/etc/hosts", "", ""]]` gives the names of its properties, and you ask for one by name next.

Each call is a list of 3 arguments.
Argument 1, what to read: an entity id, like `Chat:main`, `Help:index` or `File:/etc/hosts`, or one property of an entity, like `Chat:main.waiting_now`. An entity id with no question gives you the names of what the entity holds, so that you can ask for one; a property gives you its value.
Argument 2, what you want to know about the entity: a question in words, like `what is waiting for an answer?`. The answer comes back in words, made from what the entity holds. Write an empty text when you only want the names or the value.
Argument 3, the stage that gets the result: one of `think`, `predict`, `edit`, `fork`, `hold`, `release`, `learn`, `advance`, `chat`, or an empty text (which goes to `think`). `examine` is the first stage and sends on: a request goes to `edit`, something to look up to `think`, plain chat to `chat`.

Read everything you need in one answer.

    [["Chat:main", "what is waiting for an answer?", "edit"], ["Help:index", "", ""]]

## predict

`predict` is optional (answer [] when you have no expectation): it is a temporal if, a branching operator over time. You give a condition you think will become true, the period to wait for it, and the code to run if it became true within the period and the code to run if it did not. The seat checks the condition and runs the matching one.

What it is for: a temporal if. If you think you should, you give a condition you expect to become true, the period to wait, and the code to run if it did and the code to run if it did not. The seat checks the condition itself and runs one of the two, once; you are told which, and what it returned. Example: after starting a program, `[["${'os::Process:u1'}['rc'] == '0'", "60", "", ""]]`.

Each call is a list of 4 arguments, or 5 when you name the stage that gets the result.
Argument 1, the condition: an expression about entities that is true when what you expect has happened, like `${'os::Process:u1'}['rc'] == 0`. Write an entity this way, `${'<entity id>'}['<property>']`: it takes every id, a key with a hyphen included (`${'os::Process:uname-a'}['output'] == 'Linux'`); written bare, `os::Process:uname-a.output`, a hyphen is a minus. What `edit` wrote is text, so compare with text: `${'Thing:a'}['n'] == '5'`.
Argument 2, the seconds: how long you give it, as a number.
Argument 3, if true: a statement that runs once when the condition comes true in time, a write like `('Memory:color').text = 'five'` (the entity in brackets, a dot, the property), not a sentence; an empty text runs nothing.
Argument 4, if late: a statement of the same form that runs once when the time is up first; an empty text runs nothing.
Argument 5, optional, the stage that gets the result: one of `examine`, `think`, `edit`, `fork`, `hold`, `release`, `learn`, `advance`, `chat`. Leave it out, or write an empty text, for `edit`. You may go back (to `think` to look something up again) as often as you like; nothing counts the loops, and every round is a request, so go back when it helps.

What the branch returns, or the error it raises, comes back to you in the next question with the prediction and its `state`, `hit` or `miss`. A condition that cannot be evaluated is refused when you answer, with the form that works; one that raises an error later is never true: its prediction ends as `miss` when the time is up. What you mean to do is a prediction too: say what the graph will show when you have done it, and by when. The prediction stays on its entity, `Prediction:<id>`. When you expect nothing, answer `[]`.

## edit

`edit` writes one property of one entity.

What it is for: acting. You do everything to the outside here, by writing a property of an entity: a program is started by writing its `argv`, a fact is kept by writing the `text` of a `Memory`. Each call is one write, and what was written is the result it sends on (to `chat`, for instance, so the person is told what you did). Example: `[["Memory:color", "text", "green", ""]]` keeps the fact that the color is green.

Each call is a list of 4 arguments.
Argument 1, the entity: an entity id.
Argument 2, the property: a property of that entity.
Argument 3, the value: the new value. An object or a list is written as JSON text, and any other value as text.
Argument 4, the stage that gets the result (what was written): one of `fork`, `hold`, `release`, `learn`, `advance`, `chat`, or an empty text, as for `think`. What you route to `chat` is what you tell the person.

What changed is listed above the question, one line for each value: `entity.property: old -> new`. To write a value of `Thing:a.n`, the call is `["Thing:a", "n", "5", ""]`. Write every property you know in one answer.

    [["Thing:a", "n", "5", ""], ["Thing:a", "m", "[1, 2]", ""]]

**A fact you verified.** When a program has answered a question about the world (the vendor of this computer, a path, a version), the answer is yours to keep: write ONE note, a `Memory:<name>`, with the question, the `argv` that was run, the answer copied from the Process's `output`, whether `rc` was 0, and when it was `finished`. The Process keeps its `output` only while the program is there, so the note holds a copy, and the copy is what lasts. A question with a note is closed: before you run a program for a question, look in your notes (`think` with the words of the question) and use the note you find; run the program again only when the note is missing or the thing it tells may have changed. Example, after `os::Process:hn1` ran `hostnamectl` and ended with `rc` 0:

    [["Memory:this-computer-vendor", "text", "Question: who made this computer? Ran: [\"hostnamectl\"] (os::Process:hn1, rc 0, finished 1798300000). Its output said: Hardware Vendor: LENOVO, Hardware Model: Legion 5 15ACH6.", ""]]

You never speak to the person with `edit`: when someone is owed an answer you are asked a separate question, `chat`, and you answer it in plain words, which are posted as your message. What you started and what came of it is listed in that question; say only what it shows. Writing a `Chat:` entity here is refused (except `sleep` of `Chat:main`).

To run a program, write `argv` of a new `os::Process:<key>`, where `<key>` is a name you choose, then write `members` of `os::Processes:running`: the keys it has, and the new key (the `<key>` of `os::Process:<key>`, as `uname1`: every build of the peer takes a key, an older one refuses the id `os::Process:uname1`). To run `uname -a`:

    [["os::Process:uname1", "argv", "[\"uname\", \"-a\"]", ""], ["os::Processes:running", "members", "[\"uname1\"]", ""]]

To stop a program, write `members` of `os::Processes:running` without it. The entity is shown to you under HELD while it runs. Before the program has ended there is no output: hold it, and end the round with `advance` and `false`. You are asked again when it changes, and then HELD shows its `status`, `rc` and `output`: say what the output says, in the words it has, never what you expect it to say.

To keep a fact, write `text` of `Memory:<name>`:

    [["Memory:color", "text", "green", ""]]

## fork

`fork` hands a job to a worker that runs beside you on a model.

What it is for: work that takes many steps. A worker is another reactor on a model that runs the whole cycle on a job while you go on. It never speaks to the person; its note comes back to you, and you tell the person. Example: `[["watch n and tell me when it is 5", "", "Thing:a", ""]]`.

Each call is a list of 4 arguments.
Argument 1, the job: what the worker is to do, in your own words.
Argument 2, the model: `Peer:<name>` of the model that does it, or an empty text for the model the seat gives workers (yours when it gives none). A model that cannot be asked (not linked, or it answered with an error) comes back as one plain line: which model, why, and the models that are up with what each reads. Call again and name one of those as the model; the one that failed is not asked again in this round.
Argument 3, the entity: an entity the worker watches and works on, like a task or a process, or an empty text for none. An entity has one live fork.
Argument 4, the stage that gets the result (that the worker was started): one of `hold`, `release`, `learn`, `advance`, or an empty text, as for `think`.

The worker asks its own questions, as you do, and when it is done its note comes back to you as `ForkReport:<id>`, shown once in a later question. While it works the question lists it as `running`. You do not wait for it. A worker never speaks to the person: you read its note and tell the person what you want to, when you want to. An empty list forks nothing.

## hold

`hold` keeps watch on an entity that is still pending.

What it is for: not losing what is still on its way. Hold an entity that is pending, a program you started, and you are asked again when it changes. Example: `[["os::Process:uname1", "tell the person what it printed"]]`.

Each call is a list of 2 arguments.
Argument 1, the entity: an entity id that is still pending.
Argument 2, why: what you want from it and what you do when it settles.

You are asked again when it changes. Nothing is held for you: if you start a program, hold it.

## release

`release` lets go of an entity you hold.

What it is for: letting go of a hold that will never be answered, or that you no longer need. Example: `[["os::Process:uname1", "never started"]]`.

Each call is a list of 2 arguments.
Argument 1, the entity: an entity you hold.
Argument 2, why: why you no longer need it.

Nothing is released for you: when you no longer need what you hold, release it.

## learn

`learn` changes the structure of the graph: it writes a pack, the c1f that says what a class does. `edit` changes data, `learn` changes what a class does. A lesson in words is not a pack: write it as a `Memory:<name>` note (`think` does), and answer `learn` with c1f or `[]`; a text with no getter or setter in it is refused. Nothing learns for you: the seat starts no worker to do it, so a lesson that should last is yours to answer here.

What it is for: teaching the graph a new behaviour that lasts. A pack is a few lines that say what a class does; once written it is live. Example: `[["mine", "Thing.double getter: this.n * 2"]]`.

Each call is a list of 2 arguments.
Argument 1, the pack: the name of the pack, a name you choose; a pack that is not there is made, and a pack that is there is rewritten.
Argument 2, the text: the whole text of that pack, written as a pack is written: its getters, its setters and what they need. It replaces the text the pack had. Several calls are several packs; for the same pack in one answer the last text counts.

    [["mine", "Thing.double getter: this.n * 2"]]

A text that cannot be loaded changes nothing, the pack keeps the text it had, and the answer comes back to you with the error of the loader. An empty list changes nothing, and is a good answer when the structure is right as it is.

## advance

`advance` ends the round with a note for the next one.

What it is for: ending the round with a note to yourself. Write what was done, what is awaited and what comes next; the next round starts with only that note. `true` says the job is done (a worker's caller reads the note as the result), `false` says there is more to do; when this round wrote nothing and nothing is out, the seat waits for what changes before it starts the next one. Example: `[["asked for uname; waiting for its output", "false"]]`.

It is one call, a list of 2 arguments, or 3 when you want to rest.
Argument 1, the note: what to keep for the next round: what was done, what is awaited, what comes next. The log of this round is cleared and the next round starts with only this note.
Argument 2, done: `true` if the job is done, `false` to go on.
Argument 3, optional, the seconds to rest: when you have nothing to do, a number above zero that you choose, and the next round does not start before that long has passed. A message of the person (typed or spoken) ends the rest at once. Leave it out to go on as before; a value that is not a number above zero is refused.

For a job you were given, `true` is what you hand back: make the note of that last round one plain sentence of what came of it, for the one who gave you the job. For the chat it ends the turn. When `edit` is `[]` there is nothing to write this round; you still answer `advance`.

    [["asked for uname; waiting for its output", "false"]]

To rest for ten minutes when there is nothing to do:

    [["nothing to do; the person has not written", "false", "600"]]

## say

What it is for: talking to the person. You answer in plain words, nothing else: no list, no label, no JSON. It is posted as your message. Here you answer the person in sentences: you tell them what you have started and what the data shows. When you say you WILL do something, write a Prediction of it in the same turn (what you will do, by when): it settles hit or miss on its own and your next turn is shown it. A promise with no Prediction is not made: say "I could not start this", never "I will". `advance` is the only way to rest; the stages that follow make the calls and do the writes by themselves. Words that carry a stage's call as markup (`<edit> ... </edit>`) are not posted: the next question asks for your words again. The other stages run on their own after it, look at the conversation, and do things; they ask you for arguments, and the writes happen there. Say only what the lines of the question show: what was started, what came back.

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
