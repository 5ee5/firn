# Decisions

Where the brief left a choice open, this is what was chosen and why, in the order the choices
came up.

## Before any code

1. **The setting is a frozen lake, and the game is called Firn.** Snow is a hidden cell, sweeping
   it off is a reveal, numbers are scored into the ice, a flag is a spruce sprig with a ribbon and
   a mine is thin ice. The reasoning, and what was turned down, is in `docs/DESIGN.md`.
2. **The program is still called `mines`.** The repo, the binary, the save folder, the Android
   package (`rust.mines`) and the `MINES_*` variables all use it, as the brief's hook names do.
   "Firn" is what the title screen, the window and the menu entry say. (Until decision 69:
   everything is `firn` now, and the entries below use the new names.)
3. **The font is Barlow** (SemiBold and Medium, OFL). Tessera's Alegreya Sans belongs to its
   mosaics; Barlow comes from road signs and has open, hard-to-confuse figures.
4. **Commits are authored as `e5 <e5@5ee5.dev>`,** the machine's git identity, approved once for
   all six phases at the start of the session.

## Phase 1: core

5. **The first sweep clears its whole 3 × 3 neighbourhood,** not just its own cell. That's what
   "always opens an area" needs: the first cell is a zero.
6. **A click on an open number chords; there's no separate chord button.** Middle click does the
   same on desktop. A chord with the wrong number of flags does nothing but flash the
   neighbours.
7. **Chording sweeps question-marked neighbours, and a flood passes through them.** Only flags
   hold. This is the classic behaviour.
8. **Winning flags every mine left unmarked,** and the counter goes to 0.
9. **The clock starts at the first sweep,** not at the first flag, and stops while paused.
10. **The mine counter can go negative** when there are more flags than mines.
11. **Flags can be placed before the first sweep.** Sweeping a flagged cell is refused, including
    as the first move.
12. **The daily board is Intermediate (16 × 16, 40 mines).** It's square, so it's the same board
    in the tall and wide layouts.
13. **The daily board has to be begun at a marked cell.** The mines depend on the first cell swept
    (so that it can always be safe), which would give two people with the same seed different
    boards. Fixing the first cell makes the day's board truly the same for everyone. The cell
    comes from the seed and is never on an edge.
14. **The day changes at midnight UTC,** so it changes for everyone at once. The standard library
    can't read the local time zone, and a local day would mean two "todays" at any moment.
15. **Restarting deals a new board,** seeded from the old seed. The daily board comes back the
    same.
16. **Expert turned on its side is the same board transposed.** A seed and a first cell give one
    board; the tall layout shows its rows as columns. (Phase 2 builds on this.)
17. **Custom boards are 6–40 cells a side with at most 25 % mines.** Expert is 20.6 %. The
    generator was measured well past that (it still finds 40 × 40 boards at 33 %), but the
    fallback that guarantees a board is only proven up to 28 % on the smallest boards, and
    denser boards are mostly a slog. See `docs/GENERATION.md`.
18. **Stats use 3BV** for board difficulty and 3BV per second for speed. The gallery ranks a
    cleared board by 3BV × 3BV/s, so a harder board and a faster clear both rank higher.
19. **A replay records only moves that changed something,** each as a kind and a cell. Marks are
    recorded by their result (flag, question, clear), so a replay doesn't depend on the
    question-mark setting.

## Phase 2: solver and generator

20. **The solver uses two rules and nothing else:** what one number says, and what two numbers
    that share covered cells say together. It doesn't count the mines left on the whole board
    and never tries a guess to see what follows. So a board "needs no guess" in a strict sense:
    a player never has to keep the mine counter in mind or think more than two numbers at a
    time.
21. **Flags are not trusted by the solver.** Reading a game, it uses open numbers only, since a
    flag is the player's claim, not a fact.
22. **A stuck board is repaired, not thrown away.** Drawing boards until one happens to be
    solvable would take about ten tries for Expert. Instead the board is changed a little where
    the solver stopped and solved again from the start. Simon Tatham's *Mines* is the known
    example of the idea; the code here is our own.
23. **Every board is re-solved from the first sweep after its last change.** A repair can alter
    numbers the solver had already used, so "it got further" isn't proof. Only a full solve with
    no change after it is.
