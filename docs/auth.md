# Auth: who may talk to the seat

Status: describes `seat-launcher` at 0.7.64 (`membrane/packs/door.c1f`, `door_auth.c1f`, `cliffvm:src/{jwt,admin,http}.rs`). Pinned by `seat-tests/tests/door_auth_1143.rs` and `release_verify_1143.rs` (real processes; see docs/release-verification.md for the checklist).

## No users: every valid token is the admin

There is one identity, `admin`. A request that carries a VALID token (signature, `exp`, `nbf` and the rest checked) or the page's cookie is the admin, whatever the token's `sub` says:
the door replaces `sub` and `name` by `admin` after it has verified the token, so no pack reads them as an identity: the token's own `sub` stays as the claim `label` (absent when it is `admin`, `seat:...` or `peer:...`), a label, not a right. A pack may name who spoke by it (the chat does: a label that is the key of a named `Voiceprint` makes the message that participant's, docs/messenger.md); it never changes what the caller may do. There is no person entity, no second tier, nothing that
answers a verified caller `403`: the one refusal is the `401` of a request with no valid token. A non-human credential that must be limited (an ESP32, an integration) is a separate design
(the `ns` claim of docs/graph-link.md); nothing is built for it. The word `owner` survives only for graph ownership (a class is owned by its pack: docs/c1f-layers.md).

**One chat.** There are no per-person chats and no sessions. The chat is one entity, `Chat:main`, a flat list of messages (docs/messenger.md).

## The rule: an address is not a credential

When the door has a secret (`seat-launcher` always makes one), EVERY request needs a verified JWT, a request from this machine included. Public: the page's shell
(`/`, `/index.html`, `/membrane`, `/favicon.ico`), `/ui/www/*`, `/ui/login`, `/ui/logout`. `/global/health` is NOT public.
No token, a bad one, one signed by another key or one past its life: `401`, `WWW-Authenticate: Bearer realm="membrane"`,
`{"error":{"message":"missing or invalid token","type":"unauthorized"}}`, the same body for each. A request with no token also changes nothing: the getters that start a write or an effect read `Request.entrant`, not the reply.

The only way to an open door is to name no secret on purpose (`--fact door_secret_file=`): then there is no admin token, `/ui/conf` says `auth: none`, and every caller is the admin. That is for tests and trusted sandboxes.

**The sign-in screen** (c1f, not JS). A page opened from another machine (a LAN address, a remote name, a loopback `Host` the door does not allow) gets no cookie, so `GET /ui/fieldvm` answers 401; `boot.js` then fetches `/ui/www/login_view.c1f` and runs ONLY that pack (`apps/barest.c1f/login_view.c1f`, imports `dom` and `fetch`). It is the one pack of the app folder the door serves without a token (door.c1f `Request.login_pack`; every other pack is 404 there) and `/ui/fieldvm` never lists it for a signed-in page. The card takes the token in a password box, `POST /ui/login`s it as JSON, and on a 2xx reloads: the cookie is the seat's (HttpOnly, SameSite=Strict as above). A wrong token shows the seat's own reason beside the form; no answer shows "The seat did not answer". The page keeps nothing: no localStorage, the box and the pack's entity are cleared at submit, the token is in no URL. The shell's bar shows **Sign out** (`POST /ui/logout`, then a reload) only when `/ui/conf` says who the page is.

## The files `seat-launcher` makes (the data folder, `--data-dir`)

- `door.secret`: 64 hex characters from `/dev/urandom`, mode 0600, made at the first start and kept. A missing or empty file is made; one shorter than 32 bytes, unreadable, or a folder REFUSES the start (the seat never
  replaces a secret it cannot read: that would log everyone out). A second seat started on a copy of the file accepts the first's tokens.
- `admin.token`: an admin JWT minted at EVERY start (`sub` `admin`; life = the fact `admin_token_ttl_s`, default 2592000 s = 30 days), mode 0600, a temp file renamed over the old one. The path is the Boot fact `admin_token_file`.
  Rotation is the restart; the old token stays valid until its own `exp` (only a new secret revokes it).
- The token's value is held nowhere else but the process's environment (`MEMBRANE_ADMIN_TOKEN`): it is in no property, row, journal line, log line or reply.

## How each caller authenticates

