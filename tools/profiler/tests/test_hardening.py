"""Profiler hardening: shared Heroic prefix, API key file, ids, unfinished text."""
import json, os, stat, sys, tempfile, unittest
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
import ai, cleanup, library  # noqa: E402


def write(p, text="x"):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w") as f:
        f.write(text)


class Hardening(unittest.TestCase):
    def test_heroic_shared_prefix_is_not_deletable(self):
        with tempfile.TemporaryDirectory() as home:
            conf = f"{home}/.config/heroic"
            write(f"{conf}/config.json", json.dumps({"defaultSettings": {"winePrefix": f"{home}/Games/Heroic/Prefixes"},
                                                    "defaultWinePrefixDir": f"{home}/Games/Heroic/Prefixes"}))
            shared = f"{home}/Games/Heroic/Prefixes/shared"
            write(f"{shared}/drive_c/x")
            with mock.patch.object(library, "HOME", home):
                self.assertIn(os.path.realpath(shared).lower(), cleanup.heroic_shared_prefixes())
                with self.assertRaises(cleanup.Blocked):
                    cleanup.check_prefix_root(shared, "gog")

    def test_api_key_file_is_owner_only_even_after_a_loose_leftover(self):
        with tempfile.TemporaryDirectory() as t:
            cfg = f"{t}/c/ai.json"
            os.makedirs(os.path.dirname(cfg))
            write(cfg + ".tmp", "old"); os.chmod(cfg + ".tmp", 0o644)
            with mock.patch.object(ai, "CONFIG", cfg):
                ai._write_config({"anthropic_api_key": "k"})
            self.assertEqual(stat.S_IMODE(os.stat(cfg).st_mode), 0o600)


if __name__ == "__main__":
    unittest.main()


class IdAndValues(unittest.TestCase):
    def test_an_id_with_a_trailing_newline_is_not_an_id(self):
        import dbio
        self.assertIsNotNone(dbio.ID_RE.match("abc"))
        self.assertIsNone(dbio.ID_RE.match("abc\n"))

    def test_unfinished_todo_text_blocks_sending(self):
        import submit
        g = {"name": "T", "stores": {"steam": {"id": 1}}, "eax": {"api": "directsound3d"},
             "game_config": {"files": {}, "audio_settings": [{"title": "TODO title", "reason": "TODO reason", "changes": {}}]}}
        with mock.patch.object(submit, "gh_login", lambda: "x"):
            self.assertTrue(any("TODO" in e for e in submit.prepare("games", "t", g)["errors"]))

    def test_a_retail_only_game_needs_no_store_id_to_send(self):
        import submit
        g = {"name": "T", "exe": "t.exe", "marker_files": ["t.u"], "eax": {"api": "directsound3d"}}
        with mock.patch.object(submit, "gh_login", lambda: "x"):
            self.assertFalse(any("store" in e for e in submit.prepare("games", "t", g)["errors"]))


class Redaction(unittest.TestCase):
    def test_home_user_and_long_numbers_are_hidden_but_settings_stay(self):
        ctx = {"game": "T", "changes": [{"file": "/home/ben/.wine/user.reg", "key": "Name", "old": "ben", "new": "key 123456789012",
                                         "path": "C:\\Users\\ben\\Documents\\x.ini", "volume": "5"}]}
        out = json.dumps(ai.redact(ctx, home="/home/ben", user="ben"))
        for leaked in ("/home/ben", "123456789012", "Users\\\\ben"):
            self.assertNotIn(leaked, out)
        self.assertIn("Documents", out)
        self.assertIn('"volume": "5"', out)
