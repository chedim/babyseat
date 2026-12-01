# Help:script - answering by writing a script: examples

When a message is answered by a script (script mode), the reply is two blocks: `run` (statements, written like the body of a setter) and `read` (a block of locals whose LAST line is the value: the results). The seat runs `run` once and evaluates `read` again every time something it looked at changes, until it gives a value.
Below, a `run` block is a ```cliff-write block and a `read` block is a ```cliff block (the names the tests use: `help_1143` runs every one of them, so every example does what it says). The `-- ` lines are the test's directives; the model leaves them out.

### Nothing to look up

A message that needs no lookup runs nothing and says so.

```cliff
{'note': 'no lookup needed: answer from general knowledge'}
-- value {"note": "no lookup needed: answer from general knowledge"}
```

### Read what is stored

An entity is `${'Class:id'}['prop']` (quote the id). The id of an entity is its `.eid`. A name that does not exist reads as None.

```cliff
-- given Pin:one {"text": "buy milk"}
-- given Pin:two {"text": "call mum"}
ids = ['Pin:one', 'Pin:two']
{'pins': len(ids), 'first': ${ids[0]}['text']}
-- value {"pins": 2, "first": "buy milk"}
```

### Wait for what is not there yet

None means "not known yet": the value of `read` stays empty and it is evaluated again when the thing arrives. A value that does not exist stays None in the results: the reply says it is not there. Never put a guess in its place.

```cliff
-- given Note:a {}
None if ${'Note:a'}['text'] == None else {'holds': ${'Note:a'}['text']}
-- value null
```

### Write, then report what is there

A write changes or creates an entity, and only when the message asks for it. `read` then looks at what the write made.

```cliff-write
('Note:greet').text = 'hello'
-- reads Note:greet.text = "hello"
```

```cliff
-- given Note:greet {"text": "hello"}
None if ${'Note:greet'}['text'] == None else {'wrote': 'Note:greet', 'holds': ${'Note:greet'}['text']}
-- value {"wrote": "Note:greet", "holds": "hello"}
```

### One write per item

A loop is `FOR x IN [list]:` and the indented statements, once per item.

```cliff-write
FOR n IN ['a', 'b']:
  ('Note:' + n).text = 'x'
-- reads Note:a.text = "x"
-- reads Note:b.text = "x"
```

```cliff
-- given Note:a {"text": "x"}
-- given Note:b {"text": "x"}
None if ${'Note:a'}['text'] == None or ${'Note:b'}['text'] == None else {'wrote': ['Note:a', 'Note:b']}
-- value {"wrote": ["Note:a", "Note:b"]}
```

### Doing the work, and starting an agent

A script does not only look things up: `run` does what the message asks. A file is changed with an `Edit:` entity — set `path`, `old` and `new`, then `apply` (`Help:edit` shows each part) — and read with `read('/path')` in the results. A command runs with a `Command` entity: set `.cmd`, then `.run = {'id': ...}`; builds, tests, `git` and `gh` (commit and push too) are the script's to run.

For work too big for one turn, or that the script will not wait for, it starts an agent and carries on: write an `Agent` entity with `title`, `prompt`, `n`, `model` and `banner`, then set its `go`. The agent works in a message of its own, and sees the banner but none of the conversation, so the whole task goes in `prompt`.
