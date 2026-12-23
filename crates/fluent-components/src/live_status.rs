//! Publish announcements from the uncached window root.

use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[cfg(feature = "messagebar")]
use gpui_kit::Task;
use gpui_kit::base::POPUP_PRIORITY;
use gpui_kit::{
    Action, AnyElement, App, AppContext as _, Bounds, Context, Div, Element, ElementId, Empty,
    Entity, EntityId, FocusHandle, Global, GlobalElementId, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, ParentElement as _, Pixels, Position, Render,
    Role, SharedString, Stateful, StatefulInteractiveElement as _, Style, StyleRefinement, Styled,
    Subscription, WeakFocusHandle, Window, WindowId, accesskit, canvas, deferred, div, point, px,
    size,
};
#[cfg(feature = "messagebar")]
use web_time::Duration;

/// Deferred priority for a rootless live-status node: strictly
/// above every modal dialog (`10..=98`) and popup (`POPUP_PRIORITY = 100`) so
/// same-frame modal openings have already prepainted before status messages are
/// published to AccessKit.
const LIVE_STATUS_PRIORITY: usize = POPUP_PRIORITY + 10;

/// Whether `owner_layer` in `window` sits in the foreground, unblocked by a
/// modal dialog and inside the platform's currently active window.
///
/// Treats `cx.active_window() == None` (no active window in this app, e.g.
/// after window deactivation or when another application is focused) as not
/// foreground so background updates stay silent.
pub(crate) fn in_foreground_at_layer(owner_layer: usize, window: &Window, cx: &App) -> bool {
    #[cfg(feature = "dialog")]
    if crate::dialog::is_layer_blocked_by_modal(owner_layer, window, cx) {
        return false;
    }
    #[cfg(not(feature = "dialog"))]
    let _ = owner_layer;
    cx.active_window() == Some(window.window_handle())
}

/// Writes a message into `node` and marks it `live`, or leaves `live`, `label`,
/// and `value` unset when `message` is absent or empty.
///
/// Setting both `label` and `value` makes Windows UIA (which compares `Name`
/// from `label`) and macOS NSAccessibility (which compares
/// `value` and posts `AXAnnouncementRequested`) announce updates identically.
pub(crate) fn write_live_status(
    node: &mut accesskit::Node,
    live: accesskit::Live,
    message: Option<&str>,
) {
    if let Some(message) = message.filter(|text| !text.is_empty()) {
        node.set_label(message.to_string());
        node.set_value(message.to_string());
        node.set_live(live);
    }
}

/// The role of an announcement as urgent as `live`.
fn live_role(live: accesskit::Live) -> Role {
    match live {
        accesskit::Live::Assertive => Role::Alert,
        _ => Role::Status,
    }
}

/// A stable, zero-size, out-of-flow sibling that announces live-region
/// updates without entering layout or tab order: a `Role::Status` when it is
/// polite, a `Role::Alert` when it is assertive.
fn live_status(
    id: impl Into<ElementId>,
    live: accesskit::Live,
    message: Option<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .size_0()
        .role(live_role(live))
        .a11y_synthetic_children(move |builder| {
            write_live_status(builder.parent_node(), live, message.as_deref());
        })
}

/// Specification for one mounted picker or command palette's polite live
/// status node, published via [`polite_status_anchor`] and rendered at the
/// uncached window root by [`root_live_status_host`].
pub(crate) struct PoliteStatusSpec {
    pub key: EntityId,
    pub element_id: ElementId,
    pub owner_layer: usize,
    pub focus: Option<FocusHandle>,
    pub is_open: Rc<dyn Fn(&App) -> bool>,
    pub keep_node: Rc<dyn Fn(&App) -> bool>,
    pub message: Option<SharedString>,
}

/// The text to announce as the window now stands.
type CurrentMessage = Rc<dyn Fn(&Window, &App) -> Option<SharedString>>;

