# Approved images

Use the Gallery pixel tests to catch changes in glyphs, strokes, shadows and
other details that measurements alone can miss. Each platform compares its
own renders with its own approved images. A difference of one level in a
single colour channel fails the test.

The comparison harness selects bundled Inter to match the React reference.
Isolated Textarea cases use the React line height for each control size.
The full page and app screenshots use the theme’s editor line height.
When checking an application's default typography, run it separately. Its
theme prefers installed Segoe UI Variable Text, then Segoe UI, and falls
back to bundled Selawik.

## Check a platform

Point `FLUENT_APPROVED_IMAGES_DIR` at the root of the companion
`gpui-fluent-approved-images` checkout. Alternatively, place or link the
`linux/`, `macos/` and `windows/` directories under the git-ignored
`apps/gallery/tests/approved-images/`.

On Linux and macOS, run these commands from the workspace root.

```sh
export FLUENT_APPROVED_IMAGES_DIR=/path/to/gpui-fluent-approved-images
export FLUENT_REQUIRE_APPROVED_IMAGES=1
cargo test -p fluent-gallery --test approved
```

On Windows, use PowerShell in a signed-in desktop session. The script runs
the suite in batches to bound memory use and checks the final case count.

```powershell
$env:FLUENT_APPROVED_IMAGES_DIR = 'C:\path\to\gpui-fluent-approved-images'
$env:FLUENT_REQUIRE_APPROVED_IMAGES = '1'
.\tools\approved-images\in-parts.ps1
```

When the resolved directory is absent (and neither `FLUENT_APPROVE=1` nor
`FLUENT_REQUIRE_APPROVED_IMAGES=1` is set), `every_page_has_a_module_to_capture_it`
still runs while the pixel and atlas-integrity tests skip cleanly with a single
diagnostic. Set `FLUENT_REQUIRE_APPROVED_IMAGES=1` in release checks or CI jobs
that must fail if the companion directory is missing.

Each command acts on the platform it is run on. A filter narrows either one, as
in the reference suite:

```sh
cargo test -p fluent-gallery --test approved -- /button/        # one component, every set
cargo test -p fluent-gallery --test approved -- light-2x/       # one set
cargo test -p fluent-gallery --test approved -- --exact dark/button/primary/medium/hover
cargo test -p fluent-gallery --test approved -- --list
```

The check is also part of `cargo test --workspace`. It needs no display on
Linux or macOS. On Windows it needs a signed-in session, though it shows no
window: see "Windows" below.

## How it works

- **A case's picture is the capture its reference module already makes.** The
  test target includes the reference suite's modules and runs each
  component's `case` function in a mode where the capture is kept and nothing
  is checked (`suite::picture`). The specimen, the simulated hover or press,
  the crop, and anything a module does by hand (opening a menu, advancing an
  animation, cutting a part out of a shared frame) are the same.
- **Four sets a platform.** Every case in `light`, `dark` and `high-contrast`
  at 1x, and in `light-2x`. A test is named `<set>/<case>`.
- **Repeatable captures.** The test harness clears the renderer's texture
  atlas between sessions so that earlier cases cannot affect the placement
  and filtering of glyphs and images.
- **Stored as atlases.** `<approved-images>/<platform>/<set>/<component>.png`
  (resolved from `FLUENT_APPROVED_IMAGES_DIR`, or the git-ignored
  `apps/gallery/tests/approved-images/` by default) holds every case of one
  component in one set, with `<component>.txt` beside it: one line a case,
  giving where it is in the picture and a hash of its pixels. Cases with
  identical pixels share one place. `environment.txt` in the platform's
  directory records the machine the set was made on.
- **Memory use.** The test loads each atlas at its first comparison and
  releases it after the last selected case for that component and set.
- **A run writes nothing under `approved-images/`** unless it was asked to
  approve.

Two more tests in the target look at the files and not at the screen, on
every platform for every platform: each atlas agrees with its index, and
every platform has a picture of every case of every registered component and
of nothing else. So a component with no pictures for macOS fails on Linux too.
A platform whose pictures are out of date is only found by running there.

## Reading a failure

```text
---- light/checkbox/unchecked/medium/label-after/rest ----
291 of 6096 pixels differ from the approved image for linux, by up to 4 of 255
  new, approved and where they differ, side by side: target/fluent-snapshot/approved/linux/light/checkbox__unchecked__medium__label-after__rest.png
  new image: target/fluent-snapshot/approved/linux/light/checkbox__unchecked__medium__label-after__rest.new.png
  if the new image is right, approve it:
  FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved -- --exact light/checkbox/unchecked/medium/label-after/rest
```

The first image is the one to open: the new picture, the approved one, and a
map of the pixels that differ, enlarged four times (twice at 2x). This is that
case with the checkbox label's colour made four levels lighter, which the eye
does not see and the reference suite allows:

![new, approved, difference](captures/approved-images/linux-label-4-levels-lighter.png)

Only the cases that fail in a run have images there. The other failures say
what they are:

