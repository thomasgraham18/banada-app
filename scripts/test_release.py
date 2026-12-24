#!/usr/bin/env python3
"""Try release-now.ps1's Banada Admin steps (and the shortcut's -Unattended) here.

A scratch repository whose origin is a local folder, a scratch site served on 127.0.0.1,
a stand-in release.ps1 and a stand-in cargo: nothing is built, signed or sent anywhere.
Needs PowerShell 7 (`pwsh` on PATH, or PWSH=<path>) and git. Standard library only.

    python3 scripts/test_release.py [-k name]

Also runs on Windows with PWSH=powershell (Windows PowerShell 5.1, what the release really
runs on): .github/workflows/release-script.yml does. BANADA_ADMIN_E2E=1 adds the test that
has Banada Admin's own code start the script.
"""

import functools
import hashlib
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
PWSH = os.environ.get("PWSH") or shutil.which("pwsh")
WINDOWS = os.name == "nt"

# Stands in for cargo: every command works, unless told otherwise.
STUB_CARGO = """import os, sys, time
from pathlib import Path
print("cargo", *sys.argv[1:], flush=True)
command = sys.argv[1]
if command == "test" and os.environ.get("STUB_APPEND"):
    with open(os.environ["STUB_APPEND"], "a") as f:
        f.write("mine\\n")
if command == "test" and os.environ.get("STUB_HOLD"):
    hold = os.environ["STUB_HOLD"]
    Path(hold + ".in").touch()
    for _ in range(600):
        if Path(hold + ".go").exists():
            break
        time.sleep(0.1)
sys.exit(1 if os.environ.get("STUB_CARGO") == command else 0)
"""

# Stands in for `banada-admin promote`: copies the private release over the public one.
STUB_ADMIN = """import shutil, sys
from pathlib import Path
site = Path(sys.argv[sys.argv.index("--site") + 1])
private = site.parent / "private"
shutil.copytree(private / "app", site / "app", dirs_exist_ok=True)
shutil.rmtree(private)
"""

STUB_RELEASE = r'''param($Site, $Notes, $Events, $ServerUrl, [switch] $NoInstall, $ServerTask, [switch] $Everyone, [switch] $OwnerOnly)
$Private = -not $Everyone
$script:EventsFile = $Events
. (Join-Path $PSScriptRoot "release-steps.ps1")
if ($env:STUB_RELEASE -eq "fail") { exit 1 }
Write-Host "lto=$env:CARGO_PROFILE_RELEASE_LTO jobs=$env:BANADA_BUILD_JOBS"
$version = [regex]::Match([System.IO.File]::ReadAllText((Join-Path (Get-Location) "Cargo.toml")), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
Write-Step "build_app"
Write-Step "publish"
$app = Join-Path $Site "app"
if ($Private) { $app = Join-Path (Split-Path -Parent $Site) "private/app"; [void](New-Item -ItemType Directory -Force $app) }
$parts = @{}
foreach ($kind in "installer", "portable") {
    $file = "banada-$version-$kind.bin"
    [System.IO.File]::WriteAllText((Join-Path $app $file), "$kind $version")
    $parts[$kind] = @{ file = $file; sha256 = (Get-FileHash (Join-Path $app $file) -Algorithm SHA256).Hash.ToLower() }
}
$feed = @{ version = $version; notes = [System.IO.File]::ReadAllText($Notes); installer = $parts.installer; portable = $parts.portable }
[System.IO.File]::WriteAllText((Join-Path $app "latest.json"), (ConvertTo-Json $feed -Depth 4))
$audience = if ($Private) { "me" } else { "everyone" }
Write-Mark "published" @{ version = $version; audience = $audience }
if ($env:STUB_RELEASE -eq "server") { Write-Problem "server" "The site server didn't restart." }
exit 0
'''

