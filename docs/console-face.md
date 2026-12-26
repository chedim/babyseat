# The console face: Memo on the screen of its own machine

**What "babyos UI" is.** The babyos UI is the text UI of a machine's console: the face AND the graph view, the status bar, the toasts. **Today** it is the Python player on the Lenovo (`live_player.py`, a stopgap and a preview, not the product). **Plan:** a Rust rewrite; the crate `graphlink-face` (slices 0 and 1 built, the baby only) owns pose to cells and the animator ([face-renderer.md](face-renderer.md)), and each surface owns its own writer, its graph (layout, projection, status bar, toasts) and its sensors. The page (`membrane/apps/barest.c1f/ui`, the c1f view packs) is a different surface: it is not the babyos UI, though it draws the same faces. **Babydroid** (github.com/chedim/babydroid) is a third surface of the same UI: the Android screen draws the same cell grid with the graph view and all 32 characters, fed the state and the mood by the seat over a graphlink peer. In progress, no code yet; the design is the operator's decision of 2026-12-25.

**Built and not built, honestly (this page):** built, the state getters of section 2 and the files of section 5f that a preview reads (`membrane/packs/face.c1f`, `seat-tests/tests/face_feed_1143.rs`), the Python player on the Lenovo that runs today, and the crate's slices 0 and 1 in the graphlink repository. Design only: the Rust console program, the graph view of the console as written in the Rust UI, the Babydroid surface, everything the sections below call not built.

