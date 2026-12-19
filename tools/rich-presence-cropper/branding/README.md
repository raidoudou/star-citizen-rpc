# Rich Presence Cropper logo

**The idea:** a wide image cut down to its square. The muted brackets are the parts of the image that get cropped away. The solid square is what is kept.

## Files

| File | Use |
|---|---|
| `symbol.svg` | master symbol, one colour (black) |
| `symbol-small.svg` | the same symbol redrawn for 16–32 px: heavier brackets, wider gap |
| `symbol-color.svg` | colour symbol for dark backgrounds |
| `symbol-color-light.svg` | colour symbol for light backgrounds |
| `app-icon.svg` / `app-icon-small.svg` | app icon on its dark tile: the regular one from 48 px up, the small one for 16–32 px |
| `lockup-dark.svg` / `lockup-light.svg` / `lockup-black.svg` | symbol + name, for READMEs and headers, by background |
| `exports/` | PNG renders (1024 px app icon, 1200 px lockups) and one-colour SVG variants |
| `concepts/` | the three original concepts (A Cadre, B Format, C Lot) |

The app's own icons in `../src-tauri/icons/` are made from `app-icon.svg` (48 px and up) and `app-icon-small.svg` (16–32 px). `icon.ico` holds both.

## Colours

| Role | Dark backgrounds | Light backgrounds |
|---|---|---|
| Kept square | `#6ea8ff` (the app's accent) | `#2f6fdb` |
| Cropped-away brackets | `#8d97b3` | `#5b6680` |
| Name | `#e6eaf5` | `#12151f` |
| App icon tile | `#12151f` | — |

In one colour, the whole mark uses that colour. Black, white and the accent all work.

## Type

The name is set in Inter SemiBold (SIL Open Font License) and converted to paths, so the files need no font. Tracking is −1 %, and the cap height is 84/256 of the symbol height, centred on it.

## Rules

- **Clear space:** keep at least the width of one bracket's opening (about 1/10 of the symbol) clear on every side.
- **Minimum size:** use `symbol.svg` down to 48 px and `symbol-small.svg` below that. Do not go below 16 px.
- **Don'ts:**
  - don't change the proportion between the square and the brackets;
  - don't colour the brackets brighter than the square;
  - don't add shadows, gradients or outlines;
  - don't put the colour version on a busy photo (use the one-colour version on a solid band instead).
