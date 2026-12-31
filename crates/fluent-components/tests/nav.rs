//! UI integration tests for [`fluent_components::Nav`].

mod advanced;
mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use advanced::measured;
use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes, painted_boxes_within};
use fluent_assets::IconName;
use fluent_components::{
    FluentSize, Hamburger, MenuItem, MenuList, Nav, NavAction, NavAppItem, NavCategory, NavDivider,
    NavItem, NavRowAction, NavSectionHeader, NavSubItem, Sizable as _, nav::part,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::LayoutDirection;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, ElementId, InputEvent as _, InteractiveElement as _,
    IntoElement as _, Modifiers, MouseButton, MouseDownEvent, ParentElement as _, Pixels, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    TestSupportExt as _, Window, div, px,
};

/// What the owner of a nav does with what it asks for.
#[derive(Clone, Copy)]
enum Owner {
    /// Selects the value and opens or closes the category.
    Applies,
    /// Records the request and changes nothing.
    Ignores,
}

/// What a nav's owner holds, and what the nav asked of it.
#[derive(Default)]
struct Model {
    selected: Option<SharedString>,
    open: Vec<SharedString>,
    /// Every value `on_select` reported, in order.
    chosen: Vec<SharedString>,
    /// The category each `on_open_categories_change` request would change,
    /// and whether it would be open, in order.
    toggled: Vec<(SharedString, bool)>,
    /// Every set `on_open_categories_change` asked for, in order.
    requested: Vec<Vec<SharedString>>,
}

struct Mounted {
    window: AnyWindowHandle,
    model: Rc<RefCell<Model>>,
}

impl Mounted {
    fn chosen(&self) -> Vec<String> {
        let model = self.model.borrow();
        model.chosen.iter().map(ToString::to_string).collect()
    }

    fn toggled(&self) -> Vec<(String, bool)> {
        let model = self.model.borrow();
        model
            .toggled
            .iter()
            .map(|(value, open)| (value.to_string(), *open))
            .collect()
    }
}

/// The rows a test may change before they are mounted.
struct Rows {
    home: NavItem,
    files: NavCategory,
    reports: NavSubItem,
}

/// Mounts a nav, `"nav"`, 260px wide as Fluent's `NavDrawer` is: a section header, the item `"home"`, a
/// divider, and the category `"files"` holding `"reports"` and `"archive"`.
fn mount_nav(
    cx: &mut TestAppContext,
    owner: Owner,
    model: Model,
    configure: impl Fn(Nav) -> Nav + 'static,
    configure_rows: impl Fn(Rows) -> Rows + 'static,
) -> Mounted {
    let model = Rc::new(RefCell::new(model));
    let window = mount(cx, SMALL_WINDOW, {
        let model = model.clone();
        move |_, _| {
            let rows = configure_rows(Rows {
                home: NavItem::new("home", "Home").icon(IconName::Star),
                files: NavCategory::new("files", "Files").icon(IconName::Person),
                reports: NavSubItem::new("reports", "Reports"),
            });
            let (selected, open) = {
                let model = model.borrow();
                (model.selected.clone(), model.open.clone())
            };
            let nav = Nav::new("nav")
                .w(px(260.))
                .accessibility_label("Workspace")
                .open_categories(open)
                .entry(NavSectionHeader::new("Workspace"))
                .entry(rows.home)
                .entry(NavDivider::new())
                .entry(
                    rows.files
                        .item(rows.reports)
                        .item(NavSubItem::new("archive", "Archive")),
                );
            let nav = match selected {
                Some(selected) => nav.selected_value(selected),
                None => nav,
            };
            vec![
                configure(nav)
                    .on_select({
                        let model = model.clone();
                        move |value, window, _| {
                            let mut model = model.borrow_mut();
                            model.chosen.push(value.clone());
                            if matches!(owner, Owner::Applies) {
                                model.selected = Some(value.clone());
                                window.refresh();
                            }
                        }
                    })
                    .on_open_categories_change({
                        let model = model.clone();
                        move |next, window, _| {
                            let mut model = model.borrow_mut();
                            // The one category the set asked for holds and
                            // the set the nav was given does not, or the
                            // other way round.
                            let opened = next.iter().find(|value| !model.open.contains(value));
                            let closed = model.open.iter().find(|value| !next.contains(value));
                            let change = match (opened, closed) {
                                (Some(value), _) => (value.clone(), true),
                                (None, Some(value)) => (value.clone(), false),
                                (None, None) => panic!("the request changes nothing"),
                            };
                            model.toggled.push(change);
                            model.requested.push(next.to_vec());
                            if matches!(owner, Owner::Applies) {
                                model.open = next.to_vec();
                                window.refresh();
                            }
                        }
                    })
                    .into_any_element(),
            ]
        }
    });
    Mounted { window, model }
}

/// A nav with `"files"` open and nothing selected.
fn open_nav(cx: &mut TestAppContext, owner: Owner) -> Mounted {
    mount_nav(
        cx,
        owner,
        Model {
            open: vec!["files".into()],
            ..Model::default()
        },
        |nav| nav,
        |rows| rows,
    )
}

/// A nav with `"files"` closed and nothing selected.
fn closed_nav(cx: &mut TestAppContext, owner: Owner) -> Mounted {
    mount_nav(cx, owner, Model::default(), |nav| nav, |rows| rows)
}

/// A nav with `selected` selected, and `"files"` open or not.
fn selected_nav(cx: &mut TestAppContext, selected: &'static str, open: bool) -> Mounted {
    mount_nav(
        cx,
        Owner::Applies,
        Model {
            selected: Some(selected.into()),
            open: open.then(|| "files".into()).into_iter().collect(),
            ..Model::default()
        },
        |nav| nav,
        |rows| rows,
    )
}

fn focused(window: &Window, id: &'static str) -> bool {
    window.find(id).focused() == Some(true)
}

/// Whether the row `id` holds the selection bar.
fn has_indicator(window: &mut Window, id: &'static str) -> bool {
    window.within(id).try_find(part::INDICATOR).is_some()
}

// Roles, names and states.

#[gpui_kit::test]
fn the_nav_is_a_named_navigation_landmark(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, _| {
        let nav = window.find("nav");
        assert_eq!(nav.role(), Some(Role::Navigation));
        assert_eq!(nav.label(), Some("Workspace"));
    });
}

// Fluent's `NavSectionHeader` is an `h2`: a heading a screen reader can go
// to, at AccessKit's level 1. A row's label is its button's name and is not
// read again as text.
#[gpui_kit::test]
fn a_section_header_is_a_heading_and_no_label_is_read_twice(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    let nodes = common::announced(cx, mounted.window);
    let headings: Vec<(Option<&str>, Option<u64>)> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "Heading")
        .map(|(_, aria)| (aria["label"].as_str(), aria["level"].as_u64()))
        .collect();
    assert_eq!(headings, [(Some("Workspace"), Some(1))]);
    assert!(nodes.iter().all(|(_, aria)| aria["role"] != "Label"));
}

#[gpui_kit::test]
fn every_row_is_a_button_named_by_its_label(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, _| {
        for (id, label) in [
            ("home", "Home"),
            (part::CATEGORY_ITEM, "Files"),
            ("reports", "Reports"),
            ("archive", "Archive"),
        ] {
            let row = window.find(id);
            assert_eq!(row.role(), Some(Role::Button), "{id}");
            assert_eq!(row.label(), Some(label), "{id}");
        }
    });
}

#[gpui_kit::test]
fn a_row_given_a_name_is_named_by_it(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model::default(),
        |nav| nav,
        |rows| Rows {
            home: rows.home.accessibility_label("Start page"),
            ..rows
        },
    );

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("home").label(), Some("Start page"));
    });
}

#[gpui_kit::test]
fn a_count_is_shown_and_is_part_of_the_name(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model {
            open: vec!["files".into()],
            ..Model::default()
        },
        |nav| nav,
        |rows| Rows {
            home: rows.home.count(12),
            reports: rows.reports.count(3),
            ..rows
        },
    );

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("home").label(), Some("Home, 12"));
        assert_eq!(window.find("reports").label(), Some("Reports, 3"));
        assert_eq!(window.find("archive").label(), Some("Archive"));

        // The count is the last thing in its row.
        let row = bounds_of(window, "home");
        let count = window.within("home").find(part::COUNT).bounds();
        let label = window.within("home").find(part::LABEL).bounds();
        assert!(count.left() >= label.right());
        assert!(count.right() <= row.right());
        assert!(window.within("archive").try_find(part::COUNT).is_none());
    });
}

