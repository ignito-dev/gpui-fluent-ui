//! An expanded state makes Windows offer ExpandCollapse instead of Invoke.
//! GPUI only supplies a default action for Click, Focus and Blur.

use gpui_kit::{
    AccessibleAction, App, FocusHandle, StatefulInteractiveElement, Window, base::actions::Confirm,
};

#[cfg(feature = "button")]
use crate::button::ClickHandler;

/// Offer both actions in either state. Only the request to change the
/// rendered state should activate the control. Disabled controls omit both.
pub(crate) fn on_change<E: StatefulInteractiveElement>(
    element: E,
    open: bool,
    activate: impl FnOnce(&mut Window, &mut App) + 'static,
) -> E {
    let (change, redundant) = if open {
        (AccessibleAction::Collapse, AccessibleAction::Expand)
    } else {
        (AccessibleAction::Expand, AccessibleAction::Collapse)
    };
    // Several copies of the same request can arrive before the next
    // frame. A toggle must run at most once against this snapshot. Redraw
    // even if a controlled owner declines the request, to re-arm it.
    let mut activate = Some(activate);
    element
        .on_a11y_action(change, move |_, window, cx| {
            if let Some(activate) = activate.take() {
                activate(window, cx);
                window.refresh();
            }
        })
        .on_a11y_action(redundant, |_, _, _| {})
}

/// Base Button suppresses its own click listener when disabled. Match
/// that policy for the explicit actions, including on split controls.
#[cfg(feature = "button")]
pub(crate) fn button(
    button: gpui_kit::base::Button,
    open: bool,
    focus: Option<&FocusHandle>,
    click: Option<&ClickHandler>,
) -> gpui_kit::base::Button {
    let button = button.aria_expanded(open);
    match click {
        Some(click) if !button.is_disabled() => on_click(button, open, focus, click),
        _ => button,
    }
}

/// Use the same callback as a click, including the focus transfer which
/// GPUI would normally make on mouse down.
#[cfg(feature = "button")]
pub(crate) fn on_click<E: StatefulInteractiveElement>(
    element: E,
    open: bool,
    focus: Option<&FocusHandle>,
    click: &ClickHandler,
) -> E {
    let click = click.clone();
    let focus = focus.cloned();
    on_change(element, open, move |window, cx| {
        if let Some(handle) = &focus {
            handle.focus(window, cx);
        }
        click(&gpui_kit::ClickEvent::default(), window, cx);
    })
}

/// Base Popover handles mouse down on the parent of the trigger. Route
/// assistive activation through its keyboard handler on that same parent.
pub(crate) fn popover<E: StatefulInteractiveElement>(
    element: E,
    open: bool,
    focus: &FocusHandle,
) -> E {
    let focus = focus.clone();
    on_change(element, open, move |window, cx| {
        if !open {
            focus.focus(window, cx);
        }
        focus.dispatch_action(&Confirm { secondary: false }, window, cx);
    })
}

/// What a press of the popover's focused trigger does: see [`popover`].
#[cfg(all(feature = "button", feature = "popover"))]
pub(crate) fn toggle_popover(focus: &FocusHandle) -> ClickHandler {
    let focus = focus.clone();
    std::rc::Rc::new(move |_, window, cx| {
        focus.dispatch_action(&Confirm { secondary: false }, window, cx);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{InteractiveElement, Interactivity, TestAppContext, accesskit::ActionData};
    use std::{cell::Cell, rc::Rc};

    // GPUI keeps Window::handle_a11y_action private and its JSON only
    // reports supported actions. Capture the actual listeners at registration.
    type Listener = Box<dyn FnMut(Option<&ActionData>, &mut Window, &mut App)>;

    #[derive(Default)]
    struct Listeners(Vec<(AccessibleAction, Listener)>);

    impl InteractiveElement for Listeners {
        fn interactivity(&mut self) -> &mut Interactivity {
            unreachable!("only action registrations are expected")
        }
    }

    impl StatefulInteractiveElement for Listeners {
        fn on_a11y_action(
            mut self,
            action: AccessibleAction,
            listener: impl FnMut(Option<&ActionData>, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.0.push((action, Box::new(listener)));
            self
        }
    }

    #[gpui_kit::test]
    fn only_a_change_activates_and_only_once_per_frame(cx: &mut TestAppContext) {
        use AccessibleAction::{Collapse, Expand};

        cx.add_empty_window().update(|window, cx| {
            for (open, repeat, change) in [(false, Collapse, Expand), (true, Expand, Collapse)] {
                let calls = Rc::new(Cell::new(0));
                let count = calls.clone();
                let mut listeners = on_change(Listeners::default(), open, move |_, _| {
                    count.set(count.get() + 1);
                });
                assert_eq!(listeners.0.len(), 2);
                for (action, expected) in [(repeat, 0), (change, 1), (change, 1), (repeat, 1)] {
                    let (_, listener) = listeners.0.iter_mut().find(|(a, _)| *a == action).unwrap();
                    listener(None, window, cx);
                    assert_eq!(calls.get(), expected, "open={open}, action={action:?}");
                }
            }
        });
    }
}
