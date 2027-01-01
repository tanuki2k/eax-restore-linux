#!/usr/bin/env bats
# Launch-option text handling (WINEDLLOVERRIDES merge, DSOAL log variables),
# Steam localconfig.vdf, Heroic GamesConfig and Irori DLL overrides editing.

load ../helpers

setup() {
    load_script_functions
    # launcher_override_target names an Irori game's settings file the way
    # detection.sh's irori_sanitize does.
    load_src detection
    F="$BATS_TEST_TMPDIR/file"
}

# ---- merge_dll_override ----------------------------------------------------

@test "merge_dll_override: empty list gets just the rule" {
    [ "$(merge_dll_override "" dsound)" == "dsound=n,b" ]
}

@test "merge_dll_override: keeps other rules and appends ours" {
    [ "$(merge_dll_override "winmm=n,b" dsound)" == "winmm=n,b;dsound=n,b" ]
}

@test "merge_dll_override: replaces an earlier rule for the same DLL, any case" {
    [ "$(merge_dll_override "DSOUND=n;winmm=n" dsound)" == "winmm=n;dsound=n,b" ]
}

@test "merge_dll_override: drops the DLL from a grouped rule, keeps the rest" {
    [ "$(merge_dll_override "dsound,winmm=n,b" dsound)" == "winmm=n,b;dsound=n,b" ]
}

@test "merge_dll_override: a comma list adds one rule for each DLL" {
    [ "$(merge_dll_override "d3d9=n;winmm=b" dsound,winmm)" == "d3d9=n;dsound=n,b;winmm=n,b" ]
}

# ---- launch_options_with_override ------------------------------------------

@test "launch options: a comma list into empty options" {
    [ "$(launch_options_with_override "" dsound,winmm)" == 'WINEDLLOVERRIDES="dsound=n,b;winmm=n,b" %command%' ]
}

@test "launch options: empty becomes override plus %command%" {
    [ "$(launch_options_with_override "" dsound)" == 'WINEDLLOVERRIDES="dsound=n,b" %command%' ]
}

@test "launch options: existing %command% line keeps its other parts" {
    [ "$(launch_options_with_override 'FOO=1 %command% -windowed' dsound)" \
        == 'WINEDLLOVERRIDES="dsound=n,b" FOO=1 %command% -windowed' ]
}

@test "launch options: bare arguments are moved after %command%" {
    [ "$(launch_options_with_override '-windowed' dsound)" == 'WINEDLLOVERRIDES="dsound=n,b" %command% -windowed' ]
}

@test "launch options: merges into a quoted WINEDLLOVERRIDES in place" {
    [ "$(launch_options_with_override 'A=1 WINEDLLOVERRIDES="winmm=n" %command%' dsound)" \
        == 'A=1 WINEDLLOVERRIDES="winmm=n;dsound=n,b" %command%' ]
}

@test "launch options: merges into an unquoted WINEDLLOVERRIDES" {
    [ "$(launch_options_with_override 'WINEDLLOVERRIDES=winmm=n %command%' dsound)" \
        == 'WINEDLLOVERRIDES="winmm=n;dsound=n,b" %command%' ]
}

# ---- DSOAL log variables ---------------------------------------------------

@test "dsoal log: added right before %command%" {
    [ "$(launch_options_with_dsoal_log 'A=1 %command%' 3 'Z:/g/dsoal.log')" \
        == 'A=1 DSOAL_LOGLEVEL=3 DSOAL_LOGFILE="Z:/g/dsoal.log" %command%' ]
}

@test "dsoal log: empty options get %command% added" {
    [ "$(launch_options_with_dsoal_log '' 1 'Z:/x')" == 'DSOAL_LOGLEVEL=1 DSOAL_LOGFILE="Z:/x" %command%' ]
}

@test "dsoal log: replaces earlier variables rather than duplicating" {
    local once twice
    once="$(launch_options_with_dsoal_log 'A=1 %command%' 1 'Z:/x')"
    twice="$(launch_options_with_dsoal_log "$once" 2 'Z:/y')"
    [ "$twice" == 'A=1 DSOAL_LOGLEVEL=2 DSOAL_LOGFILE="Z:/y" %command%' ]
}

@test "dsoal log: removing handles bare, double- and single-quoted values" {
    [ "$(launch_options_without_dsoal_log "DSOAL_LOGLEVEL=1 DSOAL_LOGFILE='a b' X=1 %command%")" == 'X=1 %command%' ]
    [ "$(launch_options_without_dsoal_log 'X=1 DSOAL_LOGFILE="a b" %command%')" == 'X=1 %command%' ]
}

@test "dsoal log: add then remove restores the original options" {
    local orig='WINEDLLOVERRIDES="dsound=n,b" %command% -x'
    [ "$(launch_options_without_dsoal_log "$(launch_options_with_dsoal_log "$orig" 3 'Z:/g/dsoal.log')")" == "$orig" ]
}

