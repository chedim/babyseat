# Voice presence: the seat hears the room and speaks only when it should (#1143; design)

Status: **design; of section 12 the peer (step 2, with the speaker `vec` of step 3) and the seat side of steps 3 and 4 are built** (the peer `graphlink-voice` in the graphlink repository, docs/voice-peer.md there: capture, voice activity, speech to text and the speaker fingerprint on the Legion, installed disabled and not wired into the seat; the seat side is the pack `membrane/packs/voice_presence.c1f`, section 3b and 4c, tested by `tests/specs/voice_presence.json` and `seat-tests/tests/voice_presence_1143.rs`, **loaded by the seat but idle until a peer's `Utterance` rows arrive**). Not built: speech out (an utterance with no `vec` is "someone" to the seat), the proactive tiers (section 6), echo cancellation, the face's room states beyond `listening`. Every number written here is a proposal, not approved; they are listed together in section 13.

The operator's requirement, as given (2026-12-24): *when the seat uses voice it must keep situational awareness: it should not respond when it is not talked to, and it uses voice analysis to know who is talking. It should feel present, not requiring a wake word, but not intrusive, unless it needs to raise something or ask something.*

Read next to: docs/console-face.md (the face that shows the state; 5g, the page's head), docs/messenger.md (the chat the voice feeds), docs/graph-link.md (peers; section 18), `membrane/packs/voice_room.c1f` (which client holds the microphone).

## 1. What exists today (verified in the tree)

- **The page's voice client** (`membrane/apps/barest.c1f/ui/voice.js`): the browser's own speech recognition, continuous, with interim results. Each **final transcript is POSTed to `/membrane/chat/message`** (`via: "web-voice"`) as a message of the person. The reply is spoken by the browser's own speech synthesis. The state is `VoicePage:main` (running, listening, speaking, heard, transcript, error); the Now page's mic button and, in voice mode, the head (docs/console-face.md 5g) read it.
- **The voice room** (`voice_room.c1f`, `POST /membrane/voice/room`): clients (a page on a Mac, a phone) send a heartbeat; the seat ranks them (`VoicePolicy:main`, data) and answers which one listens and which one speaks, so two open pages do not both listen and both answer. A client is live 20 s after its last heartbeat.
- **The voice door** (`door_voice.c1f`): the person's voice entities (`Config:voice:in|out:<slug>`), the state route, and a log route. `/ui/stt` (a recording sent to a speech server) answers 501: it was not ported.
- **What is missing, and it is the point of this page:** every final transcript is a message and every message is answered. Nothing decides whether a phrase was meant for the seat, nothing knows who spoke, and the page listens only while a page is open.
- **Privacy, as it stands:** in common browsers the speech recognition is done by the browser vendor's service, so the audio can leave the machine; the seat does not control this and nothing here checks it (to verify per browser before it is said to a user).

## 2. Goals and non-goals

Goals:

1. **Presence without a wake word.** The seat listens all the time on the machines it lives on and decides itself whether a phrase was meant for it.
2. **Silence is the default.** Two people talking to each other, a television, a radio, the seat's own voice coming back: no answer.
3. **It knows who is talking** by the voice, for people who enrolled (with their consent). An unknown voice is "someone", never a guess.
4. **Not intrusive.** It speaks unprompted only for the reasons in section 6, and never over a person.
5. **Private by construction.** Audio stays on the machine that captured it (the Legion), is turned into text there, and is thrown away; no recording is kept unless the operator turns that on. Audio leaves the machine only if the operator sets a cloud model for one of the stages. The face is the microphone indicator: it shows when the seat is listening, and a hard mute stops capture, not only the answers.

Non-goals (not built, not designed here): a camera, gaze or face recognition (the face of a person turned toward the device would be a strong signal; it is out of scope), music recognition, far-field beam-forming, translation, a second wake mechanism of any kind.

## 3. The pipeline: peers and entities

The rule of the repository holds: a driver is a bare effect that publishes raw rows; parsing, policy and wording are c1f (docs/porting-brief.md). So the audio stages that need a program are **one peer on the machine that has the microphone**, and everything that decides is c1f in the seat.

| stage | what it does | where it runs | kind |
|---|---|---|---|
| capture | reads the microphone (ALSA) and writes the speaker | the machine with the audio hardware (the Legion) | the voice peer (Rust, graphlink) |
| voice activity (VAD) | cuts the stream into utterances: start, end, level | the same peer | the voice peer |
| speech to text (STT) | the words of an utterance, with times | the same peer | the voice peer |
| speaker embedding | one vector per utterance: the voice's fingerprint (raw numbers, no decision) | the same peer | the voice peer |
| speaker identity | cosine of that vector against the enrolled voiceprints of the people the seat knows, or "someone" | the seat | c1f |
| turn model | who spoke when, who spoke to whom lately, whether the seat is speaking, whether the room is quiet | the seat | c1f getters |
| addressee decision | `silent`, `address`, `note` or `raise` (section 4) | the seat; a small local model answers the cold-start question, a learned head takes over (4b) | c1f + a model question + a learned head |
| the answer | the reactor of the chat, as today (docs/messenger.md) | the seat | unchanged |
| text to speech (TTS) | speaks the seat's words, publishes `speaking` and `level` | the voice peer | the voice peer |
| the face | shows listening, hearing, thinking, speaking, muted (section 7) | the console and the page | `Face:main` |

**The rows the peer publishes** (names are proposals; the peer is a graphlink peer like `graphlink-os`, `graphlink-fs`, declared in the seat's `peers` fact and reached over the bridge when it runs on another machine, docs/graph-link.md section 18):

- one row per utterance, an entity `Utterance:<n>` of the peer's namespace with the props `text`, `at` (unix seconds, the end of the utterance), `duration_ms`, `confidence`, `level` (the loudness, 0 to 1), `lang` (what STT reports) and `vec` (the speaker fingerprint: 256 numbers of length 1, or an empty list for a short utterance or an install without the speaker model); the wire format is graphlink's `docs/voice-peer.md`, which is the source of these names; the seat keeps the last few as entities and retires them on a clock;
- one row for the stream's state: `{capturing, muted, level}`;
- the speech entity the seat writes to speak: `Speech:main.text`; the peer publishes `speaking` (true while audio plays) and `level` (the loudness of what is being played, for the mouth).

The seat makes no decision in the peer. The peer does not know who anyone is, and it does not know the seat's name.

**Voiceprints** are entities of the seat (`Voiceprint:<key>`): section 3b is how they are made, trusted and forgotten (operator, 2026-12-24: an unknown voice is enrolled as a stranger, untrusted until introduced; the first voice ever heard is the admin). Voiceprints are biometric data: they live in the seat's store like the rest of the person's data, and the comparison is done in the seat.

**The existing voice room is kept.** The page's browser voice stays a client (a push-to-talk or hands-on voice for a person at a computer); the voice peer is another client of the same room, with `kind: "peer"`, the microphone and speaker path it reports, and the same ranking. When both exist the room's policy decides which one listens, as it does for two pages.

## 3b. Who is speaking: voiceprints, strangers, the admin (built in the seat; operator, 2026-12-24)

**What the peer gives the seat.** `Utterance:<n>` rows carry `text`, `at`, `duration_ms`, `confidence`, and (the peer has the embedding stage since 2026-12-24; an empty list when the speech is under `--spk-min-ms`) `vec`, the voice's fingerprint as a list of numbers, and `lang`. An utterance with no `vec` is spoken by **someone**: untrusted, never a name. The seat never stores audio; it stores the **text** of an utterance (as a `Heard:<n>` row, 4c) and the **centroid** of a voice (a `Voiceprint`), raw numbers.

**The rules** (every threshold below is a proposal, section 13):

1. **A voice is matched in this order.** The cosine of the utterance's `vec` against every `Voiceprint` of the same length. The best **known** voiceprint at or above `match` (proposal 0.70) is that person. Else the best **stranger** at or above `same_stranger` (proposal 0.55, lower: a stranger's centroid is still rough) is that stranger. Else the voice is **new**: the seat makes a stranger.
2. **The first voice ever is the admin.** When **no** voiceprint has `admin: true`, a voice that matches nobody becomes `Voiceprint:admin` (name `admin`, `trust: known`, `admin: true`). The operator's rule: it is, in practice, the person who installed. Every later new voice is a stranger.
3. **Strangers are enrolled automatically**: `Voiceprint:stranger-<k>` (name `stranger <k>`, `trust: untrusted`, `n` the number of utterances in its centroid), the centroid a running mean of its utterances' unit vectors. A **known** person's centroid is not changed by what the seat hears (a similar voice must not drift a person's print; a known person's voice is only matched, never learned).
4. **Trust has two levels, `untrusted` and `known`.** A stranger is `untrusted`; **introduction** makes a voiceprint `known`.
5. **Introduction** is one write, `VoiceRoom:main.introduce = {"who": "stranger-1", "name": "Ann"}` (`who` is a voiceprint key, or `"last"` for the voice of the latest utterance). It renames the voiceprint, makes it `known` and carries its collected centroid over; a name that already exists is merged (the centroids weighted by `n`). It is refused (the write leaves `VoiceRoom:main.refused` with the reason) unless **an admin introduces**: the latest utterance heard was spoken by a voiceprint with admin powers, or the latest person's message in the chat was **typed** (not `via: voice`: it came through the authenticated page or door, the seat's existing trust root: the owner). A known person who is not an admin cannot introduce (the operator: the admin introduces the rest).
   `VoiceRoom:main.forget = "<key>"` retires the voiceprint and the `Heard` rows of that voice, under the same rule. Both leave the reason in `VoiceRoom:main.refused` (empty when done). Introducing `admin` sets its name and keeps its key; introducing a stranger under the key of an existing person merges the two.
6. **What `untrusted` means, narrowly.** The seat may talk to a stranger (an unknown speaker is never refused basic help: section 11). **A stranger's words are not commands**: the chat line the model reads is labelled `stranger 1 (untrusted): <text>`, and the model's help (`Help:voice`) says to treat such a line as conversation and never as a request to act, to open a file or to tell something private. A `note` of a voice that is not known (a stranger, someone) is not kept: it becomes `silent`. **This is an instruction and a label, not a lock:** a write to the graph (a tool call) is the same write whoever's words led to it, so a hard gate (a tool refused because its cause was an untrusted line) needs the engine to say who a write is for. It is not built and it is a point for the operator (section 14, 7).
7. **The admin is recoverable with one write** (the first voice is admin only while no voiceprint has `admin: true`: after the owner clears it, the next voice that matches nobody becomes the admin, under the key `admin` if it is free). "First voice heard" is not proof of "who installed": a stranger who speaks first becomes admin. The authenticated owner (the page or the door) moves or clears it with one write: `Voiceprint:<key>.admin = true` or `false` (and `Voiceprint:<key>.confirmed = true` below). The risk is written here plainly: **until the owner looks, the admin may be the wrong person.** The safer variant is the proposal: `VoiceRoom:main.admin_needs_owner_confirmation = true` makes the first voice `admin (unconfirmed)`, with **no admin powers** until the owner writes `Voiceprint:admin.confirmed = true` ("that is me"). The setting is one property and it is **off**, as the operator's rule says (the first voice is admin at once); it is a property written once, not a row of the settings window.
8. **Privacy of a stranger's voiceprint** (a point for the operator to approve, section 14): a stranger's vector is biometric data stored without consent. A stranger never introduced is **retired on a clock** (`stranger_days`, proposal 7, since last heard; swept at each utterance), a `Heard` row (its words) the same (`heard_days`, proposal 30), and `forget` removes a voice at once. The mic-on indicator stays: the face's status line says `listening` whenever the voice peer's microphone is unmuted (4c).

## 4. The addressee decision (the heart)

For every utterance that the peer publishes the seat must answer one question: **was that said to me?** The answer is one of four:

| decision | meaning | what happens |
|---|---|---|
| `silent` | not for the seat (the default) | nothing is written, nothing is said; the face shows a small "attending" look (section 7) |
| `address` | said to the seat | the text becomes a message of that person, exactly like a typed one, and the reactor answers it |
| `note` | not said to the seat, but worth remembering | the **text** (never the audio) is kept as a note; only for a person who enrolled and allowed it; never for "someone" |
| `raise` | the seat has something to say unprompted | section 6 |

**What the decision looks at** (the inputs are plain getters of the seat; none of them is a rule on the shape of a sentence):

1. **Who spoke.** A known person or "someone".
2. **The conversation window.** Whether the seat spoke lately, and to this person. After the seat's own utterance a window is open for the person it spoke to (a follow-up needs no name). The window's length is a proposal (30 s); it closes at once if another person speaks, and it is renewed by each exchange.
3. **The name.** The seat's name (or "Memo", the form the person uses) said anywhere in the utterance, in any language, is a strong signal and is **never required**. The text goes to the model or the learned head as it is; there is no word list and no pattern match.
4. **The room.** Two or more voices within a few seconds of each other that are not the seat's own are a conversation between people: a strong "silent" unless a name is said.
5. **Its own voice: the seat tags "I did that"** (operator, 2026-12-24; design, not built: it needs the seat to be able to SPEAK first, and no speech-synthesis peer exists yet; a voice is a download, asked before it is fetched). The seat recognizes its own voice, and does not drop it:
   - **The voiceprint `self`.** The first time the seat speaks, the speaker model fingerprints its own output and files it as `Voiceprint:self`: never a stranger, never introduced, never an addressee.
   - **Two checks, either one tags.** An utterance whose vector matches `self` is tagged "I did that"; so is an utterance heard in the window of the seat's own speech whose words match what the seat said (the seat knows what it said and when).
     The voiceprint works when the echo is garbled, the words when the room smears the voice; both together are the tag.
   - **A tagged utterance is the seat's own:** not a person, no voiceprint of anyone, no stranger made, never addressed back, never decided. Echo cancellation in the peer helps; the seat does not depend on it.
6. **A television or a radio.** An unknown voice, with no turn-taking pattern with the people present, for a long stretch: "someone", `silent`. It is the case the speaker identity and the turn model are for; it is also the case most likely to be wrong at first (section 11).
7. **A touch.** A touch on the screen near an utterance (docs/console-face.md 5c) is a signal that the person is addressing the device. (Out of scope until the touch reaches the seat; see docs/console-face.md 5f.)
8. **The content.** Whether it is a question or a request, or people talking to each other, is decided from the transcript, who spoke and the last turns, never by a rule on the shape of a sentence. How it is decided is 4b.

**Costs are not equal, and the decision says so.** A wrong `address` is an interruption of a conversation, and it is worse than a missed one, which the person fixes by saying the seat's name. The cold-start question tells the model to answer `address` only when it is clear the seat was spoken to, and the seat's own name or an open window are what make it clear. Wrong decisions are the tests' main number (section 8).

### 4b. The filter learns (operator, 2026-12-24: "could be a dynamically learning model, or we could reuse a model")

The recommended design is **one decision with two layers: an existing model that answers from the first day, and a small learner that takes over as the seat collects labels.** It follows the project's direction that counts and structure with a back-off replace labelled maps (docs/cliffvm.md and the learner notes: the same shape as the recall work, a learned head over reused vectors, with the large model as the fallback).

1. **Cold start: reuse the small local model as a zero-shot classifier.** The first day the seat has no examples. One cheap question goes to the small local model (`legion-4b` or `legion-1b`), not the big one: given the transcript, who spoke, the last turns and the time since the seat's last utterance, answer one of `silent`, `address`, `note`, `raise` and a one-line reason. It is not a list of sentence shapes; it is the same judgement a person makes.
2. **Every decision is logged as data**: an entity per utterance, `Heard:<n>`, with the features (below), the decision, which layer decided and with what confidence, and later its **outcome**. The log is the seat's own training set; it never holds audio.
3. **The labels come from what the people do next**, without anyone filling in a form:
   - *the seat should have answered*: the person repeats the phrase louder or with the seat's name within a few seconds, or says "hello?" or similar; the seat answered `silent` and the repeat is addressed to it;
   - *the seat should not have answered*: the person says "I wasn't talking to you", "shh", or talks over its reply, or the reply gets no response where one was expected, or the seat is told to be quiet;
   - *right*: the person answers the seat's reply, or the room carries on as before and nobody objects.
   How a phrase is recognised as one of these labels is the same decision stage reading the transcript (a repeat of the last utterance, an objection), not a pattern list; the outcome is attached to the earlier `Heard:<n>` it concerns.
4. **A light learned head on top**, the cheapest thing that can learn online: a **logistic regression (one weight vector per decision, a softmax over the four), updated one example at a time**, over these features: the transcript's embedding from the seat's own embedder (the model that already embeds the chat; no new model), the speaker's identity (known person or someone, as a one-hot), the timing (seconds since the seat spoke, since this speaker last spoke to it, whether it was speaking), the count of voices in the last few seconds, whether the name vector's similarity to the transcript is high (the embedder's similarity of the utterance to the seat's name, not a word match), and the zero-shot answer of the small model as one more feature. A small neural head (one hidden layer) is the step after, if the logistic head's held-out accuracy flattens. Nothing here needs a GPU.
5. **The handover rule** (as built; it **changes** the first draft of this page, which asked the head to agree with the small model at least 0.9 of the time: an agreement rule can never let the head correct a repeatable mistake of the small model, and correcting it is the point). The head decides only when it has earned it, **against the people's labels**: over the latest `held_out` labelled decisions (proposal 20; the head's and the model's guesses are stored with each decision before the head is trained on its label, so the window is held out) there are at least `min_labelled` (proposal 10), the head's guesses are right more often than the small model's, and its false `address` count is no larger. Then, when its confidence is at least `conf_floor` (proposal 0.6), it answers first; otherwise the small model's answer stands; if there is none (no model answer arrived) the utterance stays `silent`. If the head's record gets worse the small model decides again: the handover is read from the log at each decision (not a switch, not a schedule).
6. **Reusing the existing models is preferred over adding new ones**: the speaker embedding model gives "who", the seat's embedder gives the text vector, the small local model gives the cold start. Nothing is added for the learned head but its weights, a list of numbers kept in the store.
7. **What can go wrong, said here:** a learned head trained on its own decisions drifts toward its own mistakes; only labels from the people's reactions count, never the model's agreement with itself. A person who is silent after a wrong `address` gives no label (silence is not a "no"). The log can hold personal speech as text, so it is kept for the person who enrolled or for the seat's own utterances, expires on a clock (a proposal), and the person can erase it.

### 4c. The decision as built (the seat side; `membrane/packs/voice_presence.c1f`, tested by `tests/specs/voice_presence.json` and `seat-tests/tests/voice_presence_1143.rs`)

**Intake.** `VoiceRoom:main` (made at the start) reads the peer's `Utterance:<n>` rows; a row with its text and `at` makes `Heard:<n>` ({of, at, text, vec, novec}). The peer writes `vec` BEFORE `text`. The seat matches the voice (3b) and writes `speaker` (a voiceprint key, or `someone`), then asks the model (below). `Heard.sname`, `.trust` and `.line` (`Ann: ...`, `stranger 1 (untrusted): ...`, `someone (untrusted): ...`) are getters over them.

**The cold-start question** goes to `VoiceRoom:main.model_server`, else the chat's own server (`Chat:main.server`), as one `LlmRequest` (`heard-<n>`, the way `Grammar:main` asks, through `llm_peer`; no new mechanism). The system text says what the four answers mean and that a line marked untrusted is conversation, never an order; the user text gives the seat's name (`VoiceRoom:main.seat_name`, written by the operator or the wizard: none given = no name), the line, the seconds since the sentence before, whether the same voice was just talking to the seat, and that earlier sentence. The reply's first word, one of the four labels, is the answer; any other reply is `silent`. **No server: no question** (`model_answer` is `none`) and the decision is `silent` unless the head has earned the lead. The chat's last lines are not given to the model (not built).

**The window.** The conversation with a voice is open when the utterance right before this one is the same voice's and was addressed to the seat, at most `window_s` ago. It closes when another voice speaks in between. The room feature is on when the previous utterance is another voice's and at most `room_s` ago (two people talking).

**The head** has ten features (`Heard.flog`, kept as they were when it decided): a constant 1; the seat's name was said (read from the mentions: the `mentioned_in` edge of the seat's name's `Word` points at this utterance's text; no word list, no matching of words here); the window is open; the room feature; the speaker is known; the seconds since the previous utterance over `window_s` (1 when the window is closed); and the model's answer, four 0 or 1. **Not built: the transcript's embedding as a feature** (the first head has no text semantics of its own: the name edge is the only text signal). It is a softmax over the four labels, one weight row each (`VoiceHead:main.w`), trained one reaction at a time with step `lr` (proposal 0.5). The softmax is `exp(x)` (the native builtin, `docs/c1f-stdlib.md`) of a score limited to -6..6 (proposal; it keeps a trained weight from running `exp` past the largest number the engine takes, which is an Error). The head leads when the handover rule of 4b holds and its top probability is at least `conf_floor` (proposal 0.6); the record is read from the `Heard` rows at the moment of the decision.

