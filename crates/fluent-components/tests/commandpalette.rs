//! Layout, keyboard, pointer and accessibility tests for the palette.

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{
    PaintedBox, SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, painted_boxes,
};
use fluent_assets::IconName;
use fluent_components::commandpalette::part;
use fluent_components::menu::part as menu_part;
use fluent_components::{
    Button, CommandPalette, CommandPaletteEvent, CommandPaletteState, PaletteGroup, PaletteItem,
    TitleBar,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, FocusHandle, InteractiveElement as _,
    IntoElement as _, Keystroke, Pixels, Size, Styled as _, Subscription, TestAppContext, Window,
    div, px, size,
};

struct Stage {
    window: AnyWindowHandle,
    palette: Entity<CommandPaletteState>,
    outside: FocusHandle,
    events: Rc<RefCell<Vec<CommandPaletteEvent>>>,
    _subscription: Subscription,
}

fn items() -> [PaletteGroup; 2] {
    [
        PaletteGroup::new("Recently used")
            .item(PaletteItem::new("last", "Last used").icon(IconName::Document)),
        PaletteGroup::new("Editing")
            .item(PaletteItem::new("disabled", "A disabled item").disabled(true))
            .item(
                PaletteItem::new("first", "Alphabetically first")
                    .shortcut([Keystroke::parse("ctrl-s").unwrap()]),
            ),
    ]
}

