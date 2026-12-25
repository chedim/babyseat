"""`scripts/deploy_legion.sh bridge` builds graphlink-bridge ON THE LEGION from the committed files of a graphlink checkout that has the relay fix (docs/memo-on-legion.md): the Legion is faked (ssh and rsync write down what they are asked), the checkout is a throwaway git repo."""
import os
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RSYNC = """#!/usr/bin/env python3
import os, shutil, sys
a = sys.argv[1:]
open("@CALLS@", "a").write("rsync " + " ".join(a) + "\\n")
src, dst = a[-2], a[-1]
if src.startswith("x:"):
    os.makedirs(os.path.dirname(dst), exist_ok=True); open(dst, "w").write("built")
elif dst.startswith("x:"):
    shutil.rmtree("@SENT@", ignore_errors=True); shutil.copytree(src.rstrip("/"), "@SENT@")
"""
WORKSPACE = 'members = ["graphlink-bridge", "graphlink-free"]\n'   # graphlink-free is named by the workspace and is not in the tree: the build must cope


def git(repo: Path, *a: str) -> str:
    return subprocess.run(["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@t", *a], capture_output=True, text=True, check=True).stdout.strip()


def repo(t: Path):
    g = t / "graphlink"; (g / "graphlink-bridge").mkdir(parents=True)
    git(g, "init", "-q")
    (g / "Cargo.toml").write_text("[workspace]\n" + WORKSPACE); (g / "graphlink-bridge" / "Cargo.toml").write_text("[package]\nname='graphlink-bridge'\n")
    git(g, "add", "."); git(g, "commit", "-q", "-m", "old"); old = git(g, "rev-parse", "HEAD")
    (g / "graphlink-bridge" / "lib.rs").write_text("fix"); git(g, "add", "."); git(g, "commit", "-q", "-m", "fix")
    return g, old, git(g, "rev-parse", "HEAD")


def bridge(t: Path, minimum: str, src: Path):
    (t / "bin").mkdir()
    (t / "bin" / "ssh").write_text(f"#!/bin/sh\necho \"ssh $*\" >> '{t}/calls'\ncase \"$*\" in *'echo $HOME'*) echo /h;; *'id -un'*) echo u;; esac\n")
    (t / "bin" / "rsync").write_text(RSYNC.replace("@CALLS@", str(t / "calls")).replace("@SENT@", str(t / "sent")))   # a copy to the Legion is kept in `sent`, a copy from it makes the file
    for n in ("ssh", "rsync"): (t / "bin" / n).chmod(0o755)
    env = {**os.environ, "PATH": f"{t / 'bin'}:{os.environ['PATH']}", "LEGION": "x", "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "DEPLOY_CACHE": str(t / "cache"), "BRIDGE_MIN": minimum, "GRAPHLINK_SRC": str(src)}
    return subprocess.run(["sh", str(ROOT / "scripts" / "deploy_legion.sh"), "bridge"], capture_output=True, text=True, env=env)


def calls(t: Path) -> str:
    return (t / "calls").read_text() if (t / "calls").exists() else ""


def test_the_bridge_is_built_on_the_legion_and_recorded():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        r = bridge(t, fix, g)
        assert r.returncode == 0, r.stderr
        assert "cargo build --release --offline" in calls(t) and "-p graphlink-bridge" in calls(t) and "musl" not in calls(t) and "zig" not in calls(t).lower()
        assert (t / "cache" / "dist" / "BRIDGE").read_text().strip() == f"graphlink {fix}"
        assert (t / "cache" / "dist" / "bin" / "graphlink-bridge").exists()
        assert "-p graphlink-os" in calls(t) and (t / "cache" / "dist" / "bin" / "graphlink-os").exists()


def test_a_checkout_without_the_fix_is_refused_and_nothing_is_built():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        git(g, "checkout", "-q", old)
        r = bridge(t, fix, g)
        assert r.returncode != 0 and "older" in r.stderr and "cargo build" not in calls(t) and not (t / "cache" / "dist" / "BRIDGE").exists()


def test_what_is_sent_to_the_legion_is_the_committed_tree_and_names_only_the_members_it_has():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); g, old, fix = repo(t)
        (g / "graphlink-bridge" / "uncommitted.rs").write_text("not committed")   # a change of the working tree that is not committed must not travel
        r = bridge(t, fix, g)
        assert r.returncode == 0, r.stderr
        sent = t / "sent"
        assert (sent / "graphlink-bridge" / "lib.rs").exists() and not (sent / "graphlink-bridge" / "uncommitted.rs").exists()
        members = (sent / "Cargo.toml").read_text()
        assert '"graphlink-bridge"' in members and "graphlink-free" not in members