#[gpui_kit::test]
fn only_the_selected_destination_is_exposed_as_selected(cx: &mut TestAppContext) {
    let mounted = selected_nav(cx, "reports", true);

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("home").selected(), Some(false));
        assert_eq!(window.find("reports").selected(), Some(true));
        assert_eq!(window.find("archive").selected(), Some(false));
        // A category is not a destination: it says whether it is open, and
        // nothing about selection.
        assert_eq!(window.find(part::CATEGORY_ITEM).selected(), None);
    });
}

#[gpui_kit::test]
fn a_category_says_whether_it_is_open(cx: &mut TestAppContext) {
    let open = open_nav(cx, Owner::Applies);
    on(cx, open.window, |window, _| {
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(true));
        assert_eq!(window.find("home").expanded(), None);
    });

    let closed = closed_nav(cx, Owner::Applies);
    on(cx, closed.window, |window, _| {
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(false));
    });
}

#[gpui_kit::test]
fn a_disabled_row_is_exposed_as_disabled(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model::default(),
        |nav| nav,
        |rows| Rows {
            home: rows.home.disabled(true),
            ..rows
        },
    );

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("home").disabled(), Some(true));
        assert_ne!(window.find(part::CATEGORY_ITEM).disabled(), Some(true));
    });
}

// What is shown.

#[gpui_kit::test]
fn a_closed_category_shows_no_sub_items(cx: &mut TestAppContext) {
    let mounted = closed_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, _| {
        assert!(window.try_find("reports").is_none());
        assert!(window.try_find("archive").is_none());
        assert!(window.try_find(part::SUB_ITEMS).is_none());
    });
}

#[gpui_kit::test]
fn an_open_category_lays_its_sub_items_out_under_its_row(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, _| {
        let category = bounds_of(window, part::CATEGORY_ITEM);
        let reports = bounds_of(window, "reports");
        let archive = bounds_of(window, "archive");
        // The rows' gap is between the category's row and its sub-items,
        // and not between one sub-item and the next.
        assert_eq!(reports.top(), category.bottom() + px(2.));
        assert_eq!(archive.top(), reports.bottom());
        assert_eq!(reports.size.width, category.size.width);

        // A sub-item's label starts where an item's does: after the icon.
        let item_label = window.within("home").find(part::LABEL).bounds();
        let sub_label = window.within("reports").find(part::LABEL).bounds();
        assert_eq!(sub_label.left(), item_label.left());
        assert!(window.within("reports").try_find(part::ICON).is_none());
    });
}

#[gpui_kit::test]
fn the_selected_row_alone_holds_the_bar(cx: &mut TestAppContext) {
    let mounted = selected_nav(cx, "home", true);

    on(cx, mounted.window, |window, _| {
        assert!(has_indicator(window, "home"));
        assert!(!has_indicator(window, part::CATEGORY_ITEM));
        assert!(!has_indicator(window, "reports"));

        let reference = measured("nav/medium/item-selected/rest");
        let (expected, expected_row) = (reference.part("itemIndicator"), reference.part("item"));
        let row = bounds_of(window, "home");
        let bar = window.within("home").find(part::INDICATOR).bounds();
        assert_eq!(bar.size, expected.size);
        // The bar hangs out of the row's start edge.
        assert_eq!(
            bar.origin - row.origin,
            expected.origin - expected_row.origin
        );
    });
}

#[gpui_kit::test]
fn a_closed_category_stands_for_the_sub_item_selected_inside_it(cx: &mut TestAppContext) {
    let closed = selected_nav(cx, "reports", false);
    on(cx, closed.window, |window, _| {
        assert!(has_indicator(window, part::CATEGORY_ITEM));
    });

    // Opened, the sub-item is marked and the category no longer is.
    let open = selected_nav(cx, "reports", true);
    on(cx, open.window, |window, _| {
        assert!(!has_indicator(window, part::CATEGORY_ITEM));
        assert!(has_indicator(window, "reports"));
        // Every row's bar is in one line, whatever the row's own padding.
        let category = bounds_of(window, part::CATEGORY_ITEM);
        let bar = window.within("reports").find(part::INDICATOR).bounds();
        assert_eq!(bar.left() - category.left(), px(-6.));
    });
}

/// Whether the middle of a box of `bounds` was painted: what a mask clips
/// away is not. A rounded box is painted in pieces, each with a mask.
fn painted_in_the_middle(window: &Window, bounds: Bounds<Pixels>) -> bool {
    let scale = window.scale_factor();
    let middle = bounds.center();
    let middle = gpui_kit::point(
        gpui_kit::ScaledPixels::from(f32::from(middle.x) * scale),
        gpui_kit::ScaledPixels::from(f32::from(middle.y) * scale),
    );
    window.painted_quads().into_iter().any(|quad| {
        quad.bounds.contains(&middle)
            && quad.content_mask.bounds.contains(&middle)
            && (quad.bounds.size.width.as_f32() / scale - f32::from(bounds.size.width)).abs() < 0.01
    })
}

/// The bar of a selected row keeps its accent under the pointer and pressed:
/// it is outside the row, on the nav's surface, where the highlight's ink
/// would not show in High Contrast.
#[gpui_kit::test]
fn a_selected_bar_shows_on_the_surface_under_the_pointer_and_pressed(cx: &mut TestAppContext) {
    for (selected, split) in [
        ("home", false),
        ("reports", false),
        ("settings", false),
        ("home", true),
        ("reports", true),
    ] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let mut home = NavItem::new("home", "Home");
            let mut reports = NavSubItem::new("reports", "Reports");
            if split {
                home = home.toggle(NavRowAction::new("pin-home", "Pin"));
                reports = reports.toggle(NavRowAction::new("pin-reports", "Pin"));
            }
            vec![
                Nav::new("nav")
                    .w(px(260.))
                    .selected_value(selected)
                    .open_categories(["files"])
                    .entry(home)
                    .entry(NavCategory::new("files", "Files").item(reports))
                    .footer_entry(NavItem::new("settings", "Settings"))
                    .into_any_element(),
            ]
        });
        cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
        for pressed in [false, true] {
            on(cx, window, |window, cx| {
                window.hover(selected, cx);
                if pressed {
                    let position = window.find(selected).bounds().center();
                    window.dispatch_event(
                        MouseDownEvent {
                            button: MouseButton::Left,
                            position,
                            modifiers: Modifiers::default(),
                            click_count: 1,
                            first_mouse: false,
                        }
                        .to_platform_input(),
                        cx,
                    );
                }
                window.render_frame(cx);
                let bar = window.within(selected).find(part::INDICATOR).bounds();
                let colors = &cx.fluent().colors;
                assert_ne!(
                    colors.compound_brand_foreground_1,
                    colors.neutral_background_4
                );
                let drawn: Vec<_> = painted_boxes(window)
                    .into_iter()
                    .filter(|painted| painted.bounds == bar)
                    .collect();
                assert!(
                    !drawn.is_empty()
                        && drawn.iter().all(|painted| {
                            painted.has_background(colors.compound_brand_foreground_1)
                        }),
                    "{selected} split {split} pressed {pressed}: {drawn:?}"
                );
            });
        }
    }
}

/// Both layout directions, each set for the nav the next mount draws.
const DIRECTIONS: [LayoutDirection; 2] = [LayoutDirection::Ltr, LayoutDirection::Rtl];

#[gpui_kit::test]
fn the_bar_of_a_selected_sub_item_is_painted(cx: &mut TestAppContext) {
    for direction in DIRECTIONS {
        for size in [FluentSize::Small, FluentSize::Medium] {
            cx.update(|cx| direction.set_global(cx));
            let mounted = mount_nav(
                cx,
                Owner::Applies,
                Model {
                    selected: Some("reports".into()),
                    open: vec!["files".into()],
                    ..Model::default()
                },
                move |nav| nav.with_size(size),
                |rows| rows,
            );
            on(cx, mounted.window, |window, _| {
                let nav = bounds_of(window, "nav");
                let row = bounds_of(window, "reports");
                let bar = window.within("reports").find(part::INDICATOR).bounds();
                assert!(bar.left() >= nav.left() && bar.right() <= nav.right());
                // It hangs 6px out of the row's start edge.
                let outside = match direction {
                    LayoutDirection::Ltr => row.left() - bar.left(),
                    LayoutDirection::Rtl => bar.right() - row.right(),
                };
                assert_eq!(outside, px(6.), "{direction:?} {size:?}");
                assert!(painted_in_the_middle(window, bar), "{direction:?} {size:?}");
            });
        }
    }
}

