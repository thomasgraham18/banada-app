"""Fits every hat, pair of glasses, bow and scarf to each buddy's own head: `python3 scripts/fit_worn.py <folder of .glb> [folder of .json]`.

It measures the head in the rigged GLB files (before scripts/pack_buddies.py) and writes where each thing goes, how wide, high and deep it is there and how
far it leans back and looks aside into the file (`fits` on the root), which `ui/src/model.rs` reads. It says what floats, sinks in or hides the eyes.

`<kind>.json`, where measuring isn't enough. All of it may be left out, and an age's own numbers win:
    {"skull": ["head", "mask"], "neck": ["body", "bib"], "eye": ["eye"], "front": ["fringe"],
     "toque": {"lean": 0.3, "up": 0.5, "forward": 0.2, "size": 1.1, "wide": 1, "high": 1, "deep": 1},
     "elder": {"crown": {"size": 0.8}}}
`skull`: the parts a hat rests on, never ears, horns or hair. `neck`: those a scarf or bow rests on. `front`: hair the glasses go over. `lean`: back, in radians. `up` and `forward` are in
the units of a young buddy; `size`, `wide`, `high` and `deep` multiply what was measured. `"off": true` leaves a thing as it was. Needs numpy."""
import glob, json, os, re, struct, sys
import numpy as np

# The ring each thing touches a head with, as scripts/wear_buddies.py makes it: its height, its inside (across, front to back), its middle's depth, how
# far it goes up and down from there and out, and how high the inside of what is above it reaches.
RINGS = {
    'toque': dict(y=-2.4, x=5.2, z=5.0, down=1.15, out=1.5, top=2.6, lean=.24),
    'explorer_cap': dict(y=-2.2, x=5.3, z=5.1, down=.95, out=1.3, top=2.3, lean=.16),
    'visor': dict(y=-1.9, x=5.55, z=5.35, down=1.5, out=.8, lean=.14),
    'chef_hat': dict(y=-1.1, x=4.15, z=4.15, down=.6, out=.6, share=.8, lean=.1),
    'crown': dict(y=.35, x=3.05, z=2.85, down=.45, out=.7, share=.62, lean=.06),
}
STRAPS = {'goggles_strap': dict(y=.1, x=5.65, z=5.4, middle=-4.9, out=.6), 'shades_arms': dict(y=.5, x=5.6, z=5.35, middle=-4.9, out=.5)}
LENSES = {'goggles': dict(apart=2.55, high=2.25, back=.23, y=0), 'shades': dict(apart=2.5, high=1.85, back=.2, y=-.1)}
AGES = ('hatchling', 'fledgling', 'grown', 'elder')
EYES, SKULL, NECK = ('eye', 'big eye'), ('head', 'skull', 'mask'), ('body', 'trunk', 'bib', 'neck', 'chest tuft')


