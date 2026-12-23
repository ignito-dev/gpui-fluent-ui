//! The dock: splits and tab groups an application's user can rearrange.
//!
//! Restyled from upstream, not rebuilt. The layout tree, the reconcile into
//! tab groups, dragging a tab onto another group or beside it, resizing a
//! split or a dock, zooming, and saving and loading a layout are all
//! [`gpui_kit::base::dock`]. Base paints none of it: it asks a renderer for
//! every frame, tab bar, divider and drop indicator. [`DockSkin`] is that
//! renderer in Fluent's look, read from the theme each frame, and it is the
//! whole of what this module adds besides a title for a panel.
//!
//! ```ignore
//! use gpui_fluent_ui::component::dock::{self, DockArea, DockLayout, DockPlacement};
//! use gpui_fluent_ui::px;
//!
//! // In a view's constructor, with `window` and `cx: &mut Context<Workspace>`:
//! let area = cx.new(|cx| dock::dock_area("workspace", Some(1), window, cx));
//! area.update(cx, |area, cx| {
//!     area.set_center(
//!         DockLayout::h_split()
//!             .child(
//!                 DockLayout::tabs().panel_view(dock::panel(library), cx),
//!                 Some(px(240.)),
//!             )
//!             .child(
//!                 DockLayout::tabs()
//!                     .panel_view(dock::panel(budget), cx)
//!                     .panel_view(dock::panel(photos), cx),
//!                 None,
//!             ),
//!         window,
//!         cx,
//!     );
//!     area.set_dock(
//!         DockPlacement::Bottom,
//!         DockLayout::tabs().panel_view(dock::panel(activity), cx),
//!         window,
//!         cx,
//!     );
//! });
//!
//! // In `render`: the area is a view.
//! div().size_full().child(area.clone())
//! ```
//!
//! A panel is an entity that implements Base's [`Panel`], which is behaviour
//! only and has no title. [`DockPanel`] adds the title and optional icons, and
//! [`panel`] wraps the entity in the handle the skin reads them from. A
//! panel handed to the layout without that handle, through
//! [`DockLayout::panel`] or [`DockArea::add_panel`], still docks, drags and
//! persists: its tab shows its [`Panel::panel_name`].

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{
    HandleEdge, LayoutDirection, ResizeHandleContext, ResizeHandleState, TestSupportExt as _,
    resize_handle,
};
use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Axis, Bounds, Context, Div, Element, ElementId,
    Empty, Entity, FocusHandle, GlobalElementId, InspectorElementId, InteractiveElement as _,
    IntoElement, LayoutId, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels,
    Render, Role, SharedString, Stateful, StatefulInteractiveElement as _, Style, StyleRefinement,
    Styled as _, WeakEntity, Window, canvas, div, prelude::FluentBuilder as _, px,
};

pub use gpui_kit::base::Placement;
pub use gpui_kit::base::dock::{
    AnyDrag, DockArea, DockAreaRenderer, DockAreaState, DockContext, DockEvent, DockLayout,
    DockPlacement, DockState, DragPanel, DropIndicator, DropTarget, InsertTarget, NodeId, Panel,
    PanelBuildContext, PanelEvent, PanelId, PanelInfo, PanelRegistry, PanelState, PanelView,
    TabGroup, TabGroupContext, TabGroupRenderer, register_panel,
};

use crate::documenttabs::{DocumentTab, DocumentTabs, DocumentTabsAppearance, DocumentTabsState};
use crate::icon::IconSlot;
use crate::{Button, FluentSize, Icon, MenuList, Sizable, Tooltip, TooltipRelationship};

/// The element ids of the dock's parts.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at. A part that belongs to a panel is
/// keyed by the panel's id, `(part::TAB, panel_id.as_u64())`, and one that
/// belongs to a tab group by the group's node id.
pub mod part {
    /// The whole area: the frame Base lays the docks and the centre out in.
    pub const AREA: &str = "dock-area";
    /// A tab group's strip of tabs, keyed by the group's node id.
    pub const TAB_BAR: &str = "dock-tab-bar";
    /// One tab, keyed by its panel's id.
    pub const TAB: &str = "dock-tab";
    /// The line under the selected tab, keyed by its panel's id.
    pub const INDICATOR: &str = "dock-tab-indicator";
    /// A tab's close button, keyed by its panel's id.
    pub const CLOSE: &str = "dock-tab-close";
    /// A group's maximize or restore button, keyed by the group's node id.
    pub const ZOOM: &str = "dock-zoom";
    /// The region a group shows its panel in, keyed by the group's node id.
    pub const PANEL: &str = "dock-panel";
    /// The outline of where a dragged panel would land.
    pub const DROP_INDICATOR: &str = "dock-drop-indicator";
    /// The painted line of a divider: between two slots of a split, or along
    /// a dock's inner edge.
    pub const DIVIDER: &str = "dock-divider";
}

