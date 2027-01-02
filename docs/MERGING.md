# How changes reach main

One full run of GitHub's checks takes long and needs nine machines, and every Crumpet
repository shares the same few. So finished changes are joined first and tested once,
together, and GitHub's merge queue sees to it that main only ever holds what was tested.

```
change A ─┐
change B ─┼─ scripts/join.py ─ tested here ─ one pull request ─ merge queue ─ main
change C ─┘
```

## Joining

Two to five changes that are approved and reviewed, and not under work any more:

```sh
python3 scripts/join.py --branch join/2027-01-05 219 190 200
```

It merges each into a new branch, in that order, settles the clashes that are only two
changes adding texts to the same language file, and stops at any other for a person to settle.
Run again with the same words, it goes on from there. Then come the checks in
[CLAUDE.md](../CLAUDE.md), once for all of them, and one pull request with the list
that the script prints.

- Changes that build on one another go in together, in their order.
- A change that is large, or that could hurt what a person has saved, goes alone: if something
  is wrong after all, it is found and taken back more easily.
- If the joined branch fails, the checks say which part. Take that change out (make the branch
  again without it) and let the others go on.
- A pull request from somebody's own copy of the repository can change after it was read. It
  goes in only with the commit that was read, by its whole name of 40 letters: `231@<commit>`.
- A change that is taken out, or that its author changed since, needs a new branch: the script
  refuses to go on with one that holds another change than it was asked for. What was committed on
  the joined branch itself, to make the changes fit, it names under the list.
- The approval is for each change, by the maintainer. Joining adds none.

## The queue

`docs/merge-queue.json` is the rule for main as GitHub keeps it. Only the maintainer can put it in
place: in the repository's Settings, first "Allow merge commits" under General, then under
Rules, Rulesets, New ruleset, Import a ruleset. Pull requests that were open before need one push
before they can go in, or main taken in: until then nothing has said "ready to merge" on them, and
a run started by hand uses the branch's own older `ci.yml`, which has no such check.

- "Merge when ready" puts a pull request in the queue once "ready to merge" has passed on it.
  GitHub then tries it on top of the newest main and of what is ahead of it, and merges it
  if that passes as well.
- "ready to merge" is the only check the rule asks for, and stands for every other job
  (`.github/workflows/ci.yml`). A new job goes into its `needs`, or it counts for nothing.
- The check is decided by the change's own copy of `ci.yml`. A change to `.github/workflows/` or
  to a script that it runs is therefore read, and never judged by the green mark alone.
- Nothing is pushed to main itself any more, a release's version commit included.
- The queue uses merge commits. That is how GitHub knows that the pull requests in a joined one are
  merged too, and why a branch built on another does not clash with it afterwards, as it did
  when each was squashed into a new commit. `git log --first-parent` shows main with one line
  for each.
- A draft gets only the quick checks, and "ready to merge" fails on it. Work on a draft, and mark
  it ready once. Where a draft needs Windows, macOS or Android tried, start the whole run by
  hand: `gh workflow run ci.yml --ref <branch>`.
- The queue takes out a pull request that clashes with one ahead of it. Join those two instead.
