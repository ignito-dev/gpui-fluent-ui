//! UI integration tests for [`fluent_components::FindBar`].
//!
//! A find bar has no Fluent UI React reference, so the numbers of the
//! tokens table in `docs/components/findbar.md` are asserted here, one by
//! one, and its parts are compared with the Fluent parts they are.

mod common;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use common::{
    PaintedBox, SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, painted_boxes,
};
use fluent_assets::IconName;
use fluent_components::findbar::part;
use fluent_components::{
    Button, FindBar, FindBarLabels, FindEvent, FindOption, FindQuery, FindReplace, FindState,
    FluentSize, Input, Sizable as _, change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::input::InputState;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, IntoElement as _, Pixels, Role,
    TestAppContext, Window, px,
};

/// The find state and the editor's state a view retains, made on its first
/// render.
#[derive(Clone, Default)]
struct Retained(Rc<OnceCell<(Entity<FindState>, Entity<InputState>)>>);

impl Retained {
    fn get_or_make(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> (Entity<FindState>, Entity<InputState>) {
        self.0
            .get_or_init(|| {
                let find = cx.new(|cx| FindState::new(window, cx));
                let editor = cx.new(|cx| InputState::new(window, cx).placeholder("Editor"));
                (find, editor)
            })
            .clone()
    }

    fn find(&self) -> Entity<FindState> {
        self.0.get().expect("the view has rendered").0.clone()
    }

    fn editor(&self) -> Entity<InputState> {
        self.0.get().expect("the view has rendered").1.clone()
    }
}

/// A find bar built by `configure`, with the editor it gives focus back to
/// above it, and the reference buttons its parts are compared with.
fn mount_bar(
    cx: &mut TestAppContext,
    configure: impl Fn(FindBar) -> FindBar + 'static,
) -> (AnyWindowHandle, Entity<FindState>, Entity<InputState>) {
    let retained = Retained::default();
    let window = mount(cx, SMALL_WINDOW, {
        let retained = retained.clone();
        move |window, cx| {
            let (find, editor) = retained.get_or_make(window, cx);
            let focus = editor.read(cx).presentation().focus_handle().clone();
            vec![
                Input::new(&editor)
                    .id("editor")
                    .accessibility_label("Editor")
                    .into_any_element(),
                configure(FindBar::new("bar", &find).return_focus(&focus)).into_any_element(),
                // What a toggle is: Fluent's subtle, medium, icon-only toggle
                // button with the accessible selected fill, off and on.
                Button::new("reference-off")
                    .subtle()
                    .with_size(FluentSize::Medium)
                    .icon(IconName::TextCaseTitle)
                    .selected(false)
                    .selected_accessible(true)
                    .accessibility_label("Off")
                    .into_any_element(),
                Button::new("reference-on")
                    .subtle()
                    .with_size(FluentSize::Medium)
                    .icon(IconName::TextCaseTitleFilled)
                    .selected(true)
                    .selected_accessible(true)
                    .accessibility_label("On")
                    .into_any_element(),
            ]
        }
    });
    (window, retained.find(), retained.editor())
}

/// Every event the find state emits, in order.
fn record(cx: &mut TestAppContext, find: &Entity<FindState>) -> Rc<RefCell<Vec<FindEvent>>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(find, move |_, event: &FindEvent, _| {
            events.borrow_mut().push(event.clone())
        })
        .detach();
    });
    events
}

fn is_focused(state: &Entity<InputState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

/// What was painted at exactly `bounds`.
fn painted_at(window: &Window, bounds: Bounds<Pixels>) -> Vec<PaintedBox> {
    painted_boxes(window)
        .into_iter()
        .filter(|painted| painted.bounds == bounds)
        .collect()
}

/// The backgrounds painted at exactly `bounds`, for comparing two boxes'
/// fills.
fn fills_at(window: &Window, bounds: Bounds<Pixels>) -> Vec<String> {
    painted_at(window, bounds)
        .iter()
        .map(|painted| format!("{:?}", painted.background))
        .collect()
}

/// The surface: 8px padding inside a 1px `colorNeutralStroke2` border, a 32px
/// row, so 50px tall; 520px wide; `colorNeutralBackground1` with concentric
/// `borderRadiusXLarge` (8px) corners.
#[gpui_kit::test]
fn the_floating_surface_is_a_card_with_the_tables_padding(cx: &mut TestAppContext) {
    let (window, _, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        assert_eq!(theme.spacing.horizontal.s, px(8.));
        assert_eq!(theme.spacing.vertical.s, px(8.));
        assert_eq!(theme.stroke.thin, px(1.));
        assert_eq!(theme.radius.xlarge, px(8.));

        let bar = bounds_of(window, "bar");
        assert_eq!(bar.size.width, px(520.));
        assert_eq!(bar.size.height, px(1. + 8. + 32. + 8. + 1.));

        let row = bounds_of(window, part::FIND_ROW);
        assert_eq!(row.size.height, px(32.));
        assert_eq!(row.origin.x - bar.origin.x, px(1. + 8.));
        assert_eq!(row.origin.y - bar.origin.y, px(1. + 8.));
        assert_eq!(bar.right() - row.right(), px(1. + 8.));

        let surface = painted_at(window, bar);
        assert!(
            surface.iter().any(|painted| {
                painted.has_background(theme.colors.neutral_background_1)
                    && painted.has_uniform_radius(px(8.))
            }),
            "the surface is colorNeutralBackground1 with 8px corners: {surface:?}"
        );
        assert!(
            surface.iter().any(|painted| {
                painted.border_color == theme.colors.neutral_stroke_2
                    && painted.has_uniform_border(px(1.))
                    && painted.has_uniform_radius(px(8.))
            }),
            "the surface is outlined by 1px colorNeutralStroke2: {surface:?}"
        );
    });
}

/// Docked, the bar is the editor's width, square, with only a bottom
/// stroke of `colorNeutralStroke2`.
#[gpui_kit::test]
fn a_docked_bar_is_a_strip_with_a_bottom_line(cx: &mut TestAppContext) {
    let (window, _, _) = mount_bar(cx, |bar| bar.docked(true));
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        let bar = bounds_of(window, "bar");
        let editor = bounds_of(window, "editor");
        // The fixture's column is the editor's width here.
        assert_eq!(bar.size.width, px(640. - 2. * 20.));
        assert!(bar.size.width > editor.size.width);
        assert_eq!(bar.size.height, px(8. + 32. + 8. + 1.));
        let surface = painted_at(window, bar);
        // The 1px under the bottom padding is the line.
        assert!(
            surface.iter().any(|painted| {
                painted.border_color == theme.colors.neutral_stroke_2
                    && painted.has_uniform_radius(px(0.))
            }),
            "a colorNeutralStroke2 line, and square corners: {surface:?}"
        );
        assert!(
            surface
                .iter()
                .all(|painted| painted.has_uniform_radius(px(0.))),
            "no corners: {surface:?}"
        );
    });
}

