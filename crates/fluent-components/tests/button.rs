//! UI integration tests for [`fluent_components::Button`].

mod common;

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes, reference};
use fluent_assets::IconName;
use fluent_components::button::part;
use fluent_components::menu::part as menu_part;
use fluent_components::{
    Button, ButtonAppearance, ButtonShape, ContextMenu, FluentSize, IconPosition, Input, Menu,
    MenuItem, MenuList, Selectable, Sizable as _, Toolbar,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::input::InputState;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Element as _, Entity, FocusHandle, InputEvent as _,
    InteractiveElement as _, IntoElement as _, MouseButton, ParentElement as _, RenderOnce as _,
    Role, StatefulInteractiveElement as _, Styled as _, TestAppContext, TouchEvent, TouchId,
    TouchPhase, Window, accesskit, canvas, div, px, size,
};

const SIZES: [(FluentSize, &str); 3] = [
    (FluentSize::Small, "small"),
    (FluentSize::Medium, "medium"),
    (FluentSize::Large, "large"),
];

const APPEARANCES: [(ButtonAppearance, &str); 5] = [
    (ButtonAppearance::Secondary, "secondary"),
    (ButtonAppearance::Primary, "primary"),
    (ButtonAppearance::Outline, "outline"),
    (ButtonAppearance::Subtle, "subtle"),
    (ButtonAppearance::Transparent, "transparent"),
];

/// Mounts one button built by `configure`, counting its activations.
fn mount_button(
    cx: &mut TestAppContext,
    configure: impl Fn(Button) -> Button + 'static,
) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |_, _| {
            let clicks = clicks.clone();
            vec![
                configure(Button::new("button").label("Save"))
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    (window, clicks)
}

/// A focus handle created on first render and reused on every later one, the
/// way a view keeps one in a field.
fn retained_handle(slot: &OnceCell<FocusHandle>, cx: &mut gpui_kit::App) -> FocusHandle {
    slot.get_or_init(|| cx.focus_handle()).clone()
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window.find(id).focused() == Some(true)
}

#[gpui_kit::test]
fn click_fires_on_click_once(cx: &mut TestAppContext) {
    let (window, clicks) = mount_button(cx, |button| button);

    on(cx, window, |window, cx| window.click("button", cx));

    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn click_moves_focus_to_the_button(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button);

    on(cx, window, |window, cx| {
        assert!(!is_focused(window, "button"));
        window.click("button", cx);
        assert!(is_focused(window, "button"));
    });
}

#[gpui_kit::test]
fn enter_activates_a_focused_button(cx: &mut TestAppContext) {
    let (window, clicks) = mount_button(cx, |button| button);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "button"));
        window.press("enter", cx);
    });

    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn space_activates_a_focused_button(cx: &mut TestAppContext) {
    let (window, clicks) = mount_button(cx, |button| button);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "button"));
        window.press("space", cx);
    });

    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn selected_button_still_activates(cx: &mut TestAppContext) {
    let (window, clicks) = mount_button(cx, |button| button.selected(true));

    on(cx, window, |window, cx| window.click("button", cx));

    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn disabled_button_ignores_click(cx: &mut TestAppContext) {
    let (window, clicks) = mount_button(cx, |button| button.disabled(true));

    on(cx, window, |window, cx| window.click("button", cx));

    assert_eq!(clicks.get(), 0);
}

#[gpui_kit::test]
fn disabled_button_does_not_take_focus_on_click(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button.disabled(true));

    on(cx, window, |window, cx| {
        window.click("button", cx);
        assert_eq!(window.focused(cx), None);
    });
}

#[gpui_kit::test]
fn disabled_button_ignores_enter(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (handle, clicks) = (handle.clone(), clicks.clone());
        move |_, cx| {
            let clicks = clicks.clone();
            vec![
                Button::new("button")
                    .label("Save")
                    .disabled(true)
                    .track_focus(&retained_handle(&handle, cx))
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        // The strongest attempt available: hand the button focus directly,
        // which a user cannot do, then press the key.
        handle.get().expect("rendered").focus(window, cx);
        window.press("enter", cx);
    });

    assert_eq!(clicks.get(), 0);
}

#[gpui_kit::test]
fn disabled_button_ignores_space(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (handle, clicks) = (handle.clone(), clicks.clone());
        move |_, cx| {
            let clicks = clicks.clone();
            vec![
                Button::new("button")
                    .label("Save")
                    .disabled(true)
                    .track_focus(&retained_handle(&handle, cx))
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        handle.get().expect("rendered").focus(window, cx);
        window.press("space", cx);
    });

    assert_eq!(clicks.get(), 0);
}

