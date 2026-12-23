# Help:sql - a SQLite file, read (and written) through a sql peer

A SQLite file is served by a sql peer (`graphlink-sql`, one file per peer, namespace `sql` by default; the fact `sql_db` names the file of the seat's own, `sql_mode` says `ro` or `rw`; a second file is a second peer in the `peers` fact, with its own namespace). The peer exposes each statement as an entity, `sql::Query:<name>`: creating it runs it, and its result is read from it. You hold the statement in a `SqlQuery:<name>` of this seat, which makes the peer's entity for you.

## The handle

`SqlQuery:<name>` has `sql` (ONE statement with `?` for each value) and `source` (the NAMESPACE of the peer whose file is asked; `sql` when left out). Write them once.

## Run it and read it

`SqlQuery:<name>.send = {id, args: [...], max_rows}` is ONE write: edit `SqlQuery:<name>` and return `{send: {id, args, max_rows}}`. It makes the peer's entity `<source>::Query:<name>:<n>` (n counts the sends; the one it replaces is removed) with `sql`, `params` (your `args`) and `max_rows`.
`args` are bound to the `?` and are never spliced into the statement text: a quote or a semicolon in a value is only a value. `max_rows` (a whole number, optional) stops reading after that many rows. Every send is a run: a new `id` is only a name for it.

When the run is over the receipt is `SqlQuery:<name>.run_result`: `{id, status, rc, rows, changes, ms, started, finished, head, truncated, prepared, reused}` (`prepared`, `reused`: how many statements the peer has parsed and run from its statement cache so far). `status` is `ok` (rc 0) or `error` (rc 1: SQLite's own words, or why the peer refused the run, are `head`).
`rows` is a list of dicts, one per row, keyed by column name; a BLOB reads as null. `changes` counts the rows an INSERT, UPDATE or DELETE touched (0 for a read), and `truncated` is true when `max_rows` cut the rows.
Examine the query to read it: `rows`, `changes`, `ok`, `rc`, `truncated`, `status` (`running` while the run is in flight). The peer's own props are on `<source>::Query:<name>:<n>` (`columns`, `rows`, `rows_affected`, `error`).

When a run failed, `rows`, `ok`, `rc` and `changes` read as Errors that say why. Fix the statement and send again.

```c1f
PACK synonyms 1
IMPORT sql 1
SqlQuery.synonyms getter: [r['s'] for r in ${this.run_result}['rows']] if this.run_result != None and not this.failed_run else None
```

The same sequence, as you do it: edit `SqlQuery:syn` and return `{sql: 'SELECT s FROM syn WHERE w = ?'}`, then edit it again and return `{send: {id: '1', args: ['big']}}`; then examine `SqlQuery:syn` to read `rows`. Another word is a new `id` with other `args`.

## Writing

The peer's mode decides: `rw` accepts INSERT, UPDATE and DELETE on an existing file and `changes` says how many rows moved; on a `ro` peer (the default, the file opened immutable: SQLite writes nothing and takes no lock, and the file must not change while the peer runs) the same INSERT comes back as `status: error` with SQLite's own words, and the file is untouched. The seat's own store is not a peer's file.

## Many rows

`max_rows` keeps a large answer small: `{id: '3', args: [], max_rows: 100}` reads at most 100 rows and `truncated` says when there were more. Without it, every row is read.
