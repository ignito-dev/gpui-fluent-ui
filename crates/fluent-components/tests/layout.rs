//! Tests for [`fluent_components::layout`]: the rule as arithmetic, and the
//! frame, page and grid as a headless window lays them out.

mod common;

use common::{on, painted_boxes};
use fluent_components::layout::{
    Across, AppFrame, BASE_UNIT, Grid, GridLines, KeptInView, LayoutCheck, NAVIGATION_WIDTH,
    NavigationToggle, Page, READING_WIDTH, ScrollArea, Section, SizeClass, Space, Span,
    balanced_rows, is_navigation_folded, is_navigation_shown, part, region_width, reveal_tab_focus,
    rhythm, row, show_grid_overlay, stack,
};
use fluent_components::{
    Button, Card, Checkbox, Dialog, DialogHandle, Drawer, DrawerPlacement, DrawerSize, Popover,
    Text, TextRole, TitleBar, dialog, drawer,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::{Root, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Context, ElementId, InputEvent as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    ModifiersChangedEvent, ParentElement as _, Pixels, Render, Role, ScrollDelta, ScrollHandle,
    Size, StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, point, px,
    size,
};

type RenderFn = Box<dyn Fn(&mut Window, &mut Context<View>) -> AnyElement>;

/// The window's root view: whatever the test renders, and nothing around it.
struct View {
    render: RenderFn,
}

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child((self.render)(window, cx))
    }
}

fn mount(
    cx: &mut TestAppContext,
    viewport: Size<Pixels>,
    render: impl Fn(&mut Window, &mut Context<View>) -> AnyElement + 'static,
) -> AnyWindowHandle {
    cx.update(fluent_components::init);
    let handle: AnyWindowHandle = cx
        .open_window(viewport, |window, cx| {
            let view = cx.new(|_| View {
                render: Box::new(render),
            });
            Root::new(view, window, cx)
        })
        .into();
    on(cx, handle, |window, cx| window.render_frame(cx));
    handle
}

fn cell(index: usize) -> ElementId {
    ElementId::NamedInteger(part::GRID_CELL.into(), index as u64)
}

/// The bounds of each cell of the grid `id`, in the order its items were
/// given.
fn cells(window: &mut Window, id: &'static str, count: usize) -> Vec<Bounds<Pixels>> {
    let grid = window.within(id);
    (0..count)
        .map(|index| grid.find(cell(index)).bounds())
        .collect()
}

/// A card whose text is `lines` lines long, so that the cards of a row are
/// not equally tall on their own.
fn card(index: usize, lines: usize) -> Card {
    Card::new(("card", index)).children((0..lines).map(|line| Text::new(format!("Line {line}"))))
}

/// The span of a card that is two across in a small region, and four across
/// from large up.
fn quarter() -> Span {
    Span::new(2).at_least(SizeClass::Large, 3)
}

// ----- The rule -----------------------------------------------------------

#[test]
fn size_classes_start_at_fluents_breakpoints() {
    let cases = [
        (0., SizeClass::Small),
        (320., SizeClass::Small),
        (479., SizeClass::Small),
        (480., SizeClass::Medium),
        (639., SizeClass::Medium),
        (640., SizeClass::Large),
        (1023., SizeClass::Large),
        (1024., SizeClass::XLarge),
        (1365., SizeClass::XLarge),
        (1366., SizeClass::XxLarge),
        (1919., SizeClass::XxLarge),
        (1920., SizeClass::XxxLarge),
        (5120., SizeClass::XxxLarge),
    ];
    for (width, class) in cases {
        assert_eq!(SizeClass::of_width(px(width)), class, "{width}px");
    }
    for pair in SizeClass::ALL.windows(2) {
        assert!(pair[0] < pair[1]);
        assert!(pair[0].min_width() < pair[1].min_width());
    }
}

#[test]
fn every_value_of_the_rule_is_a_multiple_of_the_base_unit() {
    let unit = f32::from(BASE_UNIT);
    for class in SizeClass::ALL {
        for step in [class.margin(), class.gutter()] {
            assert!(step.is_on_grid(), "{class:?}: {step:?}");
            assert_eq!(f32::from(step.pixels()) % unit, 0., "{class:?}: {step:?}");
        }
        assert_eq!(class.columns() % 4, 0, "{class:?}");
    }
    for step in [
        rhythm::TITLE,
        rhythm::SECTION,
        rhythm::HEADING,
        rhythm::GROUP,
    ] {
        assert!(step.is_on_grid(), "{step:?}");
    }
}

#[test]
fn columns_gutters_and_margins_add_up_to_the_region() {
    for class in SizeClass::ALL {
        for extra in 0..40 {
            let width = class.min_width() + px(extra as f32);
            let lines = GridLines::new(class, width);
            let sum = lines.leading_margin() + lines.content_width() + lines.trailing_margin();
            assert_eq!(sum, width, "{class:?} at {width:?}");
            // Whole-pixel columns, the rule's margin at the start, and at the
            // end the rule's and less than a pixel per column more.
            let column = lines.column_width();
            assert_eq!(column, column.floor(), "{class:?} at {width:?}");
            assert_eq!(lines.leading_margin(), class.margin().pixels());
            let left_over = lines.trailing_margin() - class.margin().pixels();
            assert!(
                left_over >= px(0.) && left_over < px(f32::from(class.columns())),
                "{class:?} at {width:?}: {left_over:?}"
            );
            assert_eq!(
                lines.end(class.columns() - 1),
                width - lines.trailing_margin()
            );
        }
    }
}

#[test]
fn the_lines_of_a_grid_are_where_its_columns_start_and_end() {
    // Twelve columns do not divide Planner's default page: 1024 wide, 976
    // between its margins, 800 of it columns.
    let lines = GridLines::new(SizeClass::XLarge, px(1024.));
    assert_eq!(lines.column_width(), px(66.));
    assert_eq!(lines.content_width(), px(66. * 12. + 16. * 11.));
    assert_eq!(
        (lines.leading_margin(), lines.trailing_margin()),
        (px(24.), px(32.))
    );
    let starts: Vec<_> = (0..12).map(|index| f32::from(lines.start(index))).collect();
    assert_eq!(
        starts,
        [
            24., 106., 188., 270., 352., 434., 516., 598., 680., 762., 844., 926.
        ]
    );
    assert_eq!(lines.end(5) + lines.gutter(), lines.start(6));
    assert_eq!(lines.span_width(6), lines.end(5) - lines.start(0));
    assert_eq!(GridLines::of_width(px(1024.)), lines);
}

#[test]
fn a_span_holds_from_its_class_up_and_never_exceeds_the_grid() {
    let span = Span::new(4)
        .at_least(SizeClass::Medium, 4)
        .at_least(SizeClass::XLarge, 3);
    // Small has four columns: one across.
    assert_eq!(span.columns(SizeClass::Small), 4);
    // Medium has eight: two across.
    assert_eq!(span.columns(SizeClass::Medium), 4);
    // Large has twelve and nothing said for it: still what medium said.
    assert_eq!(span.columns(SizeClass::Large), 4);
    assert_eq!(span.columns(SizeClass::XLarge), 3);
    assert_eq!(span.columns(SizeClass::XxxLarge), 3);

    assert_eq!(Span::FULL.columns(SizeClass::Small), 4);
    assert_eq!(Span::FULL.columns(SizeClass::Medium), 8);
    assert_eq!(Span::FULL.columns(SizeClass::Large), 12);
    assert_eq!(Span::new(0).columns(SizeClass::Large), 1);
    assert_eq!(Span::from(6), Span::new(6));
}

#[gpui_kit::test]
fn every_step_is_the_themes_spacing_token(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    cx.update(|cx| {
        let spacing = cx.fluent().spacing;
        for scale in [spacing.horizontal, spacing.vertical] {
            let tokens = [
                (Space::None, scale.none),
                (Space::Xxs, scale.xxs),
                (Space::Xs, scale.xs),
                (Space::SNudge, scale.s_nudge),
                (Space::S, scale.s),
                (Space::MNudge, scale.m_nudge),
                (Space::M, scale.m),
                (Space::L, scale.l),
                (Space::Xl, scale.xl),
                (Space::Xxl, scale.xxl),
                (Space::Xxxl, scale.xxxl),
            ];
            assert_eq!(tokens.map(|(step, _)| step), Space::RAMP);
            for (step, token) in tokens {
                assert_eq!(step.pixels(), token, "{step:?}");
                assert_eq!(Space::of(token), Some(step));
            }
        }
        assert_eq!(Space::of(px(5.)), None);
    });
}

#[test]
fn a_tighter_step_is_on_the_grid_and_no_larger() {
    for step in Space::RAMP {
        let tighter = step.tighter();
        assert!(tighter.is_on_grid(), "{step:?}");
        assert!(tighter.pixels() <= step.pixels().max(BASE_UNIT), "{step:?}");
    }
    assert_eq!(Space::None.tighter(), Space::None);
}

// ----- Stack and row ------------------------------------------------------

#[gpui_kit::test]
fn a_stack_and_a_row_space_their_children_by_the_step(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(640.), px(480.)), |_, _| {
        let item = |id: &'static str| div().id(id).test_support().size(px(40.));
        stack(Space::L)
            .p(Space::Xxl)
            .child(item("a"))
            .child(item("b"))
            .child(row(Space::S).child(item("c")).child(item("d")))
            .into_any_element()
    });
    on(cx, window, |window, _| {
        let [a, b, c, d] = ["a", "b", "c", "d"].map(|id| window.find(id).bounds());
        assert_eq!(a.origin, point(px(24.), px(24.)));
        assert_eq!(b.top() - a.bottom(), px(16.));
        assert_eq!(c.top() - b.bottom(), px(16.));
        assert_eq!(d.left() - c.right(), px(8.));
        assert_eq!(c.top(), d.top());
    });
}

// ----- Frame, page and grid -----------------------------------------------

/// A framed window with a title bar, a navigation and a page of four count
/// cards and three project cards of unequal content.
fn mount_framed(cx: &mut TestAppContext, viewport: Size<Pixels>) -> AnyWindowHandle {
    mount(cx, viewport, |_, _| {
        AppFrame::new()
            .title_bar(TitleBar::new().title("Planner"))
            .navigation(div().id("nav").test_support().size_full())
            .page(
                Page::new("page")
                    .title("Overview")
                    .description("5 projects")
                    .child(Grid::new("counts").items(quarter(), (0..4).map(|n| card(n, 1 + n))))
                    .child(Section::new("Projects").with_id("projects").child(
                        Grid::new("cards").items(Span::new(4), (0..3).map(|n| card(10 + n, 3 - n))),
                    )),
            )
            .into_any_element()
    })
}