fn stage(
    cx: &mut TestAppContext,
    viewport: Size<Pixels>,
    results: impl IntoIterator<Item = PaletteGroup>,
) -> Stage {
    cx.update(|cx| cx.set_reduce_motion(true));
    let outside = cx.update(|cx| cx.focus_handle());
    let slot = Rc::new(RefCell::new(None::<Entity<CommandPaletteState>>));
    let window = mount(cx, viewport, {
        let outside = outside.clone();
        let slot = slot.clone();
        move |_, _| {
            let palette = slot.borrow();
            let target = div()
                .id("outside")
                .test_support()
                .track_focus(&outside)
                .w(px(20.))
                .h(px(20.))
                .into_any_element();
            let overlay = palette
                .as_ref()
                .map(|palette| CommandPalette::new("palette", palette).into_any_element());
            std::iter::once(target).chain(overlay).collect()
        }
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    let (palette, subscription) = on(cx, window, |window, cx| {
        let palette = cx.new(|cx| CommandPaletteState::new(window, cx));
        let subscription = window.subscribe(&palette, cx, {
            let events = events.clone();
            let outside = outside.clone();
            move |_, event, window, _| {
                if matches!(event, CommandPaletteEvent::Run(_)) {
                    assert!(outside.is_focused(window), "focus restored before Run");
                }
                events.borrow_mut().push(event.clone());
            }
        });
        *slot.borrow_mut() = Some(palette.clone());
        outside.focus(window, cx);
        palette.update(cx, |state, cx| {
            state.set_results(results, cx);
            state.open(window, cx);
        });
        window.render_frame(cx);
        window.render_frame(cx);
        (palette, subscription)
    });
    Stage {
        window,
        palette,
        outside,
        events,
        _subscription: subscription,
    }
}

fn key(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
}

#[gpui_kit::test]
fn placement_surface_and_menu_geometry(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    on(cx, stage.window, |window, cx| {
        let theme = cx.fluent();
        let surface = bounds_of(window, "palette");
        let field = bounds_of(window, part::QUERY);
        let divider = bounds_of(window, part::DIVIDER);
        let row = bounds_of(window, "last");
        assert_eq!(surface.size.width, px(600.));
        assert_eq!(surface.center().x, px(320.));
        assert_eq!(
            surface.top() - TitleBar::content_bounds(window).top(),
            px(8.)
        );
        assert_eq!(field.top() - surface.top(), px(4.));
        assert_eq!(field.left() - surface.left(), px(4.));
        assert_eq!(surface.right() - field.right(), px(4.));
        assert_eq!(field.size.height, px(32.));
        assert_eq!(divider.size.height, px(1.));
        assert_eq!(row.size.height, px(32.));
        assert_eq!(row.left() - surface.left(), px(4.));
        assert_eq!(surface.right() - row.right(), px(4.));
        let trailing = window
            .within("first")
            .find(menu_part::SECONDARY_CONTENT)
            .bounds();
        assert_eq!(row.right() - trailing.right(), px(6.));
        let icon = window.within("last").find(menu_part::ICON).bounds();
        assert_eq!(icon.left() - row.left(), px(6.));
        assert_eq!(icon.size, size(px(20.), px(20.)));
        let heading = window
            .within(part::RESULTS)
            .find((part::HEADING, 0usize))
            .bounds();
        assert_eq!(heading.size.height, px(32.));
        assert_eq!(heading.top() - divider.bottom(), px(4.));
        let painting = painted_boxes(window);
        assert!(painting.iter().any(|quad| quad.bounds == surface
            && quad.has_background(theme.colors.neutral_background_1)
            && quad.has_uniform_radius(px(8.))));
        assert!(
            painting.iter().any(|quad| {
                quad.border_color == theme.colors.neutral_stroke_2
                    && quad.has_uniform_border(theme.stroke.thin)
            }),
            "surface should have a 1px neutralStroke2 outline"
        );
        assert!(painting.iter().any(|quad| quad.bounds == row
            && quad.has_background(theme.colors.neutral_background_1_hover)
            && quad.has_uniform_radius(px(4.))));
        assert_eq!(theme.spacing.horizontal.s, px(8.));
        assert_eq!(theme.typography.body_1.size, px(14.));
        assert_eq!(theme.typography.body_1.line_height, px(20.));
        assert_eq!(theme.typography.caption_1.size, px(12.));
        assert_eq!(theme.typography.caption_1.line_height, px(16.));
        assert_eq!(theme.spacing.vertical.m_nudge, px(10.));
        assert_eq!(theme.duration.slower.as_millis(), 400);
    });
}

#[gpui_kit::test]
fn keyboard_selection_keeps_the_editor_and_returns_focus_before_run(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    on(cx, stage.window, |window, cx| {
        let editor = window.focused(cx).expect("the query has focus");
        assert_ne!(editor, stage.outside);
        for stroke in ["down", "up", "up", "tab", "shift-tab"] {
            key(window, stroke, cx);
            assert!(editor.is_focused(window));
        }
        key(window, "enter", cx);
        assert!(!stage.palette.read(cx).is_open());
        assert!(stage.outside.is_focused(window));
    });
    assert_eq!(
        *stage.events.borrow(),
        [
            CommandPaletteEvent::Dismissed,
            CommandPaletteEvent::Run("first".into()),
        ]
    );
}

#[gpui_kit::test]
fn query_edits_do_not_change_the_results_and_home_end_edit_the_query(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    on(cx, stage.window, |window, cx| {
        stage
            .palette
            .update(cx, |state, cx| state.set_query("xyz", window, cx));
    });
    for stroke in ["home", "a", "end", "b"] {
        on(cx, stage.window, |window, cx| key(window, stroke, cx));
    }
    on(cx, stage.window, |window, cx| {
        assert_eq!(stage.palette.read(cx).query(cx), "axyzb");
        assert!(bounds_of(window, "last").top() < bounds_of(window, "first").top());
        key(window, "escape", cx);
        assert!(stage.outside.is_focused(window));
    });
    assert_eq!(
        *stage.events.borrow(),
        [
            CommandPaletteEvent::QueryChange("axyz".into()),
            CommandPaletteEvent::QueryChange("axyzb".into()),
            CommandPaletteEvent::Dismissed,
        ]
    );
}

#[gpui_kit::test]
fn disabled_click_is_inert_enabled_click_runs_and_outside_click_dismisses(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    on(cx, stage.window, |window, cx| {
        window.click("disabled", cx);
        assert!(stage.palette.read(cx).is_open());
        window.click("first", cx);
        assert!(!stage.palette.read(cx).is_open());
        stage.palette.update(cx, |state, cx| state.open(window, cx));
        window.render_frame(cx);
        window.click("outside", cx);
        assert!(!stage.palette.read(cx).is_open());
        assert!(stage.outside.is_focused(window));
    });
    assert_eq!(
        *stage.events.borrow(),
        [
            CommandPaletteEvent::Dismissed,
            CommandPaletteEvent::Run("first".into()),
            CommandPaletteEvent::Dismissed,
        ]
    );
}

/// A best match that cannot run, before one that can.
fn unavailable_first() -> PaletteGroup {
    PaletteGroup::ungrouped()
        .item(PaletteItem::new("next", "Find next").disabled(true))
        .item(PaletteItem::new("replace", "Find and replace"))
}

#[gpui_kit::test]
fn a_disabled_best_match_is_selected_and_runs_nothing(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, [unavailable_first()]);
    common::activate(cx, stage.window);
    on(cx, stage.window, |window, cx| {
        let editor = window.focused(cx).expect("the query has focus");
        assert_eq!(window.find("next").selected(), Some(true));
        assert_eq!(window.find("next").disabled(), Some(true));
        key(window, "enter", cx);
        window.click("next", cx);
        window.render_frame(cx);
        assert!(stage.palette.read(cx).is_open());
        assert!(editor.is_focused(window));
        assert_eq!(window.find("next").selected(), Some(true));
        assert!(stage.events.borrow().is_empty());
        // Both arrows go through it, and round the ends.
        for id in ["replace", "next"] {
            key(window, "down", cx);
            assert_eq!(window.find(id).selected(), Some(true));
        }
        for id in ["replace", "next", "replace"] {
            key(window, "up", cx);
            assert_eq!(window.find(id).selected(), Some(true));
        }
        key(window, "enter", cx);
    });
    assert_eq!(
        *stage.events.borrow(),
        [
            CommandPaletteEvent::Dismissed,
            CommandPaletteEvent::Run("replace".into()),
        ]
    );
}

#[gpui_kit::test]
fn a_disabled_selection_has_a_ring_inside_its_row_and_no_highlight(cx: &mut TestAppContext) {
    use fluent_components::{FluentSize, change_control_size};
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;

    let stage = stage(cx, size(px(320.), px(480.)), [unavailable_first()]);
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        for (tier, direction, scale) in [
            (FluentSize::Medium, LayoutDirection::Ltr, 1.),
            (FluentSize::Small, LayoutDirection::Rtl, 2.),
        ] {
            cx.update(|cx| {
                FluentTheme::change(appearance, cx);
                FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
                change_control_size(tier, cx);
                direction.set_global(cx);
            });
            on(cx, stage.window, |window, cx| {
                window.render_frame(cx);
                let case = format!("{appearance:?} {tier:?}");
                let (ring, width, radius, rest, highlight) = {
                    let theme = cx.fluent();
                    (
                        theme.colors.stroke_focus_2,
                        theme.stroke.thick,
                        theme.radius.medium,
                        theme.colors.neutral_background_1,
                        theme.colors.neutral_background_1_hover,
                    )
                };
                let boxes = |window: &Window, id: &'static str| {
                    let row = bounds_of(window, id);
                    let mut painted = painted_boxes(window);
                    painted.retain(|painted| painted.bounds == row);
                    painted
                };
                let is_ring = |painted: &PaintedBox| {
                    painted.border_color == ring
                        && painted.has_uniform_border(width)
                        && painted.has_uniform_radius(radius)
                };
                let next = boxes(window, "next");
                assert!(next.iter().any(is_ring), "{case}: {next:#?}");
                assert!(next.iter().any(|painted| painted.has_background(rest)));
                assert!(
                    !next.iter().any(|painted| painted.has_background(highlight)),
                    "{case}: {next:#?}"
                );
                // An enabled selection has the highlight alone.
                key(window, "down", cx);
                assert!(!boxes(window, "next").iter().any(is_ring), "{case}");
                let replace = boxes(window, "replace");
                assert!(!replace.iter().any(is_ring), "{case}");
                assert!(
                    replace
                        .iter()
                        .any(|painted| painted.has_background(highlight)),
                    "{case}: {replace:#?}"
                );
                key(window, "up", cx);

                // Whole device pixels at any display scale.
                for device in [1.25, 1.5, 2., 1.] {
                    window.set_scale_factor(device);
                    window.render_frame(cx);
                    let ring = painted_boxes(window)
                        .into_iter()
                        .find(|painted| {
                            painted.border_color == ring && painted.has_uniform_radius(radius)
                        })
                        .expect("the disabled selection has a ring");
                    let edge = ring.border_widths[0].as_f32() * device;
                    assert!(
                        ring.has_uniform_border(ring.border_widths[0]),
                        "{case}: {ring:?}"
                    );
                    assert!(
                        edge == edge.round() && (edge - width.as_f32() * device).abs() <= 0.5,
                        "{case} at {device}x: {edge}"
                    );
                }
            });
        }
    }
}

#[gpui_kit::test]
fn large_results_use_viewport_width_height_and_virtual_rows(cx: &mut TestAppContext) {
    let group = (0..10_000).fold(PaletteGroup::ungrouped(), |group, i| {
        group.item(PaletteItem::new(format!("row-{i}"), format!("Result {i}")))
    });
    let stage = stage(cx, size(px(500.), px(400.)), [group]);
    on(cx, stage.window, |window, cx| {
        let surface = bounds_of(window, "palette");
        assert_eq!(surface.size.width, px(468.));
        // Five whole rows between the strips. At the start half a row peeks out.
        assert_eq!(surface.size.height, px(237.));
        assert_eq!(surface.left(), px(16.));
        assert!(window.try_find("row-0").is_some());
        assert!(window.try_find("row-100").is_none());
        key(window, "pagedown", cx);
        assert_eq!(window.find("row-5").selected(), Some(true));
        common::assert_arrows(window, true, true);
        assert_eq!(bounds_of(window, "palette").size.height, px(237.));
        key(window, "pageup", cx);
        assert_eq!(window.find("row-0").selected(), Some(true));
        key(window, "up", cx);
        assert!(window.try_find("row-9999").is_some());
        assert!(window.try_find("row-0").is_none());
        key(window, "enter", cx);
    });
    assert!(
        stage
            .events
            .borrow()
            .contains(&CommandPaletteEvent::Run("row-9999".into()))
    );
}

