# Conexus design assets: plan

This is the plan for how we store the logo and the favicon, and how we make a favicon
that works in both light mode and dark mode. Nothing here is built yet. Read it, tell me
what to change, and then I will build it.

---

## 1. What we have today

| Item | Where it is | What it is |
|---|---|---|
| Master logo | `docs/logo/Conexus.png` | PNG, 2000 x 2000, transparent background |
| App logo | `src/ui/conexus.png` | PNG, 90 x 128, built into the Rust binary |
| Favicon | (none) | The app points the browser tab at the app logo |

The brand colors, read straight out of the master file:

- Blue: `#0A4C86`
- Orange: `#FF751F`

Those two values already match `--brand` and `--accent` in `src/ui/index.html`, so the
app and the logo agree. Good.

### Three problems

**Problem 1: the master is not centered.** The artwork sits in a box from (240, 200) to
(1436, 1908) inside a 2000 x 2000 canvas. There is a wide empty strip on the right. At
large sizes nobody notices. At 16 pixels the mark drifts left and looks broken.

**Problem 2: there is no real favicon.** `src/ui/index.html` line 7 points the tab icon
at `/logo.png`, which is the 90 x 128 header logo. A browser tab shows it at 16 pixels.
The thin orange lines are about 1/100th of the artwork width, so at 16 pixels they are
thinner than one pixel. They disappear or turn into gray mush.

**Problem 3: the master is a PNG.** A PNG has its colors baked in. To make a dark mode
version we would have to hand edit pixels. A vector file (SVG) lets the same file change
color when the user's system is in dark mode. This is the whole reason the next section
recommends drawing an SVG.

---

## 2. Where the files will live

Everything goes under `docs/design/assets/`, split by what each file is for.

```
docs/design/assets/
  README.md                  <- this plan
  brand.md                   <- the color, spacing and usage rules

  source/
    conexus-logo-original.png     <- the 2000x2000 PNG, kept as history
    conexus-logo.svg              <- THE MASTER. Everything else is made from this.
    conexus-favicon.svg           <- THE FAVICON MASTER (simplified mark)

  logo/
    conexus-logo.svg              <- full color, for light backgrounds
    conexus-logo-dark.svg         <- lightened, for dark backgrounds
    conexus-logo-512.png
    conexus-logo-256.png
    conexus-logo-128.png
    conexus-logo-dark-512.png
    conexus-logo-dark-256.png
    conexus-logo-dark-128.png

  favicon/
    favicon.svg                   <- one file, switches color by itself
    favicon-light-16.png
    favicon-light-32.png
    favicon-light-48.png
    favicon-dark-16.png
    favicon-dark-32.png
    favicon-dark-48.png
    favicon.ico                   <- 16 + 32 + 48 in one file, for old browsers
    apple-touch-icon.png          <- 180 x 180, solid background, no transparency
    icon-192.png                  <- for Android and installed web apps
    icon-512.png
```

### The naming rules

1. All lowercase. Words joined by a hyphen. No spaces, no capitals.
2. The name says what it is, then the variant, then the size:
   `conexus-logo-dark-256.png`.
3. `source/` holds files a human edits. `logo/` and `favicon/` hold files a script makes.
   Never hand edit a file outside `source/`. A rebuild will overwrite it.
4. "light" and "dark" name the **background the file is made for**, not the color of the
   ink. `favicon-dark-32.png` is the file you use on a dark background, so its ink is
   light.

That last rule is the one people get backwards. It is written on the file, so we will
also write it in `brand.md`.

---

## 3. The logo asset

### Step 1: draw the master as an SVG

The mark is simple shapes: one thick blue arc shaped like a C, three blue circles on that
arc, and two thin orange lines that connect the circles. I will redraw it by hand as an
SVG. Hand drawing beats auto tracing here, because auto tracing turns clean circles into
hundreds of wobbly points.

The SVG will:

- Sit on a square canvas, `viewBox="0 0 512 512"`.
- Have the artwork centered, with equal space on all four sides.
- Use CSS variables for the two colors, so a dark version is a two line change.
- Carry no text and no embedded fonts.

I will put the new SVG next to the original PNG at the same size and compare them, so we
can confirm the redraw matches before anything else is built on top of it.

### Step 2: the dark background version

On a dark background, `#0A4C86` is close to black. It reads as a smudge. So the dark
version lightens the blue and leaves the orange alone, because orange already has enough
contrast on dark.

| Part | Light background | Dark background |
|---|---|---|
| Blue | `#0A4C86` | `#5AA9E6` |
| Orange | `#FF751F` | `#FF751F` |

`#5AA9E6` on a `#16202B` background gives a contrast ratio near 6:1, which passes the
WCAG AA level for graphics. I will measure the real number during the build and record it
in `brand.md`.

### Step 3: make the PNG sizes

A script makes the PNG files from the SVG. Nobody exports by hand.

### Step 4: replace the app logo

`src/ui/conexus.png` is 90 x 128 and is built into the binary. I will regenerate it from
the new master at 2x pixel density, so it stays sharp on a Retina screen. The route
`/logo.png` in `src/http.rs` does not change.

---

## 4. The favicon asset

### The favicon is a different drawing, not a shrunk logo

This is the important decision in this plan. A favicon is seen at 16 pixels. Detail that
looks good at 512 pixels turns to noise at 16. So the favicon gets its own simplified
drawing:

- Keep the C arc, but make the stroke thicker relative to the size.
- Keep the three circles, but make them larger relative to the size.
- Make the two orange lines much thicker, so they survive at 16 pixels. If they still do
  not survive in testing, drop them at the 16 pixel size only and keep them at 32 and up.