- **`no approved image for <platform>`**: the case was never approved here.
  The new picture is written for looking at. It is a failure, never a pass.
- **`... and its index disagree`**: a `.png` and its `.txt` are from different
  commits, or one was edited. Approve the component again on that platform.
- **`<platform> lacks an approved image of N cases`**: run the approve command
  on that platform.
- **A note that the set was made on another machine** is printed after a
  failing run when `environment.txt` does not describe this machine. See
  "Another machine".

## Approving

Review the difference images before replacing any approved files. To
approve only Button on Linux or macOS, use the same checkout as above.

```sh
FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved -- /button/
```

Omit the filter to approve the entire platform. On Windows, run
`.\tools\approved-images\in-parts.ps1 -Approve` for a full approval.
Repeat the check without approval enabled and inspect the changes in
`gpui-fluent-approved-images` before committing them there.

- Only `FLUENT_APPROVE=1` approves. Unset, empty or `0` compares; any other
  value is refused. Nothing in the test or the workspace sets it, and the
  helper script for Windows sets it only when given `-Approve`.
- An approving run compares nothing and passes; it replaces the pictures of
  the cases it ran, keeps the others, and drops pictures of cases that no
  longer exist. Run with no filter, it also removes atlases of components and
  sets that are gone.
- An atlas whose pictures did not change is not rewritten, so approving
  everything after a small change touches only the files that changed.
- A component's atlas is packed when the last of its cases in a set has been
  pictured, and only the encoded files are kept from then on. All of them
  are written after the last case of the run, in the order of the sets and
  then of the components' names. A run that is stopped has written nothing.
- Each platform is approved on that platform. A change to how something is
  drawn is approved three times, on three machines, and the three sets are
  committed together or one after another.
- Approving a part of the set on a machine other than the one in
  `environment.txt` is refused, because it would mix two machines' pictures in
  one set. Approve everything there instead. On Windows "everything" is
  `in-parts.ps1 -Approve`, which tells each of its parts that it is one of a
  run of every case (`FLUENT_APPROVE_IN_PARTS=1`); nothing else sets that. If
  such a run is stopped part of the way, the set holds both machines'
  pictures until it is run again to the end.

## A new component

Register the component with the Gallery and the reference suite as shown
in [Adding a component](adding-a-component.md). The approved-image tests
pick up each case automatically. Follow [Approving](#approving) with the
new component's slug in place of `button` on each platform.

What the module must do is what the recipe already asks: capture through its
`Worker` (`suite::control`, `Worker::capture`, `Worker::session`,
`Worker::shared`) and finish each case through `suite::control`,
`suite::checked` or `suite::checked_in`. A module that finishes a case some
other way, or captures past its `Worker` so that its 2x pictures come out at
1x, fails here with a message saying so.

Two branches that each approve a different component touch different files.
Two that approve the same component conflict in its `.png` and its `.txt`
(the index is never merged as text): take either side and approve the
component again.

## A desktop page

The desktop application tier (key caps, the menu bar, document tabs, the
status bar) has no Fluent UI React counterpart, so it has no reference
cases, no reference module and no capture. Its components are pictured here
all the same, from a page kind of their own: a **desktop page**. The
gallery's navigation lists them under "Desktop application". `keycap` (Keycap, key
caps) is the first, and the worked example of everything below.

A desktop component `<id>` is these files and lines. `<id>` is the module
name, the page's slug and the first segment of every case name.

| | file | registered by one line in |
| --- | --- | --- |
| the component | `crates/fluent-components/src/<id>.rs` | `crates/fluent-components/src/registry.rs`: `    <id>: <Exports>;` at the end of `components! { … }` |
| its UI tests | `crates/fluent-components/tests/<id>.rs` | nothing |
| its gallery page | `apps/gallery/src/pages/desktop/<id>.rs` | `apps/gallery/src/pages/desktop/mod.rs`: `    <id>,` inside `desktop_pages! { … }` |
| its pictures | `apps/gallery/tests/desktop/<id>.rs` | `apps/gallery/tests/desktop/registry.rs`: `    <id>,` inside `desktop! { … }` |
| its examples (optional) | `apps/gallery/src/examples/<id>.rs` | `apps/gallery/src/examples/mod.rs`: `pub mod <id>;` and `("<id>", super::<id>::SOURCE),` in `FILES`, each in its alphabetical place |

The three registries are union-merged (`.gitattributes`): add your own line
and change no other. There is no line in `apps/gallery/src/pages/registry.rs`,
`apps/gallery/tests/reference/registry.rs` or `reference/`.

**The page.** `pub static PAGE: Page = Page::desktop(slug, label, cases,
open, specimen, isolate);`, written as a component page is
(`pages/desktop/keycap.rs`): typed specs, `cases()` built from them, `find`,
`isolated`, `isolate`, and a view that returns the one specimen when it is
isolated and otherwise `specimen::component_page` with
`specimen::page_header`, examples and one `specimen::states(title,
specimen::matrix(…))` card a group. The case list is the page's own:

