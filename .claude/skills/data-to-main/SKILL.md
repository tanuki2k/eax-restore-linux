---
name: data-to-main
description: Move game database changes from dev to main so players get them without a release.
disable-model-invocation: true
---

# Game data to main

Players' scripts read `game-database.json` from `main`, so **pushing `main`
ships the data**. Arguments: the games or `dev` commits to move; ask if none.

1. **Compare layouts and schema** before touching anything:
   `git ls-tree -r --name-only main data` against `refs/heads/dev`, and
   `git diff main refs/heads/dev -- data/schema.json tools/`. If the folders or
   fields these games use differ, **stop** and tell the user. Don't invent a
   conversion or port the schema without being asked.
2. **Work in a separate worktree:** `git worktree add <scratchpad>/main main`.
   No stash, and the user's uncommitted `data/` work stays where it is. Check
   it is level with `origin/main` after `git fetch`.
3. **Bring only the sources.** For each commit, in the worktree:
   `git diff <c>^ <c> -- data/games/<paths> | git apply --3way --index`.
   Never copy or cherry-pick `game-database.json`.
4. **Rebuild there:** `tools/format-game-database.sh`, then
   `tools/build-game-database.sh`.
5. **Check:** both tools with `--check`, `./build.sh`, and
   `bats tests/unit tests/integration`.
6. **Commit** only the game files and `game-database.json`. Add a
   `(cherry picked from commit <sha>)` line for each source commit.
7. **Stop.** Show `git show --stat HEAD` and which games change, then wait for a
   go-ahead before `git push origin main`.
8. Remove the worktree with `git worktree remove`.

No release or release notes for game data.
