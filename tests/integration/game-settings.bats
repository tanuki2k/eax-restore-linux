#!/usr/bin/env bats
# A game with a profile in the database: the install changes its own config
# files (audio setting on request, optional ones picked), the manifest records
# them, and uninstall puts them back.

load env

plain() { sed 's/\x1b\[[0-9;]*m//g' "$OUT"; }

setup() {
    [ -x "$REPO_ROOT/dist/eax-restore-linux.sh" ] || skip "run ./build.sh first"
    make_profile_world
}

install_profile() {
    profile_install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
}

@test "a typed path asks to continue with the game, and No installs nothing" {
    # main menu back from the No, then quit
    answers "$BATS_TEST_TMPDIR/in" m "" "$GAME" "" "" "" n q
    run_script "$BATS_TEST_TMPDIR/in"
    plain | grep -q "Continue with this game?" || { tail -30 "$OUT"; false; }
    [ ! -e "$GAME/.eax-restore-manifest.txt" ]
    [ "$(cat "$GAME/dsound.dll")" == "original dsound" ]
}

@test "install applies the audio setting and the picked optional setting" {
    install_profile
    [ "$(config_get_ini Audio UseEAX)" == "1" ]
    [ "$(config_get_ini Audio Provider)" == "DSOUND" ]
    [ "$(config_get_ini Video SkipIntro)" == "1" ]
    [ "$(config_get_ini Video Width)" == "640" ]
}

config_get_ini() {
    awk -v sec="$1" -v key="$2" -F= '
        /^\[/ { s = $0; gsub(/[\[\]\r]/, "", s); insec = (s == sec); next }
        insec { k = $1; sub(/\r$/, "", $2); if (k == key) { print $2; exit } }' "$GAME/settings.ini"
}

@test "install keeps the file's CRLF line endings" {
    install_profile
    [ "$(grep -c $'\r$' "$GAME/settings.ini")" -eq "$(wc -l < "$GAME/settings.ini")" ]
}

@test "install records each change in the manifest with its old and new value" {
    install_profile
    grep -P "^CONFIG:audio\tEnable EAX effects\t.*settings.ini\tini\tAudio\tUseEAX\t0\t1$" "$GAME/.eax-restore-manifest.txt"
    grep -P "^CONFIG:optional\tSkip intro movies\t.*\tVideo\tSkipIntro\t__ABSENT__\t1$" "$GAME/.eax-restore-manifest.txt"
}

@test "install leaves the optional setting alone when none is picked" {
    profile_install_answers "$BATS_TEST_TMPDIR/in"
    # the "pick" answer becomes n (none), which means none in every version
    sed -i 's/^1$/n/' "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    [ "$(config_get_ini Audio UseEAX)" == "1" ]
    [ -z "$(config_get_ini Video SkipIntro)" ]
}

@test "uninstall puts the settings back and the whole tree is byte-identical" {
    snapshot "$BATS_TEST_TMPDIR/before"
    install_profile
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -25 "$OUT"; false; }
}

@test "uninstall reads a manifest written with an old format name" {
    snapshot "$BATS_TEST_TMPDIR/before"
    install_profile
    # What a dev build from before the formats were renamed wrote.
    sed -i -E $'/^CONFIG:/ s/\tini\t/\tflat_ini\t/' "$GAME/.eax-restore-manifest.txt"
    grep -q $'\tflat_ini\t' "$GAME/.eax-restore-manifest.txt"
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -25 "$OUT"; false; }
}

@test "uninstall can keep the settings while removing everything else" {
    install_profile
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un" n
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(config_get_ini Audio UseEAX)" == "1" ]
    [ "$(config_get_ini Video SkipIntro)" == "1" ]
    [ ! -e "$GAME/dsoal-aldrv.dll" ]
}

@test "uninstall puts back only the settings picked" {
    install_profile
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un" 2
    run_script "$BATS_TEST_TMPDIR/un"
    [ "$(config_get_ini Audio UseEAX)" == "1" ]
    [ -z "$(config_get_ini Video SkipIntro)" ]
}

# A file kept in two places (Brothers in Arms' bia.ini) with all_locations:
# both copies are changed, each recorded by its own path, and uninstall puts
# both back. Without the flag only the first copy changes.
two_copies_world() {
    local copy="$PREFIX/drive_c/users/steamuser/AppData/Roaming/Test"
    mkdir -p "$copy"
    cp "$GAME/settings.ini" "$copy/settings.ini"
    TWO="$copy/settings.ini"
    DB_FILE="$BATS_TEST_TMPDIR/db.json"
    jq --argjson all "$1" '.games[0].game_config.files["settings.ini"] |=
        (.locations += ["prefix_appdata:Test/settings.ini"] | if $all then .all_locations = true else . end)' \
        "$REPO_ROOT/tests/fixtures/game-database.json" > "$DB_FILE"
}

