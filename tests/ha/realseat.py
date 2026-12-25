"""A REAL cliffvm seat for the component's tests (#1143): the shipped packs, the door's secret (so every route needs a token, as on a user's
seat), a token minted by `cliffvm token mint`, and a
STAND-IN REACTOR (a thread that answers a message with a reactor message and marks it delivered: the contract of docs/messenger.md). Never a real model;
loopback only; the child is always reaped.

The binary is $CLIFFVM_BIN (bin/cliffvm of the release scripts/dist/fetch_cliffvm.sh downloads); no binary: the tests that need a real seat are skipped with that as the reason.
"""
from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
import threading
import time
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
PACKS = [l.strip() + '.c1f' for l in (ROOT / 'membrane' / 'apps' / 'barest.packs').read_text().splitlines() if l.strip() and not l.startswith('#')]

# the stand-in reactor's answer: "Done: <the message>"; a message with "this will fail" gets the words of a failing backend
def stand_in_answer(text: str) -> str:
    return "fake: not logged in" if "this will fail" in text else "Done: " + text


def binary() -> Path | None:
    cands = [os.environ.get("CLIFFVM_BIN", "")]
    return next((Path(c) for c in cands if c and Path(c).is_file()), None)


def need_binary() -> Path:
    b = binary()
    if b is None:
        pytest.skip("no cliffvm binary: set CLIFFVM_BIN (scripts/dist/fetch_cliffvm.sh downloads the pinned release)")
    return b


class RealSeat:
    def __init__(self):
        self.bin = need_binary()
        self.dir = Path(tempfile.mkdtemp(prefix="ha-seat-"))
        self.child = None
        self._quit = threading.Event()

    def start(self) -> "RealSeat":
        d = self.dir
        packs = d / "packs"
        packs.mkdir()
        for n in PACKS:
            shutil.copy(ROOT / "membrane" / "packs" / n, packs / n)
        shutil.copy(ROOT / "membrane" / "apps" / "barest.c1f" / "default_banner.c1f", packs / "default_banner.c1f")
        env = dict(os.environ, ANTHROPIC_API_KEY="sk-ant-harness-default-0000")
        self.child = subprocess.Popen(
            [str(self.bin), "run", str(packs / "boot.c1f"), str(packs), "--store", str(d / "field.sqlite3"), "--port", "0", "--ui-dir", str(d),
             "--fact", "seat_cwd=/srv/seat", "--fact", "seat_project=membrane", "--fact", "seat_version=1.0",
             "--fact", f"door_secret_file={d / 'door.secret'}", "--fact", f"seat_data_dir={d}",
             # the models the seat-model select lists
             "--fact", 'cloud_models=[{"name":"claude","backend":"claude-agent"},{"name":"claude-agent:sonnet","backend":"claude-agent"}]',
             "--fact", "router_on=false", "--fact", "seat_backend=http://127.0.0.1:1",
             "--fact", 'minds={"loops":"claude","cortex":"claude","workers":"claude","seat_default":"claude","chat":"kitchen"}'],
            cwd=d, env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        line = self.child.stdout.readline()          # "...:<port>"
        self.port = int(line.rsplit(":", 1)[1].strip())
        self.url = f"http://127.0.0.1:{self.port}"
        t = time.time()
        while not (d / "door.secret").exists():
            assert time.time() - t < 30, "the seat made no door secret"
            time.sleep(0.05)
        self.start_reactor()
        return self

    def start_reactor(self) -> None:
        """The stand-in reactor (docs/messenger.md): the seat's chat peer is `kitchen`, linked up here by a write; every message of a person gets ONE program, `Cliff:kitchen:<letters>.code`,
        whose value is the answer, and the seat builds the reactor's message from it (the way graphlink-react answers)."""
        import json, urllib.request
        answered: set = set()

        def loop():
            try:
                self.tool("entity_write", spec="Vm:kitchen", prop="link", value="up")
            except Exception:                           # noqa: BLE001 (the seat is going down)
                return
            n = 0
            asked: set = set()
            while not self._quit.is_set():
                try:
                    # the model list the options route waits for: the http peer is not here, and the backend lists no model
                    said = self.read("Fetch:tags", "send")
                    send = json.loads(said) if said.startswith("{") else None
                    if send and send.get("id") not in asked:
                        asked.add(send["id"])
                        self.tool("entity_write", spec="Fetch:tags", prop="request_result", value={"id": send["id"], "status": 200, "body": '{"models":[]}'})
                    req = urllib.request.Request(self.url + "/membrane/chat/messages?limit=50", headers={"Authorization": "Bearer " + self.admin_token()})
                    with urllib.request.urlopen(req, timeout=10) as r:
                        rows = json.loads(r.read()).get("messages") or []
                    for m in rows:
                        if m.get("sent_by") in (None, "") and m["id"] not in answered:
                            answered.add(m["id"])
                            n += 1
                            cid = "".join(chr(97 + int(d)) for d in str(n))      # a Cliff id is letters
                            code = "'" + stand_in_answer(m.get("text") or "").replace("\\", "\\\\").replace("'", "\\'").replace("\n", "\\n") + "'"
                            self.tool("entity_write", spec=f"membrane::Cliff:kitchen:{cid}", prop="code", value=code)
                except Exception:                       # noqa: BLE001 (the seat is not up yet, or is going down)
                    pass
                self._quit.wait(0.1)
        threading.Thread(target=loop, daemon=True).start()

    def mint(self, sub="ha", ttl="1h", name="Home Assistant") -> str:
        r = subprocess.run([str(self.bin), "token", "mint", "--sub", sub, "--name", name, "--ttl", ttl, "--secret-file", str(self.dir / "door.secret")],
                           capture_output=True, text=True, timeout=30)
        assert r.returncode == 0, r.stderr
        return r.stdout.strip()

    def admin_token(self) -> str:
        """The admin's token, the file the seat writes at boot (docs/auth.md): the model's own tools carry it."""
        t = time.time()
        while True:
            try:
                tok = (self.dir / "admin.token").read_text().strip()
                if tok:
                    return tok
            except OSError:
                pass
            assert time.time() - t < 30, "the seat made no admin token"
            time.sleep(0.05)

    def read(self, spec: str, prop: str):
        """One property of an entity, as the text `run_cliff` gives (`${'<spec>'}['<prop>']`): a value is read this way, `entity_read` is the index of an entity (#1143)."""
        return self.tool("run_cliff", code="${'%s'}['%s']" % (spec, prop))

    def tool(self, name: str, **args):
        """One call of the model's tool on /mcp (the admin's token): -> the reply text. `tool("entity_write", spec=..., prop=..., value=...)` is the model writing."""
        import json, urllib.request
        req = urllib.request.Request(self.url + "/mcp", method="POST", headers={"Authorization": "Bearer " + self.admin_token(), "Content-Type": "application/json"},
                                     data=json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}}).encode())
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.loads(r.read())["result"]["content"][0]["text"]

    def mint_at(self, exp_offset: float, sub="ha") -> str:
        """A token signed with the seat's own secret whose `exp` is now + `exp_offset` seconds (negative: long past; the door's leeway is 30 s,
        cliffvm:src/jwt.rs): `token mint` takes only a ttl of 1 s or more."""
        import base64, hashlib, hmac, json
        b = lambda o: base64.urlsafe_b64encode(json.dumps(o, separators=(",", ":")).encode()).rstrip(b"=")
        now = int(time.time())
        head = b({"alg": "HS256", "typ": "JWT"}) + b"." + b({"sub": sub, "name": sub, "iat": now - 1000, "exp": now + int(exp_offset)})
        key = (self.dir / "door.secret").read_text().strip().encode()
        return (head + b"." + base64.urlsafe_b64encode(hmac.new(key, head, hashlib.sha256).digest()).rstrip(b"=")).decode()

    def stop(self) -> None:
        self._quit.set()
        if self.child is not None:
            self.child.kill()
            self.child.wait()
        shutil.rmtree(self.dir, ignore_errors=True)


