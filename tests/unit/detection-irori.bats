#!/usr/bin/env bats
# Irori as a launcher of its own: where it keeps its config (a relocated
# IRORI_HOME, native and Flatpak), the three installed-games record files it
# reads, the prefix it launches a game with, and the Wine build it runs the
# game on.

load ../helpers

setup() {
    load_script_functions
    load_src detection game-database
    use_temp_home
    log_cmd() { :; }
    # Irori's relocation root is read from the environment, so a developer's
    # own IRORI_HOME must not leak into these tests.
    unset IRORI_HOME
    ROOT="$HOME/.config/irori"
    FLATPAK="$HOME/.var/app/app.irori.Irori/config/irori"
}

# Usage: irori_root <dir> — an empty Irori config folder with its store dirs.
irori_root() { mkdir -p "$1/stores/gog" "$1/stores/legendary" "$1/stores/sideload" "$1/games/gog"; }

# Usage: irori_game [install dir] [app name] — a GOG game in Irori: its library
# record, its own settings file (named the way Irori names them, after the app
# name) and an exe. Prints the install dir; its settings file is
# $ROOT/games/gog/<app name>.json.
irori_game() {
    local dir="${1:-$HOME/Games/Test Game}" id="${2:-1207658995}"
    irori_root "$ROOT"
    mkdir -p "$dir"
    : > "$dir/game.exe"
    jq -n --arg id "$id" --arg p "$dir" '{installed: [{appName: $id, install_path: $p, platform: "windows"}]}' \
        > "$ROOT/stores/gog/installed.json"
    printf '%s' "$dir"
}

# ---- where Irori keeps its config -------------------------------------------

@test "irori_roots: native and Flatpak config folders, each labelled" {
    irori_root "$ROOT"; irori_root "$FLATPAK"
    run irori_roots
    [ "$output" == "$(printf 'native\t%s\nflatpak\t%s' "$ROOT" "$FLATPAK")" ]
}

@test "irori_roots: nothing when Irori isn't installed, and follows XDG_CONFIG_HOME" {
    [ -z "$(irori_roots)" ]
    irori_root "$BATS_TEST_TMPDIR/cfg/irori"
    XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/cfg" run irori_roots
    [ "$output" == "$(printf 'native\t%s' "$BATS_TEST_TMPDIR/cfg/irori")" ]
}

@test "irori_roots: a relocated IRORI_HOME's config comes first" {
    irori_root "$BATS_TEST_TMPDIR/relocated/config"
    irori_root "$ROOT"; irori_root "$FLATPAK"
    IRORI_HOME="$BATS_TEST_TMPDIR/relocated" run irori_roots
    [ "$output" == "$(printf 'relocated\t%s\nnative\t%s\nflatpak\t%s' \
        "$BATS_TEST_TMPDIR/relocated/config" "$ROOT" "$FLATPAK")" ]
    # A relative IRORI_HOME is ignored, as is one whose config folder isn't
    # there, so only the default folders are left.
    IRORI_HOME="relative/path" run irori_roots
    [ "$output" == "$(printf 'native\t%s\nflatpak\t%s' "$ROOT" "$FLATPAK")" ]
    IRORI_HOME="$BATS_TEST_TMPDIR/empty" run irori_roots
    [ "$output" == "$(printf 'native\t%s\nflatpak\t%s' "$ROOT" "$FLATPAK")" ]
}

@test "irori_cache_roots: native and Flatpak cache folders, each labelled" {
    mkdir -p "$HOME/.cache/irori" "$HOME/.var/app/app.irori.Irori/cache/irori"
    run irori_cache_roots
    [ "$output" == "$(printf 'native\t%s\nflatpak\t%s' \
        "$HOME/.cache/irori" "$HOME/.var/app/app.irori.Irori/cache/irori")" ]
}

@test "irori_cache_roots: XDG_CACHE_HOME moves the native folder" {
    [ -z "$(irori_cache_roots)" ]
    mkdir -p "$BATS_TEST_TMPDIR/cache/irori"
    XDG_CACHE_HOME="$BATS_TEST_TMPDIR/cache" run irori_cache_roots
    [ "$output" == "$(printf 'native\t%s' "$BATS_TEST_TMPDIR/cache/irori")" ]
}