/// The glyph edge inside the 24px zoom button: Fluent's 16px icon size.
const ZOOM_ICON_EDGE: Pixels = crate::tag::GLYPH_SMALL;
/// Maximum width of the lifted drag preview, matching `DocumentTabs`'s tab max width.
const DRAG_PREVIEW_MAX_WIDTH: Pixels = px(240.);

/// What a panel shows of itself in the dock's chrome.
///
/// Base's [`Panel`] is behaviour: a name to persist under, whether it may be
/// closed or zoomed, what it is told as it moves. This adds the presentation
/// a tab needs. Implement both, and hand the entity to the layout through
/// [`panel`].
pub trait DockPanel: Panel {
    /// The tab's label, and the panel's accessible name.
    fn title(&self, cx: &App) -> SharedString;

    /// The glyph before the label, if the panel has one.
    fn icon(&self, _cx: &App) -> Option<Icon> {
        None
    }

    /// The glyph shown while this panel's tab is selected, usually the filled
    /// variant of [`icon`](Self::icon). Falls back to [`icon`](Self::icon)
    /// when `None`.
    fn selected_icon(&self, _cx: &App) -> Option<Icon> {
        None
    }

    /// Whether the panel has unsaved changes. The tab says so in its accessible
    /// description and in the all-tabs menu, and shows no dot. To show them on
    /// the tab, return a dot from [`status_icon`](Self::status_icon) in place
    /// of this.
    fn modified(&self, _cx: &App) -> bool {
        false
    }

    /// The glyph after the label, for a state of the panel such as read-only,
    /// and what it says in words. The words join the tab's accessible
    /// description and its entry in the all-tabs menu.
    ///
    /// It is drawn as [`DocumentTab::status_icon`] draws it: 16×16, in the
    /// colour of the tab's icon unless it has one of its own, which high
    /// contrast leaves out. As with everything here, call `cx.notify()` on the
    /// panel when the answer changes.
    fn status_icon(&self, _cx: &App) -> Option<(Icon, SharedString)> {
        None
    }

    /// Menu entries for this tab. An empty list leaves the menu disabled.
    fn tab_context_menu(&self, _window: &mut Window, _cx: &App) -> MenuList {
        MenuList::new()
    }
}

/// The handle a [`DockPanel`] is held behind.
///
/// Base stores a panel as `Arc<dyn PanelView>`, and a trait object cannot be
/// turned back into a richer one. A concrete type can be recovered with
/// [`PanelView::as_any`], so this is one: Base's handle with the
/// presentation readers beside it.
struct PanelHandle {
    view: Arc<dyn PanelView>,
    title: Reader<SharedString>,
    icon: Reader<Option<Icon>>,
    selected_icon: Reader<Option<Icon>>,
    modified: Reader<bool>,
    status_icon: Reader<Option<(Icon, SharedString)>>,
    tab_context_menu: Box<PanelMenu>,
}

type PanelMenu = dyn Fn(&mut Window, &App) -> MenuList + Send + Sync;

/// Reads one thing off a panel's entity.
type Reader<T> = Box<dyn Fn(&App) -> T + Send + Sync>;

