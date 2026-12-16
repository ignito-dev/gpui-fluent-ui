//! The headless app, the stage a specimen is drawn on, and the capture itself.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result, bail, ensure};
use fluent_assets::Assets;
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::{ReduceMotionPreference, Root, set_reduce_motion_preference};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyView, AnyWindowHandle, App, AppContext as _, Bounds, Context, ElementId, Empty,
    FontWeight, HeadlessAppContext, Hsla, InputEvent as _, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, Render, SharedString, Styled as _, TextRun, Window,
    WindowTextSystem, div, font, point, px, size,
};
use image::{Rgba, RgbaImage};

/// The least canvas the stage keeps between the window's corner and the
/// specimen, in logical pixels.
///
/// The test window reports its pointer at the origin, so a specimen that
/// touched the corner would start out hovered. The margin also leaves room for
/// anything a control paints outside its own box, such as a focus outline.
const MIN_MARGIN: f32 = 32.;

/// The string the font check shapes. It is the reference page's own
/// fingerprint sample, so the widths can be compared with Chromium's, which
/// `reference/manifest.json` records under `fontDiagnostics.fontFingerprint`.
pub const FONT_SAMPLE: &str = "Button Checkbox Value 0123456789";

/// A family name no font has, to shape the sample in the fallback face.
const ABSENT_FAMILY: &str = "fluent-snapshot-absent-family";

/// What to do to the specimen before it is captured.
///
/// Every state is produced by input the window dispatches itself, aimed at the
/// centre of the specimen's measured bounds, so a state is whatever the
/// component really does with that input rather than a forced style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Interaction {
    /// No input. The pointer rests at the window's origin, outside the
    /// specimen.
    #[default]
    Rest,
    /// The pointer moves to the specimen's centre.
    Hover,
    /// The pointer moves to the specimen's centre and the left button goes
    /// down and stays down.
    Pressed,
    /// Tab is pressed once, which focuses the first tab stop in the window —
    /// the specimen's, since nothing else is on the stage — and leaves the
    /// window in keyboard modality, which is what GPUI's `focus_visible`
    /// styles require.
    FocusVisible,
}

/// One capture: which theme and scale to draw at, how much canvas to keep
/// around the specimen, and which state to put it in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    /// The Fluent appearance the specimen is drawn in.
    pub theme: FluentAppearance,
    /// Device pixels per logical pixel. The project captures at 1.0 and 2.0.
    pub scale: f32,
    /// Logical pixels of canvas kept on every side of the specimen in the
    /// cropped image, for a state that paints outside the control's own box.
    pub padding: f32,
    /// The state the specimen is captured in.
    pub interaction: Interaction,
    /// The logical size of the window the specimen is laid out in. The
    /// specimen keeps its intrinsic size; this only has to be large enough to
    /// hold it.
    pub viewport: (f32, f32),
    /// Whether the specimen is the whole window rather than a control on a
    /// stage: see [`Spec::fill_window`].
    pub fill_window: bool,
    /// How far the app's clock is moved on after the interaction and before
    /// the screenshot: see [`Spec::advance`].
    pub advance: Duration,
    /// Whether the app asks for reduced motion: see [`Spec::reduce_motion`].
    pub reduce_motion: bool,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            theme: FluentAppearance::Light,
            scale: 1.,
            padding: 0.,
            interaction: Interaction::Rest,
            viewport: (640., 360.),
            fill_window: false,
            advance: Duration::ZERO,
            reduce_motion: true,
        }
    }
}

impl Spec {
    /// The light theme at 1x, at rest, cropped to the specimen's own box.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn theme(mut self, theme: FluentAppearance) -> Self {
        self.theme = theme;
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    pub fn viewport(mut self, width: f32, height: f32) -> Self {
        self.viewport = (width, height);
        self
    }

    /// Makes the specimen the whole window, for something laid out against
    /// the window itself: a modal dialog and its backdrop.
    ///
    /// The stage gives the specimen no margin, the specimen's box is the
    /// viewport whatever the element measures, and the capture is the whole
    /// frame. Padding does not apply. The pointer rests on the window's
    /// origin, so whatever is there starts out hovered.
    pub fn fill_window(mut self, fill: bool) -> Self {
        self.fill_window = fill;
        self
    }

    /// Moves the app's clock on by `duration` after the interaction, and
    /// draws again, before the screenshot.
    ///
    /// Nothing in a capture waits on real time, so anything a timer drives —
    /// a delayed tooltip, a transition's end — stays in its first phase
    /// unless the clock is moved.
    ///
    /// A text field's caret is not one of those things: Base paints it only
    /// in the active window, and a capture's window never is, so a focused
    /// field is always captured without it.
    pub fn advance(mut self, duration: Duration) -> Self {
        self.advance = duration;
        self
    }

