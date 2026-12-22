"""Turns a finished buddy in the snow sticker kit into the GLB file Banada reads.
In the live Blender window: exec this file, then export('bear', BEARS['bear'], r'C:\\...\\bear.glb', spots).
spots: name -> (joint, place), for 'head', 'eyes', 'neck', 'hand_l', 'hand_r'. The scene is left as it was.
Outlines and borders aren't exported (the app draws them); trace() marks the parts that get one, as "line" on the part. Colour steps go along as "ramp" on the material."""
import bpy, os

SLOTS = {'pad': 'glow', 'accent 3': 'accent_steps'}   # the kit's names -> what the app looks for

def _hex(c):
    f = lambda v: 12.92 * v if v <= .0031308 else 1.055 * v ** (1 / 2.4) - .055
    return '#%02x%02x%02x' % tuple(round(255 * min(1, max(0, f(v)))) for v in c[:3])

def _material(m, made):
    """The kit's shader read back as plain data. None for outline and border materials."""
    if m.name in made: return made[m.name]
    kinds = {n.type: n for n in m.node_tree.nodes}
    if m.use_backface_culling: return None
    base = m.name.split('.')[0]; new = bpy.data.materials.new(SLOTS.get(base, base)); made[m.name] = new
    if 'VALTORGB' in kinds: ramp = [[round(e.position, 3), _hex(e.color)] for e in kinds['VALTORGB'].color_ramp.elements]
    else: ramp = [[0, _hex(kinds['EMISSION'].inputs[0].default_value)]]
    new['ramp'] = ' '.join('%g:%s' % (p, c) for p, c in ramp); new['slot'] = SLOTS.get(base, base)
    new.use_nodes = True; h = ramp[-1][1]
    new.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = [((int(h[i:i+2], 16) / 255 + .055) / 1.055) ** 2.4 for i in (1, 3, 5)] + [1]
    return new

def _light(o, budget):
    """Down to a triangle budget, keeping the shape."""
    n = sum(len(p.vertices) - 2 for p in o.data.polygons)
    if n > budget:
        d = o.modifiers.new('fewer', 'DECIMATE'); d.ratio = budget / n; d.use_collapse_triangulate = True

def export(kind, parts, path, spots, triangles=10000):
    names = {parts['all']: 'root', parts['body']: 'body', parts['head']: 'head', parts['tail']: 'scarf_tail'}
    if len(parts['arm']) == 2: names.update({parts['arm'][0]: 'arm_r', parts['arm'][1]: 'arm_l'})
    if 'wag' in parts: names[parts['wag']] = 'tail'
    made, new, copies = {}, [], bpy.data.collections.new('for the app'); bpy.context.scene.collection.children.link(copies)
    held = {o: o.name for o in bpy.data.objects}
    for o in held: o.name = 'held ' + o.name    # so the copies can have the plain names
    bpy.context.view_layer.update(); deps = bpy.context.evaluated_depsgraph_get()
    def copy(o, parent):
        first = held[o].split('.')[0]
        if first == 'border': return
        line = next((m.thickness for m in o.modifiers if m.type == 'SOLIDIFY'), 0)
        if o.type in ('MESH', 'CURVE'):
            shown = [m for m in o.modifiers]; was = [m.show_viewport for m in shown]
            for m in shown: m.show_viewport = False
            bpy.context.view_layer.update(); me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            for m, w in zip(shown, was): m.show_viewport = w
            mats = [_material(m, made) if m else None for m in me.materials]
            keep = [m for m in mats if m]; at = [keep.index(m) if m else 0 for m in mats]; idx = [at[p.material_index] for p in me.polygons]
            me.materials.clear(); [me.materials.append(m) for m in keep]; me.polygons.foreach_set('material_index', idx)
            while me.uv_layers: me.uv_layers.remove(me.uv_layers[0])
            c = bpy.data.objects.new(names.get(o, first), me)
            if line: c['line'] = round(line, 3); c['border'] = 1
        else: c = bpy.data.objects.new(names.get(o, first), None)
        for k in ('rest', 'raise'):    # how far an arm may go, for the app's motions
            if k in o: c[k] = round(float(o[k]), 3)
        copies.objects.link(c); new.append(c); c.parent = parent; c.matrix_parent_inverse = o.matrix_parent_inverse.copy(); c.location, c.scale = o.location, o.scale
        c.rotation_mode = o.rotation_mode; c.rotation_euler = o.rotation_euler if o is not parts['all'] else (0, 0, 0)
        if o is parts['all']: c.location = (0, 0, 0)
        for k in o.children: copy(k, c)
        return c
    copy(parts['all'], None); joints = {c.name.split('.')[0]: c for c in new if c.type == 'EMPTY' or c.name in ('arm_l', 'arm_r')}
    for n, (joint, at) in spots.items():
        e = bpy.data.objects.new('at_' + n, None); copies.objects.link(e); e.parent = joints[joint]; e.location = at; new.append(e)
    # bigger parts keep more of the triangles, and striped ones the most: their colours need the edges
    solid = [c for c in new if c.type == 'MESH']; size = {c: (max(c.dimensions) ** 1.2 + .8) * (4 if len(c.data.materials) > 1 else 1) for c in solid}; left = triangles; todo = sorted(solid, key=lambda c: sum(len(p.vertices) - 2 for p in c.data.polygons) / size[c])
    for i, c in enumerate(todo):
        b = int(left * size[c] / sum(size[k] for k in todo[i:])); n = sum(len(p.vertices) - 2 for p in c.data.polygons); _light(c, b); left -= min(b, n)
    for o in bpy.context.selected_objects: o.select_set(False)
    for c in new: c.select_set(True)
    bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', use_selection=True, export_apply=True, export_extras=True, export_yup=True,
        export_animations=False, export_texcoords=False, export_normals=True, export_materials='EXPORT', export_skins=False, export_morph=False, export_cameras=False, export_lights=False)
    for c in new: bpy.data.objects.remove(c)
    bpy.data.collections.remove(copies)
    for o, n in held.items(): o.name = n
    return os.path.getsize(path)
