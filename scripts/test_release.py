#!/usr/bin/env python3
"""Try release-now.ps1's Banada Admin steps (and the shortcut's -Unattended) here.

A scratch repository whose origin is a local folder, a scratch site served on 127.0.0.1,
a stand-in release.ps1 and a stand-in cargo: nothing is built, signed or sent anywhere.
Needs PowerShell 7 (`pwsh` on PATH, or PWSH=<path>) and git. Standard library only.

    python3 scripts/test_release.py [-k name]
"""

import functools
import hashlib
import http.server
import json
import os
import shutil
import subprocess
import tempfile
import threading
import time
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
PWSH = os.environ.get("PWSH") or shutil.which("pwsh")

STUB_RELEASE = r'''param($Site, $Notes, $Events, $ServerUrl, [switch] $NoInstall, $ServerTask)
$script:EventsFile = $Events
. (Join-Path $PSScriptRoot "release-steps.ps1")
if ($env:STUB_RELEASE -eq "fail") { exit 1 }
$version = [regex]::Match([System.IO.File]::ReadAllText((Join-Path (Get-Location) "Cargo.toml")), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
Write-Step "build_app"
Write-Step "publish"
$app = Join-Path $Site "app"
$parts = @{}
foreach ($kind in "installer", "portable") {
    $file = "banada-$version-$kind.bin"
    [System.IO.File]::WriteAllText((Join-Path $app $file), "$kind $version")
    $parts[$kind] = @{ file = $file; sha256 = (Get-FileHash (Join-Path $app $file) -Algorithm SHA256).Hash.ToLower() }
}
$feed = @{ version = $version; installer = $parts.installer; portable = $parts.portable }
[System.IO.File]::WriteAllText((Join-Path $app "latest.json"), (ConvertTo-Json $feed -Depth 4))
Write-Mark "published" @{ version = $version }
if ($env:STUB_RELEASE -eq "server") { Write-Problem "server" "The site server didn't restart." }
exit 0
'''

CHANGELOG = """# Changelog

## [Unreleased]

### Added
- **A new thing:** it does something for friends.

### Fixed
- A fix.

## [0.30.0] - 2026-01-01

### Changed
- Old.
"""


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


