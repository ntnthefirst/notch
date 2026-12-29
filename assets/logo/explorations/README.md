# How the logo was found

The brief: small, readable at 16 px and in one colour, starting from a
notch that grows out of the top edge, with one idea of its own. No face,
no letter, nothing that looks like another notch mark.

Every drawing in this folder was rendered at 16, 24, 32 and 256 px on a
light and on a dark surface, and judged on four things: is it legible at
16 px, is the silhouette its own, is it balanced, would you recognise it.
The sheets are not kept; they can be made again:

    scripts/low.ps1 run --features dev -- --compare assets/logo/explorations/directions target/logo/directions

## Six directions (`directions/`)

1. **Fused**: a bar with the notch hanging from it. Clear, but it reads as
   a letter T.
2. **Cutout**: a tile with the notch cut out of its top. Reads as a bag,
   and it is the screen-with-a-notch picture everyone already uses.
3. **Nest**: the notch with the shape it grows into drawn around it. The
   only one that says what this notch does. Too heavy at 16 px as drawn.
4. **Drop**: the notch as a drop leaving the edge. A tongue, not a notch.
5. **Slot**: the panel as a tray under the edge. A bucket.
6. **Line**: one line that dips. A letter U.

## The idea that won

Direction 3: **the notch together with what it grows into.** A thin line
for the top edge of the screen, the small solid notch hanging from it, and
behind the notch the open panel in a lighter tone. The mark shows both
states of the app at once, which no plain notch picture does, and the two
tones keep it legible in one ink: the solid part alone is still a notch.

## Rounds

- **2** structure: outline versions of the nest went fuzzy at 16 px and
  looked like a mouth; a frame around it became a screen again. The nest
  in two tones (solid notch, tinted panel) was the one to keep.
- **3** and **4** proportions, now on a 16 unit grid: a thin edge line is
  lighter and more exact than a thick bar; a wide notch looks like the
  real one; a deep panel looks like a pot, a wide shallow one like a panel.
  A tint near 40% holds at 16 px.
- **5** colour: a near black tile (the shell is black) with a blue panel
  and a white notch. A blue tile or a blue notch lost the hierarchy.
- **6** the corners of the shell (they reach 1.5 times their radius) on
  the tile, the panel and the notch, and small shoulders where the shapes
  meet the edge line.
- **7** place and depth: the mark sits just above the middle of the tile;
  a rim of light on the tile keeps it visible on a dark taskbar. A halo
  behind the panel made the small sizes muddy.
- **8** the glass: the panel fades downwards, so it reads as light
  falling from the notch and not as a filled bucket.
- **9** every size drawn again on its own pixel grid (`../grid/`), and
  judged on the logo sheet scene (`--render`, file `logo-sheet@100.png`).
- **10** the notch widened at 20 and 24 px to keep its share of the
  panel; a hairline of light on the edge of the glass in the master.
- **11** a shallower panel and the mark centred on the tile.

## What is used

- `../notch.svg` and `../notch-mono.svg` are the masters (256 units).
- `../grid/` has a drawing per size for 16, 20, 24, 32, 40 and 48 px, in
  which every edge lies on a pixel border and the edge line is one or two
  whole pixels thick. 64 px and up use the master, whose measures are all
  multiples of four.
- The icon files and `../notch-1024.png` are made from these drawings and
  are committed, because the build embeds them. After changing a drawing:

      scripts/low.ps1 run --features dev -- --logo assets/logo

The drawings use a small part of SVG on purpose (filled paths with lines,
curves and arcs, plain colours and straight gradients), which is what the
reader in `src/dev/svg/` understands.
