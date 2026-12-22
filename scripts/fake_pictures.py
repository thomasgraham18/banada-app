#!/usr/bin/env python3
"""A stand-in for OpenAI's image service, for looking at Admin's screens.

    fake_pictures.py [port] [seconds]     default 8793, answering after 4 s

Start Admin's UI-testing build with BANADA_ADMIN_PICTURES_URL pointing here:

    BANADA_ADMIN_PICTURES_URL=http://127.0.0.1:8793 python3 scripts/ui_test.py start admin

It draws plain shapes. Words with "refused" in them are turned down as the real
service turns some down, and "credit" answers as an account with none left.
Standard library only.
"""

import base64
import json
import struct
import sys
import time
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SIDE = 1024
COLOURS = [(143, 240, 200), (178, 150, 255), (255, 190, 90), (170, 225, 255)]


def png(colour, shape):
    """A see-through PNG: a ring, a diamond, a dome or a disc with a pale edge."""
    half = SIDE // 2
    rows = bytearray()
    for y in range(SIDE):
        rows.append(0)
        for x in range(SIDE):
            dx, dy = x - half, y - half
            if shape == 1:
                far = (abs(dx) + abs(dy)) / 360
            elif shape == 2:
                far = max((dx * dx + (dy - 150) ** 2) ** 0.5 / 340, 1.2 if dy > 150 else 0)
            else:
                far = (dx * dx + dy * dy) ** 0.5 / 330
            if far > 1 or (shape == 3 and far < 0.55):
                rows += b"\0\0\0\0"
            elif far > 0.93:
                rows += bytes((245, 250, 255, 255))
            else:
                rows += bytes((*colour, 255))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", SIDE, SIDE, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b"")


class Service(BaseHTTPRequestHandler):
    drawn = 0

    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        time.sleep(self.server.seconds)
        words = asked.get("prompt", "").rsplit("The object:", 1)[-1]
        if "refused" in words:
            return self.answer(400, {"error": {"code": "moderation_blocked", "message": "Blocked."}})
        if "credit" in words:
            return self.answer(429, {"error": {"code": "insufficient_quota", "message": "No quota."}})
        data = []
        for _ in range(asked.get("n", 1)):
            n = Service.drawn
            Service.drawn += 1
            data.append({"b64_json": base64.b64encode(png(COLOURS[n % 4], (n + n // 4) % 4)).decode()})
        self.answer(200, {"data": data})

    def answer(self, status, body):
        body = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1]) if len(sys.argv) > 1 else 8793), Service)
    server.seconds = float(sys.argv[2]) if len(sys.argv) > 2 else 4
    server.serve_forever()
