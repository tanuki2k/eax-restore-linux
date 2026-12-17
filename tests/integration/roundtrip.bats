#!/usr/bin/env bats
# Installs into a fake Steam world with the real built script, then checks the
# result; the uninstall half is in the same file.

load env

setup() {
    [ -x "$REPO_ROOT/dist/eax-restore-linux.sh" ] || skip "run ./build.sh first"
    make_world
}

@test "install deploys DSOAL to the game folder and prefix, with a manifest" {
    install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    [ "$(cat "$GAME/dsoal-aldrv.dll")" == "fake OpenAL Soft 32" ]
    [ "$(cat "$GAME/dsound.dll")" == "fake DSOAL dsound Win32" ]
    ls "$GAME"/dsound.dll.bak.* >/dev/null
    [ "$(cat "$PREFIX/drive_c/windows/syswow64/dsound.dll")" == "fake DSOAL dsound Win32" ]
    [ -f "$GAME/.eax-restore-manifest.txt" ]
    grep -q "dsoal-aldrv.dll" "$GAME/.eax-restore-manifest.txt"
}

@test "install writes the DLL override into Steam's launch options" {
    install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q 'LaunchOptions.*WINEDLLOVERRIDES=\\"dsound=n,b\\" %command%' "$STEAM/userdata/1/config/localconfig.vdf" || { tail -30 "$OUT"; false; }
    grep -q '^LAUNCHER:' "$GAME/.eax-restore-manifest.txt"
}

@test "uninstall puts every file back exactly as it was before the install" {
    snapshot "$BATS_TEST_TMPDIR/before"
    install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    snapshot "$BATS_TEST_TMPDIR/installed"
    ! diff -q "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/installed" >/dev/null   # the install did something
    uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -20 "$OUT"; false; }
}

