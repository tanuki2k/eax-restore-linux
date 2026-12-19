#!/usr/bin/env bats
# scan_game_libraries: which installed Steam, Heroic and Irori games it lists,
# under which names, in which order, and which launcher each came from.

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

@test "a Heroic GOG game the database lacks is not listed, whatever its info file says" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"known","name":"Known Game","stores":{"gog":{"id":7001}}}
]}
JSON
    mkdir -p "$HOME/Games/Known" "$HOME/Games/BioShock"
    gog_info "$HOME/Games/BioShock" 2022341186 "BioShock"
    mkdir -p "$HOME/.config/heroic/gog_store"
    printf '{"installed":[{"appName":"7001","install_path":"%s"},{"appName":"2022341186","install_path":"%s"}]}' \
        "$HOME/Games/Known" "$HOME/Games/BioShock" > "$HOME/.config/heroic/gog_store/installed.json"
    run scan_game_libraries
    [ "$(cat "$BATS_TEST_TMPDIR/listed")" == "$(printf '%s\n' 'Known Game' -- '(Heroic)')" ]
}

@test "a game added to Heroic by hand is matched by its exe" {
    write_db <<'JSON'
{"schema_version":3,"games":[{"id":"rune","name":"Rune","exe":"rune.exe","stores":{"gog":{"id":5}}}]}
JSON
    mkdir -p "$HOME/Games/Rune/System" "$HOME/.config/heroic/sideload_apps"
    touch "$HOME/Games/Rune/System/Rune.exe"
    printf '{"games":[{"title":"Rune","install":{"executable":"%s"}},{"title":"Gone","install":{"executable":"/no/rune.exe"}}]}' \
        "$HOME/Games/Rune/System/Rune.exe" > "$HOME/.config/heroic/sideload_apps/library.json"
    run scan_game_libraries
    [ "$(cat "$BATS_TEST_TMPDIR/listed")" == "$(printf '%s\n' 'Rune' -- '(Heroic)')" ]
}

retail_db() {
    write_db <<'JSON'
{"schema_version":3,"games":[
 {"id":"ds9","name":"The Fallen","exe":"DS9.exe","marker_files":["DS9.u","Maps/M01.unr"],"compatibility":"verified","stores":{},"non_store":{"compatibility":"verified"}},
 {"id":"hidden","name":"Unrated","exe":"x.exe","marker_files":["x.u"],"stores":{},"non_store":{"compatibility":"unknown"}}
]}
JSON
}

heroic_add() { # <folder> <exe name>
    mkdir -p "$1" "$HOME/.config/heroic/sideload_apps"
    touch "$1/$2"
    printf '{"games":[{"title":"Anything","install":{"executable":"%s"}}]}' "$1/$2" \
        > "$HOME/.config/heroic/sideload_apps/library.json"
}

@test "a retail game is found by its marker files, whatever its exe and title" {
    retail_db
    heroic_add "$HOME/Games/DS9/system" renamed.exe
    mkdir -p "$HOME/Games/DS9/system/maps"
    touch "$HOME/Games/DS9/system/ds9.u" "$HOME/Games/DS9/system/maps/m01.unr"
    run scan_game_libraries
    [ "$(cat "$BATS_TEST_TMPDIR/listed")" == "$(printf '%s\n' 'The Fallen' -- '(Heroic)')" ]
}

@test "a retail game is not matched by its exe alone, or with a marker missing" {
    retail_db
    heroic_add "$HOME/Games/DS9/system" DS9.exe
    touch "$HOME/Games/DS9/system/DS9.u"
    run scan_game_libraries
    [ ! -e "$BATS_TEST_TMPDIR/listed" ]
}

@test "a retail game's profile and game settings are found by its database id" {
    write_db <<'JSON'
{"schema_version":3,"games":[
 {"id":"ds9","name":"The Fallen","exe":"DS9.exe","marker_files":["DS9.u"],"compatibility":"verified","eax":{"api":"directsound3d","versions":["2.0"]},"stores":{},"non_store":{"compatibility":"verified"}}
]}
JSON
    run print_game_profile_stores "$HOME/Games/DS9" non_store:ds9
    echo "$output"
    [ "$status" -eq 0 ]
    [[ "$output" == *"Verified"* ]]
    [[ "$output" == *"Non-store copy"* && "$output" != *"GOG"* ]]
    load_src game-config
    SCANNED_DB_ID=ds9 SCANNED_DB_STORE=non_store LAUNCHER_TYPE=2 HEROIC_APP_NAME=""
    current_profile
}

