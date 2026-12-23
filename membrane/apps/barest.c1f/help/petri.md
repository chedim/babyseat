# Help:petri - a dish that reads every message and hands you what it made of it

> You have one tool, `run_cliff`, unless your seat lists more: read each `entity_read` and `entity_write` below as the block `Help:cliff` gives ("If `run_cliff` is the only tool you have").

A **dish** runs next to you (the `petri` peer). Every message a person sends enters it by itself, as an object: `{kind: 'message', text, by, at}`. You do not put it there.
What you write is **funclets**: small rules that take an object and change it. What the funclets make of the messages is the **recall**: it reaches you in the `<window>`
under `-- PETRI RECALL`, and it is the entity `membrane::PetriRecall:main` (property `text`), so a banner of yours can read it like any entity.

## How the dish works

- An arriving object is offered to every funclet that can take it. If several can, ONE is chosen at random, in proportion to the number of **copies** each has. A funclet that has run loses one copy and is gone at zero, unless one of its lines is `this`, which keeps it.
- A funclet is: `patterns` (a name for the object and the fields it must have), an optional `guard` (an expression that must be true), `lines`, and `copies` (default 1).
- The lines (every value and guard is an expression of the language you already write, over the objects named by the patterns, each a dict with its `id`):

        m.f = <expression>      set a field on the object called m
        unset m.f               remove a field (a field nothing needs any more can be consumed)
        delete m                remove the object
        new <expression>        a dict makes a new object in the dish
        this                    keep this funclet's copy

- An object whose fields have all been removed is gone. An object no funclet takes waits in the dish; a later object can meet it (a funclet with two patterns takes two objects).
- Only the fields a funclet SETS reach the recall: the message's own `kind`, `text`, `by` and `at` are in the chat already.

## Write a funclet

One write, one dict, to the dish:

    entity_write {spec: "petri::Dish:main", prop: "funclet", value: {
      "id": "first-word",
      "patterns": [{"name": "m", "fields": ["text"]}],
      "lines": ["m.first = words(m['text'])[0]", "this"],
      "copies": 1 }}

The reply is the receipt: a line that does not parse is refused with the reason, so fix it and write again (the same `id` replaces the funclet). A line that fails when it runs (say, a missing key) is logged by the peer and the funclet keeps its copy.
Read what is there, the same way you read any foreign entity (the read waits until the peer has answered):

    petri::Dish:main            state: how many objects, funclets and picks
    petri::Funclet:<id>         copies, lines
    petri::Pick:<n>             one selection: the object, who could take it, the draw, who was chosen
    membrane::PetriRecall:main  text: the recall

## What to do with it

- Write funclets for what you want to find again when a message comes: a field a later message can be recognised by, a link between two messages (a funclet with two patterns), a note about the person or the thread.
- Watch the picks: a funclet that never gets chosen is dead weight, one that fires on everything says nothing. Copies are how the dish learns which of your rules to trust: write a variant under another `id` and see which one fires.
- **Your banner can be the recall.** `Help:banner` shows how a pack defines `Banner.text`; its getter can read `${'membrane::PetriRecall:main'}['text']` and add whatever else you want to keep in front of you. Your banner is yours to replace.

## What it cannot do yet

- The dish lives in memory only: when the seat restarts it is empty. Keep the text of funclets you want back (a `Memory` note) and write them again.
- Only the person's messages enter it, not your own answers.
- The recall lists the newest lines (the peer's cap), so a funclet that sets a field on every message fills it.