24. **There is a last resort that can't fail:** the mines packed in rows against the far edge. It
    has never been needed in testing; it's there so that generation provably ends with a solvable
    board, as Tessera's dealing does.
25. **Neighbouring first cells often give the same board.** The seed fixes where the mines go
    among the cells outside the first sweep's clear zone, so moving the first cell by one only
    changes a board when a mine would have landed in the new zone. That's left as it is: it
    makes a seed feel like "a board", not one of 81.

## Phase 3: the desktop game

26. **A screen is tall when it's more than 1.15 times as high as it is wide.** Anything squarer
    gets the wide layout, with the counters in a column on the left. Expert is 30 × 16 on a wide
    screen and 16 × 30 on a tall one, decided when the board is made, not when the window is
    resized: a board in play is never turned.
27. **A click counts where it was let go, if that's where it was pressed.** Pressing one cell
    and letting go on another does nothing, so a slip can be taken back. Dragging the lake
    moves it only when it's zoomed in, and a drag is never a click.
28. **Right click marks at once, on the press.** Middle click on a number sweeps round it, like
    a click. `F` marks the cell under the pointer, or under the keyboard's cursor.
29. **The whole game can be played from the keyboard.** Arrows or WASD move a cursor, Space or
    Enter sweeps, `F` marks. The cursor shows only while the keyboard is in use. `D` starts the
    daily lake on the title screen and is "right" on the lake.
30. **The results card waits 1.4 seconds,** so the lake is seen first, and "See the lake" puts
    the card aside again. With reduced motion it's there at once.
31. **Zoom is from the whole lake to cells about 4 units across,** by wheel or `+` `-` `0`,
    about the pointer. Cells are never drawn larger than 3.4 units when the whole lake fits,
    so Beginner isn't a wall of huge squares on a big screen.
32. **Cracks run under the numbers.** Losing mustn't cost the board its readability: the
    numbers are drawn over the cracks, the holes over everything.
33. **Extra dev hooks beyond Tessera's four:** `FIRN_DIFFICULTY`, `FIRN_MENU`, `FIRN_LOSE`
    and `FIRN_TOUCH` (see `src/dev.rs`). The moves a screenshot plays are the solver's own, so
    a shot of move 30 is a real position.
34. **Gallery, Themes and Stats are on the title screen but dimmed** until phase 5 gives them
    something to show.
35. **`main.rs` allows dead code until phase 5.** Saves, themes and replays have their core
    functions already (and their tests); their callers come later.

## Phase 4: touch

