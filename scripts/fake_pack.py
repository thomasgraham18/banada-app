"""A made-up Minecraft pack for Admin's screens (`ui_test.py start admin
--pack`): a published version friends have, a Prism instance that moved on
(new, updated and removed mods, changed files), a server folder with the old
mods, and the link between them. Everything is under the scratch folder.
"""

import hashlib
import json
import shutil
import zipfile
from pathlib import Path

PACK = "banada"
NAME = "Banada 26.4 Fabric"
# (id, name, old version, new version, only for players' games)
NEW = [("farmersdelight", "Farmer's Delight", "3.6.32"), ("refurbished", "Refurbished Furniture", "1.0.26"),
       ("framework", "Framework", "0.14.6"), ("buddies", "Banada Buddies", "0.6.0"),
       ("names", "Banada Names", "1.0.1"), ("furniturefix", "Furniture fix", "1.0.0")]
UPDATED = [("ae2", "Applied Energistics 2", "2", "4", False),
           ("flux", "Flux Networks", "7.2.1.3+mc26.4-fabric.build.118", "7.2.8.6+mc26.4-fabric.build.142", False),
           ("skinkium", "Tung and Skinkium", "1.1.1", "1.1.2", False), ("paxels", "Paxels", "1.2.1", "1.2.2", False),
           ("power", "Power balance", "1.0.0", "1.0.2", False), ("cable", "Cable flow", "1.0.0", "1.0.2", False),
           ("growth", "Growth", "1.2.1", "1.2.3", False), ("notes", "Notes", "0.2.2", "0.2.3", True),
           ("appleskinfix", "AppleSkin JEI fix", "1.0.0", "1.0.2", True)]
REMOVED = [("oldtrees", "Old Trees", "2.3.0"), ("waystones", "Waystones", "21.1.4")]
FILLERS = 150


def jar(folder, mod, name, version, client=False):
    folder.mkdir(parents=True, exist_ok=True)
    meta = {"id": mod, "name": name, "version": version, "environment": "client" if client else "*"}
    path = folder / f"{mod}-{version}.jar"
    with zipfile.ZipFile(path, "w") as z:
        # A fixed date, so the same mod is the same bytes everywhere.
        z.writestr(zipfile.ZipInfo("fabric.mod.json", (2026, 1, 1, 0, 0, 0)), json.dumps(meta))
    return path


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def mods(folder, which):
    """The mods as they were ("old") or are now in Prism ("new")."""
    for n in range(FILLERS):
        jar(folder, f"filler{n:03}", f"Filler mod {n:03}", "1.0.0", n % 15 == 0)
    for mod, name, old, new, client in UPDATED:
        jar(folder, mod, name, old if which == "old" else new, client)
    for mod, name, version in (REMOVED if which == "old" else NEW):
        jar(folder, mod, name, version)


def game_files(game, which):
    write(game / "options.txt", "keys")
    for n in range(8):
        write(game / f"config/shared{n}.toml", f"value = {n if which == 'old' or n > 3 else n + 1}\n")
    write(game / "config/ftbquests/quests/data.snbt", f"version: {1 if which == 'old' else 2}\n")
    if which == "new":
        for n in range(12):
            write(game / f"config/ftbquests/quests/chapters/chapter{n}.snbt", f"chapter: {n}\n")


def instance(root, which):
    write(root / "mmc-pack.json", json.dumps({"formatVersion": 1, "components": [
        {"uid": "net.minecraft", "version": "26.4"}, {"uid": "net.fabricmc.fabric-loader", "version": "0.20.1"}]}))
    write(root / "instance.cfg", "[General]\nname=" + NAME + "\n")
    mods(root / "minecraft/mods", which)
    game_files(root / "minecraft", which)


def publish_old(workspace):
    """The pack as friends have it (publish after this)."""
    game = workspace / "mock/minecraft"
    if not (game / "game.json").exists():
        write(game / "game.json", json.dumps({"name": "Minecraft"}))
    pack = game / PACK
    shutil.rmtree(pack, ignore_errors=True)
    instance(pack / "INSTANCE", "old")
    write(pack / "pack.json", json.dumps({"name": NAME, "experience": "minecraft", "server": "mc.example.com",
                                          "next_version": "2.0.11", "author": "Sam & Claude"}))


def seed(scratch, workspace):
    """The Prism instance, the server and the link. Returns the server folder."""
    prism = scratch / "prism"
    server = scratch / "server"
    shutil.rmtree(prism, ignore_errors=True)
    shutil.rmtree(server, ignore_errors=True)
    mine = prism / "instances/Banada"
    instance(mine, "new")
    write(mine / "instance.cfg", "[General]\nname=" + NAME + "\nExportVersion=2.0.11\nExportAuthor=Sam & Claude\n")

    write(server / "eula.txt", "eula=true\n")
    write(server / "server.properties", "level-name=world\nmotd=Pretend server\n")
    write(server / "fabric-server-mc.26.4-loader.0.20.1-launcher.1.1.0.jar", "not a real jar")
    write(server / "world/level.dat", "a made-up world")
    for n in range(3):
        write(server / f"config/shared{n + 4}.toml", "value = 99\n")
    synced, dests = {}, {}
    old = workspace / f"mock/minecraft/{PACK}/INSTANCE/minecraft/mods"
    (server / "mods").mkdir(parents=True)
    client_only = {m for m, *_, c in UPDATED if c} | {f"filler{n:03}" for n in range(0, FILLERS, 15)}
    for path in sorted(old.glob("*.jar")):
        mod = path.name.rsplit("-", 1)[0]
        if mod in client_only:
            dests[f"id:{mod}"] = "friends"
            continue
        shutil.copy(path, server / "mods" / path.name)
        dests[f"id:{mod}"] = "both"
        synced[f"id:{mod}"] = {"sha256": hashlib.sha256(path.read_bytes()).hexdigest(), "enabled": True}
    jar(server / "mods", "permissions", "Permissions", "1.0.0")
    link = {"instance": str(mine), "server": str(server), "mods": dests, "synced": synced,
            "version": "2.0.11", "author": "Sam & Claude"}
    write(workspace / f"prism-links/{PACK}.json", json.dumps(link, indent=1))
    return server