#[gpui_kit::test]
fn the_frame_puts_the_page_beside_the_navigation_on_the_grid(cx: &mut TestAppContext) {
    let viewport = size(px(1280.), px(800.));
    let window = mount_framed(cx, viewport);
    on(cx, window, |window, cx| {
        let navigation = window.find(part::NAVIGATION).bounds();
        let page = window.find(part::PAGE).bounds();
        let content = window.find(part::CONTENT).bounds();

        assert_eq!(navigation.size.width, NAVIGATION_WIDTH);
        assert_eq!(navigation.left(), px(0.));
        assert_eq!(page.left(), navigation.right());
        assert_eq!(page.right(), viewport.width);
        assert_eq!(page.bottom(), viewport.height);
        // The page starts exactly under the title bar and beside the
        // navigation: the hairline between them takes no room.
        assert_eq!(page.top(), navigation.top());
        assert_eq!(content, page);

        // The region the frame says is the one it laid out.
        assert_eq!(region_width(window, cx), content.size.width);
        assert_eq!(SizeClass::of_region(window, cx), SizeClass::Large);

        let mut check = LayoutCheck::new(content);
        check
            .on_grid("navigation", navigation)
            .on_grid("page", content);
        check.assert();
    });
}

#[gpui_kit::test]
fn a_page_keeps_its_margins_and_its_rhythm(cx: &mut TestAppContext) {
    let window = mount_framed(cx, size(px(1280.), px(800.)));
    on(cx, window, |window, _| {
        let content = window.find(part::CONTENT).bounds();
        let header = window.find(part::PAGE_HEADER).bounds();
        let title = window.find(part::PAGE_TITLE).bounds();
        let description = window.find(part::PAGE_DESCRIPTION).bounds();
        let counts = window.find("counts").bounds();
        let section = window.find("projects").bounds();
        let heading = window.find(part::SECTION_HEADING).bounds();
        let cards = window.find("cards").bounds();

        let mut check = LayoutCheck::new(content);
        assert_eq!(check.class(), SizeClass::Large);
        check
            .margins("header", header)
            .top_margin("header", header)
            .padding("title", content, title, SizeClass::Large.margin())
            .below("description", title, description, rhythm::TITLE)
            .margins("counts", counts)
            .margins("projects", section)
            .stack("sections", &[header, counts, section], rhythm::SECTION)
            .below("cards", heading, cards, rhythm::HEADING)
            .on_grid("header", header)
            .on_grid("title", title)
            .on_grid("heading", heading)
            .on_grid("counts", counts)
            .on_grid("cards", cards);
        check.assert();
    });
}

#[gpui_kit::test]
fn the_cards_of_a_row_are_equally_wide_and_tall_one_gutter_apart(cx: &mut TestAppContext) {
    let window = mount_framed(cx, size(px(1280.), px(800.)));
    on(cx, window, |window, _| {
        let content = window.find(part::CONTENT).bounds();
        let counts = cells(window, "counts", 4);
        let projects = cells(window, "cards", 3);
        let mut check = LayoutCheck::new(content);
        check.row("counts", &counts).row("projects", &projects);
        for (index, cell) in counts.iter().chain(&projects).enumerate() {
            check.rows_on_grid(&format!("cell {index}"), *cell);
        }
        check.assert();

        // The four cards hold one to four lines: each is as tall as the
        // tallest all the same, and a card fills its cell.
        for (index, cell) in counts.iter().enumerate() {
            let card = window.find(("card", index)).bounds();
            assert_eq!(card, *cell, "card {index}");
        }
        for (index, cell) in projects.iter().enumerate() {
            let card = window.find(("card", 10 + index)).bounds();
            assert_eq!(card, *cell, "card {}", 10 + index);
        }
        // The first and last columns are the page's margins.
        check
            .margins("counts", counts[0].union(&counts[3]))
            .margins("projects", projects[0].union(&projects[2]));
        check.assert();
    });
}

#[gpui_kit::test]
fn a_grid_reflows_with_the_size_class_of_its_region(cx: &mut TestAppContext) {
    // What the page is left of each window, and how many of the four cards
    // are on its first row: a small region has four columns and a card takes
    // two of them, a large one twelve and a card three.
    for (width, class, across) in [
        (620., SizeClass::Small, 2),
        (1280., SizeClass::Large, 4),
        (1700., SizeClass::XxLarge, 4),
    ] {
        let window = mount_framed(cx, size(px(width), px(900.)));
        on(cx, window, |window, cx| {
            assert_eq!(SizeClass::of_region(window, cx), class, "{width}px");
            let content = window.find(part::CONTENT).bounds();
            let counts = cells(window, "counts", 4);
            let first_row: Vec<_> = counts
                .iter()
                .copied()
                .filter(|cell| cell.top() == counts[0].top())
                .collect();
            assert_eq!(first_row.len(), across, "{width}px");

            let mut check = LayoutCheck::new(content);
            check
                .row("first row", &first_row)
                .margins("first row", first_row[0].union(&first_row[across - 1]));
            if across == 2 {
                check.row("second row", &counts[2..]).below(
                    "second row",
                    counts[0],
                    counts[2],
                    class.gutter(),
                );
            }
            check.assert();
        });
    }
}

/// The cards a row of a balanced grid holds at most: one, two, three, and
/// four from x-large up.
fn cards_across() -> Across {
    Across::new(1)
        .at_least(SizeClass::Medium, 2)
        .at_least(SizeClass::Large, 3)
        .at_least(SizeClass::XLarge, 4)
}

/// A framed page with two balanced grids: four cards and nine.
fn mount_balanced(cx: &mut TestAppContext, viewport: Size<Pixels>) -> AnyWindowHandle {
    mount(cx, viewport, |_, _| {
        AppFrame::new()
            .title_bar(TitleBar::new().title("Planner"))
            .navigation(div().id("nav").test_support().size_full())
            .page(
                Page::new("page")
                    .title("Overview")
                    .child(
                        Grid::new("four")
                            .balanced(cards_across(), (0..4).map(|n| card(n, 1 + n % 3))),
                    )
                    .child(
                        Grid::new("nine")
                            .balanced(cards_across(), (0..9).map(|n| card(10 + n, 1 + n % 2))),
                    ),
            )
            .into_any_element()
    })
}

/// The cells of a grid in rows, top to bottom.
fn rows_of(cells: &[Bounds<Pixels>]) -> Vec<Vec<Bounds<Pixels>>> {
    let mut rows: Vec<Vec<Bounds<Pixels>>> = Vec::new();
    for cell in cells {
        match rows.last_mut() {
            Some(row) if row[0].top() == cell.top() => row.push(*cell),
            _ => rows.push(vec![*cell]),
        }
    }
    rows
}

// A balanced grid never leaves a card alone beside an empty space: four
// cards that do not fit four to a row go two and two, each wider, and every
// row runs from the first column to the last, its cards equally wide and
// tall and one gutter apart, its rows on the 4px grid.
#[gpui_kit::test]
fn a_balanced_grid_fills_every_row_and_leaves_no_card_alone(cx: &mut TestAppContext) {
    // The window, the class of what the page is left, and how many cards
    // each row of the four and of the nine holds.
    let cases: [(f32, SizeClass, &[usize], &[usize]); 4] = [
        (1440., SizeClass::XLarge, &[4], &[3, 3, 3]),
        // Beside the navigation, a large page: three fit, and four go two
        // and two, where they used to go three and one.
        (1200., SizeClass::Large, &[2, 2], &[3, 3, 3]),
        (900., SizeClass::Large, &[2, 2], &[3, 3, 3]),
        (1960. + 260., SizeClass::XxxLarge, &[4], &[3, 3, 3]),
    ];
    for (width, class, four, nine) in cases {
        let window = mount_balanced(cx, size(px(width), px(1400.)));
        on(cx, window, |window, cx| {
            assert_eq!(SizeClass::of_region(window, cx), class, "{width}px");
            let content = window.find(part::CONTENT).bounds();
            for (id, count, expected) in [("four", 4, four), ("nine", 9, nine)] {
                let rows = rows_of(&cells(window, id, count));
                let counts: Vec<usize> = rows.iter().map(Vec::len).collect();
                assert_eq!(counts, expected, "{id} at {width}px");
                let mut check = LayoutCheck::new(content);
                for (index, row) in rows.iter().enumerate() {
                    let name = format!("{id} row {index}");
                    let whole = row[0].union(row.last().expect("a row has a card"));
                    check.row(&name, row).margins(&name, whole);
                    // The columns are fluid, so only the rows are on the
                    // 4px grid wherever the window is.
                    for cell in row {
                        check.rows_on_grid(&name, *cell);
                    }
                }
                check.assert();
            }
        });
    }
}

#[test]
fn balanced_rows_are_as_few_and_as_even_as_the_count_allows() {
    for count in 1..=40usize {
        for most in 1..=6u16 {
            let rows = balanced_rows(count, most);
            assert_eq!(
                rows.iter().map(|row| usize::from(*row)).sum::<usize>(),
                count
            );
            assert_eq!(rows.len(), count.div_ceil(usize::from(most)));
            let (least, fullest) = (rows.iter().min(), rows.iter().max());
            assert!(
                fullest.unwrap() - least.unwrap() <= 1,
                "{count} by {most}: {rows:?}"
            );
            assert!(*fullest.unwrap() <= most);
            assert!(rows.windows(2).all(|pair| pair[0] >= pair[1]));
        }
    }
}

#[gpui_kit::test]
fn a_side_panel_narrows_the_region_and_moves_nothing_down(cx: &mut TestAppContext) {
    let mount_with = |cx: &mut TestAppContext, panel: bool| {
        mount(cx, size(px(1280.), px(800.)), move |_, _| {
            let width = px(400.);
            let frame = AppFrame::new()
                .title_bar(TitleBar::new())
                .navigation(div())
                .page(
                    Page::new("page")
                        .title("Tasks")
                        .child(Grid::new("grid").items(quarter(), (0..4).map(|n| card(n, 1)))),
                );
            if panel {
                frame
                    .side_panel(div().id("panel").test_support().flex_none().w(width))
                    .side_panel_width(width)
                    .into_any_element()
            } else {
                frame.into_any_element()
            }
        })
    };
    let shut = mount_with(cx, false);
    let (title, first) = on(cx, shut, |window, _| {
        (
            window.find(part::PAGE_TITLE).bounds(),
            cells(window, "grid", 4)[0],
        )
    });
    let open = mount_with(cx, true);
    on(cx, open, |window, cx| {
        let content = window.find(part::CONTENT).bounds();
        let panel = window.find("panel").bounds();
        assert_eq!(region_width(window, cx), content.size.width);
        assert_eq!(content.size.width, px(1280.) - NAVIGATION_WIDTH - px(400.));
        assert_eq!(panel.left(), content.right());
        assert_eq!(SizeClass::of_region(window, cx), SizeClass::Medium);

        // The region went from large to medium. Its margin and its rhythm
        // are the same, so the title and the first card are where they were.
        assert_eq!(window.find(part::PAGE_TITLE).bounds().origin, title.origin);
        assert_eq!(cells(window, "grid", 4)[0].origin, first.origin);
    });
}

