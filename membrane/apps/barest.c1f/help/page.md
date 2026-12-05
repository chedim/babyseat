# Help:page - what the page you are talking through loaded, and whether it works

The person sees the seat through a PAGE: a second copy of the field engine that runs in their browser and draws the screens. Nothing can ask it a question, so it TELLS: each time a page is loaded the seat gives it a name, `p` and eight hex digits (`p3fa91c0e`),
and the page writes what it is into the seat's field. Every open tab is its own page. Nothing is sent on a timer: a page that is working and quiet says nothing, and `seen` is the time the seat last heard from it.

- `entity_query` `kind:Vm` lists the pages (`Vm:<name>`, one row each). A restart forgets them: a tab that was open then tells again only when it is loaded again.
- `Vm:<name>` holds `caps` (what this page can do, written once), `seen` and `connected_at` (the seat's own time), `state` (`connected`, or `stale` when nothing was heard for the fact `link_stale_s` seconds: "not heard", not "gone"), `kind` (`page`).
- `Page:<name>` holds `report`, written again whenever one of its parts changes: `packs` (each pack the page runs and its size), `load_errors` (a pack that did not load: the page's own message, empty when all did), `view` (the screen in front), `hidden` (the tab is in the background), `width` (`narrow` or `wide`), `build` (the seat's build), `host_version` (the page's engine).
  Read the report with a `prop`: `run_cliff {code: "${'Page:<name>'}['report']"}`.

`caps` is the answer to "what can this page do?": `protocol`, `encodings`, `frames` (the ways it can talk: a write request over the door, a poll), `dom` (the tags and attributes a pack may draw with, and a hash of the list),
`provides` (the packs it runs, each as `{pack, major}`, with its `requires`: the packs it imports, and all they import in turn), `classes` (what its engine can evaluate), `limits`, `device` (`mobile` or `desktop`).
A pack may run on a page only if the page `provides` every pack in its `requires`; a pack that imports `dom` draws, so only a page can run it.

## Read and write the page's own entities

An entity whose id starts with another namespace belongs to that namespace: the page's own entities are spelled with the page's name (`<name>::Shell:main`).

READ one as any entity: `run_cliff {code: "${'<name>::Shell:main'}['view']"}` is the page's live value. The first read asks the page (the value is `pending` until it answers, a moment), and the next read has the value and follows the page: what a person does there
(a click) and what a pack in the page writes. A getter of a pack on that id does the same, and runs again when the page changes it. An entity the page lacks reads as `absent`.

LIST the page's entities as any class: `run_cliff {code: "instances('<name>::Nav')"}` is the page's own entities of that class (`<name>::Nav:chat`, ...), as the page lists them: pending until it answers, and again when an entity of the class is born or goes.
A QUERY is a list and reads of its members: `[x for x in instances('<name>::Nav') if ${x}['active'] == True]` is the view in front. Each entity a query reads is one thing the page is asked for (a link holds at most the fact `link_max_subs`).

WRITE one as any entity, wherever the write is made (a block of `run_cliff`, a setter, a script): `run_cliff {code: "('<name>::Shell:main').view = 'settings'"}` changes the screen in front. The write is not made on the seat, it goes to the page, which applies it as its own
(its own setters run). If the page refuses it, the reason is the text `Vm:<name>.refused`.

MAKE and DESTROY the same way: `run_cliff {code: "('<name>::Note:x') = Note(text: 'hi')"}` makes an entity in the page, `('<name>::Note:x') = None` destroys it, and if the page refuses it, its answer is the writer's refusal.
The NAMES of a page's entity are `run_cliff {code: "meta('<name>::Shell:main')"}`: its class, properties, getters and setters as the page's engine says them.

Nobody linked for that namespace (a page that is closed, a name that is not a page): a write is refused on the spot, as any refused write is, and says so. What the page tells the seat about itself is the seat's own entity (`Page:<name>`, `LogAsk:<name>`, `Vm:<name>`): written by the page, kept here.

## Example: is the page fine?

List the pages, then read the newest one. A page is fine when `state` is `connected` and `load_errors` is empty; the `view` says what the person is looking at.

```c1f
-- given Vm:p3fa91c0e {"seen": 100}
-- write Vm:p3fa91c0e.caps = {"protocol": 1}
-- reads Vm:p3fa91c0e.kind = "page"
-- write Page:p3fa91c0e.report = {"view": "settings", "hidden": false, "load_errors": {}}
-- reads Vm:p3fa91c0e.state = "connected"
```

## Any element, any method, any object of the page

A view pack in the page is held to no list of tags or attributes. A `DomNode` is any element (`tag: 'canvas'`, `'video'`, `'svg'`, `'math'`; an element under an `svg` is an SVG element), and every other property of it is the element's own: `style`, `innerHTML`, `className`, `width`, `src`, `onclick`, `data-x`.

A method is a write. `<DomNode>.call = {id, method, args}` runs the method on the element, and the receipt lands on `call_result` as `{id, ok, value | error, ms}`. `get = {id, path}` reads a property (a dotted path), `set = {id, prop, value}` assigns one, and `listen = ['pointerdown', 'keyup']` makes each event of those types a write on `event`.

An object a call returns is an entity, `{"$ref": "Js:h1"}`, and the same four writes work on it. The page's globals are entities too: `Js:window`, `Js:document`, `Js:Math`, `Js:JSON`. Plain data comes back by value, and an argument written as an entity is the object behind it.

```c1f
View.draw on-setter draw-view:
  WHEN this.draw == True:
    ('DomNode:demo:canvas').tag = 'canvas'
    ('DomNode:demo:canvas').width = 120
    ('DomNode:demo:canvas').call = {'id': 'ctx', 'method': 'getContext', 'args': ['2d']}
View.ctx getter: ${${'DomNode:demo:canvas'}['call_result']}['value']
View.paint on-setter paint-view:
  WHEN this.ctx != None:
    (this.ctx).set = {'id': 'f', 'prop': 'fillStyle', 'value': 'teal'}
    (this.ctx).call = {'id': 'r', 'method': 'fillRect', 'args': [0, 0, 60, 60]}
-- given View:demo {"draw": false}
-- reads View:demo.ctx = null
```
