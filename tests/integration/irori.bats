#!/usr/bin/env bats
# A GOG game launched through Irori: prefix found from Irori's own config, the
# DLL override goes into the game's Irori settings, uninstall restores
# everything.

load env

setup() {
    [ -x "$REPO_ROOT/dist/eax-restore-linux.sh" ] || skip "run ./build.sh first"
    make_irori_world
    CONF="$HOME/.config/irori/games/gog/$IRORI_ID.json"
}

install_irori() {
    irori_install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
}

@test "install deploys to the game folder and the prefix Irori uses" {
    install_irori
    [ "$(cat "$GAME/dsoal-aldrv.dll")" == "fake OpenAL Soft 32" ]
    [ "$(cat "$PREFIX/drive_c/windows/syswow64/dsound.dll")" == "fake DSOAL dsound Win32" ]
    grep -q "dsoal-aldrv.dll" "$GAME/.eax-restore-manifest.txt"
}

@test "install adds dsound to the game's Irori overrides and keeps the rest" {
    install_irori
    [ "$(jq -r '[.iroriDllOverrides[]? | "\(.dll)=\(.mode)"] | join(",")' "$CONF")" == "dsound=n,b" ]
    [ "$(jq -r '.enviromentOptions[] | select(.key=="FOO") | .value' "$CONF")" == "1" ]
    [ "$(jq -r '.winePrefix' "$CONF")" == "$PREFIX" ]
    grep -q "^LAUNCHER:irori" "$GAME/.eax-restore-manifest.txt"
}

@test "uninstall restores the game, the prefix and Irori's settings byte for byte" {
    snapshot "$BATS_TEST_TMPDIR/before"
    install_irori
    irori_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -25 "$OUT"; false; }
}

@test "install keeps a one-time copy of Irori's settings, and uninstall removes it" {
    cp "$CONF" "$BATS_TEST_TMPDIR/conf.orig"
    install_irori
    cmp "$CONF.eax-restore.bak" "$BATS_TEST_TMPDIR/conf.orig"
    irori_uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    [ ! -e "$CONF.eax-restore.bak" ]
}

@test "uninstall removes only the override and keeps the player's other settings" {
    install_irori
    irori_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(jq -r '[.enviromentOptions[].key] | join(",")' "$CONF")" == "FOO" ]
    [ "$(jq -r '.iroriDllOverrides // [] | length' "$CONF")" == "0" ]
}

@test "EAX_RESTORE_DSOAL_LOG turns DSOAL logging on at level 4 in Irori's settings, and uninstall takes it out" {
    EAX_RESTORE_DSOAL_LOG=1 install_irori
    [ "$(jq -r '.enviromentOptions[] | select(.key=="DSOAL_LOGLEVEL") | .value' "$CONF")" == "4" ]
    [ "$(jq -r '.enviromentOptions[] | select(.key=="DSOAL_LOGFILE") | .value' "$CONF")" == "Z:$GAME/dsoal.log" ]
    [ "$(jq -r '.enviromentOptions[] | select(.key=="ALSOFT_LOGLEVEL") | .value' "$CONF")" == "3" ]
    [ "$(jq -r '.enviromentOptions[] | select(.key=="ALSOFT_LOGFILE") | .value' "$CONF")" == "Z:$GAME/openal.log" ]
    grep -q "Full DSOAL logging is on" "$OUT"
    irori_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(jq -r '[.enviromentOptions[] | select(.key|test("^(DSOAL|ALSOFT)_LOG"))] | length' "$CONF")" == "0" ]
}

@test "without EAX_RESTORE_DSOAL_LOG nothing about DSOAL logging is set" {
    install_irori
    [ "$(jq -r '[.enviromentOptions[] | select(.key|test("^(DSOAL|ALSOFT)_LOG"))] | length' "$CONF")" == "0" ]
}

# An install that lost its LAUNCHER: line, with the sound log on: what an
# uninstall can only find by looking in Irori's settings.
@test "uninstall removes an unrecorded override and the sound log" {
    EAX_RESTORE_DSOAL_LOG=1 install_irori
    sed -i '/^LAUNCHER:/d' "$GAME/.eax-restore-manifest.txt"
    rm "$GAME"/dsound.dll.bak.*
    irori_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(jq -r '[.enviromentOptions[].key] | join(",")' "$CONF")" == "FOO" ] \
        || { tail -30 "$OUT"; false; }
}

# The fixture database's Test Game, flagged, on GOG under Irori's own ID.
irori_cpu_db() {
    DB_FILE="$BATS_TEST_TMPDIR/cpudb.json"
    jq --argjson h "$IRORI_ID" '.games[0].install = {tweaks: ["limit_cpu_threads"]}
        | .games[0].stores.gog = {id: $h} | .games[0].game_config = null' \
        "$REPO_ROOT/tests/fixtures/game-database.json" > "$DB_FILE"
}

@test "irori, 16 threads: the limit is its own variable, recorded, and uninstall removes only what it added" {
    make_irori_world; fake_threads 16; irori_cpu_db
    snapshot "$BATS_TEST_TMPDIR/before"
    answers "$BATS_TEST_TMPDIR/in" m "" "$GAME" \
        "" "" "" \
        "" "" \
        "" "" \
        "" "" \
        "" n \
        "" "" "" \
        "" \
        "" \
        "" \
        "" \
        "" "" ""
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    [ "$(jq -r '.enviromentOptions[] | select(.key=="WINE_CPU_TOPOLOGY") | .value' "$CONF")" == "8:0,1,2,3,4,5,6,7" ]
    grep -q "^LAUNCHERENV:irori" "$GAME/.eax-restore-manifest.txt"
    irori_uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    grep -q "Removed the CPU thread limit" "$OUT" || { tail -25 "$OUT"; false; }
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -25 "$OUT"; false; }
}

# Tools → Game settings identifies the game from its own folder. A GOG game
# Irori's library also knows is attributed to Irori, and Irori's variables are
# filled from the record, so the run log names the game in Irori the way the
# install flow's log does.
@test "Game settings attributes an Irori game to Irori's own variables" {
    make_irori_world
    # The tool identifies the game from its folder, so the folder needs the
    # GOG record file a real GOG install carries.
    printf '{"gameId":%s,"rootGameId":%s,"name":"Test Game"}' "$IRORI_ID" "$IRORI_ID" \
        > "$GAME/goggame-$IRORI_ID.info"
    install_irori
    # The tool's gate, then the game has no game settings to change (the empty
    # database), so the run ends there — its log summary is still written.
    answers "$BATS_TEST_TMPDIR/in" y
    EAX_RESTORE_NO_LOG= EAX_RESTORE_ACTION=game-settings EAX_RESTORE_GAME_DIR="$GAME" \
        run_script "$BATS_TEST_TMPDIR/in"
    grep -rq "Irori game ID:   $IRORI_ID" "$HOME/.local/state/eax-restore-linux" \
        || { tail -30 "$OUT"; false; }
    grep -rq "Irori runner:    gog" "$HOME/.local/state/eax-restore-linux"
}