#[gpui_kit::test]
fn a_page_without_a_frame_reads_the_window(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(500.), px(600.)), |_, _| {
        Page::new("page")
            .title("Settings")
            .reading()
            .child(Grid::new("grid").item(Span::FULL, card(0, 1)))
            .into_any_element()
    });
    on(cx, window, |window, cx| {
        assert_eq!(region_width(window, cx), px(500.));
        let page = window.find("page").bounds();
        let cell = window.within("grid").find(cell(0)).bounds();
        let mut check = LayoutCheck::new(page);
        assert_eq!(check.class(), SizeClass::Medium);
        check.margins("card", cell).on_grid("card", cell);
        check.assert();
    });

    // A page that is read stops at the reading width, whatever the window.
    let wide = mount(cx, size(px(1600.), px(600.)), |_, _| {
        Page::new("page")
            .title("Settings")
            .reading()
            .child(Grid::new("grid").item(Span::FULL, card(0, 1)))
            .into_any_element()
    });
    on(cx, wide, |window, _| {
        let page = window.find("page").bounds();
        let cell = window.within("grid").find(cell(0)).bounds();
        assert_eq!(cell.size.width, READING_WIDTH);
        let mut check = LayoutCheck::new(page);
        check.leading_margin("card", cell);
        check.assert();
    });
}

#[gpui_kit::test]
fn a_page_that_fills_gives_its_last_child_the_height_left(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(800.), px(600.)), |_, _| {
        Page::new("page")
            .title("Tasks")
            .fill()
            .child(div().id("list").test_support().flex_1().min_h_0())
            .into_any_element()
    });
    on(cx, window, |window, _| {
        let page = window.find("page").bounds();
        let header = window.find(part::PAGE_HEADER).bounds();
        let list = window.find("list").bounds();
        assert_eq!(page.size, size(px(800.), px(600.)));
        let margin = SizeClass::Large.margin().pixels();
        assert_eq!(list.top() - header.bottom(), rhythm::SECTION.pixels());
        assert_eq!(page.bottom() - list.bottom(), margin);
        assert_eq!(list.size.width, px(800.) - margin * 2.);
    });
}

// ----- The overlay --------------------------------------------------------

#[gpui_kit::test]
fn the_overlay_draws_the_columns_of_the_size_class(cx: &mut TestAppContext) {
    let window = mount_framed(cx, size(px(1280.), px(800.)));
    let before = on(cx, window, |window, _| painted_boxes(window).len());

    cx.update(|cx| show_grid_overlay(true, cx));
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        let content = window.find(part::CONTENT).bounds();
        let class = SizeClass::Large;
        let boxes = painted_boxes(window);
        assert!(boxes.len() > before);
        let ink = cx.fluent().colors.status_danger_foreground_1;
        // The columns are as tall as the page; the rows are a pixel tall.
        let columns: Vec<_> = boxes
            .iter()
            .filter(|painted| {
                painted.bounds.size.height == content.size.height
                    && painted.bounds.top() == content.top()
                    && painted.background != ink.into()
                    && painted.bounds.size.width < px(100.)
            })
            .map(|painted| painted.bounds)
            .collect();
        assert_eq!(columns.len(), usize::from(class.columns()));
        // The page's lines: whole-pixel columns, the margin at the start the
        // rule's, what is left over in the one at the end.
        let lines = GridLines::new(class, content.size.width);
        for (index, column) in columns.iter().enumerate() {
            assert_eq!(column.left() - content.left(), lines.start(index as u16));
            assert_eq!(column.right() - content.left(), lines.end(index as u16));
        }
        assert_eq!(columns[0].left() - content.left(), class.margin().pixels());
        assert_eq!(
            content.right() - columns[11].right(),
            lines.trailing_margin()
        );
        assert_eq!(
            columns[1].left() - columns[0].right(),
            class.gutter().pixels()
        );

        let rows = boxes
            .iter()
            .filter(|painted| {
                painted.bounds.size.height == px(1.) && painted.bounds.size.width == px(1280.)
            })
            .count();
        // One row every four pixels down the window.
        assert_eq!(rows, 800 / 4);
    });

    cx.update(|cx| show_grid_overlay(false, cx));
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, _| {
        assert_eq!(painted_boxes(window).len(), before);
    });
}

// ----- The check ----------------------------------------------------------

fn at(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

#[test]
fn the_check_passes_a_layout_on_the_rule() {
    let region = at(260., 48., 1016., 752.);
    // Twelve columns of (1016 - 48 - 11 * 16) / 12 = 66, and four cards of
    // three columns each: 3 * 66 + 2 * 16 = 230.
    let cards = [0., 1., 2., 3.].map(|n| at(284. + n * 246., 152., 230., 84.));
    let mut check = LayoutCheck::new(region);
    check
        .row("cards", &cards)
        .margins("cards", cards[0].union(&cards[3]))
        .columns("card", cards[2])
        .on_grid("first card", at(284., 152., 232., 84.))
        .rows_on_grid("card", cards[1])
        .top_margin("header", at(284., 72., 972., 56.))
        .below("cards", at(284., 72., 972., 56.), cards[0], Space::Xxl)
        .same_height("cards", &cards);
    assert!(check.issues().is_empty(), "{:?}", check.issues());
    check.assert();
}

#[test]
fn the_check_names_everything_wrong_with_a_layout() {
    let region = at(0., 0., 1016., 752.);
    let mut check = LayoutCheck::new(region);
    check
        // A page that starts a hairline low.
        .on_grid("page", at(0., 33., 1016., 719.))
        // Cards a ramp step apart that is not the gutter, the last one
        // shorter, and the third a different width.
        .row(
            "cards",
            &[
                at(24., 100., 231., 84.),
                at(267., 100., 231., 84.),
                at(514., 100., 220., 84.),
                at(750., 100., 231., 80.),
            ],
        )
        // Content 20 from the edge where the margin is 24.
        .margins("list", at(20., 200., 980., 300.))
        .padding(
            "card",
            at(24., 100., 231., 84.),
            at(34., 110., 10., 10.),
            Space::M,
        )
        .stack(
            "sections",
            &[
                at(24., 0., 10., 10.),
                at(24., 30., 10., 10.),
                at(28., 64., 10., 10.),
            ],
            Space::Xxl,
        )
        .same_top("labels", &[at(0., 0., 1., 1.), at(8., 2., 1., 1.)])
        .same_height("labels", &[at(0., 0., 1., 20.), at(8., 0., 1., 22.)]);

    let found = |name: &str| {
        check
            .issues()
            .iter()
            .filter(|issue| issue.name() == name)
            .map(|issue| issue.message().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        found("page"),
        ["its top edge is at 33, +1 off the 4px grid"],
    );
    assert_eq!(
        found("cards"),
        [
            "the gutter before item 1 is 12px, not 16px (L)",
            "item 2 is 220px wide, the first 231px",
            "item 3 ends at 180px, the first at 184px",
        ],
    );
    assert_eq!(
        found("list"),
        [
            "the margin at its left is 20px, not 24px (Xxl)",
            "the margin at its right is 16px, not 24px (Xxl)",
        ],
    );
    assert_eq!(
        found("card"),
        [
            "the padding at its left is 10px, not 12px (M)",
            "the padding over it is 10px, not 12px (M)",
        ],
    );
    assert_eq!(
        found("sections"),
        [
            "item 2 starts at 28px across, the first at 24px",
            "the gap under item 0 is 20px, not 24px (Xxl)",
        ],
    );
    assert_eq!(
        found("labels"),
        [
            "item 1 starts at 2px down, the first at 0px",
            "item 1 is 22px tall, the first 20px",
        ],
    );
    assert_eq!(check.failures().len(), check.issues().len());
}

#[test]
fn the_check_holds_edges_to_column_lines_and_keylines() {
    // Planner's default page: twelve columns of 66, and 8 pixels the
    // columns leave in the margin at the end.
    let region = at(260., 48., 1024., 752.);
    let lines = GridLines::new(SizeClass::XLarge, px(1024.));
    let x = |offset: Pixels| 260. + f32::from(offset);
    // The workload card: the last six columns.
    let card = at(
        x(lines.start(6)),
        300.,
        f32::from(lines.span_width(6)),
        400.,
    );
    // The names in its first three columns, the bars in its last three.
    let names = at(x(lines.start(6)) + 12., 340., 100., 20.);
    let bars = at(
        x(lines.start(9)),
        340.,
        f32::from(lines.span_width(3)) - 12.,
        20.,
    );
    let mut check = LayoutCheck::new(region);
    check
        .columns("card", card)
        .margins(
            "everything",
            at(284., 100., f32::from(lines.content_width()), 10.),
        )
        .keyline("names", card, names, Space::M)
        .starts_on_column("bars", bars)
        .trailing_keyline("bars", card, bars, Space::M);
    assert!(check.issues().is_empty(), "{:?}", check.issues());

    // The same, a pixel off each way: a card as wide as fractional columns
    // make it, bars a pixel after their column, a label on no keyline.
    let mut check = LayoutCheck::new(region);
    check
        .columns("card", at(x(lines.start(6)), 300., 489., 400.))
        .margins("everything", at(284., 100., 976., 10.))
        .starts_on_column("bars", bars + point(px(1.), px(0.)))
        .keyline("names", card, names + point(px(4.), px(0.)), Space::M)
        .trailing_keyline("names", card, names, Space::M);
    let messages: Vec<_> = check.issues().iter().map(ToString::to_string).collect();
    assert_eq!(
        messages,
        [
            "card: its right edge is 1005px into the region, not where a column ends: \
             the nearest, column 11, ends at 992px",
            "everything: the margin at its right is 24px, not 32px (Xxl, and 8px whole \
             columns leave)",
            "bars: its left edge is 763px into the region, not where a column starts: \
             the nearest, column 9, starts at 762px",
            "names: the inset at its left is 16px, not 12px (M)",
            "names: the inset at its right is 364px, not 12px (M)",
        ]
    );
}

#[test]
#[should_panic(expected = "the layout breaks the rule in 1 place(s)")]
fn the_check_fails_the_test_on_a_wrong_layout() {
    let mut check = LayoutCheck::new(at(0., 0., 800., 600.));
    check.on_grid("page", at(0., 33., 800., 567.));
    check.assert();
}

#[test]
fn an_exception_is_reported_and_does_not_fail_and_an_unused_one_does() {
    let mut check = LayoutCheck::new(at(0., 0., 800., 600.));
    check
        .allow("progress", "Fluent's ProgressBar is 2px tall")
        .allow("avatar", "nothing is wrong with it");
    check
        .rows_on_grid("progress", at(24., 100., 200., 2.))
        .rows_on_grid("avatar", at(24., 120., 24., 24.));

    assert_eq!(check.issues().len(), 1);
    assert_eq!(
        check.issues()[0].allowed(),
        Some("Fluent's ProgressBar is 2px tall")
    );
    // The allowed one does not fail; the exception nothing needed does.
    let failures = check.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with("avatar: allowed"), "{failures:?}");
}

// A deliberately wrong layout, rendered: a row of cards laid out by hand
// with a gap of the caller's own and unequal content, which is what the
// grid exists to replace.
#[gpui_kit::test]
fn the_check_catches_a_hand_made_row_in_a_window(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(1000.), px(600.)), |_, _| {
        div()
            .id("page")
            .test_support()
            .size_full()
            .flex()
            .items_start()
            .pt(px(33.))
            .pl(px(20.))
            .gap(px(14.))
            .children((0..3).map(|n| {
                div()
                    .id(("slot", n))
                    .test_support()
                    .w(px(200.))
                    .child(card(n, 1 + n))
            }))
            .into_any_element()
    });
    on(cx, window, |window, _| {
        let page = window.find("page").bounds();
        let slots: Vec<_> = (0..3usize)
            .map(|n| window.find(("slot", n)).bounds())
            .collect();
        let mut check = LayoutCheck::new(page);
        check
            .row("cards", &slots)
            .leading_margin("cards", slots[0])
            .top_margin("cards", slots[0])
            .rows_on_grid("first card", slots[0]);
        let failures = check.failures();
        // Gutters of 14, cards of unequal height, a margin of 20, a top of
        // 33 and an edge off the grid.
        assert!(
            failures
                .iter()
                .any(|f| f.contains("gutter before item 1 is 14px"))
        );
        assert!(failures.iter().any(|f| f.contains("item 2 ends at")));
        assert!(
            failures
                .iter()
                .any(|f| f.contains("margin at its left is 20px"))
        );
        assert!(
            failures
                .iter()
                .any(|f| f.contains("margin over it is 33px"))
        );
        assert!(failures.iter().any(|f| f.contains("top edge is at 33")));
    });
}

