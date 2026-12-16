//! The Drawer page.
//!
//! The reference page mounts every open drawer in an "application region":
//! a box as wide as its viewport, 260px tall for a side drawer and taller
//! for a bottom one. An inline drawer is a flex item of the region, and an
//! overlay one is mounted in it, so its backdrop covers the region and
//! nothing else. A specimen here is the same region, with 20px of canvas
//! around it, which is what the reference keeps around a drawer in its
//! picture.
//!
//! The header is composed as Fluent's stories compose it. A drawer has its
//! Close button beside the title and no navigation row; the `navigation`
//! cases have the row, with a Back button and a toolbar whose last button
//! closes the drawer, and a title with nothing beside it.

use std::rc::Rc;

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, ButtonAppearance, Drawer, DrawerModalType, DrawerPlacement, DrawerSize, DrawerType,
    Text, TextRole, TitleBar, Toolbar, ToolbarButton, ToolbarGroup,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Bounds, ClickEvent, Context, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement, Pixels, Render, ScrollHandle, Size,
    Styled, Window, canvas, div, point, px, size,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "drawer",
    label: "Drawer",
    group: Group::Overlays,
    cases,
    open: |_, cx| cx.new(|_| DrawerPage::new()).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|_| Specimen::new(spec, None)).into())
    },
    isolate,
};

/// The element id of the application region of an open specimen.
pub const STAGE: &str = "drawer/stage";
/// The element id of the Back button in the header's navigation row.
pub const BACK: &str = "drawer/back";
/// The element id of the toolbar at the end of the navigation row.
pub const TOOLBAR: &str = "drawer/toolbar";
/// The element id of the toolbar's first button.
pub const RELOAD: &str = "drawer/reload";
/// The element id of the toolbar's second button.
pub const SETTINGS: &str = "drawer/settings";
/// The element id of the Close button: beside the title, or the last button
/// of the navigation row's toolbar.
pub const CLOSE: &str = "drawer/close";
/// The element id of the primary action in the footer.
pub const SAVE: &str = "drawer/save";
/// The element id of the secondary action in the footer.
pub const CANCEL: &str = "drawer/cancel";
/// The element id of the body's text.
pub const BODY_TEXT: &str = "drawer/body/text";

/// The canvas a specimen keeps around its application region: the
/// reference's `data-case-pad`.
pub const PAD: Pixels = Space::Xl.pixels();

/// The width of the reference page's viewport, which every application
/// region is as wide as.
const STAGE_WIDTH: Pixels = px(1200.);

/// The height of the application region of a side drawer.
const SIDE_STAGE_HEIGHT: Pixels = px(260.);

const TITLE: &str = "Report settings";
const BODY: &str = "Choose which changes to include in the report.";

const POSITIONS: [(&str, DrawerPlacement); 3] = [
    ("start", DrawerPlacement::Start),
    ("end", DrawerPlacement::End),
    ("bottom", DrawerPlacement::Bottom),
];

const SIZES: [(&str, DrawerSize); 4] = [
    ("small", DrawerSize::Small),
    ("medium", DrawerSize::Medium),
    ("large", DrawerSize::Large),
    ("full", DrawerSize::Full),
];

/// How an open drawer meets the page: an overlay's modality, or whether an
/// inline one has a separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Modal,
    NonModal,
    Alert,
    Plain,
    Separator,
}

impl Variant {
    fn segment(self) -> &'static str {
        match self {
            Self::Modal => "modal",
            Self::NonModal => "non-modal",
            Self::Alert => "alert",
            Self::Plain => "plain",
            Self::Separator => "separator",
        }
    }

    fn of(form: DrawerType) -> &'static [Variant] {
        match form {
            DrawerType::Overlay => &[Self::Modal, Self::NonModal, Self::Alert],
            DrawerType::Inline => &[Self::Plain, Self::Separator],
        }
    }

    /// Whether the reference captures the variant at every size, or at the
    /// small one alone.
    fn has_every_size(self) -> bool {
        matches!(self, Self::Modal | Self::Plain)
    }

    fn modal_type(self) -> DrawerModalType {
        match self {
            Self::Alert => DrawerModalType::Alert,
            Self::NonModal | Self::Plain | Self::Separator => DrawerModalType::NonModal,
            Self::Modal => DrawerModalType::Modal,
        }
    }
}

