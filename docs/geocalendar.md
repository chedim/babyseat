# GeoCalendar

Status: first draft, for discussion. A shared babyseat feature: nothing here may depend on a particular seat, person, chat or vessel.

## Problem

A chat is a line. Messages are ordered in time, and that is the whole structure the view shows: one column, newest at one end.

But a conversation between people who move is not one line. It is a line crossed with a map. A message sent from a harbour and a message sent from a train are two points in space as well as two points in time, and the reader often needs exactly that: which of these happened where, and what changed when we moved.

Today that information is either absent or pasted into the text as prose (a sentence such as: I am on the boat now). Prose does not sort, does not filter and does not draw.

GeoCalendar is the smallest thing that makes place a first class axis of the chat view: a place model, a place for every message or interval of messages, and a page that can draw it.

The page is a c1f view pack: no browser JavaScript and no Rust. Whatever we draw, we draw with the primitives the page already has.

## The model (Place, Frame, Stay)

A place is not a point. A place is a triple:

    place = (frame, coords, epoch)

- frame: the reference frame the coordinates are expressed in. Coordinates without a frame are meaningless: the same numbers in a different frame are a different place.
- coords: numbers in that frame, three of them, or fewer when a frame is degenerate.
- epoch: the instant the coordinates are valid for. The same frame with the same numbers is a different place at a different epoch, because frames move.

A frame is an entity, not a constant. A frame has a parent frame, a transform to that parent, and a validity interval. The transform is a function of epoch:

    T_parent = f(t)

A frame with no parent is a root frame.

A stay is an interval of being in one place:

    stay = (place, t_from, t_to)

The place of an entity is the stay whose interval contains that entity timestamp. This is the whole trick. We do not tag every message with a place. We declare N stays and get a place for every message retroactively, for free, including messages written before the feature existed. N stays cost N writes; tagging costs one write per message and is wrong the moment the message moves with the person.

## Time enters twice

Time appears in two independent roles, and they must not be confused.

1. Time as identity: the epoch inside a place. A place is (frame, coords, epoch); the epoch is part of what the place is, because the frame is moving.
2. Time as extent: the interval of a stay, (t_from, t_to). This is the time axis of the view.

A message has a timestamp. That timestamp is looked up in the stay list, and the stay gives a place whose own epoch may differ from the message timestamp. The view draws the message at the message timestamp and the place of the containing stay. The epoch inside the place is used only when transforming coordinates.

## The frame chain (F0-F4)

Frames nest. A useful default chain:

- F0 PERSON. The frame of the user own body: a room, a phone, a hull, a station. Small, cheap, always available, and the only frame that is always correct.
- F1 PLANET. Geodetic coordinates (latitude, longitude, height) on the body of the planet, then ECEF, then an inertial frame (ECI/ICRF). The planet rotates, so this transform is epoch dependent: a fixed geodetic point is a moving point in the inertial frame.
- F2 SOLAR SYSTEM. Heliocentric ecliptic coordinates, or Keplerian elements. Elements rather than a point, so a message can be pinned to an orbit, not to a position on it.
- F3 GALAXY. Galactic coordinates (l, b, distance) in the IAU frame.
- F4 BIG BANG. The honest anchor is the CMB rest frame in comoving FLRW coordinates. The big bang is a time, not an origin in space; a place identity is its world line, not its coordinates.

Only F0 and F1 are needed for the first version. F2 to F4 exist to show that the model does not break when they arrive, and to keep the chain honest: a chain that stops at the planet is a choice, not a limit.

## Why a moving frame is the general case

It is tempting to treat the moving frame as an edge case: a boat, a train, a plane. It is the opposite. Every frame in the chain moves with respect to its parent. A room moves with the rotation of the planet. A phone moves with the person. The only frame that is stationary is the one chosen as root, and it can only be chosen by ignoring the motion of everything above it.

So the transform is a function of epoch from the first line of code, even when the first version only uses a constant transform (a fixed offset). A constant transform is the degenerate case of a time dependent one, not the other way round. This costs nothing now and prevents a rewrite later.

