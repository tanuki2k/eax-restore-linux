"""Finds the installed Steam and Heroic games, and tells whether a game or its
prefix's wineserver is running. No dependencies beyond the standard library."""
import json, os, re

HOME = os.path.expanduser("~")
STATE = os.path.join(os.environ.get("XDG_STATE_HOME", os.path.join(HOME, ".local/state")),
                     "eax-restore-linux", "profiler")


def _rd(path, mode="rb", **kw):
    with open(path, mode, **kw) as f:
        return f.read()


def _wr(path, data):
    with open(path, "wb" if isinstance(data, bytes) else "w") as f:
        f.write(data)


# ---------------------------------------------------------------- library

def steam_roots():
    return [p for p in (HOME + "/.local/share/Steam", HOME + "/.steam/steam",
                        HOME + "/.var/app/com.valvesoftware.Steam/.local/share/Steam",
                        HOME + "/.var/app/com.valvesoftware.Steam/data/Steam") if os.path.isdir(p)]


def _vdf_fields(text):
    return dict(re.findall(r'"([^"]+)"\s+"([^"]*)"', text))


def steam_libs():
    """Every Steam library's steamapps folder (default library plus libraryfolders.vdf entries)."""
    libs, seen = [], set()
    for root in steam_roots():
        real = os.path.realpath(root)
        if real in seen:
            continue
        seen.add(real)
        libs.append(os.path.join(root, "steamapps"))
        try:
            vdf = _rd(os.path.join(root, "steamapps", "libraryfolders.vdf"), "r", errors="replace")
        except OSError:
            continue
        for p in re.findall(r'"path"\s+"([^"]+)"', vdf):
            libs.append(os.path.join(p, "steamapps"))
    out = []
    for lib in libs:
        if os.path.isdir(lib) and os.path.realpath(lib) not in [os.path.realpath(x) for x in out]:
            out.append(lib)
    return out


def steam_games():
    out, done = [], set()
    for lib in steam_libs():
        for fn in os.listdir(lib):
            m = re.match(r"appmanifest_(\d+)\.acf$", fn)
            if not m or (lib, m.group(1)) in done:
                continue
            done.add((lib, m.group(1)))
            f = _vdf_fields(_rd(os.path.join(lib, fn), "r", errors="replace"))
            gdir = os.path.join(lib, "common", f.get("installdir", ""))
            if f.get("installdir") and os.path.isdir(gdir) and not re.search(r"Proton|Steam Linux Runtime|Steamworks", f.get("name", "")):
                out.append({"store": "steam", "id": int(m.group(1)), "name": f.get("name", ""),
                            "dir": gdir, "prefix": os.path.join(lib, "compatdata", m.group(1), "pfx"),
                            "prefix_root": os.path.join(lib, "compatdata", m.group(1)), "lib": lib})
    return out


def heroic_games():
    out = []
    for root in (HOME + "/.config/heroic", HOME + "/.var/app/com.heroicgameslauncher.hgl/config/heroic"):
        try:
            inst = json.loads(_rd(os.path.join(root, "gog_store", "installed.json")))["installed"]
        except (OSError, ValueError, KeyError):
            continue
        for g in inst:
            app = g.get("appName")
            prefix = None
            try:
                prefix = json.loads(_rd(os.path.join(root, "GamesConfig", app + ".json")))[app].get("winePrefix")
            except (OSError, ValueError, KeyError):
                pass
            title = app
            try:
                for e in json.loads(_rd(os.path.join(root, "store_cache", "gog_library.json"))).get("games", []):
                    if e.get("app_name") == app:
                        title = e.get("title", app)
            except (OSError, ValueError):
                pass
            out.append({"store": "gog", "id": int(app) if str(app).isdigit() else app, "name": title,
                        "dir": g.get("install_path", ""), "prefix_root": prefix, "prefix": prefix and os.path.join(prefix, "pfx") if prefix and os.path.isdir(os.path.join(prefix, "pfx")) else prefix})
    return out


def library():
    return steam_games() + heroic_games()


# ---------------------------------------------------------------- process control

def _cmdlines():
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            yield int(pid), _rd(f"/proc/{pid}/cmdline").replace(b"\0", b" ").decode("utf-8", "replace")
        except OSError:
            continue


# Any file name the database allows (no path separators, no control characters);
# the whole-name match in _runs_exe is what keeps a short name from hitting other processes.
EXE_RE = re.compile(r"^[^/\\\x00-\x1f]{1,100}\.exe$", re.I)


def valid_exe(exe):
    """A bare exe file name; anything shorter or looser would match (and stop) unrelated processes."""
    return isinstance(exe, str) and bool(EXE_RE.match(exe))


def _runs_exe(exe, cmdline):
    # Whole file name only: after a path separator or quote (or at the start), before a
    # quote, space or the end. A bare space before it would also match "Star Trek EF2.exe" for "EF2.exe".
    return re.search(r'(^|[\\/"])' + re.escape(exe) + r'("| |$)', cmdline, re.I) is not None


def game_running(exe):
    return valid_exe(exe) and any(_runs_exe(exe, c) for pid, c in _cmdlines() if pid != os.getpid())


def wineserver_running(prefix):
    for pid, c in _cmdlines():
        if "wineserver" in c:
            try:
                env = _rd(f"/proc/{pid}/environ").split(b"\0")
            except OSError:
                continue
            if any(e.startswith(b"WINEPREFIX=") and prefix.encode().rstrip(b"/") in e for e in env):
                return True
    return False


if __name__ == "__main__":
    print(json.dumps(library(), indent=1))
