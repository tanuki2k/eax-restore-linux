#!/usr/bin/env bats
# A game whose profile lists the "directmusic" tweak: the install offers
# Microsoft's DirectMusic (without winetricks' dsound, which the audio fix
# replaces) and leaves it in the prefix on an uninstall.

load env

setup() {
    [ -x "$REPO_ROOT/dist/eax-restore-linux.sh" ] || skip "run ./build.sh first"
    make_profile_world
    DB_FILE="$BATS_TEST_TMPDIR/db.json"
    jq '(.games[] | select(.name == "Test Game") | .install) = {tweaks: ["directmusic"]}' \
        "$REPO_ROOT/tests/fixtures/game-database.json" > "$DB_FILE"
    DM="$PREFIX/drive_c/windows/syswow64/dmusic.dll"
}

# The answers of a profile install, with Enter for DirectMusic's question.
install_with_directmusic() {
    answers "$BATS_TEST_TMPDIR/in" m "" "$GAME" "" "" "" "" "" "" "" "" "" n "" "" "" "" "" "" "" "" y 1 "" "" ""
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -40 "$OUT"; false; }
}

@test "the install offers DirectMusic and installs its parts, never dsound" {
    install_with_directmusic
    grep -q "Install DirectMusic?" "$OUT"
    grep -qE "^protontricks 424242 -q dmband dmcompos dmime dmloader dmscript dmstyle dmsynth dmusic dmusic32 dswave$" "$STUB_LOG"
    ! grep -qE "protontricks .* (dsound|directmusic)( |$)" "$STUB_LOG"
    [ -f "$DM" ]
}

@test "a prefix that already has DirectMusic is left as it is" {
    mkdir -p "$(dirname "$DM")"; echo "native dmusic" > "$DM"
    install_with_directmusic
    grep -q "DirectMusic is already in" "$OUT"
    ! grep -qE "protontricks .* dmband" "$STUB_LOG"
}

@test "uninstall leaves DirectMusic in the prefix" {
    install_with_directmusic
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    grep -q "UNINSTALL COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    [ -f "$DM" ]
    ! grep -qi directmusic "$GAME/.eax-restore-manifest.txt"
}