@test "irori_cache_roots: a relocated IRORI_HOME's cache comes first" {
    mkdir -p "$BATS_TEST_TMPDIR/relocated/cache" "$HOME/.cache/irori"
    IRORI_HOME="$BATS_TEST_TMPDIR/relocated" run irori_cache_roots
    [ "$output" == "$(printf 'relocated\t%s\nnative\t%s' \
        "$BATS_TEST_TMPDIR/relocated/cache" "$HOME/.cache/irori")" ]
    # A relative IRORI_HOME is ignored, as is one whose cache folder isn't
    # there, so only the native folder is left.
    IRORI_HOME="relative/path" run irori_cache_roots
    [ "$output" == "$(printf 'native\t%s' "$HOME/.cache/irori")" ]
    IRORI_HOME="$BATS_TEST_TMPDIR/empty" run irori_cache_roots
    [ "$output" == "$(printf 'native\t%s' "$HOME/.cache/irori")" ]
}

@test "irori_gog_library_title: the title the catalogue cache holds for an app name" {
    mkdir -p "$HOME/.cache/irori/stores/gog"
    jq -n '[{app_name: "123", title: "Fallout Tactics Classic"},
            {app_name: "456", title: ""}]' \
        > "$HOME/.cache/irori/stores/gog/library.json"
    [ "$(irori_gog_library_title 123)" == "Fallout Tactics Classic" ]
    # An entry with no title gives nothing, as does an app the cache lacks.
    [ -z "$(irori_gog_library_title 456)" ]
    [ -z "$(irori_gog_library_title 999)" ]
    # No cache folder at all gives nothing, not an error.
    rm -rf "$HOME/.cache/irori"
    [ -z "$(irori_gog_library_title 123)" ]
}

@test "irori_gog_library_title: a cache file that isn't a list gives nothing" {
    mkdir -p "$HOME/.cache/irori/stores/gog"
    # Irori's cache is a JSON array of entries; anything else is skipped, the
    # way the Rust side skips it, rather than have its values searched.
    jq -n '{"123": {app_name: "123", title: "Fallout Tactics Classic"}}' \
        > "$HOME/.cache/irori/stores/gog/library.json"
    [ -z "$(irori_gog_library_title 123)" ]
}

@test "irori_sanitize: the characters Irori replaces, and the ones it keeps" {
    [ "$(irori_sanitize 'a/b\c:d*e?f"g<h>i|j')" == "a_b_c_d_e_f_g_h_i_j" ]
    [ "$(irori_sanitize "Baldur's Gate 2")" == "Baldur's Gate 2" ]
    [ "$(irori_sanitize '...')" == "_" ]
    [ "$(irori_sanitize '   ')" == "_" ]
}

# ---- the installed-games records --------------------------------------------

@test "irori_records: GOG, Epic and sideloaded games, one line each" {
    irori_root "$ROOT"
    jq -n '{installed: [{appName: "111", install_path: "/g/one", is_dlc: false},
                        {appName: "222", install_path: "/g/two", is_dlc: true}]}' > "$ROOT/stores/gog/installed.json"
    jq -n '{epic: {install_path: "/e/one", title: "Epic One", wine_prefix: "/p/epic"},
           "key-fallback": {install_path: "/e/two", title: "Two"}}' > "$ROOT/stores/legendary/installs.json"
    jq -n '{version: 1, apps: [{app_name: "sid", title: "Sid", prefix_name: "SidPrefix", install_folder: "/s/sid"},
                               {app_name: "exe", executable: "/s/exe/game.exe"}]}' > "$ROOT/stores/sideload/library.json"
    run irori_record_files
    [ "$output" == "$(printf 'gog\t%s\nlegendary\t%s\nsideload\t%s' \
        "$ROOT/stores/gog/installed.json" "$ROOT/stores/legendary/installs.json" "$ROOT/stores/sideload/library.json")" ]
    local out
    out="$(irori_records gog "$ROOT/stores/gog/installed.json")"
    [ "${out//$'\x1f'/|}" == "$(printf '%s\n' '/g/one|111||||false' '/g/two|222||||true')" ]
    out="$(irori_records legendary "$ROOT/stores/legendary/installs.json")"
    [ "${out//$'\x1f'/|}" == "$(printf '%s\n' '/e/one|epic|Epic One||/p/epic|false|' '/e/two|key-fallback|Two|||false|')" ]
    out="$(irori_records sideload "$ROOT/stores/sideload/library.json")"
    [ "${out//$'\x1f'/|}" == "$(printf '%s\n' '/s/sid|sid|Sid|SidPrefix||false|' '/s/exe|exe||||false|/s/exe/game.exe')" ]
}