/// What the window root, or the local fallback, draws a live-status node
/// from.
#[derive(Clone)]
struct LiveStatusSpec {
    key: EntityId,
    element_id: ElementId,
    live: accesskit::Live,
    keep_node: Rc<dyn Fn(&App) -> bool>,
    message: CurrentMessage,
}

impl From<PoliteStatusSpec> for LiveStatusSpec {
    fn from(spec: PoliteStatusSpec) -> Self {
        let PoliteStatusSpec {
            key,
            element_id,
            owner_layer,
            focus,
            is_open,
            keep_node,
            message,
        } = spec;
        Self {
            key,
            element_id,
            live: accesskit::Live::Polite,
            keep_node,
            message: Rc::new(move |window, cx| {
                resolve_live_message(
                    owner_layer,
                    focus.as_ref(),
                    is_open.as_ref(),
                    message.as_ref(),
                    window,
                    cx,
                )
            }),
        }
    }
}

/// How long an [`announcement`] stays in the accessibility tree. Then the
/// message is there once, as what is on screen.
///
/// Fluent takes its text away after 500ms (`MESSAGE_DURATION`), which a browser
/// has given to the screen reader by then. Here Windows is only told that there
/// is an announcement, and the screen reader comes back to ask for the words.
/// One that is busy speaking gets twice as long.
#[cfg(feature = "messagebar")]
const ANNOUNCED_FOR: Duration = Duration::from_secs(1);

/// What an [`announcement`] says, under its element path.
#[cfg(feature = "messagebar")]
#[derive(Default)]
struct Announced {
    message: SharedString,
    /// Runs while the message is in the tree.
    showing: Option<Task<()>>,
}

#[cfg(feature = "messagebar")]
impl Announced {
    /// Shows `message` for [`ANNOUNCED_FOR`] if it is a new one. Returns
    /// whether it is still in the tree.
    fn show(&mut self, message: &SharedString, cx: &mut Context<Self>) -> bool {
        if self.message != *message {
            self.message = message.clone();
            let timer = cx.background_executor().timer(ANNOUNCED_FOR);
            self.showing = Some(cx.spawn(async move |this, cx| {
                timer.await;
                this.update(cx, |this, cx| {
                    this.showing = None;
                    cx.notify();
                })
                .ok();
            }));
        }
        self.showing.is_some()
    }
}

/// Announces the text of a message that is on screen, once when it appears and
/// again only when `message` changes.
///
/// It is announced from a node of its own. A live node's children are live
/// too, so marking the message itself would also announce its buttons, and
/// its name leaves out the body. The node goes after [`ANNOUNCED_FOR`], which
/// no platform announces, so that the message is not read twice.
///
/// The text stays that long in the background or behind a dialog too: taking
/// it away there would announce it again on the way back.
#[cfg(feature = "messagebar")]
pub(crate) fn announcement(
    id: impl Into<ElementId>,
    live: accesskit::Live,
    message: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if !window.is_a11y_active() {
        return Empty.into_any_element();
    }
    let id = id.into();
    let announced = window.use_keyed_state(id.clone(), cx, |_, _| Announced::default());
    if !announced.update(cx, |announced, cx| announced.show(&message, cx)) {
        return Empty.into_any_element();
    }
    live_status_anchor(
        LiveStatusSpec {
            key: announced.entity_id(),
            element_id: id,
            live,
            keep_node: Rc::new(|_| true),
            message: Rc::new(move |_, _| Some(message.clone())),
        },
        window,
        cx,
    )
}

struct WindowLiveStatuses {
    windows: HashMap<WindowId, LiveStatusHost>,
    _cleanup: Subscription,
}

impl Global for WindowLiveStatuses {}

struct LiveStatusEntry {
    spec: LiveStatusSpec,
    anchor: WeakFocusHandle,
}

// Private to the dispatch tree. There is no binding, tab stop or accessible
// control associated with this action.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_live_status, no_json, no_register)]
struct StatusAnchor;