/// Every control in a row shares the 32px medium height: the chevron, the
/// find field, the grouped toggles (2px apart), the navigation pair (2px
/// apart) and close, separated by 9px dividers (4px + 1px + 4px).
#[gpui_kit::test]
fn the_parts_of_a_row_share_the_medium_height_and_grouped_spacing(cx: &mut TestAppContext) {
    let (window, _, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        let s = &cx.fluent().spacing.horizontal;
        assert_eq!(s.xxs, px(2.));
        assert_eq!(s.xs, px(4.));
        assert_eq!(s.s, px(8.));

        let chevron = bounds_of(window, part::EXPAND_TOGGLE);
        let field = bounds_of(window, part::FIND_FIELD);
        let options = bounds_of(window, part::OPTIONS);
        let match_case = bounds_of(window, part::MATCH_CASE);
        let whole_word = bounds_of(window, part::WHOLE_WORD);
        let regex = bounds_of(window, part::REGEX);
        let previous = bounds_of(window, part::PREVIOUS);
        let next = bounds_of(window, part::NEXT);
        let close = bounds_of(window, part::CLOSE);

        for (id, bounds) in [
            (part::EXPAND_TOGGLE, chevron),
            (part::MATCH_CASE, match_case),
            (part::WHOLE_WORD, whole_word),
            (part::REGEX, regex),
            (part::PREVIOUS, previous),
            (part::NEXT, next),
            (part::CLOSE, close),
        ] {
            assert_eq!(bounds.size, gpui_kit::size(px(32.), px(32.)), "{id}");
            assert_eq!(bounds.origin.y, field.origin.y, "{id} aligned to row top");
        }
        assert_eq!(field.size.height, px(32.));

        // Chevron -> 4px -> Find field -> 8px -> Options group.
        assert_eq!(field.origin.x - chevron.right(), px(4.));
        assert_eq!(options.origin.x - field.right(), px(8.));
        // Toggles are 2px apart inside their group.
        assert_eq!(whole_word.origin.x - match_case.right(), px(2.));
        assert_eq!(regex.origin.x - whole_word.right(), px(2.));
        // 9px separator (4 + 1 + 4) between options and previous/next.
        assert_eq!(previous.origin.x - regex.right(), px(9.));
        // Previous and next are 2px apart.
        assert_eq!(next.origin.x - previous.right(), px(2.));
        // 9px separator between next and close.
        assert_eq!(close.origin.x - next.right(), px(9.));
        // The find field takes what is left of 520: 520 - 18 - 32 - 4 - 8 - 216 = 242.
        assert_eq!(field.size.width, px(242.));
    });
}

/// A toggle is the subtle small toggle button, off and on: the same fills
/// as the reference buttons beside the bar.
#[gpui_kit::test]
fn a_toggle_is_fluents_toggle_button_off_and_on(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        let off = fills_at(window, bounds_of(window, "reference-off"));
        let on_ = fills_at(window, bounds_of(window, "reference-on"));
        assert_ne!(off, on_, "a selected toggle is filled differently");
        assert_eq!(fills_at(window, bounds_of(window, part::MATCH_CASE)), off);
        assert_eq!(window.find(part::MATCH_CASE).checked(), Some(false));

        find.update(cx, |find, cx| {
            find.set_option(FindOption::MatchCase, true, cx)
        });
        window.render_frame(cx);
        assert_eq!(fills_at(window, bounds_of(window, part::MATCH_CASE)), on_);
        assert_eq!(window.find(part::MATCH_CASE).checked(), Some(true));
        assert_eq!(window.find(part::WHOLE_WORD).checked(), Some(false));
    });
}

/// The replace row opens 8px under the find row, its field matching both the
/// left and right edges of the find field, with two equal medium secondary
/// buttons aligned under the trailing controls: 50 + 8 + 32 = 90 tall.
#[gpui_kit::test]
fn the_replace_row_aligns_with_the_find_row(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    let events = record(cx, &find);
    on(cx, window, |window, cx| {
        assert!(window.try_find(part::REPLACE_ROW).is_none());
        assert_eq!(window.find(part::EXPAND_TOGGLE).expanded(), Some(false));

        window.click(part::EXPAND_TOGGLE, cx);
        assert!(find.read(cx).is_replace_open());
        assert_eq!(window.find(part::EXPAND_TOGGLE).expanded(), Some(true));
        let bar = bounds_of(window, "bar");
        assert_eq!(bar.size.height, px(50. + 8. + 32.));
        let find_row = bounds_of(window, part::FIND_ROW);
        let replace_row = bounds_of(window, part::REPLACE_ROW);
        assert_eq!(replace_row.size.height, px(32.));
        assert_eq!(replace_row.origin.y - find_row.bottom(), px(8.));
        let find_field = bounds_of(window, part::FIND_FIELD);
        let replace_field = bounds_of(window, part::REPLACE_FIELD);
        assert_eq!(replace_field.origin.x, find_field.origin.x);
        assert_eq!(replace_field.right(), find_field.right());
        assert_eq!(replace_field.size.width, find_field.size.width);
        // Replace and Replace all are medium secondary buttons (32px tall),
        // sharing the trailing 216px column with an 8px gap -> 104px each.
        let replace_btn = bounds_of(window, part::REPLACE);
        let replace_all_btn = bounds_of(window, part::REPLACE_ALL);
        assert_eq!(replace_btn.size.height, px(32.));
        assert_eq!(replace_all_btn.size.height, px(32.));
        assert_eq!(replace_btn.origin.x - replace_field.right(), px(8.));
        assert_eq!(replace_all_btn.origin.x - replace_btn.right(), px(8.));
        assert_eq!(replace_all_btn.right() - replace_btn.left(), px(216.));
        assert_eq!(replace_field.size.width, px(242.));
        assert_eq!(
            replace_all_btn.right(),
            bounds_of(window, part::CLOSE).right()
        );
    });
    assert_eq!(*events.borrow(), vec![FindEvent::ReplaceOpenChange(true)]);
}

/// The count sits inside the find field as a polite live region, so the
/// field's outer width and its neighbours never move as the text changes.
#[gpui_kit::test]
fn the_count_says_what_the_application_found_without_moving_neighbours(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        assert!(window.try_find(part::COUNT).is_none());
        let initial_field = bounds_of(window, part::FIND_FIELD);
        let initial_case = bounds_of(window, part::MATCH_CASE);
        for (current, total, said) in [
            (Some(2), 17, "3 of 17"),
            (None, 17, "17 results"),
            (None, 1, "1 result"),
            (Some(0), 0, "No results"),
        ] {
            find.update(cx, |find, cx| find.set_matches(current, total, cx));
            window.render_frame(cx);
            let count = window.find(part::COUNT);
            assert_eq!(count.role(), Some(Role::Status));
            assert_eq!(count.label(), Some(said));
            assert_eq!(count.bounds().size.height, px(16.));
            // Inside the find field's bounds; neighbours do not shift.
            let field = bounds_of(window, part::FIND_FIELD);
            assert_eq!(field, initial_field, "{said} moved the find field");
            assert_eq!(
                bounds_of(window, part::MATCH_CASE),
                initial_case,
                "{said} moved the toggles"
            );
            assert!(
                count.bounds().left() >= field.left() && count.bounds().right() <= field.right()
            );
        }
    });
    // With no matches there is nothing to step through: the buttons are
    // disabled, and keep their focus.
    let events = record(cx, &find);
    on(cx, window, |window, cx| {
        window.click(part::NEXT, cx);
        window.click(part::PREVIOUS, cx);
        assert_eq!(window.find(part::NEXT).focused(), Some(false));
    });
    assert_eq!(*events.borrow(), Vec::new());
    on(cx, window, |window, cx| {
        let initial_field = bounds_of(window, part::FIND_FIELD);
        find.update(cx, |find, cx| {
            find.set_invalid(Some("Unclosed group".into()), cx)
        });
        window.render_frame(cx);
        assert_eq!(window.find(part::COUNT).label(), Some("Unclosed group"));
        assert_eq!(
            bounds_of(window, part::FIND_FIELD),
            initial_field,
            "invalid message moved the find field"
        );

        find.update(cx, |find, cx| {
            find.set_invalid(None, cx);
            find.clear_matches(cx);
        });
        window.render_frame(cx);
        assert!(window.try_find(part::COUNT).is_none());
    });
}

