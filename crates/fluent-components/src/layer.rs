//! What is painted over what in a window, in one place.
//!
//! GPUI paints everything deferred in a window in the order of its priority,
//! whatever it is inside, and what is not deferred before all of it. These
//! are the library's priorities, from the bottom up:
//!
//! | Layer | Priority | What is in it |
//! | --- | --- | --- |
//! | the page | not deferred | everything in the flow: sticky headers, docks, toolbars, toasts, the title bar while no modal dialog is drawn |
//! | [`current`] | the layer around it, 0 on the page | the ring of a toolbar's button and of an item of a `MenuList` in place, the grip that resizes a data grid's column, the diagnostic a code editor shows |
//! | [`outline`] | the layer around it, at least 1 | the ring of a table's header and of a data grid's cell |
//! | [`drawer`] | 9 | an overlay drawer |
//! | [`non_modal_dialog`] | 10 to 98 | non-modal dialogs, two apart |
//! | [`chrome`] | 99 | the title bar's drag regions, the window buttons and the resize edges while a modal dialog is drawn |
//! | [`popup`] | 100 | menus, lists, calendars, popovers, the command palette |
//! | [`tooltip`] | 200 | a tooltip held visible |
//! | [`modal_dialog`] | 1010, 2010, ... | modal dialogs, in the order they opened |
//! | Base's own | `TOP_PRIORITY` + 1 | a tooltip the pointer or the keyboard brings up: Base draws it, over every dialog |
//! | [`ANNOUNCEMENT`] | the last | status text for screen readers, which draws nothing |
//!
//! The ring of an item of a menu is at the priority of the menu.
//!
//! Each modal dialog starts a **band** of its own, [`BAND`] priorities wide.
//! What is opened from it, or over it, has the priority from the table within
//! that band: a drawer in the first modal dialog is at 1011 and a menu in it
//! at 1100. All of that is under the next modal dialog, at 2010.
//!
//! The bands are Base's. It paints a modal dialog at 10 in its band and a
//! `Popup` at 100 in the band of the dialog it is in, and neither can be
//! told another number, so the library's layers fit around those. An
//! application can also draw this library's controls in a Base dialog of its
//! own: [`current`] finds that dialog's band with [`base::layer_priority`],
//! the only thing that knows it. The function is public and left out of
//! Base's documentation; `gpui-base` is pinned exactly.

use std::cell::Cell;
use std::panic::Location;

use gpui_kit::base::{self, POPUP_PRIORITY};
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Window,
};

#[cfg(any(
    feature = "commandpalette",
    feature = "datepicker",
    feature = "dropdown",
    feature = "infolabel",
    feature = "menu",
    feature = "popover",
    feature = "teachingpopover",
    feature = "tooltip"
))]
use gpui_kit::deferred;

use crate::access_key::{self, InScope, Scope};
#[cfg(any(feature = "dialog", feature = "drawer"))]
use crate::access_key::{AccessKeyReach, AccessKeySurface};
#[cfg(feature = "dialog")]
use crate::dialog::is_layer_blocked_by_modal;

#[cfg(not(feature = "dialog"))]
fn is_layer_blocked_by_modal(_: usize, _: &Window, _: &App) -> bool {
    false
}

/// How far apart the bands of two modal dialogs are: Base's `LAYER_STRIDE`.
const BAND: usize = 1000;
/// A mark drawn over its neighbours on the page.
const OUTLINE: usize = 1;
/// An overlay drawer.
const DRAWER: usize = 9;
/// The lowest dialog of a band. A modal one is always here: Base's number.
const DIALOG: usize = 10;
/// The highest non-modal dialog of a band. More of them than there are
/// priorities share it, and are painted in the order they are in the tree.
#[cfg(any(feature = "dialog", feature = "drawer"))]
const LAST_DIALOG: usize = CHROME - 1;
/// The window's chrome while a modal dialog's scrim is drawn: over every
/// dialog, under every popup.
#[cfg(any(feature = "dialog", feature = "drawer"))]
const CHROME: usize = POPUP_PRIORITY - 1;
/// A tooltip held visible, over every popup of its band.
#[cfg(feature = "tooltip")]
const TOOLTIP: usize = 2 * POPUP_PRIORITY;

/// Status text for assistive technology, laid out after everything else so
/// that a modal dialog opening in the same frame is already known.
#[cfg(any(feature = "dropdown", feature = "messagebar", feature = "politestatus"))]
pub(crate) const ANNOUNCEMENT: usize = usize::MAX;

/// The start of the band `priority` is in.
fn band(priority: usize) -> usize {
    priority - priority % BAND
}

thread_local! {
    /// The priority of the deferred layer the element being drawn is in, as
    /// the library's own layers say it.
    static LAYER: Cell<usize> = const { Cell::new(0) };
    /// The layer that opened the popup being drawn, or `None` outside one.
    static OWNER_LAYER: Cell<Option<usize>> = const { Cell::new(None) };
}