pub(crate) fn register_live_status_root(window: &Window, cx: &mut App) {
    if !cx.has_global::<WindowLiveStatuses>() {
        let cleanup = cx.on_window_closed(|cx, id| {
            cx.global_mut::<WindowLiveStatuses>().windows.remove(&id);
        });
        cx.set_global(WindowLiveStatuses {
            windows: HashMap::new(),
            _cleanup: cleanup,
        });
    }
    cx.global_mut::<WindowLiveStatuses>()
        .windows
        .entry(window.window_handle().window_id())
        .or_default();
}

/// GPUI 0.3.0 orders priorities *within* each of up to ten deferred rounds.
/// Run the uncached host at the end of the last round so nested overlays and
/// modal guards have all prepainted, even when they outrank ordinary popups.
pub(crate) fn root_live_status_host(window: &Window, cx: &App) -> AnyElement {
    let Some(host) = cx
        .try_global::<WindowLiveStatuses>()
        .and_then(|registry| registry.windows.get(&window.window_handle().window_id()))
    else {
        return Empty.into_any_element();
    };
    if !window.is_a11y_active() {
        // GPUI refreshes cached views on accessibility activation.
        host.entries.borrow_mut().clear();
        return Empty.into_any_element();
    }
    const DEFERRED_ROUNDS: usize = 10;
    (0..DEFERRED_ROUNDS).fold(host.clone().into_any_element(), |host, _| {
        deferred(host).with_priority(usize::MAX).into_any_element()
    })
}

/// Announces a picker's or a control's [`PoliteStatusSpec`].
pub(crate) fn polite_status_anchor(
    spec: PoliteStatusSpec,
    window: &Window,
    cx: &App,
) -> AnyElement {
    live_status_anchor(spec.into(), window, cx)
}

