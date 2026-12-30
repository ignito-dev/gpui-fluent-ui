//! UI integration tests for [`fluent_components::FontPicker`].
//!
//! A font picker has no Fluent UI React reference, so the numbers of the
//! tokens table in `docs/components/fontpicker.md` are asserted here. The
//! field is Combobox's and the rows are Dropdown's options, so where the
//! table says "as Combobox's" the picker is laid out beside a Combobox and
//! the two are compared. The rest of the file goes through the flows a user
//! performs: typing, the keys, the pointer, and what a screen reader hears.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{PaintedBox, SMALL_WINDOW, announced, announced_node, mount, on, painted_boxes};
use fluent_components::fontpicker::{ROWS_IN_VIEW, part};
use fluent_components::menu::part as menu_part;
use fluent_components::{
    Button, Combobox, ComboboxState, ContextMenu, Field, FluentSize, FontPicker, FontPickerState,
    ListboxOption, MenuItem, MenuList, Sizable as _,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Focusable as _, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Pixels, Role, SharedString, Styled as _,
    TestAppContext, Window, div, px, size,
};

/// The picker's id, which its frame is observed under.
const ID: &str = "font";

/// The families most tests choose from.
const FAMILIES: &[&str] = &["Inter", "Selawik", "Serif Display", "Sans Mono"];

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<FontPickerState>,
    /// Every family `on_change` reported, in order.
    picks: Rc<RefCell<Vec<String>>>,
    families: Rc<RefCell<Vec<String>>>,
    chosen: Rc<RefCell<Option<SharedString>>>,
}

/// Mounts a picker of `families` with `selected` chosen, configured by
/// `configure`.
fn mount_picker(
    cx: &mut TestAppContext,
    families: Vec<String>,
    selected: Option<&str>,
    configure: impl Fn(FontPicker) -> FontPicker + 'static,
) -> Mounted {
    let state: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let chosen = Rc::new(RefCell::new(selected.map(SharedString::from)));
    let picks: Rc<RefCell<Vec<String>>> = Rc::default();
    let families = Rc::new(RefCell::new(families));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let chosen = chosen.clone();
        let picks = picks.clone();
        let families = families.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            let write = chosen.clone();
            let log = picks.clone();
            let picker = FontPicker::new(ID, &entity)
                .families(families.borrow().iter().cloned())
                .placeholder("Choose a font")
                .accessibility_label("Font")
                .on_change(move |family, _, _| {
                    *write.borrow_mut() = Some(family.clone());
                    log.borrow_mut().push(family.to_string());
                });
            let picker = match chosen.borrow().clone() {
                Some(family) => picker.selected_value(family),
                None => picker,
            };
            vec![configure(picker).into_any_element()]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the picker has rendered");
    Mounted {
        window,
        state,
        picks,
        families,
        chosen,
    }
}

fn families(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// Forty families, `Family 00` to `Family 39`: five lists' worth of rows.
fn many_families() -> Vec<String> {
    (0..40).map(|at| format!("Family {at:02}")).collect()
}

fn is_open(mounted: &Mounted, cx: &App) -> bool {
    mounted.state.read(cx).is_open()
}

fn active(mounted: &Mounted, cx: &App) -> Option<String> {
    mounted
        .state
        .read(cx)
        .active()
        .map(|family| family.to_string())
}

fn picks(mounted: &Mounted) -> Vec<String> {
    mounted.picks.borrow().clone()
}

fn field_text(mounted: &Mounted, cx: &App) -> String {
    mounted.state.read(cx).input().read(cx).value().to_string()
}

fn field_focused(mounted: &Mounted, window: &Window, cx: &App) -> bool {
    mounted.state.read(cx).focus_handle(cx).is_focused(window)
}

/// The names of the rows the open list has built.
fn built_rows(window: &Window) -> Vec<String> {
    window
        .find_all_by_role(Role::ListBoxOption)
        .iter()
        .filter_map(|option| option.label().map(str::to_string))
        .collect()
}

/// Presses a key and draws the frame after it.
fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
}

/// Types into the focused field and draws the frame after the field has
/// reported the change.
fn type_text(cx: &mut TestAppContext, mounted: &Mounted, text: &str) {
    on(cx, mounted.window, |window, cx| window.input(text, cx));
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
}

fn tab_in(cx: &mut TestAppContext, mounted: &Mounted) {
    on(cx, mounted.window, |window, cx| press(window, "tab", cx));
}

/// Opens the list with the chevron, as a pointer does.
fn open_with_pointer(cx: &mut TestAppContext, mounted: &Mounted) {
    on(cx, mounted.window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
    });
}

/// What was painted at exactly `bounds`.
fn painted_at(window: &Window, bounds: Bounds<Pixels>) -> Vec<PaintedBox> {
    painted_boxes(window)
        .into_iter()
        .filter(|painted| painted.bounds == bounds)
        .collect()
}

/// `inner`'s offset from `outer`'s origin, and its size.
fn relative(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(inner.origin - outer.origin, inner.size)
}

// -- The field: Combobox's -------------------------------------------------------

#[gpui_kit::test]
fn the_field_is_laid_out_as_a_combobox_at_every_size(cx: &mut TestAppContext) {
    const SIZES: [(FluentSize, &str, f32); 3] = [
        (FluentSize::Small, "small", 24.),
        (FluentSize::Medium, "medium", 32.),
        (FluentSize::Large, "large", 40.),
    ];
    let window = mount(cx, size(px(640.), px(480.)), |window, cx| {
        SIZES
            .iter()
            .flat_map(|(tier, name, _)| {
                let fonts = cx.new(|cx| FontPickerState::new(window, cx));
                let combo = cx.new(|cx| ComboboxState::new(window, cx));
                [
                    div()
                        .id(SharedString::from(format!("picker-{name}")))
                        .child(
                            FontPicker::new(ID, &fonts)
                                .families(["Inter"])
                                .selected_value("Inter")
                                .with_size(*tier),
                        )
                        .into_any_element(),
                    div()
                        .id(SharedString::from(format!("combobox-{name}")))
                        .child(
                            Combobox::new(ID, &combo)
                                .option(ListboxOption::new("Inter", "Inter"))
                                .selected_values(["Inter"])
                                .with_size(*tier),
                        )
                        .into_any_element(),
                ]
            })
            .collect()
    });
    on(cx, window, |window, _| {
        for (_, name, height) in SIZES {
            let parts = |window: &mut Window, scope: String| {
                let scope = window.within(SharedString::from(scope));
                let trigger = scope.find(part::TRIGGER).bounds();
                let input = scope.find(part::INPUT).bounds();
                let chevron = scope.find(part::EXPAND_ICON).bounds();
                (
                    trigger,
                    relative(input, trigger),
                    relative(chevron, trigger),
                )
            };
            let picker = parts(window, format!("picker-{name}"));
            let combobox = parts(window, format!("combobox-{name}"));
            assert_eq!(picker.0.size.height, px(height), "{name}");
            assert_eq!(picker.0.size.width, px(250.), "{name}");
            assert_eq!(picker.0.size, combobox.0.size, "{name}: the frame");
            assert_eq!(picker.1, combobox.1, "{name}: the text field");
            assert_eq!(picker.2, combobox.2, "{name}: the chevron");
        }
    });
}