#[gpui_kit::test]
fn a_footer_row_is_in_line_with_the_rows_above(cx: &mut TestAppContext) {
    for direction in DIRECTIONS {
        cx.update(|cx| direction.set_global(cx));
        let window = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Nav::new("nav")
                    .w(px(260.))
                    .h(px(240.))
                    .selected_value("settings")
                    // More rows than the nav is tall.
                    .entries((0..12).map(|i| NavItem::new(format!("row-{i}"), "Row")))
                    .footer_entry(NavItem::new("settings", "Settings").icon(IconName::Settings))
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            let nav = bounds_of(window, "nav");
            let body = window.within("nav").find(part::BODY).bounds();
            let row = bounds_of(window, "row-0");
            let footer = bounds_of(window, "settings");
            assert_eq!(footer.left(), row.left(), "{direction:?}");
            assert_eq!(footer.right(), row.right(), "{direction:?}");
            assert_eq!(nav.bottom() - footer.bottom(), px(4.), "{direction:?}");
            assert_eq!(footer.top() - body.bottom(), px(2.), "{direction:?}");
            let bar = window.within("settings").find(part::INDICATOR).bounds();
            assert!(bar.left() >= nav.left() && bar.right() <= nav.right());
            assert!(painted_in_the_middle(window, bar), "{direction:?}");
        });
    }
}

#[gpui_kit::test]
fn a_bottom_padding_and_a_gap_stay_the_body_s(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .w(px(260.))
                .pb(px(24.))
                .gap(px(16.))
                .entry(NavItem::new("home", "Home"))
                .footer_entry(NavItem::new("help", "Help"))
                .footer_entry(NavItem::new("settings", "Settings"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let nav = bounds_of(window, "nav");
        let (help, settings) = (bounds_of(window, "help"), bounds_of(window, "settings"));
        assert_eq!(settings.top() - help.bottom(), px(2.));
        // As released, with 2px above the footer and 4px below: 25px above
        // the body's row, its 24px below, and two rows 2px apart.
        assert_eq!(nav.size.height, px(25. + 40. + 24. + 40. + 2. + 40. + 6.));
    });
}

#[gpui_kit::test]
fn a_footer_takes_6px_of_a_fixed_height(cx: &mut TestAppContext) {
    // 25px above the body's row, and a row each in the body and the footer,
    // filled 105px when the footer had no padding.
    for (height, clipped) in [(105., 6.), (111., 0.)] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Nav::new("nav")
                    .w(px(260.))
                    .h(px(height))
                    .entry(NavItem::new("home", "Home"))
                    .footer_entry(NavItem::new("settings", "Settings"))
                    .into_any_element(),
            ]
        });
        on(cx, window, move |window, _| {
            let body = window.within("nav").find(part::BODY).bounds();
            let row = bounds_of(window, "home");
            assert_eq!(row.bottom() - body.bottom(), px(clipped), "{height}");
            assert!(bounds_of(window, "settings").bottom() <= bounds_of(window, "nav").bottom());
        });
    }
}

#[gpui_kit::test]
fn the_footer_follows_the_padding_given_to_the_rows(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .w(px(260.))
                .px(px(20.))
                .entry(NavItem::new("home", "Home"))
                .footer_entry(NavItem::new("settings", "Settings"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let (row, footer) = (bounds_of(window, "home"), bounds_of(window, "settings"));
        assert_eq!(footer.left(), row.left());
        assert_eq!(footer.right(), row.right());
    });
}

#[gpui_kit::test]
fn a_row_is_as_tall_as_the_reference_at_each_density(cx: &mut TestAppContext) {
    for (size, segment) in [(FluentSize::Small, "small"), (FluentSize::Medium, "medium")] {
        let mounted = mount_nav(
            cx,
            Owner::Applies,
            Model {
                open: vec!["files".into()],
                ..Model::default()
            },
            move |nav| nav.with_size(size),
            |rows| rows,
        );
        let reference = measured(&format!("nav/{segment}/category-expanded/rest"));

        on(cx, mounted.window, |window, _| {
            assert_eq!(bounds_of(window, "nav").size, reference.size(), "{segment}");
            assert_eq!(
                bounds_of(window, "home").size,
                reference.part("item").size,
                "{segment}"
            );
            assert_eq!(
                bounds_of(window, "reports").size,
                reference.part("subitem").size,
                "{segment}"
            );
        });
    }
}

// The nav is its own panel: Fluent's `NavDrawer` and `NavDrawerBody`, which
// its stories put the rows in. The body's padding is where a selected row's
// bar is, so the bar is inside the nav's own box.
#[gpui_kit::test]
fn a_nav_is_its_own_panel_unless_styled_otherwise(cx: &mut TestAppContext) {
    let model = || Model {
        selected: Some("home".into()),
        ..Model::default()
    };
    let panel = mount_nav(cx, Owner::Applies, model(), |nav| nav, |rows| rows);
    on(cx, panel.window, |window, _| {
        let nav = bounds_of(window, "nav");
        let home = bounds_of(window, "home");
        let header = bounds_of(window, part::SECTION_HEADER);
        // 10px before the rows; 4px and the 1px edge after them.
        assert_eq!(home.left() - nav.left(), px(10.));
        assert_eq!(nav.right() - home.right(), px(5.));
        // 25px above the first row, whose own margin is 8px, and 2px
        // between one row and the next after the header's margin.
        assert_eq!(header.top() - nav.top(), px(25. + 8.));
        assert_eq!(home.top() - header.bottom(), px(8. + 2.));
        // The selected row's bar is in the padding.
        let bar = window.within("home").find(part::INDICATOR).bounds();
        assert_eq!(bar.left() - nav.left(), px(4.));
        assert!(bar.left() >= nav.left());
    });

    // `Styled` replaces each part of the panel.
    let bare = mount_nav(
        cx,
        Owner::Applies,
        model(),
        |nav| nav.p_0().gap_0().border_0(),
        |rows| rows,
    );
    on(cx, bare.window, |window, _| {
        let nav = bounds_of(window, "nav");
        let home = bounds_of(window, "home");
        let header = bounds_of(window, part::SECTION_HEADER);
        assert_eq!(home.left(), nav.left());
        assert_eq!(home.right(), nav.right());
        assert_eq!(header.top() - nav.top(), px(8.));
        assert_eq!(home.top() - header.bottom(), px(8.));
    });
}

// A collapsed nav.

#[gpui_kit::test]
fn a_collapsed_nav_is_a_rail_of_icons(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model {
            open: vec!["files".into()],
            ..Model::default()
        },
        // The rail takes the width of its rows.
        |nav| nav.collapsed(true).w_auto(),
        |rows| Rows {
            home: rows.home.count(4),
            ..rows
        },
    );

    on(cx, mounted.window, |window, cx| {
        // No label, count, section header or chevron, and no sub-items even
        // of a category that is open.
        assert!(window.within("home").try_find(part::LABEL).is_none());
        assert!(window.within("home").try_find(part::COUNT).is_none());
        assert!(window.try_find(part::SECTION_HEADER).is_none());
        assert!(window.try_find(part::EXPAND_ICON).is_none());
        assert!(window.try_find("reports").is_none());
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(false));

        // A row is its icon box with the start padding on both sides.
        let padding = cx.fluent().spacing.horizontal.m_nudge;
        let row = bounds_of(window, "home");
        let icon = window.within("home").find(part::ICON).bounds();
        assert_eq!(row.size.width, icon.size.width + padding * 2.);
        // The rail is still the nav's panel: its padding and its edge are
        // around the rows.
        let theme = cx.fluent();
        let panel =
            theme.spacing.horizontal.m_nudge + theme.spacing.horizontal.xs + theme.stroke.thin;
        assert_eq!(bounds_of(window, "nav").size.width, row.size.width + panel);

        // It is still named, by what it no longer shows.
        assert_eq!(window.find("home").label(), Some("Home, 4"));
        assert_eq!(window.find(part::CATEGORY_ITEM).label(), Some("Files"));
    });
}

#[gpui_kit::test]
fn a_collapsed_nav_marks_the_category_of_the_selected_sub_item(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model {
            selected: Some("archive".into()),
            open: vec!["files".into()],
            ..Model::default()
        },
        |nav| nav.collapsed(true),
        |rows| rows,
    );

    on(cx, mounted.window, |window, _| {
        assert!(has_indicator(window, part::CATEGORY_ITEM));
        assert!(!has_indicator(window, "home"));
    });
}