@test "irori_records: an unreadable file gives nothing rather than a broken line" {
    printf 'not json' > "$BATS_TEST_TMPDIR/bad.json"
    run irori_records gog "$BATS_TEST_TMPDIR/bad.json"
    [ "$status" -eq 0 ]
    [ -z "$output" ]
}

@test "irori_record_files: one install's records when given a root" {
    irori_root "$ROOT"; irori_root "$FLATPAK"
    jq -n '{installed: []}' > "$ROOT/stores/gog/installed.json"
    jq -n '{apps: []}' > "$FLATPAK/stores/sideload/library.json"
    run irori_record_files "$FLATPAK"
    [ "$output" == "$(printf 'sideload\t%s' "$FLATPAK/stores/sideload/library.json")" ]
    # Without a root, every install's records, native first.
    run irori_record_files
    [ "$output" == "$(printf 'gog\t%s\nsideload\t%s' \
        "$ROOT/stores/gog/installed.json" "$FLATPAK/stores/sideload/library.json")" ]
}

@test "find_irori_install_path and find_irori_gog_id look the game up by store ID" {
    irori_root "$ROOT"
    jq -n '{installed: [{appName: "111", install_path: "/g/one"}, {appName: "222", install_path: "/g/two"}]}' \
        > "$ROOT/stores/gog/installed.json"
    [ "$(find_irori_install_path 222)" == "/g/two" ]
    [ "$(find_irori_gog_id /g/two/)" == "222" ]
    [ -z "$(find_irori_install_path 999)" ]
    [ -z "$(find_irori_gog_id /g/none)" ]
    # A sideloaded game's record carries the exe it launches as a seventh
    # field; the lookup still reads the line, and the folder comes from the exe.
    jq -n '{apps: [{app_name: "sid1", title: "Sid", executable: "/s/one/game.exe"}]}' \
        > "$ROOT/stores/sideload/library.json"
    [ "$(find_irori_install_path sid1)" == "/s/one" ]
}

@test "find_irori_gog_id: a base game wins over an add-on listed before it in the same folder" {
    # An add-on installed inside its base game's folder must not have its ID
    # returned for the base game's folder, whichever the library lists first.
    irori_root "$ROOT"
    jq -n '{installed: [{appName: "dlc", install_path: "/g/one", is_dlc: true},
                        {appName: "base", install_path: "/g/one", is_dlc: false}]}' \
        > "$ROOT/stores/gog/installed.json"
    [ "$(find_irori_gog_id /g/one)" == "base" ]
    # The other way round, the base is already first.
    jq -n '{installed: [{appName: "base", install_path: "/g/one", is_dlc: false},
                        {appName: "dlc", install_path: "/g/one", is_dlc: true}]}' \
        > "$ROOT/stores/gog/installed.json"
    [ "$(find_irori_gog_id /g/one)" == "base" ]
}

@test "find_irori_gog_record: the record's config root and app name, from whichever Irori holds it" {
    irori_root "$ROOT"; irori_root "$FLATPAK"
    jq -n '{installed: [{appName: "111", install_path: "/g/one"}]}' > "$ROOT/stores/gog/installed.json"
    [ "$(find_irori_gog_record /g/one)" == "$(printf '%s\t%s' "$ROOT" 111)" ]
    [ -z "$(find_irori_gog_record /g/none)" ]
    # Only the Flatpak Irori knows it: the Flatpak root comes back, since the
    # game's settings belong to the install holding its record.
    jq -n '{installed: [{appName: "222", install_path: "/g/two"}]}' > "$FLATPAK/stores/gog/installed.json"
    [ "$(find_irori_gog_record /g/two)" == "$(printf '%s\t%s' "$FLATPAK" 222)" ]
}

