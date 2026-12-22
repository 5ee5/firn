# Firn visual design

## Brief
The subject is clearing ground you can't see through, by reasoning about what's under it. It's
played by one person, at a desktop with a mouse and keyboard or on a phone held upright. The
design's main job is to keep three things apart at a glance: what's still covered, what a number
says, and what you've marked. Everything else stays secondary.

The visual world is **a frozen lake after snowfall**. You're the ice warden. Before anyone can
skate, you sweep the snow off the lake and mark every place where the ice won't hold. Northern
ice roads really are marked this way, with evergreen sprigs stood up in the snow.

It fits the rules without forcing them:

| In the rules | On the lake |
| --- | --- |
| A hidden cell | Snow lying on the ice |
| Revealing | Sweeping the snow off |
| An opening | A stretch of sound ice, swept in one go |
| A number | How many weak spots touch this patch, scored into the clear ice |
| A flag | A spruce sprig tied with a red ribbon, stood in the snow |
| A question mark | A "?" drawn in the snow with a finger |
| A mine | Thin ice over black water |
| Losing | The ice gives way, and cracks run out to every other weak spot |
| Winning | The lake is open: a skater's line loops across it |

The name is **Firn**: old snow that has lasted. The program, its folder and its variables are
called `firn` too.

## Tokens
These are the **First Light** theme, where everyone starts.

| Name | Hex | Role |
| --- | --- | --- |
| Sky, shore | `#DCE6EE` `#EEF2F4` | Background, a soft fall from one to the other |
| Trees | `#C3D2DC` | The far spruce line, barely there |
| Ink | `#1F2D3A` | Text on the shore |
| Ice, ice lit | `#21394A` `#2A4557` | Swept ice, and its lighter patches |
| Score | `#44657A` | Lines scored in the ice between patches, hairline cracks |
| Frost | `#E9F2F5` | Text on ice |
| Snow, snow shade | `#F6FAFC` `#B4C8D6` | Covered patches and their shadowed sides |
| Trace | `#4F6B7F` | Marks drawn in snow, text on a snow button |
| Sprig, ribbon | `#2C6646` `#BE3A2E` | The flag |
| Water | `#081420` | Where the ice gave way |
| Lamp | `#F0B04A` | The one warm light: the main button, the cursor, the patch under the finger |

## Themes
A theme is an hour, a season or another lake. Each is opened by playing, and can then be chosen
on the Themes screen. A change washes over in about a second, or at once with reduced motion.

| Theme | Opens when you | Character |
| --- | --- | --- |
| First Light | start | Pale morning, blue-black ice, white snow |
| Blue Hour | clear any lake | Dusk: slate sky, navy ice, snow gone periwinkle |
| Rowan | clear 5 lakes | Low afternoon sun, wine-dark ice, berry ribbons |
| Bog Lake | clear an Intermediate lake | Reed-beige shore over ice brown as tea |
| Lantern Fair | clear 3 daily lakes | Night market: snow lit amber, plum-black ice |
| Thaw | clear 3 lakes in a row | Spring: green-white snow, teal ice, a pink ribbon |
| Northern Lights | clear an Expert lake | Aurora-green snow under a night sky |
| Midwinter | clear 40 lakes | No sun at all: black, white and grey |

### The numbers
Each number keeps its hue in every theme, so they're learned once: 1 sky blue, 2 green, 3 coral,
4 violet, 5 amber, 6 aqua, 7 white, 8 pink. They're light on dark ice, tuned per theme. Colour is
never the only signal: the figure itself is set large and bold.

**Safe colours** swaps them for one set of eight in every theme: 1 periwinkle, 2 teal, 3 orange,
4 yellow, 5 lime, 6 sand, 7 pale green, 8 pale cyan. Every theme's own set keeps to one
lightness, so to someone without red or green cones two of the four commonest numbers look
nearly the same. These were found by a search for the eight colours furthest apart in CIELAB
that still read on every theme's ice, seen with ordinary sight and with each kind of cone
missing (Machado and others' 2009 model), counting 1 to 4 most:

| Closest two, over all four kinds of sight | 1 to 4 | 1 to 8 |
| --- | --- | --- |
| The themes' own numbers (Thaw's, for one) | 1.5 | 1.4 |
| Safe colours | 33 | 20 |

A difference of about 2 can only just be seen side by side.

### Contrast, tested for every theme
Unit tests in `src/theme.rs` hold each palette to these WCAG ratios:

| Pair | At least |
| --- | --- |
| Every number, and every safe one, on ice and on lit ice | 4.5 : 1 |
| Ink on sky and shore; frost on ice | 7 : 1 |
| Ink on the tree line | 4.5 : 1 |
| Snow against ice (covered or not?) | 3 : 1 |
| The sprig and "?" on snow | 4.5 : 1 |
| The ribbon on snow | 3 : 1 |
| A button's label on its face | 4.5 : 1 |

