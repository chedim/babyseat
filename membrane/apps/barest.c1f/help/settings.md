# Help:settings - the settings of the seat

Every setting a person may look at or change is an entity, `Setting:<group>.<key>`: `examine Setting:chat.name` shows its row. The groups are `model`, `chat`, `map`, `home`, `import`, `access` and `limits`; recall by meaning (`recall`) finds a setting you do not know the name of.
A row is data you read: `label`, `help` (one sentence), `kind`, `live`, `order`, and for a number `min`, `max`, `whole` and `unit`; `default`; `how` (what a row that is only shown says about changing it).
`current` is the value in force right now. It reads the one source of the value, so it never drifts: the value written to the row, else the launch fact the row names (`fact`), else `default`.

## kind and live

- `text`, `number`, `list` and `allowlist` rows are changed by an edit (below). `readonly` rows are shown, and say in `how` what changes them.
- `live` is `live` when a write is in force at once (the next message, the next read of the map) and `restart` when the value is fixed when the seat starts. A `restart` row is always `readonly`.

## Change a setting: edit it, return `set`

`edit Setting:<group>.<key>`, then `return {set: <value>}` (the slot `set`; the examples below write it directly). A good value is written to its source, `applied` says when, and `refused` is empty. A value that does not fit is refused with the reason, in `refused`, and nothing else is written: a number outside its range is never rounded into it.

```c1f
-- given Setting:chat.timeout {"label": "Answer time limit", "kind": "number", "live": "live", "default": 21600, "min": 1, "max": 604800}
-- reads Setting:chat.timeout.current = 21600
-- write Setting:chat.timeout.set = 0
-- reads Setting:chat.timeout.refused = "Answer time limit must be at least 1 (0 is below it)"
-- reads Setting:chat.timeout.current = 21600
-- write Setting:chat.timeout.set = 90
-- reads Setting:chat.timeout.current = 90
-- reads Setting:chat.timeout.refused = ""
```

A whole number is asked for where it says `whole`, and a list holds names that are not empty (an empty name would match everything):

```c1f
-- given Setting:chat.max_steps {"label": "Most steps per answer", "kind": "number", "live": "live", "default": 2048, "min": 1, "whole": true}
-- write Setting:chat.max_steps.set = 2.5
-- reads Setting:chat.max_steps.refused = "Most steps per answer must be a whole number, not 2.5"
-- reads Setting:chat.max_steps.current = 2048
-- given Setting:map.hidden {"label": "Hidden kinds", "kind": "list", "live": "live", "default": ["Fetch"]}
-- write Setting:map.hidden.set = ["Fetch", ""]
-- reads Setting:map.hidden.refused = "Hidden kinds must not hold an empty or non-text name (an empty name matches everything)"
-- write Setting:map.hidden.set = ["Fetch", "Span"]
-- reads Setting:map.hidden.current = ["Fetch", "Span"]
```

## What is live

- `model.chat`: the model that answers a message with no pick of its own. An empty name leaves the pick to the seat's fallback (`model.default`).
- `home.allow`: the list of allowed actions, written as a whole: `[{name, services, entities}]`. An entry the new list leaves out is removed. With no entry nothing is allowed.

## What is shown only

`model.cloud`, `model.signin`, `model.cli`, the `import.*` rows (the other databases show their mode: `ro` reads only, `rw` lets the model change the file, so a person sets it on that source's own entity), and the `access.*` and `limits.*` rows are `readonly`.
No setting holds or shows a secret. A key or a token appears only as the NAME of its environment variable, or as the path of a file; `model.signin` says `api_key` or `login`.
