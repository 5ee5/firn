# Progress

| Phase | What | State |
| --- | --- | --- |
| 0 | Read Tessera; `docs/DESIGN.md`; fonts; skeleton | done |
| 1 | Core: field, RNG, sweep and flood, chording, marks, win and lose, 3BV | done |
| 2 | Solver, no-guess generator, `docs/GENERATION.md` | done |
| 3 | Desktop playable: rendering, layout, mouse and keyboard, screens | next |
| 4 | Touch input and the phone layout | |
| 5 | Sound, music, motion, themes, saves, stats, gallery, replays, daily | |
| 6 | Android build, haptics, `linux/install.sh`, README | |

## Notes

- **Phase 1.** `cargo run` prints a board as text for now. macroquad joins `Cargo.toml` in
  phase 3, when something uses it. Until then `main.rs` allows dead code, since the rules have
  no caller but their tests.
- **Phase 2.** 60 tests. The solver is checked three ways: against every possible arrangement of
  mines on small boards, against a plain whole-board version of itself, and by a bot that wins
  whole games through the game's own moves seeing only open numbers. Expert boards take under a
  millisecond to make (release build), and the packed fallback was never used in 9,500 boards.
- **Tooling.** This machine has no display, so screenshots are taken under Xvfb in a throwaway
  Docker image (`mines-xvfb`, not part of the repo). The Android image is `mines-apk`, built from
  `android/Dockerfile`.
