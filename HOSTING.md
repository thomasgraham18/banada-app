# Hosting the mod server

The admin tool writes a folder called `site/` (inside your workspace). Friends' installers
download everything from it, and the admin tool serves it itself:

```
friends' installer --https--> Cloudflare --tunnel--> http://127.0.0.1:8787 --> site/ folder
        https://banadaapp.thomasg.ca                  (the admin tool's built-in server)
```

## 1. Serve `site/` locally on port 8787

### The admin tool (normal way)

Open the admin tool. It starts serving `<workspace>\site` on `127.0.0.1:8787` straight away;
the bottom bar shows `● serving :8787 [ stop ]` and the last request it answered.

- **Closing the admin tool stops serving.** While it is closed, friends can't install or update.
  Use the standalone server (below) if you want to serve without the editor open.
- `[ stop ]` / `[ start ]` in the bottom bar turn it off and on; the choice is remembered
  (`auto_serve` in `%APPDATA%\banada-admin\config.json`).
- If the port is taken, the bar says so in red (e.g. `port 8787 is already in use; close
  whatever is using it or choose another port`). Find the program with
  `netstat -ano | findstr :8787` (last column is its process id). To use another port, close the
  admin tool, change `serve_port` in `config.json`, and point the tunnel at the new port.

It only listens on `127.0.0.1`, so nothing on your network can reach it directly; only the
tunnel (running on this PC) can.

### Headless: `banada-admin serve`

To serve without the editor open (for example from a scheduled task at log-on):

```
banada-admin serve --site "C:\path\to\workspace\site"            # port 8787, 127.0.0.1
banada-admin serve --site "C:\path\to\workspace\site" --port 8790
```

It prints one line per request (`GET /catalog.json 200 475 B`) and runs until you press Ctrl+C or
close its window. Don't run it and the admin tool on the same port at once: the second one
reports the port as in use. `--bind 0.0.0.0` would let other computers connect directly; don't,
unless you know you need it.

### What the server will and won't serve

Only `GET`/`HEAD` of exactly these, everything else is `404` (other methods `405`):

| URL | Cache-Control |
|---|---|
| `/catalog.json` | `no-cache` (a publish is seen at once): the list of packs, each with its kind (`mods` or `files`) |
| `/games.json` | `no-cache`: a stub left for copies older than the catalog; it only tells them to update |
| `/manifests/<pack id>.json` | `no-cache` |
| `/blobs/<xx>/<sha256>` | `private, max-age=31536000, immutable` (named by content, never changes; `private` so Cloudflare never hands one to someone access control would refuse) |
| `/music.json`, `/music.json.sig`, `/music/<sha256>` | `private, no-store`: Polar Pulse's music pack, only for approved PCs, and `404` for everyone while access control is off |
| `/app/latest.json`, `/app/latest.json.sig` | `no-cache` (how installed copies learn about a new version) |
| `/app/banada-<version>-setup.exe`, `/app/banada-<version>-portable.zip` | `public, max-age=31536000, immutable` (a released version never changes) |

No folder listings, no other files (`.tmp`/`.part` leftovers included), and links (symlinks,
junctions) inside `site/` are not followed. Downloads can resume (`Range` requests).

### Approved PCs only (access control)

The site's address is public, so by default anyone with it can list and download every pack. The
admin tool's **Usage** page has a **Who can get packs** card: approve your friends' PCs (each card
has **Approve**), then **Turn on**. From then on `catalog.json`, manifests, their signatures and
`blobs/` answer `403` unless the request's `X-Banada-Id` is approved; `app/` and `games.json`
stay open, so a new friend can still install Banada. A new friend's PC appears on the Usage page
once they open Banada ("refused the pack list"); approve it and it gets packs from its next check.
The list is `<workspace>\usage\approved.json`, read again by the server whenever it changes.