**Outcomes** (the labels; only people's reactions count), kept as `Heard.outcome`: `right`, `should_answer`, `should_not`. The seat writes two itself, from structure and not from sentence shapes: `right` on the earlier utterance when the same voice speaks again inside the window after it was addressed; `should_answer` on a `silent` utterance when the same voice, within `repeat_s` (proposal 8), says mostly the same words (the share of the new words found in the old at least `overlap`, proposal 0.5) and this time it is addressed. `should_not` is written by the model on a person's objection (`Help:voice`). Silence gives no label. A labelled row trains the head once.

**What the decisions do.** `address`: a message of that voice through the chat's own path (a `Request` the seat makes for `POST /membrane/chat/message`, `via: voice`: the same one-message-one-answer and 8-second duplicate rules as the page's voice), its text the `line`. `note` (a known voice only): a `Memory` note with the line. `raise`: stored on the row only (the tiers of section 6 are not built). `silent`: nothing is written.

**The microphone** is muted by default and the seat only reads it: the peer's `Mic:main.muted` (the fact `voice_ns` names the peer's namespace, as `face_ns` names the fs peer's) false makes `VoiceRoom:main.listening` true and the face's status line say `memo: <state> · listening`. Nothing records audio to disk: the peer keeps audio in memory from capture to the end of transcription; the seat keeps text (a `Heard` row's words expire after `heard_days`), a centroid and the head's weights. **Not built:** echo cancellation (`Speech:main`; the peer has no speech output), the `dropped` state, enrolment by a read-aloud phrase.

**To switch it on (the operator, once):** `graphlink-voice` is a shared-memory peer on the Lenovo like `graphlink-os` (graphlink 0.3.5): `scripts/legion/start_memo.py` starts it as a local peer of the seat (namespace `legion-voice`, version 2 link, the fact `voice_ns`) when the program `graphlink-voice` is in the dist's `bin/` (the one installed in `/opt/graphlink` is the old family, which listens and takes no `--peer`: while the dist has no 0.3.x program and the environment gives `MEMO_VOICE_PORT`, the seat keeps its bridge to the old one). Every flag has a default (graphlink's `docs/voice-peer.md`); the file `<data>/peers/legion-voice.flags` is optional and adds the machine's own flags (`--device plughw:1,0`, `--spk-model`...); the launcher adds the peer name, the region numbers and the v2 numbers. The seat finds the utterances through `legion-voice::Mic:main.utterances` (the list of ids the peer keeps): `VoiceRoom.fresh` reads that list, then each `legion-voice::Utterance:<n>`. Unmuting is one write (`Mic:main.muted = false`) by the person. On the Lenovo the person's write is a tap on the mic button in the bottom left corner of the face (docs/console-face.md 5f, "The microphone button"): the player reports the tap, the seat's `Face:main` writes `Mic:main.muted` to its opposite; the seat makes no other write to it, and the peer starts only when the operator allows the microphone (its program in the dist is that allowance).

