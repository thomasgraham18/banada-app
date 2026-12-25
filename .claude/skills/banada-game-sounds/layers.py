"""Two quiet layers over the song that come in as the stakes rise: four bars at 75 bpm, exactly 12.8 s, all our own notes.
layer-pulse: a soft drum and a brushed shaker (two top bets riding). layer-ice: small ice notes, C E G only (three)."""
import numpy as np, subprocess, pathlib
R = 44100; N = int(12.8 * R); H = pathlib.Path(__file__).resolve().parent; rng = np.random.default_rng(8); BEAT = .8
def put(out, y, at, g, pan=0):
    i = np.arange(len(y)) + int(at * R); a = (pan + 1) * np.pi / 4       # wraps, so the loop has no seam
    np.add.at(out[:, 0], i % N, y * g * np.cos(a) * 1.41); np.add.at(out[:, 1], i % N, y * g * np.sin(a) * 1.41)
def drum():
    t = np.arange(int(.42 * R)) / R; f = 52 + 60 * np.exp(-t * 38); return np.sin(2 * np.pi * np.cumsum(f) / R) * np.exp(-t * 9) * np.minimum(1, t / .004) * np.minimum(1, (.42 - t) / .1)
def brush(sec):
    n = int(sec * R); F = np.fft.rfft(rng.normal(size=n)); f = np.fft.rfftfreq(n, 1 / R); F *= np.exp(-((np.log2(np.maximum(f, 1) / 3200)) ** 2) / .5)
    y = np.fft.irfft(F, n); t = np.arange(n) / R; y *= np.minimum(1, t / .018) * np.exp(-t * 26); return y / np.abs(y).max()
def ice(f):
    t = np.arange(int(1.5 * R)) / R; y = np.sin(2 * np.pi * f * t) * np.exp(-t * 3.6) + .22 * np.sin(2 * np.pi * f * 2.0 * t) * np.exp(-t * 7) + .06 * np.sin(2 * np.pi * f * 3.9 * t) * np.exp(-t * 16)
    return y * np.minimum(1, t / .003) * np.minimum(1, (1.5 - t) / .3)
def save(name, y, rms):
    y *= rms / np.sqrt((y ** 2).mean()); print(name, 'peak', round(float(np.abs(y).max()), 2))
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', '2', '-ar', str(R), '-i', '-', '-c:a', 'libvorbis', '-q:a', '3', str(H / f'app/{name}.ogg')], input=y.astype(np.float32).tobytes(), check=True)
p = np.zeros((N, 2))
for b in range(16):
    if b % 4 in (0, 2): put(p, drum(), b * BEAT, 1)
    if b % 8 == 7: put(p, drum(), (b + .5) * BEAT, .55)
    for k, g in ((0, .10), (.5, .19)): put(p, brush(.2), (b + k) * BEAT + rng.uniform(0, .006), g * rng.uniform(.8, 1.1), .3 if k else -.3)
save('layer-pulse', p, .07)
C, E_, G = 261.63, 329.63, 392.0; a = np.zeros((N, 2)); line = [C, G, 2 * C, E_ * 2, 2 * C, G, E_, G]
for i in range(32):
    f = line[i % 8] * (2 if i in (27, 28, 29) and line[i % 8] < 500 else 1)
    for echo, g in ((0, 1), (.6, .3), (1.2, .12)): put(a, ice(f), i * BEAT / 2 + echo, g * (.95 if i % 4 == 0 else .7) * rng.uniform(.9, 1.1), (.45 if i % 2 else -.45) * (1 - 2 * (echo == .6)))
save('layer-ice', a, .06)