class ReleaseSeat(RealSeat):
    """The same seat, started by the RELEASE LAUNCHER (`scripts/seat`: the shipped barest packs and app, the strict door, its own data folder, a free port): what a user runs.
    Only the way it is started differs; the token helpers (`mint`, `admin_token`, `tool`) are the parent's. The launcher listens on 127.0.0.1 (it has no --bind)."""

    def start(self) -> "ReleaseSeat":
        d = self.dir
        if "unknown command" in subprocess.run([str(self.bin), "serve", "--help"], capture_output=True, text=True, timeout=30).stderr:
            pytest.skip("this engine has no `cliffvm serve` (cliffvm 0.7.6 moved it to bin/seat-launcher), which scripts/seat and the launcher still call")
        env = dict(os.environ, ANTHROPIC_API_KEY="sk-ant-harness-default-0000", CLIFFVM=str(self.bin))
        self.child = subprocess.Popen(["sh", str(ROOT / "scripts" / "seat"), "--data-dir", str(d), "--port", "0", "--fact", "seat_default=claude"], cwd=ROOT, env=env, stdout=subprocess.PIPE,
                                      stderr=subprocess.DEVNULL, text=True)
        for line in self.child.stdout:                  # the launcher's own lines first, then the door's
            if "door listening on" in line:
                break
        else:
            raise AssertionError("the release launcher printed no door address")
        self.port = int(line.rsplit(":", 1)[1].strip())
        self.url = f"http://127.0.0.1:{self.port}"
        self.start_reactor()
        return self


@pytest.fixture
def release_seat():
    seat = ReleaseSeat().start()
    try:
        yield seat
    finally:
        seat.stop()


@pytest.fixture
def real_seat():
    seat = RealSeat().start()
    try:
        yield seat
    finally:
        seat.stop()
