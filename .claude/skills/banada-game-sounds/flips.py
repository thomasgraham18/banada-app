"""Five ways a card can turn, for Thomas to pick by number. Each has a lift (the slow part), a snap (it lands) and a turn (an everyday flip).
python3 flips.py -> flips/flip-N-{lift,snap,turn}.ogg and sample-8-five-flips.mp3"""
import numpy as np, subprocess, pathlib, sys
H = pathlib.Path(__file__).resolve().parent; src = (H / 'make.py').read_text()
exec(src[:src.index('# ---- The count')].replace('__file__', repr(str(H / 'make.py'))))
OUT = H / 'flips'; OUT.mkdir(exist_ok=True); g = np.random.default_rng(12)
def thud(f=64, drop=30, tau=.07, sec=.4): t = T(sec); return np.sin(2 * np.pi * np.cumsum(f + drop * np.exp(-t / .022)) / R) * np.exp(-t / tau) * np.minimum(1, t / .004)
def breath(sec, lo, hi, late=.75):  # air that swells and is held, with no edge
    t = T(sec); u = t / sec; env = np.where(u < late, (u / late) ** 2, np.cos((u - late) / (1 - late) * np.pi / 2) ** 2); return band(g.standard_normal(len(t)), lo, hi) * env
def mix(sec, *parts):
    y = np.zeros(int(R * sec))
    for p, at, k in parts: place(y, p / np.abs(p).max(), at, k)
    return y
def touch(name, rate, lo, hi, attack=.004):  # a recording from the moment it touches, without the swish before it
    y = load(name, rate); i = max(0, int(np.abs(y).argmax()) - int(.004 * R)); y = y[i:]; return band(y, lo, hi) * np.minimum(1, np.arange(len(y)) / R / attack)
note = lambda m, sec=.9, kit=ICE: struck(hz(m), sec, [(r, a, tau * 1.6) for r, a, tau in kit], .6, .003)
SETS = {
 # 6 is Thomas's pick: number 1's breath and thud, with the very card recording the deal uses, from its touch.
 6: (mix(.8, (breath(.8, 110, 700), 0, 1)), mix(.45, (touch('card-place-1', 1, 110, 4500, .0015), 0, 1), (thud(92, 40, .05), 0, .42), (thud(190, 60, .028), 0, .16))),
 1: (mix(.8, (breath(.8, 110, 420), 0, 1)), mix(.5, (thud(92, 40, .055), 0, 1), (thud(190, 60, .03), 0, .45), (band(g.standard_normal(3000), 80, 420) * np.exp(-np.arange(3000) / R / .02), 0, .4))),
 2: (mix(.9, (note(55), .05, .55), (note(60), .32, .7), (note(64), .58, .85)), room(mix(.9, (note(67), 0, .8), (note(60), 0, .7), (thud(65.4, 24, .06), 0, .5)), .8, .15)),
 3: (mix(.8, (breath(.8, 200, 900), 0, 1)), mix(.5, (touch('card-slide-1', .5, 90, 1300), 0, 1), (thud(70, 20, .04), 0, .35))),
 4: (mix(.9, (breath(.9, 90, 300), 0, 1), (struck(hz(48), .9, BELL, .4, .35), 0, .5)), room(mix(1.5, (thud(65.4, 40, .16, .9), 0, 1), (struck(hz(76), 1.4, BELL, .5, .006), .02, .16), (struck(hz(67), 1.4, BELL, .5, .006), 0, .2)), 1.2, .25)),
 5: (mix(.7, (breath(.7, 160, 700), 0, 1)), mix(.5, (touch('chip-lay-2', .8, 180, 2600), 0, 1), (thud(105, 30, .035), 0, .4)))}
if __name__ == '__main__':
    def rms(y): return np.sqrt((np.convolve(y ** 2, np.ones(2205) / 2205)).max())
    for n, (lift, snap) in SETS.items():   # the same loudness, so the pick is about the sound and not the volume
        for part, y, want in (('lift', lift, .075 if n == 2 else .035), ('snap', snap, .11 if n == 6 else .20), ('turn', snap[:int(.45 * R)], .11 if n == 6 else .20)):
            y = y * want / rms(y); save(f'flip-{n}-{part}', y, min(.9, np.abs(y).max()))
