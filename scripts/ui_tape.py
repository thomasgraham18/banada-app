#!/usr/bin/env python3
"""One recording of what the app played in a UI test (client/src/services/sound/tape.rs).

    python3 scripts/ui_tape.py focus      # once the app is up: music, rooms and voices only play in the window in use
    python3 scripts/ui_tape.py <tape folder> <out.wav> [from seconds] [to seconds]

Needs numpy. Every sound lies at the moment the app started it, at the app's own volume;
nothing is added, cleaned or evened out."""
import ctypes
import ctypes.util
import sys
import wave
from pathlib import Path

import numpy as np

RATE = 44100


def sound(folder, name, rate, channels):
    raw = np.fromfile(folder / name, "<i2")
    raw = raw[: len(raw) // channels * channels].reshape(-1, channels).astype(np.float32) / 32768
    raw = np.repeat(raw, 2, 1) if channels == 1 else raw
    if rate == RATE or not len(raw):
        return raw
    at = np.arange(int(len(raw) * RATE / rate)) * rate / RATE
    return np.stack([np.interp(at, np.arange(len(raw)), raw[:, c]) for c in (0, 1)], 1).astype(np.float32)


def focus():
    """Give the app's window the keyboard, as no window manager does it on a bare Xvfb."""
    x = ctypes.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
    x.XOpenDisplay.restype = ctypes.c_void_p
    display = ctypes.c_void_p(x.XOpenDisplay(None))
    if not display:
        sys.exit("no display")
    x.XDefaultRootWindow.restype = ctypes.c_ulong
    root, parent, children, n = x.XDefaultRootWindow(display), ctypes.c_ulong(), ctypes.POINTER(ctypes.c_ulong)(), ctypes.c_uint()
    x.XQueryTree(display, ctypes.c_ulong(root), ctypes.byref(ctypes.c_ulong()), ctypes.byref(parent), ctypes.byref(children), ctypes.byref(n))
    for window in children[: n.value]:
        name = ctypes.c_char_p()
        x.XFetchName(display, ctypes.c_ulong(window), ctypes.byref(name))
        if name.value and name.value.startswith(b"Banada"):
            x.XSetInputFocus(display, ctypes.c_ulong(window), 1, 0)
            x.XSync(display, 0)
            return print("in use:", name.value.decode())
    sys.exit("Banada's window isn't there")


def main():
    if sys.argv[1:] == ["focus"]:
        return focus()
    folder = Path(sys.argv[1])
    outputs = {}
    for line in (folder / "log.txt").read_text().splitlines():
        at, output, what, *more = line.split()
        outputs.setdefault(output, []).append((float(at), what, more))
    placed = []
    for events in outputs.values():
        for i, (at, what, more) in enumerate(events):
            if what != "play":
                continue
            name, rate, channels = more
            y = sound(folder, name, int(rate), int(channels))
            looped = next((e for e in events[i + 1:i + 2] if e[1] == "loop"), None)
            end = next((e[0] for e in events[i + 1:] if e[1] != "loop"), None)
            placed.append((at, y, looped and sound(folder, looped[2][0], int(rate), int(channels)), end))
    last = max(end or at + len(y) / RATE for at, y, _, end in placed)
    out = np.zeros((int(last * RATE) + 1, 2), np.float32)
    for at, y, looped, end in placed:
        start = int(at * RATE)
        room = (int(end * RATE) if end else len(out)) - start
        if looped is not None and room > len(y):
            y = np.concatenate([y] + [looped] * ((room - len(y)) // len(looped) + 1))
        y = y[:room]
        out[start:start + len(y)] += y[: len(out) - start]
    first = float(sys.argv[3]) if len(sys.argv) > 3 else 0
    until = float(sys.argv[4]) if len(sys.argv) > 4 else last
    out = out[int(first * RATE):int(until * RATE)]
    print(f"{len(out) / RATE:.1f} s, peak {np.abs(out).max():.2f}")
    with wave.open(sys.argv[2], "wb") as f:
        f.setnchannels(2)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes((np.clip(out, -1, 1) * 32767).astype("<i2").tobytes())


main()