/// Typing and the toggles report the query; Enter and Shift+Enter ask for
/// the next and previous match.
#[gpui_kit::test]
fn typing_and_the_keys_report_the_query(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        window.click(part::FIND_FIELD, cx);
        window.input("flight", cx);
    });
    let flight = FindQuery::new("flight");
    // Each step is an update of its own, as each input is in an
    // application, so the events come in the order of the input.
    let step = |cx: &mut TestAppContext, act: &dyn Fn(&mut Window, &mut App)| {
        let events = record(cx, &find);
        on(cx, window, |window, cx| act(window, cx));
        events.take()
    };
    assert_eq!(
        step(cx, &|window, cx| window.press("enter", cx)),
        [FindEvent::Next(flight.clone())]
    );
    assert_eq!(
        step(cx, &|window, cx| window.press("shift-enter", cx)),
        [FindEvent::Previous(flight.clone())]
    );
    let word = flight.clone().with_option(FindOption::WholeWord, true);
    assert_eq!(
        step(cx, &|window, cx| window.click(part::WHOLE_WORD, cx)),
        [FindEvent::QueryChange(word.clone())]
    );
    assert_eq!(
        step(cx, &|window, cx| window.click(part::NEXT, cx)),
        [FindEvent::Next(word.clone())]
    );
    assert_eq!(
        step(cx, &|window, cx| window.click(part::PREVIOUS, cx)),
        [FindEvent::Previous(word.clone())]
    );
    assert_eq!(
        step(cx, &|window, cx| {
            window.click(part::FIND_FIELD, cx);
            window.input("s", cx);
        }),
        [FindEvent::QueryChange(
            FindQuery::new("flights").with_option(FindOption::WholeWord, true)
        )]
    );
}

/// F3 and Shift+F3, and the toggles' keys, work anywhere in the bar.
#[gpui_kit::test]
fn the_bars_own_keys_work_anywhere_in_it(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    let events = record(cx, &find);
    let mac = cx.update(|cx| cx.platform_info().is_mac());
    let (next, previous, case) = if mac {
        ("cmd-g", "cmd-shift-g", "alt-cmd-c")
    } else {
        ("f3", "shift-f3", "alt-c")
    };
    on(cx, window, |window, cx| {
        window.click(part::FIND_FIELD, cx);
        window.press(next, cx);
        window.press(previous, cx);
        window.press(case, cx);
        assert!(find.read(cx).option(FindOption::MatchCase));
    });
    let case_on = FindQuery::new("").with_option(FindOption::MatchCase, true);
    assert_eq!(
        *events.borrow(),
        vec![
            FindEvent::Next(FindQuery::new("")),
            FindEvent::Previous(FindQuery::new("")),
            FindEvent::QueryChange(case_on),
        ]
    );
}

/// Enter in the replace field, Replace and Replace all report the query
/// and the replacement.
#[gpui_kit::test]
fn the_replace_row_reports_the_replacement(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        find.update(cx, |find, cx| {
            find.set_replace_open(true, cx);
            find.set_matches(Some(0), 2, cx);
        });
        window.render_frame(cx);
        window.click(part::FIND_FIELD, cx);
        window.input("cat", cx);
        window.click(part::REPLACE_FIELD, cx);
        window.input("dog", cx);
    });
    let replace = FindReplace::new(FindQuery::new("cat"), "dog");
    for (act, wanted) in [
        (
            Box::new(|window: &mut Window, cx: &mut App| window.press("enter", cx))
                as Box<dyn Fn(&mut Window, &mut App)>,
            FindEvent::Replace(replace.clone()),
        ),
        (
            Box::new(|window: &mut Window, cx: &mut App| window.click(part::REPLACE, cx)),
            FindEvent::Replace(replace.clone()),
        ),
        (
            Box::new(|window: &mut Window, cx: &mut App| window.click(part::REPLACE_ALL, cx)),
            FindEvent::ReplaceAll(replace.clone()),
        ),
    ] {
        let events = record(cx, &find);
        on(cx, window, |window, cx| act(window, cx));
        assert_eq!(events.take(), [wanted]);
    }
}

/// Escape anywhere in the bar closes it and gives focus back to the
/// editor; so does the close button.
#[gpui_kit::test]
fn escape_closes_the_bar_and_focus_goes_back_to_the_editor(cx: &mut TestAppContext) {
    let (window, find, editor) = mount_bar(cx, |bar| bar);
    let events = record(cx, &find);
    on(cx, window, |window, cx| {
        find.update(cx, |find, cx| find.focus(window, cx));
        window.render_frame(cx);
        assert!(is_focused(find.read(cx).find_input(), window, cx));
        window.press("escape", cx);
        assert!(is_focused(&editor, window, cx));

        // From a toggle, too.
        window.click(part::MATCH_CASE, cx);
        window.press("escape", cx);
        assert!(is_focused(&editor, window, cx));

        window.click(part::CLOSE, cx);
        assert!(is_focused(&editor, window, cx));
    });
    let closes = events
        .borrow()
        .iter()
        .filter(|event| **event == FindEvent::Close)
        .count();
    assert_eq!(closes, 3);
}

/// Tab goes through the find row, then the replace row.
#[gpui_kit::test]
fn tab_goes_along_the_find_row_then_the_replace_row(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        find.update(cx, |find, cx| {
            find.set_replace_open(true, cx);
            find.focus(window, cx);
        });
        window.render_frame(cx);
        let order = [
            part::MATCH_CASE,
            part::WHOLE_WORD,
            part::REGEX,
            part::PREVIOUS,
            part::NEXT,
            part::CLOSE,
        ];
        for id in order {
            window.press("tab", cx);
            assert_eq!(window.find(id).focused(), Some(true), "{id}");
        }
        window.press("tab", cx);
        assert!(is_focused(find.read(cx).replace_input(), window, cx));
        window.press("tab", cx);
        assert_eq!(window.find(part::REPLACE).focused(), Some(true));
    });
}

/// The bar is a search landmark; its fields and buttons are named.
#[gpui_kit::test]
fn the_bar_and_its_parts_are_named(cx: &mut TestAppContext) {
    let (window, _, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, _| {
        let bar = window.find("bar");
        assert_eq!(bar.role(), Some(Role::Search));
        assert_eq!(bar.label(), Some("Find"));
        for (id, name) in [
            (part::EXPAND_TOGGLE, "Replace"),
            (part::MATCH_CASE, "Match case"),
            (part::WHOLE_WORD, "Match whole word"),
            (part::REGEX, "Use regular expression"),
            (part::PREVIOUS, "Previous match"),
            (part::NEXT, "Next match"),
            (part::CLOSE, "Close"),
        ] {
            let button = window.find(id);
            assert_eq!(button.role(), Some(Role::Button), "{id}");
            assert_eq!(button.label(), Some(name), "{id}");
        }
    });
}

