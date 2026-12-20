# Help:edit - change a file by a hunk, and take it back

An `Edit:<name>` is one change to one file (it is the entity class `Edit`, not the `edit` tool that goes to an entity; to write a whole file use `File:<path>.write`, `Help:files`): the text to replace (`old`), the text that replaces it (`new`), and the file (`path`). You send only the hunk and read back only the
diff, never the whole file. Nothing touches the disk until you return `apply`, so a draft is also the dry run.

## The slots you return

You set them with `edit Edit:<name>` and `return {path: ..., old: ..., new: ...}`.

- `path`: the file (absolute, `~/...`, or relative to the seat's folder).
- `old`: the text to replace. It has to occur in the file exactly once; add a line or two of context until it does.
- `new`: the replacement. An empty text deletes the hunk.
- `base_mtime` (optional): the `mtime` of `info` as you read it. A file that has another mtime when you apply is refused, so an edit never lands on a file that changed under you.
- `apply = {id}`: make the change. `revert = {id}`: put the file back as it was before the edit.
- `seen = <anything new>`: read the file again (the edit reads it when `path` is written and after its own writes).

## The properties you read

- `problem`: what stops the hunk from being applied now, or nothing when it is ready: no path, empty `old`, no `new`, no such file, `old` not found, `old` matches N times, the file changed since you read it.
- `diff`: the hunk as `- old` and `+ new` lines.
- `hits`: how many times `old` occurs in the file now.
- `status`: `draft` (a problem is open), `ready`, `pending` (the file is being read again for your apply or revert), `applied`, `reverted`, `refused` (the reason is in `refused`), `failed` (the write did not land).
- `info` (`size`, `mtime`) and `text`: the file as it is now. `pre` and `post`: the file before and after the edit.

## A change, start to finish

1. `edit Edit:greeting`, then `return {path: "notes/hello.txt", old: "hello world", new: "hello there"}`.
2. `examine Edit:greeting`: read `diff` and `problem`. A `problem` of nothing means the hunk is ready.
3. `edit Edit:greeting`, then `return {apply: {id: "a1"}}`. Examine it again: `status` is `applied`.
4. To take it back: `edit Edit:greeting`, then `return {revert: {id: "r1"}}`; the file is as it was.

A refused `apply` leaves the file as it is and names the reason in `refused`; fix the hunk (more context in `old`, a fresh `base_mtime`) and return `apply` again with a new id (an `apply` reads the file again first, so it is checked against the file as it is now).
A `revert` is refused when the file is no longer as the edit left it, so it never undoes somebody else's change.
To change the same file again, use a new `Edit:<name>`; each edit keeps its own pre-image.
