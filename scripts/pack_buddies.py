"""The rigged buddies (GLB, from scripts/rig_all.py) into ui/models/: `python3 scripts/pack_buddies.py <folder of .glb>`.

One file per species with all its ages. Only the species and ages in the folder are replaced. Numbers are rounded and stored as steps from the one before, then
everything is deflated: about a third of what the GLB files take. `ui/src/model_files.rs` turns it back into GLB.
Needs numpy."""
import collections, glob, json, os, re, struct, sys, zlib
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'ui', 'models')
AGES = ['hatchling', 'fledgling', 'grown', 'elder']
WIDE = {5121: 1, 5123: 2, 5125: 4, 5126: 4}
MANY = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}
RAW, STEPS, INDEX = 0, 1, 2


def halves(q):
    """Whole numbers (a row each) as steps down each column, small ones first: all low bytes, then all high ones."""
    d = np.diff(q, axis=0, prepend=0).T.reshape(-1).astype(np.int64)
    z = np.where(d < 0, -2 * d - 1, 2 * d).astype(np.uint32)
    return z


def coded(raw, kind, width, many):
    if kind == INDEX:
        z = halves(np.frombuffer(raw, {2: '<u2', 4: '<u4'}[width]).astype(np.int64).reshape(-1, 3))
        return struct.pack('<BBI', INDEX, width, len(z)) + z.astype('<u4').view('u1').reshape(-1, 4).T.tobytes()
    if kind:
        a = np.frombuffer(raw, '<f4').reshape(-1, many)
        low = float(a.min()); step = max(float(a.max()) - low, 1e-9) / kind
        z = halves(np.round((a - low) / step).astype(np.int64))
        return struct.pack('<BBIff', STEPS, many, len(z), low, step) + z.astype('<u2').view('u1').reshape(-1, 2).T.tobytes()
    return struct.pack('<BBI', RAW, 1, len(raw)) + raw


def packed(path):
    b = open(path, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; return packed_glb(json.loads(b[20:20 + n]), b[28 + n:])


def packed_glb(g, d):
    kind = {}
    view = lambda i: g['accessors'][i]['bufferView']
    for m in g['meshes']:
        for p in m['primitives']:
            p.pop('extras', None)
            kind[view(p['indices'])] = INDEX
            kind[view(p['attributes']['POSITION'])] = 4095
            kind[view(p['attributes']['NORMAL'])] = 254
            if 'TEXCOORD_0' in p['attributes']: kind[view(p['attributes']['TEXCOORD_0'])] = 16383
    for a in g.get('animations', []):
        for s in a['samplers']: kind[view(s['output'])] = 8191
    acc = {a['bufferView']: a for a in g['accessors']}
    parts, at = [], 0
    for i, v in enumerate(g['bufferViews']):
        raw = d[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]; a = acc[i]
        assert len(raw) == a['count'] * WIDE[a['componentType']] * MANY[a['type']]
        parts.append(coded(raw, kind.get(i, RAW), WIDE[a['componentType']], MANY[a['type']]))
        v['byteOffset'] = at; at += -(-len(raw) // 4) * 4
    g['buffers'] = [{'byteLength': at}]
    j = json.dumps(g, separators=(',', ':')).encode()
    return struct.pack('<II', len(j), len(parts)) + j + b''.join(parts)


def ages_in(path):
    """Each age already in a packed file: its bytes, and how many they are unpacked."""
    if not os.path.exists(path): return [(b'', 0)] * 4
    b = open(path, 'rb').read(); n = struct.unpack('<8I', b[:32]); at = 32; out = []
    for small, big in zip(n[::2], n[1::2]): out.append((b[at:at + small], big)); at += small
    return out


def main(folder):
    ages = collections.defaultdict(dict)
    for f in sorted(glob.glob(os.path.join(folder, '*.glb'))):
        name, _, age = re.fullmatch(r'(\w+?)(-(fledgling|grown|elder))?\.glb', os.path.basename(f)).groups()
        ages[name][age or 'hatchling'] = packed(f)
    total = 0
    for name, by_age in ages.items():
        # Each age by itself, so that only the one shown is unpacked.
        out = os.path.join(OUT, name + '.buddy'); kept = ages_in(out)
        small, big = zip(*[(zlib.compress(by_age[a], 9), len(by_age[a])) if a in by_age else kept[i] for i, a in enumerate(AGES)])
        body = struct.pack('<8I', *[x for pair in zip(map(len, small), big) for x in pair]) + b''.join(small)
        open(out, 'wb').write(body); total += len(body)
    print(len(ages), 'species,', sum(map(len, ages.values())), 'models,', round(total / 1e6, 1), 'MB')


if __name__ == '__main__': main(sys.argv[1])
