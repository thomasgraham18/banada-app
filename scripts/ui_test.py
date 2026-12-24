#!/usr/bin/env python3
"""Open Banada or Banada Admin here and drive it: for looking at the screens.

    ui_test.py start client|admin [--fresh]   build, set up, launch
    ui_test.py start admin --pack             with a made-up Prism instance,
                                              linked pack and pretend server
    ui_test.py tree                           what is on screen, by name
    ui_test.py click <text> [--nth N]         exact names win over partial ones
    ui_test.py type <field> <text> [--replace]
    ui_test.py key <Key> [--ctrl] [--shift]
    ui_test.py scroll <points>                down is positive
    ui_test.py resize W H
    ui_test.py shot <file.png>
    ui_test.py do <command>                   client only: jump to a state
    ui_test.py tour [folder] [--pages a,b]    every page, both sizes, plain and zoomed
    ui_test.py stop

The app is a debug build with the `ui-testing` feature. Everything it keeps is
under target/ui-test/, and its site is on 127.0.0.1 with test keys. Runs on
Linux (which needs Xvfb when there is no display) and on Windows (where the
window is on your screen); standard library only.

Several can run at once. Give each its own, for every command of that run:

    BANADA_UI_TEST_SHIFT=20           its ports (steps of 10)
    BANADA_UI_TEST_SCRATCH=/tmp/ui-b  what it keeps (default target/ui-test)
    CARGO_TARGET_DIR=/path            where it builds (default this checkout's)
    BANADA_UI_TEST_OWN_DISPLAY=1      its own Xvfb even when DISPLAY is set

A checkout of its own (a git worktree) already has its own scratch and target
folder, so it needs only the shift. Without DISPLAY each starts its own Xvfb.
"""

import argparse
import json
import os
import re
import shutil
import signal
import socket
import struct
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fake_pack  # noqa: E402

REPO = Path(__file__).resolve().parent.parent
BASE = Path(os.environ.get("BANADA_UI_TEST_SCRATCH") or REPO / "target" / "ui-test").resolve()
STATE = BASE / "state.json"
WINDOWS = os.name == "nt"
# Where cargo builds to: a shared cache when the environment names one.
TARGET = Path(os.environ.get("CARGO_TARGET_DIR") or REPO / "target")
if not TARGET.is_absolute():
    TARGET = REPO / TARGET
EXE = ".exe" if WINDOWS else ""


def built(name):
    return TARGET / "debug" / f"{name}{EXE}"

# Runs side by side differ in this (see the top).
SHIFT = int(os.environ.get("BANADA_UI_TEST_SHIFT", "0"))
INSPECT = ("127.0.0.1", 5719 + SHIFT)
# Neither may be 8787: the real site's tunnel points there.
CLIENT_PORT = 8791 + SHIFT
# The made-up Seerr, Plex and picture server (scripts/fake_seerr.py).
SEERR_PORT = 8792 + SHIFT
SEERR = f"http://127.0.0.1:{SEERR_PORT}"
ADMIN_PORT = 8790 + SHIFT
EGUI_MCP_VERSION = "0.3.0"
# (usual size, smallest the window can have), as in each main.rs.
SIZES = {"client": ((1280, 800), (960, 660)), "admin": ((1280, 800), (960, 600))}
# Ctrl + presses that reach the largest zoom.
ZOOM_PRESSES = 6
# Admin's pages as the menu names them, each with its tabs.
ADMIN_PAGES = {
    "Today": [],
    "Release": ["Release", "Testing"],
    "Friends": ["Everyone", "Inbox", "Games", "Who gets in"],
    "Buddies": [],
    "Server": ["Overview", "Console", "Players", "Mods", "Mod settings", "Settings", "Backups"],
    "Packs": ["Minecraft", "Other games", "Downloads"],
    "Bot": ["Music", "Posts", "Role menus", "Settings"],
    "Setup": ["Your site", "Signing in", "Keys", "Game music", "This app"],
}


def fail(why):
    sys.exit(f"ui_test: {why}")


def run(args, **kwargs):
    print("+", " ".join(str(a) for a in args), flush=True)
    if subprocess.run([str(a) for a in args], cwd=REPO, **kwargs).returncode != 0:
        fail(f"{Path(str(args[0])).name} failed")


# ------------------------------------------------------------- processes ---

def started_at(pid):
    """The process's start time, so a reused pid is never taken for ours."""
    if WINDOWS:
        return started_at_windows(pid)
    try:
        stat = Path(f"/proc/{pid}/stat").read_text()
    except OSError:
        return None
    fields = stat.rsplit(")", 1)[1].split()
    return None if fields[0] == "Z" else fields[19]


def started_at_windows(pid):
    """As `started_at`: None once it has ended."""
    import ctypes
    from ctypes import wintypes

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.GetExitCodeProcess.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
    kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    handle = kernel.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
    if not handle:
        return None
    try:
        code = wintypes.DWORD()
        times = [wintypes.FILETIME() for _ in range(4)]
        if not kernel.GetExitCodeProcess(handle, ctypes.byref(code)) or code.value != 259:  # STILL_ACTIVE
            return None
        if not kernel.GetProcessTimes(handle, *[ctypes.byref(t) for t in times]):
            return None
        return f"{times[0].dwHighDateTime}:{times[0].dwLowDateTime}"
    finally:
        kernel.CloseHandle(handle)