@test "sound log: DSOAL and OpenAL Soft variables are added together and removed together" {
    local orig='WINEDLLOVERRIDES="dsound=n,b" %command% -x' with
    with="$(launch_options_with_sound_log "$orig" 4 'Z:/g/dsoal.log' 3 'Z:/g/openal.log')"
    [ "$with" == 'WINEDLLOVERRIDES="dsound=n,b" DSOAL_LOGLEVEL=4 DSOAL_LOGFILE="Z:/g/dsoal.log" ALSOFT_LOGLEVEL=3 ALSOFT_LOGFILE="Z:/g/openal.log" %command% -x' ]
    [ "$(launch_options_without_dsoal_log "$with")" == "$orig" ]
}

@test "sound log: a blank DSOAL level leaves DSOAL's variables out" {
    [ "$(launch_options_with_sound_log '' '' 'Z:/x' 3 'Z:/g/openal.log')" == 'ALSOFT_LOGLEVEL=3 ALSOFT_LOGFILE="Z:/g/openal.log" %command%' ]
}

@test "sound log: values are read back per engine" {
    local o='DSOAL_LOGLEVEL=4 ALSOFT_LOGLEVEL=3 ALSOFT_LOGFILE="Z:/a b/openal.log" %command%'
    [ "$(launch_options_log_value "$o" DSOAL LEVEL)" == "4" ]
    [ "$(launch_options_log_value "$o" ALSOFT LEVEL)" == "3" ]
    [ "$(launch_options_log_value "$o" ALSOFT FILE)" == "Z:/a b/openal.log" ]
    [ -z "$(launch_options_log_value "$o" DSOAL FILE)" ]
}

# ---- launch_options_with_env / without_env (CPU thread limit) -------------

@test "env: added right before %command%, after the override" {
    [ "$(launch_options_with_env 'WINEDLLOVERRIDES="dsound=n,b" %command% -nointro' WINE_CPU_TOPOLOGY 8:0,1,2,3,4,5,6,7)" \
        == 'WINEDLLOVERRIDES="dsound=n,b" WINE_CPU_TOPOLOGY=8:0,1,2,3,4,5,6,7 %command% -nointro' ]
}

@test "env: empty options get %command%, bare arguments move after it" {
    [ "$(launch_options_with_env "" V 1)" == "V=1 %command%" ]
    [ "$(launch_options_with_env "-nointro" V 1)" == "V=1 %command% -nointro" ]
}

@test "env: replaces the variable rather than duplicating it, any quoting" {
    [ "$(launch_options_with_env 'V=0 %command%' V 1)" == "V=1 %command%" ]
    [ "$(launch_options_with_env 'A=1 V="x y" %command%' V 1)" == "A=1 V=1 %command%" ]
    [ "$(launch_options_with_env "V='x' %command%" V 1)" == "V=1 %command%" ]
}

@test "env: removing leaves the other variables and arguments" {
    [ "$(launch_options_without_env 'A=1 V=2 %command% -x' V)" == "A=1 %command% -x" ]
    [ "$(launch_options_without_env 'VV=1 %command%' V)" == "VV=1 %command%" ]
}

@test "cpu_thread_count: what nproc says" {
    mkdir -p "$BATS_TEST_TMPDIR/bin"
    printf '#!/bin/sh\necho 16\n' > "$BATS_TEST_TMPDIR/bin/nproc"; chmod +x "$BATS_TEST_TMPDIR/bin/nproc"
    PATH="$BATS_TEST_TMPDIR/bin:$PATH" run cpu_thread_count
    [ "$output" == "16" ]
}

@test "dsoal log paths: Z: maps back to /, bare names sit in the game folder" {
    GAME_DIR=/games/x
    [ "$(dsoal_log_path_for_wine /games/x)" == "Z:/games/x/dsoal.log" ]
    [ "$(dsoal_log_path_for_linux 'Z:\games\x\dsoal.log')" == "/games/x/dsoal.log" ]
    [ "$(alsoft_log_path_for_wine /games/x)" == "Z:/games/x/openal.log" ]
    [ "$(dsoal_log_path_for_linux dsoal.log)" == "/games/x/dsoal.log" ]
}

# ---- Steam localconfig.vdf -------------------------------------------------

make_vdf() {
    printf '%s\n' \
        '"UserLocalConfigStore"' '{' \
        '	"Software"' '	{' '		"Valve"' '		{' '			"Steam"' '			{' '				"apps"' '				{' \
        '					"111"' '					{' '						"LaunchOptions"		"-old \"quoted\" C:\\dir"' '						"Playtime"		"5"' '					}' \
        '					"222"' '					{' '						"Playtime"		"7"' '					}' \
        '				}' '			}' '		}' '	}' \
        '	"apps"' '	{' '		"111"' '		{' '			"LaunchOptions"		"decoy"' '		}' '	}' \
        '}' > "$F"
}

@test "vdf: reads and unescapes the game's LaunchOptions" {
    make_vdf
    [ "$(vdf_get_launch_options "$F" 111)" == '-old "quoted" C:\dir' ]
}

@test "vdf: __ABSENT__ with a block but no options, __NOAPP__ with no block" {
    make_vdf
    [ "$(vdf_get_launch_options "$F" 222)" == "__ABSENT__" ]
    [ "$(vdf_get_launch_options "$F" 999)" == "__NOAPP__" ]
}

