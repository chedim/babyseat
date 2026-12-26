#!/bin/sh
# Sets the three model slots of the chat (docs/memo-on-legion.md "The chat on Claude"): runs ON the Legion, asks the door with the token file as check_memo.sh does.
#   scripts/legion/switch_chat.sh [--dry-run] <server> <work server> <chat server>       chat server '' = the chat's own model says it
#   now:  switch_chat.sh mac-35b mac-35b mac-claude          back:  switch_chat.sh legion-4b legion-4b ''
# Refuses (writes nothing) when any named peer's `Vm:<peer>` is not up. Then, for each peer that has no `staged` yet: `staged` true and `continuous` false for the chat server, true for the others
# (as the launcher does for legion-4b); then `Chat:main.work_server`, `Chat:main.server`, and last `Chat:main.chat_server`. --dry-run prints the writes and writes nothing.
set -u
dry=; [ "${1:-}" = --dry-run ] && { dry=1; shift; }
[ $# -eq 3 ] || { echo "usage: switch_chat.sh [--dry-run] <server> <work server> <chat server ('' for none)>" >&2; exit 2; }
if [ -n "$dry" ]; then
  printf 'Peer:<each of %s %s %s that has no staged yet>.staged = true, .continuous = true (false for %s)\nChat:main.work_server = %s\nChat:main.server = %s\nChat:main.chat_server = %s\n' "$1" "$2" "${3:-none}" "${3:-none}" "$2" "$1" "$3"
  exit 0
fi
H=${MEMO_HOME:-$HOME/memo}
export MEMO_TOKEN_FILE=$H/data/admin.token MEMO_PORT=${MEMO_PORT:-4097}
python3 -I - "$1" "$2" "$3" <<'P'
import json, os, sys, urllib.request
server, work, say = sys.argv[1:4]
tok = open(os.environ["MEMO_TOKEN_FILE"]).read().strip()
def call(name, args):
    req = urllib.request.Request("http://%s:%s/mcp" % (os.environ.get("MEMO_DOOR_HOST", "127.0.0.1"), os.environ["MEMO_PORT"]),
        data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}).encode(),
        headers={"Authorization": "Bearer " + tok, "Content-Type": "application/json"})
    return json.load(urllib.request.urlopen(req, timeout=60))["result"]["content"][0]["text"].splitlines()[0]
def write(spec, prop, value): call("entity_write", {"spec": spec, "prop": prop, "value": value})
peers = list(dict.fromkeys(p for p in (server, work, say) if p))
for p in peers:
    link = call("run_cliff", {"code": "str(${'Vm:%s'}['link'])" % p})
    if link != "up": sys.exit("switch_chat: the peer %s is not up (its link reads %s): nothing was written" % (p, link))
for p in peers:
    if call("run_cliff", {"code": "str(${'Peer:%s'}['staged'])" % p}) == "None":
        write("Peer:" + p, "staged", True); write("Peer:" + p, "continuous", p != say)
write("Chat:main", "work_server", work)
write("Chat:main", "server", server)
write("Chat:main", "chat_server", say)
print("switch_chat: the chat stage is answered by %s, the workers by %s, the chat question by %s" % (server, work, say or "the chat's own model"))
P
