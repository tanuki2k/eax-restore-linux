#!/usr/bin/env bats
# The run log's helpers.

load ../helpers

setup() {
    load_script_functions
    load_src game-database detection cache
    use_temp_home
    # logging.sh also starts the run log when sourced, so take just log_cmd.
    source <(sed -n '/^log_cmd()/,/^}/p' "$REPO_ROOT/src/logging.sh")
}

@test "log_cmd: shows \$HOME as ~ and leaves a backslash alone" {
    EAX_LOG_FILE="$BATS_TEST_TMPDIR/run.log"
    log_cmd "regedit $HOME/My\\new Game/x.reg"
    grep -qF 'regedit ~/My\new Game/x.reg' "$EAX_LOG_FILE"
}

@test "end_run_log_for_restart: does nothing when there is no run log" {
    source <(sed -n '/^end_run_log_for_restart()/,/^}/p' "$REPO_ROOT/src/logging.sh")
    run end_run_log_for_restart
    [ "$status" -eq 0 ]
}

# write_log_header also starts the run log when sourced, so take just the
# function. It reads the same IRORI_HOME terms as irori_roots, which runs later.
@test "write_log_header: reports a relocated IRORI_HOME for Irori" {
    source <(sed -n '/^write_log_header()/,/^}/p' "$REPO_ROOT/src/logging.sh")
    mkdir -p "$BATS_TEST_TMPDIR/relocated/config"
    IRORI_HOME="$BATS_TEST_TMPDIR/relocated"
    EAX_LOG_FILE="$BATS_TEST_TMPDIR/run.log"
    SCRIPT_VERSION="test" SCRIPT_DATE="test"
    write_log_header
    grep -qE 'Irori install:[[:space:]]+relocated' "$EAX_LOG_FILE"
}

@test "write_log_header: ignores a relative IRORI_HOME for Irori" {
    source <(sed -n '/^write_log_header()/,/^}/p' "$REPO_ROOT/src/logging.sh")
    IRORI_HOME="relative/path"
    EAX_LOG_FILE="$BATS_TEST_TMPDIR/run.log"
    SCRIPT_VERSION="test" SCRIPT_DATE="test"
    write_log_header
    grep -qE 'Irori install:[[:space:]]+not found' "$EAX_LOG_FILE"
}

@test "write_log_summary: names Irori as an Irori game's launcher" {
    source <(sed -n '/^write_log_summary()/,/^}/p' "$REPO_ROOT/src/logging.sh")
    LAUNCHER_TYPE=3 IRORI_GAME_ID=100 EAX_LOG_FILE="$BATS_TEST_TMPDIR/run.log"
    write_log_summary 0
    grep -qE '^Launcher:[[:space:]]+Irori \(app 100\)$' "$EAX_LOG_FILE"
}