#[gpui_kit::test]
fn empty_results_are_usable_and_replaceable(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, []);
    on(cx, stage.window, |window, cx| {
        assert_eq!(bounds_of(window, part::EMPTY).size.height, px(48.));
        key(window, "down", cx);
        key(window, "enter", cx);
        assert!(stage.palette.read(cx).is_open());
        stage
            .palette
            .update(cx, |state, cx| state.set_results(items(), cx));
        window.render_frame(cx);
        key(window, "enter", cx);
    });
    assert!(
        stage
            .events
            .borrow()
            .contains(&CommandPaletteEvent::Run("last".into()))
    );
}

#[gpui_kit::test]
fn the_query_reports_expanded_while_the_palette_is_open(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    let check = |cx: &mut TestAppContext| {
        let nodes = announced(cx, stage.window);
        let (_, query) = nodes
            .iter()
            .find(|(_, aria)| aria["role"] == "EditableComboBox")
            .expect("the palette query");
        assert_eq!(query["label"], "Search commands");
        assert_eq!(query["expanded"], true);
        assert_eq!(announced_node(&nodes, part::RESULTS)["role"], "ListBox");
    };
    check(cx);
    on(cx, stage.window, |_, cx| {
        stage
            .palette
            .update(cx, |state, cx| state.set_results([], cx));
    });
    check(cx);
    on(cx, stage.window, |window, cx| key(window, "escape", cx));
    let nodes = announced(cx, stage.window);
    assert!(
        !nodes
            .iter()
            .any(|(_, aria)| aria["role"] == "EditableComboBox")
    );
}

#[gpui_kit::test]
fn accessible_dialog_names_the_editor_list_and_options(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    common::activate(cx, stage.window);
    let tree = announced(cx, stage.window);
    assert_eq!(announced_node(&tree, "palette")["role"], "Dialog");
    assert_eq!(announced_node(&tree, "palette")["label"], "Command palette");
    let combobox = tree
        .iter()
        .find(|(_, aria)| aria["role"] == "EditableComboBox")
        .map(|(_, aria)| aria)
        .expect("query input is an EditableComboBox");
    assert_ne!(
        combobox["label"], "Command palette",
        "query input should not duplicate the dialog label: {combobox}"
    );
    assert_eq!(announced_node(&tree, part::RESULTS)["role"], "ListBox");
    let headings: Vec<_> = tree
        .iter()
        .filter(|(_, aria)| aria["role"] == "Heading")
        .map(|(_, aria)| aria["level"].as_u64())
        .collect();
    // Level 3, counted from 0.
    assert_eq!(headings, [Some(2), Some(2)]);
    let selected = announced_node(&tree, "last");
    assert_eq!(selected["role"], "ListBoxOption");
    assert_eq!(selected["selected"], true);
    let status = announced_node(&tree, "command-palette-result-count");
    assert_eq!(status["role"], "Status");
    assert!(
        status.get("label").is_none(),
        "non-keyboard open is silent: {status}"
    );
    assert!(
        status.get("value").is_none(),
        "non-keyboard open is silent: {status}"
    );
    on(cx, stage.window, |window, cx| {
        assert_eq!(window.find("disabled").disabled(), Some(true));
        key(window, "down", cx);
    });
    let on_disabled = announced(cx, stage.window);
    assert_eq!(announced_node(&on_disabled, "disabled")["selected"], true);
    let status = announced_node(&on_disabled, "command-palette-result-count");
    assert_eq!(status["label"], "A disabled item, disabled, 2 of 3");
    on(cx, stage.window, |window, cx| key(window, "down", cx));
    let after_down = announced(cx, stage.window);
    assert_eq!(announced_node(&after_down, "first")["selected"], true);
    let status = announced_node(&after_down, "command-palette-result-count");
    assert_eq!(status["label"], "Alphabetically first, 3 of 3");
    assert_eq!(status["value"], "Alphabetically first, 3 of 3");
}

#[gpui_kit::test]
fn entrance_moves_ten_pixels_and_settles_at_the_slower_duration(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    let settled = on(cx, stage.window, |window, cx| {
        let bounds = bounds_of(window, "palette");
        key(window, "escape", cx);
        bounds
    });
    cx.update(|cx| cx.set_reduce_motion(false));
    on(cx, stage.window, |window, cx| {
        stage.palette.update(cx, |state, cx| state.open(window, cx));
        window.render_frame(cx);
        let moving = bounds_of(window, "palette");
        assert_eq!(settled.top() - moving.top(), px(10.));
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    on(cx, stage.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "palette"), settled);
    });
}

#[gpui_kit::test]
fn clicking_outside_dismisses_without_activating_underlying_button(cx: &mut TestAppContext) {
    use std::cell::Cell;
    cx.update(|cx| cx.set_reduce_motion(true));
    let clicks = Rc::new(Cell::new(0usize));
    let outside = cx.update(|cx| cx.focus_handle());
    let slot = Rc::new(RefCell::new(None::<Entity<CommandPaletteState>>));
    let window = mount(cx, SMALL_WINDOW, {
        let (outside, slot, clicks) = (outside.clone(), slot.clone(), clicks.clone());
        move |_, _| {
            let palette = slot.borrow();
            let clicks = clicks.clone();
            let under = Button::new("under")
                .label("Underlying")
                .track_focus(&outside)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element();
            let overlay = palette
                .as_ref()
                .map(|palette| CommandPalette::new("palette", palette).into_any_element());
            std::iter::once(under).chain(overlay).collect()
        }
    });
    let palette = on(cx, window, |window, cx| {
        let palette = cx.new(|cx| CommandPaletteState::new(window, cx));
        *slot.borrow_mut() = Some(palette.clone());
        outside.focus(window, cx);
        palette.update(cx, |state, cx| {
            state.set_results(items(), cx);
            state.open(window, cx);
        });
        window.render_frame(cx);
        palette
    });
    on(cx, window, |window, cx| {
        window.click("under", cx);
        window.render_frame(cx);
        assert!(!palette.read(cx).is_open());
        assert_eq!(
            clicks.get(),
            0,
            "dismissing click must not activate underlying button"
        );
        assert!(outside.is_focused(window));
    });
}

#[gpui_kit::test]
fn opening_while_already_open_refocuses_query_input(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, items());
    on(cx, stage.window, |window, cx| {
        let editor = window.focused(cx).expect("query has focus");
        stage.outside.focus(window, cx);
        window.render_frame(cx);
        assert!(stage.outside.is_focused(window));
        stage.palette.update(cx, |state, cx| state.open(window, cx));
        window.render_frame(cx);
        assert!(stage.palette.read(cx).is_open());
        assert!(editor.is_focused(window));
        // Closing still restores the original previous focus captured on first open.
        key(window, "escape", cx);
        assert!(stage.outside.is_focused(window));
    });
}

