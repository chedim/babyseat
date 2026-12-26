# render-orbit: the pointer turns the camera (the `orbit` pack)

`membrane/packs/orbit.c1f`. The peer `graphlink-render` (graphlink's `docs/graphlink-render.md`) draws a scene in a window and reports the raw pointer over it as `render::Pointer:<s>` `{x, y, down, wheel, seq}`; it decides nothing and writes no camera. This pack is the client's logic that was left to c1f: it reads those samples and writes the camera props the peer reads. Behaviour is the pack; the peer gained no hook.

**Built now:** left-drag orbit, wheel zoom, nothing else. Not built: selection by click (a press and release under the 4 px rule: a separate later pack reads `Pointer` and `Pick:<s>.hit`), panning, keys, touch, damping.

## What it does

`Orbit:<s>` is the switch: create it (any prop, e.g. `Orbit:main.on = true`) for the surface `<s>` of the peer and the pack drives that surface's camera; no `Orbit`, no writes. The pack follows `render::Surface:<s>.camera` to the `Camera` entity and writes its props.

| input (a `Pointer` sample) | what the pack writes |
|---|---|
| left button down, pointer inside, moved more than 4 px from where it was pressed | `Camera.yaw -= dx * 0.008`, `Camera.pitch = clamp(pitch + dy * 0.006, 0.08, 1.45)`, where `(dx, dy)` is the movement since the last point used (the press point for the first one: a press that stays within 4 px is a click and turns nothing) |
| `wheel` differs from the previous sample's | `Camera.dist = clamp(dist * exp(-(wheel - previous) * unit * 0.001), 0.3 * home, 3 * home)` |
| a sample outside the window (`x` null) | nothing is written; it ends a drag (a press that leaves the window is over) |
| button up, or a pointer that only moves | nothing is written |

The numbers `0.008`, `0.006`, `0.08`, `1.45`, the 4 px rule, `0.001` and the range `0.3` to `3` times the home distance are **taken from the page** (`membrane/apps/barest.c1f/ui/ship_canvas.js`: `pmove`, `zoom`, `range`) so the feel is the same; they are proposals, not approved. Two things the page does not give and the pack adds, also proposals:

- `home`: the page's range is round the distance its own station derived. Here it is the camera's `dist` at the first sample the pack sees (`Orbit:<s>.home`; write it to name another).
- `unit` (`Orbit:<s>.wheel_unit`, 100 when absent): the page's `deltaY` is about 100 per notch of a wheel, the window toolkit's `wheel` about 1 per notch, so a notch is `unit` page units. The sign (a `wheel` that goes up zooms in) is assumed from the toolkit's convention and not yet checked by hand.

State is entity props, not variables: `Orbit:<s>.last` (the previous sample), `.drag` (`{x0, y0, px, py, moved}` while a button is held) and `.home`. A sample whose `seq` is the one already taken is not new and is left; a `seq` below `last`'s is a peer that started again, and the pack takes it as the first sample. The seat's read of a `Pointer` the peer does not show yet is pending, and the rule runs when it lands (a test covers it; the manual smoke checks it with the real peer). The pack declares no class of the peer's. The pack reads and writes only through the peer's entities; it never writes `Pointer`, `Pick` or `Surface`.

## Getters and setters

The pack reads the peer only through getters: `Orbit.cam_yaw`, `cam_pitch`, `cam_dist` (the camera's numbers) and `Orbit.sample`, which is the pointer once the peer shows it whole (`seq`, `down` and `wheel` present; `x` and `y` are null outside the window, so they cannot tell). A getter holds its subscription to the peer from the moment an Orbit exists; a read made only inside a setter is pending the first time and lands later. Reading in setters had three visible effects over a real link (the manual smoke): `home` stayed null because the camera was not known at the first sample, a sample was taken with `wheel` null and its `seq` then counted as taken, and a `dist = null` was written to the peer (which takes a null as "remove the prop"). Now `home` is set when `cam_dist` first has a number (`orbit-home`), a sample is whole or none, and the act setters read the getters' values. The tests `a_camera_that_is_shown_after_the_orbit...` and `a_sample_is_taken_when_it_is_whole...` were red for the first two; the null write itself was not reproduced in process, so its exact trigger in the link is not proven (the smoke is the check).

`Orbit.sample` (a getter: the `Pointer` of the surface as a dict, null while the peer shows none) triggers `orbit-drag`, which writes `drag`, `last`, `home` and two plans, `turn {dx, dy, seq}` and `zoom {d, seq}` (the `seq` keeps two equal plans two values); `Orbit.turn` triggers `orbit-yaw` (writes `Camera.yaw` and `Camera.pitch`) and `Orbit.zoom` triggers `orbit-zoom` (writes `Camera.dist`). A setter sees the getters as they were before the round, so the chain is sample, plan, act.

## Tests

`seat-tests/tests/orbit_1143.rs` (in process, no peer binary: the test writes `Pointer` samples as the peer would, with `seq` rising): drag turns yaw and pitch, the 4 px rule, no turn without the button or outside the window, pitch and distance clamps, the wheel difference, a restarted peer, no `Orbit` no writes, determinism.
