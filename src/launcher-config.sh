# ==============================================================================
# DLL OVERRIDE VIA THE LAUNCHER (Steam launch options / Heroic env variables /
# Irori DLL overrides)
# ==============================================================================
# Step 10's "launcher" choice: instead of the Wine prefix registry, the
# WINEDLLOVERRIDES rule goes where a player would put it by hand — Steam's
# per-game launch options (userdata/<account>/config/localconfig.vdf),
# Heroic's per-game environment variables (GamesConfig/<appName>.json, key
# "enviromentOptions", Heroic's spelling), or Irori's per-game DLL overrides
# (games/<runner>/<sanitized-appname>.json, key "iroriDllOverrides"). All
# three launchers keep these files in memory and write them back themselves
# (Steam on exit, Heroic and Irori when a game's settings change), so they
# must be closed while this edits them: the script offers to close the one
# that owns the file (native or Flatpak) and reopen it afterwards, or waits
# for the player to close it.
#
# Values travel as plain strings plus two markers: __ABSENT__ (no launch
# options line, no WINEDLLOVERRIDES variable, no DLL overrides yet) and
# __NOAPP__ (the launcher has no settings entry for this game at all, e.g. a
# Steam game never launched). Changes are recorded in the manifest as
#   LAUNCHER:<steam|heroic|irori|faugus|lutris>\t<file>\t<id>\t<old value|__ABSENT__>\t<new value>

HEROIC_PROC_RE='heroic-games-launcher|com\.heroicgameslauncher\.hgl|/heroic/heroic|Heroic[^/]*\.AppImage'
# Irori as an AppImage or a Flatpak. A native one goes by its process name
# (irori_pids), since a path like ~/.config/irori in another program's
# arguments isn't Irori.
IRORI_PROC_RE='^([^ ]*/)?Irori[^/]*\.AppImage( |$)|(^|[ =])app\.irori\.Irori( |$)'

# Usage: launcher_flatpak_id <steam|heroic|irori|faugus|lutris>
launcher_flatpak_id() {
    case "$1" in
        steam) echo "com.valvesoftware.Steam" ;;
        irori) echo "app.irori.Irori" ;;
        faugus) echo "io.github.Faugus.faugus-launcher" ;;
        lutris) echo "net.lutris.Lutris" ;;
        *) echo "com.heroicgameslauncher.hgl" ;;
    esac
}

# Usage: launcher_kind <steam|heroic|irori>
# "flatpak" when the settings file being edited (OVERRIDE_FILE) belongs to the
# Flatpak copy, "native" when it belongs to a native or AppImage one, "" when
# there's no file yet. Decided by the file rather than by what's running, so a
# player with both copies only ever has the one that owns it closed.
launcher_kind() {
    [ -n "${OVERRIDE_FILE:-}" ] || return 0
    case "$OVERRIDE_FILE" in
        "$HOME/.var/app/$(launcher_flatpak_id "$1")/"*) echo "flatpak" ;;
        *) echo "native" ;;
    esac
}

# Usage: heroic_pids
# Heroic's processes, less its comet helper (GOG's overlay and achievements),
# which stays on for as long as a game runs, and Electron's helpers (--type=…),
# which can outlive Heroic itself.
heroic_pids() {
    pgrep -af "$HEROIC_PROC_RE" 2>/dev/null | awk '$2 !~ /(^|\/)comet$/ && !/ --type=/ { print $1 }'
}

# Usage: faugus_pids
# Faugus's own window and tray (python3 -m faugus.launcher, or the
# faugus-launcher script), not the process that plays one game
# (python3 -m faugus.runner, or faugus-run), which stays for as long as it runs.
faugus_pids() {
    pgrep -af 'faugus[-.]launcher|io\.github\.Faugus\.faugus-launcher' 2>/dev/null | awk '$0 !~ /faugus[-.](runner|run)/ { print $1 }'
}

# Usage: irori_pids
# Irori's own window and tray, which keeps a game's DLL overrides in memory
# and writes them back itself, so it must be closed while they're edited.
irori_pids() {
    { pgrep -x '[Ii]rori'; pgrep -f "$IRORI_PROC_RE"; } 2>/dev/null | sort -un
}

# Usage: launcher_native_pids <steam|heroic|irori|faugus>
# The launcher's processes outside any Flatpak sandbox: a sandboxed Steam is
# also a process called "steam", so a plain pgrep can't tell the two apart,
# but its cgroup can (app-flatpak-<id>-N.scope).
launcher_native_pids() {
    local pid
    while read -r pid; do
        grep -q 'app-flatpak-' "/proc/$pid/cgroup" 2>/dev/null || echo "$pid"
    done < <(case "$1" in steam) pgrep -x steam ;; irori) irori_pids ;; faugus) faugus_pids ;; *) heroic_pids ;; esac 2>/dev/null)
}

# Usage: launcher_running <steam|heroic|irori|faugus|lutris>
# Lutris reads a game's settings each time it starts the game, so it's never
# in the way and there's nothing to close.
launcher_running() {
    case "$1:$(launcher_kind "$1")" in
        lutris:*) return 1 ;;
        *:flatpak) flatpak ps --columns=application 2>/dev/null | grep -qx "$(launcher_flatpak_id "$1")" ;;
        *:native) [ -n "$(launcher_native_pids "$1")" ] ;;
        steam:) pgrep -x steam >/dev/null 2>&1 ;;
        heroic:) [ -n "$(heroic_pids)" ] ;;
        irori:) [ -n "$(irori_pids)" ] ;;
        faugus:) [ -n "$(faugus_pids)" ] ;;
        *) return 1 ;;
    esac
}

# Usage: launcher_label <steam|heroic|irori|faugus|lutris>
launcher_label() {
    case "$1" in
        steam) echo "Steam" ;;
        irori) echo "Irori" ;;
        faugus) echo "Faugus" ;;
        lutris) echo "Lutris" ;;
        *) echo "Heroic" ;;
    esac
}

# Usage: launcher_launch_cmd <steam|heroic|irori|faugus|lutris>
# How to start the launcher again the way it's running now, as \x1f-separated
# words: "flatpak run <id>", the AppImage it was started from, or the command
# on PATH. Prints nothing when there's no way to tell, and then the script
# doesn't offer to close it.
launcher_launch_cmd() {
    local pid appimage=""
    if [ "$(launcher_kind "$1")" == "flatpak" ]; then
        command -v flatpak >/dev/null 2>&1 && printf 'flatpak\x1frun\x1f%s' "$(launcher_flatpak_id "$1")"
        return 0
    fi
    for pid in $(launcher_native_pids "$1"); do
        appimage="$( { tr '\0' '\n' < "/proc/$pid/environ"; } 2>/dev/null | sed -n 's/^APPIMAGE=//p' | head -n 1)"
        [ -n "$appimage" ] && break
    done
    if [ -n "$appimage" ] && [ -x "$appimage" ]; then printf '%s' "$appimage"
    elif command -v "${1/faugus/faugus-launcher}" >/dev/null 2>&1; then printf '%s' "${1/faugus/faugus-launcher}"
    fi
}

# Usage: launcher_game_running <steam|heroic|irori|faugus|lutris>
# True while a game started from the launcher is still running, since closing
# the launcher would quit it. Steam starts every game through its "reaper
# SteamLaunch" process; Heroic's, Irori's and Faugus's games run as Wine/Proton
# descendants of it.
launcher_game_running() {
    if [ "$1" == "steam" ]; then
        pgrep -f 'reaper SteamLaunch' >/dev/null 2>&1
        return
    fi
    [ "$1" == "lutris" ] && return 1
    local roots
    # The processes a game would sit under: Heroic's, Irori's, or Faugus's
    # window and the runner it leaves behind after a game closes (which isn't a
    # game itself).
    if [ "$1" == "faugus" ]; then roots="$(pgrep -f 'faugus[-.](launcher|runner|run)' 2>/dev/null | tr '\n' ' ')"
    elif [ "$1" == "irori" ]; then roots="$(irori_pids | tr '\n' ' ')"
    else roots="$(heroic_pids | tr '\n' ' ')"; fi
    [ -n "$roots" ] || return 1
    # This script's own processes are left out: a command line that happens
    # to mention the launcher, or this check's own pattern, isn't a game.
    ps -eo pid=,ppid=,args= 2>/dev/null | awk -v roots="$roots" -v self="$$" '
        function ours(x) { for (; x > 1; x = ppid[x]) if (x == self) return 1; return 0 }
        { p = $1; ppid[p] = $2; $1 = ""; $2 = ""; args[p] = $0 }
        END {
            n = split(roots, r, " "); for (i = 1; i <= n; i++) if (!ours(r[i])) heroic[r[i]] = 1
            for (p in args) {
                if (ours(p)) continue
                if (args[p] !~ /wine|proton|\.exe/) continue
                for (a = ppid[p]; a > 1; a = ppid[a]) if (a in heroic) { found = 1; break }
                if (found) break
            }
            exit !found
        }'
}

# Usage: _close_launcher_and_wait <steam|heroic|irori> <seconds>
# Asks the launcher to quit, then waits for it to be gone. Runs behind
# run_with_spinner. Steam's own -shutdown hands the request to the running
# Steam, which saves and exits; Heroic and Irori have no such switch, but they
# save a game's settings the moment they change, so stopping them loses nothing.
_close_launcher_and_wait() {
    local kind waited=0 pid
    kind="$(launcher_kind "$1")"
    case "$1:$kind" in
        steam:flatpak) timeout 20 flatpak run com.valvesoftware.Steam -shutdown & ;;
        steam:*) timeout 20 steam -shutdown & ;;
        heroic:flatpak|irori:flatpak|faugus:flatpak) flatpak kill "$(launcher_flatpak_id "$1")" ;;
        heroic:*|faugus:*)
            for pid in $(launcher_native_pids "$1"); do
                tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null | grep -q -- '--type=' || kill -TERM "$pid" 2>/dev/null
            done ;;
        irori:*)
            # No "--type=" filter: Irori is a single native gpui process, not
            # Electron with a renderer child per window.
            for pid in $(launcher_native_pids irori); do
                kill -TERM "$pid" 2>/dev/null
            done ;;
    esac
    while launcher_running "$1"; do
        [ "$waited" -ge "$2" ] && return 1
        sleep 1; waited=$(( waited + 1 ))
    done
}

# What the launcher-closing messages say is being changed: the DLL override
# (install and uninstall), or "dsoal_log" for the DSOAL logging utility.
LAUNCHER_CHANGE=""

# Usage: launcher_change_text <add|remove> <short|where>
# The change, for the launcher-closing messages: "add the override" (short,
# for the question) or "add the DLL override to" (where, followed by
# launcher_override_where), or the DSOAL logging equivalents.
launcher_change_text() {
    if [ "$LAUNCHER_CHANGE" == "dsoal_log" ]; then
        local onoff="on"; [ "$1" == "remove" ] && onoff="off"
        if [ "$2" == "where" ]; then echo "turn ${onoff} sound logging in"; else echo "turn sound logging ${onoff}"; fi
    elif [ "$2" == "where" ]; then
        if [ "$1" == "remove" ]; then echo "remove the DLL override from"; else echo "add the DLL override to"; fi
    else
        echo "$1 the override"
    fi
}

