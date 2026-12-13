#!/usr/bin/env bats
# scan_game_libraries: which installed Steam and Heroic games it lists, under
# which names, in which order.

load ../helpers

setup() {
    load_script_functions
    load_src detection game-database
    use_temp_home
    STEAM="$HOME/.local/share/Steam"
    mkdir -p "$STEAM/steamapps/common"
    write_db <<'JSON'
{"schema_version":3,"games":[
 {"id":"zeta","name":"Zeta Quest","stores":{"steam":{"id":300},"gog":{"id":9003}}},
 {"id":"alpha","name":"alpha trek","stores":{"steam":{"id":100}}},
 {"id":"mid","name":"Middle Earth","stores":{"steam":{"id":200}}},
 {"id":"gogonly","name":"Gog Only","stores":{"gog":{"id":9001}}},
 {"id":"nofolder","name":"No Folder","stores":{"steam":{"id":400}}}
]}
JSON
    ensure_game_database() { return 0; }
    MAIN_MENU_SHOWN=""
    # paged_select would draw a menu: record what it was given and pick [M]anual.
    paged_select() {
        { printf '%s\n' "${PAGED_LABELS[@]}"; printf -- '--\n'; printf '%s\n' "${PAGED_DETAILS[@]}"; } > "$BATS_TEST_TMPDIR/listed"
        PAGED_CHOICE=m
    }
}

acf() { # appid name installdir
    printf '"AppState"\n{\n\t"appid"\t\t"%s"\n\t"name"\t\t"%s"\n\t"installdir"\t\t"%s"\n}\n' "$1" "$2" "$3" \
        > "$STEAM/steamapps/appmanifest_$1.acf"
}

@test "lists installed database games from Steam and Heroic, sorted by name, Steam before Heroic" {
    acf 300 "Zeta Quest" "Zeta"; mkdir -p "$STEAM/steamapps/common/Zeta"
    acf 100 "Alpha Trek" "Alpha"; mkdir -p "$STEAM/steamapps/common/Alpha"
    acf 200 "Middle Earth" "Middle"; mkdir -p "$STEAM/steamapps/common/Middle"
    acf 400 "No Folder" "Missing"
    acf 999 "Not In Database" "Other"; mkdir -p "$STEAM/steamapps/common/Other"
    mkdir -p "$HOME/Games/g1" "$HOME/Games/g3" "$HOME/.config/heroic/gog_store"
    printf '{"installed":[{"appName":"9001","install_path":"%s"},{"appName":"9003","install_path":"%s"},{"appName":"9999","install_path":"%s"}]}' \
        "$HOME/Games/g1" "$HOME/Games/g3" "$HOME/Games/none" > "$HOME/.config/heroic/gog_store/installed.json"
    run scan_game_libraries
    [ "$status" -eq 1 ]
    [ "$(cat "$BATS_TEST_TMPDIR/listed")" == "$(printf '%s\n' 'alpha trek' 'Gog Only' 'Middle Earth' 'Zeta Quest' 'Zeta Quest' -- '(Steam)' '(Heroic)' '(Steam)' '(Steam)' '(Heroic)')" ]
}

@test "a game whose folder is gone, or that the database lacks, is not listed" {
    acf 400 "No Folder" "Missing"
    acf 999 "Not In Database" "Other"; mkdir -p "$STEAM/steamapps/common/Other"
    run scan_game_libraries
    [ "$status" -eq 1 ]
    [ ! -e "$BATS_TEST_TMPDIR/listed" ]
}

@test "a Steam game that isn't fully installed is not listed" {
    acf 100 "Alpha Trek" "Alpha"; mkdir -p "$STEAM/steamapps/common/Alpha"
    acf 200 "Middle Earth" "Middle"; mkdir -p "$STEAM/steamapps/common/Middle"
    # 1026 = update required + downloading, without "fully installed" (4);
    # 6 = installed with an update pending, which stays listed.
    sed -i 's/^}$/\t"StateFlags"\t\t"1026"\n}/' "$STEAM/steamapps/appmanifest_100.acf"
    sed -i 's/^}$/\t"StateFlags"\t\t"6"\n}/' "$STEAM/steamapps/appmanifest_200.acf"
    run scan_game_libraries
    [ "$status" -eq 1 ]
    [ "$(cat "$BATS_TEST_TMPDIR/listed")" == "$(printf '%s\n' 'Middle Earth' -- '(Steam)')" ]
}

@test "a game Heroic and Lutris both run is listed once for each, named by launcher" {
    mkdir -p "$HOME/Games/Gog Only/System" "$HOME/.config/heroic/gog_store" "$HOME/.config/lutris"
    : > "$HOME/Games/Gog Only/System/Only.exe"
    printf '{"installed":[{"appName":"9001","install_path":"%s"}]}' "$HOME/Games/Gog Only" \
        > "$HOME/.config/heroic/gog_store/installed.json"
    wine_launcher_records() { printf 'Lutris\x1fGog Only\x1f%s\x1f\x1f\x1f\x1f\n' "$HOME/Games/Gog Only/System/Only.exe"; }
    printf '{"gameId":"9001","rootGameId":"9001","name":"Gog Only"}' > "$HOME/Games/Gog Only/goggame-9001.info"
    run scan_game_libraries
    [ "$(cat "$BATS_TEST_TMPDIR/listed")" == "$(printf '%s\n' 'Gog Only' 'Gog Only' -- '(Heroic)' '(Lutris)')" ]
}

@test "the scan names what it reads for each launcher that has games, as it does for Heroic" {
    wine_launcher_records() { printf 'Lutris\x1ft\x1f\x1f\x1f\x1f\x1f\nFaugus\x1ft\x1f\x1f\x1f\x1f\x1f\n'; }
    declare -A gog_names=() steam_names=()
    local names=() meta_names=() paths=() stores=() ids=() vias=()
    GAME_DATABASE_FILE=/nonexistent
    run _scan_wine_launcher_games
    [[ "$output" == *"Checking Lutris's game files and pga.db..."* ]]
    [[ "$output" == *"Checking Faugus's games.json..."* ]]
    [[ "$output" != *"Bottles"* ]]
}
