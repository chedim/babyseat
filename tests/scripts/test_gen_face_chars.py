"""The generator of the face's character data (docs/console-face.md 5g, "The character is DATA, one source"): the shipped packs are what the two JSON files make, every record is read back from the text written, a hand edit is found,
and the page's pack has only the characters its cells draw while the seat's has all 32 (and does not import `dom`, so it is not sent to the page).
Run: python3 -m pytest tests/scripts/test_gen_face_chars.py"""
import ast, json, pathlib, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
GEN = ROOT / 'scripts' / 'gen_face_chars.py'
APP = ROOT / 'membrane' / 'apps' / 'barest.c1f'
PAGE, SEAT = APP / 'face_chars.c1f', APP / 'characters.c1f'
FIX = ROOT / 'tests' / 'fixtures' / 'face'
CHARS, BASE = json.loads((FIX / 'characters.json').read_text()), json.loads((FIX / 'base.json').read_text())

def run(*args):
    return subprocess.run([sys.executable, '-I', str(GEN), *args], capture_output=True, text=True)
def literal(path, getter):
    line = [l for l in pathlib.Path(path).read_text().split('\n') if l.startswith(getter + ' getter: ')][0]
    return ast.literal_eval(line[len(getter) + len(' getter: '):])
def made():
    d = pathlib.Path(tempfile.mkdtemp()); page, seat = d / 'face_chars.c1f', d / 'characters.c1f'
    assert run('--page-out', str(page), '--seat-out', str(seat)).returncode == 0
    return page, seat

def test_the_shipped_packs_are_what_the_two_files_make():
    r = run('--check'); assert r.returncode == 0, r.stdout + r.stderr

def test_a_hand_edit_of_either_pack_is_found():
    d = pathlib.Path(tempfile.mkdtemp())
    for name, src in (('--page-out', PAGE), ('--seat-out', SEAT)):
        p = d / src.name; p.write_text(src.read_text().replace("'HEAD_A'", "'HEAD_AA'", 1))
        other = ('--seat-out', str(SEAT)) if name == '--page-out' else ('--page-out', str(PAGE))
        assert run('--check', name, str(p), *other).returncode != 0, src.name + ': a changed pack is not the generated one'

def test_the_seat_has_all_32_records_and_the_vulcan_as_the_files_have_them():
    page, seat = made()
    assert len(CHARS) == 32 and literal(seat, 'FaceData.chars') == CHARS and literal(seat, 'FaceData.base') == BASE
    g, w = literal(seat, 'FaceData.chars')['baby']['GLINT'][0], CHARS['baby']['GLINT'][0]
    assert type(g) is type(w), '0.0 stays a float'

def test_the_page_has_only_the_characters_its_cells_draw():
    page, seat = made(); got = literal(page, 'FaceData.chars')
    assert list(got) == ['baby'] and got['baby'] == CHARS['baby'] and literal(page, 'FaceData.base') == BASE

def test_the_seat_pack_is_not_the_pages():
    t = SEAT.read_text(); assert 'GENERATED' in t and not [l for l in t.split('\n') if l.startswith('IMPORT dom')], 'no IMPORT dom: the seat does not send it to the page'
    p = PAGE.read_text(); assert 'GENERATED' in p and [l for l in p.split('\n') if l.startswith('IMPORT dom')]
    assert 'Boot.started on-setter seed-face-data' in t and 'FaceData.of on-setter seed-characters' in t
