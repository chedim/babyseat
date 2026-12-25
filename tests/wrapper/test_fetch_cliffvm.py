"""scripts/dist/fetch_cliffvm.sh: the engine's release binary for one platform, from the cliffvm repository's release, checked before it is used (a fake release in a folder, over file://)."""
import hashlib
import io
import os
import subprocess
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FETCH = ROOT / "scripts" / "dist" / "fetch_cliffvm.sh"
TARGET = "aarch64-apple-darwin"


def sha(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def release(base: Path, version: str = "0.1.1", target: str = TARGET, *, bad_sum=False, bad_manifest=False, stamp=None) -> None:
    name = f"cliffvm-{version}-{target}"
    files = {"bin/cliffvm": b"#!/bin/sh\necho cliffvm " + version.encode() + b"\n", "bin/graphlink-bridge": b"#!/bin/sh\necho bridge\n", "LICENSE": b"MIT\n", "VERSION": (stamp or version).encode() + b"\n"}
    manifest = "".join(f"{sha(files[f] if not (bad_manifest and f == 'LICENSE') else b'other')}  {f}\n" for f in sorted(files))
    files["MANIFEST.sha256"] = manifest.encode()
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        for f, data in files.items():
            ti = tarfile.TarInfo(f"{name}/{f}")
            ti.size = len(data)
            ti.mode = 0o755 if f.startswith("bin/") else 0o644
            t.addfile(ti, io.BytesIO(data))
    blob = buf.getvalue()
    d = base / f"v{version}"
    d.mkdir(parents=True, exist_ok=True)
    (d / f"{name}.tar.gz").write_bytes(blob)
    (d / f"{name}.tar.gz.sha256").write_text(f"{'0' * 64 if bad_sum else sha(blob)}  {name}.tar.gz\n")


def run(base: Path, out: Path, *args: str, env=None) -> subprocess.CompletedProcess:
    args = args or ("0.1.1", TARGET, str(out))
    env = {**os.environ, "CLIFFVM_RELEASE_BASE": f"file://{base}", "GRAPHLINK_PEERS": "", **(env or {})}
    return subprocess.run(["sh", str(FETCH), *args], capture_output=True, text=True, env=env)


def test_the_release_for_a_platform_is_fetched_checked_and_unpacked_to_the_folder_named():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        release(t / "rel")
        r = run(t / "rel", t / "engine")
        assert r.returncode == 0, r.stderr
        assert (t / "engine" / "bin" / "cliffvm").is_file() and os.access(t / "engine" / "bin" / "cliffvm", os.X_OK)
        assert (t / "engine" / "bin" / "graphlink-bridge").is_file()
        assert (t / "engine" / "VERSION").read_text().strip() == "0.1.1"


def test_a_tarball_whose_checksum_is_wrong_is_refused_and_nothing_is_left():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        release(t / "rel", bad_sum=True)
        r = run(t / "rel", t / "engine")
        assert r.returncode != 0 and "sha256" in r.stderr, r.stderr
        assert not (t / "engine").exists()


def test_a_tarball_whose_manifest_does_not_match_its_files_is_refused():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        release(t / "rel", bad_manifest=True)
        r = run(t / "rel", t / "engine")
        assert r.returncode != 0 and "MANIFEST" in r.stderr, r.stderr
        assert not (t / "engine").exists()


def test_a_tarball_that_says_another_version_than_the_one_asked_for_is_refused():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        release(t / "rel", stamp="0.9.9")
        r = run(t / "rel", t / "engine")
        assert r.returncode != 0 and "0.9.9" in r.stderr, r.stderr


def test_a_release_that_is_not_there_is_an_error_naming_what_was_asked_for():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        (t / "rel").mkdir()
        r = run(t / "rel", t / "engine")
        assert r.returncode != 0 and "cliffvm-0.1.1-" + TARGET in r.stderr, r.stderr


def test_the_version_the_target_and_the_folder_are_all_required():
    with tempfile.TemporaryDirectory() as t:
        r = run(Path(t), Path(t) / "x", "0.1.1")
        assert r.returncode == 2 and "usage" in r.stderr


def test_the_peer_programs_are_built_by_cargo_install_at_the_pinned_version_into_the_bin_folder():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        release(t / "rel")
        c = t / "cargo"
        c.write_text('#!/bin/sh\necho "$@" >> "' + str(t) + '/cargo.log"\nroot=""\nwhile [ $# -gt 0 ]; do [ "$1" = "--root" ] && root=$2; [ "$1" = install ] && crate=$2; shift; done\nmkdir -p "$root/bin"; echo peer > "$root/bin/$crate"\n')
        c.chmod(0o755)
        r = run(t / "rel", t / "engine", env={"GRAPHLINK_PEERS": "fs os cron http sql", "CARGO": str(c)})
        assert r.returncode == 0, r.stderr
        for p in ["fs", "os", "cron", "http", "sql"]:
            assert (t / "engine" / "bin" / f"graphlink-{p}").is_file(), p
        log = (t / "cargo.log").read_text()
        want = (ROOT / "GRAPHLINK_VERSION").read_text().strip()
        assert log.count("--version " + want) == 5 and "install graphlink-sql " in log, log


def test_the_default_peers_include_claude_and_the_speech_peer_is_built_with_its_engines():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        release(t / "rel")
        c = t / "cargo"
        c.write_text('#!/bin/sh\necho "$@" >> "' + str(t) + '/cargo.log"\nroot=""\nwhile [ $# -gt 0 ]; do [ "$1" = "--root" ] && root=$2; [ "$1" = install ] && crate=$2; shift; done\nmkdir -p "$root/bin"; echo peer > "$root/bin/$crate"\n')
        c.chmod(0o755)
        assert "GRAPHLINK_PEERS-fs os cron http sql claude}" in FETCH.read_text(), "claude is a default peer: the voice and speech peers (whisper, onnx) are named, not built by default"
        t2 = t / "two"; t2.mkdir(); release(t2 / "rel")
        r = run(t2 / "rel", t2 / "engine", env={"GRAPHLINK_PEERS": "voice speech", "CARGO": str(c)})
        assert r.returncode == 0, r.stderr
        lines = (t / "cargo.log").read_text().splitlines()
        assert [l for l in lines if "install graphlink-speech " in l and "--features engines" in l] and not [l for l in lines if "install graphlink-voice " in l and "--features" in l], lines


def test_a_peer_that_cannot_be_built_leaves_nothing():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        release(t / "rel")
        c = t / "cargo"
        c.write_text("#!/bin/sh\nexit 1\n")
        c.chmod(0o755)
        r = run(t / "rel", t / "engine", env={"GRAPHLINK_PEERS": "fs", "CARGO": str(c)})
        assert r.returncode != 0 and "graphlink-fs" in r.stderr, r.stderr
        assert not (t / "engine").exists()
