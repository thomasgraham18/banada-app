"""What the 3D buddies can wear: `python3 scripts/wear_buddies.py` writes ui/models/worn.buddy. Needs numpy and scipy.

Each thing is built here from simple shapes, in the units of a young buddy's head (about 11.4 wide), x to its left,
y up, z to the front, around the place it goes: `at_head` (0.5 under the top of the skull, whose middle is 5 lower),
`at_eyes` (on the face, between the eyes), `at_neck`, `at_hand_r`. The app scales it with the head."""
import json, os, struct, zlib
import numpy as np
from scipy.spatial import cKDTree
from pack_buddies import OUT, packed_glb

T = np.pi * 2
# Four colours, dark to light, as the drawn buddies are painted (`ui/src/drawn.rs`).
COLORS = {
    'red': ('#7a1f3c', '#c2333f', '#e9564c', '#ff8a70'), 'lens': ('#0e0c26', '#151236', '#201c50', '#3d3878'), 'cream': ('#a98cae', '#e2cbc0', '#fbeedb', '#fffdf4'),
    'amber': ('#a8462f', '#e27732', '#ffa04d', '#ffca86'), 'gold': ('#9c4f2c', '#de8f33', '#ffbd49', '#ffe597'),
    'steel': ('#3b3f70', '#666fa6', '#98a3d0', '#cdd6f6'), 'dark': ('#171436', '#262258', '#3b3a80', '#6a68b8'),
    'green': ('#155a5c', '#1f9276', '#3cc492', '#8ef0c4'), 'mint': ('#1f7f78', '#37b898', '#6ee6bc', '#c4fbe2'),
    'violet': ('#4a3690', '#6e55c0', '#9a7df0', '#c9b6ff'), 'cyan': ('#2b6c9e', '#44a8d4', '#77dcf2', '#c4f6ff'),
    'tan': ('#6b4038', '#a06c48', '#cc9a66', '#edc794'), 'leather': ('#44243a', '#6c3f3d', '#945c49', '#bd8562'),
}
FLAT = {'glow': '#ffd27a', 'white': '#fffaf2'}   # light and glints: no shading
# What a colour is made of: how much it shines, and whether threads show in it.
MADE = {'lens': (1.0, 0), 'gold': (.85, 0), 'steel': (.6, 0), 'dark': (.5, 0), 'leather': (.3, 0), 'red': (.1, 1), 'cream': (.08, 1), 'amber': (.1, 1),
        'green': (.15, 1), 'mint': (.1, 1), 'violet': (.1, 1), 'cyan': (.15, 1), 'tan': (.08, 1)}
INK = '#15123a'


def material(color):
    if color in FLAT:
        return {'extras': {'ramp': '0:' + FLAT[color], 'slot': 'own'}}
    a, b, c, d = COLORS[color]
    gloss, cloth = MADE[color]
    # soft gloss tight spread rim bounce grade brush cloth often much
    drawn = f'0.08 {gloss} 0.93 0.049 0.7 0.35 0.55 0.13 {cloth} 0 0'
    return {'extras': {'ramp': f'0:{a} 0.40:{b} 0.60:{c} 0.84:{d}', 'drawn': drawn, 'slot': 'own'}}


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


def fluff(at, r, bumps=.12, many=5, n=24, m=14):
    """A soft ball of fleece or wool: an orb with little swells all over."""
    r = np.broadcast_to(r, 3)
    def f(u, v):
        a, b = T * u, np.pi * v
        w = 1 + bumps * np.sin(many * a + 1.3 * np.sin(3 * b)) * np.sin(many * b + .6 * np.sin(2 * a)) * np.sin(b) ** .5
        return (at[0] + r[0] * w * np.sin(b) * np.sin(a), at[1] + r[1] * w * np.cos(b), at[2] + r[2] * w * np.sin(b) * np.cos(a))
    return out(surface(f, n, m))