# Usage: print_launcher_open <steam|heroic|irori> <add|remove>
# The problem and what it's holding up: the launcher is running, so the
# change can't be made yet. Wrapped at the script's 76 columns, since the
# game name's length varies.
print_launcher_open() {
    local label text
    label="$(launcher_label "$1")"
    text="${label} is running, so the script can't $(launcher_change_text "$2" where) $(launcher_override_where)."
    echo -e "\n${YELLOW}$(printf '%s' "$text" | fold -s -w 76 | sed 's/ $//')${NC}"
}

# Usage: offer_close_launcher <steam|heroic|irori> <add|remove>
# When the launcher can safely be closed and started again, offers to do it.
# Returns 0 once it's closed (and queues it in LAUNCHERS_TO_REOPEN), 1 if the
# player has to close it themselves. Sets LAUNCHER_CLOSE_ASKED to 1 when it
# showed the "is open" message and asked, and LAUNCHER_CLOSE_DECLINED to 1
# when the player said No, which means skip the override rather than close it
# themselves.
offer_close_launcher() {
    local label cmd
    LAUNCHER_CLOSE_ASKED=0; LAUNCHER_CLOSE_DECLINED=0
    label="$(launcher_label "$1")"
    if launcher_game_running "$1"; then
        print_note "A game is running from ${label}, so the script can't close ${label} for you."
        return 1
    fi
    cmd="$(launcher_launch_cmd "$1")"
    [ -n "$cmd" ] || return 1
    print_launcher_open "$1" "$2"
    LAUNCHER_CLOSE_ASKED=1
    confirm_countdown "Close ${label}, $(launcher_change_text "$2" short), then reopen ${label}?" Y 25 || { LAUNCHER_CLOSE_DECLINED=1; return 1; }
    [ "$CONFIRM_TIMED_OUT" -eq 1 ] && print_status "No answer after 25 seconds, so closing ${label}."
    if run_with_spinner "Waiting for ${label} to close..." "$EAX_LOG_FILE" _close_launcher_and_wait "$1" 30; then
        log_cmd "closed $1 ($(launcher_kind "$1")); will reopen with: ${cmd//$'\x1f'/ }"
        LAUNCHERS_TO_REOPEN+=("${label}"$'\x1f'"${cmd}")
        print_status "Closed ${label}." ""
        return 0
    fi
    print_warning_arrow "${label} didn't close in time."
    return 1
}

# Usage: reopen_launchers
# Starts every launcher offer_close_launcher closed, detached from this
# terminal so it keeps running after the script ends.
LAUNCHERS_TO_REOPEN=()
reopen_launchers() {
    local entry label
    local -a cmd
    for entry in "${LAUNCHERS_TO_REOPEN[@]}"; do
        label="${entry%%$'\x1f'*}"
        IFS=$'\x1f' read -r -a cmd <<< "${entry#*$'\x1f'}"
        # A launcher left holding the install's lock would hold it until it quits.
        if ( [ -z "${MANIFEST_LOCK_FD:-}" ] || exec {MANIFEST_LOCK_FD}<&-
             setsid -f "${cmd[@]}" >/dev/null 2>&1 </dev/null ); then
            print_status "Reopened ${label}." "$GREEN"
        else
            print_warning_arrow "Couldn't reopen ${label}, so you'll need to start it yourself."
        fi
    done
    LAUNCHERS_TO_REOPEN=()
}

# The DLLs the install overrides: its own, then the game profile's.
override_dlls() {
    echo "${PRIMARY_DLL_NAME}${EXTRA_DLL_OVERRIDES:+,$EXTRA_DLL_OVERRIDES}"
}

# Usage: merge_dll_override <WINEDLLOVERRIDES value> <dll[,dll...]>
# Adds "<dll>=n,b" to a ;-separated override list, dropping any earlier rule
# for the same DLL (including from grouped "a,b=mode" entries) and leaving
# every other rule as it was.
merge_dll_override() {
    local list="$1" dll="${2,,}" entry names mode name name_l kept out=""
    local -a entries parts
    # "dsound,winmm" adds a rule for each, kept apart so uninstall finds its own.
    if [[ "$dll" == *,* ]]; then
        merge_dll_override "$(merge_dll_override "$list" "${dll%%,*}")" "${dll#*,}"
        return
    fi
    dll="${dll%.dll}"
    IFS=';' read -ra entries <<< "$list"
    for entry in "${entries[@]}"; do
        [ -n "$entry" ] || continue
        if [[ "$entry" == *=* ]]; then names="${entry%%=*}"; mode="=${entry#*=}"; else names="$entry"; mode=""; fi
        kept=""
        IFS=',' read -ra parts <<< "$names"
        for name in "${parts[@]}"; do
            name_l="${name,,}"; [ -n "$name" ] && [ "${name_l%.dll}" != "$dll" ] && kept+="${kept:+,}$name"
        done
        [ -n "$kept" ] && out+="${out:+;}$kept$mode"
    done
    echo "${out:+$out;}$dll=n,b"
}

# Usage: launch_options_with_override <Steam launch options> <dll>
# Returns the launch options with the override added, keeping everything
# else the player had: an existing WINEDLLOVERRIDES is merged into, other
# variables and arguments stay put, and %command% is added if missing.
launch_options_with_override() {
    local opts="$1" dll="$2" re current merged
    re='(^|[[:space:]])WINEDLLOVERRIDES=("([^"]*)"|'"'"'([^'"'"']*)'"'"'|([^[:space:]]*))'
    if [[ "$opts" =~ $re ]]; then
        current="${BASH_REMATCH[3]}${BASH_REMATCH[4]}${BASH_REMATCH[5]}"
        merged="$(merge_dll_override "$current" "$dll")"
        # Cut and rejoin rather than ${opts/pattern/replacement}: bash 5.2 reads
        # an & in the replacement as "the matched text".
        local before="${opts%%"${BASH_REMATCH[0]}"*}" after="${opts#*"${BASH_REMATCH[0]}"}"
        echo "${before}${BASH_REMATCH[1]}WINEDLLOVERRIDES=\"$merged\"${after}"
    else
        merged="$(merge_dll_override "" "$dll")"
        if [[ "$opts" == *%command%* ]]; then
            echo "WINEDLLOVERRIDES=\"$merged\" $opts"
        elif [ -z "${opts//[[:space:]]/}" ]; then
            echo "WINEDLLOVERRIDES=\"$merged\" %command%"
        else
            echo "WINEDLLOVERRIDES=\"$merged\" %command% $opts"
        fi
    fi
}

# Usage: launcher_value_without_override <value> <dll> <steam|heroic|irori>
# The value with the install's own <dll>=n,b taken back out, spelled as a
# manifest spells an old value. Returns 1 when that exact entry isn't there.
# For Steam <value> is the whole launch options, else just the override list.
launcher_value_without_override() {
    local value="$1" ours="$2=n,b" list="$1" re match="" lead="" entry rest="" found=0 out
    local -a entries
    if [ "$3" == "steam" ]; then
        re='(^|[[:space:]])WINEDLLOVERRIDES=("([^"]*)"|'"'"'([^'"'"']*)'"'"'|([^[:space:]]*))'
        [[ "$value" =~ $re ]] || return 1
        match="${BASH_REMATCH[0]}"; lead="${BASH_REMATCH[1]}"
        list="${BASH_REMATCH[3]}${BASH_REMATCH[4]}${BASH_REMATCH[5]}"
    fi
    IFS=';' read -ra entries <<< "$list"
    for entry in "${entries[@]}"; do
        [ -n "$entry" ] || continue
        if [ "$entry" == "$ours" ]; then found=1; else rest+="${rest:+;}$entry"; fi
    done
    [ "$found" -eq 1 ] || return 1
    if [ -z "$match" ]; then out="$rest"
    elif [ -z "$rest" ]; then out="$(launch_options_without_env "$value" WINEDLLOVERRIDES)"
    else out="${value%%"$match"*}${lead}WINEDLLOVERRIDES=\"$rest\"${value#*"$match"}"; fi
    [[ -z "$out" || "$out" == "%command%" ]] && out="__ABSENT__"
    printf '%s\n' "$out"
}

# Usage: launch_options_without_dsoal_log <Steam launch options>
# The launch options with any DSOAL_LOGLEVEL=… / DSOAL_LOGFILE=… and
# ALSOFT_LOGLEVEL=… / ALSOFT_LOGFILE=… removed (bare, "…" or '…' values),
# everything else left as it was. The two engines' logging variables are
# always set and removed together.
launch_options_without_dsoal_log() {
    local opts="$1" re
    re='(^|[[:space:]]+)(DSOAL|ALSOFT)_LOG(LEVEL|FILE)=("[^"]*"|'"'"'[^'"'"']*'"'"'|[^[:space:]]*)'
    while [[ "$opts" =~ $re ]]; do
        opts="${opts/"${BASH_REMATCH[0]}"/}"
    done
    echo "${opts#"${opts%%[![:space:]]*}"}"
}

# Usage: launch_options_with_log_vars <Steam launch options> <VAR=value ...>
# Returns the launch options with the given logging variables placed right
# before %command% (replacing any already there), adding %command% the same
# way launch_options_with_override does when it's missing.
launch_options_with_log_vars() {
    local opts vars="$2"
    opts="$(launch_options_without_dsoal_log "$1")"
    if [[ "$opts" == *%command%* ]]; then
        local before="${opts%%'%command%'*}" after="${opts#*'%command%'}"
        echo "${before}${vars} %command%${after}"
    elif [ -z "${opts//[[:space:]]/}" ]; then
        echo "$vars %command%"
    else
        echo "$vars %command% $opts"
    fi
}

# The limit_cpu_threads tweak: Wine shows the game 8 CPU threads, for an old
# engine that crashes or hangs on more. Only offered on a PC with more than 8.
CPU_LIMIT_VAR="WINE_CPU_TOPOLOGY"
CPU_LIMIT_VALUE="8:0,1,2,3,4,5,6,7"

# Usage: cpu_thread_count
cpu_thread_count() { nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1; }

# Usage: launch_options_without_env <Steam launch options> <VAR>
# The launch options with any <VAR>=… removed (bare, "…" or '…' values).
launch_options_without_env() {
    local opts="$1" re
    re='(^|[[:space:]]+)'"$2"'=("[^"]*"|'"'"'[^'"'"']*'"'"'|[^[:space:]]*)'
    while [[ "$opts" =~ $re ]]; do
        opts="${opts/"${BASH_REMATCH[0]}"/}"
    done
    echo "${opts#"${opts%%[![:space:]]*}"}"
}

# Usage: launch_options_with_env <Steam launch options> <VAR> <value>
# <VAR>=<value> right before %command% (replacing one already there), adding
# %command% the way launch_options_with_override does when it's missing.
launch_options_with_env() {
    local opts var="$2=$3"
    opts="$(launch_options_without_env "$1" "$2")"
    if [[ "$opts" == *%command%* ]]; then
        local before="${opts%%'%command%'*}" after="${opts#*'%command%'}"
        echo "${before}${var} %command%${after}"
    elif [ -z "${opts//[[:space:]]/}" ]; then
        echo "$var %command%"
    else
        echo "$var %command% $opts"
    fi
}

