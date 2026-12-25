# Writes golden3d.json: the frames of the console's 3D head (headrender.py + faceparam.py, the Legion's copies, read-only) that the page's turned head must equal cell for cell.
# Run: FACEDIR=<folder with faceparam.py, headrender.py and characters.json> python3 tests/fixtures/face/gen_golden3d.py
# A frame is two layers of rows as in golden.json: `g` (the head's cells; an accent cell is a space) and `a` (the accent cells). Keys: "<rows>:<pose>:<yaw>:<pitch>".
import json, os, sys
d = os.environ['FACEDIR']; sys.path.insert(0, d); os.environ['FACE_CHARACTERS'] = d + '/characters.json'
import faceparam as F, headrender as R
POSES = {'neutral': (0.55, 0, 0, 0, 0, 0.1, 0), 'happy': (0.8, 0, 0, 0.3, 0, 1.0, 0.3), 'open': (0.55, 0, 0, 0, 0, 0.1, 0.9), 'blink': (0, 0, 0, 0, 0, 0.1, 0)}
ANGLES = [(0, 0), (25, 0), (-25, 10), (40, -10), (10, -20), (-35, 20), (3, 0), (0, 4)]
SIZES = [28, 60]
def layers(rows):
    g = [''.join(' ' if ord(c) >= F.ACC0 else c for c in r) for r in rows]
    a = [''.join(F.RAMP[ord(c) - F.ACC0] if ord(c) >= F.ACC0 else ' ' for c in r) for r in rows]
    return g, a
out = {}
for name in sys.argv[1:] or ['baby']:
    F.set_character(name); out[name] = {}
    for h in SIZES:
        fr = F.FaceR(2 * h, h); hd = R.Head3D(fr)
        for pn, p in POSES.items():
            for yaw, pit in ANGLES:
                if h == 60 and pn not in ('neutral', 'open'): continue
                g, a = layers(hd.render(p, float(yaw), float(pit))); out[name]['%d:%s:%d:%d' % (h, pn, yaw, pit)] = {'g': g, 'a': a}
json.dump({'ramp': F.RAMP, 'poses': POSES, 'angles': ANGLES, 'frames': out}, open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'golden3d.json'), 'w'), separators=(',', ':'))
print('ok', {n: len(f) for n, f in out.items()})
