# --- Build Info ---
# build.sh stamps these in the assembled dist/ output from the git checkout
# (branch -> -dev suffix, HEAD commit date -> SCRIPT_DATE). The values here are
# the fallback used only when building without git (e.g. a source tarball):
# SCRIPT_VERSION is the release base, SCRIPT_DATE just needs to stay roughly
# current.
SCRIPT_VERSION="0.30"
SCRIPT_DATE="2026-08-13"
# The branch the game database and EAX Unified zip are fetched from: main for a
# stable build, dev for a dev build (build.sh stamps it with the version).
DATA_BRANCH="main"

# --- Colour Definitions ---
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
WHITE='\033[1;37m'
BOLD='\033[1m'
DIM='\033[2m'
NOTE='\033[0;94m'
NC='\033[0m'

# Collects each Warning: message emitted this run (see print_warning /
# print_warning_arrow in ui.sh) so print_run_summary can recap them right
# before a completion banner — one buried mid-scroll is otherwise easy to miss.
RUN_WARNINGS=()

# --- Yes/No Input Matching ---
# Used unquoted against =~ so bash treats these as regexes, not literal
# strings. Matches "y"/"yes" and "n"/"no" (any case) instead of just a bare
# single letter, so typing the full word doesn't silently fall through to
# whichever branch a lone "y" or "n" wasn't handling.
YES_RE='^[Yy]([Ee][Ss])?$'
NO_RE='^[Nn][Oo]?$'

# Paths
BASE_SHARE="$HOME/.local/share/eax-restore-linux"
# The order of uninstall's and Tools' game list (most recently used first);
# which games are on it comes from their install manifests. See
# installed_game_dirs. State, so under $XDG_STATE_HOME like the run logs.
INSTALLED_GAMES_FILE="${XDG_STATE_HOME:-$HOME/.local/state}/eax-restore-linux/installed-games.txt"

# First line of every install manifest this version starts, so a later format
# change can be told apart. Older manifests have no header and the same lines;
# readers skip "#" lines (the "uninstalled" marker is the other one).
MANIFEST_HEADER="# EAX Restore manifest, format 2"
DSOAL_SHARE="$BASE_SHARE/dsoal"
DSOAL_OFFICIAL="$DSOAL_SHARE/official"
DSOAL_PINNED="$DSOAL_SHARE/pinned"
OPENAL_SHARE="$BASE_SHARE/openal-soft"
OPENAL_OFFICIAL="$OPENAL_SHARE/official"
OPENAL_PRERELEASE="$OPENAL_SHARE/prerelease"

# Creative's EAX Unified redistributable, for games flagged "eax_unified" that
# create its COM object (eax.dll in the prefix's system folder). It's kept in
# this repo as assets/EAX4Unified_redist_4001.zip because Creative's own link is
# gone, and pinned twice: the zip when it's downloaded, the exe when it's
# reused from the cache. The product code is what msiexec /x removes it by.
EAX_UNIFIED_SHARE="$BASE_SHARE/eax-unified"
EAX_UNIFIED_EXE="EAX4Unified_redist_4001.exe"
EAX_UNIFIED_ZIP_URL="https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/${DATA_BRANCH}/assets/EAX4Unified_redist_4001.zip"
EAX_UNIFIED_ZIP_SHA256="2502b6ffebb360549a049baf345048323ee3ddef9983ac2e9f91f9eef5d660d9"
EAX_UNIFIED_EXE_SHA256="c10e904a6f9869009307f5ca6484c9a0cebb90698e6cc404d7901353f25ff484"
EAX_UNIFIED_PRODUCT_CODE="{89661B04-C646-4412-B6D3-5E19F02F1F37}"

# Matches exactly what winetricks' own vcrun2022 verb overrides — Wine prefers
# its own (partial, ~80%-complete) builtin implementations of these DLLs over
# native ones by default, even when the real file is sitting right there on
# disk. Without this override, a game can crash on an "unimplemented
# function" that's simply missing from Wine's builtin, despite the genuine
# DLL being correctly installed and verified present.
MANIFEST_PREV=""    # the previous manifest set aside by start_manifest during an install
MANIFEST_LOCK_FD="" # the lock on it, which says the install is still running
TEMP_FILES_AT_EXIT=()   # temp files (.reg patches, the visible database) removed at exit if still there
VCRUN_DLL_NAMES=("concrt140" "msvcp140" "msvcp140_1" "msvcp140_2" "msvcp140_atomic_wait" "msvcp140_codecvt_ids" "vcamp140" "vccorlib140" "vcomp140" "vcruntime140" "vcruntime140_1")

