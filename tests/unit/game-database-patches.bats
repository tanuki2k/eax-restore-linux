#!/usr/bin/env bats
# Patches: a list per game, with a store's own list replacing it.

load ../helpers

setup() {
    load_script_functions
    load_src game-database
    GAME_DATABASE_FILE="$BATS_TEST_TMPDIR/game-database.json"
    jq '(.games[] | select(.stores.steam.id == 424242)) |=
            (.patches = [
                {"title": "Alpha Fix", "description": "Fixes the menus.", "url": "https://example.org/alpha"},
                {"title": "Beta Mod", "url": "https://example.org/beta"}])
        | .games += [{"id": "retail-only", "name": "Retail Only", "stores": {}, "non_store": {"compatibility": "verified"},
            "patches": [{"title": "Retail Fix", "url": "https://example.org/retail"}]}]' \
        "$REPO_ROOT/tests/fixtures/game-database.json" > "$GAME_DATABASE_FILE"
}

# Colours and the terminal-link escapes (OSC 8) removed.
plain() { sed -e 's/\x1b\[[0-9;]*m//g' -e 's/\x1b]8;;[^\x07]*\x07//g' <<< "$1"; }

@test "game_patch_records gives title, description, address, version and who made each patch" {
    run game_patch_records 424242 steam
    [ "${#lines[@]}" -eq 2 ]
    [ "${lines[0]}" == "Alpha Fix"$'\x1f'"Fixes the menus."$'\x1f'"https://example.org/alpha"$'\x1f'$'\x1f' ]
    [ "${lines[1]}" == "Beta Mod"$'\x1f'$'\x1f'"https://example.org/beta"$'\x1f'$'\x1f' ]
}

@test "a store's own patches replace the game's for that store" {
    jq '(.games[] | select(.stores.steam.id == 424242) | .stores.steam.patch_list) =
            [{"title": "Steam Only", "url": "https://example.org/steam"}]' \
        "$GAME_DATABASE_FILE" > "$BATS_TEST_TMPDIR/own.json"
    GAME_DATABASE_FILE="$BATS_TEST_TMPDIR/own.json"
    run game_patch_records 424242 steam
    [ "${#lines[@]}" -eq 1 ]
    [ "$output" == "Steam Only"$'\x1f'$'\x1f'"https://example.org/steam"$'\x1f'$'\x1f' ]
}

@test "a non-store copy takes the game's patches" {
    run game_patch_records retail-only non_store
    [ "$output" == "Retail Fix"$'\x1f'$'\x1f'"https://example.org/retail"$'\x1f'$'\x1f' ]
}

@test "the profile lists each patch as a link with what it does under it" {
    out="$(plain "$(print_game_profile_stores "" steam:424242)")"
    grep -qx "  Patches:" <<< "$out"
    grep -qx "  Alpha Fix" <<< "$out"
    grep -qx "    https://example.org/alpha" <<< "$out"
    grep -qx "  Fixes the menus." <<< "$out"
    grep -qx "  Beta Mod" <<< "$out"
    grep -qx "    https://example.org/beta" <<< "$out"
}

@test "a game with no patches prints no patches section" {
    jq 'del(.games[] | select(.stores.steam.id == 424242) | .patches)' \
        "$GAME_DATABASE_FILE" > "$BATS_TEST_TMPDIR/none.json"
    GAME_DATABASE_FILE="$BATS_TEST_TMPDIR/none.json"
    out="$(plain "$(print_game_profile_stores "" steam:424242)")"
    ! grep -q "Patches" <<< "$out"
}

@test "a store's empty patch list hides the game's list for that store" {
    jq '(.games[] | select(.stores.steam.id == 424242) | .stores.steam.patch_list) = []' \
        "$GAME_DATABASE_FILE" > "$BATS_TEST_TMPDIR/none.json"
    GAME_DATABASE_FILE="$BATS_TEST_TMPDIR/none.json"
    run game_patch_records 424242 steam
    [ -z "$output" ]
}

@test "official patches come first, marked with their version" {
    jq '(.games[] | select(.id == "retail-only") | .patches) +=
            [{"title": "Patch 1.1", "version": "1.1.1.0", "official": true, "url": "https://example.org/official"}]' \
        "$GAME_DATABASE_FILE" > "$BATS_TEST_TMPDIR/off.json"
    GAME_DATABASE_FILE="$BATS_TEST_TMPDIR/off.json"
    run game_patch_records retail-only non_store
    [ "${lines[0]}" == "Patch 1.1"$'\x1f'$'\x1f'"https://example.org/official"$'\x1f'"1.1.1.0"$'\x1f'"official" ]
    out="$(plain "$(print_game_profile_stores "" non_store:retail-only)")"
    grep -qx "  Patches:" <<< "$out"
    grep -qx "  Patch 1.1 (official, version 1.1.1.0)" <<< "$out"
    grep -qx "    https://example.org/official" <<< "$out"
}

@test "a launcher game with no store ID is a non-store copy when the game has that block, else the store's" {
    jq '.games += [{"id":"both","name":"Both","exe":"b.exe","stores":{"steam":{"id":77,"compatibility":"verified"}},"non_store":{"compatibility":"verified"}}]' \
        "$GAME_DATABASE_FILE" > "$BATS_TEST_TMPDIR/both.json"
    run jq -r "$_SCAN_KEY_JQ"'.games[] | select(.id == "both" or .stores.steam.id == 424242) | key | join(",")' "$BATS_TEST_TMPDIR/both.json"
    [[ "${lines[0]}" == steam,424242,* ]]
    [[ "${lines[1]}" == non_store,both,* ]]
}

@test "a copy inside a Steam library is Steam's even when the game has a non-store block" {
    jq '.games += [{"id":"both","name":"Both","exe":"b.exe","marker_files":["b.pak"],"stores":{"steam":{"id":77,"compatibility":"verified"}},"non_store":{"compatibility":"verified"}}]' \
        "$GAME_DATABASE_FILE" > "$BATS_TEST_TMPDIR/both.json"
    GAME_DATABASE_FILE="$BATS_TEST_TMPDIR/both.json"
    local -A steam_alt=() exe_games=()
    local -a marker_games=() matched=()
    _scan_load_matches
    mkdir -p "$BATS_TEST_TMPDIR/steamapps/common/Both" "$BATS_TEST_TMPDIR/Games/Both"
    touch "$BATS_TEST_TMPDIR/steamapps/common/Both/b.pak" "$BATS_TEST_TMPDIR/Games/Both/b.pak"
    _scan_match_game "$BATS_TEST_TMPDIR/steamapps/common/Both" b.exe ""
    [ "${matched[0]}" == "steam"$'\x1f'"77" ]
    _scan_match_game "$BATS_TEST_TMPDIR/Games/Both" b.exe ""
    [ "${matched[0]}" == "non_store"$'\x1f'"both" ]
}