def state():
    try:
        return json.loads(STATE.read_text())
    except (OSError, ValueError):
        return {}


def alive(entry):
    return entry is not None and started_at(entry["pid"]) == entry["started"]


def spawn(saved, name, args, env, log, **kwargs):
    with open(log, "ab") as out:
        process = subprocess.Popen(
            [str(a) for a in args], env=env, stdout=out, stderr=out,
            stdin=subprocess.DEVNULL, start_new_session=True, **kwargs)
    saved.setdefault("processes", {})[name] = {"pid": process.pid, "started": started_at(process.pid)}
    STATE.write_text(json.dumps(saved, indent=1))
    return process


def stop():
    """End what `start` started, and nothing else."""
    processes = state().get("processes", {})
    # The app before the display it draws on.
    for name in ["app", "server", "seerr", "xvfb"]:
        entry = processes.get(name)
        if not alive(entry):
            continue
        os.kill(entry["pid"], signal.SIGTERM)
        for _ in range(50):
            if not alive(entry):
                break
            time.sleep(0.1)
        else:
            os.kill(entry["pid"], getattr(signal, "SIGKILL", signal.SIGTERM))
        print(f"stopped {name} ({entry['pid']})")
    STATE.unlink(missing_ok=True)


def port_free(port):
    with socket.socket() as s:
        # On Windows that option would share a port already taken.
        if not WINDOWS:
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            s.bind(("127.0.0.1", port))
        except OSError:
            return False
    return True


def wait_until(what, check, processes, log, seconds=60):
    deadline = time.time() + seconds
    while time.time() < deadline:
        try:
            if check():
                return
        except (OSError, ValueError, RuntimeError):
            pass
        if not all(p.poll() is None for p in processes):
            break
        time.sleep(0.25)
    tail = Path(log).read_text(errors="replace")[-2000:] if Path(log).exists() else ""
    stop()
    fail(f"{what} didn't answer.\n{tail}")


# ------------------------------------------------------------- egui_mcp ---

def egui_mcp():
    for found in [os.environ.get("EGUI_MCP"), shutil.which("egui-mcp"), Path.home() / f".cargo/bin/egui-mcp{EXE}"]:
        if found and Path(found).is_file():
            return str(found)
    run(["cargo", "install", "egui_mcp", "--version", EGUI_MCP_VERSION, "--locked"])
    return str(Path.home() / f".cargo/bin/egui-mcp{EXE}")