# Usage: launch_options_with_dsoal_log <Steam launch options> <level> <log file>
# DSOAL's logging variables only; the other engine's are dropped.
launch_options_with_dsoal_log() {
    launch_options_with_log_vars "$1" "DSOAL_LOGLEVEL=$2 DSOAL_LOGFILE=\"$3\""
}

# Usage: launch_options_with_sound_log <Steam launch options> <DSOAL level> <DSOAL log file> <OpenAL Soft level> <OpenAL Soft log file>
# DSOAL's and OpenAL Soft's logging variables together. A DSOAL level of ""
# leaves DSOAL's out, for a game that uses OpenAL Soft alone.
launch_options_with_sound_log() {
    local vars=""
    [ -n "$2" ] && vars="DSOAL_LOGLEVEL=$2 DSOAL_LOGFILE=\"$3\" "
    launch_options_with_log_vars "$1" "${vars}ALSOFT_LOGLEVEL=$4 ALSOFT_LOGFILE=\"$5\""
}

# Usage: launch_options_log_value <Steam launch options> <DSOAL|ALSOFT> <LEVEL|FILE>
# The value of DSOAL_LOGLEVEL, ALSOFT_LOGFILE, etc. in the launch options, or
# nothing when it isn't there.
launch_options_log_value() {
    local re='(^|[[:space:]])'"$2"'_LOG'"$3"'=("([^"]*)"|'"'"'([^'"'"']*)'"'"'|([^[:space:]]*))'
    [[ "$1" =~ $re ]] && echo "${BASH_REMATCH[3]}${BASH_REMATCH[4]}${BASH_REMATCH[5]}"
    return 0
}

# Usage: launch_options_dsoal_log_value <Steam launch options> <LEVEL|FILE>
launch_options_dsoal_log_value() { launch_options_log_value "$1" DSOAL "$2"; }

# Usage: dsoal_log_path_for_wine <folder>
# The Windows path DSOAL_LOGFILE needs for dsoal.log in <folder>: Wine maps
# Z: to /, and accepts forward slashes. Absolute, so the log lands in that
# folder whichever directory the launcher starts the game in.
dsoal_log_path_for_wine() { echo "Z:$1/dsoal.log"; }

# Usage: alsoft_log_path_for_wine <folder>
# The same for ALSOFT_LOGFILE: openal.log in <folder>.
alsoft_log_path_for_wine() { echo "Z:$1/openal.log"; }

# Usage: dsoal_log_path_for_linux <DSOAL_LOGFILE or ALSOFT_LOGFILE value>
# Where a log file value points on this machine: a Z: path maps back to
# /, and a bare name (as typed by hand) sits in the game folder, the folder
# Steam starts the game in.
dsoal_log_path_for_linux() {
    local p="${1//\\//}"
    case "$p" in
        [Zz]:/*) echo "${p:2}" ;;
        [A-Za-z]:*) echo "$p" ;;
        *) echo "$GAME_DIR/$p" ;;
    esac
}

# Usage: steam_localconfig_for_app <appid>
# The localconfig.vdf (across native/Flatpak Steam and every account) that has
# a settings block for the game; if more than one account does, the one
# changed most recently. Prints nothing if none does.
steam_localconfig_for_app() {
    local appid="$1" label root f best="" best_t=0 t
    local -a roots=()
    # A non-Steam shortcut (its appid has the top bit set) keeps its launch
    # options in shortcuts.vdf.
    local name="localconfig.vdf"
    (( appid > 2147483647 )) && name="shortcuts.vdf"
    [ -n "${STEAM_DIR:-}" ] && roots+=("$STEAM_DIR")
    while IFS=$'\t' read -r label root; do roots+=("$root"); done < <(steam_roots)
    for root in "${roots[@]}"; do
        for f in "$root"/userdata/*/config/"$name"; do
            [ -f "$f" ] || continue
            [ "$(vdf_get_launch_options "$f" "$appid")" == "__NOAPP__" ] && continue
            t="$(stat -c %Y "$f" 2>/dev/null || echo 0)"
            if [ "$t" -gt "$best_t" ] || [ -z "$best" ]; then best="$f"; best_t="$t"; fi
        done
    done
    echo "$best"
}

# Shared awk preamble: tracks the VDF key path so only the game's own block
# under UserLocalConfigStore/Software/Valve/Steam/apps is ever touched (the file
# has other "apps" blocks elsewhere).
_VDF_AWK_PATH='
    function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
    function in_app() {
        return depth == 6 && tolower(stack[1]) == "userlocalconfigstore" && tolower(stack[2]) == "software" \
            && tolower(stack[3]) == "valve" && tolower(stack[4]) == "steam" && tolower(stack[5]) == "apps" \
            && stack[6] == appid
    }
'

# Usage: vdf_get_launch_options <localconfig.vdf> <appid>
# For a shortcuts.vdf, its own format is read instead.
# Prints the game's LaunchOptions (unescaped), __ABSENT__ if its block has
# none, or __NOAPP__ if there's no block for it. VDF escapes \" \\ \n \t and
# \r inside values; those are undone in bash rather than awk, whose backslash
# handling in gsub differs between gawk and mawk.
vdf_get_launch_options() {
    local raw
    if [[ "$1" == */shortcuts.vdf ]]; then
        shortcut_get_launch_options "$@"
        return
    fi
    raw="$(vdf_get_raw_launch_options "$@")"
    case "$raw" in
        __ABSENT__|__NOAPP__) echo "$raw"; return ;;
    esac
    raw="${raw//\\\\/$'\001'}"
    raw="${raw//\\\"/\"}"
    raw="${raw//\\n/$'\n'}"
    raw="${raw//\\t/$'\t'}"
    raw="${raw//\\r/$'\r'}"
    printf '%s\n' "${raw//$'\001'/\\}"
}

vdf_get_raw_launch_options() {
    LC_ALL=C awk -v appid="$2" "$_VDF_AWK_PATH"'
        { line = trim($0) }
        line == "{" { depth++; stack[depth] = pending; if (in_app()) seen = 1; next }
        line == "}" { depth--; next }
        line ~ /^"[^"]*"$/ { pending = substr(line, 2, length(line) - 2); next }
        in_app() && tolower(line) ~ /^"launchoptions"[ \t]/ {
            v = trim(substr(line, length("\"LaunchOptions\"") + 1))
            print substr(v, 2, length(v) - 2); found = 1; exit
        }
        END { if (!found) print (seen ? "__ABSENT__" : "__NOAPP__") }
    ' "$1"
}

# Usage: vdf_set_launch_options <localconfig.vdf> <appid> <value|__DELETE__>
# Replaces the game's LaunchOptions line, adds one at the end of its block, or
# (with __DELETE__) removes it. Everything else in the file stays byte for byte.
# The value is passed through the environment, not awk -v, so its backslashes
# reach awk untouched; it's escaped for VDF in bash first.
vdf_set_launch_options() {
    local file="$1" value="$3" tmp
    if [[ "$file" == */shortcuts.vdf ]]; then
        shortcut_set_launch_options "$@"
        return
    fi
    if [ "$value" != "__DELETE__" ]; then
        value="${value//\\/\\\\}"
        value="${value//\"/\\\"}"
        value="${value//$'\n'/\\n}"
        value="${value//$'\t'/\\t}"
        value="${value//$'\r'/\\r}"
    fi
    tmp="$(mktemp "$(dirname "$file")/.eax-restore-vdf.XXXXXX" 2>/dev/null)" || return 1
    VDF_VALUE="$value" LC_ALL=C awk -v appid="$2" "$_VDF_AWK_PATH"'
        function entry_line(indent) { return indent "\"LaunchOptions\"\t\t\"" ENVIRON["VDF_VALUE"] "\"" }
        BEGIN { del = (ENVIRON["VDF_VALUE"] == "__DELETE__") }
        {
            raw = $0; line = trim($0)
            if (line == "{") { depth++; stack[depth] = pending; print raw; next }
            if (line == "}") {
                if (in_app() && !done && !del) { print entry_line(child_indent); done = 1 }
                depth--; print raw; next
            }
            if (line ~ /^"[^"]*"$/) { pending = substr(line, 2, length(line) - 2) }
            if (in_app()) {
                if (child_indent == "") { match(raw, /^[ \t]*/); child_indent = substr(raw, 1, RLENGTH) }
                if (tolower(line) ~ /^"launchoptions"[ \t]/) {
                    done = 1
                    if (del) next
                    match(raw, /^[ \t]*/); print entry_line(substr(raw, 1, RLENGTH)); next
                }
            }
            print raw
        }
    ' "$file" > "$tmp" || { rm -f "$tmp"; return 1; }
    swap_in "$tmp" "$file"
}

# Usage: shortcut_get_launch_options <shortcuts.vdf> <appid>
# As vdf_get_launch_options. Steam writes empty launch options for a shortcut
# without any, so those count as absent.
shortcut_get_launch_options() {
    local id at len
    while IFS=$'\x1f' read -r id _ _ at len _; do
        [ "$id" == "$2" ] || continue
        if (( len == 0 )); then echo "__ABSENT__"; return; fi
        tail -c +"$((at + 1))" "$1" | head -c "$len"; echo
        return
    done < <(shortcuts_vdf_entries "$1")
    echo "__NOAPP__"
}

# Usage: shortcut_set_launch_options <shortcuts.vdf> <appid> <value|__DELETE__>
# Splices the value into the entry; every other byte stays as it was.
shortcut_set_launch_options() {
    local file="$1" value="$3" tmp id at len end
    [ "$value" == "__DELETE__" ] && value=""
    while IFS=$'\x1f' read -r id _ _ at len end; do
        [ "$id" == "$2" ] || continue
        tmp="$(mktemp "$(dirname "$file")/.eax-restore-vdf.XXXXXX" 2>/dev/null)" || return 1
        if (( at >= 0 )); then
            { head -c "$at" "$file"; printf '%s' "$value"; tail -c +"$((at + len + 1))" "$file"; } > "$tmp"
        else
            { head -c "$end" "$file"; printf '\1LaunchOptions\0%s\0' "$value"; tail -c +"$((end + 1))" "$file"; } > "$tmp"
        fi || { rm -f "$tmp"; return 1; }
        swap_in "$tmp" "$file"
        return
    done < <(shortcuts_vdf_entries "$file")
    return 1
}

