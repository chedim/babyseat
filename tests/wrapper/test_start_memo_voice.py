"""`scripts/legion/start_memo.py` starts the voice peer as a LOCAL shared-memory peer of the seat (graphlink 0.3.4; docs/voice-presence.md 4c, docs/memo-on-legion.md "The listening peer") only when its program is in the dist's `bin/`
(the peers have defaults for every flag but their name; the owner's flags file `<data>/peers/legion-voice.flags`, when it exists, adds the machine's own flags, such as the device): the peer `memo-legion-voice` in the namespace `legion-voice` on the version 2 link with the owner's flags, and the boot fact `voice_ns`; otherwise the seat has neither."""
import json
import os
import stat
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FLAGS = "--device plughw:1,0 --nap-ms 20"


def run_with(program: bool, flags: bool, **extra_env) -> tuple[dict, dict]:
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        (t / "dist" / "bin").mkdir(parents=True)
        (t / "data" / "peers").mkdir(parents=True)
        out = t / "args"
        fake = t / "dist" / "bin" / "seat-launcher"
        fake.write_text(f"#!/bin/sh\nfor a in \"$@\"; do echo \"$a\"; done > '{out}'\n")
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
        if program: (t / "dist" / "bin" / "graphlink-voice").write_text("#!/bin/sh\n")
        if flags: (t / "data" / "peers" / "legion-voice.flags").write_text(FLAGS + "\n")
        env = {**os.environ, "MEMO_HOME": str(t), "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "PYTHONSAFEPATH": "1", **extra_env}
        r = subprocess.run(["python3", "-I", str(ROOT / "scripts" / "legion" / "start_memo.py")], capture_output=True, text=True, env=env)
        assert r.returncode == 0, r.stderr
        facts = {a.split("=", 1)[0]: a.split("=", 1)[1] for a in out.read_text().splitlines() if "=" in a}
        return facts, {p["name"]: p for p in json.loads(facts["peers"])}


def test_with_the_program_and_the_flags_the_seat_runs_the_voice_peer_over_v2_and_names_its_namespace():
    facts, peers = run_with(True, True)
    p = peers["memo-legion-voice"]
    argv = p["run"]["argv"]
    assert p["ns"] == "legion-voice" and p["v2"] and argv[1] == "serve" and "connect" not in argv and "--listen" not in argv
    assert argv[argv.index("--peer") + 1] == "memo-legion-voice" and argv[argv.index("--ns") + 1] == "legion-voice"
    for f in ("--queue-bytes", "--window", "--stall-s", "--reassembly-bytes", "--token-file", "--die-with-parent"): assert f in argv, f
    assert argv[argv.index("--device") + 1] == "plughw:1,0" and argv.count("--nap-ms") == 1 and argv[argv.index("--nap-ms") + 1] == "20", "the owner's flags, with the owner's nap"
    assert facts["voice_ns"] == "legion-voice"


def test_without_the_flags_file_the_peer_starts_with_its_defaults():
    facts, peers = run_with(True, False)
    argv = peers["memo-legion-voice"]["run"]["argv"]
    assert "--device" not in argv and "--nap-ms" not in argv, "the peer's own defaults stand"
    assert facts["voice_ns"] == "legion-voice"


def test_without_the_program_there_is_no_voice_peer_and_no_namespace_fact():
    facts, peers = run_with(False, True)
    assert "memo-legion-voice" not in peers and "voice_ns" not in facts


def test_without_the_program_the_old_bridge_keeps_the_voice_and_the_speech_links_when_their_ports_are_given():
    """The Legion's own installed voice and speech are the old family (listen, no --peer): until the dist has the 0.3.x programs the seat keeps its bridges to them."""
    facts, peers = run_with(False, False, MEMO_VOICE_PORT="7021", MEMO_SPEECH_PORT="7022")
    for ns, port in (("legion-voice", "7021"), ("legion-speech", "7022")):
        argv = peers[f"memo-{ns}"]["run"]["argv"]
        assert argv[1] == "connect" and argv[2].endswith(":" + port) and not peers[f"memo-{ns}"].get("v2")


def test_with_the_program_the_local_peer_takes_the_place_of_the_bridge_even_when_the_port_is_given():
    facts, peers = run_with(True, False, MEMO_VOICE_PORT="7021")
    argv = peers["memo-legion-voice"]["run"]["argv"]
    assert argv[1] == "serve" and "connect" not in argv
