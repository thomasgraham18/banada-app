"""Rigs a finished buddy from the snow sticker kit, gives it its clips and writes the GLB Banada reads.

    exec this file in Blender after the kit, then
    r = Rig(BEARS['otter'], chains, joints, spots)      # see scripts/buddies_moves.py for two whole animals
    r.clip('wave', 1.6, wave)                           # wave(t) with t from 0 to 1 -> {bone: dict(turn=, move=, stretch=)}
    r.save(path)

The buddy itself is left as it was: everything here works on copies. The app draws the outline and the
border, so those aren't exported; trace() in the kit marks the parts that get them ("line", "border").

Bones. Every part follows one bone, except in a chain: there it bends from bone to bone (arm_l, arm_l_2,
arm_l_3). `turn` is in radians round the buddy's own right (x), back (y) and up (z), whatever way the
bone points; `move` is in model units along the same; `stretch` is along them too, for upright bones."""
import bpy, json, math, os, struct
from mathutils import Vector, Matrix, Quaternion

SLOTS = {'pad': 'glow', 'accent 3': 'accent_steps'}   # the kit's names -> what the app looks for
FPS = 24

def _hex(c):
    f = lambda v: 12.92 * v if v <= .0031308 else 1.055 * v ** (1 / 2.4) - .055
    return '#%02x%02x%02x' % tuple(round(255 * min(1, max(0, f(v)))) for v in c[:3])

def _material(m, made):
    """The kit's shader read back as plain data. None for outline and border materials."""
    if m.name in made: return made[m.name]
    if m.use_backface_culling: return None
    kinds = {n.type: n for n in m.node_tree.nodes}; base = m.name.split('.')[0]; slot = SLOTS.get(base, base)
    if 'VALTORGB' in kinds: ramp = [[round(e.position, 3), _hex(e.color)] for e in kinds['VALTORGB'].color_ramp.elements]
    else: ramp = [[0, _hex(kinds['EMISSION'].inputs[0].default_value)]]
    new = made[m.name] = bpy.data.materials.new(slot); new.use_nodes = True; h = ramp[-1][1]
    new['ramp'] = ' '.join('%g:%s' % (p, c) for p, c in ramp); new['slot'] = slot
    new.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = [((int(h[i:i+2], 16) / 255 + .055) / 1.055) ** 2.4 for i in (1, 3, 5)] + [1]
    return new

def plain(o): return o.name.split('.')[0]

