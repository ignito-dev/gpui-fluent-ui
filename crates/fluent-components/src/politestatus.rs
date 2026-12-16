//! Polite live announcements for application-owned controls.

use std::rc::Rc;

use gpui_kit::{App, ElementId, Empty, FocusHandle, IntoElement, RenderOnce, SharedString, Window};

use crate::live_status::{PoliteStatusSpec, polite_status_anchor};

/// Announces changes to application-supplied text through a polite status
/// region. It takes no space and never receives keyboard focus.
///
/// Keep the element mounted alongside the control, even when the message is
/// absent. Only the focused control in the active window can announce, and
/// a modal dialog above this element silences it.
///
/// Cached views need Fluent's `Root` to keep the status in the accessibility
/// tree across cache hits. Without it the element uses a local fallback.
///
/// For visible status text or updates regardless of focus, see GPUI Kit's `LiveRegion`.
#[derive(IntoElement)]
#[must_use]
pub struct PoliteStatus {
    id: ElementId,
    message: Option<SharedString>,
    focus: Option<FocusHandle>,
}

impl PoliteStatus {
    /// Creates a silent region. Use a stable id unique among its siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            message: None,
            focus: None,
        }
    }

    /// Sets the current text. Unchanged text stays silent. `None` or an
    /// empty string clears the region without announcing anything.
    pub fn message(mut self, message: Option<SharedString>) -> Self {
        self.message = message;
        self
    }

    /// Announces only while this handle has keyboard focus. Without a
    /// handle the region stays silent.
    pub fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

// The shared host keys each picker by its state entity. Give this controlled
// element the same lifetime and identity under its full GPUI element path.
struct StatusIdentity;

impl RenderOnce for PoliteStatus {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.focus.is_none() || !window.is_a11y_active() {
            return Empty.into_any_element();
        }
        let identity = window.use_keyed_state(self.id.clone(), cx, |_, _| StatusIdentity);
        polite_status_anchor(
            PoliteStatusSpec {
                key: identity.entity_id(),
                element_id: self.id,
                owner_layer: crate::focus::owner_layer_priority(),
                focus: self.focus,
                is_open: Rc::new(|_| true),
                keep_node: Rc::new(|_| true),
                message: self.message,
            },
            window,
            cx,
        )
    }
}
