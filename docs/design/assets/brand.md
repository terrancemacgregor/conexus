# Conexus brand rules

The short version: two colours, one mark, two backgrounds. Do not redraw it, do not
recolour it, and do not edit anything outside `source/`.

---

## The mark

A letter C built from a thick arc with three nodes on it, joined by two links. It says
what the product is: a set of agreed terms, connected. The C is open on the right, so the
mark reads as a container that is still being filled.

---

## The colours

| Name | Hex | Where it is used |
|---|---|---|
| Brand blue | `#0A4C86` | The arc and the nodes, on a light background |
| Mark on dark | `#FFFFFF` | The arc and the nodes, on a dark background such as a browser tab strip |
| Brand orange | `#FF751F` | The two links, on any background |

The first and third values are the same as `--brand` and `--accent` in
`src/ui/index.html`, so the app and the mark cannot drift apart.

### Why there are two blues

`#0A4C86` is a dark colour. On a dark background it turns into a smudge. Measured
contrast, where 3 to 1 is the WCAG AA floor for a graphic:

| Background | `#0A4C86` | `#FFFFFF` | `#FF751F` |
|---|---|---|---|
| White `#FFFFFF` | **8.78** | 1.60 | 2.69 |
| App light `#F6F7F9` | **8.19** | 1.49 | 2.51 |
| App dark text `#16202B` | 1.87 | **6.47** | 6.13 |
| Chrome dark `#202124` | 1.83 | **6.33** | 5.99 |
| Firefox dark `#2B2A33` | 1.61 | **5.57** | 5.28 |
| Black `#000000` | 2.39 | **8.25** | 7.82 |

Bold is the value in use. Every one clears 3 to 1 with room to spare. The unbolded
numbers are why you must not put a light-background file on a dark background.

The orange is used only for the two links, which are a detail, never for text or for a
shape that carries meaning on its own. Its contrast on white is 2.69, below the floor, so
it never has to carry meaning alone.

---

## Which file to use

| You are working on | Use |
|---|---|
| A light page, any size | `logo/conexus-logo.svg` |
| A dark page, any size | `logo/conexus-logo-dark.svg` |
| Something that cannot take an SVG | `logo/conexus-logo-256.png` or the dark twin |
| A browser tab | `favicon/favicon.svg`, with the fallbacks beside it |
| An iOS home screen | `favicon/apple-touch-icon.png` |
| An installed web app | `favicon/icon-192.png` and `favicon/icon-512.png` |

"light" and "dark" name the **background the file goes on**, not the colour of the ink.
`conexus-logo-dark.svg` has light blue ink, because it goes on a dark background. People
get this backwards. Read the table, not the file name.

---

## Clear space and minimum size

**Clear space.** Keep blank space around the mark equal to at least one quarter of its
height. Nothing else goes in that band: no text, no rule, no edge of a box.

The SVG files already carry about 6 percent of blank space inside the canvas. That is not
the clear space. It is there so a square canvas does not clip the mark. Add the clear
space around the file, on top of what is inside it.

**Minimum size.**

| File | Do not go below |
|---|---|
| The logo | 24 pixels tall |
| The favicon | 16 pixels, which is the size it was drawn for |

Below 24 pixels the logo's thin orange links break up. That is what the favicon is for.

---

## The favicon is a different drawing

It is the same mark, drawn again for small sizes:

- The arc stroke is thicker in proportion.
- The nodes are larger in proportion.
- The links are much thicker.
- The opening of the C is a little wider, so the mark fills more of the square.
- The blank space is trimmed.

At 16 pixels the links are dropped completely. Two orange lines under one pixel wide turn
into grey mush and make the mark harder to read, not easier. `favicon-16.png` is the only
file without them.

The favicon sits on a solid brand blue tile with the mark in white, so it reads on a light
tab strip and on a dark one without having to guess which it is on.

Do not use the logo as a favicon, and do not use the favicon as a logo.

---

## What not to do

- Do not edit anything in `logo/` or `favicon/`. Those files are built. The next build
  overwrites them. Edit `source/` and run `./scripts/build-design-assets.sh`.
- Do not stretch the mark. Scale both sides by the same amount.
- Do not rotate, flip, or skew it.
- Do not recolour it. There are three approved colours and no others.
- Do not put a light-background file on a dark background, or the reverse.
- Do not add a shadow, a glow, a gradient, or an outline.
- Do not put the mark on a busy photo. If you must, put it on a plain panel first.
- Do not rebuild `favicon.ico` by hand. The build script packs the three sizes.
- Do not add transparency to `apple-touch-icon.png`. iOS paints black behind it.

---

## Where the files come from

Two hand made files produce everything:

```
source/conexus-logo.svg       the logo master
source/conexus-favicon.svg    the favicon master, drawn for small sizes
```

`source/conexus-logo-original.png` is the 2000 by 2000 PNG the logo started as. It is
kept as history. Nothing is built from it any more.

To change anything, edit a source file and run:

```bash
./scripts/build-design-assets.sh
```

That rewrites `logo/`, `favicon/`, and the copies the Rust binary embeds under `src/ui/`.
Then rebuild the app with `cargo build` so the new bytes go into the binary.
