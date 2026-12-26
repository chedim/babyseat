# The boundary log as a view (`membrane/packs/logview.c1f`)

What entered the VM, read from a cursor by a peer (membrama, any program over shared memory). The journal (`c_journal`) holds every OUTSIDE write in order: a person's message, a driver's receipt, a write through the door; each line says who wrote it (`writer`). What the getters derived inside the VM is not in it (a replay makes it again), and nothing virtual is: the peer reads the interior itself, with the door's tools or a subscription.

A view `membrane::LogView:<ns>` appears for a peer when it ASKS for one, by writing `LogAsk:<ns>.n` (a page: an entity of the seat) or its own `<ns>::LogAsk:main.n` (a peer) (`VIRTUAL`: a window on the journal, never stored; the resident `LogViews:seat` holds it by reference). No fact names the peers: any connected VM can ask, a peer or a page. A page asks the same way, with the door (`entity_write` of the seat's `LogAsk:<its ns>`, a page's `Fetch`: an id of the page's own namespace is the page's, so a page's mailboxes are the seat's ids `Page:<ns>` and `LogAsk:<ns>`), and reads the view by its link: `head` and `rows` of `membrane::LogView:<its ns>` are subscribed values (the allow-list `LinkAllow:logview`; a virtual entity's values are carried like any other, since #1143 `link_route.c1f` reads the `membrane::` twin of a name the route stripped).

**Who is connected** (`Peers:seat.up`, packs/link.c1f; the link allow-list `LinkAllow:log` lets a page follow it): the namespaces of the peers whose link is up. A tab for a peer follows it, so the tab comes and goes with the peer.

**The page has no Log tab** (it went with the Chat and Goals tabs: the Now page is the only interface). A peer reads the log with its own `LogAsk` as above; the page can ask the same way (`LogAsk:<ns>.n` through the door).

**The cursor is the peer's, in its own namespace**, so the seat keeps nothing about the reader and no write rule is needed: the peer writes `<ns>::LogAsk:main` with `from` (the number of the first line it wants; 0 is the beginning) and `n` (a count of its asks). A `sql` answer is cached by its query and arguments, so `n` is the cache breaker: each ask is a new key and a fresh read of the journal.

The view answers with props:
- `rows`: the page, a list of records `{n, eid, prop, op, writer, ts, size}`: which entity and property changed, by whom, and how big the new value is (`size`). NOT the value: the peer reads the entity. A node that is retired is `op: "gone"`. A virtual node the engine collects is not a row (it was never stored).
- `next`: where the following page starts (`from` plus the rows of this one).
- `head`: the number of the last line.

A page is at most 200 rows (the owner's number), about 30 KB: one value, which travels in chunks under the reader's `reassembly_bytes` (docs/graph-link.md section 18).

**Not delivered over the link today.** The seat shows a peer only what a pack `EXPORT`s (protocol v2 has no subscription), and no pack exports `LogView`, so a peer on a v2 link is not given the view; the cell tables that carried it (protocol v1) are gone, and with them the test that played a peer reading it. Until a pack exports the view and a test plays a v2 peer reading it, the view is read only through the door.
