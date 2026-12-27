"""scripts/memo_deploy.sh and scripts/memo_wipe.sh (docs/memo-deploy.md) against a fake target: a local folder, with ssh, sudo, systemctl, ps, curl, journalctl and sleep stubbed on the PATH."""
import os
import sqlite3
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
STUBS = {
    "ssh": 'shift 3; exec sh -c "$*"',
    "sudo": 'shift; exec "$@"',
    "systemctl": 'echo "systemctl $*" >> "$FAKE/calls"\ncase "$1" in cat) echo "Environment=${UNIT_ENV:-PYTHONSAFEPATH=1}";; show) case "$*" in *MainPID*) echo 4242;; *) echo 0;; esac;; is-active) echo active;; esac',
    "ps": 'case "$*" in *etimes*) echo "${AGE:-100000}";; *) echo " 1000 1.5";; esac',
    "curl": 'echo "$*" >> "$FAKE/curl"; echo 401',
    "journalctl": 'echo "${JOURNAL:-started}"',
    "sleep": 'if [ -n "${BUSY:-}" ]; then python3 -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute(\'insert into c_journal(k,body) values (hex(randomblob(4)),1)\'); c.commit()" "$FAKE/data/seat.sqlite"; fi',
}


def fake(t: Path, drift: bool = True) -> dict:
    (t / "bin").mkdir()
    for n, body in STUBS.items():
        (t / "bin" / n).write_text("#!/bin/sh\n" + body + "\n")
        (t / "bin" / n).chmod(0o755)
    memo = t / "memo"
    (memo / "dist").mkdir(parents=True)
    (memo / "data").mkdir()
    exp = subprocess.run(f"git -C {ROOT} archive HEAD membrane/packs membrane/apps | tar -x -C {memo}/dist --strip-components=1", shell=True, check=True)
    c = sqlite3.connect(memo / "data" / "seat.sqlite")
    c.executescript("create table c_field(k text primary key, body text, cls text); create table c_journal(k text primary key, body text); create table c_vectors(eid text, class text, bytes blob); insert into c_field values ('membrane::Chat:main','{}','Chat'),('membrane::Chat:session:s:message:1','{}','Chat'),('membrane::Memory:a','{}','Memory'); insert into c_journal values ('1','1');")
    c.commit(); c.close()
    if drift:
        (memo / "dist" / "packs" / "boot.c1f").write_text("old\n")
        (memo / "dist" / "packs" / "extra_on_target.c1f").write_text("x\n")
    return {**os.environ, "PATH": f"{t / 'bin'}:{os.environ['PATH']}", "FAKE": str(memo), "MEMO_HOST": "h", "MEMO_UNIT": "u", "MEMO_DIR": str(memo), "MEMO_PORT": "1", "MEMO_DOOR_HOST": "192.0.2.7"}


def run(script, env, *a):
    return subprocess.run(["sh", str(ROOT / "scripts" / script), *a], capture_output=True, text=True, env=env)


def deploy(env, *extra, gap="1"):
    return run("memo_deploy.sh", env, "HEAD", "--wait", "5", "--quiet-for", "1", "--min-gap", gap, "--boot-wait", "2", *extra)


def calls(env):
    p = Path(env["FAKE"]) / "calls"
    return p.read_text() if p.exists() else ""


def test_dry_run_lists_the_changes_and_the_target_only_files_and_touches_nothing():
    with tempfile.TemporaryDirectory() as t:
        env = fake(Path(t)); r = deploy(env, "--dry-run")
        assert r.returncode == 0 and "change packs/boot.c1f" in r.stdout and "extra  packs/extra_on_target.c1f" in r.stdout and "1 files differ" in r.stdout
        assert calls(env) == "" and (Path(env["FAKE"]) / "dist" / "packs" / "boot.c1f").read_text() == "old\n"


def test_a_deploy_backs_up_copies_only_what_differs_and_restarts_once():
    with tempfile.TemporaryDirectory() as t:
        env = fake(Path(t)); r = deploy(env)
        m = Path(env["FAKE"])
        assert r.returncode == 0 and "ok" in r.stdout, r.stderr + r.stdout
        assert (m / "dist" / "packs" / "boot.c1f").read_text() != "old\n" and (m / "dist" / "packs" / "extra_on_target.c1f").exists()
        assert len(list(m.glob("dist.pre-*"))) == 1 and len(list((m / "data" / "backups").glob("seat-*.sqlite"))) == 1
        assert calls(env).count("restart u") == 1


