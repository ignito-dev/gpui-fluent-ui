//! Capture a single specimen with `--case <name>`.
//!
//! Wait for the JSON readiness event on stdout before taking a screenshot.
//! Use the reported bounds to crop the image. They come from the rendered
//! frame and account for any resize constraints the window manager imposed.

use std::cell::Cell;
use std::io::Write as _;
use std::rc::Rc;
use std::time::Duration;

use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyView, Bounds, Context, IntoElement, Keystroke, ParentElement, Pixels, Render, Size, Styled,
    Task, Window, canvas, div, size,
};

use crate::brand::{Brand, appearance_slug};
use crate::case::Case;
use crate::pages::{Frame, Isolation};

/// How long to wait for the window system to apply a resize before reporting
/// the window as it is. A window manager may refuse a size; the report still
/// says where the specimen ended up.
const RESIZE_PATIENCE: Duration = Duration::from_millis(750);

/// How many times the window is asked to change size. Fitting takes one
/// resize; the limit only stops a window system that answers every request
/// with a different size from keeping the view busy forever.
const MAX_RESIZES: usize = 3;

/// The key that tells the window its last input came from the keyboard.
///
/// Fluent's focus indicator is a `focus_visible` style, which GPUI applies
/// only in that modality, and GPUI has no setter for it. Nothing binds F13, so
/// dispatching it changes the modality and nothing else.
const MODALITY_KEY: &str = "f13";

/// Where the view's root and its specimen were drawn, in window coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measurement {
    root: Bounds<Pixels>,
    specimen: Bounds<Pixels>,
}

pub struct Isolated {
    case: Case,
    brand: Brand,
    specimen: AnyView,
    frame: Frame,
    keyboard_focus: bool,
    /// What the last frame measured, shared with the probes that record it.
    probe: Rc<Cell<Option<Bounds<Pixels>>>>,
    measurement: Option<Measurement>,
    resizes: usize,
    settled: bool,
    /// The timer that settles the view if a resize is never applied.
    patience: Option<Task<()>>,
}

impl Isolated {
    pub fn new(case: Case, brand: Brand, isolation: Isolation) -> Self {
        Self {
            case,
            brand,
            specimen: isolation.view,
            frame: isolation.frame,
            keyboard_focus: isolation.keyboard_focus,
            probe: Rc::new(Cell::new(None)),
            measurement: None,
            resizes: 0,
            settled: false,
            patience: None,
        }
    }

