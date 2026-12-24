"""What the 3D buddies can wear: `python3 scripts/wear_buddies.py` writes ui/models/worn.buddy. Needs numpy.

Each thing is built here from simple shapes, in the units of a young buddy's head (about 11.4 wide), x to its left,
y up, z to the front, around the place it goes: `at_head` (0.5 under the top of the skull, whose middle is 5 lower),
`at_eyes` (on the face, between the eyes), `at_neck`, `at_hand_r`. The app scales it with the head."""
import json, os, struct, zlib
import numpy as np
from pack_buddies import OUT, packed_glb

T = np.pi * 2
STEPS = {   # from where on the light scale (0 dark, 1 light) each colour counts
    'red': '0:#b8433f 0.42:#ef6a5b 0.8:#ff9583', 'cream': '0:#c9bfd0 0.42:#fff3e0 0.8:#ffffff', 'amber': '0:#c9703a 0.42:#ffa04d 0.8:#ffc98a',
    'gold': '0:#c9812b 0.42:#ffc23e 0.8:#ffe58f', 'steel': '0:#4a5578 0.42:#7d8cb3 0.8:#b3c1e0', 'dark': '0:#1b2145 0.42:#2b3466 0.8:#46518f',
    'green': '0:#1c7a5c 0.42:#2fb488 0.8:#5ef2c2', 'mint': '0:#24a07d 0.42:#5ef2c2 0.8:#a9ffe2', 'violet': '0:#6a50c0 0.42:#9a7df0 0.8:#c3b0ff',
    'cyan': '0:#2f8fc4 0.42:#6fd9f5 0.8:#b8f6ff', 'tan': '0:#86613f 0.42:#b98b5c 0.8:#dcb686', 'glow': '0:#ffd27a', 'white': '0:#ffffff', 'leather': '0:#5a3b34 0.42:#805244 0.8:#a8735f'}


def surface(f, n, m, closed=True):
    """f(u, v), u and v from 0 to 1, as triangles; `closed`: u comes round again."""
    u, v = np.meshgrid(np.arange(n + 1) / n, np.arange(m + 1) / m, indexing='ij')
    p = np.array(f(u, v), float); e = 1e-3
    du = np.array(f(u + e, v)) - np.array(f(u - e, v)); dv = np.array(f(u, np.clip(v + e, 0, 1))) - np.array(f(u, np.clip(v - e, 0, 1)))
    k = np.cross(du, dv, axis=0); size = np.linalg.norm(k, axis=0); mid = p.reshape(3, -1).mean(1)[:, None, None]
    k = np.where(size > 1e-9, k / np.maximum(size, 1e-9), (p - mid) / np.maximum(np.linalg.norm(p - mid, axis=0), 1e-9))
    i = lambda a, b: a * (m + 1) + b
    faces = [t for a in range(n) for b in range(m) for t in ((i(a, b), i(a + 1, b), i(a + 1, b + 1)), (i(a, b), i(a + 1, b + 1), i(a, b + 1)))]
    p, k, faces = p.reshape(3, -1).T, k.reshape(3, -1).T, np.array(faces)
    a, b, c = (p[faces[:, q]] for q in range(3)); flat = np.linalg.norm(np.cross(b - a, c - a), axis=1) > 1e-9
    return p, k, faces[flat]


def out(s, middle=None):
    """The same with its outside out, seen from `middle` (or each its own)."""
    p, k, f = s; mid = p.mean(0) if middle is None else np.array(middle)
    return (p, -k, f[:, ::-1]) if ((p - mid) * k).sum() < 0 else s


def spin(profile, n=28, sx=1, sz=1, at=(0, 0, 0)):
    """A profile [(radius, height)...] turned around the upright axis."""
    r, h = np.array(profile, float).T; x = np.linspace(0, 1, len(r))
    return out(surface(lambda u, v: (sx * np.interp(v, x, r) * np.sin(T * u) + at[0], np.interp(v, x, h) + at[1], sz * np.interp(v, x, r) * np.cos(T * u) + at[2]), n, 4 * (len(r) - 1)))