# Usage: heroic_get_env <GamesConfig file> <appName> <variable>
# Prints the game's value for an environment variable, __ABSENT__, or
# __NOAPP__ when the file or the game's settings are missing.
heroic_get_env() {
    [ -f "$1" ] || { echo "__NOAPP__"; return; }
    jq -r --arg a "$2" --arg k "$3" '
        if (type == "object") and has($a) and (.[$a] | type == "object") then
            ([(.[$a].enviromentOptions // [])[] | select(.key == $k) | .value] | first) // "__ABSENT__"
        else "__NOAPP__" end' "$1" 2>/dev/null || echo "__NOAPP__"
}

# Usage: heroic_set_env <GamesConfig file> <appName> <variable> <value|__DELETE__>
heroic_set_env() {
    local file="$1" tmp out
    tmp="$(mktemp "$(dirname "$file")/.eax-restore-heroic.XXXXXX" 2>/dev/null)" || return 1
    # Heroic writes its files without a trailing newline; $(...) drops jq's so
    # an untouched round trip stays byte-identical.
    out="$(jq --arg a "$2" --arg k "$3" --arg v "$4" '
        .[$a].enviromentOptions = ((.[$a].enviromentOptions // [])
            | if $v == "__DELETE__" then map(select(.key != $k))
              elif any(.[]; .key == $k) then map(if .key == $k then .value = $v else . end)
              else . + [{ key: $k, value: $v }] end)' "$file" 2>/dev/null)" \
        || { rm -f "$tmp"; return 1; }
    printf '%s' "$out" > "$tmp" || { rm -f "$tmp"; return 1; }
    swap_in "$tmp" "$file"
}

# Usage: heroic_get_override <GamesConfig file> <appName>
# Usage: heroic_set_override <GamesConfig file> <appName> <value|__DELETE__>
# The game's WINEDLLOVERRIDES variable.
heroic_get_override() { heroic_get_env "$1" "$2" WINEDLLOVERRIDES; }
heroic_set_override() { heroic_set_env "$1" "$2" WINEDLLOVERRIDES "$3"; }

# Usage: faugus_get_env <games.json> <gameid> <variable>
# Prints the game's value for a NAME=value line in its launch arguments (one
# per line, put in front of the command Faugus runs, so each is an
# environment variable for the game), __ABSENT__, or __NOAPP__ when the file
# or the game is missing. The text after the exe (game_arguments) is never read.
faugus_get_env() {
    [ -f "$1" ] || { echo "__NOAPP__"; return; }
    jq -r --arg g "$2" --arg k "$3" '
        def games: if type == "array" then .[] elif type == "object" then .[] else empty end;
        [games | select(type == "object" and .gameid == $g)] | first as $game
        | if $game == null then "__NOAPP__" else
            ((($game.launch_arguments | if type == "string" then . else "" end) | split("\n"))
              | map(gsub("^\\s+|\\s+$"; "")) | map(select(startswith($k + "="))) | first) as $l
            | if $l == null then "__ABSENT__"
              else ($l | ltrimstr($k + "=")) | if test("^(\".*\"|\u0027.*\u0027)$") then .[1:-1] else . end end
          end' "$1" 2>/dev/null || echo "__NOAPP__"
}

# Usage: faugus_set_env <games.json> <gameid> <variable> <value|__DELETE__>
# Sets the variable's line (added at the end when it isn't there; quoted when
# the value has a space or a ;) or takes every line for it out. The game's
# other lines stay as they were. The file is written back the way Faugus
# writes it: four-space indents and no trailing newline.
faugus_set_env() {
    local file="$1" tmp out
    [ "$(faugus_get_env "$1" "$2" "$3")" == "__NOAPP__" ] && return 1
    tmp="$(mktemp "$(dirname "$file")/.eax-restore-faugus.XXXXXX" 2>/dev/null)" || return 1
    out="$(jq --indent 4 --arg g "$2" --arg k "$3" --arg v "$4" '
        def isvar: gsub("^\\s+"; "") | startswith($k + "=");
        def lines: (.launch_arguments // "") | if type == "string" then . else error("not text") end
            | if . == "" then [] else split("\n") | if last == "" then .[:-1] else . end end;
        def edit:
            if $v == "__DELETE__" then map(select(isvar | not))
            else (if ($v | test("[; \t]")) then $k + "=\"" + $v + "\"" else $k + "=" + $v end) as $new
                | ([range(0; length) as $i | select(.[$i] | isvar) | $i] | first) as $at
                | if $at == null then . + [$new]
                  else to_entries | map(select(.key == $at or (.value | isvar | not)) | if .key == $at then $new else .value end) end
            end;
        def upd: if type == "object" and .gameid == $g then .launch_arguments = (lines | edit | join("\n")) else . end;
        if type == "array" then map(upd) elif type == "object" then map_values(upd) else error("not games") end' "$file" 2>/dev/null)" \
        || { rm -f "$tmp"; return 1; }
    printf '%s' "$out" > "$tmp" || { rm -f "$tmp"; return 1; }
    swap_in "$tmp" "$file"
}

# The Lutris game file's DLL overrides table, awk because the file's text is
# edited in place (Lutris's key order and everything else in it stays as it
# was). `wine:` then `overrides:` hold one `<dll>: <mode>` line each; the
# value goes in and out as a WINEDLLOVERRIDES list (dsound=n,b;openal32=n,b).
# A layout it doesn't edit (a flow map with entries in it) is an error.
# P and K name the table (wine/overrides for DLL overrides, system/env for the
# environment). Modes: get | set (LUTRIS_VAL is the list, empty to take the
# table out) | envget | envset (LUTRIS_VAR, LUTRIS_VAL, LUTRIS_DEL=1 to remove).
LUTRIS_AWK='
function ind(s) { match(s, /^ */); return RLENGTH }
function blank(s) { return s ~ /^[ \t]*(#.*)?$/ }
function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
function unq(v,   c, m) {
    v = trim(v); m = length(v)
    if (m >= 2) {
        c = substr(v, 1, 1)
        if (c == "\047" && substr(v, m, 1) == c) { v = substr(v, 2, m - 2); gsub("\047\047", "\047", v); return v }
        if (c == "\"" && substr(v, m, 1) == c) return substr(v, 2, m - 2)
    }
    return v
}
function kv(line, key, i,   rest) {
    if (ind(line) != i) return 0
    rest = substr(line, i + 1)
    if (substr(rest, 1, length(key) + 1) != key ":") return 0
    rest = substr(rest, length(key) + 2)
    if (rest != "" && rest !~ /^[ \t]/) return 0
    KV = trim(rest)
    return 1
}
function bend(at,   base, e, i) {
    base = ind(L[at]); e = at + 1; i = at + 1
    while (i <= n) {
        if (blank(L[i])) { i++; continue }
        if (ind(L[i]) <= base) break
        i++; e = i
    }
    return e
}
function locate(   i, e, child, j) {
    W = 0; O = 0
    for (i = 1; i <= n; i++) if (kv(L[i], P, 0)) { W = i; break }
    if (!W) return
    e = bend(W); child = -1
    for (j = W + 1; j < e; j++) if (!blank(L[j])) { child = ind(L[j]); break }
    if (child < 0) return
    for (j = W + 1; j < e; j++) if (kv(L[j], K, child)) { O = j; break }
}
function readtable(at,   e, j, t, p) {
    kv(L[at], K, ind(L[at]))
    if (!(KV == "" || KV == "null" || KV == "~" || KV == "{}")) return 0
    e = bend(at); np = 0
    for (j = at + 1; j < e; j++) {
        if (blank(L[j])) continue
        t = trim(L[j]); p = index(t, ":")
        if (!p) return 0
        np++; PD[np] = unq(substr(t, 1, p - 1)); PM[np] = unq(substr(t, p + 1)); PR[np] = t
        if (P == "wine") PD[np] = tolower(PD[np])
    }
    return 1
}
function parse(list,   rules, nr, r, p, nm, nn, k, d, j) {
    nv = 0; nr = split(list, rules, ";")
    for (r = 1; r <= nr; r++) {
        if (rules[r] == "") continue
        p = index(rules[r], "="); if (!p) continue
        nn = split(substr(rules[r], 1, p - 1), nm, ",")
        for (k = 1; k <= nn; k++) {
            if (nm[k] == "") continue
            d = tolower(nm[k]); sub(/\.dll$/, "", d)
            for (j = 1; j <= nv; j++) if (VD[j] == d) { for (; j < nv; j++) { VD[j] = VD[j + 1]; VM[j] = VM[j + 1] } nv--; break }
            nv++; VD[nv] = d; VM[nv] = substr(rules[r], p + 1); VR[nv] = d ": " VM[nv]
        }
    }
}
function pad(c,   s) { s = ""; while (c-- > 0) s = s " "; return s }
function table(child,   i) {
    ntl = 0; TL[++ntl] = pad(child) K ":"
    for (i = 1; i <= nv; i++) TL[++ntl] = pad(child + 2) VR[i]
}
function repl(a, b,   i, m, T) {
    m = 0
    for (i = 1; i < a; i++) T[++m] = L[i]
    for (i = 1; i <= ntl; i++) T[++m] = TL[i]
    for (i = b; i <= n; i++) T[++m] = L[i]
    for (i = 1; i <= m; i++) L[i] = T[i]
    for (i = m + 1; i <= n; i++) delete L[i]
    n = m
}
function fail() { exit 1 }
function NEWLINE(   v) { v = ENVIRON["LUTRIS_VAL"]; gsub("\047", "\047\047", v); return ENVIRON["LUTRIS_VAR"] ": \047" v "\047" }
{ L[++n] = $0 }
END {
    locate()
    if (mode == "envget") {
        if (!O) { print "__ABSENT__"; exit }
        if (!readtable(O)) { print "__NOAPP__"; exit }
        for (i = 1; i <= np; i++) if (PD[i] == ENVIRON["LUTRIS_VAR"]) { print PM[i]; exit }
        print "__ABSENT__"; exit
    }
    if (mode == "get") {
        if (!O) { print "__ABSENT__"; exit }
        if (!readtable(O)) { print "__NOAPP__"; exit }
        if (np == 0) { print "__ABSENT__"; exit }
        for (i = 1; i <= np; i++) printf "%s%s=%s", (i > 1 ? ";" : ""), PD[i], PM[i]
        print ""; exit
    }
    if (mode == "envset") {
        # The other entries keep their text; the variable is replaced where it
        # was (a repeat is dropped) or added last, as a quoted string.
        var = ENVIRON["LUTRIS_VAR"]; nv = 0; seen = 0
        if (O && !readtable(O)) fail()
        for (i = 1; i <= np; i++) {
            if (PD[i] != var) { VR[++nv] = PR[i]; continue }
            if (ENVIRON["LUTRIS_DEL"] == "1" || seen) continue
            seen = 1; VR[++nv] = NEWLINE()
        }
        if (!seen && ENVIRON["LUTRIS_DEL"] != "1") VR[++nv] = NEWLINE()
        del = (nv == 0)
    } else {
        del = (ENVIRON["LUTRIS_VAL"] == "")
        if (!del) { parse(ENVIRON["LUTRIS_VAL"]); if (nv == 0) del = 1 }
    }
    if (!O) {
        if (del) { }
        else if (W) {
            kv(L[W], P, 0); e = bend(W)
            if (!(KV == "" || KV == "{}" || KV == "null" || KV == "~")) fail()
            child = 2
            for (j = W + 1; j < e; j++) if (!blank(L[j])) { child = ind(L[j]); break }
            L[W] = P ":"; table(child); repl(W + 1, W + 1)
        } else { L[++n] = P ":"; table(2); repl(n + 1, n + 1) }
    } else if (del) {
        repl(O, bend(O)) ; ntl = 0
    } else {
        if (!readtable(O)) fail()
        table(ind(L[O])); repl(O, bend(O))
    }
    if (O && del) {
        ntl = 0; we = bend(W); empty = 1
        for (j = W + 1; j < we; j++) if (!blank(L[j])) { empty = 0; break }
        if (empty) repl(W, we)
    }
    for (i = 1; i <= n; i++) print L[i]
}'

# Usage: lutris_get_override <game yml>
# The game's DLL overrides as a WINEDLLOVERRIDES list, __ABSENT__, or
# __NOAPP__ when the file is missing or the table is in a layout it doesn't read.
lutris_get_override() {
    [ -f "$1" ] || { echo "__NOAPP__"; return; }
    awk -v mode=get -v P=wine -v K=overrides "$LUTRIS_AWK" "$1" 2>/dev/null || echo "__NOAPP__"
}

# Usage: lutris_set_override <game yml> <list|__DELETE__>
lutris_set_override() {
    local file="$1" tmp val="$2"
    [ -f "$file" ] || return 1
    [ "$val" == "__DELETE__" ] && val=""
    tmp="$(mktemp "$(dirname "$file")/.eax-restore-lutris.XXXXXX" 2>/dev/null)" || return 1
    LUTRIS_VAL="$val" awk -v mode=set -v P=wine -v K=overrides "$LUTRIS_AWK" "$file" > "$tmp" 2>/dev/null || { rm -f "$tmp"; return 1; }
    # A file that didn't end in a newline keeps not ending in one.
    if [ -s "$file" ] && [ -n "$(tail -c1 "$file")" ]; then truncate -s -1 "$tmp" 2>/dev/null; fi
    swap_in "$tmp" "$file"
}

# Usage: lutris_get_env <game yml> <variable>
# The value in the game's `system:` / `env:` table, __ABSENT__, or __NOAPP__.
lutris_get_env() {
    [ -f "$1" ] || { echo "__NOAPP__"; return; }
    LUTRIS_VAR="$2" awk -v mode=envget -v P=system -v K=env "$LUTRIS_AWK" "$1" 2>/dev/null || echo "__NOAPP__"
}

# Usage: lutris_set_env <game yml> <variable> <value|__DELETE__>
# The other entries keep their text; a value goes in as a quoted string.
lutris_set_env() {
    local file="$1" tmp del=""
    [ -f "$file" ] || return 1
    [ "$3" == "__DELETE__" ] && del=1
    tmp="$(mktemp "$(dirname "$file")/.eax-restore-lutris.XXXXXX" 2>/dev/null)" || return 1
    LUTRIS_VAR="$2" LUTRIS_VAL="$3" LUTRIS_DEL="$del" awk -v mode=envset -v P=system -v K=env "$LUTRIS_AWK" "$file" > "$tmp" 2>/dev/null || { rm -f "$tmp"; return 1; }
    if [ -s "$file" ] && [ -n "$(tail -c1 "$file")" ]; then truncate -s -1 "$tmp" 2>/dev/null; fi
    swap_in "$tmp" "$file"
}

# Usage: launcher_env_get <variable> / launcher_env_set <variable> <value|__DELETE__>
# An environment variable of the current target (OVERRIDE_LAUNCHER / _FILE /
# _ID): Heroic's, a line in a Faugus game's launch arguments, or an entry in a
# Lutris game's `env` table. Steam keeps them in its launch options, so it
# answers __NOAPP__ and fails. An unknown launcher reads like Heroic, as in the engine.
launcher_env_get() {
    case "$OVERRIDE_LAUNCHER" in
        steam) echo "__NOAPP__" ;;
        irori) irori_get_env "$OVERRIDE_FILE" "$1" ;;
        lutris) lutris_get_env "$OVERRIDE_FILE" "$1" ;;
        faugus) faugus_get_env "$OVERRIDE_FILE" "$OVERRIDE_ID" "$1" ;;
        *) heroic_get_env "$OVERRIDE_FILE" "$OVERRIDE_ID" "$1" ;;
    esac
}
launcher_env_set() {
    case "$OVERRIDE_LAUNCHER" in
        steam) return 1 ;;
        irori) irori_set_env "$OVERRIDE_FILE" "$1" "$2" ;;
        lutris) lutris_set_env "$OVERRIDE_FILE" "$1" "$2" ;;
        faugus) faugus_set_env "$OVERRIDE_FILE" "$OVERRIDE_ID" "$1" "$2" ;;
        *) heroic_set_env "$OVERRIDE_FILE" "$OVERRIDE_ID" "$1" "$2" ;;
    esac
}

