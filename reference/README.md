# Fluent UI React v9 reference

Compare the Rust controls with Fluent UI React v9 using the same fonts,
themes and interaction states. The reference app renders the React controls.
Playwright records geometry, colours and motion in JSON and captures PNGs for
visual comparisons.

Use the [manifest index](manifests/index.json) to find each component's
measurements, case names and counts per theme. Select a group with
`node capture.mjs --sections <group>`.

| Group | Index field | Measurements |
| --- | --- | --- |
| `legacy` (Button, Input, Checkbox and Dialog) | `phase0` | [Shared measurements](MEASUREMENTS.md) and [case names](CASES.md) |
| `core` | `components` | `measurements/<id>.md` and `cases/<id>.md` |
| `advanced` | `advanced` | `measurements/<id>.md` and `cases/<id>.md` |

The index's `coreCaseCount` counts Core cases. Its `totalCaseCount` combines
Legacy and Core. Sum the `advanced` entries separately for the remaining cases.

Pinned versions (exact, never a range):

| package | version | Fluent release channel |
|---|---|---|
| `@fluentui/react-components` | `9.75.3` | stable |
| `@fluentui/react-calendar-compat` | `0.4.9` | compat |
| `@fluentui/react-datepicker-compat` | `0.6.42` | compat |
| `@fluentui/react-icons` | `2.0.347` | stable |
| `react` / `react-dom` | `18.3.1` | |
| `vite` | `8.4.2` | |
| `playwright` | `1.65.2` | |

Each component’s measurements record its source. Advanced capture uses the en-GB browser locale. Calendar and DatePicker
use fixed local dates in May 2025, Monday weeks with the four-day first-week
rule, and en-GB formatting for the date field.

## Choices when Fluent sources differ

The reference follows Fluent UI React for component appearance and interaction.

| Source | Component | Choice |
| --- | --- | --- |
| Fluent website | Dialog | Place the primary action last, as React's Dialog stories do. |
| Fluent website | Field | Use React's diamond-shaped error glyph. |
| Fluent website | SearchBox | Show the clear button whenever React's SearchBox has focus, including with an empty value. |
| Fluent website | Toast | Place the subtitle below the body and use React's 3,000 ms default timeout. |
| Fluent website | Breadcrumb | Use React's chevron divider. |
| Fluent website | TagPicker | Use the rounded shape from React's TagPicker stories. |
| Fluent website | Nav | Use React's layouts as the reference and keep `Nav::collapsed()` as a documented icon-only rail extension. |
| Fluent Web Components | Dialog | Follow React's modal title default and show a close action only when requested. |
| Fluent Web Components | Slider | Follow React and draw the track and thumb without step tick marks. |
| Fluent Web Components | Dropdown and Combobox | Follow the four React appearances: outline, underline, filled-darker and filled-lighter. |
| Fluent Web Components | Field | Follow React's vertical and horizontal layouts, with the label preceding the control. |

## Quick start

```bash
cd reference
npm ci
npx playwright install chromium   # no-op if the browser is already cached
node capture.mjs              # build, serve, capture, regenerate the docs
```

That writes:

```
reference/manifest.json                              # checked in — Legacy numeric contract
reference/CASES.md                                   # checked in — Legacy case names
reference/MEASUREMENTS.md                            # checked in — Legacy tables
reference/manifests/<id>.json                        # checked in — one Core or Advanced component each
reference/manifests/index.json                       # checked in — what exists, with counts
reference/cases/<id>.md                              # checked in — its case names and grammar
reference/measurements/<id>.md                       # checked in — its tables, notes, motion
reference/captures/<theme>/<dpr>x/<case>.png         # git-ignored — one crop per case
reference/captures/<theme>/<dpr>x/_pages/<id>.png    # git-ignored — each section whole
reference/captures/<theme>/manifest-<dpr>x.json      # git-ignored — full per-run record, Legacy
reference/captures/<theme>/manifests/<id>-<dpr>x.json  # git-ignored — full per-component record
reference/captures/diagnostics.json                  # git-ignored — what was forced, what failed
```