// ----- Keyboard, navigation and the bar -----------------------------------

/// Whether a box over the whole of `page` is painted in the focus stroke: a
/// page's focus ring, which GPUI paints as the stroke's colour clipped to
/// the ring.
fn ring_shown(window: &Window, cx: &App, page: Bounds<Pixels>) -> bool {
    let focus = cx.fluent().colors.stroke_focus_2;
    painted_boxes(window).iter().any(|painted| {
        painted.bounds == page
            && (painted.has_background(focus)
                || (painted.border_color == focus && painted.has_uniform_border(px(2.))))
    })
}

/// A page of `lines` lines of text under a title, taller than the window.
fn long_page(lines: usize) -> Page {
    Page::new("page")
        .title("Colour")
        .children((0..lines).map(|line| Text::new(format!("Line {line}"))))
}

#[gpui_kit::test]
fn a_page_that_is_a_tab_stop_is_a_named_region_and_scrolls_with_the_keys(cx: &mut TestAppContext) {
    let viewport = size(px(640.), px(480.));
    let window = mount(cx, viewport, |_, _| {
        long_page(120).tab_stop().into_any_element()
    });
    on(cx, window, |window, cx| {
        let page = window.find("page").bounds();
        assert!(!ring_shown(window, cx, page));
    });
    on(cx, window, |window, cx| window.press("tab", cx));
    let top = |cx: &mut TestAppContext| {
        on(cx, window, |window, _| {
            window.find(part::PAGE_HEADER).bounds().top()
        })
    };
    on(cx, window, |window, cx| {
        let page = window.find("page");
        assert_eq!(page.role(), Some(Role::Region));
        assert_eq!(page.label(), Some("Colour"));
        assert_eq!(page.focused(), Some(true));
        // Focus arrived by keyboard, so the ring shows: a box over the
        // whole page in the focus stroke, which was not there before.
        assert!(ring_shown(window, cx, page.bounds()));
    });
    let start = top(cx);
    let rem = on(cx, window, |window, _| window.rem_size());

    on(cx, window, |window, cx| window.press("down", cx));
    assert_eq!(top(cx), start - rem * 3.);
    on(cx, window, |window, cx| window.press("up", cx));
    assert_eq!(top(cx), start);

    on(cx, window, |window, cx| window.press("pagedown", cx));
    assert_eq!(top(cx), start - viewport.height * 0.9);
    on(cx, window, |window, cx| window.press("pageup", cx));
    assert_eq!(top(cx), start);

    on(cx, window, |window, cx| window.press("end", cx));
    on(cx, window, |window, _| {
        // The page is at its end: the heading is far above it.
        let page = window.find("page").bounds();
        assert!(window.find(part::PAGE_HEADER).bounds().bottom() < page.top());
    });
    on(cx, window, |window, cx| window.press("home", cx));
    assert_eq!(top(cx), start);
}

#[gpui_kit::test]
fn a_page_that_is_no_tab_stop_takes_no_focus_and_no_role(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(640.), px(480.)), |_, _| {
        long_page(4).into_any_element()
    });
    on(cx, window, |window, cx| window.press("tab", cx));
    on(cx, window, |window, _| {
        let page = window.find("page");
        assert_ne!(page.role(), Some(Role::Region));
        assert_ne!(page.focused(), Some(true));
    });
}

fn page_with_one_tab_stop(cx: &mut TestAppContext) -> AnyWindowHandle {
    mount(cx, common::SMALL_WINDOW, |_, _| {
        long_page(60)
            .child(Button::new("far").label("Far"))
            .into_any_element()
    })
}

#[gpui_kit::test]
fn the_page_brings_what_tab_focuses_into_view(cx: &mut TestAppContext) {
    let window = page_with_one_tab_stop(cx);
    let far = on(cx, window, |window, _| window.find("far").bounds());
    let page = on(cx, window, |window, _| window.find("page").bounds());
    assert!(
        far.top() > page.bottom(),
        "the button starts below the fold"
    );

    on(cx, window, |window, cx| window.press("tab", cx));
    on(cx, window, |window, _| {
        assert_eq!(window.find("far").focused(), Some(true));
        let far = window.find("far").bounds();
        assert!(far.top() >= page.top() && far.bottom() <= page.bottom());
    });
}

#[gpui_kit::test]
fn a_part_inside_a_tall_child_is_brought_into_view_itself(cx: &mut TestAppContext) {
    // One section taller than the window, with the one control at its end:
    // brought to the section's top it would still be out of view.
    let window = mount(cx, size(px(640.), px(480.)), |_, _| {
        Page::new("page")
            .title("Settings")
            .child(
                Section::new("Projects")
                    .children((0..60).map(|line| Text::new(format!("Line {line}"))))
                    .child(KeptInView::new(Checkbox::new("last").label("Last"))),
            )
            .into_any_element()
    });
    let page = on(cx, window, |window, _| window.find("page").bounds());
    on(cx, window, |window, cx| window.press("tab", cx));
    on(cx, window, |window, _| {
        assert_eq!(window.find("last").focused(), Some(true));
        let last = window.find("last").bounds();
        assert!(last.top() >= page.top() && last.bottom() <= page.bottom());
    });
}

#[gpui_kit::test]
fn a_card_on_a_grid_is_brought_into_view(cx: &mut TestAppContext) {
    let window =
        mount(cx, size(px(1024.), px(480.)), |_, _| {
            long_page(40)
                .child(Grid::new("cards").items(
                    Span::new(4),
                    (0..6usize).map(|n| {
                        Card::new(("card", n)).child(Button::new(("open", n)).label("Open"))
                    }),
                ))
                .into_any_element()
        });
    let page = on(cx, window, |window, _| window.find("page").bounds());
    on(cx, window, |window, cx| window.press("tab", cx));
    on(cx, window, |window, _| {
        let open = window.find(("open", 0usize));
        assert_eq!(open.focused(), Some(true));
        // The whole card, not only its button.
        let card = window.find(cell(0)).bounds();
        assert!(card.top() >= page.top() && card.bottom() <= page.bottom());
    });
}

// Leave only three stops so one keystroke crosses the whole viewport.
fn form_rows() -> impl Iterator<Item = Checkbox> {
    (0..40usize).map(|i| {
        Checkbox::new(("option", i))
            .label(format!("Option {i}"))
            .tab_stop(matches!(i, 0 | 1 | 39))
    })
}

fn check_tab_reveal(window: &mut Window, cx: &mut App, viewport: &'static str) {
    window.render_frame(cx);
    let region = window.find(viewport).bounds();
    window.click(("option", 0usize), cx);
    let near = ("option", 1usize);
    let far = ("option", 39usize);
    let visible =
        |bounds: Bounds<Pixels>| bounds.top() >= region.top() && bounds.bottom() <= region.bottom();
    let start = window.find(near).bounds();
    assert!(visible(start));
    window.press("tab", cx);
    assert_eq!(window.find(near).focused(), Some(true));
    assert_eq!(window.find(near).bounds(), start);

    assert!(window.find(far).bounds().top() > region.bottom());
    window.press("tab", cx);
    assert_eq!(window.find(far).focused(), Some(true));
    assert!(
        visible(window.find(far).bounds()),
        "Tab left the row below the viewport"
    );

    assert!(window.find(near).bounds().bottom() < region.top());
    window.press("shift-tab", cx);
    assert_eq!(window.find(near).focused(), Some(true));
    assert!(
        visible(window.find(near).bounds()),
        "Shift+Tab left the row above the viewport"
    );
}

#[gpui_kit::test]
fn tab_reveals_dialog_children(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        Dialog::new("settings", &dialog)
            .title("Settings")
            .children(form_rows())
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        check_tab_reveal(w, cx, dialog::part::CONTENT)
    });
}

#[gpui_kit::test]
fn tab_reveals_drawer_children(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, size(px(640.), px(480.)), |_, _| {
        Drawer::new("settings")
            .open(true)
            .title("Settings")
            .children(form_rows())
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        check_tab_reveal(w, cx, drawer::part::BODY)
    });
}

#[gpui_kit::test]
fn tab_reveals_marked_rows_inside_a_tall_dialog_child(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        Dialog::new("settings", &dialog)
            .title("Settings")
            .child(stack(Space::S).children(form_rows().map(KeptInView::new)))
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        check_tab_reveal(w, cx, dialog::part::CONTENT)
    });
}

#[gpui_kit::test]
fn tab_reveals_rows_in_an_app_scroller_inside_a_dialog(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let scroll = ScrollHandle::new();
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        let region = div()
            .id("options")
            .test_support()
            .h(px(120.))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .children(form_rows().map(KeptInView::new));
        Dialog::new("settings", &dialog)
            .title("Settings")
            .child(reveal_tab_focus(region, &scroll))
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        let start = w.find("options").bounds();
        check_tab_reveal(w, cx, "options");
        assert_eq!(w.find("options").bounds(), start);
    });
}

