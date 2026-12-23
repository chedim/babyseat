# Help:files - files and folders as entities

There is no `ls`, no `cat` and no `Path`: the disk is read through two entities and written through the `fs` peer. To list `/tmp`, examine `Dir:/tmp` and read `names`. `Path:path:…` is only a note that a path was written in a message, never the file: read `File:<path>`.

A file is `File:<path>` and a folder is `Dir:<path>`: the key is the path itself, absolute, `~`, `~/...`, or relative to the seat's folder (`File:~/notes/a.md`, `Dir:/tmp`). `.`, `..` and doubled slashes are folded out of the path before it is used, so `~/notes/../a.md`, `~/./a.md` and `~//a.md` are the one file; `..` above the top of the disk stays at the top. Nothing is stored, they read the real disk.

Read a file: examine `File:<path>` (it is made when you look) and read `content` (what is in the file) and `info` (`exists`, `kind`, `size`, `mtime`). List a folder: examine `Dir:<path>` and read `names`, or `entries`: each name with the `File:` or `Dir:` of that name. A read answers a moment after the entity is first looked at; until then the value is empty. Write `seen` with anything new to read again.

**Change files through the `fs` peer** (`graphlink-fs`; it is up when `Vm:fs` says `link` is `up`, `Help:peers`): a file is also the entity `fs::File:<path>` there, with `<path>` relative to the peer's root (the boot fact `fs_root`; `..` and absolute paths are refused). The peer makes the disk match the entity. There are no file verbs and no receipts to read: the result is the entity's own props (`content`, `size`, `mtime`, `exists`, `error`).

- **Write a file** (new or old): create or edit `fs::File:<path>` and return `{content: "the whole new content"}`. A missing folder is made.
- **Move or rename:** create `fs::File:<new path>` with the content, then remove `fs::File:<old path>` (`= None`).
- **Delete:** remove the entity (in a pack's setter, `('fs::File:<path>') = None`); the file is deleted.
- **Append:** write the `text` of a new act `fs::File:<path>:append:<n>` (a number of yours): the text is added to the end of the file, and the act shows `delivered` and `result`.
- A file that is not text shows `error` and no `content`.

`File:<path>` and `Dir:<path>` only read: a write to them changes nothing. To change a part of a file, use `Help:edit`: you send only the hunk. To run a program, use `Help:os`.
