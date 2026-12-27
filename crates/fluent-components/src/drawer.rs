//! Fluent 2's drawer: a panel at one edge of the window or of a layout.
//!
//! Fluent UI React v9 has two drawers that share their parts and their look.
//! `OverlayDrawer` floats over the page, with or without a backdrop, and is a
//! dialog as far as focus and dismissal go. `InlineDrawer` is a box in the
//! page's own layout that pushes its neighbours aside. Both are [`Drawer`]
//! here, told apart by [`DrawerType`].
//!
//! A modal or alert overlay is hosted by [`gpui_kit::base::Sheet`], which
//! owns the focus trap, Escape and the press on the backdrop. Base has no
//! host for the other two forms: a non-modal overlay is placed, focused and
//! dismissed here, and an inline drawer is plain layout.
//!
//! # Focus
//!
//! An overlay drawer takes focus when it opens, gives it back when it
//! closes, and answers Escape. An inline drawer does none of that, as
//! Fluent's `InlineDrawer` does none: it is part of the page. One that opens
//! on a command, as a panel beside a list does, wants all three, and gets
//! them by being given a [`DrawerState`] with [`Drawer::with_state`].

use std::rc::Rc;
use std::time::Duration;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::actions::Cancel;
use gpui_kit::base::animation::cubic_bezier;
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Scrollbar, ScrollbarMode, ScrollbarPlacement, Sheet,
    StyledExt as _, TestSupportExt as _, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle,
    Focusable, FontFeatures, Hsla, InteractiveElement as _, IntoElement, KeyBinding,
    ParentElement as _, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, anchored, canvas, deferred,
    div, point, prelude::FluentBuilder as _, px, relative, size,
};
use smallvec::SmallVec;

use crate::access_key::AccessKeyReach;
use crate::focus_validation::{self, SurfaceGuard, SurfaceKind};
use crate::icon::{IconSlot, dismiss_icon};
use crate::layer::in_layer;
use crate::pointer::GroupPressStyle as _;
use crate::root::window_content_insets;
use crate::size::is_compact;
use crate::{BuiltinText as Msg, TextOverrides};
use crate::{Button, ButtonAppearance, FluentSize, Icon, Sizable, Text, TextRole};

/// The key context of a non-modal overlay's surface. A modal one is inside
/// Base's sheet, which has its own.
const CONTEXT: &str = "FluentDrawer";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(CONTEXT))]);
}

/// The element ids of a drawer's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// follow Fluent UI React's: `DrawerHeader`, `DrawerHeaderNavigation`,
/// `DrawerHeaderTitle`, `DrawerBody` and `DrawerFooter`.
pub mod part {
    /// The scrim behind a modal or alert drawer.
    pub const BACKDROP: &str = "fluent-drawer-backdrop";
    /// The drawer itself: the box with the fill, the edge and the shadow.
    pub const SURFACE: &str = "fluent-drawer-surface";
    /// The header: the navigation row and the title row.
    pub const HEADER: &str = "fluent-drawer-header";
    /// The navigation row at the top of the header.
    pub const NAVIGATION: &str = "fluent-drawer-navigation";
    /// The title row: the heading and the action beside it.
    pub const TITLE: &str = "fluent-drawer-title";
    /// The heading's text box.
    pub const HEADING: &str = "fluent-drawer-heading";
    /// The scrolling body.
    pub const BODY: &str = "fluent-drawer-body";
    /// The row of actions at the bottom.
    pub const FOOTER: &str = "fluent-drawer-footer";
    /// The close button [`Drawer::closable`](super::Drawer::closable) adds,
    /// to the title row or, in a drawer with a navigation row, to that.
    pub const CLOSE: &str = "fluent-drawer-close";
    /// The scrollbar over the body's end edge, while the body scrolls.
    pub const SCROLLBAR: &str = "fluent-drawer-scrollbar";
}

/// Whether a drawer floats over the page or takes room in its layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DrawerType {
    /// Over the page, at an edge of the window. Fluent's `OverlayDrawer`.
    #[default]
    Overlay,
    /// In the page's own layout, beside its content. Fluent's `InlineDrawer`.
    Inline,
}

/// How much of the page an overlay drawer takes away while it is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DrawerModalType {
    /// A backdrop covers the page, focus is kept inside, and a press on the
    /// backdrop or Escape closes the drawer.
    #[default]
    Modal,
    /// No backdrop: the page stays in use beside the drawer. Escape closes
    /// the drawer while focus is inside it.
    NonModal,
    /// A modal drawer that must be answered: a press on the backdrop does
    /// not close it.
    Alert,
}

/// The edge a drawer is at: its placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DrawerPlacement {
    /// The leading edge: the left.
    #[default]
    Start,
    /// The trailing edge: the right.
    End,
    /// The bottom edge. The drawer's size is then its height.
    Bottom,
}

/// How far a drawer reaches from its edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DrawerSize {
    /// 320px.
    #[default]
    Small,
    /// 592px.
    Medium,
    /// 940px.
    Large,
    /// All of the window, or of the layout an inline drawer is in.
    Full,
}

impl DrawerSize {
    /// The length Fluent gives the size, or `None` for one that fills.
    ///
    /// Fluent has no tokens for these: they are the `--fui-Drawer--size`
    /// values of `useDrawerBaseStyles`, and `reference/measurements/drawer.md`
    /// measures the same three.
    pub fn extent(self) -> Option<Pixels> {
        match self {
            Self::Small => Some(px(320.)),
            Self::Medium => Some(px(592.)),
            Self::Large => Some(px(940.)),
            Self::Full => None,
        }
    }

    /// How long the drawer takes to slide in: Fluent's `durationGentle`,
    /// `durationSlow`, `durationSlower` and `durationUltraSlow`, by size.
    fn entrance(self, theme: &FluentTheme) -> Duration {
        match self {
            Self::Small => theme.duration.gentle,
            Self::Medium => theme.duration.slow,
            Self::Large => theme.duration.slower,
            Self::Full => theme.duration.ultra_slow,
        }
    }
}

