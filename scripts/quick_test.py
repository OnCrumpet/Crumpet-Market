#!/usr/bin/env python3
"""Tests of quick.py: what is chosen for which file, and that its table names parts there are.

    python3 scripts/quick_test.py
"""
import os
import unittest

import quick


class Choosing(unittest.TestCase):
    def of(self, *changed):
        return quick.chosen(changed, quick.parts())

    def test_every_line_of_the_table_is_still_true(self):
        known = quick.parts()
        files = {
            os.path.splitext(name)[0].replace("_", "-")
            for folder in ("src", "ui")
            for name in os.listdir(os.path.join(quick.ROOT, "crates/app", folder))
        }
        for name, parts in quick.ALSO.items():
            self.assertIn(name, files, "no such file any more")
            self.assertLessEqual(set(parts.split()), known, name)
        self.assertLessEqual({*quick.WIDELY.split(), *quick.SEEN.split()}, known)

    def test_a_file_brings_its_own_part_and_those_beside_it(self):
        self.assertEqual(self.of("crates/app/src/tips.rs"), (["tips"], [], True, [], []))
        self.assertEqual(self.of("crates/app/src/home_tabs.rs")[0], ["discover"])
        self.assertEqual(self.of("crates/app/src/needs/tests.rs")[0], ["first"])
        ui, programs, inside, _, _ = self.of("crates/app/ui/tv.slint")
        self.assertLessEqual({"tv", "tv_remote", "remote", "layouts"}, set(ui))
        self.assertEqual((programs, inside), (["contrast", "glyphs", "parity"], False))

    def test_what_is_not_known_is_looked_at_widely_and_never_passed_over(self):
        self.assertEqual(self.of("crates/app/src/made_up.rs")[0], sorted(quick.WIDELY.split()))
        self.assertEqual(self.of("Cargo.lock")[0], sorted(quick.WIDELY.split()))
        self.assertEqual(set(self.of("crates/app/tests/ui/main.rs")[0]), quick.parts())

        self.assertEqual(self.of("crates/app/build.rs")[0], sorted(quick.WIDELY.split()))
        self.assertEqual(self.of("packaging/made-up")[4], ["packaging/made-up"], "and said")

    def test_what_is_not_the_app_has_checks_of_its_own(self):
        self.assertEqual(self.of("crates/app/tests/tv-owed.txt")[1], ["parity"])
        self.assertIn("signin", self.of("crates/signin/src/main.rs")[3][0])
        self.assertIn("check.mjs", self.of("site/signin/seal.js")[3][0])
        for script in ("scripts/pins.py", "scripts/pins_test.py"):
            self.assertIn("scripts/pins_test.py", self.of(script)[3][0])
        for check in (check for path in ("scripts/pins.py", "site/signin/a") for check in self.of(path)[3]):
            self.assertTrue(os.path.exists(os.path.join(quick.ROOT, check.split()[-1])), check)

    def test_a_test_that_changed_is_run(self):
        self.assertEqual(self.of("crates/app/tests/ui/sales.rs"), (["sales"], [], False, [], []))
        self.assertEqual(self.of("crates/app/tests/offline.rs"), ([], ["offline"], False, [], []))
        self.assertEqual(self.of("README.md"), ([], [], False, [], []))


if __name__ == "__main__":
    unittest.main()