    /// Whether the app asks for reduced motion while the specimen is drawn.
    /// On by default.
    ///
    /// The reference page is captured under `prefers-reduced-motion: reduce`,
    /// where every Fluent transition ends at once, so a state's picture is
    /// its settled one. With reduced motion on, a GPUI Kit transition, spring
    /// or presence does the same, and a capture needs no clock.
    ///
    /// Turn it off for the cases the reference froze mid-animation instead —
    /// a spinner, an indeterminate progress bar — and move the clock to the
    /// recorded time with [`Spec::advance`] or [`Session::advance`]:
    /// [`Manifest::frozen_at`](crate::reference::Manifest::frozen_at) is that
    /// time. The clock is the app's own, so the frame is exact.
    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    /// How far from the window's corner the stage puts the specimen.
    fn margin(&self) -> f32 {
        if self.fill_window {
            0.
        } else {
            MIN_MARGIN.max(self.padding.ceil())
        }
    }
}

/// A captured specimen.
#[derive(Clone, Debug)]
pub struct Capture {
    /// The rendered window, cropped to the specimen's bounds grown outward to
    /// whole logical pixels, plus the requested padding. Straight RGBA, with
    /// the canvas opaque.
    pub image: RgbaImage,
    /// The specimen's measured width, in logical pixels.
    pub width: f32,
    /// The specimen's measured height, in logical pixels.
    pub height: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Where the specimen's top-left corner is inside [`Capture::image`], in
    /// logical pixels. This is the padding, plus any fraction the crop grew
    /// by to reach a whole pixel.
    pub origin: (f32, f32),
    /// The theme's canvas colour the specimen was drawn on.
    pub canvas: Rgba<u8>,
    /// Every observed element in the captured frame — anything a component
    /// registered with `test_support()` under an element id — with the box it
    /// was laid out at. See [`Capture::element`].
    pub elements: Vec<Observed>,
}

/// An element the captured frame observed: its identity and where it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    /// The element ids from the window's root down to this element.
    pub path: Vec<ElementId>,
    /// The element's layout box, relative to the specimen's top-left corner.
    pub rect: Rect,
}

/// A box in logical pixels, relative to a specimen's top-left corner: the
/// coordinates [`Capture::pixel`] takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// The smallest box holding both.
    pub fn union(&self, other: &Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }
}

impl Capture {
    /// The specimen's measured size, in logical pixels.
    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    /// The specimen's own box: the origin, and its measured size.
    pub fn rect(&self) -> Rect {
        Rect::new(0., 0., self.width, self.height)
    }

    /// The box of the one observed element whose own id is `id`, relative to
    /// the specimen's top-left corner.
    ///
    /// `None` when the frame observed no such element, or more than one: use
    /// [`Capture::element_within`] to say which.
    pub fn element(&self, id: impl Into<ElementId>) -> Option<Rect> {
        let id = id.into();
        let mut found = self
            .elements
            .iter()
            .filter(|observed| observed.path.last() == Some(&id));
        let first = found.next()?;
        found.next().is_none().then_some(first.rect)
    }

    /// Like [`Capture::element`], among the descendants of the element whose
    /// id is `scope`.
    pub fn element_within(
        &self,
        scope: impl Into<ElementId>,
        id: impl Into<ElementId>,
    ) -> Option<Rect> {
        let (scope, id) = (scope.into(), id.into());
        let mut found = self.elements.iter().filter(|observed| {
            let (last, ancestors) = match observed.path.split_last() {
                Some(split) => split,
                None => return false,
            };
            *last == id && ancestors.contains(&scope)
        });
        let first = found.next()?;
        found.next().is_none().then_some(first.rect)
    }

    /// The image as a [`View`](crate::View): device pixels addressed from the
    /// specimen's top-left corner, for the functions that measure strokes,
    /// corners and ink.
    pub fn view(&self) -> crate::View<'_> {
        let device = |logical: f32| (logical * self.scale).round() as i64;
        crate::View::new(&self.image, device(self.origin.0), device(self.origin.1))
    }

    /// The pixel at a point given in logical pixels from the specimen's
    /// top-left corner, or `None` outside the cropped image.
    ///
    /// The point names a position, not a pixel index: `(0.5, 0.5)` is the
    /// centre of the specimen's first pixel at 1x, and of its first 2x2 block
    /// at 2x. Negative coordinates reach into the padding.
    pub fn pixel(&self, x: f32, y: f32) -> Option<Rgba<u8>> {
        let column = ((self.origin.0 + x) * self.scale).floor();
        let row = ((self.origin.1 + y) * self.scale).floor();
        if column < 0. || row < 0. {
            return None;
        }
        self.image
            .get_pixel_checked(column as u32, row as u32)
            .copied()
    }

    /// The part of the image covering the specimen and `padding` logical
    /// pixels around it, starting at the device pixel nearest the specimen's
    /// corner.
    ///
    /// This is the image to compare with
    /// [`Reference::specimen`](crate::reference::Reference::specimen): both
    /// put the control's corner at the same place, however each was cropped.
    pub fn specimen(&self, padding: f32) -> RgbaImage {
        crate::specimen_region(
            &self.image,
            self.origin,
            (self.width, self.height),
            self.scale,
            padding,
        )
    }

    /// Writes the image as a PNG, creating the directory if it is missing.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        crate::write_png(&self.image, path.as_ref())
    }
}

