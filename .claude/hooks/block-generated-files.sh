#!/usr/bin/env bash
# PreToolUse hook (Edit|Write): refuses hand edits to the two generated files.
# The next build overwrites them, so an edit there is lost. Exit 2 blocks the
# call and shows stderr to Claude.

file="$(jq -r '.tool_input.file_path // empty')"
[ -n "$file" ] || exit 0

root="$(realpath -m "$(dirname "$0")/../..")"
case "$(realpath -m "$file")" in
    "$root/dist/eax-restore-linux.sh")
        echo "dist/eax-restore-linux.sh is generated. Edit the matching src/*.sh file, then run ./build.sh." >&2 ;;
    "$root/game-database.json")
        echo "game-database.json is generated. Edit the game's <id>.json under data/games/, then run tools/format-game-database.sh and tools/build-game-database.sh." >&2 ;;
    *) exit 0 ;;
esac
exit 2