impl PanelView for PanelHandle {
    fn panel_name(&self, cx: &App) -> &'static str {
        self.view.panel_name(cx)
    }

    fn panel_id(&self, cx: &App) -> PanelId {
        self.view.panel_id(cx)
    }

    fn closable(&self, cx: &App) -> bool {
        self.view.closable(cx)
    }

    fn zoomable(&self, cx: &App) -> bool {
        self.view.zoomable(cx)
    }

    fn visible(&self, cx: &App) -> bool {
        self.view.visible(cx)
    }

    fn set_active(&self, active: bool, window: &mut Window, cx: &mut App) {
        self.view.set_active(active, window, cx);
    }

    fn set_zoomed(&self, zoomed: bool, window: &mut Window, cx: &mut App) {
        self.view.set_zoomed(zoomed, window, cx);
    }

    fn on_added_to(&self, group: WeakEntity<TabGroup>, window: &mut Window, cx: &mut App) {
        self.view.on_added_to(group, window, cx);
    }

    fn on_removed(&self, window: &mut Window, cx: &mut App) {
        self.view.on_removed(window, cx);
    }

    fn view(&self) -> AnyView {
        self.view.view()
    }

    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.view.focus_handle(cx)
    }

    fn dump(&self, cx: &App) -> PanelState {
        self.view.dump(cx)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Wraps a panel entity in the handle the dock reads its title from.
///
/// Pass the result to [`DockLayout::panel_view`] or
/// [`DockArea::add_panel_view`], and return it from a builder given to
/// [`register_panel`] so a loaded layout's panels are titled too.
pub fn panel<P: DockPanel>(entity: Entity<P>) -> Arc<dyn PanelView> {
    let for_title = entity.clone();
    let for_icon = entity.clone();
    let for_selected_icon = entity.clone();
    let for_modified = entity.clone();
    let for_status_icon = entity.clone();
    let for_menu = entity.clone();
    Arc::new(PanelHandle {
        view: Arc::new(entity),
        title: Box::new(move |cx| for_title.read(cx).title(cx)),
        icon: Box::new(move |cx| for_icon.read(cx).icon(cx)),
        selected_icon: Box::new(move |cx| for_selected_icon.read(cx).selected_icon(cx)),
        modified: Box::new(move |cx| for_modified.read(cx).modified(cx)),
        status_icon: Box::new(move |cx| for_status_icon.read(cx).status_icon(cx)),
        tab_context_menu: Box::new(move |window, cx| {
            for_menu.read(cx).tab_context_menu(window, cx)
        }),
    })
}

/// The title the dock shows for `panel`: its [`DockPanel::title`], or its
/// [`Panel::panel_name`] when it was not wrapped with [`panel`].
pub fn panel_title(panel: &Arc<dyn PanelView>, cx: &App) -> SharedString {
    match panel.as_any().downcast_ref::<PanelHandle>() {
        Some(handle) => (handle.title)(cx),
        None => SharedString::from(panel.panel_name(cx)),
    }
}

fn panel_icon(panel: &Arc<dyn PanelView>, cx: &App) -> Option<Icon> {
    panel
        .as_any()
        .downcast_ref::<PanelHandle>()
        .and_then(|handle| (handle.icon)(cx))
}

fn panel_selected_icon(panel: &Arc<dyn PanelView>, cx: &App) -> Option<Icon> {
    panel
        .as_any()
        .downcast_ref::<PanelHandle>()
        .and_then(|handle| (handle.selected_icon)(cx))
}

fn panel_status_icon(panel: &Arc<dyn PanelView>, cx: &App) -> Option<(Icon, SharedString)> {
    panel
        .as_any()
        .downcast_ref::<PanelHandle>()
        .and_then(|handle| (handle.status_icon)(cx))
}

/// A dock area drawn by [`DockSkin`].
///
/// This is [`DockArea::new`] with the Fluent renderer installed; everything
/// else about the area is upstream's, reached through the returned value.
/// Build the [`DockSkin`] yourself to give the dock its own size tier.
pub fn dock_area(
    id: impl Into<SharedString>,
    version: Option<usize>,
    window: &mut Window,
    cx: &mut Context<DockArea>,
) -> DockArea {
    let skin = DockSkin::new(cx.weak_entity());
    DockArea::new(id, version, window, cx).with_renderer(Rc::new(skin))
}

/// What the skin of one area shares between its docks and tab groups.
struct Shared {
    /// The tab strips' own size tier, or `None` for the application's.
    size: Cell<Option<FluentSize>>,
    /// The dock whose edge is being dragged, between the press and the
    /// release.
    resizing: Cell<Option<DockPlacement>>,
}

/// Fluent's appearance for a [`DockArea`]: Base's renderer seam, filled from
/// the theme.
///
/// One skin serves one area, because a dock's resize is tracked between the
/// press on its edge and a release anywhere in the window. [`dock_area`]
/// builds both together.
///
/// The skin's size tier is that of the tab strips and of the tab that follows
/// the pointer in a drag. Without one they follow
/// [`control_size`](crate::control_size). To set one, build the skin yourself
/// and keep a handle to it if the tier can change:
///
/// ```ignore
/// let area = cx.new(|cx| {
///     let skin = Rc::new(DockSkin::new(cx.weak_entity()).small());
///     DockArea::new("workspace", Some(1), window, cx).with_renderer(skin)
/// });
/// ```
pub struct DockSkin {
    area: WeakEntity<DockArea>,
    shared: Rc<Shared>,
}

impl DockSkin {
    /// The skin for one [`DockArea`].
    pub fn new(area: WeakEntity<DockArea>) -> Self {
        Self {
            area,
            shared: Rc::new(Shared {
                size: Cell::new(None),
                resizing: Cell::new(None),
            }),
        }
    }

    /// Explicit size tier set via [`Sizable`] or [`set_size`](Self::set_size),
    /// or `None` when the dock follows [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.shared.size.get()
    }

    /// Changes the size tier of a dock that is already on screen and redraws
    /// it. `None` follows [`control_size`](crate::control_size) again.
    pub fn set_size(&self, size: Option<FluentSize>, cx: &mut App) {
        if self.shared.size.replace(size) == size {
            return;
        }
        // By id, so that this also works while the area is being updated.
        if self.area.upgrade().is_some() {
            cx.notify(self.area.entity_id());
        }
    }
}