def band(wide, deep, y, thick, tall, ribs=0, swell=.0, n=72, m=10):
    """A round band about the upright axis, with a rib every so often."""
    def f(u, v):
        a, b = T * u, T * v
        w = 1 + swell * np.abs(np.sin(np.pi * ribs * u)) if ribs else 1 + 0 * u
        out_ = thick * w * np.cos(b)
        return ((wide + out_) * np.sin(a), y + tall * np.sin(b), (deep + out_) * np.cos(a))
    s = surface(f, n, m)
    mid = np.array([wide * np.sin(np.repeat(np.arange(n + 1) / n, m + 1) * T), np.full((n + 1) * (m + 1), y), deep * np.cos(np.repeat(np.arange(n + 1) / n, m + 1) * T)]).T
    p, k, q = s
    if ((p - mid) * k).sum() < 0: k = -k
    a_, b_, c_ = (p[q[:, i]] for i in range(3))
    if (np.cross(b_ - a_, c_ - a_) * k[q[:, 0]]).sum() < 0: q = q[:, ::-1]
    return p, k, q


def ribbed_dome(wide, low, high, deep, ribs, swell, n=72, m=14):
    """A knitted cap: ribs run from the rim to the crown."""
    def f(u, v):
        a, q = T * u, v * np.pi / 2
        w = 1 + swell * (np.abs(np.sin(np.pi * ribs * u)) - .5) * np.cos(q) ** .6
        return (wide * w * np.cos(q) * np.sin(a), low + (high - low) * np.sin(q), deep * w * np.cos(q) * np.cos(a))
    return out(surface(f, n, m), (0, low, 0))


def crown():
    points = 7
    top = lambda u: 1.9 + 1.7 * np.abs(((u * points) % 1) * 2 - 1) ** 1.7
    wall = surface(lambda u, v: ((3.3 + .5 * v) * np.sin(T * u), .2 + top(u) * v, (3.1 + .5 * v) * np.cos(T * u)), points * 10, 5)
    back = surface(lambda u, v: ((3.0 + .5 * v) * np.sin(-T * u), .2 + top(-u) * v, (2.8 + .5 * v) * np.cos(-T * u)), points * 10, 5)
    wall = wall if (wall[0] * wall[1])[:, [0, 2]].sum() > 0 else (wall[0], -wall[1], wall[2][:, ::-1])
    back = back if (back[0] * back[1])[:, [0, 2]].sum() < 0 else (back[0], -back[1], back[2][:, ::-1])
    lip = tube(lambda u: ((3.8) * np.sin(T * u), .2 + top(u), (3.6) * np.cos(T * u)), .2, points * 10, 6)
    tips = joined(*[orb((3.85 * np.sin(T * i / points), 4.0, 3.65 * np.cos(T * i / points)), .52, 10) for i in range(points)])
    gems = lambda which: joined(*[orb((3.55 * np.sin(T * i / points), 1.2, 3.35 * np.cos(T * i / points)), (.55, .7, .4) if i == 0 else (.42, .5, .42), 10) for i in which])
    return [('gold', joined(wall, back, lip, band(3.45, 3.25, .4, .35, .55), band(3.55, 3.35, 2.0, .12, .14)), .22), ('cream', tips, .16),
            ('red', gems([0]), .14), ('cyan', gems([2, 5]), .12), ('glow', orb((-.18, 1.45, 3.95), (.14, .18, .08), 6), 0)]


def scarf(a, b, stripes=(), long=1.0):
    """`long`: how much of the hanging end it has."""
    loop = band(4.7, 4.3, .1, 1.2, 1.35, ribs=38, swell=.16, n=152)
    whole = lambda t: (2.0 + 1.0 * t, -.4 - 5.0 * t, 4.6 + 1.3 * np.sin(np.pi * t * .6))
    fall = lambda t: whole(t * long); dx, dy, dz = np.subtract(fall(1), whole(1))
    knot = fluff((2.0, -.55, 4.95), (1.6, 1.35, 1.2), .05, 4, 20, 12)
    hang = tube(fall, (1.4, .5), 20, 14, False)
    end = orb((3.0 + dx, -5.4 + dy, 5.7 + dz), (1.4, .34, .5), 12)
    out_ = [(a, loop, .24), (a, joined(hang, end), .2), (a, knot, .2)]
    ends = [tube(lambda t, i=i: (3.0 + dx + i * .52 + .16 * i * t, -5.4 + dy - 1.25 * t, 5.72 + dz + 0 * t), .2 , 4, 6, True) for i in (-2, -1, 0, 1, 2)]
    out_.append((b, joined(*ends, *[tube(lambda t, c=c: (fall(c)[0] - 1.45 + 2.9 * t, fall(c)[1] + 0 * t, fall(c)[2] + .12 + .42 * np.sin(np.pi * t)), (.3, .45), 10, 8) for c in stripes]), .1))
    return out_


