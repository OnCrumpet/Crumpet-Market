#!/usr/bin/env python3
"""Look up and put in translations without opening the language files, which are large.

    words.py find <word> [<language> ...]    how texts holding this word are translated
    words.py put <file.json>                 put translations in
    words.py put -                           the same, from standard input

The file to put in: {"English text": {"de": "…", "fr": "…", …}, "A text that is gone": null}.
A counted text has its forms as the language files have them (`find` shows one). Run the
repository's own i18n script before (so the texts are known) and after (it checks gaps and forms).
"""
import json
import pathlib
import sys

# The repository this file is in, not the folder it is run from: Market and Browser often lie
# side by side, and the texts of one would go into the other.
REPOSITORY = pathlib.Path(__file__).resolve().parents[3]
MARKET, BROWSER = REPOSITORY / "crates/app/i18n", REPOSITORY / "src/i18n"
FOLDER = MARKET if MARKET.is_dir() else BROWSER
FILES = {p.stem: p for p in sorted(FOLDER.glob("*.json")) if p.stem != "en"}
INDENT = 1 if FOLDER == MARKET else 2


def read(code):
    return json.loads(FILES[code].read_text(encoding="utf-8"))


def find(word, codes):
    unknown = [code for code in codes if code not in FILES]
    if unknown:
        sys.exit(f"no such language: {', '.join(unknown)}")
    codes = codes or ["de"]
    tables = {code: read(code) for code in codes}
    hits = sorted({text for table in tables.values() for text in table if word.lower() in text.lower()}, key=len)
    for text in hits[:8]:
        print(text)
        for code in codes:
            print(f"  {code}: {json.dumps(tables[code].get(text), ensure_ascii=False)}")
    if len(hits) > 8:
        print(f"and {len(hits) - 8} longer ones")


def put(source):
    given = json.loads(sys.stdin.read() if source == "-" else pathlib.Path(source).read_text(encoding="utf-8"))
    # Everything is looked at before anything is written.
    wrong = []
    for text, said in given.items():
        if said is None:
            continue
        wrong += [f"{code} is missing: {text}" for code in FILES if not said.get(code)]
        wrong += [f"no such language, {code}: {text}" for code in said if code not in FILES]
    if wrong:
        sys.exit("\n".join(wrong))
    for code, path in FILES.items():
        table = read(code)
        for text, said in given.items():
            if said is None:
                table.pop(text, None)
            else:
                table[text] = said[code]
        path.write_text(json.dumps(table, ensure_ascii=False, indent=INDENT) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(given)} texts in {len(FILES)} languages")


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "find":
        find(sys.argv[2], sys.argv[3:])
    elif len(sys.argv) == 3 and sys.argv[1] == "put":
        put(sys.argv[2])
    else:
        sys.exit(__doc__)