@test "vdf: set replaces the line, escaping quotes and backslashes" {
    make_vdf
    vdf_set_launch_options "$F" 111 'A="b c" D:\x %command%'
    [ "$(vdf_get_launch_options "$F" 111)" == 'A="b c" D:\x %command%' ]
}

@test "vdf: set adds a line to a block that has none, in the right block" {
    make_vdf
    vdf_set_launch_options "$F" 222 'WINEDLLOVERRIDES="dsound=n,b" %command%'
    [ "$(vdf_get_launch_options "$F" 222)" == 'WINEDLLOVERRIDES="dsound=n,b" %command%' ]
    [ "$(vdf_get_launch_options "$F" 111)" == '-old "quoted" C:\dir' ]
}

@test "vdf: only the game's block under Steam/apps changes, not the decoy" {
    make_vdf
    vdf_set_launch_options "$F" 111 new
    grep -q '"decoy"' "$F"
}

@test "vdf: delete removes the line; set back restores the original bytes" {
    make_vdf; cp "$F" "$F.orig"
    vdf_set_launch_options "$F" 111 __DELETE__
    [ "$(vdf_get_launch_options "$F" 111)" == "__ABSENT__" ]
    vdf_set_launch_options "$F" 111 '-old "quoted" C:\dir'
    # the line moves to the end of the block; everything else is byte-identical
    diff <(sort "$F") <(sort "$F.orig")
}

@test "vdf: set to the same value leaves the file byte-identical" {
    make_vdf; cp "$F" "$F.orig"
    vdf_set_launch_options "$F" 111 '-old "quoted" C:\dir'
    cmp "$F" "$F.orig"
}

# ---- Heroic GamesConfig ----------------------------------------------------

make_heroic() {
    printf '%s' '{"version":"v0","MyGame":{"enviromentOptions":[{"key":"FOO","value":"1"}],"other":true}}' > "$F"
}

@test "heroic: reads a variable, __ABSENT__ and __NOAPP__" {
    make_heroic
    [ "$(heroic_get_env "$F" MyGame FOO)" == "1" ]
    [ "$(heroic_get_env "$F" MyGame BAR)" == "__ABSENT__" ]
    [ "$(heroic_get_env "$F" Nope FOO)" == "__NOAPP__" ]
    [ "$(heroic_get_env "$BATS_TEST_TMPDIR/missing" MyGame FOO)" == "__NOAPP__" ]
}

@test "heroic: set adds, updates and keeps other variables and settings" {
    make_heroic
    heroic_set_override "$F" MyGame 'dsound=n,b'
    heroic_set_env "$F" MyGame FOO 2
    [ "$(heroic_get_override "$F" MyGame)" == "dsound=n,b" ]
    [ "$(heroic_get_env "$F" MyGame FOO)" == "2" ]
    [ "$(jq -r '.MyGame.other' "$F")" == "true" ]
    [ "$(jq -r '.version' "$F")" == "v0" ]
}

@test "heroic: __DELETE__ removes only that variable" {
    make_heroic
    heroic_set_override "$F" MyGame 'dsound=n,b'
    heroic_set_override "$F" MyGame __DELETE__
    [ "$(heroic_get_override "$F" MyGame)" == "__ABSENT__" ]
    [ "$(heroic_get_env "$F" MyGame FOO)" == "1" ]
}

@test "heroic: other games' entries are untouched" {
    printf '%s' '{"A":{"enviromentOptions":[]},"B":{"enviromentOptions":[{"key":"X","value":"y"}]}}' > "$F"
    heroic_set_env "$F" A K V
    [ "$(jq -c '.B' "$F")" == '{"enviromentOptions":[{"key":"X","value":"y"}]}' ]
}

@test "heroic: no trailing newline is added (Heroic writes none)" {
    make_heroic
    heroic_set_env "$F" MyGame BAR 1
    [ "$(tail -c1 "$F" | xxd -p)" == "7d" ]
}

@test "heroic: a file that isn't JSON is left alone and the set fails" {
    printf 'not json' > "$F"
    run heroic_set_env "$F" MyGame K V
    [ "$status" -ne 0 ]
    [ "$(cat "$F")" == "not json" ]
}

# ---- Irori DLL overrides ----------------------------------------------------

make_irori() {
    printf '%s' '{"winePrefix":"~/p","enviromentOptions":[{"key":"FOO","value":"1"}]}' > "$F"
}

@test "irori: reads a variable, __ABSENT__ for a missing file, __NOAPP__ for a file that isn't settings" {
    make_irori
    [ "$(irori_get_env "$F" FOO)" == "1" ]
    [ "$(irori_get_env "$F" BAR)" == "__ABSENT__" ]
    [ "$(irori_get_env "$BATS_TEST_TMPDIR/missing" FOO)" == "__ABSENT__" ]
    printf '%s' '["not","settings"]' > "$F"
    [ "$(irori_get_env "$F" FOO)" == "__NOAPP__" ]
    printf 'not json' > "$F"
    [ "$(irori_get_env "$F" FOO)" == "__NOAPP__" ]
}