def goggles(lens):
    cups = joined(*[turned(tube(lambda t, s=s: (s * 2.55 + 2.25 * np.sin(T * t), 2.25 * np.cos(T * t), .75 + 0 * t), .52, 32, 10), y=s * .22, about=(0, 0, .7)) for s in (-1, 1)])
    strap = tube(lambda t: (5.95 * np.sin(T * (.12 + .76 * t)), .1 + 0 * t, -4.9 + 5.7 * np.cos(T * (.12 + .76 * t))), (.3, .85), 36)
    rivets = joined(*[turned(orb((s * 2.55 + 2.25 * np.sin(q), 2.25 * np.cos(q), 1.3), .22, 8), y=s * .22, about=(0, 0, .7)) for s in (-1, 1) for q in (.8, 2.35, 3.93, 5.5)])
    out_ = [('gold', cups, .2), ('leather', strap, .18), ('cream', rivets, .08)]
    if lens:
        glint = lambda x, y, rx, ry: joined(*[turned(orb((s * 2.5 + x, y, 1.32), (rx, ry, .12), 8), y=s * .24, about=(0, 0, .7)) for s in (-1, 1)])
        side = lambda k: tube(lambda t: (k * 5.85 * np.sin(T * (.13 + .2 * t)), .5 + 0 * t, -4.9 + 5.6 * np.cos(T * (.13 + .2 * t))), .28, 12)
        out_ = [('lens', joined(*[turned(orb((s * 2.5, -.1, .75), (2.35, 1.85, .6), 24), y=s * .24, about=(0, 0, .7)) for s in (-1, 1)], tube(lambda t: (-.8 + 1.6 * t, .55 + 0 * t, 1.05 + 0 * t), .3, 6)), .2),
                ('violet', joined(*[turned(tube(lambda t, s=s: (s * 2.5 + 2.3 * np.sin(T * t), -.1 + 1.82 * np.cos(T * t), .95 + 0 * t), .24, 32, 6), y=s * .24, about=(0, 0, .7)) for s in (-1, 1)]), .12),
                ('white', joined(glint(-.75, .55, .55, .32), glint(.05, .95, .2, .16)), 0), ('dark', side(1), .12), ('dark', side(-1), .12)]
    return out_


def dome(wide, low, high, deep=None):
    """A cap over the skull, open below: from `low` up to `high`."""
    a = np.linspace(0, np.pi / 2, 9); return spin([(wide * np.cos(q), low + (high - low) * np.sin(q)) for q in a], 40, 1, (deep or wide) / wide)


def bow():
    def wing(s):
        # Pinched at the knot, full and folded at the far side.
        def f(u, v):
            x = s * (.2 + 2.95 * np.sin(np.pi * u / 2) ** 1.0)
            high = .5 + 1.15 * np.sin(np.pi * np.clip(u * .62, 0, 1)) - .25 * u ** 6
            end = np.clip((1 - u) * 7, 0, 1) ** .5
            a = T * v
            fold = 1 - .42 * np.exp(-(np.sin(a) / .35) ** 2) * (np.cos(a) > 0) * np.clip(np.sin(np.pi * u), 0, 1) ** .5
            return (x, -.5 + high * np.sin(a) * (.25 + .75 * end), 5.0 + .62 * np.cos(a) * fold * (.2 + .8 * end))
        return out(surface(f, 18, 28))
    return [('red', wing(1), .22), ('red', wing(-1), .22), ('gold', fluff((0, -.5, 5.25), (.78, .9, .8), 0, 3, 16, 10), .16)]


def lantern():
    at = np.array([-1.6, 0, 1.6]); post = [tube(lambda t, x=x, z=z: (at[0] + x + 0 * t, -2.3 + 3.0 * t, at[2] + z + 0 * t), .2, 3, 8) for x in (-1, 1) for z in (-1, 1)]
    lid = spin([(1.85, .55), (1.75, .85), (1.45, 1.05), (.6, 1.6), (.01, 1.72)], 24, at=at); foot = spin([(.01, -2.95), (1.6, -2.95), (1.85, -2.7), (1.7, -2.3), (.01, -2.3)], 24, at=at)
    grip = tube(lambda t: (at[0] + 1.3 * np.cos(np.pi * t), 1.5 + 1.5 * np.sin(np.pi * t), at[2] + 0 * t), .2, 16, 8)
    snow = joined(fluff(at + [0, 1.55, 0], (1.05, .48, 1.05), .06, 3, 18, 10), orb(at + [.9, 1.15, .55], (.42, .3, .42), 8), orb(at + [-.95, 1.1, -.2], (.36, .28, .36), 8))
    return [('gold', joined(lid, foot, *post), .2), ('steel', grip, .12), ('cream', snow, .1), ('glow', orb(at + [0, -.8, 0], (1.15, 1.45, 1.15), 14), .1), ('white', orb(at + [0, -1.0, .75], (.45, .7, .45), 8), 0)]


