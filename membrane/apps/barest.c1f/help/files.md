# Help:files - files and folders as entities

There is no `ls`, no `cat` and no `Path`: the disk is reached through two entities. To list `/tmp`, examine `Dir:/tmp` and read `names`. `Path:path:…` is only a note that a path was written in a message, never the file: read `File:<path>`.

A file is `File:<path>` and a folder is `Dir:<path>`: the key is the path itself, absolute, `~/...`, or relative to the seat's folder (`File:~/notes/a.md`, `Dir:/tmp`). Nothing is stored, they read the real disk.

Read a file: examine `File:<path>` (it is made when you look) and read `text` (the file's text) and `info` (`exists`, `kind`, `size`, `mtime`). List a folder: examine `Dir:<path>` and read `names`, or `entries`: each name with the `File:` or `Dir:` of that name. A read answers a moment after the entity is first looked at; until then the value is empty. Write `seen` with anything new to read again.

**Change files by writing those same properties.** To write a file, your `return` is enough. A move or a delete is one key of a folder's `entries`: a pack's setter writes it; from your edit frame on a file, use the `move` and `delete` tools.

- **Write a file** (new or old): edit `File:<path>` and return `{text: "the whole new content"}`.
- **Append** (in a pack's setter): `(File:x).text += 'one more line\n'`.
- **Move or rename:** give a folder's entry the file: `(Dir:/new/folder).entries['name.txt'] = 'File:/old/folder/name.txt'`. The file is `File:/new/folder/name.txt` from then on.
- **Delete:** take the entry away: `(Dir:/folder).entries['name.txt'] = None`.

After a write the property shows what the disk holds. How it went is in `write_result`, `move_result` or `delete_result` (`id`, `status`, `rc`, `head`) on the file.

To change a part of a file, use `Help:edit`: you send only the hunk. To run a program, use `Help:os`.
