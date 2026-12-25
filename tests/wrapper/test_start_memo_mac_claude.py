"""The bridge `mac-claude` of the Legion's seat (docs/memo-on-legion.md, "The chat on Claude"): `MEMO_MAC_CLAUDE_PORT` with `MEMO_MAC_HOST` adds it, started again like `mac-35b`; unset, the seat has no such peer; the launcher never makes it the chat's peer."""
import json
import os
import stat
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def facts_of(**env_extra) -> dict:
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        (t / "dist" / "bin").mkdir(parents=True)
        out = t / "args"
        fake = t / "dist" / "bin" / "seat-launcher"
        fake.write_text(f"#!/bin/sh\nfor a in \"$@\"; do echo \"$a\"; done > '{out}'\n")
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
        env = {**os.environ, "MEMO_HOME": str(t), "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "PYTHONSAFEPATH": "1"}
        for k in ("MEMO_MAC_HOST", "MEMO_MAC_CLAUDE_PORT", "MEMO_MAC_HAIKU_PORT"): env.pop(k, None)
        env.update(env_extra)
        r = subprocess.run(["python3", "-I", str(ROOT / "scripts" / "legion" / "start_memo.py")], capture_output=True, text=True, env=env)
        assert r.returncode == 0, r.stderr
        args = out.read_text().splitlines()
        return {a.split("=", 1)[0]: a.split("=", 1)[1] for a in args if "=" in a}


def runs(**env_extra) -> dict:
    return {p["name"]: p["run"] for p in json.loads(facts_of(**env_extra)["peers"])}


def test_the_bridge_dials_the_mac_on_the_claude_port_and_is_started_again_every_30_seconds_for_a_day():
    run = runs(MEMO_MAC_HOST="m", MEMO_MAC_CLAUDE_PORT="7014")["memo-mac-claude"]
    argv = run["argv"] if "argv" in run else run["cmd"]
    assert argv[1:3] == ["connect", "m:7014"] and argv[argv.index("--peer") + 1] == "memo-mac-claude"
    assert run["restart_wait_s"] == 30 and run["max_restarts"] == 2880


def test_without_the_port_or_the_host_the_seat_has_no_such_peer():
    assert "memo-mac-claude" not in runs(MEMO_MAC_HOST="m")
    assert "memo-mac-claude" not in runs(MEMO_MAC_CLAUDE_PORT="7014")


def test_the_launcher_does_not_make_it_the_chats_peer():
    facts = facts_of(MEMO_MAC_HOST="m", MEMO_MAC_CLAUDE_PORT="7014")
    assert "mac-claude" not in facts["staged_peers"] and facts["chat_server"] == "legion-4b"


def test_the_haiku_peer_of_the_mac_is_a_second_bridge_only_when_its_port_is_named():
    run = runs(MEMO_MAC_HOST="m", MEMO_MAC_HAIKU_PORT="7015")["memo-mac-claude-haiku"]
    argv = run["argv"] if "argv" in run else run["cmd"]
    assert argv[1:3] == ["connect", "m:7015"] and run["restart_wait_s"] == 30 and run["max_restarts"] == 2880
    assert "memo-mac-claude-haiku" not in runs(MEMO_MAC_HOST="m", MEMO_MAC_CLAUDE_PORT="7014")
    assert "memo-mac-claude-haiku" not in runs(MEMO_MAC_HAIKU_PORT="7015")
    facts = facts_of(MEMO_MAC_HOST="m", MEMO_MAC_HAIKU_PORT="7015")
    assert "claude-haiku" not in facts["staged_peers"]
    assert json.loads(facts["peer_contexts"])["mac-claude-haiku"] == 200000, "the Haiku context: the coordinator's pick under the operator's delegation"
    assert "mac-claude-haiku" not in json.loads(facts_of(MEMO_MAC_HOST="m", MEMO_MAC_CLAUDE_PORT="7014")["peer_contexts"]), "declared only where the Haiku bridge is"