/// What a case shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The open drawer.
    Open {
        variant: Variant,
        position: (&'static str, DrawerPlacement),
        size: (&'static str, DrawerSize),
    },
    /// The small start drawer, non-modal, with its Close button in a state.
    CloseButton(State),
    /// The same drawer with a navigation row, and the toolbar's Close button
    /// in a state.
    Navigation(State),
    /// The button that would open the drawer, and the drawer closed.
    Closed,
}

/// One drawer specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub form: DrawerType,
    pub kind: Kind,
}

impl Spec {
    fn form_segment(self) -> &'static str {
        match self.form {
            DrawerType::Overlay => "overlay",
            DrawerType::Inline => "inline",
        }
    }

    fn case(self) -> Case {
        let form = self.form_segment();
        match self.kind {
            Kind::Open {
                variant,
                position,
                size,
            } => Case::new(
                &[
                    PAGE.slug,
                    form,
                    variant.segment(),
                    position.0,
                    size.0,
                    "open",
                ],
                State::Rest,
                Support::Supported,
            ),
            Kind::CloseButton(state) => Case::new(
                &[PAGE.slug, form, "close-button", state.segment()],
                state,
                state.support(),
            ),
            Kind::Navigation(state) => Case::new(
                &[PAGE.slug, form, "navigation", state.segment()],
                state,
                state.support(),
            ),
            Kind::Closed => Case::new(
                &[PAGE.slug, form, "closed", "rest"],
                State::Rest,
                Support::Supported,
            ),
        }
    }

    pub fn position(self) -> DrawerPlacement {
        match self.kind {
            Kind::Open { position, .. } => position.1,
            Kind::CloseButton(_) | Kind::Navigation(_) | Kind::Closed => DrawerPlacement::Start,
        }
    }

    pub fn drawer_size(self) -> DrawerSize {
        match self.kind {
            Kind::Open { size, .. } => size.1,
            Kind::CloseButton(_) | Kind::Navigation(_) | Kind::Closed => DrawerSize::Small,
        }
    }

    fn variant(self) -> Variant {
        match (self.kind, self.form) {
            (Kind::Open { variant, .. }, _) => variant,
            (_, DrawerType::Overlay) => Variant::NonModal,
            (_, DrawerType::Inline) => Variant::Plain,
        }
    }

    /// The state the Close button is in, if the case is about that button.
    pub fn close_state(self) -> Option<State> {
        match self.kind {
            Kind::CloseButton(state) | Kind::Navigation(state) => Some(state),
            Kind::Open { .. } | Kind::Closed => None,
        }
    }

    /// Whether the header has a navigation row.
    pub fn has_navigation(self) -> bool {
        matches!(self.kind, Kind::Navigation(_))
    }

    /// Whether the drawer is open: every case but `closed`.
    pub fn is_open(self) -> bool {
        self.kind != Kind::Closed
    }

    /// The size of the application region: the reference viewport's width,
    /// by 260px for a side drawer and by the reference page's own height for
    /// each size of a bottom one.
    pub fn stage(self) -> Size<Pixels> {
        let height = match (self.position(), self.drawer_size()) {
            (DrawerPlacement::Bottom, DrawerSize::Small) => px(345.),
            (DrawerPlacement::Bottom, DrawerSize::Medium) => px(615.),
            (DrawerPlacement::Bottom, DrawerSize::Large) => px(900.),
            (DrawerPlacement::Bottom, DrawerSize::Full) => px(420.),
            _ => SIDE_STAGE_HEIGHT,
        };
        size(STAGE_WIDTH, height)
    }

    /// The window an open specimen fills: its region and the canvas around
    /// it.
    pub fn viewport(self) -> Size<Pixels> {
        let stage = self.stage();
        size(stage.width + PAD * 2., stage.height + PAD * 2.)
    }
}

