#!/usr/bin/env python3
"""Join several finished pull requests into one branch, so that they are tested once, together.

    python3 scripts/join.py --branch join/monday 219 190 200     pull requests of this repository
    python3 scripts/join.py --branch join/monday 219 my-branch   or branches that are here
    python3 scripts/join.py --branch join/monday 219 190 200     again, after settling a clash
    python3 scripts/join.py --branch join/monday 231@<commit>    somebody else's, as it was read

It starts the branch from origin's main and merges each in turn, in the order given. Nothing
is pushed. Each goes in with a merge commit of its own: when the joined pull request is merged
with a merge commit too, GitHub marks the others as merged by itself. (Squashed, it would not.)

Two changes that both add texts clash in every language's file without disagreeing on
anything. Those are settled here, text by text, and what scripts/i18n.py writes is written
again. Any other clash, and a text that two changes translate differently, is a person's to
settle: the script stops there, and run again with the same words it goes on from there.

What is joined runs here: this script starts some of the joined ones, and a build starts the
rest. So a pull request from a copy of the repository, which anybody can change at any time, is
taken only at the commit that was read and approved, named whole after an @.

That all of it builds is not known before it is built: two changes can fit in the text and
not in the program. So after this come the checks in CLAUDE.md.
"""
import argparse
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORDS = "crates/app/i18n/"
REPOSITORY = "OnCrumpet/Crumpet-Market"
REWRITTEN = "The translations as scripts/i18n.py writes them for what was joined"


class Stop(Exception):
    """Something a person has to look at, in the words they are told."""


def git(*args, check=True):
    done = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, encoding="utf-8")
    if check and done.returncode:
        raise Stop(f"git {' '.join(args)}: {(done.stderr or done.stdout).strip()}")
    return done


def join_words(bases, ours, theirs):
    """One language's file out of two: every text that either side added or changed, without
    those that either took out. Also the texts on which the two disagree. (`bases` are the
    files both began from: more than one where branches took in each other's work. Where those
    differ on a text, nobody can say which side changed it.)"""
    out, both = dict(ours), []
    for text in dict.fromkeys(text for words in [*bases, theirs] for text in words):
        began = [base.get(text) for base in bases] or [None]
        here, there = ours.get(text), theirs.get(text)
        if here == there:
            continue
        if any(was != began[0] for was in began) or (here != began[0] and there != began[0]):
            both.append(text)
        elif there == began[0]:
            continue
        elif there is None:
            out.pop(text, None)
        else:
            out[text] = there
    return out, both


def written(path):
    """Is this one of the files that scripts/i18n.py writes?"""
    return path == WORDS + "en.json" or path.startswith(WORDS + "po/")


def words_at(what):
    """A language's file as some commit, or one side of a clash, has it. None: it has none."""
    found = git("show", what, check=False)
    if found.returncode:
        return None
    try:
        return json.loads(found.stdout)
    except json.JSONDecodeError:
        raise Stop(f"{what} cannot be read.") from None


def settle(name):
    """Settle what can be settled of a merge that clashed. Stops where that is not all."""
    left = []
    for path in git("diff", "--name-only", "--diff-filter=U", "-z").stdout.split("\0"):
        if not path:
            continue
        if written(path):
            if any(git("cat-file", "-e", f":{stage}:{path}", check=False).returncode for stage in (2, 3)):
                left.append(f"{path} (one side took it away or gave it another name)")
                continue
            # Written again below, from the other languages' files.
            git("checkout", "--ours", "--", path)
        elif path.startswith(WORDS) and path.endswith(".json"):
            ours, theirs = (words_at(f":{stage}:{path}") for stage in (2, 3))
            if ours is None or theirs is None:
                left.append(f"{path} (one side took it away or gave it another name)")
                continue
            began = git("merge-base", "--all", "HEAD", "MERGE_HEAD").stdout.split()
            bases = [words_at(f"{at}:{path}") for at in began]
            if None in bases and (before := words_at(f":1:{path}")) is not None:
                # It had another name there, and git knows which, but of one beginning only.
                if len(bases) > 1:
                    left.append(f"{path} (it had another name before)")
                    continue
                bases = [before]
            words, both = join_words([base or {} for base in bases], ours, theirs)
            with open(os.path.join(ROOT, path), "w", encoding="utf-8", newline="\n") as file:
                file.write(json.dumps(dict(sorted(words.items())), ensure_ascii=False, indent=1) + "\n")
            if both:
                left.append(f"{path} (joined, with ours where the two differ: {json.dumps(both, ensure_ascii=False)})")
                continue
        else:
            left.append(path)
            continue
        git("add", "--", path)
    if left:
        raise Stop(
            f"{name} clashes with what is joined already. Settle these, 'git add' them, 'git commit', "
            "and run this again:\n  " + "\n  ".join(left)
            + "\n(In Cargo.toml and Cargo.lock the newer Crumpet Fetch and Crumpet Kit stay: scripts/pins.py "
            "says whether one is older than main's.)"
        )
    # (Without git's own remarks about the clash.)
    git("commit", "--no-edit", "--cleanup=strip")


def told(number):
    """What GitHub says of a pull request."""
    answer = subprocess.run(
        ["gh", "api", f"repos/{REPOSITORY}/pulls/{number}"], capture_output=True, encoding="utf-8"
    )
    if answer.returncode:
        raise Stop(f"GitHub did not say what pull request {number} is: {answer.stderr.strip()}")
    return json.loads(answer.stdout)


