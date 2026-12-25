#!/usr/bin/env python3
"""Packs a drawing into one self-contained file to publish or send.  python3 pack.py out.html [index.html]"""
import base64, io, json, pathlib, re, sys

here = pathlib.Path(__file__).resolve().parent
assets = here.parent.parent / 'assets'
out = pathlib.Path(sys.argv[1])
page = pathlib.Path(sys.argv[2] if len(sys.argv) > 2 else here / 'index.html').resolve()


def picture(path):
    """Small enough for a page: at most 420 px high, as WebP."""
    from PIL import Image
    image = Image.open(path).convert('RGBA')
    image.thumbnail((640, 420))
    data = io.BytesIO()
    image.save(data, 'WEBP', quality=88)
    return 'data:image/webp;base64,' + base64.b64encode(data.getvalue()).decode()


def font(match):
    return f'url(data:font/ttf;base64,{base64.b64encode((here / match[1]).read_bytes()).decode()})'


html = page.read_text()
scripts = [(page.parent / s) for s in re.findall(r'<script src="([^"]+)"></script>', html)]
words = set(re.findall(r"""['"`]([\w/-]+)['"`]""", '\n'.join(s.read_text() for s in scripts)))
used = {}
for name in sorted(words):
    key = name if '/' in name else f'places/{name}'
    file = here / 'art' / f'{key[4:]}.webp' if key.startswith('kit/') else assets / f'{key}.png'
    if file.is_file():
        # Pictures made for a drawing are already the size it needs.
        used[key] = 'data:image/webp;base64,' + base64.b64encode(file.read_bytes()).decode() if key.startswith('kit/') else picture(file)
css = re.sub(r'url\(([^)]+\.ttf)\)', font, (here / 'kit.css').read_text())
felt = base64.b64encode((here / 'art' / 'felt.webp').read_bytes()).decode()
css = css.replace('url(art/felt.webp)', f'url(data:image/webp;base64,{felt})')
html = re.sub(r'<link rel="stylesheet" href="[^"]*kit\.css">', lambda m: f'<style>{css}</style><script>window.ART={json.dumps(used)}</script>', html)
for script in scripts:
    html = re.sub(r'<script src="[^"]*' + re.escape(script.name) + '"></script>', lambda m: '<script>' + script.read_text().replace('</script', '<\\/script') + '</script>', html, count=1)
out.write_text(html)
print(f'{out}: {out.stat().st_size / 1e6:.1f} MB, {len(used)} pictures')