/// The priority of the deferred layer what is being drawn is painted in: 0
/// on the page, and an overlay's own inside one that says so with
/// [`in_layer`]. In a dialog the application made from Base's it is that
/// dialog's.
///
/// What a control defers to have it painted over its neighbours, such as an
/// outline, is painted under the overlay the control is in unless it is
/// deferred at that overlay's priority or above. At the same priority it
/// comes after the overlay, which was deferred first.
pub(crate) fn current() -> usize {
    match base::layer_priority(0) {
        0 => LAYER.get(),
        // Base's scope is closed again when what is deferred inside the
        // dialog is prepainted, and the library's is not, so the library's
        // decides wherever it is the higher.
        base_band => LAYER.get().max(base_band + DIALOG),
    }
}

/// The layer that opened the popup being drawn, or [`current`] outside one.
pub(crate) fn owner() -> usize {
    OWNER_LAYER.get().unwrap_or_else(current)
}

/// Where a mark over its neighbours is painted: over what is beside it in
/// its own layer, and under whatever that layer is under.
pub(crate) fn outline() -> usize {
    current().max(OUTLINE)
}

/// Where a popup opened here is painted.
pub(crate) fn popup() -> usize {
    band(current()) + POPUP_PRIORITY
}

/// Where a tooltip held visible here is painted.
#[cfg(feature = "tooltip")]
pub(crate) fn tooltip() -> usize {
    band(current()) + TOOLTIP
}

/// Whether what is being drawn is in a drawer, a dialog or a popup.
#[cfg(feature = "drawer")]
pub(crate) fn in_overlay() -> bool {
    current() >= DRAWER
}

/// Where an overlay drawer opened here is painted: over the page and under a
/// dialog, or just over the overlay it is in.
#[cfg(feature = "drawer")]
pub(crate) fn drawer() -> usize {
    let around = current();
    if in_overlay() {
        (around + 1).min(band(around) + LAST_DIALOG)
    } else {
        DRAWER
    }
}

/// Where a modal dialog drawn in the layer `around` is painted when `below`
/// is the highest open dialog under it: in a band of its own, over both.
/// `now` is where it is already, and stays unless that is too low.
#[cfg(feature = "dialog")]
pub(crate) fn modal_dialog(now: usize, around: usize, below: Option<usize>) -> usize {
    let under = band(around.max(below.unwrap_or(0)));
    let lowest = under + BAND + DIALOG;
    if now % BAND == DIALOG && now > lowest {
        now
    } else {
        lowest
    }
}

/// What Base calls the layer of the modal dialog it paints at `priority`.
#[cfg(feature = "dialog")]
pub(crate) fn base_dialog_layer(priority: usize) -> usize {
    priority / BAND - 1
}

/// Where a non-modal dialog drawn in the layer `around` is painted when
/// `below` is the highest open dialog under it: over both, in the band of
/// the higher. It leaves a priority between two dialogs for a drawer opened
/// in the lower one.
#[cfg(feature = "dialog")]
pub(crate) fn non_modal_dialog(around: usize, below: Option<usize>) -> usize {
    let start = band(around.max(below.unwrap_or(0)));
    let over_around = if around >= start + DIALOG {
        around + 1
    } else {
        0
    };
    let over_below = below
        .filter(|below| *below >= start + DIALOG)
        .map_or(0, |below| below + 2);
    (start + DIALOG)
        .max(over_around)
        .max(over_below)
        .min(start + LAST_DIALOG)
}

/// Where the window's chrome is painted while the modal dialog at `modal` is
/// the highest one open.
#[cfg(feature = "dialog")]
pub(crate) fn chrome(modal: usize) -> usize {
    band(modal) + CHROME
}

/// Draws `content` as the inside of a layer deferred at `priority`, for
/// [`current`] to report to what is drawn in it.
///
/// While an open modal `Dialog` sits above this layer,
/// `prepaint` applies an empty content mask so nothing inside registers a
/// clickable hitbox through the modal's scrim, while `paint` stays unmasked.
///
/// Prepaint-time readers of `window.content_mask()` across the workspace that
/// observe the empty mask while a layer is blocked:
/// - GPUI `insert_hitbox` (clips hitboxes to empty, which is the goal) and
///   `ViewElementCacheKey` (part of the cache key; `window.refresh()` on modal
///   visibility transitions forces cached views to re-prepaint).
/// - `gpui-base` `text/inline.rs` (`prepaint`) and `text/node.rs` (`prepaint`):
///   compute the visible sub-rect from `content_mask()` and call
///   `window.request_autoscroll(bounds)` when a masked layer makes it empty,
///   which may scroll a `reveal` text item inside a blocked layer to keep its
///   focused item in view (most blocked light-dismiss popups are dismissed when
///   the modal opens anyway).
/// - `gpui-base` `input/base/element.rs`, `resize_handle.rs`,
///   `test_support.rs`, `select.rs` (test probe), `diff/selection.rs`,
///   `shell/src/materialize/repeat.rs` (spinner clip record, invisible under
///   the scrim), and `webview` (native view clip): transient or per-frame clip
///   state that resets on the first unmasked frame after the modal closes.
pub(crate) fn in_layer(priority: usize, content: impl IntoElement) -> InLayer {
    InLayer {
        priority,
        owner_layer: priority,
        scope: access_key::scope(),
        content: content.into_any_element(),
    }
}