@test "uninstall leaves the 'uninstalled' marker and no backups behind" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    grep -q "uninstalled" "$GAME/.eax-restore-manifest.txt"
    ! ls "$GAME"/*.bak.* 2>/dev/null
}

@test "a 64-bit game gets the Win64 builds, in the game folder and system32" {
    cp "$REPO_ROOT/tests/fixtures/pe64.exe" "$GAME/game.exe"
    install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "Detected Architecture: 64-bit" <(sed 's/\x1b\[[0-9;]*m//g' "$OUT") || { tail -30 "$OUT"; false; }
    [ "$(cat "$GAME/dsound.dll")" == "fake DSOAL dsound Win64" ]
    [ "$(cat "$GAME/dsoal-aldrv.dll")" == "fake OpenAL Soft 64" ]
    [ "$(cat "$PREFIX/drive_c/windows/system32/dsound.dll")" == "fake DSOAL dsound Win64" ]
}

@test "registry route: the override lands in the prefix's user.reg, not in Steam's options" {
    OVERRIDE_CHOICE=2 install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    grep -q '^"dsound"="native,builtin"$' "$PREFIX/user.reg"
    grep -q '^\[Software\\\\Wine\\\\DllOverrides\]' "$PREFIX/user.reg"
    grep -q '^REGISTRY:OVERRIDE:dsound' "$GAME/.eax-restore-manifest.txt"
    ! grep -q '^LAUNCHER:' "$GAME/.eax-restore-manifest.txt"
    ! grep -q LaunchOptions "$STEAM/userdata/1/config/localconfig.vdf"
}

@test "registry route: uninstall takes the override out and restores the tree" {
    snapshot "$BATS_TEST_TMPDIR/before"
    OVERRIDE_CHOICE=2 install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q '"dsound"=' "$PREFIX/user.reg"
    uninstall_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    ! grep -q '"dsound"=' "$PREFIX/user.reg"
    snapshot "$BATS_TEST_TMPDIR/after"
    # user.reg keeps the emptied DllOverrides key, as regedit leaves it; the rest is identical
    diff <(grep -v 'pfx/user.reg' "$BATS_TEST_TMPDIR/before") <(grep -v 'pfx/user.reg' "$BATS_TEST_TMPDIR/after") || { tail -25 "$OUT"; false; }
}

@test "EAX_RESTORE_ANSWERS_FILE answers the prompts, # lines ignored" {
    install_answers "$BATS_TEST_TMPDIR/in"
    { echo "# unattended run"; cat "$BATS_TEST_TMPDIR/in"; } > "$BATS_TEST_TMPDIR/answers.txt"
    DB_FILE=""; echo '{"schema_version":3,"games":[]}' > "$BATS_TEST_TMPDIR/db.json"; DB_FILE="$BATS_TEST_TMPDIR/db.json"
    export EAX_RESTORE_GAME_DATABASE_FILE="$DB_FILE" EAX_RESTORE_ANSWERS_FILE="$BATS_TEST_TMPDIR/answers.txt"
    OUT="$BATS_TEST_TMPDIR/out.txt"
    ( cd "$BATS_TEST_TMPDIR" && timeout 120 "$REPO_ROOT/dist/eax-restore-linux.sh" < /dev/null > "$OUT" 2>&1 )
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    [ -f "$GAME/.eax-restore-manifest.txt" ]
}

@test "a partial uninstall leaves only the files it didn't touch in the manifest" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    n_before=$(grep -c '^/' "$GAME/.eax-restore-manifest.txt")
    # step 4: keep the first listed file, remove the rest
    answers "$BATS_TEST_TMPDIR/un" u 1 "" "" "" "^1" "" "" ""
    run_script "$BATS_TEST_TMPDIR/un"
    grep -q "UNINSTALL COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    [ "$(grep -c '^/' "$GAME/.eax-restore-manifest.txt")" -eq 1 ]
    ! grep -q "^# EAX Restore: uninstalled" "$GAME/.eax-restore-manifest.txt"
    # every path still listed is still there, and not one that was restored
    while IFS= read -r p; do [ -e "$p" ]; done < <(grep '^/' "$GAME/.eax-restore-manifest.txt")
    [ "$n_before" -gt 1 ]
}

@test "uninstall skips a manifest line that isn't one of the script's files" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    mkdir -p "$HOME/precious"; echo keep > "$HOME/precious/note.txt"
    echo "$HOME/precious" >> "$GAME/.eax-restore-manifest.txt"
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    [ -f "$HOME/precious/note.txt" ]
    grep -q "because it isn.t one of the files this script installed" "$OUT"
}

@test "uninstall skips a script-named file that lives outside the game folder and prefix" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    mkdir -p "$HOME/OtherGame"; echo theirs > "$HOME/OtherGame/dsound.dll"
    echo "$HOME/OtherGame/dsound.dll" >> "$GAME/.eax-restore-manifest.txt"
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    [ "$(cat "$HOME/OtherGame/dsound.dll")" == "theirs" ]
    grep -q "because it isn.t one of the files this script installed" "$OUT"
}

@test "a reinstall with no run log leaves no set-aside manifest behind" {
    # EAX_RESTORE_NO_LOG is on in these tests; the .prev copy used to stay.
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    install_answers "$BATS_TEST_TMPDIR/in2"; run_script "$BATS_TEST_TMPDIR/in2"
    grep -q 'INSTALLATION COMPLETE' "$OUT" || { tail -30 "$OUT"; false; }
    [ ! -e "$GAME/.eax-restore-manifest.txt.prev" ]
}

@test "a reinstall with the registry keeps the launcher record, and uninstall restores the tree" {
    # The fake builds carry the marks a reinstall knows its own files by;
    # without them it backs them up as the game's own.
    local dll
    while IFS= read -r dll; do echo 'DSOAL OpenAL Soft' >> "$dll"; done \
        < <(find "$HOME/.local/share/eax-restore-linux" -name '*.dll')
    snapshot "$BATS_TEST_TMPDIR/before"
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    OVERRIDE_CHOICE=2 install_answers "$BATS_TEST_TMPDIR/in2"; run_script "$BATS_TEST_TMPDIR/in2"
    grep -q 'INSTALLATION COMPLETE' "$OUT" || { tail -30 "$OUT"; false; }
    [ "$(grep -c '^LAUNCHER:steam' "$GAME/.eax-restore-manifest.txt")" -eq 1 ]
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    ! grep -q '"dsound"=' "$PREFIX/user.reg"
    diff <(grep -v 'pfx/user.reg' "$BATS_TEST_TMPDIR/before") <(grep -v 'pfx/user.reg' "$BATS_TEST_TMPDIR/after") || { tail -25 "$OUT"; false; }
}

@test "a reinstall keeps the registry record of the last install" {
    OVERRIDE_CHOICE=2 install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    grep -q '^REGISTRY:OVERRIDE:dsound' "$GAME/.eax-restore-manifest.txt"
    # same install again, this time with the launcher override
    install_answers "$BATS_TEST_TMPDIR/in2"; run_script "$BATS_TEST_TMPDIR/in2"
    grep -q 'INSTALLATION COMPLETE' "$OUT" || { tail -30 "$OUT"; false; }
    grep -q '^REGISTRY:OVERRIDE:dsound' "$GAME/.eax-restore-manifest.txt"
    [ "$(grep -c '^REGISTRY:OVERRIDE:dsound' "$GAME/.eax-restore-manifest.txt")" -eq 1 ]
}

@test "uninstall drops manifest lines for files that are already gone and still finishes" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    rm -f "$GAME/dsound.dll"          # the player deleted one by hand
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    grep -q "UNINSTALL COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    grep -q "^# EAX Restore: uninstalled" "$GAME/.eax-restore-manifest.txt"
}

# Two builds side by side in one install, as in Steam's AvP Classic 2000
# (bin/ and bin_Crossplay/): the profile's game_root: extra_exe_folders put
# the files in both, and uninstall takes them out of both.
make_side_by_side_world() {
    ROOT="$GAME"
    mkdir -p "$ROOT/bin" "$ROOT/bin_Crossplay"
    mv "$ROOT/game.exe" "$ROOT/bin/game.exe"; mv "$ROOT/dsound.dll" "$ROOT/bin/dsound.dll"
    cp "$ROOT/bin/game.exe" "$ROOT/bin_Crossplay/game.exe"
    GAME="$ROOT/bin"
    DB_FILE="$BATS_TEST_TMPDIR/side-db.json"
    printf '{"schema_version":3,"games":[{"id":"t","name":"Test Game","exe":"game.exe","stores":{"steam":{"id":%s,"extra_exe_folders":["game_root:bin","game_root:bin_Crossplay"]}},"eax":{"api":"directsound3d","versions":["1.0"]}}]}' "$APPID" > "$DB_FILE"
}

@test "side-by-side builds: both folders get the files, and uninstall restores the tree" {
    make_side_by_side_world
    snapshot "$BATS_TEST_TMPDIR/before"
    install_answers "$BATS_TEST_TMPDIR/in"; echo "" >> "$BATS_TEST_TMPDIR/in"
    sed -i '6a\\' "$BATS_TEST_TMPDIR/in"   # "Continue with this game?"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -40 "$OUT"; false; }
    [ "$(cat "$ROOT/bin/dsound.dll")" == "fake DSOAL dsound Win32" ]
    [ "$(cat "$ROOT/bin_Crossplay/dsound.dll")" == "fake DSOAL dsound Win32" ]
    [ "$(cat "$ROOT/bin_Crossplay/dsoal-aldrv.dll")" == "fake OpenAL Soft 32" ]
    grep -qF "$ROOT/bin_Crossplay/dsound.dll" "$ROOT/bin/.eax-restore-manifest.txt"
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after" || { tail -20 "$OUT"; false; }
}

@test "EAX_RESTORE_DSOAL_LOG adds the log variables to Steam's launch options, and a reinstall and an uninstall keep everything straight" {
    VDF="$STEAM/userdata/1/config/localconfig.vdf"
    install_answers "$BATS_TEST_TMPDIR/in"
    EAX_RESTORE_DSOAL_LOG=1 run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    grep -q 'DSOAL_LOGLEVEL=4' "$VDF" || { tail -30 "$OUT"; false; }
    grep -q 'ALSOFT_LOGLEVEL=3' "$VDF"
    grep -q 'WINEDLLOVERRIDES=\\"dsound=n,b\\"' "$VDF"
    # the manifest holds the override alone, so uninstall can still match it
    ! grep -q '_LOG' "$GAME/.eax-restore-manifest.txt"
    install_answers "$BATS_TEST_TMPDIR/in2"
    EAX_RESTORE_DSOAL_LOG=1 run_script "$BATS_TEST_TMPDIR/in2"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    [ "$(grep -o 'DSOAL_LOGLEVEL' "$VDF" | wc -l)" -eq 1 ]
    [ "$(grep -o 'ALSOFT_LOGLEVEL' "$VDF" | wc -l)" -eq 1 ]
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    ! grep -q 'LaunchOptions' "$VDF"
}

@test "EAX_RESTORE_DSOAL_LOG also works when the DLL override goes in the registry" {
    VDF="$STEAM/userdata/1/config/localconfig.vdf"
    OVERRIDE_CHOICE=2 install_answers "$BATS_TEST_TMPDIR/in"
    EAX_RESTORE_DSOAL_LOG=1 run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    grep -q 'DSOAL_LOGLEVEL=4' "$VDF"
    ! grep -q 'WINEDLLOVERRIDES' "$VDF"
    grep -q "Turning on sound logging" "$OUT"
}

@test "uninstall leaves a file a game update replaced, and keeps its backup" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    printf 'updated by the game\n' > "$GAME/dsound.dll"
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un"
    [ "$(cat "$GAME/dsound.dll")" == "updated by the game" ] || { tail -30 "$OUT"; false; }
    [ "$(cat "$GAME"/dsound.dll.bak.*)" == "original dsound" ]
    [ ! -e "$GAME/dsoal-aldrv.dll" ]
    grep -q "uninstalled" "$GAME/.eax-restore-manifest.txt"
}

@test "uninstall asks again when the file answer makes no sense" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    answers "$BATS_TEST_TMPDIR/un" u 1 "" "" "" nope y "" ""
    run_script "$BATS_TEST_TMPDIR/un"
    grep -q "not a valid option" "$OUT" || { tail -30 "$OUT"; false; }
    [ ! -e "$GAME/dsoal-aldrv.dll" ]
}

@test "uninstall marks a record done when only restored files are left on it" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    # What an uninstall leaves once the other game sharing the prefix is gone:
    # a line whose file is the original again.
    printf 'wine original\n' > "$PREFIX/drive_c/windows/syswow64/dsound.dll"
    rm "$PREFIX"/drive_c/windows/syswow64/dsound.dll.bak.* 2>/dev/null || true
    printf '%s\n' '# EAX Restore manifest, format 2' "$PREFIX/drive_c/windows/syswow64/dsound.dll" > "$GAME/.eax-restore-manifest.txt"
    answers "$BATS_TEST_TMPDIR/un" u 1 "" "" "" "" ""
    run_script "$BATS_TEST_TMPDIR/un" || true
    head -n 1 "$GAME/.eax-restore-manifest.txt" | grep -q uninstalled || { tail -30 "$OUT"; false; }
    [ "$(cat "$PREFIX/drive_c/windows/syswow64/dsound.dll")" == "wine original" ]
}

@test "uninstall names every game sharing the prefix, with the grammar to match" {
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    local g
    for g in "Other One" "Other Two"; do
        mkdir -p "$STEAM/steamapps/common/$g"
        printf '%s\n' "$STEAM/steamapps/common/$g/dsound.dll" "$PREFIX/drive_c/windows/syswow64/dsound.dll" \
            > "$STEAM/steamapps/common/$g/.eax-restore-manifest.txt"
    done
    uninstall_answers "$BATS_TEST_TMPDIR/un"; run_script "$BATS_TEST_TMPDIR/un" || true
    sed 's/\x1b\[[0-9;]*m//g' "$OUT" | tr '\n' ' ' | tr -s ' ' | grep -q "Other One and Other Two also use this prefix" || { tail -40 "$OUT"; false; }
    [ -f "$PREFIX/drive_c/windows/syswow64/dsound.dll" ]
    [ ! -e "$GAME/dsoal-aldrv.dll" ]
}

@test "a reinstall that can't set the last record aside stops before it changes anything" {
    command -v flock >/dev/null 2>&1 || skip "flock isn't installed"
    install_answers "$BATS_TEST_TMPDIR/in"; run_script "$BATS_TEST_TMPDIR/in"
    # A set-aside copy another run still holds.
    echo VCRUN > "$GAME/.eax-restore-manifest.txt.prev"
    exec {held}<"$GAME/.eax-restore-manifest.txt.prev"; flock -n "$held"
    snapshot "$BATS_TEST_TMPDIR/before"; : > "$STUB_LOG"
    run_script "$BATS_TEST_TMPDIR/in" || true
    exec {held}<&-
    grep -q "couldn't save a copy" "$OUT" || { tail -30 "$OUT"; false; }
    [ "$(grep -c 'openal' "$STUB_LOG")" -eq 0 ] || { cat "$STUB_LOG"; false; }
    snapshot "$BATS_TEST_TMPDIR/after"
    diff "$BATS_TEST_TMPDIR/before" "$BATS_TEST_TMPDIR/after"
}
