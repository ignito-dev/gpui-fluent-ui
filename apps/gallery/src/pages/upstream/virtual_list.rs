//! The Virtual list page: a hundred thousand rows, rows of different
//! heights, and a row of columns, each under the Fluent scrollbar.

use std::rc::Rc;

use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::virtual_list::{ScrollStrategy, ScrollbarMode};
use gpui_fluent_ui::component::{Button, Text, TextRole, VirtualList, VirtualListScrollHandle};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, Div, ElementId, InteractiveElement as _,
    IntoElement, ParentElement, Pixels, Render, Role, ScrollHandle, SharedString, Size,
    StatefulInteractiveElement as _, Styled, Window, div, size,
};

use crate::example;
use crate::layout;
use crate::layout::upstream::{
    HORIZONTAL_LIST_HEIGHT, HORIZONTAL_LIST_WIDTH, LIST_BOX_HEIGHT, LIST_BOX_WIDTH,
    LIST_COLUMN_WIDTH as COLUMN_WIDTH, LIST_ROW_HEIGHT as ROW_HEIGHT,
};
use crate::pages::Page;
use crate::specimen;

pub static PAGE: Page = Page::upstream("virtual-list", "Virtual list", |_, cx| {
    cx.new(|_| VirtualListPage::new()).into()
});

/// The element ids a test or a picture drives the page by.
pub mod id {
    /// The list of a hundred thousand rows.
    pub const ROWS: &str = "virtual-list/rows";
    /// The list whose rows have different heights.
    pub const VARIED: &str = "virtual-list/varied";
    /// The list of columns.
    pub const COLUMNS: &str = "virtual-list/columns";
    /// Scrolls the long list to its middle row.
    pub const TO_MIDDLE: &str = "virtual-list/to-middle";
    /// Scrolls the long list to its last row.
    pub const TO_END: &str = "virtual-list/to-end";
    /// Scrolls the long list back to its first row.
    pub const TO_START: &str = "virtual-list/to-start";
}

/// How many rows the long list holds.
pub const ROW_COUNT: usize = 100_000;
/// How many columns the horizontal list holds.
const COLUMN_COUNT: usize = 2_000;
/// How many rows the list of different heights holds.
const VARIED_COUNT: usize = 5_000;

/// The id of row `ix` of the list `list`.
pub fn row_id(list: &'static str, ix: usize) -> ElementId {
    ElementId::NamedInteger(list.into(), ix as u64)
}

/// What the page keeps: the size of every item of each list, and where each
/// list is scrolled to. The rows themselves are built from their index while
/// the list draws, and only the ones in view.
struct VirtualListPage {
    /// Where the page is scrolled to.
    page: ScrollHandle,
    rows: Rc<Vec<Size<Pixels>>>,
    rows_scroll: VirtualListScrollHandle,
    varied: Rc<Vec<Size<Pixels>>>,
    varied_scroll: VirtualListScrollHandle,
    columns: Rc<Vec<Size<Pixels>>>,
    columns_scroll: VirtualListScrollHandle,
    #[cfg(feature = "bench-hooks")]
    bench_scroll: Option<BenchScrollState>,
}

#[cfg(feature = "bench-hooks")]
struct BenchScrollState {
    warmup_left: usize,
    steps_remaining: usize,
    current_row: usize,
    last_frame: Option<std::time::Instant>,
}

/// How many lines of text row `ix` of the varied list holds: one, two or
/// three, in a pattern with no period short enough to read as one.
fn lines(ix: usize) -> usize {
    1 + (ix * 7 + ix / 3) % 3
}

