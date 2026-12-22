# Firn

A Minesweeper that never makes you guess, set on a frozen lake, in Rust with
[macroquad](https://macroquad.rs). It runs on the Linux desktop, played with the mouse or the
keyboard, and on Android phones, played with a finger.

Snow lies on the ice. Sweep it off cell by cell; the numbers scored in the ice say how many of
the cells round them are thin. Mark the thin ice with a spruce sprig and don't step on it.

![An Intermediate lake part swept, in the First Light theme](docs/screenshots/play.png)

<p>
  <img src="docs/screenshots/lost.png" width="49%" alt="Thin ice: the holes and the cracks, in the Rowan theme">
  <img src="docs/screenshots/expert.png" width="49%" alt="A Hard Expert lake in the Blue Hour theme">
</p>
<p>
  <img src="docs/screenshots/phone-title.png" width="32%" alt="The title screen on a phone">
  <img src="docs/screenshots/phone-play.png" width="32%" alt="A zoomed-in lake on a phone, in the Thaw theme">
  <img src="docs/screenshots/phone-results.png" width="32%" alt="The results card, in the Northern Lights theme">
</p>

Ready-made builds for Android and Linux are on the
[releases page](https://github.com/5ee5/firn/releases).

## Features

- **Four boards:** Beginner (9 × 9, 10 mines), Intermediate (16 × 16, 40), Expert (30 × 16, 99;
  turned to 16 × 30 on a tall screen) and Custom (6 to 40 cells a side, up to a quarter of
  them mined).
- **Hard mode:** Hard Intermediate and Hard Expert are the same sizes, but can't be cleared by
  looking at one or two numbers at a time. Somewhere on each you have to take three or more
  numbers together, and sometimes count the mines left. They still never need a guess, and
  have stats, best times, replays and gallery places of their own.
- **No guessing, ever.** The first cell you sweep is safe and opens an area, and every board
  can then be finished by logic alone: before a board is shown, a solver has played it through
  from that first cell without once needing luck. Boards that would need a guess are repaired,
  not thrown away, so there's no wait. The solver's rules, the method and its tests are in
  [docs/GENERATION.md](docs/GENERATION.md).
- **Every board comes from its seed.** The same seed and first cell give the same board, on
  any machine, upright or on its side.
- **Board codes:** every board has a short code, like `FIRN-E-7K3Q-X2M9`, on its results card.
  "Copy code" copies it; "Play a code" on the title screen takes one typed in or pasted, a
  whole message with a code in it included. The board comes back mine for mine, waiting at the
  same first cell, upright or on its side as suits the screen. A code with a typo in it is
  turned down, and it says what's wrong.
- **The daily lake:** one Intermediate board a day, the same for everyone, with its first cell
  marked so that it really is the same. Your best time for it is kept for the day. The day
  turns at midnight UTC. The title and the results count the days in a row you've cleared it,
  and a calendar on the Stats page shows the days you did and the ones you missed.
- **Hints:** stuck? "Show me" (or H) rings a cell that's certainly safe and lights the numbers
  that prove it, as few of them as will do. It doesn't sweep the cell for you. A game with a
  hint in it is marked "assisted": it counts in your stats like any other, but sets no best
  time and gets no gallery place or replay.
- **Race your best** (off by default, on the pause screen): a thin line fills as you sweep, and
  a red post on it shows how far your best game of that kind had got by the same time. The
  daily lake races today's best. Custom boards keep no best game, so they have no race.
- **Marks:** a sprig on thin ice; optionally a `?` drawn in the snow (off by default, on the
  pause screen). The counter shows the sprigs you have left.
- **Sweeping round a number** (chording): once a number has as many sprigs round it as it
  says, clicking or tapping it sweeps the rest of its neighbours.
- **Zoom and pan** for boards too big for the screen: the wheel and a drag on the desktop,
  two fingers and one on a phone, where Intermediate and Expert start zoomed in far enough to
  tap surely.
- **Stepping on thin ice** opens the hole, runs cracks from it, then shows every other weak
  spot and crosses out every sprig that was wrong, before the results card.
- **The look:** a frozen lake, all drawn in code with no image files (design notes in
  [docs/DESIGN.md](docs/DESIGN.md)).
  - Covered cells are pads of snow; swept ones are dark ice with the numbers scored into it.
  - A flag is a spruce sprig with a red ribbon; a mine is a hole in the ice.
  - **Themes:** eight times of day and year, each unlocked by playing: First Light (yours
    from the start), Blue Hour (clear a lake), Rowan (clear 5), Bog Lake (clear an
    Intermediate lake, or an Expert or daily one), Lantern Fair (clear 3 daily lakes), Thaw (3 lakes in a
    row), Northern Lights (clear an Expert) and Midwinter (clear 40). The numbers pass
    contrast tests against the ice in every one.
- **Motion:**
  - Snow leaves in a wave spreading from where you swept.
  - A sprig springs up when it's planted, and the counter rolls.
  - The hole opens, the cracks run, the other holes follow nearest first.
  - A cleared lake gets a skater's line across it.
- **Lake sound,** all synthesized in code at startup (no audio files):
  - **Effects:**
    - a broom of twigs for a sweep, longer with the ice singing under it for a wide opening;
    - a crunch of snow and a wooden knock when a sprig goes in;
    - a dull thud for a move that isn't allowed;
    - a dry crack and a long low boom under the ice when it gives way;
    - a run up a kantele for a cleared lake;
    - plucked notes and small bells for a best time and for a new theme.
  - **Music:** an original 30-second loop in 5/4, in four layers that come in as the lake is
    swept: a plucked kantele from the start, a bowed drone from a quarter swept, a frame drum
    with sleigh bells from half, and a flute with the tune for the last quarter. It drops to
    the kantele alone while paused. The music is made in the background after the game is
    on screen, so it comes in a moment after the title does.
- **Screens:**
  - a title screen that writes the name in swept ice, with the boards, the daily lake,
    Play a code, Gallery, Themes and Stats, and off to the side **Updates**, which says which
    version you have and opens the releases page in your browser. On Android it's **Get
    newest**, and your browser downloads the newest APK for you to open. The game never goes
    online itself, so it can't tell you whether that's newer than yours;
  - **Gallery:** your six best cleared lakes, the hardest and fastest first, each kept as its
    mines and hung as a small picture in the theme it was cleared in, with its time, 3BV and
    date;
  - **Themes:** every theme as a swatch, the locked ones frosted over with what opens them
    and how far along you are; choose any unlocked one;
  - **Stats:** under three tabs (Lakes, Hard and Daily), for each kind of board the games
    played and won, the current and longest run of wins, the best and average time, and 3BV a
    second (see below), with **Watch** to play back your best game of that kind move by move.
    The Daily tab has the calendar, back to the first day you cleared;
  - a pause screen that covers the lake, with switches for everything above and below that
    can be switched;
  - a results card with the time, the best time, 3BV, 3BV a second, the moves made, the board's
    code and any theme just unlocked, and "See the lake" to put the card aside.
- **3BV** is the fewest clicks a board can be cleared in with no marks; 3BV a second is how
  fast you cleared it by that measure, so times on easy and hard boards can be compared.
- **Easier to see and to hold,** each with a switch on the pause screen:
  - **Safe colours:** numbers in eight colours chosen to stay apart for colour-blind eyes, the
    same in every theme;
  - **Large numbers:** figures that nearly fill their cells;
  - **Left-handed:** the Sweep / Mark switch, Show me and the pause button change sides.
- **Reduced motion** makes every change instant. It's on the pause screen (or V), and
  `FIRN_REDUCED_MOTION=1` (or `0`) overrides it for one run. On Android it starts on when the
  system's "Remove animations" is on.
- **Vibration on Android:** a tick when a sprig goes in or comes out (the long press says
  it has marked while your finger is still down), a firm click for a cleared lake and a double
  click for thin ice. Vibrate on the pause screen turns it off.
- Settings, stats, themes, the gallery and the best games are saved.
- **A game in progress is kept.** Close the game or let the phone close it, and the lake
  comes back next time as you left it, paused, with its clock where it stopped.
- A resizable window. A tall window, or a phone held upright, gets the tall layout, with the
  counters above the lake and the Sweep / Mark switch under it.

## Build and run

```bash
cargo run --release
```

This needs a Rust toolchain, OpenGL, X11 (it falls back to Wayland) and ALSA for sound.
`cargo test` runs the unit tests, and `cargo clippy --all-targets` should be clean.

To put Firn in your Linux program list, run `./linux/install.sh`. It builds the game into
`~/.local/bin/firn` and adds its icon and a menu entry for your user, with no root needed.
Run it again after pulling to update, or with `--uninstall` to remove it. Your records and
settings stay either way.

`./linux/package.sh` makes the package on the releases page,
`target/firn-VERSION-linux-x86_64.tar.gz`: the game already built, with the same
`install.sh`, which then installs it without building. It's built in Docker on Debian 12, so
it runs on any system with glibc 2.34 (2021) or newer, not only on ones as new as yours.

## Android

Firn builds into an APK with [cargo-quad-apk](https://github.com/not-fl3/cargo-quad-apk).
The settings are in `[package.metadata.android]` in `Cargo.toml`:

- the package is `rust.firn`, shown as "Firn" (see below if you had 0.1.0);
- it targets Android SDK 31;
- it runs fullscreen in portrait;
- it builds for 32- and 64-bit ARM.

**If you have 0.1.0, bring your records over before you uninstall it.** Its package was
`rust.mines`. Android takes the new name for a different app, so this one installs beside the
old one and can't read its records unless that hands them over:

1. Install the newest 0.1.x from the releases page. It updates the old app, which is then
   called "Firn (old)".
2. Start this one, or open its Stats page. It fetches the records by itself, and Stats says how
   many games were added to the ones you've played here.
3. Uninstall the old app.

If nothing comes over (some phones don't let one app wake another), open Stats in the old app and
press **Copy my records**, then open Stats here and press **Bring my records over**.

It's done once. A game left part way in the old app doesn't come along. Later versions
install over this one as usual.

**To update,** press **Get newest** on the title screen, then open the file your browser has
downloaded. The browser may warn that an APK can be harmful, as it does for any, and the first
time Android asks you to allow installing from there. It only takes an update signed with the
same key as the app you have.

Edges are antialiased where the phone's GPU offers it and plain where it doesn't (the
emulator's software renderer, for one).

Build it in Docker, which has the SDK and NDK:

```bash
./android/build-apk.sh
```

The script builds `android/Dockerfile` first. That file is the `notfl3/cargo-apk` image with
current Rust and cargo-quad-apk from its GitHub master. The image's own Rust 1.79 and
cargo-quad-apk 0.1.4 can't build the game. The first run downloads the image (several GB)
and compiles everything; later runs are quick.

The script also:

- **keeps the debug signing key in `~/.config/firn-android`**, so each build installs over
  the last one. Set `FIRN_ANDROID_KEYS` to move it. Under `sudo`, `~` still means your home,
  not root's, so the key stays in the same place either way. Keys kept under the old name, in
  `~/.config/mines-android`, are copied over the first time.
- **gives the build files back to the repo folder's owner.** It reads the owner with `ls -n`,
  which works on Linux, BSD and macOS alike.

The APK lands in `target/android-artifacts/release/apk/`. With USB debugging on, install or
update it and read its log:

```bash
adb install -r target/android-artifacts/release/apk/firn.apk
adb logcat --pid=$(adb shell pidof -s rust.firn)
```

### Signing

`build-apk.sh` signs with the debug key it keeps. That's fine for your own phone but not for
giving to anyone else. For that, sign with a key of your own:

```bash
./android/sign-apk.sh
```

It builds the APK unsigned, then aligns, signs and checks it with the tools in the image,
and leaves `target/android-artifacts/release/apk/firn-VERSION.apk`.

The same file is in `for-release/firn.apk` beside it. **Every release needs that one, under
that name:** the **Get newest** button downloads `firn.apk` from the newest release, and finds
nothing if it isn't there.

- **The key is `~/.config/firn-android/release.keystore`** (set `FIRN_KEYSTORE` to keep it
  elsewhere). The first run makes it and asks you to choose a password; later runs ask for
  that password. `FIRN_KEYSTORE_PASSWORD` gives it without the prompt, for scripts.
- **Keep the keystore and its password safe, with a copy somewhere else.** They can't be
  made again.

Android only installs an update over an app signed with the same key. Sign every release
with the same keystore, and raise `version_code` in `Cargo.toml` each time. If the key is
lost, players have to uninstall to install a build signed with a new one, which deletes
their records. The same goes for switching between the debug key and your own.

## Controls

### Mouse and keyboard

| Mouse | Action |
| --- | --- |
| Click on snow | Sweep it |
| Right click on snow | Mark it: a sprig, then (with question marks on) a `?`, then nothing |
| Click or middle click on a number | Sweep round it, once it has its sprigs |
| Wheel | Zoom in and out, about the pointer |
| Drag | Move a zoomed-in lake |

A click counts only if it's let go on the cell it was pressed on, so sliding off a cell takes
the click back.

| Key | Action |
| --- | --- |
| Arrows or WASD | Move the cursor over the lake |
| Space or Enter | Sweep the cell under the cursor; play (title); new lake (results) |
| F | Mark the cell under the cursor or the mouse |
| + and −, 0 | Zoom in and out; the whole lake again |
| Esc or P | Pause, carry on; from the results or a page, back to the title; stop a replay |
| H | Show me: a cell that's safe, and the numbers that prove it |
| R | New lake |
| C | On the title: play a code. On the results: copy the lake's code |
| 1 to 6, D | On the title: Beginner, Intermediate, Expert, Custom, Hard Intermediate, Hard Expert, the daily lake |
| G, T, S | On the title: Gallery, Themes, Stats |
| U | On the title: Updates (Get newest on Android) |
| 1 to 8 | On the Themes page: choose a theme |
| Left and right | On the Stats page: the other tabs |
| Up and down | On the Stats page's Daily tab: the month before, the month after |
| M | Sound on / off |
| N | Music on / off |
| V | Reduced motion on / off |
| Q | Quit |

### Touch

| Gesture | Action |
| --- | --- |
| Tap snow | Sweep it (or mark it, with the switch on Mark) |
| Hold on snow | Mark it. A ring closes round the cell and the phone ticks; no need to lift |
| Tap a number | Sweep round it, once it has its sprigs |
| Sweep / Mark switch (under the lake) | What a tap on snow does |
| Show me button (beside the switch) | Ring a cell that's safe, and light the numbers that prove it |
| Two fingers | Pinch to zoom, and move the lake |
| One-finger drag | Move a zoomed-in lake |
| Pause button (top right) or Back | Pause |

**A tap is never taken for a pan, or a pan for a tap.** A finger that stays within 10 dp of
where it landed is tapping, and the tap goes to the cell it landed on. Once it has moved
further it's moving the lake, and that touch can't sweep or mark any more, even if it comes
back. A hold always marks, whatever the switch says, so the slow gesture can never open a
cell. A second finger cancels whatever the first was about to do.

Back pauses and resumes a game, goes from the results, a page or a replay to the title
screen, and from the title screen sends the app to the background. Switching away from the
app pauses the game.

## Saves

The settings (everything on the pause screen, the last board played and the custom board's
size) are stored as `key=value` lines in `$XDG_DATA_HOME/firn/save`.
The default is `~/.local/share/firn/save`. On macOS it's
`~/Library/Application Support/firn`, and on Windows it's `%APPDATA%\firn`. On Android
it's in the app's private storage, so uninstalling removes it.

Up to 0.1.0 the program was called `mines`, and so was this folder. On the desktop, the first
start that finds a `mines` folder and no `firn` one copies it over, so your records come along.
The old folder is left where it is.

Beside it, also as plain text: `progress` (the stats for each kind of board, the daily
lake's best time and the theme chosen), `gallery` (one line per lake) and `replay-beginner`,
`replay-intermediate`, `replay-expert`, `replay-hard-intermediate`, `replay-hard-expert` and
`replay-daily` (the best game of each kind: its
mines, its moves and when each was made) and `game` (the game in progress, if there is one: its
mines, its moves so far and its clock). A game counts from its first sweep. Starting a new lake or going
to the title gives up the one in progress, which counts as lost; closing the game keeps it
for next time. Custom boards have stats but no best time, gallery place or replay, and don't unlock
themes. A replay is played through when it's loaded and dropped if it doesn't end in a
cleared lake, as after a file was cut short.

Every write is atomic: the new contents go to a `.tmp` file beside the old one, are flushed
to disk and are renamed over it. A crash mid-write leaves the previous save, never half of
one.

## Fonts

Text uses Barlow Medium and SemiBold by Jeremy Tribby. It's built into the game under the
SIL Open Font License 1.1, which allows embedding. The license and notes are in
[`assets/fonts/`](assets/fonts/README.md).

## Development

- `FIRN_SEED=123` fixes the first board's seed; each board after it follows from the one
  before, so a whole session replays from its first seed.
- `FIRN_SCREENSHOT=shot.png` saves a frame and quits. `shot.png:12` first plays 12 moves the
  way the solver would, and `shot.png:12:5` takes the frame 5 frames after the last. Each
  frame counts as a sixtieth of a second, so the same shot always shows the same moment.
- `FIRN_WINDOW=540x1100` sets the window size, to check the tall layout.
- `FIRN_PAUSED=1` pauses before the shot.
- `FIRN_DIFFICULTY=expert` starts on that board (`beginner`, `intermediate`, `expert`,
  `custom`, `daily`, `hard-intermediate`, `hard-expert`), and `FIRN_MENU=themes` on that page
  (`custom`, `themes`, `stats`, `stats-hard`, `stats-daily`, `gallery`).
- `FIRN_LOSE=1` makes the shot's last move a step onto thin ice.
- `FIRN_THEME=6` shows the game in that theme (0 to 7), unlocked or not.
- `FIRN_TOUCH=1` makes the mouse a finger: hold to mark, drag to pan, the wheel to pinch.
  `FIRN_TOUCH=2.75` also pretends to that screen density, so with `FIRN_WINDOW=1080x2400`
  a screenshot is a phone's screen pixel for pixel.
- `SFX_DUMP_DIR=/some/dir cargo test --release dump_ -- --ignored` writes every sound effect
  and music stem as a `.wav` to listen to.

Every push is checked by GitHub Actions (`.github/workflows/ci.yml`): `cargo fmt --check`,
`cargo clippy --all-targets` with no warnings allowed, and `cargo test`.

`DECISIONS.md` records each choice the brief left open, and why.

## Project layout

- `src/core/`: the game's rules, with no graphics dependency. Unit tested with `cargo test`.
  - `field.rs`: where the mines are and the numbers round them.
  - `rng.rs`: the seeded generator.
  - `difficulty.rs`: the boards and the custom board's limits.
  - `solver.rs`: what can be known from the numbers showing, by basic and by hard rules.
  - `groups.rs`: the hard rules' reasoning over whole groups of numbers and the mines left.
  - `code.rs`: board codes, written and read, with what's wrong with a bad one.
  - `hint.rs`: a safe cell to show, and the fewest numbers that prove it.
  - `generate.rs`: no-guess boards.
  - `game.rs`: the rules: sweeping, marking, chording, winning and losing, the moves made.
  - `score.rs`: 3BV and ratings.
  - `daily.rs`: the daily lake's day, seed and first cell.
- `src/input/`: player input.
  - `mouse.rs` and `touch.rs` are the pointer. `touch.rs` tells taps, holds, pans and
    pinches apart, and is unit tested.
  - `aim.rs` says what a tap on the lake does, and is unit tested.
  - `keyboard.rs` has the shortcuts and the cursor's key repeat.
  - `mod.rs` brings them together.
- `src/layout.rs`: where everything goes for tall and wide screens (unit tested).
- `src/camera.rs`: zooming and panning the lake (unit tested).
- `src/render/`: all drawing: `lake.rs` the board, `screens.rs` the counters and cards,
  `pages.rs` the Themes, Stats and Gallery pages, `mod.rs` the text and shapes they share.
- `src/fx.rs`: motion: the sweep's wave, sprigs, holes, cracks, the counter and the wash
  from one theme to the next (unit tested).
- `src/theme.rs`: the eight themes' palettes (contrast unit tested).
- `src/race.rs`: how far the best game had got at any moment, for Race your best.
- `src/progress.rs`: the stats, theme unlocks, gallery, replays and the game in progress,
  kept across games (unit tested).
- `src/synth.rs`: procedural sound effects and WAV encoding (unit tested).
- `src/music.rs`: procedural music: harmony, melody and the four stems (unit tested).
- `src/audio.rs`: plays effects for game events and mixes the music stems.
- `src/haptics.rs`: which buzz each game event gets (unit tested).
- `src/save.rs`: the settings, written atomically.
- `src/platform.rs`: what differs between desktop and Android: the save folder, touch,
  screen density, reduced motion, Back and vibration. It's the only file that checks for
  Android.
- `src/dev.rs`: the screenshot and seed hooks above.
- `assets/fonts/`: the bundled Barlow and its license.
- `linux/`: the menu entry (`firn.desktop`), `install.sh`, and `package.sh` for the release
  package.
- `android/`: the launcher icon (`icon.svg`, rendered into `res/`), the build image
  (`Dockerfile`), `build-apk.sh`, and `sign-apk.sh` for a release.
- `docs/`: the design notes, how boards are generated, and the screenshots above.
- `.github/workflows/ci.yml`: the checks run on every push.

## License

MIT. See [LICENSE](LICENSE).