/// The specimen a case names.
pub fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// Every specimen, in the order of `reference/cases/drawer.md`.
fn specs() -> impl Iterator<Item = Spec> {
    [DrawerType::Overlay, DrawerType::Inline]
        .into_iter()
        .flat_map(|form| {
            let open = Variant::of(form).iter().flat_map(move |variant| {
                POSITIONS.into_iter().flat_map(move |position| {
                    SIZES
                        .into_iter()
                        .filter(move |(_, size)| {
                            variant.has_every_size() || *size == DrawerSize::Small
                        })
                        .map(move |size| Kind::Open {
                            variant: *variant,
                            position,
                            size,
                        })
                })
            });
            let close_button = State::CONTROL.iter().map(|state| Kind::CloseButton(*state));
            let navigation = State::CONTROL.iter().map(|state| Kind::Navigation(*state));
            open.chain(close_button)
                .chain(navigation)
                .chain([Kind::Closed])
                .map(move |kind| Spec { form, kind })
        })
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.close_state() == Some(State::Focus);
    let handle = keyboard_focus.then(|| {
        let handle = cx.focus_handle().tab_stop(true);
        window.focus(&handle, cx);
        handle
    });
    Some(Isolation {
        view: cx.new(|_| Specimen::new(spec, handle)).into(),
        frame: if spec.is_open() {
            Frame::Viewport(spec.viewport())
        } else {
            Frame::Fit
        },
        keyboard_focus,
    })
}

/// The header's Close button beside the title, and its Back button: a
/// subtle button that holds a glyph alone.
///
/// The glyph is the 24px drawing, as Fluent's Drawer stories pass it
/// (`Dismiss24Regular`, `ArrowLeft24Regular`), scaled into the 20px slot.
/// A subtle `Button` paints it in the brand-tinted neutrals while the
/// pointer is on the button and while it is pressed, as Fluent does. The
/// button is given an icon-only button's box: a square with no inline
/// padding.
fn glyph_button(id: &'static str, name: &'static str, glyph: IconName, disabled: bool) -> Button {
    Button::new(id)
        .with_appearance(ButtonAppearance::Subtle)
        .accessibility_label(name)
        .disabled(disabled)
        .w(Space::Xxxl)
        .min_w(Space::Xxxl)
        .px_0()
        .icon(glyph)
}

/// What a button of an open overlay drawer does when it is clicked.
type Close = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The navigation row, as Fluent's WithNavigation story composes it: a row
/// with its items at its two ends (`display: flex; justify-content:
/// space-between`), a Back button and a toolbar of three subtle buttons,
/// the last of which closes the drawer.
///
/// The Back button is as tall as the row, which is as tall as the toolbar:
/// a flex item with no height of its own is stretched, and Fluent's Button
/// has none.
fn navigation(
    close_state: Option<State>,
    close_focus: Option<&FocusHandle>,
    on_close: Option<&Close>,
) -> impl IntoElement + use<> {
    let closing = |button: ToolbarButton| match on_close.cloned() {
        Some(close) => button.on_click(move |event, window, cx| close(event, window, cx)),
        None => button,
    };
    let back = glyph_button(BACK, "Back", IconName::ArrowLeft24, false).h_auto();
    let back = match on_close.cloned() {
        Some(close) => back.on_click(move |event, window, cx| close(event, window, cx)),
        None => back,
    };
    let close = ToolbarButton::new(CLOSE)
        .icon(IconName::Dismiss24)
        .accessibility_label("Close panel")
        .disabled(close_state == Some(State::Disabled));
    let close = match close_focus {
        Some(handle) => close.track_focus(handle),
        None => close,
    };
    div().flex().justify_between().child(back).child(
        Toolbar::new(TOOLBAR).accessibility_label("Panel").child(
            ToolbarGroup::new("drawer/toolbar/group")
                .child(
                    ToolbarButton::new(RELOAD)
                        .icon(IconName::ArrowClockwise24)
                        .accessibility_label("Reload content"),
                )
                .child(
                    ToolbarButton::new(SETTINGS)
                        .icon(IconName::Settings24)
                        .accessibility_label("Settings"),
                )
                .child(closing(close)),
        ),
    )
}