# ---- the prefix Irori launches the game with --------------------------------

@test "irori_prefixes_root: defaultWinePrefixDir, else the install folder's Prefixes" {
    irori_root "$ROOT"
    printf '{"defaultInstallPath": "~/Games"}' > "$ROOT/settings.json"
    [ "$(irori_prefixes_root "$ROOT/settings.json")" == "$HOME/Games/Prefixes" ]
    printf '{"defaultInstallPath": "~/Games", "defaultWinePrefixDir": "~/Prefixes/"}' > "$ROOT/settings.json"
    [ "$(irori_prefixes_root "$ROOT/settings.json")" == "$HOME/Prefixes" ]
    [ -z "$(irori_prefixes_root "$BATS_TEST_TMPDIR/missing.json")" ]
}

@test "irori_configs_for_prefix: the game settings naming that prefix, as written, with a slash or a ~" {
    irori_root "$ROOT"; irori_root "$FLATPAK"
    printf '{"winePrefix": "/p/one"}' > "$ROOT/games/gog/One.json"
    printf '{"winePrefix": "/p/one/"}' > "$FLATPAK/games/gog/One.json"
    printf '{"winePrefix": "~/p/two"}' > "$ROOT/games/gog/Two.json"
    printf '{"winePrefix": "/p/one-other"}' > "$ROOT/games/gog/Three.json"
    local out
    out="$(irori_configs_for_prefix /p/one | sort)"
    [ "$out" == "$(printf '%s\n%s' "$FLATPAK/games/gog/One.json" "$ROOT/games/gog/One.json" | sort)" ]
    out="$(irori_configs_for_prefix "$HOME/p/two")"
    [ "$out" == "$ROOT/games/gog/Two.json" ]
}

# detect_irori_prefix_verbose reports progress on stderr and its one data
# line on stdout, so run goes through a wrapper that drops the progress.
irori_detect() { detect_irori_prefix_verbose "$1" 2>/dev/null; }

@test "detect_irori_prefix_verbose: the game's prefix, ID, source, title, root and runner" {
    local dir; dir="$(irori_game)"
    mkdir -p "$dir/prefix"
    printf '{"winePrefix": "%s/prefix"}' "$dir" > "$ROOT/games/gog/1207658995.json"
    run irori_detect "$dir"
    [ "$output" == "$(printf '%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s' \
        "$dir/prefix" "1207658995" "1207658995" "explicit" "Test Game" "$ROOT" "gog")" ]
}

@test "detect_irori_prefix_verbose: a game with no prefix of its own gets the global one" {
    local dir; dir="$(irori_game)"
    printf '{"winePrefix": "%s/Global"}' "$HOME" > "$ROOT/settings.json"
    run irori_detect "$dir"
    IFS=$'\x1f' read -r prefix _gog _id source _title _root _runner <<< "$output"
    [ "$prefix" == "$HOME/Global" ]
    [ "$source" == "global" ]
}

@test "detect_irori_prefix_verbose: GOG's launch records name the prefix Irori really used" {
    local dir; dir="$(irori_game)"
    printf '{"1207658995": {"prefix": "%s/From Context"}}' "$dir" > "$ROOT/stores/gog/wine_contexts.json"
    jq -n '{"/p/setup": {games: {"1207658995": true}}}' > "$ROOT/stores/gog/prefix_setup.json"
    printf '{"defaultInstallPath": "%s/Games"}' "$HOME" > "$ROOT/settings.json"
    run irori_detect "$dir"
    IFS=$'\x1f' read -r prefix _gog _id source _title _root _runner <<< "$output"
    [ "$prefix" == "$dir/From Context" ]
    [ "$source" == "record" ]
}

