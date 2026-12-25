"""`scripts/deploy_legion.sh push` writes the seat's env file on the Legion, and with `MEMO_MAC_HAIKU_PORT` set it carries that port (docs/memo-on-legion.md "The chat on Claude"): the launcher bridges to the
Mac's Haiku peer only then. Unset, the line is empty and the launcher sees none."""
import os
import tempfile
from pathlib import Path

from .test_deploy_legion_bridge import push, repo


def env_line(port: str | None) -> str:
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        if port is None: os.environ.pop("MEMO_MAC_HAIKU_PORT", None)
        else: os.environ["MEMO_MAC_HAIKU_PORT"] = port
        try: r = push(t, fix, fix, g)
        finally: os.environ.pop("MEMO_MAC_HAIKU_PORT", None)
        assert r.returncode == 0, r.stderr
        return next(l for l in (t / "calls").read_text().splitlines() if "> ~/memo/env" in l)


def test_the_haiku_port_is_in_the_env_file_when_it_is_asked_for():
    assert "'7015' > ~/memo/env" in env_line("7015")


def test_without_it_the_env_file_carries_an_empty_port():
    assert "'' > ~/memo/env" in env_line(None) and "7015" not in env_line(None)
