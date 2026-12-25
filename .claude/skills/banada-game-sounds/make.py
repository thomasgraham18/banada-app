"""Igloo 21's big-win sounds. Our own notes made from nothing, plus Kenney's CC0 chip and card recordings.
python3 make.py  ->  app/*.ogg (what the table plays)"""
import numpy as np, subprocess, pathlib
R = 44100
HERE = pathlib.Path(__file__).resolve().parent
KEN = HERE.parent.parent / 'sounds/casino/kenney'
OUT = HERE / 'app'; OUT.mkdir(exist_ok=True)
rng = np.random.default_rng(21)

def load(name, rate=1.0):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', str(KEN / f'{name}.ogg'), '-af', f'asetrate={int(R * rate)},aresample={R}', '-ac', '1', '-ar', str(R), '-f', 'f32le', '-'], capture_output=True, check=True).stdout
    y = np.frombuffer(raw, np.float32).astype(float); return y / np.abs(y).max()
def band(y, lo, hi):  # a soft band-pass
    f = np.fft.rfftfreq(len(y) * 2, 1 / R); F = np.fft.rfft(y, len(y) * 2)
    return np.fft.irfft(F / np.sqrt(1 + (f / hi) ** 6) * (1 / np.sqrt(1 + (lo / np.maximum(f, 1e-3)) ** 6)))[:len(y)]
def T(sec): return np.arange(int(R * sec)) / R
def struck(freq, sec, partials, bright=1.0, attack=.0015):
    """A struck bar: each partial rings on its own and the high ones die first."""
    t = T(sec); y = np.zeros(len(t))
    for ratio, amp, tau in partials:
        f = freq * ratio
        if f < 15000: y += amp * (bright if ratio > 1 else 1) * np.sin(2 * np.pi * f * t + rng.uniform(0, .5)) * np.exp(-t / tau)
    return y * np.minimum(1, t / attack) * np.minimum(1, (sec - t) / (sec * .45))  # it always rings out, never cut
# Ice on wood: a marimba's body with a thin glassy top.
ICE = [(1, 1, .16), (2.0, .16, .10), (3.98, .30, .035), (5.6, .10, .05), (9.1, .06, .02)]
BELL = [(1, 1, .9), (2.0, .35, .6), (2.99, .22, .4), (4.1, .12, .25), (5.4, .06, .15)]
hz = lambda midi: 440 * 2 ** ((midi - 69) / 12)
def place(out, y, at, gain):
    i = int(at * R); n = min(len(y), len(out) - i)
    if n > 0: out[i:i + n] += y[:n] * gain
def soft(y, drive=1.0): return np.tanh(y * drive) / np.tanh(drive)
def fade(y, sec=.02):
    n = int(sec * R); y = y.copy(); y[-n:] *= np.linspace(1, 0, n); return y
def room(y, sec=.9, wet=.2, seed=5):
    """The igloo: a short, round echo with no hard edges."""
    g = np.random.default_rng(seed); n = int(R * sec); ir = band(g.standard_normal(n), 180, 3200) * np.exp(-np.arange(n) / R / (sec / 5))
    ir /= np.sqrt((ir ** 2).sum()); m = len(y) + n
    out = np.fft.irfft(np.fft.rfft(y, m) * np.fft.rfft(ir, m), m) * wet
    out[:len(y)] += y; return out
def save(name, y, peak, q='5'):
    y = fade(y); y = y / np.abs(y).max() * peak
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', '1', '-ar', str(R), '-i', '-', '-c:a', 'libvorbis', '-q:a', q, str(OUT / f'{name}.ogg')], input=y.astype(np.float32).tobytes(), check=True)
    print(f'{name:12} {len(y) / R:.2f}s')

