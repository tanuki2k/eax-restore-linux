#!/usr/bin/env bash
# Builds the single game-database.json the script downloads from the per-game
# files in data/games/. data/drafts/ is never built. Never hand-edit game-database.json — edit the game's <id>.json and
# re-run this.
#
# Each game gets an "id" (its file name without .json); the "$schema" editor
# hint is dropped. Also checks what data/schema.json can't express: every file
# a fix changes must be defined in that game's game_config.files, and only
# key_value files take true/false (the script writes them as flags), and the
# changes are nested the way the file's format reads them; a playable or
# unsupported game says what's wrong; no file uses a field the compatibility
# field replaced.
#
# Usage: tools/build-game-database.sh           # write game-database.json
#        tools/build-game-database.sh --check   # exit 1 if the committed file is out of date
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

check=0
[ "${1:-}" == "--check" ] && check=1

shopt -s nullglob
game_files=(data/games/*.json)
all_files=("${game_files[@]}" data/drafts/*.json)

# The tested/ and untested/ folders were replaced by the compatibility field.
# A file still in one (an older branch, or a profile sent by an older editor)
# would otherwise be left out of the database without a word.
old_layout=(data/games/tested/*.json data/games/untested/*.json)
if [ ${#old_layout[@]} -gt 0 ]; then
    echo "These games are in data/games/tested or data/games/untested, which aren't used any more:" >&2
    printf '  %s\n' "${old_layout[@]}" >&2
    echo "Move each to data/games/. One from tested/ gets \"compatibility\": \"verified\"; one from untested/ gets none (unknown)." >&2
    exit 1
fi

# A game lives in exactly one folder; its file name is its id.
dupes="$(for f in "${all_files[@]}"; do basename "$f"; done | sort | uniq -d)"
if [ -n "$dupes" ]; then
    echo "These games are in both data/games and data/drafts — keep one copy:" >&2
    printf '  %s\n' $dupes >&2
    exit 1
fi

# Plain loops, not a $(for ...): errexit doesn't reach into a command
# substitution, so a file jq can't parse would otherwise be skipped silently
# and the build would still succeed without that game.
errors=""
for f in "${all_files[@]}"; do
    file_errors="$(jq -r --arg f "$f" '
        ((.game_config.files // {}) as $files
        | ($files | keys) as $defined
        | (.game_config.audio_settings // []) + (.game_config.optional_settings // [])
        | .[] | .title as $title | (.changes // {}) | to_entries[]
        | .key as $file | .value as $v
        | if ($defined | index($file) | not)
          then "\($f): \"\($title)\" changes \($file), which isn'\''t defined in game_config.files"
          elif ([$v | .. | booleans] | length) > 0 and ($files[$file].format != "key_value")
          then "\($f): \"\($title)\" uses true or false for \($file), which is \($files[$file].format), not key_value — write the value as text"
          elif ($files[$file].format | IN("ini_braces", "xml_attributes", "struct_keys", "registry")) and ([$v[] | select(type != "object")] | length) > 0
          then "\($f): \"\($title)\" changes \($file) without a section: \($files[$file].format) needs file, section, key, value"
          elif ($files[$file].format | IN("ini", "ini_braces", "xml_attributes", "struct_keys", "registry") | not) and ([$v[] | select(type == "object")] | length) > 0
          then "\($f): \"\($title)\" changes \($file) with a section: \($files[$file].format) takes file, key, value"
          else empty end),
        (if .eax.status != null or .eax.fix_in_place != null then "\($f): eax.status and eax.fix_in_place are replaced by compatibility, eax.built_in and the stores'\'' rollback fields" else empty end),
        (if .install.alsoft_tested != null then "\($f): install.alsoft_tested is now install.alsoft_verified" else empty end),
        (if .tested != null then "\($f): tested is replaced by compatibility" else empty end),
        ([(.game_config.audio_settings // []) + (.game_config.optional_settings // []) | .[] | select(has("tested")) | .title]
            | if length > 0 then "\($f): settings use tested, which is now verified: \(join(", "))" else empty end),
        (if $f | startswith("data/drafts/") then empty
         elif (.stores // {}) == {} then "\($f): no stores, so it needs stores.non_store (with exe and marker_files) or a steam or gog block"
         elif (.stores.non_store != null) and (.exe // "") == "" then "\($f): non_store needs exe, to find the game by"
         elif (.stores.non_store != null) and .stores.steam == null and .stores.gog == null and (.marker_files // []) == []
         then "\($f): no steam or gog block, so non_store needs marker_files"
         else empty end),
        (. as $g | (.stores // {}) | to_entries[]
            | (.value.compatibility // $g.compatibility) as $c
            | select(($c == "playable" or $c == "unsupported") and ((.value.problem // $g.eax.problem // "") == ""))
            | "\($f): \(.key) is \($c), so it needs eax.problem (or the store'\''s own problem) saying what'\''s wrong")
        ' "$f")" \
        || { echo "$f: not valid JSON, or not shaped like a game file" >&2; exit 1; }
    [ -n "$file_errors" ] && errors+="${errors:+$'\n'}$file_errors"
done
if [ -n "$errors" ]; then
    printf '%s\n' "$errors" >&2
    exit 1
fi

entries=""
for f in "${game_files[@]}"; do
    entry="$(jq -c -L tools --arg id "$(basename "$f" .json)" \
        'include "game-database"; built_entry($id)' "$f")" \
        || { echo "$f: couldn't be built" >&2; exit 1; }
    entries+="$entry"$'\n'
done
# The script and app never download the schema, so the names they show for a
# sound system travel in the database.
labels='{}'
[ ! -f data/schema.json ] || labels="$(jq -c '.properties.eax.properties.sound_system // {}
    | . as $s | [(.enum // [])[] | {key: ., value: {name: ($s["x-labels"][.] // .),
        short: ($s["x-short"][.] // $s["x-labels"][.] // .)}}]
    | if . == [] then {} else {labels: {sound_system: from_entries}} end' data/schema.json)"
built="$(printf '%s' "$entries" | jq -s --argjson labels "$labels" '{
    schema_version: 3,
    _readme: "Generated from data/games/*.json by tools/build-game-database.sh; do not edit by hand. Each store carries its worked-out compatibility (verified, playable, unsupported or unknown). tested, eax.status, eax.fix_in_place and the settings'"'"' tested are kept for older scripts. Field reference: data/schema.json and docs/database/game-file-reference.md."
} + $labels + {
    games: sort_by(.name | ascii_downcase)
}')"

if [ "$check" -eq 1 ]; then
    if [ "$built" != "$(cat game-database.json)" ]; then
        echo "game-database.json is out of date — run tools/build-game-database.sh and commit the result." >&2
        exit 1
    fi
else
    printf '%s\n' "$built" > game-database.json
fi