class Buddy:
    def __init__(s, path):
        b = open(path, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; s.path, s.g, s.d = path, json.loads(b[20:20 + n]), b[28 + n:]
        s.nodes = s.g['nodes']; s.up = {c: i for i, x in enumerate(s.nodes) for c in x.get('children', [])}
        s.extras = next(x['extras'] for x in s.nodes if 'size' in x.get('extras', {})); s.hat = s.extras['hat']; s.turn = np.eye(3)

    def face_on(s):
        """From here on everything is measured as its head stands, which may look aside: its eyes say how."""
        l, r = s.at('eye_l'), s.at('eye_r'); u = (l - r) / np.linalg.norm(l - r); y, z = np.arcsin(-u[2]), np.arctan2(u[1], u[0]); c, d = np.cos, np.sin
        s.turn = np.array([[c(z), -d(z), 0], [d(z), c(z), 0], [0, 0, 1]]) @ np.array([[c(y), 0, d(y)], [0, 1, 0], [-d(y), 0, c(y)]]); return y, z

    def read(s, i):
        a = s.g['accessors'][i]; v = s.g['bufferViews'][a['bufferView']]; kind = {5121: 'u1', 5123: '<u2', 5125: '<u4', 5126: '<f4'}[a['componentType']]; many = {'SCALAR': 1, 'VEC3': 3}[a['type']]
        return np.frombuffer(s.d, kind, a['count'] * many, v.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(-1, many)

    def at(s, name):
        """Where a joint is, standing straight. Joints aren't turned then."""
        i = next((i for i, x in enumerate(s.nodes) if x.get('name') == name), None); p = np.zeros(3)
        if i is None: return None
        while i is not None: p += s.nodes[i].get('translation', [0, 0, 0]); i = s.up.get(i)
        return p @ s.turn

    def shape(s, names, by=None):
        """The triangles of these parts, three corners each. `by`: only those round this place, as one with three heads has three skulls."""
        T = []
        for x in s.nodes:
            if 'mesh' in x and re.sub(r'\.\d+$', '', x['name']) in names:
                for p in s.g['meshes'][x['mesh']]['primitives']: T.append(s.read(p['attributes']['POSITION'])[s.read(p['indices']).reshape(-1, 3).astype(int)])
        if by is not None: T = [t for t in T if abs(((t.reshape(-1, 3).min(0) + t.reshape(-1, 3).max(0)) / 2 - by)[0]) < 4 * s.hat]
        return np.concatenate(T).astype(float) @ s.turn if T else np.zeros((0, 3, 3))

    def save(s):
        j = json.dumps(s.g, separators=(',', ':')).encode(); j += b' ' * (-len(j) % 4)
        open(s.path, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(j) + len(s.d)) + struct.pack('<I4s', len(j), b'JSON') + j + struct.pack('<I4s', len(s.d), b'BIN\0') + s.d)


def cut(T, p, lean):
    """Where the plane through `p`, leaning back, cuts the shape: points across and forward in it, from `p`."""
    up, on = np.array([0, np.cos(lean), -np.sin(lean)]), np.array([0, np.sin(lean), np.cos(lean)]); d = (T - p) @ up; ends = []
    for a, b, c in ((0, 1, 2), (1, 2, 0), (2, 0, 1)):      # the corner that is alone on its side, and the two edges to it
        hit = ((d[:, a] > 0) != (d[:, b] > 0)) & ((d[:, a] > 0) != (d[:, c] > 0)); at = lambda q: T[hit, a] + (T[hit, q] - T[hit, a]) * (d[hit, a] / (d[hit, a] - d[hit, q]))[:, None]
        ends.append(np.stack([at(b), at(c)]))
    a, b = np.concatenate(ends, 1) - p; q = np.concatenate([a + (b - a) * t for t in np.linspace(0, 1, 9)]); return np.stack([q[:, 0], q @ on], 1)


def front(T, y, x=.8):
    """How far forward the shape comes at this height, in the middle."""
    q = cut(T, np.array([0, y, 0.]), 0); q = q[np.abs(q[:, 0]) < x]; return q[:, 1].max() if len(q) else None


def ellipse(q):
    """Half across, half front to back, and the middle: of the outline, not of one tuft that sticks out."""
    a = np.quantile(np.abs(q[:, 0]), .985); mid = q[np.abs(q[:, 0]) < a * .35]; f, b = mid[:, 1].max(), mid[:, 1].min(); return a, (f - b) / 2, (f + b) / 2


def spread(q, c, a, d, inner, out):
    """Going round: how far the ring floats off the head, and how far it is sunk in, at the worst eighth of it, in shares of the head."""
    p = np.stack([q[:, 0] / a, (q[:, 1] - c) / d], 1); way, far = np.arctan2(p[:, 0], p[:, 1]), np.hypot(*p.T); r = [far[np.abs((way - w + np.pi) % (2 * np.pi) - np.pi) < .14] for w in np.linspace(-np.pi, np.pi, 24, endpoint=False)]
    r = np.array([v.max() for v in r if len(v)]); return max(0, 1 - np.quantile(r, .12)), max(0, np.quantile(r, .88) - (inner + out) / inner)


def fitted(b, own):
    parts = sorted({re.sub(r'\.\d+$', '', x['name']) for x in b.nodes if 'mesh' in x}); lost = [n for n, there in (('eye_l and eye_r', b.at('eye_l') is not None and b.at('eye_r') is not None), ('skull', len(b.shape(own.get('skull', SKULL))))) if not there]
    if lost: return {}, [f'nothing fitted, no {", ".join(lost)}. "skull" in its .json can name other parts. It has: ' + ', '.join(parts)]
    note, fits, h = [], {}, b.hat; neck = b.shape(own.get('neck', NECK)); aside = b.face_on(); skull = b.shape(own.get('skull', SKULL), by=(b.at('eye_l') + b.at('eye_r')) @ b.turn.T / 2); middle = np.array([(b.at('eye_l') + b.at('eye_r'))[0] / 2, 0, 0]); skull = skull - middle; top = skull[:, :, 1].max()
    eyes = [b.at('eye_l'), b.at('eye_r')]; mine = own.get('eye', EYES); by = (b.at('eye_l') + b.at('eye_r')) @ b.turn.T / 2; E = b.shape(mine, by) - middle; lids = b.shape((*mine, 'lid'), by) - middle; ey, ex = eyes[0][1], abs(eyes[0][0] - eyes[1][0]) / 2
    if len(E): ez, tall, brow = E[:, :, 2].max(), (E[:, :, 1].max() - E[:, :, 1].min()) / 2, lids[:, :, 1].max()
    else: tall = .8 * h; brow = ey + tall; ez = front(skull, ey)       # hidden under hair: only the joints say where they are
    if 'front' in own:      # hair over the eyes: glasses go in front of it
        ez = max(ez, front(b.shape(own['front'], by) - middle, ey, ex) or ez)
    wide = max(ellipse(cut(skull, np.array([0, y, 0.]), 0))[0] for y in np.linspace(brow, top - .3 * h, 8))

    def put(name, place, at, by, lean):
        """`at`: where the thing's own middle goes. Then what the kind's file says."""
        o = own.get(name, {}); by = np.array(by) * o.get('size', 1) * [o.get('wide', 1), o.get('high', 1), o.get('deep', 1)]
        if not o.get('off'): fits[name] = (b.turn @ (np.array(at) + middle + [0, o.get('up', 0) * h, o.get('forward', 0) * h] - b.at(place)), by, (lean, *aside))

    def around(name, r, y, lean, place, T, high=None):
        """The ring laid round the shape at a height (in front), as wide and as deep as it is there."""
        z = front(T, y)
        if z is None: note.append(f'{name}: nothing to rest on at that height'); return None
        p = np.array([0, y, z]); q = cut(T, p, lean); a, d, c = ellipse(q); o = own.get(name, {}); by = [a / r['x'], 0, d / r['z']]; by[1] = high or (by[0] + by[2]) / 2
        up, on = np.array([0, np.cos(lean), -np.sin(lean)]), np.array([0, np.sin(lean), np.cos(lean)])
        if 'top' in r:      # what is above the ring has to clear the head
            need = ((T.reshape(-1, 3) - p) @ up).max() / (r['top'] - r['y']) * 1.03; by[1] = max(by[1], need)
        put(name, place, p + on * c - up * r['y'] * by[1] - on * r.get('middle', 0) * by[2], by, lean)
        loose, sunk = spread(q, c, a, d, 1, r['out'] / r['x'])
        if loose > .16: note.append(f'{name}: floats {loose:.0%} off the head somewhere')
        if sunk > .04: note.append(f'{name}: sinks {sunk:.0%} into the head somewhere')
        return by

    for name, r in RINGS.items():
        lean = own.get(name, {}).get('lean', r['lean']); lowest = brow + .12 * h + r['down'] * h
        y = lowest
        if 'share' in r:    # smaller than the head: as high as it fits
            for y in np.linspace(top - .15 * h, lowest, 60):
                z = front(skull, y)
                if z is None: continue
                q = cut(skull, np.array([0, y, z]), lean)
                if len(q) and ellipse(q)[0] >= wide * r['share']: break
        by = around(name, r, min(y, top - .4 * h), lean, 'at_head', skull)
        if by is None: continue
        if y > top - .4 * h: note.append(f'{name}: the forehead is too low, it covers the eyes')
    for name, r in STRAPS.items(): around(name, r, ey + r['y'] * h, own.get(name, {}).get('lean', 0), 'at_eyes', skull, h)
    for name, r in LENSES.items():
        s = max(ex / r['apart'], tall * 1.12 / r['high']); put(name, 'at_eyes', (0, ey - r['y'] * s, ez - r['back'] * s), [ex / r['apart'], s, s], own.get(name, {}).get('lean', 0))
    # Earmuffs: cups on the sides, a little under the eyes, and the band over the top.
    mid = skull.reshape(-1, 3); low = ey - .7 * h; a, d, c = ellipse(cut(skull, np.array([0, ey, 0.]), 0)); q = cut(skull, np.array([0, low, 0.]), 0)
    side = np.quantile(np.abs(q[np.abs(q[:, 1] - c) < 1.2 * h][:, 0]), .6); up = (mid[np.abs(mid[:, 2] - c) < h][:, 1].max() - low) / 5.95
    put('earmuffs', 'at_head', (0, low + 5.0 * up, c), [side / 5.2, up, (side / 5.2 + up) / 2], own.get('earmuffs', {}).get('lean', 0))
    if len(neck):
        b.turn, middle, aside = np.eye(3), np.zeros(3), (0, 0)
        # A bow lies on the front of the chest and leans as that slopes.
        n = b.at('at_neck'); ys = np.linspace(n[1] - 1.7 * h, n[1] + .7 * h, 9); fz = [front(neck, y) for y in ys]; fz = [(y, v) for y, v in zip(ys, fz) if v is not None]
        if len(fz) > 2:
            slope, z = np.polyfit(*np.array(fz).T, 1); lean = own.get('bow_tie', {}).get('lean', float(np.clip(np.arctan(-slope), -.6, .6))); c, d = np.cos(lean), np.sin(lean); rest = np.array([0, n[1] - .5 * h, slope * (n[1] - .5 * h) + z])
            off = max([v - (slope * y + z) for y, v in fz]); put('bow_tie', 'at_neck', rest - np.array([0, c * -.5 + d * 4.6, d * .5 + c * 4.6]) * h + [0, 0, off], [h] * 3, lean)
        if not any(x.get('extras', {}).get('base') == 'neck' for x in b.nodes):
            for name in ('scarf', 'aurora_scarf'): around(name, dict(y=.1, x=3.6, z=3.2, middle=.1, out=2.2), n[1], own.get(name, {}).get('lean', 0), 'at_neck', neck)
    return fits, note


if __name__ == '__main__':
    folder, sets = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None
    for path in sorted(glob.glob(os.path.join(folder, '*.glb'))):
        kind, _, age = os.path.basename(path)[:-4].partition('-'); age = age if age in AGES else 'hatchling'; f = os.path.join(sets, kind + '.json') if sets else ''; own = json.load(open(f)) if os.path.exists(f) else {}
        own = {**{k: v for k, v in own.items() if k not in AGES}, **{k: {**own.get(k, {}), **v} if isinstance(v, dict) else v for k, v in own.get(age, {}).items()}}
        b = Buddy(path); fits, note = fitted(b, own)
        b.extras['fits'] = ';'.join('%s:%s' % (k, ' '.join('%.4g' % v for v in (*at, *by, *way))) for k, (at, by, way) in fits.items()); b.save()
        print(os.path.basename(path), len(fits), 'things fitted', *('\n   ' + n for n in note))
