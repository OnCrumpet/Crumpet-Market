---
name: every-layout
description: Add a setting, button or other control to Market on the desk, the phone and the TV.
---

# Something new to press, on the desk, the phone and the TV

**Follow one that is there.** Do not read the big files (`tv.slint`, `details.slint`,
`types.slint`) through. Take the nearest control of the same kind and look for its name in
both spellings; that shows every place the new one needs:

```sh
grep -rnE "AutoUpdate\b|auto_update|auto-update" crates/app/src crates/app/ui | cut -c1-160
```

For a setting that is on or off, those places are:

| Where | What |
|---|---|
| `src/state.rs`, `Settings` | the field that is kept. Old files lack it, so its default must be right |
| `ui/types.slint`, `Store` | `in property <bool> x` and `callback set-x(bool)` |
| `src/wiring.rs` | `on!(on_set_x, …)`, one call and no logic |
| `src/settings.rs` | shows it (`store.set_x(…)`) and changes it. A `Change` of its own if a PIN should guard it |
| `ui/settings-words.slint` | its explanation, once for all layouts |
| `ui/settings.slint` | the row for the desk and the phone |
| `ui/tv.slint` | three places: its number among the rows (`property <int> …-row`; those after it count on from it), what OK does on that number, and the `TvSetting` with `focused` and `clicked` |

What decides anything goes in Crumpet Fetch, not here.

1. Write it in all three. A TV that shows it another way says how in `tests/tv-owed.txt`.
2. Its words: the `words` skill. Every control has an `accessible-label` that says what it
   does without the screen beside it.
3. Tests, in `crates/app/tests/ui/`: one that presses it and looks at what was saved, one
   with the TV's arrows and OK, also for the rows below it. See each fail with the fault put in.
4. `cargo test -p crumpet-market --test parity --test contrast`, and
   `--test ui <name>` for yours.
5. Look at it: the `try-it` skill, on the desk, on a phone 412 wide, on a TV, and once in
   German, whose words are long.
6. A file in `changelog.d/`. `PRIVACY.md` too if it sends or keeps something new.