@test "irori: set adds, updates and keeps the game's other settings" {
    make_irori
    irori_set_override "$F" 'dsound=n,b'
    irori_set_env "$F" FOO 2
    [ "$(irori_get_override "$F")" == "dsound=n,b" ]
    [ "$(irori_get_env "$F" FOO)" == "2" ]
    [ "$(jq -r '.winePrefix' "$F")" == "~/p" ]
}

@test "irori: set override creates a missing settings file" {
    local f="$BATS_TEST_TMPDIR/new/1207658995.json"
    irori_set_override "$f" 'dsound=n,b'
    [ "$(irori_get_override "$f")" == "dsound=n,b" ]
    [ "$(jq -r '.iroriDllOverrides[0].dll' "$f")" == "dsound" ]
}

@test "irori: __DELETE__ drops the override and keeps the environment variables" {
    make_irori
    irori_set_override "$F" 'dsound=n,b'
    irori_set_override "$F" __DELETE__
    [ "$(irori_get_override "$F")" == "__ABSENT__" ]
    [ "$(jq 'has("iroriDllOverrides")' "$F")" == "false" ]
    [ "$(irori_get_env "$F" FOO)" == "1" ]
}

@test "irori: __DELETE__ on a variable drops only that variable" {
    make_irori
    irori_set_env "$F" FOO __DELETE__
    [ "$(irori_get_env "$F" FOO)" == "__ABSENT__" ]
    [ "$(jq -r '.winePrefix' "$F")" == "~/p" ]
}

@test "irori: a grouped rule becomes one object per DLL, as Irori's own UI stores them" {
    make_irori
    irori_set_override "$F" 'dsound,openal32=n,b;winmm=b'
    [ "$(jq -c '.iroriDllOverrides' "$F")" == \
        '[{"dll":"dsound","mode":"n,b"},{"dll":"openal32","mode":"n,b"},{"dll":"winmm","mode":"b"}]' ]
}

@test "irori: an empty value clears the override list" {
    make_irori
    irori_set_override "$F" 'dsound=n,b'
    irori_set_override "$F" ''
    [ "$(irori_get_override "$F")" == "__ABSENT__" ]
    [ "$(jq -c '.iroriDllOverrides' "$F")" == "[]" ]
}

@test "irori: a game Irori hasn't written settings for gets an empty object to fill in" {
    local f="$BATS_TEST_TMPDIR/new/1207658995.json"
    irori_set_env "$f" FOO 1
    [ "$(jq -c . "$f")" == '{"enviromentOptions":[{"key":"FOO","value":"1"}]}' ]
}

@test "irori: no trailing newline is added (Irori writes none)" {
    make_irori
    irori_set_env "$F" BAR 1
    [ "$(tail -c1 "$F" | xxd -p)" == "7d" ]
}

@test "irori: setting the value it already has leaves the file byte-identical" {
    make_irori
    irori_set_override "$F" 'dsound=n,b'
    cp "$F" "$F.orig"
    irori_set_override "$F" 'dsound=n,b'
    cmp "$F" "$F.orig"
}

@test "irori: a file that isn't JSON is left alone, its set fails and no temp file is left" {
    printf 'not json' > "$F"
    run irori_set_env "$F" K V
    [ "$status" -ne 0 ]
    [ "$(cat "$F")" == "not json" ]
    [ -z "$(ls -A "$BATS_TEST_TMPDIR" | grep -F eax-restore-irori)" ]
}

# ---- which launcher's settings the override goes in -------------------------

# An Irori game: its own settings file, the way Irori names it.
irori_target() {
    IRORI_ROOT="$BATS_TEST_TMPDIR/irori"
    IRORI_RUNNER=gog
    IRORI_GAME_ID=1207658995
    LAUNCHER_TYPE=3
    mkdir -p "$IRORI_ROOT/games/gog"
    printf '%s' '{}' > "$IRORI_ROOT/games/gog/1207658995.json"
}

@test "override target: an Irori game's own settings file, named the way Irori names it" {
    irori_target
    launcher_override_target
    [ "$OVERRIDE_LAUNCHER" == "irori" ]
    [ "$OVERRIDE_ID" == "1207658995" ]
    [ "$OVERRIDE_FILE" == "$IRORI_ROOT/games/gog/1207658995.json" ]
}

@test "override target: a game whose file isn't settings has nowhere to put the override" {
    irori_target
    printf '%s' '["not","settings"]' > "$IRORI_ROOT/games/gog/1207658995.json"
    ! launcher_override_target
    [ -z "$OVERRIDE_FILE" ]
}

@test "override target: an Irori game Irori can't place isn't an Irori target" {
    irori_target
    IRORI_RUNNER=""
    ! launcher_override_target
    [ -z "$OVERRIDE_LAUNCHER" ]
}

