#!/usr/bin/env bats
# A GOG game launched through Heroic: prefix found from Heroic's own config,
# the DLL override goes into the game's environment variables, uninstall
# restores everything.

load env

setup() {
    [ -x "$REPO_ROOT/dist/eax-restore-linux.sh" ] || skip "run ./build.sh first"
    make_heroic_world
    CONF="$HOME/.config/heroic/GamesConfig/$HEROIC_ID.json"
}

install_heroic() {
    heroic_install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
}

@test "install deploys to the game folder and the prefix Heroic uses" {
    install_heroic
    [ "$(cat "$GAME/dsoal-aldrv.dll")" == "fake OpenAL Soft 32" ]
    [ "$(cat "$PREFIX/drive_c/windows/syswow64/dsound.dll")" == "fake DSOAL dsound Win32" ]
    grep -q "dsoal-aldrv.dll" "$GAME/.eax-restore-manifest.txt"
}

@test "install adds WINEDLLOVERRIDES to the game's Heroic settings and keeps the rest" {
    install_heroic
    [ "$(jq -r --arg a "$HEROIC_ID" '.[$a].enviromentOptions[] | select(.key=="WINEDLLOVERRIDES") | .value' "$CONF")" == "dsound=n,b" ]
    [ "$(jq -r --arg a "$HEROIC_ID" '.[$a].enviromentOptions[] | select(.key=="FOO") | .value' "$CONF")" == "1" ]
    [ "$(jq -r --arg a "$HEROIC_ID" '.[$a].winePrefix' "$CONF")" == "$PREFIX" ]
    grep -q "^LAUNCHER:heroic" "$GAME/.eax-restore-manifest.txt"
}

@test "install keeps a one-time copy of Heroic's settings, and uninstall removes it" {
    cp "$CONF" "$BATS_TEST_TMPDIR/conf.orig"
    install_heroic
    cmp "$CONF.eax-restore.bak" "$BATS_TEST_TMPDIR/conf.orig"
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    [ ! -e "$CONF.eax-restore.bak" ]
}

@test "uninstall restores the game, the prefix and Heroic's settings byte for byte" {
    snapshot "$BATS_TEST_TMPDIR/before"
    install_heroic
    heroic_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -25 "$OUT"; false; }
}

@test "uninstall removes only the override and keeps the player's other variables" {
    install_heroic
    heroic_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(jq -r --arg a "$HEROIC_ID" '[.[$a].enviromentOptions[].key] | join(",")' "$CONF")" == "FOO" ]
}

@test "EAX_RESTORE_DSOAL_LOG turns DSOAL logging on at level 4 in Heroic's settings, and uninstall takes it out" {
    EAX_RESTORE_DSOAL_LOG=1 install_heroic
    [ "$(jq -r --arg a "$HEROIC_ID" '.[$a].enviromentOptions[] | select(.key=="DSOAL_LOGLEVEL") | .value' "$CONF")" == "4" ]
    [ "$(jq -r --arg a "$HEROIC_ID" '.[$a].enviromentOptions[] | select(.key=="DSOAL_LOGFILE") | .value' "$CONF")" == "Z:$GAME/dsoal.log" ]
    [ "$(jq -r --arg a "$HEROIC_ID" '.[$a].enviromentOptions[] | select(.key=="ALSOFT_LOGLEVEL") | .value' "$CONF")" == "3" ]
    [ "$(jq -r --arg a "$HEROIC_ID" '.[$a].enviromentOptions[] | select(.key=="ALSOFT_LOGFILE") | .value' "$CONF")" == "Z:$GAME/openal.log" ]
    grep -q "Full DSOAL logging is on" "$OUT"
    heroic_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(jq -r --arg a "$HEROIC_ID" '[.[$a].enviromentOptions[] | select(.key|test("^(DSOAL|ALSOFT)_LOG"))] | length' "$CONF")" == "0" ]
}

@test "without EAX_RESTORE_DSOAL_LOG nothing about DSOAL logging is set" {
    install_heroic
    [ "$(jq -r --arg a "$HEROIC_ID" '[.[$a].enviromentOptions[] | select(.key|test("^(DSOAL|ALSOFT)_LOG"))] | length' "$CONF")" == "0" ]
}

# An install that lost its LAUNCHER: line, with the sound log on: what an
# uninstall can only find by looking in Heroic's settings.
install_unrecorded() {
    EAX_RESTORE_DSOAL_LOG=1 install_heroic
    sed -i '/^LAUNCHER:/d' "$GAME/.eax-restore-manifest.txt"
}

uninstall_heroic() {
    heroic_uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
}

heroic_keys() {
    jq -r --arg a "$HEROIC_ID" '[.[$a].enviromentOptions[].key] | join(",")' "$CONF"
}

@test "uninstall removes an unrecorded override and the sound log" {
    install_unrecorded
    rm "$GAME"/dsound.dll.bak.*
    uninstall_heroic
    [ "$(heroic_keys)" == "FOO" ] || { tail -30 "$OUT"; false; }
}

@test "uninstall keeps the sound log when asked, even with the override coming out" {
    EAX_RESTORE_DSOAL_LOG=1 install_heroic
    # Every default, but No to turning the log off.
    answers "$BATS_TEST_TMPDIR/un" u 1 "" "" "" "" n ""
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(heroic_keys | tr , '\n' | sort | paste -sd,)" == "ALSOFT_LOGFILE,ALSOFT_LOGLEVEL,DSOAL_LOGFILE,DSOAL_LOGLEVEL,FOO" ] \
        || { heroic_keys; tail -40 "$OUT"; false; }
}

@test "uninstall leaves an unrecorded override when the game's own DLL goes back" {
    install_unrecorded
    uninstall_heroic
    [ "$(heroic_keys)" == "FOO,WINEDLLOVERRIDES" ] || { tail -30 "$OUT"; false; }
}