For a quick check, use `node capture.mjs --themes light --dpr 1 --no-png
--contract-out /tmp/reference-check`. Keep partial results outside the
working tree so they cannot overwrite a complete set of themes.

## Looking at the page by hand

```bash
cd reference
npm run dev          # http://127.0.0.1:5319
# or, against the production build:
npm run build && npm run preview   # http://127.0.0.1:5320
```

URL parameters drive everything the capture script drives:

| parameter | values | default |
|---|---|---|
| `theme` | `light` (`webLightTheme`), `dark` (`webDarkTheme`), `high-contrast` (`teamsHighContrastTheme`) | `light` |
| `font` | `inter`, `selawik` | `inter` |
| `section` | `controls` (Button + Input + Checkbox on one page, as in Legacy), or a component id from [the index](manifests/index.json) | `controls` |

```
http://127.0.0.1:5319/?theme=dark&font=inter
http://127.0.0.1:5319/?theme=light&section=dialog
http://127.0.0.1:5319/?theme=high-contrast&section=tablist
```

Each section renders one component. Use `section=controls` to see Button,
Input and Checkbox together.

The page publishes what it is showing on `window.__REFERENCE__`
(`section`, `theme`, `font`, `order`, `sections`, `current`); `capture.mjs`
reads the section's parts, grammar and notes from there, so the page and the
generated documents cannot disagree.

## Capture options

```bash
node capture.mjs                                   # 3 themes x {1x, 2x}, every section, full docs
node capture.mjs --themes light --dpr 1            # fast iteration
node capture.mjs --sections slider,switch          # only these components
node capture.mjs --sections core                   # the Core tier (or: legacy, all, controls)
node capture.mjs --sections advanced               # the Advanced tier
node capture.mjs --no-png                          # numbers and docs only, no images
node capture.mjs --contract-out /tmp/scratch       # write the checked-in files somewhere else
node capture.mjs --jobs 3                          # theme x scale combinations in parallel
node capture.mjs --text-layout whole-pixel         # a what-if: see "Text layout" below
node capture.mjs --viewport 1440x1000 --dpr 1,2,3  # other sizes / scales
node capture.mjs --font selawik                    # -> manifest-selawik.json, manifests-selawik/, ...
node capture.mjs --no-build                        # reuse the existing dist/
node capture.mjs --out /tmp/scratch-captures       # write images elsewhere
node capture.mjs --help
```

Defaults: viewport **1200x900**, device pixel ratios **1 and 2**, themes
**light, dark, high-contrast**, font **inter**, every section, 3 jobs.

Things worth knowing:

- `manifest.json` is only written
  when all four Legacy sections were captured. Per-component manifests are
  only written for components that were captured. `manifests/index.json` is
  rebuilt from the files on disk. An Advanced-only run updates just the
  `advanced` array in an existing index.
- **`--contract-out DIR`** redirects every checked-in file to `DIR`. Use it to
  compare a run against what is committed without touching the working tree.
- A `--font` other than the default writes to `manifest-<font>.json`,
  `manifests-<font>/` and so on, so an exploratory run can never clobber the
  real contract.
- The run exits non-zero if a case name is duplicated, a case is missing from a
  theme, a section's note refers to a measurement that does not exist, or the
  font did not load.

## Text layout

Everything in this directory is measured with the font's own, fractional glyph
advances: `Button` at 16px semibold Inter is **50.906px** wide (10.547 + 9.797 +
5.656 + 5.656 + 9.750 + 9.797). That is how macOS, Windows and GPUI lay text
out, so a text's width here is the width the Rust side shapes it to. Every
tier and its PNGs are captured this way.