@test "override get and set: through the target, to the Irori file" {
    irori_target
    launcher_override_target
    launcher_override_set 'dsound=n,b'
    [ "$(launcher_override_get)" == "dsound=n,b" ]
    [ "$(jq -r '.iroriDllOverrides[0].dll' "$IRORI_ROOT/games/gog/1207658995.json")" == "dsound" ]
}

@test "env get and set: the target's Irori variables, added and removed" {
    irori_target
    launcher_override_target
    launcher_env_set DSOAL_LOGLEVEL 3
    [ "$(launcher_env_get DSOAL_LOGLEVEL)" == "3" ]
    launcher_env_set DSOAL_LOGFILE 'Z:/g/dsoal.log'
    launcher_env_set DSOAL_LOGLEVEL __DELETE__
    [ "$(launcher_env_get DSOAL_LOGLEVEL)" == "__ABSENT__" ]
    [ "$(launcher_env_get DSOAL_LOGFILE)" == "Z:/g/dsoal.log" ]
}

# ---- the sound log steps ----------------------------------------------------

# They read and write through the target, so an Irori game's own settings file
# is reached the way Heroic's per-app entry is.

@test "sound log: an Irori game's logging variables are seen and taken out" {
    irori_target
    launcher_override_target
    printf '%s' '{"winePrefix":"/p","enviromentOptions":[]}' > "$OVERRIDE_FILE"
    launcher_env_set DSOAL_LOGLEVEL 4
    launcher_env_set ALSOFT_LOGLEVEL 3
    run sound_log_is_on
    [ "$status" -eq 0 ]
    run sound_log_remove
    [ "$status" -eq 0 ]
    ! sound_log_is_on
    # The game's own settings stay, and nothing of the log is left behind: the
    # emptied enviromentOptions key is dropped, not left as an empty list.
    [ "$(jq -r '.winePrefix' "$OVERRIDE_FILE")" == "/p" ]
    [ "$(jq 'has("enviromentOptions")' "$OVERRIDE_FILE")" == "false" ]
}

@test "sound log: an Irori game's logging variables are saved and put back" {
    irori_target
    launcher_override_target
    printf '%s' '{"enviromentOptions":[]}' > "$OVERRIDE_FILE"
    launcher_env_set DSOAL_LOGLEVEL 4
    launcher_env_set DSOAL_LOGFILE 'Z:/g/dsoal.log'
    launcher_env_set ALSOFT_LOGLEVEL 3
    sound_log_save
    [ "${SOUND_LOG_SAVED[0]}" == "4" ]
    [ "${SOUND_LOG_SAVED[1]}" == "Z:/g/dsoal.log" ]
    [ "${SOUND_LOG_SAVED[2]}" == "3" ]
    [ -z "${SOUND_LOG_SAVED[3]}" ]
    sound_log_remove
    run sound_log_restore
    [ "$status" -eq 0 ]
    [ "$(launcher_env_get DSOAL_LOGLEVEL)" == "4" ]
    [ "$(launcher_env_get DSOAL_LOGFILE)" == "Z:/g/dsoal.log" ]
}

@test "sound log: a Heroic game's logging variables are seen and taken out" {
    make_heroic
    OVERRIDE_LAUNCHER=heroic
    OVERRIDE_FILE="$F"
    OVERRIDE_ID=MyGame
    launcher_env_set DSOAL_LOGLEVEL 4
    run sound_log_is_on
    [ "$status" -eq 0 ]
    run sound_log_remove
    [ "$status" -eq 0 ]
    ! sound_log_is_on
    [ "$(heroic_get_env "$F" MyGame FOO)" == "1" ]
}

# ---- from the script audits --------------------------------------------------

@test "merge_dll_override: dsound.dll and dsound are the same rule" {
    [ "$(merge_dll_override 'dsound.dll=n;foo=b' dsound)" == "foo=b;dsound=n,b" ]
    [ "$(merge_dll_override 'DSOUND=n,b' dsound)" == "dsound=n,b" ]
    [ "$(merge_dll_override 'a.dll,dsound.dll=n' dsound)" == "a.dll=n;dsound=n,b" ]
}

@test "launch options: an & in the options or log path is kept as typed" {
    run launch_options_with_override 'WINEDLLOVERRIDES="d3d9=n" MY=a&b %command%' dsound
    [[ "$output" == *'MY=a&b %command%' ]]
    [[ "$output" != *'WINEDLLOVERRIDES="d3d9=n" '* ]]
    run launch_options_with_dsoal_log 'FOO=1 %command% -x' 4 'Z:/g/Rock & Roll/dsoal.log'
    [ "$output" == 'FOO=1 DSOAL_LOGLEVEL=4 DSOAL_LOGFILE="Z:/g/Rock & Roll/dsoal.log" %command% -x' ]
}

@test "vdf launch options: \\n and \\t escapes survive a read and write" {
    f="$BATS_TEST_TMPDIR/localconfig.vdf"
    printf '%s\n' '"UserLocalConfigStore"' '{' '	"Software"' '	{' '		"Valve"' '		{' '			"Steam"' '			{' '				"apps"' '				{' '					"7"' '					{' '						"LaunchOptions"		"a\tb\\c"' '					}' '				}' '			}' '		}' '	}' '}' > "$f"
    v="$(vdf_get_launch_options "$f" 7)"
    [ "$v" == $'a\tb\\c' ]
    vdf_set_launch_options "$f" 7 "$v"
    grep -qF '"a\tb\\c"' "$f"
}

