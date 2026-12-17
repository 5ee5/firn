# Progress

| Phase | What | State |
| --- | --- | --- |
| 0 | Read Tessera; `docs/DESIGN.md`; fonts; skeleton | done |
| 1 | Core: field, RNG, sweep and flood, chording, marks, win and lose, 3BV | done |
| 2 | Solver, no-guess generator, `docs/GENERATION.md` | done |
| 3 | Desktop playable: rendering, layout, mouse and keyboard, screens | done |
| 4 | Touch input and the phone layout | done |
| 5 | Sound, music, motion, themes, saves, stats, gallery, replays, daily | next |
| 6 | Android build, haptics, `linux/install.sh`, README | |

## Notes

- **Phase 1.** `cargo run` prints a board as text for now. macroquad joins `Cargo.toml` in
  phase 3, when something uses it. Until then `main.rs` allows dead code, since the rules have
  no caller but their tests.
- **Phase 2.** 60 tests. The solver is checked three ways: against every possible arrangement of
  mines on small boards, against a plain whole-board version of itself, and by a bot that wins
  whole games through the game's own moves seeing only open numbers. Expert boards take under a
  millisecond to make (release build), and the packed fallback was never used in 9,500 boards.
- **Phase 3.** 99 tests. Playable with mouse and keyboard: title, custom board, pause, results,
  zoom and pan. Checked by screenshots (`MINES_SCREENSHOT`) in both layouts and by driving the
  window with real clicks and keys under Xvfb (xdotool): sweep, mark, chord, keyboard cursor,
  wheel zoom, drag, pause, lose, results. No sound, motion, saves or themes yet (phase 5); the
  only theme is First Light.
- **Phase 4.** 127 tests. `input/touch.rs` turns touch events and time into taps, long presses,
  pans and pinches, and `input/aim.rs` says what a tap on the lake does; both are pure and
  tested without a window. Tried under Xvfb with the mouse as a finger (`MINES_TOUCH`), and at
  a phone's size and density. Not yet tried on a real touch screen: that's phase 6, on the
  Android emulator.
- **Tooling.** This machine has no display, so screenshots are taken under Xvfb in a throwaway
  Docker image (`mines-xvfb`, not part of the repo). The Android image is `mines-apk`, built from
  `android/Dockerfile`.