def test_a_unit_that_started_less_than_the_minimum_gap_ago_is_refused():
    with tempfile.TemporaryDirectory() as t:
        env = {**fake(Path(t)), "AGE": "30"}; r = deploy(env, gap="5")
        assert r.returncode != 0 and "minimum gap" in r.stderr and "restart" not in calls(env)
        assert (Path(env["FAKE"]) / "dist" / "packs" / "boot.c1f").read_text() == "old\n"


def test_a_unit_without_pythonsafepath_is_refused():
    with tempfile.TemporaryDirectory() as t:
        env = {**fake(Path(t)), "UNIT_ENV": "X=1"}; r = deploy(env)
        assert r.returncode != 0 and "PYTHONSAFEPATH" in r.stderr and "restart" not in calls(env)


def test_a_busy_seat_is_waited_for_then_refused_with_nothing_touched():
    with tempfile.TemporaryDirectory() as t:
        env = {**fake(Path(t)), "BUSY": "1"}
        r = run("memo_deploy.sh", env, "HEAD", "--wait", "0", "--quiet-for", "1", "--min-gap", "1", "--boot-wait", "2")
        assert r.returncode != 0 and "busy" in r.stderr and "restart" not in calls(env) and not list(Path(env["FAKE"]).glob("dist.pre-*"))


def test_a_failed_check_rolls_back_to_the_backup_and_starts_again():
    with tempfile.TemporaryDirectory() as t:
        env = {**fake(Path(t)), "JOURNAL": "Traceback (most recent call last)"}; r = deploy(env)
        m = Path(env["FAKE"])
        assert r.returncode != 0 and "FAILED check journal" in r.stderr
        assert (m / "dist" / "packs" / "boot.c1f").read_text() == "old\n" and list(m.glob("dist.failed-*"))
        assert calls(env).count("restart u") == 1 and "stop u" in calls(env) and "start u" in calls(env)


def test_the_wipe_refuses_without_yes_wipe_and_prints_counts_only():
    with tempfile.TemporaryDirectory() as t:
        env = fake(Path(t))
        for scope in "123":
            r = run("memo_wipe.sh", env, scope, "--boot-wait", "2")
            assert r.returncode != 0 and "--yes-wipe" in r.stderr and "table c_field: 3 rows" in r.stdout
        assert calls(env) == "" and (Path(env["FAKE"]) / "data" / "seat.sqlite").exists()


def test_scopes_two_and_three_are_refused_as_undecided_and_scope_one_removes_the_store_with_one_stop_and_start():
    with tempfile.TemporaryDirectory() as t:
        env = fake(Path(t))
        for scope in "23":
            r = run("memo_wipe.sh", env, scope, "--boot-wait", "2", "--yes-wipe")
            assert r.returncode != 0 and "UNDECIDED" in r.stderr and calls(env) == ""
        r = run("memo_wipe.sh", env, "1", "--boot-wait", "2", "--yes-wipe")
        assert r.returncode == 0 and "no backup" in r.stdout and calls(env).count("stop u") == 1 and calls(env).count("start u") == 1, r.stderr
        c = sqlite3.connect(Path(env["FAKE"]) / "data" / "seat.sqlite")
        assert c.execute("select count(*) from sqlite_master").fetchone()[0] == 0


def test_the_door_is_checked_at_the_address_the_owner_names_never_at_loopback():
    # the seat binds the LAN address (--bind), so 127.0.0.1 never answers on Memo: a deploy rolled back a good boot on it (12-27)
    for what in ("wipe", "deploy"):
        with tempfile.TemporaryDirectory() as t:
            env = fake(Path(t))
            r = run("memo_wipe.sh", env, "1", "--boot-wait", "2", "--yes-wipe") if what == "wipe" else deploy(env)
            assert r.returncode == 0, r.stderr
            urls = (Path(env["FAKE"]) / "curl").read_text()
            assert "http://192.0.2.7:1/" in urls and "127.0.0.1" not in urls, (what, urls)
            env.pop("MEMO_DOOR_HOST")
            r = run("memo_wipe.sh", env, "1", "--boot-wait", "2", "--yes-wipe") if what == "wipe" else deploy(env)
            assert r.returncode != 0 and "MEMO_DOOR_HOST" in r.stderr, (what, r.stderr)
