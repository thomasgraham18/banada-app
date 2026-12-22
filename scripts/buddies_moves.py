"""Two whole animals as the example to follow: the sea otter and the snow crab, rigged and moving.
Needs the kit, then scripts/rig_buddy.py. otter(BEARS['otter']) and crab(BEARS['crab']) give a Rig to save."""
S = math.sin; TAU = 2 * math.pi
def hump(t, a=0, b=1): return S(math.pi * max(0, min(1, (t - a) / (b - a))))
def hold(t, up, down, a=.12):
    """0, up to 1 by `up`, down again from `down`, slow at both ends."""
    k = max(0, min(1, (t - up + a) / a, (down + a - t) / a)); return k * k * (3 - 2 * k)
def add(*poses):
    out = {}
    for p in poses:
        for b, q in p.items():
            o = out.setdefault(b, {})
            for k, v in q.items(): o[k] = tuple((x * y if k == 'stretch' else x + y) for x, y in zip(o.get(k, (1, 1, 1) if k == 'stretch' else (0, 0, 0)), v))
    return out
def child(o, name): return [k for k in o.children if plain(k) == name]

def otter(P):
    a, b, h = P['all'], P['body'], P['head']; r, l = P['arm']; r.rotation_euler = P['hold']; tail = child(P['wag'], 'tail')[0]; W = lambda o, p: tuple((a.matrix_world.inverted() @ o.matrix_world) @ Vector(p))
    bpy.context.view_layer.update(); joints = {b: 'body', h: 'head', P['tail']: 'scarf_tail', next(k for k in b.children if plain(k) == 'base_hand'): 'shell'}
    eyes = {s: [k for n in ('eye', 'glint') for k in child(h, n) if (k.location.x > 0) == (s == 'l')] for s in 'lr'}
    for s, os_ in eyes.items(): joints.update({k: 'eye_' + s for k in os_})
    for s, e in zip('rl', sorted(child(h, 'ear'), key=lambda o: o.location.x)): joints[e] = 'ear_' + s
    for k in child(h, 'inner ear'): joints[k] = 'ear_l' if k.location.x > 0 else 'ear_r'
    bones = {'body': (W(b, (0, 0, 1)), 'root'), 'head': (W(h, (0, 0, 0)), 'body'), 'scarf_tail': (W(P['tail'], (0, 0, 0)), 'body'), 'shell': (W(b, (-1.75, -5.45, 4.35)), 'body'),
             'eye_l': (W(h, (2.25, -4.4, 5.2)), 'head'), 'eye_r': (W(h, (-2.25, -4.4, 5.2)), 'head'), 'ear_l': (W(h, (4.0, .2, 7.2)), 'head'), 'ear_r': (W(h, (-4.0, .2, 7.2)), 'head')}
    arm = lambda s: [('arm_' + s, (0, 0, .2)), ('arm_%s_2' % s, (0, 0, -2.0)), ('arm_%s_3' % s, (0, 0, -3.6)), (0, 0, -4.7)]
    chains = {l: arm('l'), r: arm('r'), tail: [('tail', (0, 0, 0)), ('tail_2', (2.4, 0, -.4)), ('tail_3', (4.8, -.2, .2)), ('tail_4', (6.6, -.4, 1.8)), (7.4, -.4, 3.2)]}
    spots = {'head': ('head', W(h, (0, -.2, 9.0))), 'eyes': ('head', W(h, (0, -4.7, 5.2))), 'neck': ('body', W(b, (0, -.15, 8.45))), 'hand_l': ('arm_l_3', W(l, (0, -.6, -4.2))), 'hand_r': ('arm_r_3', W(r, (0, -.6, -4.2)))}
    R = Rig(P, bones, joints, chains, spots)
    def breathe(t, k=1): v = .018 * k * S(TAU * 2 * t); return {'body': dict(stretch=(1 - v / 2, 1 - v / 2, 1 + v))}
    def swish(t, n=1, k=1): return {'tail' + ('_%d' % i if i > 1 else ''): dict(turn=(0, .07 * k * S(TAU * n * t - i * .7), .17 * k * S(TAU * n * t - i * .7))) for i in range(1, 5)}
    def blink(t, *at): v = max(hump(t, x, x + .045) if x < t < x + .045 else 0 for x in at); return {'eye_' + s: dict(stretch=(1 + .1 * v, 1, 1 - .92 * v)) for s in 'lr'}
    def idle(t): return add(breathe(t), swish(t), blink(t, .22, .7, .76), {'head': dict(turn=(.03 * S(TAU * 2 * t), .05 * S(TAU * t), .2 * S(TAU * t))), 'ear_l': dict(turn=(0, .2 * hump(t, .4, .46), 0)), 'scarf_tail': dict(turn=(0, .05 * S(TAU * t), 0))})
    def wave(t):
        u = hold(t, .16, .82, .16); f = S(TAU * 4 * t) * u
        return add(breathe(t), swish(t, 2), {'arm_l': dict(turn=(-.3 * u, -1.3 * u, 0), move=(.5 * u, 0, .3 * u)), 'arm_l_2': dict(turn=(0, -.85 * u + .3 * f, 0)), 'arm_l_3': dict(turn=(0, -.1 * u + .35 * f, 0)), 'head': dict(turn=(0, -.10 * u, .1 * u)), 'body': dict(turn=(0, -.05 * u, 0))})
    def happy(t):
        j = abs(S(TAU * t)); d = 1 - j
        return add(swish(t, 3, 1.6), {'root': dict(move=(0, 0, 1.7 * j)), 'body': dict(stretch=(1 + .05 * d - .025, 1 + .05 * d - .025, 1 - .09 * d + .045)), 'arm_l': dict(turn=(-.2, -.9 * j, 0)), 'arm_l_2': dict(turn=(0, -.4 * j, 0)), 'shell': dict(move=(0, -.1 * j, .25 * j)),
                   'head': dict(turn=(-.10 * j, .09 * S(TAU * t), 0)), 'eye_l': dict(stretch=(1.1, 1, .45)), 'eye_r': dict(stretch=(1.1, 1, .45))})
    def walk(t):
        w = S(TAU * t); return add(swish(t, 1, 1.4), {'root': dict(move=(0, 0, .5 * abs(w))), 'body': dict(turn=(0, .10 * w, .10 * w)), 'head': dict(turn=(0, -.12 * w, -.08 * w)), 'arm_l': dict(turn=(-.30 * w, -.12, 0)), 'arm_l_2': dict(turn=(-.2 * abs(w), 0, 0)), 'scarf_tail': dict(turn=(0, -.15 * w, 0))})
    def special(t):   # brings a paw round and cracks its shell, then is delighted
        u = hold(t, .16, .62, .14); k = abs(S(TAU * 1.5 * (t - .2) / .42)) if .2 < t < .62 else 0; g = hold(t, .76, .92, .08)
        return add(breathe(t), swish(t, 2, 1 + g), {'arm_l': dict(turn=(-.75 * u, .30 * u, -.35 * u), move=(-2.6 * u, -2.0 * u, -.5 * u)), 'arm_l_2': dict(turn=(-.35 * u - .25 * k, .75 * u - .25 * k, -.5 * u)), 'arm_l_3': dict(turn=(0, .3 * u, 0)), 'shell': dict(move=(-.12 * k, 0, 0), turn=(0, -.10 * k, 0)),
                   'head': dict(turn=(.22 * u - .12 * g, 0, -.16 * u)), 'root': dict(move=(0, 0, .8 * g)), 'eye_l': dict(stretch=(1, 1, 1 - .5 * g)), 'eye_r': dict(stretch=(1, 1, 1 - .5 * g))})
    for n, s, f in (('idle', 4, idle), ('wave', 2, wave), ('happy', 1, happy), ('walk', .8, walk), ('special', 2.8, special)): R.clip(n, s, f)
    return R

