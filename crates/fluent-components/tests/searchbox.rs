//! UI integration tests for [`fluent_components::SearchBox`].

mod common;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::searchbox::part;
use fluent_components::{
    Button, Dialog, DialogHandle, FluentSize, Input, SearchBox, SearchBoxAppearance, Sizable as _,
};
use gpui_kit::base::input::InputState;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, Keystroke, ParentElement as _, Render, Role,
    StyleRefinement, TestAppContext, Window, actions, div, px,
};

// What the fixture binds Escape to around a search box, as a window binds
// the key to end a search its own way.
actions!(searchbox_test, [Outer]);

const OUTER: &str = "SearchBoxTestOuter";

/// Editor states the view under test retains, created on its first render.
#[derive(Clone, Default)]
struct States(Rc<OnceCell<Vec<Entity<InputState>>>>);

impl States {
    fn retained(&self, count: usize, window: &mut Window, cx: &mut App) -> Vec<Entity<InputState>> {
        self.0
            .get_or_init(|| {
                (0..count)
                    .map(|_| {
                        cx.new(|cx| {
                            InputState::new(window, cx)
                                .placeholder("Search files")
                                .default_value("Reports")
                        })
                    })
                    .collect()
            })
            .clone()
    }

    fn get(&self, ix: usize) -> Entity<InputState> {
        self.0.get().expect("the view has rendered")[ix].clone()
    }
}

/// The id the field gives its frame, which is how a test reaches it.
fn frame_id(state: &Entity<InputState>) -> ElementId {
    ("fluent-input", state.entity_id()).into()
}

fn is_focused(state: &Entity<InputState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

/// Mounts one search box built by `configure`, followed by a plain input
/// for focus to move on to.
fn mount_search(
    cx: &mut TestAppContext,
    configure: impl Fn(SearchBox) -> SearchBox + 'static,
) -> (AnyWindowHandle, Entity<InputState>, Entity<InputState>) {
    let states = States::default();
    let window = mount(cx, SMALL_WINDOW, {
        let states = states.clone();
        move |window, cx| {
            let states = states.retained(2, window, cx);
            vec![
                configure(SearchBox::new(&states[0])).into_any_element(),
                Input::new(&states[1])
                    .accessibility_label("Next")
                    .into_any_element(),
            ]
        }
    });
    (window, states.get(0), states.get(1))
}

#[gpui_kit::test]
fn clear_button_appears_only_while_focused(cx: &mut TestAppContext) {
    let (window, state, _) = mount_search(cx, |search| search);

    on(cx, window, |window, cx| {
        assert!(window.try_find(part::CLEAR_BUTTON).is_none());
        let trailing = bounds_of(window, part::TRAILING);
        assert_eq!(trailing.size.width, px(0.));
        assert_eq!(trailing.size.height, px(0.));
        let rest = bounds_of(window, frame_id(&state));

        window.click(frame_id(&state), cx);
        let button = bounds_of(window, part::CLEAR_BUTTON);
        assert_eq!(button.size.width, px(20.));
        assert_eq!(button.size.height, px(20.));
        // The field grows by the slot rather than giving up room for text.
        let focused = bounds_of(window, frame_id(&state));
        assert_eq!(focused.size.width - rest.size.width, px(32.));
        assert_eq!(focused.size.height, rest.size.height);

        window.press("tab", cx);
        assert!(window.try_find(part::CLEAR_BUTTON).is_none());
    });
}

#[gpui_kit::test]
fn clear_button_clears_the_text_and_keeps_focus(cx: &mut TestAppContext) {
    let dismissed = Rc::new(Cell::new(0));
    let (window, state, _) = mount_search(cx, {
        let dismissed = dismissed.clone();
        move |search| {
            let dismissed = dismissed.clone();
            search.on_clear(move |_, _, _| dismissed.set(dismissed.get() + 1))
        }
    });

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.click(part::CLEAR_BUTTON, cx);
        assert_eq!(state.read(cx).value(), "");
        assert!(is_focused(&state, window, cx));
        assert_eq!(dismissed.get(), 1);

        // Typing goes on into the field.
        window.input("Q3", cx);
        assert_eq!(state.read(cx).value(), "Q3");
    });
}