**Block** (on a friend's card, or beside an address under **Addresses**) refuses one PC or one
internet connection everything, `app/` and reports included, even while access control is off and
even if the PC is approved. Nothing is blocked automatically. The list is
`<workspace>\usage\blocked.json`. Cloudflare may still hand a blocked visitor an installer it has
cached (`/app/banada-*`, public anyway); pack files and lists always come from the server.

Cloudflare also rate-limits `/catalog.json`, `/manifests/*`, `/report*` and `/event` to 60
requests per 10 seconds per address (a rate-limiting rule in the dashboard).

### Always on: the standalone server (`banada-server.exe`)

The admin tool only serves while it is open. For a server that is just always there, install
the background server once (PowerShell, in the repo):

```
cargo build --release -p banada-admin
.\scripts\install-server.ps1 -Site C:\Users\you\Documents\banada-workspace\site
```

It copies `banada-server.exe` to `%LOCALAPPDATA%\BanadaServer\`, registers a per-user
scheduled task `BanadaServer` (starts at every log-on, restarts itself if it stops, no admin
rights needed) and checks that it answers. It writes the friends' usage log too (`<workspace>\usage\`, beside `site\`), which the admin tool's Usage page and `banada-admin usage --site <site>` read. It serves the same files as the admin tool, only
read-only, on `127.0.0.1:8787`. Its log is `%LOCALAPPDATA%\BanadaServer\server.log` (one line
per request; rotated at 2 MB).

- **Updating:** `.\scripts\release.ps1` restarts it with the new exe after a release when the
  task exists. To update by hand, run `install-server.ps1` again (it remembers the site and port).
- **Admin tool alongside it:** only one program can use the port. If the admin tool starts
  second, it sees the background server answering and shows "Served by the background server"
  instead of an error. Publishing in the admin tool still works: the server reads the site
  folder fresh on every request.
- **Stop/remove:** `.\scripts\install-server.ps1 -Remove`.
- **Try it safely:** `-Site .\example-server -Port 8790 -TaskName BanadaServerTest
  -InstallDir $env:TEMP\banada-server-test`, then `-Remove` with the same name.

### Optional alternative: Caddy

If you'd rather run a separate web server (it serves any file in the folder, so keep only the
site in it):

```
caddy file-server --root "C:\path\to\workspace\site" --listen 127.0.0.1:8787
```

**Never use another server while a music pack is published** (the "Music for Polar Pulse" card):
only Banada's server keeps it to approved friends, and Caddy or Python would hand
`site\music.json` and `site\music\` to anyone. Don't add a Cloudflare cache rule for them either.

Turn the admin tool's server off (`[ stop ]`) first, or it will find the port in use. Caddy
doesn't send the cache headers above, so with Caddy add the Cloudflare cache rule in step 3.

## 2. Cloudflare Tunnel

Public hostname `banadaapp.thomasg.ca`, service `http://127.0.0.1:8787`. In a `cloudflared`
config file:

```yaml
ingress:
  - hostname: banadaapp.thomasg.ca
    service: http://127.0.0.1:8787
  - service: http_status:404
```

## 3. Caching

The built-in server sends `Cache-Control` itself (table above), so **no Cloudflare cache rule is
needed**: `catalog.json` and manifests are revalidated on every request, and blobs are cached
for a year by the app's own downloads but never by Cloudflare. Don't add a cache rule for
`/blobs/*`: with access control on, Cloudflare would serve cached pack files to anyone. Error answers (`404` etc.) are sent with `no-store`, so a file that is about to be
published is never stuck as "not found".

Only if you serve with something else (Caddy, Python): add a cache rule that **bypasses the
cache** for `/catalog.json` and `/manifests/*` (and `/blobs/*` if you use access control).

## 4. Check it works

- Open `http://127.0.0.1:8787/catalog.json` (local) and `https://banadaapp.thomasg.ca/catalog.json`
  (through the tunnel) in a browser after publishing.
- The admin tool's footer shows `tunnel up` once the public URL answers (checked every 30 s,
  independently of the local server).
- `banada-admin check --site "C:\path\to\workspace\site"` verifies the folder itself.

## 5. Banada's own updates (`site/app/`)

Installed copies of Banada look for a new version of the app itself at
`https://banadaapp.thomasg.ca/app/latest.json` (shortly after opening, then every 6 hours).
So, like content, **app updates only reach friends while this server is running**.

Publishing a release puts four files in `site/app/` (built by `scripts\release.ps1`):
`latest.json`, `latest.json.sig` (its ed25519 signature), `banada-<version>-setup.exe` and
`banada-<version>-portable.zip`. The app checks the signature with the public key built into
it, and each download's size and SHA-256, before using anything; a file changed on the server
or in transit is refused. Never edit `latest.json` by hand: re-run the release instead.

Friends' first install: send them `banada-<version>-setup.exe` from `site/app/` (or the URL
`https://banadaapp.thomasg.ca/app/banada-<version>-setup.exe`). From then on it updates itself.

Each release is also put on the public `banada-downloads` repository's Releases
(`scripts\publish-github.ps1`; the code's own repository is not for friends), and the download
page on thomasg.ca gets the installer from there. The app's own updates still come from the
site; later they can move to the GitHub release too (a public repository is needed so friends
don't need a login); building the client with
`BANADA_UPDATE_URL=https://github.com/<owner>/<repo>/releases/latest/download` points it there.

## Local testing without the tunnel

Serve `example-server/` (or a copy of a workspace `site/`) on another port, e.g.
`banada-admin serve --site example-server --port 8000`, and build the client with
`BANADA_SERVER_URL=http://localhost:8000`. The admin tool's public address is
`base_url` in `%APPDATA%\banada-admin\config.json`.