impl From<FluentSize> for DrawerSize {
    fn from(size: FluentSize) -> Self {
        match size {
            FluentSize::Small => Self::Small,
            FluentSize::Medium => Self::Medium,
            FluentSize::Large => Self::Large,
        }
    }
}

type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
/// What dismisses a drawer: asks the caller to close it.
type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

/// A Fluent 2 drawer.
///
/// The drawer is rendered by the view that owns it, open or not, and is
/// controlled: `open` says whether it is shown, and `on_open_change` reports
/// that the drawer would like to close (Escape, a press on a modal's
/// backdrop, its close button). The view then renders it with the new value.
/// A drawer never given `open` keeps the value itself, starting from
/// [`default_open`](Self::default_open).
///
/// ```ignore
/// Drawer::new("settings")
///     .open(self.settings_open)
///     .with_placement(DrawerPlacement::End)
///     .title("Report settings")
///     .closable(true)
///     .child(Text::new("Choose which changes to include."))
///     .action(Button::new("save").primary().label("Save"))
///     .on_open_change(cx.listener(|this, open, _, cx| {
///         this.settings_open = *open;
///         cx.notify();
///     }))
/// ```
///
/// An inline drawer is a flex item: put it in a row beside the content for
/// the start and end positions, and under it in a column for the bottom one.
#[derive(IntoElement)]
#[must_use]
pub struct Drawer {
    id: ElementId,
    state: Option<Entity<DrawerState>>,
    drawer_type: DrawerType,
    modal_type: DrawerModalType,
    placement: DrawerPlacement,
    size: DrawerSize,
    density: Option<FluentSize>,
    flush: bool,
    separator: bool,
    separator_stroke: bool,
    open: Option<bool>,
    default_open: bool,
    closable: bool,
    title: Option<SharedString>,
    navigation: Option<AnyElement>,
    title_action: Option<AnyElement>,
    children: SmallVec<[AnyElement; 2]>,
    actions: SmallVec<[AnyElement; 2]>,
    within: Option<Bounds<Pixels>>,
    on_open_change: Option<OpenChangeHandler>,
    accessibility_label: Option<SharedString>,
    takes_focus: bool,
    style: StyleRefinement,
}

