"""Builds, rigs and exports buddies without a Blender window (pip install bpy, Python 3.13).

    python rig_all.py <kit folder> <scripts folder, ...> <out folder> otter crab reindeer-grown

Loads the kit's s*.py in order, then rig_buddy.py and every buddies_*.py in the scripts folder. Each
buddies_*.py adds to RIGS: name -> a function giving (Rig, turn or None)."""
import sys, os, glob, bpy
kit, own, out, *names = sys.argv[1:]; G = {'bpy': bpy, 'RIGS': {}}; bpy.data.scenes[0].name = 'Banada buddies'
files = sorted(p for p in glob.glob(kit + '/s*.py') if not os.path.basename(p).startswith('s23')) + [own + '/rig_buddy.py', own + '/buddies_moves.py'] + sorted(p for p in glob.glob(own + '/buddies_*.py') if not p.endswith('_moves.py'))
for p in files: exec(compile(open(p, encoding='utf-8').read(), p, 'exec'), G)
G['stage'](); G['selves']()
for n in names or G['RIGS']:
    r, turn = G['RIGS'][n](); size = r.save(os.path.join(out, n + '.glb'), turn); r.close(); print('OK', n, size // 1024, 'KB', flush=True)
    for o in list(bpy.data.objects): bpy.data.objects.remove(o)