#[gpui_kit::test]
fn the_medium_fields_lengths_are_the_tables(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |picker| picker);

    on(cx, mounted.window, |window, _| {
        let trigger = window.find(part::TRIGGER).bounds();
        let input = window.find(part::INPUT).bounds();
        let chevron = window.find(part::EXPAND_ICON).bounds();
        // The text field starts inside the 1px stroke; its 12px padding is
        // Combobox's, compared above.
        assert_eq!(input.left(), trigger.left() + px(1.));
        // The 20px chevron, 2px gap and 2px margin after the field, 10px and
        // the stroke before the edge.
        assert_eq!(chevron.size, size(px(20.), px(20.)));
        assert_eq!(chevron.left() - input.right(), px(4.));
        assert_eq!(trigger.right() - chevron.right(), px(10.) + px(1.));
    });
}

#[gpui_kit::test]
fn the_field_is_drawn_in_combobox_strokes_and_corners(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |picker| picker);

    on(cx, mounted.window, |window, cx| {
        let colors = &cx.fluent().colors;
        let frame = window.find(ID).bounds();
        let painted = painted_at(window, frame);
        assert!(
            painted
                .iter()
                .any(|quad| quad.has_background(colors.neutral_background_1)
                    && quad.has_uniform_radius(px(4.))),
            "the fill: {painted:?}"
        );
        assert!(
            painted
                .iter()
                .any(|quad| quad.border_color == colors.neutral_stroke_1
                    && quad.has_uniform_border(px(1.))),
            "the sides: {painted:?}"
        );
        assert!(
            painted
                .iter()
                .any(|quad| quad.border_color == colors.neutral_stroke_accessible
                    && quad.border_widths[2] == px(1.)),
            "the bottom: {painted:?}"
        );
    });
}

#[gpui_kit::test]
fn focus_draws_the_2px_brand_underline(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |picker| picker);

    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert!(field_focused(&mounted, window, cx));
        let colors = &cx.fluent().colors;
        let painted = painted_at(window, window.find(ID).bounds());
        assert!(
            painted
                .iter()
                .any(|quad| quad.border_color == colors.compound_brand_stroke
                    && quad.border_widths[2] == px(2.)),
            "{painted:?}"
        );
    });
}

#[gpui_kit::test]
fn a_disabled_field_takes_the_disabled_strokes_and_no_fill(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |picker| {
        picker.disabled(true)
    });

    on(cx, mounted.window, |window, cx| {
        let colors = &cx.fluent().colors;
        let painted = painted_at(window, window.find(ID).bounds());
        assert!(
            painted
                .iter()
                .any(|quad| quad.border_color == colors.neutral_stroke_disabled),
            "{painted:?}"
        );
        assert!(
            !painted
                .iter()
                .any(|quad| quad.has_background(colors.neutral_background_1)),
            "{painted:?}"
        );
    });
}

// -- The list ----------------------------------------------------------------------

#[gpui_kit::test]
fn the_list_hangs_2px_below_the_field_as_wide_with_4px_padding(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(&["Inter", "Selawik"]), Some("Inter"), |p| p);

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        let trigger = window.find(part::TRIGGER).bounds();
        let list = window.find(part::LISTBOX).bounds();
        assert_eq!(list.origin.y, trigger.bottom() + px(2.));
        assert_eq!(list.left(), trigger.left());
        assert_eq!(list.size.width, trigger.size.width);
        // Two 32px rows, 2px apart, in 4px of padding.
        assert_eq!(list.size.height, px(4. + 32. + 2. + 32. + 4.));
        let first = window.find("Inter").bounds();
        let second = window.find("Selawik").bounds();
        assert_eq!(first.origin.y, list.top() + px(4.));
        assert_eq!(first.left(), list.left() + px(4.));
        assert_eq!(first.size, size(list.size.width - px(8.), px(32.)));
        assert_eq!(second.origin.y, first.bottom() + px(2.));

        let colors = &cx.fluent().colors;
        let painted = painted_at(window, list);
        assert!(
            painted
                .iter()
                .any(|quad| quad.has_background(colors.neutral_background_1)
                    && quad.has_uniform_radius(px(4.))),
            "the surface: {painted:?}"
        );
    });
}

#[gpui_kit::test]
fn a_list_is_never_narrower_than_160px(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), None, |picker| {
        picker.with_min_width(px(120.))
    });

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(part::TRIGGER).bounds().size.width, px(120.));
        assert_eq!(window.find(part::LISTBOX).bounds().size.width, px(160.));
    });
}

#[gpui_kit::test]
fn a_row_is_dropdowns_option_with_its_check_mark(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Selawik"), |p| p);

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        let row = window.find("Selawik").bounds();
        let check = window.within("Selawik").find(part::CHECK_ICON).bounds();
        // 8px of padding, the 16px mark pulled 2px into it.
        assert_eq!(check.size, size(px(16.), px(16.)));
        assert_eq!(check.left(), row.left() + px(8.) - px(2.));
        assert_eq!(check.origin.y, row.origin.y + px(8.));
        let selected = window.find("Selawik");
        assert_eq!(selected.selected(), Some(true));
        assert_eq!(window.find("Inter").selected(), Some(false));

        let colors = &cx.fluent().colors;
        let painted = painted_at(window, row);
        assert!(
            painted.iter().all(|quad| quad.has_uniform_radius(px(4.))),
            "{painted:?}"
        );
        let _ = colors;
    });
}

#[gpui_kit::test]
fn a_row_under_the_pointer_takes_background_1_hover(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.hover("Serif Display", cx);
        window.render_frame(cx);
        let colors = &cx.fluent().colors;
        let painted = painted_at(window, window.find("Serif Display").bounds());
        assert!(
            painted.iter().any(
                |quad| quad.has_background(colors.neutral_background_1_hover)
                    && quad.has_uniform_radius(px(4.))
            ),
            "{painted:?}"
        );
    });
}

#[gpui_kit::test]
fn the_keyboards_row_draws_a_2px_ring(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Selawik"));
        let colors = &cx.fluent().colors;
        let row = window.find("Selawik").bounds();
        let ring = painted_boxes(window).into_iter().any(|quad| {
            quad.border_color == colors.stroke_focus_2
                && quad.has_uniform_border(px(2.))
                && quad.bounds.size.height >= row.size.height
                && quad.bounds.origin.y <= row.origin.y
                && quad.bounds.bottom() >= row.bottom()
                && quad.bounds.bottom() <= row.bottom() + px(4.)
        });
        assert!(ring, "a 2px ring round the active row");
    });
}

#[gpui_kit::test]
fn the_list_shows_eight_whole_rows_and_builds_only_those_in_view(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), Some("Family 00"), |p| p);

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert_eq!(ROWS_IN_VIEW, 8);
        common::assert_arrows(window, false, true);
        let list = common::list_viewport(window, part::LISTBOX);
        assert_eq!(
            window.find(part::LISTBOX).bounds().size.height,
            list.size.height + px(16.)
        );
        assert_eq!(list.size.height, px(4. + 8. * 32. + 7. * 2. + 4. + 16.));
        let built = built_rows(window);
        assert!(built.contains(&"Family 00".to_string()), "{built:?}");
        assert!(
            built.len() < 16,
            "only the rows in view and a few beyond: {built:?}"
        );
    });
    let nodes = announced(cx, mounted.window);
    assert_eq!(
        announced_node(&nodes, "listbox-rows")["size_of_set"].as_u64(),
        Some(40),
        "the list says how many families it holds, built or not"
    );
}

