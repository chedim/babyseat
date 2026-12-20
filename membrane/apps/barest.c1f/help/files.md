# Help:files - files and folders as entities

There is no `ls`, no `cat` and no `Path`: the disk is reached through two entities. To list `/tmp`, examine `Dir:/tmp` and read `names`. `Path:path:…` is only a note that a path was written in a message, never the file: read `File:<path>`.

A file is `File:<path>` and a folder is `Dir:<path>`: the key is the path itself, absolute, `~/...`, or relative to the seat's folder (`File:~/notes/a.md`, `Dir:/tmp`). Nothing is stored, they read the real disk.

Read a file: examine `File:<path>` (it is made when you look) and read `text` (the file's text) and `info` (`exists`, `kind`, `size`, `mtime`). List a folder: the same with `Dir:<path>` and read `names`; for `{name, kind, size, mtime}` of each, examine it with `fields: ["entries"]`. A read answers a moment after the entity is first looked at; until then the value is empty. Write `seen` with anything new to read again.

A `path` written on the entity wins over the key. Change files with writes on a `File:<path>` whose `path` is written (the effects take the written `path` only), each with an `id`; the receipt lands as `<verb>_result` (`id`, `status`, `rc`, `head`):

    File:<path>.write = {id, content, append?}
    File:<path>.move = {id, to}
    File:<path>.delete = {id}

To change a part of a file, use `Help:edit`: you send only the hunk. To run a program, use `Help:os`.