def pack(path, turn=None, **more):
    """Rewrites the file smaller: bones that stay put in a clip are left out of it, weights take a byte each.
    For files clip() made only: every other sample goes."""
    d = open(path, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]; g = json.loads(d[20:20 + n]); b = d[28 + n:]
    A, V = g['accessors'], g['bufferViews']; wide = {5121: 1, 5123: 2, 5125: 4, 5126: 4}; many = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}
    def data(i):
        a = A[i]; o = V[a['bufferView']].get('byteOffset', 0) + a.get('byteOffset', 0); return b[o:o + a['count'] * wide[a['componentType']] * many[a['type']]]
    floats = lambda i: struct.unpack('<%df' % (len(data(i)) // 4), data(i)); new = {}
    for a in g.get('animations', []):
        kept = []
        for c in a['channels']:
            v = floats(a['samplers'][c['sampler']]['output']); w = many[A[a['samplers'][c['sampler']]['output']]['type']]
            k = {'translation': 'translation', 'rotation': 'rotation', 'scale': 'scale'}[c['target']['path']]
            rest = g['nodes'][c['target']['node']].get(k, {'translation': [0, 0, 0], 'rotation': [0, 0, 0, 1], 'scale': [1, 1, 1]}[k])
            if any(abs(x - rest[i % w]) > 1e-4 for i, x in enumerate(v)): kept.append(c)
        used = [a['samplers'][c['sampler']] for c in kept]; a['samplers'] = used
        for i, c in enumerate(kept): c['sampler'] = i
        a['channels'] = kept
    for m in g['meshes']:
        for p in m['primitives']:
            w = p['attributes'].get('WEIGHTS_0')
            if w is None or w in new or A[w]['componentType'] != 5126: continue
            v = floats(w); out = bytearray()
            for i in range(0, len(v), 4):
                q = [round(255 * x) for x in v[i:i + 4]]; q[q.index(max(q))] += 255 - sum(q); out += bytes(q)
            new[w] = bytes(out); A[w]['componentType'] = 5121; A[w]['normalized'] = True
    more = {**more, 'turn': turn}; next(k for k in g['nodes'] if k.get('name') == 'root').setdefault('extras', {}).update({k: round(v, 4) for k, v in more.items() if v is not None})
    halved = {}   # the exporter writes every frame, clip() keyed every other one
    for a in g.get('animations', []):
        for s in a['samplers']:
            for k in ('input', 'output'):
                i = s[k]
                if i in halved: continue
                q = A[i]; size = wide[q['componentType']] * many[q['type']]; raw = data(i); q['count'] = (q['count'] + 1) // 2; halved[i] = 1
                new[i] = b''.join(raw[j:j + size] for j in range(0, len(raw), 2 * size))
                if k == 'input': q['min'], q['max'] = [struct.unpack('<f', new[i][:4])[0]], [struct.unpack('<f', new[i][-4:])[0]]
    refs = []   # everything that names an accessor
    for m in g['meshes']:
        for p in m['primitives']: refs += [(p['attributes'], k) for k in p['attributes']] + ([(p, 'indices')] if 'indices' in p else [])
    for a in g.get('animations', []): refs += [(s, k) for s in a['samplers'] for k in ('input', 'output')]
    for k in g.get('skins', []): refs += [(k, 'inverseBindMatrices')]
    acc, views, body, seen, same = [], [], bytearray(), {}, {}
    for at, k in refs:
        i = at[k]
        if i not in seen:
            raw = new.get(i) or data(i); a = {q: v for q, v in A[i].items() if q not in ('bufferView', 'byteOffset')}; key = (raw, json.dumps(a, sort_keys=True))
            if key not in same:
                view = {'buffer': 0, 'byteOffset': len(body), 'byteLength': len(raw)}; body += raw + bytes(-len(raw) % 4)
                if 'target' in V[A[i]['bufferView']]: view['target'] = V[A[i]['bufferView']]['target']
                same[key] = len(acc); acc.append({**a, 'bufferView': len(views)}); views.append(view)
            seen[i] = same[key]
        at[k] = seen[i]
    g['accessors'], g['bufferViews'], g['buffers'] = acc, views, [{'byteLength': len(body)}]
    j = json.dumps(g, separators=(',', ':')).encode(); j += b' ' * (-len(j) % 4)
    open(path, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(j) + len(body)) + struct.pack('<I4s', len(j), b'JSON') + j + struct.pack('<I4s', len(body), b'BIN\0') + body)
    return os.path.getsize(path)

class Rig:
    """parts: the kit's BEARS entry. joints: object -> bone, for each group or part that moves by itself (what
    hangs under it goes along). chains: object -> [(bone, place on the object), ..., end place], for a part that
    bends. bones: bone -> (place in the world, parent). spots: the at_ places, name -> (bone, place in the world)."""
    def __init__(s, parts, bones, joints, chains, spots, triangles=10000):
        s.made, s.new, s.clips = {}, [], []
        root = parts['all']; turn = root.rotation_euler.copy(); at = root.location.copy(); root.rotation_euler = (0, 0, 0); root.location = (0, 0, 0)
        bpy.context.view_layer.update(); s.size = root.scale[0]      # how much bigger than a young one: the app's line, border and view go by it
        s.hat = parts['head'].matrix_world.to_scale()[0] / 1.07      # and its head, for hats
        s.bones = {'root': (Vector((0, 0, 0)), None), **{k: (Vector(a), p) for k, (a, p) in bones.items()}}
        spans = {}
        for o, line in chains.items():   # each link's place in the world, and its parent
            names = [n for n, _ in line[:-1]]; ps = [o.matrix_world @ Vector(p) for _, p in line[:-1]] + [o.matrix_world @ Vector(line[-1])]
            q = o.parent
            while q and s._bone(q, joints) in names: q = q.parent      # inside its own last link, as a claw's arm is
            up = s._bone(q, joints)
            for n, p in zip(names, ps):
                s.bones[n] = (p, s.bones[n][1] if n in s.bones else up); up = n
            spans[o] = (names, ps)
        for n, (b, p) in spots.items(): s.bones['at_' + n] = (Vector(p), b)
        for n in s.bones:
            seen, k = [], n
            while k != 'root':
                if k in seen or k not in s.bones or not s.bones[k][1]: raise ValueError(f'bone {n} does not lead back to root: ' + ' < '.join(seen + [str(k)]))
                seen.append(k); k = s.bones[k][1]
        arm = s.arm = bpy.data.objects.new('buddy', bpy.data.armatures.new('buddy')); bpy.context.scene.collection.objects.link(arm)
        bpy.context.view_layer.objects.active = arm; bpy.ops.object.mode_set(mode='EDIT')
        for n, (p, _) in s.bones.items(): e = arm.data.edit_bones.new(n); e.head = p; e.tail = p + Vector((0, 0, 1)); e.roll = 0
        for n, (_, up) in s.bones.items():
            if up: arm.data.edit_bones[n].parent = arm.data.edit_bones[up]
        bpy.ops.object.mode_set(mode='OBJECT')
        def walk(o):
            if plain(o) != 'border': s._part(o, joints, spans, chains)
            for k in o.children: walk(k)
        walk(root); s._fewer(triangles)
        root.rotation_euler = turn; root.location = at

    def _bone(s, o, joints):
        while o and o not in joints: o = o.parent
        return joints[o] if o else 'root'

    def _part(s, o, joints, spans, chains):
        if o.type not in ('MESH', 'CURVE'): return
        line = next((m.thickness for m in o.modifiers if m.type == 'SOLIDIFY'), 0); was = [(m, m.show_viewport) for m in o.modifiers]
        for m, _ in was: m.show_viewport = False
        bpy.context.view_layer.update(); me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        for m, w in was: m.show_viewport = w
        me.transform(o.matrix_world); mats = [_material(m, s.made) if m else None for m in me.materials]; keep = [m for m in mats if m]
        idx = [keep.index(mats[p.material_index]) if mats[p.material_index] else 0 for p in me.polygons]; me.materials.clear()
        for m in keep: me.materials.append(m)
        me.polygons.foreach_set('material_index', idx)
        while me.uv_layers: me.uv_layers.remove(me.uv_layers[0])
        c = bpy.data.objects.new(plain(o), me); bpy.context.scene.collection.objects.link(c); s.new.append(c)
        if line: c['line'] = round(line, 3); c['border'] = 1
        up = o
        while up and not plain(up).startswith('base_'): up = up.parent
        if up: c['base'] = plain(up)[5:]      # its own accessory: the app leaves it out when a friend wears something there
        hung = o.parent if o.parent in spans else None      # a paw pad bends with its arm
        if o in spans or hung: s._bend(c, *spans[o if o in spans else hung])
        else: c.vertex_groups.new(name=s._bone(o, joints)).add(range(len(me.vertices)), 1, 'REPLACE')
        c.modifiers.new('rig', 'ARMATURE').object = s.arm; c.parent = s.arm

    def _bend(s, c, names, ps):
        """Each point follows the link it is beside, and mixes with the next near the joint."""
        L = [(b - a).length for a, b in zip(ps, ps[1:])]; at = [sum(L[:i]) for i in range(len(L) + 1)]; g = [c.vertex_groups.new(name=n) for n in names]
        for v in c.data.vertices:
            best = min(range(len(L)), key=lambda i: s._off(v.co, ps[i], ps[i + 1])[0]); t = at[best] + s._off(v.co, ps[best], ps[best + 1])[1] * L[best]
            w = [0] * len(names); w[0] = 1
            for i in range(1, len(names)):
                soft = .45 * min(L[i - 1], L[i]); k = max(0, min(1, (t - at[i]) / (2 * soft) + .5)); k = k * k * (3 - 2 * k)
                w[i] = k; w[i - 1] *= 1 - k
            for q, x in zip(g, w):
                if x > .004: q.add([v.index], x, 'REPLACE')

    @staticmethod
    def _off(p, a, b):
        d = b - a; t = max(0, min(1, (p - a).dot(d) / d.dot(d))); return (p - a - d * t).length, t

    def _fewer(s, triangles):
        """Down to the budget. Bigger parts keep more, and striped ones the most: their colours need the edges."""
        n = lambda c: sum(len(p.vertices) - 2 for p in c.data.polygons)
        size = {c: (max(c.dimensions) ** 1.2 + .8) * (4 if len(c.data.materials) > 1 else 1) for c in s.new}; todo = sorted(s.new, key=lambda c: n(c) / size[c]); left = triangles
        for i, c in enumerate(todo):
            b = int(left * size[c] / sum(size[k] for k in todo[i:])); left -= min(b, n(c))
            if n(c) > b:
                d = c.modifiers.new('fewer', 'DECIMATE'); d.ratio = b / n(c); d.use_collapse_triangulate = True; bpy.context.view_layer.objects.active = c
                with bpy.context.temp_override(object=c, active_object=c): bpy.ops.object.modifier_move_to_index(modifier='fewer', index=0); bpy.ops.object.modifier_apply(modifier='fewer')

    def clip(s, name, seconds, pose, ):
        """Key a move: pose(t), t from 0 to 1, twelve times a second (so its length lands on a twelfth). Loops: pose(0) == pose(1)."""
        a = bpy.data.actions.new(name); ad = s.arm.animation_data_create(); ad.action = a; n = max(2, round(seconds * FPS / 2)); shots = [pose(i / n) for i in range(n + 1)]
        for b in sorted({k for q in shots for k in q}):
            p = s.arm.pose.bones[b]; p.rotation_mode = 'QUATERNION'; r = p.bone.matrix_local.to_3x3(); last = None
            for i, q in enumerate(shots):
                x, y, z = q.get(b, {}).get('turn', (0, 0, 0)); f = i * 2
                if any('turn' in k.get(b, {}) for k in shots):
                    k = (r.inverted() @ (Matrix.Rotation(z, 3, 'Z') @ Matrix.Rotation(y, 3, 'Y') @ Matrix.Rotation(x, 3, 'X')) @ r).to_quaternion()
                    if last and k.dot(last) < 0: k.negate()
                    p.rotation_quaternion = last = k; p.keyframe_insert('rotation_quaternion', frame=f)
                if any('move' in k.get(b, {}) for k in shots): p.location = r.inverted() @ Vector(q.get(b, {}).get('move', (0, 0, 0))); p.keyframe_insert('location', frame=f)
                if any('stretch' in k.get(b, {}) for k in shots): v = q.get(b, {}).get('stretch', (1, 1, 1)); p.scale = (v[0], v[2], v[1]); p.keyframe_insert('scale', frame=f)
            p.rotation_quaternion = (1, 0, 0, 0); p.location = (0, 0, 0); p.scale = (1, 1, 1)
        for bag in [b for l in a.layers for st in l.strips for b in st.channelbags]:
            for c in bag.fcurves:
                for k in c.keyframe_points: k.interpolation = 'LINEAR'
        t = ad.nla_tracks.new(); t.name = name; t.strips.new(name, 0, a); t.mute = True; ad.action = None; s.clips.append(name)

    def save(s, path, turn=None):
        """turn: how far round this one stands in the app, in radians (nothing: a little, -.2). On all fours: about -.8."""
        for o in bpy.context.selected_objects: o.select_set(False)
        for c in s.new + [s.arm]: c.select_set(True)
        sc = bpy.context.scene; was = sc.render.fps; sc.render.fps = FPS; bpy.context.view_layer.update()
        bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', use_selection=True, export_apply=False, export_extras=True, export_yup=True, export_texcoords=False, export_normals=True,
            export_materials='EXPORT', export_skins=True, export_def_bones=False, export_morph=False, export_cameras=False, export_lights=False, export_animations=bool(s.clips),
            export_animation_mode='NLA_TRACKS', export_force_sampling=False, export_influence_nb=4,
            export_optimize_animation_size=False)
        sc.render.fps = was; return pack(path, turn, size=s.size, hat=s.hat)

    def close(s):
        for c in s.new + [s.arm]: bpy.data.objects.remove(c)