# Usage: irori_get_env <game settings file> <variable>
# Prints the game's value for an environment variable, __ABSENT__, or __NOAPP__
# when the file isn't a settings object at all. A missing file is __ABSENT__,
# not __NOAPP__: Irori writes the game's file on its first setting, and the game
# is known to be in the library by the time the script gets here.
irori_get_env() {
    [ -f "$1" ] || { echo "__ABSENT__"; return; }
    jq -r --arg k "$2" '
        if type == "object" then
            ([(.enviromentOptions // [])[] | select(.key == $k) | .value] | first) // "__ABSENT__"
        else "__NOAPP__" end' "$1" 2>/dev/null || echo "__NOAPP__"
}

# Usage: irori_set_env <game settings file> <variable> <value|__DELETE__>
irori_set_env() {
    local file="$1" tmp out
    mkdir -p "$(dirname "$file")" 2>/dev/null
    # Irori writes its files without a trailing newline; $(...) drops jq's so
    # an untouched round trip stays byte-identical. A game Irori hasn't written
    # settings for yet gets an empty object for the script to fill in.
    [ -s "$file" ] || printf '{}' > "$file" 2>/dev/null
    tmp="$(mktemp "$(dirname "$file")/.eax-restore-irori.XXXXXX" 2>/dev/null)" || return 1
    out="$(jq --arg k "$2" --arg v "$3" '
        .enviromentOptions = ((.enviromentOptions // [])
            | if $v == "__DELETE__" then map(select(.key != $k))
              elif any(.[]; .key == $k) then map(if .key == $k then .value = $v else . end)
              else . + [{ key: $k, value: $v }] end)
        # A delete that empties the list drops the key, so turning the sound
        # log off after it was on leaves no empty enviromentOptions behind:
        # Irori only writes the list when it has something in it.
        | if (.enviromentOptions | length) == 0 then del(.enviromentOptions) else . end' "$file" 2>/dev/null)" \
        || { rm -f "$tmp"; return 1; }
    printf '%s' "$out" > "$tmp" || { rm -f "$tmp"; return 1; }
    swap_in "$tmp" "$file"
}

# Usage: irori_get_override <game settings file>
# The game's DLL overrides as a "dll=mode;dll=mode" list, __ABSENT__ when there
# are none, __NOAPP__ when the file isn't a settings object. Irori turns this
# list into WINEDLLOVERRIDES at launch, so merge_dll_override's output fits it
# the way it fits Heroic's variable.
irori_get_override() {
    [ -f "$1" ] || { echo "__ABSENT__"; return; }
    jq -r '
        if type == "object" then
            ([(.iroriDllOverrides // [])[] | "\(.dll // "")=\(.mode // "")"] | join(";")) as $s
            | if $s == "" then "__ABSENT__" else $s end
        else "__NOAPP__" end' "$1" 2>/dev/null || echo "__NOAPP__"
}

# Usage: irori_set_override <game settings file> <value|__DELETE__>
# Replaces the whole list; a "a,b=mode" entry in the value expands to one object
# per DLL, the way Irori's own settings UI stores them. __DELETE__ drops the key
# and keeps the game's environment variables, the way removing Heroic's
# WINEDLLOVERRIDES keeps the rest of its settings.
irori_set_override() {
    local file="$1" tmp out
    mkdir -p "$(dirname "$file")" 2>/dev/null
    [ -s "$file" ] || printf '{}' > "$file" 2>/dev/null
    tmp="$(mktemp "$(dirname "$file")/.eax-restore-irori.XXXXXX" 2>/dev/null)" || return 1
    out="$(jq --arg v "$2" '
        if $v == "__DELETE__" then del(.iroriDllOverrides)
        else .iroriDllOverrides = (if $v == "" then []
            else [$v | split(";")[] | select(. != "") | split("=") as $p
                | ($p[0] // "") as $names | ($p[1] // "") as $mode
                | $names | split(",")[] | select(. != "") | { dll: ., mode: $mode }]
            end)
        end' "$file" 2>/dev/null)" \
        || { rm -f "$tmp"; return 1; }
    printf '%s' "$out" > "$tmp" || { rm -f "$tmp"; return 1; }
    swap_in "$tmp" "$file"
}

# Usage: launcher_override_target
# Sets OVERRIDE_LAUNCHER (steam|heroic|irori|faugus|lutris), OVERRIDE_FILE and
# OVERRIDE_ID for the picked game, and returns 1 when its launcher has no
# settings for it that could hold the override (a plain Wine prefix, a Steam
# game never launched, or an Irori game whose settings file isn't a settings
# object).
launcher_override_target() {
    OVERRIDE_LAUNCHER=""; OVERRIDE_FILE=""; OVERRIDE_ID=""
    if [ "$LAUNCHER_TYPE" == "1" ] && [ -n "${APPID:-}" ]; then
        OVERRIDE_LAUNCHER="steam"; OVERRIDE_ID="$APPID"
        OVERRIDE_FILE="$(steam_localconfig_for_app "$APPID")"
    elif [ -n "${HEROIC_GAME_ID:-}" ] && [ -n "${HEROIC_ROOT:-}" ]; then
        OVERRIDE_LAUNCHER="heroic"; OVERRIDE_ID="$HEROIC_GAME_ID"
        OVERRIDE_FILE="$HEROIC_ROOT/GamesConfig/$HEROIC_GAME_ID.json"
        [ "$(heroic_get_override "$OVERRIDE_FILE" "$OVERRIDE_ID")" == "__NOAPP__" ] && OVERRIDE_FILE=""
    elif [ -n "${IRORI_GAME_ID:-}" ] && [ -n "${IRORI_ROOT:-}" ] && [ -n "${IRORI_RUNNER:-}" ]; then
        # The game's own file, not IRORI_JSON: that one falls back to Irori's
        # global settings when the game has no Wine version of its own, and the
        # override belongs to the game, wherever Irori keeps its file.
        OVERRIDE_LAUNCHER="irori"; OVERRIDE_ID="$IRORI_GAME_ID"
        OVERRIDE_FILE="$IRORI_ROOT/games/$IRORI_RUNNER/$(irori_sanitize "$IRORI_GAME_ID").json"
        [ "$(irori_get_override "$OVERRIDE_FILE")" == "__NOAPP__" ] && OVERRIDE_FILE=""
    elif [ -n "${WINE_LAUNCHER_FILE:-}" ] && [[ "${WINE_LAUNCHER:-}" == Faugus || "${WINE_LAUNCHER:-}" == Lutris ]]; then
        OVERRIDE_LAUNCHER="${WINE_LAUNCHER,,}"; OVERRIDE_FILE="$WINE_LAUNCHER_FILE"; OVERRIDE_ID="$WINE_LAUNCHER_ID"
        [ "$(launcher_override_get)" == "__NOAPP__" ] && OVERRIDE_FILE=
    fi
    [ -n "$OVERRIDE_FILE" ]
}

# Usage: launcher_override_get / launcher_override_set <value|__DELETE__>
# Read/write the current target (OVERRIDE_LAUNCHER / OVERRIDE_FILE / OVERRIDE_ID).
launcher_override_get() {
    case "$OVERRIDE_LAUNCHER" in
        steam) vdf_get_launch_options "$OVERRIDE_FILE" "$OVERRIDE_ID" ;;
        irori) irori_get_override "$OVERRIDE_FILE" ;;
        faugus) faugus_get_env "$OVERRIDE_FILE" "$OVERRIDE_ID" WINEDLLOVERRIDES ;;
        lutris) lutris_get_override "$OVERRIDE_FILE" ;;
        *) heroic_get_override "$OVERRIDE_FILE" "$OVERRIDE_ID" ;;
    esac
}
launcher_override_set() {
    case "$OVERRIDE_LAUNCHER" in
        steam) vdf_set_launch_options "$OVERRIDE_FILE" "$OVERRIDE_ID" "$1" ;;
        irori) irori_set_override "$OVERRIDE_FILE" "$1" ;;
        faugus) faugus_set_env "$OVERRIDE_FILE" "$OVERRIDE_ID" WINEDLLOVERRIDES "$1" ;;
        lutris) lutris_set_override "$OVERRIDE_FILE" "$1" ;;
        *) heroic_set_override "$OVERRIDE_FILE" "$OVERRIDE_ID" "$1" ;;
    esac
}