fn with_clipped_first_option(cx: &mut TestAppContext, act: impl FnOnce(&mut Window, &mut App)) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        Dialog::new("settings", &dialog)
            .title("Settings")
            .children(form_rows())
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        w.click(("option", 1usize), cx);
        let first = ("option", 0usize);
        let top = w.find(dialog::part::CONTENT).bounds().top();
        let shift = top - w.find(first).bounds().top() - px(8.);
        w.scroll(
            dialog::part::CONTENT,
            ScrollDelta::Pixels(point(px(0.), shift)),
            cx,
        );
        w.render_frame(cx);
        let clipped = w.find(first).bounds();
        assert!(clipped.top() < top && clipped.center().y > top);
        act(w, cx);
        assert_eq!(w.find(first).focused(), Some(true));
        assert_eq!(w.find(first).bounds(), clipped);
    });
}

#[gpui_kit::test]
fn pointer_focus_leaves_a_partly_clipped_dialog_child_in_place(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |window, cx| window.click(("option", 0usize), cx));
}

fn key_down(window: &mut Window, cx: &mut App, key: &'static str) {
    window.dispatch_event(
        KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held: false,
            prefer_character_input: false,
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
}

fn release_tab(window: &mut Window, cx: &mut App) {
    release_key(window, cx, "tab");
}

fn release_key(window: &mut Window, cx: &mut App, key: &'static str) {
    window.dispatch_event(
        KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn tab_release_after_ctrl_tab_does_not_reveal(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |window, cx| {
        window.click(("option", 0usize), cx);
        key_down(window, cx, "ctrl-tab");
        window.dispatch_event(ModifiersChangedEvent::default().to_platform_input(), cx);
        release_tab(window, cx);
    });
}

#[gpui_kit::test]
fn tab_release_after_a_click_does_not_reveal(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |window, cx| {
        window.click(("option", 0usize), cx);
        key_down(window, cx, "tab");
        assert_eq!(window.find(("option", 1usize)).focused(), Some(true));
        window.click(("option", 0usize), cx);
        release_tab(window, cx);
    });
}

/// Scrolls `region` so that the top of `id` is `at` below the region's.
fn scroll_to(
    window: &mut Window,
    cx: &mut App,
    region: &'static str,
    id: (&'static str, usize),
    at: Pixels,
) {
    let shift = window.find(region).bounds().top() + at - window.find(id).bounds().top();
    window.scroll(region, ScrollDelta::Pixels(point(px(0.), shift)), cx);
    window.render_frame(cx);
}

/// Presses `key` and lets go of it, with the frames in between that a person's
/// press has.
fn press_and_release(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    on(cx, window, |w, cx| key_down(w, cx, key));
    on(cx, window, |w, cx| w.render_frame(cx));
    on(cx, window, |w, cx| release_key(w, cx, key));
}

#[gpui_kit::test]
fn tab_keeps_a_control_of_a_tall_part_in_view(cx: &mut TestAppContext) {
    fn rows() -> AnyElement {
        let rows = (0..40usize).map(|i| match i % 2 {
            0 => Checkbox::new(("option", i))
                .label(format!("Option {i}"))
                .into_any_element(),
            _ => Button::new(("option", i))
                .label(format!("Option {i}"))
                .into_any_element(),
        });
        stack(Space::S).children(rows).into_any_element()
    }
    fn options(scroll: &ScrollHandle) -> AnyElement {
        let options = div()
            .id("options")
            .test_support()
            .h(px(200.))
            .overflow_y_scroll()
            .track_scroll(scroll)
            .child(KeptInView::new(rows()));
        reveal_tab_focus(options, scroll).into_any_element()
    }
    cx.update(|cx| cx.set_reduce_motion(true));
    for region in [
        "page",
        "area",
        dialog::part::CONTENT,
        drawer::part::BODY,
        "options",
    ] {
        let (dialog, scroll) = (DialogHandle::new(true), ScrollHandle::new());
        let window = mount(cx, size(px(640.), px(480.)), move |_, _| match region {
            "page" => Page::new("page")
                .title("Settings")
                .child(rows())
                .into_any_element(),
            "area" => ScrollArea::new("area")
                .h(px(200.))
                .child(rows())
                .into_any_element(),
            dialog::part::CONTENT => Dialog::new("settings", &dialog)
                .title("Settings")
                .child(rows())
                .into_any_element(),
            drawer::part::BODY => Drawer::new("settings")
                .open(true)
                .title("Settings")
                .child(rows())
                .into_any_element(),
            _ => options(&scroll),
        });
        let is_in_view = |w: &Window, id: (&'static str, usize)| {
            let (outer, inner) = (w.find(region).bounds(), w.find(id).bounds());
            inner.top() >= outer.top() && inner.bottom() <= outer.bottom()
        };
        let [from, to] = [("option", 20usize), ("option", 21usize)];
        on(cx, window, |w, cx| {
            scroll_to(w, cx, region, from, px(40.));
            w.click(from, cx);
        });
        let before = on(cx, window, |w, _| {
            assert!(is_in_view(w, to), "{region}");
            w.find(to).bounds()
        });
        press_and_release(cx, window, "tab");
        on(cx, window, |w, _| {
            assert_eq!(w.find(to).focused(), Some(true), "{region}");
            assert_eq!(w.find(to).bounds(), before, "{region}");
        });

        // Cut off at the top, it comes into view itself.
        on(cx, window, |w, cx| scroll_to(w, cx, region, from, px(-8.)));
        press_and_release(cx, window, "shift-tab");
        on(cx, window, |w, cx| {
            assert_eq!(w.find(from).focused(), Some(true), "{region}");
            assert!(is_in_view(w, from), "{region}");
            // As it does from under the bottom edge.
            let height = w.find(region).bounds().size.height;
            scroll_to(w, cx, region, to, height + px(8.));
        });
        press_and_release(cx, window, "tab");
        on(cx, window, |w, _| {
            assert_eq!(w.find(to).focused(), Some(true), "{region}");
            assert!(is_in_view(w, to), "{region}");
        });
    }
}

/// Forty rows of which three are tab stops, in a scroll region of each kind,
/// as its direct parts or in one part taller than the region.
fn mount_ring_rows(
    cx: &mut TestAppContext,
    region: &'static str,
    tall: bool,
    height: f32,
) -> AnyWindowHandle {
    fn rows() -> impl Iterator<Item = AnyElement> {
        (0..40usize).map(|i| {
            Checkbox::new(("option", i))
                .label(format!("Option {i}"))
                .access_key(if i == 20 { 'm' } else { 'z' })
                .tab_stop(matches!(i, 0 | 20 | 39))
                .into_any_element()
        })
    }
    fn part() -> AnyElement {
        div().flex().flex_col().children(rows()).into_any_element()
    }
    cx.update(|cx| cx.set_reduce_motion(true));
    let (dialog, scroll) = (DialogHandle::new(true), ScrollHandle::new());
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| match region {
        "page" => {
            let page = Page::new("page").title("Settings");
            if tall {
                page.child(part())
            } else {
                page.children(rows())
            }
            .into_any_element()
        }
        dialog::part::CONTENT => {
            let dialog = Dialog::new("settings", &dialog).title("Settings");
            if tall {
                dialog.child(part())
            } else {
                dialog.children(rows())
            }
            .into_any_element()
        }
        drawer::part::BODY => {
            let drawer = Drawer::new("settings").open(true).title("Settings");
            if tall {
                drawer.child(part())
            } else {
                drawer.children(rows())
            }
            .into_any_element()
        }
        _ => {
            let options = div()
                .id("options")
                .test_support()
                .h(px(height))
                .overflow_y_scroll()
                .track_scroll(&scroll);
            let options = if tall {
                options.child(KeptInView::new(part()))
            } else {
                options.children(rows().map(KeptInView::new))
            };
            reveal_tab_focus(options, &scroll).into_any_element()
        }
    });
    on(cx, window, |w, cx| w.render_frame(cx));
    window
}

/// How far `id` is from the top and the bottom edge of `region`.
fn room(window: &Window, region: &'static str, id: (&'static str, usize)) -> (Pixels, Pixels) {
    let (outer, inner) = (window.find(region).bounds(), window.find(id).bounds());
    (inner.top() - outer.top(), outer.bottom() - inner.bottom())
}

const RING_REGIONS: [&str; 4] = ["page", dialog::part::CONTENT, drawer::part::BODY, "options"];

#[gpui_kit::test]
fn tab_leaves_room_for_the_focus_ring_of_what_it_reveals(cx: &mut TestAppContext) {
    let (first, middle, last) = (("option", 0usize), ("option", 20usize), ("option", 39usize));
    for region in RING_REGIONS {
        for tall in [false, true] {
            for text in [1., 2.] {
                for scale in [1., 1.25, 2.] {
                    let window = mount_ring_rows(cx, region, tall, 200.);
                    cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(text), cx));
                    let case = format!("{region}, tall {tall}, text {text}x, display {scale}x");
                    let ring = on(cx, window, |w, cx| {
                        w.set_scale_factor(scale);
                        w.render_frame(cx);
                        w.click(first, cx);
                        w.render_frame(cx);
                        cx.fluent().stroke.thick
                    });
                    // Half a device pixel is lost to rounding at most.
                    let ring = ring - px(0.5);

                    press_and_release(cx, window, "tab");
                    on(cx, window, |w, _| {
                        assert_eq!(w.find(middle).focused(), Some(true), "{case}");
                        let (above, below) = room(w, region, middle);
                        assert!(above >= ring && below >= ring, "{case}, down: {below:?}");
                        // Next to the edge it came from, not further in.
                        assert!(below < px(4.), "{case}, down: {below:?}");
                    });
                    press_and_release(cx, window, "tab");
                    press_and_release(cx, window, "shift-tab");
                    on(cx, window, |w, _| {
                        assert_eq!(w.find(middle).focused(), Some(true), "{case}");
                        let (above, below) = room(w, region, middle);
                        assert!(above >= ring && below >= ring, "{case}, up: {above:?}");
                        assert!(above < px(4.), "{case}, up: {above:?}");
                    });

                    // The region of the application has nothing after its last
                    // row. The others have an edge of their own.
                    press_and_release(cx, window, "tab");
                    on(cx, window, |w, _| {
                        assert_eq!(w.find(last).focused(), Some(true), "{case}");
                        let (_, below) = room(w, region, last);
                        if region == "options" {
                            assert!(below.abs() <= px(0.5), "{case}, end: {below:?}");
                        } else {
                            assert!(below >= ring, "{case}, end: {below:?}");
                        }
                    });
                }
            }
        }
    }
}

