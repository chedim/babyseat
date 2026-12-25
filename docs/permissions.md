# Permissions: what a person may do, with groups

Status: **slices 1 and 2 are built** (the `Person` and `Group` entities with the rule, `membrane/packs/people.c1f`; the guard on the MCP door, `membrane/packs/door_tools.c1f`); **the rest is design, not built** (#1143). It is the design of what the operator asked for on 2026-12-24 ("what that person can and cannot do? with groups? like linux?"), and the open decisions are in section 9. A doc says what the code does now; section 1 and the "Built" section below do; everything else on the page does not yet.

## Built: slices 1 and 2 (what the code does now)

- **`Person:<name>`** has `groups` (names), and optionally its own `allow` and `deny` (lists of `{verb, target}`). **`Group:<name>`** has `allow`. The first start makes the three built-in groups when they are absent (a start never resets them): `admin` (`read`, `write`, `run` on `*`), `known` (`read` on the empty target) and `strangers` (`read` and `write` on `Chat:`). They are proposals, not approved (decision 2).
- **The rule** is `Person.reach` and `Person.shut`: the targets a person may read, write or run (their own `allow` and every group's `allow`), and the targets their own `deny` shuts. A call is allowed when one reach target covers the entity id and no shut target does; otherwise it is refused (default deny). A name with no `Person:` entity reaches nothing.
- **Two special targets** (proposals, not approved; a plain prefix cannot say them): the empty target covers the seat's own graph, which is every id with no `::`; `*` covers everything, peers' namespaces included. Any other target is a prefix of the id.
- **The guard** is in the MCP door. The actor of a call is `ChatMessage.acting_for` of the message named by the call's `X-Turn` header; a call with no such message (the page, a token, cron, a watcher) is the owner and is not checked. `entity_read` and `entity_query` need `read` on the id (the query's `name~:` prefix); `entity_write`, `entity_create`, `entity_update` and `entity_delete` need `write` on an id of the seat's own graph and `run` on an id with `::`; `run_cliff` runs arbitrary code, so it needs `run` on `*`. A refused call changes nothing and the reply is `refused: <person> may not <verb> <id> (groups: <groups>); ...`.
- **Not built yet:** the guard on the reactor's own `edit` and `think` writes, a worker acting with the requester's permissions, who writes `acting_for` (slice 3: the speaker on the chat line), introductions, the help topic, the audit view.

## 1. What exists today (verified in the tree)

- **One identity, `admin`.** A valid token or the page's cookie is the admin, whatever its `sub` says; the door replaces `sub` and `name` by `admin` after it verifies the token. There is no person entity and no second tier (docs/auth.md, "No users"). `owner` survives only for graph ownership (docs/c1f-layers.md).
- **The owner has everything the VM can do** (the OS user's reach). Per-token permission scopes ("JWT `scope` claims checked by each adapter against the person at the start of the write's chain") were held for a later release (issue 1044, "Rules (settled)"). **This page is that later release**, with two changes: the permissions belong to groups and not to token claims, and the check is in one place and not in each adapter (decision 1).
- **A person's message** is a chat message born with no `sent_by`; `Chat:main.last_person` points at it (docs/messenger.md). Nothing in it says which person. A reactor reads the last person message; the chat has no speaker.
- **The model's tools** are the field operations: `entity_query`, `entity_read`, `entity_write`, `run_cliff` (`membrane/packs/door_tools.c1f`). A write is a write like any pack's. A peer's namespace is where effects happen (`os::Processes:running.members = ['x']` starts the Process `x`; docs/graph-link.md).
- **The journal** keeps every outside write with the writer that made it (`c_journal`; docs/cliffvm.md), and a refused write leaves a `refused` receipt on the entity. That is the audit trail this design reuses.
- **A peer's token** names one namespace and nothing else (`ns` claim; docs/auth.md). A limited non-human credential (an ESP32, an integration) is a separate design and stays one: nothing here covers it.
- **Voice** is a design (docs/voice-presence.md): the speaker's voice is told apart by a fingerprint, a voice that matches nobody becomes `stranger N` and is untrusted until the admin introduces it, and the first voice the seat enrols is the admin. This page says what those levels may do.

## 2. Goals and non-goals

Goals: (1) a person's words can do only what that person may do, however the words arrive (typed or spoken); (2) permissions are plain: a person is in groups, a group says what its members may do; (3) the owner can always repair a mistake with one write; (4) a refusal says what was missing, in words the person can act on; (5) nothing new to learn for the model: it sees who is speaking and what that person's groups are called.

Non-goals (not designed here): per-entity owner and mode bits like `chmod`; time limits and expiry; delegation ("Ann lets Bob do this once"); capabilities across peers or over the network; limiting a non-human credential (docs/auth.md); nested groups; a second kind of person for the page and another for the microphone.

## 3. The model

**A person** is a `Person:<name>` entity (new class; proposal). Its properties: `name`, `groups` (a list of group names), and optional own `allow` and `deny` lists for exceptions. A person is the same person whether they type into the page or speak into a microphone: a voiceprint (docs/voice-presence.md) is one way to recognise them, and its `person` points here. `Person:` is new because today there is none (section 1); the typed page has one identity, the admin, and stays so until a second way in exists.

**A group** is a `Group:<name>` entity with an `allow` list of permissions. Members are not stored on the group: the person lists its groups, so one write changes one person.

**A permission** is `{verb, target}`:

| verb | means | examples of a target |
|---|---|---|
| `read` | `entity_read`, `entity_query`, and a read in `run_cliff` | `fs::` , `Chat:main` , `Memory:` |
| `write` | `entity_write` of a property of an entity in the seat's own graph | `Chat:main` , `Setting:` , `Person:` |
| `run` | a write into a peer's namespace, which is where an effect starts | `os::` , `fs::` , `http::` |

A `target` is an entity-id prefix as the field spells ids. A permission covers every entity whose id starts with it: `os::` covers every `os::Process:*`. (Decision 5: prefix, nothing cleverer.)

**The rule.** A person may do `{verb, target}` when (a) the person's own `allow` or any of their groups' `allow` has a permission of that verb whose target is a prefix of the entity id, **and** (b) the person's own `deny` has none that matches. Otherwise the answer is no: **default deny**. Only a person's own entry may deny (decision 4): a group only grants, so no group can undo another group's grant and nobody has to learn an order of rules. A group is never inside another group (decision 3).

**The built-in groups** (proposals, each awaiting the operator's yes; names and contents are not approved):

| group | who | `allow` |
|---|---|---|
| `admin` | the first enrolled voice (docs/voice-presence.md) and whoever the owner makes one | everything: `read`, `write`, `run` on the empty prefix |
| `known` | an introduced person | `read` on the seat's own graph, and nothing that is a peer's namespace (decision 2) |
| `strangers` | a `stranger N` voice | `read` and `write` on `Chat:` only: they can talk and nothing else |

What `known` may read, what a stranger may touch, and whether `known` may run anything at all are the operator's to set.

**The owner** is the authenticated door caller (the admin token or the page's cookie): full reach, always, and it does not go through persons or groups. It is the recovery path: one write on a `Person:` or a `Group:` repairs a lockout, and nothing a person's words do can remove it.

## 4. Who is acting

The check needs to know whose words started the action.

- **A chat message carries its speaker.** The typed page is the owner (one identity today). A spoken utterance resolves to a `Person` by voiceprint, or to a stranger. The chat line the model reads says who spoke: `Ann (known): ...`, `stranger 2: ...` (docs/voice-presence.md, section 5).
- **An action is on behalf of a person.** A turn, and a worker started for it, carries `acting_for`, the person of the message it serves. A worker never has more than the person whose request it serves, whatever the worker's own model or peer is.
- **A turn that no person started** (a cron tick, a watcher, the seat's own reflex) acts for the owner, as everything does today. Nothing about unattended work changes (decision 6).

## 5. Where it is checked

In **one place**: where a model's write or read enters the graph. Two doors lead there, and both end in the same guard: the MCP tools (`membrane/packs/door_tools.c1f`) and the reactor's own `edit` and `think` writes (docs/reactor.md). The guard is a pack rule and reads the `acting_for` of the turn; the effect, the peer, and the stdlib packs do not check anything (decision 1: not "each adapter", as issue 1044 said, because a second place to forget is how a hole is made).

A refused call changes nothing and answers with a true reason that names what was missing and how it is repaired:

`refused: stranger 2 may not run os::Process:uname1 (groups: strangers); the admin can add them to a group that allows run on os::`

The person never sees that text raw: the chat's last step words it from the refusal note (docs/reactor.md, the chat stage), the same way every failure reaches the person.

## 6. What the model sees

The prompt names the speaker and their groups, and nothing more: `Ann (known)`. It is not told the lists. When it needs them (to say what Ann may do, or to propose a change), it reads `Person:Ann` and the groups' `allow` with `entity_read`; the help page says so. The prompt stays small and the rules stay in the graph, where the guard reads them.

## 7. How a person changes groups

By a write on `Person:<name>.groups`, and the guard decides who may do it like any other write: only the `admin` group and the owner have `write` on `Person:` and `Group:`. The introduction in voice (docs/voice-presence.md: "this is Ann") is such a write, made by the admin's words. It moves a stranger to `known`, or to any group the admin names. A stranger or a `known` person asking for it is refused by the same rule. Forgetting a stranger (delete the voiceprint and the person) is a write too.

## 8. Storage and audit

Persons and groups are entities of the seat's graph: stored and journalled like any entity, exported with the graph, replayed from the journal. The audit is the journal that exists: who wrote what (the writer), and the `refused` receipt on a denied write. A view over those rows answers "who asked for what, allowed or denied" and adds no store of its own. A permission change is an ordinary write and is in the journal with its writer.

## 9. Open decisions for the operator

Each is a proposal, not approved; my pick is first.

1. **Where the check lives.** Pick: one guard where a model's write or read enters the graph (the MCP tools and the reactor's writes). The alternative is each adapter, as issue 1044 had it: more places to get wrong, and a peer written by someone else is trusted to check.
2. **What `known` may do at the start.** Pick: `read` on the seat's own graph, nothing in a peer's namespace (no commands, no files). Widening is one write on the group, so the start can be tight.
3. **Nested groups.** Pick: none. A person has a list of groups; a group has a list of permissions.
4. **Deny.** Pick: allow-only on groups; a person's own entry may also deny, and a deny always wins over any allow. No order of rules.
5. **The target syntax.** Pick: an entity-id prefix. A write into a peer's namespace (`os::`, `fs::`, `http::`) counts as `run`; every other write is `write`. The alternative is each pack declaring which of its writes are effects, which is exact but needs every pack to say so.
6. **Does the unattended work act for the owner?** Pick: yes (section 4), because that is what it does today and changing it would break the cron and the watchers. The alternative is a group for unattended work.
7. **Whether to map persons onto Linux users (section 12).** Pick: later, after the seat-level slices. It is a second layer and carries a real risk, so it is a deployment decision.
8. **Where recall is scoped by who asks (section 13).** Pick: in the recall query's scope, with the guard as the second check.

## 10. Risks, said plainly

- **The first voice is the admin** (docs/voice-presence.md). The first voice heard after an install may not be the installer; the owner can move the admin with one write, and the voice design has a setting that holds the first voice at "unconfirmed admin" (no powers) until the owner confirms it.
- **A spoken instruction is text.** A person's words, and anything they read aloud or a television says, are not commands by themselves: what they may cause is what the speaker's groups allow, and an unknown voice is a stranger. The guard is what makes that true; the model's good manners are not.
- **The guard is only as complete as the doors it covers.** A third way for the model to write into the graph that skips the two doors is a hole; build slice 2 lists the doors and has a test per door.

## 11. Build order, smallest slice first

Every slice is docs first, then a failing functional test, then the c1f. None is started.

1. **`Person` and `Group` entities and the pure rule** (a getter: person, verb, target -> allowed or the reason). Tests: a person in `known` may read and may not run; a deny beats an allow; no groups means no; the owner is always yes; a stranger reads and writes `Chat:` only.
2. **The guard on the two doors.** Tests: a stranger asks the model to run a command -> the write is refused with the true text and nothing runs; a known person reads a file -> allowed; a worker serving a stranger cannot run a command either; a turn with no person (cron) acts for the owner and is unchanged. A test per door, so a new one cannot skip it.
3. **The speaker on the chat line.** The page's message is the owner's; an utterance resolves to a person (needs voice presence's identity). Tests: the same person typed and spoken has one set of groups.
4. **Introductions and recovery.** Tests: the admin introduces a stranger and the stranger's group changes; a known person's introduction is refused; the owner repairs a lockout with one write; nothing in a person's words can remove the owner's reach.
5. **The model's help** (`entity_read Help:permissions`): what the speaker's name and groups mean, how to ask for a change, restraint. Every code block in it is a test (`help_1143`).
6. **The audit view** over the journal. Test: a denied call and an allowed one both appear with their writer.

Slices 1 and 2 must exist before voice presence's `stranger` level means anything: until they do, a stranger's words are only labelled, not limited. Slices 7 and 8 (homes, recall scoped by who asks) are late and are in section 13; the Linux-user mapping is section 12.

## 12. Optional later slice: persons as Linux users (design, not built)

An idea of the operator's (2026-12-24): in `os` mode, a command that a person's request makes the os peer run executes **as the Linux user mapped to that person**: the admin as a real user, a `known` person as a limited user, a stranger or anyone unmapped as `nobody`. The seat's check (sections 3 to 5) stays the first layer; Linux becomes a second one, so that even if the seat's check were fooled the operating system still refuses. The same could go for the fs peer, where it makes sense.

- **The mapping** is a table, person to Unix user, stored in the graph and written by the admin (a `Person:<name>.unix_user`, or a small `UnixMap:` entity; the shape is open). A person with no entry runs as `nobody`.
- **The peer must be privileged** to switch users per command: root, or the capabilities to set the user and group ids (`CAP_SETUID`, `CAP_SETGID`). That is the cost: a privileged peer that is compromised has a larger blast radius than an unprivileged one. It is a deployment decision with real risk, for the operator to approve, and not a default.
- **No sudo for the operator.** The route is a systemd unit set up once by the installer or deploy script (the Legion's deploy script, docs/memo-on-legion.md) that gives the peer exactly those capabilities, and the peer drops privileges for each command. Nobody is asked to run a root command by hand.
- **Where it works:** on a Linux host with a privileged peer (the Legion). **Not on the Mac's own os peer**, which runs as the logged-in user and cannot switch users.
- **A failure to switch refuses the command.** It never falls back to running as root, or as the peer's own user.
- **It adds no permission of its own.** The Unix user's files and groups are the operating system's, set by whoever set up the host; the seat only chooses which user a command runs as.

Decision 7: whether to do it. Pick: later, after slices 1 to 4, and only on a host the operator is content to give a privileged peer.

## 13. Optional later slices: a home for each person (design, not built)

An idea of the operator's (2026-12-24): each person gets a home, where their files and what the seat knows about them are kept. All of it is a flagged proposal and comes after sections 3 to 5 and, for the folder part, after section 12.

1. **A folder on the machine where the fs peer runs.** One per person, `<fs root>/home/<name>/` (the fs peer's root, the `--root` it is started with, decides the real path; the seat only names a path under it). It is made **when a person is introduced**, never for a stranger. With section 12 the folder is owned by the person's mapped Unix user, mode `0700`, and the admin reaches it through the `admin` group's permission on the fs peer's namespace. Without section 12 the folder is plain, and the seat's check is the only guard.
2. **A subtree in the graph.** `Person:<name>:...` entities hold what the seat knows about the person: notes, preferences, their voiceprint. They belong to the person's entity: they travel with it in an export, and they are deleted with it on forget.
3. **A shared folder per group.** `<fs root>/shared/<group>/`, readable and writable by the members of the group, as the group's permissions say. It follows the same rule as everything else: a permission on `fs::` and a path.
4. **Recall scoped by who asks.** When a person asks, the seat recalls that person's notes and the shared notes of their groups, and never another person's private ones. This is a new recall rule, and **where it is enforced is an open decision (8)**: in the recall query's scope (the query only ever sees what the asker may read), or in the tool layer (the guard of section 5 refuses the read). The recall rules stand: it is by meaning and by who is asking, never a match on the shape of a sentence (docs/recall-tool.md).
5. **A stranger has no home.** A stranger's data (their utterances' text, their notes) live in a temporary area, and `forget stranger N` removes it; an introduction moves what is worth keeping into the new person's home, the admin saying so.
6. **Deleting a person is an explicit admin action** that says what happens to their files (keep, hand over to the admin, or remove). It is never automatic, and the guard refuses it for anyone else.
7. **The Mac's own fs peer** has one root and cannot switch users, so per-person Unix ownership needs the privileged peer (the Legion). On the Mac the homes are plain folders and the seat's check is all there is.

Decision 8: where recall is scoped. Pick: in the recall query's scope, so a private note is never in the candidate list at all (a refusal after the fact would still have read it into a prompt); the tool layer's guard stays as the second check.

**Later, potential feature (an idea of the operator's, 2026-12-24; not designed further, not built): the speaker's identity as a recall key.** The voice fingerprint (`vec`, docs/voice-presence.md) is a different space from text meaning, so it is never compared with the text embeddings. It resolves to a person (or a stranger), and recall then filters or boosts by that person: "what did Ann say about the boat?" is the text's meaning plus "the speaker is Ann". For that, a heard utterance is stored tagged with who said it. A "who said this?" lookup could also match a new utterance to past ones by voice, for example to merge two strangers who turn out to be one person. The fingerprint carries identity, not tone or mood: mood from speech would need a different model. Privacy: a stranger's vectors in recall follow the same retention clock and the same forget rule as the voiceprint (docs/voice-presence.md), so `forget stranger N` removes them from recall too.

Build slices 7 and 8 (late; docs first, then a failing scene, then the c1f):

7. **Homes and the graph subtree.** Scenes: introducing Ann makes her folder and her `Person:Ann:` subtree and a stranger gets neither; the admin reads Ann's folder and Bob (known) is refused; `forget` of a stranger removes the temporary area and nothing else.
8. **Recall scoped by who asks.** Scenes: Ann's private note is not recalled when Bob asks (not in the candidates, not in the prompt) and is recalled when Ann asks; a note shared to a group both belong to is recalled for both; a stranger recalls nothing private; deleting a person states and does what the admin chose with their files.
