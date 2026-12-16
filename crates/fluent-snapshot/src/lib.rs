//! The headless screenshot harness for Fluent 2 on GPUI.
//!
//! The project's gates are screenshot comparisons against Fluent UI React v9,
//! so this crate is the instrument everything else is judged with. A capture
//! is one Rust call: no window, no display server, no sleeping, and the same
//! bytes every time.
//!
//! ```no_run
//! use fluent_components::Button;
//! use fluent_snapshot::{Harness, Interaction, Spec, compare, reference};
//! use fluent_theme::FluentAppearance;
//!
//! # fn main() -> anyhow::Result<()> {
//! let mut harness = Harness::new()?;
//! let spec = Spec::new().theme(FluentAppearance::Light).scale(1.);
//! let hover = harness.capture(spec.interaction(Interaction::Hover), |_, _| {
//!     Button::new("specimen").label("Button")
//! })?;
//! assert_eq!(hover.size(), (96., 32.));
//! let case = "button/secondary/medium/hover";
//! let expected = reference::load(FluentAppearance::Light, 1, case).expect("captures exist");
//! let diff = compare(&hover.image, &expected.image);
//! println!("{case}: {diff}");
//! hover.save(fluent_snapshot::output_dir().join("hover.png"))?;
//! # Ok(())
//! # }
//! ```
//!
//! # How it works
//!
//! [`Harness`] is a GPUI [`HeadlessAppContext`](gpui_kit::HeadlessAppContext):
//! GPUI's deterministic `TestPlatform`, with the platform's real text system
//! and GPUI's offscreen renderer plugged in. The harness explicitly selects
//! bundled Inter to match the reference images. It checks the face used for
//! shaping before running any comparisons.
//!
//! Each capture draws the specimen alone on the theme's canvas colour under a
//! Base `Root`, reads the specimen's layout box from the frame that drew it,
//! dispatches the input its [`Interaction`] calls for at the centre of that
//! box, and crops the rendered frame to the box plus the requested padding.
//! A harness has one offscreen window: every capture gives it a new root,
//! size and scale and takes them away again, so no capture can tell what the
//! one before it did, and none pays for a renderer of its own.
//!
//! To capture a *change* — the frame before a click and the frame after it,
//! from the same views — or a state that takes more input than one
//! [`Interaction`], open a [`Session`] with [`Harness::session`]. Inside it
//! the pointer and keyboard can be aimed at a part of the specimen
//! ([`Session::hover`], [`Session::press`], [`Session::key`], each taking a
//! [`Target`]), the clock moved ([`Session::advance`]), and the window
//! captured as often as needed — cropped to the specimen
//! ([`Session::capture`]) or to something it opened ([`Session::capture_of`]).
//!
//! The app asks for reduced motion unless a [`Spec`] says otherwise, as the
//! reference page does, so a state is captured settled. See
//! [`Spec::reduce_motion`] for the cases the reference froze mid-animation.
//!
//! # Reading a capture
//!
//! A [`Capture`] is pixels plus the boxes of the elements the frame observed
//! ([`Capture::element`]), so a comparison can find a control's parts without
//! guessing where they are. The functions that read geometry back out of the
//! pixels — a stroke's width ([`edge_run`]), a corner's radius
//! ([`fit_corner_radius`]), a text's colour and where its ink is
//! ([`ink_peak`], [`ink_box`]) — work the same on a capture and on a
//! reference PNG.
//!
//! # Platforms
//!
//! The offscreen renderer is `gpui_wgpu::WgpuHeadlessRenderer` on Linux and
//! `MetalHeadlessRenderer` on macOS, both GPUI's own. GPUI 0.3.16 offers none
//! on Windows; there it is this crate's, which draws with GPUI's Direct3D 11
//! renderer into an image instead of a window (see `direct3d.rs`). It needs
//! a signed-in session, though no window is shown: [`cannot_capture`] says
//! when there is none. The targets written before it existed still skip
//! their captures on Windows ([`runner::Test::new`]); a target that has been
//! run there asks for it with [`runner::Test::offscreen`].
//!
//! On macOS a harness can only be started on the process's main thread, and
//! the standard test harness runs every `#[test]` on a thread it spawns. A
//! test target that captures therefore sets `harness = false` and runs its
//! tests through [`runner`].
//!
//! # Approved images
//!
//! [`approved`] keeps a platform's approved images: the pictures its captures
//! are compared with, to the pixel, so that a change in how something is
//! drawn on that platform fails a test there. [`environment`] says which
//! platform this is and what on this machine decides how a capture comes out.