#[gpui_kit::test]
fn composing_text_defers_command_palette_interceptor(cx: &mut TestAppContext) {
    use gpui_kit::ElementInputHandler;
    use gpui_kit::base::input::InputState;
    use gpui_kit::test::TestInput;

    let field: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let _obs = cx.update(|cx| {
        let field = field.clone();
        cx.observe_new::<InputState>(move |_, _, cx| {
            *field.borrow_mut() = Some(cx.entity());
        })
    });
    let stage = stage(cx, SMALL_WINDOW, items());
    let input = field.borrow().clone().expect("palette input state");
    on(cx, stage.window, |window, cx| {
        let b = bounds_of(window, part::QUERY);
        TestInput::new(ElementInputHandler::new(b, input.clone()), window)
            .compose_text(None, "に", None, cx);
        assert!(input.read(cx).is_composing());
        window.render_frame(cx);
    });
    stage.events.borrow_mut().clear();

    // While composing, movement, Tab and Enter must not navigate or execute a command.
    for stroke in [
        "down",
        "up",
        "pageup",
        "pagedown",
        "tab",
        "shift-tab",
        "enter",
    ] {
        on(cx, stage.window, |window, cx| {
            window.press(stroke, cx);
        });
        cx.run_until_parked();
        on(cx, stage.window, |window, cx| {
            window.render_frame(cx);
            assert!(
                stage.palette.read(cx).is_open(),
                "palette stays open on marked {stroke}"
            );
            assert!(
                input.read(cx).is_composing(),
                "marked text stays on {stroke}"
            );
        });
        assert!(
            stage.events.borrow().iter().all(|e| !matches!(
                e,
                CommandPaletteEvent::Run(_) | CommandPaletteEvent::Dismissed
            )),
            "no execute or dismiss on marked {stroke}: {:?}",
            stage.events.borrow()
        );
    }

    // First Escape unmarks only and keeps the palette open.
    on(cx, stage.window, |window, cx| window.press("escape", cx));
    cx.run_until_parked();
    on(cx, stage.window, |window, cx| {
        window.render_frame(cx);
        assert!(!input.read(cx).is_composing(), "first Escape unmarks text");
        assert!(
            input.read(cx).value().contains('に'),
            "unmarked text stays in query field"
        );
        assert!(
            stage.palette.read(cx).is_open(),
            "first Escape while composing must not dismiss palette"
        );
    });
    assert!(
        stage
            .events
            .borrow()
            .iter()
            .all(|e| !matches!(e, CommandPaletteEvent::Dismissed)),
        "first Escape must not emit Dismissed"
    );

    // Second Escape dismisses the palette as normal.
    on(cx, stage.window, |window, cx| window.press("escape", cx));
    cx.run_until_parked();
    on(cx, stage.window, |window, cx| {
        window.render_frame(cx);
        assert!(!stage.palette.read(cx).is_open(), "second Escape dismisses");
    });
    assert!(
        stage
            .events
            .borrow()
            .iter()
            .any(|e| matches!(e, CommandPaletteEvent::Dismissed)),
        "second Escape emits Dismissed"
    );
}

#[gpui_kit::test]
fn rtl_mirrors_command_palette_query_and_result_rows(cx: &mut TestAppContext) {
    use fluent_components::input::part as input_part;
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let stage = stage(cx, SMALL_WINDOW, items());
    on(cx, stage.window, |window, cx| {
        stage.palette.update(cx, |p, cx| p.open(window, cx));
        window.render_frame(cx);

        // Query input mirrors: search icon (CONTENT_BEFORE) sits right of FIELD.
        let icon = window
            .within(part::QUERY)
            .find(input_part::CONTENT_BEFORE)
            .bounds();
        let field = window.within(part::QUERY).find(input_part::FIELD).bounds();
        assert!(
            field.right() <= icon.left(),
            "RTL query field ({field:?}) should sit left of search icon ({icon:?})"
        );

        // Result row with icon: icon sits right of content.
        let row_icon = window.within("last").find(menu_part::ICON).bounds();
        let row_content = window.within("last").find(menu_part::CONTENT).bounds();
        assert!(
            row_content.right() <= row_icon.left(),
            "RTL palette row content ({row_content:?}) should sit left of icon ({row_icon:?})"
        );

        // Result row with shortcut: shortcut sits left of content.
        let shortcut = window
            .within("first")
            .find(menu_part::SECONDARY_CONTENT)
            .bounds();
        let first_content = window.within("first").find(menu_part::CONTENT).bounds();
        assert!(
            shortcut.right() <= first_content.left(),
            "RTL palette row shortcut ({shortcut:?}) should sit left of content ({first_content:?})"
        );
    });
}

