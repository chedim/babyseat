"""scripts/legion/ask_once.sh (docs/memo-on-legion.md, "The chat on Claude"): one plain question through the door as a person's message; the reply and the seconds it took are printed, the token never. Against a stub of the door."""
import json
import os
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "legion" / "ask_once.sh"


def run(answer):
    msgs, posted = [{"text": "earlier"}], []

    class H(BaseHTTPRequestHandler):
        def log_message(self, *a): pass

        def reply(self, obj):
            out = json.dumps(obj).encode()
            self.send_response(200); self.send_header("Content-Length", str(len(out))); self.end_headers(); self.wfile.write(out)

        def do_POST(self):
            posted.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
            msgs.append({"text": posted[-1]["text"]})
            if answer is not None: msgs.append({"text": answer})
            self.reply({"ok": True})

        def do_GET(self):
            self.reply({"messages": msgs})

    srv = HTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory() as t:
        (Path(t) / "data").mkdir()
        (Path(t) / "data" / "admin.token").write_text("test-token")
        env = {**os.environ, "MEMO_HOME": t, "MEMO_DOOR_HOST": "127.0.0.1", "MEMO_ASK_WAIT_S": "3"}
        r = subprocess.run(["sh", str(SCRIPT), str(srv.server_port)], capture_output=True, text=True, env=env)
    return r, posted


def test_it_asks_once_and_prints_the_reply_and_the_seconds():
    r, posted = run("Hello there.")
    assert r.returncode == 0, r.stderr
    assert len(posted) == 1 and posted[0]["via"] == "ask-once"
    assert "Hello there." in r.stdout and " s" in r.stdout
    assert "test-token" not in r.stdout + r.stderr


def test_no_reply_in_the_time_is_a_failure_that_says_so():
    r, _ = run(None)
    assert r.returncode == 1 and "no reply" in r.stderr
