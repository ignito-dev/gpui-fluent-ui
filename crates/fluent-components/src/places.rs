//! Stable id paths for components made more than once under the same parent.

use std::{
    panic::Location,
    rc::{Rc, Weak},
};

use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

/// GPUI panics on a duplicate accessibility node id in debug builds and
/// drops the second node in release builds (gpui 0.3.0, window/a11y.rs).
/// One line in a loop makes many elements, so the call site is the id of
/// a wrapper with no node. Its child takes its place in layout order,
/// e.g. `text#0` for the only text at that call site under this parent.
pub(crate) fn at_call_site(
    window: &mut Window,
    site: &'static Location<'static>,
    name: &'static str,
    build: impl FnOnce(ElementId) -> AnyElement,
) -> AnyElement {
    let id = ElementId::CodeLocation(*site);
    let (place, hold) = take_place(window, id.clone());
    Scope {
        id,
        child: build((name, place).into()),
        _hold: hold,
    }
    .into_any_element()
}

/// Keep the public part id on the child and number its parent instead.
/// Enter the same scope while building the child, since a menu or toast
/// looks up its state before GPUI lays out its elements.
pub(crate) fn with_numbered_parent(
    window: &mut Window,
    name: &'static str,
    build: impl FnOnce(&mut Window) -> AnyElement,
) -> AnyElement {
    let (place, hold) = take_place(window, name.into());
    let id = ElementId::from((name, place));
    Scope {
        child: window.with_id(id.clone(), build),
        id,
        _hold: hold,
    }
    .into_any_element()
}

fn take_place(window: &mut Window, key: ElementId) -> (usize, Rc<()>) {
    window.with_global_id(key, |id, window| {
        window.with_element_state(id, |places: Option<Places>, _| {
            let mut places = places.unwrap_or_default();
            (places.take(), places)
        })
    })
}

/// A place is held until GPUI drops the element at the end of the frame.
/// Each frame hands the places out again from 0 in layout order.
#[derive(Default)]
struct Places(Vec<Weak<()>>);

impl Places {
    /// The first free place, and what holds it.
    fn take(&mut self) -> (usize, Rc<()>) {
        let hold = Rc::new(());
        let taken = Rc::downgrade(&hold);
        let place = match self.0.iter().position(|place| place.strong_count() == 0) {
            Some(free) => {
                self.0[free] = taken;
                free
            }
            None => {
                self.0.push(taken);
                self.0.len() - 1
            }
        };
        (place, hold)
    }
}

/// The child's box is this element's. It adds none of its own.
struct Scope {
    id: ElementId,
    child: AnyElement,
    _hold: Rc<()>,
}

impl Element for Scope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        (self.child.request_layout(window, cx), ())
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
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}