#[gpui_kit::test]
fn the_list_opens_scrolled_to_the_chosen_family(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), Some("Family 30"), |p| p);

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        // The scroll lands in the frame after the one that asked for it.
        window.render_frame(cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Family 30"));
        let list = common::list_viewport(window, part::LISTBOX);
        let row = window.find("Family 30").bounds();
        assert!(
            row.top() >= list.top() + px(4.) && row.bottom() <= list.bottom() - px(4.),
            "{row:?} in {list:?}"
        );
        // Opening aligns to a whole row so the first and last rows in view sit
        // flush with the 4px popup inset rather than half-clipped.
        let top_row = window.find("Family 27").bounds();
        let bottom_row = window.find("Family 34").bounds();
        assert_eq!(top_row.top(), list.top() + px(4.));
        assert_eq!(bottom_row.bottom(), list.bottom() - px(4.));
        assert!(!built_rows(window).contains(&"Family 00".to_string()));
    });
}

#[gpui_kit::test]
fn opened_or_queried_before_its_first_frame_it_catches_up(cx: &mut TestAppContext) {
    let opened: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let queried: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let window = mount(cx, size(px(640.), px(480.)), {
        let (opened, queried) = (opened.clone(), queried.clone());
        move |window, cx| {
            let open = opened
                .borrow_mut()
                .get_or_insert_with(|| {
                    let state = cx.new(|cx| FontPickerState::new(window, cx));
                    state.update(cx, |state, cx| state.set_open(true, cx));
                    state
                })
                .clone();
            let query = queried
                .borrow_mut()
                .get_or_insert_with(|| {
                    let state = cx.new(|cx| FontPickerState::new(window, cx));
                    state.update(cx, |state, cx| state.set_query("Family 2", window, cx));
                    state
                })
                .clone();
            vec![
                div()
                    .id("opened")
                    .child(
                        FontPicker::new(ID, &open)
                            .families(many_families())
                            .selected_value("Family 30"),
                    )
                    .into_any_element(),
                div()
                    .id("queried")
                    .child(FontPicker::new(ID, &query).families(many_families()))
                    .into_any_element(),
            ]
        }
    });
    let (opened, queried) = (
        opened.borrow().clone().expect("rendered"),
        queried.borrow().clone().expect("rendered"),
    );
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(
            opened.read(cx).active().map(|f| f.to_string()).as_deref(),
            Some("Family 30")
        );
        assert_eq!(
            queried.read(cx).active().map(|f| f.to_string()).as_deref(),
            Some("Family 20")
        );
    });
}

#[gpui_kit::test]
fn a_populated_picker_reports_no_matches_even_while_loading(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), None, |p| p.loading(true));

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "zz");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert!(built_rows(window).is_empty());
        let message = window.find(part::MESSAGE).bounds();
        let list = window.find(part::LISTBOX).bounds();
        // A caption1 line, 8px above and below it, in the list's 4px.
        assert_eq!(message.size.height, px(16. + 2. * 8.));
        assert_eq!(list.size.height, px(4. + 32. + 4.));
        let text = window.within(part::MESSAGE).find("text");
        assert_eq!(window.find(ID).expanded(), Some(true));
        // A list with nothing in it is no listbox.
        assert!(window.find_all_by_role(Role::ListBox).is_empty());
        assert_eq!(text.bounds().size.height, px(16.));
    });
    let nodes = announced(cx, mounted.window);
    let status = announced_node(&nodes, "message-status");
    assert_eq!(status["role"], "Status");
    assert_eq!(status["label"], "No fonts match");
    assert_eq!(status["value"], "No fonts match");
    assert_eq!(announced_node(&nodes, ID)["expanded"], true);

    on(cx, mounted.window, |window, cx| press(window, "escape", cx));
    let nodes = announced(cx, mounted.window);
    assert_eq!(announced_node(&nodes, ID)["expanded"], false);
    assert!(!nodes.iter().any(|(id, _)| id == "Name(\"message-status\")"));
    assert!(
        !nodes
            .iter()
            .any(|(_, aria)| aria["role"] == "Status" && aria.get("label").is_some())
    );
}

#[gpui_kit::test]
fn a_loading_picker_says_the_families_are_loading(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, Vec::new(), Some("Inter"), |picker| picker.loading(true));

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert_eq!(window.find(ID).expanded(), Some(true));
        // The chosen family is shown, though nothing is listed yet.
        assert_eq!(field_text(&mounted, cx), "Inter");
        assert_eq!(active(&mounted, cx), None);
    });
    let nodes = announced(cx, mounted.window);
    let status = announced_node(&nodes, "message-status");
    assert_eq!(status["role"], "Status");
    assert_eq!(status["label"], "Loading fonts…");

    *mounted.families.borrow_mut() = families(&["Selawik", "Inter"]);
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Inter"));
        assert_eq!(window.find(ID).expanded(), Some(true));
        assert_eq!(window.find_all_by_role(Role::ListBox).len(), 1);
    });
    let nodes = announced(cx, mounted.window);
    assert!(!nodes.iter().any(|(id, _)| id == "Name(\"message-status\")"));
    assert!(
        !nodes
            .iter()
            .any(|(_, aria)| aria["role"] == "Status" && aria.get("label").is_some())
    );
}

#[gpui_kit::test]
fn an_open_picker_keeps_a_visible_active_row_and_replaces_a_removed_one(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Inter"));

        *mounted.chosen.borrow_mut() = Some("Selawik".into());
        window.render_frame(cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Inter"));
        assert_eq!(window.find("Selawik").selected(), Some(true));
        assert_eq!(field_text(&mounted, cx), "Selawik");

        *mounted.families.borrow_mut() = families(&["Sans Mono", "Selawik"]);
        window.render_frame(cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Selawik"));
        press(window, "enter", cx);
        assert_eq!(picks(&mounted), ["Selawik"]);
    });
}

#[gpui_kit::test]
fn a_long_family_name_stays_on_one_line_and_keeps_its_accessible_name(cx: &mut TestAppContext) {
    const LONG: &str = "Noto Sans Display SemiCondensed Extra Bold Italic";
    let mounted = mount_picker(cx, families(&[LONG, "Inter"]), Some(LONG), |p| {
        p.preview_in_list(false)
    });

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find(part::LISTBOX).bounds().size.width, px(250.));
        let row = window.find(LONG);
        assert_eq!(row.bounds().size.height, px(32.));
        assert_eq!(row.label(), Some(LONG));
        let label = window.within(LONG).find("option-label").bounds();
        assert_eq!(label.size.height, px(20.));
    });
}

// -- Typing ------------------------------------------------------------------------

#[gpui_kit::test]
fn the_field_shows_the_chosen_family_even_when_it_is_not_listed(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Gone Grotesk"), |p| p);

    on(cx, mounted.window, |_, cx| {
        assert_eq!(field_text(&mounted, cx), "Gone Grotesk");
    });
}

#[gpui_kit::test]
fn typing_filters_ignoring_case_inside_a_name(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), None, |p| p);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "SE");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert_eq!(built_rows(window), ["Selawik", "Serif Display"]);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Selawik"));
        assert!(field_focused(&mounted, window, cx));
    });
    type_text(cx, &mounted, "ri");
    on(cx, mounted.window, |window, _| {
        assert_eq!(built_rows(window), ["Serif Display"]);
    });
}

#[gpui_kit::test]
fn set_query_types_as_the_user_would(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    on(cx, mounted.window, |window, cx| {
        mounted
            .state
            .update(cx, |state, cx| state.set_query("mono", window, cx));
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(field_text(&mounted, cx), "mono");
        assert_eq!(built_rows(window), ["Sans Mono"]);
        assert_eq!(
            mounted.state.read(cx).query().map(|q| q.to_string()),
            Some("mono".to_string())
        );
    });
}