- **A tool on this machine** reads the file: `curl -H "Authorization: Bearer $(cat <data-dir>/admin.token)" http://127.0.0.1:4096/global/health` (`seat-launcher` prints this line with the real paths).
  A token is read only from the `Authorization` header (Bearer, or Basic with the token as the password: what Home Assistant sends) or this seat's cookie; never from the query string.
- **The page.** A page fetched from this machine is given the admin cookie `membrane_jwt_<8 hex of the secret's hash>` (HttpOnly, SameSite=Strict, Path `/`, 7 days). "From this machine" is three tests together:
  a loopback peer, no `X-Forwarded-For` / `Forwarded` / `X-Real-IP` header, and a `Host` that is `localhost`, `127.0.0.1`, `[::1]` or a name in the launch fact `host_names` (a JSON list or comma text; port ignored, case-insensitive).
  The host check stops a hostile site that points its own name at `127.0.0.1` (DNS rebinding) from being handed the cookie. A page reached through the LAN address or a proxy gets no cookie and its calls are `401`; the page says so in text.
  `POST /ui/login {"token": "<jwt>"}` turns any valid token into the same cookie (JSON only: 415 for a form, 401 for a bad token; `Secure` behind https; `/ui/logout` clears it).
  The page's sign-in screen (above) uses this route.
- **Home Assistant** sends the token as the Basic password; paste `admin.token` (or any minted token) in the form (docs/home-assistant.md).
- **The reactor and the shell peer.** The programs that answer the chat (`graphlink-react`) and own the shell (`graphlink-os`) are graphlink peers, linked over shared memory like any peer (docs/graph-link.md, section 18), not callers of the door with a token of their own in this repository. Any program that calls `/mcp` sends the admin token or a minted one.
- **More tokens.** `cliffvm token mint --sub ha --name "Home Assistant" --ttl 30d --secret-file <data-dir>/door.secret` prints a token (`--ttl` is required, no default; `12h`, `15m`, `45s` or plain seconds work).
  `--sub` is the token's label (the claim `label`, above) and `--name` is only text: the token is the admin like every valid token. `seat:` subs are refused (reserved). The secret file must already exist (a started seat made it).

## What the door checks (the verified list)

The door refuses `crit`, an `aud` and a non-numeric `nbf`/`iat`; the leeway is exactly 30 s; `alg` must be HS256; the door removes `authorization` and `cookie` from the Request entity after verifying them
(an open connection's entity never hands its credentials to a reader); a HEAD to a family route is a 405 with `allow`; an `/ui/serve/` prefix, `..`, `//`, upper case, `%2f` and the like never reach a route without the gate.
The evidence for each is in docs/release-verification.md.

## The claude credential (not here any more)

The seat no longer starts the `claude` CLI: the turn engine is gone, so this repository handles no API key, login option or secret masking for a chat answer. The reactor's program holds whatever credential its backend needs (graphlink repository). The facts `chat_auth` and `chat_claude_bin` are still named in `facts.json` and have no effect on a message.

## Environment variables: what a pack may read

A pack reads the seat's environment through ONE entity, `Environment:host` (docs/cliffvm.md, "The environment"; `Help:environment` for the model): its properties are the variables. Only a short default list (`HOME`, `USER`, `LANG`, `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `TMPDIR`, `CLAUDE_BIN`, `MEMBRANE_DATA_DIR`) and the names in the launch fact `env_allow` carry their value.
A name holding KEY, TOKEN, SECRET, PASSWORD, PASSWD or CREDENTIAL reads the text `set` when set, never its value, and `env_allow` refuses such a name. So `ANTHROPIC_API_KEY` is visible to a pack only as `set`; the key itself still reaches only the claude child.

## Peers over shared memory

A seat with a door secret asks every local peer (the fact `peers`, docs/graph-link.md section 18) for a token in its `hello`. The seat makes the token itself: `<data-dir>/peers/<name>.token` (mode 0600, new at every start, `sub` `peer:<name>`,
an `ns` claim with the namespace the owner declared in the fact, the admin token's life), and the peer reads the file. The seat accepts a hello only when the token verifies and its `ns` is the hello's namespace and the declared one;
otherwise the peer is told `refused: auth` and gets no `Vm`. This is not the page's admin rule: a peer's token names one namespace and nothing else. `seat-tests/tests/peers_auth_1143.rs`.