# Usage: runner_label
# "Proton" for Steam games and Heroic or Irori games that run on Proton, else
# "Wine" — what the player knows their game's prefix as.
runner_label() {
    if [ "$LAUNCHER_TYPE" == "1" ] || [ "${HEROIC_RUNNER_TYPE:-}" == "proton" ] || [ "${IRORI_RUNNER_TYPE:-}" == "proton" ]; then echo "Proton"; else echo "Wine"; fi
}

# Usage: launcher_override_where
# Where the override goes, for prompts and the summary.
launcher_override_where() {
    # A companion app's line (another AppID than the game's) names the companion.
    if [ "$OVERRIDE_LAUNCHER" == "steam" ] && [ -n "${OVERRIDE_ID:-}" ] && [ "$OVERRIDE_ID" != "${APPID:-}" ]; then
        echo "Steam's launch options for $(companion_name_for_id "$OVERRIDE_ID")"
    elif [ "$OVERRIDE_LAUNCHER" == "steam" ]; then echo "Steam's launch options for $GAME_NAME"
    elif [ "$OVERRIDE_LAUNCHER" == "irori" ]; then echo "Irori's DLL overrides for $GAME_NAME"
    elif [ "$OVERRIDE_LAUNCHER" == "faugus" ]; then echo "Faugus's launch arguments for $GAME_NAME"
    elif [ "$OVERRIDE_LAUNCHER" == "lutris" ]; then echo "Lutris's runner options for $GAME_NAME"
    else echo "Heroic's environment variables for $GAME_NAME"; fi
}

# Usage: sound_log_is_on
# Whether the current target (OVERRIDE_LAUNCHER / _FILE / _ID) has the sound
# logging variables.
sound_log_is_on() {
    local opts var
    if [ "$OVERRIDE_LAUNCHER" == "steam" ]; then
        opts="$(launcher_override_get)"
        [ -n "$(launch_options_log_value "$opts" DSOAL LEVEL)$(launch_options_log_value "$opts" ALSOFT LEVEL)" ]
        return
    fi
    for var in DSOAL_LOGLEVEL ALSOFT_LOGLEVEL; do
        case "$(launcher_env_get "$var")" in
            __ABSENT__|__NOAPP__|"") ;;
            *) return 0 ;;
        esac
    done
    return 1
}

# Usage: sound_log_save / sound_log_restore
# Note the current target's sound logging in SOUND_LOG_SAVED, and put it back
# after something else took it out (the override coming out does).
sound_log_save() {
    local opts var
    SOUND_LOG_SAVED=()
    for var in DSOAL_LOGLEVEL DSOAL_LOGFILE ALSOFT_LOGLEVEL ALSOFT_LOGFILE; do
        if [ "$OVERRIDE_LAUNCHER" == "steam" ]; then
            opts="$(launcher_override_get)"
            SOUND_LOG_SAVED+=("$(launch_options_log_value "$opts" "${var%%_*}" "${var##*_LOG}")")
        else
            opts="$(launcher_env_get "$var")"
            [[ "$opts" == __*__ ]] && opts=""
            SOUND_LOG_SAVED+=("$opts")
        fi
    done
}
sound_log_restore() {
    local opts i
    local -a names=(DSOAL_LOGLEVEL DSOAL_LOGFILE ALSOFT_LOGLEVEL ALSOFT_LOGFILE) v=("${SOUND_LOG_SAVED[@]}")
    if [ "$OVERRIDE_LAUNCHER" == "steam" ]; then
        opts="$(launcher_override_get)"
        [ "$opts" == "__ABSENT__" ] && opts=""
        if [ -z "${v[2]}" ]; then opts="$(launch_options_with_dsoal_log "$opts" "${v[0]}" "${v[1]}")"
        else opts="$(launch_options_with_sound_log "$opts" "${v[0]}" "${v[1]}" "${v[2]}" "${v[3]}")"; fi
        launcher_override_set "$opts" || return 1
    else
        for i in "${!names[@]}"; do
            [ -n "${v[$i]}" ] || continue
            launcher_env_set "${names[$i]}" "${v[$i]}" || return 1
        done
    fi
    sound_log_is_on
}

# Usage: sound_log_remove
# Takes the sound logging variables out of the current target.
sound_log_remove() {
    local new var ok=0
    if [ "$OVERRIDE_LAUNCHER" == "steam" ]; then
        new="$(launch_options_without_dsoal_log "$(launcher_override_get)")"
        case "${new//[[:space:]]/}" in ""|"%command%") new="__DELETE__" ;; esac
        launcher_override_set "$new" || return 1
    else
        for var in DSOAL_LOGLEVEL DSOAL_LOGFILE ALSOFT_LOGLEVEL ALSOFT_LOGFILE; do
            case "$(launcher_env_get "$var")" in
                __ABSENT__|__NOAPP__) ;;
                *) launcher_env_set "$var" __DELETE__ || ok=1 ;;
            esac
        done
    fi
    [ "$ok" -eq 0 ] && ! sound_log_is_on
}

# Usage: wait_for_launcher_closed <steam|heroic|irori> <add|remove> <what to type to give up>
# While the launcher is open, first offers to close it (and reopen it later) —
# one question, where No skips the override. Only when the script can't close
# it (a game is running from it, or it didn't close in time) does it say so and
# wait for the player to close it, carrying on by itself once it's gone (piped
# input still presses Enter). Returns 1 if the player skipped.
wait_for_launcher_closed() {
    launcher_running "$1" || return 0
    # Once skipped, the rest of the run leaves that launcher's file alone too,
    # rather than putting the same question again.
    local which="$1:${OVERRIDE_FILE:-}"
    [ -z "${LAUNCHER_SKIPPED[$which]:-}" ] || return 1
    _wait_for_launcher_closed "$@" && return 0
    LAUNCHER_SKIPPED[$which]=1
    return 1
}
_wait_for_launcher_closed() {
    local label answer asked key rest rc
    label="$(launcher_label "$1")"
    launcher_running "$1" || return 0
    offer_close_launcher "$1" "$2" && return 0
    [ "$LAUNCHER_CLOSE_DECLINED" -eq 1 ] && return 1
    # The offer already said it's open whenever it got as far as asking.
    asked="$LAUNCHER_CLOSE_ASKED"
    if interactive_tty; then
        [ "$asked" -eq 1 ] || print_launcher_open "$1" "$2"
        prompt "Close ${label} and the script will carry on by itself, or $3:"
        # Checked once a second. No timeout: the script couldn't close it
        # because a game is running from it, so waiting is all it can do.
        # Enter just checks again; anything else typed skips, as before.
        while launcher_running "$1"; do
            printf '\r\033[K> %b(waiting for %s to close…)%b' "$DIM" "$label" "$NC"
            read -r -s -n 1 -t 1 key; rc=$?
            [ "$rc" -gt 128 ] && continue
            [ "$rc" -eq 0 ] || { printf '\r\033[K> \n'; return 1; }
            [ -n "$key" ] || continue
            printf '\r\033[K> %s' "$key"
            read -r rest || rest=""
            _log_answer "$rest" 0
            return 1
        done
        printf '\r\033[K> \n'
        print_status "${label} is closed."
        return 0
    fi
    while launcher_running "$1"; do
        [ "$asked" -eq 1 ] || print_launcher_open "$1" "$2"
        asked=0
        prompt "Close ${label}, then press Enter, or $3:"
        read_answer answer || return 1
        [ -n "$answer" ] && return 1
    done
    return 0
}

# Usage: apply_launcher_override
# Phase 4 for OVERRIDE_METHOD=launcher: writes the merged override into the
# launcher's settings, reads it back, and records it in the manifest. Any
# reason it can't happen drops back to OVERRIDE_METHOD=manual so the final
# instructions are shown; a failed write also counts as a deploy failure.
# A launcher the script closed for this is reopened whichever way it ends.
apply_launcher_override() {
    local announced=""
    if [ "$OVERRIDE_METHOD" == "launcher" ]; then announced=1; _apply_launcher_override; fi
    # EAX_RESTORE_DSOAL_LOG is a debugging aid, so it runs whichever way the
    # override was set, on top of whatever the launcher already holds.
    if is_truthy "${EAX_RESTORE_DSOAL_LOG:-}"; then _apply_dsoal_log_env "$announced"; fi
    reopen_launchers
}
_apply_launcher_override() {
    print_phase_task "Setting the DLL override in $(launcher_label "$OVERRIDE_LAUNCHER")"
    if ! wait_for_launcher_closed "$OVERRIDE_LAUNCHER" add "type 's' to set it yourself instead"; then
        print_status "Skipped — the instructions to set it yourself are below." "$YELLOW"
        OVERRIDE_METHOD="manual"
        local i
        for i in "${!COMPANION_IDS[@]}"; do
            [ "${COMPANION_OVERRIDE[$i]:-}" == "launcher" ] && COMPANION_OVERRIDE[i]="manual"
        done
        return 0
    fi
    if _write_launcher_override; then
        # Steam's went in with the override; Heroic keeps each variable apart.
        if [ "${ADVANCED_CPU_LIMIT:-n}" == "y" ]; then
            if [ "$OVERRIDE_LAUNCHER" == "steam" ] || _write_launcher_env "$CPU_LIMIT_VAR" "$CPU_LIMIT_VALUE"; then
                CPU_LIMIT_SET=1
            fi
        fi
    else
        OVERRIDE_METHOD="manual"
    fi
    apply_companion_launcher_overrides
}

