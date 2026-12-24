#!/usr/bin/env python3
"""A pretend Banada Bot panel for looking at Admin's Bot page.

    python3 scripts/fake_bot.py [port] [--config DIR] [--quiet-music]

With --config it writes the saved connection (`bot-panel.dat`, as Admin reads
it on Linux, where it isn't encrypted) into that scratch admin config, and the
link token into its workspace's `discord.json` (for "Add a song"). Without
it, paste the link it prints into the page. Made-up data only, on 127.0.0.1;
the password is a fixed fake one. Standard library only.
"""

import argparse
import json
import re
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

TOKEN = "fake-panel-password"

parser = argparse.ArgumentParser()
parser.add_argument("port", nargs="?", type=int, default=8865)
parser.add_argument("--config", type=Path)
parser.add_argument("--quiet-music", action="store_true", help="nothing is playing")
args = parser.parse_args()


def song(name, user, duration):
    return {"name": name, "user": user, "duration": duration}


queue = {
    "paused": False, "volume": 100, "repeatMode": "off", "autoplay": False, "currentTime": "1:12",
    "voiceChannel": "Lounge", "current": song("A made-up song with a rather long name (live)", "Sample One", "4:02"),
    "upcoming": [song(f"Made-up song number {i}", "Sample Two", "3:20") for i in range(2, 9)],
}
updates = {"channelId": "20", "roleId": "30"}
board = {
    "guildId": "1", "channelId": "20", "removeUnknown": True, "raiseNewRoles": False,
    "intro": {"content": "Pick what you like below."},
    "groups": [{
        "id": "g1", "name": "Colours", "kind": "colour", "rolePrefix": "", "exclusive": True,
        "requiredRoleIds": [], "header": "Name colours",
        "menus": [{"id": "m1", "title": "Cool colours", "description": "One each", "note": "", "options": [
            {"id": f"o{i}", "code": c, "label": n, "emoji": "", "roleId": "30", "colour": h, "colour2": "", "holo": False}
            for i, (c, n, h) in enumerate([("B", "Blue", "#4477ff"), ("G", "Green", "#33cc66"), ("R", "Rose", "#ff6699")])
        ]}],
    }],
}
settings = {
    "defaultVolume": 80, "leaveOnEmpty": True, "leaveOnEmptyTime": 300000, "leaveOnFinish": False,
    "leaveOnStop": True, "colour": "580476", "activities": ["with packs", "/help"], "presenceIntervalSec": 60,
    "commandListEnabled": False, "commandsChannelId": "",
}
schema = [
    {"id": "config", "title": "Welcome", "command": "messages", "sections": [
        {"kind": "config", "title": "Welcome message", "help": "Said when someone joins.", "fields": [
            {"name": "channel", "label": "Channel", "type": "channel", "optional": True},
            {"name": "message", "label": "Message", "type": "script", "optional": True},
            {"name": "ping", "label": "Ping them", "type": "bool"},
        ]},
    ]},
    {"id": "autorole", "title": "Auto roles", "command": "autorole", "sections": [
        {"kind": "list", "title": "Roles on joining", "fields": [{"name": "role", "label": "Role", "type": "role"}]},
    ]},
    {"id": "permissions", "title": "Permissions", "command": "who", "sections": [
        {"kind": "oauth", "title": "Discord's command menu"},
        {"kind": "commandLevels", "title": "Command levels"},
    ]},
    {"id": "bot", "title": "Bot settings", "command": "music", "sections": [
        {"kind": "config", "title": "This server", "fields": [
            {"name": "volume", "label": "Default music volume (%)", "type": "int", "optional": True},
        ]},
    ]},
    {"id": "tags", "title": "Tags", "command": "tags", "sections": [
        {"kind": "view", "title": "Tags", "removable": True, "columns": [{"col": "name", "label": "Name", "type": "text"}]},
    ]},
]
values = {
    "config": [{"values": {"channel": "20", "message": "Hello {user.mention}!", "ping": True}, "labels": {}}],
    "autorole": [{"rows": [{"_key": 1, "role": "30"}], "labels": {"30": {"text": "@Member"}}}],
    "permissions": [{}, {"commands": [
        {"name": "play", "description": "Play a song", "default": "member", "override": "", "subs": []},
        {"name": "banada", "description": "Banada things", "default": "admin", "override": "mod",
         "subs": [{"path": "banada updates", "default": "admin", "override": ""}]},
    ]}],
    "bot": [{"values": {"volume": None}, "labels": {}}],
    "tags": [{"rows": [{"_key": 7, "name": "rules"}], "labels": {}}],
}
refs = {
    "roles": [{"id": "30", "name": "Member", "managed": False}, {"id": "31", "name": "Friends", "managed": False}],
    "channels": [{"id": "20", "name": "updates", "kind": "text"}, {"id": "21", "name": "Lounge", "kind": "voice"}],
    "emojis": [{"text": "<:fish:40>", "name": "fish"}],
    "commandpaths": {"modules": ["music"], "paths": ["play"]},
}
job = {"name": "", "lines": [], "running": False, "ok": True}


