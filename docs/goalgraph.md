# The goal graph (the one pack `goalgraph`)

**Status: rewritten for the messenger/reactor (branches `reply-as-program` / `reply-is-a-program`, PRs #1256 / #100; not yet a release).** The planner and worker lanes are messages in the goal's own chat `goal-<name>`; each post records its id in `Chat:<chat>.lanes`, so the reactor's uncovered getter `Vm:<ns>.lanes` is a SIGNAL and the reactor answers that lane in its own batch loop (one per goal chat, isolated from the main chat and the others). The reactor writes the answer onto the lane message (`<message>.reply`, via the Cliff node's `reply_msg`), and the pool's pump collects it (`planner_reply`, `worker_reply`) and drops the id from `Chat:<chat>.lanes`. `goalgraph` is still a built-in pack: ship a change by writing `Pack:goalgraph` through the door (or a cliffvm release without the built-in).


A goal is worked as a graph of tasks, waits and cards. A planner pass writes the graph, a pool of workers runs its tasks, and the chat is told when nothing moves any more.

**It is one pack, and a seat loads it by writing `Pack:goalgraph`** (the file is `membrane/packs/goalgraph.c1f`). It is not in `apps/barest.packs`: the engine registers its own built-in `goalgraph` before any pack loads, and the loader skips a shipped pack whose name is already loaded; a pack of any other name would fail against the built-in's classes. Shipping it, or calling the file `goalpack.c1f`, needs a cliffvm release without the built-in. The model is `Pool:workers.model` (the `pick` of every planner and worker message; empty = the seat's own pick). Everything below happens by itself once a goal exists: see "What runs without being asked".

## The entities

- `Goal:<g>`: `text`, `status` (open until closed; `parked` stops the reflex), `replan` (why a planner pass is wanted), `plan` (the planner's one write), `plan_result`, `max_plans` (see the ceiling).
- `Task:<g>:<key>`: one worker turn. `open` (something it waits on is not done), `owed` (ready), `running`, then `done`, `failed`, `stuck`, `split` or `dropped`. A task given a sub-task before it ran is `split` and is done when its sub-tasks are.
- `Wait:<g>:<key>`: something that takes time outside a turn. It arms when what it follows is done, is checked every `every_s` seconds (at least 10), is `done` when its condition holds ({field, prop, equals} or {method, args, equals}), and `failed` after `deadline_min` minutes.
- `Decision:<g>:<key>` (a card): a choice only the operator can make; it blocks the tasks that need it. `Pool:workers`: `size` tasks run at once (3 unless it says otherwise).
- Readiness is a getter (`is_ready`, `open_blockers`), counted, never decremented, so a dropped or doubled write cannot make it drift.

## The plan

`Goal:x.plan = {tasks, cards, waits, drop}`, applied by one setter. `after` and `blocks` name a key of the plan, an earlier key of the goal, or an eid. A plan is refused whole (nothing changes, `plan_result` says why) when an edge names an unknown node, a wait lacks a condition, a pace of at least 10 s or a deadline, or **the edges close a cycle of any length, counting the `blocks` that earlier plans already wrote**. A task that is `stuck` or `failed` and listed again runs again; a `done` one runs again with `redo: true`; `drop` frees what the task blocked.

## What runs without being asked

- A goal made with text asks for its first plan (`replan` = `new goal`).
- The reflex: an open, unparked goal with nothing moving and no plan pending is planned once per graph state (`replan` = `idle` and the state), so a plan that changes nothing does not loop.
- A task that ends, or a card that is answered, asks its goal to replan. The pool takes one owed task per beat while a slot is free. Armed waits are checked on the beat.
- When nothing moves and no plan is pending, the chat is told once per graph state: the planner's FULFILLED claim, the receipts, any task running over 15 minutes. A failed wait and a card the graph waits on are told at once.

## The lanes

The planner and the workers are model calls made by the REACTOR. Each pass posts a lane message in the goal's own chat `goal-<name>` (the planner and all the workers of a goal share it) on the model `Pool:workers.model` names, and records its id in `Chat:<chat>.lanes`; `Vm:<ns>.lanes` (link.c1f) is the reactor's signal, and the reactor runs one batch loop per goal chat, isolated from the main chat and the others. The reply is written onto the lane message itself (`<message>.reply`, door_tools `cliff-peer-speak` via the node's `reply_msg`), so several lanes in one chat are never confused. The last `FULFILLED` line of a planner's answer is the claim; the last `DONE` / `FAILED` / `STUCK` / `SPLIT` line of a worker's answer ends its task; a reply with no verdict is one more step (twice at most), then the task is `stuck`.

## What keeps it from getting stuck

- A planner pass answers the reason it was called for when its reply lands, whether or not it wrote a plan (UNCHANGED, FULFILLED, an error, a refused plan). Without this a goal whose planner wrote no plan waited for ever. A refused plan is told to the next pass (`Your last plan was refused: ...`).
- A split task whose sub-tasks all ended is closed (by the state it is in, on the beat, not only when the last sub-task ends).
- A planner pass nobody answered for 15 minutes (its turn was lost), or one cut off by a restart, is asked again. A worker nobody answered for 15 minutes becomes `stuck`, which frees its pool slot and asks the planner. A task that was running or owed at boot goes back to the pool.

## The ceiling

`Goal.max_plans` is the most planner passes a goal may use (`plan_calls`). It has no default: a goal without one is never held back, and a goal that has used them is planned no more, by a reason or by the reflex. The chat is still told when nothing moves, and the report says the limit is reached. Raise it, or close the goal.

## Numbers that are in the packs and wait for the operator

Pool size 3, a task is stalled after 900 s, a wait's pace is at least 10 s, a worker step may continue twice, and the lengths the prompts and receipts are cut to (160, 400, 600 and 200 characters).

## Not verified

The specs (`tests/specs/goalgraph.json`, `goalgraph_lanes.json`) run the pack in the engine with scripted replies. Nothing here shows a real model answering a planner or a worker lane, and the cost of the beat on a seat with many goals has not been measured. A running goal can spend model turns without anyone asking: set `max_plans` for any goal you leave alone.