/// What the font check found when the harness started.
#[derive(Clone, Debug, PartialEq)]
pub struct FontReport {
    /// The family the active theme draws in.
    pub family: String,
    /// Every weight the bundled family ships, with the width [`FONT_SAMPLE`]
    /// shapes to at 14px in that weight.
    pub sample_widths: Vec<(u16, f32)>,
    /// The width the same sample shapes to at 14px in the text system's
    /// fallback face, which is what a missing font would silently become.
    pub fallback_width: f32,
}

/// Builds the specimen for one frame.
type RenderSpecimen = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// The view under the capture window: the canvas, and the specimen on it.
struct Stage {
    render: RenderSpecimen,
    margin: Pixels,
    /// Whether the specimen is the whole window.
    fill: bool,
    measured: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let canvas = cx.fluent().colors.neutral_background_1;
        let measured = self.measured.clone();
        if self.fill {
            // The specimen lays itself out against the window, so its box is
            // the viewport, whatever its own element measures.
            let viewport = window.viewport_size();
            measured.set(Some(Bounds::new(Point::default(), viewport)));
            return div()
                .size_full()
                .bg(canvas)
                .child((self.render)(window, cx));
        }
        // A flex row that does not stretch: the specimen keeps the width and
        // height it lays itself out at, which is the thing being measured.
        div()
            .size_full()
            .flex()
            .items_start()
            .justify_start()
            .p(self.margin)
            .bg(canvas)
            .child((self.render)(window, cx))
            // The stage has one child, so this is the specimen's own layout
            // box, read from the frame that draws it.
            .on_children_prepainted(move |children, _, _| measured.set(children.first().copied()))
    }
}

/// A headless GPUI application that draws one specimen at a time and returns
/// its pixels.
///
/// Nothing here opens a real window or needs a display server. The app runs on
/// GPUI's `TestPlatform`, with the platform's real text system and GPUI's
/// offscreen renderer, so a capture is a deterministic function call.
pub struct Harness {
    cx: HeadlessAppContext,
    font: FontReport,
    /// The one window every session draws in, opened by the first.
    ///
    /// Opening a headless window builds its renderer, which on a software
    /// device costs some 300 ms: four fifths of a capture. A session instead
    /// gives the window a new root, size and scale, and [`Harness::clear`]
    /// takes them away again afterwards.
    window: Option<AnyWindowHandle>,
}

/// What the capture window draws between sessions: nothing.
struct Idle;

impl Render for Idle {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Harness {
    /// Starts the headless app with the bundled assets and font and the Fluent
    /// layer initialized, and checks that the bundled font is the one that
    /// shapes text.
    ///
    /// Fails where the renderer finds no GPU device. A software device is
    /// enough: on Linux the captures render on llvmpipe, and on a Windows
    /// machine with no GPU on Direct3D's own software adapter. Whether there
    /// is one is found out by the first harness of the process, and every
    /// later one, on any thread, is given the same answer.
    pub fn new() -> Result<Self> {
        // Asked up front so a machine without a renderer fails here, with a
        // reason, rather than at the first capture.
        crate::renderer_starts()?;

        // A Windows platform created headless has no text system at all, so
        // there the windowed one is created for its text system and dropped:
        // it opens nothing until it is run.
        let headless = !cfg!(target_os = "windows");
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(headless).text_system(),
            Arc::new(Assets),
            crate::offscreen_renderer,
        );
        let font = cx.update(|cx| {
            fluent_components::init(cx);
            fluent_assets::load_fonts(cx)?;
            // Geometry and approved images use the same Inter faces as the web reference.
            FluentTheme::update(|theme| theme.set_font_family("Inter"), cx);
            check_font(cx)
        })?;
        Ok(Self {
            cx,
            font,
            window: None,
        })
    }

    /// Use the application's UI font stack and text rendering for documentation
    /// screenshots. Reference comparisons keep using [`Self::new`] and Inter.
    pub fn for_app() -> Result<Self> {
        let mut harness = Self::new()?;
        harness.cx.update(|cx| {
            FluentTheme::default().install(cx);
            cx.set_text_rendering_mode(gpui_kit::TextRenderingMode::Grayscale);
        });
        Ok(harness)
    }

    /// What the Inter font check measured when the harness started.
    pub fn font_report(&self) -> &FontReport {
        &self.font
    }

    /// The width `text` shapes to on one line in the active theme's family,
    /// in logical pixels.
    pub fn text_width(&mut self, text: &str, font_size: f32, weight: FontWeight) -> f32 {
        self.cx.update(|cx| {
            let family = cx.fluent().font_family.clone();
            shaped_width(cx, family, weight, text, font_size)
        })
    }

