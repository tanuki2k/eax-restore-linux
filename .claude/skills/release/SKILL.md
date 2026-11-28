---
name: release
description: Cut a stable vX.Y or vX.Y.Z release of eax-restore-linux, from version bump to checking the published release.
disable-model-invocation: true
---

# Stable release

Read `.claude/context/release.md` first. It is the source of truth; this is the
order of work and where to stop. Arguments: the version, if given.

Before any commit, check `git diff --cached --stat` and commit with
`git commit -- <paths>`: the user's own `data/` work may be in the index.
`dev` is also a tag name, so push it as
`git push origin refs/heads/dev:refs/heads/dev`.

1. **Confirm the version** and what goes in it. `main` takes fixes, plus code a
   database game needs to work; no other new features.
2. **Bump `SCRIPT_VERSION`** in `src/globals.sh` on `dev`.
3. **Write `.github/release-notes/vX.Y[.Z].md`**, "What's new in X.Y[.Z]", in
   player terms. Script features and fixes only, never games or game data.
   Load `player-text`, run `humanizer:humanizer`, then the `copy-editor` agent.
4. **Stop.** Show the exact notes text and wait for approval of that wording.
5. **Get it onto `main`.** `main` may be laid out differently from `dev`, so
   work in a separate worktree (`git worktree add <scratchpad>/main main`)
   and leave the user's checkout alone.
6. **Check on `main`:** `./build.sh`, `bash -n dist/eax-restore-linux.sh`,
   `shellcheck --severity=error dist/eax-restore-linux.sh`, the tests
   (`tests/run.sh`, or `bats tests/unit tests/integration` if `main` has no
   runner). Then preview with `tools/release-notes.sh vX.Y[.Z] HEAD`.
7. **Stop.** Show the commits going to `main`, the preview and the tag name.
   Pushing the tag publishes the release, so wait for an explicit go-ahead.
8. **Push `main`, then the `vX.Y[.Z]` tag** on that `main` commit.
9. **Verify:** watch the Release workflow with `gh run watch`, then check
   `gh release view vX.Y[.Z]` lists the script, `.sha256` and `.desktop`.