#[gpui_kit::test]
fn enter_picks_the_active_family_and_the_field_shows_it(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), None, |p| p);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "serif");
    on(cx, mounted.window, |window, cx| {
        press(window, "enter", cx);
        assert_eq!(picks(&mounted), ["Serif Display"]);
        assert!(!is_open(&mounted, cx));
        window.render_frame(cx);
        assert_eq!(field_text(&mounted, cx), "Serif Display");
        assert!(field_focused(&mounted, window, cx));
    });
}

#[gpui_kit::test]
fn escape_closes_the_list_and_puts_the_family_back(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    tab_in(cx, &mounted);
    type_text(cx, &mounted, "sel");
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
        window.render_frame(cx);
        assert!(picks(&mounted).is_empty());
        assert_eq!(field_text(&mounted, cx), "Inter");
        assert!(mounted.state.read(cx).query().is_none());
    });
}

#[gpui_kit::test]
fn leaving_the_field_closes_the_list(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);
    // GPUI reports focus moving only in the active window.
    on(cx, mounted.window, |window, _| window.activate_window());
    cx.run_until_parked();

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        window.blur(cx);
        window.render_frame(cx);
    });
    // The blur is reported once the update that caused it is done.
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(!is_open(&mounted, cx));
        assert_eq!(field_text(&mounted, cx), "Inter");
    });
}

// -- Keys --------------------------------------------------------------------------

#[gpui_kit::test]
fn down_opens_on_the_chosen_family_then_moves_and_stops_at_the_end(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Serif Display"), |p| p);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("Serif Display"));
        assert_eq!(built_rows(window).len(), 4, "nothing typed: every family");
        for _ in 0..3 {
            press(window, "down", cx);
        }
        assert_eq!(active(&mounted, cx).as_deref(), Some("Sans Mono"));
        for _ in 0..5 {
            press(window, "up", cx);
        }
        assert_eq!(active(&mounted, cx).as_deref(), Some("Inter"));
    });
}

#[gpui_kit::test]
fn page_down_and_page_up_move_eight_rows(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), Some("Family 03"), |p| p);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "pagedown", cx);
        assert!(is_open(&mounted, cx), "Page Down opens the list");
        assert_eq!(active(&mounted, cx).as_deref(), Some("Family 03"));
        press(window, "pagedown", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Family 11"));
        window.render_frame(cx);
        let list = window.find(part::LISTBOX).bounds();
        let row = window.find("Family 11").bounds();
        assert!(
            row.bottom() <= list.bottom(),
            "the row is scrolled into view"
        );
        press(window, "pageup", cx);
        press(window, "pageup", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Family 00"));
        for _ in 0..6 {
            press(window, "pagedown", cx);
        }
        assert_eq!(active(&mounted, cx).as_deref(), Some("Family 39"));
    });
}

#[gpui_kit::test]
fn alt_down_opens_and_alt_up_closes(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Selawik"), |p| p);

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        press(window, "alt-down", cx);
        assert!(is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("Selawik"));
        press(window, "alt-up", cx);
        assert!(!is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
    });
}

// -- Pointer -----------------------------------------------------------------------

#[gpui_kit::test]
fn the_chevron_toggles_the_list_and_focuses_the_field(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert!(is_open(&mounted, cx));
        assert!(field_focused(&mounted, window, cx));
        // Opened by the pointer, the chosen row draws no ring.
        let ring = cx.fluent().colors.stroke_focus_2;
        assert!(
            !painted_boxes(window)
                .iter()
                .any(|quad| quad.border_color == ring && quad.has_uniform_border(px(2.)))
        );
    });
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |_, cx| assert!(!is_open(&mounted, cx)));
}

#[gpui_kit::test]
fn clicking_a_row_picks_its_family(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    on(cx, mounted.window, |window, cx| {
        window.click(part::INPUT, cx);
        window.render_frame(cx);
        assert!(is_open(&mounted, cx));
        window.click("Sans Mono", cx);
        window.render_frame(cx);
        assert_eq!(picks(&mounted), ["Sans Mono"]);
        assert!(!is_open(&mounted, cx));
        window.render_frame(cx);
        assert_eq!(field_text(&mounted, cx), "Sans Mono");
    });
}

#[gpui_kit::test]
fn on_change_reports_without_applying(cx: &mut TestAppContext) {
    let picked: Rc<RefCell<Vec<String>>> = Rc::default();
    let state: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let picked = picked.clone();
        let state = state.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            let picked = picked.clone();
            vec![
                FontPicker::new(ID, &entity)
                    .families(FAMILIES.iter().copied())
                    .selected_value("Inter")
                    .on_change(move |family, _, _| picked.borrow_mut().push(family.to_string()))
                    .into_any_element(),
            ]
        }
    });
    let state = state.borrow().clone().expect("rendered");
    on(cx, window, |window, cx| {
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        window.click("Selawik", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(*picked.borrow(), ["Selawik"]);
        // The caller kept "Inter", so the field still shows it.
        assert_eq!(state.read(cx).input().read(cx).value().as_ref(), "Inter");
    });
}

// -- Disabled ----------------------------------------------------------------------

#[gpui_kit::test]
fn a_disabled_picker_takes_no_focus_and_says_what_it_holds(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Selawik"), |picker| {
        picker.disabled(true)
    });

    on(cx, mounted.window, |window, cx| {
        press(window, "tab", cx);
        assert!(!field_focused(&mounted, window, cx));
        press(window, "down", cx);
        assert!(!is_open(&mounted, cx));
        assert!(window.find_all_by_role(Role::EditableComboBox).is_empty());
        assert_eq!(window.find_all_by_role(Role::ComboBox).len(), 1);
        let frame = window.find(ID);
        assert_eq!(frame.role(), Some(Role::ComboBox));
        assert_eq!(frame.disabled(), Some(true));
        assert_eq!(frame.label(), Some("Font"));
        assert_eq!(frame.value(), Some("Selawik"));
    });
}

// -- Accessibility -----------------------------------------------------------------

#[gpui_kit::test]
fn the_field_is_a_named_combobox_and_its_rows_are_options_in_a_listbox(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    on(cx, mounted.window, |window, cx| {
        let expanded = |window: &Window| {
            let editors = window.find_all_by_role(Role::EditableComboBox);
            assert_eq!(editors.len(), 1);
            assert_eq!(editors[0].label(), Some("Font"));
            editors[0].expanded()
        };
        assert_eq!(expanded(window), Some(false));
        press(window, "tab", cx);
        press(window, "down", cx);
        assert!(field_focused(&mounted, window, cx));
        assert_eq!(expanded(window), Some(true));
        let lists = window.find_all_by_role(Role::ListBox);
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].label(), Some("Font"));
        assert_eq!(window.find("Inter").role(), Some(Role::ListBoxOption));
        assert_eq!(window.find("Inter").label(), Some("Inter"));
    });
    let nodes = announced(cx, mounted.window);
    let inter = announced_node(&nodes, "Inter");
    assert_eq!(inter["position_in_set"].as_u64(), Some(0));
    assert_eq!(inter["size_of_set"].as_u64(), Some(4));
}

#[gpui_kit::test]
fn the_editable_combobox_reports_its_value_and_popup_state(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), None, common::unchanged);
    let check = |cx: &mut TestAppContext, value, expanded| {
        let nodes = announced(cx, mounted.window);
        common::assert_combobox_editor(&nodes, "Font", "Choose a font", value, expanded);
    };
    check(cx, "", false);
    tab_in(cx, &mounted);
    type_text(cx, &mounted, "serif");
    check(cx, "serif", true);
    on(cx, mounted.window, |window, cx| {
        assert!(field_focused(&mounted, window, cx));
        press(window, "enter", cx);
    });
    check(cx, "Serif Display", false);
}

