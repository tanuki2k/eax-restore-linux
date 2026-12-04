# ==============================================================================
# DIRECTMUSIC INSTALL (Tools → [M]usic install)
# ==============================================================================
# Installs Microsoft's DirectMusic into one game's prefix on its own, for a game
# whose music is silent without it. The install offers the same thing in Phase 1;
# this is for a game that is already set up. Nothing is recorded: winetricks
# can't take DirectMusic out again, so an uninstall leaves it.
if [ -n "$DIRECTMUSIC_MODE" ]; then
    print_banner "DIRECTMUSIC"
    tool_gate "This installs Microsoft's DirectMusic into a game's prefix, for games whose music is" \
        "silent without it. Nothing else in the prefix or the game folder is changed. Uninstall" \
        "leaves DirectMusic in place." \
        || { OPEN_TOOLS_MENU=1; continue; }

    SCRIPT_ACTION="i"
    STEP_TOTAL=2

    # Steps 1-2 loop, same as the other flows (see prompt_restart_or_quit).
    while true; do
        RESTART_REQUESTED=""

        print_step 1 "Game Location"
        print_paragraph "This step finds the folder the game is installed in."
        get_game_directory ""
        # Only step 1's [R]eturn sets it here: back to the Tools menu.
        [ -n "$RESTART_REQUESTED" ] && { OPEN_TOOLS_MENU=1; continue 2; }

        print_step 2 "Launcher Identification"
        detect_game_environment
        [ -n "$RESTART_REQUESTED" ] && continue

        break
    done

    # With DSOAL in the game or its prefix, its dsound.dll is the DirectSound
    # DirectMusic uses, and Microsoft's would replace it. Without DSOAL, an
    # install that comes later puts DSOAL over Microsoft's dsound.dll anyway.
    ENGINE_CHOICE=2
    if [ -e "$GAME_DIR/dsoal-aldrv.dll" ] || [ -e "$PREFIX_PATH/drive_c/windows/syswow64/dsoal-aldrv.dll" ] \
        || [ -e "$PREFIX_PATH/drive_c/windows/system32/dsoal-aldrv.dll" ]; then
        ENGINE_CHOICE=1
    fi

    if directmusic_installed; then
        print_note "DirectMusic is already in ${GAME_NAME}'s prefix, so there's nothing to install."
        OPEN_TOOLS_MENU=1; continue
    fi

    print_banner "READY"
    [ "$LAUNCHER_TYPE" == "1" ] && echo -e "${WHITE} -> Steam AppID: ${BOLD}$APPID${NC}"
    [ -n "$PREFIX_PATH" ] && echo -e "${WHITE} -> Prefix: ${BOLD}$(tilde_path "$PREFIX_PATH")${NC}"
    if ! confirm "Install Microsoft's DirectMusic into ${GAME_NAME}'s prefix?"; then
        print_result "Cancelled — no changes were made." "$YELLOW"
        OPEN_TOOLS_MENU=1; continue
    fi

    install_directmusic
    if directmusic_installed; then
        print_run_summary
        print_banner "DIRECTMUSIC INSTALL COMPLETE"
        exit 0
    fi

    print_run_summary
    print_banner "DIRECTMUSIC INSTALL INCOMPLETE" "$YELLOW"
    print_error "DirectMusic didn't install, so it isn't in ${GAME_NAME}'s prefix." \
        "The run log has the full output."
    exit 1
fi