#[gpui_kit::test]
fn a_collapsed_nav_still_selects_and_asks_to_open(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Ignores,
        Model::default(),
        |nav| nav.collapsed(true),
        |rows| rows,
    );

    on(cx, mounted.window, |window, cx| {
        window.click("home", cx);
        window.click(part::CATEGORY_ITEM, cx);
    });

    assert_eq!(mounted.chosen(), ["home"]);
    assert_eq!(mounted.toggled(), [("files".to_string(), true)]);
}

// Keyboard.

#[gpui_kit::test]
fn tab_visits_every_row_in_order(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        for id in ["home", part::CATEGORY_ITEM, "reports", "archive"] {
            window.press("tab", cx);
            assert!(focused(window, id), "{id}");
        }
        window.press("shift-tab", cx);
        assert!(focused(window, "reports"));
    });
}

#[gpui_kit::test]
fn tab_announces_each_category_and_its_own_sub_items(cx: &mut TestAppContext) {
    let handle = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .open_categories(["files", "projects"])
                .entry(
                    NavCategory::new("files", "Files")
                        .item(NavSubItem::new("recent-files", "Recent files").with_id("recent")),
                )
                .entry(
                    NavCategory::new("projects", "Projects").item(
                        NavSubItem::new("recent-projects", "Recent projects").with_id("recent"),
                    ),
                )
                .into_any_element(),
        ]
    });
    gpui_kit::VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    on(cx, handle, |window, cx| {
        for label in ["Files", "Recent files", "Projects", "Recent projects"] {
            window.press("tab", cx);
            assert_eq!(common::said(window), (false, label.into()));
        }
        window.press("shift-tab", cx);
        assert_eq!(common::said(window), (false, "Projects".into()));
    });
}

#[gpui_kit::test]
fn a_split_action_and_rows_with_similar_ids_keep_separate_focus(cx: &mut TestAppContext) {
    let handle = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .entry(NavItem::new("files", "Files").action(NavRowAction::new("new", "New")))
                .entry(NavItem::new("files/action", "History"))
                .footer_entry(NavItem::new("settings", "Settings").with_id("files"))
                .into_any_element(),
        ]
    });
    gpui_kit::VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    on(cx, handle, |window, cx| {
        for label in ["Files", "New", "History", "Settings"] {
            window.press("tab", cx);
            assert_eq!(common::said(window), (false, label.into()));
        }
    });
}

#[gpui_kit::test]
fn tab_passes_over_a_closed_category_s_sub_items_and_a_disabled_row(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model::default(),
        |nav| nav,
        |rows| Rows {
            home: rows.home.disabled(true),
            ..rows
        },
    );

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(!focused(window, "home"));
        assert!(focused(window, part::CATEGORY_ITEM));
    });
}

fn scrolling_nav(scroll: &ScrollHandle) -> impl gpui_kit::IntoElement {
    let rows = (0..12).map(|i| NavItem::new(format!("row{i}"), format!("Row {i}")));
    div()
        .id("nav-scroll")
        .test_support()
        .w(px(260.))
        .h(px(120.))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .child(
            Nav::new("nav")
                .reveal_focused(scroll)
                .entries(rows)
                .entry(NavItem::new("last", "Last").action(NavRowAction::new("pin", "Pin")))
                .entry(NavItem::new("disabled", "Disabled").disabled(true)),
        )
}

#[track_caller]
fn assert_in_view(window: &Window, id: &'static str) {
    let viewport = bounds_of(window, "nav-scroll");
    let row = bounds_of(window, id);
    assert!(
        row.top() >= viewport.top() - px(0.5) && row.bottom() <= viewport.bottom() + px(0.5),
        "{id} {row:?} must be inside the region {viewport:?}"
    );
}

#[gpui_kit::test]
fn tab_moves_an_offscreen_row_into_view(cx: &mut TestAppContext) {
    let scroll = ScrollHandle::new();
    let window = mount(cx, SMALL_WINDOW, {
        let scroll = scroll.clone();
        move |_, _| vec![scrolling_nav(&scroll).into_any_element()]
    });
    on(cx, window, |window, cx| {
        for _ in 0..12 {
            window.press("tab", cx);
        }
        window.render_frame(cx);
        assert!(focused(window, "row11"));
        assert_in_view(window, "row11");

        // Leave the focused row offscreen until focus actually moves.
        window.scroll(
            "nav-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(600.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(scroll.offset().y, px(0.));
        assert!(focused(window, "row11"));
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert!(focused(window, "row10"));
        assert_in_view(window, "row10");
    });
}

#[gpui_kit::test]
fn pointer_focus_leaves_a_partly_visible_row_in_place(cx: &mut TestAppContext) {
    let scroll = ScrollHandle::new();
    let window = mount(cx, SMALL_WINDOW, {
        let scroll = scroll.clone();
        move |_, _| vec![scrolling_nav(&scroll).into_any_element()]
    });
    on(cx, window, |window, cx| {
        let viewport = bounds_of(window, "nav-scroll");
        let row = bounds_of(window, "row2");
        assert!(
            row.top() < viewport.bottom() && row.bottom() > viewport.bottom(),
            "{row:?} {viewport:?}"
        );
        window.click_at("row2", gpui_kit::point(px(15.), px(3.)), cx);
        window.render_frame(cx);
        assert!(focused(window, "row2"));
        assert_eq!(scroll.offset().y, px(0.));
        window.press("tab", cx);
        window.render_frame(cx);
        assert!(focused(window, "row3"));
        assert_in_view(window, "row3");
    });
}

#[gpui_kit::test]
fn tab_between_split_row_controls_reveals_the_row_after_scrolling(cx: &mut TestAppContext) {
    cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Rtl, cx));
    let scroll = ScrollHandle::new();
    let window = mount(cx, SMALL_WINDOW, {
        let scroll = scroll.clone();
        move |_, _| vec![gpui_kit::deferred(scrolling_nav(&scroll)).into_any_element()]
    });
    on(cx, window, |window, cx| {
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert!(focused(window, "pin"));
        assert_in_view(window, "last");
        scroll.set_offset(Default::default());
        window.render_frame(cx);
        assert_eq!(scroll.offset().y, px(0.));
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert_eq!(split_item(window, "last").focused(), Some(true));
        assert_in_view(window, "last");
    });
}

#[gpui_kit::test]
fn two_navs_with_the_same_items_keep_their_own_focus(cx: &mut TestAppContext) {
    let nav = |id: &'static str| {
        Nav::new(id)
            .accessibility_label(id)
            .entry(NavItem::new("home", "Home"))
            .entry(NavItem::new("about", "About"))
            .into_any_element()
    };
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![nav("left"), nav("right")]
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.within("left").find("home").focused(), Some(true));
        assert_eq!(window.within("right").find("home").focused(), Some(false));
        window.press("tab", cx);
        window.press("tab", cx);
        assert_eq!(window.within("right").find("home").focused(), Some(true));
        assert_eq!(window.within("left").find("home").focused(), Some(false));
    });
}

#[gpui_kit::test]
fn enter_and_space_select_the_focused_destination(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("enter", cx);
        assert_eq!(window.find("home").selected(), Some(true));

        window.press("tab", cx);
        window.press("tab", cx);
        window.press("space", cx);
        assert_eq!(window.find("reports").selected(), Some(true));
        assert_eq!(window.find("home").selected(), Some(false));
        // Selecting leaves focus where it was.
        assert!(focused(window, "reports"));
    });

    assert_eq!(mounted.chosen(), ["home", "reports"]);
    assert!(mounted.toggled().is_empty());
}

#[gpui_kit::test]
fn enter_and_space_open_and_close_the_focused_category(cx: &mut TestAppContext) {
    let mounted = closed_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(focused(window, part::CATEGORY_ITEM));

        window.press("enter", cx);
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(true));
        assert!(window.try_find("reports").is_some());
        // The category keeps focus, and its sub-items are the next stops.
        assert!(focused(window, part::CATEGORY_ITEM));
        window.press("tab", cx);
        assert!(focused(window, "reports"));

        window.press("shift-tab", cx);
        window.press("space", cx);
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(false));
        assert!(window.try_find("reports").is_none());
    });

    assert_eq!(
        mounted.toggled(),
        [("files".to_string(), true), ("files".to_string(), false)]
    );
    // Opening a category selects nothing.
    assert!(mounted.chosen().is_empty());
}

// Pointer.

