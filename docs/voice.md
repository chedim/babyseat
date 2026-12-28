# Voice: one room, one microphone, one speaker

Status: built on `main` (not in a release). The seat side is `membrane/packs/voice_room.c1f` and the page's
`membrane/apps/barest.c1f/voice_view.c1f` + `membrane/apps/barest.c1f/ui/voice.js`. The Android client is
`ai.graphlink.android` in the graphlink repository (`android-peer` branch). Tests: `tests/specs/voice_room.json`,
`tests/js/voice.test.mjs`, `tests/js/voice_view.test.mjs`.

A person may have the page open on a Mac and a phone in a pocket. Both can hear the same room, and without a rule
both would listen and both would talk. The seat keeps a **voice room**: each client sends a heartbeat with the audio
paths it is using, and the seat answers which client should listen and which should speak.

## The heartbeat

`POST /membrane/voice/room {client, kind, mic, out, listening}`

- `client` is a stable client name (`web-<random>`, `android-<id>`), `kind` is the client family (`web`, `android`).
- `mic` is the path the client is actually listening with: `mac`, `phone`, or `headset`.
- `out` is the path it can speak through: `headset`, `mac`, or `phone`.
- `listening` says whether it is listening now; a client that is not listening is no microphone candidate.
- A client is live for 20 s after its last heartbeat (clients send one every 2 s). A stopped browser reports `mic`
  and `out` empty once, so it does not hold the room open while it is off. Each heartbeat writes the client row explicitly (a constructor alone leaves an existing row's values unchanged). The age is computed on each heartbeat
  request, not in a cached getter: a getter that reads `clock` keeps the value it first computed, so a client would
  otherwise stay "live" for ever.

The answer is `{ok, now, stale_s, client, listen, speak, mic, out, clients, policy}`. `mic`/`out` name the winning
client and path; `listen`/`speak` are this client's lease.

## The policy is data

`VoicePolicy:main` holds three maps (all optional; the defaults below stand when a map is absent):

| prop | default | what it ranks |
|---|---|---|
| `mic_prio` | `{"mac": 0, "phone": 1, "headset": 2}` | the input path |
| `out_prio` | `{"headset": 0, "mac": 1, "phone": 2}` | the output path |
| `client_prio` | `{"web": 0, "android": 1}` | ties, so a Mac client wins over the phone |

Lower is better. The winner is the live client with the lowest `mic_prio`, then `client_prio`, then the newest
heartbeat (one numeric rank in the pack). Output is ranked the same way with `out_prio`.

The defaults say: **the Mac's microphone first, the phone's microphone second, a headset microphone last** (the
headset's SCO microphone is narrow-band and makes recognition worse); **sound through the headset first, the Mac
second, the phone last**, and a Mac client wins a tie. This is what one person with a Mac and a phone wants, not a
claim about every person: the seat model ("Bob") or the operator edits the preference with one entity write:

```
entity_write {spec: "VoicePolicy:main", prop: "mic_prio",
              value: {"mac": 0, "phone": 1, "headset": 2}}
entity_write {spec: "VoicePolicy:main", prop: "out_prio",
              value: {"headset": 0, "mac": 1, "phone": 2}}
entity_write {spec: "VoicePolicy:main", prop: "client_prio",
              value: {"web": 0, "android": 1}}
```

No restart is needed: the next heartbeat reads the new maps. The maps are ordinary field data, visible to
`entity_read` and writable by the model; the clients never hard-code the order.

## The page

The page's voice bar (`voice_view.c1f`) has one **Start voice / Stop voice** button and the current state (`mic`,
`out`, `room`). The page starts voice by itself as soon as it is ready; if the browser requires a gesture for the
permission it keeps the button, and the next click anywhere on the page starts it. The browser APIs are in `ui/voice.js`, the one plain-JavaScript effect of the page:

- **Mic.** `getUserMedia` is opened to trigger the permission and to learn the system default input. The page picks
  the computer's own microphone over a headset when one exists, and keeps that track. `SpeechRecognition` listens in
  continuous mode; an engine whose `start()` accepts an audio track uses the picked microphone, while an engine that
  only uses the system default is reported as that default (a headset default is ranked below the phone, so the
  phone takes the microphone). The path is `mac` for a computer microphone, `phone` for a phone's, `headset` for a
  Bluetooth/headset label.
- **Writer.** A final transcript is one `POST /membrane/chat/message {text, via:"web-voice"}`. There is no second
  writer.
- **Speaker.** The page polls the newest chat rows and speaks new reactor answers when the room says `speak`. Its
  utterances are queued (`speechSynthesis` is not cancelled between rows), so a batch of answers never swallows the
  end of the previous one. It does not speak its own reply directly, so a reply to the phone's words is still spoken
  on the Mac, and a reply is never spoken twice. `speechSynthesis` uses the system's default output; the page reports
  `headset` when a headset output exists so the room can prefer it.
- **One output.** When the same headset is connected to both the Mac and the phone, both report `out: headset`;
  `client_prio` makes the Mac win the tie, and the phone's follower gate drops its queued TTS and its submit beep,
  so the phone does not open a second headset channel. If the Mac has no headset output it reports `out: mac`, and
  the phone's `out: headset` wins. The headset is the destination; the Mac is the shorter route when it has one.
- **One listener.** When the room gives the microphone to another client, the page aborts recognition and stays
  silent until the lease moves back. Before a final transcript is posted, the page asks the room once more; a
  follower drops its copy. This is the guard against the same sentence arriving from two clients while a lease is
  moving (the page auto-starting, the phone's last heartbeat a second old). A transient room failure keeps the last
  lease instead of turning a follower into a second listener. When the room makes it the speaker, it speaks only new replies.

The browser cannot choose the system input device for `SpeechRecognition`; it can only report the default one. If
macOS is set to a headset microphone, the room ranks that as `headset` and a phone with a better phone mic wins. To
use the Mac mic, set it as the system input.

## The phone

The Android app (`ai.graphlink.android`) sends the same heartbeat. Its microphone is the **phone mic** unless the
person taps **Mic** in the notification; that manual switch is the fallback, never an automatic one. Its output path
is `headset` when a Bluetooth headset is connected, else `phone`. The app listens only while the room says `listen`;
when it is the speaker it reads the chat and speaks every new reactor answer, including answers to the page's words.
The phone's GraphLink peer stays separate (sensors/intents); chat has one HTTP writer.

Voice is **interruptible half-duplex**, not full duplex: the phone stops listening while it speaks, and the page
stops recognition while it speaks. A Bluetooth headset in multipoint can be connected to both the phone and the Mac;
the room is how the two stop competing. The headset's own active host is chosen by the headset firmware, not by
either app.

## Verified

Automated: `node tests/js/voice.test.mjs` and `voice_view.test.mjs` pass, and the Android debug build/install
succeeds (JDK 17 forced by `scripts/build.sh`). The human test of one spoken utterance on the Mac page and one on
the phone is the remaining check; the app's end-to-end phone voice has answered in the chat.

## What is not built

- Speaker identification/diarization: the path is a device, not a person. A voice heard by the phone and the page is
  recognized by the client that holds the microphone lease, not attributed to a speaker.
- True full-duplex audio and echo cancellation in the browser; the page uses the browser's own speech service.
- Browser microphone choice when it differs from the system default (the OS setting is the choice).
- A settings-window row for the policy; it is data the model/operator writes (a row can be added later).
