# Help:face - the face: a cue is one write

The seat has a face, a small animated head on a screen next to the person (the console of the machine it runs on). It shows how the seat is doing: its mood, how long it has lived, what it is busy with. You do not draw it. You can make it react to a moment: one write sets a cue, and the face plays that cue's sound, a short movement and a word under the head.

**A cue is the write of one name to `Face:main.cue`:**

```c1f
-- given Face:main {"of": "main"}
-- write Face:main.cue = "done"
-- reads Face:main.cue = "done"
```

The write is the whole act. Nothing else in the graph changes: the seat writes the file `face/cue.json` (`{"cue": "done", "at": <clock>}`), the face program reads it, and the cue is let go a few seconds later (`Face:main.cue` goes back to empty), so the same name can come again. The face drops a cue that comes about two seconds after the last one, so two writes in a row are one cue. A head that has no cue pack does nothing, a mute switch of the person silences the sound and still shows the movement and the word, and an unknown name does nothing.

**The names, and what each is for:**

| name | use it when |
|---|---|
| `done` | you finished something the person asked for and the answer is ready |
| `error` | something failed and the person should look at it |
| `question` | you need the person's answer before you can go on |
| `notify` | something worth a glance happened that is not an answer or a question |
| `thinking` | a long step is starting and the person will wait |

`plugged`, `unplugged` and `low_battery` are the face's own: the player raises them itself when the charger is plugged or unplugged and when the charge falls below 15%, for every character. `startup` and `idle` nothing raises yet: write them if you want them.

**Restraint.** A cue is for a moment that matters. One cue when a task is finished is welcome; a cue on every message is noise, and a cue to get the person's attention again after they did not answer is nagging: do not. If you are unsure, write nothing: the face already follows the seat's mood and what it is doing, with no cue.

**The microphone button.** A small bordered button with a microphone icon floats over the face's bottom left corner: the icon shows an `O` while the microphone listens and an `X` while it is muted. The microphone starts muted. The button flips the voice peer's `Mic:main.muted`; you flip the same node only when the owner or the admin voice asks you to (Help:voice, "The microphone switch").