#[gpui_kit::test]
fn a_click_selects_a_destination(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.click("archive", cx);
        assert_eq!(window.find("archive").selected(), Some(true));
        assert!(has_indicator(window, "archive"));
        window.click("home", cx);
        assert_eq!(window.find("home").selected(), Some(true));
        assert_eq!(window.find("archive").selected(), Some(false));
    });

    assert_eq!(mounted.chosen(), ["archive", "home"]);
    assert_eq!(
        mounted.model.borrow().selected.as_ref().map(AsRef::as_ref),
        Some("home")
    );
}

#[gpui_kit::test]
fn a_click_opens_and_closes_a_category(cx: &mut TestAppContext) {
    let mounted = closed_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.click(part::CATEGORY_ITEM, cx);
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(true));
        assert!(window.try_find("archive").is_some());
        window.click(part::CATEGORY_ITEM, cx);
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(false));
        assert!(window.try_find("archive").is_none());
    });

    assert_eq!(
        mounted.toggled(),
        [("files".to_string(), true), ("files".to_string(), false)]
    );
}

#[gpui_kit::test]
fn nothing_changes_until_the_owner_applies_it(cx: &mut TestAppContext) {
    let mounted = closed_nav(cx, Owner::Ignores);

    on(cx, mounted.window, |window, cx| {
        window.click("home", cx);
        assert_eq!(window.find("home").selected(), Some(false));
        assert!(!has_indicator(window, "home"));

        window.click(part::CATEGORY_ITEM, cx);
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(false));
        // Still closed, so it asks to be opened again.
        window.click(part::CATEGORY_ITEM, cx);
    });

    assert_eq!(mounted.chosen(), ["home"]);
    assert_eq!(
        mounted.toggled(),
        [("files".to_string(), true), ("files".to_string(), true)]
    );
}

#[gpui_kit::test]
fn a_disabled_row_ignores_a_click_and_the_keyboard(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model {
            open: vec!["files".into()],
            ..Model::default()
        },
        |nav| nav,
        |rows| Rows {
            home: rows.home.disabled(true),
            files: rows.files.disabled(true),
            reports: rows.reports.disabled(true),
        },
    );

    on(cx, mounted.window, |window, cx| {
        window.click("home", cx);
        window.click(part::CATEGORY_ITEM, cx);
        window.click("reports", cx);
        for id in ["home", part::CATEGORY_ITEM, "reports"] {
            assert!(!focused(window, id), "{id}");
        }
        // The one row left is the only tab stop.
        window.press("tab", cx);
        assert!(focused(window, "archive"));
    });

    assert!(mounted.chosen().is_empty());
    assert!(mounted.toggled().is_empty());
}

#[gpui_kit::test]
fn a_nav_with_no_handlers_does_nothing_when_clicked(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .entry(NavItem::new("home", "Home"))
                .entry(
                    NavCategory::new("files", "Files").item(NavSubItem::new("reports", "Reports")),
                )
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.click("home", cx);
        window.click(part::CATEGORY_ITEM, cx);
        assert_eq!(window.find("home").selected(), Some(false));
        assert_eq!(window.find(part::CATEGORY_ITEM).expanded(), Some(false));
    });
}

// The focus indicator.

/// Whether the last frame painted the focus ring of the row `id`: a box the
/// size of the row, inside it, bordered in `stroke_focus_2`.
fn has_focus_ring(window: &Window, cx: &App, id: &'static str) -> bool {
    let theme = cx.fluent();
    let row = bounds_of(window, id);
    painted_boxes_within(window, row).iter().any(|painted| {
        painted.bounds == row
            && painted.border_color == theme.colors.stroke_focus_2
            && painted.has_uniform_border(theme.stroke.thick)
            && painted.has_uniform_radius(theme.radius.medium)
    })
}

#[gpui_kit::test]
fn keyboard_focus_shows_the_focus_ring_inside_the_row(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        assert!(!has_focus_ring(window, cx, "home"));
        window.press("tab", cx);
        assert!(has_focus_ring(window, cx, "home"));
        window.press("tab", cx);
        assert!(!has_focus_ring(window, cx, "home"));
        assert!(has_focus_ring(window, cx, part::CATEGORY_ITEM));
    });
}

#[gpui_kit::test]
fn a_click_focuses_a_row_without_the_ring(cx: &mut TestAppContext) {
    let mounted = open_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.click("reports", cx);
        assert!(focused(window, "reports"));
        assert!(!has_focus_ring(window, cx, "reports"));
    });
}

// Builders.

#[gpui_kit::test]
fn the_builders_report_what_they_were_given(_cx: &mut TestAppContext) {
    let nav = Nav::new("nav")
        .selected_value("home")
        .open_categories(["files"])
        .collapsed(true);
    assert_eq!(nav.selection().map(AsRef::as_ref), Some("home"));
    assert!(nav.is_open("files"));
    assert!(!nav.is_open("home"));
    assert!(nav.is_collapsed());
    assert!(!Nav::new("nav").is_collapsed());
    assert_eq!(Nav::new("nav").selection(), None);

    let item = NavItem::new("home", "Home").disabled(true);
    assert_eq!(item.value().as_ref(), "home");
    assert!(item.is_disabled());
    assert!(!NavSubItem::new("reports", "Reports").is_disabled());
    assert_eq!(NavCategory::new("files", "Files").value().as_ref(), "files");
}

#[gpui_kit::test]
fn a_selected_row_shows_its_selected_icon(cx: &mut TestAppContext) {
    // The row lays out one icon either way; which glyph it is cannot be read
    // from a frame, so this holds only that the slot stays one box of the
    // size the reference measured.
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model {
            selected: Some("home".into()),
            ..Model::default()
        },
        |nav| nav,
        |rows| Rows {
            home: rows.home.selected_icon(IconName::Star),
            ..rows
        },
    );

    on(cx, mounted.window, |window, _| {
        let expected = measured("nav/medium/item-selected/rest")
            .part("itemIcon")
            .size;
        let icons = window.within("home").find_all(part::ICON);
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0].bounds().size, expected);
    });
}

// Values and ids.

#[gpui_kit::test]
fn a_row_is_found_under_its_own_id_and_reported_by_its_value(cx: &mut TestAppContext) {
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model {
            open: vec!["files".into()],
            ..Model::default()
        },
        |nav| nav,
        |rows| Rows {
            home: rows.home.with_id("nav-home"),
            files: rows.files.with_id("nav-files"),
            reports: rows.reports.with_id("nav-reports"),
        },
    );

    on(cx, mounted.window, |window, cx| {
        // Nothing is under the values any more, so something else in the
        // window may be.
        for value in ["home", "files", "reports"] {
            assert!(window.try_find(value).is_none(), "{value}");
        }
        // A row not given an id is still under its value.
        assert!(window.try_find("archive").is_some());

        window.click("nav-home", cx);
        assert_eq!(window.find("nav-home").selected(), Some(true));
        window.click("nav-reports", cx);
        assert_eq!(window.find("nav-reports").selected(), Some(true));
        assert!(has_indicator(window, "nav-reports"));
        assert_eq!(window.find("nav-home").selected(), Some(false));

        // The category's own row is inside the box its id names.
        assert!(
            window
                .within("nav-files")
                .try_find(part::CATEGORY_ITEM)
                .is_some()
        );
        window.click(part::CATEGORY_ITEM, cx);
        assert!(window.try_find("nav-reports").is_none());
    });

    // The owner hears the values, which is what it selects and opens by.
    assert_eq!(mounted.chosen(), ["home", "reports"]);
    assert_eq!(mounted.toggled(), [("files".to_owned(), false)]);
}

// Actions.

/// A nav whose last row is the action `"new"`, labelled "New page", and how
/// many times it was activated. `selected` is the nav's selected value.
fn nav_with_action(
    cx: &mut TestAppContext,
    selected: Option<&'static str>,
    configure: impl Fn(NavAction) -> NavAction + 'static,
) -> (Mounted, Rc<Cell<usize>>) {
    let presses = Rc::new(Cell::new(0));
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model {
            selected: selected.map(Into::into),
            ..Model::default()
        },
        {
            let presses = presses.clone();
            move |nav| {
                let presses = presses.clone();
                nav.entry(configure(
                    NavAction::new("new", "New page")
                        .icon(IconName::Add)
                        .on_click(move |_, _, _| presses.set(presses.get() + 1)),
                ))
            }
        },
        |rows| rows,
    );
    (mounted, presses)
}

