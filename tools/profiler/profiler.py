#!/usr/bin/env python3
"""Game profile editor: a local web UI over the game database.

    python3 tools/profiler/profiler.py [--port 8765] [--no-open] [--quit-when-closed]

Standard library only (plus `jsonschema` for validation). See tools/profiler/README.md."""
import argparse, json, os, re, subprocess, sys, threading, time, traceback, webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ai, cleanup, dbio, library, submit, update  # noqa: E402

WEB = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web")
SCRIPT = os.path.join(dbio.ROOT, "dist", "eax-restore-linux.sh")
JOBS = {}  # job name -> {"state": idle|running|done|error, "message": str}
LAST_PING = time.time()  # the page pings every 10 s; --quit-when-closed stops the server when they stop
SERVER = None
QUIET_QUIT_SECONDS = int(os.environ.get("EAX_PROFILER_QUIT_SECONDS", 180))  # generous: a hidden browser tab runs its timers about once a minute


def job(name, fn):
    """Runs fn in a thread; the page polls JOBS[name]."""
    if JOBS.get(name, {}).get("state") == "running":
        raise RuntimeError("a step is already running")
    JOBS[name] = {"state": "running", "message": "starting"}

    def say(msg):
        JOBS[name]["message"] = msg

    def run():
        try:
            fn(say)
            JOBS[name] = {"state": "done", "message": JOBS[name]["message"]}
        except Exception as e:  # noqa: BLE001 - shown in the UI
            traceback.print_exc()
            JOBS[name] = {"state": "error", "message": f"{type(e).__name__}: {e}"}
    threading.Thread(target=run, daemon=True).start()


def cleanup_plan(e, action):
    """What an action would do, or raises cleanup.Blocked with the reason."""
    steps = []
    if action in ("remove", "fresh") and e["state"] in ("installed", "orphan") and e.get("kind") == "manifest":
        steps.append(cleanup.plan_remove(e))
    elif action == "remove":
        raise cleanup.Blocked("There's no install of the script to remove here.")
    if action in ("prefix", "fresh") and e.get("prefix_root") and os.path.isdir(e["prefix_root"]):
        steps.append(cleanup.plan_reset_prefix(e))
    elif action == "prefix":
        raise cleanup.Blocked("This game has no prefix on disk.")
    if action == "fresh" and not steps:
        raise cleanup.Blocked("Nothing to clean up for this game.")
    return {"title": {"remove": "Remove the script's install", "prefix": "Delete the Wine prefix", "fresh": "Start fresh"}[action] + f": {e['name']}",
            "steps": steps}