@test "detect_irori_prefix_verbose: with no settings at all, the default prefix folder is named" {
    local dir; dir="$(irori_game)"
    printf '{"defaultInstallPath": "%s/Games"}' "$HOME" > "$ROOT/settings.json"
    run irori_detect "$dir"
    IFS=$'\x1f' read -r prefix _gog _id source title _root _runner <<< "$output"
    [ "$prefix" == "$HOME/Games/Prefixes/Test Game" ]
    [ "$source" == "default" ]
    [ "$title" == "Test Game" ]
}

@test "detect_irori_prefix_verbose: a GOG game's default prefix is named after its library title, not its folder" {
    # installed.json has no title for a GOG game, so Irori names the prefix
    # after the catalogue's title (the cache), which can differ from the
    # install folder's name: "Fallout Tactics Classic", not "Fallout Tactics".
    local dir="$HOME/Games/Fallout Tactics"
    irori_root "$ROOT"; mkdir -p "$dir"
    jq -n --arg p "$dir" '{installed: [{appName: "1207658995", install_path: $p}]}' \
        > "$ROOT/stores/gog/installed.json"
    mkdir -p "$HOME/.cache/irori/stores/gog"
    jq -n '[{app_name: "1207658995", title: "Fallout Tactics Classic"}]' \
        > "$HOME/.cache/irori/stores/gog/library.json"
    printf '{"defaultInstallPath": "%s/Games"}' "$HOME" > "$ROOT/settings.json"
    run irori_detect "$dir"
    IFS=$'\x1f' read -r prefix _gog _id source title _root _runner <<< "$output"
    [ "$prefix" == "$HOME/Games/Prefixes/Fallout Tactics Classic" ]
    [ "$source" == "default" ]
    [ "$title" == "Fallout Tactics Classic" ]
}

@test "detect_irori_prefix_verbose: a game Irori doesn't know gives nothing" {
    irori_root "$ROOT"
    run irori_detect "$HOME/Games/Unknown"
    [ -z "$output" ]
}

@test "detect_irori_prefix_verbose: a DLC in its base game's folder loses to the base game" {
    local dir="$HOME/Games/Base"
    irori_root "$ROOT"; mkdir -p "$dir/System"
    jq -n --arg p "$dir" '{installed: [{appName: "base", install_path: $p, is_dlc: false},
                                       {appName: "dlc", install_path: $p, is_dlc: true}]}' \
        > "$ROOT/stores/gog/installed.json"
    run irori_detect "$dir/System"
    IFS=$'\x1f' read -r _prefix gog _id _source _title _root _runner <<< "$output"
    [ "$gog" == "base" ]
}

@test "detect_irori_prefix_verbose: a game only the Flatpak Irori knows is read from the Flatpak settings" {
    irori_root "$ROOT"; irori_root "$FLATPAK"
    local dir="$HOME/Games/Flat"
    mkdir -p "$dir"
    jq -n --arg p "$dir" '{installed: [{appName: "500", install_path: $p}]}' \
        > "$FLATPAK/stores/gog/installed.json"
    printf '{"winePrefix": "%s/Flat Global"}' "$HOME" > "$FLATPAK/settings.json"
    # The native Irori is installed too, with its own settings. Reading the
    # records of both installs while walking one would resolve this game
    # against the native settings and report the native root, putting the DLL
    # override in an Irori that doesn't launch the game.
    printf '{"winePrefix": "%s/Native Global"}' "$HOME" > "$ROOT/settings.json"
    run irori_detect "$dir"
    IFS=$'\x1f' read -r prefix _gog _id source _title root _runner <<< "$output"
    [ "$prefix" == "$HOME/Flat Global" ]
    [ "$source" == "global" ]
    [ "$root" == "$FLATPAK" ]
}

