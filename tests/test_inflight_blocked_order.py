"""An in-flight task blocked by a LATER-listed task (k3 blocked by k4) must be
listed after its blocker in the work band, with the blocker named on it; the
card that is running now (unblocked) is flagged. Pure helpers, under node."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

UI = Path(__file__).resolve().parent.parent / "membrane" / "ui"
NODE = pytest.mark.skipif(not shutil.which("node"), reason="node not installed")


def _js(expr):
    js = 'const D=require(%r); process.stdout.write(JSON.stringify(%s))' % (str(UI / "decisions.js"), expr)
    return json.loads(subprocess.check_output(["node", "-e", js]))


BOARD = {
    "cards": [{"eid": k, "title": k, "description": "", "status": "in_flight"} for k in ("k1", "k2", "k3", "k4")],
    "edges": [{"from": "k4", "to": "k3", "rel": "blocks"}],
}


@NODE
def test_blocked_task_listed_after_its_blocker():
    now = [c["eid"] for c in _js("D.bands(%s).now" % json.dumps(BOARD))]
    assert now.index("k4") < now.index("k3"), now


@NODE
def test_blocked_task_names_its_blocker_and_running_now():
    now = {c["eid"]: c for c in _js("D.bands(%s).now" % json.dumps(BOARD))}
    assert now["k3"].get("blocked_by") == ["k4"], now["k3"]
    assert now["k4"].get("running_now") is True and now["k3"].get("running_now") is not True
