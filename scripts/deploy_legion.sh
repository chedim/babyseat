#!/bin/sh
# Deploys Memo to the Legion (docs/memo-on-legion.md): build on this machine, copy, install there. The graphlink programs are built on this machine (membrama has its own build: docs/memo-on-legion.md).
#   scripts/deploy_legion.sh build | push | stage | cutover | update
# LEGION            the ssh host (an alias of ~/.ssh/config)                                 MEMO_PEER_HOST      the address the Legion's own peer services listen on
# MEMO_SPEECH_PORT  the port of the Legion's speech peer (7022): the seat bridges to it only when set (docs/memo-on-legion.md "The speech peer")
# MEMO_VOICE_PORT   the port of the Legion's listening peer (7021): the seat bridges to it only when set; the microphone starts muted (docs/memo-on-legion.md "The listening peer")
# MEMO_MAC_HOST    the Mac's LAN address, where `membrama serve --listen` (ns mac-35b, port 7013) answers the heavy work (unset: no such peer)
# MEMO_MAC_CLAUDE_PORT  with MEMO_MAC_HOST: the port of the Mac's `graphlink-bridge own` for `graphlink-claude` (the bridge `mac-claude`; unset: none)
# MEMO_EMBED_BACKEND  the Ollama the embeddings ask (the Mac's)                               OLD_SEAT / OLD_DATA  the old seat's program and data folders on this machine
# GRAPHLINK_SRC     a graphlink checkout with commit BRIDGE_MIN (default 265188e, a proposal): `build` builds the bridge from it ON THE LEGION, `push` refuses a dist whose BRIDGE record is older
# DEPLOY_CACHE      where `build` leaves its output (default ~/.cache/memo-legion)                ZIG   the zig binary the peers' C code is built with (docs/memo-on-legion.md)
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
: "${LEGION:?LEGION: the ssh host}"; : "${MEMO_PEER_HOST:?MEMO_PEER_HOST}"; : "${MEMO_EMBED_BACKEND:?MEMO_EMBED_BACKEND}"
OLD_SEAT=${OLD_SEAT:-$HOME/projects/membrane/dist/seat-head}; OLD_DATA=${OLD_DATA:-$HOME/projects/membrane/.membrane-i}
out=${DEPLOY_CACHE:-$HOME/.cache/memo-legion}
now=$(date +%H%M%S)
r() { ssh -o BatchMode=yes "$LEGION" "$@"; }
rhome=$(r 'echo $HOME'); ruser=$(r 'id -un')

peers_linux() {   # graphlink-cron and -http for x86_64 Linux, static (musl), built here: the toolchain of rustup (the cargo on the PATH of this machine may be another), zig for the C code
  : "${ZIG:?ZIG: the zig binary}"; export ZIG
  export RUSTC=$(rustup which --toolchain stable rustc) CC_x86_64_unknown_linux_musl="$root/scripts/legion/zigcc" AR_x86_64_unknown_linux_musl="$root/scripts/legion/zigar"
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$root/scripts/legion/zigcc" CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C link-self-contained=no"
  for p in cron http; do
    nice -n 15 "$(rustup which --toolchain stable cargo)" install "graphlink-$p" --version "$(cat "$root/GRAPHLINK_VERSION")" --locked --target x86_64-unknown-linux-musl --root "$out/peers" >&2
    cp "$out/peers/bin/graphlink-$p" "$out/dist/bin/graphlink-$p"
  done
}

BRIDGE_MIN=${BRIDGE_MIN:-265188e}   # the graphlink commit whose relay the bridge must have (proposal, not approved: docs/memo-on-legion.md)
bridge_ok() {   # <commit>: it has BRIDGE_MIN in its history, in the checkout GRAPHLINK_SRC
  git -C "${GRAPHLINK_SRC:?GRAPHLINK_SRC: a graphlink checkout}" merge-base --is-ancestor "$BRIDGE_MIN" "$1" 2>/dev/null
}
bridge_linux() {   # graphlink-bridge for x86_64 Linux from GRAPHLINK_SRC (no published graphlink has the relay fix), built ON the Legion (`ring` needs a C compiler for the target: the Mac has none), from the committed files only; BRIDGE records the commit
  head=$(git -C "${GRAPHLINK_SRC:?GRAPHLINK_SRC: a graphlink checkout}" rev-parse HEAD)
  bridge_ok "$head" || { echo "build: $GRAPHLINK_SRC is older than graphlink $BRIDGE_MIN: its bridge relays too slowly for a model peer" >&2; exit 1; }
  tmp=$(mktemp -d); git -C "$GRAPHLINK_SRC" archive HEAD | tar -x -C "$tmp"
  keep=$(sed -n 's/^members *= *\[\(.*\)\].*/\1/p' "$tmp/Cargo.toml" | tr -d '" ' | tr ',' '\n' | while read -r d; do if [ -f "$tmp/$d/Cargo.toml" ]; then printf '"%s", ' "$d"; fi; done)   # the workspace names crates that are not in the tree (not committed): only the others are built
  sed "s|^members *=.*|members = [${keep%, }]|" "$tmp/Cargo.toml" > "$tmp/Cargo.new" && mv "$tmp/Cargo.new" "$tmp/Cargo.toml"
  r 'rm -rf ~/bridge-build'
  rsync -a "$tmp/" "$LEGION:bridge-build/"
  r 'cd ~/bridge-build && nice -n 15 ~/.cargo/bin/cargo build --release --offline -j2 -p graphlink-bridge -p graphlink-os' >&2
  mkdir -p "$out/dist/bin"
  for b in graphlink-bridge graphlink-os; do rsync -a "$LEGION:bridge-build/target/release/$b" "$out/dist/bin/$b"; done
  echo "graphlink $head" > "$out/dist/BRIDGE"; rm -rf "$tmp"
}