impl Sizable for DockSkin {
    fn with_size(self, size: FluentSize) -> Self {
        self.shared.size.set(Some(size));
        self
    }
}

impl DockAreaRenderer for DockSkin {
    fn frame(&self, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        div()
            .id(part::AREA)
            .bg(cx.fluent().colors.neutral_background_2)
    }

    fn split_frame(&self, node: NodeId, _: Axis, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        div()
            .id(("dock-split", node.as_u64()))
            .bg(cx.fluent().colors.neutral_background_2)
    }

    fn render_split_handle(
        &self,
        handle: &ResizeHandleContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        Some(divider_line(handle, cx))
    }

    /// A closed dock keeps nothing: this skin draws no strip to reopen it
    /// from, so reopening is the application's, through
    /// [`DockArea::toggle_dock`].
    fn closed_dock_extent(&self, _: DockPlacement) -> Pixels {
        Pixels::ZERO
    }

    fn render_dock(
        &self,
        dock: &DockContext,
        content: AnyElement,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let placement = dock.placement();
        // One id per placement: the docks render under one stateful ancestor,
        // and a shared id would share the handles' element state.
        let id = match placement {
            DockPlacement::Left => "dock-edge-left",
            DockPlacement::Right => "dock-edge-right",
            DockPlacement::Bottom => "dock-edge-bottom",
            DockPlacement::Center => "dock-edge-center",
        };
        // Base clips a dock to its own box, so the handle sits inside it, on
        // the edge the dock shares with the centre. `HandleEdge` is physical
        // (`Leading` is always left or top), while Base mirrors the dock row
        // in RTL, so resolve the placement physically first.
        let edge = match placement.physical(LayoutDirection::global(cx)) {
            DockPlacement::Left => HandleEdge::Trailing,
            _ => HandleEdge::Leading,
        };
        let shared = self.shared.clone();
        let handle = resize_handle(id, placement.axis())
            .inside(edge)
            .with_appearance(Rc::new(|handle, _, cx| Some(divider_line(handle, cx))))
            .on_drag(ResizeDock, move |drag, _, _, cx| {
                cx.stop_propagation();
                shared.resizing.set(Some(placement));
                cx.new(|_| drag.clone())
            });

        div()
            .flex()
            .size_full()
            .relative()
            .child(content)
            .child(handle)
            .child(DockResizeTracker {
                dock: dock.clone(),
                shared: self.shared.clone(),
            })
            .into_any_element()
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(TabGroupSkin {
            shared: self.shared.clone(),
            tabs: RefCell::default(),
            zoom_focus: RefCell::default(),
        })
    }
}

