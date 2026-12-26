# The project manager (`membrane/apps/pm.c1f`)

A project manager for Memo as a c1f APP, one layer above the barest app (docs/c1f-layers.md). Memo uses it with the entity operations it already has: it creates entities, writes properties, reads getters. The app adds no tool, no peer and no route.

Every number below that is marked (proposal) is a default nobody approved yet; they are listed at the end.

## The entities

The classes are `Project`, `Milestone`, `Sprint` and `PmTask`. The task class is not `Task`: `Task` belongs to the goal graph (`cliffvm:packs/goalgraph.c1f`, built into the engine: its `Task` has the states `open owed running done`, a setter that asks its goal to replan, and `blocks` edges), and a second meaning on one class would fire those setters on a project's tasks.

An entity id is `<Class>:<project>:<key>` for everything but the project (`Project:memo`, `PmTask:memo:login-page`, `Milestone:memo:beta`, `Sprint:memo:s1`). Every class is RESIDENT. Properties are plain writes; a property that is empty reads as absent.

| class | written properties | what the getters add |
|---|---|---|
| `Project` | `title`, `status` (`planned` `active` `paused` `done`; absent reads as `planned`), `owner`, `due`, `labels`, `notes` | `state`, `tasks`, `total`, `open_count`, `done_count`, `progress`, `overdue`, `next_task` |
| `PmTask` | `title`, `status` (`todo` `doing` `blocked` `done`; absent reads as `todo`), `owner`, `estimate`, `due`, `labels`, `notes`, `project`, `milestone`, `sprint`, `parent`, `blocked_by` (a list of task ids), `reason` | `state`, `blockers`, `blocks`, `chain`, `overdue`, `ready`, `subtasks` |
| `Milestone` | `title`, `project`, `due`, `notes` | `tasks`, `total`, `done_count`, `progress`, `state` (`open` or `done`), `late` |
| `Sprint` | `title`, `project`, `start`, `end` (epoch seconds), `notes` | `tasks`, `total`, `remaining`, `done_est`, `burndown` |

`due`, `start`, `end` and `finished` are epoch seconds. `estimate` is a number in the owner's own unit (hours, points: the app never converts it).

### Moving a task: write `to`

A status is changed by writing `to` on the task (the one write door, as `Setting.set`; the setter checks the move). A good move writes `status` and clears `refused`; a refused move writes `refused = <reason>` and nothing else. Writing `status` directly is not forbidden (it is data), but the board and the getters trust it, and none of the checks below run.

- `to` must be one of `todo doing blocked done`, and different from the status the task has.
- `doing` and `done` are refused while a task in `blocked_by` is not done (`blocked by <ids>`).
- `blocked` needs a blocker: an unfinished task in `blocked_by`, or a non-empty `reason` written on the task before.
- `done` writes `finished` = the clock's epoch second; moving a done task away clears `finished`. (The clock is the `clock` the packs read everywhere: the seat's wall time; the tests use a fake one.)
- Moving a task to anything but `blocked` leaves its `reason` as it was.

### The getters

- `PmTask.blockers`: the tasks in `blocked_by` that are not done. `blocks`: the tasks that name this one in their `blocked_by`. `chain`: every unfinished task this one waits on, directly or through others (a blocker's own blockers, and theirs), each once. `ready`: not done and no blocker.
- `PmTask.overdue`: not done, has a `due`, and the clock is past it (read where it is asked: it is not kept).
- `Project.tasks` are the `PmTask` ids whose `project` is the project. `total`, `done_count`, `open_count` count them; `progress` is `done_count / total` (0 with no task), a share between 0 and 1. `overdue` lists the overdue task ids. `next_task` is the task to take next: of the tasks that are `todo` and `ready`, the one with the earliest `due` (a task with no due after those with one), ties by id; none when there is none.
- `Milestone.progress` and `state` read the tasks that name the milestone; `late` is a milestone with a `due` in the past that is not done.
- `Sprint.total` is the sum of the estimates of its tasks (a task with no estimate counts 0), `remaining` the sum of those not done, `done_est` the rest. `burndown` is a list of points `{t, ideal, actual}`: one at `start` (`actual` = `total`), one at each `finished` time of a done task inside the sprint (in time order; `actual` = what is left after it), and one at `end` (`actual` = what is left at the clock, or at `end` when the sprint is over); `ideal` falls in a straight line from `total` at `start` to 0 at `end`. A sprint with no `start` and `end` has an empty `burndown`.

Not built: a refusal of a `blocked_by` that makes a cycle (the `chain` of a cycle lists its members and stops); a task that rolls its sub-tasks up into its status.

## Tests

`seat-tests/tests/pm_1143.rs` runs the pack in the host on a fake clock: every write above through the entities, every getter on a small graph.

## The proposals (not approved)

(listed here as the parts that carry them land)
