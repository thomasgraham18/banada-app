"""The song at full length: 48 bars, 153.6 s, then it starts again without a seam.
It opens with the very bars Thomas approved (dreamy + warm bass). Everything after is the same two recordings in another order, so it drifts without ever becoming a new song:
A 12 bars as approved | B 12 bars, the bass song's own chords glow underneath | C 8 bars, the bass steps out | D 16 bars, it comes back and the glow returns."""
import numpy as np, subprocess
from blend_song import load, band, R, SCALE, BASS
BAR = 3.2; PH = int(12.8 * R); LEAD = int(.02 * R); X = int(.12 * R); N = PH * 12
dream, warm = load('song/raw-3-dreamy.mp3'), load('song/raw-2-bass.mp3')
at = lambda phrase: int(phrase * 12.8 * R) - LEAD
k = np.linspace(0, 1, X)[:, None]
def lay(src, order):   # four-bar phrases end to end, each join crossfaded just before the bar line, wrapping round
    out = np.zeros((N, src.shape[1]))
    for i, p in enumerate(order):
        a = at(p); y = np.zeros((PH + X, src.shape[1])); lo = max(a, 0); s = src[lo:a + PH + X]; y[lo - a:lo - a + len(s)] = s
        y[:X] *= k; y[-X:] *= 1 - k; j = (np.arange(PH + X) + i * PH) % N; out[j] += y
    return out
d = lay(dream, [2, 3, 4, 5, 1, 0, 4, 3, 2, 5, 1, 3])
d *= .1 / np.sqrt((dream[at(2):at(2) + 3 * PH] ** 2).mean())
order = [2, 3, 4, 5, 3, 4, 2, 4, 5, 3, 4, 2]
low = lay(band(warm.mean(1), 0, 170)[:, None], order)[:, 0]; ref = np.sqrt((low[:3 * PH] ** 2).mean()); b = low / ref
b += band(np.tanh(1.6 * b), 110, 420) * .35; b *= BASS / np.sqrt((b[:3 * PH] ** 2).mean())
glow = lay(np.stack([band(warm[:, c], 170, 900) for c in (0, 1)], 1), order); glow *= .024 / np.sqrt((glow ** 2).mean())
bars = np.arange(N) / R / BAR
b *= np.interp(bars, [0, 23, 24, 31, 32.5, 48], [1, 1, 0, 0, 1, 1]); glow *= np.interp(bars, [0, 11, 14, 22, 24, 39, 43, 46, 48], [0, 0, 1, 1, 0, 0, 1, 1, 0])[:, None]
out = SCALE * (d + b[:, None] + glow); print('peak', np.abs(out).max(), 'seconds', N / R)
out = np.where(np.abs(out) > .8, np.sign(out) * (.8 + .18 * np.tanh((np.abs(out) - .8) / .18)), out)
for name, y, q in (('song/long.ogg', out, '5'), ('/tmp/w/twice.wav', np.concatenate([out[-6 * R:], out[:6 * R]]), None)):
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'f32le', '-ac', '2', '-ar', str(R), '-i', '-', *(['-c:a', 'libvorbis', '-q:a', q] if q else []), name], input=y.astype(np.float32).tobytes(), check=True)
for n, a, z in (('A', 0, 12), ('B', 12, 24), ('C', 24, 32), ('D', 32, 48)):
    s = out[int(a * BAR * R):int(z * BAR * R)]; print(n, 'rms %.1f' % (20 * np.log10(np.sqrt((s ** 2).mean()))))
j = np.abs(np.diff(out[:, 0], prepend=out[-1, 0])); print('largest step at joins', [round(float(j[max(0, i * PH - X):i * PH + X].max()), 3) for i in range(12)], 'anywhere', round(float(j.max()), 3))