impl Drawer {
    /// A closed overlay drawer at the start edge, with nothing in it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: None,
            drawer_type: DrawerType::default(),
            modal_type: DrawerModalType::default(),
            placement: DrawerPlacement::default(),
            size: DrawerSize::default(),
            density: None,
            flush: false,
            separator: false,
            separator_stroke: false,
            open: None,
            default_open: false,
            closable: false,
            title: None,
            navigation: None,
            title_action: None,
            children: SmallVec::new(),
            actions: SmallVec::new(),
            within: None,
            on_open_change: None,
            accessibility_label: None,
            takes_focus: true,
            style: StyleRefinement::default(),
        }
    }

    /// Whether an overlay drawer moves focus into itself when it opens. The
    /// default is `true`, as Fluent's overlay drawer does.
    ///
    /// Turn it off for a drawer opened to show something while the person
    /// goes on working where they are: the matches of a search being typed
    /// into a field outside the drawer. Focus then stays where it was, and
    /// what has it decides what Escape does there; a press on the backdrop
    /// still asks the drawer to close, Escape does once focus is inside it,
    /// and Tab reaches it as it reaches anything else. When it closes, focus
    /// that is still outside it stays there.
    pub fn takes_focus(mut self, takes_focus: bool) -> Self {
        self.takes_focus = takes_focus;
        self
    }

    /// Keeps what the drawer remembers about focus in `state`, which the
    /// caller owns.
    ///
    /// An inline drawer given a state manages focus as a non-modal overlay
    /// does. Focus moves to its first control when it opens, unless the
    /// handler that opened it put focus in the drawer itself; it goes back
    /// to what had it when the drawer closes, if it is still the drawer's
    /// to give; and Escape with focus in the drawer asks to close through
    /// `on_open_change`. Without a state an inline drawer manages no focus,
    /// as Fluent's `InlineDrawer` manages none.
    ///
    /// An overlay drawer does all of that with or without one. Without, it
    /// keeps what it remembers by its element id, which lasts while the
    /// drawer is rendered in every frame, open or not. A drawer in a view
    /// that is not always drawn, behind search results that take its place
    /// for example, forgets what had focus before it opened; a state does
    /// not.
    pub fn with_state(mut self, state: &Entity<DrawerState>) -> Self {
        self.state = Some(state.clone());
        self
    }

    /// Whether the drawer floats over the page or is part of its layout.
    pub fn with_type(mut self, drawer_type: DrawerType) -> Self {
        self.drawer_type = drawer_type;
        self
    }

    /// A drawer in the page's own layout.
    pub fn inline(self) -> Self {
        self.with_type(DrawerType::Inline)
    }

    /// A drawer over the page. This is the default.
    pub fn overlay(self) -> Self {
        self.with_type(DrawerType::Overlay)
    }

    /// Whether the drawer floats over the page or is part of its layout.
    pub fn drawer_type(&self) -> DrawerType {
        self.drawer_type
    }

    /// How an overlay drawer treats the page behind it. An inline drawer
    /// ignores this.
    pub fn with_modal_type(mut self, modal_type: DrawerModalType) -> Self {
        self.modal_type = modal_type;
        self
    }

    /// How an overlay drawer treats the page behind it.
    pub fn modal_type(&self) -> DrawerModalType {
        self.modal_type
    }

    /// The edge the drawer is at.
    pub fn with_placement(mut self, placement: DrawerPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// The edge the drawer is at.
    pub fn placement(&self) -> DrawerPlacement {
        self.placement
    }

    /// How far the drawer reaches from its edge. [`Sizable::with_size`] sets
    /// the three sizes [`FluentSize`] has.
    pub fn with_drawer_size(mut self, size: DrawerSize) -> Self {
        self.size = size;
        self
    }

    /// How far the drawer reaches from its edge.
    pub fn drawer_size(&self) -> DrawerSize {
        self.size
    }

    /// Sets how much room the drawer keeps around its header, body and
    /// footer. When unset, the drawer follows the application-wide
    /// [`control_size`](crate::control_size) set with
    /// [`change_control_size`](crate::change_control_size).
    ///
    /// Medium, the default, is Fluent's: 24px, `spacingHorizontalXXL` and
    /// `spacingVerticalXXL`. Small keeps 16px, `spacingHorizontalL` and
    /// `spacingVerticalL`, for a compact layout. Fluent's drawer has one
    /// spacing, so large keeps medium's. [`Sizable::with_size`] sets the
    /// drawer's extent, not this.
    ///
    /// In an application whose own size is small, a drawer at Small also has
    /// a smaller title, `Subtitle2`, and a 24px close button.
    pub fn with_density(mut self, density: FluentSize) -> Self {
        self.density = Some(density);
        self
    }

    /// The density set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn density(&self) -> Option<FluentSize> {
        self.density
    }

    /// Lays the body's children out against the drawer's edges, with no
    /// padding around them: for content that keeps its own, as the
    /// navigation `AppFrame` folds into a drawer does, or a compact bottom
    /// sheet whose inner toolbar and list should reach every edge. The default
    /// is `false`.
    ///
    /// The drawer body is a scrolling block sized to the drawer surface, so a
    /// child that should fill the drawer and host its own scrolling list gives
    /// itself a definite height with `size_full()` and a flex column with
    /// `flex_1().min_h_0()` on the list:
    ///
    /// ```
    /// use fluent_components::{Drawer, DrawerPlacement, DrawerSize};
    /// use gpui_kit::base::v_flex;
    /// use gpui_kit::{InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px};
    ///
    /// let sheet = Drawer::new("results")
    ///     .with_placement(DrawerPlacement::Bottom)
    ///     .with_drawer_size(DrawerSize::Full)
    ///     .flush(true)
    ///     .open(true)
    ///     .child(
    ///         v_flex()
    ///             .size_full()
    ///             .child(div().flex_none().h(px(32.)))
    ///             .child(div().id("list").flex_1().min_h_0().overflow_y_scroll()),
    ///     );
    /// assert!(sheet.is_flush());
    /// ```
    pub fn flush(mut self, flush: bool) -> Self {
        self.flush = flush;
        self
    }

    /// Whether the body lays its children out flush against the drawer's edges.
    pub fn is_flush(&self) -> bool {
        self.flush
    }

    /// Draws a line along the edge an inline drawer shares with the page.
    /// An overlay drawer has its shadow instead and ignores this.
    pub fn separator(mut self, separator: bool) -> Self {
        self.separator = separator;
        self
    }

    /// Whether an inline drawer draws a line along its edge.
    pub fn has_separator(&self) -> bool {
        self.separator
    }

    /// Whether the separator is drawn in the colour of a stroke,
    /// `colorNeutralStroke2`, which is the line a divider and a
    /// navigation's edge have and shows in every theme.
    ///
    /// Fluent's separator is `colorNeutralBackground3`: a step off the
    /// page in the light and dark themes, and in high contrast the page's
    /// own black, where it cannot be seen. That is the default here too,
    /// because it is the reference. A drawer that must be told from the
    /// page in high contrast asks for the stroke. It is the separator's
    /// colour only: a drawer without [`separator`](Self::separator) draws
    /// none.
    pub fn separator_stroke(mut self, stroke: bool) -> Self {
        self.separator_stroke = stroke;
        self
    }

    /// Whether the separator is drawn in the colour of a stroke.
    pub fn has_separator_stroke(&self) -> bool {
        self.separator_stroke
    }

    /// Controls whether the drawer is shown. The caller then owns the
    /// value, and changes it from [`on_open_change`](Self::on_open_change).
    ///
    /// Rendering the drawer with `open(false)` lets it give focus back
    /// after the close frame. If the open drawer is omitted instead, its
    /// paint guard can still return focus to a surviving opener.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether a drawer that is never given [`open`](Self::open) starts
    /// shown. The default is `false`.
    ///
    /// Such a drawer keeps the value itself, by its element id: it closes
    /// when it asks to (its close button, Escape, a press on a modal's
    /// backdrop) and still reports that through `on_open_change`. Nothing
    /// opens it again, since a drawer has no trigger of its own, so this
    /// is for a panel that starts open and can be put away; a drawer that
    /// comes and goes is controlled with `open`.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Whether the drawer is asked to be shown: what [`open`](Self::open)
    /// set, or else what [`default_open`](Self::default_open) did.
    pub fn is_open(&self) -> bool {
        self.open.unwrap_or(self.default_open)
    }

    /// Sets the heading, which is also the drawer's accessible name unless
    /// [`Drawer::accessibility_label`] gives another.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Puts something in the row above the title: a back button, a toolbar.
    ///
    /// The row is as wide as the header and lays out what it is given as a
    /// block. Fluent's examples give it a Back button at the start and a
    /// toolbar at the end, the toolbar's last button closing the drawer, and
    /// give the title no action; a [`closable`](Self::closable) drawer puts
    /// its close button at the end of this row for the same reason.
    pub fn navigation(mut self, navigation: impl IntoElement) -> Self {
        self.navigation = Some(navigation.into_any_element());
        self
    }

    /// Puts something at the trailing end of the title row, in place of the
    /// close button [`Drawer::closable`] would add, wherever that would be.
    pub fn title_action(mut self, action: impl IntoElement) -> Self {
        self.title_action = Some(action.into_any_element());
        self
    }

    /// Whether the header has a close button, which asks for the drawer to
    /// be closed through `on_open_change`. The default is `false`.
    ///
    /// The button is at the end of the title row, as Fluent's examples have
    /// it. A drawer with a [`navigation`](Self::navigation) row has it at
    /// the end of that row instead, which is where Fluent's examples with a
    /// navigation row put it, in a toolbar: the navigation is then laid out
    /// as the first item of a row and no longer as a block, and the row is
    /// as tall as a toolbar, 40px.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Whether the header has a close button.
    pub fn is_closable(&self) -> bool {
        self.closable
    }

    /// Adds a button to the footer, which is laid out from the leading edge
    /// in the order given. Fluent puts the primary action first.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Lays an overlay drawer out over `bounds` of the window instead of all
    /// of it: the area under a title bar, or one pane. The backdrop covers
    /// the same area. This is Fluent's `mountNode`.
    pub fn within(mut self, bounds: Bounds<Pixels>) -> Self {
        self.within = Some(bounds);
        self
    }

    /// Names the drawer for assistive technology, in place of its title.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called with `false` when the drawer would like to close. A drawer
    /// controlled with [`open`](Self::open) does not close itself.
    /// Dismissing it (Escape, its close button, a press on a modal's
    /// backdrop) reports once and consumes the key or press; ignoring the
    /// report keeps it open, and the next dismissal reports again.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for Drawer {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_drawer_size(size.into())
    }
}