/// GPUI 0.3.0 reuses a cached view's dispatch nodes but omits its AccessKit
/// nodes. Give the anchor a private dispatch node and draw the actual status
/// from the uncached root, even when the anchor itself was reused.
///
/// Without Fluent's root the local fallback suppresses unchanged messages
/// when a cached subtree rebuilds after a gap in the accessibility tree.
fn live_status_anchor(spec: LiveStatusSpec, window: &Window, cx: &App) -> AnyElement {
    let Some(host) = cx
        .try_global::<WindowLiveStatuses>()
        .and_then(|registry| registry.windows.get(&window.window_handle().window_id()))
        .cloned()
    else {
        return LocalLiveStatusAnchor { spec }.into_any_element();
    };
    if !window.is_a11y_active() {
        return Empty.into_any_element();
    }
    canvas(
        move |_, window, cx| {
            // A fresh handle distinguishes this build from the previous one.
            // Only this canvas uses it, and it never participates in tab order.
            let anchor = cx.focus_handle().tab_stop(false);
            window.set_focus_handle(&anchor, cx);
            let mut entries = host.entries.borrow_mut();
            let entry = LiveStatusEntry {
                spec,
                anchor: anchor.downgrade(),
            };
            if let Some(old) = entries
                .iter_mut()
                .find(|old| old.spec.key == entry.spec.key)
            {
                *old = entry;
            } else {
                entries.push(entry);
            }
            anchor
        },
        |_, anchor, window, _| {
            // Let the dispatch node own the handle, so a discarded prepaint
            // cannot leave a permanent entry in the registry.
            window.on_action(TypeId::of::<StatusAnchor>(), move |_, _, _, _| {
                let _ = &anchor;
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

fn resolve_live_message(
    owner_layer: usize,
    focus: Option<&FocusHandle>,
    is_open: &dyn Fn(&App) -> bool,
    message: Option<&SharedString>,
    window: &Window,
    cx: &App,
) -> Option<SharedString> {
    let message = message?;
    if is_open(cx)
        && in_foreground_at_layer(owner_layer, window, cx)
        && focus.is_none_or(|handle| handle.is_focused(window))
    {
        Some(message.clone())
    } else {
        None
    }
}

#[derive(Clone, Default)]
struct LiveStatusHost {
    entries: Rc<RefCell<Vec<LiveStatusEntry>>>,
}

impl Element for LiveStatusHost {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name("fluent-live-status-host".into()))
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
        let style = Style {
            position: Position::Absolute,
            size: size(px(0.).into(), px(0.).into()),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let mut entries = self.entries.borrow_mut();
        // is_action_available_in reads the *previous* dispatch tree. New
        // anchors have no entry there. On cache hits GPUI's reuse_subtree
        // moves listeners into the new tree during prepaint. Only an unmounted
        // anchor still has its listener in the old tree at this point.
        entries.retain(|entry| {
            entry
                .anchor
                .upgrade()
                .is_some_and(|anchor| !window.is_action_available_in(&StatusAnchor, &anchor, cx))
                && (entry.spec.keep_node)(cx)
        });
        if entries.is_empty() {
            return None;
        }
        let mut container = div()
            .id("fluent-live-status-nodes")
            .absolute()
            .top_0()
            .left_0()
            .size_0();
        for entry in entries.iter() {
            let spec = &entry.spec;
            let text = (spec.message)(window, cx);
            container = container.child(
                div()
                    .id(ElementId::View(spec.key))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_0()
                    .child(live_status(spec.element_id.clone(), spec.live, text)),
            );
        }
        drop(entries);
        let mut element = container.into_any_element();
        element.prepaint_as_root(
            point(px(0.), px(0.)),
            size(px(0.), px(0.)).into(),
            window,
            cx,
        );
        Some(element)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        element: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(element) = element.as_mut() {
            element.paint(window, cx);
        }
    }
}

struct LocalCacheProbe(Rc<Cell<bool>>);

impl Render for LocalCacheProbe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.set(true);
        Empty
    }
}

#[derive(Clone, Default)]
enum LocalStatusPublished {
    #[default]
    Idle,
    Active(SharedString),
    /// Already announced once inside a rootless `.cached(...)` subtree and then
    /// rebuilt without a new announcement; stay silent until the message clears
    /// or changes so returning nodes never re-announce stale text.
    Suppressed(SharedString),
}

struct LocalLiveStatusState {
    probe: Entity<LocalCacheProbe>,
    probed: Rc<Cell<bool>>,
    /// Set once `LocalLiveStatusAnchor::prepaint` runs with `window.refreshing == false`
    /// (i.e. `LocalCacheProbe` hits its cache), proving this anchor is not inside
    /// a `.cached(...)` view (since GPUI's `prepaint_view` unconditionally sets
    /// `window.refreshing = true` during every cached view rebuild).
    ever_ran_uncached: Rc<Cell<bool>>,
    published: Rc<RefCell<LocalStatusPublished>>,
}

struct LocalLiveStatusAnchor {
    spec: LiveStatusSpec,
}

impl Element for LocalLiveStatusAnchor {
    type RequestLayoutState = ();
    type PrepaintState = AnyElement;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::NamedInteger(
            "local-live-status-anchor".into(),
            self.spec.key.as_u64(),
        ))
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
        let style = Style {
            position: Position::Absolute,
            size: size(px(0.).into(), px(0.).into()),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (probe, probed, ever_ran_uncached, published) = window
            .with_element_state::<LocalLiveStatusState, _>(
                global_id.expect("LocalLiveStatusAnchor has an ElementId"),
                |previous, _| {
                    let state = previous.unwrap_or_else(|| {
                        let probed = Rc::new(Cell::new(false));
                        let probe = cx.new(|_| LocalCacheProbe(probed.clone()));
                        LocalLiveStatusState {
                            probe,
                            probed,
                            ever_ran_uncached: Rc::new(Cell::new(false)),
                            published: Rc::new(RefCell::new(LocalStatusPublished::Idle)),
                        }
                    });
                    (
                        (
                            state.probe.clone(),
                            state.probed.clone(),
                            state.ever_ran_uncached.clone(),
                            state.published.clone(),
                        ),
                        state,
                    )
                },
            );
        probed.set(false);
        let mut probe_el = probe
            .cached(StyleRefinement::default().size_0())
            .into_any_element();
        probe_el.prepaint_as_root(
            point(px(0.), px(0.)),
            size(px(0.), px(0.)).into(),
            window,
            cx,
        );
        if !probed.get() {
            ever_ran_uncached.set(true);
        }
        let suppress_repeat_on_rebuild = probed.get() && !ever_ran_uncached.get();

        let mut deferred_status = LocalLiveStatus {
            spec: self.spec.clone(),
            suppress_repeat_on_rebuild,
            published,
        }
        .into_any_element();
        deferred_status.layout_as_root(size(px(0.), px(0.)).into(), window, cx);
        window.defer_draw(
            deferred_status,
            point(px(0.), px(0.)),
            LIVE_STATUS_PRIORITY,
            None,
        );
        probe_el
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        probe_el: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        probe_el.paint(window, cx);
    }
}

struct LocalLiveStatus {
    spec: LiveStatusSpec,
    suppress_repeat_on_rebuild: bool,
    published: Rc<RefCell<LocalStatusPublished>>,
}

impl Element for LocalLiveStatus {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::View(self.spec.key))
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
        let style = Style {
            position: Position::Absolute,
            size: size(px(0.).into(), px(0.).into()),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        if !(self.spec.keep_node)(cx) {
            *self.published.borrow_mut() = LocalStatusPublished::Idle;
            return None;
        }
        let resolved = (self.spec.message)(window, cx);
        let mut published = self.published.borrow_mut();
        let text = match resolved {
            None => {
                *published = LocalStatusPublished::Idle;
                None
            }
            Some(message) => {
                let already_same = matches!(
                    &*published,
                    LocalStatusPublished::Active(prev) | LocalStatusPublished::Suppressed(prev)
                        if prev == &message
                );
                if self.suppress_repeat_on_rebuild && already_same {
                    *published = LocalStatusPublished::Suppressed(message);
                    None
                } else if matches!(&*published, LocalStatusPublished::Suppressed(prev) if prev == &message)
                {
                    None
                } else {
                    *published = LocalStatusPublished::Active(message.clone());
                    Some(message)
                }
            }
        };
        drop(published);
        let mut element =
            live_status(self.spec.element_id.clone(), self.spec.live, text).into_any_element();
        element.prepaint_as_root(
            point(px(0.), px(0.)),
            size(px(0.), px(0.)).into(),
            window,
            cx,
        );
        Some(element)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        element: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(element) = element.as_mut() {
            element.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Role, accesskit};

    use super::{live_role, write_live_status};

    #[test]
    fn an_announcement_is_a_live_node_as_urgent_as_its_role() {
        for (live, role) in [
            (accesskit::Live::Polite, Role::Status),
            (accesskit::Live::Assertive, Role::Alert),
        ] {
            assert_eq!(live_role(live), role);
            let mut node = accesskit::Node::new(role);
            write_live_status(&mut node, live, Some("Saved The report is on the server."));
            assert_eq!(node.live(), Some(live));
            // Windows and Linux read the label out, macOS the value.
            assert_eq!(node.label(), Some("Saved The report is on the server."));
            assert_eq!(node.value(), Some("Saved The report is on the server."));

            for silent in [None, Some("")] {
                let mut node = accesskit::Node::new(role);
                write_live_status(&mut node, live, silent);
                assert_eq!(node.live(), None);
                assert_eq!(node.label(), None);
                assert_eq!(node.value(), None);
            }
        }
    }
}
