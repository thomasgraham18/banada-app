"""Fits worn things again to buddies that are already packed: `python3 scripts/refit.py <kind> [<kind> ...]`.

It takes each age out of ui/models/<kind>.buddy, measures it with scripts/fit_worn.py and scripts/fits/<kind>.json, and writes only the `fits` numbers back.
The shapes, joints and moves stay byte for byte as they were. `--glb <folder>` also writes the GLB files there, to look at with
`cargo run --release -p banada-ui --example worn -- <pictures> <kind> <folder>`; with `--dry`, ui/models/ is left alone. Needs numpy."""
import json, os, struct, sys, tempfile, zlib
import numpy as np
import fit_water
from fit_worn import AGES, Buddy, fitted
from pack_buddies import INDEX, OUT, STEPS, ages_in

SETS = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'fits')


def unpacked(packed):
    """One age as a GLB file again, as `unpack` in ui/src/model_files.rs does it."""
    words, parts = struct.unpack_from('<II', packed); j = packed[8:8 + words]; at = 8 + words; body = bytearray()
    for _ in range(parts):
        kind, how, count = struct.unpack_from('<BBI', packed, at); at += 6
        if kind == STEPS: low, step = struct.unpack_from('<ff', packed, at); at += 8
        if kind in (STEPS, INDEX):
            wide, many = (4, 3) if kind == INDEX else (2, how)
            raw = np.frombuffer(packed, 'u1', count * wide, at).reshape(wide, count); at += count * wide
            z = sum(raw[b].astype(np.int64) << (8 * b) for b in range(wide))
            v = np.cumsum(np.where(z & 1, -(z + 1) // 2, z // 2).reshape(many, -1), axis=1).T.reshape(-1)
            body += v.astype('<u2' if how == 2 else '<u4').tobytes() if kind == INDEX else (np.float32(low) + v.astype(np.float32) * np.float32(step)).astype('<f4').tobytes()
        else:
            body += packed[at:at + count]; at += count
        body += bytes(-len(body) % 4)
    j += b' ' * (-len(j) % 4)
    return struct.pack('<4sII', b'glTF', 2, 28 + len(j) + len(body)) + struct.pack('<I4s', len(j), b'JSON') + j + struct.pack('<I4s', len(body), b'BIN\0') + bytes(body)


def settings(kind, age):
    f = os.path.join(SETS, kind + '.json'); own = json.load(open(f)) if os.path.exists(f) else {}
    return {**{k: v for k, v in own.items() if k not in AGES}, **{k: {**own.get(k, {}), **v} if isinstance(v, dict) else v for k, v in own.get(age, {}).items()}}


def written(packed, fits):
    """The same age with these `fits`."""
    words, parts = struct.unpack_from('<II', packed); g = json.loads(packed[8:8 + words])
    next(n['extras'] for n in g['nodes'] if 'size' in n.get('extras', {}))['fits'] = fits
    j = json.dumps(g, separators=(',', ':')).encode()
    return struct.pack('<II', len(j), parts) + j + packed[8 + words:]


def measured(kind, path, own):
    """The head's measures of the age in `path`: the Buddy, its fits and what fit_worn says. A crab and a megalodon are measured their own way (fit_water.py)."""
    special = {'crab': fit_water.crab, 'megalodon': fit_water.megalodon}.get(kind)
    if special: return special(path, own)
    b = Buddy(path); return (b, *fitted(b, own))


def main(args):
    dry = '--dry' in args; folder = args[args.index('--glb') + 1] if '--glb' in args else None
    kinds = [a for a in args if not a.startswith('--') and a != folder]
    for kind in kinds:
        path = os.path.join(OUT, kind + '.buddy'); ages = []
        for age, (small, big) in zip(AGES, ages_in(path)):
            if not small: ages.append((small, big)); continue
            packed = zlib.decompress(small); glb = unpacked(packed)
            with tempfile.NamedTemporaryFile(suffix='.glb', delete=False) as t: t.write(glb)
            try:
                b, fits, note = measured(kind, t.name, settings(kind, age))
                b.extras['fits'] = text = ';'.join('%s:%s' % (k, ' '.join('%.4g' % v for v in (*at, *by, *way))) for k, (at, by, way) in fits.items())
                if folder: b.path = os.path.join(folder, kind + ('' if age == 'hatchling' else '-' + age) + '.glb'); b.save()
            finally:
                os.unlink(t.name)
            print(kind, age, len(fits), 'things fitted', *('\n   ' + n for n in note))
            new = written(packed, text); ages.append((zlib.compress(new, 9), len(new)))
        if not dry:
            small, big = zip(*ages)
            open(path, 'wb').write(struct.pack('<8I', *[x for pair in zip(map(len, small), big) for x in pair]) + b''.join(small))


if __name__ == '__main__': main(sys.argv[1:])