36. **A tap is where the finger landed, not where it lifted.** A fingertip rolls as it leaves
    the glass, and on a small cell that roll can cross a line. The finger may stray 10 dp
    (Android's own slop is 8) and still be tapping.
37. **Past the slop it's a pan, for good.** A finger that has moved the lake can't tap or mark
    with the same touch, even if it comes back to where it started. That, and taking the tap
    from where the finger landed, is how a tap is never taken for a pan or a pan for a tap;
    `touch.rs` tests every distance and direction either side of the line.
38. **A long press marks after 0.32 seconds, at once, without waiting for the lift.** A ring
    closes round the cell first, starting late enough that a plain tap never shows it. The
    finger does nothing more afterwards: it can't then drag the lake by accident. Android's
    own long press is 0.4 s; marking is too common here to wait that long.
39. **A long press always marks, whatever the Sweep / Mark switch says,** and on a number it
    does nothing. So the slow gesture can never open a cell, and the only way to step on thin
    ice is a deliberate tap with the switch on Sweep.
40. **Two fingers zoom about the point between them and carry the lake with it.** When one
    lifts the other goes on panning. A second finger cancels whatever the first was about to
    do. There's no fling: the lake stops when the finger does, so nothing moves under a tap.
41. **A board starts whole on a phone unless its cells would be less than four-fifths of a
    comfortable tap** (about 34 dp). Beginner fits; Intermediate and Expert start zoomed in,
    over the middle or, on the daily lake, over the marked cell.
42. **Leaving the app mid-game pauses it,** so the clock doesn't run in a pocket.
43. **`FIRN_TOUCH=1` on a desktop makes the mouse a finger** (hold to mark, drag to pan, wheel
    to pinch), and `FIRN_TOUCH=2.75` also pretends to that screen density, so with
    `FIRN_WINDOW=1080x2400` a screenshot is a phone's screen pixel for pixel.

## Phase 5

44. **A game counts from its first sweep, and one given up counts as lost.** Starting a new
    lake or going to the title mid-game ends the streak, so a streak can't be kept by walking
    away from a bad board. A board never swept counts for nothing. (Closing the game counted
    as giving up too until decision 64.)
45. **Custom boards have their own stats but earn nothing else:** no best time (one number
    means nothing across every size), no themes, no place in the gallery, no replay. Otherwise
    a 5 × 5 with one mine would unlock everything.
46. **Themes are earned by clearing lakes, in a fixed order of effort:** one lake, five, an
    Intermediate, three daily lakes, three in a row, an Expert, forty. A daily lake counts as
    an Intermediate (it is one). Progress toward each shows on its tile. `FIRN_THEME=n` shows
    any theme without unlocking it.
47. **The daily lake can be played again the same day;** the best time kept for it is today's
    own, and it starts afresh tomorrow. Only the first clear of a day counts toward the
    "three daily lakes" theme. The day turns at midnight UTC, so it's the same lake for
    everyone at once (decision 21).
48. **The gallery and the replays keep the mines themselves, not the seed.** A seed would give
    a different board if the generator ever changed; the mines can't. A replay is the mines
    plus the moves, and is checked on loading by playing it through: one that doesn't end in a
    cleared lake is thrown away.
49. **One replay per kind of board, the fastest;** the daily lake's is kept for its day only.
    Watching hurries a long game so it never takes much more than a quarter of a minute (a
    move every 0.04 to 0.4 seconds), then rests on the cleared lake for three seconds. Any
    click, tap or key leaves. A watched game is never counted again.
50. **The gallery hangs the six best lakes, harder boards first and faster clears above
    slower** (`score::rating`), each drawn in the theme it was cleared in.
51. **Saves are small text files of `key=value`, written whole to a temporary file, synced
    and renamed over the old one,** as Tessera's are, in the same places: settings in `save`,
    records in `progress`, then `gallery` and `replay-<kind>`. Unknown keys are ignored and
    bad values fall back, so an old or damaged file never stops the game from starting.
52. **Motion is short and never in the way.** Snow leaves in a wave from the cell swept
    (0.035 s a ring, capped so a big opening still takes a third of a second); a sprig springs
    up; the counter rolls to its new number; on thin ice the hole opens, cracks run for half a
    second and the other holes follow within a second; a cleared lake gets one skater's line.
    Input is never held back for any of it. There's no screen shake: the cracks do that job
    and a shaking board is hard to read.
53. **Reduced motion keeps every change and drops the movement:** things appear in place. It
    starts from Android's "Remove animations", can be switched on the pause screen (or with
    V), and `FIRN_REDUCED_MOTION=1` or `=0` overrides both for one run.
54. **Sounds are made when the game starts, from sines, noise and plucked strings:** a broom
    stroke with the ice singing under it for a sweep (longer and lower for a wide opening), a
    crunch and a wooden knock for a sprig, a dull thud for a refusal, a crack and a long low
    boom for thin ice, a run up the kantele for a cleared lake, plucked notes and bells for a
    best time and a new theme. Nothing is loaded from a file.
55. **The music is one thirty-second loop in A minor pentatonic, 5/4 at 100 beats a minute,
    in four layers that come in as the lake is swept:** a kantele from the start, a drone at a
    quarter swept, a frame drum at half, a flute at three-quarters. Pausing drops to the
    kantele alone; the title plays kantele and drone. Layers fade, never cut, and all four keep
    playing silently so they stay in step.
56. **Good news waits for the results card:** the bell for a best time and the one for a new
    theme sound as the card comes up, not on the last sweep, where the win's own sound is.
57. **A screenshot's frames are each a sixtieth of a second,** however fast they really go
    by, so `FIRN_SCREENSHOT=shot.png:12:6` always shows the same moment of the same motion.
    Between its moves the screenshot player lets 1.3 seconds of game time pass, so the clock,
    the stats and the gallery have something to show.

## Phase 6

