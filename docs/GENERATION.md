# Generation

Every board Firn offers can be cleared from the first sweep **by logic alone**. You can still
lose by sweeping the wrong cell, but never because the board left you nothing but a coin toss.

There are two kinds of logic. Every board but the hard ones needs only the two **basic** rules
below. A **hard** board can't be cleared with those, and has its own section
[further down](#hard-boards).

The code is in `src/core/solver.rs`, `src/core/groups.rs` and `src/core/generate.rs`.

## What "logic alone" means

A board is offered only if a solver clears it, and the solver is deliberately modest. It knows
what you know, the numbers on open cells, and it has two rules.

Each open number is a *constraint*: of the covered cells round it, exactly so many are mines
(the number, less any mines already found there).

### Rule 1: one number

- If a number has all its mines, its other covered neighbours are **safe**.
- If a number needs as many mines as it has covered neighbours, they are all **mines**.

```
 1 1 1        the middle 1 already has its mine (⚑),
 1 ⚑ 1        so everything else it touches is safe
 # # #
```

### Rule 2: two numbers

Two numbers within two cells of each other can share covered neighbours. Call the cells only the
first touches *A*, the cells both touch *S*, and the cells only the second touches *B*.

The shared cells *S* hold

- **at least** what the others can't take: the first number's mines less the size of *A*, or the
  second's less the size of *B*, whichever is more (and never less than none);
- **at most** what fits: the size of *S*, or either number, whichever is least.

That pins down how many mines are left for *A*: the first number less what *S* holds.

- If *S* must hold all of the first number's mines, every cell of *A* is **safe**.
- If, even with *S* holding as many as it can, the first number still needs a mine in every cell
  of *A*, they are all **mines**.

The same goes for *B* with the numbers swapped. This one rule covers both of the patterns players
learn by name:

```
 1 1 # #      Subset. The first 1 touches a and b. The second touches
 a b c #      a, b and c. Its one mine is in a or b, so c is safe.

 1 2 1        Overlap. Each 1 lets the 2 have only one mine among the
 a b c        cells they share, so the 2's remaining cell is a mine:
              a and c. Then b is safe.
```

A unit test tries every size of *A*, *S* and *B* up to four cells and every pair of numbers, and
checks that the rule says exactly what is true in every possible arrangement of mines: nothing
false, and nothing missed that two numbers could tell you.

### What the basic solver doesn't do

- It **doesn't count the mines left** on the whole board. Endgames that only resolve by "there
  are two mines left, so…" count as guesses, and such boards aren't offered.
- It **doesn't combine three or more numbers** at once, and it doesn't suppose a mine somewhere
  and follow the consequences.
- It **doesn't trust flags.** When it reads a game it uses open numbers only.

So the promise is stronger than "a computer could solve it". At every point in every board but
the hard ones there is a move that follows from one number, or from two neighbouring numbers.

## The method

The mines are laid when you make the first sweep, because the first cell must be safe.

1. **Clear zone.** The first cell and the eight round it never hold a mine. So the first sweep is
   always a zero, and always opens an area.
2. **Draw.** The mines are scattered at random over the rest of the board.
3. **Solve.** The solver plays from the first cell. If it clears the board, that's the board.
4. **Repair.** If it gets stuck, the board is changed a little where it stopped. One number on
   the edge of the solved part is picked at random, and made to say something:
   - either its covered neighbours are **cleared**, their mines moved away,
   - or they are **filled**, mines moved in from elsewhere,

   whichever moves fewer mines. The mines go to, or come from, covered cells that no number
   touches yet, so nothing the solver has already used is disturbed if that can be helped. If
   the solved part is walled off by mines, with no number left to reason from, one mine of the
   wall is moved into the ground behind it.

   Then the board is solved again **from the first cell**, and steps 3 and 4 repeat. A board is
   only accepted by a complete solve with no change after it. "The solver got further after the
   repair" is never taken as proof, because a repair can change a number the solver had relied
   on earlier.
5. **Draw again.** After 120 repairs without success the board is dropped and a new one drawn,
   up to 40 times.
6. **Last resort.** If all of that fails, the mines are *packed*: whole rows filled from the edge
   furthest from the first cell, then part of the next row from one end. The numbers along the
   front of such a block give every mine away with rule 1 alone (the first number in the row
   touches only mines, which satisfies the next, and so on), so this board is always solvable. A
   unit test checks it for every first cell on small boards and a spread of them on large ones,
   at one mine, around a full row, and at the most mines allowed.

   It exists so that generation is *certain* to end with a solvable board. It has never been
   needed: see the numbers below.

## How boards come about

Measured over the seeds 0 to *n*, each with a random first cell
(`cargo test --release generation_report -- --ignored --nocapture`):

| Board | Solvable as drawn | Repairs, mean (worst) | Packed | Time, mean (worst) |
| --- | --- | --- | --- | --- |
| Beginner, 3,000 boards | 84.9 % | 0.2 (4) | 0 | 0.06 ms (0.15 ms) |
| Intermediate, 2,000 | 58.6 % | 0.6 (6) | 0 | 0.21 ms (0.47 ms) |
| Expert, 1,000 | 10.4 % | 2.7 (12) | 0 | 0.80 ms (2.4 ms) |
| Expert upright, 1,000 | 11.3 % | 2.8 (12) | 0 | 0.84 ms (2.3 ms) |
| Custom 6 × 6, 9 mines, 2,000 | 16.4 % | 2.1 (16) | 0 | 0.06 ms (0.19 ms) |
| Custom 24 × 30, 180 mines, 300 | 0 % | 10.7 (25) | 0 | 3.7 ms (7.8 ms) |
| Custom 40 × 40, 400 mines, 200 | 0 % | 16.7 (130) | 0 | 12 ms (98 ms) |

Only one Expert board in ten needs no guess as drawn, which is why drawing until one does would
be slow and repairing is quick: a stuck board is usually stuck in two or three places.

About 3 % of an Expert board's deductions need rule 2; the rest follow from one number. Boards
keep their usual character: an Expert board's 3BV averages 169, as random Expert boards do.

## Hard boards

Hard Intermediate and Hard Expert are the same sizes with the same mines, for people the basic
rules no longer hold up. The hard solver uses the two rules above for as long as they go. When
they're stuck it has two more, and like the basic ones they never suppose anything: a cell is
called safe, or a mine, only when that's so in every arrangement of mines there could be.

### Rule 3: a whole group of numbers

Numbers that share covered cells, directly or by way of other numbers, form a **group**. Rule 3
takes all the numbers of a group together and finds every cell that must be safe, or must be a
mine, for all of them to be satisfied at once. Any two of them have already had their say by
rule 2, so what it finds always takes **three numbers or more**.

```
 one mine in   a b
 one mine in     b c          a and c are both mines or both safe. If they were safe,
 three in      a   c d e      d and e would have to hold three. So a and c are mines
                              and b is safe. No two of the three numbers say so.
```

### Rule 4: the mines left

If no group says anything on its own, the count of mines left on the board is taken in as well.
The mines in all the groups, and in the covered cells no number touches, must add up to it. This
is the endgame's rule: "one mine left, and this pair has it, so that corner is safe".

### How it's worked out

A group can have a great many arrangements, far too many to list, so `groups.rs` doesn't list
them. Cells that touch exactly the same numbers are put together, since only how many of them
are mines matters. It goes through these blocks in order, keeping a set of *cases*: how many
mines each number still in play needs, and with how many mines so far. Two ways of getting to
the same case are one case from there on. A group is a thin line along the edge of the snow, so
only a few numbers are in play at a time and the cases stay few.

Going through it forwards and then backwards and joining the two in the middle gives, for every
block and every number of mines in it, the totals the whole group can come to. If a block can
only hold none, its cells are safe; if only as many as it has cells, they're mines. The totals
are what rule 4 adds up.

Together the four rules find **everything that's certain**. When the hard solver is stuck, there
is no safe cell to be found by any reasoning at all, only by luck.

### What makes a board hard

Hard boards are drawn and repaired as above, with the hard solver in place of the basic one. A
board that comes out of that is then kept only if

- the basic solver, played from the same first cell, gets **stuck** on it before the end, and
- the hard solver needed rule 3, a **whole group**, at least once.

The second goes further than the first. Most boards the basic solver can't finish lack only a
count of the last mines in the last corner: with the first test alone, 90 % of Hard Intermediate
boards and 71 % of Hard Expert ones were like that, and played like any other board until the
last few seconds.

Up to 2,000 boards are drawn for one. If none of them will do, the board is made from one fixed
seed instead, which a unit test has tried from every first cell of both sizes (736 of them). So
a hard board, too, is certain to come. It has never been needed.

| Board | Boards drawn, mean (worst) | Repairs, mean (worst) | Last resort | Time, mean (worst) |
| --- | --- | --- | --- | --- |
| Hard Intermediate, 2,000 boards | 70 (643) | 28 (239) | 0 | 9.0 ms (77 ms) |
| Hard Expert, 1,000 | 12 (70) | 28 (179) | 0 | 8.8 ms (53 ms) |
| Hard Expert upright, 1,000 | 12 (85) | 28 (231) | 0 | 9.0 ms (68 ms) |

| Board | As drawn, unrepaired | Group deductions a board (most) | Also need the mines left | 3BV |
| --- | --- | --- | --- | --- |
| Hard Intermediate | 68.4 % | 1.06 (4) | 22.6 % | 67 |
| Hard Expert | 15.1 % | 1.15 (4) | 27.6 % | 171 |
| Hard Expert upright | 18.5 % | 1.16 (5) | 31.3 % | 171 |

So a hard board has, as a rule, one place where you have to stop and think across a whole edge,
and in about a quarter of them the end has to be counted out as well. The rest plays like the
ordinary board, and by 3BV it's about the same length.

## The limit on custom boards

A custom board may have at most **25 %** of its cells mined (Expert has 20.6 %). The generator
copes with more. But the last resort needs room for its rows of mines on the far side of the
first cell's clear zone, which on a board 7 cells high is two rows, 28 %. Staying at 25 % keeps
the guarantee whole for every size and every first cell.

## Reproducibility

The only randomness is one xorshift64* generator (`src/core/rng.rs`), seeded once with the
game's seed. Generation draws from it in a fixed order: the scatter, then each repair's choices.
The same seed and first cell always give the same board. Unit tests pin down both the
generator's first numbers and one whole board, so a change that would break saved replays or the
daily board fails the tests.

**Neighbouring first cells usually give the same board.** The seed decides where the mines go
among the cells outside the clear zone, so starting one cell over only changes the board if a
mine would have landed in the new zone.

**Expert upright is Expert on its side.** A board taller than it is wide is generated as its
wide twin and turned, so a seed is one Expert board however the screen is held.

**The daily board** fixes the first cell as well as the seed, so it's the same board for
everyone (see `src/core/game.rs`). Its seed comes from the number of the day, counted in UTC.

## Tests

In `src/core/solver.rs`:

- each rule on its textbook patterns: a satisfied number, a full number, 1-1 at a wall, 1-2-1,
  1-2-2-1, and an overlap where neither number's cells are inside the other's;
- **soundness by brute force:** on 400 small random boards, at every step, every arrangement of
  mines that agrees with the open numbers is tried, and whatever the solver concluded must hold
  in all of them, not only in the board it was playing;
- **the pair rule is complete,** as described above;
- true guesses stop it: a two-cell coin toss, and a corner walled off by mines;
- the fast solver, which only looks again where something changed, ends with exactly the same
  knowledge as a plain version that rescans the whole board after every step, on 300 boards of
  which some are solvable and some aren't;
- a board and the same board on its side are solvable or not together;
- **the hard solver is exactly right, by brute force:** on 6,000 small boards, wherever the two
  basic rules are stuck, every arrangement of the mines is tried. What the hard solver concludes
  must be what they all agree on, no more and no less: first by the numbers alone, then with the
  mines left. Where it finds nothing, the arrangements agree on nothing;
- on 300 boards up to Expert it never opens a mine, knows everything the basic one does, and
  thinks harder exactly when the basic one doesn't finish.

In `src/core/groups.rs`: the splitting into groups, a ring of three numbers that says what no two
of them do, and the mines left settling chains, spare cells, and nothing when they can't.

In `src/core/generate.rs`:

- every board is solvable from its first cell, has the right number of mines, and opens an area:
  1,600 Beginner boards, 600 Intermediate, 480 Expert both ways up, and custom boards from
  6 × 6 to 40 × 40 at 1 mine, half the limit and the limit, each from a corner, an edge, the
  middle and a random cell. A share of them are checked again by the plain solver;
- the same seed and first cell give the same board, and a pinned board never changes;
- Expert upright is the wide board transposed;
- a repair keeps the mine count and the clear zone;
- the packed board is always solvable;
- the classic boards never fall back on it;
- every hard board is cleared by the hard solver, needs a group, and stops the basic one: 440
  boards of both sizes and both ways up. The same seed gives the same one, and one is pinned;
- the hard boards' fixed seed works from every first cell.

In `src/core/game.rs`:

- a bot that sees only what a player sees, the open numbers, wins whole games through the game's
  own moves with the rules of the board's level: 664 games across every difficulty and both
  orientations, 120 of them hard. The record of each game then plays back to the same win;
- the same bot with only the two basic rules gets stuck part way through every hard board,
  without ever losing, and with the hard rules carries on from there to win.