# ---- The count: 20 steps up C major pentatonic from C3, a chip under each note.
STEPS = [48 + 12 * (i // 5) + [0, 2, 4, 7, 9][i % 5] for i in range(20)]
lays = [load(f'chip-lay-{k}') for k in (1, 2, 3)] + [load(f'chips-stack-{k}') for k in (2, 5, 6)]
for i, m in enumerate(STEPS):
    y = np.zeros(int(R * .5)); up = i / 19
    place(y, struck(hz(m), .5, ICE, bright=1 - .55 * up), 0, .55 - .20 * up)      # higher is gentler, so it never gets shrill
    place(y, struck(hz(m) * (.5 if m > 59 else 1), .3, [(1, 1, .09)]), 0, .32)                        # some wood beneath
    place(y, band(lays[i % len(lays)], 250, 5200), 0, .55)
    save(f'tick-{i + 1:02d}', room(y, .5, .10, i), .62)

# ---- The landing. `size` 1: a good win. 2: big. 3: the number is on fire.
def landing(size):
    sec = [0, 1.1, 1.9, 2.8][size]; y = np.zeros(int(R * sec)); t = T(sec)
    f = 46 + 70 * np.exp(-t / .035)
    thud = np.sin(2 * np.pi * np.cumsum(f) / R) * np.exp(-t / [0, .10, .22, .38][size]) * np.minimum(1, t / .002)
    place(y, soft(thud, 1.6), 0, [0, .5, .95, 1.1][size])
    place(y, band(rng.standard_normal(int(R * .25)), 60, 900) * np.exp(-T(.25) / .04), 0, .12 * size)
    for k, (n, at) in enumerate([('chips-collide-2', 0), ('chips-collide-4', .045), ('chips-stack-3', .11), ('chips-handle-5', .16)][:1 + size]):
        place(y, band(load(n), 200, 6000), at, [.55, .45, .4, .35][k])
    chord = [[], [72, 76, 79], [48, 60, 67, 72, 76, 79], [36, 48, 55, 60, 64, 67, 72, 76, 83]][size]
    for k, m in enumerate(chord): place(y, struck(hz(m), sec, BELL, .8), .012 * k, .20 if m > 50 else .30)
    if size == 3:  # it catches: air rushing in, then settling
        n = int(R * 1.6); s = np.arange(n) / R; air = rng.standard_normal(n)
        whoosh = band(air, 90, 700) * (1 - np.exp(-s / .10)) * np.exp(-s / .42)
        place(y, whoosh / np.abs(whoosh).max(), 0, .55)
    return soft(room(y, 1.4, .14 + .05 * size), 1.15)
for s, name in ((1, 'land-good'), (2, 'land-big'), (3, 'land-huge')): save(name, landing(s), [0, .6, .8, .9][s])

# ---- The number burning: a loop of low flame and small cracks.
n = int(R * 3); s = np.arange(n + R // 2) / R
flame = band(rng.standard_normal(len(s)), 70, 420); flame *= .75 + .25 * np.interp(s, np.arange(0, 5, .12), rng.uniform(0, 1, 42)); flame /= np.abs(flame).max()
cracks = np.zeros(len(s))
for at in np.cumsum(rng.exponential(.085, 45)):
    k = int(R * .02); place(cracks, band(rng.standard_normal(k), 500, 2000) * np.exp(-np.arange(k) / R / .005) * np.minimum(1, np.arange(k) / R / .0015), at, rng.uniform(.03, .13))  # embers, never a snap
fire = flame * .5 + cracks; h = R // 2; a = np.linspace(0, np.pi / 2, h)
loop = fire[:n].copy(); loop[:h] = loop[:h] * np.sin(a) + fire[n:n + h] * np.cos(a); loop *= .5 / np.abs(loop).max()
subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', '1', '-ar', str(R), '-i', '-', '-c:a', 'libvorbis', '-q:a', '4', str(OUT / 'burn-loop.ogg')], input=loop.astype(np.float32).tobytes(), check=True)

# ---- The slow flip.
def heart():
    y = np.zeros(int(R * .55))
    for at, g, f in ((0, 1, 52), (.21, .65, 46)):
        t = T(.22); place(y, np.sin(2 * np.pi * np.cumsum(f + 26 * np.exp(-t / .02)) / R) * np.exp(-t / .065) * np.minimum(1, t / .006), at, g)
        place(y, np.sin(2 * np.pi * np.cumsum(3.6 * f + 60 * np.exp(-t / .02)) / R) * np.exp(-t / .02) * np.minimum(1, t / .006), at, g * .16)
        place(y, np.sin(2 * np.pi * np.cumsum(2.1 * f + 40 * np.exp(-t / .02)) / R) * np.exp(-t / .03) * np.minimum(1, t / .006), at, g * .4)  # so small speakers have it too
    return y
save('heart', heart(), .85)
# No swish followed by a crack anywhere here: that is a whip (Thomas heard one in the first version).
g = np.random.default_rng(4); t = T(.6); lift = band(g.standard_normal(len(t)), 220, 1300) * np.sin(np.pi * np.minimum(1, t / .6)) ** 1.6 * (.8 + .2 * np.sin(2 * np.pi * 9 * t))
save('card-lift', lift, .16)                                                          # the card leaving the felt: a breath, no edge
snap = np.zeros(int(R * .34)); lay = load('card-place-2'); hit = int(np.abs(lay).argmax()) - int(.004 * R); lay = lay[max(0, hit):]
place(snap, band(lay, 120, 1900) * np.minimum(1, np.arange(len(lay)) / R / .003), 0, .8)  # laid down flat, starting at the touch
t = T(.2); place(snap, np.sin(2 * np.pi * (68 + 36 * np.exp(-t / .02)).cumsum() / R) * np.exp(-t / .055) * np.minimum(1, t / .003), 0, .6); save('card-snap', snap, .6)

# ---- One beat of the heart (the chips thump to the same beat), and a rare hand's three notes.
t = T(.34); beat = np.zeros(len(t))
for ratio, amp, tau in ((1, 1, .075), (2.1, .45, .035), (3.8, .16, .018)): beat += amp * np.sin(2 * np.pi * np.cumsum((52 + 28 * np.exp(-t / .02)) * ratio) / R) * np.exp(-t / tau)
save('thump', beat * np.minimum(1, t / .006), .85)
rare = np.zeros(int(R * 1.7))
for k, (m, at) in enumerate(((67, 0), (72, .13), (76, .26))):
    place(rare, struck(hz(m), 1.3, BELL, .8), at, .5); place(rare, struck(hz(m - 12), .6, ICE), at, .4)
save('rare', room(rare, 1.2, .25), .5)