#[gpui_kit::test]
fn an_action_is_a_button_drawn_as_an_item_is(cx: &mut TestAppContext) {
    let (mounted, _) = nav_with_action(cx, None, |action| action);

    on(cx, mounted.window, |window, _| {
        let action = window.find("new");
        assert_eq!(action.role(), Some(Role::Button));
        assert_eq!(action.label(), Some("New page"));

        let (item, action) = (bounds_of(window, "home"), bounds_of(window, "new"));
        assert_eq!(action.size, item.size);
        assert_eq!(action.left(), item.left());
        let of_action = window.within("new").find(part::ICON).bounds();
        let of_item = window.within("home").find(part::ICON).bounds();
        assert_eq!(of_action.left(), of_item.left());
        assert_eq!(of_action.size, of_item.size);
    });
}

#[gpui_kit::test]
fn an_action_is_never_the_selected_row(cx: &mut TestAppContext) {
    // Even when the selected value is the action's id.
    let (mounted, _) = nav_with_action(cx, Some("new"), |action| action);

    on(cx, mounted.window, |window, _| {
        // It says nothing of selection, where a destination says it is not
        // the selected one.
        assert_eq!(window.find("new").selected(), None);
        assert_eq!(window.find("home").selected(), Some(false));
        assert!(!has_indicator(window, "new"));
    });
}

#[gpui_kit::test]
fn a_click_and_the_keyboard_run_an_action_and_select_nothing(cx: &mut TestAppContext) {
    let (mounted, presses) = nav_with_action(cx, Some("home"), |action| action);

    on(cx, mounted.window, |window, cx| {
        window.click("new", cx);
        assert_eq!(presses.get(), 1);

        // It is a tab stop after the rows before it: the item and the
        // closed category.
        window.blur(cx);
        for _ in 0..3 {
            window.press("tab", cx);
        }
        assert!(focused(window, "new"));
        window.press("enter", cx);
        assert_eq!(presses.get(), 2);
        window.press("space", cx);
        assert_eq!(presses.get(), 3);

        // The selection is where it was.
        assert_eq!(window.find("home").selected(), Some(true));
        assert!(has_indicator(window, "home"));
    });

    assert!(mounted.chosen().is_empty());
}

#[gpui_kit::test]
fn a_disabled_action_does_nothing(cx: &mut TestAppContext) {
    let (mounted, presses) = nav_with_action(cx, None, |action| action.disabled(true));

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find("new").disabled(), Some(true));
        window.click("new", cx);
        for _ in 0..3 {
            window.press("tab", cx);
        }
        assert!(!focused(window, "new"));
    });

    assert_eq!(presses.get(), 0);
}

#[gpui_kit::test]
fn a_collapsed_nav_shows_an_action_as_its_icon(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let mounted = mount_nav(
        cx,
        Owner::Applies,
        Model::default(),
        {
            let presses = presses.clone();
            move |nav| {
                let presses = presses.clone();
                nav.collapsed(true).entry(
                    NavAction::new("new", "New page")
                        .icon(IconName::Add)
                        .on_click(move |_, _, _| presses.set(presses.get() + 1)),
                )
            }
        },
        |rows| rows,
    );

    on(cx, mounted.window, |window, cx| {
        assert!(window.within("new").try_find(part::LABEL).is_none());
        assert!(window.within("new").try_find(part::ICON).is_some());
        // Its name is still its label.
        assert_eq!(window.find("new").label(), Some("New page"));
        window.click("new", cx);
    });
    assert_eq!(presses.get(), 1);
}

#[gpui_kit::test]
fn the_row_builders_report_their_ids(_cx: &mut TestAppContext) {
    let item = NavItem::new("home", "Home");
    assert_eq!(item.id(), ElementId::from("home"));
    let item = item.with_id("nav-home");
    assert_eq!(item.id(), ElementId::from("nav-home"));
    assert_eq!(item.value().as_ref(), "home");
    assert_eq!(
        NavSubItem::new("reports", "Reports").with_id(7_usize).id(),
        ElementId::from(7_usize)
    );
    assert_eq!(
        NavCategory::new("files", "Files").with_id("nav-files").id(),
        ElementId::from("nav-files")
    );

    let action = NavAction::new("new", "New page").disabled(true);
    assert_eq!(action.id(), &ElementId::from("new"));
    assert!(action.is_disabled());
}

// -- The open set -------------------------------------------------------------

#[gpui_kit::test]
fn a_category_asks_for_the_open_set_it_would_leave(cx: &mut TestAppContext) {
    let mounted = closed_nav(cx, Owner::Applies);

    on(cx, mounted.window, |window, cx| {
        window.click(part::CATEGORY_ITEM, cx);
        window.click(part::CATEGORY_ITEM, cx);
    });

    // Opened, the set holds the category; closed again, it does not.
    let requested = mounted.model.borrow().requested.clone();
    assert_eq!(requested, [vec![SharedString::from("files")], vec![]]);
}

// -- Inside something clickable -----------------------------------------------

#[gpui_kit::test]
fn a_click_on_a_row_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let chosen: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let reached = Rc::new(std::cell::Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (chosen, reached) = (chosen.clone(), reached.clone());
        move |_, _| {
            let (chosen, reached) = (chosen.clone(), reached.clone());
            vec![
                div()
                    .id("pane")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        Nav::new("nav")
                            .entry(NavItem::new("home", "Home"))
                            .on_select(move |value, _, _| chosen.borrow_mut().push(value.clone())),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("home", cx));
    assert_eq!(*chosen.borrow(), ["home"]);
    assert_eq!(reached.get(), 0);
}

// -- The drawer's parts -------------------------------------------------------

/// What a drawer's owner heard: the values selected, the app item's and the
/// hamburger's clicks, the row buttons pressed, and clicks that reached the
/// pane around the nav.
#[derive(Default)]
struct Heard {
    chosen: RefCell<Vec<SharedString>>,
    app: Cell<usize>,
    hamburger: Cell<usize>,
    buttons: RefCell<Vec<&'static str>>,
    pane: Cell<usize>,
}

/// Mounts a drawer, `"nav"`, in a clickable pane `"pane"`, 260px wide and
/// 400px tall: a hamburger in its header; the app item `"app"`, clickable or
/// not; the split row `"home"` with the toggle `"pin-home"`, pinned or not;
/// the open category `"files"` holding the split row `"reports"` with the
/// menu button `"more-reports"`, whose menu holds `"rename"`, and the action
/// button `"open-reports"`; and the item `"settings"` in its footer.
fn mount_drawer(
    cx: &mut TestAppContext,
    clickable_app: bool,
    pinned: bool,
    configure: impl Fn(Nav) -> Nav + 'static,
) -> (AnyWindowHandle, Rc<Heard>) {
    let heard = Rc::new(Heard::default());
    let window = mount(cx, SMALL_WINDOW, {
        let heard = heard.clone();
        move |_, _| {
            let press = |name: &'static str| {
                let heard = heard.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut App| {
                    heard.buttons.borrow_mut().push(name)
                }
            };
            let app = NavAppItem::new("app", "Larkspur").icon(IconName::PersonCircle24Regular);
            let app = if clickable_app {
                let heard = heard.clone();
                app.on_click(move |_, _, _| heard.app.set(heard.app.get() + 1))
            } else {
                app
            };
            let hamburger = Hamburger::new("hamburger").expanded(true).on_click({
                let heard = heard.clone();
                move |_, _, _| heard.hamburger.set(heard.hamburger.get() + 1)
            });
            let nav = Nav::new("nav")
                .w(px(260.))
                .h(px(400.))
                .accessibility_label("Workspace")
                .open_categories(["files"])
                .header(hamburger)
                .entry(app)
                .entry(
                    NavItem::new("home", "Home").icon(IconName::Star).toggle(
                        NavRowAction::new("pin-home", if pinned { "Unpin" } else { "Pin" })
                            .selected(pinned)
                            .on_click(press("pin-home")),
                    ),
                )
                .entry(
                    NavCategory::new("files", "Files")
                        .icon(IconName::Person)
                        .item(
                            NavSubItem::new("reports", "Reports")
                                .action(
                                    NavRowAction::new("open-reports", "Open in a new window")
                                        .on_click(press("open-reports")),
                                )
                                .menu(
                                    NavRowAction::new("more-reports", "More options")
                                        .on_click(press("more-reports")),
                                    MenuList::new().entry(MenuItem::new("rename", "Rename")),
                                ),
                        ),
                )
                .footer_entry(NavItem::new("settings", "Settings").icon(IconName::Settings))
                .on_select({
                    let heard = heard.clone();
                    move |value, _, _| heard.chosen.borrow_mut().push(value.clone())
                });
            let heard = heard.clone();
            vec![
                div()
                    .id("pane")
                    .on_click(move |_, _, _| heard.pane.set(heard.pane.get() + 1))
                    .child(configure(nav))
                    .into_any_element(),
            ]
        }
    });
    (window, heard)
}