#[gpui_kit::test]
fn a_field_names_the_picker_it_holds(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let fonts = window.use_keyed_state("fonts", cx, FontPickerState::new);
        vec![
            Field::new("font-field", "Document font")
                .control(
                    FontPicker::new(ID, &fonts)
                        .families(["Inter"])
                        .selected_value("Inter"),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let named = window.find_all_by_label("Document font");
        let roles: Vec<_> = named.iter().map(|node| node.role()).collect();
        assert_eq!(
            roles,
            vec![Some(Role::ComboBox), Some(Role::EditableComboBox)]
        );
        assert_eq!(named[0].value(), Some("Inter"));
    });
}

/// Disabling an open picker closes navigation and clears any pending open so
/// re-enabling does not unexpectedly reopen a stale popup.
#[gpui_kit::test]
fn disabling_while_open_closes_list_and_clears_pending_open(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let state: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let disabled = disabled.clone();
        let state = state.clone();
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            vec![
                FontPicker::new(ID, &entity)
                    .families(FAMILIES.iter().copied())
                    .selected_value("Inter")
                    .disabled(disabled.get())
                    .accessibility_label("Font")
                    .into_any_element(),
            ]
        }
    });
    let state = state.borrow().clone().expect("rendered");

    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_open(true, cx));
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        assert!(state.read(cx).active().is_some());

        // Disable while open, also queue a pending open request before render.
        state.update(cx, |state, cx| state.set_open(true, cx));
        disabled.set(true);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(state.read(cx).active(), None);
        assert!(window.find_all_by_role(Role::ListBox).is_empty());

        // Re-enabling must stay closed.
        disabled.set(false);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert!(window.find_all_by_role(Role::ListBox).is_empty());
    });
}

/// Closing the list (Escape, pick, blur, or `set_open(false)`) clears
/// `active()` so callers do not observe a stale highlighted family.
#[gpui_kit::test]
fn closing_clears_active_family(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p);

    on(cx, mounted.window, |window, cx| {
        // Escape clears active.
        press(window, "tab", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Inter"));
        press(window, "escape", cx);
        assert!(!is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx), None);

        // Picking clears active.
        press(window, "down", cx);
        press(window, "down", cx);
        assert_eq!(active(&mounted, cx).as_deref(), Some("Selawik"));
        press(window, "enter", cx);
        assert!(!is_open(&mounted, cx));
        assert_eq!(active(&mounted, cx), None);

        // set_open(false) clears active.
        mounted
            .state
            .update(cx, |state, cx| state.set_open(true, cx));
        window.render_frame(cx);
        assert!(active(&mounted, cx).is_some());
        mounted
            .state
            .update(cx, |state, cx| state.set_open(false, cx));
        assert_eq!(active(&mounted, cx), None);
    });
}

// -- Builders ----------------------------------------------------------------------

#[gpui_kit::test]
fn builders_set_what_the_readers_report(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| Vec::new());
    on(cx, window, |window, cx| {
        let state = cx.new(|cx| FontPickerState::new(window, cx));
        let picker = FontPicker::new(ID, &state);
        assert_eq!(picker.family_count(), 0);
        assert!(picker.selection().is_none());
        assert!(!picker.is_loading() && !picker.is_disabled() && !picker.is_invalid());
        let picker = picker
            .families(["Inter", "Selawik"])
            .selected_value("Selawik")
            .loading(true)
            .disabled(true)
            .invalid(true);
        assert_eq!(picker.family_count(), 2);
        assert_eq!(picker.selection().map(|s| s.as_ref()), Some("Selawik"));
        assert!(picker.is_loading() && picker.is_disabled() && picker.is_invalid());
        assert!(!state.read(cx).is_open());
        state.update(cx, |state, cx| state.set_open(true, cx));
        assert!(state.read(cx).is_open());
    });
}