The safe colours are also held to those distances.

## The pieces
All drawn in code.

- **Hidden: a snow pad.** Nearly the whole cell, with soft uneven corners nudged by a fixed hash of
  its position, so no two match and none shimmers from frame to frame. A shadowed lower-right
  side gives it thickness. Where snow meets swept ice it casts a shadow onto the ice, so the
  snow always reads as *on top*.
- **Swept ice.** Dark and quiet, with lighter patches, a few trapped bubbles and hairline
  cracks, and thin scored lines between cells for counting.
- **A number.** Set in the ice in its colour, large.
- **A flag.** A spruce sprig with a red ribbon, leaning a little, each its own way.
- **A mine.** A jagged hole: a pale broken rim, black water and one glint. The one you stepped
  on is larger, with a lamp-coloured rim and cracks running out of it.
- **A wrong flag.** The snow stays, the sprig is struck through with a ribbon-coloured cross.

**Type:** Barlow SemiBold and Medium (SIL Open Font License), a slightly rounded face drawn from
road signs and number plates. A warden's notice board would be lettered in it, and its figures
are open and hard to confuse. Labels are in sentence case.

**Controls** use the same language as the lake. A button is a pad of snow. The main one on each
screen is lit by the lamp. A switch that's on is snow-covered, and one that's off is swept bare.

## Layout
**Wide** (a desktop window): a column on the left with the name, sprigs left, time, best and the
pause button. The lake takes the rest.

```
 Firn          ░░░░░░░░░░░░░░░░░░░░░░░░░░
 Beginner      ░░░░░░1   1░░░░░░░░░░░░░░░
               ░░░░░░1   1⚑1░░░░░░░░░░░░░
 ⚑ 10          ░░░░░░2 1 1 1 2░░░░░░░░░░░
 Time 0:42     ░░░░░░░░░░░░░░░░░░░░░░░░░░
 Best 0:31     ░░░░░░░░░░░░░░░░░░░░░░░░░░
 [ ‖ ]         ░░░░░░░░░░░░░░░░░░░░░░░░░░
```

**Tall** (a phone held upright, or a tall window): a bar on top with sprigs left, time and the
pause button. The lake fills the width. Under it, where a thumb reaches, is the Sweep / Mark
switch. Expert is turned on its side, 16 wide and 30 down, and the lake can be zoomed and panned.

## Motion
Motion answers actions (`fx.rs`). There's no ambient motion.

- Swept snow thins and draws in to the middle of its cell. An opening spreads out from where
  you swept as a wave, never longer than half a second.
- A sprig is pushed in: it drops, overshoots and settles.
- The counter rolls like a tally when a sprig goes in or out.
- A loss: the ice breaks, cracks run out, and the other holes open in order of distance.
- A win: sprigs stand up on every weak spot left unmarked and a skater's line loops over the lake.

Reduced motion makes every one of these instant.

## Sound
All synthesised at startup. The palette is the lake's own:

- **Sweep:** a broom of twigs, a short brush of filtered noise. A wide opening is a longer brush
  with the ice singing under it.
- **Singing ice:** real lake ice *chirps*. Sound travels through a plate at a speed that rises
  with pitch, so a crack far off arrives highs first, as a falling "pyew". That chirp is the
  signature: it answers openings, wins and losses.
- **Sprig in:** snow crunching underfoot, then a small wooden knock. Out: the crunch alone.
- **Chord:** two quick brushes.
- **Loss:** a dry crack, a long low boom under the ice and chirps running away into the distance.
- **Win:** a run up the kantele, the northern lap zither, over singing ice.
- **Buttons:** knocks on a wooden post.

**Music:** an original loop in 5/4, the metre of old Baltic-Finnic rune songs, in A minor
pentatonic. It has four layers, added as the lake is cleared:

1. a plucked kantele, always there;
2. a bowed drone, from a quarter of the lake swept;
3. a soft frame drum and sleigh bells, from half;
4. a birch-bark flute with the tune, for the last quarter.

It drops back while paused and fades away at the end.

## Principles
- **The one bold element is snow against ice.** It carries the state of the game, so nothing else
  gets that contrast.
- **One warm thing.** The lamp colour always means "here": what you'll do next, or where you are.
- **Plain copy.** "The ice gave way", "The lake is open", "12 sprigs left".
- **The board is never hidden while you need it.** The results card waits for the holes to show
  and can be put aside to look at the lake.

## Rejected
- **A sea chart** with depth soundings for numbers and buoys for flags. The numbers fit
  beautifully, but a naval mine on a chart is the most literal reading of the game's name.
- **An embroidery sampler** with moths for mines. Too close to Tessera's craft studio.
- **Falling snow.** Pretty for a minute, and then it's movement in the corner of your eye while
  you count.
- **Raised grey bevels,** smileys and seven-segment counters. They belong to another game.