impl Styled for Drawer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::ParentElement for Drawer {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// A drawer's resolved presentation.
struct Resolved {
    surface: Hsla,
    foreground: Hsla,
    /// The colour of the edge the drawer shares with the page.
    edge: Hsla,
    overlay: Hsla,
    stroke: Pixels,
    /// The header's and the footer's inline padding, and the body's.
    inset_x: Pixels,
    header_top: Pixels,
    header_bottom: Pixels,
    header_gap: Pixels,
    /// How far the navigation row reaches out of the header's padding.
    navigation_outset_x: Pixels,
    navigation_outset_y: Pixels,
    /// The room a toolbar keeps around its buttons, which the close button
    /// at the end of the navigation row is given.
    navigation_action_inset_x: Pixels,
    navigation_action_inset_y: Pixels,
    title_gap: Pixels,
    /// How far the title's action reaches into the header's padding.
    action_outset: Pixels,
    /// The body's padding at an end it has no header or footer at.
    body_end: Pixels,
    footer_top: Pixels,
    footer_bottom: Pixels,
    footer_gap: Pixels,
    shadow: Vec<gpui_kit::BoxShadow>,
    text_size: Pixels,
    line_height: Pixels,
    font_family: SharedString,
    font_features: FontFeatures,
}

impl Resolved {
    fn new(theme: &FluentTheme, separator: bool, stroke: bool, density: FluentSize) -> Self {
        let c = &theme.colors;
        let body = TextRole::Body1.token(theme);
        // The room around the header, the body and the footer: Fluent's
        // XXL, or L in the small density.
        let (inset_x, inset_y) = match density {
            FluentSize::Small => (theme.spacing.horizontal.l, theme.spacing.vertical.l),
            _ => (theme.spacing.horizontal.xxl, theme.spacing.vertical.xxl),
        };
        Self {
            surface: c.neutral_background_1,
            foreground: c.neutral_foreground_1,
            // The edge is always there, so a drawer is the same width with
            // and without a separator. Fluent's separator is a background
            // colour, which high contrast paints in the page's own black;
            // a caller that needs the line there asks for a stroke.
            edge: match (separator, stroke) {
                (true, true) => c.neutral_stroke_2,
                (true, false) => c.neutral_background_3,
                (false, _) => c.transparent_stroke,
            },
            overlay: c.background_overlay,
            stroke: theme.stroke.thin,
            inset_x,
            header_top: inset_y,
            header_bottom: theme.spacing.vertical.s,
            header_gap: theme.spacing.horizontal.s,
            navigation_outset_x: theme.spacing.horizontal.l,
            navigation_outset_y: theme.spacing.vertical.s,
            // Fluent's Toolbar: `padding: 4px 8px`.
            navigation_action_inset_x: theme.spacing.horizontal.s,
            navigation_action_inset_y: theme.spacing.vertical.xs,
            title_gap: theme.spacing.horizontal.s,
            action_outset: theme.spacing.horizontal.s,
            // Fluent: `calc(spacingHorizontalXXL + 1px)`.
            body_end: inset_x + theme.stroke.thin,
            footer_top: theme.spacing.vertical.l,
            footer_bottom: inset_y,
            footer_gap: theme.spacing.horizontal.s,
            shadow: theme.shadows.shadow_64.clone(),
            text_size: body.size,
            line_height: body.line_height,
            font_family: theme.font_family.clone(),
            font_features: theme.font_features.clone(),
        }
    }
}

/// What a drawer keeps between renders to move focus in and back out.
///
/// An overlay drawer makes one for itself, by its element id. A caller
/// makes one with `cx.new(|cx| DrawerState::new(cx))` and gives it to
/// [`Drawer::with_state`] for an inline drawer that manages focus, or for
/// any drawer that is not rendered in every frame.
pub struct DrawerState {
    /// The root of the drawer's focus: Base's trap for a modal drawer, the
    /// surface for the others.
    handle: FocusHandle,
    /// Whether the drawer was open the last time it rendered.
    was_open: bool,
    /// What had focus when the drawer opened.
    restore: Option<crate::dialog::SavedFocus>,
    /// What had focus the last time the drawer rendered closed.
    outside: Option<crate::dialog::SavedFocus>,
    /// Whether [`focus`](Self::focus) asked for focus to move to the
    /// drawer's first control once the drawer is drawn.
    pending: bool,
    entering: bool,
}

impl DrawerState {
    /// The state of a drawer that has not been drawn yet.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            handle: cx.focus_handle(),
            was_open: false,
            restore: None,
            outside: None,
            pending: false,
            entering: false,
        }
    }

    /// Moves focus into the drawer: to its first control, once the drawer
    /// is drawn. It is for a caller that changes what an open drawer shows
    /// and wants the keyboard there again; a drawer that opens moves focus
    /// in by itself.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = true;
        window.refresh();
        cx.notify();
    }
}