# A binary shortcuts.vdf with one entry, as Steam writes it.
steam_shortcut() { # <name> <exe>
    mkdir -p "$STEAM/userdata/1/config"
    printf '\0shortcuts\0\0000\0\2appid\0\x0d\x00\x80\xdc\1AppName\0%s\0\1Exe\0"%s"\0\0tags\0\x08\x08\x08\x08' \
        "$1" "$2" > "$STEAM/userdata/1/config/shortcuts.vdf"
}

@test "a game added to Steam as a non-Steam game is found, with its own appid" {
    retail_db
    mkdir -p "$HOME/Games/DS9/system/maps"
    touch "$HOME/Games/DS9/system/DS9.exe" "$HOME/Games/DS9/system/DS9.u" "$HOME/Games/DS9/system/maps/m01.unr"
    steam_shortcut "DS9.exe" "$HOME/Games/DS9/system/DS9.exe"
    run steam_shortcut_appid "$HOME/Games/DS9/system"
    [ "$output" == 3699376141 ]
    run scan_game_libraries
    [ "$(cat "$BATS_TEST_TMPDIR/listed")" == "$(printf '%s\n' 'The Fallen' -- '(Steam)')" ]
}

@test "a shortcut's launch options are edited in place, and removed to empty" {
    mkdir -p "$HOME/Games/DS9"
    steam_shortcut "DS9.exe" "$HOME/Games/DS9/DS9.exe"
    local f="$STEAM/userdata/1/config/shortcuts.vdf"
    cp "$f" "$BATS_TEST_TMPDIR/before"
    [ "$(steam_localconfig_for_app 3699376141)" == "$(realpath "$f")" ]
    [ "$(vdf_get_launch_options "$f" 3699376141)" == __ABSENT__ ]
    [ "$(vdf_get_launch_options "$f" 2147483999)" == __NOAPP__ ]
    local value='WINEDLLOVERRIDES="dsound=n,b" %command%'
    vdf_set_launch_options "$f" 3699376141 "$value"
    [ "$(vdf_get_launch_options "$f" 3699376141)" == "$value" ]
    vdf_set_launch_options "$f" 3699376141 "%command%"
    [ "$(vdf_get_launch_options "$f" 3699376141)" == "%command%" ]
    vdf_set_launch_options "$f" 3699376141 __DELETE__
    [ "$(vdf_get_launch_options "$f" 3699376141)" == __ABSENT__ ]
    run steam_shortcuts
    [ "$output" == "3699376141"$'\x1f'"DS9.exe"$'\x1f'"$HOME/Games/DS9/DS9.exe" ]
    # The added key stays, empty, as Steam writes it; nothing else changed.
    [ "$(wc -c < "$f")" -eq "$(($(wc -c < "$BATS_TEST_TMPDIR/before") + 16))" ]
}

@test "a picked retail game keeps its profile, not its AppID" {
    retail_db
    LAUNCHER_TYPE=1; APPID=3699376141
    SCANNED_DB_ID="ds9"; SCANNED_DB_STORE="non_store"
    current_profile
    [ "$KG_ID:$KG_STORE" == "ds9:non_store" ]
}

