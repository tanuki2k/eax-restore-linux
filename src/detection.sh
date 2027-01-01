# ==============================================================================
# CORE FUNCTIONS
# ==============================================================================

find_local_wine() {
    local found_wine="" root path
    while IFS=$'\t' read -r _ root; do
        path="$root/tools"
        if [ -d "$path" ]; then
            found_wine=$(find "$path" -type f -path "*/bin/wine" -executable 2>/dev/null | head -n 1)
            [ -n "$found_wine" ] && break
        fi
    done < <(heroic_roots)
    echo "$found_wine"
}

# Usage: clean_typed_path <text>
# A typed or pasted path as the folder it names: surrounding spaces trimmed,
# quotes around the whole entry removed ('…', "…", including a terminal's
# '…'\''…' for an apostrophe inside), backslash escapes from a dragged-in
# path undone (Baldur\'s\ Gate), one trailing slash dropped and a leading ~
# expanded. Quotes and apostrophes inside a name are kept.
clean_typed_path() {
    local p="$1"
    p="${p#"${p%%[![:space:]]*}"}"; p="${p%"${p##*[![:space:]]}"}"
    if [ ${#p} -ge 2 ] && [[ "$p" == \'*\' ]]; then
        p="${p:1:${#p}-2}"; p="${p//\'\\\'\'/\'}"
    elif [ ${#p} -ge 2 ] && [[ "$p" == \"*\" ]]; then
        p="${p:1:${#p}-2}"
    elif [[ "$p" == *\\* ]]; then
        p="$(printf '%s' "$p" | sed 's/\\\(.\)/\1/g')"
    fi
    [ "$p" != "/" ] && p="${p%/}"
    [ "$p" == "~" ] && p="$HOME"
    [[ "$p" == "~/"* ]] && p="$HOME/${p:2}"
    printf '%s' "$p"
}

prompt_manual_game_dir() {
    # Usage: prompt_manual_game_dir [back]
    # Prompts for a game .exe folder and cleans the entry (clean_typed_path).
    # Result in GAME_DIR (emptied on EOF or a blank line). Returns 1 on
    # EOF/blank so a caller looping on the read can't spin on closed stdin;
    # callers do their own directory-exists / .exe-count validation
    # afterwards. "back" adds "(or press Enter to go back)" to the question,
    # for a caller that treats a blank line that way.
    # EAX_RESTORE_GAME_DIR answers this once; a retry asks as usual.
    if [ -n "${EAX_RESTORE_GAME_DIR:-}" ]; then
        GAME_DIR="$(clean_typed_path "$EAX_RESTORE_GAME_DIR")"
        EAX_RESTORE_GAME_DIR=""
        [[ "$GAME_DIR" == /* ]] || GAME_DIR="$PWD/$GAME_DIR"
        return 0
    fi
    if [ "${1:-}" == "back" ]; then
        prompt "Enter the full path to the game's .exe folder (or press Enter to go back):"
    else
        prompt "Enter the full path to the game's .exe folder:"
    fi
    if ! read_answer GAME_DIR; then GAME_DIR=""; return 1; fi
    GAME_DIR="$(clean_typed_path "$GAME_DIR")"
    [ -z "$GAME_DIR" ] && return 1
    # The manifest records paths as written, so a typed 'games/Foo' has to
    # become absolute or uninstall would look for it relative to wherever
    # it's run from.
    [[ "$GAME_DIR" == /* ]] || GAME_DIR="$PWD/$GAME_DIR"
    return 0
}

pick_directory_gui() {
    # Usage: pick_directory_gui
    # Opens a native folder-picker dialog via zenity (GNOME/GTK desktops) or
    # kdialog (KDE Plasma), whichever is available — covers the popular
    # desktop environments without pulling in a new dependency by default.
    # Prints the chosen path (empty if cancelled/unavailable/failed). Opens
    # in the Steam library if there is one, else Heroic's games folder, else
    # Irori's default install folder, else home, so most players start right
    # among their games.
    local start="$HOME" root conf path
    root="$(steam_roots | head -n 1 | cut -f2)"
    if [ -n "$root" ] && [ -d "$root/steamapps/common" ]; then start="$root/steamapps/common"
    elif [ -d "$HOME/Games/Heroic" ]; then start="$HOME/Games/Heroic"
    else
        while IFS=$'\t' read -r _ conf; do
            path="$(jq -r '.defaultInstallPath // empty' "$conf/settings.json" 2>/dev/null)"
            [ -n "$path" ] || continue
            path="${path/#\~/$HOME}"
            [ -d "$path" ] && { start="$path"; break; }
        done < <(irori_roots)
    fi
    if command -v zenity &>/dev/null; then
        zenity --file-selection --directory --filename="$start/" --title="Select the game's .exe folder" 2>/dev/null
    elif command -v kdialog &>/dev/null; then
        kdialog --getexistingdirectory "$start" --title "Select the game's .exe folder" 2>/dev/null
    fi
}

show_hidden_folder_tip_popup() {
    # Usage: show_hidden_folder_tip_popup
    # A printed terminal tip is easy to miss once the GUI file picker steals
    # focus, so this shows it as a native popup instead, right before
    # pick_directory_gui opens the picker — the popup's own dismiss click
    # also serves as the "ready to open the picker" acknowledgement a
    # terminal prompt would otherwise need. Only called when have_gui_picker
    # is set, so zenity or kdialog is already known to be present.
    local msg="Pick the folder with the game's .exe.\nSteam games are in a hidden folder: press Ctrl+H to show it."
    if command -v zenity &>/dev/null; then
        zenity --info --title="Choose the game folder" --text="$msg" --ok-label="Continue" --width=350 2>/dev/null
    elif command -v kdialog &>/dev/null; then
        kdialog --msgbox "$msg" --title "Choose the game folder" --ok-label "Continue" 2>/dev/null
    fi
}

# The steps of get_game_directory below. They share its locals (preset, retype,
# action and the flags) through bash's dynamic scope, so they only run from it.

# Prints the common game locations, once per get_game_directory run.
_show_common_locations() {
    [ "$LOCATIONS_SHOWN" -eq 1 ] && return
    # Its own leading blank line, like print_note: it can follow the step
    # divider, the menu's answer or a note directly.
    echo ""
    echo -e "${WHITE}Common game locations:${NC}\n"
    echo -e "${WHITE} Linux Desktop (Steam): ~/.local/share/Steam/steamapps/common/[Game]${NC}"
    echo -e "${WHITE} Steam Deck (SD Card):  /run/media/mmcblk0p1/steamapps/common/[Game]${NC}"
    echo -e "${WHITE} Heroic / GOG:          ~/Games/Heroic/[Game]${NC}"
    echo -e "${WHITE} Irori / GOG:           ~/Games/Irori/[Game]${NC}"
    echo -e "${WHITE} Lutris:                ~/Games/[Game]${NC}"
    echo -e "${WHITE} Bottles:               ~/.local/share/bottles/bottles/[Bottle]/drive_c/…${NC}"
    echo -e "${WHITE} Faugus:                ~/Faugus/[Game]/drive_c/…${NC}"
    LOCATIONS_SHOWN=1
}

# The step's own menu: sets action to scan, gui, manual or main_menu.
_locate_menu() {
    echo ""
    # Build the menu fresh each pass: which options apply can shrink
    # (e.g. a scan that just came up empty stays offered — the user
    # might pick something else next time), and skipping straight to
    # the one available action avoids asking a one-choice "choice".
    local -a menu_keys=() menu_actions=()
    if [ "$can_scan" -eq 1 ]; then
        print_key_option "[S]can your game libraries"
        menu_keys+=("s"); menu_actions+=("scan")
    fi
    if [ "$have_gui_picker" -eq 1 ]; then
        print_key_option "[B]rowse for the game folder"
        menu_keys+=("b"); menu_actions+=("gui")
    fi
    print_key_option "[M]anually type the game path"
    menu_keys+=("m"); menu_actions+=("manual")
    # Uninstall, VC++ runtime install and DSOAL logging come here
    # from the main menu without a locate method, so they get a way
    # back to it (see MAIN_MENU_SHOWN).
    if [ -n "$MAIN_MENU_SHOWN" ]; then
        echo ""
        print_key_option "[R]eturn to the $(return_menu_label)"
        menu_keys+=("r"); menu_actions+=("main_menu")
    fi

    if [ "${#menu_actions[@]}" -eq 1 ]; then
        action="${menu_actions[0]}"
    else
        local choice keys i
        keys="$(IFS=/; echo "${menu_keys[*]}")"
        while [ -z "$action" ]; do
            prompt "How would you like to locate the game? [${keys}]: "
            read_answer choice || exit 0
            choice="${choice,,}"
            for i in "${!menu_keys[@]}"; do
                [ "$choice" == "${menu_keys[$i]}" ] && action="${menu_actions[$i]}"
            done
            [ -n "$action" ] || print_result "That's not a valid option — please type $(join_choices "${menu_keys[@]}")." "$YELLOW"
        done
    fi
}

# The library scan. Returns 0 when get_game_directory is done (a game was picked,
# or the list's [R]eturn asked for the main menu), 1 to show the menu again.
_locate_scan() {
    print_note "the game database is a work in progress. If your game isn't listed, it may" \
        "still support EAX. Choose [M] under the list to type its path yourself."
    # No goes back to the locate menu. EAX_RESTORE_GAME already
    # named the game, so there is nothing to scan blindly.
    if [ -z "$EAX_RESTORE_GAME" ] \
        && ! confirm "Scan your libraries, knowing the game database is a work in progress?"; then
        return 1
    fi
    if scan_game_libraries; then
        echo -e "\n${GREEN}Using: $(tilde_path "$GAME_DIR")${NC}"
        note_game_used "$GAME_DIR"
        return 0
    fi
    # The list's [M]anually / [R]eturn (see SCAN_NEXT).
    case "$SCAN_NEXT" in
        manual) RESTART_REQUESTED=""; preset="manual"; return 1 ;;
        return)
            RESTART_REQUESTED=1
            return 0
            ;;
    esac
    # A scan that bailed (nothing picked, or an EAX-impossible
    # pick where the user chose "different game") drops back to
    # this menu on its own — clear the restart flag so it can't
    # leak past a later successful pick into the Step 1-2 loop.
    # (Started from the main menu, the next pass sets it again
    # to go back there.)
    RESTART_REQUESTED=""
    return 1
}

# Browse with the graphical picker. Returns 1 when no folder was chosen.
_locate_gui() {
    _show_common_locations
    show_hidden_folder_tip_popup
    GAME_DIR=$(pick_directory_gui)
    GAME_DIR="${GAME_DIR%/}"
    if [ -z "$GAME_DIR" ]; then
        print_result "No folder selected." "$YELLOW"
        # No goes back to the locate menu (or the main menu it
        # came from, via back_to_main_menu).
        confirm "Browse for the game folder again?" && preset="gui"
        return 1
    fi
    print_status "Selected: $GAME_DIR" "$DIM"
}

# Checks the folder the player gave. Returns 0 to use it, 1 to ask again
# (GAME_DIR is cleared, and a typed path is asked for again via preset).
_locate_check_dir() {
    if [ -d "$GAME_DIR" ]; then
        if [ "$SCRIPT_ACTION" == "i" ]; then
            EXE_COUNT=$(find "$GAME_DIR" -maxdepth 2 -type f -iname "*.exe" | wc -l)
            if [ "$EXE_COUNT" -eq 0 ]; then
                print_warning "No .exe files were found in this directory or its immediate subfolders."
                if confirm "Are you absolutely sure this is the correct game folder?" N; then return 0; fi
                echo ""
                GAME_DIR=""
                [ "$retype" -eq 1 ] && preset="manual"
                return 1
            fi
        fi
        return 0
    fi
    print_error "Directory not found. Please check the path and try again."
    GAME_DIR=""
    [ "$retype" -eq 1 ] && preset="manual"
    return 1
}

get_game_directory() {
    GAME_DIR=""
    GAME_NAME=""
    GAME_INSTALL_ROOT=""
    EXTRA_GAME_DIRS=()
    SCANNED_APPID=""; SCANNED_DB_ID=""; SCANNED_DB_STORE=""
    SCANNED_LAUNCHER=""
    SCANNED_NOTES_SHOWN=""
    BUILT_IN_CONFIRMED=""
    ROLLBACK_CONFIRMED=""
    OPENAL_NATIVE_MODE=""

    # A game given up front (EAX_RESTORE_GAME_DIR) skips the installed-games list.
    if [ -z "$EAX_RESTORE_GAME_DIR" ] && wants_installed_list && prompt_installed_game; then
        echo -e "\n${GREEN}Using: $(tilde_path "$GAME_DIR")${NC}"
        note_game_used "$GAME_DIR"
        return
    fi
    [ -n "$RESTART_REQUESTED" ] && return

    local can_scan=0
    if [ "$SCRIPT_ACTION" == "i" ] && ensure_game_database; then
        can_scan=1
    elif [ "$SCRIPT_ACTION" == "i" ]; then
        print_note "Library scanning needs the game database," \
            "which isn't available this run — skipping straight to manual entry."
    fi

    local have_gui_picker=0
    gui_picker_available && have_gui_picker=1

    # The main menu's choice (S/B/M) is used once, on the first pass, in
    # place of this step's own menu. A retry — a scan that came up empty, a
    # folder that isn't there, the steps 1-3 restart loop — gets the menu.
    local preset="${LOCATE_METHOD:-}"
    LOCATE_METHOD=""
    [ "$preset" == "scan" ] && [ "$can_scan" -eq 0 ] && preset=""
    [ "$preset" == "gui" ] && [ "$have_gui_picker" -eq 0 ] && preset=""
    # An install started from the main menu's Scan/Browse/Manual has that
    # menu to go back to, so a retry returns there (RESTART_REQUESTED, see
    # MAIN_MENU_SHOWN) instead of showing this step's own menu.
    local back_to_main_menu=0
    [ -n "$preset" ] && [ -n "$MAIN_MENU_SHOWN" ] && back_to_main_menu=1

    LOCATIONS_SHOWN=0
    local retype
    while [ -z "$GAME_DIR" ]; do
        local action=""
        retype=0
        if [ -n "$preset" ]; then
            action="$preset"; preset=""
        elif [ "$back_to_main_menu" -eq 1 ]; then
            RESTART_REQUESTED=1
            return
        else
            _locate_menu
        fi

        case "$action" in
            main_menu)
                RESTART_REQUESTED=1
                return
                ;;
            scan)
                _locate_scan && return
                continue
                ;;
            gui)
                _locate_gui || continue
                ;;
            manual)
                # Before typing or browsing for a path (not before the menu or
                # a scan). A typed path that doesn't work is asked for again;
                # a blank answer goes back.
                [ -n "$EAX_RESTORE_GAME_DIR" ] || _show_common_locations
                prompt_manual_game_dir back && retype=1
                ;;
        esac
        # A blank answer: back, without an error.
        [ -n "$GAME_DIR" ] || continue

        _locate_check_dir || continue
        break
    done

    note_game_used "$GAME_DIR"
}

# Usage: gui_picker_available
# True when a graphical folder picker (zenity or kdialog) is installed, so the
# menus can offer "[B]rowse for the game folder".
gui_picker_available() {
    command -v zenity &>/dev/null || command -v kdialog &>/dev/null
}

# Usage: shortcuts_vdf_entries <shortcuts.vdf>
# One line per entry: appid, name, exe, where its launch options start (-1 when
# it has none), their length and where the entry ends, \x1f between them. The
# offsets are bytes, for editing the file in place.
shortcuts_vdf_entries() {
    # Binary VDF: a type byte (0 map, 1 text, 2 number, 8 end of map), a
    # NUL-ended key, then the value. LC_ALL=C keeps %c to one byte.
    od -An -v -tu1 -w1 "$1" | LC_ALL=C awk '
        function str(  s) { while (i < n && b[i] != 0) s = s sprintf("%c", b[i++]); i++; return s }
        { b[n++] = $1 + 0 }
        END {
            while (i < n) {
                t = b[i++]
                if (t == 8) {
                    if (--depth == 1) printf "%s\037%s\037%s\037%d\037%d\037%d\n", id, name, exe, at, len, i - 1
                    continue
                }
                key = tolower(str())
                if (t == 0) { if (++depth == 2) { id = name = exe = ""; at = -1; len = 0 } }
                else if (t == 1) {
                    start = i; v = str()
                    if (key == "appname") name = v
                    if (key == "exe") { gsub(/^"|"$/, "", v); exe = v }
                    if (key == "launchoptions" && depth == 2) { at = start; len = i - start - 1 }
                } else if (t == 2) {
                    v = b[i] + 256 * b[i+1] + 65536 * b[i+2] + 16777216 * b[i+3]; i += 4
                    if (key == "appid") id = sprintf("%.0f", v)
                } else exit
            }
        }'
}

# Usage: steam_shortcuts
# The games added with Steam's "Add a Non-Steam Game", one per line as
# appid\x1fname\x1fexe, from every account. Only the Windows ones: a native
# program has no Proton prefix.
steam_shortcuts() {
    local root f id name exe
    while IFS=$'\t' read -r _ root; do
        for f in "$root"/userdata/*/config/shortcuts.vdf; do
            [ -f "$f" ] || continue
            while IFS=$'\x1f' read -r id name exe _; do
                [[ "${exe,,}" == *.exe ]] && printf '%s\x1f%s\x1f%s\n' "$id" "$name" "$exe"
            done < <(shortcuts_vdf_entries "$f")
        done
    done < <(steam_roots)
}

# Usage: steam_shortcut_appid <exe folder>
# The appid of the non-Steam shortcut that runs an exe in the folder.
steam_shortcut_appid() {
    local id name exe
    while IFS=$'\x1f' read -r id name exe; do
        [ "$(dirname "$exe")" == "${1%/}" ] && { printf '%s' "$id"; return 0; }
    done < <(steam_shortcuts)
    return 1
}

steam_roots() {
    # Usage: steam_roots
    # Prints "label<TAB>dir" for each Steam install present — native first,
    # then Flatpak (its current and older data layouts), then Snap.
    local d
    for d in "$HOME/.local/share/Steam" "$HOME/.steam/steam"; do
        if [ -d "$d/steamapps" ]; then printf 'native\t%s\n' "$(realpath -m "$d")"; break; fi
    done
    for d in "$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam" "$HOME/.var/app/com.valvesoftware.Steam/data/Steam"; do
        if [ -d "$d/steamapps" ]; then printf 'flatpak\t%s\n' "$(realpath -m "$d")"; break; fi
    done
    for d in "$HOME/snap/steam/common/.local/share/Steam" "$HOME/snap/steam/common/.steam/steam"; do
        if [ -d "$d/steamapps" ]; then printf 'snap\t%s\n' "$(realpath -m "$d")"; break; fi
    done
    return 0
}

steam_root_for_library() {
    # Usage: steam_root_for_library <library dir>
    # Prints "label<TAB>root" for the Steam install that owns a library
    # folder (the one holding steamapps/): the install root itself, or the
    # install whose libraryfolders.vdf lists it. Returns 1 if none does.
    local lib label root
    lib=$(realpath -m "$1")
    while IFS=$'\t' read -r label root; do
        [ -z "$root" ] && continue
        if [ "$root" == "$lib" ] || grep -Fq -e "\"$lib\"" -e "\"${1%/}\"" "$root/steamapps/libraryfolders.vdf" 2>/dev/null; then
            printf '%s\t%s\n' "$label" "$root"
            return 0
        fi
    done < <(steam_roots)
    return 1
}

pin_steam_dir() {
    # Usage: pin_steam_dir   (reads GAME_DIR, sets STEAM_LIBRARY)
    # protontricks picks a Steam install on its own, and with both native
    # and Flatpak Steam present it can pick the one this game isn't in —
    # then the AppID lookup fails even though the prefix is right beside
    # the game. Exporting STEAM_DIR (which protontricks honours) pins it to
    # the install that owns the game's library, for every protontricks call
    # after this. A STEAM_DIR the user set themselves is left alone.
    local owner label root
    STEAM_LIBRARY="${GAME_DIR%%/steamapps/common/*}"
    # A non-Steam shortcut's game can be anywhere; its prefix is in a Steam install.
    if [[ "$GAME_DIR" != */steamapps/common/* ]] && [ -n "${APPID:-}" ]; then
        while IFS=$'\t' read -r _ root; do
            [ -d "$root/steamapps/compatdata/$APPID" ] && { STEAM_LIBRARY="$root"; break; }
        done < <(steam_roots)
    fi
    if [ -n "$STEAM_DIR" ] && [ -z "$STEAM_DIR_PINNED" ]; then
        log_cmd "steam: library $STEAM_LIBRARY; STEAM_DIR was set by the user ($STEAM_DIR), leaving it"
        return 0
    fi
    if owner=$(steam_root_for_library "$STEAM_LIBRARY"); then
        IFS=$'\t' read -r label root <<< "$owner"
        export STEAM_DIR="$root"; STEAM_DIR_PINNED=1
        log_cmd "steam: library $STEAM_LIBRARY belongs to the $label Steam; STEAM_DIR=$STEAM_DIR for protontricks"
    else
        [ -n "$STEAM_DIR_PINNED" ] && unset STEAM_DIR
        STEAM_DIR_PINNED=""
        log_cmd "steam: no Steam install lists library $STEAM_LIBRARY (found: $(steam_roots | tr '\t\n' ': ')), leaving protontricks to search"
    fi
}

heroic_roots() {
    # Usage: heroic_roots
    # Prints "label<TAB>dir" for each Heroic config folder present — native
    # first, then Flatpak. Both can exist side by side, each with its own
    # library and GamesConfig, so every lookup walks both.
    local native
    native="$(xdg_home config)/heroic"
    [ -d "$native" ] && printf 'native\t%s\n' "$native"
    [ -d "$HOME/.var/app/com.heroicgameslauncher.hgl/config/heroic" ] && printf 'flatpak\t%s\n' "$HOME/.var/app/com.heroicgameslauncher.hgl/config/heroic"
    return 0
}

heroic_installed_jsons() {
    # Usage: heroic_installed_jsons
    # Every installed.json under a Heroic config folder (native and Flatpak,
    # all stores), one path per line.
    local root
    while IFS=$'\t' read -r _ root; do
        find "$root" -type f -name "installed.json" 2>/dev/null
    done < <(heroic_roots)
}

heroic_installed_records() {
    # Usage: heroic_installed_records <installed.json>
    # One "install_path<TAB>app_name" line per installed game. GOG's, Epic's
    # and older Heroic files spell the keys differently (install_path/
    # installPath, app_name/appName) and nest them at different depths, so
    # jq walks the whole file for any object with an install path.
    jq -r '.. | objects | select((.install_path // .installPath) != null)
        | [(.install_path // .installPath), (.app_name // .appName // "")] | join("\t")' "$1" 2>/dev/null
}

heroic_json_value() {
    # Usage: heroic_json_value <file> <key>
    # First "key": "value" string in a Heroic JSON file (empty if missing).
    # Heroic writes one key per line, so no jq needed.
    grep -m 1 "\"$2\"[[:space:]]*:[[:space:]]*\"" "$1" 2>/dev/null | awk -F '"' '{print $4}'
}

heroic_prefix_name() {
    # Usage: heroic_prefix_name <title>
    # The folder name Heroic gives a game's default prefix: the title with
    # the characters its removeSpecialcharacters() drops taken out (so
    # "Baldur's Gate 2" becomes "Baldurs Gate 2"). GOG install folders are
    # named the same way.
    printf '%s' "$1" | sed "s/[:|/*?<>\\\\&{}%\$@\`!+'\"™®]//g"
}

heroic_configs_for_prefix() {
    # Usage: heroic_configs_for_prefix <prefix>
    # Every GamesConfig/<id>.json (native and Flatpak) whose winePrefix is
    # exactly this prefix, with or without a trailing slash.
    local p="${1%/}" root
    while IFS=$'\t' read -r _ root; do
        [ -z "$root" ] && continue
        grep -lF -e "\"winePrefix\": \"$p\"" -e "\"winePrefix\": \"$p/\"" "$root"/GamesConfig/*.json 2>/dev/null
    done < <(heroic_roots)
}

# The steps of detect_heroic_prefix_verbose below. They share its locals (target_dir,
# root, id, title and the m_* matches) through bash's dynamic scope, so they only
# run from it.

# Matches target_dir against the install paths in a Heroic config folder's
# installed.json files. Sets id, gog and title when the game is there.
_heroic_find_installed() {
    local json_file install_path record_app_name
    while IFS= read -r json_file; do
        [ -z "$json_file" ] && continue
        # Match by install_path rather than a raw substring search, since the
        # user-supplied GAME_DIR may point at a subfolder of the actual
        # install (e.g. GameName/bin/x64) rather than the install root itself.
        while IFS=$'\t' read -r install_path record_app_name; do
            [ -z "$install_path" ] && continue
            if [ "$target_dir" == "$install_path" ] || [[ "$target_dir" == "$install_path"/* ]]; then
                id="$record_app_name"; gog="$record_app_name"; title="$(basename "$install_path")"
            fi
        done < <(heroic_installed_records "$json_file")
        if [ -n "$id" ]; then log_cmd "heroic: matched in $json_file (ID $id)"; break; fi
    done < <(find "$root" -type f -name "installed.json" 2>/dev/null)
}

# The sideloaded games ("Add Game") in sideload_apps/library.json. Sets id,
# title and is_sideload when the game is there.
_heroic_find_sideload() {
    local json_file record_app_name record_title folder_name executable
    print_status "Checking $shown Heroic's manually added games..." "" >&2
    json_file="$root/sideload_apps/library.json"
    if [ -f "$json_file" ]; then
        # library.json nests an "install": {...} object inside each game,
        # so the RS="}" record split used for installed.json above would
        # cut each game in half. Track brace depth instead and emit one
        # line per game object (depth 2) when it closes. Fields are split on
        # \037 rather than tab: read collapses runs of whitespace IFS, which
        # would shift fields over whenever one (e.g. folder_name) is empty.
        while IFS=$'\037' read -r record_app_name record_title folder_name executable; do
            [ -z "$record_app_name" ] && continue
            [ -z "$folder_name" ] && [ -n "$executable" ] && folder_name=$(dirname "$executable")
            [ -z "$folder_name" ] && continue
            if [ "$target_dir" == "$folder_name" ] || [[ "$target_dir" == "$folder_name"/* ]]; then
                id="$record_app_name"; title="$record_title"; is_sideload=1
                break
            fi
        done < <(awk 'function val(s, key) { sub("^.*\"" key "\"[ \t]*:[ \t]*\"", "", s); sub(/".*$/, "", s); return s }
            { line = $0
              if (depth == 2) { if (line ~ /"app_name"[ \t]*:/) an = val(line, "app_name"); if (line ~ /"title"[ \t]*:/) ti = val(line, "title"); if (line ~ /"folder_name"[ \t]*:/) fn = val(line, "folder_name") }
              if (line ~ /"executable"[ \t]*:/) ex = val(line, "executable")
              opens = gsub(/{/, "{", line); closes = gsub(/}/, "}", line); depth += opens - closes
              if (closes > 0 && depth <= 1 && an != "") { print an "\037" ti "\037" fn "\037" ex; an = ""; ti = ""; fn = ""; ex = "" } }' "$json_file")
        [ -n "$id" ] && log_cmd "heroic: matched in $json_file (ID $id, title \"$title\")"
    fi
}

# Heroic's shared prefix for a game with no prefix of its own, and failing that
# the places a per-game default prefix is usually created. Sets prefix and source.
_heroic_shared_prefix() {
    # No winePrefix of its own (Heroic 2.22.1's "Add Game" never saved
    # one — Heroic PR #5827) means Heroic launches the game with its
    # global prefix: config.json's "winePrefix", or <prefix folder>/shared
    # when that's unset (game_config.ts: `winePrefix || sharedWinePrefix`).
    # On older installs that global prefix is .../Prefixes/default itself.
    print_status "No prefix of its own, so checking Heroic's shared prefix..." "" >&2
    local default_dir global_prefix cand
    default_dir=$(heroic_json_value "$root/config.json" defaultWinePrefixDir)
    [ -z "$default_dir" ] && default_dir=$(heroic_json_value "$root/config.json" defaultWinePrefix)
    default_dir="${default_dir/#\~/$HOME}"
    global_prefix=$(heroic_json_value "$root/config.json" winePrefix)
    global_prefix="${global_prefix/#\~/$HOME}"
    log_cmd "heroic: $root/config.json winePrefix=\"$global_prefix\" defaultWinePrefixDir/defaultWinePrefix=\"$default_dir\""
    if [ -n "$global_prefix" ]; then
        prefix="${global_prefix%/}"
    elif [ -n "$default_dir" ]; then
        prefix="${default_dir%/}/shared"
    fi
    if [ -n "$prefix" ]; then
        source="shared"
        log_cmd "heroic: no winePrefix of its own, so Heroic uses its shared prefix $prefix ($( [ -d "$prefix/drive_c" ] && echo "exists" || echo "not created yet"))"
    fi
    local fp_data="$HOME/.var/app/com.heroicgameslauncher.hgl/data/heroic/prefixes"
    # What actually exists in each prefix folder, so a report shows
    # the real names.
    local base names seen=""
    for base in ${default_dir:+"$default_dir"} "$HOME/Games/Heroic/Prefixes" "$HOME/Games/Heroic/Prefixes/default" "$fp_data/default" "$fp_data"; do
        base="${base%/}"
        [ -d "$base" ] || continue
        [[ "$seen" == *"|$base|"* ]] && continue
        seen+="|$base|"
        names=$(find "$base" -mindepth 1 -maxdepth 1 -type d ! -name drive_c ! -name dosdevices -printf '"%f"\n' 2>/dev/null | head -n 30 | tr '\n' ' ')
        log_cmd "heroic: prefixes in $base: ${names:-none}"
    done
    # Last resort, only when config.json names no prefix at all: the
    # places a per-game default prefix is usually created.
    if [ -z "$prefix" ]; then
        local -a cands=()
        [ -n "$title" ] && cands+=("$HOME/Games/Heroic/Prefixes/$(heroic_prefix_name "$title")" "$HOME/Games/Heroic/Prefixes/default/$(heroic_prefix_name "$title")")
        cands+=("$HOME/Games/Heroic/Prefixes/$id" "$HOME/Games/Heroic/Prefixes/default/$id")
        [ -n "$title" ] && cands+=("$fp_data/default/$(heroic_prefix_name "$title")" "$fp_data/$(heroic_prefix_name "$title")")
        for cand in "${cands[@]}"; do
            if [ -d "$cand" ]; then log_cmd "heroic: candidate $cand exists"; prefix="$cand"; source="default"; break; fi
            log_cmd "heroic: candidate $cand not found"
        done
    fi
}

# Works out the prefix Heroic launches the game with. Sets prefix and source.
_heroic_resolve_prefix() {
    local conf="$root/GamesConfig/$id.json"
    if [ -f "$conf" ]; then
        prefix=$(heroic_json_value "$conf" winePrefix)
        log_cmd "heroic: $conf winePrefix=\"$prefix\" wineVersion=\"$(heroic_json_value "$conf" name)\" [$(heroic_json_value "$conf" type)]"
    else
        log_cmd "heroic: $conf not found"
    fi
    if [ -n "$prefix" ]; then
        source="explicit"
    else
        _heroic_shared_prefix
    fi
}

# Notes when native and Flatpak Heroic know the game under different prefixes.
_heroic_note_differing_prefixes() {
    local i
    for i in "${!m_id[@]}"; do
        if [ "$i" -ne "$pick" ] && [ -n "${m_prefix[$i]}" ] && [ "${m_prefix[$i]%/}" != "${m_prefix[$pick]%/}" ]; then
            local shown_pick="${m_label[$pick]}" shown_other="${m_label[$i]}"
            [ "$shown_pick" == "flatpak" ] && shown_pick="Flatpak"
            [ "$shown_other" == "flatpak" ] && shown_other="Flatpak"
            print_note "${m_title[$pick]:-this game} is set up in both native and Flatpak" \
                "Heroic, and each one uses a different prefix:" \
                "  $shown_pick: ${m_prefix[$pick]}" \
                "  $shown_other: ${m_prefix[$i]}" \
                "The $shown_pick one is suggested below — if you play it from the other" \
                "Heroic, answer no and enter that prefix instead." >&2
            break
        fi
    done
}

detect_heroic_prefix_verbose() {
    # Usage: detect_heroic_prefix_verbose <game dir>
    # Finds the game in Heroic's library (installed.json for store games,
    # sideload_apps/library.json for ones added with "Add Game") in every
    # Heroic install present, and works out the prefix Heroic launches it
    # with: the explicit winePrefix in its GamesConfig/<id>.json, else
    # Heroic's own default (config.json's defaultWinePrefix + the title).
    # Progress goes to stderr and the details to the run log; when the game
    # is found, stdout gets one \x1f-separated line:
    #   prefix, GOG app_name (empty for sideloaded), Heroic ID,
    #   prefix source (explicit|default, empty if none), title, config root
    local target_dir="$1"
    local label root
    local -a m_label=() m_root=() m_id=() m_gog=() m_title=() m_prefix=() m_source=()

    print_task "Scanning Heroic configuration files" >&2
    log_cmd "heroic: looking up $target_dir"
    if [ -z "$(heroic_roots)" ]; then log_cmd "heroic: no config folder (native or flatpak) found"; fi

    while IFS=$'\t' read -r label root; do
        [ -z "$root" ] && continue
        log_cmd "heroic: $label config folder $root"
        local id="" gog="" title="" is_sideload=0 shown="$label"
        [ "$label" == "flatpak" ] && shown="Flatpak"

        print_status "Looking for the game in $shown Heroic's library..." "" >&2
        _heroic_find_installed

        # Games added manually via Heroic's "Add Game" (sideloaded) aren't in any
        # installed.json -- Heroic lists them in sideload_apps/library.json, keyed
        # by folder_name. Their prefix still lives in GamesConfig/<app_name>.json.
        if [ -z "$id" ]; then _heroic_find_sideload; fi

        if [ -z "$id" ]; then log_cmd "heroic: not in the $label library"; continue; fi

        if [ "$is_sideload" -eq 1 ]; then
            print_status "Found in $shown Heroic's manually added games: ${BOLD}${title:-$id}${NC}" "" >&2
        else
            print_status "Found in $shown Heroic's library: ${BOLD}${title:-$id}${NC}" "" >&2
        fi
        print_status "Reading ${title:-the game}'s Heroic settings..." "" >&2
        local prefix="" source=""
        _heroic_resolve_prefix

        # Callers treat the returned app_name as a GOG ID (game database lookups,
        # find_heroic_install_path). A sideloaded game's app_name is a random
        # Heroic-generated ID, so hand back an empty one for those.
        m_label+=("$label"); m_root+=("$root"); m_id+=("$id"); m_gog+=("$gog")
        m_title+=("$title"); m_prefix+=("$prefix"); m_source+=("$source")
    done < <(heroic_roots)

    [ "${#m_id[@]}" -eq 0 ] && { print_status "Search complete. No prefix found." "$YELLOW" >&2; return 0; }

    # First install that yields a prefix wins; if both installs know the game
    # under different prefixes, say so — only the Heroic the user actually
    # launches it from matters.
    local i pick=0
    for i in "${!m_id[@]}"; do
        if [ -n "${m_prefix[$i]}" ]; then pick=$i; break; fi
    done
    _heroic_note_differing_prefixes

    [ -z "${m_prefix[$pick]}" ] && print_status "Search complete. No prefix found." "$YELLOW" >&2
    printf '%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\n' "${m_prefix[$pick]}" "${m_gog[$pick]}" "${m_id[$pick]}" \
        "${m_source[$pick]}" "${m_title[$pick]}" "${m_root[$pick]}"
}

check_heroic_prefix_match() {
    # Usage: check_heroic_prefix_match   (returns 1 to ask for a new prefix)
    # A prefix can pass the drive_c check and still not be the one Heroic
    # launches this game with — typed by hand, or left over from an earlier
    # "Add Game" entry — and then the DLL override lands where the game
    # never looks (issue #2). Compares PREFIX_PATH with the game's own
    # Heroic settings and with which Heroic entries claim that prefix. A
    # guessed default that doesn't exist never warns, to avoid false alarms.
    [ -n "$HEROIC_GAME_ID" ] || return 0
    local current expected title="${HEROIC_GAME_TITLE:-this game}" f claimers="" own=0 other=0 reason=""
    current=$(realpath -m "$PREFIX_PATH" 2>/dev/null || echo "${PREFIX_PATH%/}")
    expected=""
    [ -n "$HEROIC_EXPECTED_PREFIX" ] && expected=$(realpath -m "$HEROIC_EXPECTED_PREFIX" 2>/dev/null || echo "${HEROIC_EXPECTED_PREFIX%/}")
    while IFS= read -r f; do
        [ -z "$f" ] && continue
        claimers+="${claimers:+, }$f"
        if [ "$(basename "$f" .json)" == "$HEROIC_GAME_ID" ]; then own=1; else other=1; fi
    done < <(heroic_configs_for_prefix "$PREFIX_PATH")
    log_cmd "heroic prefix check: ID $HEROIC_GAME_ID, Heroic's prefix ${expected:-unknown} (${HEROIC_PREFIX_SOURCE:-none}), using $current, claimed by: ${claimers:-no GamesConfig}"

    # own=1 means this game's own settings (in either Heroic install) use
    # this prefix, which is never a mismatch.
    if [ "$own" -eq 1 ]; then
        :
    elif [[ "$HEROIC_PREFIX_SOURCE" == "explicit" || "$HEROIC_PREFIX_SOURCE" == "shared" ]] && [ "$expected" != "$current" ]; then
        reason="$HEROIC_PREFIX_SOURCE"
    elif [ "$other" -eq 1 ] && [ "$expected" != "$current" ]; then
        reason="other"
    fi
    [ -z "$reason" ] && return 0

    # No prefix of its own: Heroic launches the game in its shared prefix, so
    # that's simply where EAX has to go -- no reason to ask. If Heroic hasn't
    # created it yet, the same launch-once-and-check-again loop as the prefix
    # step; No keeps the prefix already chosen.
    if [ "$reason" == "shared" ]; then
        while [ ! -d "$HEROIC_EXPECTED_PREFIX/drive_c" ]; do
            print_note "$title has no prefix of its own in Heroic, so it runs in Heroic's" \
                "shared prefix, which Heroic hasn't created yet:" \
                "  $HEROIC_EXPECTED_PREFIX"
            print_paragraph "Heroic creates it the first time it launches $title." \
                "Please launch the game at least once, close it, and try again."
            if ! confirm "Check for Heroic's shared prefix again?"; then
                log_cmd "heroic prefix check: shared prefix $HEROIC_EXPECTED_PREFIX not created; user kept $PREFIX_PATH"
                return 0
            fi
        done
        print_note "$title has no prefix of its own in Heroic, so it runs in Heroic's" \
            "shared prefix — using that one instead:" \
            "  $HEROIC_EXPECTED_PREFIX" \
            "Other games without a prefix of their own use it too."
        PREFIX_PATH="$HEROIC_EXPECTED_PREFIX"
        print_status "Using: $PREFIX_PATH" "$GREEN"
        log_cmd "heroic prefix check: no prefix of its own, switched to Heroic's shared prefix $PREFIX_PATH"
        return 0
    fi

    if [ "$reason" == "explicit" ]; then
        print_warning "Heroic runs $title in a different prefix" \
            "from the one you entered, so EAX wouldn't reach the game from there:" \
            "  $HEROIC_EXPECTED_PREFIX"
    else
        print_warning "This prefix belongs to a different game in Heroic's library," \
            "so it's probably not where $title runs. Its Heroic settings" \
            "(Settings -> WINE) show the WinePrefix folder the game actually uses."
        log_cmd "heroic prefix check: prefix belongs to $claimers"
    fi

    if [ -n "$HEROIC_EXPECTED_PREFIX" ] && [ -d "$HEROIC_EXPECTED_PREFIX/drive_c" ]; then
        [ "$reason" == "other" ] && print_status "A prefix named after $title exists: $HEROIC_EXPECTED_PREFIX" "$WHITE"
        if confirm "Use the prefix Heroic uses for $title instead?" Y; then
            PREFIX_PATH="$HEROIC_EXPECTED_PREFIX"
            print_status "Using: $PREFIX_PATH" "$GREEN"
            log_cmd "heroic prefix check: switched to $PREFIX_PATH"
            return 0
        fi
    elif confirm "Enter a different prefix path?" N; then
        log_cmd "heroic prefix check: user chose to enter another prefix"
        return 1
    fi
    log_cmd "heroic prefix check: user kept $PREFIX_PATH"
    return 0
}

find_heroic_install_path() {
    # Usage: find_heroic_install_path <gog_app_name_id>
    # Looks up a Heroic-tracked GOG game's install_path by its (confusingly
    # named) numeric app_name/appName ID. detect_heroic_prefix_verbose above
    # discovers this same install_path internally too, but only while
    # matching FROM a target directory, and doesn't expose it back to its
    # caller — this is for callers that already have the ID (e.g. from a
    # confirmed prefix) and just need the folder, to read the game's real
    # name off its own install metadata rather than the curated JSON.
    local want="$1"
    [ -z "$want" ] && return
    local json_file
    heroic_installed_jsons | while IFS= read -r json_file; do
        [ -z "$json_file" ] && continue
        heroic_installed_records "$json_file" | awk -F'\t' -v want="$want" '$2 == want { print $1; exit }'
    done | head -n 1
}

# ---- Irori -------------------------------------------------------------------
# Irori is a launcher in its own right rather than a Wine build inside
# Heroic: it keeps its libraries and per-game settings under its own config
# folder, and its games get the DLL override in those settings, the way
# Heroic's do.

irori_roots() {
    # Usage: irori_roots
    # Prints "label<TAB>dir" for each Irori config folder present — a
    # relocated IRORI_HOME first, then native, then Flatpak (app.irori.Irori).
    # More than one can exist side by side, each with its own libraries and
    # per-game settings, so every lookup walks them all. IRORI_HOME puts
    # config, data and cache under one root, so its config folder is
    # <root>/config with no "irori" folder of its own, and Irori gives it
    # precedence over the default folders. Irori's other portable layouts
    # aren't covered: the script only knows these.
    local native root
    if root="$(irori_home_root config)"; then
        printf 'relocated\t%s\n' "$root/config"
    fi
    native="$(xdg_home config)/irori"
    [ -d "$native" ] && printf 'native\t%s\n' "$native"
    [ -d "$HOME/.var/app/app.irori.Irori/config/irori" ] && printf 'flatpak\t%s\n' "$HOME/.var/app/app.irori.Irori/config/irori"
    return 0
}

irori_cache_roots() {
    # Usage: irori_cache_roots
    # Prints "label<TAB>dir" for each Irori cache folder present, in the same
    # order as irori_roots. The cache holds the store API caches Irori shows
    # the game's title from (paths.rs's cache: store_cache_dir), the way the
    # config folder holds its libraries. A relocated IRORI_HOME's cache is
    # <root>/cache. As for irori_roots, XDG_CACHE_HOME moves the native
    # folder and Irori's other portable layouts aren't covered.
    local native root
    if root="$(irori_home_root cache)"; then
        printf 'relocated\t%s\n' "$root/cache"
    fi
    native="$(xdg_cache)/irori"
    [ -d "$native" ] && printf 'native\t%s\n' "$native"
    [ -d "$HOME/.var/app/app.irori.Irori/cache/irori" ] && printf 'flatpak\t%s\n' "$HOME/.var/app/app.irori.Irori/cache/irori"
    return 0
}

irori_sanitize() {
    # Usage: irori_sanitize <string>
    # The folder/file name Irori derives from a title or app name
    # (paths.rs's sanitize()): / \ : * ? " < > | each become _, and a name
    # of only dots and spaces becomes _. Unlike Heroic's title scrubbing
    # (heroic_prefix_name), apostrophes and spaces are KEPT, so "Baldur's
    # Gate 2" gets a settings file and prefix folder named "Baldur's Gate 2".
    local s="$1"
    s="${s//\//_}"
    s="${s//\\/_}"
    s="${s//:/_}"
    s="${s//\*/_}"
    s="${s//\?/_}"
    s="${s//\"/_}"
    s="${s//</_}"
    s="${s//>/_}"
    s="${s//|/_}"
    if [ -n "$s" ] && [[ "$s" =~ ^[.[:space:]]*$ ]]; then s="_"; fi
    printf '%s' "$s"
}

irori_record_files() {
    # Usage: irori_record_files [root]
    # Every installed-games record file under an Irori config folder
    # (native and Flatpak), one "runner<TAB>path" line per file — the
    # runner is the folder name Irori keeps its per-game settings under
    # (games/<runner>/<app>.json). With a root, only that install's record
    # files: a game matched in one install has to be resolved against that
    # same install's settings and reported with that install's root, or its
    # prefix and DLL override land in the other Irori.
    local root want="$1"
    while IFS=$'\t' read -r _ root; do
        [ -n "$want" ] && [ "$root" != "$want" ] && continue
        [ -f "$root/stores/gog/installed.json" ] && printf 'gog\t%s\n' "$root/stores/gog/installed.json"
        [ -f "$root/stores/legendary/installs.json" ] && printf 'legendary\t%s\n' "$root/stores/legendary/installs.json"
        [ -f "$root/stores/sideload/library.json" ] && printf 'sideload\t%s\n' "$root/stores/sideload/library.json"
        [ -f "$root/stores/emulation/library.json" ] && printf 'emulation\t%s\n' "$root/stores/emulation/library.json"
        [ -f "$root/stores/recomp/installed.json" ] && printf 'recomp\t%s\n' "$root/stores/recomp/installed.json"
    done < <(irori_roots)
    return 0
}

irori_records() {
    # Usage: irori_records <runner> <file>
    # One \x1f-separated line per installed game: install_path, app_name,
    # title, prefix_name (sideload only), store_prefix (Epic only — the
    # prefix an imported install came from), is_dlc, executable (sideload
    # only — the file the record launches). A sideloaded game's record has
    # nothing else to go by: its app_name is one Irori made up, and the game
    # database has no profiles for a store that isn't Steam or GOG. \x1f
    # rather than tab, like the runner reads above: several fields are
    # routinely empty, and tab is IFS whitespace, so read would collapse runs
    # of them and shift the rest to the left. GOG's file is camelCase under
    # "installed", Epic's library.json is a map keyed by app name
    # (legendary-compatible, snake_case fields, app_name defaulting to the
    # key), sideload's library.json nests its apps under "apps" and names
    # their folder install_folder (or, like Irori's install_dir(), the exe's
    # folder), emulation's library.json nests ROMs under "entries", and
    # recomp's installed.json is a map keyed by app name.
    case "$1" in
        gog) jq -r '.installed[]? | [(.install_path // ""), (.appName // ""), "", "", "", ((.is_dlc // false) | tostring)] | join("\u001f")' "$2" 2>/dev/null ;;
        legendary) jq -r 'to_entries[]? | [(.value.install_path // ""), (if (.value.app_name // "") != "" then .value.app_name else .key end), (.value.title // ""), "", (.value.wine_prefix // ""), ((.value.is_dlc // false) | tostring), (.value.executable // "")] | join("\u001f")' "$2" 2>/dev/null ;;
        sideload) jq -r '.apps[]? | . as $a | [(($a.install_folder // "") | if . != "" then . else ($a.executable // "" | sub("/[^/]*$"; "")) end), ($a.app_name // ""), ($a.title // ""), ($a.prefix_name // ""), "", "false", ($a.executable // "")] | join("\u001f")' "$2" 2>/dev/null ;;
        emulation) jq -r '.entries[]? | [(.root // ""), (.appName // ""), (.title // ""), "", "", "false"] | join("\u001f")' "$2" 2>/dev/null ;;
        recomp) jq -r 'to_entries[]? | [(.value.install_path // ""), .key, (.value.title // ""), "", "", "false"] | join("\u001f")' "$2" 2>/dev/null ;;
    esac
    return 0
}

irori_gog_library_title() {
    # Usage: irori_gog_library_title <app name>
    # The title Irori shows for a GOG game, read the way Irori's own game page
    # does: the catalogue it caches under stores/gog/library.json (its
    # title_of()), keyed by app name. installed.json has no title for a GOG
    # game, so without this the script falls back to the install folder's name
    # and names the prefix after that, while Irori names it after the title —
    # "Fallout Tactics Classic", not "Fallout Tactics". Prints nothing when no
    # Irori cache has the game or the entry has no title.
    local want="$1" _ root lib title
    [ -n "$want" ] || return 0
    while IFS=$'\t' read -r _ root; do
        [ -z "$root" ] && continue
        lib="$root/stores/gog/library.json"
        [ -f "$lib" ] || continue
        title=$(jq -r --arg id "$want" 'select(type == "array") | .[] | select((.app_name // "") == $id) | (.title // "") | select(. != "")' "$lib" 2>/dev/null | head -n 1)
        [ -n "$title" ] && { printf '%s' "$title"; return 0; }
    done < <(irori_cache_roots)
    return 0
}

irori_prefixes_root() {
    # Usage: irori_prefixes_root <settings.json>
    # Where Irori creates a game's default prefix: defaultWinePrefixDir
    # when set, else <defaultInstallPath>/Prefixes (its prefixes_root()).
    # Prints nothing when neither is configured or the file is missing.
    local settings="$1" dwp="" di=""
    [ -f "$settings" ] || return 0
    dwp=$(jq -r '.defaultWinePrefixDir // ""' "$settings" 2>/dev/null); dwp="${dwp/#\~/$HOME}"
    di=$(jq -r '.defaultInstallPath // ""' "$settings" 2>/dev/null); di="${di/#\~/$HOME}"
    if [ -n "$dwp" ]; then printf '%s' "${dwp%/}"
    elif [ -n "$di" ]; then printf '%s' "${di%/}/Prefixes"
    fi
    return 0
}

irori_configs_for_prefix() {
    # Usage: irori_configs_for_prefix <prefix>
    # Every games/<runner>/<app>.json (native and Flatpak) whose winePrefix
    # is exactly this prefix — spelled as-is, with a trailing slash, or
    # with a leading ~ that expands to $HOME.
    local p="${1%/}" root f
    while IFS=$'\t' read -r _ root; do
        [ -z "$root" ] && continue
        while IFS= read -r f; do
            [ -z "$f" ] && continue
            jq -e --arg p "$p" --arg home "$HOME" '
                (.winePrefix // "") as $wp
                | (if ($wp | startswith("~")) then $home + ($wp | ltrimstr("~")) else $wp end) as $e
                | $e != "" and (($e | rtrimstr("/")) == ($p | rtrimstr("/")))' "$f" >/dev/null 2>&1 && printf '%s\n' "$f"
        done < <(find "$root/games" -mindepth 2 -maxdepth 2 -type f -name '*.json' 2>/dev/null)
    done < <(irori_roots)
    return 0
}

# The steps of detect_irori_prefix_verbose below. They share its locals
# (target_dir, root, id, gog, title, runner, store, prefix_name,
# store_prefix and is_sideload) through bash's dynamic scope, so they only
# run from it.

# Matches target_dir against the install paths in the record files of the
# Irori config folder in $root, and sets id, gog, title, runner, store,
# prefix_name, store_prefix and is_sideload when the game is there. Only
# that folder's records: _irori_resolve_prefix below reads that folder's
# settings, so a game from the other Irori would be resolved against the
# wrong prefix and reported under the wrong root.
_irori_find_installed() {
    local rec_runner record_file install_path rec_app rec_title rec_prefix rec_store_prefix rec_dlc exact take
    local best_path="" best_app="" best_title="" best_prefix="" best_store_prefix="" best_runner="" best_dlc="" best_exact=0
    print_status "Looking for the game in $shown Irori's library..." "" >&2
    while IFS=$'\t' read -r rec_runner record_file; do
        [ -z "$record_file" ] && continue
        while IFS=$'\x1f' read -r install_path rec_app rec_title rec_prefix rec_store_prefix rec_dlc _; do
            [ -z "$install_path" ] && continue
            install_path="${install_path%/}"
            [ "$install_path" != "/" ] || continue
            # Match by install path rather than a raw substring search, like
            # _heroic_find_installed: the user-supplied GAME_DIR may point at
            # a subfolder of the install (e.g. GameName/System) rather than
            # the install root itself. A record matching the folder exactly
            # beats one that merely contains it, and a base game beats a DLC
            # claiming the same folder (DLCs install inside their base game's).
            if [ "$target_dir" == "$install_path" ] || [[ "$target_dir" == "$install_path"/* ]]; then
                exact=0
                [ "$target_dir" == "$install_path" ] && exact=1
                take=0
                if [ -z "$best_path" ]; then take=1
                elif [ "$exact" -eq 1 ] && [ "$best_exact" -eq 0 ]; then take=1
                elif [ "$exact" -eq "$best_exact" ] && [ "$best_dlc" == "true" ] && [ "$rec_dlc" != "true" ]; then take=1
                fi
                if [ "$take" -eq 1 ]; then
                    best_path="$install_path"; best_app="$rec_app"; best_title="$rec_title"
                    best_prefix="$rec_prefix"; best_store_prefix="$rec_store_prefix"
                    best_runner="$rec_runner"; best_dlc="$rec_dlc"; best_exact="$exact"
                fi
            fi
        done < <(irori_records "$rec_runner" "$record_file")
    done < <(irori_record_files "$root")
    [ -z "$best_path" ] && { log_cmd "irori: not in any store library"; return 1; }
    id="$best_app"
    runner="$best_runner"
    case "$best_runner" in
        gog) store="gog"; gog="$best_app" ;;
        legendary) store="epic" ;;
        sideload) store="sideload"; is_sideload=1 ;;
    esac
    title="$best_title"
    if [ -z "$title" ] && [ "$store" == "gog" ]; then
        # GOG's installed.json has no title, so Irori shows the one its
        # catalogue cache holds; the prefix is named after that, not the
        # install folder's name ("Fallout Tactics Classic", not "Fallout
        # Tactics"). The folder name is the last resort.
        title="$(irori_gog_library_title "$best_app")"
    fi
    [ -n "$title" ] || title="$(basename "$best_path")"
    prefix_name="$best_prefix"
    store_prefix="$best_store_prefix"
    log_cmd "irori: matched $best_path ($store store, ID $id, runner $runner, title ${title:-none})"
    return 0
}

# Works out the prefix Irori launches the game with, following the same
# order as Irori's own runtime (prefix_path()): the per-game settings'
# winePrefix, else the global settings.json winePrefix, else the game's own
# record (an Epic import keeps its prefix; GOG's launch records —
# wine_contexts.json / prefix_setup.json — name the prefix Irori really
# used), else the default prefix folder (defaultWinePrefixDir, or
# <defaultInstallPath>/Prefixes, plus the title). Sets prefix and source.
# Irori has no Heroic-style "shared" prefix — its global winePrefix plays
# that role.
_irori_resolve_prefix() {
    local settings="$root/settings.json" conf wp="" proot ctx=""
    conf="$root/games/$runner/$(irori_sanitize "$id").json"
    if [ -f "$conf" ]; then
        wp=$(jq -r '.winePrefix // ""' "$conf" 2>/dev/null)
        log_cmd "irori: $conf winePrefix=\"$wp\""
    else
        log_cmd "irori: $conf not found"
    fi
    if [ -n "$wp" ]; then
        prefix="${wp/#\~/$HOME}"; prefix="${prefix%/}"; source="explicit"; return 0
    fi
    if [ -f "$settings" ]; then
        wp=$(jq -r '.winePrefix // ""' "$settings" 2>/dev/null)
        log_cmd "irori: $settings winePrefix=\"$wp\""
        if [ -n "$wp" ]; then
            prefix="${wp/#\~/$HOME}"; prefix="${prefix%/}"; source="global"; return 0
        fi
    fi
    if [ -n "$store_prefix" ]; then
        prefix="${store_prefix/#\~/$HOME}"; prefix="${prefix%/}"; source="record"; return 0
    fi
    # GOG's own launch records: wine_contexts.json is rewritten on every
    # launch with the prefix and Wine binary Irori actually used, and
    # prefix_setup.json records which games were set up in each prefix.
    # Both beat the default guess below, which names the prefix after the
    # game's title — the store's title can differ from the install folder's
    # name ("Deus Ex(TM) GOTY Edition" vs "Deus Ex GOTY").
    if [ "$runner" == "gog" ]; then
        if [ -f "$root/stores/gog/wine_contexts.json" ]; then
            ctx=$(jq -r --arg id "$id" '.[$id].prefix // ""' "$root/stores/gog/wine_contexts.json" 2>/dev/null)
            log_cmd "irori: wine_contexts.json prefix=\"$ctx\""
            if [ -n "$ctx" ]; then
                prefix="${ctx/#\~/$HOME}"; prefix="${prefix%/}"; source="record"; return 0
            fi
        fi
        if [ -f "$root/stores/gog/prefix_setup.json" ]; then
            ctx=$(jq -r --arg id "$id" 'to_entries[]? | select(.value.games[$id] != null) | .key' "$root/stores/gog/prefix_setup.json" 2>/dev/null | head -n 1)
            log_cmd "irori: prefix_setup.json prefix=\"$ctx\""
            if [ -n "$ctx" ]; then
                prefix="${ctx/#\~/$HOME}"; prefix="${prefix%/}"; source="record"; return 0
            fi
        fi
    fi
    proot=$(irori_prefixes_root "$settings")
    if [ -n "$proot" ] && [ -n "${prefix_name:-$title}" ]; then
        prefix="$proot/$(irori_sanitize "${prefix_name:-$title}")"
        source="default"
        log_cmd "irori: no prefix set, so Irori uses $prefix ($( [ -d "$prefix" ] && echo "exists" || echo "not created yet"))"
        return 0
    fi
    log_cmd "irori: no winePrefix and no default prefix folder configured"
    return 1
}

detect_irori_prefix_verbose() {
    # Usage: detect_irori_prefix_verbose <game dir>
    # Finds the game in Irori's libraries (stores/gog/installed.json,
    # stores/legendary/library.json, stores/sideload/library.json,
    # stores/emulation/library.json, and stores/recomp/installed.json) in
    # every Irori install present, and works out the prefix Irori launches
    # it with (_irori_resolve_prefix). Progress goes to stderr and the
    # details to the run log; when the game is found, stdout gets one
    # \x1f-separated line:
    #   prefix, GOG app_name (empty for non-GOG stores), Irori ID,
    #   prefix source (explicit|global|record|default, empty if none),
    #   title, config root, runner
    local target_dir="$1"
    local label root
    local -a m_root=() m_id=() m_gog=() m_title=() m_prefix=() m_source=() m_runner=()

    print_task "Scanning Irori configuration files" >&2
    log_cmd "irori: looking up $target_dir"
    if [ -z "$(irori_roots)" ]; then log_cmd "irori: no config folder (native or flatpak) found"; return 0; fi

    while IFS=$'\t' read -r label root; do
        [ -z "$root" ] && continue
        log_cmd "irori: $label config folder $root"
        local id="" gog="" title="" runner="" store="" prefix_name="" store_prefix="" is_sideload=0 shown="$label"
        [ "$label" == "flatpak" ] && shown="Flatpak"

        _irori_find_installed || continue

        if [ "$is_sideload" -eq 1 ]; then
            print_status "Found in $shown Irori's manually added games: ${BOLD}${title:-$id}${NC}" "" >&2
        else
            print_status "Found in $shown Irori's library: ${BOLD}${title:-$id}${NC}" "" >&2
        fi
        print_status "Reading ${title:-the game}'s Irori settings..." "" >&2
        local prefix="" source=""
        _irori_resolve_prefix

        # Callers treat the returned app_name as a GOG ID (game database
        # lookups, find_irori_install_path). An Epic or sideloaded game's
        # app_name isn't a GOG ID, so hand back an empty one for those.
        m_root+=("$root"); m_id+=("$id"); m_gog+=("$gog")
        m_title+=("$title"); m_prefix+=("$prefix"); m_source+=("$source"); m_runner+=("$runner")
    done < <(irori_roots)

    [ "${#m_id[@]}" -eq 0 ] && { print_status "Search complete. No prefix found." "$YELLOW" >&2; return 0; }

    # First install that yields a prefix wins. Unlike Heroic, several Irori
    # installs knowing the game under different prefixes is rare enough not
    # to warrant a differing-prefix note.
    local i pick=0
    for i in "${!m_id[@]}"; do
        if [ -n "${m_prefix[$i]}" ]; then pick=$i; break; fi
    done

    [ -z "${m_prefix[$pick]}" ] && print_status "Search complete. No prefix found." "$YELLOW" >&2
    printf '%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\n' "${m_prefix[$pick]}" "${m_gog[$pick]}" "${m_id[$pick]}" \
        "${m_source[$pick]}" "${m_title[$pick]}" "${m_root[$pick]}" "${m_runner[$pick]}"
}

check_irori_prefix_match() {
    # Usage: check_irori_prefix_match   (returns 1 to ask for a new prefix)
    # Same job as check_heroic_prefix_match for Irori: a prefix can pass
    # the drive_c check and still not be the one Irori launches this game
    # with — typed by hand, or left over from an earlier pick — and then
    # the DLL override lands where the game never looks. Compares
    # PREFIX_PATH with the game's own Irori settings and with which
    # per-game settings claim that prefix. A guessed default that doesn't
    # exist never warns, to avoid false alarms.
    [ -n "$IRORI_GAME_ID" ] || return 0
    local current expected title="${IRORI_GAME_TITLE:-this game}" f claimers="" own=0 other=0 reason=""
    current=$(realpath -m "$PREFIX_PATH" 2>/dev/null || echo "${PREFIX_PATH%/}")
    expected=""
    [ -n "$IRORI_EXPECTED_PREFIX" ] && expected=$(realpath -m "$IRORI_EXPECTED_PREFIX" 2>/dev/null || echo "${IRORI_EXPECTED_PREFIX%/}")
    while IFS= read -r f; do
        [ -z "$f" ] && continue
        claimers+="${claimers:+, }$f"
        if [ "$(basename "$f" .json)" == "$(irori_sanitize "$IRORI_GAME_ID")" ]; then own=1; else other=1; fi
    done < <(irori_configs_for_prefix "$PREFIX_PATH")
    log_cmd "irori prefix check: ID $IRORI_GAME_ID, Irori's prefix ${expected:-unknown} (${IRORI_PREFIX_SOURCE:-none}), using $current, claimed by: ${claimers:-no game settings}"

    # own=1 means this game's own settings (in either Irori install) use
    # this prefix, which is never a mismatch.
    if [ "$own" -eq 1 ]; then
        :
    elif [[ "$IRORI_PREFIX_SOURCE" == "explicit" || "$IRORI_PREFIX_SOURCE" == "global" || "$IRORI_PREFIX_SOURCE" == "record" ]] && [ "$expected" != "$current" ]; then
        reason="$IRORI_PREFIX_SOURCE"
    elif [ "$other" -eq 1 ] && [ "$expected" != "$current" ]; then
        reason="other"
    fi
    [ -z "$reason" ] && return 0

    # No prefix of its own: Irori launches the game in its global prefix, so
    # that's simply where EAX has to go -- no reason to ask. If Irori hasn't
    # created it yet, the same launch-once-and-check-again loop as the prefix
    # step; No keeps the prefix already chosen.
    if [ "$reason" == "global" ]; then
        while [ ! -d "$IRORI_EXPECTED_PREFIX/drive_c" ]; do
            print_note "$title has no prefix of its own in Irori, so it runs in Irori's" \
                "global prefix, which Irori hasn't created yet:" \
                "  $IRORI_EXPECTED_PREFIX"
            print_paragraph "Irori creates it the first time it launches $title." \
                "Please launch the game at least once, close it, and try again."
            if ! confirm "Check for Irori's global prefix again?"; then
                log_cmd "irori prefix check: global prefix $IRORI_EXPECTED_PREFIX not created; user kept $PREFIX_PATH"
                return 0
            fi
        done
        print_note "$title has no prefix of its own in Irori, so it runs in Irori's" \
            "global prefix — using that one instead:" \
            "  $IRORI_EXPECTED_PREFIX" \
            "Other games without a prefix of their own use it too."
        PREFIX_PATH="$IRORI_EXPECTED_PREFIX"
        print_status "Using: $PREFIX_PATH" "$GREEN"
        log_cmd "irori prefix check: no prefix of its own, switched to Irori's global prefix $PREFIX_PATH"
        return 0
    fi

    if [ "$reason" == "explicit" ] || [ "$reason" == "record" ]; then
        print_warning "Irori runs $title in a different prefix" \
            "from the one you entered, so EAX wouldn't reach the game from there:" \
            "  $IRORI_EXPECTED_PREFIX"
    else
        print_warning "This prefix belongs to a different game in Irori's library," \
            "so it's probably not where $title runs. Its Irori settings" \
            "(Settings -> Compatibility layer) show the Wine prefix folder the game actually uses."
        log_cmd "irori prefix check: prefix belongs to $claimers"
    fi

    if [ -n "$IRORI_EXPECTED_PREFIX" ] && [ -d "$IRORI_EXPECTED_PREFIX/drive_c" ]; then
        [ "$reason" == "other" ] && print_status "A prefix named after $title exists: $IRORI_EXPECTED_PREFIX" "$WHITE"
        if confirm "Use the prefix Irori uses for $title instead?" Y; then
            PREFIX_PATH="$IRORI_EXPECTED_PREFIX"
            print_status "Using: $PREFIX_PATH" "$GREEN"
            log_cmd "irori prefix check: switched to $PREFIX_PATH"
            return 0
        fi
    elif confirm "Enter a different prefix path?" N; then
        log_cmd "irori prefix check: user chose to enter another prefix"
        return 1
    fi
    log_cmd "irori prefix check: user kept $PREFIX_PATH"
    return 0
}

find_irori_install_path() {
    # Usage: find_irori_install_path <app_name_id>
    # Looks up an Irori-tracked game's install_path by its store app name —
    # GOG's numeric appName (the common case), an Epic app_name, or a
    # sideload app name — like find_heroic_install_path does for Heroic.
    # Store app names don't collide in practice; a first match wins either
    # way.
    local want="$1" rec_runner record_file install_path rec_app rec_title rec_prefix rec_store_prefix rec_dlc
    [ -z "$want" ] && return 0
    while IFS=$'\t' read -r rec_runner record_file; do
        while IFS=$'\x1f' read -r install_path rec_app rec_title rec_prefix rec_store_prefix rec_dlc _; do
            if [ "$rec_app" == "$want" ]; then printf '%s' "$install_path"; return 0; fi
        done < <(irori_records "$rec_runner" "$record_file")
    done < <(irori_record_files)
    return 0
}

find_irori_gog_record() {
    # Usage: find_irori_gog_record <install dir>
    # The GOG record Irori's library keeps for the install in <dir>, as one
    # tab-separated line: the config root holding it, then the record's app
    # name. Empty when Irori doesn't know the install. The root is part of the
    # answer because either Irori install can hold the record, and a game's
    # settings belong to the install that knows it.
    #
    # A base game wins over an add-on claiming the same folder, whichever the
    # library lists first (add-ons install inside their base game's), the same
    # way _irori_find_installed picks the record — otherwise a profile lookup
    # would use the add-on's ID for the base game's folder.
    local want="${1%/}" rec_runner record_file root install_path rec_app rec_title rec_prefix rec_store_prefix rec_dlc
    local best_root="" best_app="" best_dlc=""
    while IFS=$'\t' read -r rec_runner record_file; do
        [ "$rec_runner" == "gog" ] || continue
        while IFS=$'\x1f' read -r install_path rec_app rec_title rec_prefix rec_store_prefix rec_dlc; do
            [ -z "$install_path" ] && continue
            install_path="${install_path%/}"
            [ "$install_path" == "$want" ] || continue
            root="${record_file%/stores/gog/installed.json}"
            if [ -z "$best_app" ] || { [ "$best_dlc" == "true" ] && [ "$rec_dlc" != "true" ]; }; then
                best_root="$root"; best_app="$rec_app"; best_dlc="$rec_dlc"
            fi
        done < <(irori_records gog "$record_file")
    done < <(irori_record_files)
    [ -n "$best_app" ] && printf '%s\t%s' "$best_root" "$best_app"
    return 0
}

find_irori_gog_id() {
    # Usage: find_irori_gog_id <install dir>
    # The GOG appName Irori's library records for the install in <dir>, for
    # identify_game_dir's ID correction — the same job heroic_installed_jsons'
    # jq does for Heroic. Empty when Irori doesn't know the install.
    find_irori_gog_record "$1" | cut -f2
}

# ---- Wine launchers: Lutris, Bottles and Faugus -----------------------------
# Each records the Windows games it runs with their exe, prefix and Wine
# build. None of them keeps a settings file this script edits for the DLL
# override, so their games get it in the prefix's registry, written with the
# launcher's own Wine build (resolve_heroic_runner).

# One YAML scalar as these launchers write it: plain, 'single' or "double"
# quoted. Prepended to the awk programs below.
YAML_AWK_UNQUOTE='
function yaml_unquote(v,   n, q) {
    sub(/^[ \t]+/, "", v); sub(/[ \t\r]+$/, "", v)
    n = length(v); q = substr(v, 1, 1)
    if (n >= 2 && q == "\047" && substr(v, n, 1) == "\047") { v = substr(v, 2, n - 2); gsub(/\047\047/, "\047", v); return v }
    if (n >= 2 && q == "\"" && substr(v, n, 1) == "\"") { v = substr(v, 2, n - 2); gsub(/\\"/, "\"", v); return v }
    sub(/[ \t]+#.*$/, "", v)
    if (v == "~" || v == "null") v = ""
    return v
}'

# Usage: yaml_value <file> <section> <key>
# The value of a key one level under a top-level section ("game:" then
# "  exe: ..."). Empty when either is missing.
yaml_value() {
    [ -f "$1" ] || return 0
    awk -v sec="$2" -v key="$3" "$YAML_AWK_UNQUOTE"'
        /^[^ \t#]/ { insec = (index($0, sec ":") == 1); next }
        insec && index($0, "  " key ":") == 1 { print yaml_unquote(substr($0, length(key) + 4)); exit }' "$1" 2>/dev/null
}

# Usage: proton_wine_for <name>
# The wine binary of the Proton build called <name> in a compatibilitytools.d
# folder. A name without its version ("GE-Proton", as Faugus writes the
# newest) takes the newest build whose folder name starts with it.
proton_wine_for() {
    local name="$1" base d pick="" b
    [ -n "$name" ] || return 0
    local -a bases=() found=()
    while IFS=$'\t' read -r _ base; do bases+=("$base/compatibilitytools.d"); done < <(steam_roots)
    bases+=("$HOME/.local/share/Steam/compatibilitytools.d")
    for base in "${bases[@]}"; do
        [ -d "$base/$name" ] && { pick="$base/$name"; break; }
        for d in "$base/$name"*/; do [ -d "$d" ] && found+=("${d%/}"); done
    done
    if [ -z "$pick" ] && [ ${#found[@]} -gt 0 ]; then
        pick="$(for d in "${found[@]}"; do printf '%s\t%s\n' "$(basename "$d")" "$d"; done | LC_ALL=C sort -t$'\t' -k1,1V | tail -n 1 | cut -f2-)"
    fi
    [ -n "$pick" ] || return 0
    proton_dir_wine "$pick"
}

# Usage: proton_dir_wine <Proton build folder>
# Its wine binary (files/bin, or dist/bin in older builds), if there is one.
proton_dir_wine() {
    local b
    for b in "$1/files/bin/wine" "$1/dist/bin/wine"; do
        [ -x "$b" ] && { printf '%s\n' "$b"; return 0; }
    done
}

# Usage: faugus_runner_wine <runner> <default runner>
# The wine binary of a Faugus game's runner, chosen as Faugus does: "Default"
# is config.json's default-runner, an empty one (from before Faugus filled it
# in) the newest UMU-Proton build, "Proton-CachyOS (System)" the build in the
# system's steam/compatibilitytools.d, a folder path that folder, and any
# other name a build in a compatibilitytools.d folder.
faugus_runner_wine() {
    local runner="$1" default_runner="$2" dir
    [ "$runner" == "Proton-CachyOS" ] && runner="Proton-CachyOS (System)"
    if [ -z "$runner" ]; then
        dir="$(proton_wine_for "UMU-Proton-")"
        [ -n "$dir" ] && { printf '%s\n' "$dir"; return 0; }
        runner="$default_runner"
    fi
    [ "$runner" == "Default" ] && runner="$default_runner"
    if [ "$runner" == "Proton-CachyOS (System)" ]; then
        local IFS=:
        for dir in ${XDG_DATA_DIRS:-/usr/local/share:/usr/share}; do
            [ -d "$dir/steam/compatibilitytools.d/proton-cachyos-slr" ] || continue
            proton_dir_wine "$dir/steam/compatibilitytools.d/proton-cachyos-slr"
            return 0
        done
        return 0
    fi
    if [[ "$runner" == /* ]]; then
        [ -d "$runner" ] && proton_dir_wine "$runner"
        return 0
    fi
    proton_wine_for "$runner"
}

# Usage: bottles_runner_wine <Bottles data folder> <runner> <arch>
# The wine binary of a bottle's runner, as Bottles picks it: a sys-* runner
# is the system's wine, a Proton build (it has toolmanifest.vdf) has it in
# dist/ or files/, any other runner in bin/, and a win64 bottle uses wine64
# when the runner has one.
bottles_runner_wine() {
    local root="$1" runner="$2" arch="${3:-win64}" dir wine
    [ -n "$runner" ] || return 0
    if [[ "$runner" == sys-* ]]; then
        command -v wine 2>/dev/null
        return 0
    fi
    dir="$root/runners/$runner"
    wine="$dir/bin/wine"
    if [ -f "$dir/toolmanifest.vdf" ]; then
        if [ -d "$dir/dist" ]; then wine="$dir/dist/bin/wine"; else wine="$dir/files/bin/wine"; fi
    fi
    [ "$arch" == "win64" ] && [ -e "${wine}64" ] && wine="${wine}64"
    [ -x "$wine" ] && printf '%s\n' "$wine"
    return 0
}

# Usage: bottles_roots
# Each Bottles data folder present (runners/ and bottles/ live in it):
# native, then Flatpak.
bottles_roots() {
    local d
    for d in "$(xdg_home data)/bottles" "$HOME/.var/app/com.usebottles.bottles/data/bottles"; do
        [ -d "$d" ] && printf '%s\n' "$d"
    done
    return 0
}

# Usage: lutris_installs
# "config dir<TAB>data dir" per Lutris install: native, then Flatpak. Lutris
# keeps its YAML files in ~/.config/lutris when that folder exists, else in
# its data folder, so both are searched, the config folder first.
lutris_installs() {
    local cfg data pair
    for pair in "$(xdg_home config)/lutris"$'\t'"$(xdg_home data)/lutris" \
        "$HOME/.var/app/net.lutris.Lutris/config/lutris"$'\t'"$HOME/.var/app/net.lutris.Lutris/data/lutris"; do
        IFS=$'\t' read -r cfg data <<< "$pair"
        [ -d "$cfg" ] || [ -d "$data" ] || continue
        printf '%s\t%s\n' "$cfg" "$data"
    done
}

# Usage: lutris_path <path> [game folder]
# A path from Lutris's files: ~ is the home folder, and a relative path is
# under the game's folder (empty when there's none to put it under).
lutris_path() {
    local p="$1" dir="$2"
    [ -n "$p" ] || return 0
    [ "$p" == "~" ] && p="$HOME"
    [[ "$p" == \~/* ]] && p="$HOME/${p#\~/}"
    [[ "$dir" == \~/* ]] && dir="$HOME/${dir#\~/}"
    if [[ "$p" != /* ]]; then
        [[ "$dir" == /* ]] || return 0
        p="${dir%/}/$p"
    fi
    printf '%s\n' "$p"
}

# Usage: lutris_conf_value <config dir> <data dir> <key>
# A [lutris] setting from lutris.conf (pga_path, runner_dir).
lutris_conf_value() {
    awk -v key="$3" '/^\[/ { s = ($0 ~ /^\[lutris\][ \t\r]*$/); next }
        s { line = $0; sub(/^[ \t]+/, "", line)
            if (tolower(substr(line, 1, length(key))) == key) {
                rest = substr(line, length(key) + 1); sub(/^[ \t]+/, "", rest)
                if (rest ~ /^[=:]/) { v = substr(rest, 2); gsub(/^[ \t]+|[ \t\r]+$/, "", v); print v; exit }
            } }' "$1/lutris.conf" "$2/lutris.conf" 2>/dev/null | head -n 1
}

# Usage: lutris_wine_for <version> <Lutris wine folder> [custom wine path]
# The wine binary of a Lutris Wine version, as Lutris picks it: none set (or
# "ge-proton") is the newest GE-Proton, "system" and "System wine-x" the
# system's, "custom" the custom path, a Proton build (a folder holding a
# proton file, in Lutris's Wine folder, compatibilitytools.d or a Steam
# library) its dist/ or files/, else <wine folder>/<version>. A version that
# isn't there falls back to the newest GE-Proton, as Lutris does.
lutris_wine_for() {
    local version="${1:-ge-proton}" wine_dir="$2" custom="$3" base d f lib
    case "$version" in
        ge-proton) proton_wine_for "GE-Proton"; return 0 ;;
        system) command -v wine 2>/dev/null; return 0 ;;
        "System wine-"*) f="/usr/lib/${version#System }/bin/wine"; [ -x "$f" ] && printf '%s\n' "$f"; return 0 ;;
        custom) [ -x "$custom" ] && printf '%s\n' "$custom"; return 0 ;;
    esac
    if [[ "$version" != */* ]]; then
        local -a bases=("$wine_dir")
        while IFS=$'\t' read -r _ base; do bases+=("$base/compatibilitytools.d"); done < <(steam_roots)
        bases+=("$HOME/.local/share/Steam/compatibilitytools.d")
        while IFS= read -r lib; do bases+=("$lib/common" "$lib"); done < <(steam_library_dirs 2>/dev/null)
        for base in "${bases[@]}"; do
            for d in "$base/$version" "$base/$version-$(uname -m)"; do
                [ -f "$d/proton" ] || continue
                for f in "$d/dist/bin/wine" "$d/files/bin/wine"; do
                    [ -e "$f" ] && { printf '%s\n' "$f"; return 0; }
                done
            done
        done
        [ -x "$wine_dir/$version/bin/wine" ] && { printf '%s\n' "$wine_dir/$version/bin/wine"; return 0; }
    fi
    proton_wine_for "GE-Proton"
}

# Usage: lutris_find_prefix <exe>
# The prefix above a game's exe, for a game with none set: the first folder
# up from it that is a prefix (drive_c and user.reg), or has one in prefix/
# or pfx/, as Lutris looks for it.
lutris_find_prefix() {
    local d="$1" p
    while d="$(dirname "$d")"; [ -n "$d" ] && [ "$d" != "/" ]; do
        for p in "$d" "$d/prefix" "$d/pfx"; do
            [ -d "$p/drive_c" ] && [ -e "$p/user.reg" ] && { printf '%s\n' "$p"; return 0; }
        done
    done
}

# Usage: lutris_slug_title <configpath>
# A title from a game's YAML file name ("deus-ex-1700000000" -> "Deus Ex"),
# for when Lutris's database can't be read.
lutris_slug_title() {
    local t
    t="$(printf '%s\n' "$1" | sed -E 's/-[0-9]+$//' | awk -F- '{ o = ""; for (i = 1; i <= NF; i++) if ($i != "") o = o (o == "" ? "" : " ") toupper(substr($i, 1, 1)) substr($i, 2); print o }')"
    printf '%s\n' "${t:-$1}"
}

_bottles_records() {
    local root bottles_dir custom conf bottle kind f1 f2 f3 f4 runner="" custom_path="" bpath="" arch="" env="" prefix wine title
    while IFS= read -r root; do
        bottles_dir="$root/bottles"
        custom="$(awk "$YAML_AWK_UNQUOTE"'index($0, "custom_bottles_path:") == 1 { print yaml_unquote(substr($0, 21)); exit }' "$root/data.yml" 2>/dev/null)"
        [[ "$custom" == /* ]] && [ -d "$custom" ] && bottles_dir="$custom"
        for conf in "$bottles_dir"/*/bottle.yml; do
            [ -f "$conf" ] || continue
            bottle="$(dirname "$conf")"
            # The bottle's own settings come last, after its programs.
            local -a programs=()
            while IFS=$'\x1f' read -r kind f1 f2 f3 f4; do
                if [ "$kind" == "B" ]; then runner="$f1"; custom_path="$f2"; bpath="$f3"; IFS=$'\x1e' read -r arch env <<< "$f4"
                else programs+=("$f1"$'\x1f'"$f2"$'\x1f'"$f3"); fi
            done < <(awk "$YAML_AWK_UNQUOTE"'
                function flush() { if (inprog) print "P\037" pname "\037" ppath "\037" premoved; inprog = 0 }
                /^[^ \t#]/ {
                    flush(); sec = $0; sub(/:.*/, "", sec)
                    if (index($0, "Runner:") == 1) runner = yaml_unquote(substr($0, 8))
                    if (index($0, "Path:") == 1) bpath = yaml_unquote(substr($0, 6))
                    if (index($0, "Custom_Path:") == 1) custom = yaml_unquote(substr($0, 13))
                    if (index($0, "Arch:") == 1) arch = yaml_unquote(substr($0, 6))
                    if (index($0, "Environment:") == 1) env = yaml_unquote(substr($0, 13))
                    next
                }
                sec != "External_Programs" { next }
                /^  [^ ]/ { flush(); inprog = 1; pname = ""; ppath = ""; premoved = ""; next }
                index($0, "    name:") == 1 { pname = yaml_unquote(substr($0, 10)) }
                index($0, "    path:") == 1 { ppath = yaml_unquote(substr($0, 10)) }
                index($0, "    removed:") == 1 { premoved = yaml_unquote(substr($0, 13)) }
                END { flush(); print "B\037" runner "\037" custom "\037" bpath "\037" arch "\036" env }' "$conf" 2>/dev/null)
            # A Steam bottle is a Steam game's own Proton prefix, which the
            # Steam route handles.
            [ "$env" == "Steam" ] && continue
            # Custom_Path is true (or, in newer files, any non-empty text)
            # when the bottle lives at Path rather than in this folder.
            prefix="$bottle"
            case "$custom_path" in ""|false|False|FALSE) ;; *) [[ "$bpath" == /* ]] && prefix="$bpath" ;; esac
            wine="$(bottles_runner_wine "$root" "$runner" "$arch")"
            for f4 in "${programs[@]}"; do
                IFS=$'\x1f' read -r title f2 f3 <<< "$f4"
                [ "$f3" == "true" ] && continue
                [[ "${f2,,}" == *.exe ]] && [ -f "$f2" ] || continue
                [ -n "$title" ] || title="$(basename "$f2")"; title="${title%.[eE][xX][eE]}"
                printf 'Bottles\x1f%s\x1f%s\x1f%s\x1f%s\x1f\x1f\n' "$title" "$f2" "$prefix" "$wine"
            done
        done
    done < <(bottles_roots)
}

_faugus_records() {
    local pair data cfg f title exe prefix runner gameid default_runner default_prefix
    for pair in "$(xdg_home data)/faugus-launcher"$'\t'"$(xdg_home config)/faugus-launcher" \
        "$HOME/.var/app/io.github.Faugus.faugus-launcher/data/faugus-launcher"$'\t'"$HOME/.var/app/io.github.Faugus.faugus-launcher/config/faugus-launcher"; do
        IFS=$'\t' read -r data cfg <<< "$pair"
        # The game list is in Faugus's data folder; older versions kept it
        # beside their settings.
        f="$data/games.json"
        [ -f "$f" ] || f="$cfg/games.json"
        [ -f "$f" ] || continue
        # Faugus's settings: config.json, or config.ini (key=value) in older
        # versions, with Faugus's own defaults when neither says.
        default_runner="$(jq -r '."default-runner" // empty | strings' "$cfg/config.json" 2>/dev/null)"
        default_prefix="$(jq -r '."default-prefix" // empty | strings' "$cfg/config.json" 2>/dev/null)"
        if [ ! -f "$cfg/config.json" ] && [ -f "$cfg/config.ini" ]; then
            default_runner="$(sed -n 's/^[[:space:]]*default-runner[[:space:]]*=[[:space:]]*//p' "$cfg/config.ini" | head -n 1)"
            default_prefix="$(sed -n 's/^[[:space:]]*default-prefix[[:space:]]*=[[:space:]]*//p' "$cfg/config.ini" | head -n 1)"
        fi
        default_runner="${default_runner//\"/}"; default_prefix="${default_prefix//\"/}"
        default_runner="${default_runner%$'\r'}"; default_prefix="${default_prefix%$'\r'}"
        [ -n "$default_runner" ] || default_runner="Proton-CachyOS Latest"
        [ -n "$default_prefix" ] || default_prefix="$HOME/Faugus"
        default_prefix="$(lutris_path "$default_prefix")"
        while IFS=$'\x1f' read -r title exe prefix runner gameid gog_app; do
            # Faugus's own GOG store records the game's path as its GOG ID;
            # the install's folder and exe are in its gog/installed.json.
            if [[ "${exe,,}" != *.exe ]] && [ -n "$gog_app" ]; then
                exe=$(jq -r --arg id "$gog_app" '.[$id] | objects | select(.install_path and .executable) | "\(.install_path)/\(.executable)"' \
                    "$cfg/gog/installed.json" 2>/dev/null)
            fi
            [[ "${exe,,}" == *.exe ]] && [ -f "$exe" ] || continue
            [ -n "$title" ] || title="$gameid"
            # No prefix of its own: Faugus runs it in default-prefix/default,
            # on the default runner.
            if [ -z "$prefix" ]; then
                prefix="${default_prefix:+${default_prefix%/}/default}"
                runner="Default"
            fi
            printf 'Faugus\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\n' "$title" "$exe" "$prefix" "$(faugus_runner_wine "$runner" "$default_runner")" "$f" "$gameid"
        done < <(jq -r '.[]? | objects
            | [.title, .path, .prefix, .runner, .gameid, .gog_app] | map(if type == "string" then gsub("^\\s+|\\s+$"; "") else "" end)
            | select(.[3] != "Linux-Native" and (.[3] | ascii_downcase) != "steam") | join("\u001f")' "$f" 2>/dev/null)
    done
}

# One Lutris game, from its database row (or its YAML file's name). Uses
# _lutris_records' cfg and data, so it only runs from there.
_lutris_record() {
    local title="$1" cp="$2" dir="$3" yml="" y exe prefix version="" wine=""
    [ -n "$cp" ] && [[ "$cp" != */* ]] && [ "$cp" != "." ] && [ "$cp" != ".." ] || return 0
    for y in "$cfg/games/$cp.yml" "$data/games/$cp.yml"; do
        [ -f "$y" ] && { yml="$y"; break; }
    done
    [ -n "$yml" ] || return 0
    exe="$(lutris_path "$(yaml_value "$yml" game exe)" "$dir")"
    [[ "${exe,,}" == *.exe ]] && [ -f "$exe" ] || return 0
    prefix="$(lutris_path "$(yaml_value "$yml" game prefix)" "$dir")"
    [ -n "$prefix" ] || prefix="$(lutris_find_prefix "$exe")"
    # The game's own Wine version (and custom path), else the ones set for
    # every Wine game.
    local custom
    version="$(yaml_value "$yml" wine version)"
    custom="$(yaml_value "$yml" wine custom_wine_path)"
    for y in "$cfg/runners/wine.yml" "$data/runners/wine.yml"; do
        [ -n "$version" ] || version="$(yaml_value "$y" wine version)"
        [ -n "$custom" ] || custom="$(yaml_value "$y" wine custom_wine_path)"
    done
    wine="$(lutris_wine_for "$version" "$runner_dir/wine" "$(lutris_path "$custom")")"
    printf 'Lutris\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\x1f%s\n' "${title:-$cp}" "$exe" "$prefix" "$wine" "$yml" "$cp"
}

_lutris_records() {
    local cfg data pga yml cp title dir runner_dir rows
    while IFS=$'\t' read -r cfg data; do
        pga="$(lutris_path "$(lutris_conf_value "$cfg" "$data" pga_path)")"
        [ -n "$pga" ] || pga="$data/pga.db"
        runner_dir="$(lutris_path "$(lutris_conf_value "$cfg" "$data" runner_dir)")"
        [ -n "$runner_dir" ] || runner_dir="$data/runners"
        # A locked or damaged database must not hide the games the YAML files
        # still list, so a failed query falls through to them.
        if command -v sqlite3 >/dev/null 2>&1 && [ -f "$pga" ] && rows="$(
            # Read-only: a running Lutris keeps the file open.
            sqlite3 -readonly -separator $'\x1f' "$pga" \
                "SELECT name, configpath, directory FROM games WHERE runner = 'wine' AND installed = 1 ORDER BY id" 2>/dev/null
        )"; then
            [ -z "$rows" ] || while IFS=$'\x1f' read -r title cp dir; do
                _lutris_record "$title" "$cp" "$dir"
            done <<< "$rows"
        else
            # No database to read: the YAML files alone, without the game
            # folder a relative exe path needs.
            local -A seen=()
            for yml in "$cfg"/games/*.yml "$data"/games/*.yml; do
                [ -f "$yml" ] || continue
                cp="$(basename "$yml" .yml)"
                [ -n "${seen[$cp]:-}" ] && continue
                seen[$cp]=1
                _lutris_record "$(lutris_slug_title "$cp")" "$cp" ""
            done
        fi
    done < <(lutris_installs)
}

# Usage: wine_launcher_records
# One \x1f-separated line per Windows game Lutris, Bottles or Faugus runs
# whose exe exists:
#   launcher (Lutris|Bottles|Faugus), title, exe, prefix, wine, file, id
# The prefix may not exist yet, and wine is empty when the launcher's Wine
# build isn't found. The file and id say where the launcher keeps the game's
# settings (Faugus's games.json and the game's gameid, Lutris's game YAML and
# its name); Bottles has neither.
wine_launcher_records() {
    _lutris_records
    _bottles_records
    _faugus_records
}

# Usage: launcher_exe_for_root <install folder>
# The exe a launcher starts for the game installed there: Heroic's
# "executable" for a store game (relative to its install folder) or a game
# added by hand, else the exe Lutris, Bottles or Faugus runs from that folder
# or one under it. Prints the first that exists, if any.
launcher_exe_for_root() {
    local root="${1%/}" conf exe
    [ -n "$root" ] || return 0
    while IFS=$'\t' read -r _ conf; do
        while IFS= read -r exe; do
            [ -n "$exe" ] || continue
            [[ "$exe" == /* ]] || exe="$root/$exe"
            [ -f "$exe" ] && { printf '%s\n' "$exe"; return 0; }
        done < <(
            find "$conf" -type f -name installed.json -print0 2>/dev/null \
                | xargs -r -0 jq -r --arg p "$root" '.. | objects
                    | select(((.install_path // .installPath // "") | tostring | rtrimstr("/")) == $p)
                    | .executable // empty | strings' 2>/dev/null
            jq -r --arg p "$root" '.games[]? | objects
                | select(((.folder_name // "") | tostring | rtrimstr("/")) == $p)
                | [.. | objects | .executable? | strings] | last // empty' "$conf/sideload_apps/library.json" 2>/dev/null
        )
    done < <(heroic_roots)
    while IFS=$'\x1f' read -r _ _ exe _ _; do
        [ "$(dirname "$exe")" == "$root" ] || [[ "$exe" == "$root"/* ]] || continue
        printf '%s\n' "$exe"
        return 0
    done < <(wine_launcher_records)
}

# Usage: identify_game_dir <dir>
# Which game is installed in <dir> (or a folder of it), from the install
# itself: Steam's appmanifest for a folder under steamapps/common, or a GOG
# install's goggame-<id>.info (the base game's, not a DLC's) within three
# levels up. Sets GAME_ID_STORE (steam / gog, or empty), GAME_ID (AppID or GOG
# game ID), GAME_ID_NAME (the store's name for it) and GAME_ID_ROOT (the
# game's install folder). Returns 1 when neither is found.
identify_game_dir() {
    local dir="${1%/}" acf want installdir name info level id match exe
    GAME_ID_STORE=""; GAME_ID=""; GAME_ID_NAME=""; GAME_ID_ROOT=""
    if [[ "$dir" == */steamapps/common/* ]]; then
        want="${dir#*/steamapps/common/}"; want="${want%%/*}"
        # Steam puts several apps in one folder (F.E.A.R. and its expansions):
        # the one whose exe the database has in $dir wins, else the first.
        match=""
        for acf in "${dir%%/steamapps/common/*}/steamapps"/appmanifest_*.acf; do
            [ -f "$acf" ] || continue
            installdir=$(acf_value "$acf" installdir)
            [ "${installdir,,}" == "${want,,}" ] || continue
            match="${match:-$acf}"
            id="$(basename "$acf" | tr -dc '0-9')"
            exe="$(gdb_field "$id" steam '.exe // empty')"
            if [ -n "$exe" ] && [ -n "$(find "$dir" -maxdepth 1 -iname "$exe" 2>/dev/null)" ]; then
                match="$acf"; break
            fi
        done
        if [ -n "$match" ]; then
            GAME_ID_STORE="steam"
            GAME_ID="$(basename "$match" | tr -dc '0-9')"
            GAME_ID_NAME=$(acf_value "$match" name)
            GAME_ID_ROOT="${dir%%/steamapps/common/*}/steamapps/common/$want"
            return 0
        fi
    fi
    for ((level = 0; level <= 3; level++)); do
        [ -n "$dir" ] && [ "$dir" != "$HOME" ] && [ "$dir" != "/" ] || break
        for info in "$dir"/goggame-*.info; do
            [ -f "$info" ] || continue
            id="$(jq -r 'if .gameId == .rootGameId then .gameId else empty end' "$info" 2>/dev/null)"
            if [ -n "$id" ] || [ -z "$GAME_ID" ]; then
                GAME_ID="$(jq -r '.gameId // empty' "$info" 2>/dev/null)"
                GAME_ID_NAME="$(jq -r '.name // empty' "$info" 2>/dev/null)"
            fi
            [ -n "$id" ] && break
        done
        if [ -n "$GAME_ID" ]; then
            GAME_ID_STORE="gog"; GAME_ID_ROOT="$dir"
            # Heroic's own record of the install wins: its appName is the ID
            # the database uses, and a few info files carry another one
            # (Fallout Tactics' says 3).
            id="$(heroic_installed_jsons | xargs -r -d '\n' jq -r --arg p "$dir" \
                '.installed[]? | select((.install_path // "" | rtrimstr("/")) == $p) | .appName // empty' 2>/dev/null | head -n 1)"
            [ -n "$id" ] && GAME_ID="$id"
            # Irori's record of the install next: same job for games added
            # there — its appName is the ID the database uses.
            id="$(find_irori_gog_id "$dir")"
            [ -n "$id" ] && GAME_ID="$id"
            return 0
        fi
        dir="${dir%/*}"
    done
    return 1
}

normalize_game_name() {
    # Usage: normalize_game_name <string>
    # Lowercases, converts standalone (word-bounded) roman numerals II-IX to
    # arabic digits, then strips everything but letters/digits. Used to
    # compare a game's folder name against candidate .exe basenames despite
    # "Gothic II" vs "Gothic2.exe"-style numeral-style mismatches. Bare I/V/X
    # are deliberately NOT converted -- unlike II-IX they're also ordinary
    # standalone words/initials (e.g. "X-COM", "I Am Alive"), and converting
    # those would corrupt the comparison instead of fixing it.
    echo "$1" | tr '[:upper:]' '[:lower:]' | sed -E \
        -e 's/(^|[^a-z0-9])viii([^a-z0-9]|$)/\1 8 \2/g' \
        -e 's/(^|[^a-z0-9])vii([^a-z0-9]|$)/\1 7 \2/g' \
        -e 's/(^|[^a-z0-9])vi([^a-z0-9]|$)/\1 6 \2/g' \
        -e 's/(^|[^a-z0-9])iv([^a-z0-9]|$)/\1 4 \2/g' \
        -e 's/(^|[^a-z0-9])ix([^a-z0-9]|$)/\1 9 \2/g' \
        -e 's/(^|[^a-z0-9])iii([^a-z0-9]|$)/\1 3 \2/g' \
        -e 's/(^|[^a-z0-9])ii([^a-z0-9]|$)/\1 2 \2/g' \
        | tr -dc '[:alnum:]'
}

resolve_exe_manual_entry() {
    # Usage: resolve_exe_manual_entry <scanned_root>
    # Prompts for a game .exe folder, validates it exists, and warns when it
    # falls outside the scanned install (the profile notes may not apply).
    # Returns 0 with GAME_DIR set, 1 otherwise (GAME_DIR cleared). Shared by
    # every "enter a path manually" branch of resolve_exe_folder so declining
    # a detected folder drops the user straight onto a path prompt instead of
    # unwinding to the top-level locate-the-game menu (which throws away the
    # scanned AppID and its profile notes).
    local root="$1"
    prompt_manual_game_dir || return 1
    if [ ! -d "$GAME_DIR" ]; then
        print_error "Directory not found. Please check the path and try again."
        GAME_DIR=""
        return 1
    fi
    [[ "$GAME_DIR" == "$root"* ]] || print_warning "That path is outside the scanned install." \
        "The profile notes for this title may not apply to it."
    return 0
}

install_is_linux_build() {
    # Usage: install_is_linux_build <install_root>
    # True when the install has no .exe but does hold Linux programs (ELF
    # files) — a store's native Linux port, which Steam installs by default
    # for games that have one (KOTOR 2, Psychonauts). Nothing here can fix
    # that build, and the way to the Windows one is the same for any game, so
    # this is checked by what's on disk rather than flagged per game.
    local root="$1" f magic
    [ -d "$root" ] || return 1
    find "$root" -maxdepth 4 -type f -iname "*.exe" -print -quit 2>/dev/null | grep -q . && return 1
    # Libraries first: there are few, and Steam can mark every data file
    # runnable. No cap, as the order a filesystem lists files in varies.
    while IFS= read -r -d '' f; do
        magic=$(head -c4 "$f" 2>/dev/null | od -An -tx1 | tr -d ' \n')
        [ "$magic" == "7f454c46" ] && return 0
    done < <(
        find "$root" -maxdepth 4 -type f \( -name "*.so" -o -name "*.so.*" \) -print0 2>/dev/null
        find "$root" -maxdepth 4 -type f -perm -u+x -print0 2>/dev/null
    )
    return 1
}

print_linux_build_note() {
    # Usage: print_linux_build_note <steam|gog> [beta_branch] [steam|heroic|irori]
    # How to swap a native Linux install for the Windows build. A profile's
    # beta_branch wins on Steam: it's the build with EAX (KOTOR 2's legacypc),
    # where forcing Proton would fetch the current one without it. The third
    # argument names the launcher whose library the install came from — the
    # store alone can't tell a Heroic and an Irori GOG install apart.
    if [ "${3:-}" == "irori" ]; then
        print_note "To get the Windows version, uninstall ${GAME_NAME:-the game} in Irori and install it again" \
            "with Windows chosen as the platform."
    elif [ "$1" == "gog" ]; then
        print_note "To get the Windows version, uninstall ${GAME_NAME:-the game} in Heroic and install it again" \
            "with Windows chosen as the platform."
    elif [ -n "$2" ]; then
        # Steam won't switch branches while the game runs on the Linux runtime.
        print_note "To get the Windows version, right-click the game in Steam, open Properties, and" \
            "under Compatibility pick a Proton version from \"Select compatibility tool\"." \
            "Then, under Game Versions & Betas, opt into the '$2' beta branch and let Steam" \
            "download it."
    else
        print_note "To get the Windows version, right-click the game in Steam, open Properties, and" \
            "under Compatibility pick a Proton version from \"Select compatibility tool\"," \
            "then let Steam download it."
    fi
}

# Nested installs often bundle third-party installers/utilities
# alongside the real game .exe (redistributables, anti-cheat setup,
# crash handlers, uninstallers, DRM clients like TAGES). Folder name
# alone isn't a reliable filter -- "Launcher" or "bin" folders
# legitimately hold real game exes for some titles too -- so this blocks
# by the installer/utility's own distinctive basename instead, wherever
# it's nested.
EXE_JUNK_RE='^(unins(t(all)?)?[0-9]*|vc_?redist.*|(dx|directx)?setup|dxsetup|dxwebsetup|dx[0-9]+ger|dx[0-9]+ntger|dotnetfx.*|ndp[0-9].*|windowsdesktop-runtime.*|oalinst|physx.*|easyanticheat.*|eac_?setup.*|eaclauncher|be(service|daisy|launcher|_ex)[a-z0-9_]*|battleye.*|unitycrashhandler.*|crashreport(er|client)?|crash_?handler|crashpad_handler|bugsplat.*|epiconlineservices(installer)?|epicwebhelper.*|rockstar-games-launcher|social-club-setup|tagesclient.*|vulkanrt.*installer.*|gamingrepair(tool)?|registrationreminder|overlayinjector|cleanup|touchup|driverversionchecker|layerschecker|supporttool|dowser|iscopyfiles|detectionui.*|eax[0-9]*unified_redist.*|reg|.*updatelauncher|adb?e?rdr.*|ue3?redist.*|unrealfrontend|unrealconsole|uescriptprofiler|cookersync|testapp|.*oshelper)\.exe$'

# Folders that only ever hold redistributables, installers, anti-cheat setup
# or crash reporters, and are never searched for the game's exe. Unlike
# "Launcher" or "bin" above, no game keeps its exe in one of these.
EXE_JUNK_DIRS='_?_?commonredist|_?redist|redistributables?|__installer|installers?|directx|dotnetfx|dotnet|vcredist|prerequisites|easyanticheat|battleye|crashreporter|crashpad|__macosx|__support'

# Usage: _exe_find <root> <min level> <max level> <name glob>
# "level<TAB>path" for each file matching the glob below <root> (its own
# files are level 1), never looking inside an EXE_JUNK_DIRS folder. Sorted
# shallowest first, then by path, so every machine lists them alike.
_exe_find() {
    find "$1" -regextype posix-extended -mindepth 1 -maxdepth "$3" \
        \( -type d -iregex ".*/($EXE_JUNK_DIRS)" -prune \) -o \
        \( -type f -iname "$4" -printf '%d\t%p\n' \) 2>/dev/null \
        | awk -F'\t' -v min="$2" '$1 >= min' | LC_ALL=C sort -t$'\t' -k1,1n -k2,2
}

# Usage: _exe_is_junk <exe path>
# True for an installer or utility .exe by its own name (EXE_JUNK_RE).
_exe_is_junk() {
    local base
    base="$(basename "$1" | tr '[:upper:]' '[:lower:]')"
    [[ "$base" =~ $EXE_JUNK_RE ]]
}

# Usage: _exe_name_matches <normalised folder name> <exe path>
# True when the .exe's normalised name contains the install folder's, or the
# other way round: a name match for ranking candidate folders.
_exe_name_matches() {
    local exe_norm
    [ -n "$1" ] || return 1
    exe_norm="$(normalize_game_name "$(basename "$2" .exe)")"
    [[ "$exe_norm" == *"$1"* ]] || [[ "$1" == *"$exe_norm"* ]]
}

# Builds resolve_exe_folder's ranked list: cand_dirs (best first) and the
# .exe name to show for each in cand_exe_name. Uses its root, exe_hint and
# root_norm, so it only runs from there.
_exe_collect_candidates() {
    local f d i
    # A representative .exe name per folder (knowing the location isn't as
    # reassuring as seeing the actual filename about to be treated as the
    # game's executable).

    # The database's own exe name wins outright when it's actually there --
    # it was checked against a real install, which no name heuristic can beat.
    # Case-insensitive, since Linux filesystems are case-sensitive and a
    # store's build may not match the database's spelling exactly. Ties at
    # the same depth (AvP's bin/ and bin_Crossplay/) go by byte order, so
    # every machine, and every reinstall, picks the same folder.
    if [ -n "$exe_hint" ]; then
        local hint_exe
        hint_exe="$(_exe_find "$root" 1 4 "$(find_glob_escape "$exe_hint")" | head -n 1 | cut -f2-)"
        if [ -n "$hint_exe" ]; then
            cand_dirs+=("$(dirname "$hint_exe")")
            cand_exe_name["$(dirname "$hint_exe")"]="$(basename "$hint_exe")"
        fi
    fi

    # Then the exe the game's launcher starts (resolve_exe_folder looks it up
    # with launcher_exe_for_root): what the player actually runs. It isn't
    # kept first like the database's pick, since a launcher can point at a
    # setup or launcher program, which the audio ranking below moves down.
    if [ -n "${launcher_exe:-}" ] && [ -f "$launcher_exe" ] && ! _exe_is_junk "$launcher_exe"; then
        d="$(dirname "$launcher_exe")"
        if [ -z "${cand_exe_name[$d]:-}" ]; then
            cand_dirs+=("$d")
            cand_exe_name["$d"]="$(basename "$launcher_exe")"
        fi
    fi

    # The scanned root itself, if it directly holds a real (non-junk) .exe.
    # Pick a representative name to show: prefer one that isn't on the junk
    # list and resembles the folder's own name, falling back to whatever's
    # there so this never reports nothing. A root holding only an uninstaller
    # or the like is offered last, when nothing else turns up.
    local junk_root=""
    if [ -z "${cand_exe_name[$root]:-}" ] && find "$root" -maxdepth 1 -type f -iname "*.exe" -print -quit 2>/dev/null | grep -q .; then
        local root_exes=() root_exe_name=""
        while IFS= read -r f; do root_exes+=("$f"); done < <(find "$root" -maxdepth 1 -type f -iname "*.exe" 2>/dev/null)
        for f in "${root_exes[@]}"; do
            _exe_is_junk "$f" && continue
            [ -z "$root_exe_name" ] && root_exe_name="$(basename "$f")"
            if _exe_name_matches "$root_norm" "$f"; then
                root_exe_name="$(basename "$f")"
                break
            fi
        done
        if [ -n "$root_exe_name" ]; then
            cand_dirs+=("$root")
            cand_exe_name["$root"]="$root_exe_name"
        else
            junk_root="$(basename "${root_exes[0]}")"
        fi
    fi

    # Then nested folders below the root, ranked name-match first -- e.g. a
    # "Half-Life" install's real exe is more likely hl.exe/Half-Life.exe than
    # something sharing a folder with unrelated bundled tools. Roman numerals
    # are converted to arabic first (word-bounded, so it only touches
    # standalone numeral tokens) since sequel titles are commonly "Gothic II"
    # but "Gothic2.exe"/"gothic 2" in practice.
    # -mindepth 2 so the scanned root's own .exe files (already handled above)
    # aren't re-listed here as if they lived in a nested folder. Sorted
    # shallowest-first (then by path) rather than left in find's arbitrary
    # directory order: the main .exe usually sits nearest the root, while
    # deeper folders tend to hold bundled tools and editors -- e.g. Chaos
    # Theory's System/ vs Utils/Detection/. This is only the tiebreak within
    # each tier below; name-matched folders still come first.
    local all_exes=()
    while IFS= read -r f; do all_exes+=("$f"); done < <(_exe_find "$root" 2 4 "*.exe" | cut -f2-)

    local candidates=()
    for f in "${all_exes[@]}"; do
        _exe_is_junk "$f" && continue
        candidates+=("$f")
    done
    # Only fall back to the junk-only set when the root gave us nothing
    # either -- otherwise a game whose real .exe is in the root but which
    # also ships junk installers in subfolders would wrongly become a
    # multi-candidate pick instead of a clean single-candidate confirm.
    [ ${#candidates[@]} -eq 0 ] && [ ${#cand_dirs[@]} -eq 0 ] && [ -z "$junk_root" ] && candidates=("${all_exes[@]}")

    local -A dir_seen=()
    local ordered_dirs=() d
    for f in "${candidates[@]}"; do
        d="$(dirname "$f")"
        if [ -z "${dir_seen[$d]:-}" ]; then
            dir_seen["$d"]=1
            ordered_dirs+=("$d")
        fi
    done

    # A directory counts as a name match if ANY .exe inside it matches -- not
    # just whichever one find() happens to list first, since a real
    # launcher/helper .exe often sits right next to the actual game .exe in
    # the same folder.
    local -A dir_exe_name=()
    local dirs=() dirs_matched=() dir_is_match
    for d in "${ordered_dirs[@]}"; do
        dir_is_match=""
        for f in "${candidates[@]}"; do
            [ "$(dirname "$f")" = "$d" ] || continue
            [ -z "${dir_exe_name[$d]:-}" ] && dir_exe_name["$d"]="$(basename "$f")"
            if _exe_name_matches "$root_norm" "$f"; then
                dir_is_match=1
                dir_exe_name["$d"]="$(basename "$f")"
                break
            fi
        done
        if [ -n "$dir_is_match" ]; then
            dirs_matched+=("$d")
        else
            dirs+=("$d")
        fi
    done
    dirs=("${dirs_matched[@]}" "${dirs[@]}")
    for d in "${dirs[@]}"; do
        # Already listed as the database exe pick.
        [ -n "${cand_exe_name[$d]:-}" ] && continue
        cand_dirs+=("$d")
        cand_exe_name["$d"]="${dir_exe_name[$d]}"
    done

    if [ ${#cand_dirs[@]} -eq 0 ] && [ -n "$junk_root" ]; then
        cand_dirs+=("$root")
        cand_exe_name["$root"]="$junk_root"
    fi

    # A folder whose own files name an audio API is the engine's; one that
    # doesn't (a launcher or setup program next to it) goes after, however
    # high the name ranking put it. The database's exe pick stays first.
    local keep_first=0 audio_dirs=() quiet_dirs=() i
    [ -n "${hint_exe:-}" ] && keep_first=1
    for (( i = keep_first; i < ${#cand_dirs[@]}; i++ )); do
        if folder_names_audio_api "${cand_dirs[$i]}"; then
            audio_dirs+=("${cand_dirs[$i]}")
        else
            quiet_dirs+=("${cand_dirs[$i]}")
        fi
    done
    if [ ${#audio_dirs[@]} -gt 0 ] && [ ${#quiet_dirs[@]} -gt 0 ]; then
        cand_dirs=("${cand_dirs[@]:0:keep_first}" "${audio_dirs[@]}" "${quiet_dirs[@]}")
    fi
}

# Nothing to pick: a Linux build gets the way to the Windows one and a
# look again; otherwise the player can still use the install root.
# Returns resolve_exe_folder's status. Uses its root, store, beta_branch,
# launcher and orig_args.
_exe_none_found() {
    if install_is_linux_build "$root"; then
        # The install root would only take Windows files a Linux game
        # never loads, so the way on is the Windows build, then a look again.
        local launcher_name
        case "$launcher" in
            steam) launcher_name="Steam" ;;
            heroic) launcher_name="Heroic" ;;
            irori) launcher_name="Irori" ;;
            *) [ "$store" == "gog" ] && launcher_name="Heroic" || launcher_name="Steam" ;;
        esac
        print_warning "$launcher_name installed the Linux version of ${GAME_NAME:-this game}, which this script can't fix."
        print_linux_build_note "$store" "$beta_branch" "$launcher"
        while confirm "Look for ${GAME_NAME:-the game}'s .exe again?"; do
            if ! install_is_linux_build "$root"; then
                RESOLVE_EXE_RETRY=1 resolve_exe_folder "${orig_args[@]}"
                return
            fi
            print_status "$launcher_name still has the Linux version of ${GAME_NAME:-the game}." "$YELLOW"
        done
        return 1
    fi
    print_warning "No .exe files were found anywhere under this install."
    if confirm "Use the install root anyway?" N; then GAME_DIR="$root"; return 0; fi
    return 1
}

# The "Use this location?" was declined: pick one of the other detected
# folders, type a path, or go back to game selection. Returns
# resolve_exe_folder's status. Uses its root, cand_dirs and cand_exe_name.
_exe_pick_fallback() {
    local have_more=0 fb_max=2
    if [ ${#cand_dirs[@]} -gt 1 ]; then have_more=1; fb_max=3; fi

    echo ""
    if [ "$have_more" -eq 1 ]; then
        print_option 1 "Choose from the other detected folders"
        print_option 2 "Enter the game's .exe folder path manually"
        echo ""
        print_option 3 "Go back and choose a different game"
    else
        print_option 1 "Enter the game's .exe folder path manually"
        echo ""
        print_option 2 "Go back and choose a different game"
    fi
    local choice
    while true; do
        prompt "Selection [1-${fb_max}]: "
        read_answer choice || return 1
        [[ "$choice" =~ ^[0-9]+$ ]] && [ "$choice" -ge 1 ] && [ "$choice" -le "$fb_max" ] && { choice=$((10#$choice)); break; }
        print_result "That's not a valid option — please enter a number from 1-${fb_max}." "$YELLOW"
    done

    if [ "$have_more" -eq 1 ] && [ "$choice" -eq 1 ]; then
        print_result "Detected folders with .exe files — pick the one with the game's main executable:"
        local i
        for i in "${!cand_dirs[@]}"; do
            print_option "$((i + 1))" "${cand_exe_name[${cand_dirs[$i]}]}" "in ${cand_dirs[$i]}"
        done
        print_option 0 "None of these / enter a path manually"
        while true; do
            prompt "Selection [0-${#cand_dirs[@]}]: "
            read_answer choice || return 1
            if [[ "$choice" =~ ^[0-9]+$ ]] && [ "$choice" -ge 0 ] && [ "$choice" -le ${#cand_dirs[@]} ]; then
                break
            fi
            print_result "That's not a valid option — please enter a number from 0-${#cand_dirs[@]}." "$YELLOW"
        done
        if [ "$choice" -eq 0 ]; then
            resolve_exe_manual_entry "$root" && return 0
            return 1
        fi
        GAME_DIR="${cand_dirs[$((choice - 1))]}"
        return 0
    fi

    # Collapse to manual=1 / go-back=2 whether or not the "other folders"
    # entry was present.
    [ "$have_more" -eq 1 ] && choice=$((choice - 1))
    [ "$choice" -eq 1 ] && resolve_exe_manual_entry "$root" && return 0
    return 1
}

resolve_exe_folder() {
    # Usage: resolve_exe_folder <install_root> [beta_branch] [exe_hint] [steam|gog] [steam|heroic|irori]
    # A scanned install root isn't always the .exe folder — many titles nest
    # it (e.g. GameName/bin/x64), and get_game_directory's own detection
    # comment notes exactly this. Mirrors the prefix stage's shape: first
    # asks whether to auto-detect at all (No -> straight to manual entry),
    # then builds one ranked list of candidate folders (the root itself, if
    # it holds a real .exe, followed by nested folders ranked name-match
    # first) and shows the best one for a "Found ... / Use this location?"
    # (Y/n) confirm. Declining opens a menu -- pick from the other detected
    # folders (when there's more than one), type a path, or go back to game
    # selection -- rather than dead-ending. Returns 1 (GAME_DIR left empty)
    # if the user declines/goes back at any point.
    #
    # beta_branch (optional, from game-database.json's stores.steam.beta_branch)
    # tailors the "no .exe found" case: some titles (e.g. KOTOR2) ship a
    # native Linux port that Steam installs by default, which has no .exe at
    # all -- the Windows build only comes down once the user opts into that
    # beta branch. Passed in by scan_game_libraries, which already knows the
    # matched game's profile at this point.
    #
    # exe_hint (optional, from the game profile's `exe`) is the main
    # .exe's file name. The shallowest folder under the install root holding
    # a file of that name becomes the top pick -- this handles layouts that
    # defeat the name heuristics below, e.g. Double Agent, which ships a root
    # launcher plus separate single-player and multiplayer builds. When no
    # such file exists (a different build, a moved install) detection
    # carries on as normal.
    #
    # store (optional, the scan's match) picks the Linux-build advice; without
    # it, a path under steamapps/common is Steam and anything else Heroic's.
    # launcher (optional, which launcher's library the scan matched — steam,
    # heroic or irori) names that launcher in the Linux-build advice; without
    # it the advice goes by store alone, which can't tell a Heroic and an
    # Irori GOG install apart.
    local root="$1"
    local beta_branch="$2"
    local exe_hint="$3"
    local store="$4"
    local launcher="${5:-}"
    [ -n "$store" ] || { [[ "$root" == */steamapps/common/* ]] && store="steam" || store="gog"; }
    GAME_DIR=""
    local -a orig_args=("$@")

    # A look again after a Linux-build switch (below) skips the header and
    # the "automatically?" gate the player already answered.
    if [ -z "${RESOLVE_EXE_RETRY:-}" ]; then
        print_step 2 "Locate Game Executable"
        print_paragraph "This step finds the folder ${GAME_NAME:-the game}'s .exe runs from, since the game loads" \
            "its audio DLLs from there."
    fi
    # Up-front gate, same as the prefix stage's "Find <game>'s prefix
    # automatically?" -- a detected folder is still a guess, and
    # some users would rather just type the path. confirm defaults to Yes and
    # returns 1 on EOF, so a closed stdin falls to manual entry, which itself
    # returns 1 on EOF -- a clean bail, no spin.
    if [ -z "${RESOLVE_EXE_RETRY:-}" ] && ! confirm "Find ${GAME_NAME:-the game}'s .exe automatically?"; then
        resolve_exe_manual_entry "$root" && return 0
        return 1
    fi

    local root_norm
    root_norm="$(normalize_game_name "$(basename "$root")")"

    # One ranked list of candidate folders + a representative .exe name per
    # folder (knowing the location isn't as reassuring as seeing the actual
    # filename about to be treated as the game's executable).
    local -a cand_dirs=()
    local -A cand_exe_name=()
    local launcher_exe
    launcher_exe="$(launcher_exe_for_root "$root")"
    _exe_collect_candidates

    if [ ${#cand_dirs[@]} -eq 0 ]; then
        _exe_none_found
        return
    fi

    # Confirm the top pick (the scanned root when it holds a real .exe,
    # otherwise the best name-matched nested folder) — the same
    # "Found ... / Use this location?" the prefix stage uses for its detected
    # value. Declining opens a menu rather than dead-ending back at the
    # locate-the-game step: step through the other detected folders, type a
    # path, or go back to game selection.
    echo ""
    print_status "${GREEN}Found the game executable:${NC} ${BOLD}${cand_exe_name[${cand_dirs[0]}]}${NC}" ""
    echo -e "    ${DIM}in $(tilde_path "${cand_dirs[0]}")${NC}"
    if confirm "Use this location?"; then
        GAME_DIR="${cand_dirs[0]}"
        return 0
    fi

    _exe_pick_fallback
}

confirm_game_dir_has_exe() {
    # Usage: confirm_game_dir_has_exe <id> <steam|gog> <game_name>
    # When the game profile names the game's main .exe and GAME_DIR
    # doesn't hold it (a hand-typed path one level off, say), offers to pick
    # the right folder -- the DLLs and config fixes only work next to the
    # real .exe. Keeps the current folder if the user declines or the new
    # path isn't usable.
    local exe_name
    exe_name=$(gdb_field "$1" "$2" '.exe // empty')
    [ -n "$exe_name" ] && [ -n "$GAME_DIR" ] || return 0
    find "$GAME_DIR" -maxdepth 1 -type f -iname "$(find_glob_escape "$exe_name")" -print -quit 2>/dev/null | grep -q . && return 0

    print_warning "$exe_name isn't in $(tilde_path "$GAME_DIR")."
    confirm "Choose the folder that contains $3's $exe_name?" Y || return 0
    local previous="$GAME_DIR"
    if resolve_exe_manual_entry ""; then
        check_target_writable "$GAME_DIR" "game folder"
    else
        GAME_DIR="$previous"
    fi
}

show_profile_if_unseen() {
    # Usage: show_profile_if_unseen <id> <steam|gog>
    # On the browse/manual path, the GAME PROFILE as soon as the prefix step
    # knows the game's ID: ahead of the EAX status check, so a game that's
    # blocked there still shows why, and whatever the answer to step 4's
    # audio API question. Then checks the folder holds the profile's .exe.
    # Nothing to do after a library scan, which showed it at the pick.
    [ -z "$SCANNED_NOTES_SHOWN" ] || return 0
    show_game_details_block "$1" "$2" "$GAME_DIR"
    [ -n "$SCANNED_NOTES_SHOWN" ] && confirm_game_dir_has_exe "$1" "$2" "${GAME_NAME:-the game}"
    return 0
}

# Usage: check_found_game <id> <steam|gog> <acf_file|install_root>
# What the prefix step does once it knows which game it has: the profile, the
# EAX checks, then the scan's "Continue with this game?" for a profile first
# shown here. No sets RESTART_REQUESTED. Not asked in Tools or uninstall.
check_found_game() {
    local seen="$SCANNED_NOTES_SHOWN"
    show_profile_if_unseen "$1" "$2"
    # A game on the update with a way back: the gate comes before the rollback
    # wait, not after it.
    local gate_asked=""
    if [ -z "$seen" ] && [ -n "$SCANNED_NOTES_SHOWN" ] && [ "$SCRIPT_ACTION" == "i" ] && [ -n "$1" ] \
        && ! wants_installed_list && ensure_game_database; then
        local gate_store="steam"
        [[ "$2" == gog || "$2" == non_store ]] && gate_store="$2"
        if [ "$(game_eax_gate "$1" "$gate_store")" == "rollback" ]; then
            confirm "Continue with this game?" || { RESTART_REQUESTED=1; return 0; }
            gate_asked=1
        fi
    fi
    confirm_continue_if_eax_impossible "$@"
    [ -z "$gate_asked" ] || return 0
    [ -z "$seen" ] && [ -n "$SCANNED_NOTES_SHOWN" ] || return 0
    # "Install anyway?" already asked it.
    [ -z "$RESTART_REQUESTED$BUILT_IN_CONFIRMED" ] || return 0
    wants_installed_list && return 0
    confirm "Continue with this game?" || RESTART_REQUESTED=1
}

folder_names_audio_api() {
    # Usage: folder_names_audio_api <dir>
    # True when an .exe or .dll directly in <dir> names an audio API (the same
    # strings detect_api_from_binary looks for). Ranks the exe scan's folders:
    # the engine does, a launcher or setup program doesn't.
    local f
    while IFS= read -r -d '' f; do
        case "$(basename "$f" | tr '[:upper:]' '[:lower:]')" in
            dsound.dll|dsoal-aldrv.dll|openal32.dll) continue ;;
        esac
        grep -qai "dsound\.dll\|DirectSound\|OpenAL32\.dll\|alcOpenDevice" "$f" 2>/dev/null && return 0
    done < <(find "$1" -maxdepth 1 -type f \( -iname '*.exe' -o -iname '*.dll' \) -print0 2>/dev/null)
    return 1
}

detect_api_from_binary() {
    # Usage: detect_api_from_binary <game_dir> [exe name]
    # Lower-confidence heuristic behind the game database: greps the game's
    # own .exe/.dll files for signs of each audio API, case-insensitively
    # (as Windows is: BioShock names "openal32.dll" in lowercase).
    #   DirectSound3D: "dsound.dll" or "DirectSound". The DLL name alone
    #     missed Unreal's Galaxy.dll, which creates DirectSound through COM
    #     (ole32's CoCreateInstance) and never names dsound.dll.
    #   OpenAL: "OpenAL32.dll" or "alcOpenDevice". UT3.exe reaches OpenAL
    #     through Creative's router and wrap_oal.dll rather than by name.
    # Prints one line, fields separated by \x1f (not a tab: read collapses
    # a run of tabs, which would shift an empty field): the result
    # ("openal", "directsound3d" or "both"), then the file that matched
    # DirectSound, then the one that matched OpenAL (paths relative to
    # <game_dir>), so the caller can show the player what the answer is
    # based on. Prints nothing if neither matched. The file shown should be
    # the game's own where possible, not a side library: in a first-pass test
    # the plain alphabetical first hit was usually binkw32.dll (Bink video),
    # SDL2.dll or testapp.exe. So .exe files are read before .dll files, the
    # exe folder before its subfolders, and a file naming the DLL beats one
    # that only mentions the API, except that the profile's exe wins with
    # either: TRON 2.0's Lithtech.exe only mentions DirectSound, but it is the
    # game, while the Bink video DLL beside it names dsound.dll. The profile's
    # exe, when given, goes first of all: the sort put Quake4Ded.exe (the dedicated server) ahead
    # of Quake4.exe. Files are sorted byte by byte (LC_ALL=C), so the file shown
    # is the same in every locale, and the same as the Rust engine's. "both" is common (an engine with more than
    # one backend) and the caller treats it as a low-confidence DirectSound3D
    # guess, not a confirmation. On a reinstall, this script's own
    # previously-deployed dsound.dll/dsoal-aldrv.dll/OpenAL32.dll would
    # otherwise sit right here and get read back as if they were evidence
    # about the game itself — excluded by name.
    local dir="${1%/}" main_exe=""
    local ds_named="" ds_mentioned="" openal_named="" openal_mentioned=""
    local ds_main="" openal_main="" shipped_openal="" f rel depth ext
    [ -n "${2:-}" ] && main_exe="$(find "$dir" -maxdepth 1 -type f -iname "$(find_glob_escape "$2")" -print -quit 2>/dev/null)"
    # Pass "0exe" is the profile's exe on its own, read before anything else;
    # the later passes skip it.
    for depth in 0 1 2; do
        for ext in exe dll; do
            [ "$depth" == 0 ] && { [ "$ext" == exe ] && [ -n "$main_exe" ] || continue; }
            while IFS= read -r -d '' f; do
                rel="${f#"$dir"/}"
                case "$(basename "$f")" in
                    dsound.dll|dsoal-aldrv.dll) continue ;;
                esac
                # Aureal's a3dapi.dll and a3dsnd.dll belong to a third API,
                # A3D, not DirectSound3D: they only name DirectSound because
                # A3D sits on top of it, so reading them as evidence made A3D
                # games look like DirectSound3D ones.
                case "$(basename "$f" | tr '[:upper:]' '[:lower:]')" in
                    a3dapi.dll|a3dsnd.dll) continue ;;
                esac
                # An OpenAL32.dll is read for what it is, not for what it names:
                # OpenAL Soft is this script's own (or the player's) and says
                # nothing about the game, while Creative's router (or its
                # wrap_oal.dll) shipped with the game means it plays through OpenAL.
                case "$(basename "$f" | tr '[:upper:]' '[:lower:]')" in
                    openal32.dll)
                        is_openal_soft_dll "$f" || [ -n "$shipped_openal" ] || shipped_openal="$rel"
                        continue ;;
                    wrap_oal.dll)
                        [ -n "$shipped_openal" ] || shipped_openal="$rel" ;;
                esac
                [ "$f" == "$main_exe" ] && [ "$depth$ext" != "0exe" ] && continue
                if [ -z "$openal_named" ]; then
                    if grep -qai "OpenAL32\.dll" "$f" 2>/dev/null; then
                        openal_named="$rel"
                    elif [ -z "$openal_mentioned" ] && grep -qai "alcOpenDevice" "$f" 2>/dev/null; then
                        openal_mentioned="$rel"
                    fi
                fi
                if [ -z "$ds_named" ]; then
                    if grep -qai "dsound\.dll" "$f" 2>/dev/null; then
                        ds_named="$rel"
                    elif [ -z "$ds_mentioned" ] && grep -qai "DirectSound" "$f" 2>/dev/null; then
                        ds_mentioned="$rel"
                    fi
                fi
                # Whatever the profile's exe itself showed is kept apart, so
                # it can win below.
                if [ "$depth$ext" == "0exe" ]; then
                    ds_main="${ds_named:-$ds_mentioned}"
                    openal_main="${openal_named:-$openal_mentioned}"
                fi
            done < <(if [ "$depth$ext" == "0exe" ]; then printf '%s\0' "$main_exe"
                else find "$dir" -mindepth "$depth" -maxdepth "$depth" -type f -iname "*.$ext" -print0 2>/dev/null | LC_ALL=C sort -z; fi)
        done
    done

    local ds_file="${ds_main:-${ds_named:-$ds_mentioned}}"
    local openal_file="${openal_main:-${openal_named:-$openal_mentioned}}"
    local api=""
    if [ -n "$openal_file" ] && [ -n "$ds_file" ]; then
        # An engine that names both is a coin flip, unless the game came with
        # Creative's OpenAL: then it plays through OpenAL (the way Stalker's
        # xrSound.dll names dsound.dll too).
        if [ -n "$shipped_openal" ]; then
            api="openal"; openal_file="$shipped_openal"
        else
            api="both"
        fi
    elif [ -n "$openal_file" ]; then
        api="openal"
    elif [ -n "$ds_file" ]; then
        api="directsound3d"
    fi
    if [ -n "$api" ]; then printf '%s\x1f%s\x1f%s\n' "$api" "$ds_file" "$openal_file"; fi
}

scan_evidence() {
    # Usage: scan_evidence <api> <ds_file> <openal_file>
    # The Files row's value for a detect_api_from_binary result: each API the
    # scan found and the file it's in, e.g. "OpenAL and DirectSound3D
    # (Quake4.exe)" or "DirectSound3D (Galaxy.dll)"; "neither OpenAL nor
    # DirectSound3D" for an empty result. Named as the profile and the
    # Using row name them.
    case "$1" in
        both)
            if [ "$2" == "$3" ]; then
                echo "OpenAL and DirectSound3D ($2)"
            else
                echo "OpenAL ($3) and DirectSound3D ($2)"
            fi ;;
        openal) echo "OpenAL ($3)" ;;
        directsound3d) echo "DirectSound3D ($2)" ;;
        *) echo "neither OpenAL nor DirectSound3D" ;;
    esac
}

# Usage: print_api_row <label> <value> [colour]
# One row of the audio API check (Profile, Files, Check, Using): a
# print_detected-style green label, values lined up after the longest label.
print_api_row() {
    printf ' -> %b%s:%b%*s %b%s%b\n' "$GREEN" "$1" "$NC" $(( 7 - ${#1} )) "" "${3:-}" "$2" "${3:+$NC}"
}

# The steps of confirm_continue_if_openal_native below. They share its locals
# (api, matched, scanned and the other flags) through bash's dynamic scope, so
# they only run from it. $id is the store ID and $store_arg steam or gog.

# Usage: _api_display_name <directsound3d|openal>
_api_display_name() {
    if [ "$1" == "openal" ]; then echo "OpenAL"; else echo "DirectSound3D"; fi
}

# The profile already shown for this game names the API: cross-check it
# against a live file scan, or take it as-is when the player declined the gate.
_api_step_profile() {
    # Already resolved and displayed in the GAME PROFILE block shown
    # earlier this run (show_game_details_block sets this alongside
    # SCANNED_NOTES_SHOWN) -- no need to re-query the database from
    # scratch. The gate above still governs whether it's cross-checked
    # against the installed files or simply trusted as-is.
    api="$PROFILE_API"
    db_api_raw="$api"
    matched=1
    json_checked=1

    local api_display
    api_display="$(_api_display_name "$api")"

    if [ "$attempt_auto_detect" -eq 0 ]; then
        print_note "Skipping the file cross-check -- using its profile's documented" \
            "$api_display API as-is."
    elif [ -n "$GAME_DIR" ] && [ -d "$GAME_DIR" ]; then
        print_task "Checking $game_name's files against its profile"
        local main_exe scan_result scan_ds_file scan_openal_file
        main_exe=$(gdb_field "$id" "$store" '.exe // empty')
        IFS=$'\x1f' read -r scan_result scan_ds_file scan_openal_file \
            < <(detect_api_from_binary "$GAME_DIR" "$main_exe")
        print_api_row "Profile" "$api_display"
        print_api_row "Files" "$(scan_evidence "$scan_result" "$scan_ds_file" "$scan_openal_file")"
        if [ -z "$scan_result" ]; then
            # Nothing found isn't agreement: a launcher picked as the game
            # folder (no exe in the entry) scans clean too, and reporting
            # that as a match once let a wrong API through unnoticed.
            print_api_row "Check" "– Can't tell from the files" "$DIM"
        elif [ "$scan_result" == "both" ] || [ "$scan_result" == "$api" ]; then
            print_api_row "Check" "✓ Matches the profile" "$GREEN"
        else
            local scan_display
            scan_display="$(_api_display_name "$scan_result")"
            print_api_row "Check" "✗ Doesn't match the profile" "$YELLOW"
            print_warning "$game_name's files point to $scan_display, but its profile says $api_display."
            if ! confirm "Use $api_display, as its profile says, instead of $scan_display?"; then
                api="$scan_result"
                scanned=1
            fi
        fi
    else
        print_note "$game_name's folder isn't resolved yet, so the documented API couldn't be" \
            "cross-checked against its installed files."
    fi
}

# No profile on screen: look the game up in the database.
_api_step_database() {
    # Availability is already known by this point (the pre-flight
    # check fetches/memoizes it before the main menu), so
    # there's nothing further to ask permission for here — the gate
    # above already covers it.
    ensure_game_database && json_available=1

    if [ "$json_available" -eq 0 ]; then
        json_checked=1
        print_note "game-database.json isn't available this run."
    elif [ -z "$id" ]; then
        json_checked=1
        print_note "$game_name's store ID isn't known, so it can't be looked up in the" \
            "game database."
    else
        json_checked=1
        echo ""
        print_status "Checking the game database for $game_name's audio API..."

        match_count=$(gdb_jq "$id" "$store" 'matches | length')

        if [ "${match_count:-0}" -gt 0 ]; then
            db_api_raw=$(gdb_field "$id" "$store" '(.stores[$store].api // .eax.api // "")')
            api="${db_api_raw:-directsound3d}"
            matched=1
            # Normally done in the prefix step with the profile
            # (show_profile_if_unseen); a fallback for a match it missed.
            confirm_game_dir_has_exe "$id" "$store" "$game_name"
        else
            print_note "$game_name has no profile in the game database."
        fi
    fi
}

# No profile and no database answer: a lower-confidence guess from the files.
_api_step_scan() {
    print_task "Checking which audio API $game_name uses"
    local found_ds_file found_openal_file
    IFS=$'\x1f' read -r api found_ds_file found_openal_file \
        < <(detect_api_from_binary "$GAME_DIR")
    print_api_row "Files" "$(scan_evidence "$api" "$found_ds_file" "$found_openal_file")"
    scanned=1
}

# Asks whether to go ahead with the API found. Returns 0 when the player did
# (the engine choice is made), 1 to fall through to the manual choice.
_api_step_confirm() {
    local api_display
    api_display="$(_api_display_name "$api")"
    print_api_row "Using" "$api_display"
    # Same fallback: the profile is normally shown in the prefix step.
    [ "$matched" -eq 1 ] && [ -z "$SCANNED_NOTES_SHOWN" ] && show_game_details_block "$id" "$store_arg" "$GAME_DIR"

    if [ "$api" == "openal" ]; then
        print_note "This game routes EAX through OpenAL rather than DirectSound3D, so kcat's" \
            "OpenAL Soft will be deployed."
        if confirm "Continue with OpenAL Soft deployment?"; then
            OPENAL_NATIVE_MODE=1
            return 0
        fi
    elif confirm "Continue with the DSOAL/DirectSound3D install?"; then
        # A game profile that resolves to "directsound3d" for this
        # store, or a single-API binary scan, is a positive identification — the
        # engine-selection menu can be skipped. A "both" scan result
        # references both APIs and stays low-confidence, so the menu is
        # kept as the route into OpenAL-native mode.
        if { [ "$matched" -eq 1 ] && [ "$db_api_raw" == "directsound3d" ]; } ||
           { [ "$scanned" -eq 1 ] && [ "$api" == "directsound3d" ]; }; then
            API_CONFIRMED_DS3D=1
        fi
        return 0
    fi
    # Declined: the detected/documented API isn't the one the user wants
    # (e.g. to test a game through the other path), so fall through to
    # the manual choice below rather than cancelling the whole install.
    overriding=1
    print_paragraph "$game_name was detected as $api_display." \
        "Which audio API would you like to install for instead?"
return 1
}

# Says why no API could be confirmed, ahead of the manual choice.
_api_step_explain() {
    if [ "$overriding" -eq 1 ]; then
        :
    elif [ "$scanned" -eq 1 ]; then
        print_note_arrow "The scan found no OpenAL or DirectSound3D references in $game_name's" \
            "files, so its audio API couldn't be confirmed."
    elif [ "$declined" -eq 1 ]; then
        print_note_arrow "Auto-detection was skipped, so $game_name's audio API is unconfirmed."
    elif [ "$json_checked" -eq 0 ]; then
        print_note_arrow "The game database check was skipped and $game_name's files couldn't be" \
            "scanned, so its audio API is unconfirmed."
    elif [ "$json_available" -eq 0 ]; then
        print_note_arrow "game-database.json isn't available this run and $game_name's files" \
            "couldn't be scanned, so its audio API is unconfirmed."
    else
        print_note_arrow "$game_name has no profile in the game database and its files couldn't be" \
            "scanned, so its audio API is unconfirmed."
    fi

    if [ "$overriding" -eq 0 ]; then
        print_paragraph "Almost every classic EAX title uses DirectSound3D; only a handful route" \
            "EAX through OpenAL natively. Choose DirectSound3D unless you know this" \
            "game is one of the exceptions."
    fi
}

# The DirectSound3D / OpenAL / cancel choice for an API nothing identified, or
# one the player declined.
_api_step_choose() {
    echo ""
    print_option 1 "DirectSound3D / DSOAL   [default]"
    print_option 2 "OpenAL                  (deploy kcat's OpenAL Soft)"
    echo ""
    print_option 3 "Cancel the install"

    local api_choice explicit=0
    while true; do
        prompt "Selection [1-3] [Default: 1]: "
        # EOF / empty falls back to 1: DirectSound3D is the safe default for
        # the overwhelming majority of EAX titles. Only a typed "1" is an
        # explicit choice — an accepted default doesn't confirm the API, so
        # the engine-selection menu still appears for it.
        read_answer api_choice || api_choice=""
        if [ "$api_choice" == "1" ]; then explicit=1; else explicit=0; fi
        api_choice="${api_choice:-1}"
        [[ "$api_choice" =~ ^[123]$ ]] && break
        print_result "That's not a valid option — please type 1, 2, or 3." "$YELLOW"
    done

    if [ "$api_choice" == "3" ]; then
        print_result "Install cancelled."
        exit 0
    fi

    if [ "$api_choice" == "2" ]; then
        print_status "Proceeding with kcat's OpenAL Soft." "$WHITE"
        OPENAL_NATIVE_MODE=1
    else
        [ "$explicit" -eq 1 ] && API_CONFIRMED_DS3D=1
        print_status "Proceeding with DSOAL / DirectSound3D." "$WHITE"
    fi
}

confirm_continue_if_openal_native() {
    # Usage: confirm_continue_if_openal_native <id> <steam|gog> <game_name>
    # A resolved audio API of "openal" means this game's own EAX
    # implementation routes through OpenAL natively rather than DirectSound3D — the
    # dsound.dll/DSOAL swap has nothing to intercept here. Offers a distinct
    # remediation (direct OpenAL32.dll + alsoft.ini deployment) instead of a
    # hard stop. Opens with a single upfront gate ("Detect $game_name's audio
    # API automatically?") governing everything below it -- when
    # show_game_details_block already showed this game's documented API
    # (PROFILE_API set), accepting the gate cross-checks that value
    # against a live file scan instead of re-querying the database from
    # scratch (the user was already told the answer), while declining it
    # just trusts the documented value as-is with no file scan. When nothing
    # is already known, the same gate governs the game database check
    # and detect_api_from_binary()'s lower-confidence
    # filesystem guess whenever there's no authoritative JSON answer to go
    # on — either the game isn't in game-database.json, OR the database
    # itself couldn't be loaded at all (offline, not yet merged to the
    # branch it's fetched from, etc.). When even that comes back empty (scan
    # declined, or ran but found neither API), it spells out what
    # couldn't be checked and prompts a DirectSound3D-vs-OpenAL choice rather
    # than assuming DirectSound3D — the "Audio Engine Selection" step only
    # lists the DSOAL builds, so this is the sole route into OpenAL-native
    # mode for a title nothing could identify. Every outcome prints a line
    # explaining what was checked and what was concluded; this step should
    # never end in total silence, which reads as broken rather than "nothing
    # to do."
    # A confirmed game database match still gets a (Y/n) before continuing,
    # same as the openal/binary-scan branches below it — it's still an
    # auto-detected value driving what the script does next. Declining it
    # opens the same DirectSound3D-vs-OpenAL choice (plus a cancel option)
    # instead of ending the install, so a detected API can be overridden.
    # Sets OPENAL_NATIVE_MODE, which the "Audio Engine Selection" step alone
    # consumes to pick ENGINE_CHOICE=2 (the direct OpenAL Soft swap).
    OPENAL_NATIVE_MODE=""
    # Set only when the API is *positively* identified as DirectSound3D (a
    # game profile that resolves to "directsound3d" for this store, a
    # single-API binary scan, or the user explicitly choosing DirectSound3D
    # at the fallback prompt below). The "Audio Engine Selection" step skips
    # its menu when this is set, the same way OPENAL_NATIVE_MODE forces the
    # native swap. A bare default / early return leaves it empty so the menu
    # still appears.
    API_CONFIRMED_DS3D=""
    [ "$SCRIPT_ACTION" == "i" ] || return
    # No early return on an empty store ID (a manually entered Heroic
    # prefix with no GamesConfig match, say): only the database lookup
    # needs it. The file scan and the DirectSound3D/OpenAL choice below
    # still apply, and skipping them left the step as a bare header.

    local id="$1" store_arg="$2" store="steam"
    [ "$2" == "gog" ] && store="gog"
    local game_name="${3:-this game}"

    local attempt_auto_detect=1
    confirm "Detect $game_name's audio API automatically?" || attempt_auto_detect=0

    local json_available=0 match_count=0
    local api="" matched=0 scanned=0 json_checked=0 declined=0 overriding=0
    # The game profile's audio API for this store, exactly as stored —
    # the per-store override (stores.<store>.api) if present, else eax.api,
    # else "" when the entry omits both. Distinct from $api, which is
    # defaulted to "directsound3d" for display. Only a literal "directsound3d"
    # here counts as confirmed.
    local db_api_raw=""

    if [ -n "$PROFILE_API" ]; then
        _api_step_profile
    elif [ "$attempt_auto_detect" -eq 0 ]; then
        declined=1
    else
        _api_step_database
    fi

    if [ "$matched" -eq 0 ] && [ "$attempt_auto_detect" -eq 1 ] && [ -n "$GAME_DIR" ] && [ -d "$GAME_DIR" ]; then
        _api_step_scan
    fi

    if [ -n "$api" ]; then
        _api_step_confirm && return
    fi

    _api_step_explain
    _api_step_choose
}

# The steps of detect_game_environment below. They share its attempt_auto_detect
# through bash's dynamic scope, so they only run from it.

# Steam: the game's AppID, from the library scan or the appmanifest files.
_env_find_steam_appid() {
    if [ -n "$SCANNED_APPID" ]; then
        # Already known from the library scanner in get_game_directory —
        # skip the redundant search and go straight to prefix
        # verification below regardless of the gate above: the AppID is
        # already known, and the prefix lookup after it is a mandatory
        # protontricks query with no manual alternative, so there's
        # nothing left here for the gate to meaningfully govern.
        APPID="$SCANNED_APPID"
        print_status "Using AppID ${BOLD}$APPID${NC} from the library scan." ""
    else
        if [ "$attempt_auto_detect" -eq 1 ]; then
            print_task "Searching for Steam AppID"
            # Use the top-level folder directly under steamapps/common/, not
            # the leaf of GAME_DIR — the .exe is often nested in a subfolder
            # (e.g. GameName/bin/x64), whose basename won't match the
            # appmanifest's "installdir" value.
            INSTALL_DIR="${GAME_DIR#*/steamapps/common/}"
            INSTALL_DIR="${INSTALL_DIR%%/*}"
            print_status "Scanning local appmanifest files for folder: $INSTALL_DIR" ""
            local GAME_ID_STORE GAME_ID GAME_ID_NAME GAME_ID_ROOT
            AUTO_APPID=""
            identify_game_dir "$GAME_DIR" && [ "$GAME_ID_STORE" == "steam" ] && AUTO_APPID="$GAME_ID"

            if [ -n "$AUTO_APPID" ]; then
                print_status "Found AppID: ${BOLD}$AUTO_APPID${NC}" ""
                if confirm "Use this detected Steam AppID?"; then APPID="$AUTO_APPID"; fi
            else
                print_status "Search complete. No matching AppID found." "$YELLOW"
            fi
        fi
    fi
}

# Steam: asks protontricks for the AppID's prefix and confirms it, asking for
# the AppID by hand when needed. Returns early (RESTART_REQUESTED, or the
# player quit) without a prefix.
_env_verify_steam_prefix() {
    while true; do
        if [ -z "$APPID" ]; then
            print_result "Enter the Steam AppID manually: " "$YELLOW"
            echo -e "${WHITE} Tip: Found on the game's Steam Store URL, or in Steam by right-clicking the game -> Properties -> Updates.${NC}"
            echo -e -n "> "
            if ! read_answer APPID; then
                # stdin closed (piped/exhausted) — can't keep prompting, so
                # offer game reselection / exit rather than spinning.
                print_error "A Steam AppID is required — protontricks uses it to locate the game's Proton prefix."
                prompt_restart_or_quit 0
                return
            fi
            APPID=$(echo "$APPID" | tr -dc '0-9')
            # Empty / non-numeric entry: re-prompt. There's no skip — the
            # AppID is required for protontricks to locate the prefix.
            [ -z "$APPID" ] && continue
        fi

        echo ""
        print_status "Querying Protontricks database for AppID ${BOLD}${APPID}${NC}..." ""
        # Output (and errors) go to the log too, so a failed lookup shows why.
        log_cmd "protontricks -c 'echo \$WINEPREFIX' $APPID${STEAM_DIR:+ (STEAM_DIR=$STEAM_DIR)}"
        DETECTED_STEAM_PREFIX=$(protontricks -c 'echo $WINEPREFIX' "$APPID" 2>> "$EAX_LOG_FILE" | tee -a "$EAX_LOG_FILE" | grep "/pfx" | tail -n 1 | tr -d '\r')

        if [ -n "$DETECTED_STEAM_PREFIX" ] && [ -d "$DETECTED_STEAM_PREFIX" ]; then
            print_detected "Detected Prefix" "$DETECTED_STEAM_PREFIX"
            if confirm "Use this detected prefix?"; then
                PREFIX_PATH="$DETECTED_STEAM_PREFIX"
                ACF_FILE="${GAME_DIR%%/steamapps/common/*}/steamapps/appmanifest_${APPID}.acf"
                if [ -z "$GAME_NAME" ]; then
                    # Same source appid/gog_id already come from, not the
                    # curated JSON — the appmanifest's own "name" key.
                    [ -f "$ACF_FILE" ] && GAME_NAME=$(acf_value "$ACF_FILE" name)
                    [ -z "$GAME_NAME" ] && GAME_NAME=$(steam_shortcuts | awk -F'\x1f' -v id="$APPID" '$1 == id { print $2; exit }')
                    [ -z "$GAME_NAME" ] && GAME_NAME="AppID $APPID"
                fi
                check_found_game "$APPID" "steam" "$ACF_FILE"
                # User chose to go back and pick a different game — unwind
                # to the config flow's Step 1-2 loop.
                [ -n "$RESTART_REQUESTED" ] && return
                break
            fi
            APPID=""
        elif [ -d "$STEAM_LIBRARY/steamapps/compatdata/$APPID/pfx/drive_c" ]; then
            # The prefix is right there beside the game, so it's
            # protontricks that can't see it — and every later registry
            # step goes through protontricks too, so it has to be fixed
            # rather than worked around.
            log_cmd "steam: $STEAM_LIBRARY/steamapps/compatdata/$APPID/pfx exists, but protontricks didn't report it"
            print_error "The Proton prefix for AppID ${APPID} exists, but protontricks couldn't find it:" \
                "  $STEAM_LIBRARY/steamapps/compatdata/$APPID/pfx"
            if declare -F protontricks &>/dev/null; then
                # Preflight only defines the function for the Flatpak build.
                print_paragraph "Flatpak protontricks can only see the folders it has been given access to." \
                    "Allow it to read this Steam library by running the command below, then" \
                    "check again:" \
                    "" \
                    "  flatpak override --user --filesystem=\"$STEAM_LIBRARY\" com.github.Matoking.protontricks"
            else
                print_paragraph "protontricks' own output is in the run log, and usually says why."
            fi
            if ! confirm "Check this AppID again?"; then APPID=""; fi
        else
            print_error "Proton prefix not found for AppID ${APPID}."
            if install_is_linux_build "$(game_install_root)"; then
                # A Linux build never runs through Proton, so launching it
                # won't make a prefix: the Windows build has to come first.
                local beta_branch=""
                ensure_game_database && beta_branch=$(gdb_field "$APPID" steam '.stores.steam.beta_branch // empty')
                print_paragraph "Steam installed the Linux version of ${GAME_NAME:-this game}, which doesn't use Proton."
                print_linux_build_note steam "$beta_branch"
                print_paragraph "Then launch ${GAME_NAME:-the game} once, close it, and check again."
            else
                print_paragraph "If you just installed this game, Proton has not generated the prefix yet." \
                    "Please launch the game at least once, close it, and try again."
            fi
            # "No" clears the AppID and drops back to the manual prompt for a
            # corrected value; an empty entry there triggers restart/quit.
            if ! confirm "Check this AppID again?"; then APPID=""; fi
        fi
    done
}

# Non-Steam: Irori's prefix for the game folder, offered for confirmation.
# Returns 1 when no Irori config folder exists or the game folder isn't in
# any of Irori's libraries, so detect_game_environment can fall back to
# Heroic and the Wine launchers.
_env_find_irori_prefix() {
    IRORI_APP_NAME=""
    IRORI_GAME_ID=""; IRORI_EXPECTED_PREFIX=""; IRORI_PREFIX_SOURCE=""; IRORI_GAME_TITLE=""; IRORI_ROOT=""; IRORI_JSON=""; IRORI_RUNNER=""; IRORI_STORE=""; IRORI_RUNNER_TYPE=""
    # The other launchers' values go too: the prefix check, the game
    # settings and the run log all read them by name, and a previous game's
    # would name the wrong launcher for this one.
    HEROIC_APP_NAME=""; HEROIC_GAME_ID=""; WINE_LAUNCHER=""; WINE_LAUNCHER_WINE=""
    # A scan row names its launcher: another launcher may track the game too,
    # but Irori is only looked up for its own row, or for a path typed by hand.
    if [ -n "$SCANNED_LAUNCHER" ] && [ "$SCANNED_LAUNCHER" != "Irori" ]; then
        log_cmd "irori: $GAME_DIR is $SCANNED_LAUNCHER's, not looked up in Irori's library"
        return 1
    fi
    local gog
    if [ "$attempt_auto_detect" -eq 1 ]; then
        IFS=$'\x1f' read -r IRORI_EXPECTED_PREFIX gog IRORI_GAME_ID IRORI_PREFIX_SOURCE IRORI_GAME_TITLE IRORI_ROOT IRORI_RUNNER \
            <<< "$(detect_irori_prefix_verbose "$GAME_DIR")"
    else
        # Still look the game up (quietly) so the prefix check below can
        # compare a hand-typed prefix with the one Irori uses.
        IFS=$'\x1f' read -r IRORI_EXPECTED_PREFIX gog IRORI_GAME_ID IRORI_PREFIX_SOURCE IRORI_GAME_TITLE IRORI_ROOT IRORI_RUNNER \
            <<< "$(detect_irori_prefix_verbose "$GAME_DIR" 2>/dev/null)"
    fi
    # No ID means no Irori install matched — not an Irori game.
    [ -n "$IRORI_GAME_ID" ] || return 1
    # IRORI_APP_NAME is the GOG app name for GOG games (used for profile
    # lookups), empty for Epic and sideloaded games. IRORI_GAME_ID is the
    # Irori ID (always set, but not necessarily a GOG ID).
    IRORI_APP_NAME="$gog"
    IRORI_STORE=""
    case "$IRORI_RUNNER" in
        gog) IRORI_STORE="gog" ;;
        legendary) IRORI_STORE="epic" ;;
        sideload) IRORI_STORE="sideload" ;;
    esac
    if [ "$attempt_auto_detect" -eq 1 ]; then
        if [ -n "$IRORI_EXPECTED_PREFIX" ]; then
            print_detected "Detected Prefix" "$IRORI_EXPECTED_PREFIX"
            [ "$IRORI_PREFIX_SOURCE" == "global" ] && print_status "This is Irori's global prefix, because ${IRORI_GAME_TITLE:-this game} has no prefix of its own." "$DIM"
            if confirm "Use this detected prefix?"; then
                PREFIX_PATH="$IRORI_EXPECTED_PREFIX"
            fi
        fi
    fi
    return 0
}

# Non-Steam: Heroic's prefix for the game folder, offered for confirmation.
_env_find_heroic_prefix() {
    HEROIC_APP_NAME=""
    HEROIC_GAME_ID=""; HEROIC_EXPECTED_PREFIX=""; HEROIC_PREFIX_SOURCE=""; HEROIC_GAME_TITLE=""; HEROIC_ROOT=""; HEROIC_RUNNER_TYPE=""
    DETECTED_PREFIX=""; DETECTED_APP_NAME=""
    # A scan row names its launcher: another launcher may track the game too,
    # but Heroic is only looked up for its own row, or for a path typed by hand.
    if [ -z "$SCANNED_LAUNCHER" ] || [ "$SCANNED_LAUNCHER" == "Heroic" ]; then
        if [ "$attempt_auto_detect" -eq 1 ]; then
            IFS=$'\x1f' read -r DETECTED_PREFIX DETECTED_APP_NAME HEROIC_GAME_ID HEROIC_PREFIX_SOURCE HEROIC_GAME_TITLE HEROIC_ROOT \
                <<< "$(detect_heroic_prefix_verbose "$GAME_DIR")"
        else
            # Still look the game up (quietly) so the prefix check below can
            # compare a hand-typed prefix with the one Heroic uses.
            IFS=$'\x1f' read -r DETECTED_PREFIX DETECTED_APP_NAME HEROIC_GAME_ID HEROIC_PREFIX_SOURCE HEROIC_GAME_TITLE HEROIC_ROOT \
                <<< "$(detect_heroic_prefix_verbose "$GAME_DIR" 2>/dev/null)"
        fi
    fi
    HEROIC_EXPECTED_PREFIX="$DETECTED_PREFIX"
    WINE_LAUNCHER=""; WINE_LAUNCHER_WINE=""; WINE_LAUNCHER_FILE=""; WINE_LAUNCHER_ID=""
    # Not in Heroic's library: Lutris, Bottles or Faugus may run it instead.
    if [ -z "$DETECTED_PREFIX" ] && [ -z "$HEROIC_GAME_ID" ]; then
        _env_find_wine_launcher_prefix
    fi
    # Found from the game folder, not the prefix, so it's kept whichever
    # prefix is used: a typed one still gets the game's profile, its EAX
    # check and its settings.
    HEROIC_APP_NAME="$DETECTED_APP_NAME"
    if [ "$attempt_auto_detect" -eq 1 ]; then
        if [ -n "$DETECTED_PREFIX" ]; then
            print_detected "Detected Prefix" "$DETECTED_PREFIX"
            [ "$HEROIC_PREFIX_SOURCE" == "shared" ] && print_status "This is Heroic's shared prefix, because ${HEROIC_GAME_TITLE:-this game} has no prefix of its own." "$DIM"
            if confirm "Use this detected prefix?"; then
                PREFIX_PATH="$DETECTED_PREFIX"
            fi
        fi
    fi
    # Whether Heroic knows the game at all, the way _env_find_irori_prefix
    # reports it. Leaving this to the last command's status made the caller read
    # a declined prefix confirmation as "Heroic has nothing" and, worse, an empty
    # run as "Heroic has something" — so an Irori-only game was offered as
    # Heroic's too, and a Heroic game the player turned down was dropped.
    [ -n "$HEROIC_GAME_ID" ]
}

# Prints every launcher that records $GAME_DIR, one per line: Heroic or Irori
# when they have a record for the folder, then each of Lutris, Bottles and
# Faugus with a game whose exe is there. A Steam folder is only ever Steam's,
# so it isn't listed. The same rule as library::launchers_of_dir in core/.
launchers_for_dir() {
    local launcher title exe prefix wine cfg_file cfg_id dir id seen=" "
    steam_shortcut_appid "$GAME_DIR" >/dev/null && echo "Steam"
    IFS=$'\x1f' read -r _ _ id _ <<< "$(detect_heroic_prefix_verbose "$GAME_DIR" 2>/dev/null)"
    [ -z "$id" ] || echo "Heroic"
    IFS=$'\x1f' read -r _ _ id _ <<< "$(detect_irori_prefix_verbose "$GAME_DIR" 2>/dev/null)"
    [ -z "$id" ] || echo "Irori"
    while IFS=$'\x1f' read -r launcher title exe prefix wine cfg_file cfg_id; do
        dir="$(dirname "$exe")"
        [[ "$seen" == *" $launcher "* ]] && continue
        if [ "${GAME_DIR%/}" == "$dir" ] || [[ "$GAME_DIR" == "$dir"/* ]] || [[ "$dir" == "${GAME_DIR%/}"/* ]]; then
            seen+="$launcher "
            echo "$launcher"
        fi
    done < <(wine_launcher_records)
}

# A folder with no scan row behind it (typed in, or EAX_RESTORE_GAME_DIR) has
# no launcher yet. One launcher that records it is used without asking; more
# than one, the player says which, and the answer stands in for the row they
# would have picked (SCANNED_LAUNCHER).
_pick_typed_launcher() {
    [ -z "$SCANNED_LAUNCHER" ] || return 0
    local found=() l n choice
    while IFS= read -r l; do [ -z "$l" ] || found+=("$l"); done < <(launchers_for_dir)
    [ "${#found[@]}" -gt 1 ] || return 0
    print_paragraph "${GAME_NAME:-This game} is in more than one launcher."
    n=0
    for l in "${found[@]}"; do n=$((n + 1)); print_option "$n" "$l"; done
    while true; do
        prompt "Which launcher should ${GAME_NAME:-the game} be set up through? [1-${#found[@]}]: "
        read_answer choice || return 1
        if [[ "$choice" =~ ^[0-9]+$ ]] && [ "$choice" -ge 1 ] && [ "$choice" -le "${#found[@]}" ]; then
            SCANNED_LAUNCHER="${found[$((10#$choice - 1))]}"
            log_cmd "typed folder: $GAME_DIR is in ${found[*]}; the user chose $SCANNED_LAUNCHER"
            return 0
        fi
        print_result "That's not a valid option — please enter a number from 1-${#found[@]}." "$YELLOW"
    done
}

# Non-Steam, not in Heroic: the Lutris, Bottles or Faugus entry whose exe is
# in the game folder (or a folder of it, or one under it). Its prefix is
# offered like Heroic's, and resolve_heroic_runner uses its Wine build. A
# prefix that doesn't exist yet is still offered: the check after it says to
# launch the game once.
_env_find_wine_launcher_prefix() {
    local launcher title exe prefix wine cfg_file cfg_id dir hit=""
    WINE_LAUNCHER=""; WINE_LAUNCHER_WINE=""; WINE_LAUNCHER_FILE=""; WINE_LAUNCHER_ID=""
    while IFS=$'\x1f' read -r launcher title exe prefix wine cfg_file cfg_id; do
        [ -z "$SCANNED_LAUNCHER" ] || [ "$launcher" == "$SCANNED_LAUNCHER" ] || continue
        dir="$(dirname "$exe")"
        if [ "${GAME_DIR%/}" == "$dir" ] || [[ "$GAME_DIR" == "$dir"/* ]] || [[ "$dir" == "${GAME_DIR%/}"/* ]]; then
            hit=1; break
        fi
    done < <(wine_launcher_records)
    if [ -z "$hit" ]; then
        log_cmd "wine launchers: $GAME_DIR isn't in Lutris, Bottles or Faugus"
        return 0
    fi
    WINE_LAUNCHER="$launcher"; WINE_LAUNCHER_WINE="$wine"; WINE_LAUNCHER_FILE="$cfg_file"; WINE_LAUNCHER_ID="$cfg_id"
    log_cmd "wine launchers: $GAME_DIR is $launcher's \"$title\" (prefix ${prefix:-none}, wine ${wine:-not found})"
    [ "$attempt_auto_detect" -eq 1 ] || return 0
    print_status "Found in $launcher: ${BOLD}$title${NC}" ""
    if [ -n "$prefix" ]; then
        print_detected "Detected Prefix" "$prefix"
        if confirm "Use this detected prefix?"; then
            PREFIX_PATH="$prefix"
        fi
    fi
}

# Non-Steam: confirms the prefix, asking for a path by hand when needed.
# Returns 1 on an early exit (RESTART_REQUESTED, or the player quit).
_env_verify_wine_prefix() {
    local gog_id_for_profile install_path="" irori_example=""
    while true; do
        if [ -z "$PREFIX_PATH" ]; then
            print_result "Enter the Wine prefix path: " "$YELLOW"
            if [ "$LAUNCHER_TYPE" == "3" ]; then
                irori_example=""
                [ -n "$IRORI_ROOT" ] && irori_example="$(irori_prefixes_root "$IRORI_ROOT/settings.json")"
                echo -e "${WHITE} Example Irori: ${irori_example:-<your Irori prefixes folder>}/[Game-Name]${NC}"
            else
                echo -e "${WHITE} Example Heroic: ~/Games/Heroic/Prefixes/[Game-Name]${NC}"
            fi
            echo -e -n "> "
            if ! read_answer PREFIX_PATH; then
                # stdin closed (piped/exhausted) — can't keep prompting, so
                # offer game reselection / exit rather than spinning.
                print_error "A Wine prefix is required — it's where the DLL override and prefix-side files go."
                prompt_restart_or_quit 0
                return 1
            fi
            # Empty entry: re-prompt. There's no skip — the prefix is where
            # the DLL override, the system32/syswow64 copy and the VC++
            # check all happen.
            [ -z "$PREFIX_PATH" ] && continue
            PREFIX_PATH="$(clean_typed_path "$PREFIX_PATH")"
            [ -n "$PREFIX_PATH" ] && [[ "$PREFIX_PATH" != /* ]] && PREFIX_PATH="$PWD/$PREFIX_PATH"
        fi

        if [ -d "$PREFIX_PATH/drive_c" ]; then
            echo ""
            print_status "Prefix verified!" "$GREEN"
            if [ "$LAUNCHER_TYPE" == "3" ]; then
                if ! check_irori_prefix_match; then PREFIX_PATH=""; continue; fi
            elif ! check_heroic_prefix_match; then PREFIX_PATH=""; continue; fi
            gog_id_for_profile="${IRORI_APP_NAME:-${HEROIC_APP_NAME:-}}"
            if [ -z "$gog_id_for_profile" ] && [ "$LAUNCHER_TYPE" == "3" ] \
                && identify_game_dir "$GAME_DIR" && [ "$GAME_ID_STORE" == "gog" ]; then
                gog_id_for_profile="$GAME_ID"
                [ -z "$GAME_NAME" ] && GAME_NAME="$GAME_ID_NAME"
            fi
            if [ -z "$GAME_NAME" ] && [ -n "$gog_id_for_profile" ]; then
                # Same source the GOG ID already comes from, not the
                # curated JSON — the launcher's own install folder name.
                if [ "$LAUNCHER_TYPE" == "3" ]; then
                    install_path=$(find_irori_install_path "$gog_id_for_profile")
                else
                    install_path=$(find_heroic_install_path "$gog_id_for_profile")
                fi
                [ -n "$install_path" ] && GAME_NAME="$(basename "$install_path")"
                [ -z "$GAME_NAME" ] && GAME_NAME="GOG ID $gog_id_for_profile"
            fi
            check_found_game "$gog_id_for_profile" "gog" "$(game_install_root)"
            # User chose to go back and pick a different game — unwind to
            # the config flow's Step 1-2 loop.
            [ -n "$RESTART_REQUESTED" ] && return 1
            break
        else
            print_error "Initialised Wine prefix not found at that location."
            print_paragraph "If you just installed this game, the launcher has not generated the prefix yet." \
                "Please run the game at least once, close it, and try again."

            # "No" clears the path and drops back to the manual prompt for a
            # corrected value; an empty entry there triggers restart/quit.
            if ! confirm "Check this path again?"; then PREFIX_PATH=""; fi
        fi
    done
    return 0
}

detect_game_environment() {
    APPID=""
    PREFIX_PATH=""

    print_paragraph "This step works out which launcher runs ${GAME_NAME:-the game}, and which Wine" \
        "or Proton prefix it uses."

    local attempt_auto_detect=1
    confirm "Find ${GAME_NAME:-the game}'s prefix automatically?" || attempt_auto_detect=0

    # A typed folder (no scan row) has no launcher yet: one launcher that
    # records it is used without asking, more than one, the player says which —
    # the answer stands in for the row they would have picked.
    if [[ "$GAME_DIR" != *"/steamapps/common/"* ]]; then
        _pick_typed_launcher || return
    fi
    # A non-Steam shortcut goes by its own appid, like any Proton game.
    local shortcut=""
    if [[ "$GAME_DIR" != *"/steamapps/common/"* ]] && [[ -z "$SCANNED_LAUNCHER" || "$SCANNED_LAUNCHER" == "Steam" ]]; then
        shortcut="$(steam_shortcut_appid "$GAME_DIR")" && SCANNED_APPID="$shortcut"
    fi

    if [[ "$GAME_DIR" == *"/steamapps/common/"* ]] || [ -n "$shortcut" ]; then
        LAUNCHER_TYPE="1"
        print_result "Steam installation detected!" "$GREEN"
        _env_find_steam_appid
        pin_steam_dir
        print_task "Verifying Wine Prefix"
        _env_verify_steam_prefix
    else
        # _env_find_irori_prefix only runs for that choice or no launcher at
        # all, so an Irori row is never dropped for a Heroic one, and a
        # Heroic row is never dropped for Irori's.
        # Irori first: its per-game settings and store records are only
        # consulted when the game folder matches one of its libraries, so a
        # manual prefix, a Heroic game or a Lutris/Bottles/Faugus one falls
        # through to it below unchanged.
        if _env_find_irori_prefix; then
            LAUNCHER_TYPE="3"
            print_result "Irori installation detected!" "$GREEN"
        else
            LAUNCHER_TYPE="2"
            print_result "Non-Steam installation detected (Heroic, Lutris, Bottles, Faugus, or a Wine prefix you made yourself)!" "$GREEN"
            _env_find_heroic_prefix
        fi
        _env_verify_wine_prefix || return

        # Runs for uninstall too: its registry cleanup goes through the
        # same Wine binary, so it needs the game's own runner just as much.
        # Not gated or confirmed, unlike the prefix search: this reads the
        # settings of the prefix just confirmed rather than guessing, and
        # any other Wine would reintroduce the mismatch this fixes.
        if [ -n "$PREFIX_PATH" ]; then
            if [ "$LAUNCHER_TYPE" == "3" ]; then
                print_task "Checking which Wine version Irori launches ${GAME_NAME:-this game} with"
                resolve_irori_runner
            else
                print_task "Checking which Wine version ${WINE_LAUNCHER:-Heroic} uses for ${GAME_NAME:-this game}"
                resolve_heroic_runner
            fi
        fi
    fi
}

resolve_heroic_runner() {
    # Points WINE_CMD/WINESERVER_CMD at the Wine build Heroic actually runs
    # this game with, read from its GamesConfig/<app>.json "wineVersion".
    # Preflight's default is whatever `wine` is on PATH (or the first one
    # under Heroic's tools folder) — e.g. a system Wine 8.0 writing into a
    # GE-Proton 11 prefix, which is what a Halo CE bug report showed. Wine
    # and Proton keep the registry in different layouts between versions,
    # so the game's own runner is the only one whose changes are sure to
    # land where the game will read them. Heroic's Proton prefixes keep
    # drive_c at the prefix root (pfx is a symlink to "."), so Proton's own
    # files/bin/wine can run against PREFIX_PATH directly.
    local json="" runner_type runner_bin runner_name dir wine_bin="" server_bin=""
    if [ -z "$HEROIC_GAME_ID" ] && [ -n "${WINE_LAUNCHER:-}" ]; then
        _wine_launcher_runner
        return
    fi
    # The game's own settings first (when it was found in Heroic's library
    # and they name a Wine version), else whichever entry claims this prefix.
    if [ -n "$HEROIC_GAME_ID" ] && [ -n "$HEROIC_ROOT" ] && grep -q '"wineVersion"' "$HEROIC_ROOT/GamesConfig/$HEROIC_GAME_ID.json" 2>/dev/null; then
        json="$HEROIC_ROOT/GamesConfig/$HEROIC_GAME_ID.json"
    else
        json=$(heroic_configs_for_prefix "$PREFIX_PATH" | head -n 1)
    fi
    log_cmd "heroic runner: reading ${json:-no GamesConfig found}"
    HEROIC_JSON="$json"
    if [ -n "$json" ]; then
        # \x1f-separated rather than @tsv: tab is IFS whitespace, so an
        # empty field (no "name", say) would shift the rest one to the left.
        IFS=$'\x1f' read -r runner_type runner_bin runner_name server_bin <<< "$(jq -r \
            'first(.[] | objects | select(.wineVersion?) | .wineVersion) | [.type // "", .bin // "", .name // "", .wineserver // ""] | join("\u001f")' \
            "$json" 2>/dev/null)"
        HEROIC_RUNNER_TYPE="$runner_type"
        case "$runner_type" in
            proton)
                dir=$(dirname "$runner_bin")
                for d in "$dir/files/bin" "$dir/dist/bin"; do
                    if [ -x "$d/wine" ]; then wine_bin="$d/wine"; server_bin="$d/wineserver"; break; fi
                done
                ;;
            wine)
                [ -x "$runner_bin" ] && wine_bin="$runner_bin"
                [ -z "$server_bin" ] && server_bin="$(dirname "$runner_bin")/wineserver"
                ;;
        esac
    fi

    if [ -n "$wine_bin" ]; then
        WINE_CMD="$wine_bin"
        WINESERVER_CMD=""
        [ -x "$server_bin" ] && WINESERVER_CMD="$server_bin"
        # Name only, as Heroic's own Wine Version dropdown shows it; the
        # full path goes in the run log's "Wine used:" summary line.
        print_status "Using the same Wine version Heroic launches ${GAME_NAME:-this game} with: ${runner_name:-$runner_type}" "$GREEN"
        return 0
    fi

    WINESERVER_CMD=""
    if [ -n "$runner_type" ]; then
        print_warning_arrow "Heroic's Wine version for ${GAME_NAME:-this game} (${runner_name:-$runner_type}) wasn't found." \
            "Expected at $runner_bin, so ${WINE_CMD:-no Wine binary} will be used instead." \
            "If EAX doesn't show up in-game, that's the likely cause."
    elif [ -n "$WINE_CMD" ]; then
        print_warning_arrow "No Heroic settings were found for this prefix, so $WINE_CMD will be used." \
            "If ${GAME_NAME:-the game} runs on Proton or a different Wine build, EAX may not show up in-game."
    fi
    return 1
}

resolve_irori_runner() {
    # Same job as resolve_heroic_runner for Irori: point WINE_CMD/
    # WINESERVER_CMD at the Wine build Irori actually runs this game with.
    # Irori's wineVersion is flat ({bin,name,type,...}) and sits either in
    # the game's own settings (games/<runner>/<app>.json) or in the global
    # settings.json — the game's own entry wins, matching how Irori reads
    # them. Wine and Proton keep the registry in different layouts between
    # versions, so the game's own runner is the only one whose changes are
    # sure to land where the game will read them.
    local json="" runner_type runner_bin runner_name server_bin dir wine_bin=""
    json="$IRORI_ROOT/games/$IRORI_RUNNER/$(irori_sanitize "$IRORI_GAME_ID").json"
    # A game's settings only count when they name a Wine binary, the way
    # Irori's own runtime treats an entry without .bin as unset.
    if ! jq -e '(.wineVersion // {}) | (.bin // "") != ""' "$json" >/dev/null 2>&1; then
        json="$IRORI_ROOT/settings.json"
    fi
    log_cmd "irori runner: reading ${json:-no settings found}"
    IRORI_JSON="$json"
    if [ -n "$json" ]; then
        # \x1f-separated rather than @tsv: tab is IFS whitespace, so an
        # empty field (no "name", say) would shift the rest one to the left.
        IFS=$'\x1f' read -r runner_type runner_bin runner_name server_bin <<< "$(jq -r \
            '(.wineVersion // {}) | [.type // "", .bin // "", .name // "", .wineserver // ""] | join("\u001f")' \
            "$json" 2>/dev/null)"
        IRORI_RUNNER_TYPE="$runner_type"
        case "$runner_type" in
            proton)
                dir=$(dirname "$runner_bin")
                for d in "$dir/files/bin" "$dir/dist/bin"; do
                    if [ -x "$d/wine" ]; then wine_bin="$d/wine"; server_bin="$d/wineserver"; break; fi
                done
                ;;
            wine)
                [ -x "$runner_bin" ] && wine_bin="$runner_bin"
                [ -z "$server_bin" ] && server_bin="$(dirname "$runner_bin")/wineserver"
                ;;
        esac
    fi

    if [ -n "$wine_bin" ]; then
        WINE_CMD="$wine_bin"
        WINESERVER_CMD=""
        [ -x "$server_bin" ] && WINESERVER_CMD="$server_bin"
        # Name only, as Irori's own Wine Version dropdown shows it; the
        # full path goes in the run log's "Wine used:" summary line.
        print_status "Using the same Wine version Irori launches ${GAME_NAME:-this game} with: ${runner_name:-$runner_type}" "$GREEN"
        return 0
    fi

    WINESERVER_CMD=""
    if [ -n "$runner_type" ]; then
        print_warning_arrow "Irori's Wine version for ${GAME_NAME:-this game} (${runner_name:-$runner_type}) wasn't found." \
            "Expected at $runner_bin, so ${WINE_CMD:-no Wine binary} will be used instead." \
            "If EAX doesn't show up in-game, that's the likely cause."
    elif [ -n "$WINE_CMD" ]; then
        print_warning_arrow "No Irori settings were found for this prefix, so $WINE_CMD will be used." \
            "If ${GAME_NAME:-the game} runs on Proton or a different Wine build, EAX may not show up in-game."
    fi
    return 1
}

# Usage: _wine_launcher_runner   (from resolve_heroic_runner)
# Points WINE_CMD/WINESERVER_CMD at the Wine build Lutris, Bottles or Faugus
# runs the game with (WINE_LAUNCHER_WINE), for the same reason as Heroic's.
_wine_launcher_runner() {
    local wine="${WINE_LAUNCHER_WINE:-}" d name
    if [ -n "$wine" ] && [ -x "$wine" ]; then
        d="$(dirname "$(dirname "$wine")")"
        case "$(basename "$d")" in files|dist) d="$(dirname "$d")"; HEROIC_RUNNER_TYPE="proton" ;; *) HEROIC_RUNNER_TYPE="wine" ;; esac
        name="$(basename "$d")"
        WINE_CMD="$wine"
        WINESERVER_CMD=""
        [ -x "$(dirname "$wine")/wineserver" ] && WINESERVER_CMD="$(dirname "$wine")/wineserver"
        log_cmd "wine launchers: $WINE_LAUNCHER's Wine build $WINE_CMD"
        print_status "Using the same Wine version $WINE_LAUNCHER launches ${GAME_NAME:-this game} with: $name" "$GREEN"
        return 0
    fi
    WINESERVER_CMD=""
    print_warning_arrow "Couldn't find the Wine version $WINE_LAUNCHER runs ${GAME_NAME:-this game} with, so ${WINE_CMD:-no Wine binary} will be used instead." \
        "If EAX doesn't show up in ${GAME_NAME:-the game}, that's the likely cause."
    return 1
}

flush_wine_registry() {
    # Usage: flush_wine_registry [spinner label]
    # Wine keeps the registry in wineserver's memory and only writes
    # user.reg once the server shuts down, so wait for that before reading
    # the file back. Best-effort: a timeout just means the check below may
    # not see the change yet.
    local label="${1:-Checking the DLL override...}"
    if [ "$LAUNCHER_TYPE" == "1" ] && [ -n "$APPID" ]; then
        log_cmd "protontricks wineserver -w (AppID $APPID)"
        # timeout goes inside -c: the Flatpak protontricks is a shell
        # function, which timeout can't run.
        run_with_spinner "$label" "$EAX_LOG_FILE" protontricks -c "timeout 60 wineserver -w" "$APPID"
    elif [ -n "$WINE_CMD" ]; then
        local server="${WINESERVER_CMD:-$(dirname "$WINE_CMD")/wineserver}"
        [ -x "$server" ] || server="wineserver"
        log_cmd "$server -w (prefix $PREFIX_PATH)"
        run_with_spinner "$label" "$EAX_LOG_FILE" env WINEPREFIX="$PREFIX_PATH" timeout 60 "$server" -w
    fi
}

registry_has_value() {
    # Usage: registry_has_value <reg file> <section> <line>
    # e.g. registry_has_value "$PREFIX_PATH/user.reg" 'Software\\Wine\\DllOverrides' '"dsound"="native,builtin"'
    # Looks for an exact value line inside one section of a Wine .reg store
    # file. Values go through ENVIRON, not awk -v, because -v would collapse
    # the doubled backslashes Wine writes in section names.
    SEC="[$2]" WANT="$3" awk 'BEGIN { sec = ENVIRON["SEC"]; want = tolower(ENVIRON["WANT"]) }
        index($0, sec " ") == 1 || $0 == sec { in_sec = 1; next }
        /^\[/ { in_sec = 0 }
        in_sec && tolower($0) == want { found = 1 }
        END { exit !found }' "$1"
}

verify_dll_override() {
    # Usage: verify_dll_override <dll name>
    # Reads the override back from the prefix's user.reg after regedit
    # reported success — regedit can exit 0 without the key ever landing
    # (e.g. a different Wine build than the prefix's own). Returns 0 if
    # found, 1 if missing, 2 if there's no user.reg to check (never treated
    # as a failure, since that says nothing about the override itself).
    local dll="$1" store="$PREFIX_PATH/user.reg"
    flush_wine_registry
    [ -f "$store" ] || { log_cmd "override check skipped: $store not found"; return 2; }
    if registry_has_value "$store" 'Software\\Wine\\DllOverrides' "\"$dll\"=\"native,builtin\""; then
        log_cmd "override check: \"$dll\"=\"native,builtin\" found in $store"
        return 0
    fi
    log_cmd "override check: \"$dll\"=\"native,builtin\" NOT found in $store"
    return 1
}

# Usage: make_reg_file <name>
# Creates a new, empty .reg file in GAME_DIR (see the callers for why not
# /tmp) and sets REG_FILE to its path. mktemp makes the name unguessable and
# never follows a planted link; finish_run_log removes whatever an interrupted
# run left in TEMP_FILES_AT_EXIT. Not a $(...) capture, so the array update stays.
make_reg_file() {
    REG_FILE="$(mktemp "$GAME_DIR/.eax-restore-$1-XXXXXX.reg")" || return 1
    TEMP_FILES_AT_EXIT+=("$REG_FILE")
}

apply_registry_patch() {
    # Returns regedit's exit status, or 1 when there was nothing to run it
    # with (no AppID / Wine binary / prefix) or the .reg file couldn't be
    # written — callers use this to decide whether to report "Injected" or
    # "removed", so it must never look like success when nothing happened.
    local reg_file="$1" rc=1
    if [ ! -s "$reg_file" ]; then
        log_cmd "regedit skipped: $reg_file is missing or empty"
        return 1
    fi
    if [ "$LAUNCHER_TYPE" == "1" ] && [ -n "$APPID" ]; then
        log_cmd "protontricks regedit $reg_file (AppID $APPID)"; sed 's/^/  | /' "$reg_file" >> "$EAX_LOG_FILE" 2>/dev/null
        run_with_spinner "Updating the prefix's registry..." "$EAX_LOG_FILE" protontricks -c "regedit $(shell_quote "$reg_file")" "$APPID"
        rc=$?; echo "[exit $rc]" >> "$EAX_LOG_FILE"
    elif [[ "$LAUNCHER_TYPE" == "2" || "$LAUNCHER_TYPE" == "3" ]] && [ -d "$PREFIX_PATH/drive_c" ] && [ -n "$WINE_CMD" ]; then
        log_cmd "$WINE_CMD regedit $reg_file (prefix $PREFIX_PATH)"; sed 's/^/  | /' "$reg_file" >> "$EAX_LOG_FILE" 2>/dev/null
        run_with_spinner "Updating the prefix's registry..." "$EAX_LOG_FILE" env WINEPREFIX="$PREFIX_PATH" "$WINE_CMD" regedit "$reg_file"
        rc=$?; echo "[exit $rc]" >> "$EAX_LOG_FILE"
    else
        log_cmd "regedit skipped: no AppID, Wine binary, or prefix to apply $reg_file to"
    fi
    return "$rc"
}

select_architecture() {
    # Usage: select_architecture [step_number]
    # Sets ARCH ("32" or "64") and ARCH_FOLDER ("Win32" or "Win64") based on
    # the game's executable(s) in GAME_DIR, either via auto-detection or a
    # manual prompt. Shared by the normal install flow and any standalone
    # flow that needs to know the game's architecture (e.g. VC++-only mode) —
    # each caller has its own step sequence, so the displayed step number is
    # a parameter rather than hardcoded.
    local step="${1:-3}"
    print_step "$step" "Architecture Selection"
    print_paragraph "This step determines whether the game executable is 32-bit or 64-bit." \
        "If the wrong version is selected, the game will crash without showing an error message."

    ARCH="MANUAL"
    if command -v file &> /dev/null; then
        if confirm "Attempt to auto-detect 32/64-bit architecture?"; then
            A32=0; A64=0
            while IFS= read -r -d '' exe; do
                # if/else, not "a && ((A64++)) || ((A32++))": ((A64++)) from 0 is
                # status 1, so that would count a first 64-bit exe as 32-bit too.
                if [[ $(file "$exe") == *"PE32+"* ]]; then A64=$((A64 + 1)); else A32=$((A32 + 1)); fi
            done < <(find "$GAME_DIR" -maxdepth 2 -type f -iname "*.exe" -print0)
            # A mix is common (an uninstaller or patcher of the other bitness
            # beside the game), so the majority decides; only a tie or no
            # exes at all leaves the player to choose.
            if [ "$A64" -gt "$A32" ]; then
                DETECTED="64"
            elif [ "$A32" -gt "$A64" ]; then
                DETECTED="32"
            else
                DETECTED="UNKNOWN"
            fi
            if [ "$A32" -gt 0 ] && [ "$A64" -gt 0 ]; then
                if [ "$DETECTED" != "UNKNOWN" ]; then
                    print_note "Most of the .exe files in the game folder are ${DETECTED}-bit ($(( DETECTED == 64 ? A64 : A32 )) of $((A32 + A64))), so the game is probably ${DETECTED}-bit."
                else
                    print_note "The game folder has $A32 32-bit and $A64 64-bit .exe files in equal number, so the script can't tell which is the game."
                fi
            elif [ "$DETECTED" == "UNKNOWN" ]; then
                print_note "There are no .exe files in the game folder, so the script can't tell whether the game is 32-bit or 64-bit."
            fi
            if [ "$DETECTED" != "UNKNOWN" ]; then
                print_detected "Detected Architecture" "${DETECTED}-bit"
                if confirm "Use this detected architecture?"; then ARCH="$DETECTED"; fi
            fi
        fi
    fi
    if [ "$ARCH" == "MANUAL" ]; then
        while true; do
            prompt "Architecture (32/64): "
            read_answer ARCH || exit 0
            if [[ "$ARCH" == "32" || "$ARCH" == "64" ]]; then break
            else print_result "That's not a valid option — please type 32 or 64." "$YELLOW"; fi
        done
    fi
    ARCH_FOLDER=$([ "$ARCH" == "64" ] && echo "Win64" || echo "Win32")
}
