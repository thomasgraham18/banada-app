"""fit_worn.py for the two it can't measure on its own: `python3 fit_water.py <folder of .glb> <folder of .json>`.

A crab's eyes stand on stalks above its shell: glasses and earmuffs go on the two eyes, as if they were one head, and hats on the shell behind the stalks. A megalodon is one long body: only its front counts
as the head, and a scarf goes round it like a collar. Everything else, and what `<kind>.json` can say, is as in fit_worn.py."""
import glob, json, os, sys
import numpy as np
import fit_worn as F
from fit_worn import Buddy, cut, front, fitted, AGES

def ellipse(q):
    """As in fit_worn.py, also where a cut has only a few points and none near the middle."""
    a = np.quantile(np.abs(q[:, 0]), .985); m = np.abs(q[:, 0]); mid = q[m <= max(a * .35, np.partition(m, min(3, len(m) - 1))[min(3, len(m) - 1)])]; f, b = mid[:, 1].max(), mid[:, 1].min(); return a, max((f - b) / 2, 1e-3), (f + b) / 2
F.ellipse = ellipse

def egg(p, n=24):
    """One round thing about both eyes: a strap goes round the two together."""
    lo, hi = p.min(0), p.max(0); m, k = (lo + hi) / 2, (hi - lo) / 2; u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 2 * n + 1), np.linspace(-np.pi / 2, np.pi / 2, n + 1)); sq = lambda a: np.sign(a) * np.abs(a) ** .6
    P = m + k * np.stack([sq(np.cos(v)) * sq(np.sin(u)), sq(np.sin(v)), sq(np.cos(v)) * sq(np.cos(u))], -1); a, b, c, d = P[:-1, :-1], P[:-1, 1:], P[1:, 1:], P[1:, :-1]
    return np.concatenate([np.stack([a, b, c], -2).reshape(-1, 3, 3), np.stack([a, c, d], -2).reshape(-1, 3, 3)])

class Crab(Buddy):
    def shape(s, names, by=None):
        T = super().shape(('eyeball',) if 'stalk' in names else names, by).copy()
        if 'stalk' in names: return egg(T.reshape(-1, 3))
        if 'lid' in names: T[:, :, 1] = np.minimum(T[:, :, 1], T[:, :, 1].max() - .7 * s.hat)
        return T
class Shark(Buddy):
    def shape(s, names, by=None):
        T = super().shape(names, None)
        if 'trunk' in names and by is not None: z = super().at('at_head')[2]; T = T.copy(); T[:, :, 2] = np.maximum(T[:, :, 2], z - s.back * s.hat)
        return T

def crab(path, own):
    b = Crab(path); f, note = fitted(b, {**own, 'skull': ['stalk'], 'eye': ['eyeball']})
    n = b.at('at_neck'); T = Buddy(path).shape(('shell', 'belly', 'smile')); o = own.get('bow_tie', {}); y = n[1] + o.get('up', 0) * b.hat; z = front(T, y); h = b.hat * o.get('size', 1)
    f['bow_tie'] = (np.array([0, y + .5 * h, z - 4.6 * h + o.get('forward', 0) * b.hat]) - n, [h] * 3, (0, 0, 0))
    # Hats rest on the shell itself, behind the eyes' stalks, so that both eyes stay free and nothing hangs in the air over the body.
    b = Buddy(path); h = b.hat; T = b.shape(('shell',)); hd = b.at('at_head'); mid = b.at('at_eyes')[0]; eyes = b.shape(('eyeball',)).reshape(-1, 3); stalks = b.shape(('stalk',)).reshape(-1, 3)
    V = np.concatenate([(1 - u - v) * T[:, 0] + u * T[:, 1] + v * T[:, 2] for u in np.linspace(0, 1, 13) for v in np.linspace(0, 1 - u, 13)]); V = V[np.abs(V[:, 0] - mid) < h]; top = lambda z: V[np.abs(V[:, 2] - z) < .4 * h][:, 1].max()
    half = (eyes[:, 0].max() - eyes[:, 0].min()) / 2
    for name, share in {'toque': .92, 'explorer_cap': .95, 'visor': 1.0, 'chef_hat': .8, 'crown': .84}.items():
        o = own.get(name, {}); ring = F.RINGS[name]; R = half * share * o.get('size', 1); zc = stalks[:, 2].min() - .35 * R + o.get('forward', 0) * h; L = o.get('lean', .16); up = np.array([0, np.cos(L), -np.sin(L)])
        by = np.array([R / ring['x'], R / ring['x'] * o.get('high', 1), R / ring['z'] * o.get('deep', 1)]); f[name] = (np.array([mid, top(zc) + o.get('up', 0) * h, zc]) - up * ring['y'] * by[1] - hd, by, (L, 0, 0))
    return b, f, [n for n in note if n.split(':')[0] not in F.RINGS]