Mostly design. Built on branch `main`, in no release: `Face:main`'s state getters of section 2 and the files of section 5f that a preview of the face on the host machine reads (`membrane/packs/face.c1f`, test `seat-tests/tests/face_feed_1143.rs`). Not built: the console peer, the frames, the graph, `Face:main.nodes` and everything after section 5f; no unit file exists for them. Related: docs/graph-link.md (section 18, the seat's local peers and the bridges), docs/reactor.md (the staged mode: the stages and the states the face shows), docs/messenger.md (the chat's properties), docs/ui-rebuild-plan.md (the page is c1f view packs; this is the same idea for a text console), docs/porting-brief.md (the rules for c1f and Rust work).

**One renderer for the console and the page** (design, not built): [face-renderer.md](face-renderer.md).

## 1. What it is

A machine that hosts Memo (the Lenovo box, Ubuntu Server) boots into text mode and shows a login prompt on its console. This replaces what is on `tty1` with a screen that is Memo: a face drawn like a low-resolution video portrait on a phosphor monitor, in front, and a slow graph of the entities Memo is working on, behind. The face says what Memo is doing in one look (idle, thinking, a person waits, writing, in a refusal loop, resting); the graph says what it is touching. A console on another tty keeps the login prompt, so the machine is never locked out of.

The style is a human-ish face made of dense shaded characters (a brightness ramp), scanlines, one phosphor colour: uncanny, not a cartoon, not a cabinet with reels, not an emoticon. The face shows states only; it has no voice. The graph is the same data the page can show, so the console, the page and a phone later read one thing.

## 2. `Face:main`: the state, as getters

One entity of the seat, `Face:main`, with getters only (no verbs, no setters a program calls; docs/entity-api.md). Each getter reads properties that exist today on the chat's reactor (`Chat:main` is the reactor, `membrane/packs/reactor.c1f`, `membrane/packs/chat.c1f`):

| `Face:main.state` | when | read from |
|---|---|---|
| `waiting` | a message of a person waits for an answer | `Chat.unanswered` is not null (the list `Chat.waiting_now`) |
| `refusing` | the seat refused the model's answer and asks the same function again | `Reactor.smistview` is not empty (`Reactor.smist` holds the refusals, `Reactor.sround` the round); see the open decisions on how long a loop is |
| `writing` | the model is answering in `edit` or teaching in `learn` | `Reactor.sname` is `edit` or `learn` while `Reactor.open` is not null |
| `thinking` (the stage name in `Face:main.stage`) | a question is out to the model | `Reactor.open` is not null; the stage is `Reactor.sname` (`think`, `examine`, `predict`, `edit`, `fork`, `hold`, `release`, `learn`, `advance`) |
| `asleep` | the reactor rests: a `sleep`, or a turn that wrote nothing and waits for a change | `Reactor.sleeping` |
| `idle` | none of the above | |

When several hold, the first row from the top wins: what a person needs to see first wins (a flagged choice; see the decisions). `Face:main.stage` is a plain text, `Face:main.waiting` the number of unanswered messages (`len(Chat.waiting_now)`), `Face:main.nodes` the list of ids the graph draws (section 5). The getters read; nothing writes them from outside. They are lazy getters, so the face is never one round behind (docs/reactor.md, the staged question's getters).

## 3. The console

**The surface is the Linux virtual console in text mode** (`fbcon` on `tty1`), not a browser and not a graphics mode. That sets the limits the frames respect:

- **16 colours.** No 256-colour and no truecolour on the console. One phosphor is drawn as a ramp of the 16 slots: the palette is reprogrammed at start (the OSC `P` escape, `\e]P<n><rrggbb>`, or `setvtrgb`) so slots 0 to 7 are steps of one green and slots 8 to 15 steps of one amber, and the paint step picks the slot by brightness. The ramp values are the operator's to choose (decision 3).
- **Glyphs are the console font's.** ASCII plus the shade and block characters `░ ▒ ▓ █` in a font that has them (Terminus is the candidate; `setfont`, the font is a decision, decision 4). The frames below use the ASCII ramp ` .:-=+*#%@` so they render anywhere; the paint step maps the ramp to the shade glyphs where the font has them.
- **Scanlines are alternating dim rows.** A scanline is not a character: the paint step draws every second row one palette step darker, and the "rolling" scanline of the thinking state is one bright row that moves down.
- **The grid is the font's and the mode's.** The frames here are drafts at 40 columns by 20 rows; the real size is a parameter, whatever the console gives (`stty size`), and the paint step scales a frame by repeating or dropping rows and columns. No constant is fixed in the design.
- **Portrait.** The Legion Go's panel is natively portrait, so the console is rotated: `fbcon=rotate:1` on the kernel command line. This is **to check on the box**; nothing here claims it works. The frames are drawn for the grid after the rotation.

**The console peer** is a separate small program, its own repository and binary, never inside the seat (docs/graph-link.md section 18: peers are programs of the graphlink family; the seat holds no socket). It:

- connects to the seat like any peer (shared memory on the same machine, the TCP bridge from another one) and subscribes to `Face:main` and the nodes it names (`sub`, docs/graph-link.md section 4);
- draws frames to the tty with ANSI escapes on a timer of its own for the blink, the scan and the mouth, and on every change it is told about for the state;
- runs as a systemd service bound to `tty1` (`TTYPath=/dev/tty1`, `StandardInput=tty`, with `getty@tty1` masked), and leaves `getty@tty2` for the login prompt;
- holds a token for the seat (its own file, mode 600, the same peer token as the other peers; docs/auth.md).

It is not: a second seat, a place for logic, or a Python program. The seat decides the state (section 2); the drawing rules, which frame a state uses and how a node brightens, are c1f in a pack the peer is given (docs/porting-brief.md: behaviour is c1f, Rust is only the host); the Rust program only paints what that pack says and reads the keyboard for nothing but "switch to tty2". No new Python logic, no drawing code in the seat.

Components load from boot: the unit starts after the network and the seat's unit, and shows the face asleep with the text "waiting for the seat" until `Face:main` answers, so a machine that boots shows Memo before anything is ready.

## 4. The frames

Plain text, one frame per state at 40 by 20 (the size is a parameter, section 3). The head is a shaded portrait on the ASCII ramp, glasses and all; the eyes, the mouth and the scanline are what change between frames. The colour named under each is the palette slot the paint step uses, not a character. These are drafts to look at, not a fixed set: the portrait work is what the operator will want to change.

Idle: half-lidded eyes, the mouth shut. The phosphor is green.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
        -=+*#%%@@@@@@@@@@%%#*+=-
      :=+*#%@@%%##****##%%@@%#*+=:
      +*#%@%#*+==-::::-==+*#%@%#*+
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
 %@*=:   .:====:.      .:====:.   :=*@%
 %@*=. (  ------  )--(  ------  ) .=*@%
%@#+-:   '-....-'      '-....-'   :-+#@%
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
   *+=-:.   -=+*######+*+=-   .:-=+*
    +=-:.     .:-=++++=-:.     .:-=+
   =-:.        '-=====-'        .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

Idle, the slow blink (every few seconds): the eyes close for a moment.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
        -=+*#%%@@@@@@@@@@%%#*+=-
      :=+*#%@@%%##****##%%@@%#*+=:
      +*#%@%#*+==-::::-==+*#%@%#*+
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
 %@*=:   ..:--:..      ..:--:..   :=*@%
 %@*=. (__________)--(__________) .=*@%
%@#+-:   ..:--:..      ..:--:..   :-+#@%
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
   *+=-:.   -=+*######+*+=-   .:-=+*
    +=-:.     .:-=++++=-:.     .:-=+
   =-:.        '-=====-'        .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

Thinking: the eyes look left, then right, and one bright scanline rolls down the picture (the scan row moves a row or two per tick). Green. The stage name (`think`, `edit`, ...) is written under the picture in a status line, not in the face.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
        -=+*#%%@@@@@@@@@@%%#*+=-
      :=+*#%@@%%##****##%%@@%#*+=:
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
 %@*=:   .-====-.      .-====-.   :=*@%
 %@*=. ( @@       )--( @@       ) .=*@%
%@#+-:   '-====-'      '-====-'   :-+#@%
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
   *+=-:.   -=+*######+*+=-   .:-=+*
    +=-:.     .:-=++++=-:.     .:-=+
   =-:.        '-=====-'        .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

Thinking, a later tick: the pupils on the other side, the scanline lower.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
        -=+*#%%@@@@@@@@@@%%#*+=-
      :=+*#%@@%%##****##%%@@%#*+=:
      +*#%@%#*+==-::::-==+*#%@%#*+
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
 %@*=:   .-====-.      .-====-.   :=*@%
 %@*=. (     @@   )--(     @@   ) .=*@%
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
   *+=-:.   -=+*######+*+=-   .:-=+*
    +=-:.     .:-=++++=-:.     .:-=+
   =-:.        '-=====-'        .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

A person waits: the eyes open and fixed on the screen, the mouth shut, no scanline. Amber.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
        -=+*#%%@@@@@@@@@@%%#*+=-
      :=+*#%@@%%##****##%%@@%#*+=:
      +*#%@%#*+==-::::-==+*#%@%#*+
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
 %@*=:   .-====-.      .-====-.   :=*@%
 %@*=. (   @@     )--(   @@     ) .=*@%
%@#+-:   '-====-'      '-====-'   :-+#@%
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
   *+=-:.   -=+*######+*+=-   .:-=+*
    +=-:.     .:-=++++=-:.     .:-=+
   =-:.        '-=====-'        .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

Writing: the mouth moves; this frame and the next alternate. Green.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
        -=+*#%%@@@@@@@@@@%%#*+=-
      :=+*#%@@%%##****##%%@@%#*+=:
      +*#%@%#*+==-::::-==+*#%@%#*+
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
 %@*=:   .-====-.      .-====-.   :=*@%
 %@*=. (   @@     )--(   @@     ) .=*@%
%@#+-:   '-====-'      '-====-'   :-+#@%
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
    *+=-:.   .:=*#@@@@#*=:.   .:-=+*
    +=-:.    -+#@:::::@#+-    .:-=+
   =-:.       '-=+###+=-'       .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

Writing, the other frame.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
        -=+*#%%@@@@@@@@@@%%#*+=-
      :=+*#%@@%%##****##%%@@%#*+=:
      +*#%@%#*+==-::::-==+*#%@%#*+
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
 %@*=:   .-====-.      .-====-.   :=*@%
 %@*=. (   @@     )--(   @@     ) .=*@%
%@#+-:   '-====-'      '-====-'   :-+#@%
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
    *+=-:.   .:=*#@@@#*=:.   .:-=+*
    +=-:.     -+*#===#*+-     .:-=+
   =-:.       '-=+++++=-'       .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

Refusing: the picture tears, rows slide sideways and one row is noise. Green; the tear holds while a refusal is shown to the model.

```
              .::-====-::.
           .:-=+**####**+=-:.
         :-=+*##%%%%%%%%##*+=-:
           -=+*#%%@@@@@@@@@@%%#*+=-
    :=+*#%@@%%##****##%%@@%#*+=:
      +*#%@%#*+==-::::-==+*#%@%#*+
      *#%@%*+=-:..    ..:-=+*%@%#*
     #%@%*+-:.            .:-+*%@%#
@%#+-  :-=+*##*+=-:      :-=+*##*+=-:  -
=*@%  %@*=:   .-====-.      .-====-.   :
#%#%#%#%#%#%#%#%#%#%#%#%#%#%#%#%#%#%#%#%
%@#+-:   '-====-'      '-====-'   :-+#@%
     %%#*+-:.   .:-=-:.   .:-+*#%%
     #%#*+=-:.   ..@..   .:-=+*#%#
     %#*+=-:..  .:=@@=:.  ..:-=+*#%
     #*+=-:..   .:-@@-:.   ..:-=+*#
+*       *+=-:.   -=+*######+*+=-   .:-=
 +=-:.     .:-=++++=-:.     .:-=+
   =-:.        '-=====-'        .:-=
    -:.    .:-=+*#%%%%#*+=-:.    .:-
```

Asleep: the picture is almost dark, the eyes shut; a single slow blink now and then. Dim green.

```
              .::......::.
           .:..............:.
         :....................:
        ........................
      :..........................:
      ............::::............
      .........:..    ..:.........
     .......:.            .:.......
.....  :..........:      :..........:  .
 ....:   ..:..:..      ..:..:..   :....
 ..... .......................... .....
.....:   ..:..:..      ..:..:..   :.....
     ......:.   .:...:.   .:......
     .......:.   .....   .:.......
     ......:..  .:....:.  ..:......
     .....:..   .:....:.   ..:.....
   ....:.   ...............   .:....
    ...:.     .:........:.     .:...
   ..:.        .........        .:..
    .:.    .:..............:.    .:.
```

## 5. The graph behind the face

A slow drawing of the entities Memo works on, behind and around the face, in the dim slots of the palette so the face stays readable.

- **Which nodes.** The ids the reactor reads and writes this turn: `Reactor.sids` (the entity of the turn, and the entities of its `edit` and `examine` calls), as `Face:main.nodes`. Edges are the references the entities hold to one another (a message in `Chat:main.members`, a held entity of the frame); only edges between drawn nodes are drawn.
- **Read and write.** A node brightens for a moment when the reactor reads it (it appears in an `examine`) and flashes when the reactor writes it (it appears in an `edit`); both are in `Reactor.slog`, which `Reactor.sids` is built from. A node the model made this turn appears with a ring that closes.
- **Layout.** A fixed layout computed from the ids (the same ids always sit in the same place), not a force simulation; as many nodes as the grid holds, the rest folded into a count.
- **What it is not.** It is not a view of the whole graph, and it shows no text of a message or an entity (ids only), so a console in a room does not read the chat aloud.

## 5b. Sensors: the face knows how it sits, how bright the room is and what happens to it

Design only; the one thing that exists is a scratch preview on the Legion (below). The Legion exposes sensors through the kernel's IIO interface (`/sys/bus/iio/devices/iio:deviceN`, the `hid-sensor` drivers are loaded): `accel_3d` (device0), `als` (device1, the ambient light sensor), `gyro_3d` (device2). Each input is a getter of `Face:main` (no verbs: the console peer subscribes and paints; docs/entity-api.md). The sensors are read by a small peer on the machine (an IIO reader, like the fs and os peers read their own part of the world); `Face:main` holds the values and the getters below read them.

| `Face:main.<getter>` | read from | what the face does |
|---|---|---|
| `orientation` (`landscape` or `portrait`, and `flipped`) | the accelerometer's gravity vector (`in_accel_x_raw`, `in_accel_y_raw`, `in_accel_z_raw`): the axis gravity is mostly along, and its sign | the console rotation (`/sys/class/graphics/fbcon/rotate_all`: 0, 1, 2 or 3) and the layout: portrait is the face with the status below, landscape is the face on the left with the graph on the right (section 5) |
| `light` (a level) | the light sensor (`in_illuminance_raw`, scale `in_illuminance_scale`) | the palette: the dim slots of the ramp when the room is dark (the console's half-bright attribute, SGR 2), the normal ramp when it is light |
| `motion` (`still`, `picked_up`, `shaken`) | the gyro (`in_anglvel_*_raw`) and the change of the accelerometer's magnitude | a startle frame (eyes wide for a moment), and a wake from `asleep` |
| `power` (`ac`, or a battery level) | `/sys/class/power_supply/ACAD/online` and `BATT/capacity` | a tired, dim face on a low battery; nothing on AC |
| `load` | the CPU temperature and load (`/sys/class/hwmon`, `/proc/loadavg`) | none yet: a hot or loaded machine could show a flushed face; left for later |
| `link` (up or down) | the network interface carrier (`/sys/class/net/<if>/carrier`) | the picture glitches while the link is down |
| `sound` (a level) | the microphone, once a voice peer exists | the face turns toward a loud sound: later |

**What the Legion gave, read on 2026-12-24** (the preview's first reading, at rest, the machine lying in its stand): the accelerometer `in_accel_x_raw` 8, `y` 0, `z` -5 (the file's `in_accel_scale` is 0.098, but a gravity of about 9.4 is only reached by reading the raw numbers as m/s², so the scale is not to be trusted and the unit is a thing to check); the gyro near zero (`in_anglvel_z_raw` 94 once, then 0); the light sensor `in_illuminance_raw` 0 to 5 in a dim room (scale 0.1); the battery 65 percent, `ACAD` online 0 (on battery). The accelerometer's `in_accel_sampling_frequency` reads 0 until it is set, and its raw values did not move when it was set to 5 while the machine lay still. Which axis is the panel's long edge is not known: the preview assumes that `x` is the long edge (landscape) and `y` the short one, and that has to be checked by tilting the machine.

**The preview** (scratch, not part of the product; files in `~/face` on the Legion, run as the transient unit `face-preview`): reads the accelerometer once a second, writes `rotate_all` (3 or 1 for landscape by the sign of `x`, 0 or 2 for portrait by the sign of `y`), plays the frames laid out for that orientation (landscape 320 columns by 100 rows, portrait 200 by 160), and dims with the light sensor. It logs each change to the journal (`journalctl -u face-preview`) so the mapping can be checked. Stop it with `sudo systemctl stop face-preview`; the console rotation then stays where it was (set it back with `echo 3 | sudo tee /sys/class/graphics/fbcon/rotate_all`).

**Every number here is open.** None is chosen; each is a proposal until the operator approves it (section 6, decisions 10 to 16).

## 5c. Touch: the face feels a finger

Design only. The Legion has a touchscreen: the evdev device named `NVTK0603:00 0603:F001` (read on the box, `/proc/bus/input/devices`). Its coordinates are the panel's, which is natively portrait (1600 by 2560), so they are not the console's cells. The console peer (section 3) reads the device and turns a touch into a place on the drawn grid in two steps, both its own:

- **Through the rotation.** The panel's x and y are mapped through the current `fbcon` rotation (`/sys/class/graphics/fbcon/rotate_all`: 0, 1, 2 or 3, the value section 5b sets from the accelerometer), so a touch at the top left of what the person sees is the top left of the grid whichever way the machine sits. Which axis flips for which rotation is to be checked by touching the corners on the box; this page does not claim a mapping.
- **Through the font cell.** The rotated pixel is divided by the console font's cell (8 by 16 today, the font is decision 4) to give a column and a row. The cell size is read from the console, not written here as a constant.

The peer writes what it saw as data, not as a call: `Touch:last` with the column, the row and the time, the way the sensors of section 5b are data. A touch also reaches the face: `Face:main.touched` is a getter that is true while a touch is recent, and the face wakes from `asleep` and blinks. How long "recent" is, is decision 17. What a touch does to the interface of section 5d is in that section.

## 5d. The interface: the console is a second backend of the page's DomNode tree

Design only. Memo shows the person things to look at and pick from (a decision card, a form, the chat) with what babyseat already has: **view packs that draw `DomNode` entities** (docs/ui-rebuild-plan.md: "Everything the person sees is a view pack drawn with `DomNode` entities"), in `membrane/apps/barest.c1f/` (`shell_view`, `chat_view`, `settings_view`, `goals_view`, `log_view`, ...). This page adds no entity for it: **no `Choice`, no new collection.** The console peer is a second BACKEND of that same tree. The browser's backend is `fieldvm.js` (the seat's own VM compiled to wasm, one host that turns `DomNode` writes into elements); the console's is a text-mode painter that turns the same writes into characters on the Linux console, as a browser engine would for a terminal. The view packs run unchanged on the seat's VM; nothing in a pack knows which backend paints it.

**What the packs write, and what comes back.** A pack makes `DomNode:<key>` with `tag`, `parent`, `text`, `class`, `before` (the order among siblings) and the element's own properties (`type`, `placeholder`, `rows`, `value`, `disabled`, `open`, `href`); it moves the screen with `scroll` and moves the focus with `focused`. The person's side comes back as writes on the node the touch or the key landed on, never as a call (docs/entity-api.md): `clicked`, `submitted` (a form), `key` (`{key, shift, ctrl, composing, time}`), `focused` (bool), `scroll` (`{top, height, client}`), `value` (an input's text). A touch on a cell finds the DomNode drawn under it and writes `clicked` there; a key writes `key` on the focused node. That is how a decision card or a form is answered on the console: the same writes the page makes, handled by the same setters (the card's `Decision.answer`, `membrane/packs/decisions.c1f`, which is the person's own answer and which a door writes and refuses from a model; the input slot's `Form.spec`, `membrane/packs/chat.c1f`).

**The DomNode subset the console supports.** The browser host reflects the DOM and has no table of tags or attributes (`fieldvm.js`, operator 2026-11-30: a DomNode is any element and nothing is refused; `docs/ui-rebuild-plan.md` still speaks of an allow-list, which is older than that). A text console cannot do everything an element can, so the console supports the part the view packs use. Counted in the packs of `membrane/apps/barest.c1f` today (`.tag = '...'`): `div`, `span`, `p`, `section`, `main`, `header`, `nav`, `aside` (blocks and inline text), `h1` to `h4`, `ul`, `ol`, `li`, `pre`, `code`, `details` and `summary`, `form`, `label`, `button`, `input`, `textarea`, `select` and `option`. Those are the subset; a tag outside it is drawn as a plain block with its text and children, and reported as a note on the node (`error`), not dropped silently.

- **Layout** is block layout in character cells: a block takes the full width and stacks; inline nodes flow and wrap at the console's columns (the grid of section 3 and the rotation of section 5b: 320 by 100 in landscape, 200 by 160 in portrait on the Legion today); `ul`, `ol` and `li` indent and carry a marker; `pre` and `code` keep their line breaks; `details` shows its `summary` and, when `open` is true, its body. No CSS: `app.css` is the browser's, and the console has a table of its own for what a tag looks like (a heading bright, a button as `[ label ]`, an input as an underlined run of cells with the cursor, a checkbox as `[x]`), mapped to the 16 palette slots (decision 21). A `class` can pick a style from that table; it never reads the stylesheet.
- **Events.** A touch (section 5c) or a key goes to the deepest node whose cells hold it: a button or a `summary` gets `clicked` (a `summary` also flips `open` through the pack's own setter, as in the page); an input or a textarea gets `focused` and then the keys as `key` writes, and the peer writes `value` as the person types, as the browser does; a `form`'s submit button gets `submitted`. A key map for the Legion's controller buttons (up, down, select) and the keyboard is later and writes the same `key` and `clicked`. A scroll by a drag on the touchscreen writes `scroll`.
- **Measures.** The peer writes the size of what it drew where a pack asks (`measure`, `size`) in cells, not pixels.
- **What it cannot draw.** Images and `src`, SVG (the graph drawing of the 3D field view uses it), `style`, fonts, the 3D field view itself (`field_view.c1f`, built and disabled; its `scene`, `picked`, `flagged`, `avoid` writes have no backend here), audio, and `copy` (no clipboard). **The graph behind the face (section 5) is the console peer's own drawing, not DomNode**: it is not a view pack and no pack writes it.
- **Where it sits on the screen.** The interface is drawn over the lower part of the face layout of section 5b (below the face in portrait, below the face on the left in landscape, over the graph), in the bright slots of the palette, and goes away when the pack retires its root node. Which view the person sees is the shell's own (`Shell:main.view`, `Nav:<name>`); the console shows what the shell says, and the choice of the default screen on the console is decision 20.

**What exists and what does not (read in the packs, 2026-12-24).** The view packs above draw the chat (a composer, a message list), settings, the goals, the log and the shell. I found no view pack that draws a decision card or the input slot's `Form` as DomNodes yet: `goals_view.c1f` says the answer to a decision card is not there (the tab only reads), and `chat_view.c1f` draws a textarea composer, not a `Form`. So the "choices" Memo shows are a card and a form view that has to be written once, for both backends, in a view pack; this page does not write it. Help for the model on how to show a choice (a decision card, a form) is help to write when it is built, as a section under `membrane/apps/barest.c1f/help/` with its fenced blocks tested; nothing of it is in the help today.

**What the console peer needs:** the subscription to the `DomNode` tree and to `Shell:main` (graph link, section 4 of docs/graph-link.md), a layout from tags to cells, the hit map of what it drew (a list of cell rectangles with the node), the rotation and cell mapping of section 5c, and the writes back. It is a separate binary (section 3); the drawing rules, which tag looks how, are c1f in a pack it is given, and the Rust only paints and reads the device (docs/porting-brief.md).

## 5e. Heat, the backlight, the jack, the mic and the plug

Design only. More of what the kernel offers on the Legion (read on the box, `/sys/class/hwmon`, `/sys/class/backlight`, `/proc/bus/input/devices`, `/sys/class/power_supply`), each a getter of `Face:main` or an output of the peer, as in section 5b:

| `Face:main.<getter>` or output | read from or written to | what the face does |
|---|---|---|
| `heat` (a level, and the name of the hottest part) | `k10temp` (the CPU), `amdgpu` (the GPU), `nvme` (the disk), `mt7921_phy0` (the Wi-Fi chip) and the `acpitz` thermal zone, each under `/sys/class/hwmon/hwmon*/temp*_input` and `/sys/class/thermal/thermal_zone*/temp` (millidegrees) | an uneasy look: the brows draw together, the eyes flick, the breath slows; it also shows that the model host is working hard. Every level is decision 22. |
| the backlight (an output) | `/sys/class/backlight/amdgpu_bl1/brightness` | the peer sets the panel's own brightness from `light` (section 5b), so the screen is dim at night and not only drawn dim. How far, and whether the peer may touch it at all, is decision 23. |
| `jack` (plugged or not) | the input device `HD-Audio Generic Headphone` (a switch event) | later: the face notices a headset; nothing is built on it. |
| `sound` (a level) | the microphone `HD-Audio Generic Mic` | later, with a voice peer (section 5b already lists it). |
| `plug` (an event) | the two USB-C power sources `ucsi-source-psy-USBC000:001` and `:002` under `/sys/class/power_supply` (`online` changes) | a moment of attention: the eyes turn toward the side the cable arrived. Whether this is worth a state is decision 24. |

**What the Legion has not:** a camera (there is no `/dev/video*`), so the face cannot see.

**Every level here is open.** None is chosen; each is a proposal until the operator approves it (section 6, decisions 22 to 24).

## 5f. The feed: what Memo feels and does, as files on the host machine

Built, for a preview of the face that reads files (a program on the host machine that draws the face and reads `mood.json` and `status.txt` from one folder); the console peer of section 3 replaces the files with `sub` of `Face:main` and keeps the getters.

- **The folder is the fs peer's.** The boot fact `face_ns` is the namespace of the `graphlink-fs` peer that serves the host machine's folder (`legion-fs` for a Memo that reaches the Lenovo through a bridge, `fs` for a peer on the same machine; docs/graph-link.md 18b). Unset, nothing is written. The folder under that peer's root is `face` (`Face.dir`).
- **What is written.** `Face:main.mood_file` is the text of `face/mood.json`: `{"word", "weights", "dials", "paused", "at"}`, the nearest word, the blend (words with nothing in them left out) and the dials of `Mood:main` (`membrane/packs/mood.c1f`), `paused`, whether the seat is paused (`Pause:main.paused`, the flag of `/membrane/seat/pause`, packs/door_state.c1f; false when it is not set), and `at`, the beat of the clock below. A paused seat still writes the file every beat: the pause stops model usage, not the seat. `Face:main.status_file` is the text of `face/status.txt`: `memo: <state>`, plus the stage while a question is out (`memo: thinking edit`), plus the number of messages that wait (`memo: waiting 2`). One setter writes the three files (`mood.json`, `status.txt`, `age.json`) (`Face:main.out` is the two texts while the peer's link is up, `Face.up`: `Vm:<face_ns>.link` is `up`, and none while it is down): at once when the state moves, when the link comes up, after a drop too, and anew at every beat below, so a write the link was not ready for, the instant it came up, is made at the next beat (an unchanged text is no change for the peer): `('<face_ns>::File:face/mood.json').content = this.out[0]`; the fs peer writes the disk and makes the folder.
- **The age.** `Face:main.age_file` is the text of `face/age.json`: `{"age": <0..1>, "at": <the beat>}`, for a face that grows as Memo does (the preview's contract is its `AGING.md`: one writer, forward-only; the seat never writes `reset`, that is the operator's alone). `Face:main.rows` is the number of the newest row of the journal (`c_journal`, the outside writes: it only grows and it is Memo's whole history; the entity count is no source, it shrinks after a clean-up), read at every beat; `Face:main.age_now` is its place on a log scale between two anchors, `age_from` rows = 0 and `age_to` rows = 1 (1,000 and 1,000,000: proposals, not approved), clamped. The age never falls: `Face:main.age_top` is a stored property of the entity (the store keeps it like any property, no table of its own) that a setter raises whenever `age_now` passes it, and `Face:main.age` is the larger of the two, so a restart, a cleared cache or a journal that is read short for a beat does not make the face younger.
- **The beat.** `Face.beat` is the clock in steps of `Face.beat_s` (5 s, a proposal): `mood_file` carries it, so the file is rewritten every 5 s while the seat runs, and a reader that finds the file older than a few beats knows the seat or the link is down (the preview treats a `mood.json` older than 20 s as no mood and draws its baked states). A seat that stops leaves the last `status.txt`; the beat is only in `mood.json`.
- **What is read back.** `Face:main.touch` is the text of `face/touch.json` as the host's program writes it (`{down, x, y, fingers, at}`), read from `<face_ns>::File:face/touch.json`. The fs peer serves only the files it was told about (an entity made through the graph, `graphlink-fs/src/bridge.rs`: `files`); a file the host's program made on its own is not an entity of the peer, and a read of it is refused, so the same setter that writes the files makes the entity (`<face_ns>::File:face/touch.json = File(path: 'face/touch.json')`: the peer attaches the file and leaves what is on the disk alone), and the peer then publishes `content` and `exists` whatever the host writes. Nothing reacts to it yet. The setter also writes `face/cue.json`, the cue the seat asks the head to play (5j).
- **The microphone button (built; operator 2026-12-25: "add tappable mute button to the tui into bottom left corner", then "I want the ui to feel more like touch ui than text ui: at least one line padding + border" and "the mute button gets to float over the graph as an icon with some nice margins, like sometimes in android").** The player draws a floating button over the graph, bottom left, drawn last so it lies over the graph and the face and moves nothing: a bordered box (`+---+` / `|` / `+---+`), one blank row above and below the icon and two blank columns at each side of it, and the icon, a three-row microphone: `.-.` / `|O|` / `'-'` when it listens, `.-.` / `|X|` / `'-'` when it is muted (`graphlink-face/reference/mute.py`; the box is 9 columns by 7 rows, 72 by 112 px on the console's 8 by 16 px cell, and sits 2 columns from the left edge and 1 row from the bottom). **Every number and glyph is a proposal, not approved**: `PAD_ROWS` 1 (the operator's rule: at least one line), `PAD_COLS` 2, `MARGIN_COLS` 2, `MARGIN_ROWS` 1, the border characters and the two icons. The whole box is the button: a tap anywhere inside it, border and padding included, is the tap (`mute.hit`; the hit box is the drawn box, no more and no less, and no other button's area is touched because there is none). The views strip of the bottom row (`Now`, `Field`) is gone: it was never tappable and `Now` is the face itself. What the icon shows is `face/mic.json`, `{"muted": <bool>, "at": <the beat>}`, the text of `Face:main.mic_file`, written by the same setter as the other files from the voice peer's `<voice_ns>::Mic:main.muted` (the boot fact `voice_ns`; no peer, an unknown state or a `mic.json` older than 20 s (a proposal, as for the mood file) all show **muted**: the default is muted and the picture never claims a live microphone it cannot vouch for). A tap on the button is written once, as the kind of the lift (`touch.json` with `kind: "mute"`; a separate write would be overwritten by the lift's own at once); the player decides nothing more. The seat's `Face:main.mute_tap` is the `at` of the newest `mute` tap, and its setter `face-mute-toggle` writes `<voice_ns>::Mic:main.muted` to the opposite of what it is; a tap older than `mute_fresh_s` (10 s, a proposal) is ignored, so a `touch.json` left from before a restart never flips the microphone. **The seat never unmutes by itself**: only a fresh tap does, and the microphone starts muted (docs/voice-presence.md 4c). Tests: `seat-tests/tests/mute_tap_1143.rs` (a fresh tap toggles, a stale or other tap does not, no peer does nothing, `mic_file` is muted unless the peer listens) and `graphlink-face/reference/test_mute.py` (the box has the padding rows and a border, floats at the margins over what is under it, the two icons differ, the hit box is the whole box).
- **Not wired.** The `fault` flag of the mood (the preview shows a red marker when it is true; no getter says when a fault holds, so the file has none, and `Mood`'s rule that the mood never hides a fault is the page's), the activity of the graph (`Activity:main`, published by cliffvm 0.7.4, the pinned engine, `membrane/packs/activity.c1f`; the preview keeps its own demo until a feed reads it), the subtitle (what Memo says is not designed yet) and the toast and the pokes (the preview's own).

**The paused seat turns its back (operator 2026-12-25: "just turned around, just drawn from the back, like their window into our world is off and they are not looking anymore", "characters should still be looking at the graph and doing their things when they are turned around", "no ass should be shown"; then, the same day, "we might wanna change the mute animation (flip back) to be paused state"; built on the main branch of graphlink, in progress until the operator has seen it on the screen).** While the seat is paused (`paused` in `face/mood.json` as above: false when the file is missing or older than the mood file's freshness) the character is drawn **from behind**; running, it faces us. The change is a turn, the one Butters' battery uses (`rear.turn_rows`: the front squashes in x to a line through the middle, then the back widens from it), for `BACK_TURN_S` seconds, and the state then stays: pausing turns the head away, resuming turns it back. **A muted microphone no longer turns the head** (it did, from the first build of this paragraph until the same day): the mic button and its `X` are what shows a mute (the eyes closed that docs/voice-presence.md section 7 describes for `muted` are not built). The mic button stays as it is. **What the back is: the head, and nothing below it.** Every form, Butters included, is drawn by `rear.head_back` from its own head: the same silhouette, ears, shading, hair parts and arms, with everything of the face removed (eyes, brows, mouth, and the beak and cheeks, which are drawn as plain head); it never draws more than the front view's own extent (no rump, tail, seat, feet or bottom; Butters' old rump-and-socket rear is gone). There is no separate back drawing per form: **the roots and elements (amoeba, atom, gas cloud, star, crystal, gem, alien) and the robots have none either, so they show their own shape with the features hidden**. **A turned head is not a still:** it keeps doing what the facing head does, seen from behind. It follows the graph (the idle head turn toward the strongest recent activity and the touch, poke and cue offsets of the head's yaw and pitch move the back as they move the front: the back is shifted sideways by the turn's depth and up or down by the nod, `rear.shift_rows`, about what the 3D head's nose does), a cue's squash and sway play (`dance`, `shake`, `tilt`, `bounce`, `nod`, `shiver`, `squash`, `pop`), its lines are shown, and **the bored activities run** (5v) with their props beside the head; what needs a face (a blink, the eyes' spin, the eyes' look, the mouth) is not drawn and the bored activities that are made of eyes are skipped while the head is turned away (5v). Tests: `graphlink-face/reference/test_rear_back.py` (every character from behind differs from the front in the eye and mouth places, keeps its silhouette and **stays within the front view's own rows and columns: nothing below the head**; Butters' eating turn is the same head from behind; the turn runs `BACK_TURN_S` to the back and the same way home, for a paused seat and not for a muted microphone; the back follows a turn and a nod and a sway). **Proposals, not approved:** `BACK_TURN_S` 0.8 (Butters' own turn is `TURN_S` 0.6), `BOB_ROWS` 1 (the eating head's bob, in rows).

## 5v. The wired cues and the bored activities (the player raises `startup` and `idle` itself, and a head that has nothing to do stops watching the graph and does something of its own; built on the main branch of graphlink, in progress until the operator has seen it on the screen)

Operator, 2026-12-25: "all other animations should be wired", "characters should have their things that they do when they are bored, the more things per character the better", "they look at their graph, but that gets boring too, and so they start doing stuff like characters in WoW: dance, read, DO STUFF, stuff that is in their character".

**Which cues are raised, and by whom.** `plugged`, `unplugged`, `low_battery`: the player, on a change (above). `startup`: the player, once, when it starts and has the head's cues (the seat's packs write no cue, so there is no other writer). `idle`: the player, once per quiet spell, after `IDLE_CUE_S` of quiet; a touch, a poke or a cue ends the spell and arms the next. `notify`, `done`, `error`, `question`, `thinking`: nothing raises them: no pack of the seat writes `Face:main.cue` (5j, "Not built"); wiring them is the seat's c1f work.

**Quiet** is the time since the last touch, tap, poke or cue from outside (the player's own `startup`, `idle`, power cues and the bored activities do not end it); activity on the graph does not end it either: the head watching the graph is the thing that gets boring.

**A bored activity** is a short scene of several seconds in the character's own way (a dance, reading a book, juggling, fishing, stargazing, tinkering for the robots), then the head goes back to the graph. It is data in the character's record, `bored` (next to `cues`), and one small runner plays them all (`bored.py`; face-forms.md 2b calls the list `gags`: the entries it chose whose trigger is a quiet, a period or a time of day are here, the rest need other triggers and are not built). An entry is `{"name", "steps": [...], "prop", "after_s", "every_s", "hours"}`; a step is `{"anim": {"name", "ms"}, "line", "sound"}` (the shape of a cue, so the same animations: nod, shake, tilt, bounce, blink, squash, spin-eyes, shiver, pop, and the new **dance**, a sway of the head from side to side with a bounce, in time) played one after the other; the `prop` is a small picture drawn in cells beside the head while the scene lasts (`bored.PROPS`: book, ball, rod, note, star, spark, gear, bubble, leaf, feather, brush, gift, egg, lens, hands, antenna: two or three frames of a few rows, plain characters in the face's colour). It starts when the head has been quiet for `after_s` (default `BORED_AFTER_S`), the entry's own `every_s` has passed since it last played (default `BORED_COOLDOWN_S`), the hour is in `hours` (a list of `[from, to)` windows; past midnight is two windows), at most one scene per `BORED_GAP_S` over all entries (face-forms 2b, decision 4), picked at random from those that may play and **never the one that played last**; and only when **nothing else owns the face**: no cue is playing, no poke line, no sheep joke, Butters' battery act is not running, the file `face/mute` does not exist (a paused head, shown from behind, performs too: it still does its things; only the bored activities that are made of eyes are skipped while it is turned away: Peekaboo, Storybook (baby), Chapter, Meditation (vulcan), Idle loop, Parity check (bit), Night watch, Reading, Head turn (owl), Ring trick (dolphin), Pond reading (axolotl), Spec sheet (kilobit), Routing (megabit), Orbit trick (atom), Swirl (gas cloud): 15 of 114, the ones whose steps use `blink` or `spin-eyes`). **A touch, a poke or a cue ends a scene at once**; the head is the player's again that moment. No needs: nothing is hunger, loneliness or want (face-forms 2b); nothing is cruel; every line is for everyone. **No sounds yet:** a step may carry a `sound` (validated like a cue's, played by the same speaker), but none does; the recipes of face-forms 2b are for the sound pass. The forms with cues have three to five activities each (114 in all; the octopus6 has the octopus's); `bubblehead`, `aging` and `sheep` have none (no cues; the sheep's joke is its own, SHEEP.md). The activities of face-forms 2b that this build keeps are Split, Waddle, Tick, Defrag, Archive, Rollover, Parity, Vault, Clicks, Dusk song, Sit, Tune the hour, Chapter, Surface, Moustache, Camouflage, Eight arms, Loaf, Zoomies, I meant to do that, Gift, Caw at dawn, Night watch, Flare, Sunrise, Drift, Glint, Transmission, Night rustle, Dawn peeps, Peekaboo (after a long quiet, not a touch) and Facet polish; all the others (dances, reading, fishing, juggling, stargazing, tinkering, hobbies) are **new, written for this change, proposals**.

The activities (`name`, with a prop when it has one; every one of them a proposal, not approved):

- **baby** (4): *Peekaboo* (quiet 30 min) with a hands; *Dance* with a note; *Storybook* with a book; *Bubbles* with a bubble.
- **amoeba** (4): *Split* with a bubble; *Stretch*; *Jelly dance*; *Microscope* with a lens.
- **atom** (4): *Orbit trick* with a spark; *Particle juggling* with a ball; *Stargazing* with a star; *Quantum hop* with a spark.
- **babytux** (4): *Dawn peeps* (at 6-9 h) with a note; *Worm hunt*; *Fluff dance* with a note; *Egg hat* with a egg.
- **bit** (4): *Tinker* (quiet 10 min) with a gear; *Idle loop*; *Robot dance* with a note; *Parity check* with a book.
- **kilobit** (4): *Tinker* with a gear; *Sorting* with a ball; *Robot dance* with a note; *Spec sheet* with a book.
- **megabit** (4): *Rollover* (at 0-1 h) with a gear; *Routing* with a spark; *Robot dance* with a note; *Cable tidy* with a gear.
- **byte** (4): *Parity* (at 0-1 h) with a book; *Eight!* with a ball; *Nibble*; *Robot dance* with a note.
- **kilobyte** (4): *Archive* (at 0-1 h) with a book; *Defrag* (quiet 1 h) with a ball; *Library* with a book; *Robot dance* with a note.
- **megabyte** (4): *Vault check* (at 4-5 h) with a gear; *Loading* with a gear; *Weightlifting* with a ball; *Robot dance* with a note.
- **axolotl** (4): *Gill flutter* with a bubble; *Paddle* with a bubble; *Tiny dance* with a note; *Pond reading* with a book.
- **hedgehog** (4): *Night rustle* (at 2-4 h) with a leaf; *Leaf collecting* with a leaf; *Curl up*; *Snuffle dance* with a note.
- **tux** (4): *Waddle*; *Fishing* with a rod; *Belly slide*; *Dance* with a note.
- **dolphin** (4): *Clicks* with a bubble; *Dusk song* (at 18-19 h) with a note; *Ring trick* with a ball; *Wave riding* with a bubble.
- **dog** (4): *Sit* (quiet 20 min) with a ball; *Fetch* with a ball; *Tail dance* with a note; *Sniff trail* with a leaf.
- **parrot** (4): *Tune the hour* (at 12-13 h/18-19 h) with a note; *Preening* with a feather; *Parrot dance* with a note; *Mimic* with a book.
- **vulcan** (4): *Chapter* (quiet 1 h) with a book; *Meditation* with a star; *Chess* with a ball; *Stargazing* with a star.
- **whale** (4): *Surface* (quiet 1 h) with a bubble; *Dusk song* (at 18-19 h) with a note; *Drift dance* with a note; *Bubble ring* with a bubble.
- **cossack** (4): *Moustache* (quiet 15 min); *Hopak* with a note; *Saber shine* with a spark; *Steppe song* with a note.
- **octopus** (5): *Camouflage*; *Eight arms* (at 8-9 h/20-21 h) with a ball; *Juggling* with a ball; *Ink painting* with a brush; *Octopus dance* with a note.
- **butters** (5): *Loaf* (quiet 30 min); *Zoomies* (at 3-4 h) with a ball; *I meant to do that*; *Yarn* with a ball; *Cat dance* with a note.
- **crow** (4): *Gift* with a gift; *Caw at dawn* (at 6-8 h) with a note; *Shiny collecting* with a spark; *Reading* with a book.
- **owl** (4): *Night watch* (at 22-24 h/0-5 h) with a star; *Reading* with a book; *Head turn*; *Stargazing* with a star.
- **star** (4): *Flare* with a spark; *Sunrise* (at 6-7 h) with a spark; *Twinkle dance* with a star; *Constellations* with a star.
- **gascloud** (4): *Drift*; *Swirl* with a spark; *Cloud shapes* with a bubble; *Slow dance* with a note.
- **crystal** (4): *Facet polish* with a spark; *Rainbow* with a spark; *Chime* with a note; *Crystal dance* with a note.
- **gem** (4): *Glint* with a spark; *Polish* with a spark; *Sparkle show* with a spark; *Gem dance* with a note.
- **alien** (4): *Transmission* with a antenna; *Antenna dance* with a antenna; *Sky survey* with a star; *Souvenir* with a gift.

**Proposals, not approved:** `IDLE_CUE_S` 600, `BORED_AFTER_S` 300, `BORED_GAP_S` 180, `BORED_COOLDOWN_S` 1800, the dance (`DANCE_HZ` 1.5 sways a second, `DANCE_YAW_DEG` 6, `DANCE_PITCH_DEG` 3), the prop's place (`PROP_AT_Y` 0.55, the top row as a share of the box's height, and `PROP_MARGIN` 2 cells from its right edge) and its frame time `PROP_FRAME_S` 0.4, and every `after_s`, `every_s`, hours window, line, step and picture in the list. Tests: `graphlink-face/reference/test_bored.py` (the quiet, each entry's cooldown, the gap between any two, the hours windows including past midnight, never the same twice in a row, nothing while another thing owns the face or `face/mute` exists, a turned-away head plays its scenes but not the eye-made ones, a touch ends a scene at once, the steps play in order and the scene ends, the prop's frames advance and are drawn in the face box, `startup` once and `idle` once per quiet spell, the dance moves the head, every character's `bored` list validates).

## 5g. The page's head: Memo's face in the browser, in voice mode (built: the baby's head, turned, the console's own cells)

**Where voice mode is.** The page's voice client is `membrane/apps/barest.c1f/ui/voice.js` (browser microphone, speech recognition and synthesis; it feeds `VoicePage:main` {running, listening, speaking, ...}); `voice_view.c1f` draws its bar and `now_view.c1f` shows the microphone button inside the composer's box, next to Send, once `VoicePage:main.running` has been reported. **Voice mode is `VoicePage:main.running == True`**; the same button starts and stops it (one mic control; this section adds none).

**Voice starts only when it was on (operator, 2026-12-24).** The page remembers across reloads whether voice was on the last time, and a load starts voice **only if it was**: a page last used with text only does not ask for the microphone, does not open it and does not load the speech models on a reload (that made every reload slow and woke a headset's microphone). The first load ever is **off**: the microphone stays off until the person turns it on, which is the seat's rule for every client. The mic button (`GraphLinkVoice.toggle`) writes the remembered state at the moment of the click: on when it starts voice, off when it stops it; a start that FAILS (permission refused, no microphone) does not turn the remembered state off, so the next click or key starts it again. The state is one browser preference, `graphlink.voice.on` (`1` on, anything else off), in the page's `localStorage`, the store `ui/voice.js` already keeps its client name in (`graphlink.voice.client`) and the scene its layout in (`scene.layout`); it is per browser, like them, and the seat keeps no copy. When it was on, the page starts voice by itself once ready (a browser that requires a gesture for the microphone keeps the button, and the first click or key anywhere starts it).

**What it shows.** While voice mode is on, the Now page's conversation (the open cards `DomNode:now:asks`, the exchange `DomNode:now:ex`) goes away and Memo's head takes its place, in the middle column, over the world. When voice mode stops, the conversation is back as it was. The head is drawn by three view packs of the page's engine: `head_view.c1f` (voice mode, the layout, the grid, the pose), `face_cells.c1f` (the cells) and `face_chars.c1f` (the characters, data). The seat sends the page only the packs that hold the line `IMPORT dom` (`GET /ui/fieldvm`, docs/cliffvm.md): `face_chars.c1f` holds it too, though it draws nothing itself, or `head_view` would fail to load ("imports face_chars, which isn't loaded") and voice mode would show no head (contract test `every_pack_a_page_pack_imports_is_a_page_pack_too`).

**No frame.** The head floats on the page: no card, outline, filled rectangle, shadow or blur around it. The Now column's own panel (`.nv-main`: border, background, shadow, blur) is switched off while `nv-voice` is on (its border keeps its width, transparent, so nothing moves), and `.nv-head` has none. A test reads the computed style of the column and of the head in Chrome.

**The art cannot be selected and takes no input (operator, 2026-12-24).** The cells (`.nv-headcells`, the SVG with the rows of characters) have `user-select: none`, `-webkit-user-drag: none`, `-webkit-touch-callout: none` and `pointer-events: none`: a drag, a double or triple click, Select all or a long press does not select or copy the characters, the art cannot be dragged, and a pointer over it hits whatever is under it (the head's own box). The caption under the head (`.nv-headline`, a line of text, not art) keeps its behaviour. A click or a touch on the head's box still shows a poke (the boop, below): it is handled by the box, not by the art, so it keeps working; making the whole head ignore input is one more line (`pointer-events: none` on `.nv-head`) and removes the boop. A test reads the computed style and checks that Select all does not copy a row of the art and that nothing of the cells is under the middle of the head (`tests/js/head_page.test.mjs`).

**The same faces as the console (operator, 2026-12-24: "reuse the same ascii style faces").** The page draws with the console's own renderer, ported: `face_cells.c1f` is `faceparam.py` (`FaceR`, `paint_up`, `paint_lo`, `edge_rings`, `soften`, `rnd`) in c1f getters, one entity `FaceRow:<j>` per row of a grid of monospaced cells, the same 16-glyph ramp (` .'` + "`" + `:-~=+*oxX#%@`), the same unit coordinates (u, v in -1..1: any grid size is allowed), the same soft ragged edge (the outer three rings step lighter, a fixed dither leaves cells empty; the dither is the console's integer hash `rnd(i, j)`, computed exactly in floats, and never reads the time). The head's cells are drawn in the mood's colour (the dials, as the console tints), the accent cells (cheeks, in the baby's case) in the page's amber (`--warn`): the two layers are two SVG `text` per row. **The proof is a golden check, cell for cell:** `tests/fixtures/face/golden.json` holds the frames of the live Python renderer (`gen_golden.py`, run on the Legion's `faceparam.py` read-only) for the poses neutral, happy, blink, mouth open (and sad, surprised at 28 rows) at the grids below, and `tests/js/face_cells.test.mjs` asserts that the page's rows equal them (head facing front). Checked grids: 16, 20, 24, 28, 32, 36, 40 rows (the page's own range), 60 rows and 80 rows (the console's 120 x 60 and 160 x 80).

**The grid follows the space (operator, 2026-12-24: "they are resizeable, right?").** The page measures the head's box (`DomNode:now:head.size`, the host's ResizeObserver: the box of the voice column between the top and the mic). The box of cells is square (a cell is twice as tall as wide), so with `S` the shorter side in pixels: **`H = clamp(floor(S / 14), 16, 80)` rows and `W = 2 H` columns** (about 14 px per row), and the SVG's `viewBox` is `W * 6` by `H * 12` units (a cell is 6 x 12 units, the font 10 units) scaled to fill the box, so the face fills the voice space whatever the grid. A window resize writes a new `size`, hence a new `H` and a re-laid grid (the rows are recomputed, nothing else). Every number (14 px per row, 16 and 80 as the limits) is a PROPOSAL, not approved; the bounds keep a very small window legible and a very large one within the rows' step budget (160 columns).

**The layout (operator, 2026-12-24).** The microphone stays where it is in the chat UI: the same node (`DomNode:now:mic`, in `DomNode:now:box`, inside the composer) at the same place on the screen. The text box and Send are not shown in voice mode (they are `visibility: hidden`, so the box keeps its size and the mic does not move); the head is drawn above the mic, where the conversation was. For the position to be the same the column has the height a full conversation gives it (`.nv-main` takes its `max-height`, 68vh, as a height while `nv-voice` is on); a short conversation, whose column is smaller, puts the mic higher in chat mode, so "the same place" is the full-column place. The class `nv-voice` is on `DomNode:now:main` while voice mode is on.

**Which character (operator, 2026-12-25: "why is Memo still a babyface?", then "I think the character should be an entity on the graph"; in progress: local commits on `main`, not deployed).** The characters are entities of the graph: `Character:<name>`, one for each record of the canonical `characters.json` (32 today), with `name` and `data` (the record as the file has it: the constants that differ from the vulcan, and the `boops`, `cues`, `bored`, `roll_lines` and the like). The base, the vulcan, is `FaceData:main.base`. `Face:main.character` is the setting `face.character`, `bit` when none is set (a fresh seat is born as Bit, the root of the forms tree, docs/face-forms.md), and **`Face:main.shown` is the name that is drawn**: `character` when the graph has `Character:<character>` (its `data` is set), the baby otherwise, with no error. Each surface takes that one source: the page through `NowView.sv.character` and `FaceData:main` (below), a babydroid app through the door's entity read of `Character:<shown>`, and the console through the file `face/character.json`, `{"name": <shown>}` (`Face:main.character_file`, written by the same setter as `age.json`, into the fs root); the player reads the `character.json` of the fs root (`IN`) first and the file of its own folder when there is none (that one stays for a test run and for a seat that writes none). The console is sent the name, not the constants: it draws from its own copy of `characters.json`, the file the seat's data is made from, until the Python player goes (docs/face-renderer.md, slice 6). The page has only the records its cells can draw (the baby: `FaceData:main.chars` of the page, below), so for any other name it draws the baby until that head is built. **Names are proposals, not approved:** `Face:main.shown`, `Face:main.character_file`, `Character:<name>.data`.

**The character is DATA, one source.** The source is `characters.json`: the canonical copy is `graphlink-face/reference/characters.json` in the graphlink repository, and the vulcan is `graphlink-face/golden/base.json` there; `tests/fixtures/face/characters.json` and `base.json` are copies. `node tests/js/gen_face_chars.mjs` (a name, a proposal; a node script, since behaviour is not Python here) writes two packs from them, and **both say GENERATED and are never edited by hand** (`node tests/js/gen_face_chars.mjs --check` says whether they are what the files make). `membrane/apps/barest.c1f/face_chars.c1f` is the page's (it imports `dom`, so the seat sends it to the page): `FaceData:main.base` and `FaceData:main.chars`, the records of the characters the page's cells draw (the generator's `BUILT`: the baby), the boops among them. `membrane/apps/barest.c1f/characters.c1f` is the seat's (no `dom` import, so it is not sent): the vulcan and ALL the records, and two setters that make `FaceData:main` when the seat starts and one `Character:<name>` (`name`, `data`) from each record, so a record on the graph is the record of the file, constant for constant. The tests hold the page's pack to the files (`tests/js/face_cells.test.mjs`), both packs to the generator (`tests/js/gen_face_chars.test.mjs`: all 32 records read back from the text, floats kept as floats, a hand edit found) and the entities to the files, the name to the file of the fs root (`seat-tests/tests/face_feed_1143.rs`). **The size:** the largest record (Butters) is about 6.6 KB and the whole file 134 KB compact; the 65,536-byte value cap is a graphlink peer setting, not a field cap, and no record is near it. A new character is a new record of the file, then the generator: not new page code; to have the page draw it, add its name to `BUILT` once its parts are built. **Built in the cells: baby. Not built, each for a part the cells do not draw yet:** vulcan and bubblehead (hair), tux and babytux (the crown and the light patches), aging (the keyframe blend), cossack (the lock and the moustache), octopus (arms, mantle spots), and the pupil socket and ring of `paint_up`; the other records are data on the graph that the cells do not draw yet. **The page's boops are the records' own** (`chars[name]['boops']['pokes']`, each `{text, look}`): the page shows the `text` today.

**The pose.** The mood: `NowView.sv.mood_word`, the nearest word of `Mood:main` the Now page's state read returns (with the dials, `mood`). `HeadView.poses` is the page's table word -> (eyes open, brow raise, brow tilt, mouth curve, mouth open) from the console's `POSES` (24 words and `neutral`); the renderer's pose is (eyes, look 0, look down 0, brow raise, brow tilt, curve, mouth open). The blink: the eyes are shut (0) for one tick in ten seconds (the shell's clock `Shell.tick`). The mouth: while `VoicePage:main.speaking` is true it opens in a fixed pattern of the clock; it is NOT in step with the audio (voice.js reports a boolean, no level), and a closed mouth takes the mood's curve.

**The head behind the chat (docs/messenger.md, "The chat on the Now page").** On the Now page the page head is drawn all the time, large and dimmed behind the chat, not only in voice mode: its grid is the measured size of `DomNode:now:head`, the blink, the turn and the mouth run while the Now page is shown. There is no small head per reply.

**The turn (built for the baby).** `face_cells.c1f` also has the console's 3D head (`headrender.py`, `Head3D._map`): per cell, the ray hits the head's ellipsoid turned by yaw and pitch, the jaw taper is iterated three times, the ear plates and the light (`LIGHT`, `LIGHT_GAIN`) are the console's, and the dither's bucket is the pose's yaw and pitch in 15 degree steps (`EDGE_BUCKET_DEG`). At yaw 0 and pitch 0 the cells are the 2D face, as on the console. Sine and cosine are Taylor series (13 terms, `HeadView.trig`) and the square roots are Newton steps, since the engine has neither. **The proof is a second golden check:** `tests/fixtures/face/golden3d.json` (`gen_golden3d.py`, the Legion's renderer read-only) holds 48 frames (28 and 60 rows, the poses neutral, happy, open, blink, eight angles) and `tests/js/face_turn.test.mjs` asserts the page's rows equal them cell for cell. A row the head cannot reach does none of the turn's work. The cost of a turned frame on the wasm engine (node, this Mac): about 0.3 s at 30 rows, 2.5 s at 60 rows, 5.5 s at 80 rows when the angle changes; a change of pose at the same angle about 0.05 s at 30 rows (the turn is cached).

**The idle turn and the boop.** While voice mode is on the head sweeps by itself: yaw `14 sin(0.3 t)` and pitch `6 sin(0.19 t)` degrees, in whole degrees, the clock read in half seconds (`HeadView.swing`), so a frame is drawn only when a degree changes; a test or a later gaze that writes `HeadView:main.yaw` or `pitch` replaces the sweep. A click or a touch on the head shows the character's next poke (the console's `boops`, `FaceData:main.chars[name]['boops']`; the baby's ten) as a line under the head for three seconds. **Proposals, not approved:** 14 and 6 degrees (the console's limits are 35 and 20), the speeds, the half second step, three seconds. The sweep is slow on purpose: at 30 rows a frame costs about 0.3 s, so a faster turn would not keep up.

**The pace: the head never degrades the page (built; operator, 2026-12-24: "memo page renders with like 1 fps now").** The engine runs on the page's one thread, so a frame the head takes a second to draw is a second the whole page stands still. **Measured** (wasm engine under node, this Mac at a load average of 10, so every figure is pessimistic): the idle sweep draws a turned frame about every half second, and a turned frame costs about 0.4 s at 28 rows and 1.3 to 1.6 s at 50 rows, so 8 s of page time cost the engine 6.8 s at 28 rows and 21 s at 50 rows (the page cannot keep up and shows about one frame a second); with the turn off the same 8 s cost 0.13 s at 50 rows; while Memo speaks the mouth changes every tenth of a second and each change redraws the face (2.4 s of 8 s at 28 rows, 8.5 s at 50 rows with no turn, 35 s at 50 rows with the turn). So the head watches its own pace. The page's clock ticks every tenth of a second and reads the time, so a tick that comes late says the engine was busy with the last frame: the setter `head-beat` of `HeadView.ten` notes, once per tick, the tenth, the grid and how many ticks the grid has had (`HeadView.mark`), and a gap of more than two tenths between two ticks of the same grid, while the head was sweeping by itself (no yaw written) or speaking and the page was shown, sets `HeadView.slow` to that grid's rows. At a grid marked slow (`HeadView.allow` is false) the idle sweep stops (the face is drawn flat, the cheap path) and the mouth steps at most every half second instead of every tenth; a new grid (the window is resized) is tried again, the first two ticks of a new grid are the texture being built and are not counted, a gap of more than ten seconds is a page that was asleep and is not counted, and a hidden page is not counted (the browser slows its timers). A frame already running cannot be cut short and a frame is never queued behind another: the clock is one timer, so a late tick is one tick, not a pile. A turn written by a test or a gaze (`HeadView:main.yaw`, `pitch`) is not the idle sweep and is not stopped. **Proposals, not approved:** the budget of two tenths of a second between ticks, ten seconds for a sleeping page, the half second step of the mouth when slow. **Not done:** a seat-side renderer (docs/face-renderer.md is the design for one renderer for the page and the console) is what lets the page turn at any size.

**Not built (each is a later slice, none is done):** the characters above (only the baby's head turns); the console's ease of the turn (`HEAD_TAU`, `HEAD_BACK_TAU`) and its idle schedule (`IDLE_TURN_S`); the turn toward the pointer; easing of the pose between moods (the page shows the nearest word's pose at once, not the blend of the three nearest); gaze following the activity; irregular blinks; the mouth following the speech level; the console's quantising of the pose.

**Constants tried, not decided (each awaiting the operator's yes):** 14 px per row and the limits 16 and 80 rows, the blink every 10 s for one tick, the mouth's four openings (0.2, 0.7, 0.4, 0.9 of its range, by the tenth of a second), the column's voice height (68vh, its existing max-height).

## 5h. The robot heads of the generalist line (design; drawn and live: 5m, 5s)

The forms of the two robot lines of the development tree, Bit, Kilobit, Megabit (the bitline) and Byte, Kilobyte, Megabyte (the byteline), (docs/face-forms.md section 2a) are drawn as friendly ROBOTS, not as people; the animals and people forms stay natural. They are our own drawings from scratch, not copied from any real robot character, in the console's shaded-ramp look with its ragged edge. **Drawn in a scratch copy on the Legion (5m), not in the live files; until it is live, the six forms wear the `bubblehead`.**

- **Bit:** a tiny, nearly cubic head; two square pixel eyes; a single blinking dot for a mouth; one short antenna.
- **Byte, Kilobyte, Megabyte (the byteline):** a bigger Bit with a round bite taken out of its outline at one upper corner (a plain round bite, drawn from scratch: not any company's logo, no stem and no leaf); the eyes and the dot mouth are Bit's, larger; the bitten head is kept and grows at each step (operator, 2026-12-24). The LED row of eight and the grille are dropped.
- **Kilobit, Megabit (the bitline):** plain, bigger Bits, no bite; Megabit may carry, as proposals (not approved), a panel seam, a mouth that is a bar of cells and a small status light.
- **The mood** is shown by the cells' shapes: happy = curved cells, sad = drooping, surprised = big, a blink = a line.

**How, in the same renderer.** New characters (proposed names `bit`, `byte`, `kilobit`, `kilobyte`, `megabit`, `megabyte`, in `characters.json`, replacing the `bubblehead` for these forms once built); a `squareness` parameter (a box-like shape on the same 3D turn); new parts, drawn as the cossack's lock and the octopus's arms are (the pixel eyes, the antenna, the bite, the seam, the status light); and a `scale` parameter in (0, 1] that shrinks the head inside the same box with its centre kept (proposals, not approved: Bit 0.32, Byte 0.42, Kilobit 0.52, Kilobyte 0.62, Megabit 0.8, Megabyte 1.0). The sizes follow the real ladder of the units, which alternates, bit < byte < kilobit < kilobyte < megabit < megabyte (a byte is eight bits, a kilobit a thousand bits, a kilobyte eight thousand, and so on), which is why the sizes of the two lines interleave: Bit 0.32, Byte 0.42, Kilobit 0.52, Kilobyte 0.62, Megabit 0.8, Megabyte 1.0. Bit looks small on purpose: it is the smallest form and the two lines grow from it. Its size, `SCALE` 0.32, is the one the operator approved on the console screen with the patched preview ("perfect", 2026-12-24); the smaller sizes tried before it (0.05 to 0.18) were seen on a player that ignored the scale, so they are discarded. **Where the scale is applied (not built in the live files).** The Legion's `live_player.py` builds its head with `faceparam.FaceR(*key)` and `headrender.Head3D` directly (`mood_face_rows`), so a character's `SCALE` had NO effect in the live player until the preview copy was patched. The scale must be applied where `mood_face_rows` builds the `FaceR`: a smaller grid of `key` x `SCALE`, its rows centred in the key grid (the same as the prototype's `face_bit/scaled.py`); the same in the page's head port (`face_cells.c1f`) and in the roll path. The robot line's body brightness is `BODY_B` 0.55 and `BODY_SHADE` 0.75 (proposals, operator-approved on the same preview): the first prototype's darker body (`BODY_B` 0.27) made the eyes and the mouth float like the Cheshire cat's grin.. The renderer's files, here and on the Legion, are being edited by other work, which is why this is a design.

**The bit-flip (an idle gag of Bit only; built and live: 5m, 5s; operator, 2026-12-24: "bit should be flipping sometimes").** At random intervals (proposal: every 3 to 10 minutes) Bit's head inverts its brightness for about 0.3 s: dark and light swap, a bit going 0 to 1, the shading ramp is reversed and the body and eye cells are swapped. The subtitle row shows a short line for the flip, chosen from the character's data (`flip_lines`, for example "0 -> 1", "flip!", "cosmic ray."), and then he flips back looking a little dazed (a short startle look). An alternative is recorded and is not the first: a 180-degree roll tumble using the roll of the rotation fall. Like the sheep gag it is pure drawing: it writes no files, touches no state, any exception restores the normal face and logs a traceback, and it never starts during a rotation fall or a poke gag. Proposals, not approved: the interval (3 to 10 minutes), the duration (0.3 s) and the list of lines. Checks it needs: at the start and at the end of a flip the head is identical to the normal frame (the restore is exact); a flip never starts during a rotation fall or a poke gag; an exception in the flip restores the normal face.

**The checks the build needs,** for every character of the line, on the console and on the page: at `scale` 1.0 and `squareness` 0 the cells are identical to today's golden frames; at the smallest scale the whole head and its parts are inside the box; both "eyes" (the square pixels) are visible at every roll and yaw; the page and the console agree cell for cell at the six scales.

**Prototype result (Bit; a scratch copy of the renderer on the Legion, `face_bit/`; at the time nothing live changed, Bit is live since 5s; every number is a proposal, not approved).** The copy of `faceparam.py` and `headrender.py` got these constants, each defaulting to today's look: `SQUARENESS` (the head's cross section is |x/a|^p + |y/b|^p = 1 with p = 2 x SQUARENESS; the boxy surface has no closed form, so `Head3D._map_sq` finds it per cell by a search along the viewing ray, with the same texture, light and ragged edge as `_map`), `EYE_SHAPE` (the eye outline's exponent; 8 = a square pixel), `EYE_LINE` (a closed eye's thickness), `EYE_ARCH` and `EYE_DROOP` (a smile bends the eye into an arch; the worried tilt sinks its outer end, an angry one raises it), `MOUTH_B` (the mouth's brightness: a lit dot) and `SCALE` (the head's size in its box: the same renderer runs on a grid of that share of the box and is centred, so nothing is resampled). The `bit` character: `SQUARENESS` 2.6, `HEAD_A` = `HEAD_B` 0.60 (a square in pixels, since the box is twice as wide as tall in cells), `HEAD_C` 0.58, `SCALE` 0.45, a dark body (`BODY_B` 0.27), pixel eyes (`EYE_SHAPE` 8, `EYE_RX` 0.11, `EYE_RYK` 0.20), `EYE_ARCH` 1.0, `EYE_DROOP` 0.9, `EYE_LINE` 0.07, a dot mouth 0.07 wide that is lit (`MOUTH_B` 0.95), and one antenna drawn as a stroke of the octopus's arm machinery (a thin stalk off the top, a ball at its end in the accent colour). Checks (`check_bit.py`): the ten old runs (the characters and `aging` at five ages, four poses, five angles, two sizes) are IDENTICAL to the original files; Bit's 2D face equals its 3D head at yaw = pitch = 0 (0 differing cells at 160x80, 120x60 and 60x30); both eyes keep at least 4 cells (Butters: the open eye; his missing eye is checked separately: the same closed lid over 42,804 samples of blink and gaze, nothing brighter than 0.7 in it) at every turn of a grid of 40 turns and stay inside the box. What it shows: the moods read at 120x60 and larger (an arch, a drooping eye, a big eye); at 60x30 the head is about 8 rows tall and the moods blur, so the page needs a grid of about 80x40 or more for Bit to read. Then it was put on the console screen from a scratch copy of the player, which had to be patched to apply `SCALE` (see above); the operator approved Bit at `SCALE` 0.32 ("perfect") with a lighter body (`BODY_B` 0.55, `BODY_SHADE` 0.75), because the darker 0.27 made the features float like the Cheshire cat's grin; the sizes below 0.32 that were tried first were seen on a player that ignored the scale and are discarded. The preview reads `characters.json` once when the player starts, so a changed constant needs the preview restarted (only the boops are read again). Not done: the roll of a boxy head (`_map_roll` assumes the ellipsoid), the page's port (`face_cells.c1f`), the byteline's bite, Megabit's seam, and the mouth dot blinking with the eyes.

## 5i. The owl, the cat and the crow, and Butters' battery and sounds (the first prototypes of the owl and the crow were drawn again, 5p and 5q; Butters is live: 5s)

Operator 2026-12-24 ("show me what was next"): the three heads the forms tree has no head for after the robot line (`docs/face-forms.md`: Owl, Cat, Crow) were drawn in a scratch copy of the Legion's face directory and shown on its screen in a time-limited preview (a transient unit with the viewer's `--test-head` sweep, one head at a time, no cycling; the unit gives the screen back to the viewer by itself). The live files, `character.json` and the services were not changed; the page head does not have them. Every number is a **proposal, not approved**.

What the renderer got (scratch copy only; the old characters render identical to the live files, hash-checked for vulcan, bubblehead, tux, baby, babytux, cossack, octopus and aging at five ages): `EAR_POINT` = (base u, base v, tip u, tip v, half base width), a pointed ear standing up from the head's top, drawn on both sides (`()` = none; the leaf ear `EAR_W` stays); `EAR_INNER` = (share of the ear's width, brightness), the ear's inner triangle; `EYE_SLANT`, the eye's outer end sitting higher; `MOUTH_DOUBLE`, a 'w' mouth; and the 3D head looks for ears in a wider window (|u| 0.10 to 0.80 and v from -1.0, it was 0.30 to 0.70 and from -0.75), since an ear on top lies nearer the middle than a side ear.

- **Owl**: redrawn, see 5m.
- **Butters** (the cat form, id `cat`; named after the operator's own tuxedo cat, who has one eye and weighs about thirty pounds; Mrs Chippy is the historic credit): a soft, heavy house cat in black and white on a one-colour screen. A round, wide head (wider than tall, full cheeks with feathery cheek tufts, a soft double chin), a body of warm mid-tones with a longer, feathery edge (more dither, a gentler gradient to the face: `EDGE_FADE` 0.30/0.55/0.80, `EDGE_DROP` 0.60/0.32/0.10), and big bright white parts: a wide blaze tapering up the nose between the eyes, a muzzle with whisker pads, a chin, a second chin and a bib at the bottom edge. Short, broad, soft ears set wide with blunted tips (`EAR_BLUNT` 0.30: the tip is a cluster of cells, never a point), a darker inside, tilted a little outward; a small button nose in the accent colour, a tiny 'w' mouth, finer whiskers. The open eye is big and soft with a half-lowered upper lid in the neutral pose (`EYE_LID` 0.42, it lifts as the eye opens: a sleepy, content look). The **missing eye is his left, the viewer's right**: a gently closed, slightly sunken lid, a soft curved line like a sleeping eye, no pupil and no light, the same at every blink, gaze and angle. The side is one data value, `MISSING_EYE` (`"left"`, `"right"` or none) in the character and `MISSING` in `make_heads.py` (which also puts the amber accent behind the open eye only); flipping it is that one value and a re-run. The first cat read as a pig (small low ears, a broad bright muzzle, wide cheeks) and was redrawn; the second was tall and dark with sharp ears; the character key `cat` is dropped for `butters`. Boops in his voice (dignified, a little theatrical, hungry, and about his size: "I see you with my one good eye.", "I am not big, I am fluffy.", "Thirty pounds of dignity.", "Do not lift me.", "Feed me."), toast "Butters is resting one eye. Do not wake him." All numbers are proposals, not approved.
- **Crow**: redrawn (a third time), see 5n.

**Butters' battery behaviour (built in the scratch copy of the player, `~/face_heads`, and live since 5s; Butters only, the other characters keep the generic battery looks, a later design: starved or chonky).** The operator's cat does not look hungrier when his battery dies: he gets loud, and once plugged in he turns his back on you because he is eating (the plug is the food bowl). The player reads the real battery (`/sys/class/power_supply`: `capacity` of the `BAT*` entry, and `status` or an AC entry that is online) once a second; a seat with no battery gets no behaviour at all and no exception. For a test, `FACE_BATTERY_FILE` names a file holding `<percent> <charging|discharging>` that replaces the real read (only when set). The behaviour belongs to the character whose data has `battery: "butters"`; its lines are character data (`meow_lines`, `chomp_lines`, `done_line`) and so is the rear figure's drawing (`rear`). Every number below is a **proposal, not approved**.

1. **Fine:** 15% or more, or charging: the normal Butters.
2. **Complaining:** below 15% (`THRESH_COMPLAIN`) and unplugged: a meow now and then, the subtitle one of `meow_lines` (not a cat's meow but an annoyed person saying it: "meow.", "Mrrow, seriously?", "MEOW. I said MEOW.", "MEEOW!": the more exasperated the lower the charge), the mouth wide open, a small head shake and the open eye squinted while he meows; the lower the charge, the more often (every 5 s at 15% down to every 1.2 s) and the wider the mouth and the shake. At 5% or less (`THRESH_LOUD`) he does not stop: the last line, "...meow. MEOW. Meow.", flat and tired, with the shake and the squint constant. The sound is in the next paragraph.
3. **Eating:** plugged in while complaining, he stops complaining and, for the next 2 points of charge (`EAT_POINTS`, counted from the level at the plug-in moment, not time), turns away (0.6 s, `TURN_S`: the front squashes to a line through the centre and the back grows from it) and shows his **head from behind** (`rear.head_back`, the same drawing as the muted head's, 5f: his own head and ears with the face taken off; **nothing below the head is drawn**: no rump, tail, feet or bowl; operator 2026-12-25: "no ass should be shown"). The head bobs down and up twice a second (`CHOMP_HZ`, by `BOB_ROWS` rows) and the subtitle cycles `chomp_lines` ("zap zap zap", "BZZT", "crunch crunch (spicy)", "...do not look.", "nom. tingly."). Content and focused.
4. **Done:** after the 2 points he turns back (0.6 s), blinks, and for 4 s (`DONE_S`) the subtitle and the first poke line is `done_line`, "That was adequate." A licking pose is not built.

An unplug during eating goes back to complaining below 15% and to fine at 15% or more (the plug is the food: taking it away is what ends the meal). The rear view is drawn from scratch inside the unit circle of the figure's box (the smaller side), so it stays inside at every roll and size; rolled, the figure is drawn rotated.

Checks (`check_butters_battery.py`, scratch): the state changes at the thresholds; the eating ends exactly after +2 points from the plug-in level (not at +1); an unplug during eating; no battery files, an empty directory or a garbled test file: nothing happens and no exception; another character never leaves fine at 4%; the rear view and the turn's squashed frames stay one cell inside the box over sizes (160x80 to 80x40 and a 3:1 box), rolls and bob, tail and spark phases; nothing but sparks is drawn in the place where a head would be (between the legs, above the socket); the turn lasts 0.6 s; the meow line gets louder as the charge falls; the old characters are identical (hash). A second check, `check_player_battery.py`, runs a copy of the player in a temporary folder on a fake battery file and reads what it logs and draws: the states in order (complaining, eating, done, fine), a meow, the constant meow at 4%, a chomp line and the done line on the screen bytes, no traceback (the touch device, which a normal user cannot open, is the one error it lets pass). `battery_demo.py` plays a scripted story (80% for 10 s, 14% for 10 s, 9%, 4% for 10 s, plugged at 4% and climbing one point per 3 s to 8%, 20% for 10 s) into `FACE_BATTERY_FILE`, so the story can be watched without draining the real battery.

Not done: a licking pose, the rear view in the live files and the page, and the old rear drawing (a rump, a tail, feet and a socket with sparks) is gone. Proposals to decide: `THRESH_COMPLAIN` 15%, `THRESH_LOUD` 5%, `EAT_POINTS` 2, `TURN_S` 0.6 s, `DONE_S` 4 s, `CHOMP_HZ` 2 per second, `CHOMP_LINE_S` 1.4 s, the meow cadence 5 s to 1.2 s, `MEOW_LEN` 1 s, the head shake 4 degrees at 7 Hz, the squint factor 0.45.

**Butters' sounds (live; played only when `FACE_SOUND` is set in the player's environment, which the face service sets since 5s; the system volume rules and the file `mute` in the face folder is the switch).** Not a cat: an annoyed person saying "meow", made by a small formant synthesiser of our own (`voice.py`; no recorded sound, no download, no licence to carry; the research-only voice of the voice peer is not used). A glottal pulse source (a buzz at a base pitch) is shaped by three vowel-formant filters that glide through the sounds of the word, m (a nasal murmur), e, o, w, with a falling, sulky pitch contour and a breath noise tail like a sigh. The louder and longer, the lower the charge: at 14% a dry "meow." (about 0.55 s, quiet, a low pitch), at 9% an exasperated one (longer, higher, a wider fall), at 4% and below the flat, tired "...meow. MEOW. Meow." (three, one soft, one loud, one soft, in one level voice). Eating makes a zap (a short crunch of filtered noise and a buzz at a mains-like pitch with crackles) at every chomp, and done a short satisfied hum. It will sound robotic: a formant synthesiser of a few filters speaks like a 1980s speech chip, not a person, and the operator's reaction is the test. The sounds are rendered to wav files once (a cache folder `sounds/` next to the player) and played with `aplay` through the system's own volume: no software gain, the mixer is not touched, the peak is kept at 0.7 of full scale, and only one sound plays at a time. **The playback device is chosen by name, once, when the first sound is asked for** (the default device of the Legion is the HDMI output, which has no speaker: `aplay` fails there with "dmix unable to open slave", and card numbers change between boots, so none is written down): `aplay -l` is read and the first playback device that is not HDMI or DisplayPort is taken, an analog one ("Analog" in its name) before any other, and `aplay` is called with `-D plughw:<card>,<device>`; `FACE_SOUND_DEVICE` (a full device string) overrides it for a test. With no such device the player logs one line, "no analog playback device", and stays silent; when `aplay` itself fails its error text is logged once, so a failure never hides again. A seat with no sound device (no `/dev/snd` or no `aplay`) plays nothing and raises nothing. Constants (all proposals, not approved): the base pitch 130 to 190 Hz by level, the durations 0.55 to 1.0 s, the peak 0.7, the formants (m 250/1000, e 530/1840/2480, o 570/840, w 300/610 Hz), the sigh the last quarter of the meow, the flat one 2.8 s (soft, loud, soft, 0.18 s apart, repeated every 4 s), the zap 0.5 s at 100 Hz, the done hum 0.45 s. Checks (`check_voice.py`): the synth returns sound of the right length, the loudness and length rise as the charge falls, nothing clips, the same call gives the same bytes, the murmur is darker than the vowel (a spectral centroid), the player plays one wav per event through a fake `aplay` and never without `FACE_SOUND`, never without a device, and never raises; the device choice from a fake `aplay -l` (the analog device chosen and the HDMI one ignored, the `-D` argument present, an HDMI-only listing silent with one log line, an `aplay` failure logged once). Three sample wavs (meow at 14%, 9% and 4%) and the zap and the done hum are in `sounds/` of the scratch folder; nothing has been played on the Legion.

Linked to the pending auto power-save on unplug (a separate `Power` entity design: both read the same battery state and the unplug event).

Checks (`check_heads.py` in the scratch copy; passes): the old characters identical; for each head at 160x80, 120x60 and 80x40: the 2D face equals the 3D head at yaw = pitch = 0 (0 differing cells for Butters), both eyes keep at least 4 cells (Butters: the open eye; his missing eye is checked separately: the same closed lid over 42,804 samples of blink and gaze, nothing brighter than 0.7 in it) over 40 turns (yaw -35..35, pitch -20..20) and 2 poses, the figure stays inside the box at every turn and at rolls of 45 and 90 degrees, no exception.

Not done: none of it is in the live `faceparam.py`/`headrender.py`/`characters.json`, the page's `face_chars.c1f` or the roll path. `check_roll.py render` (every character at every roll) fails for Butters at 120x60 and 160x80 ("inside the box at every roll": false, smallest roll scale 0.75 and 0.77); that is in the copy as it was before the whale, owl, crow and octopus work, and nobody has looked at why.

## 5j. Cues and soundpacks (live since 5s; built in a scratch copy of the player, `face_cues/`, and in the seat's pack)

Any seat can make its head react with a sound, a movement and a line: the unnamed seat (`seat_name` Bob) as well as a named one like Memo. A **cue** is a named event the seat writes, and a character may carry a **soundpack** for it, like the sounds of an old desktop (startup, notify, error). Everything is optional: a character with no `cues` does nothing when a cue arrives, and no error is raised.

**The trigger (one write, no tool).** The seat sets `Face:main.cue` to a cue name (`Face:main.cue = 'done'`). `Face:main.cue_at` is the clock at that write, and `Face:main.cue_file` is the text of `face/cue.json`: `{"cue": <name>, "at": <the clock>}`. It is written by the same setter as the other files of 5f (`Face.out`), so it is in the fs peer's folder whenever the link is up. The player reads `face/cue.json` the way it reads `age.json` and `touch.json`; it plays a cue when `at` is not the one it saw last. The `at` it finds when it starts is the baseline: a cue written before the player started is not played again. The engine drops a write that changes nothing, so the beat lets the cue go: `Face:main.cue` is cleared to the empty name `CUE_HOLD_S` (3 s, proposal, not approved) after the write, and the file then says `"cue": ""`; the same name written again later is a new event. An unknown name, a character with no `cues`, an empty name or a half-written file: nothing happens.

**The names** (proposal, not approved): `startup` (the seat came up), `notify` (something for the person), `done` (a job is finished), `error` (a refusal or a fault the person should know of), `question` (the seat asks the person), `thinking` (a long job begins), `plugged` and `unplugged` (the power), `low_battery`, `idle` (nothing has happened for a long while).

**The data.** A character of `characters.json` may have `cues`: `{<name>: {"sound": <recipe>, "anim": {"name": <animation>, "ms": <n>}, "line": <text>}}`. Each of the three parts is optional, `ms` is optional (the animation's own length below), and `line` is the subtitle while the cue lasts (the longer of the animation and the sound, at least 2 s: a proposal).

**The sound recipes.** A small synthesiser of our own (`voice.py`: no recording, no download, no licence; it will sound like a machine, and a character's voice is the recipe). All numbers are in the recipe; the peak is fixed (0.7 of full scale) and the loudness is the system's volume alone: nothing changes the mixer. A frequency is between 20 and 7,999 Hz (the sample rate is 16,000).
- `beep`: `{"kind": "beep", "notes": [880, 1175, 1568], "ms": 90, "wave": "square" | "sine" | "triangle", "gap_ms": 20}`. One note per entry in `notes` (Hz; `0` is a rest), `ms` each.
- `chirp`: `{"kind": "chirp", "f0": 400, "f1": 1200, "ms": 120, "wave": "sine" | "triangle" | "square"}`. A sweep from `f0` to `f1`.
- `noise`: `{"kind": "noise", "band": "low" | "band" | "high", "ms": 80, "env": "decay" | "swell" | "flat"}`. A filtered burst (a click, a crunch, a hiss).
- `tone`: `{"kind": "tone", "voice": "bell" | "hoot" | "whistle", "hz": 660, "ms": 600}`. A sine with the overtones of a bell, an owl's hoot or a whistle.
- `formant`: `{"kind": "formant", "vowels": ["m", "e", "o", "w"], "hz": [130, 95], "ms": 600, "breath": 0.1, "sigh": true}`. A voice: a buzz shaped through the vowels one after the other (`m e o w a i u`), its pitch going from the first `hz` to the last, a little breath, and a sigh at the end when `sigh` is true. This is what a person's "meow" or "hmm" is made of.
- `seq`: `{"kind": "seq", "parts": [<recipe>, ...], "gap_ms": 30}`. The recipes one after another (a part is not a `seq` itself).
- `builtin`: `{"kind": "builtin", "name": "meow" | "flat" | "zap" | "done", "level": 0..1}`. Butters' own sounds of 5i (the annoyed-human meow at a level, the flat three meows, the zap, the satisfied hum): they are Butters' soundpack, kept as they are.

**The animations** (a fixed list; the player draws them as offsets of the head's turn, the eyes, the mouth or a squash through the centre line; the default length in brackets): `nod` (the head dips and comes up, 600 ms), `shake` (a no, three swings that fade, 700), `tilt` (a curious turn and tilt held a moment, 900), `bounce` (two quick small hops of the head, 500), `blink` (two blinks, 400), `squash` (squeezed sideways and back, 500), `spin-eyes` (the eyes go round twice, 1200), `shiver` (a fast small tremble, 600), `pop` (the eyes wide, the mouth open, the head up and back, 400). An unknown name is not drawn.

**Quiet.** Sound plays only with `FACE_SOUND=1` in the player's environment, through the analog device found by name (5i), one sound at a time. A file `mute` in the player's folder (`FACE_MUTE_FILE` names another) silences every cue's sound; the animation and the line still show. A cue that arrives less than `CUE_GAP_S` after the last one played is dropped (not queued), so a seat cannot machine-gun: 2 s (proposal, not approved). A cue arriving while a sound plays still shows its animation and line.

**The check.** `check_cues.py` (in the scratch copy) validates the `cues` of every character in a `characters.json` against the lists above (names, kinds, animations, numbers, frequencies below 8 kHz), renders every sound to be non-silent, not clipped and the same on every run, and is the one a head's data is run through before it is handed over. The seat's part has its own test (`seat-tests/tests/face_feed_1143.rs`: the write of `Face:main.cue` is the file).

**Built: the head's part in the console face (live since 5s) and the seat's part in the pack.**
- The seat's part is in the repository: `membrane/packs/face.c1f` (`Face:main.cue`, `cue_at`, `cue_file`, `cue_hold_s`, the fourth file of `Face.out`) and its test, `a_cue_the_seat_sets_is_a_file_the_head_reads_and_is_let_go_so_the_same_cue_can_come_again` in `seat-tests/tests/face_feed_1143.rs`.
- The head's part: `cue.py` (the schema, `anim_at`, the state `Cues`), `voice.py` (`render`, `recipe_ms`, `Speaker.play_recipe`), the player's cue code in `live_player.py` (`cue_tick`: the file read four times a second and the sounds started; the offsets of the animation in `mood_tick`; the squash in `bat_rows`; the line in `poke_sub`, after a poke's line and before the battery's) and `cues` as a data key in `faceparam.DATA_KEYS`. Its checks: `check_cues.py` (the schema, the synth, the animations, the state, the speaker, every character's data) and `check_player_cues.py` (a copy of the player with a fake `aplay` and a cue file: the baseline, the gap, the mute, the line, the sound, the head's movement).
- The data: Butters' soundpack is his 5i sounds as `builtin` cues, and the baby's is soft chirps and beeps, in `characters.json`; the other heads' packs are in their own sections (a head's data is run through `check_cues.py` before it is handed over). The cues of a character are read when the character is first heard, so a change to them takes a restart of the player, like the constants.
- Going live: done, 5s. The seat's part is in the packs Memo runs; a cue the seat writes (`Face:main.cue`) is read and played by the live player. Memo's own help does not mention the face yet, so no model writes a cue until it does.
- **The power cues: `plugged`, `unplugged` and `low_battery` (the player raises them itself; in progress on the main branch of graphlink until the operator has seen them on the screen).** Until now nothing raised them: the seat's packs do not write them and the player did not read the charger, so the only reaction to a plug was Butters' eating. Now the player reads the power supplies about once a second (`plug.py`: the charger is any supply named `A*` or `*ADP*` whose `online` is 1, the battery is `BAT*`, both as `battery.read_battery` reads them) and, **on a change**, plays the cue of the head it shows, for **every** character that has the cue in its pack: `plugged` when the charger goes from not online to online, `unplugged` the other way, `low_battery` when the charge falls below `THRESH_COMPLAIN` (15%, 5i, no new number) while it is not charging. The first read after the player starts only sets the baseline: a state it started in raises nothing. A steady state raises nothing, and each change raises one cue once (the `CUE_GAP_S` gap of 5j still drops a cue that comes too soon after another). **Butters keeps his own reaction and the cue does not play with it:** while his battery machine (5i) reacts, `plugged` while he complains (he eats instead), `unplugged` while he eats or is done, and `low_battery` (he meows from the state itself) are not raised for him; every other change is. **A head turned away** (muted, shown from behind, 5f) plays the cue at once, as it plays from the front: the head's own movement and squash, its line and its sound show from behind too. `startup` and `idle` are raised by the player too (5v); `notify`, `done`, `error`, `question` and `thinking` are raised by nothing yet: the seat's packs never write `Face:main.cue` (only a model with the entity tools can), and writing it from the seat's own events is the seat's c1f work, not the player's. Tests: `graphlink-face/reference/test_plug.py` (a fake power-supply folder: a change 0 to 1 raises `plugged` once and 1 to 0 `unplugged` once, a steady state and the start raise nothing, a fall below the level raises `low_battery` once, Butters' own reactions are skipped, a turned head plays the cue like a facing one).
- Not built: the seat deciding by itself when to write a cue (nothing writes `Face:main.cue` yet: a seat's model can write it with the entity tools, and the model-facing help does not mention the face), the mute switch as anything but a file, and any recorded sound.

Proposals in this section, all not approved: the ten cue names, the lengths of the animations, `CUE_GAP_S` 2 s, `CUE_HOLD_S` 3 s, the 2 s least for a line, the `mute` file as the switch, the numbers in the recipes of the heads' data.

## 5k. The dolphin, the dog, the parrot, the axolotl and the hedgehog, with their boops and cue packs (drawn in a scratch copy on the Legion, `face_a1/`; live since 5s)

Operator 2026-12-24 ("draw all character heads and their animations and sound packs"): five heads of the forms tree (Peep's Dolphin, Dog and Parrot; the Amoeba's Axolotl and Hedgehog, `docs/face-forms.md`) were drawn in a scratch copy of the Legion's face directory. Each was judged by rendering its frames to images (front, turned 25 degrees, rolled 45) and looking at them, over five rounds, not from the ASCII alone. The live files, `character.json`, the page and the services are untouched and no preview was started. Every number is a **proposal, not approved**.

What the renderer got (scratch copy only; both default to today's look, so every old character renders identical, hash-checked against the live files for vulcan, bubblehead, tux, baby, babytux, cossack, octopus and aging): `BEAK_ACC` (1 = the beak is in the accent colour, 0 = in the head's own colour: a snout) and `BEAK_CURVE` (the exponent of the wedge's sides: 1 straight, below 1 an arch); and `cues` is a data key of a character (5j). Everything else is data: the free strokes of the octopus's code (`ARMS`) draw the dog's ears, the parrot's crest, the axolotl's gills, the hedgehog's spikes and the dolphin's flippers, so they hang and swing when the head turns.

- **Dolphin** (`dolphin`; credit: Pelorus Jack and the tale of Arion): a round head that narrows to a short beak, a dark back (`CROWN_V`) over a light belly, a lighter bump on top (the melon), two white eyes with big pupils, a wide smile across the face (`MOUTH_W` 0.40), a blowhole and two short flippers. **The weakest of the five:** a front view has no beak, so it reads as a smiling grey-and-white sea creature (a seal or a whale); the beak only shows when the head turns. It needs a three-quarter figure the renderer does not have.
- **Dog** (`dog`; credit: Hachiko and Greyfriars Bobby): a warm round head, a light muzzle and blaze, a big black nose, a small tongue (accent colour), big eyes with a glint, small brows, a 'w' mouth and two heavy floppy ears. Reads as a friendly dog; the ears are dim (they read best on the dark screen) and the nose is large.
- **Parrot** (`parrot`; credit: Alex, the grey parrot): a pale face patch round each big round eye, a big arched beak in the accent colour with a darker lower half, a forehead band and a fan of five crest feathers with accent tips. **The best of the five**: reads as a parrot or a cockatoo; the beak is a wedge, not a hook.
- **Axolotl** (`axolotl`): a wide, flat, pale head, big dark eyes far apart, a wide smile, a faint blush and three bushy gill stalks each side with accent tips. Reads as a flat smiling head with frills; the gills are stiff (no fronds) and the figure is very wide.
- **Hedgehog** (`hedgehog`): a dark ragged crown over a light face, a ring of seventeen triangular spikes round the top, a pointed light snout with a black nose, bead eyes and small round ears. Reads as a spiky dome over a pointed face; the spikes lie in the plane of the face, so a turned head shows them flat.

**Boops.** Each of the five has its own `boops` (10 poke lines that escalate, 4 nose lines and a toast) and 3 `roll_lines`, in its voice: the Dolphin's "Splash! Nose, not a button.", the Dog's "A wet nose means I am well.", the Parrot's "Polly wants a... poke?", the Axolotl's "Take your time. I am young forever.", the Hedgehog's "Please be gentle.".

**Cue packs** (5j: all ten cues, each a sound recipe, an animation and a line; data in each character's `cues`): the Dolphin's are clicks (`noise` high) and whistle chirps; the Dog's a soft woof (`noise` band, `formant` a/o), a pant (`noise` flat) and a whine (`chirp` down); the Parrot's whistles (`tone` whistle), a wolf-whistle (`chirp` up, then down), a squawk (`noise` swell, `chirp` square) and a mimicked phrase (`formant`); the Axolotl's tiny bloops (`chirp`, 200 to 1,200 Hz); the Hedgehog's squeaks (`chirp`, 1.5 to 3.4 kHz, triangle), a huff and a snuffle (`noise` band); Peep's (`babytux`) peeps (`chirp`, 1.2 to 3.8 kHz); Bux's (`tux`) steady triangle notes and a bray (`formant` a/o). Lines in the voice, e.g. the Dog's `done` "Fetched it!" (bounce), the Parrot's `done` "Job is done! Job is done!" (bounce), the Axolotl's `error` "Lost a bit. It grows back." (shake), the Hedgehog's `error` "*curls up* Not my fault." (shiver), Bux's `startup` "Good morning. Right on time." (nod). Blurp's (`baby`) and Butters' packs are the cue engine's own, copied from `face_cues/` (one source). The sounds have not been heard.

**Checks** (scratch copy): `check_a1.py` (the old characters and aging identical to the live files; for each head at 160x80, 120x60 and 80x40: the 2D face equals the 3D head at yaw = pitch = 0, both eyes keep at least 8 cells over 40 turns and 2 poses, the figure stays one cell inside its box at every turn and at rolls of 45 and 90 degrees, no exception: all pass, after the mouth's box was moved clear of the eyes' box for the Dolphin and the Axolotl, where they overlapped by 0.02 and the 3D head painted the eye over the mouth) and `check_cues.py` of 5j on the whole file (175 checks, all ok).

Not done: none of it is in the live `faceparam.py`, `headrender.py` or `characters.json`; the Dolphin has no side view and the Hedgehog's spikes are flat; the cue sounds and lines are untested by ear and eye on the screen; the Dolphin, Dog, Parrot, Axolotl and Hedgehog have no preview yet.

## 5l. The whale (drawn in a scratch copy, `face_a2/`; live since 5s)

The Sage's third generation (`docs/face-forms.md`: slow and deep, speaks rarely and long). Operator 2026-12-24: "draw all character heads and their animations and sound packs". Every number is a **proposal, not approved**. Data only (`characters.json`, the `whale` entry; `heads.py` and `gen_a2.py` write it); the renderer is `faceparam.py`/`headrender.py` as they are.

- **Shape:** a huge, blunt, wide head (`HEAD_A` 0.62, `HEAD_B` 0.46, an ellipse; a squarer head, `SQUARENESS` 1.4, was tried first and read as a cooking pot), dark above (`CROWN_V` -0.20, `CROWN_DARK` 0.62) and pale below (a light belly patch, `PATCH_B` 0.90).
- **A long smile:** the mouth is a wide arc (`MOUTH_W` 0.47, `MOUTH_AMP` 0.17, `MOUTH_SMILE` 1.0, `LIP0` 0.022, dark: `MOUTH_B` 0) from one small eye to the other, its ends level with the eyes. (The first try put the mouth centre at v 0.43, on the chin's rim, and it could not be seen: the head is centred at v 0.04 and ends at 0.50.)
- **Small eyes far out and low** (`EYE_U` 0.44, `EYE_V` -0.02, `EYE_RX` 0.065: at 0.05 only 2 cells were left at 80x40 when the head turned).
- **Barnacles:** a few light round spots on the forehead (`MANTLE_SPOTS`, the octopus's spot mechanism, slow drift `MANTLE_DRIFT` 0.004, period 23 s); the spot box ends above the eye box (the two must not overlap, or the 2D face and the 3D head differ).
- **A spout:** three free strokes (the octopus's arm mechanism, `ARMS`) rise from the top of the head in a fountain, a short centre plume and two that arc outward and fall; they flutter a little with the head's turn (`ARM_WAVE` 0.02, period 6.5 s). Flippers drawn the same way read as legs and were removed.
- **Slow:** its boops and cues are slow and low (below). Boops: 10 pokes, 4 nose lines, the toast "Deep thinking. Back soon.", 3 roll lines; four of the pokes are about its size ("Eighty tonnes of patience. Poke gently.", "I am not big. I am spacious.", "Please do not call me chonky. I contain a city.").
- **Judged as images** (`whale_final_front.png`, `_yaw25`, `_roll45`): it reads as a big smiling whale-ish blob with a spout; it is the weakest of the four heads, because a whale seen from the front has no silhouette to speak of, and the barnacles do not show at this size.
- **Checks** (`check_a2.py`): the 2D face equals the 3D head at yaw = pitch = 0 (0 differing cells at 160x80, 120x60, 80x40: the first version had 215, 161 and 30 because the spot box overlapped the eye box); the fewest eye cells over 40 turns are 20, 10 and 5; inside the box at every turn and at rolls of 45 and 90; `check_roll.py render`: smallest roll scale 0.98 and 1.00.

## 5m. The robot line drawn: Bit, Kilobit, Megabit, Byte, Kilobyte and Megabyte, with their boops, cues and Bit's bit-flip (built in a scratch copy on the Legion, `face_r/`; live since 5s)

Operator 2026-12-24 ("draw all character heads and their animations and sound packs"). The six robot heads of 5h are drawn, judged on rendered images (front, yaw 25 degrees, roll 45 degrees; the sheets are scratch files, not in the repo), and given `boops`, `cues` (5j) and, for Bit alone, the bit-flip gag. `face_r/` is a copy of the Butters scratch copy (`face_heads/`); the live `face/`, `face-live` and the page are untouched. Every number below is a proposal, not approved, except Bit's own (the operator's: `SCALE` 0.32, `BODY_B` 0.55, `BODY_SHADE` 0.75).

**What the renderer got** (scratch copy only; a character that does not set these renders exactly as before, hash-checked):
- `BITE` `(centre u, centre v, radius)`: a round chunk taken out of the head, a cut through the whole depth of the head (so it stays a bite at every turn and roll; the 2D outline, the boxy 3D mapping and the rolled mapping all honour it). `()` = none.
- **A rolled boxy head stays boxy.** `_map_roll` drew an ellipsoid whatever the `SQUARENESS`, so a rolled Bit became round and the front view and the rolled view disagreed; it now uses the same superellipsoid as `_map_sq` when `SQUARENESS` is not 1, and its width limit is `max(0.70, HEAD_A + 0.05)` for a head wider than 0.65. This is a bug fix the live renderer needs for Bit too.
- `DATA_KEYS` also lists `cues` and `flip_lines` (the player's data, not renderer constants); `scaled.py` takes a roll. The player copy already applies a character's `SCALE` in `mood_face_rows` (5h).

**The six characters** (`gen_robots.py` writes them from `bit`; the scale of a figure on the screen is `HEAD_A` x `SCALE`, so `SCALE` = the ladder's size x 0.6 / `HEAD_A`, and the ladder sizes of 5h stay what they were):
| form | head (a x b) | `SQUARENESS` | `SCALE` | parts |
|---|---|---|---|---|
| Bit | 0.60 x 0.60 | 2.6 | 0.32 | the approved prototype: one antenna with a ball, two pixel eyes, a dot mouth |
| Byte | 0.73 x 0.70 | 3.2 | 0.345 | Bit's face on a bigger head with a bite out of the upper right side (0.74, -0.52, r 0.44); the antenna is on the left, out of the bite |
| Kilobit | 0.62 x 0.54 | 3.2 | 0.503 | wider than tall, two antennae, an amber status light at the lower right |
| Kilobyte | 0.73 x 0.70 | 3.2 | 0.510 | the bitten head, a taller antenna, a light at the lower left |
| Megabit | 0.66 x 0.54 | 3.2 | 0.727 | a bar mouth (`MOUTH_W` 0.20), two taller antennae, two lights, a panel seam at each side |
| Megabyte | 0.74 x 0.70 | 3.2 | 0.811 | the bitten head (0.76, -0.52, r 0.45), a bar mouth (0.14), two antennae, a light and a seam on the left |
Measured at 160x80 the figures are 31, 41, 50, 60, 76 and 96 cells wide, in the ladder's order (Bit < Byte < Kilobit < Kilobyte < Megabit < Megabyte). **Why the byteline's head is bigger than Bit's with the same face:** the bite must clear the right eye (its edge 0.03 or more from it, and the check says the eye cells are identical with and without the bite), and on Bit's own head the corner is only 0.34 from the eye, which leaves a bite of about 5 per cent of the head that reads as a cut corner; on the bigger head the bite is 6 to 10 per cent and reads as a bite. The five larger heads are a little squarer than Bit (3.2 against 2.6). The eyes and the dot mouth are Bit's on every head, so a bigger head has the same face on it.

**Honest verdict, from the images.** All six read as friendly machines: pixel eyes, antennae, lights, a boxy head with the console's soft ragged edge (the renderer's silhouette softening makes the boxes look rounded: not a choice of these heads). The bitline reads as a growing screen (wider, more antennae, seams); the byteline's bite reads as a clear chunk out of the upper right at 160x80 and as a cut corner at 80x40. Weak: the dot mouth is hard to see on the small heads, and the Megabit and Megabyte antennae are tall (the same share of the head as Bit's).

**Boops and cues** (data in each character, no new mechanism). `boops`: 7 to 9 pokes in the character's voice with a look, 3 to 4 nose lines and a toast (Bit counts bits; Kilobit asks for a job; Megabit is busy with everything; Byte and Kilobyte file what you do and mention their bite; Megabyte remembers every poke). `cues`: all ten names of 5j for every head, each a sound, an animation and a line. The sounds: Bit's are tiny square beeps (1 to 3 kHz), Kilobit's triangle chirps, Megabit's deep bell tones (98 to 247 Hz), Byte's a `formant` "m o m" (a bloop, "nom"), Kilobyte's the same lower with a chirp, Megabyte's a very low `formant` with a hoot. The animations are chosen by meaning (`pop` for startup and power, `shake` for an error, `tilt` for a question, `shiver` for a low battery, `blink` for waiting).

**Bit's bit-flip** (built in the scratch player; 5h had it as design). `flip.py` and five hooks in the player copy: at random intervals (proposal: 3 to 10 minutes after the character was set or the last flip) Bit's head inverts its brightness for 0.3 s (the ramp's cells 1 to 15 swap, 1 with 15, 2 with 14 and so on, so a drawn cell never becomes empty; accent cells stay accent; empty cells stay empty), the subtitle row shows one of the character's `flip_lines` for 2.5 s ("0 -> 1", "flip!", "cosmic ray."), and at the end he gives the poke look `startle`. It only starts when nothing else owns the face: no rotation fall, no rolled head, no poke gag, no poke line, and a face already drawn; a fall that begins during a flip ends it at once. Any exception ends the flip, draws the normal face and logs a traceback. Only a character with `flip_lines` flips (Bit alone). `FACE_FLIP_EVERY=lo,hi` (seconds) replaces the interval in a test run only. Proposals: 180 to 600 s, 0.3 s, 2.5 s.

**The checks** (scratch copy; all pass): `check_robots.py`: the old characters and aging identical to the original files (12 runs of turns) and, for rolls of 0, 45, 90 and -45 degrees, to the heads copy; for each robot on three boxes (160x80, 120x60, 80x40) the 2D face equals the 3D head at yaw = pitch = 0, both eyes keep at least 3 cells in every turn of a grid, the figure is inside its box at every turn and at eight rolls; the sizes grow along the ladder; the byteline's bite takes 3 to 30 per cent of the head at six views (measured 5 to 10) and never touches an eye, the bitline has none; the player's own `mood_face_rows` draws each head at its `SCALE` (narrower than the unscaled head and equal to the scaled figure); `boops` and `cues` are valid against 5j (all ten names, recipes, animations, frequencies below 8 kHz). `check_flip.py`: the inversion is exact and its own inverse; a flip is not early, starts when due, ends after 0.3 s with the startle and restores the normal rows as the same object, never starts during a poke gag, a rotation fall, a rolled head, a poke line or with no face, an exception restores the face, a character without `flip_lines` never flips; a copy of the player on Bit flips at least twice in 16 s, draws the line and logs no traceback (apart from the touch device a normal user cannot open), and on Kilobit never flips. `check_cues.py` of 5j did not exist when this was written: the same rules are in `check_robots.py`.

**Not done.** Nothing here is in the live `faceparam.py`, `headrender.py`, `live_player.py` or `characters.json`, nor in the page (`face_cells.c1f`, `face_chars.c1f`); the cue sounds and animations are data and have not been heard or seen (the synth is another work); the heads are judged by eye on images, not yet on the screen; the 180-degree tumble alternative of the bit-flip is not built; the blinking status lights are still lights. For the operator to decide: whether the byteline's heads may be bigger than Bit's (the choice above), and the proposals marked above.

## 5n. The roots and the elements: Amoeba, Atom, Gas cloud, Star, Crystal, Gem and Alien (built in a scratch copy on the Legion, `face_e/`; live since 5s)

Operator 2026-12-24 ("draw all character heads and their animations and sound packs"): the forms tree (`docs/face-forms.md`) has one root, Bit, with Amoeba and Atom among its children, and seven forms with no head: the Amoeba (the root of everything alive), the Atom (the root of the elements), the Gas cloud, the Star (the sun), the Crystal, the Gem and the Alien. They are not faces of creatures: the elements have calm, simple faces and carry their volume in brightness, a halo, dither and motion. Each is a character of `characters.json` (parameters, drawn by the renderer itself, never converted from a picture), with `boops`, `roll_lines` and `cues` (5j).

**What the renderer got** (scratch copy only; every number a proposal, not approved; a character that does not set them renders exactly as before: the old characters and aging at five ages hash identical, 17 runs). Two small hooks. `FaceR.__init__` paints two texture effects into the head itself (so the 3D head carries them): `FACET_SEEDS` (+ `FACET_EDGE`, `FACET_RIDGE`: each cell takes the light of the nearest seed `(u, v, gain)`, and a cell about as far from its two nearest seeds as from either gets a lighter ridge: a cut stone) and `RIM` (width, gain: a lighter rim like a cell's membrane). `fx.py`, called at the end of `FaceR.hair` (where the cossack's lock and the octopus's arms are drawn, so the 2D face and the 3D head share it), draws over the finished head in the head's own frame, turned by the yaw, the pitch and the roll like the arms are, a point behind the head hidden by it, and its reach counted in the roll's fit (`headrender.Head3D.roll_scale`), so nothing leaves the box:
- `GLOW` `(reach, peak, power, accent)`: a halo outside the head, fading with the distance from its outline, in a fixed dither that shimmers a little.
- `RAYS` `(n, first radius, length, half width, breathing, turns per second)` + `RAYS_B`, `RAYS_ACC`: n straight rays round the head, tapering; their length breathes and the ring turns slowly.
- `ORBITS` `[(rx, ry, tilt_deg, electrons, seconds a turn, phase), ...]` + `ORBIT_B`, `ORBIT_DEPTH`, `ELECTRON_B`, `ELECTRON_R`: tilted ellipses with a dotted path (the far half dimmer and behind the head) and electrons in the accent colour going round.
- `LOBES` `[(u, v, radius, reach, phase), ...]` + `LOBE_B`: lobes of the body that grow, shrink and wander behind the head, a lighter rim to each (the amoeba's pseudopods).
- `PUFFS` `[(u, v, radius, drift, phase), ...]` + `PUFF_B`: drifting haze outside the head; the head's own cells keep their face.
- `SPARKLE_PTS` `[(u, v, phase), ...]` + `SPARKLE_PERIOD_S`: twinkles, a small cross of accent cells that flashes in turn.

**The heads** (final data in `characters.json` of the scratch copy, written by `gen_e.py` and `data_e.py`; the verdicts are from rendered images at 80x40, front, turned 25 degrees and rolled 45):
- **Amoeba** (`amoeba`, the root of everything alive): a round dim body with a lighter membrane (`RIM`), a lighter nucleus beside two small eyes, a tiny curved mouth, granules drifting below the mouth (`MANTLE_SPOTS`), and six lobes that grow and wander round it. No human part (no nose, ear, brow, hair). *Verdict: reads as a cell or a blob with a face; the weakest of the seven for drama, and the lobes are faint.*
- **Atom** (`atom`): a small bright nucleus with two eyes and a tiny smile, three tilted orbits (one flat, two at 58 degrees either way) with four electrons going round at different speeds; turning the head turns the rings in depth. *Verdict: reads as an atom at once; the strongest of the seven.*
- **Gas cloud** (`gascloud`): a dim head with a ragged edge (no outline of its own), six lobes of haze drifting round and past it, two faint eyes, a faint mouth, grains of haze moving inside. *Verdict: reads as a cloud with a face; the face is a little stacked in rows.*
- **Star** (`star`, the sun): a flat amber disc (the accent colour) brighter at its core, dark round eyes with a glint, a smile, a ring of twelve amber rays that breathes and turns, and an amber halo; the brightest head. *Verdict: reads as a sun; the face is legible but busy.*
- **Crystal** (`crystal`): a tall oval cut into ten facets of different light with a lighter ridge between them, cool and still, calm round eyes with a dark outline, a flat mouth; it does not move on its own (the cues animate it). It is an ellipse, not a squarish prism: a `SQUARENESS` other than 1 takes the numeric turn path, 160 ms for each new angle until the cache fills, which dropped the player to 6.5 frames a second. *Verdict: reads as a cut stone; less like a creature than the others.*
- **Gem** (`gem`, the crystal grown): a brilliant cut seen from the side: a wide crown with a table at the top, a girdle, a pavilion narrowing to a point (`JAW_TAPER`), fifteen facets, the face on the crown, six twinkles at its corners, a faint halo. *Verdict: reads as a jewel; the sparkles are brief and small.*
- **Alien** (`alien`): a classic grey, drawn round and a little goofy: a big smooth egg of a head narrowing to a small chin, no nose, ears or hair, two huge dark slanted almond eyes with a glint, a tiny smile; it does not move on its own. An invented figure (no trademark, no film's design), credited as such. *Verdict: reads as a large-eyed grey; the dark eyes are blank cells with a glint, so their outline is faint.*

**Boops and lines.** Each head has ten pokes (the sizes: a short one, a mid one, a long one among them), four nose lines, a toast and three roll lines, each 1 to 40 characters and none twice in a head (the one set the boops check requires). The amoeba says "Bloop.", "I contain multitudes. Of one."; the atom "tick.", "I am mostly empty space."; the gas cloud "*sigh*", "I am everywhere a little."; the star "warm.", "I have been shining for a while."; the crystal "clink.", "My lattice is perfect."; the gem "ting.", "I was cut for this."; the alien "bwoop.", "Take me to your... snack.".

**The soundpacks** (each head's `cues`, all ten cue names, each with a sound recipe, an animation and a line of at most 40 characters, written against 5j; the sounds are data and have not been heard): the Amoeba's are soft squelches and bloops (`formant` `m`/`o`, a falling `chirp`), the Atom's tiny ticks (`beep` 30 ms) and a rising electron zip (`chirp`), the Gas cloud's a soft whoosh and sigh (`noise` `band`, `formant` `o` with `sigh`), the Star's a warm rising chord (a `seq` of `tone` `bell` and `hoot`), the Crystal's glassy chimes (high `tone` `bell`), the Gem's a sparkling arpeggio (`beep` `triangle`, up), the Alien's a warbling beep-boop (`beep` `square` and `chirp`).

**The checks** (scratch copy; `check_fx.py` was red before the heads existed): the old characters and aging identical to before the hook; for each head at 160x80, 120x60 and 80x40: the 2D face equals the 3D head at yaw = pitch = 0 (0 differing cells), both eyes have at least 3 cells in every turn of a grid, the figure (halo, rays, orbits, haze, twinkles and all) stays inside its box at every turn and at rolls of 45 and 90 degrees, the effects animate (the Crystal and the Alien are the two that do not), nothing raises; boops and roll lines complete; `cues` valid (`check_cues.py` of 5j validates all seven and renders their sounds). `check_player_fx.py` runs a copy of the player on each head for six seconds: it starts, draws and raises nothing, at 30 frames a second with no frames dropped (the face renders in 4 to 14 ms). `check_heads.py` still passes.

Not done: none of it is in the live `faceparam.py`, `headrender.py` or `characters.json`, the page's `face_chars.c1f` or the roll path; the heads are prototypes judged by eye on rendered images, and nothing has been on the Lenovo's screen; the cue sounds are data and have not been played; the Gem and its sparkles are the operator's idea and a proposal; a squarer crystal needs the numeric turn path made faster first.

## 5o. The octopus, redrawn a fifth time (v6, from v5 in `face_octo4/`; drawn in a scratch copy, `face_a2/`; live since 5s as the character `octopus6`: the character `octopus` is still the old drawing, because the operator has not seen v6)

The operator (2026-12-24): v2 (arms hanging from the chin) looked like a beard, v3 (arms on the cheeks and jaw) like tentacles growing out of the cheeks. v4 (a plain dome on a skirt of arms, eyes low) was "much better", but the arms grew out of the eyes and joined the body hard. v5 moves the eyes up and lets the dome narrow into a collar the arms continue; the operator had not yet seen it when v6 changed the arms (below): v5's arms hung straight down and read as a jellyfish's skirt or a chandelier. Each frame is judged by rendering it as an image and looking at it. The change is DATA only (`characters.json`, the octopus entry; `gen_octo5.py` writes it; `gen_octo4.py` is v4); `faceparam.py` and `headrender.py` are unchanged, so every other character renders exactly as before (checked by hash).

- **The head is one smooth dome** (`HEAD_A` 0.50, `HEAD_B` 0.44, centre v -0.34), with no chin, cheekbone, nose, ear or brow. Its lower part narrows (`JAW_TAPER` 0.34 from v -0.40 to 0.10) into a collar; the outline flows from the dome into the collar.
- **The eyes sit in the upper middle of the dome** (`EYE_V` -0.50), large, round, wide apart, with a horizontal slit pupil; a tiny siphon (accent colour) below them. A band of plain mantle at least an eye tall lies between the eyes and the first arm.
- **The mantle's soft mottled spots lie in the band below the eyes** (`MANTLE_BOX`, ending above the eye box: the two boxes must not overlap, or the 2D face and the 3D head differ).
- **The arms continue the collar (v6).** Eight arms in four pairs, all rooted inside the collar at v -0.04 (`m` 0), side by side, so the collar is one band; the gaps start below it and widen toward the tips. They are shorter than v5's (they end near v 0.4, not 0.76) and **spread sideways like a sitting octopus**: the outer pair runs out to u 0.72 and curls UP at the tip, the next pair to 0.62 and curls up, the inner pairs hang a little and curl outward; tips in the accent colour (`ARM_TIP` 0.18). Roots are thinner than v5's (`ARM_W` 0.050 to 0.018, was 0.075 to 0.012): at 0.075 the roots merged into a mat and the curled tips looked detached.
- **The sway** is unchanged (`ArmSwing`; the number of arms comes from the data).
- **Checks** (`check_a2.py`, 5r): the old characters hash-identical (the octopus is left out: redrawn on purpose); at 160x80, 120x60 and 80x40 the 2D face equals the 3D head at yaw = pitch = 0 (0 differing cells), the fewest eye cells over 40 turns are 98, 56 and 25; inside the box at every turn and at rolls of 45 and 90; `check_roll.py render` (every roll in steps of 15 degrees, arms swinging): inside the box, roll 0 identical, smallest scale 0.61 (120x60) and 0.63 (160x80). Judged as images (`octo7_front.png`, `_yaw25`, `_roll45`): it reads as a dome with a fan of curling arms, less jellyfish than v5, still a bell with a skirt more than an animal.
- **Not built.** Sucker dots along the inside of the arms (they do not read at this size); tight spiral tips; the curl is one bend, not a spiral.
- **Proposals, not approved:** every number above (the dome, the collar, the eye position and size, the arm roots, lengths, curls and widths).

## 5p. The owl, redrawn (scratch copy `face_a2/`; live since 5s)

The operator had not commented on the first owl; it read as a bat or a cat with its tall pointed ears. A round, broad head (`HEAD_A` 0.56, `HEAD_B` 0.50), two light facial discs joined over a small beak (`PATCH` 0.72), two huge round eyes (`EYE_RX` 0.17) with an amber ring (`ACCENT`) and a big dark pupil (`EYE_PRX` 0.10) with a glint, and **short, soft, blunt ear tufts** (`EAR_POINT` base 0.36,-0.34 to tip 0.44,-0.60, `EAR_BLUNT` 0.30: the first had a tip at v -0.80), a dark crown (`CROWN_V` -0.30). The beak is the new blunt wedge (`BEAK_X`, 5q) with a short hook. Judged as images (`owl_final_*.png`): it reads as an owl. Boops: the existing 10 pokes, 4 nose lines, toast and 3 roll lines. Checks (`check_a2.py`): 2D = 3D 0 differing cells at all three sizes, the fewest eye cells 200, 113 and 49, inside the box at every turn and roll (`check_roll.py`: scale 1.00).

## 5q. The crow, redrawn a third time, and the sturdy beak (scratch copy `face_a2/`; live since 5s)

The first crow read as an alien and the second as a penguin or insect (a thin tall egg with a stripe down it). Now: a round, dark head with a ragged edge (`HEAD_A` 0.44, `HEAD_B` 0.46, `EDGE_FADE`/`EDGE_DROP` stronger), a darker cap (`CROWN_V` -0.18), small bright round eyes high on each side with a glint, a heavy stern brow (`BROW_SLANT` 0.22, `BROW_THICK` 0.030), a feather ruff at the lower edge, and a **thick short beak** in the accent colour.

**The renderer got one option (scratch copy only): `BEAK_X`** = (the beak's width at the tip as a share of its top width, the ridge's half width in u, the ridge's extra brightness, the seam's half thickness in v, the seam's brightness, the hook's length in v below the tip, the hook's brightness); `()` = today's plain wedge, so every old character is unchanged (hash-checked). It makes the beak blunt instead of pointed, a lighter ridge along its top, a dark seam across it (the mouth line) and a short dark blunt hook below the tip. The beak cells keep their own brightness in `FaceR.beakb`, so a turned head draws the ridge and the seam too: at a yaw of 25 degrees the beak sticks out to the side as a profile wedge (`crow_final_yaw25.png`). The crow's numbers: `BEAK` top -0.12, tip 0.40, half width 0.12, `BEAK_X` (0.22, 0.030, 0.12, 0.014, 0.10, 0.07, 0.28).

Judged as images: it reads as a crow, or an angry bird with a strong beak; not a penguin or an alien. The hook is only a darker end at this size. Boops: the existing 10 pokes, 4 nose lines, toast "I will remember who poked." and 3 roll lines. Checks (`check_a2.py`): 2D = 3D 0 differing cells, the fewest eye cells 38, 23 and 9 (160x80, 120x60, 80x40), inside the box at every turn and roll (`check_roll.py`: scale 1.00); the old characters identical.

## 5r. Cue packs for the new and the existing heads (data written in the scratch copy `face_a2/`; live since 5s, apart from Butters' and the baby's, which are the cue engine's own)

Each pack has all ten cues of 5j (`startup`, `notify`, `done`, `error`, `question`, `thinking`, `plugged`, `unplugged`, `low_battery`, `idle`), each a sound recipe, an animation from the fixed list and a line in the character's own voice; the synth is 5j's (of our own, it sounds like a machine). Every number is a proposal, not approved. `data_a2.py` writes them.

- **Whale** (slow, low): sweeping sine chirps of 90 to 260 Hz, 0.5 to 1.6 s ("Mmmwoooo. I have surfaced."), a low triangle groan for the error, a long fall for the low battery; animations nod, tilt, shiver, with lengths up to 1.6 s.
- **Owl:** `tone` hoots of 220 to 440 Hz in twos and threes ("Hoo-hoo-hooo. Done."), a noise burst then a low hoot for the error; blink, tilt, nod, shake.
- **Crow:** a caw is a short band-noise burst then an `a` formant falling from about 330 to 250 Hz; one caw to notify, three short ones when done, a long rough one for the error, two shiny square beeps of 1.6 and 2.1 kHz for the plug; bounce, pop, tilt, shake.
- **Octopus:** rising sine chirps for the "bloop" (200 to 1,100 Hz, 90 to 140 ms, in threes for the start and the question), a band-noise squirt after the done chirp; bounce, tilt, pop, squash, spin-eyes.
- **Sage** (the `vulcan` entry): bell tones from 196 to 880 Hz, a low `m` formant for "Hmm."; nod, tilt, blink, shake, shiver.
- **Kozak** (the `cossack` entry): square-wave beeps like a fanfare (a rising four-note run when done, a grim falling pair for the error), low drum bursts for thinking; pop, bounce, nod, shake.
- **Butters** (`cat`): his 5i sounds as `builtin` cues (the annoyed-human meow at a level, the electric zap when plugged, the satisfied hum when done): `low_battery` is the meow at level 0.9 (the checker of face_cues expects `meow` there), the others meow at lower levels; "I am awake. Barely."; "Food. Electric food."; "That was adequate."
- **The baby:** soft sine chirps and a few beeps ("Blurp! I am here.").

**Checks** (`check_a2.py` in the scratch copy; also `check_cues.py` of `face_cues/`, 5j): every character that has `cues` has all ten, every recipe, animation and line valid, frequencies 20 to 7,999 Hz; the whale's boops have the right shape and at least three lines about its size; every sound renders non-silent, not clipped and the same each time (the official checker, which passed on this file, `RESULT OK`); the old characters are hash-identical.

**Not done:** none of it is in the live files or the page; the sounds have not been listened to by anyone; the heads' animations are the nine of 5j (no per-species animation exists: a whale's slow roll or an owl's head turn need the renderer's own work); a head without cues stays silent.

## 5s. Going live: the six scratch copies are one tree (live on the Legion since 2026-12-24, about 21:02)

Everything of 5h to 5r was built in scratch copies of the console face (`face_heads/`, `face_cues/`, `face_a1/`, `face_a2/`, `face_r/`, `face_e/`, all forked from the same files). They were merged into one tree (`~/face_merge/` on the Legion), checked, and copied over the live folder `~/face/`. The merge was a three-way merge of each copy against `face_heads/` (the copies' common start), by `git merge-file`, with every conflict read and resolved by hand.

**What is live now.** `battery.py` and `rear.py` (Butters' battery, and the head from behind, 5i and 5f), `voice.py` (the formant synth, the recipes of the cues, the playback device chosen by name) and `cue.py` (5j), `flip.py` (Bit's bit-flip, 5m), `fx.py` (the roots' and elements' effects, 5n), `scaled.py` (a head smaller than its box, with a roll), and the changed `faceparam.py`, `headrender.py`, `live_player.py` and `characters.json`: 32 characters (the nine that were there, Butters, Bit, the owl and the crow from `face_heads/`, the five of 5k, the whale, the five robots, the seven roots and elements, and `octopus6`). The check scripts of every section came with it. The face service has `FACE_SOUND=1` (the drop-in `/etc/systemd/system/face-live.service.d/sound.conf`): cues and Butters' battery sounds play through the analog speakers at the system volume, and the file `mute` in the face folder silences them (the animation and the line still show). `character.json` (the head on the screen) was not touched: it is still the baby, Blurp, Memo's default.

**The conflicts, and how each was resolved.**
- `live_player.py`: the cue copy and the robot copy both changed the same two places of `mood_tick` (the call list, and the line that redraws the face when the pose changed). Both kept: the cue's offsets of the pose are applied, then the rows are `FLIP.apply(bat_rows(...))`.
- `faceparam.py`: three copies added `DATA_KEYS` (union taken: `cues`, `flip_lines` and the battery keys); the dolphin/parrot copy (`BEAK_ACC`, `BEAK_CURVE`) and the crow copy (`BEAK_X`) both rewrote the beak's wedge: the crow's blunt wedge with the dolphin's exponent and accent switch. With the defaults of each, every old head renders cell for cell as before (hash-checked).
- `characters.json`: the baby's and Butters' cue packs were written twice (the cue engine's, and the owl copy's); the engine's were kept, because the owl copy's fail the engine's own checker. The live `octopus` was redrawn in `face_a2/`; it is **not** replaced (the operator has not seen the redraw): the old drawing keeps the id `octopus` (with its cue pack added) and the redraw is `octopus6`.
- `scaled.py`: the robot copy's (it has the roll parameter).

**The checks of the merged tree** (all in the folder; the ones that need `orig/` and `base_fx/` run from `~/face_merge/`, the others from `~/face/` too):
- `check_merge.py`: every character (and aging) renders cell for cell as in the tree that drew it: the old nine against the live folder as it was (`~/face.pre-merge/`), the new ones against their own copy; 80x40 and 160x80, two poses, front and 25 degrees, two clock values, and a roll of 45. All identical. Run from the live folder it is the check that nothing old changed.
- `check_players.py`: the real player, headless, for 12 s each on Bit (flipping), Butters (a battery file, complaining), Megabit (a scale), the Star (effects) and the owl: alive, 30 ticks a second, nothing raised.
- The checks of each section pass on the merged files: `check_cues.py`, `check_voice.py`, `check_butters_battery.py`, `check_player_battery.py`, `check_player_cues.py`, `check_flip.py`, `check_robots.py`, `check_fx.py`, `check_player_fx.py`, `check_a1.py`, `check_a2.py`, `check_heads.py`, `check_roots.py`, `check_chars.py`, `check_boops.py`, `check_sheep.py`, `check_feed_age.py`. Where a check compared "the old characters" against a copy that had the owl, the crow or Bit as prototypes, those three are left out (drawn again on purpose); the file lists of the player-copy checks are the merged tree's.
- **Failing, and not caused by the merge:** `check_roll.py` says a rolled head is not inside the box at every roll for Butters (120x60 and 160x80), Kilobyte (120x60) and Megabyte (160x80). The same four fail in the robot copy before the merge; the head's corner can leave the box at some roll angles at those sizes. Open.

**The swap.** The live folder was copied to `~/face.pre-merge/` (`cp -a`, 9.6 MB), the merged tree was copied over it (`rsync`, leaving out `orig/`, `base_fx/` and `character.json`; the root-owned feed files stay as they were), the face service was restarted once. Afterwards: active, no traceback in 90 s, 30 ticks a second with none dropped, and a cue written by hand to `face/cue.json` of the seat's folder (`notify`) shows in the journal as `cue notify`, with no sound error. The live seat (Memo) writes that file when `Face:main.cue` is set; Memo's help does not mention the face yet, so nothing writes a cue on its own.

**Rolling back** (the copy is tested by a dry run; it brings back every file of the backup, removes the new ones and the sound drop-in, and leaves `character.json` alone):
```
sudo systemctl stop face-live
sudo rsync -a --delete --exclude character.json ~/face.pre-merge/ ~/face/
sudo rm -f /etc/systemd/system/face-live.service.d/sound.conf; sudo systemctl daemon-reload
sudo systemctl start face-live
```
To see one head on the screen: `echo '{"name": "<id>"}' | sudo tee ~/face/character.json` (the folder's own file, read when the service starts: restart `face-live`). To hear nothing: `touch ~/face/mute`.

**Not done.** The page's head (5g) still draws only the baby; the live seat's help does not teach the cues; the roll failures above; the octopus redraw (`octopus6`) is unseen by the operator; no sound has been heard by the operator; every constant of 5h to 5r is a proposal, not approved.

## 5t. Butters' cue sounds, a cat with his own voice for each cue (design; operator, 2026-12-24)

Operator, hearing the cues on the Lenovo: they "all sound almost the same" (every one is the `builtin` annoyed-person `meow` at another level, a man's pitch of 130 to 190 Hz), cats are "more expressive than that", and "the voice should be a bit more cat-like". The attitude stays (the annoyed cat of 5i); the timbre and the variety change. Each cue gets its own recipe, built only from the kinds of 5j (nothing new in the synth): `formant` voices with a cat's pitch (a cat meows at 350 to 1000 Hz, three to five times a man's) gliding through the vowels, a `noise` onset for a hiss or a breath, short `beep` notes in a row for a purr (a note every 40 ms is a 25 Hz flutter of a low tone), `seq` to put them together. The line of each cue and its animation stay as they are.

| cue | what it sounds like |
|---|---|
| `startup` | a yawn: a breath, then a low "mrrr-aow" that climbs a little and sinks into a sigh |
| `notify` | a quick chirpy "mrp-mrp": two short rising trills |
| `done` | a long, drawn-out, falling, grumpy "maaaaow", a sigh at the end: "that was adequate" |
| `error` | a hiss, then a sharp loud rising yowl, shaky, at the top of his range |
| `question` | a rising "mrrOW?", the pitch climbing to the end |
| `thinking` | a soft, quiet purr (the one cue that purrs while it waits; the seat is asked to cue it rarely, 5j) |
| `plugged` | a crackle of electricity, then a low rumbling purr: the food |
| `unplugged` | a puzzled "mrr-ow?": the pitch falls, then comes up again |
| `low_battery` | three yowls in a row, each longer, higher and louder than the one before |
| `idle` | silent, as before |

**Not changed:** the battery act's own sounds (the meows that grow louder with the charge, the flat three meows, the zap, the satisfied hum) are the `builtin` functions of `voice.py`, written in code and not as recipes. They keep the annoyed-person voice until the operator says whether they move into recipes too (decision below).

**Checked** (functional, not by wording; `graphlink-face/golden/check_butters_voice.py`): all ten cues' recipes validate, every sound stays within the peak limit, and the cues that make a sound are pairwise distinct by what is measured in the samples: the length, the pitch contour (the zero crossings in three parts of the clip) and the tilt of the spectrum (the energy of the first difference against the energy). Two cues count as distinct when at least one of the three differs by more than its tolerance (a proposal, not approved: 20 % of the length, 15 % of the mean pitch crossing rate, 25 % of the tilt).

**Decision for the operator:** do the battery act's sounds move into recipes too? [proposal: yes, later, one at a time: the meow at a level as a `formant` recipe with a pitch and a length taken from the level, so there is no `builtin` meow left]

**The first frame does not wait for a tilt (2026-12-25: after a boot "babyos did not render until I touched the screen, it stayed on the boot sheet").** The player drew nothing until the accelerometer gave a screen orientation: with the device lying flat no axis dominates, `orient` kept "none", and the first frame (and the clearing of the console, so the `[ OK ]` lines) came only when the device was picked up (the journal: started 13:30:53, first `orientation` line 13:32:23). `tilt.decide` (`graphlink-face/reference/tilt.py`) now answers `DEFAULT` = landscape, rotation 3 (a proposal) when there is no orientation yet and no axis dominates; once there is one, a flat device keeps it. The unit file is not the cause (`After=multi-user.target`, `Conflicts=getty@tty1.service`: the player owns tty1 from its start).

## 5w. The volume keys are the privacy screen, and the mic button answers a touch (operator, 2026-12-25: "the unmute button is still too small and has zero feedback", "volume 0 = mic muted synchronously with the speakers"; built in the face player on the main branch of graphlink, in progress until the operator has seen it on the screen; every size, time and key list below is a PROPOSAL, not approved)

**The button.** `mute.py` draws a bigger box (a 5-row, 7-column microphone icon, 3 columns of padding: `ICON_ROWS`, `PAD_COLS`) and three states of it: *resting* (the border `+-|`), *pressed* (a finger is down inside it: the border is `#=#`, at once, before the finger lifts) and *pending* (the tap was reported and the seat has not answered yet: the box shows the NEW state, the one the tap asked for, until `mic.json` says it, or after `PENDING_S` = 3 s, when the file is believed again). The tap itself is unchanged: the lift writes `kind: mute` into `touch.json`, the seat flips `Mic:main.muted`.

**The keys.** `volume.py` listens on the keyboards of the machine (`KEYBOARDS`: the AT keyboard, the "Ideapad extra buttons" and the Legion controller's keyboard: which of them carries the volume keys on the machine is not known yet) for `KEY_VOLUMEDOWN`, `KEY_VOLUMEUP` and `KEY_MUTE` (evdev, the player runs as root), and sets the system volume with `amixer` (the only sound tool there; card `FACE_MIXER_CARD`, `1` as the speech peer's `plughw:1,0`, control `Master`, step `STEP` = 5 %). A key shows the volume bar for `BAR_S` = 2 s: `VOL [#####-----] 50%`, or the muted icon `(x)` at level 0 or with the switch off, at the top of the canvas.

**A low volume dims the whole screen, never to black (operator 2026-12-25: "lowering volume then makes the whole ui darker/greyer? but not complete dark so its still visible?"; built in the face player on the main branch of graphlink, in progress until the operator has seen it on the screen).** The console has two intensities for every style, the normal one and the faint one the light sensor already uses (`sg(sv, dark)`: the second step of the style, SGR faint, never the black of style 0; a blank cell stays blank and every drawn cell stays drawn). The screen is drawn in the faint step when the light sensor says dark OR the volume is at or below `VOLUME_DIM_BELOW` (`volume.dim`): the two are combined as an OR of one step, never stacked, so a dark room at a low volume is as faint as a dark room. The volume is the system volume the keys move (`VOL.level()`: 0 while the switch is off); an unknown volume dims nothing. **A step, not a ramp:** a ramp would need the palette's slots rescaled (`\033]P`, as the mood's brightness does for the face only) for the whole screen; that is not built. **Proposal, not approved:** `VOLUME_DIM_BELOW` 20 (percent). The page and babydroid have no system volume of their own to read; they take the same rule when they have one (docs/face-renderer.md, "The paused cue and the dim").

**Volume 0 is a muted microphone, and a raise from 0 gives it back (operator 2026-12-25: "memo gets muted with the buttons, but it doesn't get unmuted", then "the buttons should unmute unconditionally").** The screen works both ways at the TRANSITION, through the SAME channel the button uses (one `kind: mute` in `touch.json`, which the seat answers by flipping `Mic:main.muted`). Volume reaches 0 (or the mute key switches it off) while the microphone listens: one request to mute, once per descent. Volume rises from 0 while the microphone is muted, whoever muted it (the button too): one request to unmute, once per ascent; and if the volume rises before the seat has reported the mute the descent asked for, the unmute is asked all the same (the two flips cancel). Any press that stays above 0 changes nothing for the microphone; volume 0 while the microphone is already muted asks nothing; an ascent while it already listens (and no mute is on its way) asks nothing. An unknown volume (no `amixer` answer) asks nothing. No gain of the microphone follows the volume: that needs a property on `graphlink-voice` and the operator's word.

## 5u. Voiced lines: a real speech engine speaks the head's lines (design, not built; operator, 2026-12-24)

Operator: "your labels at the bottom should be sounds, not just text labels", and earlier "those should be voiced later". Today a cue's subtitle ("Psst.", "Done!", "Brr.") is text on the subtitle row; only the cue's own `sound` is heard. **Decided (operator, 2026-12-24): the lines are voiced by a real speech engine, the same one Memo's own voice will use** (docs/voice-presence.md), not by babble made from the letters. The voice is part of the form (docs/face-forms.md 2b: the form the seat grew into decides its personality and its voice), so it lives in the form's character record as a `voice`, next to `cues` and `gags`, and there is no setting a user picks. Every number here is a proposal, not approved.

**What exists to build on** (read on the Legion, 2026-12-24): the synth `voice.py` renders a recipe (`beep`, `chirp`, `noise`, `tone`, `formant`, `seq`, `builtin`) to samples at 16,000 Hz, capped at a peak of 0.7, and plays it through `aplay` on the analog device, one sound at a time. It has vowel formants for `m e o w a i u`. A cue holds one `sound`, a `line` and an animation; its line shows for at least 2 s (`MIN_LINE_S`) and a cue closer than 2 s to the last is dropped (`CUE_GAP_S`). **Measured** on the Legion at an idle load of 0.75: rendering a cue's sound costs 1 to 33 ms for 0.3 to 1 s of audio (Bit's startup 1.1 ms for 300 ms; Butters' error 32.8 ms for 955 ms), about 35 ms per second of audio at most.

**The engine.** A small, permissively licensed text-to-speech program run as a peer, one for the seat's own speech and the heads' lines. **Which one is not chosen**: the candidates, what has been downloaded and what each licence allows are in docs/voice-presence.md sections 10 and 12 (12b says the voice downloaded so far is research-only). Fetching an engine or a voice is a download that needs the operator's yes first, with its name, source and size. Until an engine is in place the lines stay text, and nothing on this page is built. **Not measured**: the engine's cost on the Legion's CPU next to the speech-to-text; it is measured on the box before it is switched on.

**A voice per form.** The form's `voice` holds what that engine can vary: which voice or speaker, the pitch and the rate, and the line's loudness (proposal: fields `speaker`, `pitch`, `rate`, `gain`, all optional, with the engine's own defaults when absent). The forms share a few kinds of voice, and each of the 28 takes one and bends it: *machine* (Bit, Kilobit, Megabit, Byte, Kilobyte, Megabyte: flat and even, the byteline lower and slower), *warm* (the Star: low, slow, soft), *cat* (Butters), *small and quick* (Peep, Parrot, Crow, Bux), *deep and slow* (the Whale and the Sage), *airy* (the Gas cloud), *clear* (the Crystal and the Gem), *odd* (the Alien), and a plain voice for the rest. A voice that cannot be made with one engine's voices (a cat, an amoeba) uses the engine's pitch and rate as far as they go; the cue's own sound (below) carries the rest of the character. The set of kinds and who takes which is the operator's to hear and decide.

**How a line and a cue's sound fit together** (proposal, not approved): the cue's own sound plays first (the "ping" of a notify, the cat's meow), and the spoken line follows it; a cue with no sound and a line is spoken alone. The cue sounds stay as they are (5j, 5r, 5t). One thing speaks at a time: the player's speaker plays one sound at a time, and a line that would start while another is still playing is dropped after 2 s `[p]`, as a cue under `CUE_GAP_S` is. The `face/mute` file silences the voice with the rest. A line is spoken once per showing: a looped preview does not speak a line it already spoke in the last 4 s `[p]`.

**What a line is.** The subtitle text as it stands (the cue's `line`, the roll lines, the flip lines, the battery act's lines, and the lines of the gags of 2b). The text is the input; the same text in the same voice gives the same speech. Text that is not meant to be said aloud (a made-up word, a symbol such as "(tick)" or "0b10000", Bit's "segfault (core dumped)") carries an optional `say` beside the line, the words to speak instead, or `silent` for none (proposal); a line with no `say` is read as written.

**How it is tested** (functional, not the wording): a line of each form is turned into audio by the engine, and the check asserts that it is valid audio of a plausible length for the text, that two different forms say the same text differently (by pitch and rate), that the same text and voice give the same samples, and that the speaker is never started twice at once.

**Open decisions for the operator:**
1. Which engine and which voices, and the download that needs your yes (name, source, size; the licences of 12b). [open: not chosen]
2. Whether the cue's sound plays before the spoken line, in place of it, or never together. [before it, the line after]
3. The set of voice kinds above and which form takes which. [the first set above; the operator hears each before it is fixed]
4. Whether a line that is dropped (the speaker busy) is lost or queued. [dropped after 2 s: a lively head must not lag behind]
5. Whether the voice also reads the seat's own chat replies aloud in the head's voice. [open: not assumed; it is the same engine]


## 6. Open decisions for the operator

Nothing here is chosen silently; each line has my recommendation in brackets.

1. How long a refusal loop is before the face shows `refusing`: this page sets no number; the state shows while a refusal is shown to the model, and a count of rounds is yours to decide. [show `refusing` whenever `Reactor.smistview` is not empty; add a threshold only if it flickers in practice]
2. The order of the states when several hold. [waiting, refusing, writing, thinking, asleep, idle, as in section 2]
3. The phosphor: green for everything and amber for a person waiting, and which RGB steps fill the 16 slots. [green ramp in slots 0 to 7, amber in 8 to 15; the values chosen by looking at the panel]
4. The console font. [Terminus, which has the shade and block glyphs; the size set by the portrait grid]
5. Whether the face shows the model's name (`Chat:main.server`) in a status line. [yes, one word, so a switch between the small models is visible]
6. Whether a message text is ever drawn on the console. [no: ids and states only]
7. Where the peer lives. [its own repository next to graphlink; the drawing pack in this repository under `membrane/apps/`]
8. Which tty and whether `tty1` is taken for good. [`tty1` the face, `tty2` the login prompt]
9. Whether `fbcon=rotate:1` is the right rotation for the Legion Go's panel. [to check on the box before any frame is sized]
10. The hysteresis of the orientation: how much one axis must exceed the other before the console turns. [proposal, not approved: a factor of 1.5, and a pause of one second between polls]
11. The mapping of the axes to the panel and the rotation values (which of `x` and `y` is the long edge, and the sign for flipped). [proposal, not approved: `x` long edge = landscape (rotate 3, flipped 1), `y` = portrait (rotate 0, flipped 2); to be checked by tilting the machine]
12. The light levels for dark and light. [proposal, not approved: dark below a raw value of 3, light above 6, so a lamp flicker does not toggle it; the sensor's own scale (0.1) is a thing to check]
13. What counts as picked up and as shaken, and how long the startle lasts. [proposal, not approved: none yet; to be set from readings of the gyro while the machine is moved]
14. The battery level of the tired face. [proposal, not approved: none; to be decided with the operator]
15. How often the sensors are read. [proposal, not approved: once a second]
16. Whether a rotation of the console is allowed while a frame is playing, or only between states. [proposal, not approved: at once, with a clear of the screen]
17. How long a touch counts as recent (the face stays awake and the blink plays). [proposal, not approved: a few seconds, to be set by watching it on the box]
18. Whose authority a touch on the box has: a `Decision.answer` is the person's own answer and the seat's doors refuse a model's write of it; the peer would write it as the person at the machine. [yes, for a machine in the owner's own room, through the same door the page uses with the person's token; a machine in a shared room needs a decision on who may touch]
19. Where a state for "something is asked of the person" (a decision card or a form on the screen) sits in the order of section 2. [above `refusing` and below `waiting`, so a person who has been asked something sees that first; the face looks toward the interface]
20. Which view the console shows by default. [the chat, with the face and the graph behind it; the shell's `Nav` switches]
21. The default look of each tag in the 16 slots (a heading, a button, an input, a marker) and whether a `class` may pick one. [one small table in a pack, kept plain; the stylesheet never read]
22. The levels of an uneasy face for each sensor of `heat`. [proposal, not approved: none chosen here; read the temperatures at rest and under a model run on the box first, then set one level per sensor]
23. Whether the peer may set the panel's backlight, and the range. [yes, only with the light sensor, never to zero so the face stays findable; the range is the operator's]
24. Whether a USB-C plug event is a state or only a glance. [a glance: a one-off turn of the eyes, no state in the order of section 2]