/// The painted line of a divider, on the seam side of the one-pixel box Base
/// gives it.
///
/// The line is a border and not a fill of that box. The box is what is left
/// of the handle once GPUI has rounded the handle's size and its padding to
/// device pixels, so at 1.1x a split's is two pixels wide and a dock's one.
/// A border is rounded by itself, like every other hairline.
///
/// It is a hairline at rest, darker under the pointer, and the brand stroke
/// while it is held, which is how a Fluent control marks the thing being
/// manipulated.
fn divider_line(handle: &ResizeHandleContext, cx: &App) -> AnyElement {
    let theme = cx.fluent();
    let colors = &theme.colors;
    let color = match handle.state() {
        ResizeHandleState::Idle => colors.neutral_stroke_2,
        ResizeHandleState::Hovered => colors.neutral_stroke_1_hover,
        ResizeHandleState::Pressed | ResizeHandleState::Dragging => colors.compound_brand_stroke,
    };
    let width = theme.stroke.thin;
    let line = div()
        .id(part::DIVIDER)
        .test_support()
        .flex_none()
        .border_color(color);
    // The edges are physical. A trailing-edge handle hugs the dock's far edge,
    // which is clipped to the dock's frame; anchoring it directly to that edge
    // keeps the full border inside the frame when Base's content box rounds
    // narrower than the stroke (such as at 1.65x, 1.7x and 1.9x). A split's
    // handle names no edge: its line starts where the second slot does.
    match (handle.axis(), handle.edge()) {
        (Axis::Horizontal, Some(HandleEdge::Trailing)) => {
            line.absolute().top_0().bottom_0().right_0().border_r(width)
        }
        (Axis::Horizontal, _) => line.size_full().border_l(width),
        (Axis::Vertical, Some(HandleEdge::Trailing)) => line
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .border_b(width),
        (Axis::Vertical, _) => line.size_full().border_t(width),
    }
    .into_any_element()
}

/// What a dock's edge drags. It draws nothing: the edge is the affordance.
#[derive(Clone)]
struct ResizeDock;

impl Render for ResizeDock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Turns the window's pointer moves into a dock's resize.
///
/// A resize follows the pointer wherever it goes in the window, not only over
/// the edge, and a window-level listener can only be registered while
/// painting. This element paints nothing and exists for that.
struct DockResizeTracker {
    dock: DockContext,
    shared: Rc<Shared>,
}

impl Element for DockResizeTracker {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (window.request_layout(Style::default(), None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        _: &mut App,
    ) {
        let placement = self.dock.placement();
        let finish_resize =
            |dock: &DockContext, shared: &Shared, window: &mut Window, cx: &mut App| {
                shared.resizing.set(None);
                dock.end_resize(window, cx);
            };

        window.on_mouse_event({
            let dock = self.dock.clone();
            let shared = self.shared.clone();
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase.bubble() && shared.resizing.get() == Some(placement) {
                    if event.pressed_button == Some(MouseButton::Left) {
                        dock.resize_to(event.position, window, cx);
                    } else {
                        finish_resize(&dock, &shared, window, cx);
                    }
                }
            }
        });

        window.on_mouse_event({
            let dock = self.dock.clone();
            let shared = self.shared.clone();
            move |_: &MouseUpEvent, phase, window, cx| {
                if phase.capture() && shared.resizing.get() == Some(placement) {
                    finish_resize(&dock, &shared, window, cx);
                }
            }
        });
    }
}

fn tab_value(id: PanelId) -> SharedString {
    id.as_u64().to_string().into()
}

/// Fluent's appearance for one tab group. Base builds one per group, so what
/// it holds is that group's own, besides what the area shares.
struct TabGroupSkin {
    shared: Rc<Shared>,
    tabs: RefCell<Option<Entity<DocumentTabsState>>>,
    /// The zoom button's focus handle. Base draws a zoomed group under the
    /// area and not under its split, where a handle the button kept under
    /// its own element would be another one: the focus would stay on a
    /// button that is gone, and Tab would have nowhere to go from.
    zoom_focus: RefCell<Option<FocusHandle>>,
}

impl TabGroupSkin {
    fn zoom_focus_handle(&self, cx: &mut App) -> FocusHandle {
        self.zoom_focus
            .borrow_mut()
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    }
}

impl TabGroupRenderer for TabGroupSkin {
    fn frame(&self, _: &TabGroupContext, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        div()
            .id("dock-group")
            .bg(cx.fluent().colors.neutral_background_1)
    }

    fn content_frame(
        &self,
        group: &TabGroupContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let name = group.active_panel().map(|panel| panel_title(panel, cx));
        div()
            .id((part::PANEL, group.node().as_u64()))
            .role(Role::TabPanel)
            .when_some(name, |this, name| this.aria_label(name))
    }