# ---- records across a reinstall ---------------------------------------------

# A Heroic game whose override is the one an earlier install set from nothing.
heroic_after_an_install() {
    log_cmd() { :; }   # logging.sh redirects all output when sourced
    OVERRIDE_LAUNCHER=heroic OVERRIDE_ID=1 OVERRIDE_FILE="$BATS_TEST_TMPDIR/1.json"
    GAME_DIR="$BATS_TEST_TMPDIR" GAME_NAME=G INSTALL_MANIFEST="$BATS_TEST_TMPDIR/manifest"
    printf '{"1":{"enviromentOptions":[{"key":"WINEDLLOVERRIDES","value":"dsound=n,b"}]}}' > "$OVERRIDE_FILE"
    : > "$INSTALL_MANIFEST"
    PREV_LAUNCHER_LINES=("LAUNCHER:heroic"$'\t'"$OVERRIDE_FILE"$'\t'"1"$'\t'"__ABSENT__"$'\t'"dsound=n,b")
}

@test "reinstall: an override changed on top of the last one still records the first original" {
    heroic_after_an_install
    PRIMARY_DLL_NAME=openal32
    _write_launcher_override
    [ "$(cut -f4 "$INSTALL_MANIFEST")" == "__ABSENT__" ] || { cat "$INSTALL_MANIFEST"; false; }
    [ "$(cut -f5 "$INSTALL_MANIFEST")" == "dsound=n,b;openal32=n,b" ]
}

@test "reinstall: a last-install record still in the launcher is carried over once" {
    heroic_after_an_install
    carry_launcher_lines
    carry_launcher_lines
    [ "$(cat "$INSTALL_MANIFEST")" == "${PREV_LAUNCHER_LINES[0]}" ]
}

@test "reinstall: a record the player has since changed isn't carried over" {
    heroic_after_an_install
    printf '{"1":{"enviromentOptions":[{"key":"WINEDLLOVERRIDES","value":"mine=n"}]}}' > "$OVERRIDE_FILE"
    carry_launcher_lines
    [ ! -s "$INSTALL_MANIFEST" ]
}

# ---- what counts as Heroic running -----------------------------------------

# Stands in for pgrep -a: the given "pid command line" rows.
pgrep_shows() {
    PGREP_ROWS="$(printf '%s\n' "$@")"
    pgrep() { [[ "$1" == *a* ]] && printf '%s\n' "$PGREP_ROWS" || printf '%s\n' "$PGREP_ROWS" | awk '{ print $1 }'; }
}

@test "heroic running: its comet helper, left after the window closes, doesn't count" {
    pgrep_shows "7 /usr/lib/heroic-games-launcher/app.asar.unpacked/build/bin/x64/linux/comet --from-heroic --quit"
    OVERRIDE_FILE=""
    ! launcher_running heroic
}

@test "heroic running: a helper left behind by a closed Heroic doesn't count" {
    pgrep_shows "7 /usr/lib/electron/electron --type=renderer --app-path=/usr/lib/heroic-games-launcher/app.asar"
    [ -z "$(heroic_pids)" ]
}

@test "heroic running: Heroic itself counts, beside comet" {
    pgrep_shows "7 /usr/lib/heroic-games-launcher/x/comet --from-heroic" "8 /usr/lib/electron/electron /usr/lib/heroic-games-launcher/app.asar"
    OVERRIDE_FILE=""
    launcher_running heroic
    [ "$(heroic_pids)" == "8" ]
}

@test "faugus running: its window counts, the process playing a game doesn't" {
    pgrep_shows "6 /usr/bin/python3 -m faugus.runner --game undying"
    OVERRIDE_FILE=""
    ! launcher_running faugus
    pgrep_shows "5 /usr/bin/python3 -m faugus.launcher" "6 /usr/bin/python3 -m faugus.runner --game undying"
    launcher_running faugus
    [ "$(faugus_pids)" == "5" ]
}

# ---- what counts as Irori running -------------------------------------------

# Unlike pgrep_shows, applies the pattern: -x to the program's name, -f to the
# whole command line.
pgrep_matches() {
    PGREP_ROWS=("$@")
    pgrep() {
        local row cmd name
        for row in "${PGREP_ROWS[@]}"; do
            cmd="${row#* }"; name="${cmd%% *}"; name="${name##*/}"
            if [ "$1" == "-x" ]; then [[ "$name" =~ ^($2)$ ]] && echo "${row%% *}"
            else [[ "$cmd" =~ $2 ]] && echo "${row%% *}"; fi
        done
        return 0
    }
}