#[gpui_kit::test]
fn escape_clears_the_text(cx: &mut TestAppContext) {
    let (window, state, _) = mount_search(cx, |search| search);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.press("escape", cx);
        assert_eq!(state.read(cx).value(), "");
        assert!(is_focused(&state, window, cx));
    });
}

// A search box told not to clear on Escape keeps its text and leaves the key
// to the binding around it; one that clears keeps the key to itself.
#[gpui_kit::test]
fn escape_is_left_to_the_window_when_it_does_not_clear(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys([KeyBinding::new("escape", Outer, Some(OUTER))]));
    let mount_in_window = |cx: &mut TestAppContext, clear: Option<bool>| {
        let states = States::default();
        let heard = Rc::new(Cell::new(0));
        let window = mount(cx, SMALL_WINDOW, {
            let (states, heard) = (states.clone(), heard.clone());
            move |window, cx| {
                let states = states.retained(1, window, cx);
                let heard = heard.clone();
                let mut search = SearchBox::new(&states[0]);
                assert!(search.is_cleared_on_escape());
                if let Some(clear) = clear {
                    search = search.clear_on_escape(clear);
                    assert_eq!(search.is_cleared_on_escape(), clear);
                }
                vec![
                    div()
                        .key_context(OUTER)
                        .on_action(move |_: &Outer, _, _| heard.set(heard.get() + 1))
                        .child(search)
                        .into_any_element(),
                ]
            }
        });
        (window, states.get(0), heard)
    };

    // Unless told otherwise the field clears and keeps the key.
    let (window, state, heard) = mount_in_window(cx, None);
    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.press("escape", cx);
        assert_eq!(state.read(cx).value(), "");
        assert_eq!(heard.get(), 0);
    });

    // Told not to clear, it keeps its text and the window hears the key.
    let (window, state, heard) = mount_in_window(cx, Some(false));
    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        window.press("escape", cx);
        assert_eq!(state.read(cx).value(), "Reports");
        assert!(is_focused(&state, window, cx));
        assert_eq!(heard.get(), 1);
    });
}

// Fluent's dismiss is a span with `tabIndex=-1`: Tab leaves the field for
// the next control, not for the button.
#[gpui_kit::test]
fn clear_button_is_not_a_tab_stop(cx: &mut TestAppContext) {
    let (window, state, next) = mount_search(cx, |search| search);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(&state, window, cx));
        window.press("tab", cx);
        assert!(is_focused(&next, window, cx));
    });
}

#[gpui_kit::test]
fn read_only_text_is_not_cleared_by_the_button(cx: &mut TestAppContext) {
    let dismissed = Rc::new(Cell::new(0));
    let (window, state, _) = mount_search(cx, {
        let dismissed = dismissed.clone();
        move |search| {
            let dismissed = dismissed.clone();
            search.on_clear(move |_, _, _| dismissed.set(dismissed.get() + 1))
        }
    });

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_readonly(true, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        assert_eq!(window.find(part::CLEAR_BUTTON).disabled(), Some(true));
        window.click(part::CLEAR_BUTTON, cx);
        assert_eq!(state.read(cx).value(), "Reports");
        assert_eq!(dismissed.get(), 0);
    });
}

#[gpui_kit::test]
fn disabled_search_box_takes_no_focus_and_shows_no_button(cx: &mut TestAppContext) {
    let (window, state, _) = mount_search(cx, |search| search);

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_disabled(true, cx));
        window.render_frame(cx);
        window.click(frame_id(&state), cx);
        assert!(!is_focused(&state, window, cx));
        assert!(window.try_find(part::CLEAR_BUTTON).is_none());
    });
}

#[gpui_kit::test]
fn field_and_clear_button_are_exposed(cx: &mut TestAppContext) {
    let (window, state, _) = mount_search(cx, |search| {
        search
            .accessibility_label("Search files")
            .clear_label("Clear search")
    });

    on(cx, window, |window, cx| {
        // A search box is a search field, not a plain text field.
        assert_eq!(
            window.find_by_label("Search files").role(),
            Some(Role::SearchInput)
        );
        assert!(window.try_find_by_label("Clear search").is_none());

        window.click(frame_id(&state), cx);
        let button = window.find_by_label("Clear search");
        assert_eq!(button.role(), Some(Role::Button));
        // The button takes no focus: it is not a focus stop at all.
        assert_ne!(button.focused(), Some(true));
        assert!(is_focused(&state, window, cx));
    });
}