impl VirtualListPage {
    fn new() -> Self {
        // The line height of the secondary text under a varied row's title.
        const LINE: Pixels = Space::L.pixels();
        Self {
            page: ScrollHandle::new(),
            rows: Rc::new(vec![size(Pixels::ZERO, ROW_HEIGHT); ROW_COUNT]),
            rows_scroll: VirtualListScrollHandle::new(),
            varied: Rc::new(
                (0..VARIED_COUNT)
                    .map(|ix| size(Pixels::ZERO, ROW_HEIGHT + LINE * (lines(ix) - 1) as f32))
                    .collect(),
            ),
            varied_scroll: VirtualListScrollHandle::new(),
            columns: Rc::new(vec![size(COLUMN_WIDTH, Pixels::ZERO); COLUMN_COUNT]),
            columns_scroll: VirtualListScrollHandle::new(),
            #[cfg(feature = "bench-hooks")]
            bench_scroll: std::env::var("FLUENT_BENCH_SCROLL_LIST").ok().map(|raw| {
                let steps = raw.trim().parse::<usize>().unwrap_or(60).max(1);
                BenchScrollState {
                    warmup_left: 2,
                    steps_remaining: steps,
                    current_row: 0,
                    last_frame: None,
                }
            }),
        }
    }

    /// One row: its number, then what it holds.
    fn row(list: &'static str, ix: usize, detail: Option<SharedString>, cx: &App) -> AnyElement {
        let theme = cx.fluent();
        let hover = theme.colors.subtle_background_hover;
        // What a screen reader is told of the row: the text it draws, which
        // is presentational so that it is not read a second time.
        let name = match &detail {
            Some(detail) => format!("Row {}, {}", ix + 1, detail.replace('\n', ", ")),
            None => format!("Row {}", ix + 1),
        };
        h_flex()
            .id(row_id(list, ix))
            .test_support()
            .role(Role::ListItem)
            .aria_label(name)
            // Counted from 0; the list says how many there are.
            .aria_position_in_set(ix)
            .size_full()
            .items_start()
            .gap(theme.spacing.horizontal.m)
            .px(theme.spacing.horizontal.m)
            .py(theme.spacing.vertical.s)
            .border_b(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_3)
            .hover(move |row| row.bg(hover))
            .child(
                div().flex_none().w(layout::LABEL_LANE_WIDTH).child(
                    Text::new(format!("{}", ix + 1))
                        .presentational(true)
                        .with_role(TextRole::Body1)
                        .tertiary(),
                ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Text::new(format!("Row {}", ix + 1))
                            .presentational(true)
                            .with_role(TextRole::Body1),
                    )
                    .children(detail.map(|detail| {
                        Text::new(detail)
                            .presentational(true)
                            .with_role(TextRole::Caption1)
                            .secondary()
                    })),
            )
            .into_any_element()
    }

    /// The box a list is shown in: a card's surface and stroke.
    fn list_box(cx: &App) -> Div {
        let theme = cx.fluent();
        div()
            .flex_none()
            .overflow_hidden()
            .rounded(theme.radius.medium)
            .border(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_1)
            .bg(theme.colors.neutral_background_1)
    }