build() {
  rm -rf "$out/dist" "$out/engine" "$out/peers"; mkdir -p "$out/dist"
  sh "$root/scripts/dist/fetch_cliffvm.sh" "$(cat "$root/CLIFFVM_VERSION")" x86_64-unknown-linux-gnu "$out/engine"
  mkdir -p "$out/dist/bin"
  # the release has no peers attached (fetch_cliffvm.sh builds them for THIS machine: not for the Legion)
  for b in cliffvm seat-launcher graphlink-bridge; do cp "$out/engine/bin/$b" "$out/dist/bin/$b"; done
  peers_linux
  bridge_linux
  (cd "$root" && git archive HEAD membrane/packs membrane/apps) | tar -x -C "$out/dist" --strip-components=1
  cp "$root/scripts/legion/start_memo.py" "$out/dist/start_memo.py"
  cp "$out/engine/VERSION" "$out/dist/ENGINE"
  echo "build: $(cat "$out/dist/ENGINE") + packs of $(cd "$root" && git rev-parse --short HEAD) at $out/dist"
}

push() {
  [ -d "$out/dist" ] || build
  [ -f "$out/dist/BRIDGE" ] || { echo "push: $out/dist has no BRIDGE record: build it again (the bridge of the engine release is older than graphlink $BRIDGE_MIN)" >&2; exit 1; }
  bridge_ok "$(cut -d' ' -f2 "$out/dist/BRIDGE")" || { echo "push: the bridge in $out/dist is older than graphlink $BRIDGE_MIN: build it again from a newer GRAPHLINK_SRC" >&2; exit 1; }
  r "mkdir -p ~/memo && umask 077 && printf 'MEMO_PEER_HOST=%s\nMEMO_EMBED_BACKEND=%s\nMEMO_MODEL=%s\nMEMO_MAC_HOST=%s\nMEMO_MAC_CLAUDE_PORT=%s\nMEMO_SPEECH_PORT=%s\nMEMO_VOICE_PORT=%s\n' '$MEMO_PEER_HOST' '$MEMO_EMBED_BACKEND' '${MEMO_MODEL:-}' '${MEMO_MAC_HOST:-}' '${MEMO_MAC_CLAUDE_PORT:-}' '${MEMO_SPEECH_PORT:-}' '${MEMO_VOICE_PORT:-}' > ~/memo/env"
  rsync -a --delete "$out/dist/" "$LEGION:memo/dist.new/"
  r "cd ~/memo && { [ -d dist ] && mv dist dist.pre-$now || true; } && mv dist.new dist"
  sed -e "s|@USER@|$ruser|" -e "s|@HOME@|$rhome|g" "$root/scripts/legion/memo-seat.service" | r 'sudo tee /etc/systemd/system/memo-seat.service >/dev/null && sudo systemctl daemon-reload'
  echo "push: ~/memo/dist on the Legion (the unit is installed, not enabled: the cutover does that)"
}