    /// Reads from the app with `theme` active, for resolving the tokens an
    /// assertion compares pixels against.
    pub fn with_theme<R>(
        &mut self,
        theme: FluentAppearance,
        read: impl FnOnce(&FluentTheme, &App) -> R,
    ) -> R {
        self.cx.update(|cx| {
            set_theme(theme, cx);
            read(cx.fluent(), cx)
        })
    }

    /// Draws the element `render` builds, alone on the theme's canvas, puts it
    /// in the state `spec` asks for, and returns its pixels and measured size.
    ///
    /// `render` runs on every frame, like a view's `render`. A specimen that
    /// needs an entity keeps it in the window with `Window::use_keyed_state`,
    /// or is built once with [`Harness::capture_view`].
    pub fn capture<E: IntoElement>(
        &mut self,
        spec: Spec,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Result<Capture> {
        self.capture_driven(spec, render, |_, _, _| {})
    }

    /// Like [`Harness::capture`], for a specimen that is a view built once.
    pub fn capture_view(
        &mut self,
        spec: Spec,
        build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static,
    ) -> Result<Capture> {
        self.capture(spec, built_once(build))
    }

    /// Like [`Harness::session`], for a specimen that is a view built once.
    pub fn session_view<R>(
        &mut self,
        spec: Spec,
        build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static,
        run: impl FnOnce(&mut Session<'_>) -> Result<R>,
    ) -> Result<R> {
        self.session(spec, built_once(build), run)
    }

    /// Like [`Harness::capture`], with extra input after the spec's own
    /// interaction and before the screenshot.
    ///
    /// `drive` gets the window and the specimen's measured bounds in window
    /// coordinates, and dispatches whatever the state needs — typing into a
    /// field, opening a menu. The harness draws the frames that follow.
    pub fn capture_driven<E: IntoElement>(
        &mut self,
        spec: Spec,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
        drive: impl FnOnce(&mut Window, &mut App, Bounds<Pixels>),
    ) -> Result<Capture> {
        self.session(spec, render, |session| {
            session.drive(drive)?;
            if !spec.advance.is_zero() {
                session.advance(spec.advance)?;
            }
            session.capture()
        })
    }

    /// Draws the element `render` builds, puts it in the state `spec` asks
    /// for, and keeps it there while `run` gives it more input and captures
    /// it as often as it likes.
    ///
    /// This is how a change is captured rather than a state: the frame before
    /// a click and the frame after it draw the same views, so what differs
    /// between the two images is what the click did and nothing else. It is
    /// also how a state that takes more than one [`Interaction`] is reached:
    /// a pointer over one part of the specimen, a menu opened and an item in
    /// it focused with the arrow keys. [`Harness::capture`] is a session with
    /// one capture in it.
    ///
    /// `spec.advance` is not applied; call [`Session::advance`] where the
    /// clock should move. Everything the session drew or did to the window is
    /// gone when `run` returns, whatever it returns.
    ///
    /// A session starts in `spec.theme`, as every capture does, and the next
    /// capture starts in its own. Anything else a session changes in the app
    /// stays changed: a session that switches the brand ramp should switch it
    /// back, or the captures after it are drawn in that ramp.
    pub fn session<E: IntoElement, R>(
        &mut self,
        spec: Spec,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
        run: impl FnOnce(&mut Session<'_>) -> Result<R>,
    ) -> Result<R> {
        ensure!(
            spec.scale > 0. && spec.scale.is_finite(),
            "the scale must be a positive number, not {}",
            spec.scale
        );
        ensure!(
            spec.padding >= 0. && spec.padding.is_finite(),
            "the padding must not be negative, not {}",
            spec.padding
        );

        self.cx.update(|cx| {
            set_theme(spec.theme, cx);
            let motion = if spec.reduce_motion {
                ReduceMotionPreference::Reduce
            } else {
                ReduceMotionPreference::Allow
            };
            set_reduce_motion_preference(motion, cx);
        });
        let window = self.window()?;
        // The window is new or was drawn empty when the last session ended,
        // so nothing it may draw again refers to anything drawn before.
        crate::forget_drawn();
        let measured = Rc::new(Cell::new(None));
        let viewport = size(px(spec.viewport.0), px(spec.viewport.1));
        self.cx.update_window(window, {
            let measured = measured.clone();
            let margin = px(spec.margin());
            let fill = spec.fill_window;
            move |_, window, cx| {
                window.resize(viewport);
                window.replace_root(cx, |window, cx| {
                    let stage = cx.new(|_| Stage {
                        render: Box::new(move |window, cx| render(window, cx).into_any_element()),
                        margin,
                        fill,
                        measured,
                    });
                    Root::new(stage, window, cx)
                });
            }
        })?;

        // Whatever happens next, nothing of the session may outlive it: the
        // next one starts from a window nothing has pointed at or focused.
        let mut session = Session {
            harness: self,
            window,
            spec,
            measured,
        };
        let outcome = session.prepare().and_then(|()| run(&mut session));
        self.clear();
        outcome
    }

    /// The capture window, opened if this is the first session or the last
    /// one's window could not be cleared.
    fn window(&mut self) -> Result<AnyWindowHandle> {
        if let Some(window) = self.window {
            return Ok(window);
        }
        let (width, height) = Spec::default().viewport;
        let window: AnyWindowHandle = self
            .cx
            .open_window(size(px(width), px(height)), |_, cx| cx.new(|_| Idle))?
            .into();
        self.window = Some(window);
        Ok(window)
    }

    /// Takes everything a session left out of the capture window, so that the
    /// next session cannot tell the window from a new one.
    ///
    /// The session's root goes first and two frames are drawn without it,
    /// which is what drops its views and every piece of element state: GPUI
    /// keeps an element's state only while a frame uses it. What is left is
    /// the window's own: where the pointer is, a button still held, a pointer
    /// capture, the focus, and whether the last input came from the keyboard,
    /// which a pointer move resets.
    ///
    /// A window this fails on is closed, and the next session opens another.
    fn clear(&mut self) {
        let Some(window) = self.window else {
            return;
        };
        let cleared = (|| -> Result<()> {
            self.cx.update_window(window, |_, window, cx| {
                window.replace_root(cx, |_, _| Idle);
            })?;
            self.settle(window)?;
            self.event(window, |window, cx| {
                let origin = Point::default();
                window.dispatch_event(
                    MouseUpEvent {
                        button: MouseButton::Left,
                        position: origin,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    }
                    .to_platform_input(),
                    cx,
                );
                window.dispatch_event(
                    MouseMoveEvent {
                        position: origin,
                        pressed_button: None,
                        modifiers: Modifiers::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
                window.release_pointer();
                window.blur(cx);
            })
        })();
        if cleared.is_err() {
            self.cx
                .update_window(window, |_, window, _| window.remove_window())
                .ok();
            self.cx.run_until_parked();
            self.window = None;
        }
    }

    /// Runs everything pending and draws until the window has a frame of the
    /// settled state.
    ///
    /// Two frames: an element that creates state on its first frame — a keyed
    /// focus handle, an entity — asks for the second, and input is hit-tested
    /// against the frame before it.
    fn settle(&mut self, window: AnyWindowHandle) -> Result<()> {
        for _ in 0..2 {
            self.cx.run_until_parked();
            self.cx
                .update_window(window, |_, window, cx| window.render_frame(cx))?;
        }
        self.cx.run_until_parked();
        Ok(())
    }

    /// Runs `dispatch` against the window and settles what it caused.
    fn event(
        &mut self,
        window: AnyWindowHandle,
        dispatch: impl FnOnce(&mut Window, &mut App),
    ) -> Result<()> {
        self.cx
            .update_window(window, |_, window, cx| dispatch(window, cx))?;
        self.settle(window)
    }

    fn pointer_to(&mut self, window: AnyWindowHandle, position: Point<Pixels>) -> Result<()> {
        self.event(window, |window, cx| {
            window.dispatch_event(
                MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
        })
    }

    /// Moves the pointer to `position` and puts the left button down there.
    fn pointer_down(&mut self, window: AnyWindowHandle, position: Point<Pixels>) -> Result<()> {
        self.pointer_to(window, position)?;
        self.event(window, |window, cx| {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
        })
    }

    /// Lets the left button up where the pointer is.
    fn pointer_up(&mut self, window: AnyWindowHandle) -> Result<()> {
        self.event(window, |window, cx| {
            let position = window.mouse_position();
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
        })
    }

    /// Presses and releases one key.
    fn key(&mut self, window: AnyWindowHandle, keystroke: &'static str) -> Result<()> {
        let keystroke = Keystroke::parse(keystroke)
            .map_err(|error| anyhow::anyhow!("`{keystroke}` is not a keystroke: {error}"))?;
        self.event(window, |window, cx| {
            // Key events rather than `Window::dispatch_keystroke`, which runs
            // the key through a simulated input method that would also type a
            // tab character into a text field.
            window.dispatch_event(
                KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
        })
    }

    /// Presses Tab and checks that it did what a focus capture relies on.
    fn tab_into(&mut self, window: AnyWindowHandle) -> Result<()> {
        self.key(window, "tab")?;
        let (focused, keyboard) = self.cx.update_window(window, |_, window, cx| {
            (
                window.focused(cx).is_some(),
                window.last_input_was_keyboard(),
            )
        })?;
        ensure!(
            focused,
            "Tab focused nothing: the specimen has no enabled tab stop"
        );
        ensure!(
            keyboard,
            "the window did not record Tab as keyboard input, so no focus-visible style applies"
        );
        Ok(())
    }
}

/// One open capture window: see [`Harness::session`].
pub struct Session<'a> {
    harness: &'a mut Harness,
    window: AnyWindowHandle,
    spec: Spec,
    measured: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Session<'_> {
    /// Lays the window out at the spec's scale and dispatches the spec's
    /// interaction.
    fn prepare(&mut self) -> Result<()> {
        // The test window starts at 2x; this is a resize as far as the window
        // is concerned, so it lays out again at the requested scale.
        self.harness
            .cx
            .simulate_window_scale_factor_change(self.window, self.spec.scale);
        self.harness.settle(self.window)?;
        let rest = self.bounds()?;
        ensure!(
            rest.size.width > px(0.) && rest.size.height > px(0.),
            "the specimen has no area: it measured {:?}",
            rest.size
        );

        let centre = rest.center();
        match self.spec.interaction {
            Interaction::Rest => {}
            Interaction::Hover => self.harness.pointer_to(self.window, centre)?,
            Interaction::Pressed => self.harness.pointer_down(self.window, centre)?,
            Interaction::FocusVisible => self.harness.tab_into(self.window)?,
        }
        Ok(())
    }

    /// The specimen's bounds in the window, from the last frame.
    fn bounds(&self) -> Result<Bounds<Pixels>> {
        self.measured
            .get()
            .context("the stage drew no specimen: `render` returned an element with no layout")
    }

    /// Dispatches input to the window and draws the frames that follow.
    ///
    /// `input` gets the window and the specimen's measured bounds in window
    /// coordinates, as [`Harness::capture_driven`]'s does.
    pub fn drive(
        &mut self,
        input: impl FnOnce(&mut Window, &mut App, Bounds<Pixels>),
    ) -> Result<()> {
        let bounds = self.bounds()?;
        self.harness
            .event(self.window, |window, cx| input(window, cx, bounds))
    }

    /// Moves the app's clock on by `duration` and draws again: see
    /// [`Spec::advance`].
    pub fn advance(&mut self, duration: Duration) -> Result<()> {
        self.harness.cx.advance_clock(duration);
        self.harness.settle(self.window)
    }

    /// Reads from the window as its last frame left it.
    pub fn read<R>(&mut self, read: impl FnOnce(&mut Window, &mut App) -> R) -> Result<R> {
        self.harness
            .cx
            .update_window(self.window, |_, window, cx| read(window, cx))
    }

    /// Moves the pointer to `target` and leaves it there.
    pub fn hover(&mut self, target: &Target) -> Result<()> {
        let position = self.locate(target)?;
        self.harness.pointer_to(self.window, position)
    }

    /// Moves the pointer to `target` and puts the left button down, where it
    /// stays until [`Session::release`].
    pub fn press(&mut self, target: &Target) -> Result<()> {
        let position = self.locate(target)?;
        self.harness.pointer_down(self.window, position)
    }

    /// Lets the left button up where the pointer is.
    pub fn release(&mut self) -> Result<()> {
        self.harness.pointer_up(self.window)
    }

    /// Clicks `target`: the pointer moves there, and the left button goes
    /// down and up. The pointer stays, so what was clicked is still hovered.
    pub fn click(&mut self, target: &Target) -> Result<()> {
        self.press(target)?;
        self.release()
    }

    /// Presses and releases a key, named as GPUI names keystrokes: `down`,
    /// `enter`, `escape`, `shift-tab`, `a`.
    ///
    /// The key goes to the window as a key event and runs whatever binding or
    /// key handler has it. It types nothing: use [`Session::text`] for that.
    pub fn key(&mut self, keystroke: &'static str) -> Result<()> {
        self.harness.key(self.window, keystroke)
    }

    /// Presses Tab, and fails unless that focused something and left the
    /// window in keyboard modality: what [`Interaction::FocusVisible`] does.
    pub fn tab(&mut self) -> Result<()> {
        self.harness.tab_into(self.window)
    }

    /// Types `text` into whatever has the focus, as an input method would.
    pub fn text(&mut self, text: &str) -> Result<()> {
        self.harness
            .event(self.window, |window, cx| window.input(text, cx))
    }

    /// Where `target` is in the window, from the last frame.
    fn locate(&mut self, target: &Target) -> Result<Point<Pixels>> {
        Ok(match target {
            Target::Specimen => self.bounds()?.center(),
            Target::Point(x, y) => {
                let origin = self.bounds()?.origin;
                point(origin.x + px(*x), origin.y + px(*y))
            }
            Target::Element { .. } => self.target_bounds(target)?.center(),
        })
    }

    /// The box of the element `target` names, in window coordinates.
    fn target_bounds(&mut self, target: &Target) -> Result<Bounds<Pixels>> {
        let Target::Element { scope, id } = target else {
            return self.bounds();
        };
        let found = self.harness.cx.update_window(self.window, |_, window, _| {
            window
                .elements()
                .into_iter()
                .filter(|element| {
                    let Some((last, ancestors)) = element.path().split_last() else {
                        return false;
                    };
                    last == id && scope.as_ref().is_none_or(|scope| ancestors.contains(scope))
                })
                .map(|element| (element.path().to_vec(), element.bounds()))
                .collect::<Vec<_>>()
        })?;
        match found.as_slice() {
            [(_, bounds)] => Ok(*bounds),
            [] => bail!(
                "the frame observed no element {target}: a component registers one with \
                 `test_support()` under an element id"
            ),
            several => bail!(
                "the frame observed {} elements {target}; name the one meant with \
                 `Target::within`: {:?}",
                several.len(),
                several.iter().map(|(path, _)| path).collect::<Vec<_>>()
            ),
        }
    }

    /// Captures the window as it is now, without closing it.
    pub fn capture(&mut self) -> Result<Capture> {
        let bounds = self
            .measured
            .get()
            .context("the specimen disappeared after its interaction")?;
        self.capture_bounds(bounds)
    }

    /// Captures the window as it is now, cropped to the element `target`
    /// names instead of the specimen.
    ///
    /// This is how something the specimen opens is captured — a menu's
    /// surface, a tooltip — since it is laid out in the window's overlay
    /// layer and not in the specimen's box. The capture's size, origin and
    /// observed elements are all relative to that element, and the spec's
    /// padding is kept around it: enough padding takes in the trigger too,
    /// as the reference's crops do.
    pub fn capture_of(&mut self, target: &Target) -> Result<Capture> {
        let bounds = self.target_bounds(target)?;
        self.capture_bounds(bounds)
    }

    /// Captures the window cropped to `bounds`, in window coordinates.
    fn capture_bounds(&mut self, bounds: Bounds<Pixels>) -> Result<Capture> {
        let spec = self.spec;
        let cx = &mut self.harness.cx;
        let observed = cx.update_window(self.window, |_, window, _| {
            window
                .elements()
                .into_iter()
                .map(|element| (element.path().to_vec(), element.bounds()))
                .collect::<Vec<_>>()
        })?;
        let (scale, viewport) = cx.update_window(self.window, |_, window, _| {
            (window.scale_factor(), window.viewport_size())
        })?;
        ensure!(
            scale == spec.scale,
            "the window is at scale {scale}, not the requested {}",
            spec.scale
        );
        // Read now, not when the session opened: input may have changed the
        // theme since.
        let canvas = cx.update(|cx| cx.fluent().colors.neutral_background_1);
        let frame = cx.capture_screenshot(self.window)?;
        let mut capture = crop(&frame, bounds, viewport, spec, canvas)?;
        capture.elements = observed
            .into_iter()
            .map(|(path, element)| Observed {
                path,
                rect: Rect::new(
                    (element.left() - bounds.left()).as_f32(),
                    (element.top() - bounds.top()).as_f32(),
                    element.size.width.as_f32(),
                    element.size.height.as_f32(),
                ),
            })
            .collect();
        Ok(capture)
    }
}

/// What a [`Session`] aims input at, or crops a capture to.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// The specimen: its centre for input, its box for a capture.
    Specimen,
    /// A point in logical pixels from the specimen's top-left corner, the
    /// coordinates [`Capture::pixel`] takes.
    Point(f32, f32),
    /// An observed element — one a component registered with
    /// `test_support()` under `id` — and, when the id is not unique in the
    /// frame, the id of an ancestor that singles it out.
    Element {
        scope: Option<ElementId>,
        id: ElementId,
    },
}

impl Target {
    /// The one observed element whose own id is `id`.
    pub fn element(id: impl Into<ElementId>) -> Self {
        Self::Element {
            scope: None,
            id: id.into(),
        }
    }

    /// The one observed element with `id` among the descendants of `scope`.
    pub fn within(scope: impl Into<ElementId>, id: impl Into<ElementId>) -> Self {
        Self::Element {
            scope: Some(scope.into()),
            id: id.into(),
        }
    }

    /// A point in logical pixels from the specimen's top-left corner.
    pub fn point(x: f32, y: f32) -> Self {
        Self::Point(x, y)
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Specimen => write!(f, "the specimen"),
            Self::Point(x, y) => write!(f, "({x}, {y})"),
            Self::Element { scope: None, id } => write!(f, "`{id}`"),
            Self::Element {
                scope: Some(scope),
                id,
            } => write!(f, "`{id}` within `{scope}`"),
        }
    }
}

/// A `render` for a specimen that is a view: `build` runs on the first frame
/// and every frame draws the view it made.
fn built_once(
    build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let build = Cell::new(Some(build));
    let view: Cell<Option<AnyView>> = Cell::new(None);
    move |window, cx| {
        let specimen = match view.take() {
            Some(specimen) => specimen,
            None => {
                let build = build.take().expect("the view is built on the first frame");
                build(window, cx)
            }
        };
        view.set(Some(specimen.clone()));
        specimen
    }
}

/// Makes `theme` the active appearance, leaving the brand ramp alone.
fn set_theme(theme: FluentAppearance, cx: &mut App) {
    if cx.fluent().appearance != theme {
        FluentTheme::change(theme, cx);
    }
}

/// Confirms the theme's family is the bundled one and that it, not a
/// fallback, shapes text.
fn check_font(cx: &mut App) -> Result<FontReport> {
    let family = cx.fluent().font_family.clone();
    let bundled = fluent_assets::FontFamily::Inter;
    ensure!(
        family == bundled.family_name(),
        "the theme draws in \"{family}\", not the bundled \"{}\"",
        bundled.family_name()
    );

    let text_system = cx.text_system().clone();
    let fallback_width = shaped_width(
        cx,
        ABSENT_FAMILY.into(),
        FontWeight::NORMAL,
        FONT_SAMPLE,
        14.,
    );
    let mut sample_widths = Vec::new();
    for weight in bundled.bundled_weights() {
        let mut face = font(family.clone());
        face.weight = *weight;
        face.features = cx.fluent().font_features.clone();
        // `get_font_for_id` answers only for a font the text system resolved
        // directly, never for one it replaced with a fallback.
        let resolved = text_system.get_font_for_id(text_system.resolve_font(&face));
        match resolved {
            Some(resolved) if resolved.family == family => {}
            other => bail!(
                "\"{family}\" at weight {} resolved to {:?}: the bundled face is not registered",
                weight.0,
                other.map(|font| font.family)
            ),
        }
        let width = shaped_width(cx, family.clone(), *weight, FONT_SAMPLE, 14.);
        ensure!(
            (width - fallback_width).abs() > 0.5,
            "\"{family}\" at weight {} shapes the sample to {width}px, the same as the \
             fallback face: the bundled font is not being used",
            weight.0
        );
        sample_widths.push((weight.0 as u16, width));
    }
    Ok(FontReport {
        family: family.to_string(),
        sample_widths,
        fallback_width,
    })
}

/// The width one line of `text` shapes to, in logical pixels, with the font
/// features the theme gives every control: a face without them is a different
/// font to GPUI, and on Windows one without kerning.
fn shaped_width(
    cx: &App,
    family: SharedString,
    weight: FontWeight,
    text: &str,
    font_size: f32,
) -> f32 {
    let mut face = font(family);
    face.weight = weight;
    face.features = cx.fluent().font_features.clone();
    let run = TextRun {
        len: text.len(),
        font: face,
        color: gpui_kit::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text_system = WindowTextSystem::new(cx.text_system().clone());
    let line = text_system.shape_line(text.to_string().into(), px(font_size), &[run], None);
    line.width.as_f32()
}

/// Cuts the specimen, and the padding around it, out of the window's frame.
fn crop(
    frame: &RgbaImage,
    bounds: Bounds<Pixels>,
    viewport: gpui_kit::Size<Pixels>,
    spec: Spec,
    canvas: Hsla,
) -> Result<Capture> {
    let scale = spec.scale;
    let (left, top) = (bounds.left().as_f32(), bounds.top().as_f32());
    let (right, bottom) = (bounds.right().as_f32(), bounds.bottom().as_f32());
    ensure!(
        right <= viewport.width.as_f32() && bottom <= viewport.height.as_f32(),
        "the specimen ({bounds:?}) does not fit the {}x{} viewport; ask for a larger one",
        spec.viewport.0,
        spec.viewport.1
    );

    // Grown outward to whole logical pixels, as the reference crops are, so a
    // specimen with a fractional width gives an image of a stable size.
    let crop_left = (left - spec.padding).floor();
    let crop_top = (top - spec.padding).floor();
    let crop_right = (right + spec.padding).ceil();
    let crop_bottom = (bottom + spec.padding).ceil();
    let device = |logical: f32| (logical * scale).round() as i64;
    let (x, y) = (device(crop_left), device(crop_top));
    let (width, height) = (device(crop_right) - x, device(crop_bottom) - y);
    ensure!(
        x >= 0
            && y >= 0
            && x + width <= frame.width() as i64
            && y + height <= frame.height() as i64,
        "the crop ({width}x{height} at {x},{y}) leaves the {}x{} frame: \
         the padding reaches past the window",
        frame.width(),
        frame.height()
    );

    let image = image::imageops::crop_imm(frame, x as u32, y as u32, width as u32, height as u32)
        .to_image();
    Ok(Capture {
        image,
        width: bounds.size.width.as_f32(),
        height: bounds.size.height.as_f32(),
        scale,
        origin: (left - crop_left, top - crop_top),
        canvas: crate::rgba8(canvas),
        elements: Vec::new(),
    })
}

/// A point in the specimen's window, for input a `capture_driven` callback
/// dispatches: `fraction` of the way across and down `bounds`.
pub fn point_in(bounds: Bounds<Pixels>, fraction: (f32, f32)) -> Point<Pixels> {
    point(
        bounds.left() + bounds.size.width * fraction.0,
        bounds.top() + bounds.size.height * fraction.1,
    )
}
