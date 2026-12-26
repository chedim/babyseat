# The project manager (`membrane/apps/pm.c1f`)

A project manager for Memo as a c1f APP, one layer above the barest app (docs/c1f-layers.md). Memo uses it with the entity operations it already has: it creates entities, writes properties, reads getters. The app adds no tool, no peer and no route.

Every number below that is marked (proposal) is a default nobody approved yet; they are listed at the end.

## What is in the folder and how it is loaded

| file | where it runs | what it is |
|---|---|---|
| `pm.c1f` | the seat | the four classes, the status door, the getters, `PmBoard:main`, the seed of `Project:memo` |
| `pm_export.c1f` | the seat | the Markdown and iCalendar getters and the export paths |
| `pm_github.c1f` | the seat | `GithubSync` |
| `pm_digest.c1f` | the seat | `Cron:pm-standup` and the digest |
| `pm_help.c1f`, `help/pm.md` | the seat | the topic `Help:pm` for Memo |
| `pm_data.c1f`, `board_view.c1f`, `timeline_view.c1f` | the page | the Board and Timeline tabs |

The folder is an app, one layer ABOVE the barest app (docs/c1f-layers.md): `cliffvm run <the packs of apps/barest.packs> membrane/apps/barest.c1f membrane/apps/pm.c1f`. The door sends the three page packs to the page with the barest app's own (they `IMPORT dom`). The barest app's `help.c1f` takes its folder from the LAST of `app_dirs` (the lowest layer) so that a layer above it does not move its topics. `seat-launcher` of the pinned engine (`CLIFFVM_VERSION`) loads the packs of `apps/graph.packs` and `apps/seat.packs` and the barest app and no other app, so the app is started by that command, or by a launcher that names it (not built: that is in the engine's repository); the dist build does not ship the folder. Without either, the same packs can be written as `Pack:<name>` entities, in the order of the table (`pm` first), as the model loads any pack (docs/cliffvm.md, "Pack entities"); the help topic and the page tabs then come only if their packs are written too.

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

## Memo's own project

When the seat starts and `Project:memo` does not exist, the app makes it (`title` Memo, `status` active) and one task for each `Goal` the seat holds (the goal graph's class, docs/goalgraph.md): `PmTask:memo:<goal key>` with the goal's `text` as `title`, `project` `Project:memo`, `status` `done` when the goal is `closed`, label `parked` when it is `parked`, and `notes` naming the goal. A seat with no goals gets the empty project. The seed runs once: when `Project:memo` is there it does nothing, so nothing a person edited is overwritten and a goal made later is not copied (a later copy is not built). Memo plans in the project like in any other.

## Export: Markdown and iCalendar

Three getters of a `Project` produce the text; nothing is written until a path is.

- `Project.markdown`: `# <title>`, a status line (`<status> · <done> of <total> done`), `## Board` with one `###` heading per status (`To do`, `Doing`, `Blocked`, `Done`) and a list item per task (`- [ ] title (owner, due 2027-01-18, est 5, labels)`, `- [x]` for done; empty parts are left out), by earliest due then title; then `## Timeline`, one list item per milestone and per task that has a `due`, oldest first (`- 2027-01-18 · task · title · overdue`). `Project.board_md` and `Project.timeline_md` are the two parts. A date is the seat's own calendar day.
- `Project.ics`: an iCalendar (RFC 5545) text with CRLF line ends: a `VEVENT` per milestone of the project that has a `due` (an all-day `DTSTART`, `SUMMARY` `Milestone: <title>`) and a `VTODO` per task that has a `due` (`DUE` as an all-day date, `STATUS` `NEEDS-ACTION`, `IN-PROCESS` or `COMPLETED`). `UID` is the entity id plus `@babyseat`; `DTSTAMP` is the time of the latest change of the project's entities (UTC), not the clock, so the text does not change by itself. Text is escaped as RFC 5545 says (`\`, `;`, `,`, a line break). Not built: the folding of lines past 75 octets.
- **Writing a file is a write of a path:** `Project.export_md = '<path>'` (or `export_ics`) writes the text as the `content` of `fs::File:<path>`, the entity of the graphlink-fs peer (the path is relative to the peer's root, the boot fact `fs_root`; docs/graph-link.md 18b). Nothing else writes a file and the app starts no peer: with no fs peer joined the write waits for one like any write to a peer's entity. The text is the one the getter holds when the path is written, and the path is cleared once written, so the same path can be written again for a fresh export.

(pack: `pm_export.c1f`; tests: `pm_1143.rs`, the text parsed back and the file entity read.)

## GitHub issues (pack `pm_github.c1f`)

A project can be tied to one repository's issues. The tie is an entity, `GithubSync:<name>`:

| property | meaning |
|---|---|
| `repo` | `owner/name` |
| `project` | the project's id (`Project:memo`) |
| `token_env` | the NAME of the environment variable that holds the token (`GITHUB_TOKEN`), never the token: it is sent as the request's `bearer_env`, which the http peer reads from its own environment. Without it the calls are anonymous (public repositories, GitHub's low limit) |
| `api` | the API base, `https://api.github.com` unless it says otherwise (GitHub Enterprise) |
| `per_page` | the page size of a pull, 100 unless it says otherwise (the API's own largest) |
| `pull` | written with any value to ask for a pull |
| `problem` (getter) | why the tie cannot be used: a `repo` that is not `owner/name`, no `project`, a `token_env` that is not a variable name; a refused pull writes it to `refused` and asks for nothing |
| `error`, `pulled` | what the last pull said: the reason it failed, or the count of issues it read |

**Pull.** Writing `pull` asks the http peer for `GET <api>/repos/<repo>/issues?state=all&per_page=<n>&page=1` (a `Fetch` handle, `Fetch:pm-gh:<name>:pull`; docs/graph-link.md 18d), and asks the next page while a page comes back full. Every issue that is not a pull request becomes `PmTask:<project key>:gh-<number>` of the project: `title`, `notes` (the issue's address), `labels`, `owner` (the assignee's login), `gh_number`, `gh_state` (what GitHub said: `open` or `closed`). A closed issue moves its task to `done` and a reopened one to `todo`, through the status door (`to`), so its rules apply (a refusal is on the task's `refused`). The fields are taken the first time an issue is seen; after that only the state follows GitHub, so what the person edited (a title, `estimate`, `due`, `milestone`, `sprint`) stays.

**Push.** A task that has a `gh_number` and a `GithubSync` for its project, when its status becomes `done` while GitHub says `open` (or the other way round), asks `PATCH <api>/repos/<repo>/issues/<number>` with `{"state": "closed"}` (`open` for any status but done); when GitHub answers, `gh_state` is what it says, so a status that came from a pull is never pushed back. A failed push is on the task as `gh_error`.

Not built: a pull of comments, milestones or assignees other than the first; creating an issue from a task; following the `Link` header (a page is asked for while the last one was full); a rate-limit wait.

Tests (`pm_1143.rs`) run the pack on a FAKE peer: the request the seat makes is read from what it forwards to the http peer, and the peer's answer is written on `http::Fetch:<handle>:<n>` the way the link feeds it. No request leaves the machine; the real peer and a real GitHub were not run.

## The standup digest (pack `pm_digest.c1f`)

When the seat starts the app makes `Cron:pm-standup` with the schedule `0 9 * * *` (every day at 09:00, the seat's local time; a Cron that is there is left as its owner set it, so `schedule` and `enabled` are the owner's to change: docs/cliffvm.md, "Cron"). When it fires, the app says the digest in the main chat, the way a goal tells (`Goal.tell`, `membrane/packs/goalgraph.c1f`): a `ChatMessage` of the main chat from `pm`, attached to the chat's `members`. It is not a new route and nothing answers it by itself.

The digest covers the tasks of the projects whose status is `active`: what was finished yesterday (`finished` inside the calendar day before the day of the fire), what is `doing` now, what is `blocked` (with its `reason` when it has one). A section with nothing in it is left out, and a day with nothing in any of them says nothing. Titles are sorted. Example:

```
Standup 2027-01-15
Done yesterday (2): Shipped; Write docs
Doing today (1): Build
Blocked (1): Waits - waiting for the vendor
```

"Yesterday" is the 86400 seconds before the local midnight of the fire (a day with a daylight-saving change is an hour off, as the Cron page says of its own arithmetic). A restart skips the fires it missed, as every Cron does.

## The page: Board and Timeline

Two tabs the app adds to the page (the view-pack contract of `shell_view.c1f`, docs/ui-rebuild-plan.md): `Nav:board` ("Board", order 30) and `Nav:timeline` ("Timeline", order 31). They are page packs of the app folder (they `IMPORT dom`, so the door's `GET /ui/fieldvm` sends them to the page with the barest app's own, and they run in the page's engine): `pm_data.c1f` (the one read both tabs share), `board_view.c1f`, `timeline_view.c1f`. They only read: nothing on the page writes a task (Memo and the person do, through the entities).

- **The read.** While a tab of the app is in front, on the shell's tick (the shell's `status_ms`, 3 s), one `run_cliff` of the door (`POST /mcp`, the call the Now page makes for its state) reads `PmBoard:main.data`, a getter of the seat pack: `{projects, tasks, milestones, sprints}`, one row per entity with its state and the counts the page needs (a task: `id title state owner due estimate labels project milestone sprint blockers reason finished`). The seat makes `PmBoard:main` when it starts. A call still out is not asked again (asked again after 30 s); a failed call is written on the page as a note and the last rows stay.
- **The Board.** One column per status (`To do`, `Doing`, `Blocked`, `Done`), a card per task: the title, then one line of owner, due date, estimate, labels, and the words `overdue` and `blocked by n` (a status is never a colour alone). Cards sit by earliest due, a task with no due after those with one, then by title. A row of buttons above the columns filters by project (`All` and one per project); a click on a card opens the shell's detail panel with the task's fields.
- **The Timeline.** The milestones and the tasks that have a `due`, oldest first, with a line `Now` between what is past and what is coming. A row says its date (the viewer's zone, as the Now page does), whether it is a milestone or a task, its title and its state (`overdue`, `late` for a milestone past its due, `done`). A milestone says how many of its tasks are done. A click opens the detail panel.
- **Look.** The classes are the Now page's palette (`--panel`, `--line`, `--mute`, `--accent`, `--bad`, `--ok`, `--note`: the app's own `<style>` node inside each view draws with them, so the barest app's `ui/app.css` is not shadowed), calm: nothing moves.

Tests: `tests/js/pm_view.test.mjs` (the packs in the wasm engine: the registration, the read, the columns and cards, the filter, the panel, the timeline order and its `Now` line, a failed read, no read while the tab is not in front) and, on the seat side, `pm_1143.rs` (`PmBoard:main.data`).

## Help for Memo

`Help:pm` (`help/pm.md` of this folder; `pm_help.c1f` seeds it) tells Memo the entities, the one status write, what to read and the export, GitHub and standup writes, in tables of writes and reads. It has no code block: the blocks of the barest help are run by `help_1143.rs`, and a table row is not one. The topic shows in the structure banner with the other Help topics.

## Tests

- `seat-tests/tests/pm_1143.rs`: the packs in the host on a fake clock (the entities, the status door and its refusals, every getter on a small graph, the seed, the exports parsed back, the GitHub sync on a fake http peer, the digest), and the whole barest seat with the app above it (the app loads clean, the barest help is unmoved, `Help:pm`, a model's writes). The http peer, the fs peer and the cron peer are not started: the seat's requests are read from what it forwards, and the peers' answers are fed the way the link feeds them (`feed_val`).
- `tests/js/pm_view.test.mjs`: the page packs on the wasm engine.

Not run: a real http peer against a real or local GitHub-like server, a real fs peer writing the exports, a real page in a browser (the view test draws into the engine's DomNodes, not a browser), the app started by `cliffvm run` with a door and a `run_cliff` read of `PmBoard:main.data`.

## Not built yet

- A refusal of a `blocked_by` that makes a cycle; sub-tasks rolling up into a task's status.
- The folding of iCalendar lines past 75 octets.
- GitHub: comments, milestones, assignees past the first, creating an issue from a task, following the `Link` header, a rate-limit wait.
- The seed copying a goal made after the start.
- The launcher naming the app (engine repository), and a dist that ships it.

## The proposals (none is approved)

| what | value |
|---|---|
| the task class name | `PmTask` (the goal graph owns `Task`) |
| the tabs' places | `Board` order 30, `Timeline` order 31 |
| the page's read period | the shell's `status_ms` (3 s), a call out is asked again after 30 s |
| the digest | every day at 09:00 local, for projects whose status is `active`, "yesterday" = the 86400 s before local midnight, sender `pm` |
| the seed of Memo's project | a closed goal is a done task, a parked one is labelled `parked` |
| the next task | `todo`, ready, earliest `due` then id |
| GitHub | page size 100 (the API's largest), `User-Agent` `babyseat-pm`, a closed issue is `done` and a reopened one `todo` |
| the iCalendar | `PRODID` `-//babyseat//pm//EN`, `UID` is the id plus `@babyseat`, a task is a `VTODO` and a milestone a `VEVENT`, `DTSTAMP` the latest change of the project's entities |
| the page's wording | `overdue`, `late`, `blocked by n`, `est n`, the column names |
