#!/usr/bin/env python3
"""Checks the sounds of a build before anyone is asked to approve it (skill banada-release-check).

    python3 scripts/check_sounds.py SOUNDS_FOLDER [--approved FOLDER] [--mix app-mix.wav]

SOUNDS_FOLDER is what the build packs (`BANADA_SOUNDS`). It reports, for the clips in `client/sounds.txt`:
  1. clips that are missing;
  2. with --approved: clips that aren't byte for byte the approved ones (matched by their path);
  3. every sharp, bright start, worst first: a burst that rises within 4 ms, dies within 40 ms and is mostly
     above 3 kHz. --mix looks through a recording of the app itself, with the time of each one.
A number is a reason to listen, not a verdict: music and an "s" in a voice are on the list too, and a
clean list doesn't mean it sounds right.
Needs ffmpeg and numpy.
"""
import argparse
import concurrent.futures
import hashlib
import pathlib
import subprocess
import sys

import numpy as np

RATE = 32000
STEP = RATE // 1000  # one millisecond


def samples(path):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
        stdout=subprocess.PIPE, check=True).stdout
    return np.frombuffer(raw, dtype=np.float32)


def level(wave):
    """The loudness of each millisecond."""
    n = len(wave) // STEP
    return np.sqrt(np.mean(wave[: n * STEP].reshape(n, STEP) ** 2, axis=1) + 1e-12)


def cracks(wave):
    """(milliseconds, sharpness in dB, share above 3 kHz, level in dB) of each sharp, bright burst."""
    if len(wave) < STEP * 8:
        return []
    size = 1 << (len(wave) + RATE // 10 - 1).bit_length()
    spectrum = np.fft.rfft(wave, size)
    spectrum[: int(3000 * size / RATE)] = 0
    bright, whole = level(np.fft.irfft(spectrum, size)[: len(wave)]), level(wave)
    found, last = [], -100
    pad = np.concatenate([np.full(30, 1e-6), bright, np.full(41, 1e-6)])
    for at in np.flatnonzero(bright > 0.02):
        here = at + 30
        if bright[at] < pad[here - 5: here + 6].max() or at - last < 40:
            continue
        rise = 20 * np.log10(bright[at] / max(pad[here - 24: here - 3].mean(), 1e-4))
        fall = 20 * np.log10(bright[at] / max(pad[here + 25: here + 41].mean(), 1e-4))
        share = min(1.0, float(bright[at] / whole[at]) ** 2)
        if rise > 14 and fall > 12 and share > 0.4:
            found.append((int(at), min(rise, fall), share, 20 * np.log10(bright[at])))
            last = at
    return found


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("sounds", type=pathlib.Path)
    ask.add_argument("--approved", type=pathlib.Path)
    ask.add_argument("--mix", type=pathlib.Path)
    ask.add_argument("--top", type=int, default=12, help="clips to name in each folder")
    given = ask.parse_args()
    listed = pathlib.Path(__file__).resolve().parent.parent / "client" / "sounds.txt"
    names = [n.strip() for n in listed.read_text(encoding="utf-8").splitlines() if n.strip() and n[0] != "#"]
    missing = [n for n in names if not (given.sounds / n).is_file()]
    print(f"{len(names)} clips in client/sounds.txt, {len(missing)} missing", *missing, sep="\n  ")
    there = [n for n in names if n not in missing]
    if given.approved:
        same = lambda a, b: hashlib.sha256(a.read_bytes()).digest() == hashlib.sha256(b.read_bytes()).digest()
        unknown = [n for n in there if not (given.approved / n).is_file()]
        other = [n for n in there if n not in unknown and not same(given.sounds / n, given.approved / n)]
        print(f"{len(other)} differ from the approved clip", *other, sep="\n  ")
        print(f"{len(unknown)} have no approved clip to compare with", *unknown, sep="\n  ")
    worst = []
    with concurrent.futures.ThreadPoolExecutor() as many:
        heard = many.map(lambda name: cracks(samples(given.sounds / name)), there)
    for name, hits in zip(there, heard):
        if hits:
            top = max(hits, key=lambda h: h[3] + h[1] / 2)
            worst.append((top[3] + top[1] / 2, name, len(hits), top))
    worst.sort(reverse=True)
    print(f"{len(worst)} clips have a sharp, bright start. Listen to these, worst first in each folder:")
    for folder in sorted({name.split("/")[0] for _, name, _, _ in worst}):
        for _, name, count, (at, sharp, share, loud) in [w for w in worst if w[1].startswith(folder + "/")][: given.top]:
            print(f"  {name}: {count}, the worst at {at / 1000:.2f} s ({loud:.0f} dB, jumps {sharp:.0f} dB, {share:.0%} bright)")
    if given.mix:
        hits = cracks(samples(given.mix))
        print(f"{given.mix.name}: {len(hits)} sharp, bright starts")
        for at, sharp, share, loud in hits:
            print(f"  {at / 1000:.2f} s ({loud:.0f} dB, jumps {sharp:.0f} dB, {share:.0%} bright)")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