58. **The phone buzzes for marks and endings, not for sweeps:** a tick when a sprig goes in
    or comes out (so a long press is felt the moment it marks, finger still down), a firm
    click for a cleared lake, a double click for thin ice. Sweeping is most of the game, and
    a phone that buzzes at every tap gets its vibration switched off. A game being watched
    isn't felt at all.
59. **Smooth edges (4 samples a pixel) are asked for on Android only when the GPU has them.**
    miniquad stops dead if the framebuffer it asks for doesn't exist, and software renderers
    such as the emulator's have none. `platform.rs` asks EGL first, with miniquad's own list
    of wants, and falls back to one sample: rough edges beat no game. Found by the first
    launch on the emulator, which was a black screen.
60. **The music is made on other threads after the game is on screen,** one thread a layer,
    and comes in when it's ready; only the effects are made before the first frame. Made up
    front it cost about 40 seconds of blank screen on the emulator (ARM code translated on
    x86, so far slower than any phone, but a phone would still have waited seconds). Now the
    title is up in about 4 seconds there.
61. **The clock keeps real time even when frames are slow.** Motion takes steps of at most a
    twentieth of a second so a slow frame doesn't make things jump, but the game's clock
    takes the frame's real length (up to a second): otherwise a slow phone would give
    flattering times. Also found on the emulator, where the clock ran at a third of the speed.
62. **The window's class is `firn`,** the name in `linux/firn.desktop`, so the desktop
    shows the installed icon for the running game. The icon is the launcher's SVG, used as
    it is.
63. **The Android build is Tessera's, changed only in names:** `android/Dockerfile`,
    `android/build-apk.sh` with `FIRN_ANDROID_KEYS` and `~/.config/firn-android`, package
    `rust.firn`, label "Firn", SDK 31, portrait, fullscreen, armv7 and arm64.

## The first release

64. **Closing the game part way keeps it; it comes back paused.** The mines, the moves so
    far and the clock go into a `game` file when the game is paused, when the app is left
    (Android) and when it's closed, and the next start goes straight back to that lake behind
    the pause card. Before this a phone that closed the app in the background lost the game
    without a trace. A streak still can't be dodged: the game that comes back has to be
    finished or given up, and giving up counts. The file goes the moment the game is over or
    given up, so a loss can't be undone from it. A daily lake left from another day counts
    as given up. Like a replay, a kept game is played through when it's loaded, and dropped
    if its moves don't play or already end it.
65. **A release is signed with a key of the owner's own, by `android/sign-apk.sh`.** The
    debug key stays for `build-apk.sh` and one's own phone. The script asks for the password
    itself and hands it to the tools through the environment, never on a command line, and
    makes the key on its first run so there's one obvious way to do it.
66. **The Linux package is built in Docker on Debian 12,** so it needs glibc 2.34 or newer
    and not the building machine's own (2.43 here, which almost nobody else has yet). It
    carries the same `install.sh`, which installs the built game when it finds one beside it
    and builds from source otherwise.
67. **Continuous checks are the three the brief asked each phase to pass:** formatting,
    clippy with warnings as errors, and the tests, on every push. The APK isn't built there:
    its signing key shouldn't leave the owner's machine.
68. **The README's screenshots are taken with the game's own screenshot hook,** so they can
    be retaken exactly after a change (`FIRN_SCREENSHOT`, `FIRN_SEED`, `FIRN_THEME`,
    `FIRN_TOUCH`). They're the only image files in the repo besides the launcher icon; the
    game itself still draws everything in code.

## The second round

69. **Everything is called `firn` now,** not only the title: the crate and the binary, the
    Android package, the APK, the key folder, the variables and the save folder. The only
    `mines` left are the thing you sweep for, a keyword in the menu entry so a search finds it,
    and the code that looks for what the old name left behind.
70. **The old save folder is copied, not moved, and only if it's ours.** `mines` is a name
    another program could use, so the folder must hold a `save` or a `progress` file. It's
    copied beside the new one and renamed into place, so a copy cut short can't pass for the
    whole. The old folder stays: an older build can still be run, and deleting someone's only
    other copy of their records isn't the game's business.
71. **The signing keys come along the same way.** `build-apk.sh` and `sign-apk.sh` copy
    `~/.config/mines-android` to `~/.config/firn-android` if only the old one exists.
    Otherwise the first `sign-apk.sh` after the rename would quietly have made a new release key.
    The old folder is left alone.
