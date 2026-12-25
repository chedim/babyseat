"""`scripts/deploy_legion.sh push` ships a graphlink-bridge built from a graphlink that has the relay fix (docs/memo-on-legion.md): a dist with no BRIDGE record, or one older than BRIDGE_MIN, is refused before anything is sent."""
import os
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def git(repo: Path, *a: str) -> str:
    return subprocess.run(["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@t", *a], capture_output=True, text=True, check=True).stdout.strip()


def push(t: Path, bridge: str | None, minimum: str, src: Path):
    (t / "bin").mkdir()
    for n in ("ssh", "rsync"):   # the Legion is not there: ssh answers the two questions the script asks at start, both of them are logged
        (t / "bin" / n).write_text(f"#!/bin/sh\necho \"{n} $*\" >> '{t}/calls'\ncase \"$*\" in *'echo $HOME'*) echo /h;; *'id -un'*) echo u;; esac\n")
        (t / "bin" / n).chmod(0o755)
    dist = t / "cache" / "dist"
    dist.mkdir(parents=True)
    if bridge: (dist / "BRIDGE").write_text(f"graphlink {bridge}\n")
    env = {**os.environ, "PATH": f"{t / 'bin'}:{os.environ['PATH']}", "LEGION": "x", "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "DEPLOY_CACHE": str(t / "cache"), "BRIDGE_MIN": minimum, "GRAPHLINK_SRC": str(src)}
    return subprocess.run(["sh", str(ROOT / "scripts" / "deploy_legion.sh"), "push"], capture_output=True, text=True, env=env)


def repo(t: Path):
    g = t / "graphlink"; g.mkdir()
    git(g, "init", "-q"); (g / "f").write_text("1"); git(g, "add", "f"); git(g, "commit", "-q", "-m", "old")
    old = git(g, "rev-parse", "HEAD"); (g / "f").write_text("2"); git(g, "commit", "-q", "-am", "fix")
    return g, old, git(g, "rev-parse", "HEAD")


def sent(t: Path) -> bool:
    return "rsync" in ((t / "calls").read_text() if (t / "calls").exists() else "")


def test_a_dist_with_no_bridge_record_is_refused_and_nothing_is_sent():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        r = push(t, None, fix, g)
        assert r.returncode != 0 and "BRIDGE" in r.stderr and not sent(t)


def test_a_bridge_built_before_the_fix_is_refused():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        r = push(t, old, fix, g)
        assert r.returncode != 0 and "older" in r.stderr and not sent(t)


def test_a_bridge_built_from_the_fix_or_later_is_sent():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        r = push(t, fix, fix, g)
        assert r.returncode == 0, r.stderr
        assert sent(t)