def may_join(request, read, before):
    """Stop unless this pull request may go in. `read` is the commit somebody read, if it was
    named; `before` holds the branches of those that go in ahead of it."""
    number, head = request["number"], request["head"]
    if request["state"] != "open" or request["draft"]:
        raise Stop(f"Pull request {number} is {'a draft' if request['draft'] else 'not open'}.")
    # (The whole name: another commit can be made to begin with the same few letters.)
    if read and head["sha"] != read:
        raise Stop(f"Pull request {number} is at {head['sha']}, and not at {read}. Was that what was read?")
    if not read and (head["repo"] or {}).get("full_name") != REPOSITORY:
        raise Stop(f"Pull request {number} comes from somebody's own copy: name the commit you read, {number}@...")
    if request["base"]["ref"] != "main" and request["base"]["ref"] not in before:
        raise Stop(f"Pull request {number} is built on {request['base']['ref']}: join that one first, by its number.")


def find(name, before):
    """The commit that a pull request or a branch is at, and what to call it."""
    number = re.fullmatch(r"(\d+)(?:@([0-9a-f]{7,40}))?", name)
    if not number:
        return git("rev-parse", "--verify", f"{name}^{{commit}}").stdout.strip(), name
    request = told(number[1])
    may_join(request, number[2], before)
    # (A branch of somebody's own copy may have any name.)
    if (request["head"]["repo"] or {}).get("full_name") == REPOSITORY:
        before.add(request["head"]["ref"])
    git("fetch", "origin", f"refs/pull/{number[1]}/head")
    at = git("rev-parse", "FETCH_HEAD").stdout.strip()
    if at != request["head"]["sha"]:
        raise Stop(f"Pull request {number[1]} changed just now. Run this again.")
    # (Anybody can write a title: nothing in it may close an issue, call somebody or stop the checks.)
    title = re.sub(r"[^\w ,.:;()'-]", "", request["title"])
    return at, f"#{number[1]} {title}"


def strangers(asked):
    """What is in this branch and was not asked for now: joined once and since left out of the
    list, or changed by its author. It would reach main without being named."""
    lines = git("log", "--first-parent", "--merges", "--format=%P\t%s", "origin/main..HEAD").stdout
    found = []
    for line in lines.splitlines():
        parents, subject = line.split("\t", 1)
        for at in parents.split()[1:]:
            ours = git("merge-base", "--is-ancestor", at, "origin/main", check=False).returncode == 0
            if not ours and at not in asked:
                found.append(f"{subject} ({at[:10]})")
    return found


def by_hand():
    """What somebody committed in this branch itself, to make the joined ones fit. That may be,
    but whoever approves the pull request is told."""
    lines = git("log", "--first-parent", "--no-merges", "--reverse", "--format=%h\t%s", "origin/main..HEAD").stdout
    commits = [line.split("\t", 1) for line in lines.splitlines()]
    return [f"{subject} ({at})" for at, subject in commits if subject != REWRITTEN]


def join(at, name):
    """Merge one in, unless it is in already. Was there anything to do?"""
    if git("merge-base", "--is-ancestor", at, "HEAD", check=False).returncode == 0:
        return False
    merged = git("merge", "--no-ff", "-m", f"Join {name}", at, check=False)
    if merged.returncode:
        if git("rev-parse", "--verify", "-q", "MERGE_HEAD", check=False).returncode:
            raise Stop(f"{name}: {(merged.stderr or merged.stdout).strip()}")
        settle(name)
    return True


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("--branch", required=True, help="the branch to join them in, made from origin's main")
    asked.add_argument("changes", nargs="+", help="pull requests (numbers, or number@commit) or branches, in order")
    asked = asked.parse_args()
    if asked.branch in ("main", "master"):
        raise Stop("Not in main: name a branch of its own.")
    settled = git("rev-parse", "--verify", "-q", "MERGE_HEAD", check=False).returncode
    if not settled or git("status", "--porcelain", "--untracked-files=no").stdout:
        raise Stop("There are changes here that are not committed (or a clash not settled yet: 'git commit').")
    before = set()
    found = [find(name, before) for name in asked.changes]
    git("fetch", "origin", "refs/heads/main:refs/remotes/origin/main")
    if git("rev-parse", "--verify", "-q", f"refs/heads/{asked.branch}", check=False).returncode:
        git("checkout", "--no-track", "-b", asked.branch, "origin/main")
    else:
        git("checkout", asked.branch)
        if others := strangers({at for at, _ in found}):
            raise Stop(f"{asked.branch} holds what was not asked for now. Start another branch. It holds:\n  "
                       + "\n  ".join(others))
        join("origin/main", "the newest main")
    for at, name in found:
        print(("joined   " if join(at, name) else "was in   ") + f"{at[:10]} {name}", flush=True)
    # (Not with --check: what a clash left is mended, and what is missing is said.)
    subprocess.run([sys.executable, "scripts/i18n.py"], cwd=ROOT, check=True)
    if git("status", "--porcelain", "--untracked-files=no").stdout:
        git("commit", "-a", "-m", REWRITTEN)
    failed = [
        check
        for check in (["i18n.py", "--check"], ["changelog.py", "--check"], ["pins.py"])
        if subprocess.run([sys.executable, f"scripts/{check[0]}", *check[1:]], cwd=ROOT).returncode
    ]
    print("\nFor the pull request:\n\n" + "\n".join(f"- {name} ({at[:10]})" for at, name in found))
    if more := by_hand():
        print("\nAlso in this branch, and in none of those:\n\n" + "\n".join(f"- {one}" for one in more))
    if failed:
        raise Stop("To mend before it is pushed: " + ", ".join(" ".join(check) for check in failed))
    print("\nNow build and test it (CLAUDE.md): what fits in the text may still not fit in the program.")


if __name__ == "__main__":
    try:
        main()
    except Stop as why:
        sys.exit(str(why))
