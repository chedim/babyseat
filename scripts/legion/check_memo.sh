#!/bin/sh
# What a deployed Memo must be (docs/memo-on-legion.md "Checking"): runs ON the Legion, asks the door and the files, exits at the first failure and says which.
#   scripts/legion/check_memo.sh <port> [peers...]     MEMO_HOME (default ~/memo), MEMO_FACE (the folder the face files are in; default ~/memo-home/face), MEMO_STAGE=1 for the staged copy, MEMO_DOOR_HOST the address the door listens on (default 127.0.0.1),
#   MEMO_ROUNDTRIP=<model server> also writes that server to Chat:main and has ONE message answered by it (a turn of the model; the staged copy and the cutover use it, a routine check does not)
set -u
port=${1:?usage: check_memo.sh <port> [peer namespaces]}; shift
H=${MEMO_HOME:-$HOME/memo}; D=$H/data; [ "${MEMO_STAGE:-}" = 1 ] && D=$H/stage/data
face=${MEMO_FACE:-$HOME/memo-home/face}
peers=${*:-"os fs legion-os legion-fs legion-4b legion-1b cron http"}
fail() { echo "check_memo: FAIL: $1" >&2; exit 1; }
q() { python3 -I - "$1" <<'P'
import json, os, sys, urllib.request
tok = open(os.environ["MEMO_TOKEN_FILE"]).read().strip()
req = urllib.request.Request("http://%s:%s/mcp" % (os.environ.get("MEMO_DOOR_HOST", "127.0.0.1"), os.environ["MEMO_PORT"]), data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_cliff", "arguments": {"code": sys.argv[1]}}}).encode(),
    headers={"Authorization": "Bearer " + tok, "Content-Type": "application/json"})
print(json.load(urllib.request.urlopen(req, timeout=60))["result"]["content"][0]["text"])
P
}
export MEMO_TOKEN_FILE=$D/admin.token MEMO_PORT=$port
[ "$(q '1+1' 2>/dev/null | head -1)" = 2 ] || fail "the door on port $port does not answer 1+1"
srv=$(q "str(\${'Chat:main'}['server'])" 2>/dev/null | head -1); { [ -n "$srv" ] && [ "$srv" != None ]; } || fail "Chat:main has no server"
links=$(q "[str(v.eid)+'='+str(v.link) for v in instances('Vm')]" 2>/dev/null)
for ns in $peers; do case "$links" in *"Vm:$ns=up"*) ;; *) fail "the peer $ns is not up ($links)";; esac; done
for f in mood.json status.txt age.json; do
  [ -f "$face/$f" ] || fail "no face file $face/$f"
  age=$(( $(date +%s) - $(stat -c %Y "$face/$f") )); [ "$age" -le 30 ] || fail "$f was written $age s ago (a proposal: 30 s)"
done
if [ -n "${MEMO_ROUNDTRIP:-}" ]; then
  python3 -I - "$MEMO_ROUNDTRIP" <<'P' || fail "the round trip: no answer within 240 s (a proposal) from the model server $MEMO_ROUNDTRIP"
import json, os, sys, time, urllib.request
base = "http://%s:%s" % (os.environ.get("MEMO_DOOR_HOST", "127.0.0.1"), os.environ["MEMO_PORT"])
hdr = {"Authorization": "Bearer " + open(os.environ["MEMO_TOKEN_FILE"]).read().strip(), "Content-Type": "application/json"}
def call(path, body=None):
    return json.load(urllib.request.urlopen(urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(), headers=hdr), timeout=60))
call("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "entity_write", "arguments": {"spec": "Chat:main", "prop": "server", "value": sys.argv[1]}}})
before = len(call("/membrane/chat/messages?limit=50")["messages"])
call("/membrane/chat/message", {"text": "Round trip: answer with one word.", "via": "check-memo"})
start = time.time()
while time.time() - start < 240:
    time.sleep(5)
    if len(call("/membrane/chat/messages?limit=50")["messages"]) >= before + 2:
        print("check_memo: answered in %d s" % (time.time() - start)); sys.exit(0)
sys.exit(1)
P
fi
db() { python3 -I -c 'import sqlite3, sys; c = sqlite3.connect("file:%s?mode=ro" % sys.argv[1], uri=True); print(c.execute(sys.argv[2]).fetchone()[0])' "$D/seat.sqlite" "$1"; }
qc=$(db "pragma quick_check" 2>&1); [ "$qc" = ok ] || fail "quick_check says $qc"
echo "check_memo: ok (port $port, server $srv, journal $(db 'select count(*) from c_journal') rows)"
