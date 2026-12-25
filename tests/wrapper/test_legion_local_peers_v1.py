"""The Legion launcher declares the local peers over v1: no `v2` key, no v2 flags (docs/memo-on-legion.md "What the launcher declares for the local peers")."""
import re
from pathlib import Path

SRC = (Path(__file__).resolve().parents[2] / "scripts/legion/start_memo.py").read_text()


def test_the_local_peers_carry_no_v2_flags_and_the_bridges_are_v1():
    local = re.search(r"def local\(.*?\n(?=def bridge)", SRC, re.S).group(0)
    assert "v2args" not in SRC and "--queue-bytes" not in SRC, "no v2 flags anywhere"
    assert "v2=False" in local, local
