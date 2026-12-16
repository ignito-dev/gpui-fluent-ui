//! The off-screen renderer on Windows.
//!
//! GPUI's platform crate offers an off-screen renderer on Linux and macOS and
//! none on Windows (`gpui_platform::current_headless_renderer` returns `None`
//! there). The Direct3D 11 renderer every GPUI window on Windows draws with
//! can nevertheless render a scene into an image without presenting it
//! (`D3D11Renderer::render_to_image`), and its crate is public. This module
//! is the piece in between: a renderer of that type on a window that is never
//! shown, given to the headless app as its `PlatformHeadlessRenderer`.
//!
//! What a capture made this way is, and is not:
//!
//! - It is drawn by the same renderer, with the same shaders, glyph atlas and
//!   DirectWrite text system, on the same Direct3D device GPUI would pick for
//!   a window, with the text gamma and contrast DirectWrite reports for the
//!   system, read here the way GPUI's Windows platform reads them.
//! - It is not presented: nothing goes through a swap chain's flip, the
//!   Desktop Window Manager or a display, and no window is shown.
//!
//! It does need a signed-in session. The renderer draws into the back buffer
//! of a swap chain, even when it never presents it, and Windows gives a
//! process in session 0 (a service, or a command run over SSH) no swap chain
//! of any kind: `CreateSwapChainForHwnd` and `CreateSwapChainForComposition`
//! both fail there with `DXGI_ERROR_NOT_CURRENTLY_AVAILABLE`. [`can_draw`]
//! is how the test runner knows, and skips the tests that capture instead of
//! failing each one.
//!
//! # A picture must not depend on the pictures before it
//!
//! The renderer keeps every glyph and icon it has drawn in an atlas, packed
//! with no space between them in the order they were first drawn, and its
//! shader reads them back with linear filtering. Where a glyph landed in the
//! atlas decides the texture coordinates its pixels are sampled at, and the
//! same glyph at another place comes out a level or two different in some of
//! its pixels, the more of them the larger the glyph. A thread draws every
//! capture in one window, on one renderer, so a picture came out differently
//! according to which cases the thread had drawn before it, and that changes
//! from run to run when several threads share the cases.
//!
//! Measured on Windows 11 build 26100 on Microsoft Basic Render Driver,
//! before this was dealt with: the 232 pictures of the Text component had 14
//! to 20 failures a run against pictures approved by the same binary minutes
//! before, each 1 to 354 pixels differing by 1 or 2 levels of 255. On several
//! threads it was a different set each run. On one thread, where the order is
//! fixed, two runs failed the same 14 with the same pixel counts: it was the
//! order and never chance.
//!
//! So the atlas is emptied before each session ([`crate::atlases::empty`]), when the
//! window has drawn two frames with nothing in it and no scene refers to a
//! tile. Every picture then starts from an empty atlas, its glyphs are packed
//! in the order the picture itself draws them, and it is the same picture
//! whatever came before. With that, six runs of all 10,488 pictures, four on
//! eight threads and two on one, matched a set approved once, to the pixel.
//!
//! Why the place shows was not taken further than this. Direct3D filters with
//! texture coordinates held to 1/256 of a texel, so a coordinate that should
//! fall on a texel's centre and is a rounding off it gives the texel beside
//! it 1/256 of the weight; that fits the sizes seen, and is a reading of the
//! specification, not a measurement. GPUI's Metal renderer on macOS showed
//! the same dependence later and is treated the same way (see "macOS" in
//! `docs/approved-images.md`), and so did its wgpu renderer on Linux, with
//! a picture drawn larger or smaller than its own size (see "Linux" there).
//!
//! A window on a user's machine fills its atlas as the application goes, so
//! a glyph there can be a level off the approved picture in the same way.
//!
//! `gpui_d3d11` is a crate GPUI Kit depends on, not one it re-exports, so the
//! dependency is pinned in `Cargo.toml` to the version GPUI Kit resolves.

use std::sync::Arc;

use anyhow::{Context as _, Result, ensure};
use gpui_d3d11::{D3D11Renderer, D3D11Session, FontRenderingParams};
use gpui_kit::{
    DevicePixels, PlatformAtlas, PlatformHeadlessRenderer, Scene, Size, WindowBackgroundAppearance,
};
use image::RgbaImage;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_PIXEL_GEOMETRY_BGR, DWriteCreateFactory, IDWriteFactory,
    IDWriteRenderingParams1,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{Interface as _, w};

/// Why nothing can be captured in session 0.
pub(crate) const SESSION_0: &str = "Direct3D gives a process in session 0 (a service, or a \
     command run over SSH) no swap chain to draw into, shown or not: run this from a signed-in \
     desktop";

/// Whether this process is in a session Direct3D will draw in: any but
/// session 0, where services and SSH sessions run.
pub(crate) fn can_draw() -> bool {
    let mut session = 0u32;
    // A session that cannot be read is taken to be an ordinary one, and a
    // capture there fails with its own reason.
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) }.is_err() || session != 0
}