#[gpui_kit::test]
fn disabled_button_is_exposed_as_disabled(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button.disabled(true));

    on(cx, window, |window, _| {
        assert_eq!(window.find("button").disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn tab_skips_a_disabled_button(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("first").label("First").into_any_element(),
            Button::new("disabled")
                .label("Disabled")
                .disabled(true)
                .into_any_element(),
            Button::new("last").label("Last").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "first"));
        window.press("tab", cx);
        assert!(is_focused(window, "last"));
        assert_ne!(window.find("disabled").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn tracked_focus_handle_receives_keyboard_focus(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let window = mount(cx, SMALL_WINDOW, {
        let handle = handle.clone();
        move |_, cx| {
            vec![
                Button::new("button")
                    .label("Save")
                    .track_focus(&retained_handle(&handle, cx))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.focused(cx).as_ref(), handle.get());
    });
}

#[gpui_kit::test]
fn tracked_focus_handle_receives_pointer_focus(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let window = mount(cx, SMALL_WINDOW, {
        let handle = handle.clone();
        move |_, cx| {
            vec![
                Button::new("button")
                    .label("Save")
                    .track_focus(&retained_handle(&handle, cx))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.click("button", cx);
        assert_eq!(window.focused(cx).as_ref(), handle.get());
    });
}

#[gpui_kit::test]
fn focusing_a_tracked_handle_routes_keys_to_its_button(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (handle, clicks) = (handle.clone(), clicks.clone());
        move |_, cx| {
            let clicks = clicks.clone();
            vec![
                Button::new("other").label("Other").into_any_element(),
                Button::new("button")
                    .label("Save")
                    .track_focus(&retained_handle(&handle, cx))
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        handle.get().expect("rendered").focus(window, cx);
        window.press("enter", cx);
        assert!(is_focused(window, "button"));
    });

    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn button_without_a_tracked_handle_is_reachable_by_tab(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button);

    on(cx, window, |window, cx| {
        assert_eq!(window.focused(cx), None);
        window.press("tab", cx);
        assert!(is_focused(window, "button"));
        assert!(window.focused(cx).is_some());
    });
}

#[gpui_kit::test]
fn buttons_with_different_ids_resolve_different_focus_handles(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("first").label("First").into_any_element(),
            Button::new("second").label("Second").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        let first = window.focused(cx).expect("the first button took focus");
        assert!(is_focused(window, "first"));
        assert!(!is_focused(window, "second"));

        window.press("tab", cx);
        let second = window.focused(cx).expect("the second button took focus");
        assert!(is_focused(window, "second"));
        assert!(!is_focused(window, "first"));

        assert_ne!(first, second);
    });
}

#[gpui_kit::test]
fn resolved_focus_handle_survives_a_re_render(cx: &mut TestAppContext) {
    let (window, clicks) = mount_button(cx, |button| button);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        let before = window.focused(cx).expect("the button took focus");

        // Two full re-renders: a handle made afresh per frame would leave the
        // window's focus pointing at one the button no longer tracks.
        window.render_frame(cx);
        window.render_frame(cx);

        assert_eq!(window.focused(cx), Some(before));
        assert!(is_focused(window, "button"));
        window.press("enter", cx);
    });

    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn button_is_exposed_with_the_button_role(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button);

    on(cx, window, |window, _| {
        assert_eq!(window.find("button").role(), Some(Role::Button));
    });
}

// A plain button has no state to announce. Saying "not pressed" or
// "collapsed" of one would tell a listener it is a toggle or opens something.
#[gpui_kit::test]
fn plain_button_announces_no_state(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button);

    on(cx, window, |window, _| {
        let button = window.find("button");
        assert_eq!(button.checked(), None);
        assert_eq!(button.expanded(), None);
        assert_eq!(button.selected(), None);
    });
}

// `selected` is Fluent's ToggleButton: `aria-pressed` on the web, the toggled
// state here. Both values are announced, so an off toggle is still a toggle.
#[gpui_kit::test]
fn toggle_button_is_announced_as_pressed_or_not(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("on")
                .label("Bold")
                .selected(true)
                .into_any_element(),
            Button::new("off")
                .label("Italic")
                .selected(false)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("on").checked(), Some(true));
        assert_eq!(window.find("off").checked(), Some(false));
        for id in ["on", "off"] {
            let button = window.find(id);
            assert_eq!(button.role(), Some(Role::Button));
            assert_eq!(button.indeterminate(), Some(false));
            assert_eq!(button.expanded(), None, "{id} opens nothing");
        }
    });
}

// A button that opens a menu or a popover is expanded or collapsed, never a
// toggle, and a Base popover marks its trigger through `Selectable::open`.
#[gpui_kit::test]
fn trigger_button_is_announced_as_expanded_or_collapsed(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("open")
                .label("Options")
                .expanded(true)
                .into_any_element(),
            Button::new("closed")
                .label("More")
                .expanded(false)
                .into_any_element(),
            Selectable::open(Button::new("by-trait").label("Sort"), true).into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("open").expanded(), Some(true));
        assert_eq!(window.find("closed").expanded(), Some(false));
        assert_eq!(window.find("by-trait").expanded(), Some(true));
        for id in ["open", "closed", "by-trait"] {
            assert_eq!(window.find(id).checked(), None, "{id} is not a toggle");
        }
    });
    assert!(Selectable::is_open(&Button::new("a").expanded(true)));
    assert!(!Selectable::is_selected(&Button::new("a").expanded(true)));
    assert!(!Selectable::is_open(&Button::new("a").selected(true)));
}

// Fluent's Button looks the same whether or not what it opened is open; only
// a toggle that is on is drawn selected.
#[gpui_kit::test]
fn open_trigger_is_drawn_like_a_button_at_rest(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("rest").label("Save").into_any_element(),
            Button::new("selected")
                .label("Save")
                .selected(true)
                .into_any_element(),
            Button::new("open")
                .label("Save")
                .expanded(true)
                .into_any_element(),
            Button::new("closed")
                .label("Save")
                .expanded(false)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let fill = |id: &'static str| {
            let bounds = bounds_of(window, id);
            painted_boxes(window)
                .into_iter()
                .find(|painted| painted.bounds == bounds)
                .unwrap_or_else(|| panic!("{id} painted no box"))
                .background
        };
        assert_eq!(fill("open"), fill("rest"));
        assert_eq!(fill("closed"), fill("rest"));
        assert_ne!(fill("selected"), fill("rest"));
    });
}

// Fluent's ToggleButton thickens a checked outline button's stroke from 1px
// to 3px outside the same padding, so the button is 4px taller, and 4px wider
// where its content decides the width.
#[gpui_kit::test]
fn a_selected_outline_button_grows_by_its_thicker_stroke(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let toggle = |id: &'static str, selected: bool| {
            Button::new(id)
                .outline()
                .label("A label wider than the minimum")
                .selected(selected)
        };
        vec![
            toggle("off", false).into_any_element(),
            toggle("on", true).into_any_element(),
            Button::new("filled")
                .label("A label wider than the minimum")
                .selected(true)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let (off, on) = (bounds_of(window, "off"), bounds_of(window, "on"));
        assert_eq!(off.size.height, px(32.));
        assert_eq!(on.size.height, off.size.height + px(4.));
        assert_eq!(on.size.width, off.size.width + px(4.));
        // Only the outline appearance does this.
        assert_eq!(bounds_of(window, "filled").size, off.size);
    });
}