def orb(at, r, n=16):
    r = np.broadcast_to(r, 3)
    return out(surface(lambda u, v: (at[0] + r[0] * np.sin(np.pi * v) * np.sin(T * u), at[1] + r[1] * np.cos(np.pi * v), at[2] + r[2] * np.sin(np.pi * v) * np.cos(T * u)), n, n // 2))


def tube(line, r, n=36, m=8, round_=False):
    """A pipe along line(t), t from 0 to 1. `r` a number, or (across, up) for a flat band."""
    rx, ry = np.broadcast_to(r, 2)
    def f(u, v):
        e = 1e-3; p = np.array(line(u)); d = np.array(line(u + e)) - np.array(line(u - e)); d = d / np.linalg.norm(d, axis=0)
        up = np.zeros_like(d); up[1] = 1; up[2] = np.where(np.abs(d[1]) > .95, 1, 0); up[1] = np.where(np.abs(d[1]) > .95, 0, 1)
        a = np.cross(d, up, axis=0); a = a / np.linalg.norm(a, axis=0); b = np.cross(a, d, axis=0)
        return p + a * rx * np.cos(T * v) + b * ry * np.sin(T * v)
    p, k, q = surface(f, n, m); mid = np.array(line(np.repeat(np.arange(n + 1) / n, m + 1))).T
    s = (p, k, q) if ((p - mid) * k).sum() > 0 else (p, -k, q)
    a, b, c = (s[0][s[2][:, i]] for i in range(3))
    if (np.cross(b - a, c - a) * s[1][s[2][:, 0]]).sum() < 0: s = (s[0], s[1], s[2][:, ::-1])
    if round_: return joined(s, orb(line(np.array(0.)), max(rx, ry), 10), orb(line(np.array(1.)), max(rx, ry), 10))
    return s


def slab(outline, thick, place=lambda p: p):
    """A flat piece (points around its middle, in x and y) `thick` deep, put where `place` says."""
    o = np.array(outline, float); n = len(o); mid = o.mean(0); P, K, F = [], [], []
    for z, s in ((thick / 2, 1), (-thick / 2, -1)):
        i = len(P); P += [[*mid, z]] + [[*q, z] for q in o]; K += [[0, 0, s]] * (n + 1)
        for a in range(n): b = (a + 1) % n; F.append((i, i + 1 + a, i + 1 + b)[::s])
    turn = sum(o[a][0] * o[(a + 1) % n][1] - o[(a + 1) % n][0] * o[a][1] for a in range(n))
    if turn < 0: F = [f[::-1] for f in F]
    for a in range(n):
        p, q = o[a], o[(a + 1) % n]; d = q - p; k = np.array([d[1], -d[0], 0]) * (1 if turn > 0 else -1); k = k / np.linalg.norm(k); i = len(P)
        P += [[*p, thick / 2], [*p, -thick / 2], [*q, -thick / 2], [*q, thick / 2]]; K += [k] * 4
        F += [(i, i + 1, i + 2), (i, i + 2, i + 3)] if turn > 0 else [(i, i + 2, i + 1), (i, i + 3, i + 2)]
    P, K = np.array(P, float), np.array(K, float); e = place(P)
    k = place(P + K * 1e-3) - e; return e, k / np.linalg.norm(k, axis=1)[:, None], np.array(F)


def joined(*all_):
    P, K, F, i = [], [], [], 0
    for p, k, f in all_: P.append(p); K.append(k); F.append(f + i); i += len(p)
    return np.concatenate(P), np.concatenate(K), np.concatenate(F)


def turned(s, x=0, y=0, z=0, about=(0, 0, 0)):
    c, d = np.cos, np.sin
    m = np.array([[c(z), -d(z), 0], [d(z), c(z), 0], [0, 0, 1]]) @ np.array([[c(y), 0, d(y)], [0, 1, 0], [-d(y), 0, c(y)]]) @ np.array([[1, 0, 0], [0, c(x), -d(x)], [0, d(x), c(x)]])
    a = np.array(about); return (s[0] - a) @ m.T + a, s[1] @ m.T, s[2]


ring = lambda r, y=0, z=0, depth=None: (lambda t: (r * np.sin(T * t), y + 0 * t, z + (depth or r) * np.cos(T * t)))
SKULL = (0, -5, 0)


def star(r, inner=.45, n=5): return [((r if i % 2 == 0 else r * inner) * np.sin(np.pi * i / n), (r if i % 2 == 0 else r * inner) * np.cos(np.pi * i / n)) for i in range(2 * n)]


def crown():
    points = 7
    top = lambda u: 2.0 + 1.5 * np.abs(((u * points) % 1) * 2 - 1)
    wall = surface(lambda u, v: ((3.3 + .5 * v) * np.sin(T * u), .2 + top(u) * v, (3.1 + .5 * v) * np.cos(T * u)), points * 6, 4)
    back = surface(lambda u, v: ((3.0 + .5 * v) * np.sin(-T * u), .2 + top(-u) * v, (2.8 + .5 * v) * np.cos(-T * u)), points * 6, 4)
    wall = wall if (wall[0] * wall[1])[:, [0, 2]].sum() > 0 else (wall[0], -wall[1], wall[2][:, ::-1])
    back = back if (back[0] * back[1])[:, [0, 2]].sum() < 0 else (back[0], -back[1], back[2][:, ::-1])
    tips = [orb((3.9 * np.sin(T * i / points), 3.9, 3.7 * np.cos(T * i / points)), .5, 10) for i in range(points)]
    gem = orb((0, 1.2, 3.55), (.6, .75, .35), 10)
    return [('gold', joined(wall, back, tube(ring(3.4, .35, 0, 3.2), (.35, .55), 40)), .22), ('cream', joined(*tips), .16), ('red', gem, .14)]


def scarf(a, b, stripes=()):
    loop = tube(ring(4.7, .1, .1, 4.3), (1.25, 1.35), 40, 10)
    fall = lambda t: (2.0 + 1.0 * t, -.4 - 5.0 * t, 4.6 + 1.3 * np.sin(np.pi * t * .6))
    out_ = [(a, loop, .24), (a, tube(fall, (1.35, .5), 16, 10, False), .2)]
    ends = [tube(lambda t, i=i: (3.0 + i * .75 + .2 * i * t, -5.3 - 1.0 * t, 5.75 + 0 * t), .28, 4, 6, True) for i in (-1, 0, 1)]
    out_.append((b, joined(*ends, *[tube(lambda t, c=c: (fall(c)[0] - 1.42 + 2.84 * t, fall(c)[1] + 0 * t, fall(c)[2] + .1 + 0 * t), (.62, .45), 6, 8) for c in stripes]), .12))
    return out_


def goggles(lens):
    """What is on the eyes, and what goes round the head: each fits a head by itself."""
    cups = joined(*[turned(tube(lambda t, s=s: (s * 2.55 + 2.25 * np.sin(T * t), 2.25 * np.cos(T * t), .75 + 0 * t), .52, 28, 8), y=s * .22, about=(0, 0, .7)) for s in (-1, 1)])
    strap = tube(lambda t: (5.95 * np.sin(T * (.12 + .76 * t)), .1 + 0 * t, -4.9 + 5.7 * np.cos(T * (.12 + .76 * t))), (.3, .85), 36)
    if not lens: return [('amber', cups, .2)], [('leather', strap, .18)]
    out_ = [('dark', joined(*[turned(orb((s * 2.5, -.1, .75), (2.35, 1.85, .55), 20), y=s * .24, about=(0, 0, .7)) for s in (-1, 1)], tube(lambda t: (-.8 + 1.6 * t, .55 + 0 * t, 1.05 + 0 * t), .3, 6)), .2),
            ('cyan', joined(*[turned(tube(lambda t, s=s: (s * 2.5 - 1.1 + 1.0 * t, .1 + .75 * t, 1.33 + 0 * t), (.12, .22), 5, 6, True), y=s * .24, about=(0, 0, .7)) for s in (-1, 1)]), 0)]
    arm = lambda s: tube(lambda t: (s * 5.85 * np.sin(T * (.13 + .2 * t)), .5 + 0 * t, -4.9 + 5.6 * np.cos(T * (.13 + .2 * t))), .28, 12)
    return out_, [('dark', arm(1), .12), ('dark', arm(-1), .12)]


def dome(wide, low, high, deep=None):
    """A cap over the skull, open below: from `low` up to `high`."""
    a = np.linspace(0, np.pi / 2, 9); return spin([(wide * np.cos(q), low + (high - low) * np.sin(q)) for q in a], 32, 1, (deep or wide) / wide)


def bow():
    side = lambda s: [(0, .55), (s * 1.6, 1.35), (s * 2.9, 1.5), (s * 3.05, 0), (s * 2.9, -1.5), (s * 1.6, -1.35), (0, -.55)]
    at = lambda p: p + np.array([0, -.5, 5.0])
    return [('red', joined(slab(side(1), .9, at), slab(side(-1), .9, at)), .22), ('gold', orb((0, -.5, 5.1), (.75, .8, .75), 12), .16)]


def lantern():
    at = np.array([-1.6, 0, 1.6]); post = [tube(lambda t, x=x, z=z: (at[0] + x + 0 * t, -2.3 + 3.0 * t, at[2] + z + 0 * t), .16, 3, 6) for x in (-1, 1) for z in (-1, 1)]
    lid = spin([(1.75, .6), (1.6, .95), (.6, 1.6), (.01, 1.7)], 20, at=at); foot = spin([(.01, -2.9), (1.7, -2.9), (1.7, -2.3), (.01, -2.3)], 20, at=at)
    grip = tube(lambda t: (at[0] + 1.3 * np.cos(np.pi * t), 1.5 + 1.5 * np.sin(np.pi * t), at[2] + 0 * t), .18, 16, 6)
    return [('amber', joined(lid, foot, *post), .2), ('steel', grip, .12), ('glow', orb(at + [0, -.8, 0], (1.15, 1.45, 1.15), 14), .1), ('white', orb(at + [0, -1.0, .75], (.45, .7, .45), 8), 0)]


THINGS = {
    'toque': [('red', dome(6.1, -2.6, 2.6, 5.9), .25), ('cream', joined(tube(ring(5.95, -2.4, 0, 5.75), (.75, 1.15), 40, 10), orb((0, 3.4, 0), 1.7)), .22)],
    'chef_hat': [('cream', joined(spin([(4.3, -1.6), (4.2, 1.9)], 32), orb((0, 3.6, 0), (5.2, 2.3, 5.0), 28), *[orb((3.3 * np.sin(T * i / 7), 4.0, 3.2 * np.cos(T * i / 7)), (2.5, 2.2, 2.5), 14) for i in range(7)]), .24), ('cyan', tube(ring(4.4, -1.1), (.3, .6), 40), .12)],
    'explorer_cap': [('tan', joined(dome(6.0, -2.4, 2.3, 5.8), turned(orb((0, -2.3, 5.6), (4.2, .45, 2.6), 24), x=.18, about=(0, -2.3, 5))), .24),
                     ('cream', joined(tube(ring(5.95, -2.2, 0, 5.75), (.6, .7), 40), *[orb((s * 5.75, -4.6, -.4), (.95, 2.5, 1.7)) for s in (-1, 1)]), .2),
                     ('steel', tube(lambda t: (1.6 + 0 * t, 1.6 + 4.4 * t, 0 * t), .18, 4, 6, True), .1), ('red', slab([(1.7, 6.0), (4.9, 5.0), (1.7, 3.9)], .3), .16)],
    'visor': [('dark', tube(ring(5.95, -1.9, 0, 5.75), (.4, .85), 40), .2), ('green', turned(orb((0, -2.0, 5.4), (5.0, .45, 3.6), 28), x=.3, about=(0, -2, 4)), .22)],
    'goggles': goggles(False)[0], 'goggles_strap': goggles(False)[1], 'shades': goggles(True)[0], 'shades_arms': goggles(True)[1], 'scarf': scarf('amber', 'cream', (.55, .8)), 'aurora_scarf': scarf('violet', 'mint', (.35, .58, .8)), 'bow_tie': bow(), 'lantern': lantern(),
    'earmuffs': [('steel', tube(lambda t: (6.1 * np.cos(np.pi * t), -4.6 + 5.9 * np.sin(np.pi * t), 0 * t), (.35, .35), 32), .18), ('violet', joined(*[orb((s * 5.95, -5.0, 0), (1.35, 2.3, 2.3), 20) for s in (-1, 1)]), .24)],
    'crown': crown(),
    'night_crown': crown() + [('white', slab([(x, y + 6.3) for x, y in star(1.9)], .7), .2), ('gold', tube(lambda t: (0 * t, .4 + 4.4 * t, 0 * t - .1), .2, 4, 6), .1)],
}


def glb(parts):
    """Written plainly; `packed_glb` makes it small."""
    body, views, acc, mats, meshes, nodes = bytearray(), [], [], [], [], []
    def put(a, kind, dtype, code, ends=False):
        raw = a.astype(dtype).tobytes(); views.append({'buffer': 0, 'byteOffset': len(body), 'byteLength': len(raw)}); body.extend(raw + bytes(-len(raw) % 4))
        q = {'bufferView': len(views) - 1, 'componentType': code, 'count': a.size if kind == 'SCALAR' else len(a), 'type': kind}
        if ends: q['min'], q['max'] = a.min(0).tolist(), a.max(0).tolist()
        acc.append(q); return len(acc) - 1
    for color, (p, k, f), line in parts:
        mats.append({'extras': {'ramp': STEPS[color], 'slot': 'own'}})
        meshes.append({'primitives': [{'attributes': {'POSITION': put(p, 'VEC3', '<f4', 5126, True), 'NORMAL': put(k, 'VEC3', '<f4', 5126)}, 'indices': put(f.reshape(-1), 'SCALAR', '<u2', 5123), 'material': len(mats) - 1}]})
        nodes.append({'name': color, 'mesh': len(meshes) - 1, 'extras': {'line': line, 'border': 1}})
    g = {'asset': {'version': '2.0'}, 'scene': 0, 'scenes': [{'nodes': list(range(len(nodes)))}], 'nodes': nodes, 'meshes': meshes, 'materials': mats, 'accessors': acc, 'bufferViews': views, 'buffers': [{'byteLength': len(body)}]}
    return g, bytes(body)


if __name__ == '__main__':
    table, all_ = {}, b''
    for name, parts in THINGS.items():
        big = packed_glb(*glb(parts)); small = zlib.compress(big, 9); table[name] = [len(all_), len(small), len(big)]; all_ += small
        print(name, sum(len(p[1][2]) for p in parts), 'triangles')
    head = json.dumps(table, separators=(',', ':')).encode()
    open(os.path.join(OUT, 'worn.buddy'), 'wb').write(struct.pack('<I', len(head)) + head + all_); print(round((len(all_)) / 1e3), 'KB')