/// The item of the split row `row`: the button that selects it.
fn split_item(
    window: &mut Window,
    row: &'static str,
) -> gpui_kit::base::test_support::ElementSnapshot {
    window.within(row).find(part::ITEM)
}

#[gpui_kit::test]
fn a_hamburger_is_a_named_button_that_says_whether_the_pane_is_open(cx: &mut TestAppContext) {
    let (window, heard) = mount_drawer(cx, true, false, |nav| nav);

    on(cx, window, |window, cx| {
        let hamburger = window.find("hamburger");
        assert_eq!(hamburger.role(), Some(Role::Button));
        assert_eq!(hamburger.label(), Some("Navigation"));
        assert_eq!(hamburger.expanded(), Some(true));
        window.click("hamburger", cx);
    });
    assert_eq!(heard.hamburger.get(), 1);
    // The click is the hamburger's alone.
    assert_eq!(heard.pane.get(), 0);
    assert!(heard.chosen.borrow().is_empty());
}

#[gpui_kit::test]
fn a_hamburger_with_a_tooltip_is_named_by_it(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Hamburger::new("hamburger")
                .tooltip("Close navigation")
                .into_any_element(),
            Hamburger::new("plain")
                .accessibility_label("Open navigation")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("hamburger").label(), Some("Close navigation"));
        assert_eq!(window.find("plain").label(), Some("Open navigation"));
        assert_eq!(window.find("plain").expanded(), None);
    });
}

#[gpui_kit::test]
fn the_header_is_above_the_rows_and_the_footer_at_the_bottom(cx: &mut TestAppContext) {
    let (window, _) = mount_drawer(cx, true, false, |nav| nav);

    on(cx, window, |window, _| {
        let nav = bounds_of(window, "nav");
        let header = window.within("nav").find(part::HEADER).bounds();
        let body = window.within("nav").find(part::BODY).bounds();
        let footer = window.within("nav").find(part::FOOTER).bounds();
        assert_eq!(header.top(), nav.top());
        assert_eq!(body.top(), header.bottom());
        // The body takes the height the rows leave, so the footer is at the
        // bottom of the drawer.
        assert_eq!(footer.top(), body.bottom());
        assert_eq!(footer.bottom(), nav.bottom());
        assert!(bounds_of(window, "hamburger").top() >= header.top());
        assert!(bounds_of(window, "settings").top() >= footer.top());
    });
}

#[gpui_kit::test]
fn a_footer_item_is_a_destination_like_any_other(cx: &mut TestAppContext) {
    let (window, heard) = mount_drawer(cx, true, false, |nav| nav.selected_value("settings"));

    on(cx, window, |window, cx| {
        let settings = window.find("settings");
        assert_eq!(settings.role(), Some(Role::Button));
        assert_eq!(settings.selected(), Some(true));
        assert_eq!(split_item(window, "home").selected(), Some(false));
        window.click("settings", cx);
    });
    assert_eq!(*heard.chosen.borrow(), ["settings"]);
}

#[gpui_kit::test]
fn an_app_item_with_a_click_handler_is_a_button_and_selects_nothing(cx: &mut TestAppContext) {
    let (window, heard) = mount_drawer(cx, true, false, |nav| nav);

    on(cx, window, |window, cx| {
        let app = window.find("app");
        assert_eq!(app.role(), Some(Role::Button));
        assert_eq!(app.label(), Some("Larkspur"));
        assert_eq!(app.selected(), None);
        window.click("app", cx);
        assert!(focused(window, "app"));
        window.press("enter", cx);
    });
    assert_eq!(heard.app.get(), 2);
    assert!(heard.chosen.borrow().is_empty());
    assert_eq!(heard.pane.get(), 0);
}

#[gpui_kit::test]
fn a_static_app_item_is_not_a_tab_stop(cx: &mut TestAppContext) {
    let (window, _) = mount_drawer(cx, false, false, |nav| nav);

    on(cx, window, |window, cx| {
        assert_ne!(window.find("app").role(), Some(Role::Button));
        window.press("tab", cx);
        assert!(focused(window, "hamburger"));
        window.press("tab", cx);
        assert_eq!(split_item(window, "home").focused(), Some(true));
    });
    assert!(NavAppItem::new("app", "Larkspur").is_static());
    assert!(
        !NavAppItem::new("app", "Larkspur")
            .on_click(|_, _, _| {})
            .is_static()
    );
}

#[gpui_kit::test]
fn a_split_row_s_item_and_buttons_are_named_buttons(cx: &mut TestAppContext) {
    let (window, _) = mount_drawer(cx, true, true, |nav| nav);

    on(cx, window, |window, _| {
        let item = split_item(window, "home");
        assert_eq!(item.role(), Some(Role::Button));
        assert_eq!(item.label(), Some("Home"));
        // A toggle says whether it is on; the other buttons say nothing.
        let pin = window.find("pin-home");
        assert_eq!(pin.role(), Some(Role::Button));
        assert_eq!(pin.label(), Some("Unpin"));
        assert_eq!(pin.checked(), Some(true));
        assert_eq!(
            window.find("open-reports").label(),
            Some("Open in a new window")
        );
        assert_eq!(window.find("open-reports").checked(), None);
        assert_eq!(window.find("more-reports").label(), Some("More options"));
    });
}

#[gpui_kit::test]
fn tab_visits_a_split_row_s_item_then_its_buttons(cx: &mut TestAppContext) {
    let (window, _) = mount_drawer(cx, true, false, |nav| nav);

    on(cx, window, |window, cx| {
        for _ in 0..3 {
            window.press("tab", cx);
        }
        assert_eq!(split_item(window, "home").focused(), Some(true));
        window.press("tab", cx);
        assert!(focused(window, "pin-home"));
        window.press("tab", cx);
        assert!(focused(window, part::CATEGORY_ITEM));
        window.press("tab", cx);
        assert_eq!(split_item(window, "reports").focused(), Some(true));
        window.press("tab", cx);
        assert!(focused(window, "open-reports"));
        window.press("tab", cx);
        assert!(focused(window, "more-reports"));
        window.press("tab", cx);
        assert!(focused(window, "settings"));
        window.press("shift-tab", cx);
        assert!(focused(window, "more-reports"));
    });
}

#[gpui_kit::test]
fn a_row_s_button_runs_its_own_handler_and_selects_nothing(cx: &mut TestAppContext) {
    let (window, heard) = mount_drawer(cx, true, false, |nav| nav);

    on(cx, window, |window, cx| {
        window.click("pin-home", cx);
        window.click("open-reports", cx);
        window.press("space", cx);
    });
    assert_eq!(
        *heard.buttons.borrow(),
        ["pin-home", "open-reports", "open-reports"]
    );
    assert!(heard.chosen.borrow().is_empty());
    assert_eq!(heard.pane.get(), 0);

    // The row's item still selects it.
    on(cx, window, |window, cx| {
        let item = split_item(window, "home");
        window.click_at(
            "home",
            gpui_kit::point(px(20.), item.bounds().size.height / 2.),
            cx,
        );
    });
    assert_eq!(*heard.chosen.borrow(), ["home"]);
}

#[gpui_kit::test]
fn a_menu_button_opens_its_menu(cx: &mut TestAppContext) {
    let (window, heard) = mount_drawer(cx, true, false, |nav| nav);

    on(cx, window, |window, cx| {
        assert!(window.try_find("rename").is_none());
        window.click("more-reports", cx);
        window.render_frame(cx);
        assert!(window.try_find("rename").is_some());
        assert_eq!(window.find("more-reports").expanded(), Some(true));
    });
    // The menu answers the click, and the button's own handler is not
    // called.
    assert!(heard.buttons.borrow().is_empty());
    assert!(heard.chosen.borrow().is_empty());
}

#[gpui_kit::test]
fn a_collapsed_drawer_shows_no_row_buttons(cx: &mut TestAppContext) {
    let (window, _) = mount_drawer(cx, true, true, |nav| nav.collapsed(true));

    on(cx, window, |window, _| {
        for id in ["pin-home", "open-reports", "more-reports"] {
            assert!(window.try_find(id).is_none(), "{id}");
        }
    });
}