Headless Chromium on Linux does not do this by default. It hints text, and as
a consequence rounds every glyph advance to a whole pixel: the same `Button`
lays out as 11+10+6+6+10+10 = **53px**. Launching Chromium with
`--font-render-hinting=none` turns the rounding off, which is what `capture.mjs`
does:

| `--text-layout` | Chromium arguments | `Button`, 16px, 600 | written to |
|---|---|---|---|
| `fractional` (default) | `--font-render-hinting=none` | 50.906px | the contract: `manifest.json`, `manifests/`, `captures/` … |
| `whole-pixel` | none | 53px | `manifest-whole-pixel.json`, `CASES-whole-pixel.md`, `MEASUREMENTS-whole-pixel.md`, `manifests-whole-pixel/`, `cases-whole-pixel/`, `measurements-whole-pixel/`, `captures-whole-pixel/` |

`whole-pixel` is a what-if, for seeing what Chromium's default would have
measured. It never overwrites the contract and its output is not checked in.

Every manifest says which mode produced it, with the probe that proves it:

```jsonc
"textLayout": {
  "mode": "fractional-advances",
  "chromiumArgs": ["--font-render-hinting=none"],
  "probe": { "text": "Button", "fontSize": 16, "fontWeight": 600, "width": 50.9063, "advances": [10.5469, …] }
}
```

`manifests/index.json` repeats the mode per component and for Legacy.

One difference in text remains between the reference and GPUI, and it is in
layout, not in shaping. Chromium lays a box out at its text's fractional width:
a medium Checkbox with its label is 110.66px wide. GPUI rounds a text's width
up to a whole pixel before laying it out, so the same checkbox is 111px. A box
whose width its text decides is therefore up to a pixel wider on the Rust side,
never narrower, and the comparison suite allows exactly that
(`TEXT_WIDTH_CEILING` in `apps/gallery/tests/reference/checks.rs`).

## The font

The page loads the **same font files the Rust side bundles**, so a difference
can never come from the typeface:

- `../crates/fluent-assets/assets/fonts/inter/Inter-{Regular,Medium,SemiBold,Bold}.otf` → weights 400/500/600/700
- `../crates/fluent-assets/assets/fonts/selawik/{selawk,selawksb,selawkb}.ttf` → weights 400/600/700

They are **not copied into `reference/` and never modified**. A small Vite
plugin (`vite.config.mjs`) serves `<repo>/crates/fluent-assets/assets/fonts/**` at `/fonts/**` in both
`dev` and `preview`, resolved relative to this directory.

Faces are registered with the **FontFace API** (`src/fonts.js`), not a
`@font-face` stylesheet, and awaited before React mounts. That matters: a
stylesheet fails *silently*, and an early version of this page rendered every
measurement in a fallback face without complaining. Now `await face.load()`
rejects on a 404 or parse error, the failure is recorded on
`<html data-font-warning>`, and `capture.mjs` exits non-zero.

As a second check, the page measures one string in the reference family and in
`sans-serif` / `serif` / `monospace` and records the widths
(`fontDiagnostics.fontFingerprint`). If the reference width ever equals a
generic's, the face is not being used and the run fails. **Every section runs
both checks**, and every Core manifest carries its own `fontDiagnostics`.

Fluent's `fontFamilyBase` **and** `fontFamilyNumeric` tokens are overridden on
the theme object, so every component — including digits — uses the bundled face.
`fontFamilyMonospace` uses the React default in the reference app, so
`Text font="monospace"` is not captured.

> **Selawik has no Medium/500 face.** Fluent uses `fontWeightMedium` for e.g.
> `Label` and `DialogTitle`, so under `?font=selawik` a 500 request falls back to
> the 400 face. That is a genuine difference from Inter, not a bug in this page.

## How each interaction state is produced

A screenshot cannot hover, press or tab. The rule followed here is: **never
re-declare a Fluent colour.** Nothing in `src/page.css` touches any `.fui-*`
element — no padding, border, radius, colour, size or weight. Every state is
produced by making the browser match Fluent's *own* generated rules.