@test "irori running: native, AppImage and Flatpak processes count" {
    pgrep_matches "9 /usr/bin/irori gog://1" "10 /opt/Irori-1.2.AppImage --no-sandbox" \
        "11 bwrap --args 40 app.irori.Irori" "12 /app/bin/appirori --arg=app.irori.Irori" "13 /app/bin/irori"
    OVERRIDE_FILE=""
    launcher_running irori
    [ "$(irori_pids)" == "$(printf '9\n10\n11\n12\n13')" ]
}

@test "irori running: another program with an Irori path in its arguments doesn't count" {
    pgrep_matches "7 /usr/bin/dolphin --new-window $HOME/.config/irori" \
        "8 /usr/bin/dolphin $HOME/.var/app/app.irori.Irori" "9 /usr/bin/kate /opt/Irori-1.2.AppImage"
    [ -z "$(irori_pids)" ]
}

# ---- skipping the wait ------------------------------------------------------

@test "a skipped launcher isn't asked about again" {
    OVERRIDE_FILE="$BATS_TEST_TMPDIR/1.json"
    launcher_running() { return 0; }
    # The player says No to closing it.
    offer_close_launcher() { echo asked >> "$BATS_TEST_TMPDIR/asked"; LAUNCHER_CLOSE_DECLINED=1; return 1; }
    ! wait_for_launcher_closed heroic remove "type 's'"
    ! wait_for_launcher_closed heroic remove "type 's'"
    [ "$(wc -l < "$BATS_TEST_TMPDIR/asked")" -eq 1 ]
}

# ---- launcher_value_without_override ----------------------------------------

@test "without override: only the install's own entry comes out" {
    [ "$(launcher_value_without_override 'WINEDLLOVERRIDES="dsound=n,b" %command%' dsound steam)" == "__ABSENT__" ]
    [ "$(launcher_value_without_override 'WINEDLLOVERRIDES="d3d9=n;dsound=n,b" %command% -x' dsound steam)" \
        == 'WINEDLLOVERRIDES="d3d9=n" %command% -x' ]
    [ "$(launcher_value_without_override 'd3d9=n;dsound=n,b' dsound heroic)" == "d3d9=n" ]
    run launcher_value_without_override 'dsound,d3d9=n' dsound heroic
    [ "$status" -eq 1 ]
}

# ---- Faugus launch arguments -----------------------------------------------

faugus_file() {
    printf '%s' '[
    {
        "gameid": "abc",
        "title": "Rune",
        "launch_arguments": "GAMEID=umu-1\nWINE_X=1",
        "game_arguments": "-d3d11"
    },
    {
        "gameid": "other",
        "title": "Other"
    }
]' > "$F"
}

@test "faugus_get_env: reads a line, tells absent from no game" {
    faugus_file
    [ "$(faugus_get_env "$F" abc WINE_X)" == "1" ]
    [ "$(faugus_get_env "$F" abc WINEDLLOVERRIDES)" == "__ABSENT__" ]
    [ "$(faugus_get_env "$F" other WINEDLLOVERRIDES)" == "__ABSENT__" ]
    [ "$(faugus_get_env "$F" missing WINE_X)" == "__NOAPP__" ]
    [ "$(faugus_get_env "$BATS_TEST_TMPDIR/none" abc A)" == "__NOAPP__" ]
}

@test "faugus_set_env: quotes a list, keeps the other lines and the game arguments" {
    faugus_file
    faugus_set_env "$F" abc WINEDLLOVERRIDES 'dsound=n,b;openal32=n,b'
    grep -qF '"launch_arguments": "GAMEID=umu-1\nWINE_X=1\nWINEDLLOVERRIDES=\"dsound=n,b;openal32=n,b\""' "$F"
    grep -qF '"game_arguments": "-d3d11"' "$F"
    [ "$(faugus_get_env "$F" abc WINEDLLOVERRIDES)" == "dsound=n,b;openal32=n,b" ]
    grep -q '^        "gameid": "abc"' "$F"
    [ -n "$(tail -c1 "$F")" ]
}

@test "faugus_set_env: replaces in place, then __DELETE__ takes it out" {
    faugus_file
    faugus_set_env "$F" abc WINEDLLOVERRIDES 'dsound=n,b;openal32=n,b'
    faugus_set_env "$F" abc WINEDLLOVERRIDES 'dsound=n,b'
    [ "$(grep -c WINEDLLOVERRIDES "$F")" -eq 1 ]
    faugus_set_env "$F" abc WINEDLLOVERRIDES __DELETE__
    [ "$(faugus_get_env "$F" abc WINEDLLOVERRIDES)" == "__ABSENT__" ]
    [ "$(faugus_get_env "$F" abc WINE_X)" == "1" ]
}

@test "faugus_set_env: a game with no launch arguments gets the key, an unknown game fails" {
    faugus_file
    faugus_set_env "$F" other WINEDLLOVERRIDES 'dsound=n,b'
    [ "$(faugus_get_env "$F" other WINEDLLOVERRIDES)" == "dsound=n,b" ]
    run faugus_set_env "$F" missing A 1
    [ "$status" -ne 0 ]
}

# ---- Lutris DLL overrides --------------------------------------------------

