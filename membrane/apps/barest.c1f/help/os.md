# Help:os - the os peer: Process entities

The os peer (namespace `os`) shows the machine as entities and runs programs for you. A program is a `Process` entity: `os::Process:<key>`, where `<key>` is a name you choose. A program is started by its argument list (argv): the program and each argument are separate texts, and `~` stands for the home folder.

A Process is made, then attached to the running processes, and it runs while it is attached. Creating it only describes the program: write its slots one at a time (or all at once):

    os::Process:<key>.argv = ["uname", "-a"]        -- a non-empty list of strings: the program and its arguments (this write makes the entity)
    os::Process:<key>.cwd = "/tmp"                   -- the working folder (optional)
    os::Process:<key>.stdin = "text"                 -- a text fed to the program (optional)
    os::Process:<key>.stdin_from = {process: <key of a finished Process>}   -- or {file: <path>} (optional)
    os::Process:<key>.stdout_to = "<path>"           -- a file that takes the output (optional)
    os::Process:<key>.env_from = {CHILD_VAR: ENV_VAR}   -- environment values handed to the program, masked as `***` in what is published (optional)
    os::Process:<key>.timeout_s = 30                 -- the most it may run (optional)

Whether the peer is there to take a write: `Vm:<ns>.link` (`Vm:os.link`, `Vm:legion-os.link`) is `up` or `gone`; `up` is not a property, and a condition that reads one is refused. A Process is one-shot: a write to a Process that has started is refused (`Process pwd1 has started`), however it is written again; use a NEW key and attach it in the same `edit` (the Process's slots, then `members` of `os::Processes:running` with the new key in it), so nothing is left described and not running.

Its `status` is then `created`: described, not running. To run it, attach it: `os::Processes:running.members` is the list of the keys that run. Write that list with the key in it (keep the keys already there; write the key, as `uname1`: every build of the peer takes a key (a newer build takes the id `os::Process:uname1` of its own Process too, an older one refuses it)). To stop a program, write the list without its key: it is killed, and the Process stays readable.

To run `uname -a`, when `edit` asks you: write `argv` of the new `os::Process:uname1` to `["uname", "-a"]` (a new key: the entity is made by the write), and write `members` of `os::Processes:running` to the list that has `"uname1"` in it. The program runs. When `hold` asks you, hold the Process with a why ("tell the person what it printed"); you are asked again when it settles, and `chat` tells the person what `output` holds. If the hold is released before the program ends, the next question shows its `status`.

Read what happened on the same entity: `status` (`created`, `running`, `exited`, `stopped`, `timeout`), `running`, `pid`, `rc`, `started`, `finished`, `output` and `errors` (the text, cut in the middle with a note when it is longer than the peer's cap). You know what a program printed only from `output` and `errors`: never write output you did not read there.

A program that talks (a shell, an interpreter) is a Process created without `stdin` and kept running: you feed it lines with `os::Process:<key>:stdin:<n>` (below), and read what it printed from `output` and `errors` once it has ended (a running program publishes none). It ends when you remove it from `os::Processes:running`, or at its `timeout_s`.

An act on a running program is an entity of its own, made under the Process, with its own `delivered` and `result`: a signal is `os::Process:<key>:signal:<n>` with `signo` (the number: 15 ends it politely, 9 kills it), an input is `os::Process:<key>:stdin:<n>` with `text` (a line fed to it). `<n>` is a number of yours; the act is made by writing its first slot. A Process is one-shot: once it has finished, make a new one for the next program.

A program runs until it ends, is removed from `os::Processes:running`, or passes the `timeout_s` it was given. The processes it only observes (`os::Process:<pid>@<start>`) are read-only. Nothing else of the peer can be written: any other write is refused An edit does not return until the peer has answered your write: if it refuses it, the tool result of your return says why and you stay in the frame to write it again. `Help:peers` says how peers are linked; `Help:index` lists all help topics.
