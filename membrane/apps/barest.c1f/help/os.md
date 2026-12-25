# Help:os - the os peer: Process entities

The os peer (namespace `os`) shows the machine as entities and runs programs for you. A program is a `Process` entity: `os::Process:<key>`, where `<key>` is a name you choose. There is no shell: a program is started by its argument list (argv), so there are no pipes, globs or variables, and `~` stands for the home folder.

A Process is made, then attached to the running processes, and it runs while it is attached. Creating it only describes the program: write its slots one at a time (or all at once):

    os::Process:<key>.argv = ["uname", "-a"]        -- a non-empty list of strings: the program and its arguments (this write makes the entity)
    os::Process:<key>.cwd = "/tmp"                   -- the working folder (optional)
    os::Process:<key>.stdin = "text"                 -- a text fed to the program (optional)
    os::Process:<key>.stdin_from = {process: <key of a finished Process>}   -- or {file: <path>} (optional)
    os::Process:<key>.stdout_to = "<path>"           -- a file that takes the output (optional)
    os::Process:<key>.env_from = {CHILD_VAR: ENV_VAR}   -- environment values handed to the program, masked as `***` in what is published (optional)
    os::Process:<key>.timeout_s = 30                 -- the most it may run (optional)

Its `status` is then `created`. To run it, attach it: `os::Processes:running.members` is the list of the keys that run. Write that list with the key in it (keep the keys already there; write the key, as `uname1`, never the id `os::Process:uname1`: the peer refuses an id). To stop a program, write the list without its key: it is killed, and the Process stays readable.

With your tools, to run `uname -a`: call edit with target `os::Process:uname1` (a new key; the entity does not exist yet, so it is made) and answer with the slot `argv` set to `["uname", "-a"]`. Then call edit on `os::Processes:running` and set `members` to the list that has `"uname1"` in it. Then call hold with the Process as the target and a why ("tell the person what it printed"), and answer the person there ("running it"). If the hold is released before the program ends, the next frame shows its `status`.

Read what happened on the same entity: `status` (`created`, `running`, `exited`, `stopped`, `timeout`), `running`, `pid`, `rc`, `started`, `finished`, `output` and `errors` (the text, cut in the middle with a note when it is longer than the peer's cap). You know what a program printed only from `output` and `errors`: never write output you did not read there.

A program that talks (a shell, an interpreter) is a Process created without `stdin` and kept running: `os::Process:<key>:stdin:<n>` with `text` (and `raw`, `until`, `quiet_ms`, `timeout_s`) writes a line and collects what the program says since the last collection, `os::Process:<key>:read:<n>` collects without writing, `os::Process:<key>:close:<n>` ends the input and then the program; each says `stdout`, `stderr`, `matched`, `status` on itself when the collection ends.

An act on a running program is an entity of its own, made under the Process, with its own `delivered` and `result`: a signal is `os::Process:<key>:signal:<n>` with `signo` (the number: 15 ends it politely, 9 kills it), an input is `os::Process:<key>:stdin:<n>` with `text` (a line fed to it). `<n>` is a number of yours; the act is made by writing its first slot. A Process is one-shot: once it has finished, make a new one for the next program.

A program runs until it ends, is removed from `os::Processes:running`, or passes the `timeout_s` it was given. The processes it only observes (`os::Process:<pid>@<start>`) are read-only. Nothing else of the peer can be written: any other write is refused An edit does not return until the peer has answered your write: if it refuses it, the tool result of your return says why and you stay in the frame to write it again. `Help:peers` says how peers are linked; `Help:index` lists all help topics.