- names are `<id>/<part or variant>/…/<state>`, each segment non-empty,
  built with `Case::new(&[PAGE.slug, …, state.segment()], state, support)`;
- every name starts with `<id>/`, and no name is listed twice;
- the slug is not a component of `reference/manifests/index.json`;
- a hover or pressed case is `Support::Unsupported` (`State::support()` says
  so), as on any page.

`cargo test -p fluent-gallery --lib` checks all of it
(`a_desktop_page_names_its_own_cases_and_is_not_in_the_reference`), and that
every case parses back to its page.

**The pictures.** `apps/gallery/tests/desktop/<id>.rs` has one function, the
same shape as a reference module's, which the approved suite calls for each
case in each set:

```rust
//! Keycap's pictures.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::desktop_control(worker, page, case, theme)
}
```

`suite::desktop_control` captures the specimen in the state its
`Case::state()` names (the pointer over it, a press, a Tab into it) with the
suite's 8px of canvas, and keeps the capture as the picture; nothing is
checked against a reference. A case that needs more (a part hovered, a menu
opened, keys pressed) opens a session and finishes with `suite::pictured`:

```rust
let capture = worker.session(
    suite::spec(theme, case).interaction(Interaction::Rest),
    page,
    case,
    |session| {
        session.click(&Target::element(part::TRIGGER))?;
        session.capture_of(&Target::element(part::SURFACE))
    },
);
suite::pictured(case, theme, capture)
```

Capture only through the `Worker` (`desktop_control`, `Worker::capture`,
`Worker::session`), so 2x pictures come out at 2x. Do not use
`Worker::shared` or `suite::checked_in`: they find a case's part of a shared
frame through the reference's record of it, which a desktop case does not
have. Each desktop case is a capture of its own.

**Check one desktop page on Linux.** Follow [Check a platform](#check-a-platform)
to set the environment variables, then replace `keycap` with the page's slug.

```sh
component=keycap
cargo test -p fluent-gallery --lib
cargo test -p fluent-gallery --test approved -- "/$component/"
```

Review the new images under `target/fluent-snapshot/approved/linux/`.
The filter matches every case with the component slug as a path segment
in all four sets. If the changes look correct, approve the images, rerun
the check, and inspect the changed files in the companion repository.

```sh
FLUENT_APPROVE=1 cargo test -p fluent-gallery --test approved -- "/$component/"
cargo test -p fluent-gallery --test approved -- "/$component/"
git -C "$FLUENT_APPROVED_IMAGES_DIR" status --short
```

A machine other than the one in the platform's `environment.txt` refuses
a filtered approval. Review the [platform differences](#another-machine)
before changing the baseline.

`every_platform_has_an_approved_image_of_every_case` counts desktop pages as
it counts component pages, so it fails until all three platforms have the
page's pictures, and `every_page_has_a_module_to_capture_it` fails for a
desktop page with no module in `tests/desktop/registry.rs`, and for a module
there with no page.

## Platform coverage

The tests render off screen, so check window decorations, fractional display
scales, display colour profiles and animation between captured frames in a
running application. Use the [window capture tools](../tools/window-capture/README.md)
to compare a real window with a reference.

| Platform | Renderer | Text |
| --- | --- | --- |
| Linux | wgpu on Vulkan | cosmic-text and swash |
| macOS | Metal on the main thread | Core Text |
| Windows | Direct3D 11 on a hidden window | DirectWrite |

### Windows

#### One process cannot hold the whole set

A full run can exhaust memory in one process. Use the batch script for
full runs and Cargo for filtered checks.

`fluent-snapshot` renders into an image using a hidden GPUI window. The
renderer needs a desktop session to create the swap chain. When launched
from a service or SSH session, the test can report ignored captures.
Run [in-parts.ps1](../tools/approved-images/in-parts.ps1) on the desktop.
For a remote run, see [on-desktop.ps1](../tools/approved-images/on-desktop.ps1).

For a separate build host, compile the approved test there with
`cargo test --locked -p fluent-gallery --test approved --no-run`.
Bundle the executable, its runtime dependencies, reference data and
both PowerShell scripts. Preserve the workspace directory layout.
Pass `-Prebuilt` with the executable path to either script on the signed-in
desktop. Set `FLUENT_REFERENCE_DIR` and `FLUENT_APPROVED_IMAGES_DIR` to
absolute paths in the bundle. The scripts return the result in the
foreground. For a prebuilt reference test, also set
`FLUENT_KNOWN_DIFFERENCES_DIR` to the bundled `apps/gallery/tests/known-differences`.

## Another machine

Compare the current environment with the platform's `environment.txt`
before approving changes. A driver can round a colour differently, an OS
update can change Core Text rasterization, and Windows text gamma and
contrast settings can change DirectWrite output.

Keep one consistent environment per platform. If you need to move a
baseline to a new machine or update a driver, check the full suite there
first. Review the differences, approve the entire platform together, and
include the new `environment.txt` with any changed atlases and indexes.