// What Fluent's `bundleIcon(Filled, Regular)` does on a button: the second
// glyph shows while the button is selected, and on a subtle or transparent
// button while the pointer is on it.
#[gpui_kit::test]
fn a_selected_icon_shows_while_selected_and_under_the_pointer_of_a_subtle_button(
    cx: &mut TestAppContext,
) {
    let bundled = |id: &'static str| {
        Button::new(id)
            .label("Save")
            .icon(IconName::CalendarMonth)
            .selected_icon(IconName::CalendarMonthFilled)
    };
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            bundled("subtle").subtle().into_any_element(),
            bundled("secondary").into_any_element(),
            bundled("selected")
                .subtle()
                .selected(true)
                .into_any_element(),
            bundled("disabled")
                .subtle()
                .disabled(true)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        // Only a subtle or transparent button that can be pointed at holds
        // both glyphs; every other button holds the one it shows.
        for id in ["secondary", "selected", "disabled"] {
            let button = window.within(id);
            assert!(button.try_find(part::ICON).is_some(), "{id}");
            assert!(button.try_find(part::ICON_AT_REST).is_none(), "{id}");
            assert!(button.try_find(part::ICON_UNDER_POINTER).is_none(), "{id}");
        }
        let button = window.within("subtle");
        let glyph = button.find(part::ICON).bounds();
        assert_eq!(button.find(part::ICON_AT_REST).bounds(), glyph);
        assert_eq!(button.find(part::ICON_UNDER_POINTER).bounds(), glyph);
        assert!(button.find(part::ICON_AT_REST).visible());
        assert!(!button.find(part::ICON_UNDER_POINTER).visible());

        window.hover("subtle", cx);
    });
    on(cx, window, |window, _| {
        let button = window.within("subtle");
        assert!(!button.find(part::ICON_AT_REST).visible());
        assert!(button.find(part::ICON_UNDER_POINTER).visible());
    });
}

// A button's visible label is its accessible name, unless the application
// gives it another.
#[gpui_kit::test]
fn labelled_button_is_named_by_its_label_unless_given_a_name(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("save").label("Save").into_any_element(),
            Button::new("discard")
                .label("Discard")
                .accessibility_label("Discard the draft")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("save").label(), Some("Save"));
        assert_eq!(window.find("discard").label(), Some("Discard the draft"));
    });
}

