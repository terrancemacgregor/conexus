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
    favicon.svg                   one file, switches colour by itself
    favicon-light-16.png          16, 32 and 48, for light backgrounds
    favicon-light-32.png
    favicon-light-48.png
    favicon-dark-16.png           the same three, for dark backgrounds
    favicon-dark-32.png
    favicon-dark-48.png
    favicon.ico                   16, 32 and 48 packed into one file
    apple-touch-icon.png          180 square, solid white behind it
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
   ink. `favicon-dark-32.png` goes on a dark background, so its ink is light blue.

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

Browsers do not all support the same trick, so there are three layers. Each browser takes
the best one it understands.

**Layer 1: one SVG that switches itself.** A media query inside the file changes the
colour when the system is in dark mode. Chrome, Edge, Firefox and Safari 16.4 and newer
all handle this.

```svg
<style>
  .mark { color: #0A4C86; }
  .link { color: #FF751F; }
  @media (prefers-color-scheme: dark) {
    .mark { color: #5AA9E6; }
  }
</style>
```

Every shape is drawn with `currentColor`, so one rule repaints the whole mark and the arc
can keep `fill="none"` without a fill rule fighting it.

**Layer 2: PNG files, one set per mode.** For browsers that will not draw an SVG icon.

**Layer 3: `favicon.ico`.** The old reliable fallback, light mode only, because the ICO
format cannot switch. Browsers that old have no dark mode anyway.

This is what `src/ui/index.html` asks for:

```html
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="icon" href="/favicon-light-32.png" type="image/png" media="(prefers-color-scheme: light)">
<link rel="icon" href="/favicon-dark-32.png" type="image/png" media="(prefers-color-scheme: dark)">
<link rel="alternate icon" href="/favicon.ico" sizes="16x16 32x32 48x48">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
```

One honest warning: the `media` attribute on a `<link rel="icon">` is not part of any
standard. Chrome and Firefox respect it. Safari ignores it. That is why the SVG comes
first. Safari 16.4 and newer takes the SVG and switches correctly. Older Safari falls
back to the ICO and shows the light version on a dark tab bar, which is readable, just
not ideal.

### The Apple touch icon is the odd one out

`apple-touch-icon.png` is 180 by 180 with **no transparency**, because iOS paints a black
box behind a transparent icon. It gets a solid white square with the mark inside about 80
percent of it.

---

## How the app serves it

The app serves its whole interface from one binary with no asset folder, and the icons
follow the same rule. `src/http.rs` embeds them with `include_bytes!` and serves each
one, with a one day cache header:

| Route | File |
|---|---|
| `/logo.png` | the header mark |
| `/favicon.svg` | the self switching icon |
| `/favicon.ico` | the old fallback |
| `/favicon-light-32.png` | light background bitmap |
| `/favicon-dark-32.png` | dark background bitmap |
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