@test "a non-Steam shortcut's prefix is looked for in the Steam that made it" {
    mkdir -p "$STEAM/steamapps/compatdata/3699376141" "$HOME/Games/DS9"
    log_cmd() { :; }
    GAME_DIR="$HOME/Games/DS9"; APPID=3699376141; STEAM_DIR=""
    pin_steam_dir
    [ "$STEAM_LIBRARY" == "$(realpath "$STEAM")" ]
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

# ---- Irori ------------------------------------------------------------------
# _scan_irori_games appends to scan_game_libraries' own locals, so it runs
# through a wrapper that declares them the same way and prints what it ended up
# with: display name, ID, install folder, launcher.

irori_scan() { # [install folder another launcher already found]...
    local names=() meta_names=() paths=() stores=() ids=() vias=()
    local -A steam_names=() gog_names=() local_names=() exe_ids=() titles=() exe_games=()
    local -a marker_games=()
    local p i
    _scan_load_db_names
    _scan_load_exe_ids
    _scan_load_titles
    _scan_load_matches
    for p in "$@"; do
        names+=("Heroic"); meta_names+=("$(basename "$p")"); paths+=("$p")
        stores+=("gog"); ids+=("9003"); vias+=("Heroic")
    done
    _scan_irori_games
    : > "$BATS_TEST_TMPDIR/scanned"
    for i in "${!names[@]}"; do
        printf '%s\t%s\t%s\t%s\n' "${names[$i]}" "${ids[$i]}" "$(basename "${paths[$i]}")" "${vias[$i]}" \
            >> "$BATS_TEST_TMPDIR/scanned"
    done
}

irori_gog() { # <installed.json>
    mkdir -p "$HOME/.config/irori/stores/gog"
    printf '%s' "$1" > "$HOME/.config/irori/stores/gog/installed.json"
}

irori_sideload() { # <library.json>
    mkdir -p "$HOME/.config/irori/stores/sideload"
    printf '%s' "$1" > "$HOME/.config/irori/stores/sideload/library.json"
}

gog_info() { # <folder> <game id> <name>
    printf '{"gameId":%s,"rootGameId":%s,"name":"%s"}' "$2" "$2" "$3" > "$1/goggame-$2.info"
}

@test "irori: an Irori GOG install of a database game is listed, and only the ones installed" {
    irori_gog '{"installed":[
        {"appName":"9003","install_path":"'$HOME'/Games/Zeta"},
        {"appName":"9001","install_path":"'$HOME'/Games/GogOnly"},
        {"appName":"9999","install_path":"'$HOME'/Games/NotInDb"},
        {"appName":"9003","install_path":"'$HOME'/Games/Gone"}]}'
    mkdir -p "$HOME/Games/Zeta" "$HOME/Games/GogOnly"
    run irori_scan
    [[ "$output" == *"Checking the games in Irori's library..."* ]]
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' \
        'Zeta Quest' 9003 Zeta Irori 'Gog Only' 9001 GogOnly Irori)" ]
}

@test "irori: a DLC record sharing its base game's folder adds nothing, and DLC folders come after the base game" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"zeta","name":"Zeta Quest","stores":{"gog":{"id":9003}}},
  {"id":"zeta_dlc","name":"Zeta Quest: Deluxe","stores":{"gog":{"id":9004}}}
]}
JSON
    irori_gog '{"installed":[
        {"appName":"9004","install_path":"'$HOME'/Games/ZetaDlc","is_dlc":true},
        {"appName":"9003","install_path":"'$HOME'/Games/Zeta"},
        {"appName":"9004","install_path":"'$HOME'/Games/Zeta","is_dlc":true}]}'
    mkdir -p "$HOME/Games/Zeta" "$HOME/Games/ZetaDlc"
    irori_scan
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' \
        'Zeta Quest' 9003 Zeta Irori 'Zeta Quest: Deluxe' 9004 ZetaDlc Irori)" ]
}

@test "irori: a folder Heroic already found stays Heroic's, and Irori's other games are still added" {
    irori_gog '{"installed":[
        {"appName":"9003","install_path":"'$HOME'/Games/Zeta"},
        {"appName":"9001","install_path":"'$HOME'/Games/GogOnly"}]}'
    mkdir -p "$HOME/Games/Zeta" "$HOME/Games/GogOnly"
    irori_scan "$HOME/Games/Zeta"
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' \
        Heroic 9003 Zeta Heroic 'Gog Only' 9001 GogOnly Irori)" ]
}

@test "irori: a GOG game the database lacks is not listed, whatever its info file says" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"known","name":"Known Game","stores":{"gog":{"id":7001}}}
]}
JSON
    mkdir -p "$HOME/Games/Known" "$HOME/Games/BioShock"
    gog_info "$HOME/Games/BioShock" 2022341186 "BioShock"
    irori_gog '{"installed":[{"appName":"7001","install_path":"'$HOME'/Games/Known"},{"appName":"2022341186","install_path":"'$HOME'/Games/BioShock"}]}'
    irori_scan
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' 'Known Game' 7001 Known Irori)" ]
}

@test "irori: a GOG record with no database ID and no GOG metadata is not listed" {
    mkdir -p "$HOME/Games/Unknown"
    irori_gog '{"installed":[{"appName":"9999","install_path":"'$HOME'/Games/Unknown"}]}'
    irori_scan
    [ ! -s "$BATS_TEST_TMPDIR/scanned" ]
}

# A sideloaded install's record has no store ID: its app_name is one Irori made
# up, and the database has no profiles for a store that isn't Steam or GOG. What
# is left is the install's own GOG metadata when it has any, else the exe the
# record launches.

