"""`scripts/legion/start_memo.py` gives the seat the voice peer only when `MEMO_VOICE_PORT` names the port its unit listens on (docs/voice-presence.md 4c, docs/memo-on-legion.md "The voice peer"):
a bridge `memo-legion-voice` in the namespace `legion-voice` and the boot fact `voice_ns`; without the port the seat has neither."""
import json
import os
import stat
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def run_with(port: str | None) -> tuple[dict, dict]:
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        (t / "dist" / "bin").mkdir(parents=True)
        out = t / "args"
        fake = t / "dist" / "bin" / "seat-launcher"
        fake.write_text(f"#!/bin/sh\nfor a in \"$@\"; do echo \"$a\"; done > '{out}'\n")
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
        env = {**os.environ, "MEMO_HOME": str(t), "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "PYTHONSAFEPATH": "1"}
        env.pop("MEMO_VOICE_PORT", None)
        if port: env["MEMO_VOICE_PORT"] = port
        r = subprocess.run(["python3", "-I", str(ROOT / "scripts" / "legion" / "start_memo.py")], capture_output=True, text=True, env=env)
        assert r.returncode == 0, r.stderr
        facts = {a.split("=", 1)[0]: a.split("=", 1)[1] for a in out.read_text().splitlines() if "=" in a}
        return facts, {p["name"]: p for p in json.loads(facts["peers"])}


def test_with_the_port_the_seat_bridges_to_the_voice_peer_and_names_its_namespace():
    facts, peers = run_with("7021")
    p = peers["memo-legion-voice"]
    assert p["ns"] == "legion-voice" and "h:7021" in p["run"]["argv"]
    assert facts["voice_ns"] == "legion-voice"


def test_without_the_port_there_is_no_voice_peer_and_no_namespace_fact():
    facts, peers = run_with(None)
    assert "memo-legion-voice" not in peers and "voice_ns" not in facts
