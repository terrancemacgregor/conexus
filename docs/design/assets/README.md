# Conexus design assets

This folder holds the logo and the favicon. The favicon works in both light mode and dark
mode.

Read `brand.md` first if you just need to use a file. This page explains how the folder
is put together and how to change something.

---

## The rule

Two files are made by hand. Everything else is built from them by a script.

```
docs/design/assets/
  README.md                  <- this page
  brand.md                   <- the colour, spacing and usage rules

  source/                    <- EDIT THESE
    conexus-logo.svg              the logo master
    conexus-favicon.svg           the favicon master, drawn for small sizes
    conexus-logo-original.png     the 2000 x 2000 PNG the logo started as

  logo/                      <- BUILT. Do not edit.
    conexus-logo.svg              full colour, for light backgrounds
    conexus-logo-dark.svg         lightened, for dark backgrounds
    conexus-logo-512.png
    conexus-logo-256.png
    conexus-logo-128.png
    conexus-logo-dark-512.png
    conexus-logo-dark-256.png
    conexus-logo-dark-128.png

  favicon/                   <- BUILT. Do not edit.
    favicon.svg                   the icon, one version for every background
    favicon-16.png                16, 32 and 48
    favicon-32.png
    favicon-48.png
    favicon.ico                   16, 32 and 48 packed into one file
    apple-touch-icon.png          180 square
    icon-192.png                  for Android and installed web apps
    icon-512.png
```

To change anything:

```bash
# edit a file in source/, then
./scripts/build-design-assets.sh
cargo build
```

The script rewrites `logo/`, `favicon/`, and the copies the binary embeds under `src/ui/`.
`cargo build` then puts the new bytes into the binary.

### The naming rules

1. All lowercase. Words joined by a hyphen. No spaces, no capitals.
2. The name says what it is, then the variant, then the size:
   `conexus-logo-dark-256.png`.
3. "light" and "dark" name the **background the file goes on**, not the colour of the
   ink. `conexus-logo-dark-256.png` goes on a dark background, so its ink is white.

---

## The logo

The logo started as one PNG, 2000 by 2000. A PNG has its colours baked in, so a dark
version would have meant hand editing pixels. It also sat off centre on its canvas, with
a wide empty strip on the right.

So the artwork was traced into a vector master by `scripts/trace-logo.py`. That script
splits the PNG into a blue mask and an orange mask, traces each one with potrace, and
writes both as paths in one SVG, cropped to the ink and centred on a square canvas.

The trace was checked against the original: the shapes agree to within 0.7 percent of
their area, and the colours match exactly. It is the same drawing, not a redraw.

The colours live in a small stylesheet inside the SVG rather than in the paths, so the
dark version is a colour swap and nothing else.

**One thing to know:** a `fill` attribute cannot hold a CSS variable.
`fill="var(--mark)"` is not valid and renders black. Each path carries a plain hex fill
as a fallback plus a class, and a CSS rule overrides the class. A CSS rule beats a fill
attribute, so the class wins wherever a stylesheet survives.

---

## The favicon

### It is a different drawing, not a shrunk logo

A favicon is seen at 16 pixels. In the logo the orange links are about one hundredth of
the artwork width, so at 16 pixels they are thinner than a single pixel. They disappear
or turn into grey mush.

So the favicon is its own drawing, in `source/conexus-favicon.svg`. It is hand written
and every number in it is commented. Compared with the logo: a thicker arc, larger nodes,
much thicker links, a slightly wider opening so the mark fills more of the square, and no
wasted space.

At 16 pixels even that is not enough for the links, so the 16 pixel files drop them and
show the C with its three nodes alone. Everything from 32 pixels up keeps them.

### How light and dark mode works

The favicon is one file for every background: the mark in white on a solid brand blue
tile, with rounded corners.

An earlier version had no tile. It was blue ink on nothing, with a media query that
switched the ink to white in dark mode. That does not work, and it is worth writing down
why. A browser can run a **dark theme**, so the strip behind the tab is nearly black,
while the page and the operating system are still in **light mode**. The media query asks
about the second thing and never fires, so the icon sits dark blue on near black and
disappears. There is no way for an icon to ask what colour the tab strip is.

A tile solves it by carrying its own background. The icon then reads the same in any
theme, on any platform, at any size, and there is one file to look at instead of a set to
choose between. This is what every other product does, and for the same reason.

```svg
<style>
  .tile { color: #0A4C86; }
  .mark { color: #FFFFFF; }
  .link { color: #FF751F; }
</style>
```

Every shape is drawn with `currentColor`, so one rule repaints the whole mark and the arc
can keep `fill="none"` without a fill rule fighting it.

The PNG files are for browsers that will not draw an SVG icon. `favicon.ico` is the old
reliable fallback. All of them hold the same picture.

This is what `src/ui/index.html` asks for:

```html
<link rel="icon" href="/favicon.svg?v=3" type="image/svg+xml">
<link rel="icon" href="/favicon-32.png?v=3" type="image/png" sizes="32x32">
<link rel="alternate icon" href="/favicon.ico?v=3" sizes="16x16 32x32 48x48">
<link rel="apple-touch-icon" href="/apple-touch-icon.png?v=3">
```

Browsers cache a favicon hard, and a changed file at the same address often does not
arrive. Raise the `v` number whenever the icon changes.

---

## How the app serves it

The app serves its whole interface from one binary with no asset folder, and the icons
follow the same rule. `src/http.rs` embeds them with `include_bytes!` and serves each
one, with a one day cache header:

| Route | File |
|---|---|
| `/logo.png` | the header mark |
| `/favicon.svg` | the icon |
| `/favicon.ico` | the old fallback |
| `/favicon-32.png` | the bitmap version |
| `/apple-touch-icon.png` | iOS home screen |

The build script copies those files into `src/ui/` so `include_bytes!` can find them.
Those copies are build output. The originals stay here.

---

## One thing to know

The app interface has no dark mode. `src/ui/index.html` defines one set of colours on a
light background and nothing else. So the dark favicon does its job in the browser tab,
but the page under it stays light.

That is fine. The browser tab follows the operating system, not the page. But "dark mode
support" here means the tab icon only, until the interface is done as well.

---

## Not included

Say the word and these can be added:

- A wordmark, meaning the name "Conexus" set in a chosen typeface next to the mark.
- A social share image, the 1200 by 630 picture that appears when someone posts a link.
- A monochrome version, all one colour, for printing or for stamping on a dark photo.
- A GitHub organisation avatar or a README banner.
- Dark mode for the app interface itself.