def megalodon(path, own):
    b = Shark(path); b.back = own.get('back', 3.5); f, note = fitted(b, {**own, 'skull': ['trunk'], 'neck': ['trunk']}); h = b.hat
    f = {k: v for k, v in f.items() if k not in F.RINGS}; note = [n for n in note if n.split(':')[0] not in F.RINGS]
    b = Shark(path); b.back = 99; T = b.shape(('trunk', 'belly')); n = b.at('at_neck')
    # A hat sits on the top of the head just behind the eyes and leans as that slopes. A long back has no crown to pull it over, so it is as wide as `share` of the head there.
    V = np.concatenate([(1 - u - v) * T[:, 0] + u * T[:, 1] + v * T[:, 2] for u in np.linspace(0, 1, 13) for v in np.linspace(0, 1 - u, 13)]); V = V[np.abs(V[:, 0]) < .5 * h]; top = lambda z: V[np.abs(V[:, 2] - z) < .3 * h][:, 1].max(); e, hd = b.at('eye_l'), b.at('at_head')
    for name, (ring, share) in {'toque': (F.RINGS['toque'], .8), 'explorer_cap': (F.RINGS['explorer_cap'], .82), 'visor': (F.RINGS['visor'], .86), 'chef_hat': (F.RINGS['chef_hat'], .64), 'crown': (F.RINGS['crown'], .56)}.items():
        o = own.get(name, {}); W = e[0] * 1.12; R = W * o.get('share', share); zc = e[2] - R * .55 + o.get('forward', 0) * h; L = np.arctan2(top(zc + .7 * R) - top(zc - .7 * R), 1.4 * R) + o.get('lean', 0); up, on = np.array([0, np.cos(L), -np.sin(L)]), np.array([0, np.sin(L), np.cos(L)])
        by = np.array([R / ring['x'], R / ring['x'] * o.get('high', 1), R / ring['z'] * o.get('deep', 1)]); f[name] = (np.array([0, top(zc), zc]) + up * (o.get('up', 0) * h - .5 * (W - np.sqrt(W * W - R * R)) - ring['y'] * by[1]) - hd, by, (L, 0, 0))
    for name in ('scarf', 'aurora_scarf'):
        o = own.get(name, {}); L = o.get('lean', -1.2); up, on = np.array([0, np.cos(L), -np.sin(L)]), np.array([0, np.sin(L), np.cos(L)]); p = n + [0, 0, o.get('forward', 0) * h]; a, d, c = ellipse(cut(T, p, L)); by = np.array([a / 3.6, h * o.get('high', 1), d / 3.2])
        f[name] = (p + on * c - up * .1 * by[1] - on * .1 * by[2] - n + [0, o.get('up', 0) * h, 0], by * o.get('size', 1), (L, 0, 0))
    o = own.get('bow_tie', {}); L = o.get('lean', .5); m = b.shape(('low tooth',)).reshape(-1, 3)[:, 1].min(); y = m - o.get('down', 1.1) * h; z = front(T, y); k = h * o.get('size', 1); up, on = np.array([0, np.cos(L), -np.sin(L)]), np.array([0, np.sin(L), np.cos(L)])
    f['bow_tie'] = (np.array([0, y, z + o.get('forward', 0) * h]) + up * .5 * k - on * 4.6 * k - n, [k] * 3, (L, 0, 0)); return b, f, note

if __name__ == '__main__':
    folder, sets = sys.argv[1:3]
    for path in sorted(glob.glob(os.path.join(folder, '*.glb'))):
        kind, _, age = os.path.basename(path)[:-4].partition('-'); age = age if age in AGES else 'hatchling'; j = os.path.join(sets, kind + '.json'); own = json.load(open(j)) if os.path.exists(j) else {}
        own = {**{k: v for k, v in own.items() if k not in AGES}, **{k: {**own.get(k, {}), **v} if isinstance(v, dict) else v for k, v in own.get(age, {}).items()}}
        b, f, note = {'crab': crab, 'megalodon': megalodon}[kind](path, own); b.extras['fits'] = ';'.join('%s:%s' % (k, ' '.join('%.4g' % v for v in (*at, *by, *way))) for k, (at, by, way) in f.items()); b.save()
        print(os.path.basename(path), len(f), 'things fitted', *('\n   ' + n for n in note))