    fn render_rows(&self, cx: &mut Context<Self>) -> Div {
        let list = VirtualList::vertical(
            id::ROWS,
            cx.entity(),
            self.rows.clone(),
            &self.rows_scroll,
            |_, range, _, cx| {
                range
                    .map(|ix| Self::row(id::ROWS, ix, None, cx))
                    .collect::<Vec<_>>()
            },
        )
        .scrollbar_mode(ScrollbarMode::Always)
        .accessibility_label("A hundred thousand rows");

        let scroll_to = |id: &'static str, label: &'static str, ix: usize, cx: &Context<Self>| {
            Button::new(id)
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.rows_scroll.scroll_to_item(ix, ScrollStrategy::Center);
                    cx.notify();
                }))
        };
        v_flex()
            .gap(Space::M)
            .child(
                h_flex()
                    .gap(Space::S)
                    .child(scroll_to(id::TO_START, "First row", 0, cx))
                    .child(scroll_to(
                        id::TO_MIDDLE,
                        "Row 50,000",
                        ROW_COUNT / 2 - 1,
                        cx,
                    ))
                    .child(scroll_to(id::TO_END, "Last row", ROW_COUNT - 1, cx)),
            )
            .child(
                Self::list_box(cx)
                    .w(LIST_BOX_WIDTH)
                    .h(LIST_BOX_HEIGHT)
                    .child(list),
            )
    }

    fn render_varied(&self, cx: &mut Context<Self>) -> Div {
        let list = VirtualList::vertical(
            id::VARIED,
            cx.entity(),
            self.varied.clone(),
            &self.varied_scroll,
            |_, range, _, cx| {
                range
                    .map(|ix| {
                        let detail = (1..lines(ix))
                            .map(|line| format!("Line {} of its detail", line))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let detail = (!detail.is_empty()).then(|| detail.into());
                        Self::row(id::VARIED, ix, detail, cx)
                    })
                    .collect::<Vec<_>>()
            },
        )
        .scrollbar_mode(ScrollbarMode::Always)
        .accessibility_label("Rows of different heights");
        Self::list_box(cx)
            .w(LIST_BOX_WIDTH)
            .h(LIST_BOX_HEIGHT)
            .child(list)
    }

    fn render_columns(&self, cx: &mut Context<Self>) -> Div {
        let list = VirtualList::horizontal(
            id::COLUMNS,
            cx.entity(),
            self.columns.clone(),
            &self.columns_scroll,
            |_, range, _, cx| {
                let theme = cx.fluent();
                range
                    .map(|ix| {
                        v_flex()
                            .id(row_id(id::COLUMNS, ix))
                            .test_support()
                            .role(Role::ListItem)
                            .aria_label(format!("Column {}", ix + 1))
                            .aria_position_in_set(ix)
                            .size_full()
                            .justify_center()
                            .items_center()
                            .border_r(theme.stroke.thin)
                            .border_color(theme.colors.neutral_stroke_3)
                            .child(
                                Text::new(format!("{}", ix + 1))
                                    .presentational(true)
                                    .with_role(TextRole::Subtitle2),
                            )
                            .child(
                                Text::new("Column")
                                    .presentational(true)
                                    .with_role(TextRole::Caption1)
                                    .secondary(),
                            )
                    })
                    .collect::<Vec<_>>()
            },
        )
        .scrollbar_mode(ScrollbarMode::Always)
        .accessibility_label("Two thousand columns");
        // 28rem wide, and a row's two lines and the scrollbar tall.
        Self::list_box(cx)
            .w(HORIZONTAL_LIST_WIDTH)
            .h(HORIZONTAL_LIST_HEIGHT)
            .child(list)
    }
}

impl Render for VirtualListPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "bench-hooks")]
        if let Some(state) = self.bench_scroll.as_mut() {
            let now = std::time::Instant::now();
            if state.warmup_left > 0 {
                state.warmup_left -= 1;
                let entity = cx.entity().downgrade();
                window.on_next_frame(move |_, cx| {
                    let _ = entity.update(cx, |_, cx| cx.notify());
                });
            } else {
                if let Some(prev) = state.last_frame {
                    println!(
                        "BENCH_SCROLL_FRAME_US {}",
                        now.duration_since(prev).as_micros()
                    );
                }
                state.last_frame = Some(now);
                if state.steps_remaining > 0 {
                    state.steps_remaining -= 1;
                    state.current_row = (state.current_row + 37) % ROW_COUNT;
                    let target = state.current_row;
                    let entity = cx.entity().downgrade();
                    window.on_next_frame(move |_, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.rows_scroll.scroll_to_item(target, ScrollStrategy::Top);
                            cx.notify();
                        });
                    });
                } else {
                    self.bench_scroll = None;
                    cx.spawn(async move |_, cx| {
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                }
            }
        }
        let rows = specimen::section("A hundred thousand rows").child(self.render_rows(cx));
        let varied = specimen::section("Rows of different heights").child(self.render_varied(cx));
        let columns = specimen::section("Columns").child(self.render_columns(cx));

        let header = specimen::foundation_header(
            PAGE.label,
            "Render only the visible rows to keep long lists responsive.",
        );
        // The two lists of rows side by side while the page is wide enough
        // for both, so the three lists are in view together.
        let lists = row(Space::L)
            .flex_wrap()
            .items_start()
            .child(rows)
            .child(varied);
        let example =
            specimen::examples([
                example!("Fixed-height rows", virtual_list::lead(window, cx)).wide(),
            ]);
        specimen::page(
            &self.page,
            header,
            [
                lists.into_any_element(),
                columns.into_any_element(),
                example.into_any_element(),
            ],
        )
    }
}
