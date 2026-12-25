"""scripts/legion/switch_chat.sh (docs/memo-on-legion.md, "The chat on Claude"): the one step that moves the chat to a model peer. The workers' model is written first, the chat's own last; a peer that is not up is refused; a peer that already has `staged` keeps its two settings. Against a stub of the door."""
import json
import os
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "legion" / "switch_chat.sh"


def door(link: str, staged: str):
    writes = []

    class H(BaseHTTPRequestHandler):
        def log_message(self, *a): pass

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            args = body["params"]["arguments"]
            if body["params"]["name"] == "entity_write":
                writes.append((args["spec"], args["prop"], args["value"]))
                text = "ok"
            else:
                code = args["code"]
                text = link if "Vm:" in code else staged
            out = json.dumps({"result": {"content": [{"text": text}]}}).encode()
            self.send_response(200); self.send_header("Content-Length", str(len(out))); self.end_headers(); self.wfile.write(out)

    srv = HTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, writes


def run(args, srv=None):
    with tempfile.TemporaryDirectory() as t:
        (Path(t) / "data").mkdir()
        (Path(t) / "data" / "admin.token").write_text("test-token")
        env = {**os.environ, "MEMO_HOME": t, "MEMO_DOOR_HOST": "127.0.0.1", "MEMO_PORT": str(srv.server_port) if srv else "1"}
        return subprocess.run(["sh", str(SCRIPT), *args], capture_output=True, text=True, env=env)


def test_dry_run_prints_the_writes_in_order_and_writes_nothing():
    r = run(["--dry-run", "mac-claude", "legion-4b"])
    assert r.returncode == 0, r.stderr
    lines = [l for l in r.stdout.splitlines() if "=" in l]
    assert [l.split("=")[0].strip() for l in lines][-2:] == ["Chat:main.work_server", "Chat:main.server"]
    assert lines[-2].split("=")[1].strip() == "legion-4b" and lines[-1].split("=")[1].strip() == "mac-claude"


def test_the_workers_model_is_written_before_the_chats_and_a_new_peer_gets_staged_and_not_continuous():
    srv, writes = door("up", "None")
    r = run(["mac-claude", "legion-4b"], srv)
    assert r.returncode == 0, r.stderr
    assert writes == [("Peer:mac-claude", "staged", True), ("Peer:mac-claude", "continuous", False),
                      ("Chat:main", "work_server", "legion-4b"), ("Chat:main", "server", "mac-claude")]
    assert "test-token" not in r.stdout + r.stderr


def test_a_peer_that_already_has_staged_keeps_its_settings_so_the_way_back_leaves_the_4b_as_it_was():
    srv, writes = door("up", "True")
    assert run(["legion-4b", "legion-4b"], srv).returncode == 0
    assert writes == [("Chat:main", "work_server", "legion-4b"), ("Chat:main", "server", "legion-4b")]


def test_a_peer_that_is_not_up_is_refused_and_nothing_is_written():
    srv, writes = door("gone", "None")
    r = run(["mac-claude", "legion-4b"], srv)
    assert r.returncode != 0 and "mac-claude" in r.stderr and writes == []


def test_two_names_are_required():
    assert run(["mac-claude"]).returncode == 2