def toque():
    pom = joined(fluff((0, 3.55, 0), 1.75, .13, 6), *[orb((1.45 * np.sin(a) * np.sin(b), 3.55 + 1.45 * np.cos(b), 1.45 * np.sin(b) * np.cos(a)), .48, 8) for a, b in ((0, .7), (1.3, 1.3), (2.5, .6), (3.6, 1.5), (4.7, .9), (5.6, 1.7), (.7, 1.9))])
    return [('red', ribbed_dome(6.1, -2.6, 2.6, 5.9, 18, .06, 90, 10), .25), ('cream', band(5.95, 5.75, -2.3, .75, 1.15, ribs=32, swell=.22, n=128, m=8), .22),
            ('cream', band(5.5, 5.32, -.35, .2, .34, ribs=24, swell=.5, n=72, m=6), .08), ('cream', pom, .2)]


def chef_hat():
    def pleats(u, v):
        w = 1 + .05 * np.abs(np.sin(np.pi * 16 * u)) * np.sin(np.pi * np.clip(v, .05, .95)) ** .4
        r = (4.25 + .0 * v) * w
        return (r * np.sin(T * u), -1.6 + 3.8 * v, r * np.cos(T * u))
    puffs = [fluff((3.2 * np.sin(T * i / 6 + .5), 4.0, 3.1 * np.cos(T * i / 6 + .5)), (2.55, 2.3, 2.55), .025, 3, 22, 14) for i in range(6)]
    return [('cream', out(surface(pleats, 96, 6)), .24), ('cream', joined(fluff((0, 4.0, 0), (4.4, 2.6, 4.2), .02, 3, 32, 16), *puffs), .2),
            ('cyan', band(4.4, 4.4, -1.15, .3, .62), .12)]


def explorer_cap():
    brim = turned(orb((0, -2.3, 5.6), (4.2, .5, 2.6), 28), x=.18, about=(0, -2.3, 5))
    seams = joined(*[tube(lambda t, a=a: (6.05 * np.cos(t * np.pi / 2) * np.sin(a), -2.4 + 4.75 * np.sin(t * np.pi / 2), 5.85 * np.cos(t * np.pi / 2) * np.cos(a)), .13, 14, 6) for a in (-.75, .75, 2.4, -2.4)])
    flaps = [fluff((s * 5.75, -4.6, -.4), (1.0, 2.55, 1.75), .09, 5, 24, 16) for s in (-1, 1)]
    return [('tan', joined(dome(6.0, -2.4, 2.3, 5.8), brim), .24), ('leather', joined(seams, orb((0, 2.4, 0), (.75, .4, .75), 10)), .08),
            ('cream', joined(band(5.95, 5.75, -2.2, .6, .72, ribs=30, swell=.3, n=100, m=8), *flaps), .2),
            ('steel', tube(lambda t: (1.6 + 0 * t, 1.6 + 4.4 * t, 0 * t), .2, 4, 6, True), .1), ('red', slab([(1.7, 6.0), (3.3, 5.75), (4.9, 4.95), (3.1, 4.55), (1.7, 3.9)], .32), .16)]


def visor():
    peak = turned(orb((0, -2.0, 5.4), (5.0, .48, 3.6), 32), x=.3, about=(0, -2, 4))
    stitch = turned(joined(*[orb((4.35 * np.sin(a), -1.56, 5.4 + 3.05 * np.cos(a)), (.2, .09, .13), 6) for a in np.linspace(-1.45, 1.45, 17)]), x=.3, about=(0, -2, 4))
    return [('dark', band(5.95, 5.75, -1.9, .4, .85), .2), ('green', peak, .22), ('mint', stitch, 0), ('gold', orb((0, -1.85, 6.15), (.6, .6, .35), 10), .1)]


