---
name: words
description: Add, change or remove a text on screen, in all twelve languages.
---

# A text on screen, in twelve languages

Never open `crates/app/i18n/*.json` or the `.po` files: 6 MB in all. `words.py`, beside
this file, looks things up in them and writes to them.

1. **In the code**, in English. How to write it, and counts, is in `CONTRIBUTING.md`, "Text
   in the interface". One word in Rust, or a text put together, also goes in `PUT_TOGETHER`
   in `scripts/i18n.py`. What is not for people gets `(not shown)` on its line.
   A text of a setting stands once, in `ui/settings-words.slint`, for all layouts.
2. `python3 scripts/i18n.py` lists what is not translated and what is no longer used, the
   first ten of each language.
3. **See how the same words were said before:**
   `python3 .claude/skills/words/words.py find "update" de ja ar`.
   German says "du", French "vous". Keep every `{}` and `{name}`.
4. **Put all eleven in at once:** write `{"English text": {"ar": "…", "de": "…", "es": "…",
   "fr": "…", "hi": "…", "it": "…", "ja": "…", "ko": "…", "pt": "…", "ru": "…", "zh": "…"},
   "A text no longer used": null}` to a file in the scratch folder, then
   `python3 .claude/skills/words/words.py put <file>`. A counted text has a list of forms:
   1 in ja, ko and zh, 3 in ru, 6 in ar, 2 in the others (`find` shows one).
5. `python3 scripts/i18n.py && python3 scripts/i18n.py --check`.
6. `cargo test -p crumpet-market --test languages --test cjk_font --test glyphs`. If the CJK
   font lacks a character, choose another word or run `scripts/cjk-font.py` (its first lines
   say how).
7. A renamed button: also look for its old name in `crates/app/tests/` and
   `scripts/screen-reader.sh`.

Say in the pull request that nobody who speaks the languages has read them.
