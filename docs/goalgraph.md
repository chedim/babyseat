# The goal graph

**Status (2026-12-13): Memo's goals now run in the `graphlink-goals` peer (graphlink repository), not in this c1f pack.** The peer owns the namespace `goals`: create a goal as `entity_create {spec:'goals::Goal:<key>', props:{text, max_plans?, plan?}}`; it keeps `~/.membrane/goals.json`, validates and merges plans, runs the planner (one OpenAI-compatible completion that returns a JSON plan the peer applies) and the worker (a c1f block run by the seat over the goals peer's GraphLink link -- no `/mcp`; ending in a DONE/FAILED/STUCK/SPLIT verdict, with a Result entity per run), boots running tasks back to `owed`, and publishes its rows to the seat. `dist/seat-memo-flat/start_memo.py` declares the peer and `restart_memo.py` no longer installs this pack; `Pack:goalgraph` was unloaded on Memo. Reports and escalations are wired through the reactor, not the chat: the peer writes the report/tell items to `membrane::GoalReports:main.reports`; `Vm.reports` (link.c1f) hands them to the reactor's quiet report path, which closes the goal or writes `replan` and acknowledges `report_handled_ts`. No goal notification posts to `membrane::Chat:main`; no poke is needed. Every component-to-seat operation uses GraphLink: the goals worker asks its bridge for a `Cliff:goals:<id>` run, the reactor uses the same `Cliff:react:<id>` runner, and neither has a door URL or token; `/mcp` is the operator/page door only. Planner and worker turns run on a background thread over the shared state, so forwarded reads are answered while a turn runs. The published rows carry a `summary` property (Goal/Task/Wait/Result), so a foreign `entity_read` asking for `summary` is served; the first foreign read may return `pending` while the subscription goes out, and the next read returns the row. The reactor main turn offers the familiar `entity_query`, `entity_read`, `entity_write`, `pack_write`, `pack_read`, `entity_create`, `entity_update`, `entity_delete` and `run_cliff` tools, translated to c1f blocks executed by the seat over GraphLink; it reads goals from `membrane::GoalState:main.state` and creates/parks/closes/steers them by `goals::Goal:<id>` writes forwarded over the link. Every tool Clifflet is written `quiet = true`, so a tool result never becomes a chat message. `entity_read` prints a null with its reason (`null: pending: os::Process:...`) instead of a bare null; the reason is what tells a running Process from an absent value. `entity_query` is a GraphLink write of `membrane::Query:<ns>:<id>.sql`; the seat computes `Query.rows` in a getter, where the `sql` builtin is legal (a setter may not read `sql`). The peer owns one DEFAULT goal (`default`): it is a regular goal except that it ducks under the others — parked while another goal is open (workers skip its tasks), and unparked with a fixed memory/system self-improvement plan and no planner cap when no other goal is open, so its tasks are worked like a regular goal without planner churn. When a pass ends it starts the fixed memory/system pass again, so the idle default keeps working. Its text and tell restate the doctrine goals and solicit the next goal in the main chat. A default goal's task failure/stuck report is machinery: it stays in GoalState/goals and is never posted to the chat; only the one solicitation enters the chat. The goals peer also publishes `goals::Index:main.ids` (and a one-line `summary` per goal) as an ordinary graph row; that is the listing the mind reads, so it does not depend on the reserved class-list read. Because a c1f block executed by the seat cannot read a foreign `goals::` entity, the peer also publishes the compact current state as `membrane::GoalState:main.state` (all ids, summary/goals for open goals, their tasks, and `active` running/owed task ids) over the same link; that is what a `run_cliff` block reads to judge work. `dist/seat-memo-flat/restart_memo.py` waits for that index to answer before it posts the restart handoff: a cold boot can start the peer after the door is healthy, and a goal read in that window is what used to look like a timeout. The rest of this page is the reference for the c1f pack in `membrane/packs/goalgraph.c1f`, kept for other seats and until a cliffvm release drops the built-in `goalgraph` class set.

The full pack is installed by writing `Pack:goalgraph` over the engine's built-in; a real worker lane has run end-to-end (the worker used `os::Process` argv and its program ended with `'DONE ...'`). The planner and worker lanes are messages in the goal's own chat `goal-<name>`; each post records its id in `Chat:<chat>.lanes`, so the reactor's uncovered getter `Vm:<ns>.lanes` is a SIGNAL and the reactor answers that lane in its own batch loop (one per goal chat, isolated from the main chat and the others). A completed goal writes `Goal.report` (and `reported_ts`); the uncovered `Vm.reports` getter carries the unhandled reports to the reactor, which runs a QUIET report program (NO chat row) that closes the goal or sets `Goal.replan` to send it back, then acknowledges `report_handled_ts`. `Goal.tell` remains only for human escalations (cards and failed waits). The lane message carries `role` (`planner`/`worker`). The PLANNER lane is ONE c1f program, run by the seat; its plan is applied. The WORKER lane is a real tool-loop turn in the reactor with the door tools (`entity_query/read/write/create/update/delete`, `pack_write/read`, `run_cliff`; programs through `os::Process`), up to 8 rounds / 75 s: its final text is the verdict written directly onto the lane message (`<message>.reply`; no chat row, no c1f parser), and a `DONE` without a receipt is not done. The pool's pump collects `planner_reply`/`worker_reply` and drops the id from `Chat:<chat>.lanes`. Set `max_plans` on a goal (e.g. 8) so it cannot replan without a ceiling.


A goal is worked as a graph of tasks, waits and cards. A planner pass writes the graph, a pool of workers runs its tasks, and the reactor is told when nothing moves any more.

## Making a goal (the model writes the entity)

There is no goal tool: the model uses the ordinary entity tools. On Memo a goal, with an optional plan, is one `entity_create` on the peer's namespace:

```text
entity_create {spec: "goals::Goal:<key>", props: {
  text: "what to achieve", max_plans: 2,
  plan: {tasks: [{key, text, after?, blocks?}], waits?: [...], cards?: [...], drop?: [...]} }}
```

`plan` is optional: without it the goal gets a planner pass; with it the plan is validated and applied atomically (an unknown node, a cycle, a bad wait or edge refuses the whole plan, nothing is created/changed). `entity_write` revises `text`, `plan`, `max_plans`, `parked` or `close`; the peer owns `status`, `plan_result`, the task lifecycle and the pool. The peer runs the planner (a JSON plan it applies) and the workers (door tool loops) itself. There is no shell: run programs with `os::Process` argv. Keep the chat turn for the answer and short actions, not a multi-step audit.

The paragraphs below describe the c1f pack, which Memo no longer loads; its lane reply is ONE c1f program whose LAST line is a QUOTED verdict (`'DONE ...'`), whereas the peer's planner replies with JSON.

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