/// `options` shows only the toggles the application can honour, and
/// `replaceable(false)` replaces the chevron with a leading search glyph so
/// the find field stays on the same alignment spine.
#[gpui_kit::test]
fn the_builders_leave_out_what_the_application_cannot_do(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| {
        let bar = bar.options([FindOption::MatchCase]).replaceable(false);
        assert!(bar.has_option(FindOption::MatchCase));
        assert!(!bar.has_option(FindOption::Regex));
        assert!(!bar.is_replaceable());
        bar
    });
    on(cx, window, |window, cx| {
        assert!(window.try_find(part::MATCH_CASE).is_some());
        assert!(window.try_find(part::WHOLE_WORD).is_none());
        assert!(window.try_find(part::REGEX).is_none());
        assert!(window.try_find(part::EXPAND_TOGGLE).is_none());
        let leading = bounds_of(window, part::LEADING_ICON);
        assert_eq!(leading.size, gpui_kit::size(px(32.), px(32.)));
        assert_eq!(
            bounds_of(window, part::FIND_FIELD).origin.x - leading.origin.x,
            px(36.),
            "find field stays on the same leading spine as a replaceable bar"
        );
        find.update(cx, |find, cx| find.set_replace_open(true, cx));
        window.render_frame(cx);
        assert!(window.try_find(part::REPLACE_ROW).is_none());
    });
}

/// The count and invalid-pattern status is announced as a polite live region
/// with both label and value.
#[gpui_kit::test]
fn count_status_is_announced_as_polite_live_region(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar);
    on(cx, window, |window, cx| {
        find.update(cx, |find, cx| find.set_matches(Some(2), 17, cx));
        window.render_frame(cx);
        let count = window.find(part::COUNT);
        assert_eq!(count.role(), Some(Role::Status));
        assert_eq!(count.label(), Some("3 of 17"));
        assert_eq!(count.value(), Some("3 of 17"));
    });
    let nodes = announced(cx, window);
    let count = announced_node(&nodes, part::COUNT);
    assert_eq!(count["role"].as_str(), Some("Status"));
    assert_eq!(count["label"].as_str(), Some("3 of 17"));
    assert_eq!(count["value"].as_str(), Some("3 of 17"));
}

/// `FindOption::ALL` is a static slice rather than a fixed-length array so
/// adding a toggle after 0.1.0 does not break callers.
#[test]
fn find_option_all_is_a_slice_in_bar_order() {
    let all: &'static [FindOption] = FindOption::ALL;
    assert_eq!(
        all,
        &[
            FindOption::MatchCase,
            FindOption::WholeWord,
            FindOption::Regex,
        ]
    );
    for &option in all {
        assert!(!option.label().is_empty());
    }
}

#[gpui_kit::test]
fn rtl_mirrors_find_bar_and_replace_row_order(cx: &mut TestAppContext) {
    use gpui_kit::Styled as _;
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let (window, find, _) = mount_bar(cx, |bar| bar.w(px(560.)));
        on(cx, window, |window, cx| {
            find.update(cx, |find, cx| find.set_replace_open(true, cx));
            window.render_frame(cx);
            (
                window.find(part::EXPAND_TOGGLE).bounds(),
                window.find(part::FIND_FIELD).bounds(),
                window.find(part::MATCH_CASE).bounds(),
                window.find(part::CLOSE).bounds(),
                window.find(part::REPLACE_FIELD).bounds(),
                window.find(part::REPLACE).bounds(),
                window.find(part::REPLACE_ALL).bounds(),
            )
        })
    };

    let (ltr_exp, ltr_find, ltr_case, ltr_close, ltr_rfield, ltr_rep, ltr_rall) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_exp, rtl_find, rtl_case, rtl_close, rtl_rfield, rtl_rep, rtl_rall) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // Row 1: LTR is [expand, find, case, ..., close]; RTL is [close, ..., case, find, expand].
    assert!(ltr_exp.right() <= ltr_find.left());
    assert!(ltr_find.right() <= ltr_case.left());
    assert!(ltr_case.right() <= ltr_close.left());
    assert!(
        rtl_close.right() <= rtl_case.left()
            && rtl_case.right() <= rtl_find.left()
            && rtl_find.right() <= rtl_exp.left(),
        "FindBar row 1 should mirror to [close, ..., options, find, expand] in RTL"
    );

    // Row 2: LTR is [replace_field, replace, replace_all]; RTL is [replace_all, replace, replace_field].
    assert!(ltr_rfield.right() <= ltr_rep.left() && ltr_rep.right() <= ltr_rall.left());
    assert!(
        rtl_rall.right() <= rtl_rep.left() && rtl_rep.right() <= rtl_rfield.left(),
        "FindBar replace row should mirror to [replace_all, replace, replace_field] in RTL"
    );
}

#[gpui_kit::test]
fn small_find_bar_metrics_replace_row_keyboard_and_focus(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar.small());
    assert_eq!(FindBar::size(&FindBar::new("fb", &find)), None);
    assert_eq!(
        FindBar::size(&FindBar::new("fb", &find).small()),
        Some(FluentSize::Small)
    );

    on(cx, window, |window, cx| {
        find.update(cx, |state, cx| {
            state.set_matches(Some(2), 17, cx);
        });
        window.render_frame(cx);

        // Single-row floating Small bar: 440px wide, 38px tall (1 + 6 + 24 + 6 + 1).
        let bar = bounds_of(window, "bar");
        assert_eq!(bar.size.width, px(440.));
        assert_eq!(bar.size.height, px(38.));
        assert_eq!(bounds_of(window, part::FIND_ROW).size.height, px(24.));
        assert_eq!(bounds_of(window, part::FIND_FIELD).size.height, px(24.));
        assert_eq!(
            bounds_of(window, part::EXPAND_TOGGLE).size,
            gpui_kit::size(px(24.), px(24.))
        );
        assert_eq!(
            bounds_of(window, part::MATCH_CASE).size,
            gpui_kit::size(px(24.), px(24.))
        );
        assert_eq!(
            bounds_of(window, part::PREVIOUS).size,
            gpui_kit::size(px(24.), px(24.))
        );
        assert_eq!(
            bounds_of(window, part::CLOSE).size,
            gpui_kit::size(px(24.), px(24.))
        );
        assert_eq!(bounds_of(window, part::COUNT).size.height, px(16.));

        // Open replace row: 68px tall (38 + 6 + 24), fields aligned at both edges,
        // Replace and Replace all 24px tall with labels fitting cleanly inside their buttons.
        window.click(part::EXPAND_TOGGLE, cx);
        window.render_frame(cx);
        let bar_open = bounds_of(window, "bar");
        assert_eq!(bar_open.size.height, px(68.));
        let find_field = bounds_of(window, part::FIND_FIELD);
        let replace_field = bounds_of(window, part::REPLACE_FIELD);
        assert_eq!(replace_field.size.height, px(24.));
        assert_eq!(find_field.left(), replace_field.left());
        assert_eq!(find_field.right(), replace_field.right());

        let rep = bounds_of(window, part::REPLACE);
        let rall = bounds_of(window, part::REPLACE_ALL);
        assert_eq!(rep.size.height, px(24.));
        assert_eq!(rall.size.height, px(24.));
        let rall_label = window
            .within(part::REPLACE_ALL)
            .find(fluent_components::button::part::LABEL)
            .bounds();
        assert_eq!(rall_label.size.height, px(16.));
        assert!(
            rall_label.left() >= rall.left() + px(1.)
                && rall_label.right() <= rall.right() - px(1.),
            "Replace all label ({rall_label:?}) must fit inside button ({rall:?})"
        );

        // Keyboard Tab reaches chevron and focus stays inside the bar bounds.
        window.press("tab", cx);
        window.press("tab", cx);
        window.render_frame(cx);
        let expand = bounds_of(window, part::EXPAND_TOGGLE);
        assert!(expand.left() >= bar_open.left() + px(1.));
        assert!(expand.top() >= bar_open.top() + px(1.));
    });

    // Docked Small bar: 37px single row, 67px replace open.
    let (docked_win, docked_find, _) = mount_bar(cx, |bar| bar.small().docked(true));
    on(cx, docked_win, |window, cx| {
        assert_eq!(bounds_of(window, "bar").size.height, px(37.));
        docked_find.update(cx, |state, cx| state.set_replace_open(true, cx));
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "bar").size.height, px(67.));
    });
}