@test "irori: a sideloaded install is listed by the exe its record launches" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"hc","name":"Hitman: Contracts","exe":"HitmanContracts.exe","stores":{"gog":{"id":1207660853}}}
]}
JSON
    mkdir -p "$HOME/Games/Hitman"
    touch "$HOME/Games/Hitman/HitmanContracts.exe"
    irori_sideload '{"apps":[
        {"app_name":"x1wUapp8K55TxUdgUuAoBt","title":"Hitman: Contracts","platform":"windows",
         "executable":"'$HOME'/Games/Hitman/HitmanContracts.exe","install_folder":"'$HOME'/Games/Hitman"},
        {"app_name":"other","title":"Other","platform":"windows",
         "executable":"'$HOME'/Games/Other/HitmanContracts.exe"}]}'
    mkdir -p "$HOME/Games/Other"
    touch "$HOME/Games/Other/HitmanContracts.exe"
    irori_scan
    # The second record has no install folder of its own, so the exe's folder is it.
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' \
        'Hitman: Contracts' 1207660853 Hitman Irori 'Hitman: Contracts' 1207660853 Other Irori)" ]
}

@test "irori: a sideloaded install with GOG metadata of its own is listed by that ID, not its exe" {
    mkdir -p "$HOME/Games/GogOnly"
    gog_info "$HOME/Games/GogOnly" 9001 "Gog Only"
    touch "$HOME/Games/GogOnly/HitmanContracts.exe"
    irori_sideload '{"apps":[
        {"app_name":"x1wUapp8K55TxUdgUuAoBt","title":"Hitman: Contracts","platform":"windows",
         "executable":"'$HOME'/Games/GogOnly/HitmanContracts.exe","install_folder":"'$HOME'/Games/GogOnly"}]}'
    irori_scan
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' 'Gog Only' 9001 GogOnly Irori)" ]
}

@test "irori: an Epic install is listed by the GOG metadata in its folder" {
    mkdir -p "$HOME/Games/GogOnly"
    gog_info "$HOME/Games/GogOnly" 9001 "Gog Only"
    mkdir -p "$HOME/.config/irori/stores/legendary"
    printf '{"an-app-name":{"install_path":"%s/Games/GogOnly","title":"Gog Only"}}' "$HOME" \
        > "$HOME/.config/irori/stores/legendary/installs.json"
    irori_scan
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' 'Gog Only' 9001 GogOnly Irori)" ]
}

@test "irori: a sideloaded install whose exe the database doesn't list is not listed" {
    mkdir -p "$HOME/Games/Unknown"
    touch "$HOME/Games/Unknown/Unknown.exe"
    irori_sideload '{"apps":[
        {"app_name":"abc","title":"Unknown","platform":"windows",
         "executable":"'$HOME'/Games/Unknown/Unknown.exe","install_folder":"'$HOME'/Games/Unknown"}]}'
    irori_scan
    [ ! -s "$BATS_TEST_TMPDIR/scanned" ]
}

@test "irori: two database games sharing an exe that the title can't tell apart are both listed" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"first","name":"First Game","exe":"BGMain.exe","stores":{"gog":{"id":9101}}},
  {"id":"second","name":"Second Game","exe":"BGMain.exe","stores":{"gog":{"id":9102}}}
]}
JSON
    mkdir -p "$HOME/Games/Both"
    touch "$HOME/Games/Both/BGMain.exe"
    irori_sideload '{"apps":[
        {"app_name":"abc","title":"Both","platform":"windows",
         "executable":"'$HOME'/Games/Both/BGMain.exe","install_folder":"'$HOME'/Games/Both"}]}'
    irori_scan
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' 'First Game' 9101 Both Irori 'Second Game' 9102 Both Irori)" ]
}

@test "irori: a record's title tells apart two database games sharing an exe" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"ftc","name":"Fallout Tactics","exe":"bos.exe","stores":{"gog":{"id":3}}},
  {"id":"ftbos","name":"Fallout Tactics: Brotherhood of Steel","exe":"bos.exe","stores":{"gog":{"id":1440152063}}}
]}
JSON
    mkdir -p "$HOME/Games/FalloutTactics/English"
    touch "$HOME/Games/FalloutTactics/Launcher.exe"
    touch "$HOME/Games/FalloutTactics/English/BOS.exe"
    mkdir -p "$HOME/.config/irori/stores/legendary"
    printf '{"epic-bos":{"install_path":"%s/Games/FalloutTactics","title":"Fallout Tactics: Brotherhood of Steel","executable":"%s/Games/FalloutTactics/Launcher.exe"}}' "$HOME" "$HOME" \
        > "$HOME/.config/irori/stores/legendary/installs.json"
    irori_scan
    # The exe map holds Classic (id 3, the first the database lists); the title
    # names Brotherhood of Steel, whose BOS.exe is in the folder, so that's the
    # game listed, not the first exe match.
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' 'Fallout Tactics: Brotherhood of Steel' 1440152063 FalloutTactics Irori)" ]
}