DSOAL_OFFICIAL_URL="https://github.com/kcat/dsoal/releases/download/latest-master/DSOAL.zip"
DSOAL_OFFICIAL_API_URL="https://api.github.com/repos/kcat/dsoal/releases/tags/latest-master"
# kcat's "archive" release: every DSOAL_r<N>.zip CI has built. Used to find the
# newest build when latest-master is missing upstream (see ensure_dsoal_build).
DSOAL_ARCHIVE_API_URL="https://api.github.com/repos/kcat/dsoal/releases/tags/archive"

# OpenAL Soft: the newest tagged release (resolved via its redirect) is the
# stable build; the rolling "latest" pre-release, rebuilt from master, is the
# latest build. Each has its own cache folder (they're laid out differently).
OPENAL_LATEST_RELEASE_URL="https://github.com/kcat/openal-soft/releases/latest"
OPENAL_PRERELEASE_API_URL="https://api.github.com/repos/kcat/openal-soft/releases/tags/latest"
# Probed at the start of an install to tell "offline" from "online".
GITHUB_PROBE_URL="https://api.github.com"
GITHUB_REACHABLE=0
# Step 6's build choice: stable or latest, per component.
DSOAL_BUILD="stable"
OAL_BUILD="stable"

# The stable DSOAL build (the build choice's default; EAX_RESTORE_DSOAL_PIN presets it):
# one pinned, tested DSOAL revision from kcat's own "archive" release tag. CI keeps re-uploading
# the newest revision's asset with a fresher OpenAL Soft, but every
# already-superseded revision is static forever — so a non-newest asset has a
# stable SHA256 and can be hard-verified, unlike the rolling latest-master
# build above. To advance the pin, bump all three of these together (pick a
# revision that is no longer the newest one in the archive release), after
# testing it — advancing the pin is part of the release routine.
DSOAL_PINNED_REV="r693"
DSOAL_PINNED_URL="https://github.com/kcat/dsoal/releases/download/archive/DSOAL_r693.zip"
DSOAL_PINNED_SHA256="5abe990ff5692fa070d549a8c28df2435842c5d3f586a59b0da5281bc1cb6605"

# The game database: community-maintained profiles of EAX games (edited as
# data/games/<id>.json in this repo; tools/build-game-database.sh combines them
# into game-database.json). Powers the install-time game details, the opt-in
# library scanner and the Game Settings step. Fetched fresh each run so PRs
# against the data take effect without users needing a new script version;
# cached locally so a fetch failure (offline, rate-limited) degrades to the
# last-known-good copy instead of losing the feature entirely.
# A stable build reads main's copy and a dev build dev's (DATA_BRANCH), so work
# in progress on dev, a schema bump included, never reaches stable players.
GAME_DATABASE_URL="https://raw.githubusercontent.com/tanuki2k/eax-restore-linux/${DATA_BRANCH}/game-database.json"
GAME_DATABASE_CACHE="$BASE_SHARE/game-database.v3.json"
GAME_DATABASE_FILE=""
GAME_DATABASE_ATTEMPTED=""
# Schema version this script expects. ensure_game_database warns once if the
# loaded copy is older (a branch that hasn't merged a schema bump yet, or a
# stale offline cache) so the silent `//` fallbacks below are visible.
GAME_DATABASE_SCHEMA_VERSION=3
# The database entry picked from the library scan (ID and "steam", "gog" or
# "non_store"), for current_profile.
SCANNED_DB_ID=""
SCANNED_DB_STORE=""
# Set by resolve_recommended_tweaks / show_game_details_block from the picked
# game profile's install.tweaks array. EAX_UNIFIED,
# RECOMMENDED_AUDIO_LIMITS, and RECOMMENDED_COM_ROUTING mirror membership of
# "eax_unified", "expand_audio_limits", and "com_registry_routing"
# respectively, and RECOMMENDED_CPU_LIMIT "limit_cpu_threads". The Advanced Compatibility Tweaks step reads these to
# pre-decide the EAX Unified Dummy Files / Expand Audio Limits / COM Registry
# Routing tweaks with a default-Y prompt instead of the generic default-N one.
EAX_UNIFIED=""
RECOMMENDED_AUDIO_LIMITS=""
RECOMMENDED_COM_ROUTING=""
RECOMMENDED_DIRECTMUSIC=""
# What winetricks installs for a game that needs DirectMusic (see install_directmusic);
# directmusic_parts adds dsound for an OpenAL Soft install.
DIRECTMUSIC_PARTS=(dmband dmcompos dmime dmloader dmscript dmstyle dmsynth dmusic dmusic32 dswave)
RECOMMENDED_CPU_LIMIT=""
# The game profile's install.dll_overrides, comma-separated.
EXTRA_DLL_OVERRIDES=""
# The CPU thread limit: chosen in the tweaks step ("y"), and set once the
# install has put it in the launcher (1).
ADVANCED_CPU_LIMIT="n"
CPU_LIMIT_SET=""
# Set (unconditionally, once an id lookup is attempted) by
# resolve_recommended_tweaks so a caller besides show_game_details_block (i.e.
# the Advanced Compatibility Tweaks step) can tell "already resolved this run"
# apart from "resolved, but nothing was flagged" — the three flags above alone
# can't disambiguate that now that more than one of them exists.
RECOMMENDED_TWEAKS_RESOLVED=""

