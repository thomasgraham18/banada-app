#!/usr/bin/env python3
"""A made-up Seerr, Plex and picture server for trying Movies & shows without
the real ones. `scripts/ui_test.py` starts it; all titles are invented.

    python3 scripts/fake_seerr.py [port]

`BANADA_FAKE_MEMBER=1` signs in an ordinary friend instead of the owner.
"""

import json
import os
import struct
import sys
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

MEMBER = os.environ.get("BANADA_FAKE_MEMBER") == "1"
ME = {"id": 2 if MEMBER else 1, "displayName": "Waffles" if MEMBER else "Thomas", "permissions": 32 if MEMBER else 2}

# id: (kind, name, year, status, colour)
TITLES = {
    1: ("movie", "Northern Light", 2026, 5, (127, 240, 255)),
    2: ("tv", "Harbour Nine", 2025, 4, (180, 156, 255)),
    3: ("movie", "Low Tide", 2026, 1, (94, 242, 194)),
    4: ("movie", "The Orbit Job", 2025, 2, (255, 138, 122)),
    5: ("tv", "Pinewood", 2026, 1, (255, 179, 107)),
    6: ("movie", "Overcharge: The Very Long Title of a Sequel", 2026, 3, (255, 92, 134)),
}
PLEX = "https://app.plex.tv/desktop#!/server/made-up"
requests = [
    {"id": 11, "media": 4, "status": 1, "by": "Ollie", "seasons": []},
    {"id": 12, "media": 2, "status": 1, "by": ME["displayName"], "seasons": [2]},
    {"id": 13, "media": 6, "status": 2, "by": ME["displayName"], "seasons": []},
    {"id": 14, "media": 1, "status": 5, "by": ME["displayName"], "seasons": []},
]


def png(colour, width=342, height=513):
    """A flat poster with a band across it."""
    dark = bytes((14, 20, 44))
    rows = b"".join(
        b"\0" + (bytes(colour) if height // 3 < y < height // 3 + 14 else dark) * width for y in range(height)
    )

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    head = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def media(n):
    kind, _, _, status, _ = TITLES[n]
    info = {"tmdbId": n, "mediaType": kind, "status": status}
    if status in (4, 5):
        info["mediaUrl"] = PLEX
    if status == 3:
        info["downloadStatus"] = [{"size": 100, "sizeLeft": 38}]
    return info


def title(n):
    kind, name, year, _, _ = TITLES[n]
    key, date = ("title", "releaseDate") if kind == "movie" else ("name", "firstAirDate")
    return {"id": n, "mediaType": kind, key: name, date: f"{year}-03-01", "posterPath": f"/{n}.png",
            "overview": "A night crew at a northern port finds that one container keeps coming back.",
            "mediaInfo": media(n)}


def details(n):
    out = title(n)
    if TITLES[n][0] == "tv":
        out["seasons"] = [{"seasonNumber": s, "episodeCount": 8} for s in (1, 2, 3)]
        out["mediaInfo"]["seasons"] = [{"seasonNumber": 1, "status": 5}] if n == 2 else []
        out["mediaInfo"]["requests"] = [
            {"status": r["status"], "seasons": [{"seasonNumber": s} for s in r["seasons"]]}
            for r in requests if r["media"] == n
        ]
    return out


def request(r):
    return {"id": r["id"], "type": TITLES[r["media"]][0], "status": r["status"], "createdAt": "2026-12-22T01:00:00Z",
            "seasons": [{"seasonNumber": s} for s in r["seasons"]], "media": media(r["media"]),
            "requestedBy": {"displayName": r["by"]}}


class Handler(BaseHTTPRequestHandler):
    pins = 0

    def reply(self, value, status=200, cookie=None, raw=None):
        body = raw if raw is not None else json.dumps(value).encode()
        self.send_response(status)
        self.send_header("Content-Type", "image/png" if raw is not None else "application/json")
        self.send_header("Content-Length", str(len(body)))
        if cookie is not None:
            self.send_header("Set-Cookie", cookie)
        self.end_headers()
        self.wfile.write(body)

    def signed_in(self):
        return "connect.sid=made-up" in self.headers.get("Cookie", "")

    def do_GET(self):
        url = urlsplit(self.path)
        path, query = url.path, parse_qs(url.query)
        if path.startswith("/api/v2/pins/"):
            return self.reply({"authToken": "made-up-token"})
        if path.startswith("/t/p/w342/"):
            return self.reply(None, raw=png(TITLES[int(path.rsplit("/", 1)[1].split(".")[0])][4]))
        if path == "/api/v1/settings/public":
            return self.reply({"initialized": True})
        if not self.signed_in():
            return self.reply({}, 403)
        if path == "/api/v1/auth/me":
            return self.reply(ME)
        if path.startswith("/api/v1/discover/"):
            kind = {"movies": "movie", "tv": "tv"}.get(path.rsplit("/", 1)[1])
            return self.reply({"results": [title(n) for n, t in TITLES.items() if kind in (None, t[0])]})
        if path == "/api/v1/search":
            want = query.get("query", [""])[0].lower()
            return self.reply({"results": [title(n) for n, t in TITLES.items() if want in t[1].lower()]})
        if path.startswith(("/api/v1/movie/", "/api/v1/tv/")):
            return self.reply(details(int(path.rsplit("/", 1)[1])))
        if path == "/api/v1/request":
            mine = "requestedBy" in query
            found = [r for r in requests if (r["by"] == ME["displayName"] if mine else r["status"] == 1)]
            return self.reply({"results": [request(r) for r in found]})
        if path.endswith("/quota"):
            return self.reply({"movie": {"limit": 10, "used": 3, "days": 7}, "tv": {"limit": 0}})
        return self.reply({}, 404)

    def do_POST(self):
        path = urlsplit(self.path).path
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if path == "/api/v2/pins":
            return self.reply({"id": 1, "code": "made-up"}, 201)
        if path == "/api/v1/auth/plex":
            return self.reply(ME, cookie="connect.sid=made-up; Path=/; HttpOnly")
        if not self.signed_in():
            return self.reply({}, 403)
        if path == "/api/v1/auth/logout":
            return self.reply({}, cookie="connect.sid=; Path=/")
        if path == "/api/v1/request":
            ask = json.loads(body)
            n = ask["mediaId"]
            requests.insert(0, {"id": 100 + len(requests), "media": n, "status": 1, "by": ME["displayName"],
                                "seasons": ask.get("seasons", [])})
            kind, name, year, _, colour = TITLES[n]
            TITLES[n] = (kind, name, year, 2, colour)
            return self.reply({}, 201)
        parts = path.split("/")
        if len(parts) == 6 and parts[3] == "request" and parts[5] in ("approve", "decline"):
            for r in requests:
                if r["id"] == int(parts[4]):
                    r["status"] = 2 if parts[5] == "approve" else 3
            return self.reply({})
        return self.reply({}, 404)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8792
    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