#[gpui_kit::test]
fn outside_primary_and_middle_presses_are_consumed_while_secondary_passes_through_and_trigger_toggles(
    cx: &mut TestAppContext,
) {
    let state: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let clicks = Rc::new(Cell::new(0));
    let middle = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, clicks, middle) = (state.clone(), clicks.clone(), middle.clone());
        move |window, cx| {
            let entity = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            let (clicks, middle) = (clicks.clone(), middle.clone());
            vec![
                FontPicker::new(ID, &entity)
                    .families(FAMILIES.iter().copied())
                    .placeholder("Choose a font")
                    .into_any_element(),
                div()
                    .mt(px(260.))
                    .flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                                middle.set(middle.get() + 1)
                            })
                            .child(
                                Button::new("outside")
                                    .label("Outside")
                                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                            ),
                    )
                    .child(
                        ContextMenu::new("outside-ctx")
                            .target(Button::new("ctx-target").label("Target"))
                            .list(MenuList::new().entry(MenuItem::new("ctx-open", "Open"))),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    let state = state.borrow().clone().expect("the picker has rendered");

    on(cx, window, |window, cx| {
        // Trigger toggles open and closed.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());

        // Primary press on an outside button closes the list and does not fire
        // the button.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.click("outside", cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(clicks.get(), 0);

        // Middle press outside closes the list and is consumed.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        let outside = window.find("outside").bounds().center();
        window.pointer_down(outside, MouseButton::Middle, cx);
        window.pointer_up(outside, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(middle.get(), 0);

        // Secondary press on a ContextMenu target closes the list and opens
        // that context menu in one press.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open());
        window.right_click("ctx-target", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());
        assert!(window.try_find(menu_part::SURFACE).is_some());
        assert!(window.try_find("ctx-open").is_some());
    });
}

#[gpui_kit::test]
fn rtl_mirrors_fontpicker_chevron_and_listbox_options(cx: &mut TestAppContext) {
    use fluent_components::dropdown::part as dropdown_part;
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let state: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            vec![
                FontPicker::new(ID, &s)
                    .families(FAMILIES.iter().copied())
                    .selected_value("Inter")
                    .w(px(260.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let input = window.find(part::INPUT).bounds();
        let expand = window.find(part::EXPAND_ICON).bounds();
        assert!(
            expand.right() <= input.left(),
            "RTL FontPicker chevron ({expand:?}) should sit left of input ({input:?})"
        );

        // Open listbox: selected option's checkmark sits on the right side of the row.
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let row = window.find("Inter").bounds();
        let check = window
            .within("Inter")
            .find(dropdown_part::CHECK_ICON)
            .bounds();
        assert!(
            check.center().x > row.center().x,
            "RTL FontPicker option checkmark ({check:?}) should sit on right half of row ({row:?})"
        );
    });

    // Loading message row: spinner sits right of message text in RTL.
    let loading_state: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let win_loading = mount(cx, SMALL_WINDOW, {
        let state = loading_state.clone();
        move |window, cx| {
            let s = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            vec![
                FontPicker::new("font-loading", &s)
                    .loading(true)
                    .w(px(260.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win_loading, |window, cx| {
        window.render_frame(cx);
        window.click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        let spinner = window.find("fontpicker-loading-spinner").bounds();
        let text = window.within(part::MESSAGE).find("text").bounds();
        assert!(
            text.right() <= spinner.left(),
            "RTL FontPicker loading spinner ({spinner:?}) should sit right of message text ({text:?})"
        );
    });
}

#[gpui_kit::test]
fn disabled_placeholder_preserves_ltr_alignment_and_mirrors_in_rtl(cx: &mut TestAppContext) {
    use gpui_kit::TextAlign;
    use gpui_kit::base::LayoutDirection;

    let measure = |cx: &mut TestAppContext,
                   dir: LayoutDirection,
                   sz: FluentSize,
                   explicit: Option<TextAlign>,
                   wrap_center: bool,
                   disabled: bool| {
        cx.update(|cx| dir.set_global(cx));
        let state: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
        let window = mount(cx, size(px(640.), px(480.)), {
            let state = state.clone();
            move |window, cx| {
                let s = state
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                    .clone();
                let picker = FontPicker::new(ID, &s)
                    .with_size(sz)
                    .disabled(disabled)
                    .placeholder("Test")
                    .w(px(320.))
                    .underline();
                let picker = match explicit {
                    Some(TextAlign::Left) => picker.text_left(),
                    Some(TextAlign::Center) => picker.text_center(),
                    Some(TextAlign::Right) => picker.text_right(),
                    None => picker,
                };
                if wrap_center {
                    vec![div().text_center().child(picker).into_any_element()]
                } else {
                    vec![picker.into_any_element()]
                }
            }
        });
        let input_state = state
            .borrow()
            .as_ref()
            .unwrap()
            .read_with(cx, |s, _| s.input().clone());
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            if disabled {
                let scale = window.scale_factor();
                let marks = window.painted_underlines();
                assert_eq!(marks.len(), 1, "expected one placeholder underline");
                px(marks[0].bounds.origin.x.as_f32() / scale)
            } else {
                input_state
                    .read(cx)
                    .range_to_bounds(&(0..0))
                    .expect("live placeholder bounds")
                    .left()
            }
        })
    };

    for (sz, expected_ltr_x) in [
        (FluentSize::Small, px(29.)),
        (FluentSize::Medium, px(33.)),
        (FluentSize::Large, px(39.)),
    ] {
        // LTR unstyled: disabled placeholder keeps its intrinsic width (29/33/39px)
        // both standalone and inside a centred ancestor, matching 99378791.
        let ltr_plain = measure(cx, LayoutDirection::Ltr, sz, None, false, true);
        let ltr_parent_center = measure(cx, LayoutDirection::Ltr, sz, None, true, true);
        assert_eq!(
            ltr_plain, expected_ltr_x,
            "LTR unstyled disabled FontPicker ({sz:?}) should stay at {expected_ltr_x:?}"
        );
        assert!(
            (ltr_parent_center - expected_ltr_x).abs() <= px(1.),
            "LTR unstyled disabled FontPicker ({sz:?}) under .text_center() parent should stay near {expected_ltr_x:?}, got {ltr_parent_center:?}"
        );

        // LTR explicit alignment on the picker: disabled matches live.
        for align in [TextAlign::Center, TextAlign::Right] {
            let live_x = measure(cx, LayoutDirection::Ltr, sz, Some(align), false, false);
            let dis_x = measure(cx, LayoutDirection::Ltr, sz, Some(align), false, true);
            assert!(
                (live_x - dis_x).abs() <= px(1.5),
                "LTR FontPicker ({sz:?}, {align:?}): disabled ({dis_x:?}) must match live ({live_x:?})"
            );
        }

        // RTL default and explicit .text_left(): disabled matches live.
        for explicit in [None, Some(TextAlign::Left)] {
            let live_x = measure(cx, LayoutDirection::Rtl, sz, explicit, false, false);
            let dis_x = measure(cx, LayoutDirection::Rtl, sz, explicit, false, true);
            assert!(
                (live_x - dis_x).abs() <= px(1.5),
                "RTL FontPicker ({sz:?}, {explicit:?}): disabled ({dis_x:?}) must match live ({live_x:?})"
            );
        }
    }

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

// Open and close with focus on an accessible control. A debug build must
// not make two accessibility focus claims in one frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let mounted = mount_picker(
        cx,
        families(&["Inter", "Selawik"]),
        Some("Inter"),
        |picker| picker,
    );
    let _ = announced(cx, mounted.window);
    tab_in(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        common::assert_accessible_focus(window);
    });
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.draw(cx).clear(cx);
        assert!(is_open(&mounted, cx));
    });
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.draw(cx).clear(cx);
        assert!(!is_open(&mounted, cx));
    });
    cx.run_until_parked();
}

// -- Live-region popup announcements ----------------------------------------------

#[gpui_kit::test]
fn live_status_announces_virtualized_navigation_filtering_and_stays_exclusive(
    cx: &mut TestAppContext,
) {
    use common::{announced_statuses, assert_single_status};
    use gpui_kit::ElementInputHandler;
    use gpui_kit::test::TestInput;

    let mounted = mount_picker(cx, many_families(), Some("Family 01"), |p| {
        p.preview_in_list(false)
    });
    common::activate(cx, mounted.window);

    // Closed first frame: stable status node is silent.
    let status_id = assert_single_status(&announced_statuses(cx, mounted.window), None);

    // Pointer-only opening and hovering stay silent.
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        let target = window.find("Family 02").bounds().center();
        window.pointer_move(target, None, cx);
        window.render_frame(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Close and reopen with keyboard Down: opens on selected Family 01 (2 of 40).
    on(cx, mounted.window, |window, cx| {
        press(window, "escape", cx);
        press(window, "down", cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Family 01, selected, 2 of 40")
        ),
        status_id
    );

    // External selection change while open does not echo a new announcement.
    *mounted.chosen.borrow_mut() = Some("Family 05".into());
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Family 01, selected, 2 of 40")
        ),
        status_id
    );

    // Down, PageDown (virtualized), PageUp, Up, and clamped Up.
    for (stroke, expected) in [
        ("down", "Family 02, 3 of 40"),
        ("pagedown", "Family 10, 11 of 40"),
        ("pageup", "Family 02, 3 of 40"),
        ("up", "Family 01, 2 of 40"),
        ("up", "Family 00, 1 of 40"),
        ("up", "Family 00, 1 of 40"),
    ] {
        on(cx, mounted.window, |window, cx| press(window, stroke, cx));
        assert_eq!(
            assert_single_status(&announced_statuses(cx, mounted.window), Some(expected)),
            status_id
        );
    }

    // Filtering announces live filtered counts; no matches keeps message-status exclusive.
    *mounted.chosen.borrow_mut() = None;
    on(cx, mounted.window, |window, cx| press(window, "escape", cx));
    type_text(cx, &mounted, "Family 2");
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Family 20, 1 of 10")
        ),
        status_id
    );
    type_text(cx, &mounted, "z");
    let statuses = announced_statuses(cx, mounted.window);
    let active_labels: Vec<_> = statuses
        .iter()
        .filter_map(|(_, id, aria)| aria["label"].as_str().map(|l| (id.as_str(), l)))
        .collect();
    assert_eq!(
        active_labels,
        [("Name(\"message-status\")", "No fonts match")],
        "option status must stay silent while message-status is shown: {statuses:?}"
    );

    // IME composition suppresses option announcements until committed.
    on(cx, mounted.window, |window, cx| press(window, "escape", cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );
    let input = on(cx, mounted.window, |_, cx| {
        mounted.state.read(cx).input().clone()
    });
    on(cx, mounted.window, |window, cx| {
        let bounds = window.find(part::INPUT).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .compose_text(None, "Family 3", None, cx);
        assert!(input.read(cx).is_composing());
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );
    on(cx, mounted.window, |window, cx| {
        let bounds = window.find(part::INPUT).bounds();
        TestInput::new(ElementInputHandler::new(bounds, input.clone()), window)
            .commit_text("Family 3", cx);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Family 30, 1 of 10")
        ),
        status_id
    );

    // Enter selects and closes silently.
    on(cx, mounted.window, |window, cx| press(window, "enter", cx));
    assert_eq!(picks(&mounted), ["Family 30"]);
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );

    // Loading with empty families keeps message-status exclusive.
    let loading = mount_picker(cx, Vec::new(), None, |p| p.loading(true));
    tab_in(cx, &loading);
    on(cx, loading.window, |window, cx| press(window, "down", cx));
    let statuses = announced_statuses(cx, loading.window);
    let active_labels: Vec<_> = statuses
        .iter()
        .filter_map(|(_, id, aria)| aria["label"].as_str().map(|l| (id.as_str(), l)))
        .collect();
    assert_eq!(
        active_labels,
        [("Name(\"message-status\")", "Loading fonts…")],
        "option status must stay silent while loading: {statuses:?}"
    );

    // Disabled font picker stays silent.
    let disabled = mount_picker(cx, families(FAMILIES), Some("Inter"), |p| p.disabled(true));
    assert_single_status(&announced_statuses(cx, disabled.window), None);
}

