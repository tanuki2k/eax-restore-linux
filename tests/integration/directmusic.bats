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
    answers "$BATS_TEST_TMPDIR/in" m "" "$GAME" "" "" "" "" "" "" "" "" "" "" n "" "" "" "" "" "" "" "" y 1 "" "" ""
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -40 "$OUT"; false; }
}

@test "the install offers DirectMusic and installs its parts, never dsound" {
    install_with_directmusic
    grep -q "Install DirectMusic?" "$OUT"
    # The summary of choices lists it beside VC++, not among the advanced tweaks.
    sed -E 's/\x1b\[[0-9;]*m//g' "$OUT" | grep -qE "DirectMusic: +Install$"
    grep -qE "^protontricks 424242 -q dmband dmcompos dmime dmloader dmscript dmstyle dmsynth dmusic dmusic32 dswave$" "$STUB_LOG"
    ! grep -qE "protontricks .* (dsound|directmusic)( |$)" "$STUB_LOG"
    [ -f "$DM" ]
}

@test "a prefix that already has DirectMusic isn't asked about it or touched" {
    mkdir -p "$(dirname "$DM")"; echo "native dmusic" > "$DM"
    install_with_directmusic
    ! grep -q "Install DirectMusic?" "$OUT"
    sed -E 's/\x1b\[[0-9;]*m//g' "$OUT" | grep -qE "DirectMusic: +Already in the prefix$"
    ! grep -qE "protontricks .* dmband" "$STUB_LOG"
    [ "$(cat "$DM")" == "native dmusic" ]
}

@test "uninstall leaves DirectMusic in the prefix" {
    install_with_directmusic
    uninstall_profile_answers "$BATS_TEST_TMPDIR/un"
    run_script "$BATS_TEST_TMPDIR/un"
    grep -q "UNINSTALL COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    [ -f "$DM" ]
    ! grep -qi directmusic "$GAME/.eax-restore-manifest.txt"
}

@test "a game that doesn't list it can still opt in, and isn't asked otherwise" {
    DB_FILE="$REPO_ROOT/tests/fixtures/game-database.json"
    profile_install_answers "$BATS_TEST_TMPDIR/in"
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -40 "$OUT"; false; }
    ! grep -q "Install DirectMusic?" "$OUT"
    sed -E 's/\x1b\[[0-9;]*m//g' "$OUT" | grep -qE "DirectMusic: +Skip$"
    ! grep -q "dmband" "$STUB_LOG"

    # Yes to the advanced tweaks, then No to EAX Unified and the limits, Yes to DirectMusic.
    make_profile_world
    answers "$BATS_TEST_TMPDIR/in" m "" "$GAME" "" "" "" "" "" "" "" "" "" "" "" n "" "" "" y "" "" y "" "" "" "" "" y 1 "" "" ""
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -40 "$OUT"; false; }
    grep -q "Install DirectMusic?" "$OUT"
    grep -qE "^protontricks 424242 -q dmband .* dswave$" "$STUB_LOG"
}

@test "an OpenAL Soft install also gets dsound, as there's no DSOAL to take its place" {
    make_world
    DB_FILE="$BATS_TEST_TMPDIR/openal-db.json"
    jq '.games[0] |= (del(.game_config) | .eax.api = "openal" | .install = {tweaks: ["directmusic"]})' \
        "$REPO_ROOT/tests/fixtures/game-database.json" > "$DB_FILE"
    answers "$BATS_TEST_TMPDIR/in" m "" "$GAME" "" "" "" "" "" "" "" "" "" "" n "" "" "" "" "" "" "" "" ""
    run_script "$BATS_TEST_TMPDIR/in"
    grep -q "INSTALLATION COMPLETE" "$OUT" || { tail -40 "$OUT"; false; }
    grep -q "Install DirectMusic?" "$OUT"
    grep -qE "^protontricks 424242 -q dmband dmcompos dmime dmloader dmscript dmstyle dmsynth dmusic dmusic32 dswave dsound$" "$STUB_LOG"
}

# ---- Tools → Music install (EAX_RESTORE_ACTION=directmusic)

directmusic_tool() {
    answers "$BATS_TEST_TMPDIR/tool" "" "" "" "" "" ""
    EAX_RESTORE_ACTION=directmusic EAX_RESTORE_GAME_DIR="$GAME" run_script "$BATS_TEST_TMPDIR/tool"
}

@test "the tool installs DirectMusic with dsound when the game has no DSOAL, and records nothing" {
    make_world
    directmusic_tool
    grep -q "DIRECTMUSIC INSTALL COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    grep -qE "^protontricks 424242 -q dmband dmcompos dmime dmloader dmscript dmstyle dmsynth dmusic dmusic32 dswave dsound$" "$STUB_LOG"
    [ ! -e "$GAME/.eax-restore-manifest.txt" ]
}

@test "the tool leaves dsound out when DSOAL is in the game's folder" {
    make_world
    echo "dsoal" > "$GAME/dsoal-aldrv.dll"
    directmusic_tool
    grep -q "DIRECTMUSIC INSTALL COMPLETE" "$OUT" || { tail -30 "$OUT"; false; }
    grep -qE "^protontricks 424242 -q dmband dmcompos dmime dmloader dmscript dmstyle dmsynth dmusic dmusic32 dswave$" "$STUB_LOG"
}

@test "the tool says so and changes nothing when the prefix already has DirectMusic" {
    make_world
    echo "native dsound" > "$PREFIX/drive_c/windows/syswow64/dsound.dll"
    echo "native dmusic" > "$PREFIX/drive_c/windows/syswow64/dmusic.dll"
    directmusic_tool
    sed -E 's/\x1b\[[0-9;]*m//g' "$OUT" | grep -q "DirectMusic is already in Test Game's prefix"
    ! grep -qE "protontricks .* dmband" "$STUB_LOG"
}

@test "the Tools menu lists it and [M] runs it" {
    make_world
    answers "$BATS_TEST_TMPDIR/tool" t m "" "$GAME" "" "" "" ""
    run_script "$BATS_TEST_TMPDIR/tool" || true
    sed -E 's/\x1b\[[0-9;]*m//g' "$OUT" | grep -q "\[M\]usic install (DirectMusic)"
    sed -E 's/\x1b\[[0-9;]*m//g' "$OUT" | grep -q -- "--- DIRECTMUSIC ---"
}