// Opening moves focus into the palette, with a focused accessible control
// behind it and a screen reader attached: one claim a frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    use gpui_kit::{Role, StatefulInteractiveElement as _};

    let outside = cx.update(|cx| cx.focus_handle());
    let slot: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let outside = outside.clone();
        let slot = slot.clone();
        move |_, _| {
            let target = div()
                .id("outside")
                .role(Role::Button)
                .aria_label("Open")
                .test_support()
                .track_focus(&outside)
                .w(px(20.))
                .h(px(20.))
                .into_any_element();
            let overlay = slot
                .borrow()
                .as_ref()
                .map(|palette| CommandPalette::new("palette", palette).into_any_element());
            std::iter::once(target).chain(overlay).collect()
        }
    });
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        let palette = cx.new(|cx| CommandPaletteState::new(window, cx));
        *slot.borrow_mut() = Some(palette.clone());
        outside.focus(window, cx);
        window.render_frame(cx);
        common::assert_accessible_focus(window);
        palette.update(cx, |state, cx| {
            state.set_results(Vec::<PaletteGroup>::new(), cx);
            state.open(window, cx);
        });
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
        assert!(window.try_find(part::QUERY).is_some());
    });
    on(cx, window, |window, cx| {
        window.press("escape", cx);
        window.draw(cx).clear(cx);
        assert!(window.try_find(part::QUERY).is_none());
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn live_status_announces_active_command_paging_filtering_empty_and_two_palettes(
    cx: &mut TestAppContext,
) {
    use common::{announced_statuses, assert_single_status};
    use gpui_kit::ElementInputHandler;
    use gpui_kit::base::input::InputState;
    use gpui_kit::test::TestInput;

    let field: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let _obs = cx.update(|cx| {
        let field = field.clone();
        cx.observe_new::<InputState>(move |_, _, cx| {
            *field.borrow_mut() = Some(cx.entity());
        })
    });

    // Virtualized 30-item list: single Status node announces initial command, Down, PageDown, PageUp, Up wrap.
    let mut many = PaletteGroup::new("Commands");
    for ix in 0..30 {
        many = many.item(PaletteItem::new(
            format!("cmd-{ix}"),
            format!("Command {ix:02}"),
        ));
    }
    let stage = stage(cx, SMALL_WINDOW, [many]);
    common::activate(cx, stage.window);
    let input = field.borrow().clone().expect("palette input");
    // Non-keyboard open stays silent until keyboard navigation or committed query filtering.
    let status_id = assert_single_status(&announced_statuses(cx, stage.window), None);

    on(cx, stage.window, |window, cx| key(window, "down", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Command 01, 2 of 30")
        ),
        status_id
    );

    on(cx, stage.window, |window, cx| key(window, "pagedown", cx));
    let paged = announced_statuses(cx, stage.window);
    assert_eq!(paged.len(), 1);
    assert_eq!(paged[0].0, status_id);
    let paged_label = paged[0].2["label"].as_str().expect("paged label");
    assert!(
        paged_label.ends_with(" of 30") && paged_label != "Command 01, 2 of 30",
        "PageDown should advance active command: {paged_label}"
    );
    assert_eq!(paged[0].2["value"].as_str(), Some(paged_label));

    on(cx, stage.window, |window, cx| key(window, "pageup", cx));
    on(cx, stage.window, |window, cx| key(window, "pageup", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Command 00, 1 of 30")
        ),
        status_id
    );
    // Clamped PageUp leaves payload identical.
    on(cx, stage.window, |window, cx| key(window, "pageup", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Command 00, 1 of 30")
        ),
        status_id
    );
    // Up wraps to the last command.
    on(cx, stage.window, |window, cx| key(window, "up", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Command 29, 30 of 30")
        ),
        status_id
    );

    // Duplicate command names with distinct IDs update position.
    on(cx, stage.window, |window, cx| {
        stage.palette.update(cx, |state, cx| {
            state.set_results(
                [PaletteGroup::ungrouped()
                    .item(PaletteItem::new("dup-1", "Repeat"))
                    .item(PaletteItem::new("dup-2", "Repeat"))],
                cx,
            );
        });
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Repeat, 1 of 2")
        ),
        status_id
    );
    on(cx, stage.window, |window, cx| key(window, "down", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Repeat, 2 of 2")
        ),
        status_id
    );

    // Disabled items are announced like any other; empty results say "0 results".
    on(cx, stage.window, |window, cx| {
        stage.palette.update(cx, |state, cx| {
            state.set_results(
                [PaletteGroup::ungrouped()
                    .item(PaletteItem::new("d1", "Locked 1").disabled(true))
                    .item(PaletteItem::new("d2", "Locked 2").disabled(true))],
                cx,
            );
        });
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Locked 1, disabled, 1 of 2")
        ),
        status_id
    );
    on(cx, stage.window, |window, cx| {
        stage
            .palette
            .update(cx, |state, cx| state.set_results([], cx));
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, stage.window), Some("0 results")),
        status_id
    );

    // Restore results, then verify IME composition and blur suppress status output.
    on(cx, stage.window, |window, cx| {
        stage
            .palette
            .update(cx, |state, cx| state.set_results(items(), cx));
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Last used, 1 of 3")
        ),
        status_id
    );
    on(cx, stage.window, |window, cx| {
        let bounds = bounds_of(window, part::QUERY);
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .compose_text(None, "l", None, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, stage.window), None),
        status_id
    );
    on(cx, stage.window, |window, cx| {
        let bounds = bounds_of(window, part::QUERY);
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .commit_text("l", cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, stage.window),
            Some("Last used, 1 of 3")
        ),
        status_id
    );

    // Moving focus outside the open palette suppresses its status.
    on(cx, stage.window, |window, cx| {
        stage.outside.focus(window, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, stage.window), None),
        status_id
    );

    // Closing removes the palette status completely.
    on(cx, stage.window, |window, cx| {
        stage
            .palette
            .update(cx, |state, cx| state.close(window, cx));
        window.render_frame(cx);
    });
    assert!(announced_statuses(cx, stage.window).is_empty());

    // Two palettes in one window have distinct status paths and only the open focused one speaks.
    let first: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
    let second: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
    let dual = mount(cx, SMALL_WINDOW, {
        let (first, second) = (first.clone(), second.clone());
        move |window, cx| {
            let a = first
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| CommandPaletteState::new(window, cx)))
                .clone();
            let b = second
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| CommandPaletteState::new(window, cx)))
                .clone();
            vec![
                CommandPalette::new("palette-a", &a).into_any_element(),
                CommandPalette::new("palette-b", &b).into_any_element(),
            ]
        }
    });
    let first = first.borrow().clone().unwrap();
    let second = second.borrow().clone().unwrap();
    common::activate(cx, dual);
    on(cx, dual, |window, cx| {
        // Put the window in keyboard modality so keyboard-triggered opens announce immediately.
        let _ = window.dispatch_keystroke(Keystroke::parse("cmd-k").unwrap(), cx);
        first.update(cx, |state, cx| {
            state.set_results(
                [PaletteGroup::ungrouped().item(PaletteItem::new("a", "Alpha"))],
                cx,
            );
            state.open(window, cx);
        });
        second.update(cx, |state, cx| {
            state.set_results(
                [PaletteGroup::ungrouped().item(PaletteItem::new("b", "Beta"))],
                cx,
            );
        });
        window.render_frame(cx);
    });
    let id_a = assert_single_status(&announced_statuses(cx, dual), Some("Alpha, 1 of 1"));
    on(cx, dual, |window, cx| {
        first.update(cx, |state, cx| state.close(window, cx));
        let _ = window.dispatch_keystroke(Keystroke::parse("cmd-k").unwrap(), cx);
        second.update(cx, |state, cx| state.open(window, cx));
        window.render_frame(cx);
    });
    let id_b = assert_single_status(&announced_statuses(cx, dual), Some("Beta, 1 of 1"));
    assert_ne!(id_a, id_b);
}

#[gpui_kit::test]
fn live_status_probe_pointer_open_is_silent_and_keyboard_open_announces(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    cx.update(|cx| cx.set_reduce_motion(true));
    let palette: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let palette = palette.clone();
        move |window, cx| {
            let state = palette
                .borrow_mut()
                .get_or_insert_with(|| {
                    let s = cx.new(|cx| CommandPaletteState::new(window, cx));
                    s.update(cx, |state, cx| state.set_results(items(), cx));
                    s
                })
                .clone();
            let opener = Button::new("opener")
                .label("Open commands")
                .on_click({
                    let state = state.clone();
                    move |_, window, cx| {
                        state.update(cx, |state, cx| {
                            state.set_results(items(), cx);
                            state.open(window, cx);
                        });
                    }
                })
                .into_any_element();
            let overlay = CommandPalette::new("palette", &state).into_any_element();
            vec![opener, overlay]
        }
    });
    common::activate(cx, window);

    // Opening the palette by clicking its opener button must be silent.
    on(cx, window, |window, cx| {
        window.click("opener", cx);
    });
    let status_id = assert_single_status(&announced_statuses(cx, window), None);

    // Keyboard navigation after pointer open announces the newly highlighted command.
    on(cx, window, |window, cx| key(window, "down", cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, window),
            Some("A disabled item, disabled, 2 of 3")
        ),
        status_id
    );

    // Close, then open by keyboard activation on the button: announces the first command.
    on(cx, window, |window, cx| {
        key(window, "escape", cx);
        window.press("enter", cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, window), Some("Last used, 1 of 3")),
        status_id
    );
}