@test "detect_irori_prefix_verbose: a game both a relocated Irori and native know is read from the relocated settings" {
    local relocated="$BATS_TEST_TMPDIR/relocated"
    irori_root "$relocated/config"
    irori_root "$ROOT"
    local dir="$HOME/Games/Relocated"
    mkdir -p "$dir"
    # Both installs know the game, each with its own settings. The relocated
    # IRORI_HOME comes first — the way Irori resolves it — so its prefix and
    # root win, putting the DLL override in the install Irori actually uses.
    jq -n --arg p "$dir" '{installed: [{appName: "600", install_path: $p}]}' \
        > "$relocated/config/stores/gog/installed.json"
    jq -n --arg p "$dir" '{installed: [{appName: "600", install_path: $p}]}' \
        > "$ROOT/stores/gog/installed.json"
    printf '{"winePrefix": "%s/Relocated Global"}' "$HOME" > "$relocated/config/settings.json"
    printf '{"winePrefix": "%s/Native Global"}' "$HOME" > "$ROOT/settings.json"
    IRORI_HOME="$relocated" run irori_detect "$dir"
    IFS=$'\x1f' read -r prefix _gog _id source _title root _runner <<< "$output"
    [ "$prefix" == "$HOME/Relocated Global" ]
    [ "$source" == "global" ]
    [ "$root" == "$relocated/config" ]
}

# ---- what the prefix step sets ----------------------------------------------

@test "_env_find_irori_prefix: fills Irori's variables and clears the other launchers'" {
    local dir; dir="$(irori_game)"
    mkdir -p "$dir/prefix"
    printf '{"winePrefix": "%s/prefix"}' "$dir" > "$ROOT/games/gog/1207658995.json"
    GAME_DIR="$dir"; PREFIX_PATH=""; HEROIC_GAME_ID="999"; HEROIC_APP_NAME="999"; WINE_LAUNCHER="Lutris"
    WINE_LAUNCHER_WINE="/stale/bin/wine"
    confirm() { return 0; }
    local attempt_auto_detect=1
    _env_find_irori_prefix > /dev/null
    [ "$IRORI_GAME_ID" == "1207658995" ]
    [ "$IRORI_APP_NAME" == "1207658995" ]
    [ "$IRORI_STORE" == "gog" ]
    [ "$IRORI_RUNNER" == "gog" ]
    [ "$IRORI_ROOT" == "$ROOT" ]
    [ "$IRORI_EXPECTED_PREFIX" == "$dir/prefix" ]
    [ "$IRORI_PREFIX_SOURCE" == "explicit" ]
    [ -z "$HEROIC_GAME_ID" ] && [ -z "$HEROIC_APP_NAME" ]
    [ -z "$WINE_LAUNCHER" ] && [ -z "$WINE_LAUNCHER_WINE" ]
    [ "$PREFIX_PATH" == "$dir/prefix" ]
}

@test "_env_find_irori_prefix: an Epic game's ID isn't handed back as a GOG ID" {
    irori_root "$ROOT"
    mkdir -p "$HOME/Games/Epic"
    jq -n --arg p "$HOME/Games/Epic" '{epic: {install_path: $p, app_name: "epic", title: "Epic", wine_prefix: "/p/epic"}}' \
        > "$ROOT/stores/legendary/installs.json"
    GAME_DIR="$HOME/Games/Epic"; PREFIX_PATH=""
    confirm() { return 0; }
    local attempt_auto_detect=0
    _env_find_irori_prefix > /dev/null
    [ "$IRORI_STORE" == "epic" ]
    [ "$IRORI_GAME_ID" == "epic" ]
    [ "$IRORI_RUNNER" == "legendary" ]
    [ -z "$IRORI_APP_NAME" ]
}

@test "_env_find_irori_prefix: a game Irori doesn't know leaves it unset" {
    irori_root "$ROOT"
    GAME_DIR="$HOME/Games/Unknown"
    local attempt_auto_detect=0
    ! _env_find_irori_prefix > /dev/null
    [ -z "$IRORI_GAME_ID" ]
}

@test "_env_find_irori_prefix: a scan row naming another launcher skips Irori's library" {
    local dir; dir="$(irori_game)"
    GAME_DIR="$dir"; SCANNED_LAUNCHER="Heroic"
    local attempt_auto_detect=0
    ! _env_find_irori_prefix > /dev/null
    [ -z "$IRORI_GAME_ID" ]
    # Irori's own row, and a path typed by hand, still look it up.
    SCANNED_LAUNCHER="Irori"
    _env_find_irori_prefix > /dev/null
    [ "$IRORI_GAME_ID" == "1207658995" ]
    SCANNED_LAUNCHER=""
    _env_find_irori_prefix > /dev/null
    [ "$IRORI_GAME_ID" == "1207658995" ]
}

