# Draws the app icons in the Line Igloo look: thin neon lines on the
# near-black ground, in a rounded square. Pure Python, no packages.
#
#   python scripts/icons.py            # writes into assets/icon/
#
# For each app it writes <name>.ico (16-256 px), <name>-256.png and
# <name>-256.rgba (the raw pixels the window icon uses).
#   banada        a cyan line igloo with a coral door
#   banada-admin  the same igloo with an amber key badge
#   banada-panel  a cyan line cube with a mint dot
import math, os, struct, sys, zlib

GROUND = (0x07, 0x0B, 0x1F)
CYAN = (0x7F, 0xF0, 0xFF)
CORAL = (0xFF, 0x8A, 0x7A)
MINT = (0x5E, 0xF2, 0xC2)
AMBER = (0xFF, 0xB3, 0x6B)
WHITE = (255, 255, 255)


def clamp(x):
    return max(0.0, min(1.0, x))


def seg(px, py, a, b):
    ax, ay = a
    bx, by = b
    dx, dy = bx - ax, by - ay
    t = clamp(((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy))
    return math.hypot(px - (ax + t * dx), py - (ay + t * dy))


def upper_arc(px, py, cx, cy, r):
    """Distance to the top half of a circle."""
    if py <= cy:
        return abs(math.hypot(px - cx, py - cy) - r)
    return min(math.hypot(px - (cx - r), py - cy), math.hypot(px - (cx + r), py - cy))


# ---- Shapes. Each returns (distance to its main lines, distance to its
# detail lines, which are left out at small sizes).

def cube(px, py):
    p = dict(t=(128, 46), ul=(58, 86), ur=(198, 86), c=(128, 126), ll=(58, 170), lr=(198, 170), b=(128, 210))
    edges = [("t", "ul"), ("t", "ur"), ("ul", "c"), ("ur", "c"), ("c", "b"), ("ul", "ll"), ("ur", "lr"), ("ll", "b"), ("lr", "b")]
    return min(seg(px, py, p[a], p[b]) for a, b in edges), 1e9


# The igloo: a dome on a ground line, a round-topped door, two courses of
# blocks with a few joints.
CX, CY, R = 128, 174, 92
DOOR_L, DOOR_R, DOOR_TOP = 108, 148, CY - 26  # the arch's centre height


def igloo(px, py):
    main = min(upper_arc(px, py, CX, CY, R), seg(px, py, (CX - R - 14, CY), (CX + R + 14, CY)))
    door = min(
        upper_arc(px, py, 128, DOOR_TOP, 20),
        seg(px, py, (DOOR_L, DOOR_TOP), (DOOR_L, CY)),
        seg(px, py, (DOOR_R, DOOR_TOP), (DOOR_R, CY)),
    )
    detail = 1e9
    for y in (CY - 36, CY - 70):
        half = math.sqrt(R * R - (CY - y) ** 2) - 6
        if y > DOOR_TOP - 20 - 6:  # this course meets the door: two pieces
            detail = min(detail, seg(px, py, (CX - half, y), (DOOR_L - 8, y)), seg(px, py, (DOOR_R + 8, y), (CX + half, y)))
        else:
            detail = min(detail, seg(px, py, (CX - half, y), (CX + half, y)))
    a, b = CY - 36, CY - 70
    for x, y0, y1 in ((80, a, CY), (176, a, CY), (104, b, a), (152, b, a), (128, CY - R, b)):
        detail = min(detail, seg(px, py, (x, y0 + 4), (x, y1 - 4)))
    return main, detail, door


def mix(c, k, amt):
    return [c[i] + (k[i] - c[i]) * amt for i in range(3)]


def line(col, d, w, s, color, glow_amt=0.55, reach=14.0):
    """Adds a neon line at distance `d`: a soft glow plus a bright core."""
    glow = glow_amt * math.exp(-max(d - w / 2, 0) / reach)
    core = clamp((w / 2 - d) / s + 0.5)
    col = mix(col, color, glow * 0.6)
    col = mix(col, color, core)
    return mix(col, WHITE, core * 0.25)


def dot(col, ux, uy, cx, cy, r, s, color):
    dm = math.hypot(ux - cx, uy - cy) - r
    col = mix(col, color, 0.5 * math.exp(-max(dm, 0) / 9.0) * 0.6)
    return mix(col, color, clamp(0.5 - dm / s))


def key_badge(col, ux, uy, s, small):
    """An amber key in the bottom-right corner (a plain dot when tiny)."""
    if small:
        return dot(col, ux, uy, 206, 206, 18, s, AMBER)
    w = max(6.0, 1.6 * s)
    ring = abs(math.hypot(ux - 188, uy - 188) - 14)
    shaft = seg(ux, uy, (198, 198), (228, 228))
    teeth = min(seg(ux, uy, (214, 214), (206, 222)), seg(ux, uy, (222, 222), (214, 230)))
    # A dark disc behind it so it reads over the igloo's glow.
    db = math.hypot(ux - 204, uy - 204) - 40
    col = mix(col, GROUND, clamp(0.5 - db / s) * 0.85)
    return line(col, min(ring, shaft, teeth), w, s, AMBER, glow_amt=0.5, reach=8.0)


def render(n, app):
    s = 256 / n
    small = n <= 32
    rows = []
    for y in range(n):
        row = []
        for x in range(n):
            ux, uy = (x + 0.5) * s, (y + 0.5) * s
            # The rounded square.
            r = 44
            qx = max(abs(ux - 128) - (128 - 8 - r), 0)
            qy = max(abs(uy - 128) - (128 - 8 - r), 0)
            a = clamp(0.5 - (math.hypot(qx, qy) - r) / s)
            col = list(GROUND)
            if a > 0:
                w = max(7.0, 1.6 * s)  # keep lines visible at 16 px
                if app == "banada-panel":
                    # Kept in the order the first panel icon was drawn.
                    main, _ = cube(ux, uy)
                    glow = 0.55 * math.exp(-max(main - w / 2, 0) / 14.0)
                    core = clamp((w / 2 - main) / s + 0.5)
                    dm = math.hypot(ux - 204, uy - 204) - 15
                    col = mix(col, CYAN, glow * 0.6)
                    col = mix(col, MINT, 0.5 * math.exp(-max(dm, 0) / 9.0) * 0.6)
                    col = mix(col, CYAN, core)
                    col = mix(col, WHITE, core * 0.25)
                    col = mix(col, MINT, clamp(0.5 - dm / s))
                else:
                    main, detail, door = igloo(ux, uy)
                    if not small:
                        col = line(col, detail, max(4.0, 1.2 * s), s, CYAN, glow_amt=0.25, reach=8.0)
                    col = line(col, main, w, s, CYAN)
                    col = line(col, door, w, s, CORAL, glow_amt=0.7, reach=12.0)
                    if app == "banada-admin":
                        col = key_badge(col, ux, uy, s, small)
            row.append(tuple(int(v + 0.5) for v in col) + (int(a * 255 + 0.5),))
        rows.append(row)
    return rows


def png(rows):
    n = len(rows)
    raw = b"".join(b"\0" + bytes(v for p in row for v in p) for row in rows)

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def write(out, app):
    sizes = [16, 24, 32, 48, 64, 128, 256]
    imgs = {n: render(n, app) for n in sizes}
    pngs = {n: png(imgs[n]) for n in sizes}
    with open(os.path.join(out, f"{app}-256.png"), "wb") as f:
        f.write(pngs[256])
    with open(os.path.join(out, f"{app}-256.rgba"), "wb") as f:
        f.write(bytes(v for row in imgs[256] for p in row for v in p))
    head = struct.pack("<HHH", 0, 1, len(sizes))
    off = 6 + 16 * len(sizes)
    dirs = data = b""
    for n in sizes:
        d = pngs[n]
        dirs += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(d), off + len(data))
        data += d
    with open(os.path.join(out, f"{app}.ico"), "wb") as f:
        f.write(head + dirs + data)


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "assets", "icon")
    apps = sys.argv[2:] or ["banada", "banada-admin", "banada-panel"]
    for app in apps:
        write(out, app)
        print("wrote", app)