// A part in view whose ring the edge would cut off is scrolled for the ring.
#[gpui_kit::test]
fn a_ring_at_the_edge_of_a_region_is_shown_too(cx: &mut TestAppContext) {
    let middle = ("option", 20usize);
    for region in RING_REGIONS {
        for at_the_top in [true, false] {
            let window = mount_ring_rows(cx, region, false, 200.);
            on(cx, window, |w, cx| {
                w.click(("option", 0usize), cx);
                let at = if at_the_top {
                    px(0.)
                } else {
                    w.find(region).bounds().size.height - w.find(middle).bounds().size.height
                };
                scroll_to(w, cx, region, middle, at);
            });
            press_and_release(cx, window, "tab");
            on(cx, window, |w, _| {
                assert_eq!(w.find(middle).focused(), Some(true), "{region}");
                let (above, below) = room(w, region, middle);
                let room = if at_the_top { above } else { below };
                assert_eq!(room, px(2.), "{region}, at the top: {at_the_top}");
            });
        }
    }
}

// Where the region is hardly taller than the control, both sides get the same,
// and the control itself is never cut for its ring.
#[gpui_kit::test]
fn a_region_with_no_room_for_a_ring_shows_the_whole_control(cx: &mut TestAppContext) {
    let middle = ("option", 20usize);
    let control = {
        let window = mount_ring_rows(cx, "options", false, 200.);
        on(cx, window, |w, _| w.find(middle).bounds().size.height)
    };
    for spare in [0., 2.] {
        let window = mount_ring_rows(cx, "options", false, f32::from(control) + spare);
        on(cx, window, |w, cx| w.click(("option", 0usize), cx));
        for key in ["tab", "tab", "shift-tab"] {
            press_and_release(cx, window, key);
        }
        on(cx, window, |w, _| {
            assert_eq!(w.find(middle).focused(), Some(true), "{spare}");
            let half = px(spare / 2.);
            assert_eq!(room(w, "options", middle), (half, half), "{spare}");
        });
    }
}

#[gpui_kit::test]
fn an_access_key_leaves_room_for_the_focus_ring(cx: &mut TestAppContext) {
    // There are no access keys on macOS.
    let info = cx.read(|cx| cx.platform_info());
    cx.set_platform_info(gpui_kit::PlatformInfo {
        os: gpui_kit::OperatingSystem::Linux,
        ..info
    });
    let middle = ("option", 20usize);
    for region in RING_REGIONS {
        for tall in [false, true] {
            let window = mount_ring_rows(cx, region, tall, 200.);
            // A dialog ignores a key that arrives just after its window opened.
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(750));
            on(cx, window, |w, cx| w.click(("option", 0usize), cx));
            press_and_release(cx, window, "alt-m");
            on(cx, window, |w, _| {
                assert_eq!(w.find(middle).focused(), Some(true), "{region}");
                let (above, below) = room(w, region, middle);
                assert!(above >= px(2.), "{region}, tall {tall}: {above:?}");
                assert!(below >= px(2.), "{region}, tall {tall}: {below:?}");
            });
        }
    }
}

#[gpui_kit::test]
fn tab_brings_a_region_inside_a_tall_part_into_view(cx: &mut TestAppContext) {
    // Where Tab finds the control in view in the region, and where not.
    for is_scrolled in [false, true] {
        let (dialog, scroll) = (DialogHandle::new(true), ScrollHandle::new());
        let region = scroll.clone();
        let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
            let options = div()
                .id("options")
                .test_support()
                .h(px(120.))
                .flex_none()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .children((0..10usize).map(|i| {
                    KeptInView::new(Checkbox::new(("option", i)).label(format!("Option {i}")))
                }));
            Dialog::new("settings", &dialog)
                .title("Settings")
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(Button::new("before").label("Before"))
                        .children((0..40).map(|line| Text::new(format!("Line {line}"))))
                        .child(reveal_tab_focus(options, &scroll))
                        .children((0..40).map(|line| Text::new(format!("Line {line}")))),
                )
                .into_any_element()
        });
        on(cx, window, |w, cx| {
            w.click("before", cx);
            let body = w.find(dialog::part::CONTENT).bounds();
            assert!(w.find("options").bounds().top() > body.bottom());
            if is_scrolled {
                region.set_offset(point(px(0.), -region.max_offset().y));
                w.render_frame(cx);
            }
        });
        press_and_release(cx, window, "tab");
        on(cx, window, |w, _| {
            let first = w.find(("option", 0usize));
            assert_eq!(first.focused(), Some(true));
            let body = w.find(dialog::part::CONTENT).bounds();
            let options = w.find("options").bounds();
            let first = first.bounds();
            for view in [options, body] {
                assert!(
                    first.top() >= view.top() && first.bottom() <= view.bottom(),
                    "scrolled: {is_scrolled}: {first:?} in {view:?}"
                );
            }
        });
    }
}

#[gpui_kit::test]
fn tab_in_a_popup_leaves_the_region_around_its_trigger_where_it_is(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    // A popup with a region of its own, and triggers in both a tall part and a
    // direct child partly cut off at the top.
    for in_tall_part in [true, false] {
        for has_region in [false, true] {
            let case = format!("tall: {in_tall_part}, region: {has_region}");
            let (dialog, scroll) = (DialogHandle::new(true), ScrollHandle::new());
            let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
                let buttons = stack(Space::S)
                    .child(Button::new("first").label("First"))
                    .child(Button::new("second").label("Second"));
                let options = div()
                    .id("options")
                    .max_h(px(200.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll);
                let content = if has_region {
                    reveal_tab_focus(options.child(buttons), &scroll).into_any_element()
                } else {
                    buttons.into_any_element()
                };
                let popover = Popover::new("popover")
                    .trigger(Button::new(("details", 0usize)).label("Details"))
                    .child(content);
                let dialog = Dialog::new("settings", &dialog).title("Settings");
                if in_tall_part {
                    dialog
                        .child(
                            div()
                                .children((0..40).map(|line| Text::new(format!("Line {line}"))))
                                .child(popover)
                                .children((0..40).map(|line| Text::new(format!("Line {line}")))),
                        )
                        .into_any_element()
                } else {
                    dialog
                        .children((0..40).map(|line| Text::new(format!("Line {line}"))))
                        .child(popover)
                        .children((0..40).map(|line| Text::new(format!("Line {line}"))))
                        .into_any_element()
                }
            });
            on(cx, window, |w, cx| {
                // The popup opens above it, over the title.
                let at = if in_tall_part { px(8.) } else { px(-8.) };
                scroll_to(w, cx, dialog::part::CONTENT, ("details", 0), at);
                w.click(("details", 0usize), cx);
            });
            cx.run_until_parked();
            let before = on(cx, window, |w, cx| {
                w.render_frame(cx);
                w.click("first", cx);
                let body = w.find(dialog::part::CONTENT).bounds();
                assert!(w.find("first").bounds().top() < body.top(), "{case}");
                w.find(("details", 0usize)).bounds()
            });
            press_and_release(cx, window, "tab");
            on(cx, window, |w, _| {
                assert_eq!(w.find("second").focused(), Some(true), "{case}");
                assert_eq!(w.find(("details", 0usize)).bounds(), before, "{case}");
            });
        }
    }
}

#[gpui_kit::test]
fn ctrl_tab_does_not_reveal(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |window, cx| {
        window.click(("option", 0usize), cx);
        window.press("ctrl-tab", cx);
    });
}

#[gpui_kit::test]
fn repeating_tab_at_the_only_stop_keeps_the_arrival(cx: &mut TestAppContext) {
    for key in ["tab", "shift-tab"] {
        let window = page_with_one_tab_stop(cx);
        on(cx, window, |w, cx| {
            let page = w.find("page").bounds();
            key_down(w, cx, key);
            assert_eq!(w.find("far").focused(), Some(true));
            w.dispatch_event(
                KeyDownEvent {
                    keystroke: Keystroke::parse(key).unwrap(),
                    is_held: true,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            assert_eq!(w.find("far").focused(), Some(true));
            assert!(w.find("far").bounds().top() > page.bottom());
            release_key(w, cx, key);
            assert!(w.find("far").bounds().bottom() <= page.bottom());
        });
    }
}

#[gpui_kit::test]
fn deactivation_clears_pending_tab_reveal(cx: &mut TestAppContext) {
    let window = page_with_one_tab_stop(cx);
    let other = mount(cx, common::SMALL_WINDOW, |_, _| div().into_any_element());
    common::activate(cx, window);
    on(cx, window, |w, cx| {
        key_down(w, cx, "tab");
        assert_eq!(w.find("far").focused(), Some(true));
    });
    common::activate(cx, other);
    common::activate(cx, window);
    on(cx, window, |w, cx| {
        release_tab(w, cx);
        assert_eq!(w.find("far").focused(), Some(true));
        assert!(w.find("far").bounds().top() > w.find("page").bounds().bottom());
    });
}

#[gpui_kit::test]
fn losing_and_restoring_focus_clears_pending_tab_reveal(cx: &mut TestAppContext) {
    let window = page_with_one_tab_stop(cx);
    on(cx, window, |w, cx| {
        key_down(w, cx, "tab");
        let target = w.focused(cx).unwrap();
        w.blur(cx);
        w.render_frame(cx);
        target.focus(w, cx);
        release_tab(w, cx);
        assert_eq!(w.find("far").focused(), Some(true));
        assert!(w.find("far").bounds().top() > w.find("page").bounds().bottom());
    });
}

#[gpui_kit::test]
fn modified_tab_release_alone_cancels_the_arrival(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |w, cx| {
        key_down(w, cx, "shift-tab");
        release_key(w, cx, "ctrl-tab");
    });
}

#[gpui_kit::test]
fn pointer_press_clears_pending_tab_reveal(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |window, cx| {
        key_down(window, cx, "shift-tab");
        assert_eq!(window.find(("option", 0usize)).focused(), Some(true));
        window.click(("option", 0usize), cx);
        release_tab(window, cx);
    });
}

#[gpui_kit::test]
fn another_key_clears_pending_tab_reveal(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |window, cx| {
        key_down(window, cx, "shift-tab");
        assert_eq!(window.find(("option", 0usize)).focused(), Some(true));
        window.press("space", cx);
        release_tab(window, cx);
    });
}

