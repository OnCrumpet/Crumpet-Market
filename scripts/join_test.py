#!/usr/bin/env python3
"""Tests of join.py, with a made-up repository in a temporary folder and no network.

    python3 scripts/join_test.py
"""
import contextlib
import io
import json
import os
import re
import subprocess
import tempfile
import unittest
from unittest import mock

import join

GERMAN = join.WORDS + "de.json"
ENGLISH = join.WORDS + "en.json"
WRITTEN = join.WORDS + "po/de/market.po"
BEGAN = {"Open": "Öffnen", "Stop": "Halt"}


class Joining(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.at = os.path.join(folder.name, "here")
        os.makedirs(self.at)
        here = mock.patch.object(join, "ROOT", self.at)
        here.start()
        self.addCleanup(here.stop)
        # (As in a repository just cloned, and nothing of the machine's own settings.)
        self.git("init", "-q", "-b", "main")
        for name, value in [("user.name", "T"), ("user.email", "t@example.invalid"), ("commit.gpgsign", "false"),
                            ("core.autocrlf", "false")]:
            self.git("config", name, value)
        self.write("code.rs", "one\n")
        # The three scripts that join.py runs at the end: here they have nothing to say.
        for name in ("i18n", "changelog", "pins"):
            self.write(f"scripts/{name}.py", "")
        self.words(BEGAN)
        self.commit("start")
        there = os.path.join(folder.name, "there")
        subprocess.run(["git", "clone", "-q", "--bare", self.at, there], check=True)
        self.git("remote", "add", "origin", there)
        self.git("fetch", "-q", "origin")

    def git(self, *args):
        return subprocess.run(
            ["git", *args], cwd=self.at, check=True, capture_output=True, encoding="utf-8"
        ).stdout.strip()

    def write(self, path, text):
        path = os.path.join(self.at, path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as file:
            file.write(text)

    def words(self, german):
        def put(words):
            return json.dumps(dict(sorted(words.items())), ensure_ascii=False, indent=1) + "\n"

        self.write(GERMAN, put(german))
        self.write(ENGLISH, put({text: text for text in german}))
        self.write(WRITTEN, put(german))

    def german(self):
        with open(os.path.join(self.at, GERMAN), encoding="utf-8") as file:
            return json.load(file)

    def commit(self, subject):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", subject)
        return self.git("rev-parse", "HEAD")

    def branch(self, name, german=None, code=None, start="main", extra=None):
        self.git("checkout", "-q", "-B", name, start)
        if german:
            self.words(german)
        if code:
            self.write("code.rs", code)
        if extra:
            self.write(extra, name)
        at = self.commit(name)
        self.git("checkout", "-q", "main")
        return at

    def unsettled(self):
        return self.git("diff", "--name-only", "--diff-filter=U").split()

    def run_it(self, *words):
        said = io.StringIO()
        with mock.patch("sys.argv", ["join.py", "--branch", "joined", *words]), contextlib.redirect_stdout(said):
            join.main()
        return said.getvalue()

    def test_texts_added_side_by_side_are_all_kept(self):
        one = self.branch("one", {**BEGAN, "Pause": "Pause"})
        two = self.branch("two", {"Open": "Öffnen", "Play": "Spielen", "Stop": "Stopp"})
        self.assertTrue(join.join(one, "#1"))
        self.assertTrue(join.join(two, "#2"))
        self.assertEqual(self.german(), {"Open": "Öffnen", "Pause": "Pause", "Play": "Spielen", "Stop": "Stopp"})
        self.assertEqual(self.git("status", "--porcelain"), "")
        self.assertEqual(self.git("log", "-1", "--format=%B"), "Join #2")
        # Both are in the history, which is how GitHub knows that they are merged.
        for at in (one, two):
            self.git("merge-base", "--is-ancestor", at, "HEAD")
        self.assertFalse(join.join(one, "#1"), "what is in is not merged again")

    def test_a_text_translated_in_two_ways_is_asked_about(self):
        one = self.branch("one", {**BEGAN, "Open": "Aufmachen"})
        two = self.branch("two", {**BEGAN, "Open": "Starten"})
        join.join(one, "#1")
        with self.assertRaises(join.Stop) as why:
            join.join(two, "#2")
        self.assertIn('"Open"', str(why.exception))
        self.assertEqual(self.unsettled(), [GERMAN])

    def test_code_that_clashes_is_left_to_a_person(self):
        one = self.branch("one", code="two\n")
        two = self.branch("two", code="three\n")
        join.join(one, "#1")
        with self.assertRaises(join.Stop) as why:
            join.join(two, "#2")
        self.assertIn("code.rs", str(why.exception))
        self.assertEqual(self.unsettled(), ["code.rs"], "what is not settled is not marked as settled")
        # Settled by hand, it is in, and going on takes nothing twice.
        self.write("code.rs", "two\nthree\n")
        self.commit("settled")
        self.assertFalse(join.join(two, "#2"))

    def test_a_merge_that_never_began_is_not_called_joined(self):
        one = self.branch("one", extra="new.txt")
        self.write("new.txt", "the person's own, in the way")
        with self.assertRaises(join.Stop):
            join.join(one, "#1")

    def test_a_language_that_one_side_took_away_is_asked_about(self):
        one = self.branch("one", {**BEGAN, "Pause": "Pause"})
        self.git("checkout", "-q", "-b", "two")
        self.git("rm", "-q", GERMAN, WRITTEN)
        two = self.commit("two")
        self.git("checkout", "-q", "main")
        join.join(one, "#1")
        with self.assertRaises(join.Stop) as why:
            join.join(two, "#2")
        self.assertIn(GERMAN, str(why.exception))
        self.assertEqual(self.unsettled(), [GERMAN, WRITTEN], "nor is the file made from it kept in silence")

    def test_a_language_file_with_another_name_keeps_what_was_taken_out_of_it_out(self):
        many = {f"Text {n}": f"Wort {n}" for n in range(20)}
        began = self.branch("began", many)
        self.git("checkout", "-q", "-b", "one", "began")
        self.git("mv", GERMAN, join.WORDS + "at.json")
        self.write(join.WORDS + "at.json", json.dumps({**many, "Text 05": "Neu"}, ensure_ascii=False, indent=1) + "\n")
        one = self.commit("one")
        two = self.branch("two", {**{t: w for t, w in many.items() if t != "Text 5"}, "Text 051": "Auch"}, start="began")
        for first, then in ((one, two), (two, one)):
            self.git("checkout", "-q", "-B", "joined", began)
            join.join(first, "first")
            join.join(then, "then")
            with open(os.path.join(self.at, join.WORDS + "at.json"), encoding="utf-8") as file:
                german = json.load(file)
            self.assertNotIn("Text 5", german)
            self.assertEqual((german["Text 05"], german["Text 051"]), ("Neu", "Auch"))

    def test_a_file_that_cannot_be_read_is_not_taken_for_an_empty_one(self):
        one = self.branch("one", {**BEGAN, "Pause": "Pause"})
        self.git("checkout", "-q", "-b", "two")
        self.write(GERMAN, "{ broken\n")
        two = self.commit("two")
        self.git("checkout", "-q", "main")
        join.join(one, "#1")
        with self.assertRaises(join.Stop):
            join.join(two, "#2")
        self.assertIn(GERMAN, self.unsettled())

    def test_what_was_taken_out_stays_out_and_what_was_mended_stays_mended(self):
        self.assertEqual(
            join.join_words([BEGAN], {**BEGAN, "New": "Neu"}, {"Open": "Öffnen"}),
            ({"Open": "Öffnen", "New": "Neu"}, []),
        )
        # Taken out on one side and mended on the other: nobody can say which was meant.
        self.assertEqual(join.join_words([BEGAN], {"Open": "Öffnen"}, {**BEGAN, "Stop": "Stopp"})[1], ["Stop"])
        # Two beginnings that differ: nor here, whichever of them comes first.
        other = {**BEGAN, "Stop": "Stopp"}
        for bases in ([BEGAN, other], [other, BEGAN]):
            self.assertEqual(join.join_words(bases, BEGAN, other)[1], ["Stop"])

    def test_branches_that_took_in_each_other_lose_no_correction(self):
        one = self.branch("one", {**BEGAN, "Pause": "Pause"})
        two = self.branch("two", {**BEGAN, "Stop": "Stopp"})
        # Each takes in the other, and one then puts back what the other had changed.
        self.git("checkout", "-q", "one")
        join.join(two, "two")
        self.words({**self.german(), "Stop": "Halt", "A": "a"})
        one = self.commit("put back")
        self.git("checkout", "-q", "two")
        join.join(self.git("rev-parse", "one~2"), "one")
        self.words({**self.german(), "B": "b"})
        two = self.commit("another")
        self.git("checkout", "-q", "main")
        self.assertEqual(len(self.git("merge-base", "--all", one, two).split()), 2)
        join.join(one, "#1")
        with self.assertRaises(join.Stop) as why:
            join.join(two, "#2")
        self.assertIn('"Stop"', str(why.exception))

    def test_all_of_it_and_going_on(self):
        self.branch("one", extra="one.txt")
        self.branch("two", extra="two.txt")
        said = self.run_it("one", "two")
        self.assertIn("- one (", said)
        self.assertIn("- two (", said)
        self.assertNotIn("Also in this branch", said)
        self.assertIn("was in", self.run_it("one", "two"))
        self.write("fits.txt", "")
        self.commit("Made to fit")
        self.assertIn("Also in this branch, and in none of those:\n\n- Made to fit (", self.run_it("one", "two"))
        # One left out, or changed since: the branch still holds it, and the list would not say so.
        with self.assertRaises(join.Stop) as why:
            self.run_it("one")
        self.assertIn("Join two", str(why.exception))
        self.branch("two", extra="other.txt")
        with self.assertRaises(join.Stop):
            self.run_it("one", "two")

    def test_nothing_begins_over_work_that_is_not_committed(self):
        self.branch("one", extra="one.txt")
        self.write("code.rs", "not committed\n")
        with self.assertRaises(join.Stop):
            self.run_it("one")
        # A clash settled as it was, and not committed yet: git calls that clean.
        self.git("checkout", "-q", "code.rs")
        one, two = self.branch("one", code="two\n"), self.branch("two", code="three\n")
        join.join(one, "#1")
        with self.assertRaises(join.Stop):
            join.join(two, "#2")
        self.git("checkout", "-q", "--ours", "code.rs")
        self.git("add", "code.rs")
        self.assertEqual(self.git("status", "--porcelain"), "")
        with self.assertRaises(join.Stop) as why:
            self.run_it("one", "two")
        self.assertIn("not settled yet", str(why.exception))

    def test_a_check_that_fails_at_the_end_is_said(self):
        self.write("scripts/pins.py", "raise SystemExit(1)")
        self.git("checkout", "-q", "-b", "one")
        self.commit("one")
        with self.assertRaises(join.Stop) as why:
            self.run_it("one")
        self.assertIn("pins.py", str(why.exception))

    def test_which_pull_requests_may_go_in(self):
        def request(**other):
            ours = {"sha": "a" * 40, "ref": "x", "repo": {"full_name": join.REPOSITORY}}
            return {"number": 7, "state": "open", "draft": False, "head": ours, "base": {"ref": "main"}, **other}

        theirs = {"sha": "a" * 40, "ref": "x", "repo": {"full_name": "somebody/Crumpet-Market"}}
        join.may_join(request(), None, set())
        join.may_join(request(head=theirs), "a" * 40, set())
        join.may_join(request(base={"ref": "earlier"}), None, {"earlier"})
        refused = [
            (request(draft=True), None),
            (request(state="closed"), None),
            (request(), "b" * 40),
            (request(head=theirs), "a" * 39),
            (request(head=theirs), None),
            (request(head={**theirs, "repo": None}), None),
            (request(base={"ref": "earlier"}), None),
        ]
        for given, read in refused:
            with self.subTest(given=given, read=read), self.assertRaises(join.Stop):
                join.may_join(given, read, set())

    def test_a_title_brings_nothing_but_words(self):
        at = self.branch("one", extra="one.txt")
        self.git("push", "-q", "origin", "one:refs/pull/7/head")
        said = {"number": 7, "state": "open", "draft": False, "title": "It's fixes #5 @you [skip ci]\n\nmore",
                "head": {"sha": at, "ref": "one", "repo": {"full_name": join.REPOSITORY}}, "base": {"ref": "main"}}
        with mock.patch.object(join, "told", return_value=said):
            self.assertEqual(join.find("7", set()), (at, "#7 It's fixes 5 you skip cimore"))
            # Its own copy may be gone since: what was read is still there.
            said["head"]["repo"] = None
            self.assertEqual(join.find(f"7@{at}", set())[0], at)
            # Changed between the answer and the fetch.
            self.git("push", "-q", "-f", "origin", "main:refs/pull/7/head")
            with self.assertRaises(join.Stop):
                join.find(f"7@{at}", set())

    def test_main_itself_is_not_joined_in(self):
        self.branch("one", extra="one.txt")
        with mock.patch("sys.argv", ["join.py", "--branch", "main", "one"]), self.assertRaises(join.Stop) as why:
            join.main()
        self.assertIn("Not in main", str(why.exception))


class TheOneCheck(unittest.TestCase):
    def test_ready_to_merge_waits_for_every_other_job(self):
        with open(os.path.join(join.ROOT, ".github/workflows/ci.yml"), encoding="utf-8") as file:
            jobs = file.read().split("\njobs:\n")[1]
        names = set(re.findall(r"^  ([\w-]+):$", jobs, re.M)) - {"ready"}
        needed = re.search(r"^    needs: \[(.+)\]$", jobs.split("\n  ready:\n")[1], re.M)[1]
        self.assertEqual(set(needed.split(", ")), names)


if __name__ == "__main__":
    unittest.main()