/// The reference page's drawer: its header, one line of body text, and two
/// actions. The header is the title with a Close button beside it, or, in a
/// `navigation` case, a navigation row over a title that has nothing beside
/// it: Fluent's stories never give a drawer both.
///
/// A specimen's buttons do nothing: it is a picture of the drawer. The one
/// the page opens over the window is given `close`, and each of its buttons
/// then closes it, so a drawer with no backdrop to press (a full one) can
/// be left with the pointer.
fn drawer(spec: Spec, close_focus: Option<&FocusHandle>, on_close: Option<&Close>) -> Drawer {
    let closing = |button: Button| match on_close.cloned() {
        Some(close) => button.on_click(move |event, window, cx| close(event, window, cx)),
        None => button,
    };
    let variant = spec.variant();
    let drawer = Drawer::new("drawer")
        .with_type(spec.form)
        .with_modal_type(variant.modal_type())
        .with_placement(spec.position())
        .with_drawer_size(spec.drawer_size())
        .separator(variant == Variant::Separator)
        .open(spec.is_open())
        .accessibility_label(TITLE)
        .title(TITLE);
    let drawer = if spec.has_navigation() {
        drawer.navigation(navigation(spec.close_state(), close_focus, on_close))
    } else {
        let close = glyph_button(
            CLOSE,
            "Close",
            IconName::Dismiss24,
            spec.close_state() == Some(State::Disabled),
        );
        let close = match close_focus {
            Some(handle) => close.track_focus(handle),
            None => close,
        };
        drawer.title_action(closing(close))
    };
    drawer
        .child(Text::new(BODY).with_id(BODY_TEXT))
        .action(closing(Button::new(SAVE).primary().label("Save")))
        .action(closing(Button::new(CANCEL).label("Cancel")))
}

/// One case's specimen: the application region with the drawer open in it,
/// or the button of a closed one.
struct Specimen {
    spec: Spec,
    /// The handle the Close button is focused through, for `--case` of the
    /// focus case.
    close_focus: Option<FocusHandle>,
    /// Where the application region is in the window, which is where an
    /// overlay drawer is mounted. It starts where the specimen's own layout
    /// puts the region in a window it fills, and follows the region if
    /// something around the specimen moves it: a client-side window frame.
    stage: Bounds<Pixels>,
}

impl Specimen {
    fn new(spec: Spec, close_focus: Option<FocusHandle>) -> Self {
        Self {
            spec,
            close_focus,
            stage: Bounds::new(point(PAD, PAD), spec.stage()),
        }
    }
}