/// Defers a popup surface opened from the layer being drawn ([`current`]).
///
/// Normally paints at `priority`: [`popup`] or [`tooltip`]. While an open
/// modal `Dialog` sits above the layer it was opened from, demotes the
/// deferred draw to that layer so it paints beneath the modal's scrim, and
/// masks its hitboxes during `prepaint`.
#[cfg(any(
    feature = "commandpalette",
    feature = "datepicker",
    feature = "dropdown",
    feature = "menu",
    feature = "tooltip"
))]
pub(crate) fn defer_popup(
    priority: usize,
    content: impl IntoElement,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let owner_layer = current();
    let blocked = is_layer_blocked_by_modal(owner_layer, window, cx);
    let paint_priority = if blocked { owner_layer } else { priority };
    deferred(InLayer {
        priority: paint_priority,
        owner_layer,
        scope: access_key::scope(),
        content: content.into_any_element(),
    })
    .with_priority(paint_priority)
    .into_any_element()
}

/// The surface of a popup that Base's `Popover` places and defers.
/// It says which layer it is in to what is drawn in it, and is painted at
/// [`popup`] whatever Base chose.
///
/// Base knows only the bands of its own dialogs. A popup opened from a
/// non-modal dialog that floats over a modal one is for Base the page's, and
/// would be painted under both. There the surface is deferred once more, at
/// the priority that is right. Base then paints an empty box.
#[cfg(any(
    feature = "infolabel",
    feature = "popover",
    feature = "teachingpopover"
))]
pub(crate) fn in_base_popup(content: impl IntoElement) -> AnyElement {
    let priority = popup();
    let content = InLayer {
        priority,
        owner_layer: current(),
        scope: access_key::scope(),
        content: content.into_any_element(),
    };
    if base::layer_priority(POPUP_PRIORITY) == priority {
        content.into_any_element()
    } else {
        deferred(content).with_priority(priority).into_any_element()
    }
}

/// See [`in_layer`].
pub(crate) struct InLayer {
    priority: usize,
    owner_layer: usize,
    /// The surface it was opened from. It is drawn after that is.
    scope: Option<Scope>,
    content: AnyElement,
}

impl InLayer {
    /// Makes the layer a surface over the page for access keys, with its focus
    /// inside `root`. It is around the content, so that it is drawn in this
    /// layer.
    #[cfg(any(feature = "dialog", feature = "drawer"))]
    pub(crate) fn with_access_keys(
        self,
        root: &gpui_kit::FocusHandle,
        reach: AccessKeyReach,
    ) -> Self {
        self.with_access_keys_options(root, reach, false)
    }

    /// As [`with_access_keys`](Self::with_access_keys), also saying whether a
    /// plain letter without Alt works a control in the surface.
    #[cfg(any(feature = "dialog", feature = "drawer"))]
    pub(crate) fn with_access_keys_options(
        mut self,
        root: &gpui_kit::FocusHandle,
        reach: AccessKeyReach,
        without_alt: bool,
    ) -> Self {
        self.content = AccessKeySurface::new(root, self.content)
            .with_reach(reach)
            .access_keys_without_alt(without_alt)
            .into_any_element();
        self
    }

    fn enter(&self) -> LayerScope {
        LayerScope(
            LAYER.replace(self.priority),
            OWNER_LAYER.replace(Some(self.owner_layer)),
            InScope::enter(self.scope.clone()),
        )
    }
}

/// Sets the layer while it lives, and the one around it back afterwards.
struct LayerScope(usize, Option<usize>, #[allow(dead_code)] InScope);

impl Drop for LayerScope {
    fn drop(&mut self) {
        LAYER.set(self.0);
        OWNER_LAYER.set(self.1);
    }
}

// A component is turned into elements when it is laid out, by the element
// that holds it, so the scope is open while the content is laid out. It is
// open for the other two phases as well, for content that builds more of
// itself then: a list that makes its rows in prepaint.
impl Element for InLayer {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let _scope = self.enter();
        (
            crate::row::with_ink(None, || self.content.request_layout(window, cx)),
            (),
        )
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
        let _scope = self.enter();
        if is_layer_blocked_by_modal(self.owner_layer, window, cx) {
            window.with_content_mask(
                Some(ContentMask {
                    bounds: Bounds::default(),
                }),
                |window| self.content.prepaint(window, cx),
            );
        } else {
            self.content.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let _scope = self.enter();
        self.content.paint(window, cx);
    }
}
