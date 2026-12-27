#!/bin/sh
# Deploys the packs and apps of a commit to a running seat (docs/memo-deploy.md): backup, only the files that differ, ONE restart, the checks, a rollback when one fails.
#   MEMO_HOST=<ssh host> MEMO_UNIT=<systemd unit> MEMO_DIR=<the seat's folder on the target: dist/ and data/> MEMO_PORT=<the door's port> MEMO_DOOR_HOST=<the address the seat binds> \
#     scripts/memo_deploy.sh <commit> --wait <s> --quiet-for <s> --min-gap <min> --boot-wait <s> [--dry-run]
# Nothing has a default: the owner passes every number. The target needs sh, python3 (sqlite3 module), curl, systemctl, journalctl, ps.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
die() { echo "memo_deploy: $1" >&2; exit 1; }
: "${MEMO_HOST:?MEMO_HOST: the ssh host}"; : "${MEMO_UNIT:?MEMO_UNIT}"; : "${MEMO_DIR:?MEMO_DIR}"; : "${MEMO_PORT:?MEMO_PORT}"; : "${MEMO_DOOR_HOST:?MEMO_DOOR_HOST: the address the seat binds}"
commit=${1:?usage: memo_deploy.sh <commit> --wait <s> --quiet-for <s> --min-gap <min> --boot-wait <s> [--dry-run]}; shift
wait=; qfor=; gap=; boot=; dry=0
while [ $# -gt 0 ]; do
  case $1 in --wait) wait=${2:?}; shift 2;; --quiet-for) qfor=${2:?}; shift 2;; --min-gap) gap=${2:?}; shift 2;; --boot-wait) boot=${2:?}; shift 2;; --dry-run) dry=1; shift;; *) die "unknown argument $1";; esac
done
[ -n "$wait" ] && [ -n "$qfor" ] && [ -n "$gap" ] && [ -n "$boot" ] || die "--wait, --quiet-for, --min-gap and --boot-wait are required (no defaults)"
r() { ssh -o BatchMode=yes "$MEMO_HOST" "$@"; }
H='sha() { sha256sum "$@" 2>/dev/null || shasum -a 256 "$@"; }
tree() { cd "$1" && find packs apps -type f 2>/dev/null | sort | while read -r f; do echo "$(sha "$f" | cut -d" " -f1) $f"; done; }'
now=$(date +%H%M%S)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
git -C "$root" archive "$commit" membrane/packs membrane/apps | tar -x -C "$tmp" || die "cannot export $commit"
mkdir "$tmp/want" && mv "$tmp/membrane/packs" "$tmp/membrane/apps" "$tmp/want/" 2>/dev/null || true
sh -c "$H; tree $tmp/want" > "$tmp/want.sha"
r "$H; tree $MEMO_DIR/dist" > "$tmp/have.sha"
awk 'NR==FNR { have[$2] = $1; next } { if (!($2 in have) || have[$2] != $1) print $2 }' "$tmp/have.sha" "$tmp/want.sha" > "$tmp/changed"
awk 'NR==FNR { want[$2] = 1; next } !($2 in want) { print $2 }' "$tmp/want.sha" "$tmp/have.sha" > "$tmp/extra"
echo "memo_deploy: commit $commit: $(wc -l < "$tmp/changed" | tr -d ' ') files differ, $(wc -l < "$tmp/extra" | tr -d ' ') files on the target match no commit (kept)"
if [ "$dry" = 1 ]; then sed 's/^/change /' "$tmp/changed"; sed 's/^/extra  /' "$tmp/extra"; echo "memo_deploy: dry run, nothing touched"; exit 0; fi
[ -s "$tmp/changed" ] || { echo "memo_deploy: nothing to deploy"; exit 0; }

