"""The example for a grown buddy on all fours: a reindeer. Needs the kit, scripts/rig_buddy.py and
scripts/buddies_moves.py. deer_model(name) is only a stand-in to prove the rig on; the real grown-up comes from
the 3D buddies thread. deer(BEARS[name]) rigs it: save with turn=-.85, so its side shows.

Front legs are arm_l and arm_r, so a wave, a hat's hand spot and the app's own moves find them; the back
legs are leg_l and leg_r. Each is a chain: hip, knee, hoof."""
DEER = [(0, '#5a3340'), (.36, '#86543f'), (.55, '#ab7450'), (.8, '#cf9a6c')]; HOOF = [(0, '#2c2038'), (.4, '#4a3340'), (.75, '#6b4c4e')]

def deer_model(name, glow_='amber', accent='mint'):
    for _ in animal(name, 'reindeer', 0, glow_, accent, 0): pass
    P = BEARS[name]; b, h = P['body'], P['head']; edge = hull('edge', INK, 1)
    def drop(o):
        for k in list(o.children): drop(k)
        bpy.data.objects.remove(o)
    for k in list(b.children): drop(k)
    for k in list(P['all'].children_recursive):
        if plain(k) == 'border': bpy.data.objects.remove(k)
    P['all'].rotation_euler = (0, 0, 0); b.scale = (1, 1, 1); b.location = (0, 0, 0); h.scale = (.66,) * 3; h.location = (0, -4.6, 11.0); h.rotation_euler = (0, 0, .3)
    fur, cream = shade('coat', DEER, flat=True), shade('part', CREAM, flat=True); wool = shade('wool', WOOL, flat=True); hoof = shade('part', HOOF, flat=True); t = lambda o: (outline(o, edge, STYLE['w']), o)[1]
    t(turned(spun('trunk', smooth([(-5.3, .2, .2), (-5.0, 1.9, 1.9), (-3.6, 3.0, 2.9), (-1.2, 3.15, 3.0), (1.4, 2.9, 2.9), (3.6, 2.8, 3.1), (4.9, 1.9, 2.2), (5.3, .2, .2)]), b, fur, 48, (0, 1.2, 7.6)), math.pi / 2))
    t(turned(spun('neck', smooth([(-1.6, .4, .4), (-1.2, 2.2, 2.2), (1.0, 2.2, 2.1), (3.4, 1.8, 1.7), (4.4, 1.5, 1.4)]), b, cream, 40, (0, -3.0, 8.4)), .38))
    leg = smooth([(-7.4, .8, .85), (-7.2, .95, 1.0), (-6.2, .85, .9), (-5.6, .62, .62), (-3.4, .72, .75), (-1.6, 1.15, 1.35), (.2, 1.3, 1.6), (1.0, .7, .9), (1.2, .1, .1)]); P['arm'] = []; P['legs'] = []
    for y, to in ((-2.0, P['arm']), (4.6, P['legs'])):
        for s in (-1, 1): o = spun('leg', leg, b, fur, 28, (s * 1.75, y, 7.45)); where(o, lambda p: p.z < -6.1, hoof); to.append(t(o))
    P['rump'] = t(turned(spun('tail', smooth([(-1.0, .3, .3), (-.4, .9, .8), (.8, .9, .7), (1.8, .1, .1)]), b, cream, 28, (0, 6.3, 9.3)), -.7))
    t(turned(ringed('scarf', (2.15, 2.1), (.7, .75), .2, b, wool, (0, -4.0, 10.5)), .3))
    T = P['tail'] = group(name + ' tail'); T.parent = b; T.location = (1.0, -6.3, 10.0); T.scale = (.75,) * 3; t(slab('tail', 1.0, .36, 2.0, T, wool, (0, 0, -1.9)))
    return P