/// The approved-image atlases, from `fluent-atlas`: reading, packing,
/// hashing and encoding them needs no GPUI.
pub use fluent_atlas::approved;
/// The metadata a capture dump carries, and the Hash-Delta manifest: shared
/// with `fluent-approved-tool` so both sides read the same JSON.
pub use fluent_atlas::bundle;
mod atlases;
mod compare;
#[cfg(target_os = "windows")]
mod direct3d;
pub mod environment;
mod harness;
mod measure;
pub mod reference;
pub mod runner;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context as _, Result, anyhow};
use gpui_kit::{Hsla, Rgba as GpuiRgba};
use image::{Rgba, RgbaImage};

pub use compare::{
    Diff, Probe, ProbeResult, compare, compare_band, compare_probes, compare_with_tolerance,
    ink_bounds, write_side_by_side,
};
pub use harness::{
    Capture, FONT_SAMPLE, FontReport, Harness, Interaction, Observed, Rect, Session, Spec, Target,
    point_in,
};
pub use measure::{
    CastShadow, Corner, CornerModel, Layer, PixelRect, RadiusFit, Side, View, edge_run,
    fit_corner_radius, fit_corner_radius_over, ink_box, ink_peak,
};

/// Whether this process can capture at all, and if not, why.
///
/// It can on Linux and macOS, where a machine without a GPU device fails at
/// the first capture with its own reason. On Windows it cannot in session 0,
/// where services and SSH sessions run: see `direct3d.rs`.
pub fn cannot_capture() -> Option<&'static str> {
    #[cfg(target_os = "windows")]
    {
        (!direct3d::can_draw()).then_some(direct3d::SESSION_0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Makes what this thread draws next independent of what it drew before.
///
/// The renderer's atlas is emptied, because where a glyph or a picture lies
/// in it shows in what is drawn: see `atlases.rs`.
pub(crate) fn forget_drawn() {
    atlases::empty();
}

/// A new offscreen renderer for this platform: GPUI's own on Linux and
/// macOS, and GPUI's Direct3D 11 renderer drawing into an image on Windows.
/// Its atlas is remembered, for [`forget_drawn`].
pub(crate) fn offscreen_renderer() -> Result<Option<Box<dyn gpui_kit::PlatformHeadlessRenderer>>> {
    #[cfg(target_os = "windows")]
    {
        direct3d::OffscreenRenderer::new()
            .map(|renderer| Some(Box::new(renderer) as Box<dyn gpui_kit::PlatformHeadlessRenderer>))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let renderer = gpui_kit::platform::current_headless_renderer()?;
        if let Some(renderer) = &renderer {
            atlases::remember(&renderer.sprite_atlas());
        }
        Ok(renderer)
    }
}

/// Whether an offscreen renderer starts on this machine, found out once a
/// process: nothing, or why there is none.
///
/// The first call makes a renderer with [`offscreen_renderer`] and drops it,
/// on the thread that called, which on macOS is the main thread as for
/// everything else there. A renderer is not small: on Windows it is a
/// Direct3D device, sixteen shaders and a swap chain, and several test
/// targets start a harness for every test. So every later call, on any
/// thread, is given what the first one found, failure included, and makes
/// nothing.
pub(crate) fn renderer_starts() -> Result<()> {
    static FOUND: OnceLock<Probed> = OnceLock::new();
    probed(&FOUND, offscreen_renderer)
}

/// What looking for a renderer found: one, or the reasons there is none,
/// the outermost first.
type Probed = Result<(), Vec<String>>;

/// Gives what `found` holds, after filling it from `probe` if nothing has:
/// calls at the same moment wait for the one that is probing.
fn probed<R>(found: &OnceLock<Probed>, probe: impl FnOnce() -> Result<Option<R>>) -> Result<()> {
    let found = found.get_or_init(|| {
        probe()
            .context("the offscreen renderer could not start")
            .and_then(|renderer| {
                renderer.context("there is no offscreen renderer on this platform")
            })
            // What was made is dropped here, on the thread that made it.
            .map(drop)
            // An error cannot be given out twice, so its reasons are kept.
            .map_err(|error| error.chain().map(ToString::to_string).collect())
    });
    let Err(reasons) = found else {
        return Ok(());
    };
    // The same error as the first caller's, reason by reason.
    let mut reasons = reasons.iter().rev();
    let mut error = anyhow!(reasons.next().cloned().unwrap_or_default());
    for reason in reasons {
        error = error.context(reason.clone());
    }
    Err(error)
}

/// The pixel a GPUI colour paints when nothing shows through it.
///
/// Each channel is rounded to the nearest of 256 steps, which is what the
/// renderer's 8-bit target stores for an opaque fill.
pub fn rgba8(color: Hsla) -> Rgba<u8> {
    let color = GpuiRgba::from(color);
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    Rgba([
        channel(color.r),
        channel(color.g),
        channel(color.b),
        channel(color.a),
    ])
}

/// The pixel `color` paints over an opaque `backdrop`: source-over blending
/// in the sRGB values themselves, which is how GPUI and a browser both
/// composite.
pub fn rgba8_over(color: Hsla, backdrop: Rgba<u8>) -> Rgba<u8> {
    let color = GpuiRgba::from(color);
    let blend = |source: f32, under: u8| {
        let under = under as f32 / 255.;
        ((source * color.a + under * (1. - color.a)).clamp(0., 1.) * 255.).round() as u8
    };
    Rgba([
        blend(color.r, backdrop[0]),
        blend(color.g, backdrop[1]),
        blend(color.b, backdrop[2]),
        255,
    ])
}

/// Where captures and diffs are written for a human to look at:
/// `FLUENT_SNAPSHOT_DIR` when that is set, otherwise `fluent-snapshot/` inside
/// the cargo target directory.
///
/// The target directory is `CARGO_TARGET_DIR` when that is set, otherwise the
/// directory above the running test binary that cargo marked as its target
/// directory, otherwise `target/` in the workspace. Checkouts that share one
/// target directory, as worktrees do to share a build of GPUI, each set
/// `FLUENT_SNAPSHOT_DIR` so that one's run does not empty another's reports.
pub fn output_dir() -> PathBuf {
    match std::env::var_os("FLUENT_SNAPSHOT_DIR") {
        Some(directory) => PathBuf::from(directory),
        None => target_dir().join("fluent-snapshot"),
    }
}

fn target_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
        return PathBuf::from(dir);
    }
    // Cargo writes `CACHEDIR.TAG` at the root of a target directory.
    let marked = std::env::current_exe().ok().and_then(|exe| {
        exe.ancestors()
            .find(|dir| dir.join("CACHEDIR.TAG").is_file())
            .map(Path::to_path_buf)
    });
    marked.unwrap_or_else(|| workspace_root().join("target"))
}