#[gpui_kit::test]
fn the_palette_uses_the_app_catalogue_for_names_and_live_messages(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText as Msg, TextOverrides};

    let stage = stage(cx, SMALL_WINDOW, items());
    common::activate(cx, stage.window);
    on(cx, stage.window, |window, cx| {
        TextOverrides::new(|key| {
            Some(match key {
                Msg::CommandPalette => "Commandes".into(),
                Msg::Results => "Résultats".into(),
                Msg::OptionAnnouncement {
                    name,
                    position,
                    count,
                    ..
                } => format!("{position} sur {count} • {name}").into(),
                _ => return None,
            })
        })
        .install(cx);
        key(window, "down", cx);
    });
    let tree = announced(cx, stage.window);
    assert_eq!(announced_node(&tree, "palette")["label"], "Commandes");
    assert_eq!(announced_node(&tree, part::RESULTS)["label"], "Résultats");
    assert_eq!(
        announced_node(&tree, "command-palette-result-count")["label"],
        "2 sur 3 • A disabled item"
    );
}

#[gpui_kit::test]
fn compact_palette_pages_by_the_visible_row_count(cx: &mut TestAppContext) {
    let stage = stage(cx, size(px(500.), px(400.)), [files(40)]);
    on(cx, stage.window, |window, cx| {
        fluent_components::change_control_size(fluent_components::FluentSize::Small, cx);
        window.render_frame(cx);
        let heading = window
            .within(part::RESULTS)
            .find((part::HEADING, 0usize))
            .bounds();
        assert_eq!(heading.size.height, px(24.));
        assert_eq!(bounds_of(window, "row-0").size.height, px(24.));
        assert_eq!(bounds_of(window, part::QUERY).size.height, px(24.));
        key(window, "pagedown", cx);
        assert_eq!(window.find("row-7").selected(), Some(true));
        key(window, "pageup", cx);
        assert_eq!(window.find("row-0").selected(), Some(true));
    });
}

/// A heading and `count` files with an icon and a shortcut.
fn files(count: usize) -> PaletteGroup {
    (0..count).fold(PaletteGroup::new("Files"), |group, i| {
        group.item(
            PaletteItem::new(format!("row-{i}"), format!("File {i}"))
                .icon(IconName::Document)
                .shortcut([Keystroke::parse("ctrl-s").unwrap()]),
        )
    })
}

/// The box the result rows are shown in: the listbox below its top gap.
fn rows_box(window: &Window, cx: &App) -> Bounds<Pixels> {
    let gap = cx.fluent().spacing.vertical.xs;
    if window.try_find("popup-scroll-up").is_some() {
        return common::list_viewport(window, part::RESULTS);
    }
    let mut rows = common::list_viewport(window, part::RESULTS);
    rows.origin.y += gap;
    rows.size.height -= gap;
    rows
}

/// The scrollbar's thumb, if one was painted over the results.
fn thumb(window: &Window, cx: &App) -> Option<PaintedBox> {
    let theme = cx.fluent();
    let results = bounds_of(window, part::RESULTS);
    painted_boxes(window).into_iter().find(|painted| {
        painted.has_background(theme.colors.scrollbar_overlay)
            && painted.bounds.size.width == theme.spacing.horizontal.s_nudge
            && painted.bounds.top() >= results.top()
            && painted.bounds.bottom() <= results.bottom()
    })
}

fn near(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() < px(0.1)
}

/// Whole rows fill the space between both arrows. At either end the
/// returned strip shows part of the next row at the scrolling edge.
fn assert_whole_rows(window: &Window, cx: &App, count: usize, context: &str) {
    let area = rows_box(window, cx);
    let mut rows: Vec<_> = window
        .try_find((part::HEADING, 0usize))
        .map(|heading| heading.bounds())
        .into_iter()
        .collect();
    rows.extend((0..count).filter_map(|i| Some(window.try_find(format!("row-{i}"))?.bounds())));
    // The list also lays out a row that ends where the results begin.
    rows.retain(|row| row.bottom() > area.top() + px(0.1) && row.top() < area.bottom() - px(0.1));
    assert!(!rows.is_empty(), "{context}: no rows");
    let height = rows[0].size.height;
    let up = window.try_find("popup-scroll-up").is_some();
    let down = window.try_find("popup-scroll-down").is_some();
    let mut area = area;
    if up != down {
        let strip = px(16.);
        area.size.height -= strip;
        if up {
            area.origin.y += strip;
            rows.remove(0);
        } else {
            rows.pop();
        }
    }
    assert!(
        near(rows[0].top(), area.top()),
        "{context}: {rows:?} in {area:?}"
    );
    for pair in rows.windows(2) {
        assert!(near(pair[1].size.height, height), "{context}: {pair:?}");
        assert!(near(pair[1].top(), pair[0].bottom()), "{context}: {pair:?}");
    }
    let last = rows.last().unwrap();
    assert!(
        near(last.bottom(), area.bottom()),
        "{context}: {last:?} in {area:?}"
    );
}

#[gpui_kit::test]
fn overflowing_results_show_whole_rows_and_a_scrollbar(cx: &mut TestAppContext) {
    use fluent_components::{
        FluentSize::{Medium, Small},
        change_control_size,
    };
    use fluent_theme::{
        FluentAppearance::{HighContrast, Light},
        FluentTheme,
    };
    use gpui_kit::base::{
        LayoutDirection::{Ltr, Rtl},
        Scrollbar,
    };

    for (viewport, tier, text_scale, direction, appearance) in [
        ((1280., 800.), Medium, 1., Ltr, Light),
        ((480., 320.), Medium, 1.5, Rtl, Light),
        ((320., 480.), Medium, 2., Rtl, HighContrast),
        ((480., 320.), Small, 1., Rtl, HighContrast),
        ((1280., 800.), Small, 1.5, Ltr, HighContrast),
        ((320., 480.), Small, 2., Ltr, Light),
    ] {
        let context = format!("{viewport:?} {tier:?} {text_scale}x {direction:?} {appearance:?}");
        cx.update(|cx| {
            fluent_components::init(cx);
            FluentTheme::change(appearance, cx);
            FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx);
            change_control_size(tier, cx);
            direction.set_global(cx);
        });
        let stage = stage(cx, size(px(viewport.0), px(viewport.1)), [files(60)]);
        on(cx, stage.window, |window, cx| {
            let first = (rows_box(window, cx), bounds_of(window, "row-0"));
            let first_thumb = thumb(window, cx).map(|thumb| thumb.bounds);
            assert!(first_thumb.is_some(), "{context}: no thumb at first");
            window.render_frame(cx);
            let area = rows_box(window, cx);
            let row = bounds_of(window, "row-0");
            assert_eq!(first, (area, row), "{context}: moved after a frame");
            assert_whole_rows(window, cx, 60, &context);
            assert!(
                row.size.height >= cx.fluent().typography.caption_1.line_height,
                "{context}: {row:?}"
            );

            let thumb = thumb(window, cx).expect(&context);
            assert_eq!(first_thumb, Some(thumb.bounds), "{context}");
            assert!(
                cx.fluent().colors.scrollbar_overlay != cx.fluent().colors.neutral_background_1,
                "{context}"
            );
            // At the end edge, with the whole track beside the rows.
            let inset = cx.fluent().spacing.horizontal.xs;
            let shortcut = window
                .within("row-0")
                .find(menu_part::SECONDARY_CONTENT)
                .bounds();
            if direction.is_rtl() {
                assert_eq!(thumb.bounds.left(), area.left() + inset, "{context}");
                assert_eq!(row.left(), area.left() + Scrollbar::width());
                assert_eq!(row.right(), area.right(), "{context}");
                assert!(shortcut.left() >= row.left(), "{context}");
            } else {
                assert_eq!(thumb.bounds.right(), area.right() - inset, "{context}");
                assert_eq!(row.right(), area.right() - Scrollbar::width());
                assert_eq!(row.left(), area.left(), "{context}");
                assert!(shortcut.right() <= row.right(), "{context}");
            }
        });
    }
}

