"""`scripts/legion/start_memo.py` starts the bridge to the Mac's Haiku again every 30 s for about a day, the seat's other peers every 5 s up to 60 times (docs/memo-on-legion.md, "A Mac that is off"): the launcher is run with a seat-launcher that only writes down its arguments."""
import json
import os
import stat
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def facts_of(mac_host: str | None, haiku: str | None = None) -> dict:
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        (t / "dist" / "bin").mkdir(parents=True)
        out = t / "args"
        fake = t / "dist" / "bin" / "seat-launcher"
        fake.write_text(f"#!/bin/sh\nfor a in \"$@\"; do echo \"$a\"; done > '{out}'\n")
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
        env = {**os.environ, "MEMO_HOME": str(t), "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "PYTHONSAFEPATH": "1"}
        env.pop("MEMO_MAC_HOST", None)
        env.pop("MEMO_MAC_HAIKU_PORT", None)
        if mac_host: env["MEMO_MAC_HOST"] = mac_host
        if haiku: env["MEMO_MAC_HAIKU_PORT"] = haiku
        r = subprocess.run(["python3", "-I", str(ROOT / "scripts" / "legion" / "start_memo.py")], capture_output=True, text=True, env=env)
        assert r.returncode == 0, r.stderr
        args = out.read_text().splitlines()
        return {a.split("=", 1)[0]: a.split("=", 1)[1] for a in args if "=" in a}


def facts_of_haiku() -> dict:
    return facts_of("m", "7015")


def peers_of(mac_host: str | None) -> dict:
    return {p["name"]: p["run"] for p in json.loads(facts_of(mac_host)["peers"])}


def test_the_bridge_to_the_mac_is_started_again_every_30_seconds_for_about_a_day():
    run = {p["name"]: p["run"] for p in json.loads(facts_of_haiku()["peers"])}["memo-mac-claude-haiku"]
    assert run["restart_wait_s"] == 30 and run["max_restarts"] == 2880


def test_the_other_peers_keep_five_seconds_and_sixty_restarts():
    runs = {p["name"]: p["run"] for p in json.loads(facts_of_haiku()["peers"])}
    others = {n: r for n, r in runs.items() if n != "memo-mac-claude-haiku"}
    assert others and all(r["restart_wait_s"] == 5 and r["max_restarts"] == 60 for r in others.values())


def test_the_launcher_has_no_bridge_to_a_35b_even_with_a_mac_host():
    assert "memo-mac-35b" not in peers_of("m") and "mac-35b" not in json.loads(facts_of("m")["staged_peers"])


def test_the_model_peers_are_staged_and_the_chat_is_a_reactor_on_the_4b_from_the_first_start():
    # a model peer that is not `staged` when the chat asks leaves the read of its entity pending for ever (the staged run of 2026-12-24 night: no answer until a restart)
    f = facts_of("m")
    assert json.loads(f["staged_peers"]) == ["legion-4b"]
    assert json.loads(f["peer_contexts"]) == {"legion-4b": 8192}, "the size check has the context the 4B is started with"
    assert f["chat_server"] == "legion-4b" and json.loads(f["chat_settings"]) == {"max_new": 2048, "enable_thinking": False}


def test_no_mac_host_stages_only_the_legions_own_4b():
    assert json.loads(facts_of(None)["staged_peers"]) == ["legion-4b"]
