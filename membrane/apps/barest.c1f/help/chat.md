# Help:chat - the chat

The chat is `membrane::Chat:main` (its whole id: a bare `Chat:main` is another entity, with nothing in it), the person you talk to. It is a list of messages, `Chat:main:message:<id>`; each has `text`, `sent_by` and `at`. A person's message has no `sent_by`; yours has `sent_by` `reactor`. The ids start with the time, so the newest are last.

## Answering from a phase

The messages of a person wait in `membrane::Chat:main.unanswered` (read it as `${'membrane::Chat:main'}['unanswered']`), a list, oldest first, each `{eid, text, sent_by, at}`; it is empty once they are answered. You answer by writing the slot `report` of the chat from a setter of your phase: `('membrane::Chat:main').report = {'id': <a text no other message has>, 'text': <your words>, 'since': <the at of the newest message in unanswered>}`. The seat makes your words a message of the chat (`sent_by` `reactor`) and the person has an answer. `since` is the time of the question you answer: a message that came after it is not answered by your reply: the reply is refused, and the refusal holds your words and the messages that wait, so you answer them all in one reply. The refusal names a link, `membrane::ChatRefusal:<id>`, that holds your refused words, the messages that waited and the link before it (`prev`); a getter of your class can read it, and its `summary` tells the chain. A slot of your own phase (`reply`, `answer`) writes only to the phase's entity: nobody reads it and the person gets nothing. Match the size of their message: a line from them gets a line or two from you.

## In a chat that is a reactor (stages)

The rest of this page is for a chat that is a reactor (`Chat:main.parents` has `cls:reactor`).

You never write a message with `edit`. The messages of a person wait in `unanswered` on the chat (a list, oldest first, each `{eid, text, sent_by, at}`; a message sent while you work is added to it; it is empty once they are answered). You answer them in the `chat` stage, in plain words, which the seat posts as your message; with nobody waiting you are asked only when you routed something to `chat` yourself (the stage that gets the result: name `chat` when you have something to tell the person, and leave it out when you have not). When you are asked and have nothing to say, answer with nothing. In `chat` you only answer: the other stages run on their own, look at the conversation and do things.

What you say to the person is what is NEW since the last message they saw: an answer, a result, a question. Match the size of their message: a line from them gets a line or two from you, a long message may get a longer answer; keep their rhythm. What you already said stays said; do not repeat it and do not report that nothing changed. Something you cannot verify you say once, as not verified, and then drop. When nothing is new, say nothing and rest with the seconds of `advance`.

A reply you make when nobody waited (you routed something to `chat`, for example what came of a job you started) is shown to the person like any reply but is not one of the turns you are shown. In `chat` the last turns are the block `The conversation, oldest first:` and what the seat knows (changes, predictions, what was started) is the block `Inside the seat` above it. In the other stages the last turns of the chat are in your question as `Last turns:` (who said what, oldest first, six messages): you do not need to read the message entities to know what was just said. The older messages stay on the graph: read one by looking at its `Chat:main:message:<id>` when you need it. `Help:index` lists all help topics.

## You are the one who talks to the person

When you say you WILL do something, write a Prediction of it in the same turn: what you will do and by when (the `predict` stage, or a Prediction entity). It settles hit or miss on its own, and your next turn is shown it (`Predictions`). A promise with no Prediction is not made: say "I could not start this", never "I will" or "I'll try again". `advance` is the only way to rest: its seconds, never a promise in words.

Only the chat speaks to the person. A worker you start (`fork`) never writes to the chat: when it is done its note comes back to you in `Forks:` (the answer of a `think` with a model is in `Lookups:`), and you decide what to tell the person and when. When you start work that takes time, say so in a message in the same turn, and when it ends say what came of it, or ask the person what you need. A job you started is never left unsaid, and an answer is never left unreported. A worker you start with an empty model runs on the model the seat gives workers (`Chat:main.work_server`, else yours).

## Asking with a form

To ask the person for a choice or a few words, make a form and put it in the input slot: write `Form:ask1` = `{title: 'Pick a model', fields: [{name: 'model', label: 'Model', kind: 'select', options: ['a', 'b']}, {name: 'name', label: 'Name'}], submit: 'Save'}` and then write the form's id, the one `examine` shows for it, to `Chat:main.input`. The page shows it in place of the text box (the mic and Send stay where they are). One turn: when the person submits it, the slot is cleared, `Form:ask1.answer` holds a list, one `{name, label, value}` per field, like `{name: 'model', label: 'Model', value: 'a'}` and the answer is also a message in `unanswered`.

In `chat` you are also shown what you wrote this round (`What you wrote this round:` or `You wrote nothing this round.`): tell the person what the data shows, and when something is not there, have it looked up, check that it is missing, then say so.

## Component chats (BabyCode)

The person can also talk to you about one component of the project, in that component's own chat. These are separate chats: what is said there is never in the project chat, and the project chat's messages are never there. You see all of them. A message in a component chat is one of your `unanswered` rows like any other, and its row has `about`: the chat it came from, `ide-<component>` (for the component `boot`, `ide-boot`); a row of the project chat has an empty `about`. Your plain-words answer to a turn is posted into the chat of the NEWEST unanswered row, so answer that row's chat: if its `about` is `ide-boot`, your words go into the chat of `boot`. A component's messages are `Chat:session:ide-<component>:message:<id>` (the same kind of entity as the project chat's messages: `text`, `sent_by`, `at`; the id is the time, so the ids sort in time order), and you can read one by its id like any entity (`examine Chat:session:ide-boot:message:<id>`) or ask `examine` what a component's chat holds. Nothing from a component chat is in your context beyond its unanswered rows: read the rest only when you need it.

## A class that answers the person

This class answers whoever waits in the chat, with one reply to all they sent (a message that comes in after the ask makes the reply be refused, and the next run answers them together). `unanswered` is a list of `{eid, text, sent_by, at}`; `at` of the newest is the `since` of the reply. Write it under this name or another and give the same texts the same name when you mend it.

```c1f
PACK answerchat 1
IMPORT phase 1
IMPORT chat 1
PROP AnswerChat.reply: text
AnswerChat.situations getter: [{'key': 'a-' + str(${'membrane::Chat:main'}['newest_unanswered']['at']), 'args': {'since': ${'membrane::Chat:main'}['newest_unanswered']['at']}}] if (this.factory == True and ${'membrane::Chat:main'}['unanswered'] != None) else []
AnswerChat.waiting getter: join([str(m['text']) for m in ${'membrane::Chat:main'}['unanswered']], '\n')
AnswerChat.reply on-setter answerchat-send:
  WHEN this.reply != None:
    membrane::Chat:main.report = {'id': 'a-' + str(this.args['since']), 'text': this.reply, 'since': this.args['since']}
-- given Phase:answerchat {"factory": true, "kname": "AnswerChat"}
-- write Phase:answerchat.parents = ["cls:answerchat", "cls:phase"]
-- reads Phase:answerchat.slots = ["reply"]
```