/// The appearances and sizes the reference measures, as
/// `searchbox/<appearance>/<size>/value/valid/{rest,focus}` names them.
const MEASURED: [(SearchBoxAppearance, &str, FluentSize, &str); 6] = [
    (
        SearchBoxAppearance::Outline,
        "outline",
        FluentSize::Small,
        "small",
    ),
    (
        SearchBoxAppearance::Outline,
        "outline",
        FluentSize::Medium,
        "medium",
    ),
    (
        SearchBoxAppearance::Outline,
        "outline",
        FluentSize::Large,
        "large",
    ),
    (
        SearchBoxAppearance::Underline,
        "underline",
        FluentSize::Small,
        "small",
    ),
    (
        SearchBoxAppearance::Underline,
        "underline",
        FluentSize::Medium,
        "medium",
    ),
    (
        SearchBoxAppearance::Underline,
        "underline",
        FluentSize::Large,
        "large",
    ),
];

#[gpui_kit::test]
fn size_matches_reference_at_rest_and_in_focus(cx: &mut TestAppContext) {
    for (appearance, appearance_name, size, size_name) in MEASURED {
        let measured = |state: &str| {
            reference()
                .case(&format!(
                    "searchbox/{appearance_name}/{size_name}/value/valid/{state}"
                ))
                .rendered()
        };
        let (rest, focus) = (measured("rest"), measured("focus"));
        let (window, state, _) = mount_search(cx, move |search| {
            search.with_appearance(appearance).with_size(size)
        });
        on(cx, window, |window, cx| {
            let bounds = bounds_of(window, frame_id(&state));
            assert_eq!(bounds.size, rest, "{appearance:?} {size:?} at rest");
            window.click(frame_id(&state), cx);
            let bounds = bounds_of(window, frame_id(&state));
            assert_eq!(bounds.size, focus, "{appearance:?} {size:?} in focus");
        });
    }
}

// `on_change` is told the query on every edit and when the clear button
// empties it; an id names the frame.
#[gpui_kit::test]
fn on_change_is_told_each_query_and_an_id_names_the_frame(cx: &mut TestAppContext) {
    let heard: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let (window, state, _) = mount_search(cx, {
        let heard = heard.clone();
        move |search| {
            let heard = heard.clone();
            search
                .id("find")
                .on_change(move |value, _, _| heard.borrow_mut().push(value.to_string()))
        }
    });

    on(cx, window, |window, cx| {
        assert!(window.try_find(frame_id(&state)).is_none());
        window.click("find", cx);
        assert!(is_focused(&state, window, cx));
    });
    // The state's events are delivered when the update that caused them
    // ends, so each edit is an update of its own.
    on(cx, window, |window, cx| window.input("Q", cx));
    on(cx, window, |window, cx| window.input("3", cx));
    on(cx, window, |window, cx| {
        window.click(part::CLEAR_BUTTON, cx)
    });
    // The box starts with "Reports" in it.
    assert_eq!(*heard.borrow(), ["ReportsQ", "ReportsQ3", ""]);
}

/// A child view holding a `SearchBox` that counts how often `SearchBox::render`
/// is rebuilt, mounted via `Entity::cached` so an `InputState` edit does not
/// automatically re-render the parent.
struct CachedSearchBox {
    state: Entity<InputState>,
    renders: Rc<Cell<usize>>,
    configure: Rc<dyn Fn(SearchBox) -> SearchBox>,
}

impl Render for CachedSearchBox {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        (self.configure)(SearchBox::new(&self.state))
    }
}

