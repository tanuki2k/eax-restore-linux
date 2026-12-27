# Releases and branches

Moved out of CLAUDE.md so it isn't loaded into every session; CLAUDE.md says when to read it.

End users get the script from a **GitHub Release asset**, not the repo directly —
`README.md`'s `curl` command and `eax-restore-linux.desktop`'s launcher both fetch
`.../releases/latest/download/eax-restore-linux.sh`. Cutting the **stable** release:
bump `SCRIPT_VERSION` in `src/globals.sh` (on `dev`), get it onto `main` (the stable,
LTS-style branch: it takes fixes and game data that went through `dev` first, never
new features), and push a `vX.Y` tag (or `vX.Y.Z` for a patch, e.g. `v0.29.1`) on the
`main` commit. In the same release commit, add `.github/release-notes/vX.Y[.Z].md`: a
short "What's new in X.Y.Z" in player terms (new features and fixes; never game data,
which reaches players through game-database.json on main, not a release; see the 0.29.x
ones), run through humanizer and copy-editor, and shown to the user before pushing.
`tools/release-notes.sh` builds the notes from it, then GitHub's PR list, or the
commits since the last `v*` tag when there are no PRs (cherry-picks never show up as
PRs), then the changelog link. `.github/workflows/release.yml` then runs the test suite, refuses a tag
that isn't on `main` or doesn't match `SCRIPT_VERSION`, builds (a stable build: no
`-dev`, `DATA_BRANCH="main"`), writes `eax-restore-linux.sh.sha256` (bare file name, so
`sha256sum -c` works as in README's "Verifying the download") and creates the release
with the script, the checksum and `eax-restore-linux.desktop` attached, marked Latest
so the `releases/latest/download/` URLs resolve to it. `main`
also carries a small `eax-restore-linux.sh` stub that fetches the latest release, for
launchers and `curl` lines saved from 0.28.x that point at the raw `main` file; keep it
out of `dev` (`dist/` is where the real script is built). `SCRIPT_DATE` is **not**
bumped by hand: `build.sh` derives it from the HEAD commit date (`git show -s
--format=%cs`) at build time — a plain `vX.Y[.Z]` checkout gets that tag's commit date.
The `SCRIPT_DATE="..."` literal in `src/globals.sh` is only the fallback for a build
with no git available (e.g. a source tarball); refresh it opportunistically so
those stay roughly current. Game data reaches `main` by cherry-picking the
`data/games/**` source files and re-running `tools/build-game-database.sh`, not the
generated `game-database.json`.

The rolling **`dev` prerelease** comes from `.github/workflows/dev-release.yml`. A push
to `dev` runs its checks and publishes nothing. A `workflow_dispatch` on `dev` publishes
if `dev` has moved past the `nightly` tag or the AppImage's `.build` number (or its
`force` input is ticked). `.github/workflows/nightly.yml`, which has to live on `main`
because schedules only run from the default branch, dispatches it at 14:00 UTC
(midnight AEST). When publishing, `build.sh` itself
stamps the version `<base>-dev` (base from `src/globals.sh`, triggered by
`GITHUB_REF_NAME=dev`) and puts the commit date + short SHA in the date field, then
the workflow updates the single `nightly`-tagged release (named so it can't be confused with the `dev` branch) in place
with `dist/eax-restore-linux.sh` and its `.sha256` attached, but only after `bash -n`,
`shellcheck --severity=error`, the bats suites and
`jq empty game-database.json` pass. A push to `dev` runs no other test workflow:
`test.yml` and `core.yml` skip it, so its `rust-checks` job runs the format, Clippy and Rust tests. It's marked `--prerelease` so
`releases/latest` keeps resolving to the stable `vX.Y`, and the workflow fails if that
ever stops holding. The `dev` prerelease never carries the `.desktop` launcher (the
launcher hardcodes `releases/latest`). Its `dev-gui` job (on `ubuntu-22.04`, for the older glibc) checks
the native GUI (`gui-native/`) and the shared backend (`gui-backend/`) and builds it; `publish-gui`, which
also waits for the script to be published, then adds `eax-restore-linux-gui-x86_64.AppImage`
(built by `gui-native/packaging/build-appimage.sh`), the plain `eax-restore-linux-gui-x86_64` program (the release binary
itself), their `.sha256` files and the `.build` file
(the commit count the app's update banner compares).

**Compatibility ratings and the old fields (from 0.30).** Game files rate
compatibility (`compatibility`, per store if overridden) instead of the
`tested/`/`untested/` folders, `eax.status` and `eax.fix_in_place`, and settings say
`verified` instead of `tested`. Released scripts up to 0.29.x read only the old
fields, so the build still writes them (`legacy_fields` in `tools/game-database.jq`):
`tested: false` for a game with no rated store, `eax.status`/`eax.fix_in_place`
worked out from the rating, `built_in` and the rollback fields, and settings'
`tested` / `install.alsoft_tested`. 0.30's script and the Rust engine read only the new
fields, upgrading an older database themselves. Drop `legacy_fields` once no
supported release older than 0.30 is left in use (a release or two after 0.30).
0.30's release notes should say games now show a compatibility rating and settings
are tagged "(verified)"/"(unverified)" (a feature, not game data).

**A stable GUI release** (none yet; the first is 1.0.0). Bump the version in `gui-native/Cargo.toml` (and run `cargo build` there so
`Cargo.lock` follows), add
`.github/release-notes/gui-v<version>.md` (player terms, through humanizer and copy-editor, shown to the user before pushing),
and tag `gui-v<version>`. The app bundles that file at build time for its welcome dialog, so the notes must be in the commit
that is built. A nightly has `EAX_GUI_BUILD` and so no notes.
The app's update check and self-update follow the build's channel: a nightly (`EAX_GUI_BUILD` set) follows the `nightly` release's `.build` file; a stable build must be built with `EAX_GUI_CHANNEL=stable` to follow the newest non-prerelease `gui-v*` release. Both replace the running file (the AppImage, or the plain `eax-restore-linux-gui-x86_64` program when `APPIMAGE` isn't set) with the release file of the same name after checking it against the `.sha256` beside it, so a stable release must attach both files and both checksums under those names. No workflow builds a stable GUI release yet.