    fn render_tab_bar(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> AnyElement {
        let visible: Rc<[_]> = group
            .panels()
            .iter()
            .enumerate()
            .filter(|(_, panel)| panel.visible(cx))
            .map(|(ix, panel)| {
                let id = panel.panel_id(cx);
                (ix, id, tab_value(id))
            })
            .collect();
        if visible.is_empty() {
            return Empty.into_any_element();
        }

        let node = group.node();
        let collapsed = group.is_collapsed();
        let draggable = group.is_draggable() && !collapsed;
        let droppable = group.is_droppable() && !collapsed;
        let shown = group.active_panel().map(|panel| panel.panel_id(cx));
        let state = self
            .tabs
            .borrow_mut()
            .get_or_insert_with(|| cx.new(DocumentTabsState::new))
            .clone();

        let tabs = visible.iter().map(|(ix, id, value)| {
            let panel = &group.panels()[*ix];
            let mut tab = DocumentTab::new(value.clone(), panel_title(panel, cx))
                .with_part_ids(
                    (part::TAB, id.as_u64()).into(),
                    (part::CLOSE, id.as_u64()).into(),
                    (part::INDICATOR, id.as_u64()).into(),
                )
                .closable(!collapsed && group.is_panel_closable(*id, cx))
                .modified(
                    panel
                        .as_any()
                        .downcast_ref::<PanelHandle>()
                        .is_some_and(|handle| (handle.modified)(cx)),
                );
            if let Some(icon) = panel_icon(panel, cx) {
                tab = tab.icon(icon);
            }
            if let Some(icon) = panel_selected_icon(panel, cx) {
                tab = tab.selected_icon(icon);
            }
            if let Some((icon, label)) = panel_status_icon(panel, cx) {
                tab = tab.status_icon(icon, label);
            }
            tab
        });
        let strip = DocumentTabs::new(("dock-tabs", node.as_u64()), &state)
            .with_appearance(DocumentTabsAppearance::Underline)
            .flex_1()
            .min_w_0()
            .accessibility_label("Panel tabs")
            .all_tabs_menu(true)
            .when_some(self.shared.size.get(), |strip, size| strip.with_size(size))
            .tabs(tabs)
            .when_some(shown.filter(|_| !collapsed), |strip, id| {
                strip.selected_value(tab_value(id))
            })
            .on_select({
                let group = group.clone();
                let visible = visible.clone();
                move |value, window, cx| {
                    if let Some((ix, _, _)) = visible.iter().find(|(_, _, id)| id == value) {
                        if *ix == group.active_ix() && !collapsed {
                            group.panels()[*ix].focus_handle(cx).focus(window, cx);
                        } else {
                            group.select_tab(*ix, window, cx);
                        }
                    }
                }
            })
            .on_close({
                let group = group.clone();
                let visible = visible.clone();
                move |value, window, cx| {
                    if let Some((_, id, _)) = visible.iter().find(|(_, _, id)| id == value) {
                        group.close(*id, window, cx);
                    }
                }
            })
            .context_menu({
                let group = group.clone();
                let visible = visible.clone();
                move |tab, window, cx| {
                    visible
                        .iter()
                        .find(|(_, _, id)| id == tab.id())
                        .and_then(|(ix, _, _)| {
                            group.panels()[*ix].as_any().downcast_ref::<PanelHandle>()
                        })
                        .map_or_else(MenuList::new, |handle| {
                            (handle.tab_context_menu)(window, cx)
                        })
                }
            })
            .when(draggable && droppable, |strip| {
                strip.on_reorder({
                    let group = group.clone();
                    let visible = visible.clone();
                    let state = state.clone();
                    move |movement, window, cx| {
                        let (from, id, _) = visible[movement.from()];
                        let (to, _, _) = visible[movement.to()];
                        if let Some(drag) = group.drag_panel(from, cx) {
                            state.update(cx, |state, _| state.scroll_to_tab(movement.to()));
                            group.drop_panel(drag, Some(to), shown == Some(id), window, cx);
                        }
                    }
                })
            })
            .tab_interaction({
                let group = group.clone();
                let visible = visible.clone();
                let shared = self.shared.clone();
                let drags: Rc<[_]> = visible
                    .iter()
                    .map(|(ix, _, _)| {
                        let panel = &group.panels()[*ix];
                        let drag = draggable.then(|| group.drag_panel(*ix, cx)).flatten();
                        let title = panel_title(panel, cx);
                        let icon = panel_selected_icon(panel, cx).or_else(|| panel_icon(panel, cx));
                        (drag, title, icon)
                    })
                    .collect();
                let (stroke, brand) = {
                    let theme = cx.fluent();
                    (theme.stroke.thick, theme.colors.compound_brand_stroke)
                };
                move |position, tab| {
                    let (ix, id, _) = visible[position];
                    let (drag, title, icon) = &drags[position];
                    tab.when_some(drag.clone(), |tab, drag| {
                        let title = title.clone();
                        let icon = icon.clone();
                        let shared = shared.clone();
                        tab.on_drag(drag, move |drag, offset, _, cx| {
                            cx.stop_propagation();
                            drag.set_drag_offset(offset);
                            cx.new(|_| DragPreview {
                                shared: shared.clone(),
                                title: title.clone(),
                                icon: icon.clone(),
                            })
                        })
                    })
                    .when(droppable, |tab| {
                        let positions = visible.clone();
                        tab.child(
                            div()
                                .absolute()
                                .inset_0()
                                .drag_over::<DragPanel>(move |style, drag, _, cx| {
                                    let rtl = LayoutDirection::global(cx).is_rtl();
                                    let leading = |style: StyleRefinement| {
                                        if rtl {
                                            style.border_r(stroke).border_color(brand)
                                        } else {
                                            style.border_l(stroke).border_color(brand)
                                        }
                                    };
                                    let trailing = |style: StyleRefinement| {
                                        if rtl {
                                            style.border_l(stroke).border_color(brand)
                                        } else {
                                            style.border_r(stroke).border_color(brand)
                                        }
                                    };
                                    if drag.source() != node {
                                        leading(style)
                                    } else if let Some(from) =
                                        positions.iter().position(|(_, id, _)| *id == drag.panel())
                                    {
                                        match from.cmp(&position) {
                                            std::cmp::Ordering::Less => trailing(style),
                                            std::cmp::Ordering::Greater => leading(style),
                                            std::cmp::Ordering::Equal => style,
                                        }
                                    } else {
                                        style
                                    }
                                })
                                .drag_over::<AnyDrag>(move |style, _, _, cx| {
                                    if LayoutDirection::global(cx).is_rtl() {
                                        style.border_r(stroke).border_color(brand)
                                    } else {
                                        style.border_l(stroke).border_color(brand)
                                    }
                                }),
                        )
                        .on_drop({
                            let group = group.clone();
                            move |drag: &DragPanel, window, cx| {
                                if drag.source() != node || drag.panel() != id {
                                    let activate =
                                        drag.source() != node || shown == Some(drag.panel());
                                    group.drop_panel(drag.clone(), Some(ix), activate, window, cx);
                                }
                            }
                        })
                        .on_drop({
                            let group = group.clone();
                            move |item: &AnyDrag, window, cx| {
                                group.drop_item(item.clone(), None, window, cx)
                            }
                        })
                    })
                }
            });

        // A group that fills the area keeps its way back whatever its panel
        // says; one that does not offers the control only for a panel that
        // may be zoomed.
        let zoomable =
            group.is_zoomed() || group.active_panel().is_some_and(|panel| panel.zoomable(cx));
        let zoom = (!collapsed && zoomable).then(|| {
            let zoom_focus = self.zoom_focus_handle(cx);
            let (icon, label) = if group.is_zoomed() {
                (IconName::FullScreenMinimize, "Restore")
            } else {
                (IconName::FullScreenMaximize, "Maximize")
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .px(cx.fluent().spacing.horizontal.xs)
                .child(
                    Tooltip::new(("dock-zoom-tip", node.as_u64()), label)
                        .with_relationship(TooltipRelationship::Label)
                        .trigger(
                            Button::new((part::ZOOM, node.as_u64()))
                                .subtle()
                                .with_size(FluentSize::Small)
                                .icon(Icon::new(icon).with_edge(ZOOM_ICON_EDGE))
                                // The same handle zoomed and not, so the button
                                // that was pressed keeps the keyboard.
                                .track_focus(&zoom_focus)
                                .on_click({
                                    let group = group.clone();
                                    let zoom_focus = zoom_focus.clone();
                                    move |_, window, cx| {
                                        // Base's zoom focus hand-off checks whether focus
                                        // sits inside the active panel's focus handle; the
                                        // tab bar is a sibling of the panel, so Base moves
                                        // focus off this button into the panel when the
                                        // ZoomIn event fires. Defer restoring focus so it
                                        // runs after that subscriber.
                                        let was_focused = zoom_focus.is_focused(window);
                                        group.toggle_zoom(window, cx);
                                        if was_focused {
                                            let zoom_focus = zoom_focus.clone();
                                            window.defer(cx, move |window, cx| {
                                                zoom_focus.focus(window, cx);
                                            });
                                        }
                                    }
                                }),
                        ),
                )
        });

        let theme = cx.fluent();
        div()
            .id((part::TAB_BAR, node.as_u64()))
            .test_support()
            .flex()
            .flex_none()
            .w_full()
            .bg(theme.colors.neutral_background_2)
            .border_b(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_2)
            .child(strip)
            .when(droppable, |bar| {
                bar.on_drop({
                    let group = group.clone();
                    let last = visible.last().map(|(ix, _, _)| *ix);
                    move |drag: &DragPanel, window, cx| {
                        let same_group = drag.source() == node;
                        group.drop_panel(
                            drag.clone(),
                            if same_group { last } else { None },
                            same_group && shown == Some(drag.panel()),
                            window,
                            cx,
                        );
                    }
                })
                .on_drop({
                    let group = group.clone();
                    move |item: &AnyDrag, window, cx| {
                        group.drop_item(item.clone(), None, window, cx)
                    }
                })
            })
            .children(zoom)
            .into_any_element()
    }

    fn render_active_panel(
        &self,
        panel: AnyView,
        group: &TabGroupContext,
        window: &mut Window,
        _: &mut App,
    ) -> AnyElement {
        if group.is_collapsed() {
            return Empty.into_any_element();
        }
        // GPUI 0.3.0 skips accessibility nodes when it replays a cached view.
        // Match the cache's layout on every active frame. GPUI lays out the
        // panel as a root in the region's box. Making it a child of a div
        // instead would stretch an auto-width flex root.
        let panel = if window.is_a11y_active() {
            canvas(
                move |bounds, window, cx| {
                    let mut panel = panel.into_any_element();
                    panel.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
                    panel
                },
                |_, mut panel, window, cx| panel.paint(window, cx),
            )
            .absolute()
            .size_full()
            .into_any_element()
        } else {
            panel
                .cached(StyleRefinement::default().absolute().size_full())
                .into_any_element()
        };
        div()
            .relative()
            .flex_1()
            .overflow_hidden()
            .child(panel)
            .into_any_element()
    }

    fn render_drop_indicator(
        &self,
        indicator: DropIndicator,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let theme = cx.fluent();
        let to = indicator.to();
        // An outline and no fill: the theme has no translucent brand colour,
        // and an opaque one would hide the panel the drop is aimed at.
        Some(
            div()
                .id(part::DROP_INDICATOR)
                .test_support()
                .absolute()
                .left(to.origin().x)
                .top(to.origin().y)
                .w(to.size().width)
                .h(to.size().height)
                .border(theme.stroke.thicker)
                .border_color(theme.colors.brand_stroke_1)
                .rounded(theme.radius.medium)
                .into_any_element(),
        )
    }
}

/// What follows the pointer while a tab is dragged: the tab, lifted.
struct DragPreview {
    shared: Rc<Shared>,
    title: SharedString,
    icon: Option<Icon>,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = crate::size::resolve_control_size(self.shared.size.get(), cx);
        let theme = cx.fluent();
        let colors = &theme.colors;
        let height = crate::documenttabs::tab_height(size, theme);
        let (gap, pad_x, text, icon_edge) = if size == FluentSize::Small {
            (
                theme.spacing.horizontal.xs,
                theme.spacing.horizontal.s_nudge,
                theme.typography.caption_1,
                crate::tag::GLYPH_SMALL,
            )
        } else {
            (
                theme.spacing.horizontal.s_nudge,
                theme.spacing.horizontal.m_nudge,
                theme.typography.body_1,
                FluentSize::Small.icon_size(),
            )
        };
        div()
            .id("dock-drag-preview")
            .test_support()
            .flex()
            .items_center()
            .h(height)
            .max_w(DRAG_PREVIEW_MAX_WIDTH)
            .gap(gap)
            .px(pad_x)
            .bg(colors.neutral_background_1)
            .border(theme.stroke.thin)
            .border_color(colors.neutral_stroke_1)
            .rounded(theme.radius.medium)
            .shadow(theme.shadows.shadow_16.clone())
            .text_color(colors.neutral_foreground_1)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(text.size)
            .line_height(text.line_height)
            .font_weight(theme.font_weight.semibold)
            .children(self.icon.clone().map(|icon| {
                div().flex().flex_none().child(icon.into_svg(
                    IconSlot::at(icon_edge, size, cx),
                    colors.compound_brand_foreground_1,
                ))
            }))
            .child(
                div()
                    .id("dock-drag-preview-title")
                    .test_support()
                    .min_w_0()
                    .overflow_hidden()
                    .truncate()
                    .child(self.title.clone()),
            )
    }
}