72. **On Android nothing can be carried over** (until 0.2.1: see 101). A new package name is a new app to Android, and
    one app can't read another's private files. The old one has to be uninstalled by hand; it
    would otherwise sit beside the new one under the same name. `version_code` goes up to 2 all
    the same, so the numbers never run backwards.
73. **`linux/install.sh` clears away what the old name installed,** if the `mines.desktop` it
    finds is Firn's.
74. **The hard solver finds everything that's certain,** not some list of advanced patterns. It
    takes whole connected groups of numbers, then the mines left. "Hard, but never a guess" is
    then exactly true: when it's stuck, no reasoning would do. It could also be tested against
    brute force for equality, not only for making no mistakes.
75. **A hard board must need a whole group of numbers, not just the last count.** The brief asks
    that the basic solver gets stuck and the hard one doesn't. Measured, that alone gave boards
    of which 71 to 90 % lacked only "one mine left" in the last corner. Requiring a group as
    well is stricter than asked, still does what was asked, and costs about 9 ms a board.
76. **Hard boards' last resort is a fixed seed tried from every first cell.** The packed board
    that ends the matter for the others is solvable but as easy as they come.
77. **Hard boards are kinds of their own in every record,** and count towards the themes as
    harder versions of what they are: clearing a Hard Expert lake opens Northern Lights as an
    Expert one does. There's no hard daily lake and no hard custom one: they weren't asked for,
    and a hard board couldn't be promised at every custom size.
78. **The Stats page has tabs: Lakes, Hard and Daily.** Seven rows with a Watch button each
    don't fit a small phone at a finger's size. The other pages keep one view.
79. **A hint always shows a safe cell,** never a certain mine. A safe cell is what moves the
    game on, and every board here has one until it's cleared. Marks aren't taken as facts: the
    proof comes from the numbers alone, so a wrong sprig can't mislead it, and the cell shown
    may have a sprig on it.
80. **The easiest hint first, with nothing to spare.** It looks for a proof from one or two
    numbers near each other, then from more together, then from the mines left. Every number
    lit is needed: take any away and the rest prove nothing. The search tries several cells and
    keeps the shortest proof, not the shortest there could be; that would take too long.
81. **A hint before the first sweep does nothing** and doesn't mark the game. There's nothing to
    prove yet, and the first cell is safe anyway.
82. **An assisted win counts for everything but speed:** games, wins, the average time, runs of
    wins, themes and the days of the daily lake. Only the best time, the best 3BV a second, the
    gallery and the replay need an unassisted game. The mark stays with a game that's put by and
    carried on later.
83. **A code is a kind, 26 bits of seed, the first cell and a check:** `FIRN-E-7K3Q-X2M9`. The
    brief's example has six symbols, which leaves no room for a check once the first cell is in.
    Eight, in two fours, catch every single wrong letter and every swap of two neighbours. Seeds
    are cut to 26 bits to fit: 67 million boards of each kind, from any first cell. Custom codes
    carry the size and mines too and run to thirteen. Expert codes say nothing about which way
    up; both ways are the same board.
84. **No I, L, O or U in a code,** but I and L are read as 1 and O as 0. Small letters, spaces
    and hyphens don't matter, and `FIRN-` can be left off.
85. **A board from a code counts like any other,** best times and all, as the daily lake
    already does. The first cell is fixed and lit, since the same seed from elsewhere is another
    board. After a custom one, New lake gives the same size again and the player's own custom
    board stays as they set it.
86. **A daily lake's code is for its day.** Today's starts the daily lake itself. An old one is
    played as an Intermediate lake, so nobody can fill in a day they missed. One from the future
    is turned down.
87. **Boards begun before there were codes have none:** their seeds are too long. Only a game
    left part way through under 0.1.0 can be one; its card says "No code".
88. **The game has its own keys for typing a code on a phone.** miniquad's way of showing
    Android's keyboard is patchy, and the game's own look the same on every phone and on the web.
    miniquad has no clipboard on Android either, so `platform.rs` asks Android for it directly.
89. **The run of days stands until the day is over.** With today's lake not cleared yet, the
    run up to yesterday is still shown; it only ends when a whole day has gone by. A lost game
    doesn't end it either, as the daily lake can be tried again, and a win with hints counts.