#[gpui_kit::test]
fn small_find_bar_rtl_high_contrast_large_and_control_size(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;

    // 1. Large maps to Medium (50px floating bar, 32px inputs and buttons).
    let (large_win, _, _) = mount_bar(cx, |bar| bar.large());
    on(cx, large_win, |window, _| {
        assert_eq!(bounds_of(window, "bar").size.height, px(50.));
        assert_eq!(bounds_of(window, part::FIND_FIELD).size.height, px(32.));
        assert_eq!(bounds_of(window, part::CLOSE).size.height, px(32.));
    });

    // 2. RTL + High Contrast at Small: controls mirror and HC border paints on the card.
    cx.update(|cx| {
        LayoutDirection::Rtl.set_global(cx);
        FluentTheme::change(FluentAppearance::HighContrast, cx);
    });
    let (rtl_win, _, _) = mount_bar(cx, |bar| bar.small());
    on(cx, rtl_win, |window, cx| {
        let bar = bounds_of(window, "bar");
        assert_eq!(bar.size.height, px(38.));
        assert!(
            bounds_of(window, part::CLOSE).right() <= bounds_of(window, part::FIND_FIELD).left()
                && bounds_of(window, part::FIND_FIELD).right()
                    <= bounds_of(window, part::EXPAND_TOGGLE).left()
        );
        let hc_border = cx.fluent().colors.neutral_stroke_2;
        assert!(
            painted_boxes(window).iter().any(|quad| {
                quad.bounds == bar
                    && quad.has_uniform_border(px(1.))
                    && quad.border_color == hc_border
            }),
            "high contrast small FindBar card must paint its 1px border"
        );
    });
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        FluentTheme::change(FluentAppearance::Light, cx);
    });

    // 3. Global control_size: unset FindBar follows Small and maps Large to Medium; explicit Medium wins.
    let (unset_win, _, _) = mount_bar(cx, |bar| bar);
    let (explicit_win, _, _) = mount_bar(cx, |bar| bar.medium());
    on(cx, unset_win, |window, _| {
        assert_eq!(bounds_of(window, "bar").size.height, px(50.));
    });
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "bar").size.height, px(38.));
        assert_eq!(bounds_of(window, part::FIND_FIELD).size.height, px(24.));
    });
    on(cx, explicit_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "bar").size.height, px(50.));
        assert_eq!(bounds_of(window, part::FIND_FIELD).size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "bar").size.height, px(50.));
        assert_eq!(bounds_of(window, part::FIND_FIELD).size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Medium, cx));
}

#[gpui_kit::test]
fn long_invalid_message_truncates_inside_find_field_at_small_and_medium(cx: &mut TestAppContext) {
    use fluent_components::input;
    use gpui_kit::SharedString;

    let long_message: SharedString = "a".repeat(30).into();
    let longer_message: SharedString = "a".repeat(36).into();

    for tier in [FluentSize::Small, FluentSize::Medium] {
        let (window, state, _) = mount_bar(cx, move |bar| bar.with_size(tier));
        on(cx, window, |window, cx| {
            // Short invalid message ("Unclosed group") fits inside the field with ample editable width.
            state.update(cx, |s, cx| {
                s.set_invalid(Some("Unclosed group".into()), cx);
            });
            window.render_frame(cx);
            let field_frame = bounds_of(window, part::FIND_FIELD);
            let editable = window
                .within(part::FIND_FIELD)
                .find(input::part::FIELD)
                .bounds();
            let short_count = bounds_of(window, part::COUNT);
            assert!(
                short_count.left() >= field_frame.left()
                    && short_count.right() <= field_frame.right(),
                "{tier:?}: short invalid message ({short_count:?}) must stay within find field ({field_frame:?})"
            );
            assert!(
                editable.size.width >= px(72.),
                "{tier:?}: editable width ({:?}) must stay >= 72px",
                editable.size.width
            );

            // Long 30- and 36-character invalid messages must never overflow the find field,
            // must preserve at least 72px for editing, and must expose the full message to AT.
            for message in [&long_message, &longer_message] {
                state.update(cx, |s, cx| s.set_invalid(Some(message.clone()), cx));
                window.render_frame(cx);

                let field_frame = bounds_of(window, part::FIND_FIELD);
                let editable = window
                    .within(part::FIND_FIELD)
                    .find(input::part::FIELD)
                    .bounds();
                let count_node = window.find(part::COUNT);
                let count_bounds = count_node.bounds();

                assert!(
                    count_bounds.left() >= field_frame.left()
                        && count_bounds.right() <= field_frame.right(),
                    "{tier:?}: long message ({count_bounds:?}) overflowed find field ({field_frame:?})"
                );
                assert!(
                    editable.size.width >= px(72.),
                    "{tier:?}: editable width ({:?}) fell below 72px minimum",
                    editable.size.width
                );
                assert!(
                    editable.right() <= count_bounds.left(),
                    "{tier:?}: editable field ({editable:?}) overlapped count ({count_bounds:?})"
                );
                assert_eq!(count_node.label(), Some(message.as_ref()));
                assert_eq!(count_node.value(), Some(message.as_ref()));
            }
        });
    }
}