# Set by show_game_details_block to the game profile's resolved audio
# API (the same value it displays as "Audio API" in the GAME PROFILE block),
# "" when no match was found/shown. confirm_continue_if_openal_native reads
# this to cross-check the documented value against a live file scan instead
# of re-deriving it from scratch.
PROFILE_API=""

# Set by show_game_details_block to the entry's "Suggested community patches"
# for this store (game_patch_records lines), "" when there's none. print_community_patches_summary
# shows it again at INSTALLATION COMPLETE, since the details block is long
# scrolled away by then.
PROFILE_PATCHES=""

# Game Settings (src/game-config.sh). GAME_INSTALL_ROOT is the install folder
# the library scan matched (for "game_root:" config locations). The rest are
# filled in during Phase 1 and used by Phase 2, the final summary and
# uninstall: accepted alsoft.ini values, accepted config rows, settings whose
# config file doesn't exist yet, settings the player turned down, settings
# left out because this build has no such file, follow-ups for the summary,
# fixes applied, last install's CONFIG manifest lines, and (uninstall) this
# install's.
GAME_INSTALL_ROOT=""
ALSOFT_OVERRIDES=()
GAME_SETTINGS_PLAN=()
GAME_SETTINGS_MISSING=()
GAME_SETTINGS_DECLINED=()
GAME_SETTINGS_ABSENT=()
GAME_SETTINGS_FOLLOW_UPS=()
GAME_SETTINGS_APPLIED=()
# The game's audio settings this run (titles), and the ones already in place, so
# the closing steps can leave out "turn EAX on in the game" when it's done.
GAME_AUDIO_FIX_TITLES=()
GAME_AUDIO_FIX_ALREADY=()
PREV_CONFIG_LINES=()
CONFIG_LINES=()
GAME_SETTINGS_KEPT=()
# Uninstall: the game settings chosen in Phase 1 to put back in Phase 2
# (see choose_game_settings_to_revert), and whether to remove the VC++ runtime.
GAME_SETTINGS_REVERT_GROUPS=()
# Tools → Game settings: each setting this script applied (by title) → its
# manifest CONFIG lines, newline-joined. See game_settings_step.
declare -A GAME_SETTINGS_RECORDED=()
# Set by game_settings_step once it has printed its step heading.
GAME_SETTINGS_STEP_SHOWN=""
# Set by game_settings_step when Esc cancels Tools → Game settings' tick list.
GAME_SETTINGS_CANCELLED=""
UNINSTALL_VCRUN="n"

# DLL override (src/launcher-config.sh). OVERRIDE_METHOD is step 10's choice:
# registry | launcher | manual. OVERRIDE_LAUNCHER / OVERRIDE_FILE / OVERRIDE_ID
# name the launcher settings it goes into (Steam localconfig.vdf + AppID, Heroic
# GamesConfig file + app name, or Irori's per-game settings file). LAUNCHER_LINES /
# LAUNCHER_LINES_KEPT are uninstall's LAUNCHER: manifest lines and the ones left
# in place.
OVERRIDE_METHOD=""
# "proton" or "wine", from the Heroic, Lutris, Bottles or Faugus game's own
# settings (empty when unknown).
HEROIC_RUNNER_TYPE=""
# Irori's counterparts of the HEROIC_* game variables (detection.sh's
# _env_find_irori_prefix fills them, resolve_irori_runner adds IRORI_JSON):
# IRORI_APP_NAME / IRORI_GAME_ID (the store's app name, empty for a game Irori
# doesn't know), IRORI_EXPECTED_PREFIX / IRORI_PREFIX_SOURCE / IRORI_GAME_TITLE,
# IRORI_ROOT (the config folder), IRORI_RUNNER (the store's folder under
# games/) and IRORI_STORE. LAUNCHER_TYPE "3" marks an Irori game, the way "2"
# marks a Heroic, Lutris, Bottles or Faugus one.
IRORI_RUNNER_TYPE=""
# The Lutris, Bottles or Faugus game the prefix step found (detection.sh's
# _env_find_wine_launcher_prefix): the launcher's name and its Wine binary.
WINE_LAUNCHER=""
WINE_LAUNCHER_WINE=""
# Where Faugus or Lutris keeps this game's settings, and its id there.
WINE_LAUNCHER_FILE=""
WINE_LAUNCHER_ID=""
OVERRIDE_LAUNCHER=""
OVERRIDE_FILE=""
OVERRIDE_ID=""
LAUNCHER_LINES=()
LAUNCHER_LINES_KEPT=()
# Uninstall: the LAUNCHERENV: lines (a variable set beside a Heroic or Irori
# override).
LAUNCHER_ENV_LINES=()
# Uninstall: the LAUNCHER: manifest lines whose override the player chose
# to keep in Phase 1.
declare -A LAUNCHER_REMOVE_DECLINED=()