@test "irori: a record's title doesn't claim the install when the game's exe isn't in the folder" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"doom","name":"Doom","exe":"doom.exe","stores":{"gog":{"id":900}}}
]}
JSON
    mkdir -p "$HOME/Games/Doom"
    touch "$HOME/Games/Doom/Other.exe"
    mkdir -p "$HOME/.config/irori/stores/legendary"
    printf '{"epic-doom":{"install_path":"%s/Games/Doom","title":"Doom","executable":"%s/Games/Doom/Other.exe"}}' "$HOME" "$HOME" \
        > "$HOME/.config/irori/stores/legendary/installs.json"
    irori_scan
    # The folder holds Other.exe, not the doom.exe the title names, so the title
    # alone doesn't claim it, and no database exe is there either.
    [ ! -s "$BATS_TEST_TMPDIR/scanned" ]
}

@test "irori: a record with no title isn't claimed when no database exe is in the folder" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"zeta","name":"Zeta Quest","exe":"zeta.exe","stores":{"gog":{"id":9003}}}
]}
JSON
    mkdir -p "$HOME/Games/NoTitle"
    touch "$HOME/Games/NoTitle/Other.exe"
    mkdir -p "$HOME/.config/irori/stores/legendary"
    printf '{"epic-nt":{"install_path":"%s/Games/NoTitle","title":"","executable":"%s/Games/NoTitle/Other.exe"}}' "$HOME" "$HOME" \
        > "$HOME/.config/irori/stores/legendary/installs.json"
    irori_scan
    # No title to match and no database exe in the folder, so nothing claims it.
    [ ! -s "$BATS_TEST_TMPDIR/scanned" ]
}

@test "irori: an Epic install is listed by a database exe in its folder when its title names no game" {
    write_db <<'JSON'
{"schema_version":3,"games":[
  {"id":"zeta","name":"Zeta Quest","exe":"zeta.exe","stores":{"gog":{"id":9003}}}
]}
JSON
    mkdir -p "$HOME/Games/ZetaSub"
    touch "$HOME/Games/ZetaSub/Launcher.exe"
    touch "$HOME/Games/ZetaSub/zeta.exe"
    mkdir -p "$HOME/.config/irori/stores/legendary"
    printf '{"epic-z":{"install_path":"%s/Games/ZetaSub","title":"Some Launcher","executable":"%s/Games/ZetaSub/Launcher.exe"}}' "$HOME" "$HOME" \
        > "$HOME/.config/irori/stores/legendary/installs.json"
    irori_scan
    # The title names no database game, but zeta.exe is in the folder, so the
    # exe search lists it under Zeta Quest.
    [ "$(cat "$BATS_TEST_TMPDIR/scanned")" == "$(printf '%s\t%s\t%s\t%s\n' 'Zeta Quest' 9003 ZetaSub Irori)" ]
}

@test "the pick tells resolve_exe_folder an Irori install came from Irori" {
    irori_gog '{"installed":[{"appName":"9003","install_path":"'$HOME'/Games/Zeta"}]}'
    mkdir -p "$HOME/Games/Zeta"
    show_game_details_block() { :; }
    block_if_eax_not_implemented() { :; }
    block_if_not_rolled_back() { :; }
    game_eax_gate() { echo "unknown"; }
    confirm() { return 0; }
    paged_select() { PAGED_CHOICE=1; }
    resolve_exe_folder() { printf '%s\t%s\n' "$4" "$5" > "$BATS_TEST_TMPDIR/resolved"; GAME_DIR="$1/system"; }
    run scan_game_libraries
    [ "$status" -eq 0 ]
    # The launcher argument reaches resolve_exe_folder lowercased, as its own
    # Linux-build advice expects (run scan_game_libraries in a subshell, so
    # SCANNED_LAUNCHER's own capitalisation isn't checked here).
    [ "$(cat "$BATS_TEST_TMPDIR/resolved")" == "$(printf 'gog\tirori')" ]
}
