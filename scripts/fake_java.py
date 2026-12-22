#!/usr/bin/env python3
"""A pretend Java for a made-up Minecraft server (`ui_test.py --pack`): it
answers `-version`, then "starts" the server in the folder it is run in: says
"Done" and waits for `stop`. In that folder, `start-seconds` holds how long
starting takes, and a mod with "crasher" in its name makes it fail to start.
"""

import sys
import time
from pathlib import Path


def say(line):
    print(f"[{time.strftime('%H:%M:%S')}] [Server thread/INFO]: {line}", flush=True)


def main():
    if "-version" in sys.argv:
        print('openjdk version "25.0.1" 2025-10-21', file=sys.stderr)
        return 0
    say("Starting the pretend server")
    wait = Path("start-seconds")
    time.sleep(float(wait.read_text()) if wait.exists() else 1.0)
    mods = sorted(p.name for p in Path("mods").glob("*.jar"))
    say(f"Loading {len(mods)} mods")
    if any("crasher" in name for name in mods):
        say("Mod crasher failed to load: it crashes on purpose")
        return 1
    say('Done (1.0s)! For help, type "help"')
    for line in sys.stdin:
        if line.strip() == "stop":
            say("Stopping the server")
            return 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