#[gpui_kit::test]
fn the_keyboard_moves_by_whole_rows(cx: &mut TestAppContext) {
    use fluent_theme::FluentTheme;

    // At 1.5 device pixels to a pixel a row of scaled text is a fraction tall,
    // so a page is not an exact division.
    for (text_scale, device_scale) in [(1., 2.), (1.12, 1.5), (1.3, 1.5), (2., 1.25)] {
        cx.update(|cx| {
            fluent_components::init(cx);
            FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx);
        });
        let stage = stage(cx, size(px(480.), px(480.)), [files(60)]);
        on(cx, stage.window, |window, cx| {
            window.set_scale_factor(device_scale);
            window.render_frame(cx);
            let area = rows_box(window, cx);
            let page = (area.size.height / bounds_of(window, "row-0").size.height).floor() as usize;
            let popup = bounds_of(window, "palette");
            assert!(page > 1);
            let step = |window: &mut Window, stroke: &str, expected: usize, cx: &mut App| {
                key(window, stroke, cx);
                let context = format!("{text_scale}x at {device_scale} {stroke} to {expected}");
                let id = format!("row-{expected}");
                let row = window.find(id.clone());
                assert_eq!(row.selected(), Some(true), "{context}");
                let row = row.bounds();
                let area = rows_box(window, cx);
                assert!(
                    row.top() > area.top() - px(0.1) && row.bottom() < area.bottom() + px(0.1),
                    "{context}: {row:?} outside {area:?}"
                );
                assert_eq!(bounds_of(window, "palette"), popup, "{context}");
                assert_whole_rows(window, cx, 60, &context);
            };
            step(window, "pagedown", page, cx);
            step(window, "pagedown", page * 2, cx);
            step(window, "down", page * 2 + 1, cx);
            step(window, "pageup", page + 1, cx);
            step(window, "up", page, cx);
            step(window, "pageup", 0, cx);
            step(window, "up", 59, cx);
            step(window, "up", 58, cx);
            step(window, "down", 59, cx);
            step(window, "down", 0, cx);
        });
    }
}

#[gpui_kit::test]
fn results_that_fit_have_no_scrollbar_or_gutter(cx: &mut TestAppContext) {
    // A 640x480 window leaves 288 - 32 - 1 - 4 - 8 = 243px, or 7 rows.
    let stage = stage(cx, SMALL_WINDOW, [files(60)]);
    on(cx, stage.window, |window, cx| {
        key(window, "up", cx);
        assert_eq!(window.find("row-59").selected(), Some(true));
        for count in [2, 6] {
            stage
                .palette
                .update(cx, |state, cx| state.set_results([files(count)], cx));
            window.render_frame(cx);
            let area = rows_box(window, cx);
            assert_eq!(area.size.height, px(32.) * (count + 1));
            assert!(thumb(window, cx).is_none(), "{count} files fit");
            assert_eq!(bounds_of(window, "row-0").right(), area.right());
            assert_whole_rows(window, cx, count, "a list that fits");
        }
        stage
            .palette
            .update(cx, |state, cx| state.set_results([files(7)], cx));
        window.render_frame(cx);
        assert_eq!(rows_box(window, cx).size.height, px(32. * 6. + 16.));
        assert!(thumb(window, cx).is_some(), "one row too many");
        stage
            .palette
            .update(cx, |state, cx| state.set_results([], cx));
        window.render_frame(cx);
        assert_eq!(bounds_of(window, part::EMPTY).size.height, px(48.));
        assert!(thumb(window, cx).is_none(), "the empty message");
    });
}

#[gpui_kit::test]
fn less_than_one_row_of_room_is_still_used(cx: &mut TestAppContext) {
    // 60% of 120px less the query, rule, gap and padding leaves 27px.
    let stage = stage(cx, size(px(320.), px(120.)), [files(10)]);
    on(cx, stage.window, |window, cx| {
        assert_eq!(rows_box(window, cx).size.height, px(27.));
        assert_eq!(bounds_of(window, "palette").size.height, px(72.));
        assert!(bounds_of(window, part::RESULTS).bottom() <= bounds_of(window, "palette").bottom());
        key(window, "pagedown", cx);
        assert_eq!(window.find("row-1").selected(), Some(true));
        key(window, "enter", cx);
    });
    assert!(
        stage
            .events
            .borrow()
            .contains(&CommandPaletteEvent::Run("row-1".into()))
    );
}

#[gpui_kit::test]
fn rows_stay_whole_when_their_height_changes(cx: &mut TestAppContext) {
    use fluent_components::{FluentSize, change_control_size};
    use fluent_theme::FluentTheme;

    let stage = stage(cx, size(px(480.), px(480.)), [files(60)]);
    on(cx, stage.window, |window, cx| {
        for _ in 0..3 {
            key(window, "pagedown", cx);
        }
        let selected = |window: &Window| {
            (0..60).find(|i| {
                window
                    .try_find(format!("row-{i}"))
                    .is_some_and(|row| row.selected() == Some(true))
            })
        };
        let before = selected(window).expect("a selected row in view");
        change_control_size(FluentSize::Small, cx);
        window.render_frame(cx);
        assert_whole_rows(window, cx, 60, "Small");
        assert_eq!(selected(window), Some(before));
        FluentTheme::update(|theme| theme.set_text_scale(2.), cx);
        window.render_frame(cx);
        assert_whole_rows(window, cx, 60, "Small at 2x text");
        assert_eq!(selected(window), Some(before));
    });
}

