# Help:lsp - the lsp peer: what a language server knows about a file

The lsp peer (namespace `lsp`) runs language servers for you and shows what they know about a file: its errors and warnings, and its outline (the functions, classes and methods in it). Two kinds of entity, both managed like any entity: create, edit, delete.

1. **A server.** Create `lsp::Server:<name>` (a name you choose) with the props `exts`, the file extensions it serves, and `argv`, the command that starts it as a list (there is no shell):

    lsp::Server:pyright = {props: {exts: ["py"], argv: ["pyright-langserver", "--stdio"]}}

With your tools: call edit with target `lsp::Server:pyright` and return `{exts: ["py"], argv: ["pyright-langserver", "--stdio"]}`. Nothing starts yet; the program starts when a file needs it. Its `state` is `idle`, `starting`, `ready`, `exited`, or `absent` when the program is not on this machine (`error` says why). One server per extension. To change it, edit its `exts` or `argv`; to disconnect it, delete it.

2. **A file.** Create `lsp::Doc:<absolute path>` (it needs no props): edit it and return `{}`. The peer reads the file, gives it to the server of its extension, and keeps it in step with the disk: when the file changes, its answers are made again. To stop, delete the Doc.

3. **Read the Doc.** Examine it (with `fields: ["diagnostics", "symbols", "ready"]` to see exactly those). `diagnostics` is a list of `{line, col, end_line, end_col, severity, message, code, source}` (lines and columns count from 1; severity is error, warning, info or hint). `symbols` is the outline in file order: `{name, kind, line, col, end_line, end_col, parent}`, `parent` being the symbol that holds it. `ready` is true when the server has answered for the current text; until then the lists are not final, so examine again. `error` says why a file has no answers: no server serves its extension, or the program is not on this machine. `truncated` is true when a list was cut at its end to fit.

The peer keeps at most the number of files its owner set. A server and a Doc live as long as the peer does: after a restart of the peer, create them again. The peer reads and reports; it never changes a file (to change one, use `Help:files` or `Help:edit`).
