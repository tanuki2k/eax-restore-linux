import os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
import dbio


class BuildState(unittest.TestCase):
    GAME = {"$schema": "../schema.json", "name": "T", "stores": {"steam": {"id": 1}}, "eax": {"api": "openal"}}

    def built(self, game=None, **over):
        e = dbio.built_forms({"t": game or self.GAME})["t"]
        e.update(over)
        return {"t": e}

    def test_current_when_the_built_entry_matches_the_file(self):
        self.assertEqual(dbio.build_state("games", "t", self.GAME, self.built())["state"], "current")

    def test_changed_names_the_fields_that_differ(self):
        s = dbio.build_state("games", "t", {**self.GAME, "notes": "x", "name": "U"}, self.built())
        self.assertEqual((s["state"], s["fields"]), ("changed", ["name", "notes"]))

    def test_an_unknown_game_is_built_with_tested_false_and_a_verified_one_without(self):
        unknown = self.built()["t"]
        self.assertEqual((unknown["tested"], unknown["stores"]["steam"]["compatibility"]), (False, "unknown"))
        verified = self.built({**self.GAME, "compatibility": "verified"})["t"]
        self.assertNotIn("tested", verified)
        self.assertEqual(verified["stores"]["steam"]["compatibility"], "verified")
        self.assertEqual(dbio.build_state("games", "t", {**self.GAME, "compatibility": "verified"}, self.built())["fields"],
                         ["compatibility", "stores", "tested"])

    def test_new_when_not_built_yet_and_draft_never_built(self):
        self.assertEqual(dbio.build_state("games", "t", self.GAME, {})["state"], "new")
        self.assertEqual(dbio.build_state("drafts", "t", self.GAME, self.built())["state"], "draft")

    def test_schema_line_and_key_order_do_not_count_as_changes(self):
        reordered = {"eax": {"api": "openal"}, "stores": {"steam": {"id": 1}}, "name": "T"}
        self.assertEqual(dbio.build_state("games", "t", reordered, self.built())["state"], "current")

    def test_setting_counts(self):
        s = lambda verified=None: {"title": "t", "reason": "r", "changes": {}, **({"verified": verified} if verified is not None else {})}
        self.assertEqual(dbio.setting_counts({"name": "T"}), {"settings": 0, "unverified": 0})
        self.assertEqual(dbio.setting_counts({"game_config": {"files": {"a": {}}}}), {"settings": 0, "unverified": 0})
        g = {"game_config": {"audio_settings": [s(True), s()], "optional_settings": [s(False)]}}
        self.assertEqual(dbio.setting_counts(g), {"settings": 3, "unverified": 2})
        g["install"] = {"alsoft_ini": {"reverb": {"boost": "6"}}}
        self.assertEqual(dbio.setting_counts(g)["unverified"], 3)
        g["install"]["alsoft_verified"] = True
        self.assertEqual(dbio.setting_counts(g)["unverified"], 2)

    def test_every_real_game_has_a_state(self):
        for g in dbio.list_games():
            self.assertIn(g["build"]["state"], ("current", "changed", "new", "draft"))


class NewStub(unittest.TestCase):
    def test_stub_with_store_validates_and_slug_collides(self):
        gid = "zz-profiler-test"
        path = dbio._path("games", gid)
        try:
            r = dbio.new_stub(gid, "ZZ Test", "steam", 999999)
            self.assertEqual(r["errors"], [])
            self.assertEqual(dbio.load("games", gid)["stores"], {"steam": {"id": 999999, "id_source": "local_install_verified"}})
            r2 = dbio.new_stub(gid, "ZZ Test", "gog", 5)
            self.assertEqual(r2["id"], gid + "-5")
            with self.assertRaises(ValueError):
                dbio.new_stub(gid, "ZZ Test")
        finally:
            for g in (gid, gid + "-5"):
                if os.path.exists(dbio._path("games", g)):
                    os.remove(dbio._path("games", g))



class Preview(unittest.TestCase):
    def test_preview_empty_for_unchanged_and_one_line_for_a_rename(self):
        g = dbio.load("games", "quake-4")
        self.assertTrue(dbio.preview("games", "quake-4", g)["same"])
        g["name"] = "Quake IV"
        d = dbio.preview("games", "quake-4", g)
        self.assertFalse(d["same"])
        self.assertEqual([l for l in d["diff"].splitlines() if l[:1] in "+-" and l[:3] not in ("+++", "---")],
                         ['-  "name": "Quake 4",', '+  "name": "Quake IV",'])
        self.assertTrue(dbio.preview("games", "zz-not-there", {"name": "x", "stores": {}, "eax": {"api": "openal"}})["new_file"])


class Existing(unittest.TestCase):
    def test_every_game_file_validates(self):
        bad = {}
        for g in dbio.list_games():
            e = dbio.validate(dbio.load(g["folder"], g["id"]))
            if e:
                bad[g["id"]] = e
        self.assertEqual(bad, {})


if __name__ == "__main__":
    unittest.main()


if __name__ == "__main__":
    unittest.main()