class Mcp:
    """egui_mcp over stdio, attached to the running app: clicks, keys,
    size and pictures."""

    def __init__(self):
        self.process = subprocess.Popen(
            [egui_mcp()], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, text=True)
        self.number = 0
        self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                "clientInfo": {"name": "ui_test", "version": "1"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        self.call("attach", host=INSPECT[0], port=INSPECT[1])

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def rpc(self, method, params):
        self.number += 1
        self.send({"jsonrpc": "2.0", "id": self.number, "method": method, "params": params})
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise RuntimeError("egui_mcp stopped")
            answer = json.loads(line)
            if answer.get("id") == self.number:
                return answer

    def call(self, tool, **arguments):
        answer = self.rpc("tools/call", {"name": tool, "arguments": arguments})
        result = answer.get("result", {})
        if "error" in answer or result.get("isError"):
            text = " ".join(c.get("text", "") for c in result.get("content", []))
            fail(f"{tool}: {text or answer.get('error')}")
        return result


# ------------------------------------------------------- the widget tree ---
# egui_mcp's tree leaves out which widgets can be clicked, and gives bounds one
# widget at a time. So the whole tree is read from the app itself, in the same
# protocol (MessagePack over TCP, `egui_inspection`).

def unpack(data, i=0):
    """One MessagePack value from `data` at `i`, and where the next begins."""
    tag = data[i]
    i += 1

    def number(size, signed=False):
        return int.from_bytes(data[i:i + size], "big", signed=signed), i + size

    def text(size, at):
        return data[at:at + size].decode(errors="replace"), at + size

    def several(count, at, is_map):
        items = []
        for _ in range(count * (2 if is_map else 1)):
            value, at = unpack(data, at)
            items.append(value)
        if is_map:
            return {str(k): v for k, v in zip(items[::2], items[1::2])}, at
        return items, at

    if tag < 0x80:
        return tag, i
    if tag >= 0xE0:
        return tag - 256, i
    if tag < 0x90:
        return several(tag & 15, i, True)
    if tag < 0xA0:
        return several(tag & 15, i, False)
    if tag < 0xC0:
        return text(tag & 31, i)
    if tag == 0xC0:
        return None, i
    if tag in (0xC2, 0xC3):
        return tag == 0xC3, i
    if tag in (0xC4, 0xC5, 0xC6):
        size, i = number(1 << (tag - 0xC4))
        return data[i:i + size], i + size
    if tag == 0xCA:
        return struct.unpack_from(">f", data, i)[0], i + 4
    if tag == 0xCB:
        return struct.unpack_from(">d", data, i)[0], i + 8
    if 0xCC <= tag <= 0xCF:
        return number(1 << (tag - 0xCC))
    if 0xD0 <= tag <= 0xD3:
        return number(1 << (tag - 0xD0), True)
    if 0xD9 <= tag <= 0xDB:
        size, i = number(1 << (tag - 0xD9))
        return text(size, i)
    if 0xDC <= tag <= 0xDF:
        size, i = number(2 if tag in (0xDC, 0xDE) else 4)
        return several(size, i, tag >= 0xDE)
    raise ValueError(f"unknown MessagePack tag {tag:#x}")


def receive(sock, size):
    data = b""
    while len(data) < size:
        piece = sock.recv(size - len(data))
        if not piece:
            raise RuntimeError("the app closed the inspection port")
        data += piece
    return data


class Widget:
    def __init__(self, number, raw):
        role, actions, _child_actions, flags, properties = raw
        self.id = number
        self.role = role
        self.clickable = bool(actions & 1)  # accesskit: Action::Click
        self.hidden = bool(flags & 1)  # Flag::Hidden
        self.disabled = bool(flags & (1 << 9))  # Flag::Disabled
        self.children = properties.get("children", [])
        self.labelled_by = properties.get("labelledBy", [])
        self.label = properties.get("label") or ""
        value = properties.get("value")
        self.value = value if isinstance(value, str) else ""
        self.placeholder = properties.get("placeholder") or ""
        bounds = properties.get("bounds")
        # In points already: the root's transform is what scales them to pixels.
        self.box = list(bounds) if bounds else None
        self.name = ""

    def center(self):
        x0, y0, x1, y1 = self.box
        return {"x": (x0 + x1) / 2, "y": (y0 + y1) / 2}


def tree():
    """Every widget on screen, parents before children."""
    with socket.create_connection(INSPECT, timeout=20) as sock:
        receive(sock, 8)  # the handshake
        body = b"\xa7GetTree"
        sock.sendall(struct.pack(">I", len(body)) + body)
        length = struct.unpack(">I", receive(sock, 4))[0]
        answer, _ = unpack(receive(sock, length))
    _step, _scale, update = answer["Tree"]
    if update is None:
        return []
    nodes, root = update[0], update[1][0]
    widgets = {number: Widget(number, raw) for number, raw in nodes}
    for w in widgets.values():
        by = " ".join(widgets[n].value or widgets[n].label for n in w.labelled_by if n in widgets)
        w.name = w.label or w.value or by or w.placeholder
    ordered, todo = [], [root]
    while todo:
        w = widgets.get(todo.pop())
        if w is None:
            continue
        ordered.append(w)
        todo.extend(reversed(w.children))
    return ordered


def show(w):
    where = "" if w.box is None else f"  [{w.box[0]:.0f},{w.box[1]:.0f} {w.box[2] - w.box[0]:.0f}x{w.box[3] - w.box[1]:.0f}]"
    name = w.name if len(w.name) <= 90 else w.name[:90] + "..."
    flags = (" (click)" if w.clickable else "") + (" (disabled)" if w.disabled else "")
    return f"{w.role:12} {name!r}{flags}{where}"


def on_screen():
    # Text runs repeat their parent's words.
    return [w for w in tree() if w.box and not w.hidden and w.role != "textRun" and (w.name or w.clickable)]


def find(text, nth, fields_only=False):
    widgets = on_screen()
    if fields_only:
        widgets = [w for w in widgets if w.role in ("textInput", "multilineTextInput", "spinButton", "passwordInput")]
    wanted = text.casefold()
    names = lambda w: [n.casefold() for n in (w.name, w.value, w.placeholder) if n]
    found = [w for w in widgets if wanted in names(w)] or [w for w in widgets if any(wanted in n for n in names(w))]
    # A button rather than the words beside it.
    found = [w for w in found if w.clickable] or found
    if not found:
        fail(f"nothing on screen is called {text!r}. See `tree`.")
    if nth is None and len(found) > 1:
        lines = "\n".join(f"  --nth {n}: {show(w)}" for n, w in enumerate(found, 1))
        fail(f"{len(found)} widgets match {text!r}:\n{lines}")
    n = 1 if nth is None else nth
    if not 1 <= n <= len(found):
        fail(f"--nth must be 1 to {len(found)}")
    return found[n - 1]


# ---------------------------------------------------------------- start ---

def keys():
    """Test keys, made once. The real keys are never looked for."""
    folder = BASE / "keys"
    folder.mkdir(parents=True, exist_ok=True)
    admin = built("banada-admin")
    public = {}
    for name in ["content", "release"]:
        key = folder / f"{name}-key"
        if not key.exists():
            run([admin, "keygen", "--out", key], stdout=subprocess.DEVNULL)
        public[name] = subprocess.run([str(admin), "pubkey", "--key", str(key)], capture_output=True, text=True, check=True).stdout.strip()
    return folder, public


def publish(mock, site, url, content_key):
    if not mock.exists():
        shutil.copytree(REPO / "example-mock", mock, ignore=shutil.ignore_patterns("*.zip"))
    run([built("banada-admin"), "publish", "--mock", mock, "--site", site,
         "--base-url", url, "--content-key", content_key], stdout=subprocess.DEVNULL)


def seed_admin(workspace):
    """Made-up friends, so Admin's pages can be judged with something on them."""
    usage = workspace / "usage"
    if usage.exists():
        return
    (usage / "reports").mkdir(parents=True)
    now = int(time.time())
    month = time.strftime("%Y-%m", time.gmtime(now))
    mine = re.search(r'^version = "([^"]+)"', (REPO / "Cargo.toml").read_text(), re.M).group(1)
    pc = {name: f"{n:032x}" for n, name in enumerate(["Alex", "Sam", "Priya", "Jordan", "Riley"], 0xa11ce)}
    events, labels = [], {}
    for n, (name, install) in enumerate(pc.items()):
        labels[install] = name
        version = "0.20.0" if name == "Jordan" else mine
        base = {"id": install, "version": version, "bytes": 2048, "ip": f"203.0.113.{n + 10}", "country": "CA"}
        kind = "refused" if name in ("Priya", "Riley") else "catalog"
        events.append(dict(base, t=now - 86400 * (n + 1), kind=kind))
        events.append(dict(base, t=now - 3600 * (n + 1), kind=kind))
    failed = {"action": "install", "pack_version": "1.0.0", "ok": False, "error": "The disk is full."}
    for name, outcome in [("Sam", failed), ("Alex", dict(failed, ok=True, error=None))]:
        events.append({"t": now - 600, "id": pc[name], "version": mine, "kind": "outcome", "what": "example-game",
                       "bytes": 0, "outcome": {k: v for k, v in outcome.items() if v is not None}})
    outcomes = [e for e in events if e["kind"] == "outcome"]
    visits = [e for e in events if e["kind"] != "outcome"]
    lines = lambda items: "".join(json.dumps(item) + "\n" for item in items)
    (usage / f"usage-{month}.jsonl").write_text(lines(visits))
    (usage / f"outcomes-{month}.jsonl").write_text(lines(outcomes))
    report = {"t": now - 7200, "id": pc["Jordan"], "version": "0.20.0", "note": "The install button does nothing.",
              "text": "Banada diagnostics (made up)"}
    (usage / "reports" / f"reports-{month}.jsonl").write_text(lines([report]))
    (usage / "labels.json").write_text(json.dumps(labels))
    # The Discord server, as the bot last listed it: some made-up people who
    # never joined, one with a PC named like them.
    people = [("Jordan", "jordy"), ("Casey", "casey.k"), ("Morgan", "morgs"), ("Taylor Reed", "treed")]
    members = [{"id": str(100000 + n), "username": user, "name": name, "joined": now - 86400 * 90}
               for n, (name, user) in enumerate(people)]
    (usage / "discord-members.json").write_text(json.dumps({"members": members, "fetched": now - 3600}))
    (usage / "approved.json").write_text(json.dumps({"on": True, "ids": [pc["Alex"], pc["Sam"], pc["Jordan"]]}))
    (usage / "blocked.json").write_text(json.dumps({"ids": [pc["Riley"]], "ips": ["198.51.100.7"]}))
    files = workspace / "uploads" / "Sam"
    files.mkdir(parents=True, exist_ok=True)
    (files / "crash-log.txt").write_text("made up\n")
    (files / "screenshot.png").write_bytes(b"made up")
    seed_buddies(usage, pc, labels, now)


def seed_buddies(usage, pc, labels, now):
    """Made-up buddies for the Buddies page. One is on the owner's own PC."""
    ids = dict(pc, Robin=f"{0xb0b:032x}", Jo=f"{0x10:032x}", Kim=f"{0x20:032x}")
    labels.update({ids[name]: name for name in ("Robin", "Jo", "Kim")})
    (usage / "labels.json").write_text(json.dumps(labels))
    (usage / "owner.json").write_text(json.dumps({"pcs": [ids["Robin"]]}))

    def aura(shape, colours, charm, motion):
        return {"motion": motion, "pace": 2, "colours": colours, "shape": shape, "charm": charm,
                "phase": 3, "tilt": 2, "strands": 6 if shape == "curtain" else 2, "shade": 4}

    def kept(name, species, glow, accent, temper, its_aura, days, hat, hats, purse, level, prestige):
        card = {"name": name, "species": species, "glow": glow, "accent": accent, "temper": temper,
                "aura": its_aura, "days": days, "hat": hat, "best": 12, "extra": 0}
        return {"card": card, "hatched": now - 86400 * days, "last": now - 1800,
                "keep": None, "standing": {"level": level, "prestige": prestige, "purse": purse["shells"]},
                "purse": purse, "visitors": True, "spot": []}

    def purse(shells, sardines, salmon, jellies, owned):
        return {"shells": shells, "sardines": sardines, "salmon": salmon, "jellies": jellies, "jar": 4,
                "owned": owned}

    buddies = {
        ids["Robin"]: kept("Mochi", "fox", "amber", "violet", "brave", aura("halo", "amber_coral", "stars", "drift"),
                           64, "toque", [], purse(18250, 14, 6, 2, ["sled", "bow_tie"]), 37, 3),
        ids["Jo"]: kept("Waffles", "penguin", "cyan", "mint", "chatty", aura("rings", "cyan_mint", "fish", "bounce"),
                        41, "scarf", [], purse(3120, 5, 1, 0, []), 18, 1),
        ids["Kim"]: kept("Biscuit", "seal", "mint", "amber", "sleepy", aura("ribbons", "mint_amber", "hearts", "shimmer"),
                         23, None, [], purse(940, 2, 3, 1, ["bow_tie"]), 9, 0),
        ids["Alex"]: kept("Pickle", "owl", "violet", "cyan", "nosy", aura("curtain", "violet_mint", "snowflakes", "drift"),
                          12, "goggles", [], purse(510, 0, 0, 0, []), 6, 0),
        ids["Sam"]: kept("Noodle", "dragon", "cyan", "violet", "gremlin", aura("curtain", "cyan_violet", "steam", "drift"),
                         3, None, [], purse(75, 1, 0, 0, []), 2, 0),
    }
    for entry in buddies.values():
        entry.pop("keep")
    buddies[ids["Robin"]].update(spot=["flag", "deck_chair"], visits=6)
    (usage / "buddies.json").write_text(json.dumps(buddies))
    gifts = {ids["Kim"]: [{"id": "made-up-1", "salmon": 2, "give": ["kite"], "made": now - 600}]}
    (usage / "buddy-gifts.json").write_text(json.dumps(gifts))


def start(app, fresh, pack=False):
    if not (WINDOWS or sys.platform == "linux"):
        fail("this script is for Linux and Windows")
    stop()
    scratch = BASE / app
    if fresh and scratch.exists():
        shutil.rmtree(scratch)
    home = scratch / "home"
    home.mkdir(parents=True, exist_ok=True)
    for port in [INSPECT[1]] + ([CLIENT_PORT, SEERR_PORT] if app == "client" else [ADMIN_PORT]):
        # One just stopped takes a moment to let go.
        for _ in range(100):
            if port_free(port):
                break
            time.sleep(0.1)
        else:
            fail(f"port {port} is taken by something this script didn't start")
    egui_mcp()

    run(["cargo", "build", "-p", "banada-admin"])
    key_folder, public = keys()

    # The app gets a home of its own, so nothing it looks up is real.
    env = {k: v for k, v in os.environ.items() if not k.startswith("XDG_")}
    env.update(HOME=str(home), EGUI_INSPECTION=f"{INSPECT[0]}:{INSPECT[1]}", LIBGL_ALWAYS_SOFTWARE="1")

    if app == "client":
        url = f"http://127.0.0.1:{CLIENT_PORT}"
        # Compiled into the client, so they are set for the build.
        build_env = dict(os.environ, BANADA_SERVER_URL=url, BANADA_UPDATE_URL=f"{url}/app",
                         BANADA_TEST_CONTENT_PUBKEY=public["content"], BANADA_TEST_PUBKEY=public["release"],
                         BANADA_SEERR_URL=SEERR, BANADA_PLEX_URL=SEERR, BANADA_PICTURES_URL=SEERR)
        run(["cargo", "build", "-p", "client", "--features", "client/ui-testing"], env=build_env)
        publish(scratch / "mock", scratch / "site", url, key_folder / "content-key")
        env["BANADA_UI_TEST_DIR"] = str(scratch / "data")
        binary = built("banada")
    else:
        url = f"http://127.0.0.1:{ADMIN_PORT}"
        run(["cargo", "build", "-p", "banada-admin-gui", "--features", "banada-admin-gui/ui-testing"])
        config = scratch / "config"
        workspace = config / "workspace"
        config.mkdir(exist_ok=True)
        publish(workspace / "mock", workspace / "site", url, key_folder / "content-key")
        seed_admin(workspace)
        settings_file = config / "config.json"
        if not settings_file.exists():
            settings = {"workspace": str(workspace), "base_url": url, "serve_port": ADMIN_PORT}
            settings_file.write_text(json.dumps(settings, indent=1))
        if pack:
            # Made up afresh each time: a published version, a Prism instance
            # that moved on, and a server with a pretend Java (fake_java.py).
            fake_pack.publish_old(workspace)
            publish(workspace / "mock", workspace / "site", url, key_folder / "content-key")
            server_folder = fake_pack.seed(scratch, workspace)
            settings = json.loads(settings_file.read_text())
            settings.update(mc_server=str(server_folder), mc_java=str(REPO / "scripts/fake_java.py"))
            settings_file.write_text(json.dumps(settings, indent=1))
            env["PRISMLAUNCHER_DATA_DIR"] = str(scratch / "prism")
        env.update(BANADA_ADMIN_CONFIG_DIR=str(config), BANADA_CONTENT_KEY=str(key_folder / "content-key"))
        binary = built("banada-admin-gui")

    saved = {"app": app}
    log = scratch / "app.log"
    log.write_bytes(b"")
    running = []
    if not WINDOWS and (os.environ.get("BANADA_UI_TEST_OWN_DISPLAY") or not env.get("DISPLAY")):
        if not shutil.which("Xvfb"):
            fail("there is no display and no Xvfb (apt-get install xvfb)")
        read, write = os.pipe()
        xvfb = spawn(saved, "xvfb", ["Xvfb", "-displayfd", write, "-screen", "0", "5120x2160x24", "-nolisten", "tcp"],
                     env, scratch / "xvfb.log", pass_fds=[write])
        os.close(write)
        with os.fdopen(read) as pipe:
            number = pipe.readline().strip()
        if not number:
            stop()
            fail("Xvfb didn't start")
        env["DISPLAY"] = f":{number}"
        running.append(xvfb)
    if app == "client":
        server = spawn(saved, "server", [built("banada-admin"), "serve", "--site", scratch / "site",
                                         "--port", CLIENT_PORT], env, scratch / "server.log")
        running.append(server)
        running.append(spawn(saved, "seerr", [sys.executable, REPO / "scripts/fake_seerr.py", SEERR_PORT], env, scratch / "seerr.log"))
        wait_until("the test site", lambda: urllib.request.urlopen(f"{url}/catalog.json", timeout=2).status == 200,
                   running, scratch / "server.log")
    running.append(spawn(saved, "app", [binary], env, log, cwd=scratch))
    wait_until("the app", lambda: len(on_screen()) > 3, running, log, 90)
    print(f"{app} is up. Data, logs: {scratch}")


def running_app():
    saved = state()
    if not alive(saved.get("processes", {}).get("app")):
        fail("nothing is running. Use `start client` or `start admin`.")
    return saved["app"]


# ------------------------------------------------------------- commands ---

def do(command):
    """Send a command to the client's test control and return the answer."""
    if running_app() != "client":
        fail("`do` is for the client")
    folder = BASE / "client" / "data" / "control"
    reply = folder / "reply.json"
    number = f"{os.getpid()}-{time.time_ns()}"
    reply.unlink(missing_ok=True)
    tmp = folder / "command.tmp"
    tmp.write_text(json.dumps({"id": number, "command": command}))
    tmp.replace(folder / "command.json")
    deadline = time.time() + 30
    while time.time() < deadline:
        try:
            answer = json.loads(reply.read_text())
            if answer["id"] == number:
                if not answer["ok"]:
                    fail(answer["error"])
                return answer["result"]
        except (OSError, ValueError):
            pass
        time.sleep(0.05)
    fail("the app didn't answer the command")


def settle(seconds=0.8):
    time.sleep(seconds)


def clip_to_scrolled(widgets):
    """Cut what a list scrolls down to the part that shows. egui gives where a
    widget would be, even scrolled out of sight. A vertical scroll bar shares
    its parent with what it scrolls, and is as tall as what shows."""
    by_id = {w.id: w for w in widgets}

    def under(w):
        for child in w.children:
            if child in by_id:
                yield by_id[child]
                yield from under(by_id[child])

    for parent in widgets:
        for bar in [by_id[c] for c in parent.children if c in by_id]:
            if bar.role != "scrollBar" or not bar.box or bar.box[3] - bar.box[1] <= bar.box[2] - bar.box[0]:
                continue
            for w in under(parent):
                if w is bar or not w.box:
                    continue
                top, bottom = max(w.box[1], bar.box[1]), min(w.box[3], bar.box[3])
                # Out of sight altogether: nothing to measure.
                w.box = [w.box[0], top, w.box[2], bottom] if bottom > top else None


def problems(window):
    """What looks wrong in the tree of the screen as it is now."""
    width, height = window
    everything = tree()
    clip_to_scrolled(everything)
    # A dialog shuts off the page behind it: only what is in it counts.
    dialog = next((w for w in everything if w.role == "dialog"), None)
    if dialog:
        by_id = {w.id: w for w in everything}
        inside_it = [dialog]
        for w in inside_it:
            inside_it.extend(by_id[c] for c in w.children if c in by_id)
        everything = inside_it
    widgets = [w for w in everything if w.box and not w.hidden and w.role != "textRun"]
    clickable = [w for w in widgets if w.clickable and w.role != "scrollBar" and w.box[2] > w.box[0] and w.box[3] > w.box[1]]
    # One box wholly inside another.
    inside = lambda p, q: p.box[0] >= q.box[0] - 1 and p.box[1] >= q.box[1] - 1 and p.box[2] <= q.box[2] + 1 and p.box[3] <= q.box[3] + 1
    links = [w for w in clickable if w.role == "link" and w.name]
    found = []
    for w in clickable:
        # egui gives a link that wraps an extra unnamed area for each row.
        if not w.name and not any(inside(w, link) for link in links):
            found.append(f"unnamed clickable: {show(w)}")
    for w in widgets:
        if not (w.name or w.clickable):
            continue
        x0, y0, x1, y1 = w.box
        if x0 < -1 or x1 > width + 1 or y0 < -1 or y1 > height + 1:
            found.append(f"leaves the window: {show(w)}")
    for n, a in enumerate(clickable):
        for b in clickable[n + 1:]:
            across = min(a.box[2], b.box[2]) - max(a.box[0], b.box[0])
            down = min(a.box[3], b.box[3]) - max(a.box[1], b.box[1])
            if across <= 1 or down <= 1:
                continue
            # One wholly inside the other is meant: a button on a card.
            if not (inside(a, b) or inside(b, a)):
                found.append(f"overlap {across:.0f}x{down:.0f}: {show(a)} / {show(b)}")
    return found


def top(mcp):
    mcp.call("scroll", pos={"x": 600, "y": 400}, delta={"x": 0, "y": -20000})
    settle()


def reach(mcp, text):
    """The one widget called `text`, scrolled to where it can be seen."""
    top(mcp)
    w = find(text, 1)
    off = w.center()["y"] - 330
    if off > 0:
        mcp.call("scroll", pos={"x": 600, "y": 400}, delta={"x": 0, "y": off})
        settle(1.5)
    return find(text, 1)


def tab_button(name):
    """An Admin page's tab. The menu comes first in the tree and shares some
    words ("Release"), so it is the one right of the menu."""
    wanted = name.casefold()
    for w in on_screen():
        if w.clickable and w.name.casefold() == wanted and w.box[0] > 160:
            return w
    return None


def states(mcp, look):
    """What no page shows by itself: a friend's card, a visitor, the guestbook
    and Banada Wrapped. Reached by clicking and the `do` commands."""
    press = lambda w: (mcp.call("click", pos=w.center()), settle())
    escape = lambda: (mcp.call("press_key", key="Escape"), settle())
    do("friends 5")

    def page(name, to=None):
        def go():
            do(f"page {name}")
            settle()
            reach(mcp, to) if to else top(mcp)
        return go

    look("guestbook-empty", page("buddy", "Came to the door"))
    do("page home")
    settle()
    press(reach(mcp, "Pixel, Sam"))
    look("friend-card")
    press(reach(mcp, "Flip"))
    look("friend-card-back")
    escape()
    # One who shares little, and the player's own.
    for name, who in [("friend-card-bare", "Comet, Kim"), ("own-card", ", You")]:
        press(reach(mcp, who))
        look(name)
        escape()
    do("visit Bolt")
    do("visit Pixel sardine 3")
    do("visit Moose footprints wander 1")
    look("visitor", page("home"))
    look("guestbook", page("buddy", "Came to the door"))
    do("winter")
    settle(6)  # the year's files are looked at every few seconds
    look("winter-parcel", page("home"))
    press(reach(mcp, "Unwrap"))
    look("winter-card")
    for _ in range(8):
        if any(w.name == "Copy picture" for w in on_screen()):
            break
        mcp.call("press_key", key="ArrowRight")
        settle()
    look("winter-postcard")
    escape()
    def tab(name, to=None):
        def go():
            page("buddy")()
            press(reach(mcp, name))
            reach(mcp, to) if to else top(mcp)
        return go

    look("keepsakes", tab("Collection", "Keepsakes"))
    look("buddy-about", tab("About"))
    do("decor all")
    do("village built")
    look("village-home", page("home"))
    do("village empty")
    # A pot part full and one built, with names.
    do("village pot arch 1240")
    do("village pot walrus 2500")

    def village_tab():
        page(next(p for p in do("pages") if "market" in p))()
        press(reach(mcp, "Village"))

    look("village-market", village_tab)
    do("decor none")
    # A buddy hatched today: what is still frozen.
    for command in ["buddy fox hatchling", "as-new"]:
        do(command)
    settle()
    look("buddy-new", tab("Today"))
    look("igloo-21-new", page("igloo-21"))


def tour(folder, pages):
    app = running_app()
    out = Path(folder).resolve() if folder else BASE / "tour" / app
    out.mkdir(parents=True, exist_ok=True)
    mcp = Mcp()
    usual, smallest = SIZES[app]
    report = []

    def look(name, prepare=None):
        for size in [usual, smallest]:
            mcp.call("resize", width=size[0], height=size[1])
            settle()
            if prepare:
                prepare()
                settle()
            picture = out / f"{name.lower().replace(' ', '-')}-{size[0]}x{size[1]}.png"
            mcp.call("screenshot", save_path=str(picture))
            found = problems(size)
            report.append(f"{name} at {size[0]}x{size[1]}: {len(found)} finding(s) -> {picture}")
            report.extend(f"    {line}" for line in found)
            # And zoomed all the way in, which leaves the page the least room.
            for _ in range(ZOOM_PRESSES):
                press("Equals", ctrl=True)
            settle(2.0)  # past the note that says the new size
            picture = out / f"{name.lower().replace(' ', '-')}-{size[0]}x{size[1]}-zoomed.png"
            mcp.call("screenshot", save_path=str(picture))
            # The picture is one pixel to the point, so it says how much room there is.
            points = struct.unpack(">II", picture.read_bytes()[16:24])
            found = problems(points)
            report.append(f"{name} at {size[0]}x{size[1]} zoomed: {len(found)} finding(s) -> {picture}")
            report.extend(f"    {line}" for line in found)
            press("0", ctrl=True)
            settle(0.3)

    def press(key, ctrl=False):
        mcp.call("press_key", key=key, modifiers={"ctrl": ctrl, "command": ctrl, "shift": False})

    if app == "client":
        first = do("state")
        if first["first_meeting"] and (not pages or "first-meeting" in pages):
            look("first-meeting")
        if first["buddy"] is None:
            # Something to look at on the buddy's and games' pages.
            for command in ["buddy fox grown toque", "friends 5", "shells 1285", "treats 4"]:
                do(command)
        if not pages or "sharing" in pages:
            # The one-time sharing choices, then out of the way again.
            do("sharing")
            look("sharing")
            mcp.call("resize", width=usual[0], height=usual[1])
            settle()
            mcp.call("click", pos=find("Save my choices", 1).center())
            settle()
        everything = do("pages")
    else:
        # "Friends" means all its tabs, "Friends/Inbox" one of them.
        everything = [f"{page}/{tab}" for page, tabs in ADMIN_PAGES.items() for tab in tabs or [""]]
        everything = [name.rstrip("/") for name in everything]
        if pages:
            wanted = set(pages)
            pages = [n for n in everything if n in wanted or n.split("/")[0] in wanted]
            pages += sorted(wanted - set(everything) - {n.split("/")[0] for n in everything})
    unknown = set(pages or []) - set(everything) - {"first-meeting", "sharing", "states"}
    if unknown:
        fail(f"no such page: {', '.join(sorted(unknown))}. There are: {', '.join(everything)}")
    for page in pages or everything:
        if page in ("first-meeting", "sharing", "states"):
            continue
        mcp.call("resize", width=usual[0], height=usual[1])
        settle(0.3)
        if app == "client":
            do(f"page {page}")
        else:
            menu, _, tab = page.partition("/")
            mcp.call("click", pos=find(menu, 1).center())
            settle()
            if tab:
                button = tab_button(tab)
                if button is None:  # the server's tabs need a server folder
                    report.append(f"{page}: no such tab on screen, skipped")
                    continue
                mcp.call("click", pos=button.center())
        settle()
        look(page.replace("/", "-"))
    if app == "client" and (not pages or "states" in pages):
        states(mcp, look)
    mcp.call("resize", width=usual[0], height=usual[1])
    (out / "report.txt").write_text("\n".join(report) + "\n")
    print("\n".join(report))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    s = sub.add_parser("start")
    s.add_argument("app", choices=["client", "admin"])
    s.add_argument("--fresh", action="store_true", help="forget what earlier runs left")
    s.add_argument("--pack", action="store_true", help="admin: a made-up Prism instance, linked pack and pretend server")
    sub.add_parser("stop")
    sub.add_parser("tree")
    c = sub.add_parser("click")
    c.add_argument("text")
    c.add_argument("--nth", type=int)
    t = sub.add_parser("type")
    t.add_argument("field")
    t.add_argument("text")
    t.add_argument("--nth", type=int)
    t.add_argument("--replace", action="store_true")
    k = sub.add_parser("key")
    k.add_argument("key")
    k.add_argument("--ctrl", action="store_true")
    k.add_argument("--shift", action="store_true")
    sc = sub.add_parser("scroll")
    sc.add_argument("points", type=float)
    r = sub.add_parser("resize")
    r.add_argument("width", type=int)
    r.add_argument("height", type=int)
    sh = sub.add_parser("shot")
    sh.add_argument("file")
    d = sub.add_parser("do")
    d.add_argument("words", nargs="+")
    to = sub.add_parser("tour")
    to.add_argument("folder", nargs="?")
    to.add_argument("--pages", type=lambda v: v.split(","))
    args = parser.parse_args()

    BASE.mkdir(parents=True, exist_ok=True)
    if args.command == "start":
        return start(args.app, args.fresh, args.pack)
    if args.command == "stop":
        return stop()
    if args.command == "do":
        return print(json.dumps(do(" ".join(args.words)), indent=1))
    if args.command == "tour":
        return tour(args.folder, args.pages)
    running_app()
    if args.command == "tree":
        return print("\n".join(show(w) for w in on_screen()))
    mcp = Mcp()
    if args.command == "click":
        w = find(args.text, args.nth)
        if w.disabled:
            fail(f"it is disabled: {show(w)}")
        mcp.call("click", pos=w.center())
        print(f"clicked {show(w)}")
    elif args.command == "type":
        w = find(args.field, args.nth, fields_only=True)
        mcp.call("click", pos=w.center())
        if args.replace:
            mcp.call("press_key", key="A", modifiers={"command": True, "ctrl": True})
        mcp.call("type_text", text=args.text)
    elif args.command == "key":
        mcp.call("press_key", key=args.key, modifiers={"ctrl": args.ctrl, "command": args.ctrl, "shift": args.shift})
    elif args.command == "scroll":
        size = SIZES[state()["app"]][0]
        mcp.call("scroll", pos={"x": size[0] / 2, "y": size[1] / 2}, delta={"x": 0, "y": args.points})
    elif args.command == "resize":
        mcp.call("resize", width=args.width, height=args.height)
    elif args.command == "shot":
        path = Path(args.file).resolve()
        mcp.call("screenshot", save_path=str(path))
        print(path)


if __name__ == "__main__":
    main()
