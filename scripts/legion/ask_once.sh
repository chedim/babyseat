#!/bin/sh
# One plain question through the door as a person's message, then the reply and the seconds it took (docs/memo-on-legion.md "The chat on Claude"). Runs ON the Legion.
#   scripts/legion/ask_once.sh <port>      MEMO_HOME (default ~/memo), MEMO_DOOR_HOST (default 127.0.0.1), MEMO_ASK_WAIT_S (default 240: a proposal, not approved)
# The token is read from the seat's folder and never printed.
set -u
port=${1:?usage: ask_once.sh <port>}
H=${MEMO_HOME:-$HOME/memo}
export MEMO_TOKEN_FILE=$H/data/admin.token MEMO_PORT=$port
python3 -I - <<'P'
import json, os, sys, time, urllib.request
base = "http://%s:%s" % (os.environ.get("MEMO_DOOR_HOST", "127.0.0.1"), os.environ["MEMO_PORT"])
hdr = {"Authorization": "Bearer " + open(os.environ["MEMO_TOKEN_FILE"]).read().strip(), "Content-Type": "application/json"}
def call(path, body=None):
    return json.load(urllib.request.urlopen(urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(), headers=hdr), timeout=60))
before = len(call("/membrane/chat/messages?limit=50")["messages"])
call("/membrane/chat/message", {"text": "Say hello in one short sentence.", "via": "ask-once"})
start, wait = time.time(), float(os.environ.get("MEMO_ASK_WAIT_S", "240"))
while time.time() - start < wait:
    time.sleep(1)
    msgs = call("/membrane/chat/messages?limit=50")["messages"]
    if len(msgs) >= before + 2:
        print("%s\n(%.0f s)" % (msgs[-1]["text"], time.time() - start)); sys.exit(0)
sys.exit("ask_once: no reply in %d s" % wait)
P