- Trim the empty space. The mark should fill the square.

It stays the same mark. It is just drawn for a small size.

### How light and dark mode works

Browsers do not all support the same trick, so we use three layers. The browser takes the
best one it understands.

**Layer 1: one SVG that switches itself.** A media query inside the SVG file changes the
fill color when the system is in dark mode. Chrome, Edge, Firefox and Safari 16.4 and
newer all handle this. One file, both modes.

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
  <style>
    :root { --mark: #0A4C86; --link: #FF751F; }
    @media (prefers-color-scheme: dark) {
      :root { --mark: #5AA9E6; }
    }
  </style>
  <!-- shapes use fill="var(--mark)" and stroke="var(--link)" -->
</svg>
```

**Layer 2: PNG files, one set per mode.** For browsers that do not render SVG favicons.

**Layer 3: `favicon.ico`.** The old reliable fallback. Light mode colors only, because
the ICO format cannot switch. Old browsers do not have a dark mode anyway.

Here is what goes in `src/ui/index.html`, replacing the single line at line 7:

```html
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
<link rel="icon" href="/favicon-light-32.png" type="image/png"
      media="(prefers-color-scheme: light)">
<link rel="icon" href="/favicon-dark-32.png" type="image/png"
      media="(prefers-color-scheme: dark)">
<link rel="alternate icon" href="/favicon.ico" sizes="16x16 32x32 48x48">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
```

One honest warning: the `media` attribute on a `<link rel="icon">` is not part of any
standard. Chrome and Firefox respect it. Safari ignores it. That is exactly why the SVG
comes first in the list. Safari 16.4 and newer will take the SVG and switch correctly.
Older Safari falls back to the ICO and shows the light version on a dark tab bar, which
is readable, just not ideal.

### The Apple touch icon is the odd one out

`apple-touch-icon.png` must be 180 x 180 with **no transparency**. iOS puts a black box
behind a transparent icon. So this one gets a solid white background baked in, with the
mark centered inside about 80 percent of the square.

---

## 5. How the files get built

A single script, `scripts/build-design-assets.sh`, makes every file in `logo/` and
`favicon/` from the two files in `source/`. The tools it needs are already installed on
this machine: `rsvg-convert` for SVG to PNG, and `magick` for resizing and for packing
the ICO.

Run it after any change to a source file:

```bash
./scripts/build-design-assets.sh
```

The script will:

1. Render the logo SVG to PNG at 512, 256 and 128, in both the light and dark versions.
2. Render the favicon SVG to PNG at 16, 32 and 48, in both versions.
3. Pack the three light PNG files into `favicon.ico`.
4. Render the Apple touch icon at 180 with a white background.
5. Render `src/ui/conexus.png` at 180 x 256, which is 2x the size it is shown at.
6. Print the size of every file it made, so a file that suddenly balloons is obvious.

Rebuilding is cheap and repeatable. That is the point of keeping only two hand made
files.

---

## 6. Serving the files from the app

The app serves its whole interface from one binary with no asset folder. The favicon
follows the same rule. In `src/http.rs`:

```rust
const FAVICON_SVG: &[u8] = include_bytes!("ui/favicon.svg");
const FAVICON_ICO: &[u8] = include_bytes!("ui/favicon.ico");
```

And new routes next to the existing `/logo.png` route: `/favicon.svg`, `/favicon.ico`,
`/favicon-light-32.png`, `/favicon-dark-32.png` and `/apple-touch-icon.png`. Each gets
the same 24 hour cache header the logo already uses.

The build script copies the needed files into `src/ui/` so `include_bytes!` can find
them. Those copies are build output. The originals stay in `docs/design/assets/`.

---

## 7. One thing to decide

The app interface has no dark mode today. `src/ui/index.html` defines one set of colors
on a light background and nothing else. So the dark favicon will do its job in the
browser tab, but the page under it stays light.

That is fine. The favicon and the page are separate. The browser tab follows the
operating system, not the page. But it is worth knowing that "dark mode support" here
means the tab icon only, until we choose to do the interface as well.

---

## 8. The order of work

| # | Step | Result |
|---|---|---|
| 1 | Make the folders. Copy the original PNG to `source/conexus-logo-original.png`. | Nothing lost |
| 2 | Hand draw `source/conexus-logo.svg`. Compare it against the original. | Master exists |
| 3 | Hand draw `source/conexus-favicon.svg` with the thicker, trimmed shapes. | Small mark exists |
| 4 | Write `scripts/build-design-assets.sh` and run it. | All files exist |
| 5 | Check the 16 pixel favicon on a light tab and a dark tab. Adjust step 3 if needed. | It reads at 16px |
| 6 | Update `src/ui/index.html` and `src/http.rs`. Rebuild and open the app. | The app uses it |
| 7 | Write `brand.md`: colors, clear space, minimum size, what not to do. | The rules are written |
| 8 | Delete `docs/logo/`, now that `docs/design/assets/` holds everything. | One home, not two |

Steps 2 and 3 are the ones that need your eye. The rest is mechanical.

---

## 9. What this plan does not cover

Say the word if you want any of these and I will add them:

- A wordmark, meaning the name "Conexus" set in a chosen typeface next to the mark.
- A social share image, the 1200 x 630 picture that appears when someone posts a link.
- A monochrome version, all one color, for printing or for stamping on a dark photo.
- An animated or seasonal favicon.
- A GitHub organisation avatar or a README banner.
