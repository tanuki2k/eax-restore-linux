# ==============================================================================
# ACTION: UNINSTALL FROM GAME
# ==============================================================================
if [ "$SCRIPT_ACTION" == "u" ]; then
    # Two phases, like the install: Phase 1 (steps 1-7) asks every question
    # and changes nothing; Phase 2 does all of it after one "Proceed?". (The
    # install record is the exception: a killed install's is merged back, and
    # one with nothing left to act on is marked finished.)
    # Both phases also look in the game's launcher settings for what the
    # manifest doesn't record: the sound log, turned off unless the player
    # keeps it, and the install's own override when its record is missing.
    # Fixed step count for Phase 1 (1-7) — read by print_step via the
    # STEP_TOTAL global so headers show "N/7. Label" instead of just "N. Label".
    # Step 7 ("Game Settings") only appears when the install changed any.
    STEP_TOTAL=7

    print_banner "UNINSTALL — PHASE 1: CONFIGURATION"

    # Steps 1-2 loop: same restart-on-dead-end mechanism as the install flow
    # (see the comment in config-flow.sh). Two things set RESTART_REQUESTED
    # here: step 1's [R]eturn to the main menu (continue 2, back to it) and
    # the no-prefix / no-AppID dead end in detect_game_environment (back to
    # step 1) — the EAX-impossible checks are install-only.
    while true; do
        RESTART_REQUESTED=""

        print_step 1 "Game Location"
        print_paragraph "This step finds the folder the game is installed in."
        get_game_directory ""
        # Only step 1's [R]eturn to the main menu sets it here.
        [ -n "$RESTART_REQUESTED" ] && continue 2
        check_target_writable "$GAME_DIR" "game folder"

        print_step 2 "Launcher Identification"
        detect_game_environment
        [ -n "$RESTART_REQUESTED" ] && continue

        break
    done

    print_step 3 "Scanning For Installed Files"

    FILES_TO_REMOVE=()
    # Manifest lines with nothing to act on (the file is already gone, or it
    # isn't one of ours); dropped in Phase 2 so they can't keep the manifest
    # from ever reading as uninstalled.
    STALE_MANIFEST_LINES=()
    # Config files the install created, dealt with once their settings are back.
    CREATED_CONFIGS=()
    MANIFEST_REFUSED=0
    INSTALL_MANIFEST="$GAME_DIR/.eax-restore-manifest.txt"
    recover_set_aside "$INSTALL_MANIFEST"
    MANIFEST_FOUND=0
    REG_HAS_COM="n"
    REG_HAS_OVERRIDE="n"
    REG_OVERRIDE_DLL=""
    VCRUN_INSTALLED="n"
    VCRUN_OVERRIDES_ONLY="n"
    EAX_UNIFIED_INSTALLED="n"
    CONFIG_LINES=()
    LAUNCHER_LINES=()
    LAUNCHER_ENV_LINES=()
    # Companion apps' prefix changes (lines tagged with their AppID, see
    # prefix-steps.sh), keyed by AppID; COMPANION_* is filled from them below.
    UNINSTALL_COMPANION_IDS=()
    declare -A UNINSTALL_COMPANION_VCRUN=() UNINSTALL_COMPANION_COM=() UNINSTALL_COMPANION_OVERRIDE=()
    UNINSTALL_COMPANION_VCRUN_REMOVE=()
    COMPANION_IDS=(); COMPANION_NAMES=(); COMPANION_PREFIXES=()

    if [ -s "$INSTALL_MANIFEST" ] && manifest_is_uninstalled "$INSTALL_MANIFEST"; then
        print_task "Reading the install manifest"
        print_status "This game was already uninstalled in a previous run, so there's nothing left to remove." "$GREEN"
        print_status "If you've copied DSOAL/OpenAL files in by hand since, remove those yourself — there's no install record for them." ""
        exit 0
    fi

    if [ -s "$INSTALL_MANIFEST" ]; then
        MANIFEST_FOUND=1
        print_task "Reading the install manifest"
        print_detected "Found" "$INSTALL_MANIFEST"
        declare -A manifest_seen=()
        # The install root, not just the exe folder: a profile's game_root:
        # extra exe folders (AvP's bin_Crossplay/) sit beside it.
        manifest_scope="$(game_install_root)"
        while IFS= read -r manifest_entry; do
            [ -z "$manifest_entry" ] && continue
            case "$manifest_entry" in
                # The format header (MANIFEST_HEADER) and any other comment.
                \#*) continue ;;
                # A companion app's (its AppID after a tab).
                VCRUN$'\t'*|VCRUN:OVERRIDES$'\t'*|REGISTRY:*$'\t'*) note_companion_manifest_line "$manifest_entry"; continue ;;
                "REGISTRY:COM") REG_HAS_COM="y"; continue ;;
                # Bare "REGISTRY:OVERRIDE" (no DLL suffix) is only ever read,
                # never written, by this version of the script — it's kept
                # for backward compatibility with manifests written by older
                # versions, from before the DLL name was appended (when
                # dsound was the only possible override).
                "REGISTRY:OVERRIDE") REG_HAS_OVERRIDE="y"; REG_OVERRIDE_DLL="dsound"; continue ;;
                "REGISTRY:OVERRIDE:dsound") REG_HAS_OVERRIDE="y"; REG_OVERRIDE_DLL="dsound"; continue ;;
                "REGISTRY:OVERRIDE:openal32") REG_HAS_OVERRIDE="y"; REG_OVERRIDE_DLL="openal32"; continue ;;
                "VCRUN") VCRUN_INSTALLED="y"; continue ;;
                "VCRUN:OVERRIDES") VCRUN_OVERRIDES_ONLY="y"; continue ;;
                "EAXUNIFIED") EAX_UNIFIED_INSTALLED="y"; continue ;;
                # Game settings changed in the game's own config files —
                # reverted in step 7, never removed as files.
                CONFIG:*) upgrade_config_line "$manifest_entry"; CONFIG_LINES+=("$UPGRADED_LINE"); continue ;;
                # The DLL override added to Steam's launch options, Heroic's
                # environment variables or Irori's game settings — reverted in
                # step 5.
                LAUNCHER:*) LAUNCHER_LINES+=("$manifest_entry"); continue ;;
                # A variable set beside the override in Heroic (the CPU
                # thread limit) — reverted with it in step 5.
                LAUNCHERENV:*) LAUNCHER_ENV_LINES+=("$manifest_entry"); continue ;;
            esac
            # Only files the install itself puts down, by absolute path: a
            # manifest sits in a folder anyone can write to, and whatever it
            # lists gets deleted.
            manifest_entry="${manifest_entry%$'\r'}"
            # 0.28.x also recorded the folder it copied the HRTF profiles to;
            # it's taken back whole, but only a real folder (remove_legacy_hrtf_dir
            # checks what's in it in Phase 2).
            legacy_dir=0
            if manifest_is_legacy_hrtf_dir "$manifest_entry"; then
                legacy_dir=1
                if [ -L "$manifest_entry" ] || { [ -e "$manifest_entry" ] && [ ! -d "$manifest_entry" ]; }; then legacy_dir=2; fi
            fi
            if [[ "$manifest_entry" == /* && "/$manifest_entry/" != *"/../"* ]] && ! manifest_file_is_ours "$manifest_entry" \
                && manifest_path_in_scope "$manifest_entry" "$manifest_scope" \
                && manifest_records_config "$INSTALL_MANIFEST" "$manifest_entry"; then
                CREATED_CONFIGS+=("$manifest_entry")
                continue
            fi
            if [[ "$manifest_entry" != /* || "/$manifest_entry/" == *"/../"* ]] \
                || { [ "$legacy_dir" -ne 1 ] && ! manifest_file_is_ours "$manifest_entry"; } \
                || ! manifest_path_in_scope "$manifest_entry" "$manifest_scope"; then
                print_warning_arrow "Skipped ${manifest_entry} because it isn't one of the files this script installed."
                STALE_MANIFEST_LINES+=("$manifest_entry")
                MANIFEST_REFUSED=1
                continue
            fi
            [ -n "${manifest_seen[$manifest_entry]:-}" ] && continue
            manifest_seen["$manifest_entry"]=1
            if [ ! -e "$manifest_entry" ] && [ ! -L "$manifest_entry" ]; then
                STALE_MANIFEST_LINES+=("$manifest_entry")
            # A game update or the launcher's file check may have put its own
            # file where ours was.
            elif [ "$legacy_dir" -eq 0 ] && ! looks_like_our_file "$manifest_entry"; then
                print_warning_arrow "Left $(tilde_path "$manifest_entry") as it is, because it's no longer the file this script installed."
                STALE_MANIFEST_LINES+=("$manifest_entry")
            else
                FILES_TO_REMOVE+=("$manifest_entry")
            fi
        done < "$INSTALL_MANIFEST"
    else
        print_task "Scanning for EAX files"
        print_status "No install manifest found (an older version of the script, or it was deleted), so looking for known DSOAL/OpenAL file names." ""
        print_status "Only files that match what this script installs are listed, so a game's own copies are left alone." ""

        TARGET_FILES=("dsound.dll" "dsoal-aldrv.dll" "OpenAL32.dll" "eax.dll" "eaxunified.dll" "alsoft.ini")

        # Check the game folder, plus any extra exe folders the game profile
        # entry lists (GOG's F.E.A.R. Platinum expansions), which an install
        # fills the same way
        if [ "$LAUNCHER_TYPE" == "1" ]; then
            resolve_extra_exe_folders "$APPID" "steam"
        else
            resolve_extra_exe_folders "${HEROIC_APP_NAME:-}" "gog"
        fi
        for scan_dir in "$GAME_DIR" "${EXTRA_GAME_DIRS[@]}"; do
            for file in "${TARGET_FILES[@]}"; do
                looks_like_our_file "$scan_dir/$file" && FILES_TO_REMOVE+=("$scan_dir/$file")
            done
        done

        # Check prefix system folders
        if [ -n "$PREFIX_PATH" ] && [ -d "$PREFIX_PATH/drive_c/windows" ]; then
            for file in "dsound.dll" "dsoal-aldrv.dll" "OpenAL32.dll"; do
                looks_like_our_file "$PREFIX_PATH/drive_c/windows/syswow64/$file" && FILES_TO_REMOVE+=("$PREFIX_PATH/drive_c/windows/syswow64/$file")
                looks_like_our_file "$PREFIX_PATH/drive_c/windows/system32/$file" && FILES_TO_REMOVE+=("$PREFIX_PATH/drive_c/windows/system32/$file")
            done
        fi
    fi

    VCRUN_PRESENT="n"
    if [ "$VCRUN_INSTALLED" == "y" ] || [ "$VCRUN_OVERRIDES_ONLY" == "y" ]; then
        VCRUN_PRESENT="y"
    elif [ -n "$PREFIX_PATH" ] && { is_genuine_dll "$PREFIX_PATH/drive_c/windows/system32/vcruntime140.dll" || is_genuine_dll "$PREFIX_PATH/drive_c/windows/syswow64/vcruntime140.dll"; }; then
        # No manifest record of it, but the runtime is actually there — cover
        # installs done with an older script version, or the standalone
        # VC++-only mode run before manifest tracking existed for it.
        VCRUN_PRESENT="y"
    fi

    # Another game installed into the same prefix needs the DLLs and registry
    # keys in it: its install backed up what this one put there, and removing
    # them would break it. They stay until the last game sharing the prefix is
    # uninstalled.
    PREFIX_SHARED=0
    if [ -n "$PREFIX_PATH" ] && { [ ${#FILES_TO_REMOVE[@]} -gt 0 ] || [ "$REG_HAS_COM" == "y" ] || [ "$REG_HAS_OVERRIDE" == "y" ]; }; then
        scan_with_spinner "Checking whether other games share ${GAME_NAME:-this game}'s prefix" games_sharing_prefix "$PREFIX_PATH" "$GAME_DIR"
        shared_games="$SCAN_RESULT"
        if [ -n "$shared_games" ]; then
            PREFIX_SHARED=1
            # "A", "A and B", "A, B and C", with the verbs to match.
            shared_names="$(while IFS= read -r d; do basename "$d"; done <<< "$shared_games" \
                | awk '{ n[NR] = $0 } END { for (i = 1; i <= NR; i++) printf "%s%s", (i == 1 ? "" : i == NR ? " and " : ", "), n[i] }')"
            shared_use="uses"; shared_be="is"
            if [[ "$shared_games" == *$'\n'* ]]; then shared_use="use"; shared_be="are"; fi
            print_warning_arrow "${shared_names} also ${shared_use} this prefix, so the files and registry keys in it stay for now." \
                "Once ${shared_names} ${shared_be} uninstalled, uninstall ${GAME_NAME:-this game} again to remove them."
            kept_files=()
            for f in "${FILES_TO_REMOVE[@]}"; do [[ "$f" == "$PREFIX_PATH/drive_c/windows/"* ]] || kept_files+=("$f"); done
            FILES_TO_REMOVE=("${kept_files[@]}")
        fi
    fi

    # The game's launcher settings, for what the manifest doesn't record: the
    # sound log, and an override whose record was lost (an install that finds
    # it already set writes none).
    SOUND_LOG=0
    SOUND_LOG_KEEP=0
    if launcher_override_target; then
        SOUND_LOG_TARGET=("$OVERRIDE_LAUNCHER" "$OVERRIDE_FILE" "$OVERRIDE_ID")
        sound_log_is_on && SOUND_LOG=1
        left_over=""
        # Not after a registry override (the launcher's is the player's own),
        # nor when the game's own DLL goes back, as it may need it.
        if [ "$MANIFEST_FOUND" -eq 1 ] && [ "$REG_HAS_OVERRIDE" == "n" ]; then
            for pair in dsound.dll:dsound OpenAL32.dll:openal32; do
                for f in "${FILES_TO_REMOVE[@]}"; do
                    [ "$f" == "$GAME_DIR/${pair%:*}" ] || continue
                    original_backup "$f" >/dev/null || left_over="${pair#*:}"
                    break 2
                done
            done
        fi
        for line in "${LAUNCHER_LINES[@]}"; do
            [[ "$line" == "LAUNCHER:${OVERRIDE_LAUNCHER}"$'\t'"${OVERRIDE_FILE}"$'\t'"${OVERRIDE_ID}"$'\t'* ]] && left_over=""
        done
        if [ -n "$left_over" ]; then
            current="$(launcher_override_get)"
            [ "$OVERRIDE_LAUNCHER" == "steam" ] && current="$(launch_options_without_dsoal_log "$current")"
            if old="$(launcher_value_without_override "$current" "$left_over" "$OVERRIDE_LAUNCHER")"; then
                LAUNCHER_LINES+=("LAUNCHER:${OVERRIDE_LAUNCHER}"$'\t'"${OVERRIDE_FILE}"$'\t'"${OVERRIDE_ID}"$'\t'"${old}"$'\t'"${current}")
            fi
        fi
    fi

    # What was found, one line each — the steps below act on it.
    bak_count=0
    for f in "${FILES_TO_REMOVE[@]}"; do original_backup "$f" >/dev/null && bak_count=$((bak_count + 1)); done
    if [ ${#FILES_TO_REMOVE[@]} -eq 0 ]; then
        if [ "$MANIFEST_FOUND" -eq 1 ]; then print_status "Game files: none left to remove" ""
        else print_status "Game files: none found" ""; fi
    elif [ "$bak_count" -gt 0 ]; then
        print_status "Game files: ${#FILES_TO_REMOVE[@]} (${bak_count} with a backed-up original to put back)" ""
    else
        print_status "Game files: ${#FILES_TO_REMOVE[@]}" ""
    fi
    for line in "${LAUNCHER_LINES[@]}"; do
        mapfile -t -d $'\t' f_fields < <(printf '%s' "${line#LAUNCHER:}")
        OVERRIDE_LAUNCHER="${f_fields[0]}"; OVERRIDE_ID="${f_fields[2]}"
        print_status "Launcher: a DLL override in $(launcher_override_where)" ""
    done
    if [ "$SOUND_LOG" -eq 1 ]; then
        OVERRIDE_LAUNCHER="${SOUND_LOG_TARGET[0]}"; OVERRIDE_ID="${SOUND_LOG_TARGET[2]}"
        print_status "Launcher: sound logging is on in $(launcher_override_where)" ""
    fi
    for line in "${LAUNCHER_ENV_LINES[@]}"; do
        mapfile -t -d $'\t' f_fields < <(printf '%s' "${line#LAUNCHERENV:}")
        OVERRIDE_LAUNCHER="${f_fields[0]}"; OVERRIDE_ID="${f_fields[2]}"
        print_status "Launcher: a CPU thread limit in $(launcher_override_where)" ""
    done
    reg_what=""
    [ "$REG_HAS_COM" == "y" ] && reg_what="COM routing"
    [ "$REG_HAS_OVERRIDE" == "y" ] && reg_what+="${reg_what:+ and }the ${REG_OVERRIDE_DLL:-dsound/openal32} override"
    if [ "$MANIFEST_FOUND" -eq 1 ]; then
        print_status "Registry: ${reg_what:-nothing was added during install}" ""
    fi
    if [ "$VCRUN_INSTALLED" == "y" ]; then
        print_status "VC++ runtime: installed by this script" ""
    elif [ "$VCRUN_PRESENT" == "y" ]; then
        print_status "VC++ runtime: found in the prefix" ""
    fi
    [ "$EAX_UNIFIED_INSTALLED" == "y" ] && print_status "EAX Unified: installed by this script" ""
    [ ${#UNINSTALL_COMPANION_IDS[@]} -gt 0 ] && resolve_uninstall_companions
    if [ ${#CONFIG_LINES[@]} -gt 0 ]; then
        settings_count="$(for line in "${CONFIG_LINES[@]}"; do cut -f1,2 <<< "${line#CONFIG:}"; done | sort -u | wc -l)"
        print_status "Game settings: ${settings_count} changed during install" ""
    fi

    if [ ${#FILES_TO_REMOVE[@]} -eq 0 ] && [ "$REG_HAS_COM" == "n" ] && [ "$REG_HAS_OVERRIDE" == "n" ] && [ "$VCRUN_PRESENT" == "n" ] && [ "$EAX_UNIFIED_INSTALLED" == "n" ] && [ ${#CONFIG_LINES[@]} -eq 0 ] && [ ${#LAUNCHER_LINES[@]} -eq 0 ] && [ ${#LAUNCHER_ENV_LINES[@]} -eq 0 ] \
        && [ ${#COMPANION_IDS[@]} -eq 0 ]; then
        # A record listing only files that are gone or replaced is finished
        # with, or the game would show as installed for good. Not while the
        # prefix is shared (its lines are still to do), nor after a refused
        # line, which may mean the record was read against the wrong folder.
        if [ "$MANIFEST_FOUND" -eq 1 ] && [ "$PREFIX_SHARED" -eq 0 ] && [ "$MANIFEST_REFUSED" -eq 0 ] \
            && [ ${#STALE_MANIFEST_LINES[@]} -gt 0 ]; then
            echo "# EAX Restore: uninstalled on $(date -u +"%Y-%m-%dT%H:%M:%SZ"). Nothing left to remove." > "$INSTALL_MANIFEST"
        fi
        print_status "Nothing from this script was found in the game folder or prefix, so there's nothing to remove." ""
        exit 0
    fi

    print_step 4 "Game Files"
    print_paragraph "This step asks whether to remove the files the install added to ${GAME_NAME:-the game}'s" \
        "folder and put back any originals it replaced."

    # Phase 1 only works out what to do; nothing is removed until Phase 2.
    FINAL_REMOVE=()
    FINAL_RESTORE_TARGETS=()
    FINAL_RESTORE_SOURCES=()
    print_task "Checking game files"
    if [ ${#FILES_TO_REMOVE[@]} -gt 0 ]; then
        noun="files"; [ ${#FILES_TO_REMOVE[@]} -eq 1 ] && noun="file"
        print_status "${#FILES_TO_REMOVE[@]} ${noun} to remove; backed-up originals are put back automatically." ""
        print_warning_arrow "Anything overwritten without a backup can't be recovered — if the game won't start afterwards, use the launcher's verify/repair files option."
        RESTORE_TARGETS=()
        RESTORE_SOURCES=()
        for f in "${FILES_TO_REMOVE[@]}"; do
            BACKUP=$(original_backup "$f")
            if [ -n "$BACKUP" ]; then
                RESTORE_TARGETS+=("$f")
                RESTORE_SOURCES+=("$BACKUP")
            fi
        done

        declare -A HAS_BACKUP
        for t in "${RESTORE_TARGETS[@]}"; do HAS_BACKUP["$t"]=1; done

        print_result "${BOLD}The following files will be removed:" "$YELLOW"
        idx=1
        for f in "${FILES_TO_REMOVE[@]}"; do
            if [ "${HAS_BACKUP[$f]:-0}" == "1" ]; then
                printf "%2d  %s  " "$idx" "$(tilde_path "$f")"; echo -e "${GREEN}(original will be restored)${NC}"
            else
                printf "%2d  %s\n" "$idx" "$(tilde_path "$f")"
            fi
            idx=$((idx + 1))
        done

        # One row per kind of answer (parse_selection's syntax); the number
        # rows only make sense with more than one file.
        if [ ${#FILES_TO_REMOVE[@]} -gt 1 ]; then
            print_result "Which files should be removed?" "$YELLOW"
            printf "  %-9s  %s\n" "Enter" "remove all of them"
            printf "  %-9s  %s\n" "1 2 3" "remove only these (or a range: 1-3)"
            printf "  %-9s  %s\n" "^2" "remove all except 2"
            printf "  %-9s  %s\n" "n" "keep them all"
        else
            print_result "Should this file be removed?" "$YELLOW"
            printf "  %-9s  %s\n" "Enter" "remove it"
            printf "  %-9s  %s\n" "n" "keep it"
        fi
        while true; do
            echo -e -n "> "
            read_answer CONFIRM_UNINSTALL || break
            [[ "$CONFIRM_UNINSTALL" =~ $NO_RE ]] && break
            parse_selection "${#FILES_TO_REMOVE[@]}" "$CONFIRM_UNINSTALL" && break
            if [ ${#FILES_TO_REMOVE[@]} -gt 1 ]; then
                print_result "That's not a valid option — press Enter, type numbers such as 1 2 3, or type n." "$YELLOW"
            else
                print_result "That's not a valid option — press Enter to remove it, or type n to keep it." "$YELLOW"
            fi
        done

        if [[ ! "$CONFIRM_UNINSTALL" =~ $NO_RE ]]; then
            idx=1
            for f in "${FILES_TO_REMOVE[@]}"; do
                if [ "${SELECTED[$idx]}" == "1" ]; then
                    FINAL_REMOVE+=("$f")
                    if [ "${HAS_BACKUP[$f]:-0}" == "1" ]; then
                        for j in "${!RESTORE_TARGETS[@]}"; do
                            if [ "${RESTORE_TARGETS[$j]}" == "$f" ]; then
                                FINAL_RESTORE_TARGETS+=("$f")
                                FINAL_RESTORE_SOURCES+=("${RESTORE_SOURCES[$j]}")
                            fi
                        done
                    fi
                fi
                idx=$((idx + 1))
            done

            # Files left behind stay in the manifest, which is why the "fully
            # uninstalled" marker is only written once nothing is left in it.
            [ ${#FINAL_REMOVE[@]} -eq 0 ] && print_status "Nothing selected, so no files will be removed." "$YELLOW"
        fi
    else
        print_status "No DSOAL/OpenAL files left to remove." ""
    fi

    print_step 5 "Registry and Launcher Cleanup"
    print_paragraph "This step undoes the DLL override and any Wine registry changes the install" \
        "made."

    # Launcher overrides: ask whether to remove each one. If the launcher is
    # running then, Phase 2 asks before closing it (offer_close_launcher).
    LAUNCHER_WORK=0
    print_task "Checking launcher and registry changes"
    if [ ${#LAUNCHER_LINES[@]} -gt 0 ]; then
        for line in "${LAUNCHER_LINES[@]}"; do
            mapfile -t -d $'\t' f_fields < <(printf '%s' "${line#LAUNCHER:}")
            OVERRIDE_LAUNCHER="${f_fields[0]}"; OVERRIDE_FILE="${f_fields[1]}"; OVERRIDE_ID="${f_fields[2]}"
            [ -f "$OVERRIDE_FILE" ] || continue
            where="$(launcher_override_where)"
            print_status "Launcher: the install's DLL override is in ${where}" ""
            if confirm "Remove the DLL override from ${where}?" Y; then
                LAUNCHER_WORK=1
            else
                LAUNCHER_REMOVE_DECLINED["$line"]=1
                print_status "The DLL override will stay in ${where}." "$YELLOW"
            fi
        done
    fi

    if [ "$SOUND_LOG" -eq 1 ]; then
        OVERRIDE_LAUNCHER="${SOUND_LOG_TARGET[0]}"; OVERRIDE_ID="${SOUND_LOG_TARGET[2]}"
        where="$(launcher_override_where)"
        if ! confirm "Turn off sound logging in ${where}?" Y; then
            SOUND_LOG=0; SOUND_LOG_KEEP=1
            print_status "Sound logging will stay on in ${where}." "$YELLOW"
        fi
    fi

    if [ "$MANIFEST_FOUND" -eq 1 ]; then
        if [[ "$REG_HAS_COM" == "y" || "$REG_HAS_OVERRIDE" == "y" ]]; then
            print_status "Registry: ${reg_what} will be removed" ""
            REMOVE_REG="y"
        else
            print_status "Registry: nothing was added during install, so nothing to clean up" ""
            REMOVE_REG="n"
        fi
    else
        print_status "Registry: there's no install manifest to check, so only say yes if you turned on the DLL override or COM routing in the registry during install." ""
        if confirm "Do you want to remove Override/COM keys from the Wine registry?" N; then
            REG_HAS_COM="y"; REG_HAS_OVERRIDE="y"; REMOVE_REG="y"
        else
            REMOVE_REG="n"
        fi
    fi
    if [ "$PREFIX_SHARED" -eq 1 ] && [[ "$REMOVE_REG" =~ $YES_RE ]]; then
        print_status "Left the Wine registry changes in place, because ${shared_names} also ${shared_use} this prefix." ""
        REMOVE_REG="n"
    fi
    if [[ "$REMOVE_REG" =~ $YES_RE ]] && [ -z "$APPID" ] && [ ! -d "$PREFIX_PATH/drive_c" ]; then
        print_note_arrow "No prefix or AppID was found for this game, so there's nothing to clean up in the registry."
        REMOVE_REG="n"
    fi
    for id in "${COMPANION_IDS[@]}"; do
        { [ -n "${UNINSTALL_COMPANION_COM[$id]:-}" ] || [ -n "${UNINSTALL_COMPANION_OVERRIDE[$id]:-}" ]; } \
            && print_status "Registry: will be cleaned up in $(companion_name_for_id "$id")'s prefix too" ""
    done

    print_step 6 "Runtimes in the Prefix"
    print_paragraph "This step checks whether the install added the VC++ 2022 Redistributable or" \
        "Creative's EAX Unified to ${GAME_NAME:-the game}'s prefix."

    UNINSTALL_VCRUN="n"
    print_task "Checking for the VC++ runtime"
    if [ "$VCRUN_PRESENT" == "y" ]; then
        print_status "Found the MS VC++ 2022 Redistributable in this prefix." ""
        print_status "Only remove it if nothing else sharing this prefix needs it." ""
        confirm "Also remove the VC++ 2022 Redistributable from this prefix?" N && UNINSTALL_VCRUN="y"
    else
        print_status "Not installed in this prefix, so nothing to do." ""
    fi
    # Added by this script for one game, so it goes with that game's install.
    UNINSTALL_EAX_UNIFIED="n"
    if [ "$EAX_UNIFIED_INSTALLED" == "y" ]; then
        print_task "Checking for EAX Unified"
        print_status "The install added EAX Unified to ${GAME_NAME:-the game}'s prefix, so it's removed too." ""
        UNINSTALL_EAX_UNIFIED="y"
    fi
    COMPANION_WORK=0
    for i in "${!COMPANION_IDS[@]}"; do
        id="${COMPANION_IDS[$i]}"
        UNINSTALL_COMPANION_VCRUN_REMOVE[i]="n"
        if [ -n "${UNINSTALL_COMPANION_VCRUN[$id]:-}" ]; then
            confirm "Also remove the VC++ 2022 Redistributable from ${COMPANION_NAMES[$i]}'s prefix?" N \
                && UNINSTALL_COMPANION_VCRUN_REMOVE[i]="y"
        fi
        if [ "${UNINSTALL_COMPANION_VCRUN_REMOVE[$i]}" == "y" ] || [ -n "${UNINSTALL_COMPANION_COM[$id]:-}" ] \
            || [ -n "${UNINSTALL_COMPANION_OVERRIDE[$id]:-}" ]; then
            COMPANION_WORK=$(( COMPANION_WORK + 1 ))
        fi
    done

    choose_game_settings_to_revert 7

    if [ ${#FINAL_REMOVE[@]} -eq 0 ] && [ "$LAUNCHER_WORK" -eq 0 ] && [[ ! "$REMOVE_REG" =~ $YES_RE ]] \
        && [ "$UNINSTALL_VCRUN" == "n" ] && [ "$UNINSTALL_EAX_UNIFIED" == "n" ] && [ ${#GAME_SETTINGS_REVERT_GROUPS[@]} -eq 0 ] && [ "$COMPANION_WORK" -eq 0 ] && [ "$SOUND_LOG" -eq 0 ]; then
        print_result "Nothing to change, so the uninstall is finished."
        exit 0
    fi

    # ==============================================================================
    # UNINSTALL PHASE 2: EXECUTION
    # ==============================================================================
    print_banner "UNINSTALL — PHASE 2: EXECUTION"
    if ! confirm "Ready to remove the EAX fix from ${GAME_NAME:-this game}. Proceed?"; then
        print_result "Uninstall cancelled. Nothing was changed." "$YELLOW"
        exit 0
    fi

    # One bar step per STATUS: header below.
    phase_total=0
    [ ${#FINAL_REMOVE[@]} -gt 0 ] && phase_total=$(( phase_total + 1 ))
    [ "$LAUNCHER_WORK" -eq 1 ] && phase_total=$(( phase_total + 1 ))
    [ "$SOUND_LOG" -eq 1 ] && phase_total=$(( phase_total + 1 ))
    [[ "$REMOVE_REG" =~ $YES_RE ]] && phase_total=$(( phase_total + 1 ))
    [ "$UNINSTALL_VCRUN" == "y" ] && phase_total=$(( phase_total + 1 ))
    [ "$UNINSTALL_EAX_UNIFIED" == "y" ] && phase_total=$(( phase_total + 1 ))
    [ ${#GAME_SETTINGS_REVERT_GROUPS[@]} -gt 0 ] && phase_total=$(( phase_total + 1 ))
    phase_total=$(( phase_total + COMPANION_WORK ))
    start_phase_progress "$phase_total"

    if [ ${#FINAL_REMOVE[@]} -gt 0 ]; then
        print_phase_task "Removing game files"
        # A file that couldn't be removed stays in the manifest, so a later
        # uninstall still knows it's ours.
        REMOVED_FILES=()
        for f in "${FINAL_REMOVE[@]}"; do
            if { if manifest_is_legacy_hrtf_dir "$f" && [ -d "$f" ] && [ ! -L "$f" ]; then remove_legacy_hrtf_dir "$f"; else rm -f "$f" 2>/dev/null; fi; } \
                && [ ! -e "$f" ] && [ ! -L "$f" ]; then
                REMOVED_FILES+=("$f")
            else
                print_warning_arrow "Couldn't remove $(tilde_path "$f"), so it stays in the install record."
            fi
        done
        for i in "${!FINAL_RESTORE_TARGETS[@]}"; do
            if mv "${FINAL_RESTORE_SOURCES[$i]}" "${FINAL_RESTORE_TARGETS[$i]}"; then
                print_status "Restored original $(basename "${FINAL_RESTORE_TARGETS[$i]}") in $(dirname "${FINAL_RESTORE_TARGETS[$i]}")"
                # Backups of our own output (older versions made them on a
                # reinstall) are junk; any other is someone's file and stays.
                # Only after the original is back: a failed restore must not
                # cost the player their backups.
                for b in "${FINAL_RESTORE_TARGETS[$i]}".bak.[0-9]*_[0-9]*; do
                    looks_like_our_file "$b" "${FINAL_RESTORE_TARGETS[$i]##*/}" && rm -f "$b"
                done
            else
                print_warning_arrow "Couldn't put back $(basename "${FINAL_RESTORE_TARGETS[$i]}"), so its backup was kept at $(tilde_path "${FINAL_RESTORE_SOURCES[$i]}")."
            fi
        done
        manifest_forget_paths "${REMOVED_FILES[@]}"
        if [ ${#REMOVED_FILES[@]} -eq ${#FINAL_REMOVE[@]} ]; then
            print_status "Selected files removed successfully." "$GREEN"
        else
            print_status "Removed ${#REMOVED_FILES[@]} of ${#FINAL_REMOVE[@]} selected files." "$YELLOW"
        fi
    fi

    if [ "$SOUND_LOG_KEEP" -eq 1 ]; then
        OVERRIDE_LAUNCHER="${SOUND_LOG_TARGET[0]}"; OVERRIDE_FILE="${SOUND_LOG_TARGET[1]}"; OVERRIDE_ID="${SOUND_LOG_TARGET[2]}"
        sound_log_save
    fi

    LAUNCHER_LINES_KEPT=()
    if [ ${#LAUNCHER_LINES[@]} -gt 0 ]; then
        [ "$LAUNCHER_WORK" -eq 1 ] && print_phase_task "Removing the DLL override from the launcher"
        revert_launcher_overrides
    fi
    revert_launcher_env
    # Taking the override out takes the sound log with it. The launcher is
    # still closed then.
    if [ "$SOUND_LOG_KEEP" -eq 1 ]; then
        OVERRIDE_LAUNCHER="${SOUND_LOG_TARGET[0]}"; OVERRIDE_FILE="${SOUND_LOG_TARGET[1]}"; OVERRIDE_ID="${SOUND_LOG_TARGET[2]}"
        if ! sound_log_is_on && ! sound_log_restore; then
            print_warning_arrow "Removing the DLL override turned off sound logging in $(launcher_override_where), and it couldn't be turned back on."
        fi
    fi
    # Whatever happened to the override.
    if [ "$SOUND_LOG" -eq 1 ]; then
        OVERRIDE_LAUNCHER="${SOUND_LOG_TARGET[0]}"; OVERRIDE_FILE="${SOUND_LOG_TARGET[1]}"; OVERRIDE_ID="${SOUND_LOG_TARGET[2]}"
        print_phase_task "Turning off sound logging"
        # Putting the override back may have taken it out already.
        if ! sound_log_is_on; then
            print_status "Turned off sound logging in $(launcher_override_where)." "$GREEN"
        else
            LAUNCHER_CHANGE="dsoal_log"
            if ! wait_for_launcher_closed "$OVERRIDE_LAUNCHER" remove "type 's' to leave it on"; then
                print_status "Left sound logging on in $(launcher_override_where)." "$YELLOW"
            elif sound_log_remove; then
                print_status "Turned off sound logging in $(launcher_override_where)." "$GREEN"
            else
                print_warning_arrow "Couldn't update $(launcher_override_where), so sound logging is still on."
            fi
            LAUNCHER_CHANGE=""
        fi
    fi
    # Once, after every launcher change, so each is only closed and reopened
    # once.
    reopen_launchers

    REG_CLEANED="n"
    if [[ "$REMOVE_REG" =~ $YES_RE ]]; then
        print_phase_task "Cleaning registry"
        reg_dll=""
        if [ "$REG_HAS_OVERRIDE" == "y" ]; then
            # No manifest to say which DLL was overridden (dsound or
            # openal32): clear both.
            reg_dll="${REG_OVERRIDE_DLL:-both}"
        fi
        if remove_prefix_registry "$REG_HAS_COM" "$reg_dll"; then
            REG_CLEANED="y"
            print_status "Registry keys safely removed." "$GREEN"
        else
            print_warning_arrow "The registry keys couldn't be removed from the Wine prefix. The run log has the full output."
        fi
    fi

    if [ "$UNINSTALL_VCRUN" == "y" ]; then
        print_phase_task "Removing the MS VC++ 2022 Redistributable"
        uninstall_vcrun_dependencies
    fi

    if [ "$UNINSTALL_EAX_UNIFIED" == "y" ]; then
        print_phase_task "Removing Creative's EAX Unified"
        uninstall_eax_unified && EAX_UNIFIED_REMOVED="y"
    fi

    # Companion apps' own prefixes (DOOM 3's Resurrection of Evil).
    for i in "${!COMPANION_IDS[@]}"; do
        id="${COMPANION_IDS[$i]}"
        [ "${UNINSTALL_COMPANION_VCRUN_REMOVE[$i]}" == "y" ] || [ -n "${UNINSTALL_COMPANION_COM[$id]:-}" ] \
            || [ -n "${UNINSTALL_COMPANION_OVERRIDE[$id]:-}" ] || continue
        print_phase_task "Cleaning up ${COMPANION_NAMES[$i]}'s Proton prefix"
        with_companion "$i" uninstall_companion_prefix "$i"
    done

    if [ ${#GAME_SETTINGS_REVERT_GROUPS[@]} -gt 0 ]; then
        print_phase_task "Putting back game settings"
        revert_game_settings
    fi

    # A config file the install created goes once its settings are back and
    # nothing else is in it; one with a setting the player kept stays recorded.
    for f in "${CREATED_CONFIGS[@]}"; do
        printf '%s\n' "${GAME_SETTINGS_KEPT[@]}" | grep -qF -- $'\t'"$f"$'\t' && continue
        if config_file_is_bare "$f"; then
            rm -f "$f" && print_status "Removed $(basename "$f"), which the install created."
        elif [ -f "$f" ]; then
            print_status "Left $(basename "$f") in place, because it has other settings in it now."
        fi
        # One that couldn't be removed stays recorded.
        if [ ! -e "$f" ] || ! config_file_is_bare "$f"; then STALE_MANIFEST_LINES+=("$f"); fi
    done

    # Last of all, so an uninstall that stops part way (Ctrl-C, a failed
    # registry cleanup) still has the manifest to go on. What was done is
    # dropped from it: the files removed or restored, the registry keys once
    # they're gone, the VC++ and companion records once nothing is left to
    # undo. Settings the player chose to keep, and launcher overrides left in
    # place, stay in it so a later uninstall can still put them back.
    [ ${#STALE_MANIFEST_LINES[@]} -gt 0 ] && manifest_forget_paths "${STALE_MANIFEST_LINES[@]}"
    kept_lines=("${GAME_SETTINGS_KEPT[@]}" "${LAUNCHER_LINES_KEPT[@]}")
    if [ -f "$INSTALL_MANIFEST" ] && ! manifest_is_uninstalled "$INSTALL_MANIFEST"; then
        # "core" lines are what still needs undoing: files, and registry keys
        # that weren't cleaned. The VC++ and companion records only matter
        # while one of those is left.
        core_left=(); extra_left=()
        while IFS= read -r line; do
            case "$line" in
                \#*|"") ;;
                CONFIG:*|LAUNCHER:*|LAUNCHERENV:*) ;;
                REGISTRY:*$'\t'*|VCRUN$'\t'*|VCRUN:OVERRIDES$'\t'*) extra_left+=("$line") ;;
                REGISTRY:*) [ "$REG_CLEANED" == "y" ] || core_left+=("$line") ;;
                VCRUN|VCRUN:OVERRIDES) [ "$UNINSTALL_VCRUN" == "y" ] || extra_left+=("$line") ;;
                EAXUNIFIED) [ "${EAX_UNIFIED_REMOVED:-n}" == "y" ] || core_left+=("$line") ;;
                *) core_left+=("$line") ;;
            esac
        done < "$INSTALL_MANIFEST"
        local_left=("${core_left[@]}")
        [ ${#core_left[@]} -gt 0 ] && local_left+=("${extra_left[@]}")
        if [ ${#local_left[@]} -eq 0 ] && [ ${#kept_lines[@]} -eq 0 ]; then
            # A marker rather than deleting the manifest: a later uninstall
            # of this game then sees "already cleaned up, nothing to do"
            # instead of falling back to a filename-based guess.
            echo "# EAX Restore: uninstalled on $(date -u +"%Y-%m-%dT%H:%M:%SZ"). Nothing left to remove." > "$INSTALL_MANIFEST"
        else
            { printf '%s\n' "$MANIFEST_HEADER"
              [ ${#local_left[@]} -gt 0 ] && printf '%s\n' "${local_left[@]}"
              [ ${#kept_lines[@]} -gt 0 ] && printf '%s\n' "${kept_lines[@]}"
              true
            } > "$INSTALL_MANIFEST.tmp" && mv -f "$INSTALL_MANIFEST.tmp" "$INSTALL_MANIFEST"
        fi
    fi

    end_phase_progress
    print_run_summary
    print_banner "UNINSTALL COMPLETE!"
    exit 0
fi
