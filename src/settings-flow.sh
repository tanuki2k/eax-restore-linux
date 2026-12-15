# ==============================================================================
# TOOLS → GAME SETTINGS ([G]ame settings / [S]peaker configuration)
# ==============================================================================
# Changes a game this script already installed to, without reinstalling:
# Game settings turns the game's audio and optional Game Settings on or off, and
# Speaker configuration switches the speaker setup in its alsoft.ini plus any
# Game Settings tied to a speaker layout. Both pick the game from the list of
# installs, ask everything first, then change things after one "Proceed?".
# The install manifest is rewritten the way a reinstall does
# (update_game_settings_in_manifest), so uninstall still puts back every
# setting's original value.
if [ -n "$SETTINGS_TOOL_MODE" ]; then
    if [ "$SETTINGS_TOOL_MODE" == "speakers" ]; then
        print_banner "SPEAKER CONFIGURATION"
        tool_gate "This changes the speaker setup for a game the EAX fix is installed in, and any of" \
            "the game's own settings that go with it. Nothing else is touched." \
            || { OPEN_TOOLS_MENU=1; continue; }
        STEP_TOTAL=3
    else
        print_banner "GAME SETTINGS"
        tool_gate "This turns a game's own settings on or off after the EAX fix is installed." \
            "Turning one off puts back the value the game had before." \
            || { OPEN_TOOLS_MENU=1; continue; }
        STEP_TOTAL=2
    fi
    SCRIPT_ACTION="i"

    # Step 1 only: these tools change files in the game folder and its
    # prefix, so there's no launcher step. The game is identified from its
    # own folder (identify_game_dir) and the prefix from the manifest.
    while true; do
        RESTART_REQUESTED=""

        print_step 1 "Game Location"
        print_paragraph "This step finds the folder the game is installed in."
        get_game_directory ""
        # Step 1's [R]eturn, or a retry handed back: back to the Tools menu,
        # as every way out of these tools short of finishing is.
        [ -n "$RESTART_REQUESTED" ] && { OPEN_TOOLS_MENU=1; continue 2; }

        # The game folder has to hold this script's install; with no manifest
        # there's nothing to change, so it's back to the main menu.
        INSTALL_MANIFEST="$GAME_DIR/.eax-restore-manifest.txt"
        settings_alsoft_files=()
        if [ -s "$INSTALL_MANIFEST" ] && ! manifest_is_uninstalled "$INSTALL_MANIFEST"; then
            settings_scope="$(game_install_root)"
            while IFS= read -r line; do
                [[ "$line" == /*/alsoft.ini && "/$line/" != *"/../"* ]] && manifest_path_in_scope "$line" "$settings_scope" \
                    && [ -f "$line" ] && settings_alsoft_files+=("$line")
            done < "$INSTALL_MANIFEST"
        fi
        if [ ! -s "$INSTALL_MANIFEST" ] || manifest_is_uninstalled "$INSTALL_MANIFEST" \
            || { [ "$SETTINGS_TOOL_MODE" == "speakers" ] && [ ${#settings_alsoft_files[@]} -eq 0 ]; }; then
            print_note "The EAX fix isn't installed in $(tilde_path "$GAME_DIR")."
            print_paragraph "Install it first (Scan, Browse or Manually on the main menu), then come back here."
            OPEN_TOOLS_MENU=1
            continue 2
        fi

        break
    done

    APPID=""; HEROIC_APP_NAME=""; IRORI_APP_NAME=""; IRORI_STORE=""; IRORI_GAME_ID=""; IRORI_ROOT=""; IRORI_RUNNER=""; PREFIX_PATH=""; LAUNCHER_TYPE=""
    GAME_NAME="$(basename "$GAME_DIR")"; GAME_INSTALL_ROOT=""
    if identify_game_dir "$GAME_DIR"; then
        [ -n "$GAME_ID_NAME" ] && GAME_NAME="$GAME_ID_NAME"
        GAME_INSTALL_ROOT="$GAME_ID_ROOT"
        if [ "$GAME_ID_STORE" == "steam" ]; then LAUNCHER_TYPE="1"; APPID="$GAME_ID"
        elif [ -n "$GAME_ID" ] && [ -n "$(find_irori_gog_id "$GAME_ID_ROOT")" ]; then
            # In Irori's library too, so the launcher that would hold the
            # game's overrides is Irori's, not Heroic's. The record's own
            # config root and app name fill Irori's variables the way
            # detection's do, so the override target and the run log can
            # name the game in Irori.
            LAUNCHER_TYPE="3"; IRORI_APP_NAME="$GAME_ID"; IRORI_STORE="gog"; IRORI_RUNNER="gog"
            IFS=$'\t' read -r IRORI_ROOT IRORI_GAME_ID <<< "$(find_irori_gog_record "$GAME_ID_ROOT")"
        else LAUNCHER_TYPE="2"; HEROIC_APP_NAME="$GAME_ID"; fi
    fi
    while IFS= read -r line; do
        [[ "$line" == /*/drive_c/* && "/$line/" != *"/../"* ]] && manifest_file_is_ours "$line" && { PREFIX_PATH="${line%%/drive_c/*}"; break; }
    done < "$INSTALL_MANIFEST"
    print_status "Game: ${GAME_NAME}" ""

    # This install's game settings, by title: their CONFIG lines and category.
    declare -A settings_lines=() settings_cat=()
    settings_titles=()
    while IFS= read -r line; do
        [[ "$line" == CONFIG:* ]] || continue
        upgrade_config_line "$line"; line="$UPGRADED_LINE"
        mapfile -t -d $'\t' settings_f < <(printf '%s' "${line#CONFIG:}")
        settings_title="${settings_f[1]}"
        [ -n "${settings_lines[$settings_title]+x}" ] || settings_titles+=("$settings_title")
        settings_lines[$settings_title]+="$line"$'\n'
        settings_cat[$settings_title]="${settings_f[0]/#extras/optional}"
    done < "$INSTALL_MANIFEST"

    GAME_SETTINGS_REVERT_GROUPS=()
    GAME_SETTINGS_PLAN=()
    settings_speakers_changed=0

    if [ "$SETTINGS_TOOL_MODE" == "speakers" ]; then
        print_step 2 "Speaker Configuration"
        print_paragraph "This step sets up ${GAME_NAME:-the game}'s 3D sound for your speakers or headphones, so" \
            "sounds come from the right direction."
        settings_old_label=""
        if speaker_config_from_alsoft "${settings_alsoft_files[0]}"; then
            settings_old_label="$(speaker_label)"
            print_status "Currently: ${settings_old_label}" ""
        fi
        ask_speaker_configuration
        settings_new_label="$(speaker_label)"
        [ "$settings_new_label" != "$settings_old_label" ] && settings_speakers_changed=1

        # Settings applied for the old layout that don't fit the new one go
        # back to their original values (e.g. BioShock's 5.1 mode after
        # switching to headphones). Found by title among the entry's
        # speaker-dependent settings.
        declare -A settings_speaker_rule=()
        settings_has_headphones=""
        if current_profile; then
            while IFS= read -r row; do
                mapfile -t -d $'\x1f' settings_f < <(printf '%s' "$row")
                [ -n "${settings_f[5]}" ] && settings_speaker_rule[${settings_f[2]}]="${settings_f[5]}"
                [[ ",${settings_f[5]}," == *",headphones,"* ]] && settings_has_headphones=1
            done < <(load_game_config_rows "$KG_ID" "$KG_STORE")
        fi
        for settings_title in "${settings_titles[@]}"; do
            [ -n "${settings_speaker_rule[$settings_title]+x}" ] || continue
            speakers_match "${settings_speaker_rule[$settings_title]}" "$settings_has_headphones" && continue
            GAME_SETTINGS_REVERT_GROUPS+=("${settings_cat[$settings_title]}"$'\x1f'"${settings_title}"$'\x1f'"${settings_lines[$settings_title]}")
        done
        # The settings for the new layout first (the step prints its own
        # heading when it has any), then the ones going back.
        GAME_SETTINGS_SPEAKERS_ONLY=1 game_settings_step 3
        if [ ${#GAME_SETTINGS_REVERT_GROUPS[@]} -gt 0 ]; then
            [ -n "$GAME_SETTINGS_STEP_SHOWN" ] || print_step 3 "Game Audio Settings"
            print_result "These were set for your old speakers, so they'll be put back:"
            for entry in "${GAME_SETTINGS_REVERT_GROUPS[@]}"; do
                settings_title="${entry#*$'\x1f'}"; settings_title="${settings_title%%$'\x1f'*}"
                echo -e "  ${YELLOW}-${NC} ${WHITE}${settings_title}${NC}"
            done
        fi
    else
        GAME_SETTINGS_RECORDED=()
        for settings_title in "${settings_titles[@]}"; do
            GAME_SETTINGS_RECORDED[$settings_title]="${settings_lines[$settings_title]}"
        done
        settings_audio=0; settings_optional=0
        if current_profile; then
            read -r settings_audio settings_optional <<< "$(count_game_settings "$KG_ID" "$KG_STORE")"
        fi
        if [ $(( ${settings_audio:-0} + ${settings_optional:-0} )) -eq 0 ]; then
            print_note "${GAME_NAME} has no game settings to change."
            OPEN_TOOLS_MENU=1
            continue
        fi
        GAME_SETTINGS_EDIT=1 game_settings_step 2
        if [ -n "$GAME_SETTINGS_CANCELLED" ]; then
            print_result "Nothing was changed." "$YELLOW"
            OPEN_TOOLS_MENU=1
            continue
        fi
    fi

    if [ "$settings_speakers_changed" -eq 0 ] && [ ${#GAME_SETTINGS_PLAN[@]} -eq 0 ] \
        && [ ${#GAME_SETTINGS_REVERT_GROUPS[@]} -eq 0 ]; then
        print_result "Nothing changed." "$GREEN"
        OPEN_TOOLS_MENU=1
        continue
    fi

    # The recap, then one "Proceed?" before anything is written.
    print_result "Your changes:"
    [ "$settings_speakers_changed" -eq 1 ] \
        && echo -e " -> ${YELLOW}Speakers${NC}: ${WHITE}${settings_old_label:-unknown} → ${settings_new_label}${NC}"
    settings_on=""
    for line in "${GAME_SETTINGS_PLAN[@]}"; do
        mapfile -t -d $'\x1f' settings_f < <(printf '%s' "$line")
        [[ $'\n'"$settings_on"$'\n' == *$'\n'"${settings_f[1]}"$'\n'* ]] || settings_on+="${settings_on:+$'\n'}${settings_f[1]}"
    done
    while IFS= read -r settings_title; do
        [ -n "$settings_title" ] && echo -e " -> ${YELLOW}Turn on${NC}: ${WHITE}${settings_title}${NC}"
    done <<< "$settings_on"
    for entry in "${GAME_SETTINGS_REVERT_GROUPS[@]}"; do
        settings_title="${entry#*$'\x1f'}"; settings_title="${settings_title%%$'\x1f'*}"
        echo -e " -> ${YELLOW}Put back${NC}: ${WHITE}${settings_title}${NC}"
    done
    if ! confirm "Ready to change ${GAME_NAME}. Proceed?"; then
        print_result "Cancelled — nothing was changed." "$YELLOW"
        OPEN_TOOLS_MENU=1
        continue
    fi

    DEPLOY_FAILURES=0
    if [ "$settings_speakers_changed" -eq 1 ]; then
        print_task "Updating the speaker setup"
        speaker_alsoft_values
        for settings_file in "${settings_alsoft_files[@]}"; do
            settings_ok=1
            config_set_key "$settings_file" ini general channels "$ALSOFT_CHANNELS" || settings_ok=0
            config_set_key "$settings_file" ini general stereo-mode "$STEREO_MODE" || settings_ok=0
            config_set_key "$settings_file" ini general stereo-encoding "$STEREO_ENCODING" || settings_ok=0
            [ -z "$HRTF_MODE_PREFIX" ] && { config_set_key "$settings_file" ini general hrtf-mode "$HRTF_MODE" || settings_ok=0; }
            [ "$OUTPUT_MODE" == "surround" ] && { config_set_key "$settings_file" ini decoder hq-mode true || settings_ok=0; }
            if [ "$settings_ok" -eq 1 ]; then
                print_status "Updated: $(tilde_path "$settings_file")"
            else
                record_deploy_failure "$settings_file"
            fi
        done
    fi
    if [ ${#GAME_SETTINGS_PLAN[@]} -gt 0 ] || [ ${#GAME_SETTINGS_REVERT_GROUPS[@]} -gt 0 ]; then
        print_task "Updating ${GAME_NAME}'s settings"
        update_game_settings_in_manifest
    fi

    print_run_summary
    if [ "${DEPLOY_FAILURES:-0}" -gt 0 ]; then
        print_banner "SETTINGS NOT FULLY CHANGED" "$YELLOW"
        print_error "$DEPLOY_FAILURES change(s) couldn't be written (see the errors above)." \
            "The run log has the details."
        exit 1
    fi
    if [ "$SETTINGS_TOOL_MODE" == "speakers" ]; then
        print_banner "SPEAKER CONFIGURATION CHANGED"
    else
        print_banner "GAME SETTINGS CHANGED"
    fi
    print_game_settings_summary
    exit 0
fi
