# Works out the compatibility fields for a database built before them, from
# the ones it had: an unsupported store for a game with no EAX to restore,
# unknown for one marked "tested": false, verified otherwise; eax.built_in
# from eax.status; verified from each setting's tested.
GDB_UPGRADE_JQ='
    def verify: if .tested == true then .verified = true else . end;
    .games |= map(
        (.eax.status // "supported") as $st
        | (if $st == "not_implemented" or ($st == "removed_by_patch" and .eax.fix_in_place != true) then "unsupported"
           elif .tested == false then "unknown" else "verified" end) as $c
        | .eax.problem as $p
        | .stores |= map_values(.compatibility = $c | if $p then .problem = $p else . end)
        | (if $st == "built_in" then .eax.built_in = true else . end)
        | (if .install.alsoft_tested == true then .install.alsoft_verified = true else . end)
        | (if .game_config.audio_settings then .game_config.audio_settings |= map(verify) else . end)
        | (if .game_config.optional_settings then .game_config.optional_settings |= map(verify) else . end))'

# Usage: _gdb_use_derived_file <name> <jq filter>
# Runs GAME_DATABASE_FILE through the filter and points GAME_DATABASE_FILE at
# the result: next to the cache, which is writable and overwritten each run
# so it needs no cleanup, or a temp file when it isn't. Fails, leaving
# GAME_DATABASE_FILE alone, when neither works.
_gdb_use_derived_file() {
    local out="${GAME_DATABASE_CACHE}.$1"
    mkdir -p "$(dirname "$out")" 2>/dev/null
    if ! { jq "$2" "$GAME_DATABASE_FILE" > "$out" 2>/dev/null && [ -s "$out" ]; }; then
        out="$(mktemp 2>/dev/null)" || return 1
        TEMP_FILES_AT_EXIT+=("$out")
        { jq "$2" "$GAME_DATABASE_FILE" > "$out" 2>/dev/null && [ -s "$out" ]; } || return 1
    fi
    GAME_DATABASE_FILE="$out"
}

ensure_game_database() {
    # Usage: ensure_game_database
    # Fetches game-database.json fresh into a temp file, validates it's
    # well-formed JSON, then promotes it over the cached copy — never
    # overwrites a good cache with a truncated/bad response. Falls back to
    # the last-good cache if the fetch or validation fails, and to nothing
    # (GAME_DATABASE_FILE stays empty, return 1) if there's no usable cache
    # either. Memoized per run via GAME_DATABASE_FILE on success — but this
    # function is called several times per install (notes, no-op warning,
    # Audio API Detection), so a *failure* is memoized too via
    # GAME_DATABASE_ATTEMPTED, otherwise a genuinely offline run retries the
    # full fetch (10s timeout each) and reprints the same failure message
    # on every single call instead of once.
    #
    # EAX_RESTORE_GAME_DATABASE_FILE points this at a local file instead of
    # fetching — for testing schema/data edits to game-database.json
    # before they've been pushed to the branch GAME_DATABASE_URL fetches from.
    [ -n "$GAME_DATABASE_FILE" ] && return 0
    [ -n "$GAME_DATABASE_ATTEMPTED" ] && return 1
    GAME_DATABASE_ATTEMPTED=1
    command -v jq &> /dev/null || return 1

    if [ -n "${EAX_RESTORE_GAME_DATABASE_FILE:-}" ]; then
        if [ -s "$EAX_RESTORE_GAME_DATABASE_FILE" ] && jq empty "$EAX_RESTORE_GAME_DATABASE_FILE" 2>/dev/null; then
            GAME_DATABASE_FILE="$EAX_RESTORE_GAME_DATABASE_FILE"
            local n
            n="$(jq '.games | length' "$GAME_DATABASE_FILE" 2>/dev/null)"
            print_note "Using a local game database file with ${n:-0} game$([ "${n:-0}" == "1" ] || echo s):" "$EAX_RESTORE_GAME_DATABASE_FILE" >&2
        else
            print_error "EAX_RESTORE_GAME_DATABASE_FILE is set but the file is missing or not valid JSON." >&2
            return 1
        fi
    else
        # Small (~100 KB, ~13 KB compressed), so a status line before and
        # the result after rather than a progress bar — enough to explain a
        # slow network's pause. On stderr, like this function's other
        # messages, since some callers capture stdout.
        # Only fetched when it changed: GitHub sends an ETag with the file,
        # kept next to the cache, and answers a request carrying it with an
        # empty 304 when nothing changed. --compressed asks for gzip.
        local tmp hdr code etag="" cache_ok=0
        local -a if_changed=()
        # The cache's name before the database was renamed; nothing reads it.
        rm -f "$BASE_SHARE/known-eax-games.v3.json" 2>/dev/null
        print_task "Updating the game database" >&2
        [ -s "$GAME_DATABASE_CACHE" ] && jq empty "$GAME_DATABASE_CACHE" 2>/dev/null && cache_ok=1
        [ "$cache_ok" -eq 1 ] && etag="$(cat "$GAME_DATABASE_CACHE.etag" 2>/dev/null)"
        [ -n "$etag" ] && if_changed=(-H "If-None-Match: $etag")
        tmp=$(mktemp 2>/dev/null); hdr=$(mktemp 2>/dev/null)
        code=""
        if [ -n "$tmp" ] && [ -n "$hdr" ]; then
            code=$(curl -fsSL --compressed --max-time 10 "${if_changed[@]}" -D "$hdr" -o "$tmp" \
                -w '%{http_code}' "$GAME_DATABASE_URL" 2>/dev/null)
        fi
        # The file is plain text from the network and its strings get printed,
        # so control characters (terminal escape sequences) are stripped from
        # every string before it's kept; tabs and line breaks stay. The same
        # goes for the written-out forms (\033, \x1b, \e[) that the echo -e
        # behind print_wrapped would turn into a real escape.
        if [ "$code" == "200" ] \
            && jq 'walk(if type == "string" then gsub("[\u0000-\u0008\u000b-\u001f\u007f]"; "") | gsub("\\\\(033|x1[bB]|u001[bB]|[eE][\\[\\]])"; "") else . end)' "$tmp" > "$tmp.clean" 2>/dev/null \
            && [ -s "$tmp.clean" ] && mv "$tmp.clean" "$tmp"; then
            mkdir -p "$BASE_SHARE" 2>/dev/null
            mv "$tmp" "$GAME_DATABASE_CACHE"
            etag="$(grep -i '^etag:' "$hdr" | tail -n 1 | sed 's/^[^:]*:[[:space:]]*//' | tr -d '\r')"
            if [ -n "$etag" ]; then printf '%s\n' "$etag" > "$GAME_DATABASE_CACHE.etag"
            else rm -f "$GAME_DATABASE_CACHE.etag"; fi
            rm -f "$hdr"
            GAME_DATABASE_FILE="$GAME_DATABASE_CACHE"
            print_status "Updated: $(jq '.games | length' "$GAME_DATABASE_FILE" 2>/dev/null) games" "$GREEN" >&2
        elif [ "$code" == "304" ] && [ "$cache_ok" -eq 1 ]; then
            # Unchanged: the cache's date now says when it was last checked.
            rm -f "$tmp" "$hdr"
            touch "$GAME_DATABASE_CACHE" 2>/dev/null
            GAME_DATABASE_FILE="$GAME_DATABASE_CACHE"
            print_status "Up to date: $(jq '.games | length' "$GAME_DATABASE_FILE" 2>/dev/null) games" "$GREEN" >&2
        else
            rm -f "$tmp" "$tmp.clean" "$hdr" 2>/dev/null
            if [ "$cache_ok" -eq 1 ]; then
                GAME_DATABASE_FILE="$GAME_DATABASE_CACHE"
                print_status "Couldn't reach GitHub, so the copy from $(date -r "$GAME_DATABASE_CACHE" +%F) is used." "$YELLOW" >&2
            else
                # The first call is the pre-flight check's, so this shows
                # under its STATUS header before the main menu, which then
                # leaves out what needs the database. Later callers still
                # say what's missing in their own step.
                print_status "Couldn't reach GitHub and there's no saved copy, so scanning and optional settings are hidden." "$YELLOW" >&2
                return 1
            fi
        fi
    fi

    # A database built before the compatibility field (an offline cache, or
    # one served from a branch that hasn't caught up) gets it worked out from
    # the fields it had, so everything below reads one shape.
    if ! jq -e 'any(.games[].stores[]; has("compatibility"))' "$GAME_DATABASE_FILE" >/dev/null 2>&1 \
        && jq -e '.games | length > 0' "$GAME_DATABASE_FILE" >/dev/null 2>&1; then
        _gdb_use_derived_file upgraded "$GDB_UPGRADE_JQ"
    fi

    # Store entries nobody has rated (compatibility unknown) are left out
    # unless EAX_RESTORE_UNKNOWN_GAMES is set: their config edits and engine
    # choice could be wrong for a player's copy. A game only its GOG copy was
    # checked for keeps that one.
    if is_truthy "${EAX_RESTORE_UNKNOWN_GAMES:-}"; then
        print_note "Game profiles nobody has checked yet are included, so their settings may be wrong." >&2
    elif jq -e 'any(.games[]; if (.stores // {}) == {} and .non_store == null then (.compatibility // "unknown") == "unknown"
            else any(.stores[]; .compatibility == "unknown") or .non_store.compatibility == "unknown" end)' "$GAME_DATABASE_FILE" >/dev/null 2>&1; then
        if ! _gdb_use_derived_file visible \
            '.games |= map(if (.stores // {}) == {} and .non_store == null then select((.compatibility // "unknown") != "unknown")
                else .stores |= with_entries(select(.value.compatibility != "unknown"))
                    | (if .non_store.compatibility == "unknown" then del(.non_store) else . end)
                    | select(.stores != {} or .non_store != null) end)'; then
            print_warning "Couldn't hide the game profiles nobody has checked yet, so they may show up with their settings unchecked." >&2
        fi
    fi

    # The database schema evolves alongside this script. If the loaded copy
    # predates the schema this version expects (served from a branch that
    # hasn't merged a schema change yet, or a stale offline cache), several
    # checks below silently fall back to a default instead of erroring —
    # jq's `//` can't tell "key legitimately absent" from "key doesn't
    # exist in this schema yet" apart. Warn once so that's visible instead
    # of a checkbox that quietly never fires.
    if ! jq -e --argjson want "$GAME_DATABASE_SCHEMA_VERSION" \
        '(.schema_version // 1) >= $want' "$GAME_DATABASE_FILE" >/dev/null 2>&1; then
        { echo ""; print_warning_arrow "$GAME_DATABASE_FILE predates the schema this script version expects" \
            "— it looks like an older database. Audio API Detection, the game details and" \
            "the Game Settings step won't work correctly until it updates."; } >&2
    fi

    return 0
}

# Usage: manifest_is_live <game dir>
# True when the folder holds this script's install: a non-empty manifest that
# isn't the "uninstalled" marker.
manifest_is_live() {
    local m="$1/.eax-restore-manifest.txt"
    [ -s "$m" ] && ! manifest_is_uninstalled "$m"
}

# Usage: steam_library_dirs
# Every Steam library's steamapps folder, one per line: each Steam root's own
# plus the "path" entries in its libraryfolders.vdf, without repeats.
steam_library_dirs() {
    local root vdf extra key
    local -A seen=()
    # Keyed by the real folder: a Steam root that is a symlink would otherwise
    # list its own library a second time through libraryfolders.vdf.
    while IFS=$'\t' read -r _ root; do
        key="$(readlink -f "$root/steamapps" 2>/dev/null)"
        if [ -d "$root/steamapps" ] && [ -z "${seen["$key"]:-}" ]; then
            printf '%s\n' "$root/steamapps"; seen["$key"]=1
        fi
        vdf="$root/steamapps/libraryfolders.vdf"
        [ -f "$vdf" ] || continue
        while IFS= read -r extra; do
            [ -n "$extra" ] || continue
            extra="${extra//\\\\/\\}"   # the VDF writes a backslash as \\
            key="$(readlink -f "$extra/steamapps" 2>/dev/null)"
            if [ -d "$extra/steamapps" ] && [ -z "${seen["$key"]:-}" ]; then
                printf '%s\n' "$extra/steamapps"; seen["$key"]=1
            fi
        done < <(sed -n 's/^[[:space:]]*"path"[[:space:]]*"\(.*\)"[[:space:]]*$/\1/p' "$vdf" 2>/dev/null)
    done < <(steam_roots)
}