def deer(P):
    a, b, h = P['all'], P['body'], P['head']; W = lambda o, p: tuple((a.matrix_world.inverted() @ o.matrix_world) @ Vector(p)); bpy.context.view_layer.update()
    joints = {b: 'body', h: 'head', P['tail']: 'scarf_tail', P['rump']: 'tail'}
    for s, x in (('l', 1), ('r', -1)):
        joints.update({k: 'eye_' + s for n in ('eye', 'glint') for k in child(h, n) if k.location.x * x > 0}); joints.update({k: 'ear_' + s for k in child(h, 'ear') if k.location.x * x > 0})
    bones = {'body': ((0, 1.2, 7.6), 'root'), 'head': (W(h, (0, 1, .5)), 'body'), 'scarf_tail': (W(P['tail'], (0, 0, 0)), 'body'), 'tail': (W(P['rump'], (0, 0, -.6)), 'body'),
             **{'eye_' + s: (W(h, (x * 2.25, -4.4, 5.2)), 'head') for s, x in (('l', 1), ('r', -1))}, **{'ear_' + s: (W(h, (x * 4.4, .2, 6.7)), 'head') for s, x in (('l', 1), ('r', -1))}}
    chains = {o: [(n, (0, 0, 0)), (n + '_2', (0, 0, -3.4)), (n + '_3', (0, 0, -5.9)), (0, 0, -7.4)] for o, n in zip(P['arm'] + P['legs'], ('arm_r', 'arm_l', 'leg_r', 'leg_l'))}
    spots = {'head': ('head', W(h, (0, -.2, 9.2))), 'eyes': ('head', W(h, (0, -4.7, 5.2))), 'neck': ('body', (0, -4.0, 10.5)), 'hand_l': ('arm_l_3', W(P['arm'][1], (0, -.8, -6.6))), 'hand_r': ('arm_r_3', W(P['arm'][0], (0, -.8, -6.6)))}
    R = Rig(P, bones, joints, chains, spots)
    def fold(leg, up, knee, hoof=0): return {leg: dict(turn=(-up, 0, 0)), leg + '_2': dict(turn=(knee, 0, 0)), leg + '_3': dict(turn=(hoof, 0, 0))}   # up: the thigh forward. knee, hoof: that link back
    def breathe(t): v = .016 * S(TAU * 2 * t); return {'body': dict(stretch=(1 + v, 1, 1 + v))}
    def blink(t, *at): v = max(hump(t, x, x + .045) if x < t < x + .045 else 0 for x in at); return {'eye_' + s: dict(stretch=(1 + .1 * v, 1, 1 - .92 * v)) for s in 'lr'}
    def flick(t, ear, x): v = S(TAU * 2 * (t - x) / .1) if x < t < x + .1 else 0; return {ear: dict(turn=(0, .3 * v, 0))}
    def idle(t): return add(breathe(t), blink(t, .2, .66, .72), flick(t, 'ear_l', .4), flick(t, 'ear_r', .84), {'head': dict(turn=(.05 * S(TAU * 2 * t), 0, .22 * S(TAU * t))), 'tail': dict(turn=(0, .35 * S(TAU * 8 * t) * hump(t, .5, .75), 0)), 'scarf_tail': dict(turn=(.05 * S(TAU * t), 0, 0))})
    def wave(t):   # lifts a front hoof and nods hello
        u = hold(t, .16, .84, .16); f = S(TAU * 3 * t) * u; return add(breathe(t), fold('arm_l', 1.25 * u + .12 * f, 1.35 * u - .45 * f, .5 * u), {'body': dict(turn=(-.05 * u, 0, 0)), 'head': dict(turn=(-.06 * u + .07 * f, -.12 * u, 0)), 'ear_l': dict(turn=(0, -.2 * u, 0)), 'ear_r': dict(turn=(0, .2 * u, 0))})
    def happy(t):  # springs off all four at once
        j = abs(S(TAU * t)); d = 1 - j; g = {}
        for l in ('arm_l', 'arm_r'): g.update(fold(l, .5 * j, 1.0 * j, .3 * j))
        for l in ('leg_l', 'leg_r'): g.update(fold(l, -.35 * j, .5 * j, .3 * j))
        return add(g, {'root': dict(move=(0, 0, 2.6 * j)), 'body': dict(turn=(-.10 * S(TAU * 2 * t), 0, 0)), 'head': dict(turn=(-.12 * j + .1 * d, 0, 0)), 'tail': dict(turn=(-.5 * j, 0, 0)), 'eye_l': dict(stretch=(1.1, 1, .45)), 'eye_r': dict(stretch=(1.1, 1, .45)), 'scarf_tail': dict(turn=(-.5 * j, 0, 0))})
    def walk(t):   # one leg after another: back left, front left, back right, front right
        g = {}
        for l, at in (('leg_l', 0), ('arm_l', .25), ('leg_r', .5), ('arm_r', .75)): v = TAU * (t + at); up = max(0, S(v)); g.update(fold(l, .36 * -math.cos(v), (.75 if l[0] == 'a' else .6) * up, .3 * up))
        return add(g, {'root': dict(move=(0, 0, .22 * S(TAU * 2 * t))), 'body': dict(turn=(0, .035 * S(TAU * t), 0)), 'head': dict(turn=(.07 * S(TAU * 2 * t + 1), 0, -.04 * S(TAU * t))), 'scarf_tail': dict(turn=(.1 * S(TAU * 2 * t), 0, 0)), 'tail': dict(turn=(0, .12 * S(TAU * t), 0))})
    def special(t):   # head down, digs the snow aside for lichen, then looks up pleased
        u = hold(t, .16, .7, .16); k = S(TAU * 3 * (t - .2) / .48) if .2 < t < .68 else 0; g = hold(t, .82, .92, .08)
        return add(breathe(t), fold('arm_l', .55 * u + .45 * k, .5 * u + .3 * max(0, k), .2 * u), {'body': dict(turn=(.13 * u, 0, 0)), 'head': dict(turn=(.5 * u - .15 * g, .05 * k, -.1 * u), move=(0, -.8 * u, -2.2 * u)), 'arm_r': dict(turn=(-.13 * u, 0, 0)), 'leg_l': dict(turn=(-.13 * u, 0, 0)), 'leg_r': dict(turn=(-.13 * u, 0, 0)), 'eye_l': dict(stretch=(1, 1, 1 - .5 * g)), 'eye_r': dict(stretch=(1, 1, 1 - .5 * g)), 'tail': dict(turn=(0, .4 * S(TAU * 6 * t) * g, 0))})
    for n, s, f in (('idle', 4, idle), ('wave', 2, wave), ('happy', 1, happy), ('walk', 1, walk), ('special', 3, special)): R.clip(n, s, f)
    return R

RIGS['reindeer-grown'] = lambda: (deer(deer_model('deer')), -.85)
