# Help:os - the os peer: Process entities

The os peer (namespace `os`) shows the machine as entities and runs programs for you. A program is a `Process` entity: `os::Process:<key>`, where `<key>` is a name you choose. There is no shell: a program is started by its argument list (argv), so there are no pipes, globs or variables, and `~` stands for the home folder.

Start one by writing its `spawn`:

    os::Process:<key>.spawn = {id, argv, cwd?, env_from?, stdin?, stdin_from?, stdout_to?, timeout_s?}

`id` is any text you choose; the receipt carries it. `argv` is a non-empty list of strings, for example `["uname", "-a"]`. `cwd` is the working folder. `stdin` is a text fed to the program. `stdin_from` is `{process: <key of a finished Process>}` (its output) or `{file: <path>}`. `stdout_to` is a file path that takes the output. `env_from` is `{CHILD_VAR: ENV_VAR}`: environment values handed to the program and masked as `***` in what is published. `timeout_s` is the most it may run.

With your tools, to run `uname -a`: call edit with target `os::Process:uname1` (a new key; the entity does not exist yet, so it is made). You are shown what the peer says about itself. Call return with the value `{"spawn": {"id": "u1", "argv": ["uname", "-a"]}}` (the slots to set): this starts it. You are back in your first frame: call hold with that target and a why ("tell the person what it printed"), alone in an answer, then return a text for the person there ("running it"). If the hold is refused with "has nothing pending", the program has already ended: examine it and answer from its `output`. You are shown the entity again, under HELD with your why, whenever its values change: `output` reads `pending` until the program has ended, then the text. Answer then, from `output`. A pending that is not answered in time reads `refused: timeout: ...`: say so. Set `spawn` only: `status` and `output` are what the peer fills in, never yours. A finished program stays readable for ten minutes, then it is gone.

Read what happened on the same entity: `status` (for example `exited`, `stopped`, `timeout`), `running`, `pid`, `rc`, `started`, `finished`, `output` and `errors` (the text, cut in the middle with a note when it is longer than the peer's cap), and `spawn_result`, the receipt of your write. You know what a program printed only from `output` and `errors`: never write output you did not read there.

Control a running program with more writes on the same entity, each with an `id`: `.stop = {id}` ends it, `.signal = {id, sig}` sends a signal (the number `sig`, SIGTERM by default) and `.stdin = {id, text}` feeds it text. Their receipts are `stop_result`, `signal_result` and `stdin_result`.

The peer keeps at most 32 programs at once, and ends one that runs past its time limit. The processes it only observes (`os::Process:<pid>@<start>`) are read-only. Nothing else of the peer can be written: any other write is refused (`argv` and `cwd` are not slots: they go inside `spawn`). An edit does not return until the peer has answered your write: if it refuses it, the tool result of your return says why and you stay in the frame to write it again. `Help:peers` says how peers are linked; `Help:index` lists all help topics.