@test "all_locations changes every copy of the file and names each in the manifest" {
    two_copies_world true
    install_profile
    [ "$(config_get_ini Audio UseEAX)" == "1" ]
    grep -q '^UseEAX=1' "$TWO"
    grep -P "^CONFIG:audio\t.*\t$TWO\tini\tAudio\tUseEAX\t0\t1$" "$GAME/.eax-restore-manifest.txt"
}

@test "without all_locations only the first copy is changed" {
    two_copies_world false
    install_profile
    [ "$(config_get_ini Audio UseEAX)" == "1" ]
    grep -q '^UseEAX=0' "$TWO"
}

@test "uninstall puts every copy back" {
    two_copies_world true
    snapshot "$BATS_TEST_TMPDIR/before"
    install_profile
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -25 "$OUT"; false; }
}

@test "a later location is used when the first one doesn't exist" {
    two_copies_world false
    rm "$GAME/settings.ini"
    install_profile
    grep -q '^UseEAX=1' "$TWO"
}

@test "the settings screen names the file by its path, once per copy" {
    two_copies_world true
    install_profile
    [ "$(grep -c "Test Game/settings.ini" "$OUT")" -ge 1 ]
    grep -q "Roaming/Test/settings.ini" "$OUT"
}

# Tools → Game settings lists the audio and the optional settings in one tick
# list; the answers are the gate's "Continue?", the numbers to keep on, and the
# final "Proceed?".
@test "Tools → Game settings turns the audio setting off and on again" {
    install_profile
    answers "$BATS_TEST_TMPDIR/off" y 2 y
    EAX_RESTORE_ACTION=game-settings EAX_RESTORE_GAME_DIR="$GAME" run_script "$BATS_TEST_TMPDIR/off"
    plain | grep -q "Enable EAX effects (Active)" || { tail -40 "$OUT"; false; }
    [ "$(config_get_ini Audio UseEAX)" == "0" ]
    [ "$(config_get_ini Video SkipIntro)" == "1" ]
    ! grep -q "^CONFIG:audio" "$GAME/.eax-restore-manifest.txt"
    answers "$BATS_TEST_TMPDIR/on" y "1 2" y
    EAX_RESTORE_ACTION=game-settings EAX_RESTORE_GAME_DIR="$GAME" run_script "$BATS_TEST_TMPDIR/on"
    [ "$(config_get_ini Audio UseEAX)" == "1" ]
    grep -P "^CONFIG:audio\tEnable EAX effects\t.*\tAudio\tUseEAX\t0\t1$" "$GAME/.eax-restore-manifest.txt"
}

@test "the old optional-settings action name still opens Game settings" {
    install_profile
    answers "$BATS_TEST_TMPDIR/in" n
    EAX_RESTORE_ACTION=optional-settings EAX_RESTORE_GAME_DIR="$GAME" run_script "$BATS_TEST_TMPDIR/in"
    plain | grep -q "GAME SETTINGS"
    ! plain | grep -q "Continue with this game?"
}

# $1: what the fixture's settings.ini is replaced with before uninstall.
created_config_world() {
    rm "$GAME/settings.ini"
    jq '.games[0].game_config.files["settings.ini"].if_missing = "create"' "$DB_FILE" > "$BATS_TEST_TMPDIR/create-db.json"
    DB_FILE="$BATS_TEST_TMPDIR/create-db.json"
}

@test "uninstall removes a config file the install created" {
    created_config_world
    snapshot "$BATS_TEST_TMPDIR/before"
    install_profile
    [ -f "$GAME/settings.ini" ]
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -25 "$OUT"; false; }
    [ "$(plain | grep -c "isn't one of the files")" -eq 0 ]
}

@test "a reinstall still knows it created the config file, and uninstall keeps one the game added to" {
    created_config_world
    install_profile
    install_profile
    grep -qxF "$GAME/settings.ini" "$GAME/.eax-restore-manifest.txt"
    printf 'Added=1\n' >> "$GAME/settings.ini"
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    grep -q '^Added=1' "$GAME/settings.ini" || { tail -25 "$OUT"; false; }
    grep -q "uninstalled" "$GAME/.eax-restore-manifest.txt"
}