    /// Takes a frame's measurement and moves the window toward the size the
    /// specimen needs, or settles once it has it.
    fn measured(&mut self, measurement: Measurement, window: &mut Window, cx: &mut Context<Self>) {
        if self.settled {
            return;
        }
        self.measurement = Some(measurement);

        let Measurement { root, specimen } = measurement;
        let content = match self.frame {
            // The padding is read back from the layout rather than restated:
            // it is however far the specimen sits from the view's corner.
            Frame::Fit => {
                let padding = specimen.origin - root.origin;
                size(
                    (specimen.size.width + padding.x * 2.).ceil(),
                    (specimen.size.height + padding.y * 2.).ceil(),
                )
            }
            Frame::Viewport(viewport) => viewport,
        };
        // Whatever surrounds the view — a client-side window frame, on a
        // desktop that asks for one — keeps its share of the window.
        let viewport = window.viewport_size();
        let wanted = size(
            viewport.width - root.size.width + content.width,
            viewport.height - root.size.height + content.height,
        );

        if close(wanted, viewport) || self.resizes == MAX_RESIZES {
            self.settle(window, cx);
            return;
        }
        self.resizes += 1;
        window.resize(wanted);
        self.patience = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(RESIZE_PATIENCE).await;
            this.update_in(cx, |this, window, cx| this.settle(window, cx))
                .ok();
        }));
    }

    /// Stops fitting, shows the focus indicator if the case is a focus case,
    /// and reports once that frame has been drawn.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settled {
            return;
        }
        self.settled = true;
        self.patience = None;

        if self.keyboard_focus {
            // Dispatched after this update returns: a keystroke travels
            // through the window's views, and this one is still borrowed.
            window.defer(cx, |window, cx| {
                if let Ok(key) = Keystroke::parse(MODALITY_KEY) {
                    window.dispatch_keystroke(key, cx);
                }
                window.refresh();
            });
        }
        // Two frames: the first draws the settled view, and by the second it
        // has been presented.
        window.refresh();
        cx.on_next_frame(window, |_, window, cx| {
            window.refresh();
            cx.on_next_frame(window, |this, window, cx| this.report(window, cx));
        });
    }

    /// Prints the line a harness waits for.
    fn report(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Measurement { specimen, .. }) = self.measurement else {
            return;
        };
        let bounds = window.bounds();
        let line = format!(
            concat!(
                r#"{{"event":"ready","case":"{case}","theme":"{theme}","brand":"{brand}","#,
                r#""scale":{scale},"keyboard_focus":{keyboard},"#,
                r#""window":{{"x":{wx},"y":{wy},"width":{ww},"height":{wh}}},"#,
                r#""specimen":{{"x":{sx},"y":{sy},"width":{sw},"height":{sh}}}}}"#,
            ),
            case = self.case.name(),
            theme = appearance_slug(cx.fluent().appearance),
            brand = self.brand.slug(),
            scale = window.scale_factor(),
            keyboard = window.last_input_was_keyboard(),
            wx = f32::from(bounds.origin.x),
            wy = f32::from(bounds.origin.y),
            ww = f32::from(bounds.size.width),
            wh = f32::from(bounds.size.height),
            sx = f32::from(specimen.origin.x),
            sy = f32::from(specimen.origin.y),
            sw = f32::from(specimen.size.width),
            sh = f32::from(specimen.size.height),
        );
        let mut out = std::io::stdout().lock();
        // A harness that has gone away is not this window's problem.
        writeln!(out, "{line}").ok();
        out.flush().ok();
    }
}

/// Whether two sizes are the same to within the rounding a window system does.
fn close(a: Size<Pixels>, b: Size<Pixels>) -> bool {
    let near = |a: Pixels, b: Pixels| (f32::from(a) - f32::from(b)).abs() < 0.5;
    near(a.width, b.width) && near(a.height, b.height)
}

impl Render for Isolated {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Records where the specimen was drawn. An element with no paint and
        // no hitbox, laid over the specimen's own box.
        let specimen_probe = {
            let probe = self.probe.clone();
            canvas(move |bounds, _, _| probe.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full()
        };
        // Records where the view was drawn, and hands a changed measurement to
        // the view. It is the last child, so the specimen's probe has already
        // run in the same frame.
        let root_probe = {
            let probe = self.probe.clone();
            let last = self.measurement;
            let this = cx.weak_entity();
            canvas(
                move |root, window, cx| {
                    let Some(specimen) = probe.get() else {
                        return;
                    };
                    let measurement = Measurement { root, specimen };
                    if last == Some(measurement) {
                        return;
                    }
                    // Deferred: a view must not be updated while it is being
                    // drawn.
                    window.defer(cx, move |window, cx| {
                        this.update(cx, |this, cx| this.measured(measurement, window, cx))
                            .ok();
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        let specimen = match self.frame {
            // Absolutely positioned so the specimen keeps its own size instead
            // of stretching to the window's, with a fixed padding that leaves
            // room for a focus indicator drawn outside the control.
            Frame::Fit => div()
                .absolute()
                .top_0()
                .left_0()
                .p(gpui_fluent_ui::component::layout::Space::S)
                .child(
                    div()
                        .relative()
                        .child(self.specimen.clone())
                        .child(specimen_probe),
                ),
            Frame::Viewport(_) => div()
                .relative()
                .size_full()
                .child(self.specimen.clone())
                .child(specimen_probe),
        };

        div()
            .relative()
            .size_full()
            .child(specimen)
            .child(root_probe)
    }
}