/// A window that is never shown: what the renderer's swap chain belongs to.
struct HiddenWindow(HWND);

impl HiddenWindow {
    fn new() -> Result<Self> {
        // A system class, so there is no class to register and no window
        // procedure to write. The window is never made visible.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
        }
        .context("creating the window the off-screen renderer draws for")?;
        Ok(Self(window))
    }
}

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // The window belongs to this thread, which is the only one that may
        // destroy it; a renderer is dropped on the thread that made it.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// GPUI's Direct3D 11 renderer, drawing scenes into images.
pub(crate) struct OffscreenRenderer {
    // Dropped in this order: the renderer before the window its swap chain
    // was made for.
    renderer: D3D11Renderer,
    _window: HiddenWindow,
    _session: D3D11Session,
}

impl OffscreenRenderer {
    pub(crate) fn new() -> Result<Self> {
        // Without DirectComposition: nothing is presented, so there is
        // nothing to compose.
        let session = D3D11Session::new(true).context("starting Direct3D")?;
        let window = HiddenWindow::new()?;
        let renderer = session
            .create_renderer(window.0, font_rendering_params()?)
            .context(if can_draw() {
                "creating the Direct3D renderer"
            } else {
                SESSION_0
            })?;
        let atlas = renderer.sprite_atlas();
        crate::atlases::remember(&atlas);
        Ok(Self {
            renderer,
            _window: window,
            _session: session,
        })
    }

    /// The adapter the renderer draws on, as Direct3D names it.
    pub(crate) fn adapter(&self) -> Option<String> {
        self.renderer.gpu_specs().ok().map(|specs| {
            if specs.is_software_emulated {
                format!("{} (software)", specs.device_name)
            } else {
                format!("{}, driver {}", specs.device_name, specs.driver_info)
            }
        })
    }
}

impl PlatformHeadlessRenderer for OffscreenRenderer {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> Result<RgbaImage> {
        self.renderer.resize(size);
        let image = self
            .renderer
            .render_to_image(scene, WindowBackgroundAppearance::Opaque)?;
        // A resize that failed is only logged by the renderer, and would
        // leave an image of the size before it.
        ensure!(
            image.width() as i32 == size.width.0.max(1)
                && image.height() as i32 == size.height.0.max(1),
            "the Direct3D render target is {}x{}, not the {}x{} asked for",
            image.width(),
            image.height(),
            size.width.0,
            size.height.0
        );
        Ok(image)
    }

    fn render_scene(&mut self, scene: &Scene, size: Size<DevicePixels>) -> Result<()> {
        self.render_scene_to_image(scene, size).map(|_| ())
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        self.renderer.sprite_atlas()
    }
}

/// The text gamma and contrast DirectWrite reports for the system: what
/// GPUI's Windows platform gives the renderer of every window it opens
/// (`system_font_rendering_params` in `gpui_platform_windows`' `direct_write.rs`,
/// which is private, so the same four calls are made here).
fn font_rendering_params() -> Result<FontRenderingParams> {
    let (gamma, grayscale_contrast, subpixel_contrast, is_bgr) = system_text_rendering()?;
    Ok(FontRenderingParams {
        gamma_ratios: gpui_kit::get_gamma_correction_ratios(gamma),
        grayscale_enhanced_contrast: grayscale_contrast,
        subpixel_enhanced_contrast: subpixel_contrast,
        is_bgr,
    })
}

/// DirectWrite's default rendering parameters: gamma, greyscale enhanced
/// contrast, subpixel enhanced contrast, and whether subpixels run blue to
/// red.
fn system_text_rendering() -> Result<(f32, f32, f32, bool)> {
    unsafe {
        let factory: IDWriteFactory =
            DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).context("starting DirectWrite")?;
        let params: IDWriteRenderingParams1 = factory
            .CreateRenderingParams()
            .context("reading DirectWrite's rendering parameters")?
            .cast()
            .context("reading DirectWrite's rendering parameters")?;
        Ok((
            params.GetGamma(),
            params.GetGrayscaleEnhancedContrast(),
            params.GetEnhancedContrast(),
            params.GetPixelGeometry() == DWRITE_PIXEL_GEOMETRY_BGR,
        ))
    }
}

/// What decides how a capture comes out on this machine, beyond the code:
/// the Direct3D adapter, and the system's text gamma and contrast.
pub(crate) fn describe() -> Vec<(&'static str, String)> {
    let mut facts = Vec::new();
    let adapter = OffscreenRenderer::new()
        .ok()
        .and_then(|renderer| renderer.adapter());
    facts.push((
        "renderer",
        format!(
            "Direct3D 11: {}",
            adapter.unwrap_or_else(|| "adapter unknown".to_string())
        ),
    ));
    if let Ok((gamma, grayscale_contrast, _, _)) = system_text_rendering() {
        facts.push((
            "text",
            format!("DirectWrite, gamma {gamma}, greyscale enhanced contrast {grayscale_contrast}"),
        ));
    }
    facts
}