# Usage: find_installed_game_dirs
# Every game folder holding this script's live install, found on disk: under
# each Steam library's steamapps/common, under every Heroic and Irori game
# folder — each one's default install folder plus the GOG, Epic and sideloaded
# installs it records (native and Flatpak) — and near each exe Lutris, Bottles
# and Faugus run. One folder per line.
find_installed_game_dirs() {
    local lib conf m runner rec
    {
        while IFS= read -r lib; do
            find "$lib/common" -mindepth 2 -maxdepth 5 -name .eax-restore-manifest.txt 2>/dev/null
        done < <(steam_library_dirs)
        while IFS=$'\t' read -r _ conf; do
            {
                jq -r '.defaultSettings.defaultInstallPath // empty' "$conf/config.json" 2>/dev/null
                jq -r '.installed[]?.install_path // empty' "$conf/gog_store/installed.json" 2>/dev/null
                jq -r '.[]?.install_path // empty' "$conf/legendaryConfig/legendary/installed.json" 2>/dev/null
                jq -r '.games[]?.folder_name // empty' "$conf/sideload_apps/library.json" 2>/dev/null
            } | sort -u | while IFS= read -r lib; do
                [ -d "$lib" ] && find "$lib" -maxdepth 5 -name .eax-restore-manifest.txt 2>/dev/null
            done
        done < <(heroic_roots)
        {
            while IFS=$'\t' read -r _ conf; do
                jq -r '.defaultInstallPath // empty' "$conf/settings.json" 2>/dev/null
            done < <(irori_roots)
            while IFS=$'\t' read -r runner rec; do
                irori_records "$runner" "$rec" | cut -d$'\x1f' -f1
            done < <(irori_record_files)
        } | sort -u | while IFS= read -r lib; do
            lib="${lib/#\~/$HOME}"
            [ -d "$lib" ] && find "$lib" -maxdepth 5 -name .eax-restore-manifest.txt 2>/dev/null
        done
        while IFS=$'\x1f' read -r _ _ lib _ _; do
            find "$(dirname "$lib")" -maxdepth 3 -name .eax-restore-manifest.txt 2>/dev/null
        done < <(wine_launcher_records)
    } | while IFS= read -r m; do
        m="$(dirname "$m")"
        manifest_is_live "$m" && printf '%s\n' "$m"
    done | sort -u
}

# Usage: games_sharing_prefix <prefix> <game folder to leave out>
# The other games this script is installed in whose manifests put files in the
# same Wine prefix (Heroic and Irori can share one between games), one folder per
# line.
# A game listing nothing but the prefix's drive_c/windows doesn't count: that
# is what's left of one uninstalled while sharing, and counting it would keep
# the prefix's files for good. Not judged by its own folder, which the list of
# installed games may spell differently (a symlinked library).
games_sharing_prefix() {
    local d
    while IFS= read -r d; do
        [ "$d" == "$2" ] && continue
        grep -qF -- "$1/" "$d/.eax-restore-manifest.txt" 2>/dev/null || continue
        WIN="$1/drive_c/windows/" awk '/^\// && index($0, ENVIRON["WIN"]) != 1 { own = 1; exit } END { exit !own }' \
            "$d/.eax-restore-manifest.txt" && printf '%s\n' "$d"
    done < <(find_installed_game_dirs)
}

# Usage: migrate_recent_games
# Moves the old recent-games history ($BASE_SHARE/recent_games.txt) into
# INSTALLED_GAMES_FILE once: entries already in the new file stay first (they
# were used since), then the old file's in their order; the old file is then
# deleted. Run by both note_game_used and installed_game_dirs, so whichever
# comes first in a run does it.
migrate_recent_games() {
    local old="$BASE_SHARE/recent_games.txt" tmp
    [ -f "$old" ] || return 0
    mkdir -p "$(dirname "$INSTALLED_GAMES_FILE")" 2>/dev/null || return 0
    tmp=$(mktemp 2>/dev/null) || return 0
    {
        [ -f "$INSTALLED_GAMES_FILE" ] && cat "$INSTALLED_GAMES_FILE"
        if [ -s "$INSTALLED_GAMES_FILE" ]; then grep -Fxv -f "$INSTALLED_GAMES_FILE" -- "$old"; else cat "$old"; fi
    } > "$tmp" 2>/dev/null
    if mv "$tmp" "$INSTALLED_GAMES_FILE" 2>/dev/null; then rm -f "$old"; else rm -f "$tmp"; fi
}

# Usage: note_game_used <game dir>
# Moves a game folder to the top of INSTALLED_GAMES_FILE (most recently used
# first, no repeats, no limit), which only orders the installed-games list;
# what's installed comes from the manifests (installed_game_dirs).
# Best-effort: never blocks anything if it can't write.
note_game_used() {
    local path="$1" tmp
    [ -n "$path" ] || return 0
    migrate_recent_games
    mkdir -p "$(dirname "$INSTALLED_GAMES_FILE")" 2>/dev/null || return 0
    tmp=$(mktemp 2>/dev/null) || return 0
    { printf '%s\n' "$path"; [ -f "$INSTALLED_GAMES_FILE" ] && grep -Fxv -- "$path" "$INSTALLED_GAMES_FILE"; } > "$tmp" 2>/dev/null
    mv "$tmp" "$INSTALLED_GAMES_FILE" 2>/dev/null || rm -f "$tmp"
}