# Usage: _apply_dsoal_log_env <1 when this step's header was already shown>
# EAX_RESTORE_DSOAL_LOG=1: turns the sound logs on at their fullest level for
# the game (DSOAL's, level 4, when it's installed, and OpenAL Soft's, level 3),
# the way Tools → DSOAL logging does. Not recorded in the manifest:
# uninstall drops the variables with the DLL override, and Tools turns them off.
_apply_dsoal_log_env() {
    local opts new wine_log al_log dsoal_level=4
    # OpenAL Soft alone has no DSOAL log to turn on.
    [ "${ENGINE_CHOICE:-1}" == "2" ] && dsoal_level=""
    LAUNCHER_CHANGE="dsoal_log"
    [ -n "$1" ] || print_phase_task "Turning on sound logging for ${GAME_NAME}"
    if ! launcher_override_target; then
        print_warning_arrow "Sound logging wasn't turned on, because there are no launcher settings for ${GAME_NAME} to add it to."
        LAUNCHER_CHANGE=""; return 0
    fi
    wine_log="$(dsoal_log_path_for_wine "$GAME_DIR")"
    al_log="$(alsoft_log_path_for_wine "$GAME_DIR")"
    if ! wait_for_launcher_closed "$OVERRIDE_LAUNCHER" add "type 's' to skip sound logging"; then
        print_status "Skipped — sound logging wasn't turned on." "$YELLOW"
        LAUNCHER_CHANGE=""; return 0
    fi
    if [ "$OVERRIDE_LAUNCHER" == "steam" ]; then
        opts="$(launcher_override_get)"
        [ "$opts" == "__ABSENT__" ] && opts=""
        new="$(launch_options_with_sound_log "$opts" "$dsoal_level" "$wine_log" 3 "$al_log")"
        if [ "$new" != "$opts" ]; then
            [ -e "$OVERRIDE_FILE.eax-restore.bak" ] || cp -p "$OVERRIDE_FILE" "$OVERRIDE_FILE.eax-restore.bak" 2>/dev/null
            if ! launcher_override_set "$new" || [ "$(launcher_override_get)" != "$new" ]; then
                print_error_arrow "Couldn't save the logging change to $(launcher_override_where)." "The run log has the details."
                LAUNCHER_CHANGE=""; return 0
            fi
        fi
        log_cmd "dsoal logging: $OVERRIDE_FILE [$OVERRIDE_ID] '$opts' -> '$new'"
    elif [ "$OVERRIDE_LAUNCHER" == "irori" ]; then
        [ -e "$OVERRIDE_FILE.eax-restore.bak" ] || cp -p "$OVERRIDE_FILE" "$OVERRIDE_FILE.eax-restore.bak" 2>/dev/null
        if ! { { [ -z "$dsoal_level" ] \
                || { irori_set_env "$OVERRIDE_FILE" DSOAL_LOGLEVEL "$dsoal_level" \
                    && irori_set_env "$OVERRIDE_FILE" DSOAL_LOGFILE "$wine_log"; }; } \
            && irori_set_env "$OVERRIDE_FILE" ALSOFT_LOGLEVEL 3 \
            && irori_set_env "$OVERRIDE_FILE" ALSOFT_LOGFILE "$al_log" \
            && [ "$(irori_get_env "$OVERRIDE_FILE" ALSOFT_LOGLEVEL)" == "3" ]; }; then
            print_error_arrow "Couldn't save DSOAL logging to $(launcher_override_where)." "The run log has the details."
            LAUNCHER_CHANGE=""; return 0
        fi
        log_cmd "dsoal logging: $OVERRIDE_FILE [$OVERRIDE_ID] on, dsoal level=${dsoal_level:-none}, openal soft level=3"
    else
        [ -e "$OVERRIDE_FILE.eax-restore.bak" ] || cp -p "$OVERRIDE_FILE" "$OVERRIDE_FILE.eax-restore.bak" 2>/dev/null
        if ! { { [ -z "$dsoal_level" ] \
                || { launcher_env_set DSOAL_LOGLEVEL "$dsoal_level" \
                    && launcher_env_set DSOAL_LOGFILE "$wine_log"; }; } \
            && launcher_env_set ALSOFT_LOGLEVEL 3 \
            && launcher_env_set ALSOFT_LOGFILE "$al_log" \
            && [ "$(launcher_env_get ALSOFT_LOGLEVEL)" == "3" ]; }; then
            print_error_arrow "Couldn't save DSOAL logging to $(launcher_override_where)." "The run log has the details."
            LAUNCHER_CHANGE=""; return 0
        fi
        log_cmd "dsoal logging: $OVERRIDE_FILE [$OVERRIDE_ID] on, dsoal level=${dsoal_level:-none}, openal soft level=3"
    fi
    if [ -n "$dsoal_level" ]; then
        print_status "Full DSOAL logging is on. When ${GAME_NAME} starts, it writes:" ""
        echo -e "      $(tilde_path "$GAME_DIR/dsoal.log")\n      $(tilde_path "$GAME_DIR/openal.log")"
    else
        print_status "OpenAL Soft logging is on. When ${GAME_NAME} starts, it writes:" ""
        echo -e "      $(tilde_path "$GAME_DIR/openal.log")"
        print_note_arrow "openal.log lists the sound device and any errors, but not which EAX version ${GAME_NAME} uses."
    fi
    LAUNCHER_CHANGE=""
}

# Usage: previous_launcher_old <record key> <value in place now>
# When the value in place is one the last install set, prints what was there
# before it: a record written on top must keep that, or uninstall would "put
# back" this script's own earlier change. A record key is a manifest line's
# fields up to its old value, ending in a tab.
previous_launcher_old() {
    local line rest
    for line in "${PREV_LAUNCHER_LINES[@]}"; do
        [[ "$line" == "$1"* ]] || continue
        rest="${line#"$1"}"
        [ "${rest#*$'\t'}" == "$2" ] || continue
        printf '%s' "${rest%%$'\t'*}"
        return 0
    done
    return 1
}

# Usage: carry_launcher_lines
# After the launcher step: a reinstall that didn't write over one of the last
# install's launcher settings (another override method, a launcher left open,
# a failed save) keeps that record while the setting is still in place, so
# uninstall can still put it back.
carry_launcher_lines() {
    local line key have written current
    local -a f
    for line in "${PREV_LAUNCHER_LINES[@]}"; do
        mapfile -t -d $'\t' f < <(printf '%s' "${line#*:}")
        local OVERRIDE_LAUNCHER="${f[0]}" OVERRIDE_FILE="${f[1]}" OVERRIDE_ID="${f[2]}"
        [ -f "$OVERRIDE_FILE" ] || continue
        if [[ "$line" == LAUNCHERENV:* ]]; then
            key="LAUNCHERENV:${f[0]}"$'\t'"${f[1]}"$'\t'"${f[2]}"$'\t'"${f[3]}"$'\t'
        else
            key="LAUNCHER:${f[0]}"$'\t'"${f[1]}"$'\t'"${f[2]}"$'\t'
        fi
        written=0
        while IFS= read -r have; do
            [[ "$have" == "$key"* ]] && { written=1; break; }
        done < "$INSTALL_MANIFEST"
        [ "$written" -eq 0 ] || continue
        if [[ "$line" == LAUNCHERENV:* ]]; then
            [ "$(launcher_env_get "${f[3]}")" == "${f[5]}" ] || continue
        else
            current="$(launcher_override_get)"
            [ "$OVERRIDE_LAUNCHER" == "steam" ] && current="$(launch_options_without_dsoal_log "$current")"
            [ "$current" == "${f[4]}" ] || continue
        fi
        printf '%s\n' "$line" >> "$INSTALL_MANIFEST"
    done
}

# Usage: _write_launcher_override
# Writes the override into the current target (OVERRIDE_LAUNCHER / _FILE /
# _ID), reads it back and records it in the manifest. Returns 1 when it
# couldn't be set (the caller drops that app to manual instructions).
_write_launcher_override() {
    local old new
    old="$(launcher_override_get)"
    if [ "$old" == "__NOAPP__" ]; then
        print_warning_arrow "$(launcher_label "$OVERRIDE_LAUNCHER") no longer has settings for this game, so the override wasn't added to $(launcher_override_where)."
        return 1
    fi
    # The logging variables (DSOAL's and OpenAL Soft's) aren't part of what the manifest records
    # (uninstall drops them itself), so they're set aside while the override
    # is merged and put back when it's written.
    local log_level="" log_file="" al_level="" al_file="" written
    if [ "$OVERRIDE_LAUNCHER" == "steam" ]; then
        log_level="$(launch_options_log_value "$old" DSOAL LEVEL)"
        log_file="$(launch_options_log_value "$old" DSOAL FILE)"
        al_level="$(launch_options_log_value "$old" ALSOFT LEVEL)"
        al_file="$(launch_options_log_value "$old" ALSOFT FILE)"
        [ -n "$log_level$al_level" ] && old="$(launch_options_without_dsoal_log "$old")"
        new="$(launch_options_with_override "$( [ "$old" == "__ABSENT__" ] || echo "$old")" "$(override_dlls)")"
        # Part of the recorded value, so uninstall's "still as installed"
        # check and its restore of the old launch options cover it too.
        [ "${ADVANCED_CPU_LIMIT:-n}" == "y" ] && new="$(launch_options_with_env "$new" "$CPU_LIMIT_VAR" "$CPU_LIMIT_VALUE")"
        [ -e "$OVERRIDE_FILE.eax-restore.bak" ] || cp -p "$OVERRIDE_FILE" "$OVERRIDE_FILE.eax-restore.bak" 2>/dev/null
    else
        new="$(merge_dll_override "$( [ "$old" == "__ABSENT__" ] || echo "$old")" "$(override_dlls)")"
    fi
    # Heroic's and Irori's files are re-serialised by jq, so they get the same
    # one-time copy as Steam's.
    [ "$OVERRIDE_LAUNCHER" == "steam" ] || [ -e "$OVERRIDE_FILE.eax-restore.bak" ] || cp -p "$OVERRIDE_FILE" "$OVERRIDE_FILE.eax-restore.bak" 2>/dev/null

    # The manifest keeps one change per line with tab-separated fields, so a
    # value with a tab or line break can't be recorded, and uninstall couldn't
    # put it back. Better set by hand than set and lost.
    if [[ "$old$new" == *[$'\t\n\r']* ]]; then
        print_warning_arrow "$(launcher_override_where) contain a tab or line break, so the script can't add the override there safely."
        return 1
    fi

    if [ "$old" == "$new" ]; then
        # Set by an earlier install: keep its manifest line (with the value
        # from before that install), or uninstall would never put it back.
        local line
        local -a f
        for line in "${PREV_LAUNCHER_LINES[@]}"; do
            mapfile -t -d $'\t' f < <(printf '%s' "${line#LAUNCHER:}")
            if [ "${f[0]}" == "$OVERRIDE_LAUNCHER" ] && [ "${f[1]}" == "$OVERRIDE_FILE" ] \
                && [ "${f[2]}" == "$OVERRIDE_ID" ] && [ "${f[4]}" == "$new" ]; then
                printf '%s\n' "$line" >> "$INSTALL_MANIFEST"
                break
            fi
        done
        print_status "The DLL override is already in $(launcher_override_where)." ""
        return 0
    fi
    written="$new"
    [ -n "$log_level$al_level" ] && written="$(launch_options_with_sound_log "$new" "$log_level" "$log_file" "${al_level:-3}" "${al_file:-$(alsoft_log_path_for_wine "$GAME_DIR")}")"
    if ! launcher_override_set "$written" || [ "$(launcher_override_get)" != "$written" ]; then
        print_error_arrow "Couldn't save the override to $(launcher_override_where), so it isn't set." \
            "The run log has the details."
        DEPLOY_FAILURES=$(( ${DEPLOY_FAILURES:-0} + 1 ))
        return 1
    fi
    local first
    first="$(previous_launcher_old "LAUNCHER:${OVERRIDE_LAUNCHER}"$'\t'"${OVERRIDE_FILE}"$'\t'"${OVERRIDE_ID}"$'\t' "$old")" || first="$old"
    printf 'LAUNCHER:%s\t%s\t%s\t%s\t%s\n' "$OVERRIDE_LAUNCHER" "$OVERRIDE_FILE" "$OVERRIDE_ID" "$first" "$new" >> "$INSTALL_MANIFEST"
    log_cmd "launcher override: $OVERRIDE_FILE [$OVERRIDE_ID] '$old' -> '$new'"
    print_status "Added the DLL override to $(launcher_override_where)."
}

