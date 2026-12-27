#!/bin/sh
# Wipes a scope of a seat's memory (docs/memo-deploy.md). THERE IS NO BACKUP: the operator said so. It prints what it will delete (counts only), refuses without --yes-wipe.
#   MEMO_HOST MEMO_UNIT MEMO_DIR MEMO_PORT MEMO_DOOR_HOST as for scripts/memo_deploy.sh;  scripts/memo_wipe.sh <1|2|3> --boot-wait <s> [--yes-wipe]
#   1 everything: the store file (seat.sqlite, -wal, -shm); the door secret, the admin token, the peers' credentials and the packs are not in it and stay
#   2 chat + memories + vectors only (settings, characters, voiceprints, peer config stay)      3 chat only
# Scopes 2 and 3 are refused while the families they touch are UNDECIDED (docs/memo-deploy.md); their counts are printed.
set -eu
die() { echo "memo_wipe: $1" >&2; exit 1; }
: "${MEMO_HOST:?MEMO_HOST}"; : "${MEMO_UNIT:?MEMO_UNIT}"; : "${MEMO_DIR:?MEMO_DIR}"; : "${MEMO_PORT:?MEMO_PORT}"; : "${MEMO_DOOR_HOST:?MEMO_DOOR_HOST: the address the seat binds}"
scope=${1:?usage: memo_wipe.sh <1|2|3> --boot-wait <s> [--yes-wipe]}; shift
boot=; yes=0
while [ $# -gt 0 ]; do case $1 in --boot-wait) boot=${2:?}; shift 2;; --yes-wipe) yes=1; shift;; *) die "unknown argument $1";; esac; done
[ -n "$boot" ] || die "--boot-wait is required (no default)"
r() { ssh -o BatchMode=yes "$MEMO_HOST" "$@"; }
chat="membrane::Chat:*:message:*|membrane::Chat:main:time:*|membrane::Chat:session:*"
case $scope in 1) globs=;; 2) globs="$chat|membrane::Memory:*|membrane::Vector:*|membrane::Embed:*";; 3) globs=$chat;; *) die "scope is 1, 2 or 3";; esac
db=$MEMO_DIR/data/seat.sqlite
# counts only: the rows of each table, and for scopes 2 and 3 the rows of c_field under each pattern (and every row of c_vectors for scope 2)
r "python3 -I - '$db' '$globs'" <<'P'
import sqlite3, sys
c = sqlite3.connect("file:%s?mode=ro" % sys.argv[1], uri=True)
for t in ("c_field", "c_journal", "c_vectors"):
    try: print("memo_wipe: table %s: %d rows" % (t, c.execute("select count(*) from " + t).fetchone()[0]))
    except sqlite3.Error: print("memo_wipe: table %s: none" % t)
for g in filter(None, sys.argv[2].split("|")):
    print("memo_wipe: pattern %s: %d rows" % (g, c.execute("select count(*) from c_field where k glob ?", (g,)).fetchone()[0]))
P
[ "$yes" = 1 ] || die "refused: pass --yes-wipe to delete (no backup is made)"
case $scope in 2|3) die "refused: scope $scope touches families that are UNDECIDED (the journal; the rows of Chat:main; Goal, ForkReport, Session, Person): docs/memo-deploy.md";; esac
echo "memo_wipe: scope 1: no backup is made"
r "sudo -n systemctl stop $MEMO_UNIT && rm -f $db $db-wal $db-shm && sudo -n systemctl start $MEMO_UNIT"
t0=$(date +%s); code=000
while [ $(( $(date +%s) - t0 )) -lt "$boot" ]; do
  code=$(r "curl -s -o /dev/null -w %{http_code} http://$MEMO_DOOR_HOST:$MEMO_PORT/" || true)
  case $code in 200|401) break;; esac; sleep 1
done
case $code in 200|401) ;; *) die "the door answered $code after the restart";; esac
qc=$(r "python3 -I -c \"import sqlite3; print(sqlite3.connect('$db').execute('pragma quick_check').fetchone()[0])\"")
[ "$qc" = ok ] || die "quick_check: $qc"
echo "memo_wipe: done, door $code, quick_check ok"