#[gpui_kit::test]
fn popup_arrows_page_virtual_results_without_moving_query_focus(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, [files(60)]);
    on(cx, stage.window, |window, cx| {
        let editor = window.focused(cx).expect("the query has focus");
        let view = rows_box(window, cx);
        common::assert_arrows(window, false, true);
        let last = bounds_of(window, "row-4");
        assert_eq!(last.bottom() + px(16.), view.bottom());
        window.click("popup-scroll-down", cx);
        window.render_frame(cx);
        common::assert_arrows(window, true, true);
        assert_eq!(bounds_of(window, "row-4").top(), rows_box(window, cx).top());
        assert!(editor.is_focused(window));
        key(window, "down", cx);
        assert_eq!(window.find("row-1").selected(), Some(true));
        assert_whole_rows(window, cx, 60, "after paging with an arrow");
    });
}

#[gpui_kit::test]
fn the_scrollbar_scrolls_and_leaves_focus_in_the_query(cx: &mut TestAppContext) {
    use gpui_kit::MouseButton;
    use gpui_kit::test::TestEventExt as _;

    let stage = stage(cx, size(px(480.), px(480.)), [files(60)]);
    on(cx, stage.window, |window, cx| {
        let editor = window.focused(cx).expect("the query has focus");
        let start = thumb(window, cx).expect("a thumb").bounds;
        let end = gpui_kit::point(start.center().x, rows_box(window, cx).bottom());
        window.pointer_move(start.center(), None, cx);
        window.pointer_down(start.center(), MouseButton::Left, cx);
        window.render_frame(cx);
        window.pointer_move(end, Some(MouseButton::Left), cx);
        window.pointer_up(end, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(window.try_find("row-59").is_some(), "dragged to the end");
        assert_whole_rows(window, cx, 60, "dragged to the end");
        assert!(editor.is_focused(window));
        assert!(stage.palette.read(cx).is_open());
        // A change of density keeps the scrolled position even when the
        // selected item is out of view.
        fluent_components::change_control_size(fluent_components::FluentSize::Small, cx);
        window.render_frame(cx);
        assert!(window.try_find("row-59").is_some(), "still at the end");
        // The keyboard brings its row back into view.
        key(window, "down", cx);
        assert_eq!(window.find("row-1").selected(), Some(true));
        assert_whole_rows(window, cx, 60, "back at the selected row");
    });
}

#[gpui_kit::test]
fn paging_counts_headings_and_reaches_disabled_rows_in_rtl(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_components::init(cx);
        gpui_kit::base::LayoutDirection::Rtl.set_global(cx);
    });
    let stage = stage(
        cx,
        size(px(480.), px(368.)),
        items().into_iter().chain([files(10)]),
    );
    on(cx, stage.window, |window, cx| {
        // Four rows down from "last" lands on Files, so its first file is
        // next. Four back from there lands on Editing, so "last" is next.
        for (stroke, id) in [
            ("pagedown", "row-0"),
            ("pageup", "last"),
            ("down", "disabled"),
            ("down", "first"),
            ("up", "disabled"),
            ("pagedown", "row-1"),
            ("pageup", "disabled"),
        ] {
            key(window, stroke, cx);
            assert_eq!(window.find(id).selected(), Some(true));
            let row = bounds_of(window, id);
            let area = rows_box(window, cx);
            assert!(row.top() >= area.top() && row.bottom() <= area.bottom());
        }
    });
}

#[gpui_kit::test]
fn snapped_palette_steps_stay_on_whole_rows(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt as _;

    let stage = stage(cx, SMALL_WINDOW, [files(60)]);
    on(cx, stage.window, |w, cx| {
        fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(1.12), cx);
        w.set_scale_factor(1.5);
        w.render_frame(cx);
        w.render_frame(cx);
        w.hover("popup-scroll-down", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(2200));
    cx.run_until_parked();
    on(cx, stage.window, |w, cx| {
        w.render_frame(cx);
        // Twenty rows, including the heading above the first file.
        assert!(near(bounds_of(w, "row-19").top(), rows_box(w, cx).top()));
        assert_whole_rows(w, cx, 60, "twenty hover steps");
        // Moving away from the strip stops repeat.
        w.pointer_move(gpui_kit::point(px(0.), px(0.)), None, cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    on(cx, stage.window, |w, cx| {
        w.render_frame(cx);
        assert!(near(bounds_of(w, "row-19").top(), rows_box(w, cx).top()));
    });
}

#[gpui_kit::test]
fn stationary_palette_arrow_pages_twice_without_executing(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, [files(60)]);
    on(cx, stage.window, |w, cx| {
        let popup = bounds_of(w, "palette");
        common::double_click_arrow(w, "popup-scroll-down", cx);
        assert_eq!(bounds_of(w, "palette"), popup);
        assert_eq!(bounds_of(w, "row-9").top(), rows_box(w, cx).top());
        assert!(
            !stage
                .events
                .borrow()
                .iter()
                .any(|e| matches!(e, CommandPaletteEvent::Run(_)))
        );
    });
}

#[gpui_kit::test]
fn stationary_palette_hover_repeats_from_both_edges(cx: &mut TestAppContext) {
    let stage = stage(cx, SMALL_WINDOW, [files(60)]);
    let top = |w: &Window, cx: &App| rows_box(w, cx).top();
    common::check_edge_hover(
        cx,
        stage.window,
        "popup-scroll-down",
        ["row-0", "row-1"],
        top,
    );
    on(cx, stage.window, |w, cx| key(w, "up", cx));
    common::check_edge_hover(
        cx,
        stage.window,
        "popup-scroll-up",
        ["row-53", "row-52"],
        top,
    );
}

#[gpui_kit::test]
fn virtual_palette_pages_reach_both_edges_without_a_partial_step(cx: &mut TestAppContext) {
    for scale in [1., 1.25, 1.5] {
        let stage = stage(cx, SMALL_WINDOW, [files(15)]);
        on(cx, stage.window, |w, cx| {
            w.set_scale_factor(scale);
            w.render_frame(cx);
            let popup = bounds_of(w, "palette");
            for (down, up_arrow, down_arrow, first) in [
                (true, true, true, "row-4"),
                (true, true, false, "row-9"),
                (false, true, true, "row-4"),
                (false, false, true, "row-0"),
            ] {
                w.click(
                    if down {
                        "popup-scroll-down"
                    } else {
                        "popup-scroll-up"
                    },
                    cx,
                );
                w.render_frame(cx);
                assert_eq!(bounds_of(w, "palette"), popup);
                common::assert_arrows(w, up_arrow, down_arrow);
                assert_whole_rows(w, cx, 15, first);
                let inset = if !up_arrow {
                    px(32.)
                } else if !down_arrow {
                    px(16.)
                } else {
                    px(0.)
                };
                assert!(near(
                    bounds_of(w, first).top(),
                    rows_box(w, cx).top() + inset
                ));
            }
        });
        common::settle_frames(cx, stage.window);
    }
}
