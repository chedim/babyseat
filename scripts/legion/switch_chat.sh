#!/bin/sh
# Moves the chat to a model peer (docs/memo-on-legion.md "The chat on Claude"): runs ON the Legion, asks the door with the token file as check_memo.sh does.
#   scripts/legion/switch_chat.sh [--dry-run] <server> <work server>      MEMO_HOME (default ~/memo), MEMO_PORT (default 4097), MEMO_DOOR_HOST (default 127.0.0.1)
# Refuses a <server> whose `Vm:<server>` is not up. Writes, in this order: `Peer:<server>.staged` true and `.continuous` false (only when the peer has no `staged` yet:
# the 4B keeps its own), `Chat:main.work_server` (the model a worker with no model takes: written first so no worker is ever sent to <server> by the next write), `Chat:main.server`.
# Back: scripts/legion/switch_chat.sh legion-4b legion-4b. --dry-run prints the writes and writes nothing.
set -u
dry=; [ "${1:-}" = --dry-run ] && { dry=1; shift; }
[ $# -eq 2 ] || { echo "usage: switch_chat.sh [--dry-run] <server> <work server>" >&2; exit 2; }
server=$1; work=$2
if [ -n "$dry" ]; then
  printf 'Peer:%s.staged = true, Peer:%s.continuous = false   (only when the peer has no staged yet)\nChat:main.work_server = %s\nChat:main.server = %s\n' "$server" "$server" "$work" "$server"
  exit 0
fi
H=${MEMO_HOME:-$HOME/memo}
export MEMO_TOKEN_FILE=$H/data/admin.token MEMO_PORT=${MEMO_PORT:-4097}
python3 -I - "$server" "$work" <<'P'
import json, os, sys, urllib.request
server, work = sys.argv[1:3]
tok = open(os.environ["MEMO_TOKEN_FILE"]).read().strip()
def call(name, args):
    req = urllib.request.Request("http://%s:%s/mcp" % (os.environ.get("MEMO_DOOR_HOST", "127.0.0.1"), os.environ["MEMO_PORT"]),
        data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}).encode(),
        headers={"Authorization": "Bearer " + tok, "Content-Type": "application/json"})
    return json.load(urllib.request.urlopen(req, timeout=60))["result"]["content"][0]["text"].splitlines()[0]
def write(spec, prop, value): call("entity_write", {"spec": spec, "prop": prop, "value": value})
link = call("run_cliff", {"code": "str(${'Vm:%s'}['link'])" % server})
if link != "up": sys.exit("switch_chat: the peer %s is not up (its link reads %s): nothing was written" % (server, link))
if call("run_cliff", {"code": "str(${'Peer:%s'}['staged'])" % server}) == "None":
    write("Peer:" + server, "staged", True); write("Peer:" + server, "continuous", False)
write("Chat:main", "work_server", work)
write("Chat:main", "server", server)
print("switch_chat: the chat is answered by %s, the workers by %s" % (server, work))
P
