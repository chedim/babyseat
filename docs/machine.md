# The machine the seat runs on: `Machine:self`

What the seat knows about the computer it runs on is one entity, `Machine:self` (`membrane/packs/machine.c1f`), with the properties `vendor`, `model`, `os`, `kernel`, `ram`, `cpu`, `proved_by` (the id of the `os::Process` that printed it) and `at` (when that program finished). It is kept: a restart shows it as it was.

- **The seat writes it from a program it ran.** `Machine:self.members` is the keys of `os::Processes:running`; each such `os::Process` whose `argv` is a machine-info program (`hostnamectl`, `uname`, `lscpu`, `dmidecode`, or `cat` of `/proc/meminfo`, `/sys/class/dmi/id/sys_vendor`, `/sys/class/dmi/id/product_name`) is watched, and when it has `exited` with `rc` 0 its `output` is read in c1f (`Machine.found`) and written to the properties it tells: `hostnamectl` and `dmidecode` give vendor, model, os and kernel, `uname -a` os and kernel, `lscpu` cpu, `/proc/meminfo` ram. A value the output does not tell is left as it was. Why: the peer's `Process` entities are the peer's, they are not kept by the seat (only the name is), and the peer drops a finished Process after its keep window; without this a read of the machine was lost with the Process and asked again for ever.
- **The model may write it too** (`edit` of `Machine:self.vendor`, ...); the next program the seat reads overwrites only what that program tells.
- **The banner shows it** (`membrane/apps/barest.c1f/default_banner.c1f`): `This machine: <vendor> <model>, <os>, <ram> (read by <proved_by> at <at>)`, the parts that are known. A banner the model replaced shows what the model wrote.
- **Only the `os` peer** is watched: a program run through another namespace is not read.

Tests: `seat-tests/tests/machine_1143.rs` (`a_machine_info_program_that_finished_is_kept_in_machine_self_and_the_banner_shows_it`).