/// The workspace this crate was built in.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Writes `image` as a PNG, creating the directory if it is missing.
pub(crate) fn write_png(image: &RgbaImage, path: &Path) -> Result<()> {
    fluent_atlas::write_png(image, path)
}

/// The part of `image` covering a `size` box at `origin` (both in logical
/// pixels) and `padding` around it, clamped to the image.
pub(crate) fn specimen_region(
    image: &RgbaImage,
    origin: (f32, f32),
    size: (f32, f32),
    scale: f32,
    padding: f32,
) -> RgbaImage {
    let start = |origin: f32| ((origin - padding) * scale).round().max(0.) as u32;
    let end = |origin: f32, length: f32, limit: u32| {
        (((origin + length + padding) * scale).ceil().max(0.) as u32).min(limit)
    };
    let (left, top) = (start(origin.0), start(origin.1));
    let right = end(origin.0, size.0, image.width());
    let bottom = end(origin.1, size.1, image.height());
    image::imageops::crop_imm(
        image,
        left.min(right),
        top.min(bottom),
        right.saturating_sub(left),
        bottom.saturating_sub(top),
    )
    .to_image()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use anyhow::bail;

    use super::*;

    #[test]
    fn a_renderer_that_starts_is_looked_for_once_whatever_thread_asks() {
        let found = OnceLock::new();
        let probes = AtomicUsize::new(0);
        let probe = || {
            probes.fetch_add(1, Ordering::SeqCst);
            Ok(Some("a renderer"))
        };
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| probed(&found, probe).expect("it starts"));
            }
        });
        probed(&found, probe).expect("it starts");
        assert_eq!(probes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn why_no_renderer_starts_is_remembered_and_told_again_in_the_same_words() {
        let found = OnceLock::new();
        let first = probed(&found, || -> Result<Option<()>> {
            Err(anyhow!("no adapter")).context("starting Direct3D")
        })
        .expect_err("it does not start");
        // The second caller's probe would succeed, and is not run.
        let second = std::thread::scope(|scope| {
            scope
                .spawn(|| probed(&found, || -> Result<Option<()>> { bail!("probed again") }))
                .join()
                .expect("a thread")
        })
        .expect_err("it did not start");
        for error in [&first, &second] {
            assert_eq!(error.to_string(), "the offscreen renderer could not start");
            assert_eq!(
                format!("{error:#}"),
                "the offscreen renderer could not start: starting Direct3D: no adapter"
            );
        }
        assert_eq!(format!("{first:?}"), format!("{second:?}"));

        // A platform with no renderer to offer is a reason too.
        let none = OnceLock::new();
        let error = probed(&none, || Ok(None::<()>)).expect_err("there is none");
        assert_eq!(
            format!("{error:#}"),
            "there is no offscreen renderer on this platform"
        );
        let again = probed(&none, || Ok(Some(()))).expect_err("there was none");
        assert_eq!(format!("{again:#}"), format!("{error:#}"));
    }
}