#[gpui_kit::test]
fn live_status_isolates_two_font_pickers_in_one_window(cx: &mut TestAppContext) {
    use common::announced_statuses;

    let first: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let second: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (first, second) = (first.clone(), second.clone());
        move |window, cx| {
            let a = first
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            let b = second
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                .clone();
            vec![
                FontPicker::new("font-a", &a)
                    .families(["Inter", "Selawik"])
                    .preview_in_list(false)
                    .accessibility_label("Heading font")
                    .into_any_element(),
                FontPicker::new("font-b", &b)
                    .families(["Mono", "Serif"])
                    .preview_in_list(false)
                    .accessibility_label("Body font")
                    .into_any_element(),
            ]
        }
    });
    let first = first.borrow().clone().unwrap();
    let second = second.borrow().clone().unwrap();
    common::activate(cx, window);

    let statuses = announced_statuses(cx, window);
    assert_eq!(statuses.len(), 2);
    assert_ne!(statuses[0].0, statuses[1].0);

    on(cx, window, |window, cx| {
        first.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
        press(window, "down", cx);
    });
    let active_texts: Vec<_> = announced_statuses(cx, window)
        .into_iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str().map(str::to_string))
        .collect();
    assert_eq!(active_texts, ["Selawik, 2 of 2"]);

    on(cx, window, |window, cx| {
        second.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        press(window, "down", cx);
    });
    let active_texts: Vec<_> = announced_statuses(cx, window)
        .into_iter()
        .filter_map(|(_, _, aria)| aria["label"].as_str().map(str::to_string))
        .collect();
    assert_eq!(active_texts, ["Mono, 1 of 2"]);
}

#[gpui_kit::test]
fn live_status_probe_stays_silent_when_inactive_window_filters(cx: &mut TestAppContext) {
    use common::{announced_statuses, assert_single_status};

    let mounted = mount_picker(cx, vec!["Inter".into(), "Selawik".into()], None, |p| p);
    // Unactivated window (active_window() == None) must stay silent on navigation.
    on(cx, mounted.window, |window, cx| {
        mounted.state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        press(window, "down", cx);
    });
    let status_id = assert_single_status(&announced_statuses(cx, mounted.window), None);

    common::activate(cx, mounted.window);
    on(cx, mounted.window, |window, cx| {
        press(window, "escape", cx);
        press(window, "down", cx);
    });
    assert_eq!(
        assert_single_status(
            &announced_statuses(cx, mounted.window),
            Some("Inter, 1 of 2"),
        ),
        status_id
    );

    // Deactivate the window (active_window() becomes None): an async/programmatic
    // FontPickerState::set_query must not announce in the background window.
    gpui_kit::VisualTestContext::from_window(mounted.window, cx).deactivate_window();
    on(cx, mounted.window, |window, cx| {
        mounted
            .state
            .update(cx, |state, cx| state.set_query("Inter", window, cx));
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        assert_single_status(&announced_statuses(cx, mounted.window), None),
        status_id
    );
}

#[gpui_kit::test]
fn a_language_change_updates_the_open_font_status(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};

    let mounted = mount_picker(cx, Vec::new(), None, |picker| picker.loading(true));
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::LoadingFonts => Some("Chargement des polices…".into()),
            _ => None,
        })
        .install(cx);
        window.render_frame(cx);
    });
    let nodes = announced(cx, mounted.window);
    let status = announced_node(&nodes, "message-status");
    assert_eq!(status["label"], "Chargement des polices…");
    assert_eq!(status["value"], status["label"]);
}

#[gpui_kit::test]
fn changing_density_keeps_virtual_rows_aligned_and_selection_visible(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), Some("Family 30"), |p| p);
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        // The rows of a compact application touch.
        for (tier, gap) in [(FluentSize::Small, 0.), (FluentSize::Medium, 2.)] {
            fluent_components::change_control_size(tier, cx);
            window.render_frame(cx);
            window.render_frame(cx);
            let list = common::list_viewport(window, part::LISTBOX);
            let row = window.find("Family 30").bounds();
            let height = tier.control_height();
            assert_eq!(list.size.height, height * 8. + px(gap * 7. + 8.));
            assert_eq!(row.size.height, height);
            assert!(row.top() >= list.top() && row.bottom() <= list.bottom());
            assert_eq!(active(&mounted, cx).as_deref(), Some("Family 30"));
        }
    });
}

// A disabled field is drawn as its text alone. A hint that does not fit ends
// in an ellipsis instead of being cut in the middle of a letter.
#[gpui_kit::test]
fn a_disabled_fields_long_hint_ends_in_an_ellipsis(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;
    const LONG: &str = "Everything that can be chosen here, with a hint much longer than the field";
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|cx| direction.set_global(cx));
        let mounted = mount_picker(cx, families(FAMILIES), None, |field| {
            field
                .placeholder(LONG)
                .disabled(true)
                .w(px(240.))
                .underline()
        });
        on(cx, mounted.window, |window, cx| {
            window.render_frame(cx);
            // The line under the text is as wide as the text that is painted.
            let lines = window.painted_underlines();
            assert_eq!(lines.len(), 1, "one line of text");
            let cut = px(lines[0].bounds.size.width.as_f32() / window.scale_factor());
            assert!(
                cut > px(120.) && cut < px(240.),
                "{direction:?}: {cut:?} of the hint is drawn"
            );
        });
    }
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn a_low_virtual_list_reveals_the_chosen_family_between_the_arrows(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), Some("Family 30"), |picker| picker);
    cx.simulate_window_resize(mounted.window, size(px(480.), px(172.)));
    cx.run_until_parked();
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |w, cx| {
        w.render_frame(cx);
        let view = common::list_viewport(w, part::LISTBOX);
        let row = w.find("Family 30").bounds();
        assert!(row.top() >= view.top() && row.bottom() <= view.bottom());
        let before = built_rows(w);
        assert!(before.len() < 10);
        w.click("popup-scroll-up", cx);
        w.render_frame(cx);
        assert_ne!(built_rows(w), before);
        assert!(field_focused(&mounted, w, cx));
        assert_eq!(active(&mounted, cx).as_deref(), Some("Family 30"));
        press(w, "down", cx);
        w.render_frame(cx);
        let row = w.find("Family 31").bounds();
        assert!(row.top() >= view.top() && row.bottom() <= view.bottom());
    });
}

