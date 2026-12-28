# Help:c1f - the language of the field (cliffhanger, c1f)

> This page is the language the packs are written in (c1f). You use it in the `text` of a class you write: the getters and setters of a class that extends `Phase` (`Help:phase`). Every example here is run as a test, so what it shows is what the seat does.

A pack is a text of getters and setters over entities. A getter is a cached value that recomputes when what it read changes. A
setter runs when its property is written. Acting is writing. Every code block below is loaded and run by a test, so it is real.

The help is a set of entities, one per topic: examine `Help:<topic>.text` to read the page itself (`Help:<topic>` alone names what it holds). `Help:index` is the short list of the topics and the table of which entity each thing on the machine is done through. `Help:start` is the first minutes (what to read on arrival, when to act and when to ask), `Help:c1f` (this page) is the language, `Help:packs` writing and loading a pack, `Help:semtext` a text read by its sentences, words and the things it mentions, `Help:sql` a second SQLite file read and written as entities, `Help:settings` the settings of the seat (what is shown, what is changed by one write), `Help:environment` the environment variables of the seat, `Help:page` the page the person talks through, `Help:edit` a change to a file by a hunk (apply, revert), `Help:peers` the programs and seats linked to this one (how they show up, how to read their nodes), `Help:ha` the house through Home Assistant (calls, the allow-list, the catalog), `Help:os` the os peer and its `Process` entities (programs started by argv), `Help:lsp` the lsp peer (a language server's errors and outline for a file), `Help:files` files and folders as entities, `Help:chat` the chat and how it is answered. `Help:staged` how to answer when you are asked one small question at a time, one tool at a time, `Help:face` the seat's face and how one write makes it react, `Help:phase` writing a phase (a class whose getters are what you see and whose setters are what you write), `Help:voice` the people who speak through a microphone, strangers and introductions.

## Getters

```c1f
-- given Box:a {"w": 2, "h": 5}
-- reads Box:a.area = 10
PROP Box.w: number
PROP Box.h: number
Box.area getter: this.w * this.h
```

`Box.area` is the property `area` of every entity of class `Box`; `this` is the entity. Arms choose by condition, the first
`WHEN` that holds wins, `ELSE:` is the default:

```c1f
-- given Box:a {"w": 2, "h": 5}
-- reads Box:a.size = "small"
-- write Box:a.w = 9
-- reads Box:a.size = "big"
PROP Box.w: number
PROP Box.h: number
Box.size getter:
  WHEN this.w * this.h > 20: 'big'
  ELSE: 'small'
```

A getter body is a BLOCK: one line `name = expr` makes a local (visible to the lines below it, in that block only, never stored; a local may not take the name of a property, a getter, a builtin or a loop variable, and the loader says which),
and the last line is the value:

```c1f
-- given Box:a {"w": 2, "h": 5}
-- reads Box:a.total = 11
PROP Box.w: number
PROP Box.h: number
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
PROP Box.note: text
PROP Box.n: number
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
PROP N.a: number
PROP N.b: number
PROP N.name: text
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
PROP V.n: number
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
PROP Probe.want: list of number
Probe.closest getter: pluck(near(this.want, 'Vector', 2), 'eid')
```

`vsum(vectors, weights)` adds up a list of vectors (each times its weight; the weights are optional). `fold(start, [step for x in xs])` carries a value across a list: `acc` is the start,
then each step's value (an `if` after the list may skip an item; it sees `acc` too):

```c1f
-- given V:a {"vs": [[1, 0], [0, 1]], "xs": [1, 2, 3]}
-- reads V:a.total = [2.0, 0.5]
-- reads V:a.sum = 6
-- reads V:a.spread = [1, 3]
PROP V.vs: any
PROP V.xs: list of number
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
PROP Lamp.watts: number
PROP Lamp.tags: list of text
PROP P.target: text
PROP P.prop: text
PROP P.ids: list of text
PROP P.at: list of number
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
PROP P.ids: list of text
PROP P.rows: any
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
PROP Box.w: number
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
PROP Lamp.lit: bool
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

## Effects are edits of a peer's graph

Nothing in the seat runs a program, a file, a request, a query or a timer by itself: each is a peer's, and a peer exposes a graph that you edit. A program is `os::Process:<key>` attached to `os::Processes:running` (`Help:os`), a file is `fs::File:<path>` (`Help:files`), an outbound call is a `Fetch:<name>` handle of the http peer (below), a statement of a SQLite file is a `SqlQuery:<name>` handle of a sql peer (`Help:sql`), a timer is a `Cron:<name>` (below). Creating an entity creates it; attaching it to the collection the peer provides is what starts it; what happened is read as props of the same entity. A peer that is not connected refuses the write, and says so.

### Verbs: a shortcut you name

When a look or an action will happen twice, make it a verb: an entity of a class you define, named for what it does, that carries its own description. Then use it in one read or one write, in place of the several calls it stands for.

- A READ verb is a getter: the look happens when the entity is read (`read`, `stat`, `listdir`, a `match`), with no Command row and no agent.
- A DO verb is a setter in front of an entity of a peer: one write sets a `Fetch` handle going, and what came back is read from the same verb.
- A verb describes itself. Its `doc` is data on the entity, so you read the vocabulary by examining `Verb:<name>` and its `help`, in place of being briefed.

Keep a getter that reads a file or a program's output uncached: a `lazy cached` getter keeps its value until a cell it read changes, and a file or an output is not a cell.

```c1f
PROP Verb.name: text
PROP Verb.doc: text
PROP Idea.text: text
PROP Idea.status: text
RESIDENT Verb
Verb.help getter: this.name + ': ' + this.doc
Verb.out getter: join([i.text for i in instances('Idea') if i.status == 'open'], '; ')
-- given Verb:open {"name": "open", "doc": "the ideas still open, in one read"}
-- given Idea:a {"text": "links make a question answerable", "status": "open"}
-- given Idea:b {"text": "a note is enough", "status": "settled"}
-- reads Verb:open.help = "open: the ideas still open, in one read"
-- reads Verb:open.out = "links make a question answerable"
```

A do verb names a handle and hands it its call:

```c1f
IMPORT fetch 1
Verb.say on-setter say-verb:
  WHEN this.say != None:
    ('Fetch:' + this.name).send = {'id': this.say, 'url': this.url}
Verb.out getter: ${'Fetch:' + this.name}['request_result']
```

A file is not written so: it is the entity `fs::File:<path>` (`Help:files`).

## Fetch: an outbound http call

The http peer (namespace `http`) makes the request and shows the response on an entity: `http::Fetch:<name>`. It is made once, with its request props, so you do not write them one by one: a `Fetch:<name>` handle of this seat does it for you. `Fetch:<name>.send` is ONE write whose value is a dict; the keys are `id` (names the call; the receipt carries it back), `url` (`http://` or `https://`, required), `method` (default `GET`), `headers` (a dict of text), `body` (text, or any value, sent as its JSON), `timeout_s` (none when left out: the request waits as long as the server does), `ca_pem` (https: PEM text of extra trusted roots), `stream` (true: the pieces arrive as `chunks` on the peer's entity), `lines` (with `stream`: each chunk holds whole lines only), `keep` (with `stream`: `body` also holds the whole text) and `bearer_env` (the NAME of an environment variable: its value is sent as `Authorization: Bearer <value>`, read by the peer, never stored, masked `***` if the server prints it back).
Each send makes the peer's entity `http::Fetch:<name>:<n>` (n counts the sends of the handle; the one it replaces is removed) and, when that is over, the receipt `Fetch:<name>.request_result`: `{id, status, rc, head, http_status, headers, body}`. `status` is `ok` when the server answered (any http status: read `http_status`), else `error` with `rc` 1 and `head` saying what failed. `headers` come back with lowercase names. The peer's own props (`started`, `finished`, `chunks`, `ms`, `error`) are read on `http::Fetch:<name>:<n>`.

```c1f
PACK probe 1
IMPORT fetch 1
Fetch.probe_status getter: ${this.request_result}['status'] if this.request_result != None else None
```

## Cron: do something on a schedule

`Cron:<name>` is a schedule, kept by the cron peer (`cron::Cron:<name>`: the pack plans the next second and writes it as the peer's `at`; the peer fires it). Write `schedule` as five cron fields (`minute hour day-of-month month day-of-week`; lists `1,2`, ranges `1-5`, steps `*/5`, `*`; numbers only) or as `@every <n><unit>` with the unit `s`, `m`, `h` or `d` (`@every 30s`). The time is the seat's local time zone; cron fields are minute-granular, `@every 1s` is the smallest tick. When the time comes the entity's `fired` becomes `{id, at}` (`at` is the epoch second the schedule named): react with an ordinary setter on `Cron.fired`. `enabled = false` stops it, writing `schedule` or `enabled = true` starts it again from now. A schedule that does not parse is refused: `Cron:<name>.problem` says why and nothing fires. Read `next` (when it fires next, null while stopped), `last` and `dropped`. A fire the seat was too busy to handle on time is skipped and counted in `dropped`, never queued; after a restart the runs that were missed are skipped and the next one is armed.

```c1f
PACK nightly 1
IMPORT cron 1
Cron.fired on-setter nightly-note:
  ALWAYS:
    this.runs = (this.runs or 0) + 1
```

A second SQLite file is a sql peer's (`Help:sql`): a `SqlQuery:<name>` handle with its `sql`, then `send = {id, args}` and read `rows`.


## Future: one write that waits for its time

`Future:<id>` holds one write until a second comes and then runs it once. Write `offset` (a whole number and a unit `s`, `m`, `h` or `d`: `4s`, `10m`, `1h`), `after` (the anchor: an epoch second, or the id of another Future such as `Future:a`, whose time is the anchor) and `do` (the write: a dict `{entity, prop, value}`). The Future is armed for the anchor's time plus the offset: read `at` (that epoch second; a null with a reason while the anchor has no time yet) and `state` (`pending`, `done`, `failed`, `cancelled`) and `reason`. A pending Future follows its anchor when the anchor's time moves; one that has fired keeps its time. Anchors that lead back to the Future itself are refused: `problem` names the ring. Write `state = 'cancelled'` to cancel a pending Future: it stays as a record and never fires. The write may name an entity of any class. A write the engine refuses (a value of the wrong type for a declared property) makes the Future `failed`, and `reason` is the refusal. A Future whose time passed while the seat was down is `failed` with that reason and is not run late; the others are armed again at the start.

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
PROP Box.raw: text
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
PROP Box.raw: text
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
- `exp(x)`: the natural exponential (an Error when the result is too large for a number, from `exp(89)` up);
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
-- reads P:q.e = 1.0
-- reads P:q.dims = [2, 2]
-- reads P:q.mid = [0.30000001192092896, 0.8999999761581421]
-- reads P:q.per_key = [3, 5]
PROP P.ids: list of text
PROP P.rows: any
P.nearest getter: pluck(near([0.0, 1.0], 'Vector', 1), 'eid')
P.added getter: vsum([[1, 0], [0, 1]], [2, 0.5])
P.total getter: fold(0, [acc + x for x in [1, 2, 3]])
P.ln getter: log(1)
P.e getter: exp(0)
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
PROP Box.retire: bool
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
| JS `fetch(url)` over http | write `Fetch:<name>.send = {...}`, read `request_result` |
| JS `x % y`, `x ** y`, `x // y` | not in c1f: refused when the pack loads |

## Your tools on the field

- Read an entity: `examine <id>`. An absent `File:<path>` or `Dir:<path>` is made when you examine it, and reads the real disk (`Help:files`).
- Change an entity, or write a property: `edit <id>`, then `return {slot: value, ...}`. A target that is absent but has an address (`Class:key`, no spaces) is made by the edit.
- Load or change a pack: `edit Pack:<name>`, then `return {text: "<the c1f text>"}` (`Help:packs`).
- Keep a fact: `edit Memory:<name>`, then `return {text: "..."}`.
- Find things: `recall(query)` finds by meaning. There is no list or query tool: to count or filter, put a getter with `instances('Class')` in a pack and examine the entity that holds it.
- A value that is still pending: `hold` the entity, then answer when it arrives.
- Files are read as `File:<path>` and written as `fs::File:<path>`, folders are `Dir:<path>`, programs `os::Process:<key>` (`Help:index` has the table).

## Where things live

- Writing and loading a pack: `Help:packs`.
- What an entity holds: examine it. The topics: examine `Help:index`.
