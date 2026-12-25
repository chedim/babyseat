"""`scripts/deploy_legion.sh push` writes the seat's env file on the Legion, and with `MEMO_MAC_CLAUDE_PORT` set it carries that port (docs/memo-on-legion.md "The chat on Claude"): the launcher bridges to the Mac's `graphlink-claude` only then."""
import os
import tempfile
from pathlib import Path

from .test_deploy_legion_bridge import push, repo


def env_line(port: str | None) -> str:
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        if port is None: os.environ.pop("MEMO_MAC_CLAUDE_PORT", None)
        else: os.environ["MEMO_MAC_CLAUDE_PORT"] = port
        try: r = push(t, fix, fix, g)
        finally: os.environ.pop("MEMO_MAC_CLAUDE_PORT", None)
        assert r.returncode == 0, r.stderr
        return next(l for l in (t / "calls").read_text().splitlines() if "> ~/memo/env" in l)


def test_the_claude_port_is_in_the_env_file_when_it_is_asked_for():
    assert "'7014' '' > ~/memo/env" in env_line("7014")   # the port, then the speech port (empty here)


def test_without_it_the_env_file_carries_an_empty_port():
    l = env_line(None)
    assert "'' '' > ~/memo/env" in l and "7014" not in l
