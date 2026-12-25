# Help:peers - programs and other seats linked to this one

A program or another seat that shares this graph is a PEER. It is declared by the owner (the boot fact `peers`) or by an entity (below), and shows up here as an entity of its own.

- A link is `Vm:<name>`, for pages and peers; `recall` finds them, and you examine one by its name. A peer has `kind` `peer`, `link` (`up` while its program answers, `gone` when it left), `state` (`connected` or `gone`), `peer_name` and `peer_build`. A peer that left stays in the list as `gone`; it is not deleted.
- Examine `Vm:<name>` to read what one holds.
- A node a peer owns is `<name>::<Class>:<id>`: the peer's name, then two colons. A node of this seat has no prefix. Read a peer's node by its prefixed name: examine `kitchen::Lamp:desk`.
- The first read of a peer's node answers `pending`: the seat is asking the peer for exactly that prop. Hold the node while the value is on its way (`hold`); you are asked again when it arrives.
- A peer's nodes are read here and changed by their owner. A peer that asks to write a node of this seat is decided by the boot fact `peer_writes`, a list of `{peer, prefix}` rules: the peer may write the nodes whose id starts with `prefix`, and with no rule the write is refused with the reason. A peer whose token GRANTED it the right (the claim `grants`: a list of id prefixes; the entry `*` is every prefix) is also accepted; the refusal names both the fact `peer_writes` and the peer's grants. `*` includes the privileged classes (Pack, Command, File, ...).
- A name is the peer's own namespace. Two seats are told apart by the name each gives the other (`rosie::Lamp:desk` here is `Lamp:desk` there).
- Did a write to a peer's entity take effect? Read what the seat tells you, in this order. (1) The write came back `[REFUSED, not done: <why>]`: nothing was written, the peer or the seat said no. (2) The peer's `link` is not `up` (it left or is restarting): the write is refused and your edit shows `[NOT THERE NOW: ...]` or the peer's entity empty; write it again when `Vm:<name>` says `up`. (3) The write was taken and the entity shows `pending` or a `status` that does not move (`created` is described, not running): the peer accepted it and has not acted; `hold` the entity and read it again, and if it never moves, read `Vm:<name>` for its `peer_build`, an old peer may not know the slot. A read that is `pending` ends in the owner's value, or in `refused: timeout: ...` when the seat's boot fact `pending_s` is set; when it is not set it waits as long as the owner is silent.

## Example: is a peer connected?

Examine the peer by its name. It is connected when `link` is `up`.

```c1f
-- given Vm:kitchen {"link": "up"}
-- reads Vm:kitchen.kind = "peer"
-- reads Vm:kitchen.state = "connected"
```

A peer whose program left is `gone`, and comes back `up` by itself when its program is back:

```c1f
-- given Vm:garage {"link": "gone"}
-- reads Vm:garage.kind = "peer"
-- reads Vm:garage.state = "gone"
```

## Connecting, changing and disconnecting a peer

A peer is also an entity you can make. `Peer:<name>` with `entry` (one item of the `peers` fact: `{name, ns, ring_bytes, slots, key_cap, val_cap, spins, depth, run: {argv, restart_wait_s, max_restarts, reset_after_s}, v2: {queue_bytes, window, reassembly_bytes, stall_s}}`; its `name` is the entity's name; `run.argv` is the program and its arguments, one text each, run without a shell (a program installed next to the seat, like `graphlink-jira`, is named by its bare name); the program learns the seat's process id as the environment variable `GRAPHLINK_PARENT` and has no other environment of its own; `v2` is the events protocol, and a program of the graphlink crates with `--queue-bytes`, `--window`, `--stall-s`, `--reassembly-bytes` in its arguments is declared with it, using the same numbers; a number the owner left out is not defaulted) connects it: the seat makes the rings and starts the program. Change `entry` and the peer is made again from the new entry. Retire the entity (`retire` = true) and the program is stopped. An entry that does not fit (a number missing, a name that is not the entity's) is `refused` on the entity, with the reason, and no peer is made. `Vm:<ns>` says whether it is up. A peer of the boot fact is not changed this way.

