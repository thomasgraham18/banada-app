# How to test Banada yourself

Run these in PowerShell, in `C:\Repos\banada-app` after `git pull`. Keep the build folder you
already use: `$env:CARGO_TARGET_DIR="C:\Users\thomas\AppData\Local\banada-build-cache"`.

## Does the code still work?
```
cargo test --workspace -j 2
cargo clippy --workspace --all-targets -j 2
```
The first finishes with `test result: ok` for each part; anything that says `FAILED` is broken.
The second should end with no warnings. GitHub runs both on Windows for every change to main
(repository > Actions > Tests).

## Does the economy still add up?
```
.\scripts\economy.ps1
```
Made-up friends play a year and a report opens. It takes a few minutes. After changing a price,
`.\scripts\economy.ps1 -Compare` also shows what moved.

## Does the release script still work?
```
$env:PWSH="powershell"; python scripts/test_release.py
```
Needs Python. It uses a scratch folder and stand-ins: nothing is built, signed or published.

## What would a new friend see?
Banada Admin > Today > Only me > **Open a pretend friend…**. The installed Banada opens as their
very first start, on a pretend site on your PC. Nothing reaches Discord or your real lists. It is
one friend at a time and starts from zero each time.

## Do the screens look right?
- Words overlapping or cut off, on the pages that have the many-sizes test: part of `cargo test`.
- Pictures to look through: `python3 scripts/ui_sizes.py --quick` makes `target/ui-test/sizes/index.html`.
  **Linux only for now**, so it doesn't run on your PC, and it hasn't been run from start to finish.
  It covers Waffles' page and Game Night.

## Not on your PC
`scripts/test_installers.ps1` and `scripts/test_install_server.ps1` install things for real and
run only on GitHub's throwaway machines.