# Set by prompt_restart_or_quit when the user, at an EAX-impossible dead end,
# chooses to go back and pick a different game rather than quit. The config
# flow's Steps 1-2 loop and the functions between it and the check
# (get_game_directory / scan_game_libraries / detect_game_environment) unwind
# on this instead of the script exiting.
RESTART_REQUESTED=""

# The main menu's install choice — scan, gui or manual — so step 1 goes
# straight to it instead of asking again. get_game_directory uses it once and
# clears it.
LOCATE_METHOD=""

# Set each time the main menu is shown. Install step 1 then hands every retry
# (a "no" while picking a game, a cancelled browse, a folder that isn't there)
# back to the main menu instead of showing its own Scan/Browse/Manual menu.
# Stays empty when an environment variable skips the menu, so step 1 keeps its
# own menu there and a retry can't loop back to a menu that never shows.
MAIN_MENU_SHOWN=""

# Set by a Tools item left without finishing, so the next pass of the
# main-menu loop opens the Tools menu instead of the main menu.
OPEN_TOOLS_MENU=""

# Set by Tools → [E]AX Unified install (or EAX_RESTORE_ACTION=eax-unified).
EAX_UNIFIED_MODE=""

# Set by Tools → [M]usic install (or EAX_RESTORE_ACTION=directmusic).
DIRECTMUSIC_MODE=""

# Set by scan_game_libraries when the player picks the list's [M]anually
# ("manual") or [R]eturn ("return") instead of a game.
SCAN_NEXT=""

# Which Tools → Game settings item is running: "optional" (Game settings)
# or "speakers" (Speaker configuration), empty otherwise. See settings-flow.sh.
SETTINGS_TOOL_MODE=""

# paged_select's rows (label, and an optional dim detail per row), set by
# the caller just before it, and the number or letter it was answered with.
PAGED_LABELS=()
PAGED_DETAILS=()
PAGED_CHOICE=""

# checklist_select's starting ticks, set by a caller just before it (1/0 per
# item); empty means everything starts ticked.
CHECKLIST_INITIAL=()
# checklist_select's per-item bodies (reason and rows), set the same way.
CHECKLIST_DETAILS=()
# Set by checklist_select: 1 when the answer was typed at its fallback prompt
# (no terminal to draw the list on), 0 when it came from the tick list.
CHECKLIST_TYPED=0
# The rows detail_row / detail_heading collect for print_detail_rows.
DETAIL_LABELS=()
DETAIL_VALUES=()
# radio_select's starting item (1-based; empty means the first) and per-item
# descriptions, set by a caller just before it; RADIO_CHOICE is its answer.
RADIO_INITIAL=""
RADIO_DETAILS=()
RADIO_CHOICE=""

# Minimal hardcoded safety net for confirm_continue_if_eax_impossible, used
# only if ensure_game_database can't produce a file at all (e.g. first
# run, offline, no cache yet). Keeps the "this install is a functional
# no-op" warning working even before the JSON database is ever reachable.
# AppID 70 is Half-Life, whose original DirectSound3D/EAX audio was
# permanently removed by a 2013 engine update — a safe, well-known example
# to seed the safety net with.
declare -A EAX_IMPOSSIBLE_FALLBACK_STEAM=(
    [70]=1
)

# Launchers (name:settings file) the player skipped waiting for this run.
declare -gA LAUNCHER_SKIPPED=()