/// Mounts an open `Dialog` containing one `SearchBox` seeded with `initial`,
/// returning the window, dialog handle, input state and `SearchBox` render
/// counter.
fn mount_search_in_dialog(
    cx: &mut TestAppContext,
    initial: &'static str,
    configure: impl Fn(SearchBox) -> SearchBox + 'static,
) -> (
    AnyWindowHandle,
    DialogHandle,
    Entity<InputState>,
    Rc<Cell<usize>>,
) {
    let dialog = DialogHandle::new(true);
    let state_slot: Rc<OnceCell<Entity<InputState>>> = Rc::default();
    let holder_slot: Rc<OnceCell<Entity<CachedSearchBox>>> = Rc::default();
    let renders = Rc::new(Cell::new(0));
    let configure: Rc<dyn Fn(SearchBox) -> SearchBox> = Rc::new(configure);
    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let state_slot = state_slot.clone();
        let holder_slot = holder_slot.clone();
        let renders = renders.clone();
        move |window, cx| {
            let state = state_slot
                .get_or_init(|| {
                    cx.new(|cx| {
                        InputState::new(window, cx)
                            .placeholder("Search files")
                            .default_value(initial)
                    })
                })
                .clone();
            let holder = holder_slot
                .get_or_init(|| {
                    let state = state.clone();
                    let renders = renders.clone();
                    let configure = configure.clone();
                    cx.new(move |_| CachedSearchBox {
                        state,
                        renders,
                        configure,
                    })
                })
                .clone();
            vec![
                Dialog::new("search-dialog", &dialog)
                    .title("Search")
                    .child(holder.cached(StyleRefinement::default()))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.get().expect("the view has rendered").clone();
    (window, dialog, state, renders)
}

/// Dispatches an Escape key-down directly without calling `Window::render_frame`.
fn dispatch_escape_without_redraw(window: &mut Window, cx: &mut App) {
    let key = Keystroke::parse("escape").expect("valid escape keystroke");
    window.dispatch_keystroke(key, cx);
}

#[gpui_kit::test]
fn escape_in_non_empty_search_box_clears_then_closes_dialog_without_redraw(
    cx: &mut TestAppContext,
) {
    let (window, dialog, state, _) = mount_search_in_dialog(cx, "Reports", |search| search);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(&state, window, cx));
        assert!(dialog.is_open());

        // Dispatch two Escape keystrokes directly with no explicit redraw
        // between them (unlike `TestWindowExt::press`).
        dispatch_escape_without_redraw(window, cx);
        assert_eq!(state.read(cx).value(), "");
        assert!(dialog.is_open(), "first Escape only clears the text");

        dispatch_escape_without_redraw(window, cx);
        assert!(
            !dialog.is_open(),
            "second Escape on the now-empty field closes the dialog"
        );
    });
}

#[gpui_kit::test]
fn escape_decides_from_live_text_without_re_rendering(cx: &mut TestAppContext) {
    let (window, dialog, state, renders) = mount_search_in_dialog(cx, "", |search| search);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.render_frame(cx);
        assert!(is_focused(&state, window, cx));
        assert!(dialog.is_open());

        // With `clean_on_escape = true` on an empty field and no redraw before
        // dispatch, Base's `InputBaseState::escape` must check live text and
        // let Escape propagate to the enclosing dialog.
        state.update(cx, |state, _| state.set_clean_on_escape(true));
        let before = renders.get();
        dispatch_escape_without_redraw(window, cx);
        assert_eq!(renders.get(), before, "no redraw before Escape dispatch");
        assert!(
            !dialog.is_open(),
            "empty field with clean_on_escape = true lets Escape close the dialog"
        );
    });
}

#[gpui_kit::test]
fn escape_in_empty_search_box_closes_enclosing_dialog(cx: &mut TestAppContext) {
    let (window, dialog, state, _) = mount_search_in_dialog(cx, "", |search| search);

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
        assert!(dialog.is_open());

        dispatch_escape_without_redraw(window, cx);
        assert!(
            !dialog.is_open(),
            "Escape in an empty SearchBox reaches the enclosing Dialog"
        );
    });
}

#[gpui_kit::test]
fn clear_on_escape_false_in_dialog_closes_without_clearing_text(cx: &mut TestAppContext) {
    let (window, dialog, state, _) =
        mount_search_in_dialog(cx, "Reports", |search| search.clear_on_escape(false));

    on(cx, window, |window, cx| {
        window.click(frame_id(&state), cx);
        assert!(is_focused(&state, window, cx));
        assert!(dialog.is_open());

        dispatch_escape_without_redraw(window, cx);
        assert!(!dialog.is_open());
        assert_eq!(state.read(cx).value(), "Reports");
    });
}