/// The root of the drawer's focus. It contains the focused element while
/// focus is on anything in the drawer.
impl Focusable for DrawerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.handle.clone()
    }
}

/// Moves focus from a drawer's root to its first control, in the frame the
/// drawer was drawn in.
pub(crate) fn focus_first(root: &FocusHandle, window: &mut Window, cx: &mut App) {
    // The root is not a tab stop, so the stop after it is the first inside,
    // unless the drawer has none, when the search wraps to the page and
    // focus is put back.
    root.focus(window, cx);
    window.focus_next(cx);
    if !root.contains_focused(window, cx) {
        root.focus(window, cx);
    }
}

/// Prepaint runs only for a visible surface, once its host has already
/// checked accessibility focus. Wait for the new tab order before moving
/// off the root, and respect any intervening focus choice.
fn drawer_paint_tracker(
    state: Entity<DrawerState>,
    overlay: bool,
    modal: bool,
    takes_focus: bool,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let before = window.focused(cx);
    let paint = state.clone();
    canvas(
        move |_, window, cx| {
            let focus = state.read(cx);
            let entering = focus.entering;
            let requested = focus.pending;
            if !entering && !requested {
                return;
            }
            let root = focus.handle.clone();
            // A may render closed after B was built. Its return target is
            // available by prepaint even in that order.
            let inherited = focus_validation::pending_close_restore(window, cx);
            let replacing = inherited.is_some();
            state.update(cx, |focus, _| {
                focus.entering = false;
                focus.pending = false;
                if entering && let Some(restore) = inherited {
                    focus.restore = restore;
                }
            });
            // Asked here, where the layer is the drawer's own. The drawer is
            // built in the layer around it.
            let layer = crate::layer::current();
            if crate::dialog::is_layer_blocked_by_modal(layer, window, cx)
                || (!requested && overlay && !takes_focus)
            {
                return;
            }
            let closing = focus_validation::has_pending_close_validation(
                window.window_handle().window_id(),
                cx,
            );
            if !modal
                && !requested
                && !replacing
                && focus_validation::preserve_close_choice(window, cx)
            {
                // The handler chose a target. The validator checks it once drawn.
                return;
            }
            if overlay || requested || replacing || closing {
                root.focus(window, cx);
                window.defer(cx, move |window, cx| {
                    if root.is_rendered(window) && root.is_focused(window) {
                        focus_first(&root, window, cx);
                        // With no tab stops in the window, focus_next never
                        // leaves the root to trigger a redraw after prepaint.
                        // A modal drawer without controls still has no focused
                        // accessible node. Its sheet host holds focus.
                        if root.is_focused(window) {
                            window.refresh();
                        }
                    }
                });
            } else {
                // A page handler may have put focus directly in an opening
                // inline drawer. Only the new tree knows whether it did.
                window.defer(cx, move |window, cx| {
                    if !root.is_rendered(window) {
                        return;
                    }
                    if root.contains_focused(window, cx) {
                        state.update(cx, |focus, cx| {
                            // The guard was installed before we could tell
                            // that the handler had focused a drawer child.
                            focus.restore = focus.outside.take();
                            if let Some(guard) = SurfaceGuard::current(&root, window, cx) {
                                guard.set_opener(focus.restore.as_ref());
                            }
                        });
                        if !root.is_focused(window) {
                            return;
                        }
                    } else if window.focused(cx) != before {
                        return;
                    }
                    focus_first(&root, window, cx);
                });
            }
        },
        move |_, _, window, cx| {
            let kind = if modal && takes_focus {
                SurfaceKind::ModalDrawer
            } else {
                SurfaceKind::Drawer
            };
            let focus = paint.read(cx);
            let opener = focus.restore.as_ref().map(|saved| saved.opener.downgrade());
            let root = focus.handle.clone();
            SurfaceGuard::paint(&root, kind, opener, window, cx);
            if !crate::menu::has_fluent_root(window, cx) {
                focus_validation::on_focus_validation_paint(window, cx);
            }
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

impl Drawer {
    fn manage_focus(
        &self,
        open: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Entity<DrawerState>> {
        let state = match &self.state {
            Some(state) => state.clone(),
            None if self.drawer_type == DrawerType::Overlay => {
                window.use_keyed_state(self.id.clone(), cx, |_, cx| DrawerState::new(cx))
            }
            None => return None,
        };
        let focus = state.read(cx);
        if focus.was_open == open {
            if !open
                && focus.outside.as_ref().map(|saved| &saved.opener) != window.focused(cx).as_ref()
            {
                let outside = crate::dialog::SavedFocus::capture(window, cx);
                state.update(cx, |focus, _| focus.outside = outside);
            }
            return Some(state);
        }
        crate::menu::ensure_rootless_observer(window, cx);
        focus_validation::mark_window_live(window.window_handle().window_id(), cx);
        state.update(cx, |focus, cx| {
            focus.was_open = open;
            focus.entering = open;
            if open {
                focus.restore = focus_validation::pending_close_restore(window, cx)
                    .unwrap_or_else(|| crate::dialog::SavedFocus::capture(window, cx));
            } else {
                let dismissed =
                    SurfaceGuard::current(&focus.handle, window, cx).is_some_and(|guard| {
                        guard.disarm();
                        guard.dismissed_with_focus.get()
                    });
                let owns_focus = dismissed
                    || window.focused(cx).is_none()
                    || focus.handle.contains_focused(window, cx)
                    || focus_validation::pending_close_owns_focus(window, cx);
                focus.pending = false;
                crate::dialog::resolve_overlay_close_focus(
                    focus.restore.take(),
                    &focus.handle,
                    owns_focus,
                    window,
                    cx,
                );
            }
        });
        Some(state)
    }

    /// The header: the navigation row over the title row.
    ///
    /// `navigation_action` goes at the end of the navigation row, which is
    /// then a row with the navigation at its start, laid out as Fluent's
    /// examples lay theirs out: `display: flex; justify-content:
    /// space-between`, the action in the box a `Toolbar` gives its buttons.
    fn header(
        style: &Resolved,
        navigation: Option<AnyElement>,
        navigation_action: Option<AnyElement>,
        title: Option<SharedString>,
        action: Option<AnyElement>,
        density: FluentSize,
        cx: &App,
    ) -> Option<AnyElement> {
        if navigation.is_none() && title.is_none() && action.is_none() {
            return None;
        }
        let rtl = LayoutDirection::global(cx).is_rtl();
        let has_title_row = title.is_some() || action.is_some();
        let title_role = if is_compact(density, cx) {
            TextRole::Subtitle2
        } else {
            TextRole::Subtitle1
        };
        Some(
            v_flex()
                .id(part::HEADER)
                .test_support()
                .flex_none()
                .w_full()
                .pt(style.header_top)
                .px(style.inset_x)
                .pb(style.header_bottom)
                .gap(style.header_gap)
                .when_some(navigation, |this, navigation| {
                    // The row reaches out of the header's padding, so a
                    // subtle button's glyph lines up with the heading under
                    // it and not the button's box.
                    let row = div()
                        .id(part::NAVIGATION)
                        .test_support()
                        .mx(-style.navigation_outset_x)
                        .my(-style.navigation_outset_y);
                    this.child(match navigation_action {
                        Some(action) => row
                            .flex_row_dir(cx)
                            .justify_between()
                            .child(navigation)
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .px(style.navigation_action_inset_x)
                                    .py(style.navigation_action_inset_y)
                                    .child(action),
                            ),
                        None => row.child(navigation),
                    })
                })
                .when(has_title_row, |this| {
                    this.child(
                        div()
                            .flex_row_dir(cx)
                            .id(part::TITLE)
                            .test_support()
                            .justify_between()
                            .items_center()
                            .gap(style.title_gap)
                            .when_some(title, |this, title| {
                                this.child(
                                    Text::new(title)
                                        .presentational(true)
                                        .with_id(part::HEADING)
                                        .with_role(title_role),
                                )
                            })
                            .when_some(action, |this, action| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .when(rtl, |this| this.mr_auto())
                                        .when(!rtl, |this| this.ml_auto())
                                        .me(-style.action_outset, cx)
                                        .child(action),
                                )
                            }),
                    )
                })
                .into_any_element(),
        )
    }
}

/// The name of the group a [`Button`] makes of itself, which its glyph
/// follows a press through.
const BUTTON_GROUP: &str = "fluent-button";

/// The Close button of a closable drawer, beside its title or at the end of
/// its navigation row: a subtle button that holds the dismiss glyph alone.
///
/// The glyph is the 24px drawing, scaled into a medium button's 20px icon
/// slot, which is what Fluent's Drawer stories pass (`Dismiss24Regular`):
/// its strokes come out heavier than the 20px drawing's.
///
/// Fluent paints a subtle button's glyph in the brand-tinted neutrals while
/// the pointer is on the button, and `Button` paints it in the label's
/// colour. Until it does as Fluent does, the glyph is a child here, drawn
/// from the button's own pointer answer, and the button is given an
/// icon-only button's box: a square with no inline padding.
///
/// A compact drawer in a compact application closes with a small button and
/// its 12px cross, as every small control there does.
fn close_button(density: FluentSize, theme: &FluentTheme, cx: &App) -> Button {
    let colors = &theme.colors;
    let (hover, pressed) = (
        colors.neutral_foreground_2_brand_hover,
        colors.neutral_foreground_2_brand_pressed,
    );
    let size = if is_compact(density, cx) {
        FluentSize::Small
    } else {
        FluentSize::Medium
    };
    let slot = IconSlot::of(size, cx);
    let icon = dismiss_icon(IconName::Dismiss24, size, cx);
    let edge = size.control_height();
    Button::new(part::CLOSE)
        .with_appearance(ButtonAppearance::Subtle)
        .with_size(size)
        .accessibility_label(TextOverrides::current(cx).label(Msg::Close, "Close"))
        .w(edge)
        .min_w(edge)
        .px(px(0.))
        .hover_child({
            let rest = colors.neutral_foreground_2;
            move |hovered| {
                Icon::new(icon)
                    .into_svg(slot, if hovered { hover } else { rest })
                    .id("glyph")
                    .test_support()
                    .group_pressed(BUTTON_GROUP, move |style| style.text_color(pressed))
                    .into_any_element()
            }
        })
}

impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let overlay = self.drawer_type == DrawerType::Overlay;
        // A drawer nobody controls keeps whether it is open, by its id.
        let own_open = self.open.is_none().then(|| {
            let default_open = self.default_open;
            window.use_keyed_state(
                ElementId::from((self.id.clone(), "fluent-drawer-open")),
                cx,
                move |_, _| default_open,
            )
        });
        let open = match (&own_open, self.open) {
            (Some(own), _) => *own.read(cx),
            (None, open) => open.unwrap_or_default(),
        };
        // Called whether the drawer is open or not: closing is when focus
        // goes back.
        let focus_state = self.manage_focus(open, window, cx);
        if !open {
            return crate::menu::fallback_release_guard(window, cx)
                .unwrap_or_else(|| gpui_kit::Empty.into_any_element());
        }
        let focus_handle = focus_state.as_ref().map(|state| state.focus_handle(cx));
        let tracker = focus_state.clone().map(|state| {
            drawer_paint_tracker(
                state,
                overlay,
                overlay && self.modal_type != DrawerModalType::NonModal,
                self.takes_focus,
                window,
                cx,
            )
        });
        // How far the body is scrolled, kept by the drawer's element id.
        let scroll = window
            .use_keyed_state(
                ElementId::from((self.id.clone(), "fluent-drawer-scroll")),
                cx,
                |_, _| ScrollHandle::new(),
            )
            .read(cx)
            .clone();

        let density = crate::size::resolve_control_size(self.density, cx);
        let theme = cx.fluent();
        let style = Resolved::new(
            theme,
            self.separator && !overlay,
            self.separator_stroke,
            density,
        );
        let entrance = self.size.entrance(theme);
        let curve = theme.curve.decelerate_max;
        let reduce_motion = cx.reduce_motion();
        let name = self.accessibility_label.clone().or(self.title.clone());
        let on_open_change = self.on_open_change.clone();
        // Whether a dismissal does anything: closes a drawer that keeps its
        // own value, or tells the caller.
        let answers = own_open.is_some() || on_open_change.is_some();
        let close: Dismiss = Rc::new(move |window, cx| {
            if let Some(own) = &own_open {
                own.update(cx, |open, cx| {
                    *open = false;
                    cx.notify();
                });
            }
            if let Some(handler) = &on_open_change {
                let Some(state) = &focus_state else {
                    return handler(&false, window, cx);
                };
                let focus = state.read(cx);
                let before = window.focused(cx);
                let owns = before.is_none()
                    || focus.handle.contains_focused(window, cx)
                    || focus_validation::pending_close_owns_focus(window, cx);
                let root = focus.handle.clone();
                crate::dialog::with_sync_handoff(
                    owns.then(|| focus.restore.clone()),
                    window,
                    cx,
                    |window, cx| handler(&false, window, cx),
                );
                if (owns || before != window.focused(cx))
                    && let Some(guard) = SurfaceGuard::current(&root, window, cx)
                {
                    guard.dismissed_with_focus.set(true);
                }
            }
        });

        // The area an overlay drawer is laid out over. A client-decorated
        // window keeps a margin around its surface for the shadow, which the
        // drawer must stay out of, as a dialog does.
        let region = self.within.unwrap_or_else(|| {
            let insets = window_content_insets(window);
            let viewport = window.viewport_size();
            Bounds::new(
                point(insets.left, insets.top),
                size(
                    viewport.width - insets.left - insets.right,
                    viewport.height - insets.top - insets.bottom,
                ),
            )
        });

        // A title action stands in for the close button, wherever that
        // would be.
        let close_button = (self.closable && self.title_action.is_none()).then(|| {
            let close = close.clone();
            close_button(density, theme, cx)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    close(window, cx);
                })
                .into_any_element()
        });
        // With a navigation row the close button ends that row, and the
        // title has no action: Fluent's examples never give a drawer both.
        let (navigation_action, action) = if self.navigation.is_some() {
            (close_button, self.title_action)
        } else {
            (None, self.title_action.or(close_button))
        };
        let header = Self::header(
            &style,
            self.navigation,
            navigation_action,
            self.title,
            action,
            density,
            cx,
        );
        let rtl = LayoutDirection::global(cx).is_rtl();
        let has_header = header.is_some();
        let has_footer = !self.actions.is_empty();
        let has_body = !self.children.is_empty();

        let position = self.placement;
        let extent = self.size.extent();
        let surface = v_flex()
            .id(part::SURFACE)
            .test_support()
            .overflow_hidden()
            .bg(style.surface)
            .text_color(style.foreground)
            .text_size(style.text_size)
            .line_height(style.line_height)
            .font_family(style.font_family.clone())
            .font_features(style.font_features.clone())
            .border_color(style.edge)
            .map(|this| match position {
                DrawerPlacement::Start => this.border_e(style.stroke, cx),
                DrawerPlacement::End => this.border_s(style.stroke, cx),
                // An inline bottom drawer draws a top edge when `separator` is
                // on; an overlay bottom drawer draws one only where its
                // `transparent_stroke` edge is visible (High Contrast, where
                // `shadow_64` is black on black), leaving Light and Dark
                // geometry unchanged.
                DrawerPlacement::Bottom
                    if (!overlay && self.separator) || (overlay && style.edge.a > 0.) =>
                {
                    this.border_t(style.stroke)
                }
                DrawerPlacement::Bottom => this,
            })
            .map(|this| match (position, extent) {
                (DrawerPlacement::Bottom, Some(extent)) => this.w_full().h(extent),
                (DrawerPlacement::Bottom, None) => this.size_full(),
                (_, Some(extent)) => this.w(extent),
                (_, None) => this.w_full(),
            })
            // Never larger than what it is in: the window, or the layout.
            .max_w(relative(1.))
            .max_h(relative(1.))
            .children(tracker)
            .children(header)
            .when(has_body || !has_footer, |this| {
                this.child(
                    div()
                        .id(part::BODY)
                        .test_support()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .when(!self.flush, |this| {
                            this.px(style.inset_x)
                                .when(!has_header, |this| this.pt(style.body_end))
                                .when(!has_footer, |this| this.pb(style.body_end))
                        })
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .map(|region| crate::layout::reveal_tab_focus(region, &scroll))
                        .children(self.children.into_iter().map(crate::layout::TabFocusPart)),
                )
                // Over the body's end edge, and drawn only while the body
                // holds more than fits. Always then: what a drawer looks
                // like does not depend on when it was scrolled.
                .child(
                    Scrollbar::vertical(&scroll)
                        .id(part::SCROLLBAR)
                        .mode(ScrollbarMode::Always)
                        .placement(if rtl {
                            ScrollbarPlacement::BottomLeft
                        } else {
                            ScrollbarPlacement::BottomRight
                        })
                        .styles(crate::paint::scrollbar_styles(cx)),
                )
            })
            .when(has_footer, |this| {
                this.child(
                    div()
                        .flex_row_dir(cx)
                        .id(part::FOOTER)
                        .test_support()
                        .flex_none()
                        .w_full()
                        .pt(style.footer_top)
                        .px(style.inset_x)
                        .pb(style.footer_bottom)
                        .gap(style.footer_gap)
                        .items_center()
                        .children(self.actions),
                )
            })
            .on_key_down(crate::dialog::block_default_action_bubble);

        if !overlay {
            // Inline: a box in the page's layout. A side drawer is as tall
            // as the row it is in, which is the row's to say.
            return surface
                .relative()
                .flex_none()
                .when_some(name, |this, name| this.role(Role::Group).aria_label(name))
                .when(focus_handle.is_none(), crate::row::block_popup_row_keys)
                .when_some(focus_handle, |this, handle| {
                    // One that manages focus answers Escape from inside
                    // itself, as a non-modal overlay does.
                    let close = close.clone();
                    this.key_context(CONTEXT)
                        .track_focus(&handle)
                        .on_action(move |_: &Cancel, window, cx| close(window, cx))
                })
                .refine_style(&self.style)
                .into_any_element();
        }
        let Some(focus_handle) = focus_handle else {
            unreachable!("an overlay drawer always has a root of focus");
        };

        let modal = self.modal_type != DrawerModalType::NonModal;
        let surface = surface
            .absolute()
            .map(|this| match position {
                DrawerPlacement::Start => this.top_0().bottom_0().inset_s(px(0.), cx),
                DrawerPlacement::End => this.top_0().bottom_0().inset_e(px(0.), cx),
                DrawerPlacement::Bottom => this.bottom_0().left_0(),
            })
            .shadow(style.shadow.clone())
            // A press on the drawer is not a press on what is behind it.
            .occlude()
            .role(match self.modal_type {
                DrawerModalType::Alert => Role::AlertDialog,
                DrawerModalType::Modal | DrawerModalType::NonModal => Role::Dialog,
            })
            .when_some(name, |this, name| this.aria_label(name))
            .when(modal, |this| {
                this.a11y_synthetic_children(|builder| builder.parent_node().set_modal())
            })
            .when(!modal, |this| {
                // Base's sheet does this for a modal drawer.
                let close = close.clone();
                this.key_context(CONTEXT)
                    .track_focus(&focus_handle)
                    .on_action(move |_: &Cancel, window, cx| close(window, cx))
            })
            .refine_style(&self.style);

        // How far the drawer slides in from: its own extent along the edge's
        // axis, which for one that fills is the region's.
        let travel = match position {
            DrawerPlacement::Bottom => extent.unwrap_or(region.size.height),
            DrawerPlacement::Start | DrawerPlacement::End => extent.unwrap_or(region.size.width),
        };
        let surface = if reduce_motion {
            surface.into_any_element()
        } else {
            // Fluent slides the drawer in from past its edge while it fades
            // in, on `curveDecelerateMax`.
            let ease = cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2);
            surface
                .with_animation(
                    "fluent-drawer-entrance",
                    Animation::new(entrance).with_easing(ease),
                    move |surface, delta| {
                        let offset = -travel * (1. - delta);
                        match position {
                            DrawerPlacement::Start if rtl => surface.right(offset),
                            DrawerPlacement::Start => surface.left(offset),
                            DrawerPlacement::End if rtl => surface.left(offset),
                            DrawerPlacement::End => surface.right(offset),
                            DrawerPlacement::Bottom => surface.bottom(offset),
                        }
                        .opacity(delta)
                    },
                )
                .into_any_element()
        };

        let inside_overlay = crate::layer::in_overlay();
        let priority = crate::layer::drawer();
        // An inline drawer, above, is part of the page and has none.
        let reach = if modal && self.takes_focus {
            AccessKeyReach::Modal
        } else {
            AccessKeyReach::WhileFocused
        };
        let root = focus_handle.clone();

        if modal {
            let backdrop = div()
                .id(part::BACKDROP)
                .test_support()
                .absolute()
                .inset_0()
                .bg(style.overlay);
            let backdrop = if reduce_motion {
                backdrop.into_any_element()
            } else {
                // The backdrop fades in over the same time, linearly.
                backdrop
                    .with_animation(
                        "fluent-drawer-backdrop-entrance",
                        Animation::new(entrance),
                        |backdrop, delta| backdrop.opacity(delta),
                    )
                    .into_any_element()
            };
            let host = Sheet::new(cx)
                .focus_handle(focus_handle)
                // An alert must be answered: its backdrop takes the press
                // and does nothing with it.
                .overlay_closable(self.modal_type == DrawerModalType::Modal)
                .on_close(move |_, window, cx| {
                    // Base's `Sheet` calls `cx.propagate()` before invoking
                    // `on_close` on `Cancel`: a drawer that answers the key
                    // stops it here. One press then reports once, and an
                    // enclosing `Cancel` binding does not also see it. One
                    // that has nobody to tell leaves the key to what is
                    // around it, unless that is a dialog or another overlay,
                    // which must not close under it.
                    if answers || inside_overlay {
                        cx.stop_propagation();
                    }
                    close(window, cx);
                })
                .overlay(backdrop)
                .surface(surface)
                .left(region.origin.x)
                .top(region.origin.y)
                .w(region.size.width)
                .h(region.size.height);
            // Wrap the whole sheet in `in_layer(priority, ..)` so children see
            // `layer::current() == priority` and a modal above this layer
            // blocks pointer hitboxes on both backdrop and surface.
            let host = in_layer(priority, host).with_access_keys(&root, reach);
            return deferred(host).with_priority(priority).into_any_element();
        }

        let host = in_layer(
            priority,
            anchored().position(point(px(0.), px(0.))).child(
                // The host takes no input: the page beside the drawer stays
                // in use.
                div()
                    .absolute()
                    .left(region.origin.x)
                    .top(region.origin.y)
                    .w(region.size.width)
                    .h(region.size.height)
                    .child(surface),
            ),
        );
        deferred(host.with_access_keys(&root, reach))
            .with_priority(priority)
            .into_any_element()
    }
}