@test "lutris: no wine key gets the whole block" {
    printf 'game:\n  exe: x\n' > "$F"
    lutris_set_override "$F" 'dsound=n,b;openal32=n,b'
    [ "$(cat "$F")" == $'game:\n  exe: x\nwine:\n  overrides:\n    dsound: n,b\n    openal32: n,b' ]
}

@test "lutris: wine without overrides gets the table first and keeps the rest" {
    printf 'wine:\n  version: lutris-9\nsystem: {}\n' > "$F"
    lutris_set_override "$F" 'dsound=n,b'
    [ "$(cat "$F")" == $'wine:\n  overrides:\n    dsound: n,b\n  version: lutris-9\nsystem: {}' ]
}

@test "lutris: the player's table is kept through install and uninstall" {
    printf 'game:\n  exe: /g/a.exe\nwine:\n  overrides:\n    d3d9: n\n  version: lutris-9\nsystem: {}\n' > "$F"
    cp "$F" "$F.orig"
    [ "$(lutris_get_override "$F")" == "d3d9=n" ]
    lutris_set_override "$F" 'd3d9=n;dsound=n,b'
    [ "$(lutris_get_override "$F")" == "d3d9=n;dsound=n,b" ]
    lutris_set_override "$F" 'd3d9=n'
    cmp "$F" "$F.orig"
}

@test "lutris: an empty inline table becomes a block, and taking ours out leaves the file as before" {
    printf 'wine:\n  overrides: {}\n  version: x\n' > "$F"
    lutris_set_override "$F" 'dsound=n,b'
    [ "$(cat "$F")" == $'wine:\n  overrides:\n    dsound: n,b\n  version: x' ]
    printf 'game:\n  exe: x\nwine:\n  overrides:\n    dsound: n,b\n' > "$F"
    lutris_set_override "$F" __DELETE__
    [ "$(cat "$F")" == $'game:\n  exe: x' ]
}

@test "lutris: a missing file is no app, a file with no table is absent, an odd layout fails" {
    [ "$(lutris_get_override "$BATS_TEST_TMPDIR/none")" == "__NOAPP__" ]
    printf 'game:\n  exe: x\n' > "$F"
    [ "$(lutris_get_override "$F")" == "__ABSENT__" ]
    printf 'wine: {version: x}\n' > "$F"
    run lutris_set_override "$F" 'dsound=n,b'
    [ "$status" -ne 0 ]
}

# ---- Lutris environment variables (the sound log, the CPU limit) ----------

@test "lutris env: a variable is added to the system env table, quoted, beside the player's" {
    printf 'game:\n  exe: x\nsystem:\n  env:\n    DXVK_HUD: fps\n  disable_runtime: true\n' > "$F"
    lutris_set_env "$F" DSOAL_LOGLEVEL 4
    [ "$(lutris_get_env "$F" DSOAL_LOGLEVEL)" == "4" ]
    [ "$(lutris_get_env "$F" DXVK_HUD)" == "fps" ]
    [ "$(cat "$F")" == $'game:\n  exe: x\nsystem:\n  env:\n    DXVK_HUD: fps\n    DSOAL_LOGLEVEL: \'4\'\n  disable_runtime: true' ]
}

@test "lutris env: no system key gets the block, and removing the last variable takes it out again" {
    printf 'game:\n  exe: x\n' > "$F"
    lutris_set_env "$F" ALSOFT_LOGLEVEL 3
    [ "$(cat "$F")" == $'game:\n  exe: x\nsystem:\n  env:\n    ALSOFT_LOGLEVEL: \'3\'' ]
    lutris_set_env "$F" ALSOFT_LOGLEVEL __DELETE__
    [ "$(cat "$F")" == $'game:\n  exe: x' ]
    [ "$(lutris_get_env "$F" ALSOFT_LOGLEVEL)" == "__ABSENT__" ]
}

@test "lutris env: a path with a quote survives a round trip, and a flow map is refused" {
    printf 'system:\n  env:\n    A: 1\n' > "$F"
    lutris_set_env "$F" DSOAL_LOGFILE "C:\\g\\it's.log"
    [ "$(lutris_get_env "$F" DSOAL_LOGFILE)" == "C:\\g\\it's.log" ]
    printf 'system:\n  env: {A: 1}\n' > "$F"
    [ "$(lutris_get_env "$F" A)" == "__NOAPP__" ]
    run lutris_set_env "$F" B 2
    [ "$status" -ne 0 ]
}

@test "launcher_env_get/set: Lutris goes to its env table, Steam answers no app" {
    printf 'system:\n  env:\n    A: 1\n' > "$F"
    OVERRIDE_LAUNCHER=lutris OVERRIDE_FILE="$F" OVERRIDE_ID=""
    launcher_env_set WINE_CPU_TOPOLOGY "8:0,1,2,3,4,5,6,7"
    [ "$(launcher_env_get WINE_CPU_TOPOLOGY)" == "8:0,1,2,3,4,5,6,7" ]
    OVERRIDE_LAUNCHER=steam
    [ "$(launcher_env_get A)" == "__NOAPP__" ]
    run launcher_env_set A 2
    [ "$status" -ne 0 ]
}