Each case declares what it needs as attributes, and `capture.mjs` applies them:

| attribute | on | what the capture script does |
|---|---|---|
| `data-case="name"` | the measured element | records it under that name |
| `data-force-pseudo="hover active"` | the case element, or any element inside it | CDP `CSS.forcePseudoState` with that list (`hover`, `active`, `focus`, `focus-visible`, `focus-within`) |
| `data-force-attr="a b"` | same | sets each named attribute, e.g. `data-fui-focus-visible`, `data-fui-focus-within`, `data-activedescendant-focusvisible` |
| `data-force-event="mouseover mousedown"` | same | sends events to Fluent’s own handlers when the appearance depends on runtime state. Rating and the Calendar grid use pointer events. SearchBox uses `focusin` for trailing content and Tree uses `mouseover` and `focus` for row actions |
| `data-case-pad="N"` | the case element | grows the PNG crop by N CSS px on every side |
| `data-part="name"` | an element inside a case | records it as a part of that case |
| `data-part-of="case"` | an element anywhere | records it as a part of that case although it is outside it (a portalled surface's trigger) |

`src/force.js` maps a state name to those attributes. Legacy uses
`forceProps()`. Core and Advanced use `forceFor(kind, state)`, where `kind` says
how the component is built:

| kind | used by | hover / pressed | focus |
|---|---|---|---|
| `self` | Link, Tab, Card, MenuItem | `:hover` / `:hover:active` on the element | `data-fui-focus-visible` on the element, plus `:focus:focus-visible` |
| `hidden-input` | Radio, Switch | on the root **and** on the invisible `<input>` | `:focus-within` and `data-fui-focus-within` on the root; `:focus:focus-visible` on the input |
| `field` | Textarea, SpinButton, Dropdown, Combobox | `:hover` on the root | `:focus-within` on the root, `:focus` on the inner control |
| `slider` | Slider | on the root and the `<input>` | `:focus-within` and `data-fui-focus-within` on the root |

A few cases need more than one of those at once, because that is what really
happens: pressing a SpinButton step button or a Dropdown also focuses the field,
and Fluent moves focus to a menu item the moment the pointer enters it. Each
component's `cases/<id>.md` says exactly what its states force.

**Why the focus ring is an attribute, not `:focus-visible`.** Fluent's keyboard
ring is not CSS `:focus-visible`. `@fluentui/react-tabster` decides at runtime
whether focus was keyboard-driven and stamps `data-fui-focus-visible` (or
`data-fui-focus-within`) onto the element; the stylesheet keys off the
attribute. Setting the same attribute activates exactly the rule tabster would
have activated.

To check a forced state, inspect `focusFidelity` in `manifest.json` for
Button, Input and Checkbox. For other interactive sections, check the
manifest's `interactionFidelity` and the table in `measurements/<id>.md`.
The capture script compares the forced styles of each element and its parts
with the result of hovering, pressing or tabbing to the live control.

**Why `pressed` forces both `:hover` and `:active`.** That is what a real press
is — the pointer is over the element — and Fluent's pressed rules are literally
`:hover:active`.

### Overlays

Menu, Popover, Tooltip and the Dropdown and Combobox listboxes are captured
**open**, using the real `open` / `visible` props. The case element is the
surface; its trigger is the part `trigger` (marked with `data-part-of`), so the
offset between them is in the record: every part has a box relative to its
case element, and a trigger above its surface simply has a negative `y`. The
PNG of an overlay case is the union of the surface and its trigger, padded for
the shadow.

On an overlay section the capture script grows the viewport to the height of
the page first (`fitViewport`), so that floating-ui never flips or shifts a
surface because it ran out of room. The position is then the one the component
asks for.

DatePicker, TagPicker and Overflow use the same surface and trigger convention.
Drawer uses a local portal mount and Toast uses an inline Toaster inside a
positioning region, so each backdrop or notification stack stays with its case.

### Motion and frozen animations

Transitions are neutralised with `prefers-reduced-motion: reduce` (Playwright's
`reducedMotion` option), a rule Fluent itself ships: it shortens
`transition-duration` to `0.01ms` and changes no resting value.

For looping progress and loading indicators the capture uses reduced motion
off and pauses each animation at a stated time.

| component | frozen at | why there |
|---|---|---|
| Spinner | 375ms | a quarter of its 1.5s period |
| ProgressBar (indeterminate) | 750ms | a quarter of its 3s period: the bar's `translate` is 0% and it sits at the left end of the track |
| Skeleton | 500ms | the same elapsed time for wave and pulse, with the gradient and opacity recorded on the pseudo-element |

The script pauses each running animation through the Web Animations API, sets
`currentTime`, and screenshots with animations allowed, so the PNG and the
numbers are of the same instant. The time, and every animation with its
duration, easing and progress, are recorded in the manifest under `frozen`.

Durations and easings are recorded as numbers for every component in a separate
pass with reduced motion off: each manifest's `motion` holds the computed
`transition-*` and `animation-*` properties of every case and part that has
any, the `@keyframes` rules those animations name (read from the CSSOM), and
every `element.animate()` call the page made, with its keyframes and timing.
That last one is how the react-motion animations (the Menu and Popover entry,
the ProgressBar slide) are captured: they are not in any stylesheet.
`measurements/<id>.md` has a Motion section that tables them.

### What is *not* forced or measured

- **High contrast.** The reference captures `teamsHighContrastTheme` with
  `forced-colors` disabled. Operating system colour overrides are outside
  the comparison.
- **`::placeholder` colour** cannot be read with `getComputedStyle`. The
  placeholder PNGs of Input, Textarea and Combobox carry it; the manifests do
  not. (Dropdown's placeholder is a colour on its button and *is* recorded.)
- **Exit animations.** The motion pass records the animations that run when a
  surface opens. Nothing closes during a capture, so closing animations are not
  recorded.
- **Position of pseudo-element parts that are not absolutely positioned.** A
  pseudo-element has no box of its own to ask for. When it is `position:
  absolute` its box is derived from its computed `top`/`left`/`width`/`height`;
  when it is in normal flow (the Popover and Tooltip arrow's `::before`, the
  Divider's lines) the record has its size and style but no `x`/`y`.
- **Pseudo-element boxes are before any `transform`.** The Radio dot is recorded
  as 16x16 with `transform: scale(0.625)`, not as 10x10.
- **`:visited`, `:target`** — not reachable.
- **Pressed on Input and Textarea** — Fluent gives them no pressed appearance;
  `:active` on the root is folded into the `focus-within` rule.
- **Hover + focus simultaneously** — only where Fluent itself makes them
  coincide (Menu). The mechanisms compose, so add a case if one is needed.
- **Tooltip timing** (show and hide delay) is behaviour, not appearance.

## Case names are a contract

Every captured element carries `data-case="…"`. Use the same names in the
Rust gallery. Find them in [CASES.md](CASES.md) and `cases/<id>.md`.
Each component file starts with its naming rules. Replace `/` with `__`
in PNG filenames.

```
button/primary/medium/rest
input/filled-darker/large/invalid/focus
dialog/modal/surface
switch/checked/small/label-before/hover
tablist/vertical/subtle-circular/large/icon-label/selected/focus
menu/checkmarks/checkbox-checked/pressed
popover/brand/medium/arrow/below
text/preset/caption-1-strong
```

A Core or Advanced name always starts with its component's id, and the segments after it
are in the order the grammar gives. The last segment is the state where the
component has states.

## What is checked in, and why

| path | checked in? | why |
|---|---|---|
| `package.json`, `package-lock.json` | yes | reproducible install |
| `src/`, `lib/`, `index.html`, `vite.config.mjs`, `capture.mjs` | yes | the page and the tooling |
| `manifest.json` | **yes** | the Legacy comparison contract |
| `CASES.md`, `MEASUREMENTS.md` | yes | generated, but they are the spec the Rust work is read against |
| `manifests/*.json` | **yes** | the Core and Advanced contracts, one file per component |
| `cases/*.md`, `measurements/*.md` | yes | generated names, grammar, tables and what is easy to get wrong |
| `captures/**` | no | regenerable PNGs and per-run records |
| `captures-whole-pixel/`, `manifest-whole-pixel.json`, `CASES-whole-pixel.md`, `MEASUREMENTS-whole-pixel.md`, `manifests-whole-pixel/`, `cases-whole-pixel/`, `measurements-whole-pixel/` | no | the output of `--text-layout whole-pixel`: a what-if, not the contract |
| `node_modules/`, `dist/` | no | install/build output |

The PNGs are for a human doing the side-by-side gate. The numbers are for CI.
Pixel-diffing an anti-aliased glyph tells you nothing useful; asserting that a
medium Button is 32px tall with 12px horizontal padding, a 4px radius and
`rgb(209,209,209)` border tells you everything.

### Reading a manifest

`manifest.json` and every `manifests/<id>.json` have the same shape:

```jsonc
{
  "fluentReactVersion": "9.75.3",
  "viewport": { "width": 1200, "height": 900 },
  "styleProps":  [ /* every property recorded for an element, in order */ ],
  "pseudoProps": [ /* every property recorded for ::before / ::after */ ],
  "partSelectors": { "indicator": ".fui-Switch__indicator", … },
  "focusFidelity": [ /* real-keyboard-focus vs forced comparison */ ],
  "styleDefaults": {
    "style":  { /* most common value of each property across all cases */ },
    "after":  { /* same, for ::after */ },
    "before": { /* same, for ::before */ },
    "parts":  { "indicator": {…}, "thumb": {…}, "label": {…} }
  },
  "themes": {
    "light": [
      {
        "case": "switch/checked/medium/label-after/rest",
        "tag": "div",
        "box": { "width": 112.56, "height": 36 },
        "pad": 6,                                                  // only when the crop is padded
        "style": { "display": "inline-flex", … },                  // SPARSE
        "after": { … },                                            // SPARSE, only when there is one
        "parts": { "thumb": { "box": { "x": 29, "y": 9, "width": 18, "height": 18 }, "style": {…} } }
      }
    ],
    "dark": [ … ], "high-contrast": [ … ]
  }
}
```

Per-case `style` / `after` / `before` / `parts[*].style` objects are **sparse**:
they hold only the properties that differ from the matching object in
`styleDefaults`. Merge to read:

```js
const effective = { ...manifest.styleDefaults.style, ...theCase.style };
const thumb = { ...manifest.styleDefaults.parts.thumb, ...theCase.parts.thumb.style };
```

Nothing is lost — it is pure deduplication. `styleProps` and `pseudoProps` list
every property recorded, in order; treat that list as part of the contract.

A Core or Advanced manifest extends `manifest.json` in these ways:

- **More properties.** `styleProps` and `pseudoProps` start with the Legacy
  lists and add layout (`position`, insets, flex and grid), text
  (`text-decoration-*`, `white-space`, `text-overflow`), paint
  (`background-image`, `mask-image`, `filter`, `transform`, `translate`,
  `rotate`, `scale`) and a few more. The Legacy lists are untouched.
- **Parts have a position.** `parts.<name>.box` has `x` and `y` relative to the
  case element's border box, as well as `width` and `height`.
- **Pseudo-elements can be parts.** A part selector ending in `::before` or
  `::after` is recorded with `"pseudo": "::before"` or `"pseudo": "::after"`,
  naming which it is. The case element's own
  `::before` / `::after` are still recorded as `before` / `after`.
- **Parts can be outside the case.** A part marked `"outside": true` (an
  overlay's trigger) is not a descendant of the case element.
- **Extra top-level keys**, after the Legacy ones: `component`, `caseCount`,
  `textLayout`, `interactionFidelity`, `motion`, `frozen`.

The full, non-sparse record including document coordinates, PNG paths and PNG
pixel sizes is written per run to `captures/<theme>/manifest-<dpr>x.json`
(Legacy) and `captures/<theme>/manifests/<id>-<dpr>x.json` (Core and Advanced).

### Reading `measurements/<id>.md`

Each one opens with **What is easy to get wrong**: the things about how Fluent
builds that component that a reimplementation would get wrong by guessing —
indicators that are pseudo-elements, borders that are overlays, rings drawn
inside the box, sizes that do not follow from the tokens. Every number in those
notes is filled in from the run that generated the file (a note that refers to
a measurement that does not exist fails the capture), so they cannot drift from
the tables below them. Then come the geometry and colour tables, the Motion
section, and the forced-versus-real comparison.

### Crops

PNGs are cropped to the element's own border box, grown outward to whole CSS
pixels so the dimensions are stable. Cases whose state paints *outside* that box
declare `data-case-pad` — a focus ring at `-2px`, an Avatar's active ring, an
overlay's shadow — and the exact offset of the element inside its PNG is
recorded per run as `pngInset`. An overlay's crop also takes in its trigger.

@2x is a true `deviceScaleFactor: 2` render, not an upscale: a 97x32 case is a
194x64 PNG.

At integer DPRs, Advanced sections use the settled whole-page raster for their
individual crops. Each crop uses the same padded case and outside-part bounds
at the capture scale. This keeps viewport scrolling from affecting the sampled
frame and avoids a separate browser screenshot for each case.

## Adding a component

1. Write `src/sections/<id>.jsx`. It default-exports
   `{ id, component, parts, grammar, states, notes, Render }` (and, where they
   apply, `summary`, `fidelity`, `freeze`, `fitViewport`). `Render` returns the
   cases, each a real Fluent component carrying `data-case`, wrapped in
   `CoreCase` from `src/shell.jsx`.
2. Register it in its tier in `src/sections/index.js`. Advanced sections use
   the stable barrel by default. Set `source` for a separately pinned package.
3. `node capture.mjs --sections <id> --themes light --dpr 1 --contract-out /tmp/x`
   until the names, the parts and the notes are right, then run it for real.

Existing case names never change; that is the whole point of them.

## Layout of this directory

```
reference/
  index.html            page shell
  vite.config.mjs       build config + the /fonts/** plugin
  capture.mjs           the capture pipeline; the Legacy contract and documents
  lib/
    core.mjs            Core tier: forcing, parts, freezing, motion, the real-interaction check
    contract.mjs        Core tier: sparse encoding against styleDefaults
    docs.mjs            Core tier: cases/<id>.md and measurements/<id>.md
  src/
    main.jsx            reads ?theme, ?font, ?section and mounts one section
    shell.jsx           Case, CoreCase, Group, Stage: the page chrome around a case
    fonts.js            FontFace loading + the metric fingerprint
    force.js            which mechanism produces which state, and why
    page.css            page chrome ONLY — never touches a .fui-* element
    sections/
      index.js          the registry, and the order sections are captured in
      button.jsx  input.jsx  checkbox.jsx  dialog.jsx     Legacy
      <id>.jsx          one per Core or Advanced component
      _listbox.jsx      shared by dropdown.jsx and combobox.jsx
  manifest.json  CASES.md  MEASUREMENTS.md                generated, Legacy
  manifests/  cases/  measurements/                       generated, Core and Advanced
  captures/             generated, git-ignored
```

## Controls without a React reference

Fluent UI React v9 has no desktop title bar. For GPUI Kit features such as
charts, the editor, docking and virtual lists, see the
[upstream component guide](../docs/upstream-components.md).