class Release(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="banada-release-test-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        t = self.tmp
        self.work, self.origin, self.site = t / "work", t / "origin.git", t / "ws" / "site"
        bin_dir = t / "bin"
        for d in (self.work / "scripts", self.work / "client", self.site / "app", bin_dir, t / "profile", t / "local", t / "temp"):
            d.mkdir(parents=True)
        # Stand-ins on PATH.
        self.tool(bin_dir / "cargo", '#!/bin/sh\necho "cargo $*"\n[ "$STUB_CARGO" = "$1" ] && exit 1\n'
                  '[ "$1" = test ] && [ -n "$STUB_DURING_TESTS" ] && eval "$STUB_DURING_TESTS"\nexit 0\n')
        self.tool(bin_dir / "powershell", f'#!/bin/sh\nexec "{PWSH}" "$@"\n')

        for name in ("release-now.ps1", "release-steps.ps1", "announce-app.ps1"):
            shutil.copy(REPO / "scripts" / name, self.work / "scripts" / name)
        (self.work / "scripts" / "release.ps1").write_text(STUB_RELEASE)
        files = {
            "Cargo.toml": '[workspace.package]\nversion = "0.30.0"\n',
            "Cargo.lock": "# lock\n",
            "CHANGELOG.md": CHANGELOG,
            "agent.md": "Released: Banada **0.30.0** (2026-01-01) on the site.\n",
            "progress.md": "- **Banada 0.30.0** is released (2026-01-01): old.\n",
            "client/content_floor.txt": "0\n",
            ".gitignore": "target/\n",
        }
        for name, text in files.items():
            (self.work / name).write_text(text)
        (self.site / "app" / "latest.json").write_text('{"version": "0.30.0"}')
        (self.site / "catalog.json").write_text('{"issued": 5}')
        # A token that must never reach a run's files.
        (t / "ws" / "discord.json").write_text('{"url": "http://127.0.0.1:1", "token": "SECRET-TOKEN"}')

        self.env = dict(os.environ, PATH=f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
                        USERPROFILE=str(t / "profile"), LOCALAPPDATA=str(t / "local"), TEMP=str(t / "temp"),
                        GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@localhost", GIT_COMMITTER_NAME="t",
                        GIT_COMMITTER_EMAIL="t@localhost", GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        self.git("init", "-q", "--bare", "-b", "main", self.origin, cwd=t)
        self.git("init", "-q", "-b", "main")
        self.git("add", "-A")
        self.git("commit", "-qm", "First")
        self.git("tag", "-a", "v0.30.0", "-m", "Banada 0.30.0")
        self.git("remote", "add", "origin", self.origin)
        self.git("push", "-q", "origin", "main", "v0.30.0")
        self.commit_elsewhere("Something new")

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(self.site)))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.live = f"http://127.0.0.1:{server.server_port}"
        self.runs = 0

    def tool(self, path, text):
        path.write_text(text)
        path.chmod(0o755)

    def git(self, *args, cwd=None):
        return subprocess.run(["git", *map(str, args)], cwd=cwd or self.work, env=self.env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit_elsewhere(self, title):
        other = self.tmp / f"other-{time.monotonic_ns()}"
        self.git("clone", "-q", self.origin, other, cwd=self.tmp)
        (other / "note.txt").write_text(title)
        self.git("add", "-A", cwd=other)
        self.git("commit", "-qm", title, cwd=other)
        self.git("push", "-q", "origin", "main", cwd=other)

    def run_dir(self):
        self.runs += 1
        d = self.tmp / "runs" / str(self.runs)
        d.mkdir(parents=True)
        return d

    def script(self, *args, **env):
        command = [PWSH, "-NoProfile", "-NonInteractive", "-File", str(self.work / "scripts" / "release-now.ps1"),
                   "-Site", str(self.site), "-Live", self.live, "-Scratch", *map(str, args)]
        return subprocess.run(command, env=dict(self.env, **env), capture_output=True, text=True,
                              timeout=120, stdin=subprocess.DEVNULL)

    def admin(self, mode, run, **env):
        done = self.script("-Admin", mode, "-RunDir", run, **env)
        events = run / "events.jsonl"
        lines = [json.loads(x) for x in events.read_text().splitlines()] if events.exists() else []
        ends = [e for e in lines if e["event"] == "end"]
        self.assertTrue(ends, f"no end event\n{done.stdout}\n{done.stderr}")
        return ends[-1], lines, done

    def plan(self):
        run = self.run_dir()
        end, _, done = self.admin("plan", run)
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        return json.loads((run / "plan.json").read_text())

    def confirm(self, plan, **changes):
        """What Admin writes when the owner presses Release."""
        run = self.run_dir()
        request = {"protocol": 1, "plan_id": "p", "head": plan["head"], "live_version": plan["live_version"],
                   "resume": plan["resume"], "version": plan["versions"][plan["picked"]]["version"],
                   "notes": plan["notes"], "confirmed_at": int(time.time())}
        request.update(changes)
        (run / "request.json").write_text(json.dumps(request), encoding="utf-8")
        return run

    def untouched(self):
        self.assertEqual(self.git("status", "--porcelain"), "")
        self.assertEqual(self.git("ls-remote", "--tags", "origin").count("refs/tags/v0.31.0"), 0)
        self.assertIn('version = "0.30.0"', (self.work / "Cargo.toml").read_text())

    def test_plan_changes_nothing(self):
        plan = self.plan()
        self.assertEqual([v["version"] for v in plan["versions"]], ["0.30.2", "0.31.0", "0.40.0"])
        self.assertEqual(plan["picked"], 1)
        self.assertIn("A new thing", plan["notes"])
        self.assertEqual(plan["commits"], ["Something new"])
        self.untouched()

    def test_release_as_confirmed(self):
        notes = "- Café notes with \"quotes\" and $5 and $(x)."
        end, events, done = self.admin("run", self.confirm(self.plan(), notes=notes))
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        self.assertEqual([e["id"] for e in events if e["event"] == "step"],
                         ["check", "version", "tests", "clippy", "push", "build_app", "publish", "live", "github", "discord"])
        self.assertIn("v0.31.0", self.git("ls-remote", "--tags", "origin"))
        self.assertIn("Café notes", self.git("log", "-1", "--format=%B"))
        self.assertNotIn("SECRET-TOKEN", done.stdout + done.stderr + json.dumps(events))

    def test_nothing_without_a_confirmation(self):
        end, _, _ = self.admin("run", self.run_dir())
        self.assertEqual(end["result"], "stopped")
        self.untouched()

    def test_old_confirmation_is_refused(self):
        end, _, _ = self.admin("run", self.confirm(self.plan(), confirmed_at=int(time.time()) - 3600))
        self.assertEqual(end["code"], "changed")
        self.untouched()

    def test_a_confirmation_is_used_once(self):
        run = self.confirm(self.plan())
        self.admin("run", run)
        again = self.script("-Admin", "run", "-RunDir", run)
        self.assertEqual(again.returncode, 1)
        self.assertIn("already started", again.stdout)

    def test_main_moved_before_the_confirmation_was_used(self):
        run = self.confirm(self.plan())
        self.commit_elsewhere("Late arrival")
        end, _, _ = self.admin("run", run)
        self.assertEqual(end["code"], "changed")
        self.untouched()

    def test_bad_versions_and_empty_notes(self):
        plan = self.plan()
        for changes in ({"version": "0.30.0"}, {"version": "0.29.0"}, {"version": "v0.31.0"}, {"version": "x"}, {"notes": "  "}):
            end, _, _ = self.admin("run", self.confirm(plan, **changes))
            self.assertEqual(end["result"], "stopped", changes)
            self.untouched()

    def test_dirty_checkout(self):
        (self.work / "note.txt").write_text("someone is working")
        end, _, _ = self.admin("plan", self.run_dir())
        self.assertEqual(end["code"], "dirty")

    def test_one_at_a_time(self):
        plan = self.plan()
        hold = self.tmp / "hold"
        first = self.confirm(plan)
        wait = f'touch {hold}.in; while [ ! -f {hold}.go ]; do sleep 0.2; done'
        thread = threading.Thread(target=self.admin, args=("run", first), kwargs={"STUB_DURING_TESTS": wait})
        thread.start()
        try:
            for _ in range(300):
                if Path(f"{hold}.in").exists():
                    break
                time.sleep(0.1)
            end, _, _ = self.admin("plan", self.run_dir())
            self.assertEqual(end["code"], "busy")
        finally:
            Path(f"{hold}.go").touch()
            thread.join()

    def test_failed_tests_put_the_files_back(self):
        end, _, _ = self.admin("run", self.confirm(self.plan()), STUB_CARGO="test")
        self.assertEqual(end["result"], "stopped")
        self.untouched()

    def test_rejected_push_puts_the_files_back(self):
        run = self.confirm(self.plan())
        self.tool(self.origin / "hooks" / "pre-receive", "#!/bin/sh\nexit 1\n")
        end, _, done = self.admin("run", run)
        self.assertEqual(end["result"], "stopped", done.stdout)
        self.untouched()

    def test_cut_off_then_undone(self):
        run = self.confirm(self.plan())
        # The release process is killed during its tests.
        self.script("-Admin", "run", "-RunDir", run, STUB_DURING_TESTS="kill -9 $PPID")
        self.assertIn("0.31.0", (self.work / "Cargo.toml").read_text())
        end, _, done = self.admin("undo", run)
        self.assertEqual(end["result"], "done", done.stdout)
        self.untouched()

    def test_undo_leaves_other_peoples_edits(self):
        run = self.confirm(self.plan())
        self.script("-Admin", "run", "-RunDir", run, STUB_DURING_TESTS="kill -9 $PPID")
        (self.work / "CHANGELOG.md").write_text("mine")
        end, _, _ = self.admin("undo", run)
        self.assertEqual(end["result"], "stopped")
        self.assertEqual((self.work / "CHANGELOG.md").read_text(), "mine")

    def test_tagged_but_not_published_is_finished(self):
        end, _, _ = self.admin("run", self.confirm(self.plan()), STUB_RELEASE="fail")
        self.assertEqual(end["result"], "stopped")
        plan = self.plan()
        self.assertTrue(plan["resume"])
        end, _, done = self.admin("run", self.confirm(plan))
        self.assertEqual(end["result"], "done", done.stdout)

    def test_problems_are_told_and_tried_again(self):
        run = self.confirm(self.plan())
        end, events, _ = self.admin("run", run, STUB_RELEASE="server")
        self.assertEqual(end["result"], "problems")
        self.assertEqual([e["id"] for e in events if e["event"] == "problem"], ["server"])
        end, _, done = self.admin("finish", run)
        self.assertEqual(end["result"], "done", done.stdout)

    def test_only_the_failed_upload_is_tried_again(self):
        # GitHub is skipped in a trial run, so the failure is written in by hand.
        run = self.confirm(self.plan())
        _, events, _ = self.admin("run", run)
        events = [e for e in events if e["event"] != "end" and e.get("id") != "github_done"]
        events.append({"v": 1, "t": 1, "event": "problem", "id": "github", "text": "The GitHub upload failed."})
        events.append({"v": 1, "t": 1, "event": "end", "result": "problems", "code": "", "text": ""})
        (run / "events.jsonl").write_text("".join(json.dumps(e) + "\n" for e in events))
        end, after, done = self.admin("finish", run)
        self.assertEqual(end["result"], "done", done.stdout)
        self.assertEqual([e["id"] for e in after[len(events):] if e["event"] == "step"], ["github"])

    def test_a_problem_that_cannot_be_retried_stays_said(self):
        run = self.confirm(self.plan())
        self.admin("run", run)
        with (run / "events.jsonl").open("a") as events:
            events.write(json.dumps({"v": 1, "t": 1, "event": "problem", "id": "admin_build", "text": "No build."}) + "\n")
        for _ in range(2):
            end, _, done = self.admin("finish", run)
            self.assertEqual(end["result"], "problems", done.stdout)

    def test_someone_edits_a_version_file_during_the_tests(self):
        edit = f"echo mine >> {self.work}/CHANGELOG.md"
        for cargo in ("", "clippy"):
            end, _, done = self.admin("run", self.confirm(self.plan()), STUB_DURING_TESTS=edit, STUB_CARGO=cargo)
            self.assertEqual(end["result"], "stopped", done.stdout)
            self.assertIn("mine", (self.work / "CHANGELOG.md").read_text())
            self.assertEqual(self.git("ls-remote", "--tags", "origin").count("refs/tags/v0.31.0"), 0)
            self.git("checkout", "--", "CHANGELOG.md")

    def test_a_script_error_while_setting_the_version(self):
        plan = self.plan()
        (self.site / "catalog.json").write_text("not json")
        for args in (("-Admin", "run", "-RunDir", self.confirm(plan)), ("-Unattended",)):
            done = self.script(*args)
            self.assertNotEqual(done.returncode, 0, done.stdout)
            self.untouched()

    def test_the_shortcut_still_releases(self):
        done = self.script("-Unattended")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("v0.31.0", self.git("ls-remote", "--tags", "origin"))

    def test_scratch_refuses_the_live_site(self):
        done = subprocess.run(
            [PWSH, "-NoProfile", "-File", str(self.work / "scripts" / "release-now.ps1"), "-Site", str(self.site), "-Scratch"],
            env=self.env, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=60)
        self.assertNotEqual(done.returncode, 0)
        self.untouched()


if __name__ == "__main__":
    if not PWSH:
        raise SystemExit("test_release: no pwsh (install PowerShell 7 or set PWSH)")
    unittest.main()