# The Heroic detector is left unstubbed here on purpose: it finds nothing in a
# Heroic that isn't installed, so a game only Irori knows about isn't treated as
# Heroic's.
@test "detect_game_environment: a game only Irori knows is never offered as Heroic's" {
    local dir; dir="$(irori_game)"
    GAME_DIR="$dir"
    GAME_NAME="Test Game"
    irori_root "$HOME/.config/heroic/gog_store" >/dev/null 2>&1 || true
    _env_verify_wine_prefix() { return 0; }
    resolve_irori_runner() { :; }
    local attempt_auto_detect=0

    detect_game_environment >/dev/null
    [ "$LAUNCHER_TYPE" == "3" ]
    [ -z "$HEROIC_GAME_ID" ]
}

@test "detect_game_environment: a Heroic scan row for an Irori game isn't taken for Irori's" {
    local dir; dir="$(irori_game)"
    GAME_DIR="$dir"
    GAME_NAME="Test Game"
    SCANNED_LAUNCHER="Heroic"
    mkdir -p "$HOME/.config/heroic/gog_store"
    printf '{"installed":[{"appName":"9003","install_path":"%s"}]}' "$dir" \
        > "$HOME/.config/heroic/gog_store/installed.json"
    _env_verify_wine_prefix() { return 0; }
    local attempt_auto_detect=0

    detect_game_environment >/dev/null
    [ "$LAUNCHER_TYPE" == "2" ]
    [ "$HEROIC_GAME_ID" == "9003" ]
}

@test "detect_game_environment: choosing Irori clears Heroic before selecting its override target" {
    GAME_DIR="$HOME/Games/Shared"
    GAME_NAME="Shared"
    IRORI_ROOT="$HOME/irori"
    HEROIC_ROOT="$HOME/heroic"
    mkdir -p "$IRORI_ROOT/games/gog" "$HEROIC_ROOT/GamesConfig"
    printf '{}' > "$IRORI_ROOT/games/gog/77.json"
    printf '{}' > "$HEROIC_ROOT/GamesConfig/88.json"

    _env_find_irori_prefix() {
        IRORI_APP_NAME="77"; IRORI_GAME_ID="77"; IRORI_EXPECTED_PREFIX="$HOME/irori-prefix"
        IRORI_ROOT="$HOME/irori"; IRORI_RUNNER="gog"
        PREFIX_PATH="$IRORI_EXPECTED_PREFIX"
        return 0
    }
    _env_find_heroic_prefix() {
        HEROIC_APP_NAME="88"; HEROIC_GAME_ID="88"; HEROIC_EXPECTED_PREFIX="$HOME/heroic-prefix"
        HEROIC_ROOT="$HOME/heroic"
        PREFIX_PATH="$HEROIC_EXPECTED_PREFIX"
        return 0
    }
    _env_verify_wine_prefix() { return 0; }
    resolve_irori_runner() { :; }

    detect_game_environment >/dev/null
    [ "$LAUNCHER_TYPE" == "3" ]
    [ -z "$HEROIC_GAME_ID" ]
    launcher_override_target
    [ "$OVERRIDE_LAUNCHER" == "irori" ]
    [ "$OVERRIDE_FILE" == "$IRORI_ROOT/games/gog/77.json" ]
}

@test "_env_verify_wine_prefix: a sideloaded GOG game uses its install metadata for the profile" {
    GAME_DIR="$HOME/Games/Sideload"
    PREFIX_PATH="$HOME/prefix"
    mkdir -p "$GAME_DIR" "$PREFIX_PATH/drive_c"
    printf '{"gameId":123,"rootGameId":123,"name":"Known GOG Game"}' > "$GAME_DIR/goggame-123.info"
    GAME_NAME=""
    LAUNCHER_TYPE="3"
    IRORI_GAME_ID="sideload-generated-id"
    IRORI_APP_NAME=""
    IRORI_ROOT="$ROOT"
    IRORI_RUNNER="sideload"
    PROFILE_LOOKUP_ID=""
    show_profile_if_unseen() { PROFILE_LOOKUP_ID="$1"; }
    confirm_continue_if_eax_impossible() { :; }
    local attempt_auto_detect=0

    _env_verify_wine_prefix >/dev/null
    [ "$PROFILE_LOOKUP_ID" == "123" ]
    [ "$GAME_NAME" == "Known GOG Game" ]
}