class Panel(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def send(self, code, answer):
        body = json.dumps(answer).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def handle_one(self):
        size = int(self.headers.get("Content-Length") or 0)
        sent = json.loads(self.rfile.read(size) or b"null")
        if self.headers.get("Authorization") != f"Bearer {TOKEN}":
            return self.send(401, {"error": "Wrong or missing panel token."})
        path = self.path.split("?")[0]
        method = self.command
        print(method, path, flush=True)
        if path == "/api/status":
            playing = None if args.quiet_music else queue
            return self.send(200, {"ready": True, "user": {"tag": "Banada#0000"}, "ping": 42, "uptimeMs": 273_600_000,
                                   "memoryMb": 180, "guilds": [{"id": "1", "name": "The made-up server", "queue": playing}]})
        if m := re.fullmatch(r"/api/music/1/(\w+)", path):
            action = m.group(1)
            if action == "toggle":
                queue["paused"] = not queue["paused"]
            elif action == "volume":
                queue["volume"] = sent["volume"]
            elif action == "loop":
                queue["repeatMode"] = sent["mode"]
            elif action == "autoplay":
                queue["autoplay"] = not queue["autoplay"]
            elif action == "remove":
                del queue["upcoming"][sent["index"] - 1]
            return self.send(200, {})
        if path == "/api/updates":
            if method == "PUT":
                updates.update(sent)
            return self.send(200, updates)
        if m := re.fullmatch(r"/api/guilds/1/(roles|channels|emojis|commandpaths)", path):
            return self.send(200, refs[m.group(1)])
        if path == "/api/panel/schema":
            return self.send(200, schema)
        if m := re.fullmatch(r"/api/guilds/1/panel/([\w-]+)", path):
            return self.send(200, {"sections": values.get(m.group(1), [])})
        if path.startswith("/api/guilds/1/panel/"):
            return self.send(200, {"warning": None})
        if path == "/api/guilds/1/oauth":
            return self.send(200, {"connected": False})
        if path == "/api/guilds/1/script-preview":
            return self.send(200, {"content": sent["script"].replace("{user.mention}", "@Sample One"), "embeds": []})
        if path == "/api/settings":
            if method == "PUT":
                settings.update(sent)
            return self.send(200, settings)
        if path == "/api/reaction-roles":
            if method == "PUT":
                board.update(sent)
            return self.send(200, board)
        if path == "/api/reaction-roles/preview":
            return self.send(200, [{"label": "Intro", "content": sent["intro"]["content"], "length": 20, "tooLong": False}] + [
                {"label": menu["title"], "content": menu["title"] + "\n" + "\n".join(o["label"] for o in menu["options"]),
                 "length": 40, "tooLong": False}
                for group in sent["groups"] for menu in group["menus"]])
        if path == "/api/reaction-roles/template":
            return self.send(200, {"groups": board["groups"]})
        if path == "/api/reaction-roles/activity":
            return self.send(200, [{"time": 1_766_000_000_000, "text": "Sample One picked Blue"}])
        if re.fullmatch(r"/api/reaction-roles/(job|create-roles|restyle|publish|repost)", path):
            if not path.endswith("job"):
                job.update(name=path.rsplit("/", 1)[1], lines=["Done (pretend)."])
            return self.send(200, job)
        # The link token's routes (the same pretend password).
        if path == "/api/banada/play" and method == "POST":
            return self.play(sent)
        if path == "/api/banada/test":
            return self.send(200, {"channel": "updates"})
        if path.startswith("/api/banada/"):
            return self.send(200, {"bot": "Banada#0000", "channel": "updates", "ok": True})
        return self.send(404, {"error": "Unknown API route."})

    def play(self, sent):
        """As the bot's `play` route. The song's words pick the answer."""
        user = str((sent or {}).get("discordId", ""))
        title = str((sent or {}).get("title", "")).strip()
        if not re.fullmatch(r"\d{5,25}", user):
            return self.send(400, {"error": "That isn't a Discord user id."})
        if not title:
            return self.send(400, {"error": "title is missing."})
        print("play", user, title, flush=True)
        for word, result in [("nowhere", "not_in_voice"), ("busy", "busy"), ("locked", "no_access")]:
            if word in title.lower():
                return self.send(200, {"result": result})
        queue["upcoming"].append(song(title, "You", "3:00"))
        return self.send(200, {"result": "queued", "channel": "Lounge"})

    do_GET = do_POST = do_PUT = do_DELETE = handle_one


server = ThreadingHTTPServer(("127.0.0.1", args.port), Panel)
if args.config:
    args.config.mkdir(parents=True, exist_ok=True)
    (args.config / "bot-panel.dat").write_bytes(f"{args.port}\n{TOKEN}".encode())
    link = args.config / "workspace" / "discord.json"
    if link.parent.is_dir() and not link.exists():
        link.write_text(json.dumps({"url": f"http://127.0.0.1:{args.port}", "token": TOKEN}))
print(f"http://127.0.0.1:{args.port}/#token={TOKEN}", flush=True)
server.serve_forever()
