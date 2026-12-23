# Help:c1f - the language of the field (cliffhanger, c1f)

> You work through eight tools: `edit`, `examine`, `recall`, `return`, `hold`, `release`, `think` and `fork` (the doctrine in your first message). `examine <id>` shows you an entity: its text, its getters and its stored values (for a `Help:<topic>` its page is the `text`); you return what you found. `edit <id>` opens a frame on it to change it, and the frame ends with `return {slot: value, ...}`: each slot is a property written on that entity. `recall(query)` asks the graph what it remembers (what the person told you before, your own notes); the answer is shown to you as `RECALL`. `hold` keeps an entity in front of you while a value of it is still pending. Nothing else is a tool: the rest of this page is the language the packs are written in.

A pack is a text of getters and setters over entities. A getter is a cached value that recomputes when what it read changes. A
setter runs when its property is written. Acting is writing. Every code block below is loaded and run by a test, so it is real.

The help is a set of entities, one per topic: examine `Help:<topic>` to read its `text`. `Help:index` is the short list of the topics and the table of which entity each thing on the machine is done through. `Help:start` is the first minutes (what to read on arrival, when to act and when to ask), `Help:c1f` (this page) is the language, `Help:packs` writing and loading a pack, `Help:semtext` a text read by its sentences, words and the things it mentions, `Help:sql` a second SQLite file read and written as entities, `Help:settings` the settings of the seat (what is shown, what is changed by one write), `Help:environment` the environment variables of the seat, `Help:page` the page the person talks through, `Help:edit` a change to a file by a hunk (apply, revert), `Help:peers` the programs and seats linked to this one (how they show up, how to read their nodes), `Help:os` the os peer and its `Process` entities (programs started by argv), `Help:lsp` the lsp peer (a language server's errors and outline for a file), `Help:files` files and folders as entities, `Help:chat` the chat and how it is answered. `Help:staged` how to answer when you are asked one small question at a time, one tool at a time.

## Getters

```c1f
-- given Box:a {"w": 2, "h": 5}
-- reads Box:a.area = 10
Box.area getter: this.w * this.h
```

`Box.area` is the property `area` of every entity of class `Box`; `this` is the entity. Arms choose by condition, the first
`WHEN` that holds wins, `ELSE:` is the default:

```c1f
-- given Box:a {"w": 2, "h": 5}
-- reads Box:a.size = "small"
-- write Box:a.w = 9
-- reads Box:a.size = "big"
Box.size getter:
  WHEN this.w * this.h > 20: 'big'
  ELSE: 'small'
```

A getter body is a BLOCK: one line `name = expr` makes a local (visible to the lines below it, in that block only, never stored; a local may not take the name of a property, a getter, a builtin or a loop variable, and the loader says which),
and the last line is the value:

```c1f
-- given Box:a {"w": 2, "h": 5}
-- reads Box:a.total = 11
Box.total getter:
  base = this.w * this.h
  tax = base / 10
  base + tax
```

## Defaults and nulls

A default is `or`: `x or d` is `d` when `x` is null, False, 0, empty text or an empty list. To default a null alone, test it with
`== None`:

```c1f
-- given Box:a {}
-- given Box:b {"note": "hi", "n": 0}
-- reads Box:a.label = "none yet"
-- reads Box:b.label = "hi"
-- reads Box:b.n_or_seven = 7
-- reads Box:b.n_or_seven_if_null = 0
Box.label getter: this.note or 'none yet'
Box.n_or_seven getter: this.n or 7
Box.n_or_seven_if_null getter: 7 if this.n == None else this.n
```

`??` is JavaScript; c1f reads it as an unexpected `?` and the pack is refused with `unexpected '?'`. The c1f spelling is `or`:

```c1f-error
-- error: unexpected '?'
Box.label getter: this.note ?? 'none yet'
```

A property that is missing reads as a null that carries its REASON; an operation on a null is that same null, so the reason travels
along the getters that pass it on (the engine's `Why` chain follows it back to where it began). `None('reason')` makes a null with a
reason of your own; `or` supplies the value that replaces it:

```c1f
-- given Box:a {}
-- reads Box:a.total = null
-- reads Box:a.safe = 1
-- reads Box:a.source = null
Box.total getter: this.price * 2
Box.safe getter: (this.total or 0) + 1
Box.source getter: None('no path named yet') if this.path == None else this.path
```

Casts check a type and give an Error (a failure, not a null) otherwise: `Int(x)`, `Float(x)`, `Num(x)`, `Text(x)`, `Bool(x)`, `List(x)`, `Dict(x)`. `x is Error` tests a failure, `x is Int` (or `Float Text Bool List Dict`) a value's kind, `x is Num` an Int or a Float (an Int is also a Num: `x is (Int, Num)` holds for an Int; `Num` is reserved like `Error`), `json(text)` of text that is not JSON is an Error (`j = json(t)`, then `j if j is not Error else {}`), `x is Task` an entity's class (a failed entity also carries the class `Error`, with its reasons in `failed`: `x is Error` is true for it); `or` never hides an Error ("Nulls and Errors" below).

## Operators and builtins

Arithmetic `+ - * /` (`+` joins text), comparison `== != < <= > >=`, `and or not`, `in` and `not in`, the conditional
`a if cond else b`, list comprehensions `[f(x) for x in xs if cond]`, index `xs[0]` and `d['k']`, list and dict literals.
Constants are `True False None`; `clock` is the time in epoch seconds.

```c1f
-- given N:a {"a": 7, "b": 2, "name": "  Ada Lovelace "}
-- reads N:a.sum = 9
-- reads N:a.quo = 3.5
-- reads N:a.big = true
-- reads N:a.both = true
-- reads N:a.member = true
-- reads N:a.said = "a is 7"
-- reads N:a.pick = "hi"
-- reads N:a.doubled = [4, 6]
-- reads N:a.second = 20
-- reads N:a.key = 3
-- reads N:a.first = "ada"
-- reads N:a.count = 2
-- reads N:a.largest = 7
N.sum getter: this.a + this.b
N.quo getter: this.a / this.b
N.big getter: this.a > this.b
N.both getter: this.a > 1 and not (this.b > 5)
N.member getter: this.a in [7, 8]
N.said getter: 'a is ' + str(this.a)
N.pick getter: 'hi' if this.a > 5 else 'lo'
N.doubled getter: [x * 2 for x in [1, 2, 3] if x > 1]
N.second getter: [10, 20][1]
N.key getter: {'k': 3}['k']
N.first getter: lower(words(strip(this.name))[0])
N.count getter: len(words(this.name))
N.largest getter: max([this.a, this.b])
```

Lists are vectors: `+ - * /` on a list work element by element and give floats, never repetition or joining. A one-element
list or a number stretches to the other operand's length, so `[1] * 5` is the vector `[5.0]` (NOT five ones) and
`[x + 1 for x in [1] * 5]` is `[6.0]`. Two lists of different lengths (neither of length 1) are an error. To join lists use
`concat`. There is no construct yet that builds a list of N copies.

```c1f
-- given V:a {"n": 5}
-- reads V:a.scaled = [5.0, 10.0]
-- reads V:a.stretched = [6.0]
-- reads V:a.summed = [4.0, 6.0]
-- reads V:a.joined = [1, 2, 3]
V.scaled getter: [1, 2] * this.n
V.stretched getter: [x + 1 for x in [1] * this.n]
V.summed getter: [1, 2] + [3, 4]
V.joined getter: concat([1, 2], [3])
```

A `Vector` keeps a list of numbers in compact form: write a list to `Vector:<id>.v` and a rule reads it back as a list of numbers (so `dot`, `norm`, `unit` and `distance` take it). The first
vector written fixes how many numbers every vector of the class has; another length is refused with a receipt. `near(list, 'Vector', k)` returns the k nearest `Vector`s by cosine, best first, as a
list of `{eid, score}` (ties by eid). The results are stable on one device (the same inputs give the same answer), not promised identical across devices.

```c1f
-- given Vector:a {"v": [1.0, 0.0, 0.0]}
-- given Vector:b {"v": [0.0, 1.0, 0.0]}
-- given Vector:c {"v": [0.9, 0.1, 0.0]}
-- given Probe:q {"want": [1.0, 0.0, 0.0]}
-- reads Probe:q.closest = ["Vector:a", "Vector:c"]
Probe.closest getter: pluck(near(this.want, 'Vector', 2), 'eid')
```

`vsum(vectors, weights)` adds up a list of vectors (each times its weight; the weights are optional). `fold(start, [step for x in xs])` carries a value across a list: `acc` is the start,
then each step's value (an `if` after the list may skip an item; it sees `acc` too):

```c1f
-- given V:a {"vs": [[1, 0], [0, 1]], "xs": [1, 2, 3]}
-- reads V:a.total = [2.0, 0.5]
-- reads V:a.sum = 6
-- reads V:a.spread = [1, 3]
V.total getter: vsum(this.vs, [2, 0.5])
V.sum getter: fold(0, [acc + x for x in this.xs])
V.spread getter: fold([], [concat(acc, [x]) for x in this.xs if len([k for k in acc if abs(k - x) <= 1]) == 0])
```

`keys(d)` is the keys of a dict as a list of text, in the order the dict holds them (`keys({'b': 1, 'a': 2})` is `['b', 'a']`). `dict(pairs)` makes a dict from `[key, value]` pairs, for keys that are computed (`dict([[w, len(w)] for w in ['a', 'bb']])`); a later pair of the same key wins. `split(text, separator)` is the list of the parts, the pair of `join`.

`meta(eid)` says what an entity is made of, as a dict of names and no value: `class`, `parents`, `properties` (what it holds; a getter's value is not one), `getters` and `setters` (`{prop, name}`: a write of `prop` runs it).

An entity whose id is data (a value you hold, not a name you write) is read with `${id}[name]` or `${id}.name`: the class and the property can both be data. On a list of ids it reads one property of every entity, in one step; `${ids}.name[at]` takes element `at[i]` of the i-th value:

```c1f
-- given Lamp:a {"watts": 40, "tags": ["x", "y"]}
-- given Lamp:b {"watts": 60, "tags": ["p", "q"]}
-- given P:q {"target": "Lamp:a", "prop": "watts", "ids": ["Lamp:a", "Lamp:b"], "at": [1, 0]}
-- reads P:q.one = 40
-- reads P:q.all = [40, 60]
-- reads P:q.picked = ["y", "p"]
-- reads P:q.names = ["tags", "watts"]
P.one getter: ${this.target}[this.prop]
P.all getter: ${this.ids}['watts']
P.picked getter: ${this.ids}.tags[this.at]
P.names getter: meta('Lamp:a')['properties']
```

An id with no `::` that no entity holds reads the entity of that name under the seat's own prefix: `Lamp:a` reads the same entity as `<prefix>::Lamp:a`. An entity that holds the bare id wins; an id with another namespace in front is never mapped; an id found nowhere is absent. A write names the id you give it.

A long list is cheaper in one builtin than in a comprehension (a builtin is one step, a comprehension pays per item): `vmean(ids)` is the mean of the unit vectors `v`
of a list of entities (an id with no vector is skipped), and `group_by(rows, key, ['col'])` also totals each named column per group:

```c1f
-- given Vector:a {"v": [3.0, 4.0]}
-- given Vector:b {"v": [0.0, 2.0]}
-- given P:q {"ids": ["Vector:a", "Vector:b", "Vector:none"], "rows": [{"k": "x", "n": 1}, {"k": "y", "n": 5}, {"k": "x", "n": 2}]}
-- reads P:q.dims = [2, 2, null]
-- reads P:q.mid = [0.30000001192092896, 0.8999999761581421]
-- reads P:q.tot = [3, 5]
P.dims getter: [${i}['dim'] for i in this.ids]
P.mid getter: vmean(this.ids)
P.tot getter: pluck(group_by(this.rows, 'k', ['n']), 'n')
```

Builtins: `len abs min max lower strip replace startswith lines words spans join head tail sort_by before after pluck distinct group_by concat fold json str num plain
unspeak dot norm distance unit vsum vmean near log fit clip ago epoch localtime prop props why instances referencing`, plus the readers `sql read listdir stat jsonl`. The operators `//`, `%`, `**`, `@`, `is` and `lambda` are
refused when the pack loads:

```c1f-error
-- error: is not an operator here
Box.rest getter: this.a % 2
```

## Entities, reads and loops

`instances('Box')` is every Box. Reading `b.w` or `${b}['w']` takes a property of an entity:

```c1f
-- given Box:a {"w": 1}
-- given Box:b {"w": 4}
-- given Tally:t {}
-- reads Tally:t.biggest = 4
-- reads Tally:t.count = 2
Tally.biggest getter: max([b.w for b in instances('Box')])
Tally.count getter: len(instances('Box'))
```

`x is Class` tests an entity's class (`b is Box`; `b is (Box, Fixture)` needs all of them): it follows the entity's classes, nearest first, so a test never needs the list itself:

```c1f
-- given Box:a {}
-- given Tally:t {}
-- reads Tally:t.is_box = true
Tally.is_box getter: Box:a is Box
```

An entity written without quotes is an entity: `Goal:board`, `app::Config:voice:in`. A quoted name works the same way:
`('Goal:' + slug).status = 'open'`. `[key]` after an entity literal appends a segment: `Book:copy[slug]` is `Book:copy:<slug>`.

## Setters

`Class.prop on-setter name:` runs when `prop` is written; `WHEN`, `ELSE WHEN`, `ELSE:` choose; `ALWAYS:` has no condition. A setter's
lines are writes (`target.prop = value`), locals, and `FOR x IN list:` loops over writes:

```c1f
-- given Lamp:a {}
-- write Lamp:a.power = "on"
-- reads Lamp:a.lit = true
-- write Lamp:a.power = "off"
-- reads Lamp:a.lit = false
Lamp.power on-setter light:
  WHEN this.power == 'on':
    this.lit = True
  ELSE:
    this.lit = False
```

A write can reach another entity, and a loop writes to several:

```c1f
-- given Hall:h {}
-- given Lamp:a {}
-- given Lamp:b {}
-- write Hall:h.mode = "night"
-- reads Lamp:a.dim = true
-- reads Lamp:b.dim = true
Hall.mode on-setter dim-lamps:
  WHEN this.mode == 'night':
    FOR l IN instances('Lamp'):
      l.dim = True
```

A constructor makes an entity: `Class(name: value)` on the right of a write whose left names the entity (the target is the
identity; the same target is the same entity, made once):

```c1f
-- given Shelf:s {}
-- write Shelf:s.add = "Dune"
-- reads Book:copy:dune.title = "Dune"
Book.label getter: this.title
Shelf.add on-setter add-book:
  ALWAYS:
    slug = lower(this.add)
    Book:copy[slug] = Book(title: this.add)
```

`Class.prop on-write name:` is the handler of writes to a property a getter computes: it runs when someone writes the property (not when the getter changes), sees the written value as `this.prop`, and the getter is computed again afterwards.

`Class.prop on-append name:` is the same for `+=` on such a property: `this.prop` is only what is added.

`Class.prop[name] on-write n:` handles a write of one key of a map property (`x.prop['k'] = value`): `name` is the key and `this.prop[name]` the value; None removes the key.

`target.prop += value` appends to what the property holds: text after a text, the items of a list after a list, a number added to a number; a property that holds nothing takes the value. `this.log += 'line'`, `this.seen += [x.eid]`. In a `FOR`, each pass appends.

`target.[expr] = value` writes the property whose NAME the expression gives. `this.retire = True` removes an entity; so does writing a plain None to it, the mirror of a birth: `Stop:3 = None` (a computed identity: `('Stop:' + this.n) = None`). Only a plain `None` destroys: a null that has a reason, an Error or any other value is refused with its reason and nothing is destroyed.

## Effects are writes

A driver is an entity class whose verb property is the effect; its receipt lands as `<verb>_result` on the same entity. A `Command` is a PORT to a program, not a record of one call: name it for its purpose (`Command:git`, `Command:backup`) and define it once, its `cmd` (an argument list, or a text that `sh -c` runs)
being the fixed part. Each call is a `run` write on the same port, with a new `id` and its `args`, and its receipt comes back on that port. Give a Command to each purpose, not to each call:

```c1f
IMPORT proc 1
Job.go on-setter start:
  ALWAYS:
    Command:build.cmd = ['ls', '-l']
    Command:build.run = {'id': 'b1', 'args': []}
Job.report getter: Command:build.output
```

`Command:<name>.run = {id, args}` runs the program (the `args` are added after `cmd`) and lands the receipt `run_result` (`id`, `status`, `rc`, `started`, `finished`, `ms`,
`stdout`, `stderr`, `stdout_bytes`, `stderr_bytes`), `run_rc` and the getters `output` (the whole stdout), `errors` (the whole stderr) and `status` (`running` while the run is in flight,
then `ok` or `error`). A `run` without a `cmd` is answered with `a command needs cmd`. The same `run` value written again runs it again, and its receipt is new by its `started`/`finished`
seconds. This runs for real here:

```c1f-run
-- write Command:hello.cmd = ["echo", "hi"]
-- write Command:hello.run = {"id": "h1", "args": ["there"]}
-- receipt Command:hello.run_result.stdout = "hi there\n"
-- write Command:hello.run = {"id": "h2", "args": ["again"]}
-- receipt Command:hello.run_result.stdout = "hi again\n"
```

A command has a TIME LIMIT, and you set it: `timeout_s` is your estimate, in seconds, of the longest the command may run (in the run value, or `Command:x.timeout_s = N` before the run). Without it the limit is
120 s (the boot fact `command_timeout_s`); a long job states a bigger number (`timeout_s: 3600`); 0 or less is refused. Past the limit the seat stops the command and everything it started (SIGTERM, then SIGKILL 2 s later),
frees its slot and answers `status: timeout`, `rc: 124`, `killed: true`, with the partial output. The result props of that run (`output`, `errors`, `ok`, `rc`) are then an Error WITH ITS REASON: `why(Command:x.output)` says
how to start it again with a bigger `timeout_s`, and the getters built on them carry the same Error; what was collected stays in `Command:x.partial_output`. This runs for real here (a 30 s `sleep` with a limit of 1 s):

```c1f-run
-- write Command:slow.run = {"id": "w1", "cmd": ["sleep", "30"], "timeout_s": 1}
-- receipt Command:slow.run_result.status = "timeout"
-- receipt Command:slow.run_result.killed = true
```

ONE write starts a command: the `cmd` rides in the run value (it is kept on the entity, so later runs may leave it out):

```c1f-run
-- write Command:solo.run = {"id": "s1", "cmd": ["echo", "one", "write"]}
-- receipt Command:solo.run_result.stdout = "one write\n"
```

### Channels: a port that stays open

A `Command` runs one program per `run`. A `Channel:<name>` starts a program ONCE and keeps it open, so what the program remembers (a shell's working directory and variables, an interpreter's state) lasts between calls. Use a Command for one call; use a Channel when later calls depend on earlier ones.
Four writes, each receipt landing on the same entity as `<verb>_result`:

- `open = {id, cmd?, cwd?}` starts the program (`cmd` is an argument list, or a text that `sh -c` runs; or set `Channel:<name>.cmd` first). Receipt `{id, status, rc, pid}`; it is refused when already open, with no `cmd`, or when the program does not start.
- `send = {id, text, until?, quiet_ms?, timeout_s?}` writes `text` and a newline (`raw: true` for no newline). The receipt holds what the program said since the last receipt (`stdout`, `stderr`, `matched`, `ms`). It returns when the output contains `until`, or when the program is quiet for `quiet_ms` (400), or after `timeout_s` (30; the channel stays open). A slow answer needs `until` or a bigger `quiet_ms`. If the program exits, `status` is `exited`.
- `read = {id, until?, quiet_ms?, timeout_s?}` collects what the program said on its own, without writing.
- `close = {id}` ends the program; the channel can be opened again.

```c1f-run
-- write Channel:shell.open = {"id": "o1", "cmd": "sh"}
-- write Channel:shell.send = {"id": "s1", "text": "cd /"}
-- write Channel:shell.send = {"id": "s2", "text": "pwd"}
-- receipt Channel:shell.send_result.stdout = "/\n"
-- write Channel:shell.close = {"id": "c1"}
```

Channels end when the seat restarts: open them again. At most 8 are open at once. There is no shell: a program is started through `os::Process:<key>` (`Help:os`); a `Channel` is a port a pack defines, and it runs the `cmd` it is given.

### Verbs: a shortcut you name

When a look or an action will happen twice, make it a verb: an entity of a class you define, named for what it does, that carries its own description. Then use it in one read or one write, in place of the several calls it stands for.

- A READ verb is a getter: the look happens when the entity is read (`read`, `stat`, `listdir`, a `match`), with no Command row and no agent.
- A DO verb is a setter in front of a port: one write sets a `Command` (or a `Channel`) going, and the receipt is read back from the same verb.
- A verb describes itself. Its `doc` is data on the entity, so you read the vocabulary by examining `Verb:<name>` and its `help`, in place of being briefed.

Keep a getter that reads a file or a program's output uncached: a `lazy cached` getter keeps its value until a cell it read changes, and a file or an output is not a cell.

```c1f
RESIDENT Verb
Verb.help getter: this.name + ': ' + this.doc
Verb.out getter: join([i.text for i in instances('Idea') if i.status == 'open'], '; ')
-- given Verb:open {"name": "open", "doc": "the ideas still open, in one read"}
-- given Idea:a {"text": "links make a question answerable", "status": "open"}
-- given Idea:b {"text": "a note is enough", "status": "settled"}
-- reads Verb:open.help = "open: the ideas still open, in one read"
-- reads Verb:open.out = "links make a question answerable"
```

A do verb names a port and hands it its call:

```c1f
IMPORT proc 1
Verb.say on-setter say-verb:
  WHEN this.say != None:
    ('Command:' + this.name).cmd = this.cmd
    ('Command:' + this.name).run = {'id': this.say, 'args': this.args or []}
Verb.out getter: ${'Command:' + this.name}['output']
```

`Store:<name>.run` follows the same shape: write, then read the receipt back. A file is not written so: it is the entity `fs::File:<path>` (`Help:files`).

## Fetch: an outbound http call

`Fetch:<name>.request` is ONE write whose value is a dict; `url` and `method` are keys of that dict, not properties of the entity. The keys: `id` (names the call; the receipt carries it back), `url` (`http://` or `https://`, required),
`method` (default `GET`), `headers` (a dict of text), `body` (text, or any value, sent as its JSON), `timeout_s` (default 60: connect and each read), `stream` (true: the body arrives as entities, below), `ca_pem` (PEM text of an extra trusted root, for a private CA), `bearer_env` (the NAME of an environment variable: its value is sent as `Authorization: Bearer <value>`, read by the driver, never stored, masked `***` if the server prints it back; an unset or empty variable is a refusal, rc 2), and with `stream`: `lines` (true: each chunk holds whole lines only) and `keep` (true: the receipt also carries the whole `body`).
The receipt is `Fetch:<name>.request_result`: `{id, status, rc, head, http_status, headers, body}`. `status` is `ok` when the server answered (any http status: read `http_status`), else `error` with `rc` 1 (the connection) or 2
(the request: not an http url, a bad `ca_pem`) and `head` saying what failed. `headers` come back with lowercase names. With `stream: true` the receipt has no `body`; the body arrives as entities `Chunk:<fetch eid>:<n>`, each `{fetch, id, n, data, done}`, the last one with `done: true` (and an `error` when the read failed).

```c1f-run
-- write Fetch:probe.request = {"id": "f1", "url": "not a url"}
-- receipt Fetch:probe.request_result.status = "error"
-- receipt Fetch:probe.request_result.rc = 2
```

## Cron: do something on a schedule

`Cron:<name>` is a schedule. Write `schedule` as five cron fields (`minute hour day-of-month month day-of-week`; lists `1,2`, ranges `1-5`, steps `*/5`, `*`; numbers only) or as `@every <n><unit>` with the unit `s`, `m`, `h` or `d` (`@every 30s`). The time is the seat's local time zone; cron fields are minute-granular, `@every 1s` is the smallest tick. When the time comes the entity's `fired` becomes `{id, at}` (`at` is the epoch second the schedule named): react with an ordinary setter on `Cron.fired`. `enabled = false` stops it, writing `schedule` or `enabled = true` starts it again from now. A schedule that does not parse is refused: `Cron:<name>.problem` says why and nothing fires. Read `next` (when it fires next, null while stopped), `last` and `dropped`. A fire the seat was too busy to handle on time is skipped and counted in `dropped`, never queued; after a restart the runs that were missed are skipped and the next one is armed.

```c1f
PACK nightly 1
IMPORT cron 1
Cron.fired on-setter nightly-note:
  ALWAYS:
    this.runs = (this.runs or 0) + 1
```

`SqlSource:<name>` and `SqlQuery:<name>.run` follow the same shape for a second SQLite file (`Help:sql`): write the source's `path`, the query's `source` and `sql`, then `run = {id, args}` and read `rows`.

## A pattern: `match`

A join over links is a `match`, written as in Cypher (GQL): nodes in parentheses, an edge as `-[:property]->` (the property holds the other entity, or a list of them) or `<-[:property]-` (the entities whose property holds this one).
The first node needs a class; `where`, `return`, `order by`, `skip` and `limit` follow, and the keywords may be written in capitals. One return item gives a list of its values, several give a list of dicts (a column is named
`as <name>`, or by the item itself, `a.name`). A `match` lists the entities that are LOADED, as `instances` does (an entity made a moment ago, or a link just written, may read as missing for one round), and is an expression like any other, so it can sit in a getter or inside a list.

In `where`: `==  !=  <  <=  >  >=  in  not in  and  or  not`, and for text `contains`, `starts with` and `ends with` (a regex, `=~`, is not built); `true`, `false` and `null` may be written as Cypher writes them.
In `return`: a name, `name.property`, or an aggregate: `count(x)`, `count(*)`, `count(distinct x)`, `sum(e)`, `avg(e)`, `min(e)`, `max(e)` and `collect(e)`. With an aggregate, the other items are the groups, as in Cypher; a match over no rows
gives one row of totals when there is no group (`count` 0, `collect` `[]`) and no row when there is one. `order by` takes an expression, or a returned column by its name or its text (`order by n desc`, `order by count(t) desc`); with an aggregate it names a returned column.
Not built: `optional match`, undirected edges, paths of any length, `=~`, `with`, `unwind`.

```cliff
-- given Task:a {"state": "open", "name": "write"}
-- given Task:b {"state": "done", "name": "test"}
-- given Task:c {"state": "open", "name": "ship"}
-- value [{"t.state": "open", "n": 2, "names": ["write", "ship"]}, {"t.state": "done", "n": 1, "names": ["test"]}]
match (t:Task) where t.name contains 'i' or t.name starts with 't' return t.state, count(t) as n, collect(t.name) as names order by n desc
```

```cliff
-- given Task:a {"name": "write", "n": 3, "state": "open", "after": ["Task:b"]}
-- given Task:b {"name": "test", "n": 2, "state": "done", "after": []}
-- given Task:c {"name": "ship", "n": 1, "state": "open", "after": ["Task:b"]}
-- value [{"a.name": "ship", "then": "test"}, {"a.name": "write", "then": "test"}]
match (a:Task)-[:after]->(b:Task) where b.state == 'done' return a.name, b.name as then order by a.n
```

Backwards, from `test` to what comes before it:

```cliff
-- given Task:a {"name": "write", "after": ["Task:b"]}
-- given Task:b {"name": "test", "after": []}
-- value ["write"]
match (b:Task)<-[:after]-(a) where b.name == 'test' return a.name
```

## What an entity is called: `eid`, `cls`

Every entity reads `eid` (its id: `Lamp:desk`) and `cls` (its class) next to its own properties; there is no `name` or `id` (those read null; `cls` is the first class of the entity's list, and `kind` is only a property like any other). Test a class with `x is Class`. A Pack whose text is empty or not written yet reads `removed`, a loaded one `loaded`:

```cliff
-- given Lamp:desk {}
-- given Pack:demo {}
-- value [["Pack:demo", "removed"], "Lamp:desk Lamp"]
concat([[p.eid, p.state] for p in instances('Pack') if startswith(p.eid, 'Pack:d')], [join([l.eid, l.cls], ' ') for l in instances('Lamp')])
```

## Nulls and Errors

A missing property is a null with the reason `absent: <entity>.<property>`; an operation on a null is that null; `None('reason')` makes one; `or` replaces it. `why(x)` reads the reason. A null inside a list or a dict keeps its reason (`why(rows[0])`).
Casts `Int Float Num Text Bool List Dict` check a type (`Int('a')` is an Error saying `not-a-type: int expected, got text`: a failure, not a null, see "Errors" below; so `Int(v) or 0` does not default, write `v if v is Int else 0`).

```c1f
-- given Box:a {"raw": "a"}
-- reads Box:a.n = 0
-- reads Box:a.why = null
-- reads Box:a.gone = "absent: Box:a.price"
-- reads Box:a.row_gone = "absent: Box:a.price"
Box.n getter: this.raw if this.raw is Int else 0
Box.gone getter: why(this.price)
Box.row getter: [this.raw, this.price]
Box.row_gone getter: why(this.row[1])
Box.why getter: None('waiting for a price') if this.price == None else this.price
```

### Errors: a failure is not a null

A null is "not set, absent, not applicable" (it keeps its reason). An ERROR is a failure: it carries its reason, and the reason says what to do. A failed cast, a getter
that raised, a block over its step budget, a command that timed out, an entity key that is null or empty text, and `Error('reason')` in a pack are Errors.
`x is Error` tests one, `why(x)` reads its text, and `x == None` is FALSE for it. An Error spreads: arithmetic, `x[i]`, `x.a`, comparisons, `not`, `and`, `or`, an `if` or
`WHEN` condition and every call over an Error give that same Error (the first one wins), a getter that reads an Error returns it unchanged, and a `WHEN` over an Error does
NOT fall through to the next arm. So `or` never hides one: `x or 0` over an Error is the Error; write `0 if x is Error else x`. `x is not Error`, `x is Int` (kinds `Int Float Num
Text Bool List Dict Error`; `Num` is an Int or a Float, so `x is (Int, Num)` holds for an Int, while `x is (Float, Text)` is a parse error: kinds that can never match together), `x is Task` (an entity of that class, by its `parents`, nearest first, ending at `Entity`) and `x is (Task, Place)` (all of them) read a value without
spreading it. Stored, a derived Error is a plain null (the old routes see null; the entity carries the class `Error` on top of its `parents` while any property fails, and the reason in its `failed` dict, `{property: reason}`: both stored, so a restart brings them back; the getter still recomputes under the overlay, and a success, a redefinition or a removed pack takes the entry out; `x is (Task, Error)` holds for a failed Task; a property of your own named `failed` would collide); `json(text)` of text that is not JSON is an Error (`j = json(t)` then `{} if j is Error else j`); a setter that writes an Error is
refused, so a failure is never stored as if it were a value. In a list or dict an Error is kept while one expression runs and is a plain null once stored.

```c1f
-- given Box:a {"raw": "a"}
-- reads Box:a.n = 0
-- reads Box:a.broke = true
-- reads Box:a.why = "not-a-type: int expected, got text"
-- reads Box:a.is_null = false
-- reads Box:a.after = true
-- reads Box:a.kind = "text"
Box.bad getter: Int(this.raw)
Box.n getter: 0 if this.bad is Error else this.bad
Box.broke getter: this.bad is Error
Box.why getter: why(this.bad)
Box.is_null getter: this.bad == None
Box.after getter: (this.bad + 1) is Error
Box.kind getter: 'text' if this.raw is Text else 'other'
```

`Error` is reserved: no class and no local may be called `Error` (the class is the root pack `entity`'s).

```c1f-error
-- error: reserved
Error.size getter: 1
```

What a value that says why usually means; each row is run here:

| an expression | its value | what it means |
|---|---|---|
| `None('nothing measured yet')` | the null with the reason `nothing measured yet` | a null that says why: nothing failed, the value is simply not there yet |
| `Lamp:desk.room` | the null with the reason `absent: Lamp:desk.room` | the entity is there and holds no `room` |
| `Lamp:nowhere.watts` | the null with the reason `absent: Lamp:nowhere does not exist` | no entity has that id |
| a getter that gave no value, `None` | `null` | a plain null, with no reason |
| `near(q, 'Vector', 3)` over no vectors | the null with the reason `empty: no vectors in class Vector` | nothing to search yet |
| a file-backed read (`Help:x.text`, `File:x.content`) the first time | the null with the reason `pending: read(<path>)` | the seat is reading the file; the value is there in a LATER round, so do not build on it yet: hold the entity, then answer from the value when it arrives |
| `Int('a')`, `Error('...')` | an Error with the reason | something FAILED; the reason says what to do |

```cliff
-- given Lamp:desk {"watts": 40}
-- null: absent: Lamp:desk.room
Lamp:desk.room
```

```cliff
-- null: absent: Lamp:nowhere does not exist
Lamp:nowhere.watts
```

```cliff
-- value null
None
```

```cliff
-- null: empty: no vectors in class Vector
near([1.0, 0.0], 'Vector', 3)
```

```cliff
-- null: pending: read(/a)
None('pending: read(/a)')
```

```cliff
-- error: the light needs a new bulb
Error('the light needs a new bulb')
```


## The step budget

Every evaluation (a getter or a setter) has 100,000 steps; no expression has a length cap, and time limits nothing: a slow getter returns its normal value, and the same getter on the same data gives the same result on any machine. `Stats:eval.top` has a `slow` count per getter (evaluations that took more than 10 ms of their own time). Each part of an expression it visits costs a step, and a comprehension pays for each item it walks; a native builtin (`len`, `sort_by`,
`group_by`, `props`, `near`, `vsum` ...) is ONE step however long its input. Past the budget the evaluation is an Error, `budget exceeded (100000 steps)`; the rest of the field keeps running, and a getter
over budget shows the Error until its inputs change. Three loops of 50 inside one another walk 125,000 items:

```cliff
-- error: budget exceeded
xs = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50]
len([len([len([c for c in xs if c > b]) for b in xs]) for a in xs])
```

A cheap getter hands the long walk to a builtin: `group_by(rows, key, ['col'])` in place of a total per key, `near` in place of a
cosine against every vector. Keep a loop off lists that grow without end (every message, every mention of a word: `mentioned_in`), or cut them first with `head` or `tail`.


## Builtins added late

Each is also described in its place above:

- `near(list, 'Vector', k)`: the k nearest `Vector`s by cosine, best first, as `{eid, score}`;
- `vsum(vectors, weights)`: the sum of a list of vectors, each times its weight (the weights are optional);
- `fold(start, [step for x in xs if keep])`: carries `acc` across a list;
- `log(x)`: the natural log of a positive number;
- `vmean(ids)`: the mean of the unit vectors `v` of a list of entities (an id with no vector is skipped);
- `group_by(rows, key, ['col'])`: the third argument totals each named column per group.

```c1f
-- given Vector:a {"v": [3.0, 4.0]}
-- given Vector:b {"v": [0.0, 2.0]}
-- given P:q {"ids": ["Vector:a", "Vector:b"], "rows": [{"k": "x", "n": 1}, {"k": "y", "n": 5}, {"k": "x", "n": 2}]}
-- reads P:q.nearest = ["Vector:b"]
-- reads P:q.added = [2.0, 0.5]
-- reads P:q.total = 6
-- reads P:q.ln = 0.0
-- reads P:q.dims = [2, 2]
-- reads P:q.mid = [0.30000001192092896, 0.8999999761581421]
-- reads P:q.per_key = [3, 5]
P.nearest getter: pluck(near([0.0, 1.0], 'Vector', 1), 'eid')
P.added getter: vsum([[1, 0], [0, 1]], [2, 0.5])
P.total getter: fold(0, [acc + x for x in [1, 2, 3]])
P.ln getter: log(1)
P.dims getter: [${i}['dim'] for i in this.ids]
P.mid getter: vmean(this.ids)
P.per_key getter: pluck(group_by(this.rows, 'k', ['n']), 'n')
```

## Retire: remove an entity

A write of `retire = True` removes the entity from the field and the store (any writer):

```c1f
-- given Box:a {}
-- given Box:b {}
-- write Box:a.done = true
-- reads Box:a.done = null
Box.size getter: 1
Box.done on-setter bye:
  WHEN this.done == True:
    this.retire = True
```

A plain `None` written to the entity itself removes it the same way (`Box:a = None`, see "Setters"). A pack is removed by a plain `None` too (`Help:packs`).

## If you know SQL, Vue or JavaScript

| you know | in c1f |
|---|---|
| SQL `COALESCE(a, b)`, JS `a ?? b` | `a or b` (a null only: `b if a == None else a`) |
| SQL `CASE WHEN c THEN x ELSE y END`, JS `c ? x : y` | `x if c else y`, or `WHEN c: x` / `ELSE: y` arms |
| SQL `SELECT ... FROM t WHERE c`, JS `arr.filter(...).map(...)` | `[f(r) for r in instances('T') if c]` |
| SQL view | a getter |
| SQL trigger | `Class.prop on-setter name:` |
| SQL `INSERT`, JS `new Thing(...)` | `Thing:id = Thing(a: 1)` |
| SQL `DELETE` | `this.retire = True`, or a plain `None` written to the entity |
| SQL `COUNT(*)`, JS `arr.length` | `len(...)` |
| Vue `computed` | a getter |
| Vue `watch` | an on-setter |
| Vue `ref` / `reactive` | a property of an entity |
| Vue `v-if`, `v-else` | `WHEN` / `ELSE` |
| Vue `v-for` | a comprehension (getter) or `FOR x IN xs:` (setter) |
| JS template literal | `'a ' + str(x)` |
| JS `const x = ...` | a local line `x = ...` |
| JS `try / catch` | a null with a reason; test it with `== None`, default it with `or` |
| JS `fetch(url)`, SQL `SELECT` over the network | write `Fetch:<name>.request = {...}`, read `request_result` |
| JS `x % y`, `x ** y`, `x // y` | not in c1f: refused when the pack loads |

## Your tools on the field

- Read an entity: `examine <id>`. An absent `File:<path>` or `Dir:<path>` is made when you examine it, and reads the real disk (`Help:files`).
- Change an entity, or write a property: `edit <id>`, then `return {slot: value, ...}`. A target that is absent but has an address (`Class:key`, no spaces) is made by the edit.
- Load or change a pack: `edit Pack:<name>`, then `return {text: "<the c1f text>"}` (`Help:packs`).
- Keep a fact: `edit Memory:<name>`, then `return {text: "..."}`.
- Find things: `recall(query)` finds by meaning. There is no list or query tool: to count or filter, put a getter with `instances('Class')` in a pack and examine the entity that holds it.
- A value that is still pending: `hold` the entity, then answer when it arrives.
- There is no shell: files are read as `File:<path>` and written as `fs::File:<path>`, folders are `Dir:<path>`, programs `os::Process:<key>` (`Help:index` has the table).

## Where things live

- Writing and loading a pack: `Help:packs`.
- What an entity holds: examine it. The topics: examine `Help:index`.