impl Render for Specimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spec = self.spec;
        if !spec.is_open() {
            // The application's button, and the drawer it would open, which
            // renders nothing while closed.
            return h_flex()
                .child(Button::new(spec.case().element_id()).label("Open settings"))
                .child(drawer(spec, None, None))
                .into_any_element();
        }

        let stage = spec.stage();
        let drawer = drawer(spec, self.close_focus.as_ref(), None).within(self.stage);
        // Reports where the region was laid out, so an overlay drawer is
        // mounted over it wherever the window puts the specimen.
        let probe = {
            let last = self.stage;
            let this = cx.weak_entity();
            canvas(
                move |bounds, window, cx| {
                    if bounds == last {
                        return;
                    }
                    // Deferred: a view must not be updated while it is drawn.
                    window.defer(cx, move |_, cx| {
                        this.update(cx, |this, cx| {
                            this.stage = bounds;
                            cx.notify();
                        })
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
        div()
            .size_full()
            .p(PAD)
            .child(
                div()
                    .id(STAGE)
                    .test_support()
                    .relative()
                    .flex()
                    .flex_none()
                    .w(stage.width)
                    .h(stage.height)
                    .map_position(spec.position())
                    .child(probe)
                    .child(drawer),
            )
            .into_any_element()
    }
}

/// How the application region places an inline drawer: the reference page's
/// `alignItems` and `justifyContent`.
trait MapPosition {
    fn map_position(self, position: DrawerPlacement) -> Self;
}

impl<T: Styled> MapPosition for T {
    fn map_position(self, position: DrawerPlacement) -> Self {
        match position {
            DrawerPlacement::End => self.items_stretch().justify_end(),
            DrawerPlacement::Bottom => self.items_end().justify_start(),
            _ => self.items_stretch().justify_start(),
        }
    }
}

/// The rows of the overlay matrix: a modality at a size.
const OVERLAY_ROWS: [(&str, Variant, (&str, DrawerSize)); 6] = [
    ("modal, small", Variant::Modal, SIZES[0]),
    ("modal, medium", Variant::Modal, SIZES[1]),
    ("modal, large", Variant::Modal, SIZES[2]),
    ("modal, full", Variant::Modal, SIZES[3]),
    ("non-modal, small", Variant::NonModal, SIZES[0]),
    ("alert, small", Variant::Alert, SIZES[0]),
];

/// Every drawer: a button per overlay case that opens it over the gallery's
/// window, and the inline ones in a region each.
struct DrawerPage {
    /// The overlay drawer that is open, if one is.
    overlay: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl DrawerPage {
    fn new() -> Self {
        Self {
            overlay: None,
            scroll: ScrollHandle::new(),
        }
    }

    /// A button that opens one overlay case over the window.
    fn opener(&self, spec: Spec, cx: &mut Context<Self>) -> AnyElement {
        let case = spec.case();
        Button::new(case.element_id())
            .label("Open")
            .expanded(self.overlay == Some(spec))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.overlay = Some(spec);
                cx.notify();
            }))
            .into_any_element()
    }

    /// One inline case, in a region as tall as the reference's and as wide
    /// as the page.
    fn inline(spec: Spec, cx: &App) -> AnyElement {
        let theme = cx.fluent();
        let colors = &theme.colors;
        let content = div().flex_1().min_w_0().p(Space::L).child(
            Text::new(spec.case().name().clone())
                .with_role(TextRole::Caption1)
                .tertiary()
                .truncate(),
        );
        let drawer = drawer(spec, None, None);
        // Each region under its case's id: every inline drawer is
        // `Drawer::new("drawer")`, and without it their nodes would share one
        // id path, which GPUI's accessibility tree cannot hold.
        let region = div()
            .id(spec.case().element_id())
            .flex()
            .w_full()
            .border(theme.stroke.thin)
            .border_color(colors.neutral_stroke_2)
            .overflow_hidden();
        match spec.position() {
            DrawerPlacement::End => region.h(SIDE_STAGE_HEIGHT).child(content).child(drawer),
            DrawerPlacement::Bottom => region.flex_col().h(px(420.)).child(content).child(drawer),
            _ => region.h(SIDE_STAGE_HEIGHT).child(drawer).child(content),
        }
        .into_any_element()
    }
}

impl Render for DrawerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns: Vec<&'static str> = POSITIONS.iter().map(|(name, _)| *name).collect();
        let rows = OVERLAY_ROWS
            .iter()
            .map(|(label, variant, size)| {
                let cells = POSITIONS
                    .iter()
                    .map(|position| {
                        let spec = Spec {
                            form: DrawerType::Overlay,
                            kind: Kind::Open {
                                variant: *variant,
                                position: *position,
                                size: *size,
                            },
                        };
                        self.opener(spec, cx)
                    })
                    .collect();
                Row::new(label, cells)
            })
            .collect();
        let overlay = specimen::states("Overlay", specimen::matrix(&columns, rows, Lane::Button))
            // The open drawer lays itself out against the window, so it takes no
            // room in the group. It is kept under the gallery's title bar: over
            // all of the window its header would lie under the window's own
            // buttons, which on macOS are the system's and are painted over it.
            .children(self.overlay.map(|spec| {
                let close: Close = Rc::new(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.overlay = None;
                    cx.notify();
                }));
                drawer(spec, None, Some(&close))
                    .closable(true)
                    .within(TitleBar::content_bounds(window))
                    .on_open_change(cx.listener(|this, _, _, cx| {
                        this.overlay = None;
                        cx.notify();
                    }))
            }));

        let inline_specs = [Variant::Plain, Variant::Separator]
            .into_iter()
            .flat_map(|variant| {
                POSITIONS.into_iter().map(move |position| Spec {
                    form: DrawerType::Inline,
                    kind: Kind::Open {
                        variant,
                        position,
                        size: SIZES[0],
                    },
                })
            })
            // And the one with a navigation row.
            .chain([Spec {
                form: DrawerType::Inline,
                kind: Kind::Navigation(State::Rest),
            }]);
        let inline = specimen::figure(
            "Inline",
            v_flex()
                .gap(Space::L)
                .children(inline_specs.map(|spec| Self::inline(spec, cx))),
        );

        let groups = [overlay, inline];

        let header = specimen::page_header(
            PAGE.label,
            "Show details or tools alongside the current task in a panel that opens from the \
             edge of the page.",
        )
        .examples([
            example!(lead, drawer::lead(window, cx)),
            example!("Placement", drawer::placements(window, cx)),
            example!("Size", drawer::sizes(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