#[gpui_kit::test]
fn localized_controls_fields_tooltips_and_counts(cx: &mut TestAppContext) {
    let (window, find, _) = mount_bar(cx, |bar| bar.tooltips(true));
    // Only the active window receives the focus events that show a tooltip.
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    let events = record(cx, &find);
    on(cx, window, |window, cx| {
        find.update(cx, |state, cx| {
            let mut labels = FindBarLabels::default();
            labels.find = Some("Buscar".into());
            labels.find_placeholder = Some("Buscar texto".into());
            labels.replace_field = Some("Sustitución".into());
            labels.replace_placeholder = Some("Texto nuevo".into());
            labels.expand = Some("Mostrar sustitución".into());
            labels.options = Some("Opciones".into());
            labels.match_case = Some("Mayúsculas".into());
            labels.whole_word = Some("Palabra completa".into());
            labels.regex = Some("Expresión regular".into());
            labels.previous = Some("Anterior".into());
            labels.next = Some("Siguiente".into());
            labels.close = Some("Cerrar".into());
            labels.replace = Some("Cambiar".into());
            labels.replace_all = Some("Cambiar todo".into());
            state.set_labels(labels, window, cx);
            state.set_replace_open(true, cx);
            state.set_matches_with_label(Some(1), 4, "2 de 4", cx);
            state.focus(window, cx);
        });
        window.render_frame(cx);
        assert!(caption_is_whole(window, part::REPLACE, "Cambiar", cx));
        assert!(caption_is_whole(
            window,
            part::REPLACE_ALL,
            "Cambiar todo",
            cx
        ));
        for (id, name) in [
            ("bar", "Buscar"),
            (part::OPTIONS, "Opciones"),
            (part::EXPAND_TOGGLE, "Mostrar sustitución"),
            (part::MATCH_CASE, "Mayúsculas"),
            (part::WHOLE_WORD, "Palabra completa"),
            (part::REGEX, "Expresión regular"),
            (part::PREVIOUS, "Anterior"),
            (part::NEXT, "Siguiente"),
            (part::CLOSE, "Cerrar"),
            (part::REPLACE, "Cambiar"),
            (part::REPLACE_ALL, "Cambiar todo"),
            (part::COUNT, "2 de 4"),
        ] {
            assert_eq!(window.find(id).label(), Some(name), "{id}");
        }
        let fields = window.find_all_by_role(Role::TextInput);
        for (label, hint) in [("Buscar", "Buscar texto"), ("Sustitución", "Texto nuevo")] {
            assert!(
                fields
                    .iter()
                    .any(|field| field.label() == Some(label) && field.placeholder() == Some(hint)),
                "{fields:?}"
            );
        }
        window.press("tab", cx);
        assert_eq!(window.find(part::MATCH_CASE).focused(), Some(true));
        window.render_frame(cx);
    });
    // The focus observer shows the tooltip after the window update.
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find(fluent_components::tooltip::part::SURFACE)
                .is_some()
        );
        find.update(cx, |state, cx| {
            state.set_matches_with_label(None, 0, "Sin resultados", cx);
            state.set_invalid(Some("Error".into()), cx);
        });
        window.render_frame(cx);
        assert_eq!(window.find(part::COUNT).value(), Some("Error"));
        find.update(cx, |state, cx| state.set_invalid(None, cx));
        window.render_frame(cx);
        assert_eq!(window.find(part::COUNT).value(), Some("Sin resultados"));
        window.click(part::NEXT, cx);
        window.click(part::REPLACE_ALL, cx);
        find.update(cx, |state, cx| {
            state.set_matches(None, 1, cx);
            assert_eq!(state.count_label().as_deref(), Some("1 result"));
            state.clear_matches(cx);
            assert!(state.count_label().is_none());
        });
    });
    assert!(events.take().is_empty());
}

#[gpui_kit::test]
fn drafts_are_opt_in_and_report_only_committed_edits(cx: &mut TestAppContext) {
    use gpui_kit::EntityInputHandler as _;
    let (window, find, _) = mount_bar(cx, |bar| bar);
    let events = record(cx, &find);
    on(cx, window, |window, cx| {
        find.update(cx, |state, cx| state.set_replace_open(true, cx));
        window.render_frame(cx);
        window.click(part::REPLACE_FIELD, cx);
        window.input("silent", cx);
    });
    assert!(events.take().is_empty());
    on(cx, window, |window, cx| {
        find.update(cx, |state, cx| {
            state.set_replace_draft_events(true, cx);
            state.set_replace_draft_events(true, cx);
            state.replace_input().update(cx, |input, cx| {
                input.set_value("A", window, cx);
                input.replace_and_mark_text_in_range(None, "n", None, window, cx);
                input.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            });
        });
    });
    assert!(events.take().is_empty());
    on(cx, window, |window, cx| {
        find.read(cx)
            .replace_input()
            .clone()
            .update(cx, |input, cx| {
                input.replace_text_in_range(None, "你", window, cx);
                input.unmark_text(window, cx);
                input.replace_and_mark_text_in_range(None, "好", None, window, cx);
                input.unmark_text(window, cx);
            });
    });
    assert_eq!(
        events.take(),
        [
            FindEvent::ReplaceDraftChange("A你".into()),
            FindEvent::ReplaceDraftChange("A你好".into()),
        ]
    );
    on(cx, window, |window, cx| window.press("enter", cx));
    assert_eq!(
        events.take(),
        [FindEvent::Replace(FindReplace::new(
            FindQuery::default(),
            "A你好"
        ))]
    );
    on(cx, window, |window, cx| {
        window.input("!", cx);
    });
    assert_eq!(
        events.take(),
        [FindEvent::ReplaceDraftChange("A你好!".into())]
    );
    on(cx, window, |window, cx| {
        find.update(cx, |state, cx| state.set_replace_draft_events(false, cx));
        window.input("!", cx);
    });
    assert!(events.take().is_empty());
}

#[gpui_kit::test]
fn changing_catalogues_preserves_drafts_and_explicit_messages(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText as Msg, TextOverrides};
    let (window, find, _) = mount_bar(cx, |bar| bar.accessibility_label("Archive"));
    let events = record(cx, &find);
    on(cx, window, |window, cx| {
        find.update(cx, |state, cx| {
            state.set_replace_open(true, cx);
            state.set_replace_draft_events(true, cx);
            state
                .find_input()
                .update(cx, |input, cx| input.set_value("abc", window, cx));
            state
                .replace_input()
                .update(cx, |input, cx| input.set_value("def", window, cx));
            let mut labels = FindBarLabels::default();
            labels.close = Some("Exit".into());
            state.set_labels(labels, window, cx);
            state.set_matches(Some(3), 2, cx);
        });
        TextOverrides::new(|key| {
            Some(match key {
                Msg::Find => "Chercher".into(),
                Msg::FindPlaceholder => "Recherche".into(),
                Msg::ReplacePlaceholder => "Remplacement".into(),
                Msg::ReplaceAll => "Remplacer toutes les occurrences".into(),
                Msg::MatchCase => "Respecter la casse".into(),
                Msg::Close => "Fermer".into(),
                Msg::FindCount {
                    position: Some(at),
                    total,
                } => format!("{at} sur {total}").into(),
                Msg::FindCount { total: 0, .. } => "Aucun résultat".into(),
                _ => return None,
            })
        })
        .install(cx);
        window.render_frame(cx);
        assert_eq!(window.find("bar").label(), Some("Archive"));
        assert_eq!(window.find(part::CLOSE).label(), Some("Exit"));
        assert_eq!(
            window.find(part::MATCH_CASE).label(),
            Some("Respecter la casse")
        );
        assert_eq!(
            window.find(part::REPLACE_ALL).label(),
            Some("Remplacer toutes les occurrences")
        );
        assert_eq!(window.find(part::COUNT).value(), Some("2 sur 2"));
        let state = find.read(cx);
        assert_eq!(
            state
                .find_input()
                .read(cx)
                .presentation()
                .placeholder()
                .as_ref(),
            "Recherche"
        );
        assert_eq!(
            state
                .replace_input()
                .read(cx)
                .presentation()
                .placeholder()
                .as_ref(),
            "Remplacement"
        );
        assert_eq!(state.query(cx).text().as_ref(), "abc");
        assert_eq!(state.replacement(cx).as_ref(), "def");
        find.update(cx, |state, cx| {
            state.set_matches(Some(0), 0, cx);
            assert_eq!(state.count_label().as_deref(), Some("Aucun résultat"));
            state.set_matches_with_label(None, 0, "No hits", cx);
        });
        TextOverrides::default().install(cx);
        window.render_frame(cx);
        assert_eq!(window.find(part::CLOSE).label(), Some("Exit"));
        assert_eq!(window.find(part::MATCH_CASE).label(), Some("Match case"));
        assert_eq!(window.find(part::COUNT).value(), Some("No hits"));
        assert_eq!(
            find.read(cx)
                .find_input()
                .read(cx)
                .presentation()
                .placeholder()
                .as_ref(),
            "Find"
        );
    });
    assert!(events.take().is_empty());
}

