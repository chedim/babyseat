"""The Legion launcher declares every peer over protocol v2 (events), with the owner's four numbers in the entry and in the program's flags; no peer is declared with the numbers of the cell tables of protocol v1 (docs/memo-on-legion.md)."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = (ROOT / "scripts/legion/start_memo.py").read_text()
V1_WORDS = ("--slots", "--key-cap", "--val-cap", "--epoch", "--spins", "--depth", "slots", "key_cap", "val_cap", "spins", "v2=False")


def test_every_peer_carries_the_v2_object_and_the_v2_flags():
    peer = re.search(r"def peer\(.*?\n(?=tok =)", SRC, re.S).group(0)
    assert '"v2": V2' in peer and "v2=" not in peer, peer
    for flag in ("--queue-bytes", "--window", "--stall-s", "--reassembly-bytes"):
        assert flag in SRC.split("v2args =")[1].split("\n")[0], flag
    for fn in ("local", "bridge"):
        body = re.search(rf"def {fn}\(.*?\n(?=def |peers = )", SRC, re.S).group(0)
        assert "v2args" in body, (fn, body)
    membrama = re.search(r"peers\.append\(peer\(\"memo-membrama\".*?\n(?=peers = )", SRC, re.S).group(0)
    assert "v2args" in membrama, membrama


def test_no_peer_is_declared_with_the_numbers_of_protocol_v1():
    code = "\n".join(line.split("#")[0] for line in SRC.splitlines())
    found = [w for w in V1_WORDS if w in code]
    assert not found, found


def test_the_pin_the_local_peers_are_built_from_is_set():
    assert re.fullmatch(r"\d+\.\d+\.\d+", (ROOT / "GRAPHLINK_VERSION").read_text().strip())