#[gpui_kit::test]
fn snapped_font_gaps_keep_the_selection_centred_and_steps_aligned(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), Some("Family 10"), |p| p);
    cx.update(|cx| fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(1.1), cx));
    on(cx, mounted.window, |w, cx| {
        w.set_scale_factor(1.25);
        w.render_frame(cx);
    });
    open_with_pointer(cx, &mounted);
    let top = on(cx, mounted.window, |w, cx| {
        w.render_frame(cx);
        let view = common::list_viewport(w, part::LISTBOX);
        let top = view.top() + w.pixel_snap(px(4.));
        let pitch = w.find("Family 07").bounds().size.height + w.pixel_snap(px(2.));
        assert!((w.find("Family 07").bounds().top() - top).abs() < px(0.01));
        assert!((w.find("Family 10").bounds().top() - top - pitch * 3.).abs() < px(0.01));
        assert!((w.find("Family 14").bounds().top() - top - pitch * 7.).abs() < px(0.01));
        w.hover("popup-scroll-down", cx);
        top
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(2200));
    cx.run_until_parked();
    on(cx, mounted.window, |w, cx| {
        w.render_frame(cx);
        let after = w.find("Family 27").bounds().top();
        assert!((after - top).abs() < px(0.01), "{after:?} vs {top:?}");
        press(w, "down", cx);
        let view = common::list_viewport(w, part::LISTBOX);
        let row = w.find("Family 11").bounds();
        assert!(row.top() >= view.top() && row.bottom() <= view.bottom());
    });
}

#[gpui_kit::test]
fn paging_eight_families_keeps_one_whole_row_of_overlap(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), None, |p| p);
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |w, cx| {
        w.render_frame(cx);
        for (arrow, first, last, up) in [
            ("popup-scroll-down", "Family 07", "Family 14", true),
            ("popup-scroll-up", "Family 00", "Family 07", false),
        ] {
            w.click(arrow, cx);
            w.render_frame(cx);
            common::assert_arrows(w, up, true);
            common::assert_list_at_start(w, part::LISTBOX, first, "page", cx);
            let view = common::list_viewport(w, part::LISTBOX);
            assert_eq!(
                view.bottom() - w.find(last).bounds().bottom(),
                px(if up { 4. } else { 20. })
            );
        }
    });
}

#[gpui_kit::test]
fn stationary_font_arrow_pages_twice_without_selecting(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), None, |p| p);
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |w, cx| {
        common::double_click_arrow(w, "popup-scroll-down", cx);
        common::assert_list_at_start(w, part::LISTBOX, "Family 14", "second click", cx);
        assert!(picks(&mounted).is_empty());
    });
}

#[gpui_kit::test]
fn stationary_font_arrow_pages_twice_above_the_trigger(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), Some("Family 39"), |p| p.mt(px(350.)));
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |w, cx| {
        w.render_frame(cx);
        assert!(w.find(part::LISTBOX).bounds().bottom() <= w.find(ID).bounds().top());
        common::assert_arrows(w, true, false);
        common::double_click_arrow(w, "popup-scroll-up", cx);
        common::assert_list_at_start(w, part::LISTBOX, "Family 18", "second click", cx);
        assert!(picks(&mounted).is_empty());
    });
}

#[gpui_kit::test]
fn stationary_font_popup_does_not_flip_while_scrolling(cx: &mut TestAppContext) {
    let mounted = mount_picker(cx, many_families(), None, |p| p.mt(px(350.)));
    // 296 px after the 2px gap, between the former 294px and 310px heights.
    cx.simulate_window_resize(mounted.window, size(px(640.), px(700.)));
    cx.run_until_parked();
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |w, cx| {
        w.render_frame(cx);
        let popup = w.find(part::LISTBOX).bounds();
        assert!(popup.bottom() <= w.find(ID).bounds().top());
        for arrow in ["popup-scroll-down", "popup-scroll-up"] {
            for _ in 0..5 {
                w.click(arrow, cx);
                w.render_frame(cx);
                assert_eq!(w.find(part::LISTBOX).bounds(), popup);
            }
            let at_end = arrow == "popup-scroll-down";
            common::assert_arrows(w, at_end, !at_end);
        }
    });
}

#[gpui_kit::test]
fn stationary_font_hover_repeats_from_both_edges(cx: &mut TestAppContext) {
    for (selected, arrow, rows) in [
        ("Family 00", "popup-scroll-down", ["Family 01", "Family 02"]),
        ("Family 39", "popup-scroll-up", ["Family 31", "Family 30"]),
    ] {
        let mounted = mount_picker(cx, many_families(), Some(selected), |p| p);
        open_with_pointer(cx, &mounted);
        common::check_edge_hover(cx, mounted.window, arrow, rows, |w, _| {
            common::list_viewport(w, part::LISTBOX).top() + px(4.)
        });
    }
}

#[gpui_kit::test]
fn virtual_font_pages_reach_both_edges_without_a_partial_step(cx: &mut TestAppContext) {
    for scale in [1., 1.25, 1.5] {
        for (count, pages) in [(9, 1), (36, 4)] {
            let mut families = many_families();
            families.truncate(count);
            cx.update(|cx| cx.set_reduce_motion(true));
            let mounted = mount_picker(
                cx,
                families,
                None,
                move |p| {
                    if count == 9 { p.small() } else { p }
                },
            );
            on(cx, mounted.window, |w, cx| {
                w.set_scale_factor(scale);
                w.render_frame(cx);
            });
            open_with_pointer(cx, &mounted);
            on(cx, mounted.window, |w, cx| {
                let popup = w.find(part::LISTBOX).bounds();
                for down in [true, false] {
                    let arrow = if down {
                        "popup-scroll-down"
                    } else {
                        "popup-scroll-up"
                    };
                    for i in 1..=pages {
                        w.click(arrow, cx);
                        w.render_frame(cx);
                        assert_eq!(
                            w.find(part::LISTBOX).bounds(),
                            popup,
                            "{scale}x {count} {arrow} {i}"
                        );
                        common::assert_arrows(w, down || i < pages, !down || i < pages);
                        let view = common::list_viewport(w, part::LISTBOX);
                        if down && i == pages {
                            let last = w.find(format!("Family {:02}", count - 1)).bounds();
                            assert!((view.bottom() - last.bottom() - px(4.)).abs() < px(0.01));
                        } else {
                            let index = if down { i } else { pages - i } * 7;
                            let first = w.find(format!("Family {index:02}")).bounds();
                            assert!((first.top() - view.top() - px(4.)).abs() < px(0.01));
                        }
                    }
                }
                for key in ["pagedown", "pageup"] {
                    press(w, key, cx);
                    w.render_frame(cx);
                    let view = common::list_viewport(w, part::LISTBOX);
                    let row = w.find(active(&mounted, cx).unwrap()).bounds();
                    assert!(row.top() >= view.top() && row.bottom() <= view.bottom());
                }
            });
            common::settle_frames(cx, mounted.window);
        }
    }
}

#[gpui_kit::test]
fn a_long_fractional_list_pages_back_from_the_last_whole_row(cx: &mut TestAppContext) {
    let families = (0..400).map(|i| format!("Family {i}")).collect();
    let mounted = mount_picker(cx, families, Some("Family 399"), |p| p);
    on(cx, mounted.window, |w, cx| {
        w.set_scale_factor(1.25);
        w.render_frame(cx);
    });
    open_with_pointer(cx, &mounted);
    on(cx, mounted.window, |w, cx| {
        w.render_frame(cx);
        common::assert_arrows(w, true, false);
        w.click("popup-scroll-up", cx);
        w.render_frame(cx);
        common::assert_arrows(w, true, true);
        let view = common::list_viewport(w, part::LISTBOX);
        let first = w.find("Family 385").bounds();
        assert_eq!(w.pixel_snap(first.top() - view.top()), px(4.));
        w.click("popup-scroll-down", cx);
        w.render_frame(cx);
        common::assert_arrows(w, true, false);
    });
}
