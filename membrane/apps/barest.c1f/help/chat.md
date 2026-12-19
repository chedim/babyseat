# Help:chat - the chat

The chat is `Chat:main`. It is a list of messages, `Chat:main:message:<id>`; each has `text`, `sent_by` and `at`. A person's message has no `sent_by`; yours has `sent_by` `reactor`. The ids start with the time, so the newest are last.

You never write a message. A message from a person waits in `unanswered` on the chat (it holds `{eid, text, sent_by, at}`, and is empty once the message is answered). You answer it by finishing the chat with the return tool: the text you return is posted as your message. With nothing waiting, return an empty text: no message is posted.

The earlier messages stay on the graph: read them by editing `Chat:main:message:<id>` entities when you need what was said. `Help:index` lists all help topics.