# Usage: print_cpu_limit_instructions
# After the install: when the player said Yes to the CPU thread limit but it
# couldn't go in the launcher (the override went in the registry or is set by
# hand, the launcher wasn't closed, or the game runs from a plain Wine prefix,
# Lutris, Bottles or Faugus), says exactly what to add.
print_cpu_limit_instructions() {
    [ "${ADVANCED_CPU_LIMIT:-n}" == "y" ] && [ -z "${CPU_LIMIT_SET:-}" ] || return 0
    echo ""
    print_note "${GAME_NAME} still needs its CPU thread limit, and the script couldn't add it for you."
    if [ "$LAUNCHER_TYPE" == "1" ]; then
        echo -e "${BOLD}Steam Launch Options${NC} (in front of %command%):"
        echo -e "${CYAN}${CPU_LIMIT_VAR}=${CPU_LIMIT_VALUE}${NC}"
    else
        local where="${WINE_LAUNCHER:-}"
        [ -n "${HEROIC_APP_NAME:-}" ] && where="Heroic"
        [ -n "${IRORI_APP_NAME:-}" ] && where="Irori"
        if [ -n "$where" ]; then
            echo -e "${BOLD}Environment Variable${NC} (in ${where}'s settings for ${GAME_NAME}):"
        else
            echo -e "${BOLD}Environment Variable${NC} (wherever you start ${GAME_NAME} from):"
        fi
        echo -e "Name:  ${CYAN}${CPU_LIMIT_VAR}${NC}"
        echo -e "Value: ${CYAN}${CPU_LIMIT_VALUE}${NC}"
    fi
}

# Usage: _write_launcher_env <VAR> <value>
# Sets an environment variable beside the override in the current target and
# records it as
#   LAUNCHERENV:<steam|heroic|irori|faugus|lutris>\t<file>\t<id>\t<VAR>\t<old value|__ABSENT__>\t<new value>
# so uninstall can put it back. Returns 1 when it couldn't be set.
_write_launcher_env() {
    local var="$1" val="$2" old line
    local -a f
    old="$(launcher_env_get "$var")"
    [ "$old" == "__NOAPP__" ] && return 1
    if [ "$old" == "$val" ]; then
        # Set by an earlier install: keep its line, with the value from before.
        for line in "${PREV_LAUNCHER_LINES[@]}"; do
            [[ "$line" == LAUNCHERENV:* ]] || continue
            mapfile -t -d $'\t' f < <(printf '%s' "${line#LAUNCHERENV:}")
            if [ "${f[0]}" == "$OVERRIDE_LAUNCHER" ] && [ "${f[1]}" == "$OVERRIDE_FILE" ] \
                && [ "${f[2]}" == "$OVERRIDE_ID" ] && [ "${f[3]}" == "$var" ]; then
                printf '%s\n' "$line" >> "$INSTALL_MANIFEST"
                break
            fi
        done
        return 0
    fi
    [[ "$old" == *[$'\t\n\r']* ]] && return 1
    if ! launcher_env_set "$var" "$val" \
        || [ "$(launcher_env_get "$var")" != "$val" ]; then
        return 1
    fi
    local first
    first="$(previous_launcher_old "LAUNCHERENV:${OVERRIDE_LAUNCHER}"$'\t'"${OVERRIDE_FILE}"$'\t'"${OVERRIDE_ID}"$'\t'"${var}"$'\t' "$old")" || first="$old"
    printf 'LAUNCHERENV:%s\t%s\t%s\t%s\t%s\t%s\n' "$OVERRIDE_LAUNCHER" "$OVERRIDE_FILE" "$OVERRIDE_ID" "$var" "$first" "$val" >> "$INSTALL_MANIFEST"
    log_cmd "launcher env: $OVERRIDE_FILE [$OVERRIDE_ID] $var '$old' -> '$val'"
}

# Usage: revert_launcher_env
# Uninstall: puts each LAUNCHERENV: manifest line's variable back, where it
# still holds what the install set. Lines it couldn't get to are added to
# LAUNCHER_LINES_KEPT.
revert_launcher_env() {
    [ ${#LAUNCHER_ENV_LINES[@]} -gt 0 ] || return 0
    local line target
    local -a f
    for line in "${LAUNCHER_ENV_LINES[@]}"; do
        mapfile -t -d $'\t' f < <(printf '%s' "${line#LAUNCHERENV:}")
        OVERRIDE_LAUNCHER="${f[0]}"; OVERRIDE_FILE="${f[1]}"; OVERRIDE_ID="${f[2]}"
        [ "$OVERRIDE_LAUNCHER" == "steam" ] && continue
        [ -f "$OVERRIDE_FILE" ] || continue
        if ! wait_for_launcher_closed "$OVERRIDE_LAUNCHER" remove "type 's' to leave it as it is"; then
            LAUNCHER_LINES_KEPT+=("$line"); continue
        fi
        [ "$(launcher_env_get "${f[3]}")" == "${f[5]}" ] || continue
        target="${f[4]}"
        [ "$target" == "__ABSENT__" ] && target="__DELETE__"
        if launcher_env_set "${f[3]}" "$target"; then
            print_status "Removed the CPU thread limit from $(launcher_override_where)." "$GREEN"
        else
            LAUNCHER_LINES_KEPT+=("$line")
        fi
    done
}

# Usage: revert_launcher_overrides
# Uninstall: puts each LAUNCHER: manifest line's setting back — but only where
# it still holds what the install set, so the player's own later changes stay.
# Sets LAUNCHER_LINES_KEPT to the lines left in place.
revert_launcher_overrides() {
    LAUNCHER_LINES_KEPT=()
    [ ${#LAUNCHER_LINES[@]} -gt 0 ] || return 0
    local line current
    local -a f
    for line in "${LAUNCHER_LINES[@]}"; do
        mapfile -t -d $'\t' f < <(printf '%s' "${line#LAUNCHER:}")
        OVERRIDE_LAUNCHER="${f[0]}"; OVERRIDE_FILE="${f[1]}"; OVERRIDE_ID="${f[2]}"
        if [ ! -f "$OVERRIDE_FILE" ]; then continue; fi
        # Phase 1's "No" to removing it means leave it.
        if [ -n "${LAUNCHER_REMOVE_DECLINED[$line]:-}" ]; then
            LAUNCHER_LINES_KEPT+=("$line"); continue
        fi
        if ! wait_for_launcher_closed "$OVERRIDE_LAUNCHER" remove "type 's' to leave it as it is"; then
            print_status "Left the DLL override in $(launcher_override_where)." "$YELLOW"
            LAUNCHER_LINES_KEPT+=("$line"); continue
        fi
        # DSOAL's logging variables don't count as a change since install:
        # the logging utility adds them, and with DSOAL gone they're pointless,
        # so reverting drops them too (Steam's go with the restored launch
        # options; the other launchers' are removed below).
        current="$(launcher_override_get)"
        [ "$OVERRIDE_LAUNCHER" == "steam" ] && current="$(launch_options_without_dsoal_log "$current")"
        if [ "$current" != "${f[4]}" ]; then
            print_status "Kept $(launcher_override_where) as they are — they've been changed since install." "$DIM"
            continue
        fi
        if [ "$OVERRIDE_LAUNCHER" != "steam" ]; then
            local var
            for var in DSOAL_LOGLEVEL DSOAL_LOGFILE ALSOFT_LOGLEVEL ALSOFT_LOGFILE; do
                case "$(launcher_env_get "$var")" in
                    __ABSENT__|__NOAPP__) ;;
                    *) launcher_env_set "$var" __DELETE__ ;;
                esac
            done
        fi
        local target="${f[3]}"
        [ "$target" == "__ABSENT__" ] && target="__DELETE__"
        if launcher_override_set "$target"; then
            # The one-time copy made before the first change served its
            # purpose; left behind it would hold an old Steam config for good.
            rm -f "$OVERRIDE_FILE.eax-restore.bak" 2>/dev/null
            if [ "$target" == "__DELETE__" ]; then
                print_status "Removed the DLL override from $(launcher_override_where)." "$GREEN"
            else
                print_status "Put $(launcher_override_where) back as they were." "$GREEN"
            fi
        else
            print_warning_arrow "Couldn't update $(launcher_override_where), so the DLL override is still there."
            LAUNCHER_LINES_KEPT+=("$line")
        fi
    done
}

# Usage: choose_override_method
# Step 10's menu. Sets OVERRIDE_METHOD to registry | launcher | manual.
# Steam, Heroic and Irori games get 1) launcher (default) / 2) registry / 3)
# manual; a plain Wine prefix gets 1) registry (default) / 2) manual. Choosing
# the launcher when it hasn't saved any settings for the game yet works like the
# prefix step's "not found yet" check: explain, then offer to check again (No
# goes back to the menu).
choose_override_method() {
    OVERRIDE_METHOD=""
    launcher_override_target
    local has_launcher=0 max answer label
    [ -n "$OVERRIDE_LAUNCHER" ] && has_launcher=1
    label="$(launcher_label "$OVERRIDE_LAUNCHER")"

    while [ -z "$OVERRIDE_METHOD" ]; do
        echo ""
        if [ "$has_launcher" -eq 1 ]; then
            print_option 1 "$(launcher_override_where)" "(default)"
            print_option 2 "$(runner_label) prefix registry"
            print_option 3 "I'll do it myself" "(instructions at the end)"
            max=3
        else
            print_option 1 "$(runner_label) prefix registry" "(default)"
            print_option 2 "I'll do it myself" "(instructions at the end)"
            max=2
        fi
        prompt "Selection [1-${max}, Default: 1]:"
        read_answer answer || answer="$max"
        answer="${answer:-1}"
        case "$has_launcher:$answer" in
            1:1) OVERRIDE_METHOD="launcher" ;;
            1:2|0:1) OVERRIDE_METHOD="registry" ;;
            1:3|0:2) OVERRIDE_METHOD="manual" ;;
        esac
        if [ -z "$OVERRIDE_METHOD" ]; then
            if [ "$has_launcher" -eq 1 ]; then
                print_result "That's not a valid option — please type 1, 2, or 3." "$YELLOW"
            else
                print_result "That's not a valid option — please type 1 or 2." "$YELLOW"
            fi
            continue
        fi
        [ "$OVERRIDE_METHOD" == "launcher" ] || break

        # The launcher has to have saved settings for the game to add to.
        while [ -z "$OVERRIDE_FILE" ]; do
            print_note "${label} has no settings saved for ${GAME_NAME} yet."
            print_paragraph "If you just installed this game, ${label} hasn't created its settings yet." \
                "Please launch the game at least once, close it, and try again."
            if confirm "Check ${label}'s settings for ${GAME_NAME} again?"; then
                launcher_override_target
            else
                OVERRIDE_METHOD=""; break
            fi
        done
        # The launcher itself is dealt with when the override is written
        # (apply_launcher_override offers to close and reopen it), so the
        # player isn't asked to close it in the middle of configuring.
    done
}