#[gpui_kit::test]
fn non_shift_modifier_clears_pending_tab_reveal(cx: &mut TestAppContext) {
    with_clipped_first_option(cx, |window, cx| {
        key_down(window, cx, "shift-tab");
        assert_eq!(window.find(("option", 0usize)).focused(), Some(true));
        window.dispatch_event(
            ModifiersChangedEvent {
                modifiers: Modifiers::control(),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(ModifiersChangedEvent::default().to_platform_input(), cx);
        release_tab(window, cx);
    });
}

#[gpui_kit::test]
fn releasing_shift_before_tab_still_reveals(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        Dialog::new("settings", &dialog)
            .title("Settings")
            .children(form_rows())
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        w.click(("option", 1usize), cx);
        let first = ("option", 0usize);
        let top = w.find(dialog::part::CONTENT).bounds().top();
        let shift = top - w.find(first).bounds().top() - px(8.);
        w.scroll(
            dialog::part::CONTENT,
            ScrollDelta::Pixels(point(px(0.), shift)),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find(first).bounds().top() < top);
        w.dispatch_event(
            ModifiersChangedEvent {
                modifiers: Modifiers::shift(),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        key_down(w, cx, "shift-tab");
        w.dispatch_event(ModifiersChangedEvent::default().to_platform_input(), cx);
        release_tab(w, cx);
        assert_eq!(w.find(first).focused(), Some(true));
        assert!(w.find(first).bounds().top() >= top);
    });
}

#[gpui_kit::test]
fn stopping_tab_key_up_propagation_does_not_leave_stale_reveal(cx: &mut TestAppContext) {
    use std::cell::Cell;
    use std::rc::Rc;

    let dialog = DialogHandle::new(true);
    let stopped_once = Rc::new(Cell::new(false));
    let window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        let mut rows = form_rows();
        let first = rows.next().unwrap();
        let stopped = stopped_once.clone();
        Dialog::new("settings", &dialog)
            .title("Settings")
            .child(
                div()
                    .on_key_up(move |event, _, cx| {
                        if event.keystroke.key == "tab" && !stopped.replace(true) {
                            cx.stop_propagation();
                        }
                    })
                    .child(first),
            )
            .children(rows)
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        w.click(("option", 1usize), cx);
        let first = ("option", 0usize);
        let top = w.find(dialog::part::CONTENT).bounds().top();
        let shift = top - w.find(first).bounds().top() - px(8.);
        w.scroll(
            dialog::part::CONTENT,
            ScrollDelta::Pixels(point(px(0.), shift)),
            cx,
        );
        w.render_frame(cx);
        let clipped = w.find(first).bounds();
        assert!(clipped.top() < top);
        key_down(w, cx, "shift-tab");
        assert_eq!(w.find(first).focused(), Some(true));
        // First release is stopped before bubbling to the reveal region or root.
        release_tab(w, cx);
        assert_eq!(w.find(first).bounds(), clipped);
        // Second release bubbles freely; the consumed traversal must not replay.
        release_tab(w, cx);
        assert_eq!(w.find(first).bounds(), clipped);
    });
}

#[gpui_kit::test]
fn tab_held_in_another_window_does_not_reveal(cx: &mut TestAppContext) {
    let dialog_one = DialogHandle::new(true);
    let first_window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        Dialog::new("settings-1", &dialog_one)
            .title("Settings 1")
            .children(form_rows())
            .into_any_element()
    });
    let dialog_two = DialogHandle::new(true);
    let second_window = mount(cx, size(px(640.), px(480.)), move |_, _| {
        Dialog::new("settings-2", &dialog_two)
            .title("Settings 2")
            .children(form_rows())
            .into_any_element()
    });

    let clipped = on(cx, second_window, |w, cx| {
        w.click(("option", 1usize), cx);
        let first = ("option", 0usize);
        let top = w.find(dialog::part::CONTENT).bounds().top();
        let shift = top - w.find(first).bounds().top() - px(8.);
        w.scroll(
            dialog::part::CONTENT,
            ScrollDelta::Pixels(point(px(0.), shift)),
            cx,
        );
        w.render_frame(cx);
        let clipped = w.find(first).bounds();
        assert!(clipped.top() < top && clipped.center().y > top);
        w.click(first, cx);
        clipped
    });

    on(cx, first_window, |w, cx| {
        w.click(("option", 1usize), cx);
        key_down(w, cx, "shift-tab");
        assert_eq!(w.find(("option", 0usize)).focused(), Some(true));
    });

    on(cx, second_window, |w, cx| {
        release_tab(w, cx);
        assert_eq!(w.find(("option", 0usize)).focused(), Some(true));
        assert_eq!(w.find(("option", 0usize)).bounds(), clipped);
    });

    on(cx, first_window, |w, _| w.remove_window());

    on(cx, second_window, |w, cx| {
        release_tab(w, cx);
        assert_eq!(w.find(("option", 0usize)).bounds(), clipped);
    });
}

#[gpui_kit::test]
fn a_full_height_drawer_child_fills_the_padded_body(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, size(px(640.), px(160.)), |_, _| {
        Drawer::new("tools")
            .inline()
            .open(true)
            .with_placement(DrawerPlacement::Bottom)
            .with_drawer_size(DrawerSize::Full)
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(div().flex_none().h(px(32.)))
                    .child(div().id("list").test_support().min_h_0().flex_1()),
            )
            .into_any_element()
    });
    on(cx, window, |w, cx| {
        let body = w.find(drawer::part::BODY).bounds();
        let padding = cx.fluent().spacing.vertical.xxl + cx.fluent().stroke.thin;
        let list = w.find("list").bounds();
        assert_eq!(list.top(), body.top() + padding + px(32.));
        assert_eq!(list.bottom(), body.bottom() - padding);
    });
}

#[gpui_kit::test]
fn sibling_navigation_toggles_are_each_a_button(cx: &mut TestAppContext) {
    let window = common::mount(cx, common::SMALL_WINDOW, |_, _| {
        (0..2)
            .map(|_| NavigationToggle::new().into_any_element())
            .collect()
    });
    let buttons = common::announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Button" && aria["label"] == "Hide navigation")
        .count();
    assert_eq!(buttons, 2);
}

/// A framed window whose navigation folds below x-large, with the toggle
/// in its bar.
fn mount_folding(cx: &mut TestAppContext, viewport: Size<Pixels>) -> AnyWindowHandle {
    mount(cx, viewport, |_, _| {
        AppFrame::new()
            .title_bar(TitleBar::new().tall().child(NavigationToggle::new()))
            .navigation(div().id("nav").test_support().size_full())
            .fold_navigation_below(SizeClass::XLarge)
            .page(Page::new("page").title("Tasks"))
            .into_any_element()
    })
}

#[gpui_kit::test]
fn a_navigation_folds_into_a_drawer_in_a_narrow_window(cx: &mut TestAppContext) {
    let viewport = size(px(900.), px(600.));
    let window = mount_folding(cx, viewport);
    on(cx, window, |window, cx| {
        assert!(is_navigation_folded(window, cx));
        assert!(!is_navigation_shown(window, cx));
        assert!(window.try_find(part::NAVIGATION).is_none());
        assert!(window.try_find("nav").is_none());
        // The page has the whole width.
        let content = window.find(part::CONTENT).bounds();
        assert_eq!(content.size.width, viewport.width);
        assert_eq!(region_width(window, cx), viewport.width);
        let toggle = window.find(part::NAVIGATION_TOGGLE);
        assert_eq!(toggle.label(), Some("Show navigation"));
    });

    on(cx, window, |window, cx| {
        window.click(part::NAVIGATION_TOGGLE, cx)
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert!(is_navigation_shown(window, cx));
        // In the drawer, under the bar, over the page: the page keeps its
        // width.
        let nav = window.find("nav").bounds();
        let drawer = window.find(drawer::part::SURFACE).bounds();
        assert!(nav.left() >= drawer.left() && nav.right() <= drawer.right());
        assert_eq!(drawer.top(), TitleBar::content_bounds(window).top());
        // As wide as the docked region, against the drawer's edges: the
        // navigation keeps its own padding, and the drawer adds none.
        assert_eq!(nav.size.width, NAVIGATION_WIDTH);
        assert_eq!(nav.origin, drawer.origin);
        assert_eq!(nav.bottom(), drawer.bottom());
        assert_eq!(
            window.find(part::CONTENT).bounds().size.width,
            viewport.width
        );
        assert_eq!(
            window.find(part::NAVIGATION_TOGGLE).label(),
            Some("Hide navigation")
        );
    });

    on(cx, window, |window, cx| window.press("escape", cx));
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert!(!is_navigation_shown(window, cx));
        assert!(window.try_find("nav").is_none());
    });
}

#[gpui_kit::test]
fn a_wide_window_keeps_the_navigation_beside_the_page_and_the_toggle_hides_it(
    cx: &mut TestAppContext,
) {
    let viewport = size(px(1280.), px(600.));
    let window = mount_folding(cx, viewport);
    on(cx, window, |window, cx| {
        assert!(!is_navigation_folded(window, cx));
        assert!(is_navigation_shown(window, cx));
        assert_eq!(
            window.find(part::NAVIGATION).bounds().size.width,
            NAVIGATION_WIDTH
        );
        assert_eq!(region_width(window, cx), viewport.width - NAVIGATION_WIDTH);
    });

    on(cx, window, |window, cx| {
        window.click(part::NAVIGATION_TOGGLE, cx)
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert!(!is_navigation_shown(window, cx));
        assert!(window.try_find(part::NAVIGATION).is_none());
        assert!(window.try_find(drawer::part::SURFACE).is_none());
        assert_eq!(region_width(window, cx), viewport.width);
        assert_eq!(
            window.find(part::NAVIGATION_TOGGLE).label(),
            Some("Show navigation")
        );
    });

    on(cx, window, |window, cx| {
        window.click(part::NAVIGATION_TOGGLE, cx)
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert!(is_navigation_shown(window, cx));
        assert_eq!(region_width(window, cx), viewport.width - NAVIGATION_WIDTH);
    });
}