r "systemctl cat $MEMO_UNIT" | grep -q 'PYTHONSAFEPATH=1' || die "the unit $MEMO_UNIT does not set PYTHONSAFEPATH=1: refused"
pid=$(r "systemctl show -p MainPID --value $MEMO_UNIT")
age=$(r "ps -o etimes= -p $pid" | tr -d ' ')
[ -n "$age" ] && [ "$age" -ge $((gap * 60)) ] || die "the unit started ${age:-?} s ago, less than the minimum gap of $gap min: refused"

rows() { r "python3 -I -c \"import sqlite3; print(sqlite3.connect('file:$MEMO_DIR/data/seat.sqlite?mode=ro', uri=True).execute('select max(rowid) from c_journal').fetchone()[0])\""; }
t0=$(date +%s)
while :; do   # quiet: the journal does not move for --quiet-for seconds (no person's turn is in flight)
  a=$(rows); sleep "$qfor"; b=$(rows)
  [ "$a" = "$b" ] && break
  [ $(( $(date +%s) - t0 )) -lt "$wait" ] || die "the seat was busy for $wait s: nothing was touched"
done

r "cd $MEMO_DIR && cp -a dist dist.pre-$now && mkdir -p data/backups && python3 -I -c \"import sqlite3; s=sqlite3.connect('data/seat.sqlite'); d=sqlite3.connect('data/backups/seat-$now.sqlite'); s.backup(d); d.close()\""
echo "memo_deploy: backups dist.pre-$now and data/backups/seat-$now.sqlite"
while read -r f; do
  r "mkdir -p \$(dirname $MEMO_DIR/dist/$f) && cat > $MEMO_DIR/dist/$f.new && mv $MEMO_DIR/dist/$f.new $MEMO_DIR/dist/$f" < "$tmp/want/$f"
done < "$tmp/changed"

since=$(r "date '+%F %T'")
r "sudo -n systemctl restart $MEMO_UNIT"
fail=
check() { [ -n "$fail" ] || { eval "$2" || fail=$1; }; }
t0=$(date +%s); code=000
while [ $(( $(date +%s) - t0 )) -lt "$boot" ]; do
  code=$(r "curl -s -o /dev/null -w %{http_code} http://$MEMO_DOOR_HOST:$MEMO_PORT/" || true)
  case $code in 200|401) break;; esac; sleep 1
done
qc() { r "python3 -I -c \"import sqlite3; print(sqlite3.connect('$MEMO_DIR/data/seat.sqlite').execute('pragma quick_check').fetchone()[0])\""; }
served() { r "$H; tree $MEMO_DIR/dist" > "$tmp/now.sha"; awk 'NR==FNR { w[$2] = $1; next } ($2 in w) && w[$2] != $1 { bad = 1 } END { exit bad }' "$tmp/want.sha" "$tmp/now.sha"; }
clean() { ! r "journalctl -u $MEMO_UNIT --no-pager --since \"$since\"" | grep -Eq 'SIGSEGV|SIGABRT|Traceback'; }
check door '[ "$code" = 200 ] || [ "$code" = 401 ]'
check quick_check '[ "$(qc)" = ok ]'
check served_files served
check unit_active '[ "$(r "systemctl is-active $MEMO_UNIT")" = active ]'
check journal clean
pid=$(r "systemctl show -p MainPID --value $MEMO_UNIT"); nr=$(r "systemctl show -p NRestarts --value $MEMO_UNIT")
echo "memo_deploy: door $code, rss/cpu $(r "ps -o rss=,pcpu= -p $pid" | tr -s ' '), NRestarts $nr"
check nrestarts '[ "$nr" = 0 ]'
if [ -n "$fail" ]; then
  echo "memo_deploy: FAILED check $fail: rolling back to dist.pre-$now (the store backup is data/backups/seat-$now.sqlite, not restored)" >&2
  r "cd $MEMO_DIR && mv dist dist.failed-$now && mv dist.pre-$now dist && sudo -n systemctl stop $MEMO_UNIT && sudo -n systemctl start $MEMO_UNIT"
  exit 1
fi
echo "memo_deploy: ok"