// `on_enter` hears Enter, and a search box keeps Enter from running a
// dialog's default action, as it does today.
#[gpui_kit::test]
fn on_enter_is_heard_and_keeps_a_dialogs_default_action_from_running(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let state_slot: Rc<OnceCell<Entity<InputState>>> = Rc::default();
    let heard = Rc::new(Cell::new(0));
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let dialog = dialog.clone();
        let state_slot = state_slot.clone();
        let heard = heard.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = state_slot
                .get_or_init(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let heard = heard.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("search-dialog", &dialog)
                    .title("Search")
                    .child(
                        SearchBox::new(&state).on_enter(move |_, _, _| heard.set(heard.get() + 1)),
                    )
                    .default_action(
                        Button::new("go")
                            .primary()
                            .label("Go")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.get().expect("the view has rendered").clone();

    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(heard.get(), 1);
    assert_eq!(default_runs.get(), 0);
}

// Two SearchBoxes over one state in different wrappers, with default local
// ids, each keep their own on_enter.
#[gpui_kit::test]
fn wrapped_search_boxes_sharing_a_state_both_hear_enter(cx: &mut TestAppContext) {
    let h1 = Rc::new(Cell::new(0));
    let h2 = Rc::new(Cell::new(0));
    let state_slot: Rc<OnceCell<Entity<InputState>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let h1 = h1.clone();
        let h2 = h2.clone();
        let state_slot = state_slot.clone();
        move |window, cx| {
            let state = state_slot
                .get_or_init(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let h1 = h1.clone();
            let h2 = h2.clone();
            vec![
                div()
                    .id("wrap-1")
                    .child(SearchBox::new(&state).on_enter(move |_, _, _| h1.set(h1.get() + 1)))
                    .into_any_element(),
                div()
                    .id("wrap-2")
                    .child(SearchBox::new(&state).on_enter(move |_, _, _| h2.set(h2.get() + 1)))
                    .into_any_element(),
            ]
        }
    });
    let state = state_slot.get().unwrap().clone();
    on(cx, window, |window, cx| {
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.press("enter", cx);
    });
    assert_eq!((h1.get(), h2.get()), (1, 1));
}

#[gpui_kit::test]
fn rtl_mirrors_search_box_icon_clear_button_and_insets(cx: &mut TestAppContext) {
    use fluent_components::input::part as input_part;
    use gpui_kit::Styled as _;
    use gpui_kit::base::LayoutDirection;

    let measure = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| dir.set_global(cx));
        let states = States::default();
        let window = mount(cx, SMALL_WINDOW, {
            let states = states.clone();
            move |window, cx| {
                let state = &states.retained(1, window, cx)[0];
                vec![SearchBox::new(state).w(px(240.)).into_any_element()]
            }
        });
        let state = states.get(0);
        on(cx, window, |window, cx| {
            state.read(cx).focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            (
                bounds_of(window, frame_id(&state)),
                bounds_of(window, part::SEARCH_ICON),
                bounds_of(window, input_part::FIELD),
                bounds_of(window, part::CLEAR_BUTTON),
            )
        })
    };

    let (ltr_frame, ltr_icon, ltr_field, ltr_clear) = measure(cx, LayoutDirection::Ltr);
    let (rtl_frame, rtl_icon, rtl_field, rtl_clear) = measure(cx, LayoutDirection::Rtl);

    // LTR: search icon on left, field in middle, clear button on right.
    assert!(ltr_icon.right() <= ltr_field.left());
    assert!(ltr_field.right() <= ltr_clear.left());

    // RTL: clear button on left, field in middle, search icon on right.
    assert!(
        rtl_clear.right() <= rtl_field.left(),
        "RTL: clear button ({rtl_clear:?}) should sit left of field ({rtl_field:?})"
    );
    assert!(
        rtl_field.right() <= rtl_icon.left(),
        "RTL: field ({rtl_field:?}) should sit left of search icon ({rtl_icon:?})"
    );
    assert_eq!(
        rtl_frame.right() - rtl_icon.right(),
        ltr_icon.left() - ltr_frame.left(),
        "RTL: search icon right inset should mirror LTR left inset"
    );
    assert_eq!(
        rtl_clear.left() - rtl_frame.left(),
        ltr_frame.right() - ltr_clear.right(),
        "RTL: clear button left inset should mirror LTR right inset"
    );
}
