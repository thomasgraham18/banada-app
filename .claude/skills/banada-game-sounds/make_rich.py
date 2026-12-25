"""The richer set, next to the approved one (app/): the same climb and the same notes, in stereo, with
three takes of every tick so no two counts are the same, and more body on the landings.
python3 make_rich.py  ->  app-rich/*.ogg"""
import numpy as np, subprocess, pathlib, importlib.util, sys
HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('base', HERE / 'make.py'); b = importlib.util.module_from_spec(spec); spec.loader.exec_module(b)
R = b.R; OUT = HERE / 'app-rich'; OUT.mkdir(exist_ok=True); g = np.random.default_rng(2101)

def pan(y, at):  # -1 left .. 1 right, the same loudness all the way
    a = (at + 1) * np.pi / 4; return np.stack([y * np.cos(a), y * np.sin(a)], 1) * np.sqrt(2)
def put(out, y, at, gain):
    i = int(at * R); n = min(len(y), len(out) - i)
    if n > 0: out[i:i + n] += y[:n] * gain
def hall(y, sec, wet, seed):  # a different echo for each ear is what makes it wide
    n = int(R * sec); m = len(y) + n; out = np.zeros((m, 2)); q = np.random.default_rng(seed)
    for c in (0, 1):
        ir = b.band(q.standard_normal(n), 180, 3400) * np.exp(-np.arange(n) / R / (sec / 5)); ir /= np.sqrt((ir ** 2).sum())
        out[:, c] = np.fft.irfft(np.fft.rfft(y[:, c], m) * np.fft.rfft(ir, m), m) * wet
    out[:len(y)] += y; return out
def save(name, y, peak):
    n = int(.02 * R); y = y.copy(); y[-n:] *= np.linspace(1, 0, n)[:, None]; y *= peak / np.abs(y).max()
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', '2', '-ar', str(R), '-i', '-', '-c:a', 'libvorbis', '-q:a', '4', str(OUT / f'{name}.ogg')], input=y.astype(np.float32).tobytes(), check=True)

chips = [b.load(n) for n in ('chip-lay-1', 'chip-lay-2', 'chip-lay-3', 'chips-stack-2', 'chips-stack-5', 'chips-stack-6', 'chips-stack-1', 'chips-stack-4')]
for i, m in enumerate(b.STEPS):
    up = i / 19
    for take in range(3):
        y = np.zeros((int(R * .5), 2)); side = g.uniform(-.22, .22); f = b.hz(m) * 2 ** (g.uniform(-4, 4) / 1200)   # within 4 cents: alive, never out of tune
        ice = [(r * (1 if r == 1 else g.uniform(.997, 1.003)), a * (1 if r == 1 else g.uniform(.7, 1.3)), t * g.uniform(.9, 1.12)) for r, a, t in b.ICE]
        put(y, pan(b.struck(f, .5, ice, bright=1 - .55 * up), side), 0, .55 - .20 * up)
        put(y, pan(b.struck(f * (.5 if m > 59 else 1), .3, [(1, 1, .09)]), 0), 0, .34)
        chip = chips[(i * 3 + take * 5 + i // 4) % 8]; put(y, pan(b.band(chip, 250, 5200), -side), g.uniform(0, .006), .55 * g.uniform(.85, 1.1))
        save(f'tick-{i + 1:02d}-{"abc"[take]}', hall(y, .5, .13, i * 3 + take), .62)

def landing(size):
    sec = [0, 1.4, 2.4, 3.4][size]; y = np.zeros((int(R * sec), 2)); t = b.T(sec)
    boom = np.sin(2 * np.pi * np.cumsum(44 + 74 * np.exp(-t / .035)) / R) * np.exp(-t / [0, .10, .24, .40][size]) * np.minimum(1, t / .002)
    put(y, pan(b.soft(boom, 1.6), 0), 0, [0, .34, .70, .85][size])
    # The body: a wooden knock an octave and more above the boom, so small speakers feel it too.
    knock = sum(a * np.sin(2 * np.pi * np.cumsum(f + f * .5 * np.exp(-t / .012)) / R) * np.exp(-t / tau) for f, a, tau in ((98, 1, .11), (147, .6, .08), (220, .35, .05)))
    put(y, pan(knock * np.minimum(1, t / .002), 0), 0, .30 + .17 * size)
    put(y, pan(b.band(g.standard_normal(int(R * .25)), 60, 900) * np.exp(-b.T(.25) / .04), 0), 0, .12 * size)
    # Chips spill outward, left and right, and settle.
    spill = [('chips-collide-2', 0, 0), ('chips-collide-4', .045, -.5), ('chips-stack-3', .11, .5), ('chips-handle-5', .16, -.3), ('chips-collide-1', .24, .7), ('chip-lay-2', .42, -.7), ('chip-lay-3', .58, .6), ('chip-lay-1', .80, -.4)][:[0, 3, 5, 8][size]]
    for k, (n, at, side) in enumerate(spill): put(y, pan(b.band(b.load(n), 200, 6000), side), at, .55 * .86 ** k)
    chord = [[], [72, 76, 79], [48, 60, 67, 72, 76, 79], [36, 48, 55, 60, 64, 67, 72, 76, 83]][size]
    for k, m in enumerate(chord): # each note as two, a hair apart, one for each side
        for side, cents in ((-.6, -2.5), (.6, 2.5)): put(y, pan(b.struck(b.hz(m) * 2 ** (cents / 1200), sec, b.BELL, .8), side), .012 * k, .17 if m > 50 else .24)
    if size == 3:
        n = int(R * 1.8); s = np.arange(n) / R
        for side in (-.8, .8): w = b.band(g.standard_normal(n), 90, 700) * (1 - np.exp(-s / .10)) * np.exp(-s / .46); put(y, pan(w / np.abs(w).max(), side), 0, .34)
    return np.tanh(hall(y, 1.7, .16 + .05 * size, size) * 1.15)
for s, n in ((1, 'land-good'), (2, 'land-big'), (3, 'land-huge')): save(n, landing(s), [0, .50, .57, .63][s])
print(len(list(OUT.glob('*.ogg'))), 'files', sum(f.stat().st_size for f in OUT.glob('*.ogg')) // 1024, 'KB')
