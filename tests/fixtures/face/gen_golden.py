# Writes golden.json: the frames of the console's own renderer (faceparam.py, the Legion's copy, read-only) that the page's c1f face must equal
# cell for cell. Run: FACEDIR=<folder with faceparam.py and characters.json> python3 tests/fixtures/face/gen_golden.py
# A frame is two layers of rows: `g` (the head's cells; an accent cell is a space) and `a` (the accent cells: amber; every other cell is a space).
import json, os, sys
d = os.environ['FACEDIR']; sys.path.insert(0, d); os.environ['FACE_CHARACTERS'] = d + '/characters.json'
import faceparam as F
POSES = {'neutral': (0.55, 0, 0, 0, 0, 0.1, 0), 'happy': (0.8, 0, 0, 0.3, 0, 1.0, 0.3), 'blink': (0, 0, 0, 0, 0, 0.1, 0), 'open': (0.55, 0, 0, 0, 0, 0.1, 0.9),
         'sad': (0.5, 0, 0, 0, 1.0, -0.8, 0), 'surprised': (1, 0, 0, 1.0, 0, 0, 0.9)}
GRIDS = {h: (2 * h, h) for h in sorted({16, 20, 24, 28, 30, 32, 35, 36, 40, 60, 80} | {int(x) for x in os.environ.get('GRID_H', '').split(',') if x})}    # W = 2H (cells are twice as tall as wide: a square box); the page picks one of these (H a multiple of 4), 60 and 80 are the console's 120x60 and 160x80
def layers(rows):
    g = [''.join(' ' if ord(c) >= F.ACC0 else c for c in r) for r in rows]
    a = [''.join(F.RAMP[ord(c) - F.ACC0] if ord(c) >= F.ACC0 else ' ' for c in r) for r in rows]
    return g, a
here = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'golden.json')
out = json.load(open(here))['frames'] if os.path.exists(here) else {}      # a character named on the command line is made again, the others stay
for name in sys.argv[1:] or ['baby']:
    F.set_character(name); out[name] = {}
    for h, (w, hh) in GRIDS.items():      # a frame is named by the box's rows `h`; a character with a SCALE below 1 is drawn on a grid of that share of the box (the console's scaled.py), the grid the page's HeadView.W and .H say
        if F.SCALE != 1.0: w, hh = max(8, int(round(w * F.SCALE))), max(4, int(round(hh * F.SCALE)))
        fr = F.FaceR(w, hh); poses = POSES if h == 28 else {k: POSES[k] for k in (('neutral', 'happy', 'blink', 'open') if h <= 50 else ('neutral', 'happy'))}
        for pn, p in poses.items():
            g, a = layers(fr.render(p)); out[name]['%d:%s' % (h, pn)] = {'g': g, 'a': a}
json.dump({'ramp': F.RAMP, 'poses': POSES, 'frames': out}, open(here, 'w'), separators=(',', ':'))
print('ok', {n: len(f) for n, f in out.items()})