# ---- the Wine build Irori runs the game on ----------------------------------

@test "resolve_irori_runner: the game's own Wine build wins over the global one" {
    local dir; dir="$(irori_game)"
    mkdir -p "$dir/wine-ge/bin" "$HOME/wine-global/bin"
    printf '#!/bin/sh\n' > "$dir/wine-ge/bin/wine"; chmod +x "$dir/wine-ge/bin/wine"
    printf '#!/bin/sh\n' > "$dir/wine-ge/bin/wineserver"; chmod +x "$dir/wine-ge/bin/wineserver"
    printf '#!/bin/sh\n' > "$HOME/wine-global/bin/wine"; chmod +x "$HOME/wine-global/bin/wine"
    printf '{"wineVersion": {"bin": "%s/wine-ge/bin/wine", "type": "wine", "name": "GE-Proton"}}' "$dir" \
        > "$ROOT/games/gog/1207658995.json"
    printf '{"wineVersion": {"bin": "%s/wine-global/bin/wine", "type": "wine", "name": "System"}}' "$HOME" \
        > "$ROOT/settings.json"
    IRORI_ROOT="$ROOT"; IRORI_RUNNER="gog"; IRORI_GAME_ID="1207658995"; WINE_CMD=""; WINESERVER_CMD=""
    resolve_irori_runner > /dev/null
    [ "$WINE_CMD" == "$dir/wine-ge/bin/wine" ]
    [ "$WINESERVER_CMD" == "$dir/wine-ge/bin/wineserver" ]
    [ "$IRORI_RUNNER_TYPE" == "wine" ]
}

@test "resolve_irori_runner: a Proton build resolves to its files/bin/wine" {
    local dir; dir="$(irori_game)"
    # Irori points a Proton build's wineVersion.bin at the proton script, not
    # at the Wine binary inside it.
    mkdir -p "$HOME/Proton/files/bin"
    printf '#!/bin/sh\n' > "$HOME/Proton/proton"; chmod +x "$HOME/Proton/proton"
    printf '#!/bin/sh\n' > "$HOME/Proton/files/bin/wine"; chmod +x "$HOME/Proton/files/bin/wine"
    printf '{"wineVersion": {"bin": "%s/Proton/proton", "type": "proton", "name": "Proton"}}' "$HOME" \
        > "$ROOT/settings.json"
    IRORI_ROOT="$ROOT"; IRORI_RUNNER="gog"; IRORI_GAME_ID="1207658995"; WINE_CMD=""; WINESERVER_CMD=""
    resolve_irori_runner > /dev/null
    [ "$WINE_CMD" == "$HOME/Proton/files/bin/wine" ]
    [ "$IRORI_RUNNER_TYPE" == "proton" ]
    [ "$(runner_label)" == "Proton" ]
}

@test "resolve_irori_runner: a game's settings without a Wine binary fall back to the global one" {
    local dir; dir="$(irori_game)"
    mkdir -p "$HOME/wine-global/bin"
    printf '#!/bin/sh\n' > "$HOME/wine-global/bin/wine"; chmod +x "$HOME/wine-global/bin/wine"
    printf '{"wineVersion": {"type": "wine", "name": "No binary"}}' > "$ROOT/games/gog/1207658995.json"
    printf '{"wineVersion": {"bin": "%s/wine-global/bin/wine", "type": "wine", "name": "System"}}' "$HOME" \
        > "$ROOT/settings.json"
    IRORI_ROOT="$ROOT"; IRORI_RUNNER="gog"; IRORI_GAME_ID="1207658995"; WINE_CMD=""
    resolve_irori_runner > /dev/null
    [ "$WINE_CMD" == "$HOME/wine-global/bin/wine" ]
}