# Usage: installed_game_dirs
# The games this script is installed in, one folder per line: the ones in
# INSTALLED_GAMES_FILE first, in its most-recently-used order, then any
# found on disk (find_installed_game_dirs) it doesn't list yet, by name.
# Folders whose install is gone drop out, and the file is rewritten to match.
# The old recent-games history is folded in first (migrate_recent_games).
installed_game_dirs() {
    local p tmp
    local -a ordered=() found=()
    local -A seen=()
    migrate_recent_games
    if [ -f "$INSTALLED_GAMES_FILE" ]; then
        while IFS= read -r p; do
            if [ -n "$p" ] && [ -z "${seen[$p]:-}" ] && manifest_is_live "$p"; then
                ordered+=("$p"); seen[$p]=1
            fi
        done < "$INSTALLED_GAMES_FILE"
    fi
    while IFS= read -r p; do
        [ -n "$p" ] && [ -z "${seen[$p]:-}" ] || continue
        identify_game_dir "$p"
        found+=("${GAME_ID_NAME:-$(basename "$p")}"$'\t'"$p"); seen[$p]=1
    done < <(find_installed_game_dirs)
    if [ ${#found[@]} -gt 0 ]; then
        while IFS=$'\t' read -r _ p; do ordered+=("$p"); done < <(printf '%s\n' "${found[@]}" | sort -f -t$'\t' -k1,1)
    fi
    if mkdir -p "$(dirname "$INSTALLED_GAMES_FILE")" 2>/dev/null && tmp=$(mktemp 2>/dev/null); then
        [ ${#ordered[@]} -gt 0 ] && printf '%s\n' "${ordered[@]}" > "$tmp"
        mv "$tmp" "$INSTALLED_GAMES_FILE" 2>/dev/null || rm -f "$tmp"
    fi
    [ ${#ordered[@]} -gt 0 ] && printf '%s\n' "${ordered[@]}"
    return 0
}

# Usage: scan_with_spinner "label" command [args...]
# Runs a disk scan that prints its results to stdout (installed_game_dirs,
# games_sharing_prefix) behind run_with_spinner, which sends the command's
# output to a file, and leaves what it printed in SCAN_RESULT. Not run inside
# $(...), where the spinner's drawing would be swallowed with the results.
SCAN_RESULT=""
scan_with_spinner() {
    local label="$1" tmp
    shift
    SCAN_RESULT=""
    if ! tmp=$(mktemp 2>/dev/null); then SCAN_RESULT="$("$@")"; return 0; fi
    run_with_spinner "$label" "$tmp" "$@"
    SCAN_RESULT="$(cat "$tmp")"
    rm -f "$tmp"
}

prompt_installed_game() {
    # Usage: prompt_installed_game
    # Uninstall's and Tools' game list: the games this script is installed in
    # (installed_game_dirs), most recently used first, plus the options to
    # browse for or type another folder (not in Optional settings and Speaker
    # configuration, which only work on a game with a manifest).
    # Sets GAME_DIR and returns 0 if the user picked an entry;
    # returns 1 with RESTART_REQUESTED set for [R]eturn;
    # returns 1 with LOCATE_METHOD set (gui or manual) for [B]rowse or
    # [M]anually, so get_game_directory goes straight there; returns 1 with
    # neither when nothing is installed, and step 1's menu is shown.
    GAME_DIR=""
    local -a paths=()
    local p
    print_task "Looking for games installed with this script"
    scan_with_spinner "Checking your game folders" installed_game_dirs
    while IFS= read -r p; do [ -n "$p" ] && paths+=("$p"); done <<< "$SCAN_RESULT"
    [ ${#paths[@]} -eq 0 ] && return 1

    # One line per game, its name and launcher like the library scan's list
    # (the store, GOG, when no launcher records the folder); a folder is added only under entries that would otherwise read
    # the same, and shown on its own for a folder that can't be placed.
    local i via
    local -a labels=() details=()
    local -A seen=()
    for i in "${!paths[@]}"; do
        if identify_game_dir "${paths[$i]}" && [ -n "$GAME_ID_NAME" ]; then
            labels[i]="$GAME_ID_NAME"
            details[i]="(Steam)"
            if [ "$GAME_ID_STORE" == "gog" ]; then
                # In a subshell, since launchers_for_dir reads GAME_DIR.
                via="$(GAME_DIR="${paths[$i]}"; launchers_for_dir 2>/dev/null | paste -sd, -)"
                details[i]="(${via:-GOG})"; details[i]="${details[i]//,/, }"
            fi
        else
            labels[i]="${paths[$i]}"; details[i]=""
        fi
        seen["${labels[i]}${details[i]}"]=$(( ${seen["${labels[i]}${details[i]}"]:-0} + 1 ))
    done
    for i in "${!paths[@]}"; do
        if [ -n "${details[i]}" ] && [ "${seen["${labels[i]}${details[i]}"]}" -gt 1 ]; then
            details[i]+=" ${paths[$i]}"
        fi
    done
    # Another game: the same ways step 1's own menu offers, chosen here so
    # get_game_directory goes straight to it (LOCATE_METHOD). A long list goes
    # in pages (paged_select), so it never scrolls its top off the screen.
    local -a extra=()
    # Optional settings and Speaker configuration need a manifest, which every
    # game in the list has, so a folder typed or browsed to only dead-ends there.
    if [ -z "${SETTINGS_TOOL_MODE:-}" ]; then
        gui_picker_available && extra+=("b|[B]rowse for the game folder")
        extra+=("m|[M]anually type the game path")
    fi
    # The way back to the main menu, as step 1's own menu offers it (see
    # MAIN_MENU_SHOWN); get_game_directory unwinds on RESTART_REQUESTED.
    [ -n "$MAIN_MENU_SHOWN" ] && extra+=("|" "r|[R]eturn to the $(return_menu_label)")

    PAGED_LABELS=("${labels[@]}"); PAGED_DETAILS=("${details[@]}")
    paged_select "Games with something installed via this script" "${extra[@]}" || return 1
    case "$PAGED_CHOICE" in
        b) LOCATE_METHOD="gui" ;;
        m) LOCATE_METHOD="manual" ;;
        r) RESTART_REQUESTED=1 ;;
        *) GAME_DIR="${paths[$((PAGED_CHOICE - 1))]}"; return 0 ;;
    esac
    return 1
}

# --- Looking up one game's entry ---------------------------------------------
# A game is found by one store ID. gdb_jq prepends these jq definitions to
# every lookup, so no call site repeats the selector: entry is the first
# match (and nothing when there is none), entry0 the first match or null,
# matches all of them. $id and $store are the --arg values. The definitions
# live inside the function, not in a variable.

# Usage: gdb_jq <id> <steam|gog> <jq filter using entry / entry0 / matches>
# Raw jq output for the filter, with errors silenced.
gdb_jq() {
    # A copy from no store goes by store "non_store" and the game's own
    # database id. The build keeps its block outside stores (released scripts
    # read stores == {} as a game with no store), so fold it back in here and
    # .stores[$store] works for it like for the others.
    local defs='def fold: if .non_store then .stores = ((.stores // {}) + {non_store: .non_store}) else . end;
        def matches: [.games[] | select(if $store == "non_store" then .id == $id and .non_store != null
            else (.stores[$store].id // "") | tostring == $id end) | fold];
        def entry: first(matches[]);
        def entry0: matches[0];'
    jq -r --arg id "$1" --arg store "$2" "$defs $3" "$GAME_DATABASE_FILE" 2>/dev/null
}

# Usage: gdb_field <id> <steam|gog> <jq path on the entry, e.g. .eax.status>
# The first line of one field of the game's entry, or nothing.
gdb_field() { gdb_jq "$1" "$2" "entry | $3" | head -n 1; }

# Usage: gdb_fields <id> <steam|gog> <jq expression>...
# Several fields in one jq run, as one line with the values separated by
# \x1f (read them with IFS=$'\x1f' read -r). Each expression must give
# exactly one value (end it in // ""). A line break inside a value comes out
# as \x1e, so the record stays one line; print_wrapped and wrap_text turn it
# back.
gdb_fields() {
    local id="$1" store="$2" list="" e; shift 2
    for e in "$@"; do list+="${list:+, }($e)"; done
    gdb_jq "$id" "$store" "entry | [$list] | map(tostring | gsub(\"\\n\"; \"\\u001e\")) | join(\"\\u001f\")"
}

game_eax_gate() {
    # Usage: game_eax_gate <id> <steam|gog>
    # What the install has to settle about EAX for this store's copy first:
    # "unsupported" (the script can't restore it, so it stops), "rollback"
    # (EAX is only on the build the store's beta branch or listed GOG builds
    # lead to), "built_in" (EAX already works, so it asks first), or nothing.
    gdb_field "$1" "$2" '
        if (.stores[$store].compatibility // .compatibility) == "unsupported" then "unsupported"
        elif (.stores[$store].beta_branch // "") != "" or ((.stores[$store].rollback_builds // []) | length) > 0 then "rollback"
        elif .eax.built_in == true then "built_in"
        else "" end'
}

confirm_built_in_install() {
    # Usage: confirm_built_in_install <game_name>
    # For an eax.built_in game (EAX already works without this
    # script, e.g. an edition that ships its own OpenAL32.dll with EAX).
    # Installing still swaps in a newer OpenAL32.dll and adds alsoft.ini, so
    # it's offered, but defaults to No. Asked once per game: a Yes sets
    # BUILT_IN_CONFIRMED so confirm_continue_if_eax_impossible doesn't ask
    # again after the prefix step. Right after show_game_details_block, its
    # Status block has already said all this, so only the question is asked.
    if [ -z "$SCANNED_NOTES_SHOWN" ]; then
        print_note "${1:-This game} already has working EAX reverb" \
            "through its own OpenAL Soft. Installing is optional: it swaps in a newer" \
            "OpenAL Soft and adds speaker and headphone settings."
    fi
    confirm "Install anyway?" N || return 1
    BUILT_IN_CONFIRMED=1
}

block_if_eax_not_implemented() {
    # Usage: block_if_eax_not_implemented <id> <steam|gog> <game_name>
    # Early twin of confirm_continue_if_eax_impossible's hard block for an
    # unsupported copy — called right after the scan pick so a known dead end
    # is caught before wasting the user's time on AppID/prefix detection. On
    # a match it hands off to prompt_restart_or_quit, which either exits or
    # sets RESTART_REQUESTED for scan_game_libraries to unwind on.
    [ "$SCRIPT_ACTION" == "i" ] || return
    [ -z "$1" ] && return
    ensure_game_database || return

    local store="steam"
    [[ "$2" == gog || "$2" == non_store ]] && store="$2"
    [ "$(game_eax_gate "$1" "$store")" == "unsupported" ] || return
    _eax_block "$1" "$store"
}

# Usage: print_eax_block_error <id> <steam|gog> [name]
# The hard block's error: the game and the outcome. When the GAME PROFILE
# was just shown its Status already said why; otherwise the entry's problem
# text follows. The name is for a game the database couldn't be read for.
print_eax_block_error() {
    local name problem=""
    name=$(gdb_field "$1" "$2" .name)
    print_error "There's nothing for this script to restore in ${name:-${3:-this game}}."
    [ -n "$SCANNED_NOTES_SHOWN" ] && return
    problem=$(gdb_jq "$1" "$2" 'entry0 | .stores[$store].problem // .eax.problem // empty')
    [ -n "$problem" ] && print_wrapped "$problem"
    return 0
}

detect_gog_build_id() {
    # Usage: detect_gog_build_id <install_root> <gog_id>
    # Echoes the GOG build installed: the buildId in the install's
    # goggame-<id>.info, which GOG Galaxy and Heroic rewrite on a rollback.
    # Nothing when there's no file or no build in it (some offline installers).
    local info="$1/goggame-$2.info"
    [ -f "$info" ] || return
    # Only a string counts, as the engine reads it.
    jq -r '.buildId | strings' "$info" 2>/dev/null
}

detect_steam_beta_branch() {
    # Usage: detect_steam_beta_branch <acf_file>
    # Echoes the appmanifest's opted-in/mounted Steam beta branch ("BetaKey"),
    # or nothing if there isn't one. Both "MountedConfig" (the branch actually
    # installed — only present once Steam finishes updating to it) and
    # "UserConfig" (the branch selected, which may not be downloaded yet)
    # carry a same-named "BetaKey" key, so a plain grep across the whole file
    # can't tell them apart — awk scopes the match to whichever block it's
    # inside. MountedConfig wins when both are present since it reflects the
    # actually-installed content, which is what the game will actually run.
    local acf="$1"
    [ -f "$acf" ] || return
    local key
    key=$(awk '/"MountedConfig"/{f=1} f&&/"BetaKey"/{print;exit}' "$acf" 2>/dev/null \
        | sed -n 's/^[[:space:]]*"BetaKey"[[:space:]]*"\(.*\)"[[:space:]]*$/\1/p')
    if [ -z "$key" ]; then
        key=$(awk '/"UserConfig"/{f=1} f&&/"BetaKey"/{print;exit}' "$acf" 2>/dev/null \
            | sed -n 's/^[[:space:]]*"BetaKey"[[:space:]]*"\(.*\)"[[:space:]]*$/\1/p')
    fi
    echo "$key"
}

# The steps of scan_game_libraries below. They share its lists (names, meta_names,
# paths, stores and ids, one entry per game found) through bash's dynamic scope,
# so they only run from it.

# Fills steam_names and gog_names: store ID -> the database's display name for
# every game that has an entry in that store.
_scan_load_db_names() {
local db_id db_name
while IFS=$'\x1f' read -r db_id db_name; do
    [[ -v steam_names[$db_id] ]] || steam_names[$db_id]="$db_name"
done < <(jq -r '.games[] | select(.stores.steam.id != null) | [(.stores.steam.id | tostring), (.name // "" | split("\n")[0])] | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
while IFS=$'\x1f' read -r db_id db_name; do
    [[ -v gog_names[$db_id] ]] || gog_names[$db_id]="$db_name"
done < <(jq -r '.games[] | select(.stores.gog.id != null) | [(.stores.gog.id | tostring), (.name // "" | split("\n")[0])] | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
while IFS=$'\x1f' read -r db_id db_name; do
    local_names[$db_id]="$db_name"
done < <(jq -r '.games[] | select(.non_store != null) | [.id, (.name // "" | split("\n")[0])] | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
}

# The database's name for a scanned copy.
_scan_db_name() {
    case "$1" in
        gog) printf '%s' "${gog_names[$2]:-}" ;;
        non_store) printf '%s' "${local_names[$2]:-}" ;;
        *) printf '%s' "${steam_names[$2]:-}" ;;
    esac
}

# Lowercased exe name -> "store\x1fid", the GOG one when the game has both:
# what a record whose own ID isn't a store ID is matched by — a sideloaded
# Irori game, whose app_name is one Irori made up, and the Lutris/Bottles/
# Faugus entries. Database games do share exe names (a common engine's
# launcher, say); the first one it lists wins.
_scan_load_exe_ids() {
    local e st i
    while IFS=$'\x1f' read -r e st i; do
        [[ -v exe_ids[$e] ]] || exe_ids[$e]="$st"$'\x1f'"$i"
    done < <(jq -r '.games[] | select((.exe // "") != "")
        | (if .stores.gog.id != null then ["gog", .stores.gog.id] elif .stores.steam.id != null then ["steam", .stores.steam.id] else empty end) as $s
        | [(.exe | ascii_downcase), $s[0], ($s[1] | tostring)] | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
}

# Normalized game name -> "exe\x1fstore\x1fid", the GOG one when the game has
# both: what an Irori record whose own exe the database doesn't list is matched
# by its title, checked against that game's exe actually being in the install
# folder. First game it lists wins, as exe_ids does.
_scan_load_titles() {
    local nm exe st i norm
    while IFS=$'\x1f' read -r nm exe st i; do
        norm="$(normalize_game_name "$nm")"
        [[ -v titles[$norm] ]] || titles[$norm]="$exe"$'\x1f'"$st"$'\x1f'"$i"
    done < <(jq -r '.games[] | select((.exe // "") != "")
        | (if .stores.gog.id != null then ["gog", .stores.gog.id] elif .stores.steam.id != null then ["steam", .stores.steam.id] else empty end) as $s
        | [(.name // "" | split("\n")[0]), (.exe | ascii_downcase), $s[0], ($s[1] | tostring)] | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
}

# What a launcher game with no store ID of its own is matched against:
# marker_games, one line for each game with marker_files ("store\x1fid\x1fname"
# then a \x1f per file), and exe_games, lowercased exe -> the games without
# markers ("store\x1fid\x1fname" lines). A game with only a non-store copy is never matched
# by its exe alone.
_scan_load_matches() {
    local exe line gid sid
    # The Steam ID of a game that also has a non-store block: a copy inside a
    # Steam library is Steam's, whichever launcher runs it.
    while IFS=$'\x1f' read -r gid sid; do
        steam_alt[$gid]="$sid"
    done < <(jq -r '.games[] | select(.non_store != null and .stores.steam.id != null)
        | [.id, (.stores.steam.id | tostring)] | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
    while IFS= read -r line; do
        marker_games+=("$line")
    done < <(jq -r "$_SCAN_KEY_JQ"'.games[] | select((.marker_files // []) != [])
        | key + .marker_files | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
    while IFS=$'\x1f' read -r exe line; do
        exe_games[$exe]+="${line//$'\x1e'/$'\x1f'}"$'\n'
    done < <(jq -r "$_SCAN_KEY_JQ"'.games[] | select((.marker_files // []) == [] and (.exe // "") != "" and (.stores // {}) != {})
        | [(.exe | ascii_downcase), (key | join("\u001e"))] | join("\u001f")' "$GAME_DATABASE_FILE" 2>/dev/null)
}

# [store, id, name] of a game found with no store ID of its own (so by its marker
# files or exe): the non-store copy when the game has that block, else GOG's,
# else Steam's.
_SCAN_KEY_JQ='def key: (if .non_store != null then ["non_store", .id]
    elif .stores.gog.id != null then ["gog", (.stores.gog.id | tostring)]
    else ["steam", (.stores.steam.id | tostring)] end) + [(.name // "" | split("\n")[0])];'

# Usage: _file_in_folder <dir> <relative path>
# True when the file is there, whatever the case of each part of the path.
_file_in_folder() {
    local at="$1" rest="$2" part
    while [ -n "$rest" ]; do
        part="${rest%%/*}"
        [ "$part" == "$rest" ] && rest="" || rest="${rest#*/}"
        [ "$part" == ".." ] && return 1
        at="$(find -H "$at" -mindepth 1 -maxdepth 1 -iname "$(find_glob_escape "$part")" -print -quit 2>/dev/null)"
        [ -n "$at" ] || return 1
    done
    [ -f "$at" ]
}

# Usage: _scan_match_game <exe folder> <exe file name> <launcher title>
# Fills matched with "store\x1fid" for each database game this copy can be:
# by marker files first, else by exe name, with the title settling a tie. A tie
# the title can't settle lists every candidate, so the player picks.
_scan_match_game() {
    local dir="$1" exe="${2,,}" title="$3" line file most=0 ok
    local -a fields found=() titled=()
    matched=()
    for line in "${marker_games[@]}"; do
        IFS=$'\x1f' read -r -a fields <<< "$line"
        ok=1
        for file in "${fields[@]:3}"; do
            _file_in_folder "$dir" "$file" || { ok=""; break; }
        done
        [ -n "$ok" ] || continue
        # The longest list is the most specific, as for an expansion.
        (( ${#fields[@]} - 3 > most )) && { most=$(( ${#fields[@]} - 3 )); found=(); }
        (( ${#fields[@]} - 3 == most )) && found+=("${fields[0]}"$'\x1f'"${fields[1]}"$'\x1f'"${fields[2]}")
    done
    if [ ${#found[@]} -eq 0 ] && [ -n "$exe" ] && [ -n "${exe_games[$exe]:-}" ]; then
        mapfile -t found < <(printf '%s' "${exe_games[$exe]}")
    fi
    if [ ${#found[@]} -gt 1 ] && [ -n "$title" ]; then
        local want
        want="$(normalize_game_name "$title")"
        for line in "${found[@]}"; do
            [ "$(normalize_game_name "${line##*$'\x1f'}")" == "$want" ] && titled+=("$line")
        done
        [ ${#titled[@]} -gt 0 ] && found=("${titled[@]}")
    fi
    local store id
    for line in "${found[@]}"; do
        line="${line%$'\x1f'*}"
        IFS=$'\x1f' read -r store id <<< "$line"
        # Inside a Steam library the copy is Steam's, even for a game with a non-store block.
        if [ "$store" == non_store ] && [ -n "${steam_alt[$id]:-}" ] && [[ "$dir" == */steamapps/common/* ]]; then
            line="steam"$'\x1f'"${steam_alt[$id]}"
        fi
        matched+=("$line")
    done
}

# Steam games in the database that are installed in a Steam library.
_scan_steam_games() {
if [ ${#steam_names[@]} -gt 0 ]; then
    local libs=() lib
    while IFS= read -r lib; do libs+=("$lib"); done < <(steam_library_dirs)
    print_status "Checking ${#libs[@]} Steam library folder(s)..." ""

    local acf appid installdir flags name meta_name
    for lib in "${libs[@]}"; do
        for acf in "$lib"/appmanifest_*.acf; do
            [ -f "$acf" ] || continue
            appid="${acf##*appmanifest_}"; appid="${appid%.acf}"
            [[ -v steam_names[$appid] ]] || continue
            installdir=$(acf_value "$acf" installdir)
            [ -n "$installdir" ] && [ -d "$lib/common/$installdir" ] || continue
            # StateFlags bit 4 is "fully installed"; without it the game is
            # still downloading or was never finished. An update in progress
            # keeps the bit, so those games stay listed.
            flags=$(acf_value "$acf" StateFlags)
            [[ "$flags" =~ ^[0-9]+$ ]] && (( (flags & 4) == 0 )) && continue
            name="${steam_names[$appid]}"
            [ -z "$name" ] && name="AppID $appid"
            meta_name=$(acf_value "$acf" name)
            [ -z "$meta_name" ] && meta_name="AppID $appid"
            names+=("$name")
            meta_names+=("$meta_name")
            paths+=("$lib/common/$installdir")
            stores+=("steam")
            ids+=("$appid")
            vias+=("Steam")
        done
    done
fi
}

# Heroic (GOG) games in the database that are installed.
_scan_heroic_games() {
    local installed_jsons
    installed_jsons=$(heroic_installed_jsons)
    [ -n "$installed_jsons" ] || return 0
    print_status "Checking Heroic installed.json files..." ""
    local json_file install_path app_name name meta_name
    while IFS= read -r json_file; do
        [ -z "$json_file" ] && continue
        while IFS=$'\t' read -r install_path app_name; do
            [ -z "$install_path" ] || [ -z "$app_name" ] && continue
            [ -d "$install_path" ] || continue
            [[ -v gog_names[$app_name] ]] || continue
            name="${gog_names[$app_name]}"
            [ -z "$name" ] && name="GOG ID $app_name"
            meta_name="$(basename "$install_path")"
            [ -z "$meta_name" ] && meta_name="GOG ID $app_name"
            names+=("$name")
            meta_names+=("$meta_name")
            paths+=("$install_path")
            stores+=("gog")
            ids+=("$app_name")
            vias+=("Heroic")
        done < <(heroic_installed_records "$json_file")
    done <<< "$installed_jsons"
}

# Database games Irori has installed. Its GOG library matches by GOG ID; a
# sideloaded game's record has nothing else to go by — its app_name is one Irori
# made up, and the database has no profiles for a store that isn't Steam or GOG
# — so those go by the install's own goggame-<id>.info when it has one, else by
# the exe the record launches. Irori's records list a game's DLC under the base
# game's install_path too, so a folder is only added once and the base game's
# record wins; a folder Heroic's records already added stays as it is, the same
# game in both launchers being one entry.
_scan_irori_games() {
    local record_files
    record_files=$(irori_record_files)
    [ -n "$record_files" ] || return 0
    print_status "Checking the games in Irori's library..." ""
    local rec_runner record_file recs=() line round install_path app_name rec_title rec_exe
    local store id name meta_name lower p dup pick
    local -a picks matched
    while IFS=$'\t' read -r rec_runner record_file; do
        [ -z "$record_file" ] && continue
        recs=()
        while IFS= read -r line; do recs+=("$line"); done < <(irori_records "$rec_runner" "$record_file")
        # Base-game records first, so a DLC sharing its folder can't be added
        # ahead of the game it belongs to; DLC-only folders come after.
        for round in 0 1; do
            for line in "${recs[@]}"; do
                IFS=$'\x1f' read -r install_path app_name rec_title _prefix _store_prefix is_dlc rec_exe <<< "$line"
                [ -z "$install_path" ] || [ -z "$app_name" ] && continue
                [ "$round" -eq 0 ] && [ "$is_dlc" == "true" ] && continue
                [ "$round" -eq 1 ] && [ "$is_dlc" != "true" ] && continue
                store=""; id=""; matched=()
                if [ "$rec_runner" == "gog" ]; then
                    # GOG's app name is its GOG ID, and identify_game_dir would
                    # only hand the same one back.
                    [[ -v gog_names[$app_name] ]] || continue
                    store="gog"; id="$app_name"
                elif identify_game_dir "$install_path" && [ "$GAME_ID_STORE" == "gog" ] && [[ -v gog_names[$GAME_ID] ]]; then
                    store="gog"; id="$GAME_ID"; install_path="$GAME_ID_ROOT"
                elif [ -n "$rec_exe" ] && { _scan_match_game "$(dirname "$rec_exe")" "$(basename "$rec_exe")" "$rec_title"; [ ${#matched[@]} -gt 0 ]; }; then
                    :
                elif [ -n "$rec_exe" ]; then
                    if [ "$rec_runner" != "sideload" ]; then
                        # The record's exe is one the database doesn't list (a
                        # launcher, say). Its title can still name the install:
                        # when it exactly names a database game whose exe is in
                        # the folder, that's the game, the title and the exe
                        # together, never the title alone. This tells apart
                        # installs sharing an exe, like the two Fallout Tactics.
                        local title_norm title_exe title_store title_id
                        title_norm="$(normalize_game_name "$rec_title")"
                        if [[ -n "$title_norm" ]] && [[ -v titles[$title_norm] ]]; then
                            IFS=$'\x1f' read -r title_exe title_store title_id <<< "${titles[$title_norm]}"
                            if [ -n "$(_exe_find "$install_path" 1 4 "$(find_glob_escape "$title_exe")" | head -n 1)" ]; then
                                store="$title_store"; id="$title_id"
                            fi
                        fi
                        # Otherwise any database exe in the install folder
                        # matches, in sorted order, so which game a folder is
                        # listed as doesn't change between runs. Only an exe
                        # that's actually there matches.
                        if [ -z "$store" ]; then
                            local found_exe exe_name
                            while IFS= read -r exe_name; do
                                [ -z "$exe_name" ] && continue
                                found_exe="$(_exe_find "$install_path" 1 4 "$(find_glob_escape "$exe_name")" | head -n 1 | cut -f2-)"
                                if [ -n "$found_exe" ]; then
                                    lower="$(basename "$found_exe")"; lower="${lower,,}"
                                    if [[ -v exe_ids[$lower] ]]; then
                                        IFS=$'\x1f' read -r store id <<< "${exe_ids[$lower]}"
                                        break
                                    fi
                                fi
                            done < <(jq -r '.games[] | select((.exe // "") != "") | .exe | ascii_downcase' "$GAME_DATABASE_FILE" 2>/dev/null | sort -u)
                        fi
                        [ -n "$store" ] || continue
                    else
                        continue
                    fi
                else
                    continue
                fi
                [ -d "$install_path" ] || continue
                dup=0
                for p in "${paths[@]}"; do [ "$p" == "$install_path" ] && { dup=1; break; }; done
                [ "$dup" -eq 1 ] && continue
                picks=("${matched[@]}")
                [ ${#picks[@]} -gt 0 ] || picks=("$store"$'\x1f'"$id")
                for pick in "${picks[@]}"; do
                    IFS=$'\x1f' read -r store id <<< "$pick"
                    name="$(_scan_db_name "$store" "$id")"
                    [ -z "$name" ] && name="$rec_title"
                    meta_name="$(basename "$install_path")"
                    [ -z "$meta_name" ] && meta_name="$name"
                    names+=("$name")
                    meta_names+=("$meta_name")
                    paths+=("$install_path")
                    stores+=("$store")
                    ids+=("$id")
                    vias+=("Irori")
                done
            done
        done
    done <<< "$record_files"
}

# The Windows games added to Heroic by hand ("Add Game"), as
# wine_launcher_records lines: launcher, title, exe.
_scan_heroic_sideloads() {
    local root exe title
    while IFS=$'\t' read -r _ root; do
        [ -f "$root/sideload_apps/library.json" ] || continue
        while IFS=$'\x1f' read -r title exe; do
            [[ "${exe,,}" == *.exe ]] && [ -f "$exe" ] && printf 'Heroic\x1f%s\x1f%s\n' "$title" "$exe"
        done < <(jq -r '.games[]? | [.title // "", .install.executable // ""] | join("\u001f")' "$root/sideload_apps/library.json" 2>/dev/null)
    done < <(heroic_roots)
}

# Steam's non-Steam shortcuts, as wine_launcher_records lines.
_scan_steam_shortcuts() {
    local id name exe
    while IFS=$'\x1f' read -r id name exe; do
        [ -f "$exe" ] && printf 'Steam\x1f%s\x1f%s\n' "$name" "$exe"
    done < <(steam_shortcuts)
}

# Database games that Steam shortcuts, Lutris, Bottles, Faugus or a Heroic "Add Game" run: by the GOG install's own
# goggame-<id>.info when it has one, else by the database's exe name. vias[]
# gets the launcher's name.
_scan_wine_launcher_games() {
    local records
    records="$(wine_launcher_records; _scan_heroic_sideloads; _scan_steam_shortcuts)"
    [ -n "$records" ] || return 0
    # One line for each launcher that has games, naming what is read, as
    # Heroic's does.
    local -A reads=([Lutris]="Lutris's game files and pga.db" [Bottles]="Bottles' bottle.yml files" [Faugus]="Faugus's games.json")
    local l
    for l in Lutris Bottles Faugus; do
        [[ "$records" == "$l"$'\x1f'* || "$records" == *$'\n'"$l"$'\x1f'* ]] && print_status "Checking ${reads[$l]}..." ""
    done
    local launcher title exe prefix wine cfg_file cfg_id store id path name pick
    local -a matched
    while IFS=$'\x1f' read -r launcher title exe prefix wine cfg_file cfg_id; do
        [ -n "$exe" ] || continue
        path="$(dirname "$exe")"
        if identify_game_dir "$path" && [ "$GAME_ID_STORE" == "gog" ] && [[ -v gog_names[$GAME_ID] ]]; then
            matched=("gog"$'\x1f'"$GAME_ID"); path="$GAME_ID_ROOT"
        else
            _scan_match_game "$path" "$(basename "$exe")" "$title"
        fi
        for pick in "${matched[@]}"; do
            IFS=$'\x1f' read -r store id <<< "$pick"
            # Heroic's own records may already have listed this copy.
            local n dup=0
            for n in "${!paths[@]}"; do
                [ "${vias[$n]}:${paths[$n]}:${ids[$n]}" == "$launcher:$path:$id" ] && dup=1
            done
            [ "$dup" -eq 1 ] && continue
            name="$(_scan_db_name "$store" "$id")"
            names+=("${name:-$title}")
            meta_names+=("${title:-$name}")
            paths+=("$path")
            stores+=("$store")
            ids+=("$id")
            vias+=("$launcher")
        done
    done <<< "$records"
}

# Puts the lists in display-name order.
_scan_sort_by_name() {
    # Discovery order is appmanifest glob order (AppIDs compared as text)
    # with Heroic's and Irori's tacked on after, which means nothing to
    # someone scanning the list by eye -- sort by display name instead,
    # Steam before GOG for a title owned on both.
    local i order=() s_names=() s_meta=() s_paths=() s_stores=() s_ids=() s_vias=()
    while IFS= read -r i; do order+=("$i"); done < <(
        for i in "${!names[@]}"; do printf '%s\t%s\t%s\t%d\n' "${names[$i]}" "${stores[$i]}" "${vias[$i]}" "$i"; done \
            | sort -f -t$'\t' -k1,1 -k2,2r -k3,3 | cut -f4)
    for i in "${order[@]}"; do
        s_names+=("${names[$i]}"); s_meta+=("${meta_names[$i]}"); s_paths+=("${paths[$i]}")
        s_stores+=("${stores[$i]}"); s_ids+=("${ids[$i]}"); s_vias+=("${vias[$i]}")
    done
    names=("${s_names[@]}"); meta_names=("${s_meta[@]}"); paths=("${s_paths[@]}")
    stores=("${s_stores[@]}"); ids=("${s_ids[@]}"); vias=("${s_vias[@]}")
}

# Shows the list (or takes EAX_RESTORE_GAME's pick) and sets choice, 1-based.
# Returns 1 for [M]anually or [R]eturn (SCAN_NEXT says which).
_scan_pick_game() {
    # A long list goes in pages (paged_select). Not in the list: type the
    # path instead, or go back (SCAN_NEXT tells get_game_directory which).
    PAGED_LABELS=("${names[@]}"); PAGED_DETAILS=()
    for i in "${!stores[@]}"; do
        PAGED_DETAILS+=("(${vias[$i]})")
    done
    local -a extra=("m|[M]anually type the game path")
    [ -n "$MAIN_MENU_SHOWN" ] && extra+=("|" "r|[R]eturn to the $(return_menu_label)")
    # EAX_RESTORE_GAME ("steam:2210") names the pick up front, so no list.
    local preset_choice=""
    if [ -n "$preset_game" ]; then
        for i in "${!stores[@]}"; do
            [ "${stores[$i]}:${ids[$i]}" == "$preset_game" ] && { preset_choice=$((i + 1)); break; }
        done
        if [ -z "$preset_choice" ]; then
            local missing_name
            missing_name=$(gdb_field "${preset_game#*:}" "${preset_game%%:*}" '.name // empty')
            print_note "${missing_name:-That game} isn't in any of your game libraries, so here are the games that are."
        fi
    fi
    if [ -n "$preset_choice" ]; then
        PAGED_CHOICE="$preset_choice"
    else
        paged_select "Games with a profile in your libraries" "${extra[@]}" || exit 0
    fi
    case "$PAGED_CHOICE" in
        m) SCAN_NEXT="manual"; return 1 ;;
        r) SCAN_NEXT="return"; return 1 ;;
    esac
    choice="$PAGED_CHOICE"
}

# Shows the picked game's profile, asks to continue and finds its .exe folder.
# Returns 1 when the player backs out. Takes the 0-based index of the pick.
_scan_open_pick() {
    local idx="$1"
    # Set before the profile and the rollback wait, so they give this row's
    # launcher's steps, not another's.
    SCANNED_LAUNCHER="${vias[$idx]}"
    show_game_details_block "${ids[$idx]}" "${stores[$idx]}" "${paths[$idx]}"
    block_if_eax_not_implemented "${ids[$idx]}" "${stores[$idx]}" "${meta_names[$idx]}"
    # User chose "pick a different game" at the EAX-impossible prompt — bail
    # back to get_game_directory's menu instead of asking to continue with it.
    [ -n "$RESTART_REQUESTED" ] && return 1
    if [ "$(game_eax_gate "${ids[$idx]}" "${stores[$idx]}")" == "built_in" ]; then
        confirm_built_in_install "${meta_names[$idx]}" || return 1
    else
        confirm "Continue with this game?" || return 1
    fi
    # On the update with a way back: wait here for the rollback, as the desktop app
    # does, rather than at the prefix step. After the gate, so the player can
    # turn the game down before being told it needs a rollback.
    block_if_not_rolled_back "${ids[$idx]}" "${stores[$idx]}" "${paths[$idx]}"
    [ -n "$RESTART_REQUESTED" ] && return 1

    GAME_NAME="${meta_names[$idx]}"

    local beta_branch="" exe_name
    if [ "${stores[$idx]}" == "steam" ]; then
        beta_branch=$(gdb_field "${ids[$idx]}" steam '.stores.steam.beta_branch // empty')
    fi
    exe_name=$(gdb_field "${ids[$idx]}" "${stores[$idx]}" '.exe // empty')
    # resolve_exe_folder takes the launcher name lowercased (steam/heroic/
    # irori); SCANNED_LAUNCHER keeps the row's capitalised one.
    resolve_exe_folder "${paths[$idx]}" "$beta_branch" "$exe_name" "${stores[$idx]}" "${vias[$idx],,}" || return 1
    GAME_INSTALL_ROOT="${paths[$idx]}"

    # A Steam profile matched in Lutris, Bottles or Faugus isn't a Steam
    # install, so there's no Steam AppID to hand on.
    if [ "${vias[$idx]}" == "Steam" ]; then
        # A non-Steam shortcut has an appid of its own, not the database's.
        SCANNED_APPID="${ids[$idx]}"
        [[ "${paths[$idx]}" == */steamapps/common/* ]] || SCANNED_APPID="$(steam_shortcut_appid "${paths[$idx]}")"
    fi
    # The row picked names the launcher, so a game several launchers track is
    # set up through the one chosen.
    SCANNED_LAUNCHER="${vias[$idx]}"
    # And the profile: a non-store copy has no store ID in its
    # launcher for current_profile to go by.
    SCANNED_DB_ID="${ids[$idx]}"; SCANNED_DB_STORE="${stores[$idx]}"
    return 0
}

scan_game_libraries() {
    # Usage: scan_game_libraries
    # Opt-in alternative to browsing/typing a path: scans Steam, Heroic, Irori,
    # Lutris, Bottles and Faugus for games present in game-database.json, lists the
    # matches, and resolves the pick's actual .exe folder (via
    # resolve_exe_folder) into GAME_DIR. Also sets SCANNED_APPID so
    # detect_game_environment's Steam branch can skip its own redundant
    # AppID search/confirmation. Returns 1 (GAME_DIR left empty) if nothing
    # was found or picked, so get_game_directory falls through to its
    # normal manual/GUI-picker flow.
    SCAN_NEXT=""
    # EAX_RESTORE_GAME is used once, however this scan ends.
    local preset_game="$EAX_RESTORE_GAME"
    EAX_RESTORE_GAME=""
    GAME_DIR=""
    GAME_NAME=""
    GAME_INSTALL_ROOT=""
    SCANNED_APPID=""; SCANNED_DB_ID=""; SCANNED_DB_STORE=""
    SCANNED_LAUNCHER=""
    SCANNED_NOTES_SHOWN=""
    BUILT_IN_CONFIRMED=""
    ROLLBACK_CONFIRMED=""
    OPENAL_NATIVE_MODE=""
    EAX_UNIFIED=""
    RECOMMENDED_AUDIO_LIMITS=""
    RECOMMENDED_COM_ROUTING=""
    RECOMMENDED_TWEAKS_RESOLVED=""

    if ! ensure_game_database; then
        print_note "library scanning needs the game database, which isn't available this run."
        echo ""
        return 1
    fi

    print_task "Scanning your game libraries for games with a profile"

    # names[] is the curated game-database.json display name, used only for
    # the pick-list menu below. meta_names[] is the name as reported by the
    # game's OWN install metadata (the Steam appmanifest's "name" key, or the
    # GOG/Heroic install folder itself) — sourced the same way appid/gog_id
    # already are, independent of the JSON — and becomes GAME_NAME once a
    # pick is made, for use in prompts that need the actual game's name.
    # vias[] names the launcher that runs each copy: Steam, Heroic, Irori,
    # Lutris, Bottles or Faugus.
    local names=() meta_names=() paths=() stores=() ids=() vias=()

    # Both stores' id -> display name maps, the exe name map and the title map
    # come from jq runs, so the loops in the steps below test membership and
    # fetch the name without a process per game.
    local -A steam_names=() gog_names=() local_names=() exe_ids=() titles=() exe_games=() steam_alt=()
    local -a marker_games=()
    _scan_load_db_names
    _scan_load_exe_ids
    _scan_load_titles
    _scan_load_matches
    _scan_steam_games
    _scan_heroic_games
    _scan_irori_games
    _scan_wine_launcher_games

    if [ ${#names[@]} -eq 0 ]; then
        print_warning "No games from the game database were found in your Steam, Heroic, Irori, Lutris, Bottles or Faugus libraries."
        print_note "your games may still support EAX even if the game database doesn't list them yet." \
            "Choose [M] to type a game's path yourself."
        return 1
    fi

    local i
    _scan_sort_by_name

    local choice
    _scan_pick_game || return 1
    _scan_open_pick $((choice - 1))
}

# Per-game notes and EAX-impossible flags now live in the community-
# maintained game-database.json (see ensure_game_database above and
# game-database.json in this repo) rather than hardcoded here, so entries
# can be added/corrected via PR without touching this script. Entries are
# still only added when independently verified against the storefront's
# own API — a wrong/stale ID would misdirect users to the wrong game.

resolve_recommended_tweaks() {
    # Usage: resolve_recommended_tweaks <id> <steam|gog>
    # Reads the game profile's install.tweaks array once and sets
    # EAX_UNIFIED / RECOMMENDED_AUDIO_LIMITS / RECOMMENDED_COM_ROUTING to 1
    # (else "") based on membership of "eax_unified" / "expand_audio_limits" /
    # "com_registry_routing" respectively — the ~32 titles that reach EAX
    # through Creative's eax.dll shim, plus any game independently verified to
    # need the Expand Audio Limits or COM Registry Routing tweaks specifically.
    # Cheap and idempotent — safe to call from more than one step.
    # show_game_details_block calls it for the common (matched) path; the
    # Advanced Compatibility Tweaks step calls it too (guarded on
    # RECOMMENDED_TWEAKS_RESOLVED) so the pre-handled tweak sub-flows still
    # fire when the user skipped the Audio API Detection database check.
    EAX_UNIFIED=""
    RECOMMENDED_AUDIO_LIMITS=""
    RECOMMENDED_COM_ROUTING=""
    RECOMMENDED_CPU_LIMIT=""
    RECOMMENDED_DIRECTMUSIC=""
    EXTRA_DLL_OVERRIDES=""
    RECOMMENDED_TWEAKS_RESOLVED=1
    [ -z "$1" ] && return
    ensure_game_database || return
    local store="steam"
    [[ "$2" == gog || "$2" == non_store ]] && store="$2"
    # Names only: the database is downloaded, and these go into launch options
    # and a .reg file.
    EXTRA_DLL_OVERRIDES=$(gdb_jq "$1" "$store" 'entry0 | .install.dll_overrides // [] | .[]' \
        | grep -xE '[a-z0-9_-]+' | paste -sd, -)
    local tweaks
    tweaks=$(gdb_jq "$1" "$store" 'entry0 | .install.tweaks // [] | .[]')
    [ -z "$tweaks" ] && return
    grep -qx "eax_unified" <<< "$tweaks" && EAX_UNIFIED=1
    grep -qx "expand_audio_limits" <<< "$tweaks" && RECOMMENDED_AUDIO_LIMITS=1
    grep -qx "com_registry_routing" <<< "$tweaks" && RECOMMENDED_COM_ROUTING=1
    grep -qx "limit_cpu_threads" <<< "$tweaks" && RECOMMENDED_CPU_LIMIT=1
    grep -qx "directmusic" <<< "$tweaks" && RECOMMENDED_DIRECTMUSIC=1
}

resolve_extra_exe_folders() {
    # Usage: resolve_extra_exe_folders <id> <steam|gog>
    # Sets EXTRA_GAME_DIRS to the store's extra_exe_folders that exist under
    # GAME_DIR (matched case-insensitively, like the DLLs). These are folders
    # holding another exe launched from the same title — e.g. GOG's F.E.A.R.
    # Platinum starts its expansions from FEARXP/ and FEARXP2/ — so each needs
    # its own copy of the game-folder files, while the prefix, registry and
    # launcher override are already shared. A folder missing from this build
    # is skipped without a word.
    #
    # A "game_root:" entry is under the install root instead, for builds that
    # sit side by side: Steam's AvP Classic 2000 runs either bin/ or the GOG
    # crossplay build in bin_Crossplay/. Such a profile lists both, since
    # either can be the exe folder, and the one that is gets skipped here.
    EXTRA_GAME_DIRS=()
    [ -n "$1" ] && [ -n "$GAME_DIR" ] || return 0
    ensure_game_database || return 0
    local rel base dir seen
    while IFS= read -r rel; do
        base="$GAME_DIR"
        if [[ "$rel" == game_root:* ]]; then
            rel="${rel#game_root:}"
            base="$(game_install_root)"
        fi
        [ -n "$rel" ] || continue
        [[ "$rel" == /* || "$rel" == *..* || "$rel" == *\\* ]] && continue
        dir="$(find_existing_variant "$base/$rel")"
        [ -n "$dir" ] && [ -d "$dir" ] || continue
        [ "$dir" -ef "$GAME_DIR" ] && continue
        for seen in "${EXTRA_GAME_DIRS[@]}"; do [ "$dir" -ef "$seen" ] && continue 2; done
        EXTRA_GAME_DIRS+=("$dir")
    done < <(gdb_jq "$1" "$2" 'entry0 | .stores[$store].extra_exe_folders // [] | .[]')
}

# Usage: extra_exe_folders_list
# The EXTRA_GAME_DIRS folder names joined for prose: "A", "A and B", "A, B and C".
extra_exe_folders_list() {
    local n=${#EXTRA_GAME_DIRS[@]} i out=""
    for (( i = 0; i < n; i++ )); do
        if [ "$i" -eq 0 ]; then out="$(basename "${EXTRA_GAME_DIRS[$i]}")"
        elif [ "$i" -eq $((n - 1)) ]; then out+=" and $(basename "${EXTRA_GAME_DIRS[$i]}")"
        else out+=", $(basename "${EXTRA_GAME_DIRS[$i]}")"; fi
    done
    echo "$out"
}

show_game_details_block() {
    # Usage: show_game_details_block <id> <steam|gog> <location>
    # The richer "--- GAME PROFILE ---" banner scan_game_libraries shows when
    # a game is picked from a library scan, factored out so the manual/GUI
    # path can show the same thing once detect_game_environment has confirmed
    # a prefix and therefore knows the id to look this up by (see
    # show_profile_if_unseen, ahead of the EAX status check). Only prints
    # when game-database.json actually has a matching entry — an unmatched
    # manual pick has nothing to show, same as before this existed. The
    # screen itself is print_game_profile; this adds what the install reads
    # back from it (PROFILE_API, PROFILE_PATCHES, the recommended tweaks).
    local id="$1" store="$2" location="$3"
    PROFILE_API=""
    PROFILE_PATCHES=""
    [ "$SCRIPT_ACTION" == "i" ] || return
    [ -z "$id" ] && return
    ensure_game_database || return

    local match_count
    match_count=$(gdb_jq "$id" "$store" 'matches | length')
    [ "${match_count:-0}" -gt 0 ] || return

    PROFILE_API=$(gdb_field "$id" "$store" '(.stores[$store].api // .eax.api // "directsound3d")')
    PROFILE_PATCHES=$(game_patch_records "$id" "$store")
    resolve_recommended_tweaks "$id" "$store"

    print_banner "GAME PROFILE"
    print_game_profile "$id" "$store" "$location"
    SCANNED_NOTES_SHOWN=1
}

# Usage: format_release_date <YYYY-MM-DD | YYYY-MM | YYYY>
# A game's release date as the profile shows it: "23 June 2000",
# "June 2000" or "2000", depending on how much of it is known.
format_release_date() {
    local -a months=(January February March April May June July August September October November December)
    local y m d
    IFS=- read -r y m d <<< "$1"
    if [ -n "$d" ]; then printf '%d %s %s' "$((10#$d))" "${months[$((10#$m - 1))]}" "$y"
    elif [ -n "$m" ]; then printf '%s %s' "${months[$((10#$m - 1))]}" "$y"
    else printf '%s' "$y"; fi
}

print_game_profile() {
    # Usage: print_game_profile <id> <steam|gog> [location]
    # The GAME PROFILE screen's body for one store's entry; see
    # print_game_profile_stores.
    print_game_profile_stores "${3:-}" "$2:$1"
}

# The sections of print_game_profile_stores below. They read its locals (stores,
# ids, labels, apis, name, n and the rest) through bash's dynamic scope, so they
# only run from it.

# Usage: _gp_same_for_all <array name>
# True when every store's value in the array is the same.
_gp_same_for_all() {
    local -n _vals="$1"
    local v
    for v in "${_vals[@]}"; do [ "$v" == "${_vals[0]}" ] || return 1; done
}

_gp_api_name() { [ "$1" == "openal" ] && echo "OpenAL" || echo "DirectSound3D"; }
_gp_solution() { [ "$1" == "openal" ] && echo "OpenAL Soft" || echo "DSOAL + OpenAL Soft"; }

# Usage: compat_label <verified|playable|unsupported|unknown>
# A store's compatibility as the player reads it, in its colour.
compat_label() {
    case "$1" in
        verified) echo "${GREEN}Verified${NC}" ;;
        playable) echo "${YELLOW}Playable${NC}" ;;
        unsupported) echo "${YELLOW}Unsupported${NC}" ;;
        *) echo "${NOTE}Unknown${NC}" ;;
    esac
}

# A setting's title with its verified tag, and which stores offer it when only some do.
_gp_setting_title() {
    local only="${title_stores[$1$'\t'$2]}"
    local tag
    tag="$(verified_tag "${title_flag[$1$'\t'$2]}")"
    if [ "$n" -gt 1 ] && [ "$(grep -o ' and ' <<< "$only" | wc -l)" -lt $(( n - 1 )) ]; then
        echo "$2 ($only only) $tag"
    else
        echo "$2 $tag"
    fi
}

# The "Game details" rows: what the database has on file, then what was found here.
_gp_detail_rows() {
    # --- Field lines: what the database has on file, then what was found here ---
    # Everything under "Game details" comes from game-database.json, not
    # from the install, so it's kept apart from the two facts the library
    # scan found on this system. The lines are collected first and printed
    # together (print_detail_rows), so every value lines up after the longest
    # label shown. A value with one line per store continues under the first.
    local value sep
    detail_heading "Game details"
    detail_row "Name" "${BOLD}${name}${NC}"
    # One rating when the stores agree, else one line per store.
    if _gp_same_for_all compats; then
        detail_row "Compatibility" "$(compat_label "${compats[0]}")"
    else
        value="" sep=""
        for i in "${!stores[@]}"; do
            value+="${sep}$(compat_label "${compats[i]}") on ${labels[i]}"; sep=$'\n'
        done
        detail_row "Compatibility" "$value"
    fi
    [ -n "$released" ] && detail_row "Released" "${WHITE}$(format_release_date "$released")${NC}"
    # One row naming every store it's delisted from.
    value=""
    for i in "${!stores[@]}"; do
        [ "${listings[i]}" == "delisted" ] && value+="${value:+ and }${labels[i]}"
    done
    [ -n "$value" ] && detail_row "Availability" "${WHITE}Delisted from $value ${DIM}(existing owners keep access)${NC}"
    for i in "${!stores[@]}"; do
        if [ "${id_sources[i]}" == "steamdb_historical" ]; then
            detail_row "ID source" "${WHITE}SteamDB records ${DIM}(not verified against a local install)${NC}"
        fi
    done
    # eax_versions sits in the same slot for every game — the qualifier for a
    # build without EAX comes after the list, not in place of it.
    local ver_display="${eax_versions:-Unknown}"
    if [ -n "$all_unsupported" ] && [ -n "$eax_versions" ]; then
        detail_row "EAX Support" "${YELLOW}${BOLD}${ver_display}${NC} ${DIM}(not in this build)${NC}"
    elif [ -n "$all_unsupported" ]; then
        detail_row "EAX Support" "${YELLOW}${BOLD}None${NC}"
    elif [ "$built_in" == "true" ]; then
        detail_row "EAX Support" "${GREEN}${BOLD}${ver_display}${NC} ${DIM}(already built in)${NC}"
    elif [ -n "$any_rollback" ]; then
        detail_row "EAX Support" "${YELLOW}${BOLD}${ver_display}${NC} ${DIM}(restorable)${NC}"
    else
        detail_row "EAX Support" "${GREEN}${BOLD}${ver_display}${NC}"
    fi
    if _gp_same_for_all apis; then
        detail_row "Audio API" "${WHITE}$(_gp_api_name "${apis[0]}")${NC}"
    else
        value="" sep=""
        for i in "${!stores[@]}"; do
            value+="${sep}${WHITE}$(_gp_api_name "${apis[i]}")${NC} on ${labels[i]}"; sep=$'\n'
        done
        detail_row "Audio API" "$value"
    fi
    # The database carries the names; one built without them shows the value.
    [ -n "$sound_system" ] && detail_row "Sound system" "${WHITE}$(jq -r --arg s "$sound_system" \
        '.labels.sound_system[$s].name // $s' "$GAME_DATABASE_FILE")${NC}"
    [ "$eax_unified" == "true" ] && detail_row "EAX Unified" "${WHITE}Yes${NC}"
    [ "$directmusic" == "true" ] && detail_row "DirectMusic" "${WHITE}Yes${NC}"
    # Always shown, even at 0, so the label column keeps one width from game
    # to game. Settings limited to one store (only_if.stores) can make the
    # counts differ; each count is then shown with its store.
    local col label_text
    local -a nums fields
    for col in 0 1; do
        [ "$col" -eq 0 ] && label_text="Audio settings" || label_text="Optional settings"
        nums=()
        for i in "${!stores[@]}"; do
            read -ra fields <<< "${counts[i]:-0 0}"
            nums[i]="${fields[col]:-0}"
        done
        if _gp_same_for_all nums; then
            detail_row "$label_text" "${WHITE}${nums[0]}${NC}"
        else
            value="" sep=""
            for i in "${!stores[@]}"; do value+="${sep}${WHITE}${nums[i]}${NC} on ${labels[i]}"; sep=$'\n'; done
            detail_row "$label_text" "$value"
        fi
    done

    if [ -n "$location" ]; then
        detail_heading "System details"
        detail_row "Platform" "${GREEN}${labels[0]}${NC}"
        detail_row "Location" "${DIM}$(tilde_path "$location")${NC}"
    fi
}

# Status, and the stores' own details texts.
_gp_status_sections() {
    # --- Blocks: status -> problem -> solution ---
    # The problem text says what's wrong: for a playable game what sounds
    # wrong, for an unsupported one why, for a verified one a known
    # limitation. The generic line is only for an entry without one.
    local after_line="" text
    [ "$built_in" == "true" ] && after_line=" Installing is optional: it swaps in a newer OpenAL Soft and adds speaker and headphone settings."
    if _gp_same_for_all problems; then
        text="${problems[0]}"
        if [ -z "$text" ]; then
            [ -n "$all_unsupported" ] && text="There's no EAX in this build of ${name}."
            [ -n "$any_rollback" ] && text="An update removed EAX from ${name}."
        fi
        text="${text}${after_line}"
        if [ -n "$text" ]; then
            print_subheading "Status"
            WRAP_COLOUR="$prose_colour" print_wrapped "${text# }"
        fi
    else
        for i in "${!stores[@]}"; do
            [ -n "${problems[i]}" ] || continue
            print_subheading "Status on ${labels[i]}"
            WRAP_COLOUR="$prose_colour" print_wrapped "${problems[i]}${after_line}"
        done
    fi
    # Store texts the stores share are shown once, under both their names.
    if [ "$n" -gt 1 ] && [ -n "${details[0]}" ] && _gp_same_for_all details; then
        print_subheading "$(printf '%s and ' "${labels[@]:0:n-1}")${labels[n-1]} details"
        WRAP_COLOUR="$prose_colour" print_wrapped "${details[0]}"
    else
        for i in "${!stores[@]}"; do
            [ -n "${details[i]}" ] || continue
            print_subheading "${labels[i]} details"
            WRAP_COLOUR="$prose_colour" print_wrapped "${details[i]}"
        done
    fi
    # The fix follows the problem, before the settings: the way back for a
    # build the stores sell without EAX, else any steps to take.
    if [ -n "$all_unsupported" ]; then
        # Nothing to restore here, only another release that has EAX.
        _gp_fix_sections "Alternative" "Alternative for"
    elif [ -n "$any_rollback" ]; then
        # Not once the install is on the build that keeps EAX, as the app's
        # Known issue goes away then.
        [ -n "${ROLLBACK_CONFIRMED:-}" ] || _gp_fix_sections "Restore EAX" "Restore on"
    else
        _gp_fix_sections "Additional steps" "Additional steps for"
    fi
}

# "Restoring EAX with" and the settings' titles, in database order.
_gp_settings_sections() {
    if [ -z "$all_unsupported" ] && [ -z "$any_rollback" ] && [ "$built_in" != "true" ]; then
        print_subheading "Restoring EAX with"
        if _gp_same_for_all apis; then
            print_wrapped "$(_gp_solution "${apis[0]}")"
        else
            for i in "${!stores[@]}"; do print_wrapped "${labels[i]}: $(_gp_solution "${apis[i]}")"; done
        fi
    fi
    # Every store's titles, in database order; one only some stores offer
    # says which.
    local cat title flag
    local -a eax_titles=() extra_titles=() openal_titles=()
    local -A title_stores=() title_flag=()
    for i in "${!stores[@]}"; do
        while IFS=$'\t' read -r cat title flag; do
            if [ -z "${title_stores[$cat$'\t'$title]+x}" ]; then
                case "$cat" in
                    audio) eax_titles+=("$title") ;;
                    openal) openal_titles+=("$title") ;;
                    *) extra_titles+=("$title") ;;
                esac
                title_stores[$cat$'\t'$title]="${labels[i]}"
                title_flag[$cat$'\t'$title]="$flag"
            else
                title_stores[$cat$'\t'$title]+=" and ${labels[i]}"
            fi
        done < <(game_setting_titles "${ids[i]}" "${stores[i]}")
    done
    if [ ${#eax_titles[@]} -gt 0 ]; then
        print_subheading "Audio settings"
        for title in "${eax_titles[@]}"; do print_wrapped "$(_gp_setting_title audio "$title")"; done
    fi
    if [ ${#extra_titles[@]} -gt 0 ]; then
        print_subheading "Optional settings"
        for title in "${extra_titles[@]}"; do print_wrapped "$(_gp_setting_title optional "$title")"; done
    fi
    if [ ${#openal_titles[@]} -gt 0 ]; then
        print_subheading "OpenAL settings"
        for title in "${openal_titles[@]}"; do print_wrapped "$(_gp_setting_title openal "$title")"; done
    fi
}

# Usage: _gp_fix_sections <heading> <per-store heading prefix>
# Each store's own fix, or the game's: one section when they're all the same,
# as the community patches, else one per store with the store's name.
_gp_fix_sections() {
    local i
    if [ "$n" -eq 1 ] || { [ -n "${fixes[0]}" ] && _gp_same_for_all fixes; }; then
        if [ -n "${fixes[0]}" ]; then
            print_subheading "$1"
            WRAP_COLOUR="$prose_colour" print_wrapped "${fixes[0]}"
        fi
    else
        for i in "${!stores[@]}"; do
            [ -n "${fixes[i]}" ] || continue
            print_subheading "$2 ${labels[i]}"
            WRAP_COLOUR="$prose_colour" print_wrapped "${fixes[i]}"
        done
    fi
}

# Notes and suggested community patches. Patches that differ by store get a
# section each.
_gp_closing_sections() {
    if [ -n "$notes" ]; then
        print_subheading "Notes"
        WRAP_COLOUR="$prose_colour" print_wrapped "$notes"
    fi
    local i
    for i in "${!stores[@]}"; do
        [ -n "${officials[i]}" ] || continue
        if [ "$n" -eq 1 ]; then print_subheading "Official patches"
        else print_subheading "Official patches for ${labels[i]}"; fi
        WRAP_COLOUR="$prose_colour" print_official_patch_records "${officials[i]}"
    done
    if [ "$n" -eq 1 ] || { [ -n "${patches[0]}" ] && _gp_same_for_all patches; }; then
        if [ -n "${patches[0]}" ]; then
            print_subheading "Suggested community patches"
            WRAP_COLOUR="$prose_colour" print_patch_records "${patches[0]}"
        fi
    else
        for i in "${!stores[@]}"; do
            [ -n "${patches[i]}" ] || continue
            print_subheading "Suggested community patches for ${labels[i]}"
            WRAP_COLOUR="$prose_colour" print_patch_records "${patches[i]}"
        done
    fi
}

print_game_profile_stores() {
    # Usage: print_game_profile_stores <location> <store>:<id> [<store>:<id> ...]
    # The GAME PROFILE screen's body, read straight from GAME_DATABASE_FILE;
    # the caller prints the banner above it. Output only — it sets nothing.
    # Each <store>:<id> is one of the game's store entries; the install
    # passes the one it found. With more than one, what the stores share
    # (most of it, since it's stored once per game) is shown once, and only
    # what differs (the audio API, store details, patches, delisted) per
    # store. With a location (the install) the fields end with "System
    # details" (where this install was found); without one (a profile shown on its own),
    # each store's ID gets a row under the name, a Description section
    # follows the fields, and a "Before you play" section after the
    # settings lists gives each setting's follow-up.
    local location="$1"; shift
    local -a stores=() ids=() labels=() apis=() listings=() id_sources=() details=() patches=() fixes=() counts=()
    local -a compats=() problems=() rollbacks=() officials=()
    local entry
    for entry in "$@"; do
        stores+=("${entry%%:*}"); ids+=("${entry#*:}")
        case "${entry%%:*}" in
            gog) labels+=("GOG") ;;
            non_store) labels+=("Sideloaded") ;;
            *) labels+=("Steam") ;;
        esac
    done
    local n=${#stores[@]} i id="${ids[0]}" store="${stores[0]}"

    # Game-level fields: the same for every store entry, so read from the
    # first.
    local name eax_versions built_in eax_unified notes version
    local released sound_system directmusic
    IFS=$'\x1f' read -r name released eax_versions built_in eax_unified notes sound_system directmusic \
        < <(gdb_fields "$id" "$store" \
        '.name // ""' '.released // ""' '.eax.versions // [] | join(", ")' \
        '.eax.built_in == true' '.install.tweaks // [] | index("eax_unified") != null' '.notes // ""' \
        '.eax.sound_system // ""' '.install.tweaks // [] | index("directmusic") != null')

    # Store-level fields, one per entry. The build works out each store's
    # compatibility and problem text, falling back to the game's.
    local all_unsupported=1 any_rollback=""
    for i in "${!stores[@]}"; do
        IFS=$'\x1f' read -r apis[i] listings[i] id_sources[i] details[i] compats[i] problems[i] rollbacks[i] \
            < <(gdb_fields "${ids[i]}" "${stores[i]}" \
            '.stores[$store].api // .eax.api // "directsound3d"' '(if .stores[$store].delisted then "delisted" else "" end)' \
            '.stores[$store].id_source // ""' '.stores[$store].store_details // ""' \
            '.stores[$store].compatibility // .compatibility // "unknown"' '.stores[$store].problem // .eax.problem // ""' \
            '(if (.stores[$store].beta_branch // "") != "" or ((.stores[$store].rollback_builds // []) | length) > 0 then "1" else "" end)')
        [ "${compats[i]}" == "unsupported" ] || all_unsupported=""
        [ -n "${rollbacks[i]}" ] && any_rollback=1
        patches[i]=$(game_patch_records "${ids[i]}" "${stores[i]}")
        officials[i]=$(game_official_patch_records "${ids[i]}" "${stores[i]}")
        # This store's own way back to EAX, else the game's. A profile shown
        # on its own isn't tied to a copy, so it has no launcher and gives the
        # store's default steps.
        fixes[i]=$(_eax_rollback_steps "${ids[i]}" "${stores[i]}" "$(_eax_launcher_key)")
        version=$(_eax_rollback_version "${ids[i]}" "${stores[i]}")
        [ -z "$version" ] || fixes[i]="${version# }"$'\n'"${fixes[i]}"
        counts[i]="$(count_game_settings "${ids[i]}" "${stores[i]}")"
    done

    _gp_detail_rows
    print_detail_rows
    local prose_colour="$WHITE"

    _gp_status_sections
    _gp_settings_sections
    _gp_closing_sections
    echo ""
}

# Usage: game_patch_records <id> <steam|gog|non_store>
# The community patches for one game as this store sees them, one per line:
# title, description and address joined by \x1f. The store's own list (the
# build's patch_list, even when empty) wins over the game's, as its problem
# text does.
game_patch_records() {
    gdb_jq "$1" "$2" 'entry0
        | ((.stores[$store] // {}) | if has("patch_list") then .patch_list else null end) as $own
        | ($own // .patches // [])
        | .[] | [.title, (.description // ""), .url] | join("\u001f")'
}

# Usage: game_official_patch_records <id> <steam|gog|non_store>
# The publisher's own updates for one store's copy, one per line: title,
# version and address joined by \x1f. Only a non-store copy has any.
game_official_patch_records() {
    gdb_jq "$1" "$2" 'entry0 | (.stores[$store].official_patches // [])[]
        | [.title, .version, .url] | join("\u001f")'
}

# Usage: print_official_patch_records <records from game_official_patch_records>
# Each patch as a link with its address under it.
print_official_patch_records() {
    local title version url first=1
    while IFS=$'\x1f' read -r title version url; do
        [ -n "$url" ] || continue
        [ "$first" -eq 1 ] || echo ""
        first=0
        print_link "$title (version $version)" "$url"
    done <<< "$1"
}

# Usage: print_patch_records <records from game_patch_records>
# Each patch as a link with its address under it, then what it does.
print_patch_records() {
    local title desc url first=1
    while IFS=$'\x1f' read -r title desc url; do
        [ -n "$url" ] || continue
        [ "$first" -eq 1 ] || echo ""
        first=0
        print_link "$title" "$url"
        [ -n "$desc" ] && print_wrapped "$desc"
    done <<< "$1"
}

# Usage: print_community_patches_summary
# INSTALLATION COMPLETE's "Suggested community patches" section: the same text
# the GAME PROFILE block showed, repeated where the player will still
# see it when they go to play.
print_community_patches_summary() {
    [ -n "$PROFILE_PATCHES" ] || return 0
    print_result "${BOLD}Suggested community patches:" "$YELLOW"
    print_patch_records "$PROFILE_PATCHES"
}

# Hard stop for a game with nothing to restore (print_eax_block_error says
# why). Then the player can pick another game, or quit with status 1.
# Usage: _eax_block <id> <steam|gog> [name]
_eax_block() {
    print_eax_block_error "$1" "$2" "${3:-}"
    prompt_restart_or_quit 1
}

# Usage: _print_eax_warning <sentence> [steps]
# A warning that fits the terminal: the sentence wrapped to fit after
# "Warning: ", one line per print_warning argument, then the database's steps
# as their own paragraph, wrapped as the profile wraps database prose.
_print_eax_warning() {
    local -a lines
    mapfile -t lines < <(wrap_text $(( ${WRAP_COLUMNS:-76} - 9 )) "" "$1")
    print_warning "${lines[@]}"
    if [ -n "${2:-}" ]; then
        echo ""
        print_wrapped "$2"
    fi
}

# Usage: _eax_launcher_key
# The launcher the picked game runs from, as a database rollback_steps key,
# from the scan's pick, else what detection has found; nothing when neither
# has run or the launcher has no steps of its own.
_eax_launcher_key() {
    if [ -n "${SCANNED_LAUNCHER:-}" ]; then echo "${SCANNED_LAUNCHER,,}"
    elif [ -n "${IRORI_GAME_ID:-}" ]; then echo irori
    elif [ -n "${HEROIC_GAME_ID:-}" ]; then echo heroic
    elif [ -n "${WINE_LAUNCHER:-}" ]; then echo "${WINE_LAUNCHER,,}"
    fi
}

# Usage: _eax_rollback_steps <id> <steam|gog> [launcher key]
# This store's own rollback steps for the launcher (rollback_steps_by_launcher),
# else the store's rollback_steps, else the game's eax.fix. jq's // keeps an
# empty string, so the fallbacks test for one. Two or more steps come numbered,
# as the app numbers them; blank lines are dropped.
_eax_rollback_steps() {
    local l="${3//[^a-z]/}"
    gdb_jq "$1" "$2" \
        'entry0 | (.stores[$store].rollback_steps_by_launcher["'"$l"'"] // "") as $o
            | (.stores[$store].rollback_steps // "") as $r
            | if $o != "" then $o elif $r != "" then $r else (.eax.fix // empty) end' \
        | awk 'NF { l[++n] = $0 } END { for (i = 1; i <= n; i++) print (n > 1 ? i ". " : "") l[i] }'
}

# Usage: _eax_rollback_version <id> <steam|gog>
# The version the database says to go back to, as a sentence to follow another
# (with its leading space); nothing when it names none. The engine's
# rollback_version_sentence.
_eax_rollback_version() {
    local version
    version=$(gdb_field "$1" "$2" '.stores[$store].rollback_version // empty')
    [ -z "$version" ] || printf ' The version to go back to is %s.' "$version"
}

# Usage: _eax_irori_unpinned <steam|gog>
# Succeeds for a GOG game Irori has installed that isn't held on its build
# ("Stay on a specific version"), so its next update would undo the rollback.
_eax_irori_unpinned() {
    [ "$1" == "gog" ] && [ -n "${IRORI_GAME_ID:-}" ] && [ -n "${IRORI_ROOT:-}" ] || return 1
    [ "$(jq -r --arg id "$IRORI_GAME_ID" \
        '[.installed[]? | select(.appName == $id)][0].pinnedVersion // false' \
        "$IRORI_ROOT/stores/gog/installed.json" 2>/dev/null)" == "false" ]
}

# Usage: _warn_if_irori_unpinned <steam|gog> <name>
# After a game is found on its rollback build, says so when Irori isn't
# holding it there.
_warn_if_irori_unpinned() {
    _eax_irori_unpinned "$1" || return 0
    _print_eax_warning "${2:-This game} is on the right version, but Irori isn't keeping it there, so its next update will take EAX out again." \
        'In Irori, open Manage install, then Modify installation, and tick "Stay on a specific version".'
}

# Usage: _eax_wait_for_rollback <id> <store> <beta_branch> <rollback_builds> <acf_file|install_root> <name> <steps>
# While the store says the install is on another build than its rollback
# leads to, says so with the steps and asks "Check again?", as the prefix step
# waits for a prefix. Returns 0 once it's on the rolled-back build, 1 when the
# player stops (prompt_restart_or_quit has run), 2 when the store can't tell.
_eax_wait_for_rollback() {
    local state
    state=$(_eax_build_state "$1" "$2" "$3" "$4" "$5")
    while [ "$state" == "off" ]; do
        _print_eax_warning "The current build of ${6:-this game} has no EAX, because an update removed it.$(_eax_rollback_version "$1" "$2")" "$7"
        if ! confirm "Check again?"; then
            prompt_restart_or_quit 1
            return 1
        fi
        state=$(_eax_build_state "$1" "$2" "$3" "$4" "$5")
    done
    [ "$state" == "on" ] && return 0
    return 2
}

# Usage: block_if_not_rolled_back <id> <steam|gog> <install_folder>
# The scan's twin of confirm_continue_if_eax_impossible's rollback wait, run
# as soon as the game is picked (as block_if_eax_not_implemented is), so a
# copy on the update stops here instead of at the prefix step. A copy already
# rolled back sets ROLLBACK_CONFIRMED so that step doesn't look again; one
# whose store can't tell is left for that step's warning.
block_if_not_rolled_back() {
    [ "$SCRIPT_ACTION" == "i" ] || return
    [ -n "$1" ] && [ -n "${3:-}" ] || return
    ensure_game_database || return
    local store="steam"
    [[ "$2" == gog || "$2" == non_store ]] && store="$2"
    local beta_branch rollback_builds where
    [ "$(game_eax_gate "$1" "$store")" == "rollback" ] || return
    IFS=$'\x1f' read -r beta_branch rollback_builds < <(gdb_fields "$1" "$store" \
        '.stores[$store].beta_branch // ""' '.stores[$store].rollback_builds // [] | join(" ")')
    if [ "$store" == "gog" ]; then
        where="$3"
    elif [[ "$3" == */steamapps/common/* ]]; then
        where="${3%%/steamapps/common/*}/steamapps/appmanifest_$1.acf"
    else
        return
    fi
    _eax_wait_for_rollback "$1" "$store" "$beta_branch" "$rollback_builds" "$where" \
        "$(gdb_field "$1" "$store" .name)" \
        "$(_eax_rollback_steps "$1" "$store" "$(_eax_launcher_key)")"
    [ $? -eq 0 ] && ROLLBACK_CONFIRMED=1
    return 0
}

# Usage: _eax_build_state <id> <steam|gog> <beta_branch> <rollback_builds> <acf_file|install_root>
# Echoes "on" when the install is on the build its store's rollback leads to
# (Steam's beta branch in the appmanifest, a GOG build the database lists in
# goggame-<id>.info), "off" when the store says it's on another, "unknown"
# when it can't tell: no branch or builds in the database, or no build
# recorded (some offline installers). The engine's on_rollback_build.
_eax_build_state() {
    local id="$1" store="$2" beta_branch="$3" builds="$4" where="$5" detected b
    if [ "$store" == "gog" ]; then
        [ -n "$builds" ] && [ -n "$where" ] || { echo unknown; return; }
        detected=$(detect_gog_build_id "$where" "$id")
        [ -n "$detected" ] || { echo unknown; return; }
        for b in $builds; do
            [ "$b" == "$detected" ] && { echo on; return; }
        done
        echo off
    else
        [ -n "$beta_branch" ] && [ -n "$where" ] || { echo unknown; return; }
        [ "$(detect_steam_beta_branch "$where")" == "$beta_branch" ] && echo on || echo off
    fi
}

confirm_continue_if_eax_impossible() {
    # Usage: confirm_continue_if_eax_impossible <id> <steam|gog> [acf_file|install_root]
    # The third argument is Steam's appmanifest or the GOG install's folder,
    # where each store records the branch or build installed.
    # What happens depends on game_eax_gate: an unsupported copy stops (the
    # dead end offers "pick a different game" rather than just ending the
    # script — see prompt_restart_or_quit / the Steps 1-2 loop in
    # config-flow.sh); a built-in one only asks whether to install anyway;
    # one with a rollback waits until it's on the build that keeps EAX, and
    # warns but still offers to go on when the store can't tell which build
    # it is.
    [ "$SCRIPT_ACTION" == "i" ] || return
    [ -z "$1" ] && return

    local store="steam"
    [[ "$2" == gog || "$2" == non_store ]] && store="$2"
    local acf_file="$3"

    local gate="" beta_branch="" rollback_builds=""
    if ensure_game_database; then
        gate=$(game_eax_gate "$1" "$store")
        IFS=$'\x1f' read -r beta_branch rollback_builds < <(gdb_fields "$1" "$store" \
            '.stores[$store].beta_branch // ""' '.stores[$store].rollback_builds // [] | join(" ")')
    elif [ "$store" != "gog" ] && [ -n "${EAX_IMPOSSIBLE_FALLBACK_STEAM[$1]:-}" ]; then
        # Only ever seeds Half-Life (AppID 70), whose EAX an update removed
        # with no rollback.
        gate="unsupported"
    fi
    [ -n "$gate" ] || return

    # EAX already works without anything installed. Already asked when the
    # game was picked from the library scan; asked here for a game found
    # any other way.
    if [ "$gate" == "built_in" ]; then
        [ -n "$BUILT_IN_CONFIRMED" ] && return
        local name
        name=$(gdb_field "$1" "$store" .name)
        confirm_built_in_install "$name" || prompt_restart_or_quit 0
        return
    fi

    if [ "$gate" == "unsupported" ]; then
        _eax_block "$1" "$store" "${GAME_NAME:-}"
        return
    fi

    # Picked from the scan and already found on the rolled-back build.
    if [ -n "${ROLLBACK_CONFIRMED:-}" ]; then
        print_status "$(gdb_field "$1" "$store" .name) is on the build that keeps EAX." ""
        _warn_if_irori_unpinned "$store" "$(gdb_field "$1" "$store" .name)"
        return
    fi
    # The way back for this store, as the profile's Restore section gives it.
    local name fix
    name=$(gdb_field "$1" "$store" .name)
    fix=$(_eax_rollback_steps "$1" "$store" "$(_eax_launcher_key)")
    _eax_wait_for_rollback "$1" "$store" "$beta_branch" "$rollback_builds" "$acf_file" "$name" "$fix"
    case $? in
        0) print_status "${name:-This game} is on the build that keeps EAX." ""
           _warn_if_irori_unpinned "$store" "$name"
           return ;;
        1) return ;;
    esac

    # The store can't tell which build this is.
    _print_eax_warning "An update removed EAX from the current build of ${name:-this game}, but you can get it back.$(_eax_rollback_version "$1" "$store")" "$fix"

    if ! confirm "Continue installing anyway?" N; then
        prompt_restart_or_quit 0
        return
    fi
}
