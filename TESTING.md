# How to test Banada yourself

**The easy way:** Banada Admin > Release > **Testing**. Press **Run all**, or one check's **Run**. It tests the
copy of the code Admin was started from; **Get the newest code** pulls first. The screen pictures and
the release script check need Python 3.

The same by hand: run these in PowerShell, in `C:\Repos\banada-app` after `git pull`. Keep the build folder you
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
Banada Admin > Today > **Play as a new friend** (or Friends > Who gets in > **Open a pretend friend…**). The installed Banada opens as their
very first start, on a pretend site on your PC. Nothing reaches Discord or your real lists. It is
one friend at a time and starts from zero each time.

## Do the screens look right?
- Words overlapping or cut off, on the pages that have the many-sizes test: part of `cargo test`.
- Pictures to look through: `python scripts/ui_sizes.py --quick` makes `target\ui-test\sizes\index.html`
  (leave `--quick` out for every size). A Banada window opens and resizes itself; a size your screen
  can't hold is left out and named on the page. It was made on Linux and hasn't run on Windows yet.

## Not on your PC
`scripts/test_installers.ps1` and `scripts/test_install_server.ps1` install things for real and
run only on GitHub's throwaway machines.
