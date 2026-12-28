# Help:phase - writing a phase

A phase is a class that extends `Phase`. Its getters are what you see (IN), its setters are what you write (OUT), and every entity of the class is one run: one page, one answer. To call a phase, make an entity of its class; the constructor's `args` are the arguments and the getters read them (`this.args['k']`).

```c1f
PACK fixprice 1
IMPORT phase 1
PROP FixPrice.n: number
FixPrice.situations getter: [{'key': replace(x.eid, ':', '-'), 'args': {'target': x.eid}} for x in instances('Error') if 'price' in keys(x.failed or {})] if this.factory == True else []
FixPrice.count getter: ${this.args['target']}['n']
FixPrice.n on-setter fixprice-apply:
  WHEN this.n != None:
    (this.args['target']).n = this.n
-- given Phase:fixprice {"factory": true, "kname": "FixPrice"}
-- write Phase:fixprice.parents = ["cls:fixprice", "cls:phase"]
-- reads Phase:fixprice.slots = ["n"]
```

- `PROP <Class>.<slot>: <type>` names a slot and its type (`text`, `number`, `bool`, `object`, `list of <type>`); the setter on that property is what your answer does, and you answer by setting the slots.
- `situations` is read on the factory entity `Phase:<Class>` that the seat makes for the class you write; it lists `{key, args}` for each thing that needs a run, and each gets one entity `Phase:<Class>:<key>`.
- To hand a result on, a setter makes an entity of the next class: `('Next:' + k) = Next(args: {...})`, then `('Next:' + k).parents = ['cls:next', 'cls:phase']`.
- `done` is a getter of the class: `True` when the step worked, `Error('why')` when it did not.
- A phase shows a help page as one of its getters: `${'Help:os'}['text']`.

If the step cannot be done with the slots you have, answer `{"error": "<why>"}`: nothing is written, and your reason goes to the default watcher, who can rewrite the phase.
