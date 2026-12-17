# Progress

| Phase | What | State |
| --- | --- | --- |
| 0 | Read Tessera; `docs/DESIGN.md`; fonts; skeleton | done |
| 1 | Core: field, RNG, sweep and flood, chording, marks, win and lose, 3BV | done |
| 2 | Solver, no-guess generator, `docs/GENERATION.md` | done |
| 3 | Desktop playable: rendering, layout, mouse and keyboard, screens | done |
| 4 | Touch input and the phone layout | done |
| 5 | Sound, music, motion, themes, saves, stats, gallery, replays, daily | done |
| 6 | Android build, haptics, `linux/install.sh`, README | done |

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
- **Phase 5.** 171 tests. Saves, stats, eight themes, the gallery and replays are in
  `save.rs` and `progress.rs`; the sounds in `synth.rs`, the music in `music.rs`, the motion in
  `fx.rs`, all pure and tested without a window or a sound card. Checked by screenshots: the
  three new pages in both layouts, a sweep's wave and the holes and cracks mid-motion, the
  results card with a best time and a new theme, several themes, reduced motion. Driven with
  real input: choosing a theme (and finding it kept on the next start) and watching a replay,
  which turned up two bugs, both fixed (a crash drawing the counters while watching, and a
  watched game being counted as a new win). **Not checked by ear:** this machine has no sound
  card, so the sounds and music have only been measured (levels, lengths, that the loop's ends
  meet, that every note is in the scale). `SFX_DUMP_DIR=/some/dir cargo test --release dump -- --ignored` writes them
  as WAV files to listen to.
- **Phase 6.** 174 tests. `./android/build-apk.sh` builds `mines.apk` (1.7 MB, armv7 and
  arm64, portrait, VIBRATE, signed with the key kept in `~/.config/mines-android`). The APK
  was installed and run on the Android emulator (Android 16, 1080 × 2400, its ARM code
  translated): the title comes up, a tap sweeps, a long press plants a sprig and the system
  logged the tick vibration from `rust.mines`, a one-finger drag pans a zoomed-in
  Intermediate lake without opening anything, Back pauses, Home pauses and coming back shows
  the pause card, Back on the title sends the app to the background, and `save` and
  `progress` appear in the app's private storage. Three faults were found there and fixed
  (decisions 59 to 61). `linux/install.sh` was run, and run again with `--uninstall`, against
  a throwaway home folder.
- **Not verified.** Nothing has been heard: no sound card here, and the emulator ran without
  audio. Pinch-zoom is unit tested and was tried with the wheel standing in, but never with
  two real fingers (`adb` can only send one). No real phone has run it, so real frame rates,
  the feel of the long press and of the vibration, and antialiasing on a real GPU are all
  still to see.
- **Tooling.** This machine has no display, so screenshots are taken under Xvfb in a throwaway
  Docker image (`mines-xvfb`, not part of the repo). The Android image is `mines-apk`, built from
  `android/Dockerfile`. The emulator test used a device made for it and removed afterwards.
