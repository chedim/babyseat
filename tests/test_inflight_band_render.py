"""The cockpit's in-flight band lists a card's pack fields through one generic helper."""
import json, shutil, subprocess
from pathlib import Path
import pytest

UI = Path(__file__).resolve().parent.parent / "membrane" / "ui"
pytestmark = pytest.mark.skipif(not shutil.which("node"), reason="node not installed")


def _js(expr):
    js = 'const D=require(%r); process.stdout.write(JSON.stringify(%s))' % (str(UI / "decisions.js"), expr)
    return json.loads(subprocess.check_output(["node", "-e", js]))


def test_pack_rows_are_generic():
    rows = _js('D.packRows({fields:{blocked_by:["a","b"],running_now:true,empty:"",none:null}})')
    assert rows == [["blocked by", "a, b"], ["running now", "true"]]
    assert _js('D.packRows({})') == [] and _js('D.packRows(null)') == []


def test_band_renders_fields():
    src = (UI / "decisions.js").read_text()
    assert "packRows(c)" in src and 'class="m pf"' in src