CHANGELOG = """# Changelog

## [Unreleased]

### Added
- **A new thing:** it does something for friends of Mr. Walrus. Only the first sentence is told.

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
    # Most tests are about the full release; development releases have their own.
    full = True

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="banada-release-test-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        t = self.tmp
        self.work, self.origin, self.site = t / "work", t / "origin.git", t / "ws" / "site"
        bin_dir = t / "bin"
        for d in (self.work / "scripts", self.work / "client", self.site / "app", bin_dir, t / "profile", t / "local", t / "temp"):
            d.mkdir(parents=True)
        # Stand-ins on PATH.
        if WINDOWS:
            (bin_dir / "cargo.py").write_text(STUB_CARGO)
            (bin_dir / "cargo.cmd").write_text(f'@"{sys.executable}" "%~dp0cargo.py" %*\n')
            (bin_dir / "gh.cmd").write_text("@if defined STUB_GH exit /b %STUB_GH%\n@exit /b 0\n")
        else:
            self.tool(bin_dir / "cargo", f"#!{sys.executable}\n{STUB_CARGO}")
            self.tool(bin_dir / "gh", "#!/bin/sh\nexit ${STUB_GH:-0}\n")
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
            (self.work / name).write_text(text, encoding="utf-8", newline="\n")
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
                              capture_output=True, encoding="utf-8", errors="replace").stdout.strip()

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

    def command(self, *args):
        return [PWSH, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File",
                str(self.work / "scripts" / "release-now.ps1"), *(["-Full"] if self.full else []), *map(str, args)]

    def script(self, *args, **env):
        command = self.command("-Site", self.site, "-Live", self.live, "-Scratch", *args)
        return subprocess.run(command, env=dict(self.env, **env), capture_output=True, encoding="utf-8",
                              errors="replace", timeout=240, stdin=subprocess.DEVNULL)

    def wait_for(self, path):
        for _ in range(600):
            if Path(path).exists():
                return
            time.sleep(0.1)
        self.fail(f"never got to {path}")

    def cut_off(self, run):
        """Start the confirmed run, and end its process during the tests."""
        hold = self.tmp / f"cut{self.runs}"
        command = self.command("-Site", self.site, "-Live", self.live, "-Scratch", "-Admin", "run", "-RunDir", run)
        process = subprocess.Popen(command, env=dict(self.env, STUB_HOLD=str(hold)), stdin=subprocess.DEVNULL,
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            self.wait_for(f"{hold}.in")
        finally:
            process.kill()
            process.wait()
            Path(f"{hold}.go").touch()

    def admin(self, mode, run, **env):
        done = self.script("-Admin", mode, "-RunDir", run, **env)
        events = run / "events.jsonl"
        lines = [json.loads(x) for x in events.read_text(encoding="utf-8").splitlines()] if events.exists() else []
        ends = [e for e in lines if e["event"] == "end"]
        self.assertTrue(ends, f"no end event\n{done.stdout}\n{done.stderr}")
        return ends[-1], lines, done

    def plan(self):
        run = self.run_dir()
        end, _, done = self.admin("plan", run)
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        return json.loads((run / "plan.json").read_text(encoding="utf-8"))

    def confirm(self, plan, **changes):
        """What Admin writes when the owner presses Release."""
        run = self.run_dir()
        request = {"protocol": 1, "plan_id": "p", "head": plan["head"], "live_version": plan["live_version"],
                   "resume": plan["resume"], "version": plan["versions"][plan["picked"]]["version"],
                   "notes": plan["notes"], "confirmed_at": int(time.time()), "audience": "everyone"}
        request.update(changes)
        (run / "request.json").write_text(json.dumps(request), encoding="utf-8")
        return run

    def untouched(self):
        self.assertEqual(self.git("status", "--porcelain"), "")
        self.assertEqual(self.git("ls-remote", "--tags", "origin").count("refs/tags/v0.31.0"), 0)
        self.assertIn('version = "0.30.0"', (self.work / "Cargo.toml").read_text())

    def test_a_number_the_owner_named_is_offered(self):
        self.git("pull", "-q", "origin", "main")
        changelog = self.work / "CHANGELOG.md"
        changelog.write_text(changelog.read_text(encoding="utf-8").replace("## [Unreleased]\n", "## [Unreleased]\n\n<!-- release: big -->\n<!-- release: 0.45.0 -->\n", 1), encoding="utf-8", newline="")
        self.git("commit", "-qam", "Name it")
        self.git("push", "-q", "origin", "main")
        plan = self.plan()
        self.assertEqual([v["version"] for v in plan["versions"]], ["0.30.2", "0.31.0", "0.45.0"])
        self.assertEqual(plan["picked"], 2)
        self.assertNotIn("0.45.0", plan["notes"])

    def test_plan_changes_nothing(self):
        plan = self.plan()
        self.assertEqual([v["version"] for v in plan["versions"]], ["0.30.2", "0.31.0", "0.40.0"])
        self.assertEqual(plan["picked"], 1)
        self.assertIn("A new thing", plan["notes"])
        self.assertIn("for friends of Mr. Walrus.", plan["notes"])
        self.assertNotIn("Only the first", plan["notes"])
        self.assertEqual(plan["commits"], ["Something new"])
        # Words, never null: Banada Admin reads these as text.
        self.assertEqual((plan["private_version"], plan["private_notes"]), ("", ""))
        self.untouched()

    def test_a_missing_github_sign_in_is_said_at_the_start(self):
        for code, warned in (("1", True), ("0", False)):
            run = self.run_dir()
            end, _, done = self.admin("plan", run, BANADA_CHECK_GH="1", STUB_GH=code)
            self.assertEqual(end["result"], "done", done.stdout + done.stderr)
            warnings = json.loads((run / "plan.json").read_text(encoding="utf-8"))["warnings"]
            self.assertEqual(any("gh auth login" in w for w in warnings), warned, warnings)

    def test_a_development_release_leaves_the_tests_out(self):
        self.full = False
        # "cargo test" would fail here, so finishing shows it never ran.
        end, events, done = self.admin("run", self.confirm(self.plan()), STUB_CARGO="test")
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        self.assertNotIn("tests", [e["id"] for e in events if e["event"] == "step"])
        self.assertIn("lto=off jobs=", done.stdout)

    def test_release_as_confirmed(self):
        notes = "- Café notes with \"quotes\" and $5 and $(x)."
        end, events, done = self.admin("run", self.confirm(self.plan(), notes=notes))
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        self.assertEqual([e["id"] for e in events if e["event"] == "step"],
                         ["check", "version", "tests", "clippy", "push", "build_app", "publish", "live", "github", "discord"])
        self.assertIn("v0.31.0", self.git("ls-remote", "--tags", "origin"))
        self.assertIn("Café notes", self.git("log", "-1", "--format=%B"))
        self.assertIn("lto= jobs=", done.stdout)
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

    def test_a_lock_file_cargo_rewrote_does_not_stop_a_release(self):
        (self.work / "Cargo.lock").write_text("# lock, rewritten by a build\n")
        self.assertTrue(self.plan()["versions"])

    def test_dirty_checkout(self):
        (self.work / "note.txt").write_text("someone is working")
        end, _, _ = self.admin("plan", self.run_dir())
        self.assertEqual(end["code"], "dirty")

    def test_one_at_a_time(self):
        plan = self.plan()
        hold = self.tmp / "hold"
        first = self.confirm(plan)
        thread = threading.Thread(target=self.admin, args=("run", first), kwargs={"STUB_HOLD": str(hold)})
        thread.start()
        try:
            self.wait_for(f"{hold}.in")
            end, _, _ = self.admin("plan", self.run_dir())
            self.assertEqual(end["code"], "busy")
        finally:
            Path(f"{hold}.go").touch()
            thread.join()

    def test_failed_tests_put_the_files_back(self):
        end, _, _ = self.admin("run", self.confirm(self.plan()), STUB_CARGO="test")
        self.assertEqual(end["result"], "stopped")
        self.untouched()

    def github_says(self, **changes):
        """A stand-in for GitHub's list of test runs, answering for main as it is now."""
        head = self.git("ls-remote", "origin", "refs/heads/main").split()[0]
        run = dict({"head_sha": head, "status": "completed", "conclusion": "success", "event": "workflow_dispatch"}, **changes)
        runs = self.site / "api" / "actions" / "workflows" / "tests.yml"
        runs.mkdir(parents=True, exist_ok=True)
        (runs / "runs").write_text(json.dumps({"workflow_runs": [run]}))
        return f"{self.live}/api"

    def test_tests_that_passed_on_github_are_not_run_again(self):
        # "cargo test" would fail here, so finishing shows it never ran.
        api = self.github_says()
        end, events, done = self.admin("run", self.confirm(self.plan()), STUB_CARGO="test", BANADA_CHECKS_API=api)
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        self.assertNotIn("cargo test", done.stdout)
        self.assertNotIn("cargo clippy", done.stdout)

    def test_tests_run_here_unless_github_passed_this_commit(self):
        for changes in ({"conclusion": "failure"}, {"status": "in_progress", "conclusion": None}, {"head_sha": "0" * 40}, {"event": "pull_request"}):
            api = self.github_says(**changes)
            end, _, _ = self.admin("run", self.confirm(self.plan()), STUB_CARGO="test", BANADA_CHECKS_API=api)
            self.assertEqual(end["result"], "stopped", changes)
            self.untouched()

    def test_rejected_push_puts_the_files_back(self):
        run = self.confirm(self.plan())
        self.tool(self.origin / "hooks" / "pre-receive", "#!/bin/sh\nexit 1\n")
        end, _, done = self.admin("run", run)
        self.assertEqual(end["result"], "stopped", done.stdout)
        self.untouched()

    def test_cut_off_then_undone(self):
        run = self.confirm(self.plan())
        self.cut_off(run)
        self.assertIn("0.31.0", (self.work / "Cargo.toml").read_text())
        end, _, done = self.admin("undo", run)
        self.assertEqual(end["result"], "done", done.stdout)
        self.untouched()

    def test_undo_leaves_other_peoples_edits(self):
        run = self.confirm(self.plan())
        self.cut_off(run)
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
        edit = str(self.work / "CHANGELOG.md")
        for cargo in ("", "clippy"):
            end, _, done = self.admin("run", self.confirm(self.plan()), STUB_APPEND=edit, STUB_CARGO=cargo)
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

    def public_version(self):
        return json.loads((self.site / "app" / "latest.json").read_text(encoding="utf-8-sig"))["version"]

    def test_unless_told_otherwise_only_the_owner_gets_it(self):
        plan = self.plan()
        # An Admin from before this names nobody.
        end, events, done = self.admin("run", self.confirm(plan, audience=None))
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        self.assertEqual(self.public_version(), "0.30.0")
        self.assertTrue((self.site.parent / "private" / "app" / "latest.json").exists())
        steps = [e["id"] for e in events if e["event"] == "step"]
        self.assertNotIn("github", steps)
        self.assertNotIn("discord", steps)

    @unittest.skipIf(WINDOWS, "the stand-in for banada-admin.exe is a script")
    def test_a_private_release_is_given_to_everyone(self):
        self.admin("run", self.confirm(self.plan(), audience="me"))
        (self.work / "target" / "release").mkdir(parents=True, exist_ok=True)
        self.tool(self.work / "target" / "release" / "banada-admin.exe", f"#!{sys.executable}\n{STUB_ADMIN}")
        plan = self.plan()
        self.assertEqual((plan["private_version"], plan["new_commits"]), ("0.31.0", 0))
        self.assertIn("A new thing", plan["private_notes"])
        end, events, done = self.admin("run", self.confirm(plan, audience="promote"))
        self.assertEqual(end["result"], "done", done.stdout + done.stderr)
        self.assertEqual(self.public_version(), "0.31.0")
        self.assertIn("discord", [e["id"] for e in events if e["event"] == "step"])

    def test_the_next_release_tells_friends_about_the_private_ones_too(self):
        self.admin("run", self.confirm(self.plan(), audience="me"))
        self.commit_elsewhere("More")
        changelog = (self.work / "CHANGELOG.md")
        self.git("pull", "-q", "origin", "main")
        changelog.write_text(changelog.read_text(encoding="utf-8").replace("## [Unreleased]\n", "## [Unreleased]\n\n### Fixed\n- Another fix.\n", 1), encoding="utf-8", newline="")
        self.git("commit", "-qam", "Note it")
        self.git("push", "-q", "origin", "main")
        plan = self.plan()
        self.assertEqual(plan["live_version"], "0.31.0")
        self.assertIn("Another fix", plan["notes"])
        self.assertIn("A new thing", plan["notes"])

    def test_the_shortcut_still_releases(self):
        done = self.script("-Unattended", "-Audience", "everyone")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("v0.31.0", self.git("ls-remote", "--tags", "origin"))

    @unittest.skipUnless(os.environ.get("BANADA_ADMIN_E2E"), "set BANADA_ADMIN_E2E=1 (builds Banada Admin)")
    def test_banada_admin_drives_the_script(self):
        home = Path.home()
        env = dict(self.env, BANADA_RELEASE_REPO=str(self.work), BANADA_RELEASE_SITE=str(self.site),
                   BANADA_RELEASE_LIVE=self.live, BANADA_RELEASE_IN_JOB="1", CARGO_HOME=os.environ.get("CARGO_HOME", str(home / ".cargo")),
                   RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(home / ".rustup")))
        # The real cargo, not the stand-in; what Admin starts still finds the stand-in.
        done = subprocess.run([shutil.which("cargo"), "test", "-p", "banada-admin-gui", "drives_the_real_script",
                               "--", "--ignored", "--nocapture"], cwd=REPO, env=env, timeout=1800)
        self.assertEqual(done.returncode, 0)
        self.assertIn("v0.31.0", self.git("ls-remote", "--tags", "origin"))

    def test_scratch_refuses_the_live_site(self):
        done = subprocess.run(self.command("-Site", self.site, "-Scratch"), env=self.env, capture_output=True,
                              stdin=subprocess.DEVNULL, timeout=120)
        self.assertNotEqual(done.returncode, 0)
        self.untouched()


if __name__ == "__main__":
    if not PWSH:
        raise SystemExit("test_release: no pwsh (install PowerShell 7 or set PWSH)")
    unittest.main()
