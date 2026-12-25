"""`scripts/deploy_legion.sh cutover` starts Memo on the Legion from an EMPTY store (docs/memo-on-legion.md, "Cutover"): the Legion and the Mac's seat are faked (ssh, rsync, sleep write down or do nothing; the old seat is a `sleep` process with a pid file)."""
import os
import sqlite3
import subprocess
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def run(t: Path):
    old = t / "old"; (old / "peers").mkdir(parents=True)
    for n in ("admin.token", "door.secret", "peers/legion-4b.remote.token", "peers/legion-4b.cert.pem", "peers/memo-head.token"): (old / n).write_text("secret " + n)
    (old / "packs").mkdir(); (old / "packs" / "x").write_text("a pack")
    c = sqlite3.connect(old / "seat.sqlite"); c.execute("create table c_journal (a)"); c.execute("insert into c_journal values (1)"); c.commit(); c.close()
    seat = t / "seat" / "bin"; seat.mkdir(parents=True)
    prog = seat / "seat-launcher"; prog.write_text("#!/bin/sh\nwhile :; do /bin/sleep 1; done\n"); prog.chmod(0o755)
    p = subprocess.Popen([str(prog)]); threading.Thread(target=p.wait, daemon=True).start();   # reaped as soon as it ends, as a seat of another session would be
    (old / "seat.pid").write_text(str(p.pid))
    (t / "bin").mkdir()
    (t / "bin" / "ssh").write_text(f"#!/bin/sh\necho \"ssh $*\" >> '{t}/calls'\ncase \"$*\" in *'echo $HOME'*) echo /h;; *'id -un'*) echo u;; *'tar -x'*) tar -x -C '{t}/legion' ;; *'tee'*) cat > /dev/null;; esac\n")
    (t / "bin" / "rsync").write_text(f"#!/bin/sh\necho \"rsync $*\" >> '{t}/calls'\n")
    (t / "bin" / "sleep").write_text("#!/bin/sh\nexec /bin/sleep 0.05\n")
    (t / "legion").mkdir()
    for n in ("ssh", "rsync", "sleep"): (t / "bin" / n).chmod(0o755)
    env = {**os.environ, "PATH": f"{t / 'bin'}:{os.environ['PATH']}", "LEGION": "x", "MEMO_PEER_HOST": "h", "MEMO_EMBED_BACKEND": "b", "DEPLOY_CACHE": str(t / "cache"), "OLD_SEAT": str(t / "seat"), "OLD_DATA": str(old)}
    r = subprocess.run(["sh", str(ROOT / "scripts" / "deploy_legion.sh"), "cutover"], capture_output=True, text=True, env=env)
    time.sleep(0.2)
    return r, old, p


def test_the_legion_starts_empty_the_old_seat_stops_and_the_old_store_is_kept_and_backed_up():
    with tempfile.TemporaryDirectory() as t:
        t = Path(t); r, old, p = run(t); assert r.returncode == 0, r.stderr
        try:
            assert p.poll() is not None, "the old seat's process was not stopped"
            sent = {str(f.relative_to(t / "legion")) for f in (t / "legion").rglob("*") if f.is_file()}
            assert sent == {"peers/legion-4b.remote.token", "peers/legion-4b.cert.pem"}, sent   # no store, no packs, no door secret, no admin token, no peer token of the Mac's seat
            assert (old / "seat.sqlite").exists() and (old / "packs" / "x").exists()   # the Mac's store is left as it was
            backups = list((t / "cache").glob("mac-store-*.sqlite"))
            assert len(backups) == 1 and sqlite3.connect(backups[0]).execute("select count(*) from c_journal").fetchone()[0] == 1
            calls = (t / "calls").read_text()
            assert "data.pre-" in calls and "enable --now memo-seat" in calls and "seat.sqlite" not in "".join(l for l in calls.splitlines() if l.startswith("rsync"))
        finally:
            if p.poll() is None: p.kill()
