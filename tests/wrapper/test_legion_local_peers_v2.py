"""The Legion launcher declares the local peers over v2, with the flags of the engine's protocol; the local peers are built from the pinned GRAPHLINK_VERSION (docs/memo-on-legion.md)."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = (ROOT / "scripts/legion/start_memo.py").read_text()


def test_the_local_peers_carry_the_v2_object_and_the_v2_flags():
    local = re.search(r"def local\(.*?\n(?=def bridge)", SRC, re.S).group(0)
    assert "v2=False" not in local and "+ v2args" in local, local
    peer = re.search(r"def peer\(.*?\n(?=tok =)", SRC, re.S).group(0)
    assert "v2=True" in peer and 'p["v2"] = V2' in peer, peer
    for flag in ("--queue-bytes", "--window", "--stall-s", "--reassembly-bytes"):
        assert flag in SRC.split("v2args =")[1].split("\n")[0], flag


def test_the_pin_the_local_peers_are_built_from_is_set():
    assert re.fullmatch(r"\d+\.\d+\.\d+", (ROOT / "GRAPHLINK_VERSION").read_text().strip())