def crab(P):
    a, b, h = P['all'], P['body'], P['head']; W = lambda o, p: tuple((a.matrix_world.inverted() @ o.matrix_world) @ Vector(p)); bpy.context.view_layer.update()
    top = -8.5 * STYLE['trunk'] / STYLE['head']; joints = {b: 'body', h: 'head', P['tail']: 'scarf_tail'}; bones = {'body': (W(b, (0, 0, 2)), 'root'), 'head': (W(h, (0, 0, top + 3)), 'body'), 'scarf_tail': (W(P['tail'], (0, 0, 0)), 'body')}; chains = {}
    for s, sx, c in (('l', 1, P['arm'][1]), ('r', -1, P['arm'][0])):
        joints[c] = 'arm_%s_2' % s; bones['arm_%s_2' % s] = (W(c, (sx * 2.0, -.4, 1.8)), 'arm_' + s)
        chains[child(c, 'claw arm')[0]] = [('arm_' + s, (-sx * .6, 0, -.6)), ('arm_%s_2' % s, (sx * 2.0, -.4, 1.5)), (sx * 2.0, -.4, 2.2)]
        for p in child(c, 'pincer'): i = 'in' if (p.location.x - sx * 2.1) * sx < 0 else 'out'; joints[p] = 'pinch_%s_%s' % (i, s); bones[joints[p]] = (W(p, (0, 0, -.4)), 'arm_%s_2' % s)
        bones['eye_' + s] = (W(h, (sx * 2.1, -1.45, top + 10.2)), 'head')
        for n in ('stalk', 'eyeball', 'eye', 'glint'):
            for k in child(h, n):
                if (sum((k.matrix_local @ Vector(q))[0] for q in k.bound_box) > 0) == (sx > 0): joints[k] = 'eye_' + s
    for i, k in enumerate(child(b, 'leg')):
        s, sx, n = ('r', -1, i) if i < 3 else ('l', 1, i - 3); dy, r = ((-1.2, 1), (.4, 1.12), (1.8, 1.0))[n]
        chains[k] = [('leg_%s%d' % (s, n + 1), (sx * 4.0, dy, 4.0)), ('leg_%s%d_2' % (s, n + 1), (sx * 6.7 * r, dy, 4.5 - n * .2)), (sx * 7.6 * r, dy - .5, .2)]
    spots = {'head': ('head', W(h, (0, -.4, top + 11.0))), 'eyes': ('head', W(h, (0, -2.6, top + 13.2))), 'neck': ('body', W(b, (0, -3.6, 4.3))), 'hand_l': ('arm_l_2', W(P['arm'][1], (2.1, -.6, 5.4))), 'hand_r': ('arm_r_2', W(P['arm'][0], (-2.1, -.6, 5.4)))}
    R = Rig(P, bones, joints, chains, spots); SIDES = (('l', 1), ('r', -1))
    def snap(s, k): x = 1 if s == 'l' else -1; return {'pinch_in_' + s: dict(turn=(0, x * .42 * k, 0)), 'pinch_out_' + s: dict(turn=(0, -x * .42 * k, 0))}   # closes at 1, wide open at -1
    def legs(t, k=1, n=1):
        out = {}
        for s, x in SIDES:
            for i in (1, 2, 3): v = TAU * (n * t + i / 3 + (0 if x > 0 else .5)); out['leg_%s%d' % (s, i)] = dict(turn=(0, -x * .26 * k * max(0, S(v)) + .16 * k * math.cos(v), 0)); out['leg_%s%d_2' % (s, i)] = dict(turn=(0, x * .3 * k * max(0, S(v)), 0))
        return out
    def stalks(t, k=1): return {'eye_' + s: dict(turn=(.05 * k * S(TAU * t + x), .13 * k * S(TAU * t + x * .9), 0)) for s, x in SIDES}
    def duck(t, *at): v = max(hump(t, q, q + .07) if q < t < q + .07 else 0 for q in at); return {'eye_' + s: dict(stretch=(1, 1, 1 - .45 * v), move=(0, 0, -.7 * v)) for s, _ in SIDES}   # its blink: the eyes pop down
    def idle(t): return add(stalks(t), duck(t, .3, .78), snap('l', .5 * hump(t, .5, .56) + .5 * hump(t, .58, .64)), {'head': dict(stretch=(1 + .01 * S(TAU * 2 * t), 1, 1 - .018 * S(TAU * 2 * t))), 'arm_l': dict(turn=(0, .07 * S(TAU * t), 0)), 'arm_r': dict(turn=(0, .07 * S(TAU * t + 1), 0)), 'scarf_tail': dict(turn=(0, .05 * S(TAU * t), 0))})
    def wave(t):   # up with one big claw, snapping hello
        u = hold(t, .16, .84, .16); return add(stalks(t, 1 + u), snap('l', u * S(TAU * 4 * t)), {'arm_l': dict(turn=(0, .05 * u, 0), move=(.3 * u, 0, 1.4 * u)), 'arm_l_2': dict(turn=(0, .12 * u + .3 * u * S(TAU * 2 * t), 0)), 'arm_r': dict(turn=(0, -.25 * u, 0)), 'body': dict(turn=(0, .07 * u, 0)), 'head': dict(turn=(0, .03 * u, 0))})
    def happy(t):
        j = abs(S(TAU * t)); return add(snap('l', S(TAU * 4 * t)), snap('r', S(TAU * 4 * t)), stalks(t * 2 % 1, 1.6), {'root': dict(move=(0, 0, 1.3 * j)), 'arm_l': dict(turn=(0, -.35 * j, 0), move=(0, 0, .9 * j)), 'arm_r': dict(turn=(0, .35 * j, 0), move=(0, 0, .9 * j)), 'head': dict(stretch=(1 + .05 * (1 - j), 1, 1 - .08 * (1 - j)))}, {'leg_%s%d_2' % (s, i): dict(turn=(0, x * .3 * j, 0)) for s, x in SIDES for i in (1, 2, 3)})
    def walk(t): return add(legs(t, 1.5), stalks(t), {'root': dict(move=(0, 0, .25 * abs(S(TAU * 2 * t)))), 'body': dict(turn=(0, .05 * S(TAU * t), 0)), 'arm_l': dict(turn=(0, .12 * S(TAU * t), 0)), 'arm_r': dict(turn=(0, .12 * S(TAU * t), 0))})
    def special(t):   # drums its claws on the snow, left, right, left, right, then throws both up
        g = hold(t, .72, .9, .1); d = 1 - hold(t, .66, 1.2, .08) if t < .66 else 0; d *= min(1, t / .1); out = {}
        for s, x in SIDES: k = max(0, x * S(TAU * 4 * t / .66)) if t < .66 else 0; out = add(out, {'arm_' + s: dict(turn=(-.4 * d, x * (.75 * d - .35 * k * d - .15 * g), 0), move=(-x * .6 * d, -1.0 * d, -.4 * d + 1.0 * k * d + 1.2 * g)), 'arm_%s_2' % s: dict(turn=(-.3 * d, x * (1.35 * d - .5 * k * d), 0))}, snap(s, .8 * d - g))
        return add(out, stalks(t * 2 % 1), {'head': dict(turn=(.06 * d, .05 * d * S(TAU * 4 * t / .66), 0)), 'root': dict(move=(0, 0, .9 * g))})
    for n, s, f in (('idle', 4, idle), ('wave', 2, wave), ('happy', 1, happy), ('walk', .6, walk), ('special', 2.8, special)): R.clip(n, s, f)
    return R

def young(kind, rig, glow_='cyan', accent='amber'):
    for _ in animal(kind, kind, 0, glow_, accent, 0): pass
    return rig(BEARS[kind]), None
RIGS.update({'otter': lambda: young('otter', otter), 'crab': lambda: young('crab', crab)})
