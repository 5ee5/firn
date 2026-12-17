# Decisions

Where the brief left a choice open, this is what was chosen and why, in the order the choices
came up.

## Before any code

1. **The setting is a frozen lake, and the game is called Firn.** Snow is a hidden cell, sweeping
   it off is a reveal, numbers are scored into the ice, a flag is a spruce sprig with a ribbon and
   a mine is thin ice. The reasoning, and what was turned down, is in `docs/DESIGN.md`.
2. **The program is still called `mines`.** The repo, the binary, the save folder, the Android
   package (`rust.mines`) and the `MINES_*` variables all use it, as the brief's hook names do.
   "Firn" is what the title screen, the window and the menu entry say.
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
33. **Extra dev hooks beyond Tessera's four:** `MINES_DIFFICULTY`, `MINES_MENU`, `MINES_LOSE`
    and `MINES_TOUCH` (see `src/dev.rs`). The moves a screenshot plays are the solver's own, so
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
43. **`MINES_TOUCH=1` on a desktop makes the mouse a finger** (hold to mark, drag to pan, wheel
    to pinch), and `MINES_TOUCH=2.75` also pretends to that screen density, so with
    `MINES_WINDOW=1080x2400` a screenshot is a phone's screen pixel for pixel.