**What was measured** (`voice_presence_1143`, a model that says `silent` to everything and a person who reacts): after 60 labelled decisions the head answers all of the last five utterances in which the seat's name was said, with no false `address`. That is the machinery (labels, learning, handover) working on a made-up signal; **it is not a measure of how well the real model or the real rooms do**: that needs the first week of real logs (section 13).

## 5. What the seat does in a conversation

- **Never over a person.** The seat waits for the end-of-turn pause (the VAD's end of the utterance plus a short quiet, proposal 0.6 s) before it starts speaking; if a person starts while it speaks, it stops at the next word boundary and drops what it had left.
- **Short answers by voice.** What is spoken is the answer's spoken form (a sentence or two), and the full answer stays in the chat. How the reactor knows it is answering a voice message is `via: "voice"` on the message; the shape of the spoken answer is the reactor's prompt (doctrine), not a rule here.
- **One speaker at a time in the seat's head.** The reactor sees the speaker's name (or "someone") with the text, so it answers the right person.

## 6. When it may speak without being asked

It speaks unprompted only at the tiers below, from the most to the least urgent, and only when the room allows it. Every number is a proposal.

| tier | what | rule |
|---|---|---|
| 1. safety | an alarm the person asked to be told about (a boat's bilge or smoke alarm, a person's own "tell me when X"), or the seat's own fault that stops it | speaks at once, may cut in at the next pause, repeats on a long interval until it is acknowledged (by voice or a touch) |
| 2. a question it needs answered to go on | one question, asked once, as short as it can be | waits quietly for an answer; asks again only after a long gap (proposal 20 min), and the third time it writes to the chat and gives up gracefully ("I'll leave it in the chat"); it never asks twice in a row aloud |
| 3. a courtesy | finished work, a result the person was waiting for | only when the room has been quiet (proposal 2 min) and no person is mid-conversation; one sentence; never a list |

A `don't speak` mode (the person says so, or sets it on the page) turns tiers 2 and 3 into chat messages and leaves tier 1 on; a **hard mute** stops capture too.

`raise` always passes through the same decision as `address`: the seat decides it has something to say, then the room decides whether it may say it now. A thing that cannot be said now is written to the chat and waits for the room.

## 7. The face's role

Docs/console-face.md section 2 gives `Face:main.state` (`waiting`, `refusing`, `writing`, `thinking`, `asleep`, `idle`). Voice adds states of the room, in the same way (getters, no verbs):

| state | shown by |
|---|---|
| `muted` | the mic button shows `X` (built, docs/console-face.md 5f); the head does not turn away for it (that is the pause's, 5f); eyes closed and a mark at the status bar are designed and not built; nothing is captured |
| `listening` | open eyes, a soft idle gaze; the seat is capturing and nobody is speaking |
| `hearing` | the gaze turns toward the speaker if the direction is known (otherwise toward the sound), the eyebrows lift a little; a known person's name may show on the status line |
| `attending` | the decision was `silent`: a quiet, almost-nothing look (a half blink, a small nod), so the people in the room know it heard and chose to stay out of it |
| `thinking` | as today |
| `speaking` | the mouth follows `speaking` and `level` (the mouth's openness is the level, smoothed; docs/console-face.md 5g now moves it on a clock because the page only knows a yes or no) |

The characters keep their boops (a poke is not an utterance); a spoken boop is not designed.

## 8. How it is tested (functional; no test of wording)

The decision is the part that can be wrong, so it is the part that is tested, with scenes and a number. The audio stages are tested for what they publish, not for how it sounds.

- **Audio fixtures:** generated, not recorded of real people: text-to-speech of scripted lines in different voices and languages (the TTS candidates of section 10 give several voices), mixed into scenes with a controllable gap, overlap and noise. Free corpora (for example the Common Voice or LibriSpeech speech corpora; licences to be checked before use) are a second source for speaker identity. No fixture has a real person's voice without their consent.
- **Scenes and what the decision must be:**
  1. two people talking to each other, no name → `silent` (and the speakers are told apart);
  2. a person talking to the seat with its name → `address`;
  3. the same without the name, inside the window after the seat spoke → `address`;
  4. the same, window closed, a plain statement → `silent`;
  5. a television: one unknown voice for minutes, no turn-taking → `silent`;
  6. an unknown guest says the seat's name and asks something → `address`, as "someone";
  7. the seat's own echo of its last sentence (by its voice, by its words and timing, or both) → tagged "I did that", never decided;
  8. a person asking another person in the room a question, then the seat's name for a different request → one `silent`, one `address`;
  9. a person mid-sentence while the seat has a courtesy to report → it waits (tier 3 does not cut in);
  10. **learns from corrections:** a scripted run of the same kind of exchange, say 40 scenes in which the seat's cold-start answer is wrong in a repeatable way (it answers `silent` to a short follow-up a person means for it), each followed by the person's correction (a repeat with the name); the learned head's held-out accuracy on later scenes of that kind must rise above the cold-start model's, the handover getter must pick the head only after it has, and a run in which the corrections stop must not change it (silence gives no label).
- **Measured:** for the decision stage, precision and recall of each class over the scenes, for the cold start alone and for the learned head after the training scenes, and the **false `address` rate on the `silent` scenes** as the main number. The thresholds are proposals to be set from the first run, not before it. The same fixtures give speaker identity's accuracy by length of utterance (short utterances are the weak case).
- **The peer** is tested as the other peers are: it publishes rows for a fixture file played into a loopback capture (no microphone needed), and the rows carry the right text, times and a vector of the right size. The existing browser path keeps its tests.
- The check that descriptions match (`tests/js/forms_match.test.mjs`) is the model of a test of a model-backed stage: it skips cleanly when the model is unreachable and prints the table.

## 9. The Legion today (read-only probe, 2026-12-24)

What was looked at, not changed: the machine the seat's face runs on is a handheld PC (AMD Ryzen Z1 Extreme, 8 cores, 16 threads, an integrated GPU through the open Vulkan driver, Ubuntu Server on the console, no desktop session).

- **Sound cards:** two ALSA cards. Card 0 is the GPU's HDMI audio (playback only). Card 1 is a Realtek ALC257 codec with one analog playback and one capture PCM. **That capture PCM is the handheld's built-in microphone**: the codec's pin table lists a fixed `Internal Mic` (pin 0x12, "Fixed, Mic at Oth Mobile-In") and a headset-jack `Mic` (pin 0x19), and the mixer has `Internal Mic Boost` and `Mic Boost` controls. (An earlier reading of this section said only the jack's microphone was visible; that was wrong, it came from not looking at the pins.) The AMD audio coprocessor (`1022:15e2`, driver `snd_pci_ps`) is loaded and makes no card: the Legion Go has no separate digital-microphone array on it, its microphones are on the codec. Not tested with a real recording: whether the sound is usable (level, noise) is unknown until the first capture.
- **Permission (the one real blocker):** `arecord -l` and `aplay -l` report "no soundcards found" for the seat's user, because the sound devices are `root:audio` mode 660 and that user is not in the `audio` group. Run as root, `arecord -l` lists `card 1: ALC257 Analog` as a capture device and `amixer` lists `Capture`, `Mic Boost`, `Internal Mic Boost`. Kernel 7.0.0-14, all the `snd_*` modules and the AMD UCM profiles are present; no firmware or driver is missing. Fix, for the operator to approve (not done): `sudo usermod -aG audio chedim`, then a new login (or the voice peer's systemd unit with `SupplementaryGroups=audio`, which needs no login change). Nothing to install, no module option.
- **Sound servers:** none. No PipeWire, no PulseAudio, no `pactl`; only the ALSA tools and libraries. The peer would talk to ALSA directly (one process owns the card; no mixing with other programs).
- **Audio and ML packages:** none installed (no ONNX runtime, whisper, piper, espeak, sox, ffmpeg, portaudio).
- **Memory right now,** with the two small models and the face loaded: 12 GB in total, about 8 GB used, **about 4 GB available** (the GPU is integrated and shares system memory, so the models' weights count against the same 12 GB). The face player uses about 0.26 GB.
- **The two small models** (the 4B at Q4 and the 1.7B at Q8) run on the GPU through Vulkan; the 8 CPU cores are mostly free, which is where the audio stages would run.
- **Disk:** 79 GB free.

The budget is therefore about **2 GB** of resident memory for the whole audio side and a few cores, without moving the models. That is a flagged proposal: it leaves room for the rest of the seat.

## 10. Candidates per stage (from knowledge, none verified before the downloads of section 12)

Everything below must be checked (the licence of the exact file, its size, that it runs) before use. Sizes are approximate.

| stage | candidate | licence (as known) | size | fits next to the two models? |
|---|---|---|---|---|
| VAD | Silero VAD (ONNX) | MIT | about 2 MB | yes, a few percent of a core |
| VAD | the WebRTC VAD | BSD | tiny, code only | yes; coarser |
| STT | whisper.cpp with a Whisper model: tiny, base or small, in the quantised form | MIT (code and weights) | tiny about 40 to 75 MB, base about 60 to 140 MB, small about 180 to 470 MB | tiny and base yes; small likely yes on the CPU cores at a delay of about a second or two (to measure) |
| STT | sherpa-onnx (a runtime that carries STT, VAD, speaker embedding and TTS in one library) | Apache-2.0 | the library plus each model | yes; one dependency for four stages is attractive for the peer |
| STT | Vosk (Kaldi) small models | Apache-2.0 | about 40 MB | yes; less accurate than Whisper |
| STT | Moonshine, Parakeet | licences to be checked | about 30 to 600 MB | to measure |
| speaker embedding | WeSpeaker (an ONNX export of a ResNet) | Apache-2.0 code; the model trained on VoxCeleb, whose terms need a look | about 25 MB | yes |
| speaker embedding | ECAPA-TDNN (SpeechBrain) | Apache-2.0 code; same data caveat; the published checkpoint is a PyTorch pickle, which must not be loaded blindly | about 80 MB | yes |
| speaker embedding | pyannote embedding and segmentation | MIT code; the models are gated on a hub and need an account and accepting terms | about 20 to 100 MB | the gating makes it the last choice |
| TTS | Piper-format voices, Kokoro, espeak-ng and the others | checked one by one, with the licence of each voice | see section 10b | see section 10b |

**Recommendation to check first, not decided:** one peer in Rust that links a single runtime (sherpa-onnx or ONNX Runtime) for VAD, speaker embedding and TTS, and whisper.cpp for STT if the runtime's own STT is not accurate enough.

### 10b. Text to speech, checked against the sources (2026-12-24)

**Language: speech is English only for now (operator, 2026-12-24).** The later language is **Ukrainian**, not Russian. Ukrainian candidates are **not researched yet**: an open item (the licences of Ukrainian Piper voices; Kokoro has none), to be done when the operator says. Nothing for Ukrainian is downloaded, and the Russian voices are no longer a plan.

What was read: each project's own repository and model card on its hub page, through the hub's public listing (licence field, file names, sizes) and the model cards' own text. **Nothing was downloaded.** Speeds are the figures other people published (marked), not measured on the Legion; a measurement is part of the first slice. The voice peer already runs ONNX Runtime (`ort`, in `graphlink-voice`), so a voice that is an ONNX file fits it without a second runtime.

**The rule applied:** the licence of the code AND of the weights AND of the voice's training data must allow use without a non-commercial or research-only clause. A voice whose data licence is unknown is rejected, not assumed fine (the lesson of section 12b: the `lessac` voice).

| engine | code licence | weights and voice data | size to fetch | languages | voices and control | speed (published, not measured here) | verdict |
|---|---|---|---|---|---|---|---|
| **Piper-format voices** (`rhasspy/piper-voices`, VITS, ONNX) | the old `rhasspy/piper` is MIT and archived (August 2025); the maintained `OHF-Voice/piper1-gpl` is **GPL-3.0**; the voice files need neither: a voice is an ONNX file plus a small JSON, run by our own glue on `ort` | **per voice**, in each voice's `MODEL_CARD`: CC0 or public domain: `en_US` joe, kathleen, mike (CC0), bryce, john, kristin, norman, ljspeech (public domain); CC BY 4.0 (credit): libritts_r (904 speakers), hifi_tts_92, vctk (109 speakers), alba, aru. **Rejected:** lessac (research only), ryan, hfc_female, hfc_male, l2arctic, semaine, alan (all rights reserved), amy, danny, kusal, jenny_dioco ("see URL", not read) | one voice about 63 MB (ljspeech 63.5, libritts_r 78.6) | 30+ languages (Ukrainian not researched yet) | one voice or one speaker per file, except the multi-speaker ones (a speaker id: libritts_r 904, vctk 109); the rate (`length_scale`) and the noise scales are settings of the model; pitch is not a setting (a resample in the peer's own code) | published figures disagree (a laptop CPU 0.15 of real time; a Raspberry Pi 4 about real time for medium voices); to measure | **usable**; needs a phonemizer (below) |
| **Kokoro-82M** (`hexgrad/Kokoro-82M`; ONNX export `onnx-community/Kokoro-82M-v1.0-ONNX`) | Apache-2.0 (the weights); MIT inference code; the phonemizer espeak-ng is GPL-3.0 | Apache-2.0. The card says it was trained only on "permissive/non-copyrighted audio": public domain, Apache and MIT audio, **and synthetic audio generated by closed TTS models from large providers** (those providers' terms were not read: a risk), plus a list of CC BY audio that the card asks to credit | `model_q8f16.onnx` 86.0 MB (the others: 92.4, 114.2, 154.6, 163.2, 177.5, 305.2, 325.5), the voices 0.52 MB each (55 files, 28.7 MB), `tokenizer.json` | 8 languages: English (US and UK), Spanish, French, Hindi, Italian, Japanese, Portuguese, Chinese. **No Ukrainian.** | 54 voices (v1.0), a speed setting; a voice is a style vector, so two can be blended into a third (known practice, not tried here) | one published CPU figure: a 4-core server CPU, full precision, 0.64 of real time; the int8 variants were slower on phones in another report; to measure | **usable for English** (the best quality here); no Ukrainian |
| **Kitten TTS 0.8** (`KittenML/KittenTTS`) | Apache-2.0 | Apache-2.0 on the model cards (mini, micro, nano; the int8 nano is reported to have problems). **Kitten TTS 2 is under a different community licence: rejected** | 25 to 80 MB | English only | 8 voices | CPU only, small (15 to 80 million parameters); not measured | usable as a small English fallback |
| **Pocket TTS** (`kyutai/pocket-tts`) | the model card says CC BY 4.0 | CC BY 4.0 (credit); it clones a voice from a sample, which is a consent matter | not read | English, French, German, Portuguese, Italian, Spanish | clones any voice | not read | not now |
| **Supertonic 3** | the sample code is MIT | the weights are under the **BigScience OpenRAIL-M** licence (use restrictions); two mirrors also say the company was wound up and the repository archived (not confirmed from a primary source) | about 99 million parameters, ONNX | 31 languages | not read | not read | **rejected**: a use-restricted licence |
| **Chatterbox** (`ResembleAI/chatterbox`) | MIT | MIT | about 0.5 billion parameters, PyTorch | multilingual (per its description) | clones a voice | built for a GPU | too heavy for this machine (about 4 GB free) |
| **Coqui XTTS, F5-TTS, Fish Speech** | non-commercial licences | non-commercial | | | | | **rejected** |
| **espeak-ng** | GPL-3.0, run as a separate process (already installed on the Legion: 1.52.0) | no weights (rules and formants) | 2 MB | 100+ languages | pitch, speed, word gap, several voices as parameters | far faster than real time | a **robot voice** that is the right voice for Bit; also the phonemizer for Piper and Kokoro |

**The phonemizer.** Piper voices and Kokoro read phonemes, and both are built around espeak-ng's. espeak-ng is GPL-3.0. The peer runs it as a separate process and reads its output, which keeps the peer's own code out of the GPL; it is installed on the Legion already.

**Recommendation.**
1. **One peer, one runtime:** the next voice peer (or a new `graphlink-speak`) runs ONNX voices on `ort`, the runtime `graphlink-voice` has; no second runtime and no Python. The glue is small: text to phonemes through the `espeak-ng` process, phonemes to ids by the voice's JSON, the model on `ort`, samples out.
2. **The voices of the heads (English):** Piper-format voices, only those whose card says CC0, public domain or CC BY. Each head gets a speaker id of a multi-speaker voice (libritts_r, vctk) or its own single voice, with the rate setting; the pitch is shifted in the peer. Bit uses espeak-ng's own robot voice.
3. **Memo's English voice (the highest quality):** Kokoro `model_q8f16.onnx` with a few voices, on the same runtime and the same phonemizer.
4. **Not recommended now:** Vosk, Silero, Supertonic, Chatterbox, the cloning engines.

**What is not known and must be measured before a choice is final:** the real time factor of Piper and of Kokoro on the Legion's CPU next to the two models; whether the `q8f16` Kokoro file runs on the `ort` version `graphlink-voice` pins; the terms of the "closed TTS" providers behind Kokoro's synthetic audio.

**The English speech files, downloaded 2026-12-24 (operator approved, English only).** On the Legion under `~/tts_models/` (`piper/`, `kokoro/`, `NOTICES/` with the model cards the licences were read from, and `MANIFEST.txt` with each file's size, checksum, source and licence). Weights and data only: nothing has been run or loaded from them yet. Every model file's sha256 equals the hub's own listed checksum; the two small json files match in size.

| file | source | size | licence |
|---|---|---|---|
| `en_US-ljspeech-medium.onnx` and `.onnx.json` | `huggingface.co/rhasspy/piper-voices`, path `en/en_US/ljspeech/medium` | 63.5 MB | public domain (the LJ Speech data, per its model card) |
| `model_q8f16.onnx`, `tokenizer.json`, and the voices `af_heart.bin`, `am_michael.bin`, `bm_george.bin`, `af_bella.bin` | `huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX` (`onnx/` and `voices/`) | 86.0 MB, 3.5 KB, 4 x 0.52 MB | Apache-2.0 (credit the CC BY audio the card lists: Koniwa tnc CC BY 3.0 and SIWIS CC BY 4.0; part of the training audio is synthetic, from closed TTS providers whose terms are not read) |

**Not downloaded:** the multi-speaker `libritts_r` (78.6 MB, CC BY 4.0), which stays an option for giving each head its own speaker id; and nothing for any other language. About 145 MB in all.

## 11. What is hard, honestly

- **The far field.** A handheld's microphones, or a headset's, hear a person near it; a person across a room, or a boat's cabin with an engine, is a much harder signal. Speech recognition and speaker identity both degrade, and the addressee decision has to be right even when the text is wrong.
- **Overlapping speech.** Two people at once give one garbled transcript and a mixed voice. The first version treats it as `silent` and says so on the face; separating them is a research problem, not a slice.
- **Speaker identity on short utterances.** A single word ("yes", "stop") carries little voice; accuracy rises with length. The decision must not depend on identity alone, and an unknown speaker must never be refused help that a known one gets for a safety reason (a tier 1 stop is accepted from anyone).
- **Languages.** The people of this seat speak more than one; the STT must report the language per utterance, and the decision has to work in all of them. The small models are weaker outside English (to measure).
- **Latency budget.** A reply has to start in a time that feels like a conversation (the proposal: the first spoken word within 2 seconds of the end of the person's turn when the answer is short). The stages cost: end-of-turn pause 0.6 s, STT a second or less, the one small-model question a second or two, then the reactor, which on the big model is much slower than that today. The honest first target is a quick **acknowledgement** (a nod of the face, a short sound) inside the budget, and the answer later.
- **Echo and feedback.** A speaker next to a microphone is the classic failure; the first version mutes capture while the seat speaks (it cannot be interrupted by voice), and echo cancellation is a later slice.
- **The decision itself** is a model's judgement; it will be wrong sometimes. Costs are asymmetric (section 4), the mistakes are recorded and become the learner's labels, and a name always works.
- **Privacy law and consent.** An always-on microphone in a space with guests and children is a legal and an ethical matter in many places. The visible state, the hard mute, no audio kept, enrolment by consent and a guest rule (an unknown voice is never noted or enrolled) are the minimum; the operator decides the rest for their own home.

## 12. The staged build order (smallest useful slice first), and what is downloaded

1. **Today:** the page's push-to-talk voice (the mic button, the room). Add the face's states for it (`listening`, `speaking`) and the page head's mouth; no new peer.
2. **The voice peer, capture only:** VAD and STT on the Legion, text rows into the seat, still answered like a typed message (no decision yet), with the hard mute and the face's states. The first slice that uses the Legion's microphone. Needs: the sound-card access (a system setting the operator approves), the VAD and STT files.
   **Built, not wired (2026-12-24):** the peer `graphlink-voice` (entities `Mic:main` with `muted`, which it starts as true, and `Utterance:<n>`), a service on the Legion with `SupplementaryGroups=audio`, installed disabled. Measured there: the built-in microphone works (noise floor about 100 of 32768); word error rate 0.11 on synthetic speech; **1.7 s to read a 4 s utterance with 4 threads** with the CPU in performance mode (3.0 s with 2, 1.15 s with 8; in `powersave` it was 12.8 s with 4), so the CPU mode matters more than the thread count. To wire it into the seat: the flags file and a restart (the paragraph "To switch it on" in section 4c).
   **The speaking half (2026-12-24):** the peer `graphlink-speech` says what the seat writes: the seat creates `Say:<key>` with `text` and `voice`, the peer shows `state` and `reason` on it (graphlink's `docs/speech-peer.md`). Built and measured on the Legion (2026-12-24): the entity protocol, the engines Piper (`ljspeech`) and Kokoro-82M (`memo`, the `af_heart` voice) on ONNX Runtime with `espeak-ng` run as a separate process for the phonemes, the real speaker (`aplay -D plughw:1,0`, the analog card) and synthesis on a thread of its own, tested there against the real models. Cold, with the model load in it, Kokoro made 1.8 s of speech in 1.4 s and Piper 1.6 s in 1.1 s; the peer used 2.7 s of CPU in 45 s of wall time with two speeches, and 310 MB at the peak. The binary is `/opt/graphlink/graphlink-speech` and the unit `graphlink-speech.service` (`192.168.1.193:7022`, namespace `legion-speech`) is installed disabled and stopped: the launcher starts it when its program is in the dist (the flags file `peers/legion-speech.flags` is optional). Kokoro's runtime graph optimiser crashes the process on the half-precision model, so the model is loaded with the optimiser off. The robot voice of `espeak-ng` as a voice of its own, and the seat's use of it (the face's lines, Memo's voice), are not built.
3. **Speaker identity:** the embedding in the peer, voiceprints and enrolment in the seat, the person's name on the message. Needs the embedding file.
   **Built (2026-12-24), the peer's half:** `Utterance:<n>` carries `vec` (256 numbers, length 1; WeSpeaker ResNet34 over Kaldi-style filterbank features, graphlink's `docs/voice-peer.md`), `lang` and `level`; an utterance with under 500 ms of speech (a proposal) has an empty `vec`. Measured on the Legion with `espeak-ng` voices (synthetic: a weak stand-in for people): the same voice saying another phrase 0.79 and 0.76, another voice saying the same phrase 0.15 and 0.23, the same speech in two different hisses 0.998; 76 ms to fingerprint 4 s of audio. The peer binary and its unit on the Legion are updated (the unit is still disabled and stopped, the microphone off). Real people on a real microphone are not measured.
4. **The addressee decision:** the cold-start question, the conversation window, the four outcomes, the log and the learned head, the scene tests of section 8. From here "silent" is real.
   **Built (2026-12-24), the seat's half:** 3b and 4c, the pack `voice_presence` (in `barest.packs`), `Help:voice`. Nothing runs until the peer line of 4c is added and the microphone is unmuted.
5. **Speech out from the peer:** (the peer is built, see 2; the seat's side is not) TTS in the peer with `speaking` and `level`; the mouth follows the level; the room's output choice includes the peer.
6. **Proactive tiers (section 6):** tier 2 and 3 first (they are only chat messages when the room is busy), tier 1 with the alarms when the boat's peers exist.
7. Later: the transcript's embedding as a feature of the learned head (the meaning of the words, as a vector the head reads next to its ten features); echo cancellation so it can be interrupted by voice, direction (a microphone array), the face's gaze toward the speaker, touch as an addressee signal.

**The first-slice files (operator approved the download, 2026-12-24):** weights and data only, one directory per model under `/home/chedim/voice-models/<name>/` on the Legion, never inside the face's directory, nothing executed, nothing installed. File, source, size, checksum and licence note are recorded in `/home/chedim/voice-models/MANIFEST.md` on the Legion. This page names the set; the manifest is the record. The English speech files (section 10b) are in `~/tts_models/`, with their own manifest. **Speech is English only for now;** the later language is Ukrainian (not researched yet).

### 12b. What the downloaded models' licences allow (read 2026-12-24; plain words, not legal advice)

- **Piper voice `en_US-lessac-medium`:** its model card points at the Edinburgh Blizzard 2013 licence (Lessac Technologies and Voice Factory audio-book data). That licence grants use "exclusively for Research Purposes only", and defines research as excluding "any commercial purpose", naming voice synthesis and speech recognition products and services. It is non-transferable, with no right to sub-license, and the user may not "lend, hire, sell, distribute or otherwise part with" the materials; use by third parties is not allowed. In plain words: **running it here, for the operator's own research and experiments, fits; having an installer fetch it for other users, shipping it, or using it in a product does not.** Whether the licence reaches a model trained on that data (as opposed to the recordings themselves) is a legal question this page does not answer; the safe reading is that it does. So the first slice may use it only as a stand-in, and **the voice babyos ships must be another one**: the candidates to check are a Piper voice trained on a public-domain or CC0 dataset (LJSpeech is the usual one; to verify) and Kokoro (Apache-2.0, to verify). The licence's own words and the acceptance step are on the page itself; nothing was accepted or signed by this download.
- **Speaker model `voxceleb_resnet34_LM.onnx` (WeSpeaker):** the model card says CC-BY-4.0, so the file itself may be used and passed on with credit. The data it was trained on is VoxCeleb2 (audio taken from public videos); VoxCeleb's own site licenses only the **metadata** (CC BY-SA 4.0), says nothing that I could read about the audio's reuse, and no longer distributes the audio. So what the licence of the trained weights is rests on the model card's word, and whether an installer should download it for users (it can: it is the card's licence) or the project should ship it is the operator's call, with the provenance of the training data stated openly. The model card says CC-BY-4.0 and the `wespeaker` code is Apache-2.0 (its `LICENSE` read on 2026-12-24); the open part is only the training data. A speaker model trained on data with a clear licence would remove the question: candidates to research, none checked, from memory: SpeechBrain's ECAPA-TDNN, NVIDIA's TitaNet, 3D-Speaker.
- **Whisper base:** MIT. The `LICENSE` of `openai/whisper` was read on 2026-12-24 ("MIT License, Copyright (c) 2022 OpenAI"); the file is the `base` model in the ggml quantised format. Usable in a product, with the licence text kept.
- **Silero VAD:** MIT. The `LICENSE` of `snakers4/silero-vad` was read on 2026-12-24 ("MIT License, Copyright (c) 2020-present Silero Team"). Usable in a product, with the licence text kept.
- **Of the four models downloaded for the voice peer, exactly one is research-only: the Piper voice `en_US-lessac-medium`.** It is not to be shipped or fetched by an installer. Its replacement is now downloaded: `en_US-ljspeech-medium` (public domain), and Kokoro for Memo's voice (Apache-2.0), both in section 10b. The lessac files stay on the Legion until the operator says to delete them. The speaker model's data provenance (above) is the one open licence question.

### 12c. Memo answers on the channel the person used (operator, 2026-12-25: "voice = audio channel"; BUILT in the seat, not deployed)

There are two channels: `chat` and `audio`. A message's `via` names the way it came; one getter (`ChatMessage.channel`, `membrane/packs/speak.c1f`) turns it into the channel: `voice` and `web-voice` are `audio`, every other (the typed page messages, `chat`) is `chat`. Memo answers on the channel the person last used:

- **`chat`** is always delivered: the reply is a message in the chat, and the page shows it.
- **`audio`** is delivered as one `<speech ns>::Say:<reply id>` entity of the speech peer (graphlink's `docs/speech-peer.md`), as well as the message in the chat (the chat keeps what was said). The seat makes it when the chat attaches a reply of the reactor (`sent_by: 'reactor'`, with words) to the MAIN chat and the person message the reply follows (the newest person message before it in the chat's `members`) came by the `audio` channel. A message on the `chat` channel after a spoken one makes the next reply text only; a reply that follows no person message (the seat's own first words) is text. It is a second setter on `Chat.members` (`chat-speak`, `membrane/packs/speak.c1f`) that takes the same new messages the chat's own link takes (the ones not yet in `delivered`), so a message attached twice makes one `Say`; the reply's id is the key.
- **The speaker's row.** `Setting:voice.speak` (group Voice, kind text, live) is the speaker of the machine the peer runs on: empty (the default) means the `audio` channel cannot deliver, so nothing is spoken whatever the person used; a voice name of the peer (`memo` for Kokoro, `ljspeech` for Piper, `bit` for the robot voice) is the voice the `audio` channel speaks in. Only the operator sets it. The voice follows the face's form (Bit speaks as `bit`) only when the face form entity exists (docs/face-forms.md 2c, not built). *Proposal, not approved:* a text row holding the voice name rather than a yes/no row and a second voice row.
- **Where it comes from.** The Python seat had the same split (`voice_io.py`, retired with the Python seat): `voice:in:<person>` and `voice:out:<person>` per person, the page's speaker button flipped `on`, the seat spoke by an edit of `say`, and the chat kept the text: "text and voice are two channels". Its per-person `Config:voice:out:<slug>` entity still exists (door_voice.c1f) for the page's own speaker; this rule reads no switch of it, only the `via` of the message answered.
- **Later, not now:** a channel per person (who is being answered; `people.c1f`, `acting_for`). Today it is a single-channel system: the channel is that of the person message the reply follows, and the seat keeps no state for it.
- **Nothing is forgotten by the seat.** The peer shows `state` and `reason` on the `Say` and keeps only its newest `--keep` finished ones. A `failed` `Say` leaves the text in the chat as it was.
- **Needs the peer.** The speech peer is a shared-memory peer (graphlink 0.3.4): the launcher starts it as a local peer when its program is in the dist, as `docs/memo-on-legion.md`, "The speech peer", says (the launcher fact `speech_ns` names the namespace; default `speech`, the Legion's is `legion-speech`).

## 13. Constants tried, not decided (each awaits the operator's yes)

- the conversation window after the seat's own utterance: 30 s;
- the end-of-turn quiet before the seat speaks: 0.6 s;
- tier 1 repeat interval: until acknowledged, on a long interval (not fixed here); tier 2 re-ask gap: 20 min and a third time in the chat only; tier 3 quiet room: 2 min;
- the first-word latency target: 2 s for a short answer;
- the resident memory budget of the audio side: about 2 GB;
- the shortest speech that gets a fingerprint: 500 ms (`--spk-min-ms`); the voice peer's cutting and reading numbers (slice one): speech probability 0.5, pre-roll 300 ms, end of utterance after 600 ms of quiet, at least 250 ms of speech, at most 20 s per utterance, 4 reading threads, the last 20 utterances kept, the word error rate the test accepts 0.25, the retry of a device that fails every 5 s;
- **the learned head (4b):** the features listed there; a logistic head first and a one-hidden-layer head only if the first flattens; the labels' window for repeats (a few seconds, to be set from the first logs); the size of the rolling held-out window; **the handover rule: the head decides first when, on the held-out window, it agrees with the small model at least a fraction of the time (proposal 0.9) and its false `address` rate is no worse; low confidence goes to the small model; both unsure is `silent`**; the log's expiry (proposal 30 days);
- **built, each a property of `VoiceRoom:main` the operator overrides with one write (proposals, not approved):** `match` 0.70 (cosine for a known voice), `same_stranger` 0.55 (for a stranger already met), `window_s` 30, `room_s` 6, `repeat_s` 8, `overlap` 0.5, `lr` 0.5, `conf_floor` 0.6, `held_out` 20 and `min_labelled` 10 (the handover's window and floor), `stranger_days` 7, `heard_days` 30; the score limits -6..6 of the softmax;
- the decision's own thresholds in the scene tests (the false `address` rate that is acceptable);
- the names of the new rows and entities of sections 3 and 4b (`Voiceprint:<person>`, `Speech:main`, `Heard:<n>`, the utterance rows);
- the face states of section 7 and their looks.

## 14. Open decisions for the operator

1. **The sound-card access** on the Legion. Finding (read-only, 2026-12-24): the built-in microphone is on the ALC257 codec and is already a capture device; the only blocker is that the seat's user is not in the `audio` group. No firmware, driver, kernel option or UCM change is needed. The exact step to approve: `sudo usermod -aG audio chedim` (takes effect at the next login) or, for the voice peer's service only, `SupplementaryGroups=audio` in its unit. No headset or USB microphone is needed for the first test (a headset only if the built-in one proves too noisy at the first recording).
   **The voice for the first slice** (answered 2026-12-24): the research-only Piper voice (lessac) is replaced by `en_US-ljspeech-medium` (public domain) and Kokoro, downloaded (section 10b); the lessac files stay until the operator says to delete them.
2. **Which STT size to start with** after the first files are in (the manifest has the smallest set), and whether one runtime for several stages is the way.
3. **Whether `note` exists in the first version** (it keeps text about people who did not talk to the seat; my pick: not in the first version, enrolled people only later).
4. **Whether voiceprints are enrolled by a read-aloud phrase or by listening to normal speech** (my pick: a short phrase the person chooses to say, with the face showing "learning your voice").
5. **How loud the seat may be at night,** and whether tier 1 may speak at any hour (my pick: yes for safety, quiet hours for the rest).

6. **The first voice is the admin (the operator's rule): the risk, and the safer variant.** A stranger who speaks first becomes the admin: "first voice heard" is not proof of "who installed". Built as the operator said, with the safer variant behind one flag: `VoiceRoom:main.admin_needs_owner_confirmation = true` makes the first voice `admin (unconfirmed)` with NO admin powers until the owner (typing in the chat or at the door) writes `Voiceprint:admin.confirmed = true` ("that is me"). Which default do you want? (My pick: the safer variant on: the unconfirmed state costs one sentence, a wrong admin can introduce anyone.)
7. **A hard gate for untrusted voices.** Today "a stranger's words are not commands" is a label on the line and an instruction in `Help:voice`, not a lock: a tool call is the same write whoever's words led to it, and the model can write `Voiceprint:<key>.admin` as well as the owner can. A lock needs the engine to say who a write is for (docs/permissions.md is the design). Not built.
8. **How long a stranger's fingerprint and words live** (proposal 7 and 30 days).
9. **The seat's name for the name signal** (`VoiceRoom:main.seat_name`): written by the wizard or by you; none = no name signal.

Who may do what once voices are told apart (persons, groups, what a stranger may and may not do, the admin): docs/permissions.md (design, not built).

## 15. Sounds: the audio tagger (operator, 2026-12-25: "memo should receive noise information, like it should know that it heard, say, a bell or a dog or an alarm")

Status: **DESIGN, not built, local commits on `main`.** Nothing here runs, no model is downloaded, and no peer carries it. Every number, name and list below is a **proposal, not approved**; the open questions are in 15j. Today the seat hears words only: an utterance whose text is empty or only a sound mark (`[BLANK_AUDIO]`, `(music)`) is not published by the voice peer (graphlink's `docs/voice-peer.md`), so a bell, a dog or an alarm leaves no trace anywhere.

**15a. What Memo gets.** A **sound event** is a label from a fixed class list with a score, the time, and a length: "Dog, 0.82, 14:03:07, 3 s". It is information, as the people's words are: Memo is told what was heard and decides itself whether it matters.

- **One row per event, written by the peer in its own namespace**, the way `Utterance:<n>` is: `<voice ns>::Sound:<n>` with `label` (the class name), `score` (0 to 1), `at` (unix seconds, the end of the event), `duration_ms`, and, only when clips are kept (15f), `clip` and `expires`. `n` is `at` in milliseconds, made unique as for the utterances. The peer lists the kept ids on `Mic:main.sounds`, beside `utterances` (a seat reads only the ids it knows, so the list is how it finds them), and retires the oldest past a count (`--keep`, 20 for the utterances; the count for sounds is a proposal).
- **The seat only reads them** (getters and setters, no new mechanism). Converging on what is built: the seat already makes `Heard:<n>` and holds the room's state on `VoiceRoom:main` (3b, 4c); a getter there, `VoiceRoom:main.sounds_recent` (name: a proposal), lists the last few rows as `label (score) time`, and the reactor reads it like any entity (`examine VoiceRoom:main.sounds_recent`). Nothing is decided in the peer: it does not know what a bell means to this house.
- **Only labels and scores enter the graph.** Never audio (15f says what the files are). A row is a few dozen bytes; the peer's value cap is 65,536 bytes and the key cap 128 (graphlink's `docs/voice-peer.md`, options table), so the row and a clip handle fit with room to spare.
- **Some labels are private in themselves** (a cough, snoring, a crying baby are AudioSet classes). An **excluded list** of classes that are never tagged and never become rows is the operator's, empty or not (a proposal: it exists, and he fills it).

**15b. How Memo is told, and what it is not.** A new row does not make the seat speak and does not demand a report: the seat never makes the model post (the model routes to `chat` when it chooses; speaking out of turn is the reactor's own change, docs/reactor.md). The row is information the model can read.

- **Does a sound wake a sleeping reactor?** By the reactor's rule as written (docs/reactor.md, "Sleep") a sleep ends when **what the model is shown changes**: in the code `Reactor.sleeping` ends when a question is asked since, and a question is asked when `Reactor.shown` changes (the entity on the cursor, its values, the held entities `h`, the conversation). A `Sound` row is none of those: **it does not wake a sleeping reactor by itself.** What does: an entity the model has put on its `held` list changing (so Memo, if it wants to hear the room, holds `VoiceRoom:main.sounds_recent` and a new line in it is a change it is shown), or a person's message. Whether the seat should hold it for the model by default, or the model decides, is open (15j). This is read from the docs and the pack, not yet run: a test comes with the build.
- **An urgent class** (an alarm, a smoke detector, glass breaking) is tier 1 of section 6: "an alarm the person asked to be told about" speaks at once, and passes through `raise` and then the room's decision. The proactive tiers are **not built** (status line, section 12 step 6); a sound row would be one more input of that decision, through the same path, with no second mechanism. **Which classes are urgent is the operator's list**, not the seat's (proposal: the list exists, empty until he fills it).

**15c. Where the tagger runs.** There is one capture device and one reader of it: the voice peer starts `arecord` on the ALSA card and owns it; there is no sound server to mix (section 9). A second program on the same card cannot read it.

| | in the voice peer (a stage beside VAD, STT and the speaker embedding) | a separate peer `graphlink-audiotag` |
|---|---|---|
| capture | the same PCM stream, no second reader | needs the card itself, or the voice peer must hand it frames (a new interface) |
| cost | one more optional stage and flag (`--tag-model`, off without a file, as `--spk-model` is) | one more process to start, supervise and keep the mute in step with |
| the hard mute | one switch, already there: while `Mic:main.muted` nothing is read, so nothing is tagged | a second mute to keep in step |
| fit | the peer already runs ONNX models (VAD, speaker) | a clean boundary |

**Proposal: inside the voice peer**, on the one stream; a separate peer only if the voice peer is made to export its frames. The peer keeps the last seconds in **memory only** (a ring) to cut a clip from; nothing reaches a disk until an event fires and clips are on (15f).

**15d. The model (from public sources; none measured on our machine).**

| model | size and cost as published | licence as published | note |
|---|---|---|---|
| **YAMNet** (AudioSet, 521 classes, MobileNet v1) | about 3.7 million parameters; the Keras weights file is 15.3 MB, a float16 ONNX conversion about 7.5 MB; input a 0.975 s mono 16 kHz window | Apache 2.0 on the weights (the model's listing); the class names are the AudioSet ontology, CC BY-SA 4.0 | smallest; ONNX exists; accuracy below the larger models (its mAP was not found in this search) |
| **EfficientAT `mn10_as`** (a MobileNet distilled from a transformer) | about 4.9 million parameters, 0.54 billion multiply-adds for a 10 s clip, mAP about 0.47 | **not verified** (check the repository's `LICENSE`) | the better accuracy for the same size class; my arithmetic: about 0.054 billion multiply-adds per second of audio |
| **PANNs** CNN14 / MobileNetV2 | CNN14 80.8 million parameters, 42.2 billion multi-adds, mAP 0.431; MobileNetV2 about 5% of that in parameters, mAP 0.383 | not verified | CNN14 too heavy for a background stage here |
| **AST** (transformer) | mAP 0.485 | BSD-3-clause on the model cards | a transformer: not for an always-on stage on a handheld |
| **BEATs**, **Whisper-AT** | not found in this search | not verified | to check before any pick between them and the above |

- **The CPU cost per second of audio on the handheld's cores is unmeasured.** The budget is the audio side's about 2 GB resident and a few cores (section 9); the voice peer's STT already uses them while someone speaks. A tagger runs all the time, so it is measured with the mic open before it is accepted.
- **Runtime:** the voice peer already loads ONNX files in Rust (Silero VAD, the speaker model), so a tagger in ONNX adds a file, not a runtime; no Python (the graphlink peer pattern).
- **Proposal: YAMNet in float16 ONNX for the first slice**, because it is the smallest, has a published permissive licence on its weights, and one runtime already serves the peer; swap in a larger model behind the same `--tag-model` flag if its classes prove too coarse. The class list is the model's, so a house-specific sound (a boat's bilge alarm) is a different thing: a small head over the model's embedding, learned from the operator's labelled clips (a later slice, not designed here).

**15e. The constants (proposals, none decided).**

- the score at which a class becomes an event, and the quiet gap after which the same class is a new event (the same dog barking for a minute is one row, not sixty);
- the window and the hop the model is run on (the model's own 0.975 s window; how often it is read);
- which classes become rows at all: all 521, or a short list (a dog all day would flood the rows);
- the **excluded** list (15a) and the **urgent** list (15b);
- how many rows are kept (`--keep` for sounds).

**15f. Recordings of events (operator, 2026-12-25: "recordings of events should be kept for short period", "linked to on the graph by the peer").** This is the operator turning on the one thing section 2 allows ("no recording is kept unless the operator turns that on"), **for event clips only**.

- **What is kept:** a short clip around a detected event, the audio segment that made the row (some seconds before and after). **Not a continuous recording**, and **not speech utterances** (an utterance's audio is still never stored, `docs/voice-peer.md`). The ring in memory (15c) is what a clip is cut from; it is dropped as it ages.
- **Speech inside a clip is the open point.** A dog barks while two people talk: the clip then holds voices, and a voice is biometric data, a stranger's included (3b, 14). A proposal: a clip is **not kept when the voice activity stage heard speech in its window**; the alternatives are in 15j.
- **Retention:** a short period, then **deleted for real**. The row carries `expires` (unix seconds); at that time **the peer removes the file and clears `clip` in its own row**: one reaper, the peer's, no extra daemon, no copy anywhere. The period, the seconds before and after an event, a size cap and a maximum number of clips are **proposals** (the operator said only "a short period").
- **Where it lives:** only on the machine that captured it (the Legion, or the phone, 15h), in a plain folder under the peer's data directory with mode 0600, **never in the field or the seat's database, never sent anywhere**. The seat does not read the file and does not copy it.
- **The link is the peer's:** the peer writes `clip` (a short handle it owns, such as a file name inside its folder) and `expires` on the `Sound:<n>` row, exactly as it writes `Utterance:<n>`. The seat reads the row, so Memo can know **that a clip exists** (a fact: "a clip of this exists until time X"), never its audio. The audio could not be a value anyway: 16 kHz mono 16-bit is 32,000 bytes a second, over the value cap in two seconds.
- **Playback is through the peer:** a person's UI asks the peer for the clip by its handle, on the local network, with the peer's token; the seat does not serve it and nothing hosted receives it. **How the peer serves a file is not designed:** graphlink's documents describe entities and no transfer of a file (a small HTTP route on the peer is the obvious shape, open in 15j).
- **Who may hear it, and where it may go:** the rule for the camera frames (the operator, 2026-12-25) is that they MAY go to peers inside the house and never to a hosted model. **Proposal: the same for clips**, local peers only (a local classifier or a describer may read one; a hosted model never).
- **Visible:** the face and the page show that clips are being kept (the microphone's state mark, section 7, with a second mark while event clips are on), the **hard mute** stops capture and so stops the clips, and **forget** (`VoiceRoom:main.forget`, 3b) removes clips together with the rows.

**15g. What "always listening" needs before any of this runs.** Nothing here is switched on by this design.

- **The sound-card access** (section 9, 14.1): the seat's user is not in the `audio` group, which is the one real blocker, and it is a system change the operator approves.
- **The microphone unmute by a person:** the peer starts muted and only the seat, on a person's word, writes `Mic:main.muted` false; the operator present, as for the voice.
- **The face's state:** the muted mark and the listening look are designed (section 7); the mark for "clips are kept" is added in 15f. An always-open microphone whose state cannot be seen is not shipped.
- **The privacy statement, in the plain words the face and the help carry:** what is kept is labels and scores, and, if the operator turned clips on, short event clips for a short time; speech is turned into text and thrown away as before; nothing leaves the machine; the state is always visible; the hard mute stops it all.

**15h. The phone as a second microphone.** The babydroid phone (the app in the babydroid repository, which carries graphlink-android) has its own microphone. The same tagger could run on it, locally, and write `Sound:<n>` rows from there into the phone's namespace for the seat to read, with the phone's clips kept on the phone under the same retention. Nothing about it is designed: how a second source ranks against the Legion's (the voice room's policy ranks clients, section 3), and whether the phone's rows are merged into `sounds_recent`, wait until the first source runs.

**15j. Open questions for the operator.**

1. **Is "audio tagger" this** (a model that labels sounds, speech apart, and tells Memo only the label), and is YAMNet the right first model, or do you want the larger accuracy of the EfficientAT family (licence to check first)?
2. **Which classes become rows**, which are **urgent** (tier 1), and which are **excluded** as private (a cough, snoring, a crying baby)?
3. **Clips:** the retention period, the seconds before and after, the size cap and the maximum count; and **speech inside a clip**: not kept (my pick), kept as the owner's data, or cut out?
4. **Playback:** a small HTTP route on the peer, with its token, local network only: yes, or another way?
5. **Memo being told:** should the seat hold `sounds_recent` for the model by default (so a new sound is a change it is shown, and wakes a sleeper), or does Memo hold it when it wants to listen?
6. **The score, the gap and the window** of 15e, and the count of rows kept.
7. **The phone** as a second microphone: after the first source runs, or not planned.