#[gpui_kit::test]
fn the_row_action_builders_report_what_they_were_given(_cx: &mut TestAppContext) {
    let action = NavRowAction::new("pin", "Pin").selected(true);
    assert_eq!(action.id(), &ElementId::from("pin"));
    assert!(action.is_selected());
    assert!(!NavRowAction::new("pin", "Pin").is_selected());
    assert_eq!(
        NavAppItem::new("app", "Larkspur").id(),
        &ElementId::from("app")
    );
}

#[gpui_kit::test]
fn rtl_mirrors_nav_rows_indicator_subitem_indent_header_and_split_buttons(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .w(px(260.))
                .selected_value("home")
                .open_categories(["files"])
                .header(Hamburger::new("hamburger"))
                .entry(NavAppItem::new("app", "Workspace").icon(IconName::PersonCircle32Regular))
                .entry(
                    NavItem::new("home", "Home")
                        .icon(IconName::Home)
                        .count(3)
                        .toggle(NavRowAction::new("pin-home", "Pin").selected(true)),
                )
                .entry(
                    NavCategory::new("files", "Files")
                        .icon(IconName::Folder)
                        .item(NavSubItem::new("reports", "Reports")),
                )
                .into_any_element(),
        ]
    });

    // Verify LTR baseline first.
    on(cx, window, |window, _| {
        let home = bounds_of(window, "home");
        let indicator = window.within("home").find(part::INDICATOR).bounds();
        let icon = window.within("home").find(part::ICON).bounds();
        let label = window.within("home").find(part::LABEL).bounds();
        let count = window.within("home").find(part::COUNT).bounds();
        let toggle = bounds_of(window, "pin-home");
        assert!(indicator.left() < home.center().x);
        assert!(icon.left() < label.left());
        assert!(label.left() < count.left());
        assert!(count.left() < toggle.left());
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // Header hamburger moves to the right edge of the header.
        let header = window.within("nav").find(part::HEADER).bounds();
        let hamburger = bounds_of(window, "hamburger");
        assert!(
            hamburger.center().x > header.center().x,
            "header hamburger should align to the right in RTL: header={header:?}, hamburger={hamburger:?}"
        );

        // AppItem glyph sits to the right of its label.
        let app_glyph = window.within("app").find(part::GLYPH).bounds();
        let app_label = window.within("app").find(part::LABEL).bounds();
        assert!(
            app_glyph.left() > app_label.left(),
            "app item glyph should sit to the right of its label in RTL: glyph={app_glyph:?}, label={app_label:?}"
        );

        // Selected item: indicator on the right, then icon, label, count, split button on the left.
        let home = bounds_of(window, "home");
        let indicator = window.within("home").find(part::INDICATOR).bounds();
        let icon = window.within("home").find(part::ICON).bounds();
        let label = window.within("home").find(part::LABEL).bounds();
        let count = window.within("home").find(part::COUNT).bounds();
        let toggle = bounds_of(window, "pin-home");
        assert!(
            indicator.left() > home.center().x,
            "selection indicator should sit on the right in RTL: home={home:?}, indicator={indicator:?}"
        );
        assert!(
            icon.left() > label.left(),
            "icon should sit to the right of label in RTL: icon={icon:?}, label={label:?}"
        );
        assert!(
            label.left() > count.left(),
            "count badge should sit to the left of label in RTL: label={label:?}, count={count:?}"
        );
        assert!(
            count.left() > toggle.left(),
            "split row toggle button should sit to the left of the item in RTL: count={count:?}, toggle={toggle:?}"
        );

        // Category expand chevron sits on the left of its label; sub-item indents from the right.
        let cat_label = window
            .within("files")
            .within(part::CATEGORY_ITEM)
            .find(part::LABEL)
            .bounds();
        let cat_chevron = window
            .within("files")
            .within(part::CATEGORY_ITEM)
            .find(part::EXPAND_ICON)
            .bounds();
        assert!(
            cat_chevron.left() < cat_label.left(),
            "category chevron should sit to the left of label in RTL: chevron={cat_chevron:?}, label={cat_label:?}"
        );
        let sub_label = window.within("reports").find(part::LABEL).bounds();
        assert_eq!(
            sub_label.right(),
            cat_label.right(),
            "sub-item label should align its right edge with its category's label in RTL"
        );
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn highlighted_rows_keep_nav_labels_visible(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let handle = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .underline()
                .child(
                    Nav::new("nav")
                        .w(px(260.))
                        .entry(NavItem::new("home", "Home")),
                )
                .into_any_element(),
        ]
    });
    on(cx, handle, |window, cx| {
        window.hover("home", cx);
        window.render_frame(cx);
        assert_eq!(
            window.painted_underlines().first().map(|line| line.color),
            Some(cx.fluent().colors.neutral_foreground_2_hover)
        );
    });
}

#[gpui_kit::test]
fn selected_rail_item_keeps_its_icon_and_high_contrast_indicator(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let handle = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .collapsed(true)
                .selected_value("home")
                // Only the selected glyph can supply the icon slot.
                .entry(NavItem::new("home", "Home").selected_icon(IconName::HomeFilled))
                .into_any_element(),
        ]
    });
    on(cx, handle, |window, cx| {
        window.hover("home", cx);
        window.render_frame(cx);
        assert!(window.within("home").try_find(part::ICON).is_some());
        let bar = bounds_of(window, part::INDICATOR);
        let ink = cx.fluent().colors.compound_brand_foreground_1;
        assert!(
            common::painted_boxes(window)
                .iter()
                .any(|b| b.bounds == bar && b.has_background(ink))
        );
    });
}

#[gpui_kit::test]
fn split_nav_keeps_the_bar_visible_during_a_press_outside_the_row(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton, point, test::TestEventExt as _};
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let handle = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Nav::new("nav")
                .w(px(260.))
                .selected_value("home")
                .entry(NavItem::new("home", "Home").action(NavRowAction::new("pin", "Pin")))
                .into_any_element(),
        ]
    });
    on(cx, handle, |window, cx| {
        let row = bounds_of(window, "home");
        window.pointer_move(row.center(), None, cx);
        window.pointer_down(row.center(), MouseButton::Left, cx);
        let outside = point(row.right() + px(10.), row.bottom() + px(10.));
        window.pointer_move(outside, Some(MouseButton::Left), cx);
        window.render_frame(cx);
        let bar = bounds_of(window, part::INDICATOR);
        let c = &cx.fluent().colors;
        assert!(
            common::painted_boxes(window)
                .iter()
                .any(|b| b.bounds == row && b.has_background(c.subtle_background_pressed))
        );
        assert!(
            common::painted_boxes(window)
                .iter()
                .any(|b| b.bounds == bar && b.has_background(c.compound_brand_foreground_1)),
            "missing pressed indicator"
        );
        window.pointer_up(outside, MouseButton::Left, cx);
    });
}

#[gpui_kit::test]
fn selected_subitem_reveals_once_without_taking_focus(cx: &mut TestAppContext) {
    let scroll = ScrollHandle::new();
    let selected = Rc::new(Cell::new("archive"));
    let open = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let scroll = scroll.clone();
        let selected = selected.clone();
        let open = open.clone();
        move |_, _| {
            let rows = (0..12).map(|i| NavItem::new(format!("row{i}"), format!("Row {i}")));
            vec![
                div()
                    .id("nav-scroll")
                    .test_support()
                    .w(px(260.))
                    .h(px(120.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(
                        Nav::new("nav")
                            .reveal_selected(&scroll)
                            .selected_value(selected.get())
                            .entries(rows)
                            .open_categories(open.get().then_some("files"))
                            .entry(
                                NavCategory::new("files", "Files")
                                    .item(NavSubItem::new("archive", "Archive"))
                                    .item(NavSubItem::new("notes", "Notes").with_id("notes-row")),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_in_view(window, part::CATEGORY_ITEM);
        let focus = window.focused(cx);
        scroll.set_offset(Default::default());
        window.refresh();
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(scroll.offset().y, px(0.));

        // The same closed category now represents a different child.
        selected.set("notes");
        window.refresh();
        window.render_frame(cx);
        window.render_frame(cx);
        assert_in_view(window, part::CATEGORY_ITEM);
        assert_eq!(window.focused(cx), focus);

        open.set(true);
        window.refresh();
        window.render_frame(cx);
        window.render_frame(cx);
        assert_in_view(window, "notes-row");
        assert_eq!(window.focused(cx), focus);
        scroll.set_offset(Default::default());
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(scroll.offset().y, px(0.));
    });
}