#[gpui_kit::test]
fn icon_only_button_exposes_its_accessibility_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("close")
                .icon(IconName::Dismiss)
                .accessibility_label("Close")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("close").label(), Some("Close"));
    });
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifest.json`.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn button_height_matches_reference_at_every_size(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Button::new(*name)
                    .label("OK")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference().case(&format!("button/secondary/{name}/rest"));
            assert_eq!(
                bounds_of(window, name).size.height,
                expected.rendered().height,
                "{name} button height"
            );
        }
    });
}

#[gpui_kit::test]
fn button_with_a_short_label_is_its_reference_min_width(cx: &mut TestAppContext) {
    // The label is one glyph, narrower than any tier's minimum under any text
    // system, so the measured width is the minimum itself.
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Button::new(*name)
                    .label("i")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference().case(&format!("button/secondary/{name}/rest"));
            assert_eq!(
                bounds_of(window, name).size.width,
                expected.length("minWidth"),
                "{name} button min-width"
            );
        }
    });
}

#[gpui_kit::test]
fn button_grows_past_its_min_width_for_a_long_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Button::new(*name)
                    .label("A label much longer than the minimum width")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference().case(&format!("button/secondary/{name}/rest"));
            let measured = bounds_of(window, name).size;
            assert!(
                measured.width > expected.length("minWidth"),
                "{name} button stayed at {:?}",
                measured.width
            );
            assert_eq!(measured.height, expected.rendered().height);
        }
    });
}

#[gpui_kit::test]
fn button_height_matches_reference_in_every_appearance(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        APPEARANCES
            .iter()
            .map(|(appearance, name)| {
                Button::new(*name)
                    .label("i")
                    .with_appearance(*appearance)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in APPEARANCES {
            let expected = reference().case(&format!("button/{name}/medium/rest"));
            assert_eq!(
                bounds_of(window, name).size,
                expected.rendered(),
                "{name} button box"
            );
        }
    });
}

#[gpui_kit::test]
fn icon_only_button_is_a_reference_sized_square(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Button::new(*name)
                    .icon(IconName::Dismiss)
                    .accessibility_label("Close")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference().case(&format!("button/icon-only/{name}/rest"));
            let measured = bounds_of(window, name).size;
            assert_eq!(measured, expected.rendered(), "{name} icon-only button box");
            assert_eq!(measured.width, measured.height, "{name} is square");
        }
    });
}

#[gpui_kit::test]
fn icon_and_label_button_keeps_the_reference_height(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Button::new(*name)
                    .icon(IconName::Dismiss)
                    .label("i")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference().case(&format!("button/icon-label/{name}/rest"));
            assert_eq!(
                bounds_of(window, name).size.height,
                expected.rendered().height,
                "{name} icon-and-label button height"
            );
        }
    });
}

#[gpui_kit::test]
fn rounded_button_paints_the_reference_border_width(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Button::new(*name)
                    .label("i")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference().case(&format!("button/secondary/{name}/rest"));
            let bounds = bounds_of(window, name);
            assert!(
                painted_boxes(window).iter().any(|painted| {
                    painted.bounds == bounds
                        && painted.has_uniform_border(expected.length("borderTopWidth"))
                }),
                "the {name} button painted no {:?} stroke on its box",
                expected.length("borderTopWidth")
            );
        }
    });
}

#[gpui_kit::test]
fn button_paints_the_reference_corner_radius_for_every_shape(cx: &mut TestAppContext) {
    const SHAPES: [(ButtonShape, &str, &str); 3] = [
        (
            ButtonShape::Rounded,
            "rounded",
            "button/secondary/medium/rest",
        ),
        (
            ButtonShape::Square,
            "square",
            "button/shape-square/medium/rest",
        ),
        (
            ButtonShape::Circular,
            "circular",
            "button/shape-circular/medium/rest",
        ),
    ];
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SHAPES
            .iter()
            .map(|(shape, name, _)| {
                Button::new(*name)
                    .label("i")
                    .with_shape(*shape)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name, case) in SHAPES {
            let bounds = bounds_of(window, name);
            // A radius cannot exceed half the box's shorter side, in CSS or in
            // GPUI, so the reference's 10000px pill is compared after the same
            // clamp both renderers apply.
            let expected = reference()
                .case(case)
                .length("borderTopLeftRadius")
                .min(bounds.size.height / 2.);
            let painted: Vec<_> = painted_boxes(window)
                .into_iter()
                .filter(|painted| painted.bounds == bounds)
                .collect();
            assert!(!painted.is_empty(), "the {name} button painted nothing");
            // GPUI paints a box in several clipped pieces. The piece that
            // fills the whole box may be square; every other carries the
            // shape's radius, and a square shape has no rounded piece at all.
            let radii: Vec<_> = painted
                .iter()
                .filter(|painted| !painted.has_uniform_radius(gpui_kit::px(0.)))
                .map(|painted| painted.corner_radii)
                .collect();
            assert!(
                radii
                    .iter()
                    .all(|radii| radii.iter().all(|r| *r == expected)),
                "{name} button radii {radii:?}, expected {expected:?}"
            );
            assert_eq!(
                radii.is_empty(),
                expected == gpui_kit::px(0.),
                "{name} button radii {radii:?}, expected {expected:?}"
            );
        }
    });
}

/// The device-pixel edges of a painted box: left, top, right, bottom.
fn device_edges(bounds: gpui_kit::Bounds<gpui_kit::Pixels>, scale: f32) -> [i32; 4] {
    let device = |logical: gpui_kit::Pixels| (logical.as_f32() * scale).round() as i32;
    [
        device(bounds.left()),
        device(bounds.top()),
        device(bounds.right()),
        device(bounds.bottom()),
    ]
}

/// High contrast rings a focused button outside its border. GPUI snaps the
/// button's border and the ring's width to device pixels separately, so the
/// ring has to be placed by the snapped widths: placed by their sum, it sat
/// one device pixel away from the button at 1.25x.
#[gpui_kit::test]
fn high_contrast_focus_outline_touches_the_button_at_every_scale(cx: &mut TestAppContext) {
    use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};

    let (window, _) = mount_button(cx, |button| button);
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));

    for scale in [1., 1.2, 1.25, 1.5, 1.75, 2., 2.25] {
        on(cx, window, |window, cx| {
            window.set_scale_factor(scale);
            window.render_frame(cx);
            if !is_focused(window, "button") {
                window.press("tab", cx);
                window.render_frame(cx);
            }
            assert!(is_focused(window, "button"));

            let ring_color = cx.fluent().colors.transparent_stroke;
            let boxes = painted_boxes(window);
            let ring = boxes
                .iter()
                .filter(|painted| {
                    painted.border_color == ring_color
                        && painted.border_widths.iter().all(|w| w.as_f32() > 0.)
                })
                .max_by(|a, b| {
                    let area = |painted: &common::PaintedBox| {
                        painted.bounds.size.width.as_f32() * painted.bounds.size.height.as_f32()
                    };
                    area(a).total_cmp(&area(b))
                })
                .unwrap_or_else(|| panic!("no focus outline was painted at {scale}x"));
            let [left, top, right, bottom] = device_edges(ring.bounds, scale);
            let [top_width, right_width, bottom_width, left_width] = ring
                .border_widths
                .map(|w| (w.as_f32() * scale).round() as i32);
            let inside_ring = [
                left + left_width,
                top + top_width,
                right - right_width,
                bottom - bottom_width,
            ];

            // The button's own box is the largest one the ring encloses.
            let button = boxes
                .iter()
                .filter(|painted| {
                    let [l, t, r, b] = device_edges(painted.bounds, scale);
                    l >= inside_ring[0]
                        && t >= inside_ring[1]
                        && r <= inside_ring[2]
                        && b <= inside_ring[3]
                })
                .map(|painted| device_edges(painted.bounds, scale))
                .max_by_key(|[l, t, r, b]| (r - l) * (b - t))
                .unwrap_or_else(|| panic!("no button box inside the outline at {scale}x"));

            assert_eq!(
                button, inside_ring,
                "at {scale}x the button's edges (left, top, right, bottom, in device pixels) \
                 are not where the outline's inner edges are"
            );
        });
    }
}

// A click the button handles is the button's alone: a clickable element
// around it does not act on it as well.
#[gpui_kit::test]
fn a_click_on_a_button_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let parent_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (clicks, parent_clicks) = (clicks.clone(), parent_clicks.clone());
        move |_, _| {
            let (clicks, parent_clicks) = (clicks.clone(), parent_clicks.clone());
            vec![
                div()
                    .id("row")
                    .test_support()
                    .p(px(8.))
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(
                        Button::new("button")
                            .label("Save")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("button", cx));
    assert_eq!((clicks.get(), parent_clicks.get()), (1, 0));

    // The parent still hears a click on itself.
    on(cx, window, |window, cx| {
        window.click_at("row", gpui_kit::point(px(2.), px(2.)), cx)
    });
    assert_eq!((clicks.get(), parent_clicks.get()), (1, 1));
}

// A button taken out of the Tab order is still pressed with the pointer.
#[gpui_kit::test]
fn a_button_that_is_no_tab_stop_is_passed_by(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |_, _| {
            let clicks = clicks.clone();
            vec![
                Button::new("skipped")
                    .label("Skipped")
                    .tab_stop(false)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
                Button::new("next").label("Next").into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(!is_focused(window, "skipped"));
        assert!(is_focused(window, "next"));
        window.click("skipped", cx);
    });
    assert_eq!(clicks.get(), 1);
}

// The icon is before the label unless it is put after it.
#[gpui_kit::test]
fn the_icon_is_before_the_label_unless_put_after(cx: &mut TestAppContext) {
    for position in [IconPosition::Before, IconPosition::After] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Button::new("button")
                    .icon(IconName::Dismiss)
                    .label("Close")
                    .with_icon_position(position)
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            let icon = bounds_of(window, part::ICON);
            let label = bounds_of(window, part::LABEL);
            match position {
                IconPosition::Before => assert!(icon.origin.x < label.origin.x),
                IconPosition::After => assert!(icon.origin.x > label.origin.x),
            }
        });
    }
    assert_eq!(
        Button::new("button").icon_position(),
        IconPosition::Before,
        "the default"
    );
    assert_eq!(
        Button::new("button")
            .with_icon_position(IconPosition::After)
            .icon_position(),
        IconPosition::After
    );
}

// A given least width replaces the size's own, for a button with a label.
// An icon-only button stays square.
#[gpui_kit::test]
fn a_given_min_width_replaces_the_size_s_own(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("plain").label("Go").into_any_element(),
            Button::new("narrow")
                .label("Go")
                .with_min_width(px(40.))
                .into_any_element(),
            Button::new("wide")
                .label("Go")
                .with_min_width(px(160.))
                .into_any_element(),
            Button::new("icon")
                .icon(IconName::Dismiss)
                .with_min_width(px(160.))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let width = |id: &'static str| bounds_of(window, id).size.width;
        assert_eq!(width("plain"), px(96.));
        assert!(width("narrow") < px(96.), "{:?}", width("narrow"));
        assert!(width("narrow") >= px(40.), "{:?}", width("narrow"));
        assert_eq!(width("wide"), px(160.));
        assert_eq!(width("icon"), px(32.));
    });
}

/// The accessibility node each button writes, as assistive technology is
/// sent it: what an `ElementSnapshot` cannot read, since the test-support
/// observation sits inside the element that marks the node disabled.
fn written_nodes(
    cx: &mut TestAppContext,
    buttons: impl Fn() -> Vec<(&'static str, Button)> + 'static,
) -> Vec<(&'static str, accesskit::Node)> {
    let written = Rc::new(RefCell::new(Vec::new()));
    let buttons = Rc::new(buttons);
    let window = mount(cx, SMALL_WINDOW, {
        let written = written.clone();
        move |_, _| {
            let (written, buttons) = (written.clone(), buttons.clone());
            vec![
                canvas(
                    move |_, window, cx| {
                        let mut written = written.borrow_mut();
                        written.clear();
                        for (name, button) in buttons() {
                            let element = button.render(window, cx).into_element();
                            let mut node =
                                accesskit::Node::new(element.a11y_role().unwrap_or(Role::Unknown));
                            element.write_a11y_info(&mut node);
                            written.push((name, node));
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_full()
                .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    written.take()
}

// Fluent's `disabledFocusable` and a loading button refuse activation and
// stay in the tab order, so a keyboard user can still find them and hear why.
#[gpui_kit::test]
fn a_loading_or_disabled_focusable_button_refuses_activation_and_keeps_focus(
    cx: &mut TestAppContext,
) {
    let configurations: [fn(Button) -> Button; 2] = [
        |button| button.loading(true),
        |button| button.disabled_focusable(true),
    ];
    for configure in configurations {
        let (window, clicks) = mount_button(cx, configure);
        on(cx, window, |window, cx| {
            window.click("button", cx);
            window.press("tab", cx);
            assert!(is_focused(window, "button"), "it is a tab stop");
            window.press("enter", cx);
            window.press("space", cx);
            window.click("button", cx);
        });
        assert_eq!(clicks.get(), 0);
    }
}

// Each of them is announced as disabled, as Fluent's `aria-disabled` says,
// though Base, which keeps them focusable, does not mark them.
#[gpui_kit::test]
fn a_loading_or_disabled_focusable_button_is_announced_disabled(cx: &mut TestAppContext) {
    let nodes = written_nodes(cx, || {
        vec![
            ("plain", Button::new("plain").label("Save")),
            (
                "disabled",
                Button::new("disabled").label("Save").disabled(true),
            ),
            (
                "focusable",
                Button::new("focusable")
                    .label("Save")
                    .disabled_focusable(true),
            ),
            (
                "loading",
                Button::new("loading").label("Saving").loading(true),
            ),
        ]
    });
    let disabled: Vec<_> = nodes
        .iter()
        .map(|(name, node)| (*name, node.role(), node.is_disabled()))
        .collect();
    assert_eq!(
        disabled,
        [
            ("plain", Role::Button, false),
            ("disabled", Role::Button, true),
            ("focusable", Role::Button, true),
            ("loading", Role::Button, true),
        ]
    );
}

// A loading button shows a spinner where its icon goes, before its label,
// named by the button's name.
#[gpui_kit::test]
fn a_loading_button_puts_a_spinner_in_the_icon_slot(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button.loading(true));
    on(cx, window, |window, _| {
        let icon = bounds_of(window, part::ICON);
        let spinner = bounds_of(window, part::SPINNER);
        let label = bounds_of(window, part::LABEL);
        assert!(icon.contains(&spinner.center()), "{icon:?} {spinner:?}");
        assert!(icon.right() <= label.left());
        // The spinner is a progress indicator, and a nameless one breaks rule
        // 4 of docs/accessibility.md: it takes the button's name.
        let spinner = window.find(part::SPINNER);
        assert_eq!(spinner.role(), Some(Role::ProgressIndicator));
        assert_eq!(spinner.label(), Some("Save"));
    });
    assert!(Button::new("a").loading(true).is_loading());
    assert!(!Button::new("a").is_loading());
}

// Any element can take the icon's slot, at the icon's size.
#[gpui_kit::test]
fn an_icon_element_takes_the_icon_slot(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| {
        button.icon_element(div().id("custom").test_support().size(px(10.)))
    });
    on(cx, window, |window, _| {
        let icon = bounds_of(window, part::ICON);
        let custom = bounds_of(window, "custom");
        assert_eq!(icon.size, size(px(20.), px(20.)));
        assert_eq!(icon.center(), custom.center());
    });
}

// Fluent's MenuButton draws a chevron after the label, which an icon-only
// one has none of, and is announced expanded or collapsed.
#[gpui_kit::test]
fn a_menu_button_has_a_chevron_after_its_label_and_announces_its_menu(cx: &mut TestAppContext) {
    for expanded in [false, true] {
        let (window, _) = mount_button(cx, move |button| button.menu_button().expanded(expanded));
        on(cx, window, |window, _| {
            let label = bounds_of(window, part::LABEL);
            let chevron = bounds_of(window, part::MENU_ICON);
            assert!(chevron.left() >= label.right(), "{label:?} {chevron:?}");
            assert_eq!(chevron.size, size(px(12.), px(12.)));
            let button = window.find("button");
            assert_eq!(button.expanded(), Some(expanded));
            assert_eq!(button.checked(), None, "it is not a toggle");
        });
    }

    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("button")
                .icon(IconName::CalendarMonth)
                .accessibility_label("Calendar")
                .menu_button()
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert!(window.try_find(part::MENU_ICON).is_none());
    });
    assert!(Button::new("a").menu_button().is_menu_button());
    assert!(!Button::new("a").is_menu_button());

    // Fluent's `aria-haspopup="menu"`.
    let nodes = written_nodes(cx, || {
        vec![
            ("menu", Button::new("menu").label("Sort").menu_button()),
            ("plain", Button::new("plain").label("Sort").expanded(false)),
        ]
    });
    let popups: Vec<_> = nodes
        .iter()
        .map(|(name, node)| (*name, node.has_popup()))
        .collect();
    assert_eq!(
        popups,
        [("menu", Some(accesskit::HasPopup::Menu)), ("plain", None)]
    );
}

// An open menu button takes its appearance's selected colours.
#[gpui_kit::test]
fn an_expanded_menu_button_is_drawn_selected(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("rest")
                .label("Save")
                .menu_button()
                .into_any_element(),
            Button::new("open")
                .label("Save")
                .menu_button()
                .expanded(true)
                .into_any_element(),
            Button::new("selected")
                .label("Save")
                .selected(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let fill = |id: &'static str| {
            let bounds = bounds_of(window, id);
            painted_boxes(window)
                .into_iter()
                .find(|painted| painted.bounds.origin == bounds.origin)
                .unwrap_or_else(|| panic!("{id} painted no box"))
                .background
        };
        assert_ne!(fill("open"), fill("rest"));
        assert_eq!(fill("open"), fill("selected"));
    });
}

// Fluent's accessible ToggleButton fills a checked button with the brand
// colour whatever its appearance, and sets an inner stroke in a primary one.
#[gpui_kit::test]
fn an_accessible_toggle_is_filled_with_the_brand_colour_when_checked(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("primary-rest")
                .label("Save")
                .primary()
                .into_any_element(),
            Button::new("secondary")
                .label("Save")
                .selected(true)
                .selected_accessible(true)
                .into_any_element(),
            Button::new("subtle")
                .label("Save")
                .subtle()
                .selected(true)
                .selected_accessible(true)
                .into_any_element(),
            Button::new("unchecked")
                .label("Save")
                .selected(false)
                .selected_accessible(true)
                .into_any_element(),
            Button::new("plain-rest").label("Save").into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let fill = |id: &'static str| {
            let bounds = bounds_of(window, id);
            painted_boxes(window)
                .into_iter()
                .find(|painted| painted.bounds.origin == bounds.origin)
                .unwrap_or_else(|| panic!("{id} painted no box"))
                .background
        };
        assert_eq!(fill("secondary"), fill("primary-rest"));
        assert_eq!(fill("subtle"), fill("primary-rest"));
        assert_eq!(fill("unchecked"), fill("plain-rest"));
        assert_eq!(window.find("secondary").checked(), Some(true));
    });
    assert!(
        Button::new("a")
            .selected_accessible(true)
            .is_selected_accessible()
    );

    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("button")
                .label("Save")
                .primary()
                .selected(true)
                .selected_accessible(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let button = bounds_of(window, "button");
        let stroke = bounds_of(window, part::INNER_STROKE);
        // A 1px outline whose offset is 3px inside the edge: Chromium draws
        // it from 2px to 3px in.
        assert_eq!(
            stroke.origin,
            button.origin + gpui_kit::point(px(2.), px(2.))
        );
        assert_eq!(stroke.size, button.size - size(px(4.), px(4.)));
    });
}

#[test]
fn every_size_has_a_control_height() {
    assert_eq!(FluentSize::Small.control_height(), px(24.));
    assert_eq!(FluentSize::Medium.control_height(), px(32.));
    assert_eq!(FluentSize::Large.control_height(), px(40.));
}

#[gpui_kit::test]
fn rtl_mirrors_button_icon_and_menu_chevron_order(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let window = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Button::new("before")
                    .icon(IconName::Save)
                    .label("Save")
                    .into_any_element(),
                Button::new("after")
                    .icon(IconName::Save)
                    .with_icon_position(IconPosition::After)
                    .label("Save")
                    .into_any_element(),
                Button::new("menu")
                    .icon(IconName::Save)
                    .label("Export")
                    .menu_button()
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            let before_icon = window.within("before").find(part::ICON).bounds();
            let before_label = window.within("before").find(part::LABEL).bounds();
            let after_icon = window.within("after").find(part::ICON).bounds();
            let after_label = window.within("after").find(part::LABEL).bounds();
            let menu_icon = window.within("menu").find(part::ICON).bounds();
            let menu_label = window.within("menu").find(part::LABEL).bounds();
            let menu_chevron = window.within("menu").find(part::MENU_ICON).bounds();
            (
                before_icon,
                before_label,
                after_icon,
                after_label,
                menu_icon,
                menu_label,
                menu_chevron,
            )
        })
    };

    let (
        ltr_before_icon,
        ltr_before_label,
        ltr_after_icon,
        ltr_after_label,
        ltr_menu_icon,
        ltr_menu_label,
        ltr_menu_chevron,
    ) = measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (
        rtl_before_icon,
        rtl_before_label,
        rtl_after_icon,
        rtl_after_label,
        rtl_menu_icon,
        rtl_menu_label,
        rtl_menu_chevron,
    ) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_before_icon.right() <= ltr_before_label.left());
    assert!(
        rtl_before_icon.left() >= rtl_before_label.right(),
        "IconPosition::Before should sit to the right of the label in RTL"
    );

    assert!(ltr_after_label.right() <= ltr_after_icon.left());
    assert!(
        rtl_after_icon.right() <= rtl_after_label.left(),
        "IconPosition::After should sit to the left of the label in RTL"
    );

    assert!(ltr_menu_icon.right() <= ltr_menu_label.left());
    assert!(ltr_menu_label.right() <= ltr_menu_chevron.left());
    assert!(
        rtl_menu_chevron.right() <= rtl_menu_label.left()
            && rtl_menu_label.right() <= rtl_menu_icon.left(),
        "MenuButton order should mirror to [chevron, label, icon] in RTL"
    );
    // The chevron's logical start margin keeps the same gap from the label.
    assert_eq!(
        ltr_menu_chevron.left() - ltr_menu_label.right(),
        rtl_menu_label.left() - rtl_menu_chevron.right()
    );
}

// ---------------------------------------------------------------------------
// Focus on press.
// ---------------------------------------------------------------------------

/// An input state created on first render and reused after it, so a menu or a
/// re-render does not replace the field under focus.
#[derive(Clone, Default)]
struct Inputs(Rc<OnceCell<Entity<InputState>>>);

impl Inputs {
    fn retained(&self, window: &mut Window, cx: &mut gpui_kit::App) -> Entity<InputState> {
        self.0
            .get_or_init(|| cx.new(|cx| InputState::new(window, cx)))
            .clone()
    }

    fn get(&self) -> Entity<InputState> {
        self.0.get().expect("the view has rendered").clone()
    }
}

fn input_frame_id(state: &Entity<InputState>) -> gpui_kit::ElementId {
    ("fluent-input", state.entity_id()).into()
}

fn input_is_focused(state: &Entity<InputState>, window: &Window, cx: &gpui_kit::App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

/// The background painted on `id`'s own box in the last frame.
fn box_background(window: &Window, id: &'static str) -> Option<gpui_kit::Background> {
    let bounds = bounds_of(window, id);
    painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds == bounds)
        .map(|painted| painted.background)
}

// A button that does not take focus on press is still pressed: the pointer's
// pressed look is painted before the focus transfer is suppressed.
#[gpui_kit::test]
fn a_press_that_does_not_take_focus_still_shows_the_pressed_look(cx: &mut TestAppContext) {
    let (window, _) = mount_button(cx, |button| button.focus_on_press(false));
    on(cx, window, |window, cx| {
        let rest = box_background(window, "button");
        window.hover("button", cx);
        let hovered = box_background(window, "button");
        let position = bounds_of(window, "button").center();
        window.pointer_down(position, MouseButton::Left, cx);
        let pressed = box_background(window, "button");
        assert_eq!(window.focused(cx), None, "the press took focus while held");
        window.pointer_up(position, MouseButton::Left, cx);

        assert!(rest.is_some());
        assert_ne!(rest, hovered, "hovering changed the look");
        assert_eq!(
            pressed,
            Some(cx.fluent().colors.neutral_background_1_pressed.into()),
            "the pressed look was not painted"
        );
        assert_ne!(pressed, hovered);
        assert_eq!(window.focused(cx), None, "the press took focus on release");
    });
}

// A press that takes no focus still activates the button, and leaves focus
// where it was (nothing, here).
#[gpui_kit::test]
fn a_press_that_does_not_take_focus_still_clicks(cx: &mut TestAppContext) {
    let (window, clicks) = mount_button(cx, |button| button.focus_on_press(false));
    on(cx, window, |window, cx| {
        window.click("button", cx);
        assert_eq!(window.focused(cx), None, "the press took focus");
    });
    assert_eq!(clicks.get(), 1);
}

// Tab and keyboard activation are not the pointer: they still reach and run
// the button.
#[gpui_kit::test]
fn a_button_that_does_not_take_focus_on_press_is_still_activated_by_keyboard(
    cx: &mut TestAppContext,
) {
    let (window, clicks) = mount_button(cx, |button| button.focus_on_press(false));
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "button"));
        window.press("enter", cx);
        window.press("space", cx);
    });
    assert_eq!(clicks.get(), 2);
}

// The point of the option: a command acting on a field does not take focus
// from it. The default button beside it shows that the field would otherwise
// lose focus.
#[gpui_kit::test]
fn a_focused_input_keeps_focus_when_a_button_that_does_not_take_focus_on_press_is_clicked(
    cx: &mut TestAppContext,
) {
    let inputs = Inputs::default();
    let window = mount(cx, SMALL_WINDOW, {
        let inputs = inputs.clone();
        move |window, cx| {
            let state = inputs.retained(window, cx);
            vec![
                Input::new(&state).into_any_element(),
                Button::new("quiet")
                    .label("Bold")
                    .focus_on_press(false)
                    .into_any_element(),
                Button::new("loud").label("Save").into_any_element(),
            ]
        }
    });
    let state = inputs.get();
    on(cx, window, |window, cx| {
        window.click(input_frame_id(&state), cx);
        assert!(input_is_focused(&state, window, cx));

        window.click("quiet", cx);
        assert!(
            input_is_focused(&state, window, cx),
            "a press that does not take focus left the input alone"
        );
        assert!(!is_focused(window, "quiet"));

        window.click("loud", cx);
        assert!(
            !input_is_focused(&state, window, cx),
            "a default button takes focus"
        );
        assert!(is_focused(window, "loud"));
    });
}

// A menu opened from such a trigger returns focus to what had it, not to the
// trigger, which never took it.
#[gpui_kit::test]
fn a_menu_from_a_trigger_that_does_not_take_focus_on_press_gives_focus_back(
    cx: &mut TestAppContext,
) {
    let inputs = Inputs::default();
    let window = mount(cx, SMALL_WINDOW, {
        let inputs = inputs.clone();
        move |window, cx| {
            let state = inputs.retained(window, cx);
            vec![
                Input::new(&state).into_any_element(),
                Toolbar::new("toolbar")
                    .child(
                        Menu::new("menu")
                            .trigger(Button::new("trigger").label("Menu").focus_on_press(false))
                            .list(MenuList::new().entry(MenuItem::new("item", "Item"))),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = inputs.get();
    on(cx, window, |window, cx| {
        window.click(input_frame_id(&state), cx);
        assert!(input_is_focused(&state, window, cx));

        window.click("trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_some(), "it opened");
        assert!(
            !input_is_focused(&state, window, cx),
            "the open menu took focus"
        );

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_none(), "it closed");
        assert!(
            input_is_focused(&state, window, cx),
            "dismissal gave focus back to the input"
        );

        // Choosing a command from the menu also returns focus to the input.
        window.click("trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_some(), "it reopened");
        window.click("item", cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_none(), "it closed");
        assert!(
            input_is_focused(&state, window, cx),
            "choosing an item gave focus back to the input"
        );
    });
}

// Secondary and middle presses also leave focus where it was, and a context
// menu around the button still opens and gives focus back on dismissal.
#[gpui_kit::test]
fn right_and_middle_presses_on_a_button_that_does_not_take_focus_leave_focus_alone(
    cx: &mut TestAppContext,
) {
    let inputs = Inputs::default();
    let window = mount(cx, SMALL_WINDOW, {
        let inputs = inputs.clone();
        move |window, cx| {
            let state = inputs.retained(window, cx);
            vec![
                Input::new(&state).into_any_element(),
                ContextMenu::new("ctx")
                    .target(
                        Button::new("quiet")
                            .label("Bold")
                            .focus_on_press(false)
                            .into_any_element(),
                    )
                    .list(MenuList::new().entry(MenuItem::new("item", "Item")))
                    .into_any_element(),
            ]
        }
    });
    let state = inputs.get();
    on(cx, window, |window, cx| {
        window.click(input_frame_id(&state), cx);
        assert!(input_is_focused(&state, window, cx));

        let pos = bounds_of(window, "quiet").center();
        window.pointer_down(pos, MouseButton::Middle, cx);
        window.pointer_up(pos, MouseButton::Middle, cx);
        assert!(
            input_is_focused(&state, window, cx),
            "middle-click must not steal focus from the input"
        );
        assert!(!is_focused(window, "quiet"));

        window.pointer_down(pos, MouseButton::Right, cx);
        window.pointer_up(pos, MouseButton::Right, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find(menu_part::SURFACE).is_some(),
            "context menu still opens on right-click"
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            input_is_focused(&state, window, cx),
            "context menu dismissal returns focus to the input, not the button"
        );
        assert!(!is_focused(window, "quiet"));
    });
}

// A touch tap synthesizes a primary press and release: it activates the button
// and leaves focus on the input.
#[gpui_kit::test]
fn touch_tap_on_a_button_that_does_not_take_focus_clicks_without_stealing_focus(
    cx: &mut TestAppContext,
) {
    let inputs = Inputs::default();
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let inputs = inputs.clone();
        let clicks = clicks.clone();
        move |window, cx| {
            let state = inputs.retained(window, cx);
            let clicks = clicks.clone();
            vec![
                Input::new(&state).into_any_element(),
                Button::new("quiet")
                    .label("Bold")
                    .focus_on_press(false)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    let state = inputs.get();
    on(cx, window, |window, cx| {
        window.click(input_frame_id(&state), cx);
        assert!(input_is_focused(&state, window, cx));

        let position = bounds_of(window, "quiet").center();
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            window.dispatch_event(
                TouchEvent {
                    id: TouchId(1),
                    phase,
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        }
        assert!(
            input_is_focused(&state, window, cx),
            "touch tap must leave the input focused"
        );
        assert!(!is_focused(window, "quiet"));
    });
    assert_eq!(clicks.get(), 1);
}

// Disabled, disabled-focusable and loading buttons with focus_on_press(false)
// stay inert and leave focus on the input across left and right presses.
#[gpui_kit::test]
fn inert_buttons_with_focus_on_press_false_keep_input_focus(cx: &mut TestAppContext) {
    let inputs = Inputs::default();
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let inputs = inputs.clone();
        let clicks = clicks.clone();
        move |window, cx| {
            let state = inputs.retained(window, cx);
            let count = |clicks: &Rc<Cell<usize>>| {
                let clicks = clicks.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {
                    clicks.set(clicks.get() + 1);
                }
            };
            vec![
                Input::new(&state).into_any_element(),
                Button::new("disabled")
                    .label("Disabled")
                    .disabled(true)
                    .focus_on_press(false)
                    .on_click(count(&clicks))
                    .into_any_element(),
                Button::new("disabled-focusable")
                    .label("Disabled focusable")
                    .disabled_focusable(true)
                    .focus_on_press(false)
                    .on_click(count(&clicks))
                    .into_any_element(),
                Button::new("loading")
                    .label("Loading")
                    .loading(true)
                    .focus_on_press(false)
                    .on_click(count(&clicks))
                    .into_any_element(),
            ]
        }
    });
    let state = inputs.get();
    on(cx, window, |window, cx| {
        window.click(input_frame_id(&state), cx);
        assert!(input_is_focused(&state, window, cx));

        for id in ["disabled", "disabled-focusable", "loading"] {
            window.click(id, cx);
            assert!(
                input_is_focused(&state, window, cx),
                "left-clicking {id} must leave the input focused"
            );
            assert!(!is_focused(window, id));

            let pos = bounds_of(window, id).center();
            window.pointer_down(pos, MouseButton::Right, cx);
            window.pointer_up(pos, MouseButton::Right, cx);
            assert!(
                input_is_focused(&state, window, cx),
                "right-clicking {id} must leave the input focused"
            );
            assert!(!is_focused(window, id));
        }
    });
    assert_eq!(clicks.get(), 0);
}

#[gpui_kit::test]
fn prepaint_focus_transfer_under_keyboard_modality_paints_focus_visible_style(
    cx: &mut TestAppContext,
) {
    let target_focus = cx.update(|cx| cx.focus_handle());
    let transfer = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let target_focus = target_focus.clone();
        let transfer = transfer.clone();
        move |_, _| {
            let prepaint_focus = target_focus.clone();
            let prepaint_transfer = transfer.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                canvas(
                    move |_, window, cx| {
                        if prepaint_transfer.replace(false) {
                            prepaint_focus.focus(window, cx);
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_0()
                .into_any_element(),
                Button::new("target")
                    .label("Target")
                    .track_focus(&target_focus)
                    .into_any_element(),
            ]
        }
    });

    // Establish keyboard modality on "before" while "target" remains unfocused.
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(window.last_input_was_keyboard());
        assert!(!target_focus.is_focused(window));

        let stroke = cx.fluent().colors.neutral_stroke_1;
        let target_bounds = bounds_of(window, "target");
        let rest_boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|b| b.bounds == target_bounds)
            .collect();
        assert!(
            rest_boxes.iter().any(|b| b.border_color == stroke),
            "unfocused secondary button should paint its rest border"
        );
    });

    // Transfer focus to "target" during prepaint on a single draw frame:
    // render runs while "target" is unfocused, then prepaint focuses it before paint.
    transfer.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.last_input_was_keyboard());
        assert!(target_focus.is_focused(window));

        let target_bounds = bounds_of(window, "target");
        let focused_boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|b| b.bounds == target_bounds)
            .collect();
        assert!(!focused_boxes.is_empty());
        assert!(
            focused_boxes.iter().all(|b| b.border_color.a == 0.),
            "focus_visible must clear the rest border even when focus transfers in prepaint"
        );
    });
}