#[gpui_kit::test]
fn enter_during_composition_and_cancelled_preedit_do_not_submit(cx: &mut TestAppContext) {
    use gpui_kit::EntityInputHandler as _;
    let (window, find, _) = mount_bar(cx, |bar| bar);
    let events = record(cx, &find);
    let fields = on(cx, window, |window, cx| {
        find.update(cx, |state, cx| {
            state.set_replace_open(true, cx);
            state.set_replace_draft_events(true, cx);
        });
        window.render_frame(cx);
        let state = find.read(cx);
        [state.find_input().clone(), state.replace_input().clone()]
    });
    for field in fields {
        on(cx, window, |window, cx| {
            field.update(cx, |input, cx| {
                input.focus(window, cx);
                input.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx);
            });
            window.render_frame(cx);
        });
        on(cx, window, |window, cx| {
            window.press("enter", cx);
            window.press("shift-enter", cx);
            assert!(field.read(cx).is_composing());
        });
        on(cx, window, |window, cx| {
            field.update(cx, |input, cx| {
                input.replace_and_mark_text_in_range(None, "", None, window, cx);
                assert!(!input.is_composing());
                assert!(input.value().is_empty());
            });
        });
        assert!(
            events
                .take()
                .iter()
                .all(|event| matches!(event, FindEvent::QueryChange(_)))
        );
    }
    on(cx, window, |window, cx| window.input("x", cx));
    assert_eq!(events.take(), [FindEvent::ReplaceDraftChange("x".into())]);
}

/// Whether a button has room for all of `caption`, in the font it is drawn in.
fn caption_is_whole(window: &mut Window, id: &'static str, caption: &str, cx: &App) -> bool {
    use fluent_components::button::part::LABEL;

    let theme = cx.fluent();
    let button = bounds_of(window, id);
    let label = window.within(id).find(LABEL).bounds();
    let (text, weight) = if button.size.height == FluentSize::Small.control_height() {
        (
            theme.typography.caption_1,
            theme.typography.caption_1.weight,
        )
    } else {
        (
            theme.typography.body_1,
            theme.typography.body_1_strong.weight,
        )
    };
    let mut run = window.text_style().to_run(caption.len());
    run.font.family = theme.font_family.clone();
    run.font.features = theme.font_features.clone();
    run.font.weight = weight;
    let drawn = window
        .text_system()
        .shape_line(caption.to_string().into(), text.size, &[run], None)
        .width;
    assert!(
        label.left() >= button.left() && label.right() <= button.right(),
        "{caption}: {label:?} outside {button:?}"
    );
    label.size.width >= drawn
}

/// Captions for one bar's Replace and Replace all buttons.
fn captions(replace: &'static str, replace_all: &'static str) -> FindBarLabels {
    let mut labels = FindBarLabels::default();
    labels.replace = Some(replace.into());
    labels.replace_all = Some(replace_all.into());
    labels
}

/// A bar in a window of `width`, from one side of it to the other, with its
/// replace row open.
fn mount_across(
    cx: &mut TestAppContext,
    width: f32,
    labels: FindBarLabels,
    configure: impl Fn(FindBar) -> FindBar + 'static,
) -> (AnyWindowHandle, Entity<FindState>) {
    use gpui_kit::{ParentElement as _, Styled as _, div, size};

    let retained = Retained::default();
    let window = mount(cx, size(px(width), px(400.)), {
        let retained = retained.clone();
        move |window, cx| {
            let made = retained.0.get().is_some();
            let (find, _) = retained.get_or_make(window, cx);
            if !made {
                find.update(cx, |find, cx| {
                    find.set_labels(labels.clone(), window, cx);
                    find.set_replace_open(true, cx);
                });
            }
            vec![
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .child(configure(FindBar::new("bar", &find)))
                    .into_any_element(),
            ]
        }
    });
    (window, retained.find())
}

/// Where the parts whose place depends on the captions are.
fn places(window: &Window) -> [Bounds<Pixels>; 9] {
    [
        "bar",
        part::EXPAND_TOGGLE,
        part::FIND_FIELD,
        part::OPTIONS,
        part::PREVIOUS,
        part::CLOSE,
        part::REPLACE_FIELD,
        part::REPLACE,
        part::REPLACE_ALL,
    ]
    .map(|id| bounds_of(window, id))
}

/// The least width of the text either field can be edited in.
fn editable_width(window: &mut Window) -> Pixels {
    [part::FIND_FIELD, part::REPLACE_FIELD]
        .map(|id| {
            window
                .within(id)
                .find(fluent_components::input::part::FIELD)
                .bounds()
                .size
                .width
        })
        .into_iter()
        .fold(px(f32::MAX), Pixels::min)
}

/// The fields line up at both edges, and nothing overlaps or leaves the bar.
fn assert_aligned(window: &Window, rtl: bool, context: &str) {
    let bar = bounds_of(window, "bar");
    let find = bounds_of(window, part::FIND_FIELD);
    let field = bounds_of(window, part::REPLACE_FIELD);
    let replace = bounds_of(window, part::REPLACE);
    let all = bounds_of(window, part::REPLACE_ALL);
    let close = bounds_of(window, part::CLOSE);
    assert_eq!(find.left(), field.left(), "{context}");
    assert_eq!(find.right(), field.right(), "{context}");
    if rtl {
        assert!(
            all.left() >= bar.left() && all.right() < replace.left(),
            "{context}"
        );
        assert!(replace.right() < field.left(), "{context}");
        assert_eq!(all.left(), close.left(), "{context}");
    } else {
        assert!(field.right() < replace.left(), "{context}");
        assert!(
            replace.right() < all.left() && all.right() <= bar.right(),
            "{context}"
        );
        assert_eq!(all.right(), close.right(), "{context}");
    }
}

/// Captions that fit half of the column leave the bar as it is: equal
/// buttons in the 216px (Medium) or 168px (Small) the find row takes.
#[gpui_kit::test]
fn captions_that_fit_half_the_column_get_equal_buttons(cx: &mut TestAppContext) {
    for (tier, half, field) in [
        (FluentSize::Medium, px(104.), px(242.)),
        (FluentSize::Small, px(82.), px(224.)),
    ] {
        let (window, _) = mount_across(cx, 640., captions("Replace", "All"), move |bar| {
            bar.with_size(tier)
        });
        on(cx, window, |window, _| {
            for id in [part::REPLACE, part::REPLACE_ALL] {
                assert_eq!(bounds_of(window, id).size.width, half, "{tier:?} {id}");
            }
            for id in [part::FIND_FIELD, part::REPLACE_FIELD] {
                assert_eq!(bounds_of(window, id).size.width, field, "{tier:?} {id}");
            }
            assert_aligned(window, false, "captions that fit");
        });
    }
}