def cleanup_run(e, action):
    def run(say):
        done = []
        if action in ("remove", "fresh") and e["state"] in ("installed", "orphan") and e.get("kind") == "manifest":
            if e["state"] == "installed" and not os.path.exists(SCRIPT):
                subprocess.run([os.path.join(dbio.ROOT, "build.sh")], check=True, capture_output=True, cwd=dbio.ROOT)
            say("removing the script's install...")
            done += cleanup.remove_install(e, SCRIPT, os.path.join(library.STATE, "cleanup"))
        if action in ("prefix", "fresh") and e.get("prefix_root") and os.path.isdir(e["prefix_root"]):
            say("deleting the prefix...")
            done += cleanup.reset_prefix(e)
        say("\n".join(done) or "Nothing to do.")
    return run


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def reply(self, obj, code=200, ctype="application/json"):
        body = obj if isinstance(obj, bytes) else json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Frame-Options", "DENY")
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}")

    def route(self, method):
        # Only the page itself and /api: no way to read arbitrary files.
        if self.headers.get("Host", "").split(":")[0] not in ("127.0.0.1", "localhost"):
            return self.reply({"error": "forbidden"}, 403)
        if method != "GET":
            # Any web page can send a POST to localhost; a cross-origin one
            # always carries Origin / Sec-Fetch-Site, and a JSON content type
            # can't be sent cross-origin without a preflight we never answer.
            origin = self.headers.get("Origin")
            site = self.headers.get("Sec-Fetch-Site")
            ctype = self.headers.get("Content-Type", "").split(";")[0].strip().lower()
            if (origin and origin != f"http://{self.headers.get('Host')}") \
                    or site not in (None, "same-origin", "none") or ctype != "application/json":
                return self.reply({"error": "forbidden"}, 403)
        p = self.path.split("?")[0]
        try:
            if method == "GET" and p in ("/", "/app.js", "/app.css"):
                fn = "index.html" if p == "/" else p[1:]
                ct = {"html": "text/html", "js": "text/javascript", "css": "text/css"}[fn.rsplit(".", 1)[1]]
                with open(os.path.join(WEB, fn), "rb") as f:
                    return self.reply(f.read(), ctype=ct + "; charset=utf-8")
            if method == "GET" and p == "/api/_sleep" and os.environ.get("PROFILER_DEBUG"):
                time.sleep(4)  # lets a headless screenshot wait for the async page load
                return self.reply(b"", ctype="image/gif")
            if method == "GET" and p == "/api/debug":
                return self.reply({"debug": bool(os.environ.get("PROFILER_DEBUG"))})
            if method == "GET" and p == "/api/schema":
                return self.reply(dbio.schema())
            if method == "GET" and p == "/api/games":
                return self.reply({"games": dbio.list_games(), "stale": dbio.stale_entries(), "ai": ai.available(), "ai_features": ai.settings()["features"]})
            m = re.match(r"^/api/game/(games|drafts)/([a-z0-9-]+)$", p)
            if m and method == "GET":
                g = dbio.load(*m.groups())
                return self.reply({"game": g, "errors": dbio.validate(g)})
            if m and method == "PUT":
                return self.reply(dbio.save(*m.groups(), self.body()))
            if p == "/api/cleanup" and method == "GET":
                return self.reply({"entries": [cleanup.describe(e) for e in cleanup.find_entries()],
                                   "launchers": {"steam": cleanup.launcher_running("steam"), "heroic": cleanup.launcher_running("gog")}})
            if p == "/api/cleanup/status" and method == "GET":
                return self.reply(JOBS.get("cleanup", {"state": "idle", "message": ""}))
            if p in ("/api/cleanup/plan", "/api/cleanup/run") and method == "POST":
                b = self.body()
                if b.get("action") not in ("remove", "prefix", "fresh"):
                    raise ValueError("unknown action")
                try:
                    e = cleanup.get_entry(b["eid"])
                    plan = cleanup_plan(e, b["action"])
                    if p.endswith("/plan"):
                        return self.reply(plan)
                    job("cleanup", cleanup_run(e, b["action"]))
                    return self.reply({"ok": True})
                except cleanup.Blocked as x:
                    return self.reply({"blocked": str(x)})
            m2 = re.match(r"^/api/preview/(games|drafts)/([a-z0-9-]+)$", p)
            if m2 and method == "POST":
                return self.reply(dbio.preview(*m2.groups(), self.body()))
            if method == "POST" and p == "/api/validate":
                return self.reply({"errors": dbio.validate(self.body())})
            if method == "POST" and p == "/api/new":
                b = self.body()
                return self.reply(dbio.new_stub(b["id"], b["name"], b.get("store"), b.get("store_id")))
            if method == "POST" and p == "/api/promote":
                b = self.body()
                dbio.promote(b["id"], b["from"], b["to"])
                return self.reply({"ok": True})
            ms2 = re.match(r"^/api/submit(/prepare)?/(games|drafts)/([a-z0-9-]+)$", p)
            if ms2 and method == "POST":
                prepare, folder, gid = ms2.groups()
                b = self.body()
                if prepare:
                    return self.reply(submit.prepare(folder, gid, b))
                return self.reply(submit.submit(folder, gid, b["game"], b.get("note", ""), bool(b.get("checked_install")),
                                                bool(b.get("checked_ids")), b.get("via", "gh")))
            if method == "POST" and p == "/api/rebuild":
                ok, msg = dbio.rebuild()
                return self.reply({"ok": ok, "message": msg})
            if method == "GET" and p == "/api/ai/status":
                return self.reply(ai.status())
            if method == "POST" and p == "/api/ai/settings":
                return self.reply(ai.save_settings(self.body()))
            if method == "POST" and p == "/api/ai/key":
                return self.reply(ai.save_key(self.body().get("key", "")))
            if method == "POST" and p == "/api/ai/key/forget":
                ai.forget_key()
                return self.reply({"ok": True})
            if method == "POST" and p == "/api/ai/cli":
                action = self.body().get("action")
                if action == "login":
                    ai.cli_login()
                elif action == "logout":
                    ai.cli_logout()
                else:
                    raise ValueError("unknown action")
                return self.reply({"ok": True})
            if method == "POST" and p == "/api/ai":
                b = self.body()
                return self.reply(ai.ask(b["task"], b.get("context", {})))
            if method == "GET" and p == "/api/ping":
                global LAST_PING
                LAST_PING = time.time()
                return self.reply({"ok": True})
            if method == "GET" and p == "/api/version":
                return self.reply(update.version())
            if method == "GET" and p == "/api/update":
                return self.reply(update.state())
            if method == "POST" and p == "/api/update":
                return self.reply(update.apply())
            if method == "POST" and p == "/api/quit":
                self.reply({"ok": True})
                threading.Thread(target=SERVER.shutdown, daemon=True).start()
                return
            if method == "GET" and p == "/api/library":
                return self.reply({"games": library.library()})
            return self.reply({"error": "not found"}, 404)
        except (submit.SubmitError, ai.AIError) as e:
            return self.reply({"error": str(e)}, 400)
        except (KeyError, ValueError, RuntimeError, FileNotFoundError) as e:
            return self.reply({"error": f"{type(e).__name__}: {e}"}, 400)
        except Exception as e:  # noqa: BLE001
            traceback.print_exc()
            return self.reply({"error": f"{type(e).__name__}: {e}"}, 500)

    def do_GET(self): self.route("GET")
    def do_POST(self): self.route("POST")
    def do_PUT(self): self.route("PUT")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8765)
    ap.add_argument("--no-open", action="store_true")
    ap.add_argument("--quit-when-closed", action="store_true", help="exit once the page has stopped pinging and no clean-up is running")
    a = ap.parse_args()
    global SERVER
    srv = SERVER = ThreadingHTTPServer(("127.0.0.1", a.port), H)
    url = f"http://127.0.0.1:{a.port}/"
    print(f"Game profile editor: {url}  (AI: {ai.available() or 'off - use Settings in the page, or set ANTHROPIC_API_KEY'})")
    threading.Thread(target=update.check, daemon=True).start()
    if not a.no_open:
        threading.Timer(0.5, lambda: webbrowser.open(url)).start()
    if a.quit_when_closed:
        def watch():
            while True:
                time.sleep(5)
                busy = any(j.get("state") == "running" for j in JOBS.values())
                if not busy and time.time() - LAST_PING > QUIET_QUIT_SECONDS:
                    srv.shutdown()
                    return
        threading.Thread(target=watch, daemon=True).start()
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