#[gpui_kit::test]
fn a_translucent_title_bar_tints_the_backdrop_and_is_solid_in_high_contrast(
    cx: &mut TestAppContext,
) {
    let viewport = size(px(1024.), px(600.));
    let bar_height = |window: &Window| TitleBar::content_bounds(window).top();

    // Both `AppFrame::translucent_title_bar(true)` and a bar with
    // `TitleBar::translucent(true)` tint the bar in Light and Dark and stay
    // solid in High Contrast.
    for via_frame in [true, false] {
        cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
        let window = mount(cx, viewport, move |_, _| {
            let mut bar = TitleBar::new().tall().title("Planner");
            if !via_frame {
                bar = bar.translucent(true);
            }
            let mut frame = AppFrame::new()
                .title_bar(bar)
                .navigation(div().id("nav").test_support().size_full())
                .page(Page::new("page").title("Tasks"));
            if via_frame {
                frame = frame.translucent_title_bar(true);
            }
            frame.into_any_element()
        });

        for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
            cx.update(|cx| FluentTheme::change(appearance, cx));
            on(cx, window, |window, cx| window.render_frame(cx));
            on(cx, window, |window, cx| {
                let base = cx.fluent().colors.neutral_background_4;
                let bar = bar_height(window);
                let boxes = painted_boxes(window);
                // The bar is a tint of the base layer, and nothing solid in
                // the base layer's colour lies under it.
                assert!(
                    boxes.iter().any(|painted| {
                        painted.bounds.top() == px(0.)
                            && painted.bounds.size.height == bar
                            && painted.has_background(base.opacity(0.8))
                    }),
                    "expected translucent bar in {appearance:?} via_frame={via_frame}"
                );
                assert!(
                    !boxes.iter().any(|painted| {
                        painted.bounds.top() == px(0.) && painted.has_background(base)
                    }),
                    "solid backing must not lie behind translucent bar in {appearance:?} via_frame={via_frame}"
                );
                // Under the bar the window is solid.
                assert!(boxes.iter().any(|painted| {
                    painted.bounds.top() == bar
                        && painted.bounds.size.width == viewport.width
                        && painted.has_background(base)
                }));
            });
        }

        cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
        on(cx, window, |window, cx| window.render_frame(cx));
        on(cx, window, |window, cx| {
            let base = cx.fluent().colors.neutral_background_4;
            let bar = bar_height(window);
            let boxes = painted_boxes(window);
            // Check the bar itself (exact bar height), not only the solid
            // frame behind it.
            assert!(
                boxes.iter().any(|painted| {
                    painted.bounds.top() == px(0.)
                        && painted.bounds.size.height == bar
                        && painted.has_background(base)
                }),
                "bar itself must paint solid base in HighContrast via_frame={via_frame}"
            );
            assert!(
                !boxes.iter().any(|painted| {
                    painted.bounds.top() == px(0.)
                        && painted.bounds.size.height == bar
                        && painted.has_background(base.opacity(0.8))
                }),
                "bar must not paint a translucent tint in HighContrast via_frame={via_frame}"
            );
        });
    }

    // With translucency off, the bar paints solid in every appearance.
    let window = mount(cx, viewport, |_, _| {
        AppFrame::new()
            .title_bar(TitleBar::new().tall().title("Planner").translucent(true))
            .translucent_title_bar(false)
            .navigation(div().id("nav").test_support().size_full())
            .page(Page::new("page").title("Tasks"))
            .into_any_element()
    });
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        on(cx, window, |window, cx| window.render_frame(cx));
        on(cx, window, |window, cx| {
            let base = cx.fluent().colors.neutral_background_4;
            let bar = bar_height(window);
            let boxes = painted_boxes(window);
            assert!(boxes.iter().any(|painted| {
                painted.bounds.top() == px(0.)
                    && painted.bounds.size.height == bar
                    && painted.has_background(base)
            }));
            assert!(!boxes.iter().any(|painted| {
                painted.bounds.top() == px(0.)
                    && painted.bounds.size.height == bar
                    && painted.has_background(base.opacity(0.8))
            }));
        });
    }
}

#[gpui_kit::test]
fn a_page_title_takes_the_role_it_is_given(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(1024.), px(600.)), |_, _| {
        Page::new("page")
            .title("Button")
            .title_role(TextRole::Title2)
            .into_any_element()
    });
    on(cx, window, |window, cx| {
        let line = TextRole::Title2.token(cx.fluent()).line_height;
        assert_eq!(window.find(part::PAGE_TITLE).bounds().size.height, line);
    });
}

#[gpui_kit::test]
fn rtl_mirrors_app_frame_navigation_side_panel_and_folded_drawer(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    let measure_wide = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| LayoutDirection::set_global(dir, cx));
        let window = mount(cx, size(px(1280.), px(800.)), |_, _| {
            let panel_width = px(320.);
            AppFrame::new()
                .title_bar(TitleBar::new().title("Workspace"))
                .navigation(div().id("nav").test_support().size_full())
                .page(Page::new("page").title("Tasks"))
                .side_panel(div().id("panel").test_support().flex_none().w(panel_width))
                .side_panel_width(panel_width)
                .into_any_element()
        });
        on(cx, window, |window, _| {
            (
                window.find(part::NAVIGATION).bounds(),
                window.find(part::PAGE).bounds(),
                window.find(part::CONTENT).bounds(),
                window.find("panel").bounds(),
            )
        })
    };

    let (ltr_nav, ltr_page, ltr_content, ltr_panel) = measure_wide(cx, LayoutDirection::Ltr);
    let (rtl_nav, rtl_page, rtl_content, rtl_panel) = measure_wide(cx, LayoutDirection::Rtl);

    assert_eq!(ltr_nav.right(), ltr_page.left());
    assert_eq!(ltr_content.right(), ltr_panel.left());
    assert_eq!(
        rtl_page.right(),
        rtl_nav.left(),
        "AppFrame navigation pane should move to the right edge in RTL"
    );
    assert_eq!(
        rtl_panel.right(),
        rtl_content.left(),
        "AppFrame trailing side panel should move to the left edge in RTL"
    );

    // Folded navigation drawer opens from the right edge in RTL.
    let measure_drawer = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| {
            LayoutDirection::set_global(dir, cx);
            cx.set_reduce_motion(true);
        });
        let window = mount_folding(cx, size(px(800.), px(600.)));
        on(cx, window, |window, cx| {
            window.click(part::NAVIGATION_TOGGLE, cx)
        });
        on(cx, window, |window, cx| window.render_frame(cx));
        on(cx, window, |window, _| {
            window.find(drawer::part::SURFACE).bounds()
        })
    };
    let ltr_drawer = measure_drawer(cx, LayoutDirection::Ltr);
    let rtl_drawer = measure_drawer(cx, LayoutDirection::Rtl);
    assert_eq!(ltr_drawer.left(), px(0.));
    assert_eq!(
        rtl_drawer.right(),
        px(800.),
        "AppFrame folded navigation drawer should open on the right edge in RTL"
    );

    cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));
}

#[gpui_kit::test]
fn rtl_mirrors_page_header_margins_reading_column_section_and_grid(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    // 1024px XLarge page: leading_margin = 24px, trailing_margin = 32px (8px remainder).
    let measure_page = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| LayoutDirection::set_global(dir, cx));
        let window = mount(cx, size(px(1024.), px(800.)), |_, _| {
            Page::new("page")
                .media(div().id("page-media").test_support().size(px(24.)))
                .title("Projects")
                .action(div().id("act-first").test_support().w(px(64.)).h(px(32.)))
                .action(div().id("act-second").test_support().w(px(64.)).h(px(32.)))
                .child(
                    Section::new("Active")
                        .with_id("active-section")
                        .child(Grid::new("grid").items(quarter(), (0..4).map(|n| card(n, 1)))),
                )
                .child(Grid::new("partial").item(Span::new(4), card(10, 1)))
                .into_any_element()
        });
        on(cx, window, |window, _| {
            let page = window.find("page").bounds();
            let header = window.find(part::PAGE_HEADER).bounds();
            let media = window.find("page-media").bounds();
            let title = window.find(part::PAGE_TITLE).bounds();
            let actions = window.find(part::PAGE_ACTIONS).bounds();
            let act0 = window.find("act-first").bounds();
            let act1 = window.find("act-second").bounds();
            let grid_cells = cells(window, "grid", 4);
            let partial0 = window.within("partial").find(cell(0)).bounds();
            (
                page, header, media, title, actions, act0, act1, grid_cells, partial0,
            )
        })
    };

    let (
        ltr_page,
        ltr_header,
        ltr_media,
        ltr_title,
        ltr_actions,
        ltr_act0,
        ltr_act1,
        ltr_cells,
        ltr_partial,
    ) = measure_page(cx, LayoutDirection::Ltr);
    let (
        rtl_page,
        rtl_header,
        rtl_media,
        rtl_title,
        rtl_actions,
        rtl_act0,
        rtl_act1,
        rtl_cells,
        rtl_partial,
    ) = measure_page(cx, LayoutDirection::Rtl);

    let lines = GridLines::new(SizeClass::XLarge, px(1024.));

    // Header: media + title on right, actions on left, actions reversed.
    assert!(ltr_media.right() <= ltr_title.left());
    assert!(ltr_title.right() <= ltr_actions.left());
    assert!(ltr_act0.right() <= ltr_act1.left());
    assert!(
        rtl_title.right() <= rtl_media.left(),
        "Page header media should sit to the right of the title in RTL"
    );
    assert!(
        rtl_actions.right() <= rtl_title.left(),
        "Page header actions should move to the left edge in RTL"
    );
    assert!(
        rtl_act1.right() <= rtl_act0.left(),
        "Page header action buttons should run right-to-left in RTL"
    );

    // Leading/trailing margins swap (24px on right, 32px remainder on left in RTL).
    assert_eq!(ltr_header.left() - ltr_page.left(), lines.leading_margin());
    assert_eq!(
        ltr_page.right() - ltr_header.right(),
        lines.trailing_margin()
    );
    assert_eq!(
        rtl_page.right() - rtl_header.right(),
        lines.leading_margin(),
        "Page leading margin should sit on the right edge in RTL"
    );
    assert_eq!(
        rtl_header.left() - rtl_page.left(),
        lines.trailing_margin(),
        "Page trailing margin should sit on the left edge in RTL"
    );

    // Grid cells flow right-to-left, and a partial row anchors to the right edge.
    assert!(ltr_cells[0].right() < ltr_cells[1].left());
    assert!(ltr_cells[2].right() < ltr_cells[3].left());
    assert!(
        rtl_cells[1].right() < rtl_cells[0].left()
            && rtl_cells[2].right() < rtl_cells[1].left()
            && rtl_cells[3].right() < rtl_cells[2].left(),
        "Grid cells should flow right-to-left in RTL"
    );
    assert!(ltr_partial.left() - ltr_page.left() < ltr_page.right() - ltr_partial.right());
    assert!(
        rtl_page.right() - rtl_partial.right() < rtl_partial.left() - rtl_page.left(),
        "A partial Grid row should anchor to the right edge in RTL"
    );

    // Reading-width page aligns to the right (start) edge in RTL.
    let measure_reading = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| LayoutDirection::set_global(dir, cx));
        let window = mount(cx, size(px(1600.), px(600.)), |_, _| {
            Page::new("reading")
                .title("Settings")
                .reading()
                .child(Grid::new("grid").item(Span::FULL, card(0, 1)))
                .into_any_element()
        });
        on(cx, window, |window, _| {
            (
                window.find("reading").bounds(),
                window.within("grid").find(cell(0)).bounds(),
            )
        })
    };
    let (ltr_rpage, ltr_rcell) = measure_reading(cx, LayoutDirection::Ltr);
    let (rtl_rpage, rtl_rcell) = measure_reading(cx, LayoutDirection::Rtl);
    assert!(ltr_rcell.left() - ltr_rpage.left() < ltr_rpage.right() - ltr_rcell.right());
    assert!(
        rtl_rpage.right() - rtl_rcell.right() < rtl_rcell.left() - rtl_rpage.left(),
        "A reading-width Page should anchor to the right edge in RTL"
    );

    cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));
}

#[gpui_kit::test]
fn a_page_that_scrolls_draws_the_fluent_scrollbar(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(800.), px(300.)), |_, _| {
        Page::new("page")
            .child(div().h(px(1200.)))
            .into_any_element()
    });
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let page = window.find("page").bounds();
        assert!(common::scrollbar_thumb(window, page, cx).is_some());
    });
}