def earmuffs():
    cups = [fluff((s * 6.0, -5.0, 0), (1.4, 2.35, 2.35), .08, 7, 36, 22) for s in (-1, 1)]
    plates = [orb((s * 7.2, -5.0, 0), (.5, 1.25, 1.25), 16) for s in (-1, 1)]
    return [('steel', tube(lambda t: (6.1 * np.cos(np.pi * t), -4.6 + 5.9 * np.sin(np.pi * t), 0 * t), (.38, .38), 36), .18), ('violet', joined(*cups), .22), ('cream', joined(*plates), .14)]


THINGS = {
    'toque': toque(), 'chef_hat': chef_hat(), 'explorer_cap': explorer_cap(), 'visor': visor(),
    'goggles': goggles(False), 'shades': goggles(True), 'scarf': scarf('amber', 'cream', (.55, .8)), 'aurora_scarf': scarf('violet', 'mint', (.35, .58, .8)), 'bow_tie': bow(), 'lantern': lantern(),
    # For one so low that the whole end would be under its ground.
    'scarf_short': scarf('amber', 'cream', (.55, .8), .3), 'aurora_scarf_short': scarf('violet', 'mint', (.35, .58, .8), .3),
    'earmuffs': earmuffs(), 'crown': crown(),
    'night_crown': crown() + [('white', slab([(x, y + 6.3) for x, y in star(1.9)], .7), .2), ('gold', tube(lambda t: (0 * t, .4 + 4.4 * t, 0 * t - .1), .2, 4, 6), .1)],
}


def shade(parts):
    """How hidden each point is by the rest of the thing: it is painted darker there, as the buddies are."""
    every = np.concatenate([p for _, (p, _, _), _ in parts])
    tree = cKDTree(every)
    out_ = []
    for _, (p, k, _), _ in parts:
        hidden = np.zeros(len(p))
        for far, much in ((.35, .5), (.8, .35), (1.5, .25)):
            near, _ = tree.query(p + k * far)
            hidden += much * np.clip((far * .9 - near) / (far * .9), 0, 1)
        own = np.full((len(p), 4), 255, np.uint8); own[:, 3] = np.round(np.clip(hidden, 0, .75) * 255)
        out_.append(own)
    return out_


def glb(parts):
    """Written plainly; `packed_glb` makes it small."""
    body, views, acc, mats, meshes, nodes = bytearray(), [], [], [], [], []
    def put(a, kind, dtype, code, ends=False):
        raw = a.astype(dtype).tobytes(); views.append({'buffer': 0, 'byteOffset': len(body), 'byteLength': len(raw)}); body.extend(raw + bytes(-len(raw) % 4))
        q = {'bufferView': len(views) - 1, 'componentType': code, 'count': a.size if kind == 'SCALAR' else len(a), 'type': kind}
        if ends: q['min'], q['max'] = a.min(0).tolist(), a.max(0).tolist()
        acc.append(q); return len(acc) - 1
    def colors(own):
        i = put(own, 'VEC4', 'u1', 5121); acc[i]['normalized'] = True; return i
    for (color, (p, k, f), line), own in zip(parts, shade(parts)):
        mats.append(material(color))
        meshes.append({'primitives': [{'attributes': {'POSITION': put(p, 'VEC3', '<f4', 5126, True), 'NORMAL': put(k, 'VEC3', '<f4', 5126), 'COLOR_0': colors(own)}, 'indices': put(f.reshape(-1), 'SCALAR', '<u2', 5123), 'material': len(mats) - 1}]})
        nodes.append({'name': color, 'mesh': len(meshes) - 1, 'extras': {'line': round(line * .8, 3), 'border': 1, 'ink': INK}})
    g = {'asset': {'version': '2.0'}, 'scene': 0, 'scenes': [{'nodes': list(range(len(nodes)))}], 'nodes': nodes, 'meshes': meshes, 'materials': mats, 'accessors': acc, 'bufferViews': views, 'buffers': [{'byteLength': len(body)}]}
    return g, bytes(body)


if __name__ == '__main__':
    table, all_ = {}, b''
    for name, parts in THINGS.items():
        big = packed_glb(*glb(parts)); small = zlib.compress(big, 9); table[name] = [len(all_), len(small), len(big)]; all_ += small
        print(name, sum(len(p[1][2]) for p in parts), 'triangles')
    head = json.dumps(table, separators=(',', ':')).encode()
    open(os.path.join(OUT, 'worn.buddy'), 'wb').write(struct.pack('<I', len(head)) + head + all_); print(round((len(all_)) / 1e3), 'KB')
