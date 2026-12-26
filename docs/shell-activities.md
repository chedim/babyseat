# The centre of the page: the activity stack (`membrane/apps/barest.c1f/shell_view.c1f`)

The centre of the page is where the chat is in babyseat: one view at a time. It works like the screens of a phone: ONE activity at a time, with a history, and closing one goes back through the history.

- An **activity** is a view name and a topic (an entity reference or nothing): `{view, topic}`.
- **Home** (the root) is the activity the page rests on: the chat (`now`) in babyseat, the ship (`ship`) in babyide. It is the desktop. It is never on the stack and never popped: Back at home does nothing, and any other activity returns to home when the stack empties.
- **push**: `Shell:main.push = {view, topic, at}` puts an activity on the stack and shows it (`at` makes two equal pushes two writes). An app does it by writing the entity; the shell knows no view by name.
- **pop**: `Shell:main.pop = <a new number>` takes the top off and shows the one under it (home when none is left). The Back button of the bar (`DomNode:shell:back`, shown only while the stack is not empty), and a view's own close or click-outside, write it.
- **reset**: a click on a nav tab (the home's tab too) empties the stack and shows that tab's view: `stack = []`, `view = <tab>`. A write of `Shell:main.view` to a view that is not the top of the stack empties the stack the same way.

The facts: `Shell:main.stack` (a list of `{view, topic}`, the history, bottom first), `Shell:main.view` (what is shown: the top, else the page's own choice), `Shell:main.topic` (the top's topic, none at home), `Shell:main.home` (the home view). Home is `'now'` unless an app writes a `Home:<x>` entity `{view, rank}`: the highest rank wins (an app overrides the root the way a layer overrides: babyide writes `Home:ide` with view `ship`, rank 10). Only the packs that are loaded count: the barest seat loads no `Home`, so its page does not change.

A view reacts to its topic with its own setter on `Shell.topic` (no shell edit): babyide's `now` page shows the module's card above the chat while the topic is a `IdeModule:<name>` (docs/babyide.md).

## Home per client, and the graph around the centre

The graph surrounds the centre spot; the centre holds a home, and the activity stack on top of it. Home depends on the client: a voice client (babyos, babydroid) rests on the character; a chat UI on the chat; a custom UI on its own home (babyide: the ship); an unconfigured babyseat on the wizard until it is configured. The character shows as a librarian tending the graph on chat UIs, and on voice UIs when they are not at home. Non-custom UIs switch between voice-only and chat from the connected hardware and the chosen mode. Built today: the stack and the home override above, the chat as the barest home, the ship as babyide's. NOT BUILT: the librarian, the voice clients' home, the automatic voice/chat switch, and the wizard as a home (the first-run view is a tab).

Browser Back and Esc are not wired (optional, not built). Tests: `tests/js/shell_stack.test.mjs`.
