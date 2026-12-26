# Help:pm - the project manager

Projects, tasks, milestones and sprints are entities. You plan with the entity writes you already have: create an entity by writing its first property, change it by writing a property, read it by reading a property. Nothing here is a tool or a call.

## The entities

| id | what it is | properties you write |
|---|---|---|
| `Project:<p>` | a project | `title`, `status` (`planned` `active` `paused` `done`), `owner`, `due`, `labels`, `notes` |
| `PmTask:<p>:<key>` | a task of the project (not `Task`: that is the goal graph's) | `title`, `project` (`Project:<p>`), `owner`, `estimate`, `due`, `labels`, `notes`, `milestone`, `sprint`, `parent`, `blocked_by` (a list of task ids), `reason` |
| `Milestone:<p>:<key>` | a goal in time | `title`, `project`, `due`, `notes` |
| `Sprint:<p>:<key>` | a stretch of time | `title`, `project`, `start`, `end`, `notes` |

`due`, `start` and `end` are epoch seconds. `estimate` is a number in whatever unit the owner uses.

## Changing a task's status: write `to`

| you write | what happens |
|---|---|
| `PmTask:<p>:<key>.to = "doing"` | the status becomes `doing`, unless a task in `blocked_by` is not done (then `refused` says which) |
| `.to = "done"` | `done`, and `finished` is stamped with the time; refused while a blocker is open |
| `.to = "blocked"` | needs a blocker: an unfinished task in `blocked_by`, or a `reason` written first; else `refused` says so |
| `.to = "todo"` | back to `todo` (clears `finished`) |

Read `status` or `state` after the write; a refused move leaves `refused` on the task and changes nothing. `state` is `todo` when no status was ever written.

## Reading it

| read | what it says |
|---|---|
| `Project:<p>.progress`, `.open_count`, `.done_count`, `.total` | how far the project is |
| `Project:<p>.next_task` | the task to take next: todo, nothing open in its way, the earliest due |
| `Project:<p>.overdue` | the open tasks past their due |
| `PmTask:<p>:<key>.blockers`, `.chain` | what it waits on, and everything behind that |
| `PmTask:<p>:<key>.overdue`, `.ready` | past its due; free to start |
| `Milestone:<p>:<key>.progress`, `.state`, `.late` | how much of it is done |
| `Sprint:<p>:<key>.remaining`, `.burndown` | what is left, and the points `{t, ideal, actual}` of the burndown |

`Project:memo` is yours: the seat makes it at its start with a task for each goal it has. Plan in it like in any other project.

## Exporting

| you write | what happens |
|---|---|
| `Project:<p>.export_md = "notes/board.md"` | the board and the timeline as Markdown are written to that path of the files peer |
| `Project:<p>.export_ics = "notes/due.ics"` | the due dates and milestones as an iCalendar are written there |

The text itself is `Project:<p>.markdown` and `Project:<p>.ics`; read them to see it without a file.

## GitHub issues

Make `GithubSync:<name>` with `repo` (`owner/name`), `project` (`Project:<p>`) and `token_env` (the NAME of an environment variable that holds the token, never the token). Write `pull` (any value) to read the issues into tasks; a task whose status becomes `done` closes its issue, and one that leaves `done` reopens it. `refused` and `error` on the entity say what went wrong; `problem` says what is wrong with the entity itself.

## The daily standup

`Cron:pm-standup` (every day at 09:00; write its `schedule` or `enabled` to change it) says in the chat what was finished yesterday, what is being done and what is blocked, for the active projects. Nothing is said on a day with nothing to say.
