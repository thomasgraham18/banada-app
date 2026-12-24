#!/usr/bin/env python3
"""A pretend Java for a made-up Minecraft server (`ui_test.py --pack`): it
answers `-version`, then "starts" the server in the folder it is run in: says
"Done" and waits for `stop`. In that folder, `start-seconds` holds how long
starting takes, and a mod with "crasher" in its name makes it fail to start.
A `players` file there names who is on (one a line). With a `memory-crash`
file it runs out of memory right after starting, once. It answers `list`,
`data get entity`, `tick query`, `help` and `save-all flush`.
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
    crash = Path("memory-crash")
    if crash.exists():
        crash.unlink()
        say("java.lang.OutOfMemoryError: Java heap space")
        return 1
    on = Path("players")
    players = on.read_text().split() if on.exists() else []
    for name in players:
        say(f"{name} joined the game")
    for line in sys.stdin:
        command = line.strip()
        words = command.split()
        if command == "stop":
            say("Stopping the server")
            return 0
        answer(command, words, players)
    return 0


def answer(command, words, players):
    """What the real server says to the few commands the app asks."""
    if command == "list":
        say(f"There are {len(players)} of a max of 10 players online: {', '.join(players)}")
    elif words[:3] == ["data", "get", "entity"] and len(words) == 5:
        if words[3] not in players:
            say("No entity was found")
        else:
            value = "17.0f" if words[4] == "Health" else "23"
            say(f"{words[3]} has the following entity data: {value}")
    elif command == "tick query":
        say("The game is running normally")
        say("Target tick rate: 20.0 per second.")
        say("Average time per tick: 12.5ms (Target: 50.0ms)")
    elif command == "help":
        for usage in ["/give <targets> <item> [<count>]", "/time (add|query|set)", "/weather (clear|rain|thunder)",
                      "/tp <destination>", "/summon <entity> [<pos>]", "/gamerule <rule> [<value>]"]:
            say(usage)
    elif command == "save-all flush":
        say("Saved the game")
    else:
        say(f"You said: {command}")


if __name__ == "__main__":
    sys.exit(main())