#[gpui_kit::test]
fn translated_captions_are_shown_whole_where_there_is_room(cx: &mut TestAppContext) {
    use FluentSize::{Medium, Small};
    use fluent_theme::FluentTheme;
    use gpui_kit::base::LayoutDirection::{Ltr, Rtl};

    const GERMAN: (&str, &str) = ("Ersetzen", "Alle ersetzen");
    for (tier, docked, text_scale, direction) in [
        (Medium, false, 1., Ltr),
        (Small, false, 1., Rtl),
        (Medium, true, 1., Rtl),
        (Small, true, 1., Ltr),
        (Medium, false, 2., Rtl),
        (Small, false, 2., Ltr),
        (Medium, true, 2., Ltr),
        (Small, true, 2., Rtl),
    ] {
        let context = format!("{tier:?} docked={docked} {text_scale}x {direction:?}");
        cx.update(|cx| {
            fluent_components::init(cx);
            FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx);
            direction.set_global(cx);
        });
        let (window, find) = mount_across(cx, 1280., captions(GERMAN.0, GERMAN.1), move |bar| {
            bar.with_size(tier).docked(docked)
        });
        on(cx, window, |window, cx| {
            if docked {
                window.set_scale_factor(1.5);
                window.render_frame(cx);
            }
            let first = places(window);
            window.render_frame(cx);
            assert_eq!(first, places(window), "{context}: moved after a frame");
            assert_aligned(window, direction.is_rtl(), &context);
            assert!(editable_width(window) >= px(72.), "{context}");
            // A floating bar has no room for them at twice the size.
            let whole = docked || text_scale == 1.;
            for (id, caption) in [(part::REPLACE, GERMAN.0), (part::REPLACE_ALL, GERMAN.1)] {
                if whole {
                    assert!(caption_is_whole(window, id, caption, cx), "{context}");
                }
                assert_eq!(window.find(id).label(), Some(caption));
            }
            // A short count fits without moving either row.
            find.update(cx, |find, cx| find.set_matches(Some(2), 17, cx));
            window.render_frame(cx);
            assert_eq!(first, places(window), "{context}: moved by the count");
            assert!(editable_width(window) >= px(72.), "{context}: with a count");
            let width = bounds_of(window, part::COUNT).size.width;
            find.update(cx, |find, cx| find.set_replace_open(false, cx));
            window.render_frame(cx);
            assert_eq!(
                width,
                bounds_of(window, part::COUNT).size.width,
                "{context}"
            );
        });
    }
}

/// A Small bar in a 320px window has room for its fields' minimum, and a
/// Medium one only for its find row: neither gives that up for a caption.
#[gpui_kit::test]
fn long_captions_leave_the_fields_their_room_in_a_narrow_window(cx: &mut TestAppContext) {
    for docked in [false, true] {
        let small = |cx: &mut TestAppContext, labels| {
            mount_across(cx, 320., labels, move |bar| bar.small().docked(docked)).0
        };
        let window = small(cx, captions("Ersetzen und weiter", "Alle ersetzen"));
        on(cx, window, |window, _| {
            assert_aligned(window, false, "Small at 320px");
            assert!(editable_width(window) >= px(72.));
        });

        let medium = |cx: &mut TestAppContext, labels| {
            let (window, _) =
                mount_across(cx, 320., labels, move |bar| bar.medium().docked(docked));
            on(cx, window, |window, _| places(window))
        };
        let short = medium(cx, captions("Replace", "All"));
        let long = medium(cx, captions("Ersetzen", "Alle ersetzen"));
        // All but the two buttons, which share the same column by their needs.
        assert_eq!(short[..7], long[..7], "docked={docked}");
        assert_eq!(short[7].left(), long[7].left());
        assert_eq!(short[8].right(), long[8].right());
    }
}

/// Only a caption that is cut short gets a tooltip without `tooltips(true)`,
/// and the button keeps its focus when the bar's width changes that.
#[gpui_kit::test]
fn a_caption_cut_short_is_shown_in_a_tooltip(cx: &mut TestAppContext) {
    use fluent_components::tooltip::part::SURFACE;
    use gpui_kit::size;

    let (window, _) = mount_across(cx, 1280., captions("Ersetzen", "Alle ersetzen"), |bar| {
        bar.docked(true)
    });
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    let focus_replace_all = |cx: &mut TestAppContext| {
        on(cx, window, |window, cx| {
            for _ in 0..20 {
                window.press("tab", cx);
                window.render_frame(cx);
                if window.find(part::REPLACE_ALL).focused() == Some(true) {
                    return;
                }
            }
            panic!("Tab did not reach Replace all");
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.try_find(SURFACE).is_some()
        })
    };
    assert!(!focus_replace_all(cx), "a whole caption needs no tooltip");

    cx.simulate_window_resize(window, size(px(320.), px(400.)));
    on(cx, window, |window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        assert_eq!(window.find(part::REPLACE_ALL).focused(), Some(true));
        assert!(!caption_is_whole(
            window,
            part::REPLACE_ALL,
            "Alle ersetzen",
            cx
        ));
        window.press("shift-tab", cx);
        window.render_frame(cx);
    });
    assert!(focus_replace_all(cx), "a cut caption is shown whole");
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::REPLACE_ALL).focused(), Some(true));
    });
}

/// Two bars in one window size their captions apart, and a change of
/// language moves the bar at once.
#[gpui_kit::test]
fn each_bar_follows_its_own_captions(cx: &mut TestAppContext) {
    let (first, second) = (Retained::default(), Retained::default());
    let window = mount(cx, SMALL_WINDOW, {
        let bars = [("first", first.clone()), ("second", second.clone())];
        move |window, cx| {
            bars.iter()
                .map(|(id, retained)| {
                    let (find, _) = retained.get_or_make(window, cx);
                    FindBar::new(*id, &find).into_any_element()
                })
                .collect()
        }
    });
    on(cx, window, |window, cx| {
        for bar in [&first, &second] {
            bar.find().update(cx, |find, cx| {
                find.set_labels(captions("Replace", "All"), window, cx);
                find.set_replace_open(true, cx);
            });
        }
        window.render_frame(cx);
        let widths = |window: &mut Window, bar: &'static str| {
            [part::FIND_FIELD, part::REPLACE, part::REPLACE_ALL]
                .map(|id| window.within(bar).find(id).bounds().size.width)
        };
        let short = [px(242.), px(104.), px(104.)];
        assert_eq!(widths(window, "first"), short);
        assert_eq!(widths(window, "second"), short);
        second.find().update(cx, |find, cx| {
            find.set_labels(captions("Ersetzen", "Alle ersetzen"), window, cx)
        });
        window.render_frame(cx);
        assert_eq!(widths(window, "first"), short);
        let [field, replace, all] = widths(window, "second");
        assert!(field < short[0] && all > replace);
        assert_eq!(field + replace + all, px(242. + 104. * 2.));
    });
}

#[gpui_kit::test]
fn a_line_break_in_a_translated_caption_stays_on_one_line(cx: &mut TestAppContext) {
    let (window, _) = mount_across(cx, 640., captions("Replace", "Replace\nall"), |bar| bar);
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::REPLACE_ALL).label(), Some("Replace all"));
    });
}
