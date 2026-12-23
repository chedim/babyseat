# Help:files - files and folders as entities

There is no `ls`, no `cat` and no `Path`: the disk is reached through two entities. To list `/tmp`, examine `Dir:/tmp` and read `names`. `Path:path:…` is only a note that a path was written in a message, never the file: read `File:<path>`.

A file is `File:<path>` and a folder is `Dir:<path>`: the key is the path itself, absolute, `~`, `~/...`, or relative to the seat's folder (`File:~/notes/a.md`, `Dir:/tmp`). `.`, `..` and doubled slashes are folded out of the path before it is used, so `~/notes/../a.md`, `~/./a.md` and `~//a.md` are the one file; `..` above the top of the disk stays at the top. Nothing is stored, they read the real disk.

Read a file: examine `File:<path>` (it is made when you look) and read `content` (what is in the file) and `info` (`exists`, `kind`, `size`, `mtime`). List a folder: examine `Dir:<path>` and read `names`, or `entries`: each name with the `File:` or `Dir:` of that name. A read answers a moment after the entity is first looked at; until then the value is empty. Write `seen` with anything new to read again.

**Change files by writing those same properties.** Your `return` is enough for all of it.

- **Write a file** (new or old): edit `File:<path>` and return `{content: "the whole new content"}`.
- **Append** (in a pack's setter): `(File:x).content += 'one more line\n'`.
- **Move or rename:** edit `Dir:/new/folder` and return `{entries: {"name.txt": "File:/old/folder/name.txt"}}` (in a setter: `(Dir:/new/folder).entries['name.txt'] = …`). The file is `File:/new/folder/name.txt` from then on.
- **Delete:** edit `Dir:/folder` and return `{entries: {"name.txt": null}}` (in a setter: `= None`). Only the names you return are touched; the other entries stay.

After a write the property shows what the disk holds. How it went is in `write_result`, `move_result` or `delete_result` (`id`, `status`, `rc`, `head`) on the file.

To change a part of a file, use `Help:edit`: you send only the hunk. To run a program, use `Help:os`.