# the credentials and the packs of the data folder, with the modes they have (the token and the door secret are the same files: the page's sign-in keeps working)
ship_data() {   # <destination folder on the Legion>
  r "umask 077 && mkdir -p $1/peers"
  (cd "$OLD_DATA" && tar -c admin.token door.secret packs peers/*.remote.token peers/*.cert.pem) | r "cd $1 && tar -x"
}
snapshot() {    # <destination file on the Legion>: a consistent copy of the old store (sqlite .backup: the live file's bytes are never copied)
  tmp=$(mktemp -d); sqlite3 "$OLD_DATA/seat.sqlite" ".backup $tmp/seat.sqlite"
  echo "snapshot: $(ls -la "$tmp/seat.sqlite" | awk '{print $5}') bytes, $(sqlite3 "$tmp/seat.sqlite" 'select count(*) from c_journal') journal rows"
  rsync -a "$tmp/seat.sqlite" "$LEGION:$1"; rm -rf "$tmp"
}

stage() {
  r 'sudo systemctl stop memo-stage 2>/dev/null || true'
  r "rm -rf ~/memo/stage && umask 077 && mkdir -p ~/memo/stage/data ~/memo/stage/face"
  ship_data "$rhome/memo/stage/data"; snapshot "memo/stage/data/seat.sqlite"
  r "sudo systemd-run --quiet --unit=memo-stage --uid=$ruser -p MemoryMax=4G -E PYTHONSAFEPATH=1 -E MEMO_STAGE=1 -E MEMO_HOME=$rhome/memo -E MEMO_PEER_HOST=$MEMO_PEER_HOST -E MEMO_EMBED_BACKEND=$MEMO_EMBED_BACKEND -E MEMO_MODEL=${MEMO_MODEL:-} -E MEMO_MAC_HOST=${MEMO_MAC_HOST:-} /usr/bin/python3 $rhome/memo/dist/start_memo.py"
  sleep 25
  r "MEMO_ROUNDTRIP=legion-4b MEMO_STAGE=1 MEMO_FACE=$rhome/memo/stage/face/face sh -s 4098 os fs legion-fs legion-4b legion-1b cron http ${MEMO_MAC_HOST:+mac-35b}" < "$root/scripts/legion/check_memo.sh"
}

quiet_old() {   # the old seat's journal does not move for 8 s (a person's turn is not in flight); tries for 10 minutes
  for i in $(seq 1 60); do
    a=$(sqlite3 -readonly "$OLD_DATA/seat.sqlite" 'select max(rowid) from c_journal'); sleep 8; b=$(sqlite3 -readonly "$OLD_DATA/seat.sqlite" 'select max(rowid) from c_journal')
    [ "$a" = "$b" ] && return 0; sleep 2
  done
  echo "cutover: the old seat is busy for 10 minutes; nothing was stopped" >&2; return 1
}

cutover() {   # Memo starts on the Legion from an EMPTY store (the operator's decision: no snapshot); the Mac's store is left as it was, with a dated copy
  quiet_old
  mkdir -p "$out"; sqlite3 "$OLD_DATA/seat.sqlite" ".backup $out/mac-store-$now.sqlite"
  r 'sudo systemctl stop memo-stage 2>/dev/null || true'
  # stop the old seat by the pids of ITS OWN processes (the launcher, then what is left of its peers); nothing else is touched
  P=$(cat "$OLD_DATA/seat.pid"); kill -TERM "$P"; for i in $(seq 1 60); do kill -0 "$P" 2>/dev/null || break; sleep 1; done
  left=$(ps -axo pid=,command= | awk -v d="$OLD_SEAT/bin/" -v me="$$" 'index($2, d) == 1 && $1 != me {print $1}')
  [ -z "$left" ] || { echo "$left" | xargs kill -TERM; sleep 3; }
  [ -z "$(ps -axo pid=,command= | awk -v d="$OLD_SEAT/bin/" 'index($2, d) == 1 {print $1}')" ] || { echo "cutover: the old seat's processes are still there" >&2; exit 1; }
  r "umask 077 && { [ -d ~/memo/data ] && mv ~/memo/data ~/memo/data.pre-$now || true; } && mkdir -p ~/memo/data/peers"
  (cd "$OLD_DATA" && tar -c peers/*.remote.token peers/*.cert.pem) | r "cd ~/memo/data && tar -x"   # the peers' client credentials only: no store, no packs, no door secret
  sed -e "s|@USER@|$ruser|" -e "s|@HOME@|$rhome|g" "$root/scripts/legion/memo-seat.service" | r 'sudo tee /etc/systemd/system/memo-seat.service >/dev/null'
  r 'sudo mkdir -p /etc/systemd/system/face-live.service.d && sudo tee /etc/systemd/system/face-live.service.d/10-memo-seat.conf >/dev/null && sudo systemctl daemon-reload && sudo systemctl enable --now memo-seat' < "$root/scripts/legion/face-live-memo.conf"
  sleep 30
  r "MEMO_ROUNDTRIP=legion-4b MEMO_DOOR_HOST=$MEMO_PEER_HOST sh -s 4097" < "$root/scripts/legion/check_memo.sh"
}

rows() { r "python3 -I -c \"import sqlite3,os; print(sqlite3.connect('file:'+os.path.expanduser('~/memo/data/seat.sqlite')+'?mode=ro', uri=True).execute('select max(rowid) from c_journal').fetchone()[0])\""; }
update() {
  build; push
  for i in $(seq 1 60); do
    a=$(rows); sleep 8; b=$(rows)
    [ "$a" = "$b" ] && break; sleep 2
  done
  [ "$a" = "$b" ] || { echo "update: Memo is busy for 10 minutes; the new files are in place, restart later with: ssh $LEGION sudo systemctl restart memo-seat" >&2; exit 1; }
  r 'sudo systemctl restart memo-seat'; sleep 30
  r "MEMO_DOOR_HOST=$MEMO_PEER_HOST sh -s 4097" < "$root/scripts/legion/check_memo.sh"
}

case ${1:-} in build) build;; bridge) bridge_linux;; push) push;; stage) stage;; cutover) cutover;; update) update;; *) echo "usage: scripts/deploy_legion.sh build|bridge|push|stage|cutover|update" >&2; exit 2;; esac