90. **A daily lake counts for its own day,** even when it's finished after midnight. It used to
    count for the day it ended on, which would now put a hole in the calendar.
91. **0.1.0 kept only the last day cleared and how many there were.** The last day goes on the
    calendar and the number is kept for the Lantern Fair theme. Days before the first one known
    are left blank rather than marked missed, since nobody knows.
92. **Missed days are struck through and cleared ones are filled,** so the calendar can be read
    without telling colours apart.
93. **The race is by how much of the lake is swept,** which means the same on any board of a
    kind. 3BV done so far would be fairer to a board with big openings, but nobody could see it
    on the lake.
94. **Race your best starts off.** The game is a calm one, and a line that's nearly always ahead
    of you isn't for everyone.
95. **Replays now hold when each move was made** (`times=`, to a hundredth). Older ones don't
    say, so their moves are taken as evenly spread over the game, which is near enough until a
    new best replaces them. The rival is the best game from before this one began, so a new best
    doesn't end up racing itself on the results.
96. **One set of safe colours for all eight themes.** Every theme's ice is dark enough for the
    same eight, so there's one set to learn and the lake, not the numbers, carries the theme.
    One set serves all three kinds of colour blindness, so nobody has to know which is theirs.
97. **Safe colours change the numbers only.** Everything else already differs in shape or
    lightness: a sprig from a hole, snow from ice, a wrong sprig by its cross.
98. **Left-handed is a full mirror.** Mark and Sweep change places on the switch as well, so
    Sweep stays at the outer edge, under the thumb. In a wide window the whole column goes to the
    right. Words still read from the left.
99. **Sound, Music and Vibrate share a row on a phone's pause screen,** so that twelve buttons
    fit a small phone and are still 48 dp high.
100. **Updates opens the releases page and nothing more.** Checking for a new version would need
    the internet permission on Android and a way to make requests on every platform, in a game
    that otherwise never goes online. The button says which version is running, so the two can be
    compared at a glance. It's off the card, where the pause button is in a game: it isn't a way
    to play.
101. **On Android the old app's records come over by the clipboard** (from 0.2.2 only if 105
    doesn't work). Both apps are signed with
    the same key, but sharing files between them needs a content provider or a shared user id,
    which `cargo-quad-apk` can't declare or which only counts from the first install. The
    clipboard needs no permission, and copying codes used it already. So 0.1.1, a last version
    of the old app from the branch `0.1.x`, copies its files as one text with a checksum, and
    Stats takes it in here.
102. **The button to bring them is only there while they're on the clipboard.** It goes by the
    clip's label, which Android tells an app without announcing that it read the clipboard. Most
    players never had 0.1.0, and never see it.
103. **What's brought over is added, as the older games.** Counts and times add up, the better
    best time, gallery and replays stay, and a run of wins carries on if nothing was lost here
    since. It's done once, so that games can't be counted twice. The theme comes along unless one
    was chosen here.
104. **The Android app says it handles every settings change itself.** Otherwise Android restarts
    its activity in the same process, which miniquad can't do, and the game crashed: when dark
    mode came on, when a wallpaper brought new colours, or right after installing. `android/Dockerfile`
    changes the one line of `cargo-quad-apk` that lists them, pinned to the version it's in.
105. **From 0.2.2 the old app's records are fetched, with nothing to press.** 0.1.2 of the old app
    has a content provider that gives them to this one at its start or when Stats is opened,
    until they've come over once. `cargo-quad-apk` has no setting for either app's side of that,
    but `android/Dockerfile` changed a line of it already, and now adds one more. The provider
    checks that who asks is signed with the same key. A permission in the manifest would too, but
    Android may not grant one whose app is installed second. The clipboard stays for phones that
    don't let one app wake another.
106. **The title says so once,** on the Stats button ("4 old games added"), until Stats is opened.
    Records that change by themselves should say why.
107. **On Android the button downloads the newest APK, through the browser.** 100 still holds: the
    game doesn't go online. Updating inside it would need permission for the internet and for
    installing apps. The link names no version, so each release must have the file as `firn.apk`.
    The button says "Get newest", since it downloads at once, and may fetch the version you
    already have.
