"""`scripts/legion/start_memo.py` starts the bridge to the Mac's 35B again every 30 s for about a day, the seat's other peers every 5 s up to 60 times (docs/memo-on-legion.md, "A Mac that is off"): the launcher is run with a seat-launcher that only writes down its arguments."""
import json
import os
import stat
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def peers_of(mac_host: str | None) -> dict:
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        (t / "dist" / "bin").mkdir(parents=True)
        out = t / "args"
        fake = t / "dist" / "bin" / "seat-launcher"
        fake.write_text(f"#!/bin/sh\nfor a in \"$@\"; do echo \"$a\"; done > '{out}'\n")
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
        env = {**os.environ, "MEMO_HOME": str(t), "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "PYTHONSAFEPATH": "1"}
        env.pop("MEMO_MAC_HOST", None)
        if mac_host: env["MEMO_MAC_HOST"] = mac_host
        r = subprocess.run(["python3", "-I", str(ROOT / "scripts" / "legion" / "start_memo.py")], capture_output=True, text=True, env=env)
        assert r.returncode == 0, r.stderr
        args = out.read_text().splitlines()
        fact = next(a for a in args if a.startswith("peers="))[len("peers="):]
        return {p["name"]: p["run"] for p in json.loads(fact)}


def test_the_bridge_to_the_mac_is_started_again_every_30_seconds_for_about_a_day():
    run = peers_of("m")["memo-mac-35b"]
    assert run["restart_wait_s"] == 30 and run["max_restarts"] == 2880


def test_the_other_peers_keep_five_seconds_and_sixty_restarts():
    runs = peers_of("m")
    others = {n: r for n, r in runs.items() if n != "memo-mac-35b"}
    assert others and all(r["restart_wait_s"] == 5 and r["max_restarts"] == 60 for r in others.values())


def test_without_a_mac_host_there_is_no_such_bridge():
    assert "memo-mac-35b" not in peers_of(None)