Example, used through this document: a person P travels by train and by boat between generic places. The places are labelled home (a room in a building), harbour (a quay), carriage (a moving train), station (a platform) and island (a shore). The person frame F0 is the body of P. The carriage is itself a frame whose transform to F0 is a slow rotation and translation. F0 has a transform to the planet frame that changes as P walks, rides and sails. A message sent from the carriage has a place whose coords are small numbers in the carriage frame and whose epoch is the send time. The same message expressed in the planet frame needs the transform evaluated at that epoch.

## Labels are data, never constants

The rule for this feature, non negotiable:

- No proper name appears in the model, the code, a doc example, a test or a default. Not a person, not a seat, not a port, not a chat, not a vessel.
- A name is data: a label field, a ref field, a row in a table. It is written by the user, stored, displayed, and never compared against a literal in code.
- Every example and every fixture is a generic person on a generic moving platform. The real instance does not leak into the doc, the tests or the defaults.

This is not politeness. It is what makes the feature shared: the same pack, configured differently, serves any seat. A hard coded name would make one seat the special case and every other seat a fork.

## Config

The pack is config driven. The configuration names, at least:

- the chat or chats the view reads: which entity, which message stream;
- the entity that anchors the place: which entity the stay list is attached to;
- the frame chain: which frame is the root for this deployment, and which frames are declared above it;
- the renderer: which view the pack draws (flat time and place, per place map, projection) and its size;
- the label style: how a stay is labelled in the view (a label field, never a constant).

Configuration is data too: it lives in the graph, not in the code, and a default must be a generic value that is valid for any deployment.

## Rendering (what the page can and cannot draw)

The page is a c1f view pack, so the constraints are the constraints of the page:

- no canvas, no img, and src and style are refused;
- the drawing surface is SVG: svg, g, circle, line, path, text, rect, viewBox, transform.

Consequences:

- Map tiles are out: a raster tile cannot be fetched or shown. A map is a projection drawn as SVG: a coarse coastline polyline, a grid, a set of labelled points. That is enough for a coarse map, and it is honest about its resolution.
- A 3D view is a projection computed in c1f and drawn as circles, lines and paths. The mathematics is the same as in the 2D case; only the projection differs. There is no second renderer.
- Text is available, so labels, axes and legends are text elements, not images.

The three axes of the view:

- time: real, from the message timestamps and the stay intervals;
- place: declared, from the stays (rows, or a position on the map);
- the third axis: structure. It is tempting to use altitude, but altitude is a coordinate, not a dimension of the graph. The honest third axis is structure: graph depth, fold level, zoom. Time is real, place is declared, structure is already in the graph, and drawing it costs nothing extra.

## The build order

1. The model and a query. Pure c1f, no rendering: define frame, place and stay, and answer the question which entities are at place X in the interval [t1, t2]. Testable without a page.
2. The flat view. x is time, y is place rows, one dot per message or turn at the crossing. This is the first useful picture and it needs no coordinates at all.
3. The per place flat map. Declared coordinates, a projection drawn as SVG, a coarse coastline polyline, no tiles.
4. 3D as a projection. Only after steps 2 and 3 are honest in 2D.

Build 2D plus time first. The frame chain costs nothing later, because the model is already (frame, coords, epoch); the first views simply do not use the outer frames yet.

## Test plan

- Model tests: a place with no frame is rejected; a frame transform is evaluated at the given epoch; a stay lookup returns the containing interval and handles boundaries and gaps.
- Retroactivity: N stays give a place to every message of an existing history, with no per message tagging.
- The rule: a scan of the pack, its fixtures and its defaults finds no proper name; every example uses generic labels from config.
- Rendering: the pack draws with SVG only; a fixture that uses canvas, img, src or style fails.
- Determinism: the same stays and the same projection give the same SVG.

## Open questions

- Declared or sensed? Is a stay written by the assistant (declared), or produced by a device tracker, a network location, a home automation zone (sensed), or both with a precedence rule? The model allows both; the policy is open.
- Configuration surface: how much of the config is per deployment, and where does it live so that two deployments do not fight over it?
- Scale: at 100k messages and thousands of stays, what is the index and the paging story? Does the view aggregate by day, by place, by turn?
- Are the outer frames (F2 to F4) needed in v1, or are they a statement of intent only?
