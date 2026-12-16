//! Shared benchmark scenarios and `PhaseTimerPlugin` used identically by both
//! the headless (`render`) and on-screen Metal (`onscreen`) suites.

use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::rc::Rc;
use std::time::Instant;

use fluent_gallery::brand::Brand;
use fluent_gallery::pages::{self, Page};
use fluent_gallery::shell::Gallery;
use fluent_planner::app::Planner;
use gpui_fluent_ui::assets::{Assets, FluentIcon, IconName, IconSize, IconStyle};
use gpui_fluent_ui::base::{Root, RootPlugin, h_flex};
use gpui_fluent_ui::component::virtual_list::{ScrollStrategy, ScrollbarMode};
use gpui_fluent_ui::component::{
    Button, ContextMenu, DataGrid, DataGridCell, DataGridColumn, DataGridState, List, ListRow,
    ListSelectionMode, ListState, Menu, MenuItem, MenuList, Text, Tree, TreeItem, TreeState,
    VirtualList, VirtualListScrollHandle,
};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, AssetSource as _, Context, Element, ElementId,
    Empty, Entity, GlobalElementId, InspectorElementId, InteractiveElement as _, IntoElement,
    LayoutId, ParentElement as _, Pixels, Render, SharedString, Size, Styled as _, Window, div, px,
    size,
};
use planner_core::{Date, Storage};

use crate::alloc::{self, AllocSnapshot};

/// Default viewport shared by headless and on-screen runs.
pub const VIEWPORT: Size<Pixels> = size(px(1280.), px(800.));

/// Deterministic scroll targets cycled during data-heavy benchmarks.
pub const SCROLL_TARGETS: &[usize] = &[
    1_000, 2_500, 5_000, 7_500, 9_000, 3_300, 6_600, 1_500, 8_200, 4_400,
];

pub const DATA_ITEM_COUNT: usize = 10_000;
pub const GRID_COLS: usize = 10;
pub const MENU_ROWS: usize = 40;
pub const MENU_ARROW_STEPS: usize = 15;
pub const MENU_HOVER_STEPS: usize = 12;

// ---------------------------------------------------------------------------
// PhaseTimerPlugin: instruments request_layout, prepaint, and paint inside
// both GPUI's TestAppContext and real Metal windows without modifying any
// library crate or adding a Taffy layout node.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct PhaseTiming {
    pub rl_start: Option<Instant>,
    pub rl_end: Option<Instant>,
    pub pp_start: Option<Instant>,
    pub pp_end: Option<Instant>,
    pub pt_start: Option<Instant>,
    pub pt_end: Option<Instant>,
    pub alloc_rl_start: AllocSnapshot,
    pub alloc_pt_end: AllocSnapshot,
}

impl PhaseTiming {
    pub fn request_layout_us(&self) -> f64 {
        match (self.rl_start, self.rl_end) {
            (Some(a), Some(b)) => b.duration_since(a).as_secs_f64() * 1_000_000.0,
            _ => 0.0,
        }
    }

    pub fn prepaint_us(&self, draw_end: Option<Instant>) -> f64 {
        match (self.rl_end, self.pt_start) {
            (Some(a), Some(b)) => b.duration_since(a).as_secs_f64() * 1_000_000.0,
            (Some(a), None) => draw_end
                .map(|b| b.duration_since(a).as_secs_f64() * 1_000_000.0)
                .unwrap_or(0.0),
            _ => 0.0,
        }
    }

    pub fn paint_us(&self, draw_end: Option<Instant>) -> f64 {
        match (self.pt_start, draw_end.or(self.pt_end)) {
            (Some(a), Some(b)) => b.duration_since(a).as_secs_f64() * 1_000_000.0,
            _ => 0.0,
        }
    }
}

thread_local! {
    static LAST_PHASE: RefCell<PhaseTiming> = RefCell::new(PhaseTiming::default());
}

pub fn reset_phase_timing() {
    LAST_PHASE.with(|cell| *cell.borrow_mut() = PhaseTiming::default());
}

pub fn take_phase_timing() -> PhaseTiming {
    LAST_PHASE.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

pub struct PhaseTimerPlugin;

impl Render for PhaseTimerPlugin {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl RootPlugin for PhaseTimerPlugin {
    fn decorate(
        &self,
        surface: AnyElement,
        _: &Root,
        _: &mut Window,
        _: &mut App,
    ) -> impl IntoElement {
        PhaseTimerElement(surface)
    }

    fn has_open_layers(&self, _: &App) -> bool {
        false
    }
}

struct PhaseTimerElement(AnyElement);

impl Element for PhaseTimerElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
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
        let alloc_before = alloc::snapshot();
        let start = Instant::now();
        let layout_id = self.0.request_layout(window, cx);
        let end = Instant::now();
        LAST_PHASE.with(|cell| {
            let mut rec = cell.borrow_mut();
            rec.rl_start = Some(start);
            rec.rl_end = Some(end);
            rec.alloc_rl_start = alloc_before;
        });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: gpui_fluent_ui::Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let start = Instant::now();
        self.0.prepaint(window, cx);
        let end = Instant::now();
        LAST_PHASE.with(|cell| {
            let mut rec = cell.borrow_mut();
            rec.pp_start = Some(start);
            rec.pp_end = Some(end);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: gpui_fluent_ui::Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let start = Instant::now();
        self.0.paint(window, cx);
        let end = Instant::now();
        let alloc_after = alloc::snapshot();
        LAST_PHASE.with(|cell| {
            let mut rec = cell.borrow_mut();
            rec.pt_start = Some(start);
            rec.pt_end = Some(end);
            rec.alloc_pt_end = alloc_after;
        });
    }
}

pub fn register_phase_timer(cx: &mut App) {
    Root::register_plugin(cx, |_, _| PhaseTimerPlugin);
}

// ---------------------------------------------------------------------------
// 1. StageView: swaps any active AnyView inside one window (used by on-screen
//    runner to cycle through scenarios cleanly in one Metal window).
// ---------------------------------------------------------------------------

pub struct StageView {
    content: AnyView,
}

impl StageView {
    pub fn new(content: AnyView) -> Self {
        Self { content }
    }

    pub fn set_content(&mut self, content: AnyView, cx: &mut Context<Self>) {
        self.content = content;
        cx.notify();
    }
}

impl Render for StageView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.content.clone())
    }
}

// ---------------------------------------------------------------------------
// 2. Data-heavy views: List 10k, VirtualList 10k, DataGrid 10k x 10, Tree 10k
// ---------------------------------------------------------------------------

pub struct List10kView {
    state: Entity<ListState>,
}

impl List10kView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let rows: Vec<ListRow> = (0..DATA_ITEM_COUNT)
            .map(|ix| ListRow::new(format!("row-{ix}"), format!("Item {ix} — Fluent list row")))
            .collect();
        let state = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::Single)
                .with_rows(rows)
        });
        Self { state }
    }

    pub fn scroll_to_step(&self, step: usize, cx: &App) {
        let target = SCROLL_TARGETS[step % SCROLL_TARGETS.len()];
        self.state.read(cx).scroll_to(target);
    }
}

impl Render for List10kView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(16.)).child(
            List::new("bench/list-10k", &self.state)
                .virtualized(px(32.))
                .w(px(480.))
                .h(px(640.)),
        )
    }
}

pub struct VirtualList10kView {
    sizes: Rc<Vec<Size<Pixels>>>,
    scroll: VirtualListScrollHandle,
}

impl VirtualList10kView {
    pub fn new() -> Self {
        Self {
            sizes: Rc::new(vec![size(px(480.), px(32.)); DATA_ITEM_COUNT]),
            scroll: VirtualListScrollHandle::new(),
        }
    }

    pub fn scroll_to_step(&self, step: usize) {
        let target = SCROLL_TARGETS[step % SCROLL_TARGETS.len()];
        self.scroll.scroll_to_item(target, ScrollStrategy::Top);
    }
}

impl Render for VirtualList10kView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = VirtualList::vertical(
            "bench/vlist-10k",
            cx.entity(),
            self.sizes.clone(),
            &self.scroll,
            |_, range, _, cx| {
                let theme = cx.fluent();
                let border = theme.colors.neutral_stroke_3;
                range
                    .map(|ix| {
                        h_flex()
                            .id(ElementId::NamedInteger("bench/vrow".into(), ix as u64))
                            .size_full()
                            .px(px(12.))
                            .border_b(px(1.))
                            .border_color(border)
                            .child(Text::new(format!("Virtual row {ix}")))
                            .into_any_element()
                    })
                    .collect()
            },
        )
        .scrollbar_mode(ScrollbarMode::Always);

        div()
            .size_full()
            .p(px(16.))
            .child(div().w(px(480.)).h(px(640.)).child(list))
    }
}

pub struct DataGrid10kView {
    state: Entity<DataGridState>,
    columns: Rc<Vec<DataGridColumn>>,
    cells: Rc<Vec<SharedString>>,
}

impl DataGrid10kView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.new(DataGridState::new);
        let columns: Vec<DataGridColumn> = (0..GRID_COLS)
            .map(|c| DataGridColumn::new(format!("col-{c}"), format!("Column {c}")))
            .collect();
        // Pre-bake a pool of cell strings so benchmark measures DataGrid rather
        // than test-harness String formatting.
        let cells: Vec<SharedString> = (0..1024)
            .map(|i| SharedString::from(format!("Cell value #{i}")))
            .collect();
        Self {
            state,
            columns: Rc::new(columns),
            cells: Rc::new(cells),
        }
    }

    pub fn scroll_to_step(&self, step: usize, cx: &App) {
        let target = SCROLL_TARGETS[step % SCROLL_TARGETS.len()];
        self.state.read(cx).scroll_to_row(target);
    }
}

impl Render for DataGrid10kView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let cells = self.cells.clone();
        let columns: Vec<DataGridColumn> = (0..GRID_COLS)
            .map(|c| DataGridColumn::new(format!("col-{c}"), format!("Column {c}")))
            .collect();
        let _ = &self.columns;
        div().size_full().p(px(16.)).child(
            DataGrid::new("bench/datagrid-10k", &self.state)
                .columns(columns)
                .row_count(DATA_ITEM_COUNT)
                .cell(move |cell: DataGridCell, _, _| {
                    let ix = (cell.row() * GRID_COLS + cell.column()) % cells.len();
                    cell.layout(cells[ix].clone())
                })
                .w(px(1200.))
                .h(px(640.)),
        )
    }
}

pub struct Tree10kView {
    state: Entity<TreeState>,
}

impl Tree10kView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // 100 roots * (1 root + 9 sub-branches * (1 sub + 10 leaves)) = 10,000 nodes, all expanded.
        let mut items = Vec::with_capacity(100);
        for r in 0..100 {
            let mut root_item =
                TreeItem::new(format!("r-{r}"), format!("Group {r}")).expanded(true);
            for b in 0..9 {
                let mut branch = TreeItem::new(format!("r-{r}/b-{b}"), format!("Subgroup {r}.{b}"))
                    .expanded(true);
                for l in 0..10 {
                    branch = branch.child(TreeItem::new(
                        format!("r-{r}/b-{b}/l-{l}"),
                        format!("Node {r}.{b}.{l}"),
                    ));
                }
                root_item = root_item.child(branch);
            }
            items.push(root_item);
        }
        let state = cx.new(|cx| TreeState::new(cx).with_items(items, cx));
        Self { state }
    }

    pub fn scroll_to_step(&self, step: usize, cx: &App) {
        let target = SCROLL_TARGETS[step % SCROLL_TARGETS.len()];
        self.state.read(cx).scroll_to(target);
    }
}

impl Render for Tree10kView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(16.)).child(
            Tree::new("bench/tree-10k", &self.state)
                .virtualized(px(32.))
                .w(px(480.))
                .h(px(640.)),
        )
    }
}

// ---------------------------------------------------------------------------
// 3. Menu & ContextMenu 40-row stepping
// ---------------------------------------------------------------------------

/// Unrelated sibling panel in the same window. Its `render_count` increments
/// only when GPUI repaints the whole window (e.g. via `Window::focus` calling
/// `window.refresh()`).
pub struct SiblingPanel {
    render_count: Rc<Cell<usize>>,
}

impl SiblingPanel {
    pub fn new(render_count: Rc<Cell<usize>>) -> Self {
        Self { render_count }
    }
}

impl Render for SiblingPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.render_count.set(self.render_count.get() + 1);
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .p(px(12.))
            .w(px(760.))
            .children((0..40).map(|ix| {
                Button::new(format!("bench/sibling-btn-{ix}")).label(format!("Panel {ix}"))
            }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    Menu,
    ContextMenu,
}

pub struct MenuStepHost {
    kind: MenuKind,
    sibling: Entity<SiblingPanel>,
    pub sibling_renders: Rc<Cell<usize>>,
}

impl MenuStepHost {
    pub fn new(kind: MenuKind, cx: &mut Context<Self>) -> Self {
        let sibling_renders = Rc::new(Cell::new(0));
        let sibling = cx.new(|_| SiblingPanel::new(sibling_renders.clone()));
        Self {
            kind,
            sibling,
            sibling_renders,
        }
    }

    pub fn reset_sibling_renders(&self) {
        self.sibling_renders.set(0);
    }

    pub fn sibling_renders(&self) -> usize {
        self.sibling_renders.get()
    }
}

pub fn bench_menu_item_id(ix: usize) -> String {
    format!("bench-menu-item-{ix}")
}

fn build_40_row_menu_list() -> MenuList {
    let mut list = MenuList::new();
    for ix in 0..MENU_ROWS {
        list = list.entry(MenuItem::new(
            bench_menu_item_id(ix),
            format!("Command item {ix:02}"),
        ));
    }
    list
}

impl Render for MenuStepHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let menu_control: AnyElement = match self.kind {
            MenuKind::Menu => Menu::new("bench-tall-menu")
                .trigger(Button::new("bench-menu-trigger").label("Open 40-row menu"))
                .list(build_40_row_menu_list())
                .into_any_element(),
            MenuKind::ContextMenu => ContextMenu::new("bench-tall-ctx-menu")
                .target(Button::new("bench-ctx-target").label("Right-click target"))
                .list(build_40_row_menu_list())
                .into_any_element(),
        };

        div()
            .flex()
            .flex_row()
            .gap(px(24.))
            .p(px(24.))
            .size_full()
            .child(div().flex_none().child(menu_control))
            .child(self.sibling.clone())
    }
}

// ---------------------------------------------------------------------------
// 4. Gallery & Planner helpers + microbenchmarks (init, icons)
// ---------------------------------------------------------------------------

pub fn all_gallery_pages() -> Vec<&'static Page> {
    pages::destinations().collect()
}

pub fn build_gallery_shell(
    page: &'static Page,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Gallery> {
    cx.new(|cx| Gallery::new(page, Brand::default(), window, cx))
}

pub fn build_planner(
    path: std::path::PathBuf,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Planner> {
    let today = Date::constant(2026, 5, 20);
    cx.new(|cx| Planner::new(Ok(Storage::at(path)), today, window, cx))
}

pub fn set_appearance(appearance: FluentAppearance, cx: &mut App) {
    FluentTheme::change(appearance, cx);
}

/// Benchmarks `Assets.load(&IconName::...path())` (bundled subset, zero decompression).
pub fn bench_icon_subset_lookup(iters: usize) -> (f64, u64, u64) {
    let iters = iters.max(1);
    let names = [
        IconName::Checkmark,
        IconName::ChevronDown,
        IconName::Search,
        IconName::Settings,
        IconName::Home,
        IconName::Folder,
        IconName::Document,
        IconName::Add,
        IconName::Dismiss,
        IconName::Warning,
    ];
    let mut total_bytes = 0usize;
    let ((elapsed, _), alloc_delta) = alloc::measure(|| {
        let start = Instant::now();
        for i in 0..iters {
            let path = names[i % names.len()].path();
            if let Ok(Some(bytes)) = Assets.load(path.as_ref()) {
                total_bytes += bytes.len();
            }
        }
        (start.elapsed(), total_bytes)
    });
    std::hint::black_box(total_bytes);
    let per_iter_us = (elapsed.as_secs_f64() * 1_000_000.0) / iters as f64;
    (
        per_iter_us,
        alloc_delta.allocs / iters as u64,
        alloc_delta.bytes / iters as u64,
    )
}

/// Benchmarks `FluentIcon::find` + `FluentIcon::svg` on distinct chunks to force
/// cold DEFLATE chunk inflation (evicting the small LRU chunk cache).
pub fn bench_all_icons_cold_decode(reps: usize) -> (Vec<f64>, u64, u64) {
    // Pick widely spaced icons across FluentIcon::ALL so each hits a distinct
    // 32 KiB compressed chunk and evicts the cache.
    let total = FluentIcon::ALL.len();
    let stride = (total / 32).max(1);
    let sample_icons: Vec<FluentIcon> = (0..32)
        .map(|i| FluentIcon::ALL[(i * stride) % total])
        .collect();

    let mut samples_us = Vec::with_capacity(reps);
    let mut last_allocs = 0u64;
    let mut last_bytes = 0u64;
    for r in 0..reps {
        let icon = sample_icons[r % sample_icons.len()];
        let name = icon.name();
        let sz = icon.size();
        let st = icon.style();
        let ((elapsed, len), delta) = alloc::measure(|| {
            let start = Instant::now();
            let found = FluentIcon::find(name, sz, st).unwrap_or(icon);
            let svg = found.svg();
            (start.elapsed(), svg.len())
        });
        std::hint::black_box(len);
        samples_us.push(elapsed.as_secs_f64() * 1_000_000.0);
        last_allocs = delta.allocs;
        last_bytes = delta.bytes;
    }
    (samples_us, last_allocs, last_bytes)
}

/// Benchmarks `FluentIcon::svg` on a warm cached chunk.
pub fn bench_all_icons_warm_decode(reps: usize) -> (Vec<f64>, u64, u64) {
    let icon = FluentIcon::find("people_team", IconSize::Size20, IconStyle::Regular)
        .unwrap_or(FluentIcon::ALL[0]);
    // Warm up the chunk cache.
    std::hint::black_box(icon.svg());

    let mut samples_us = Vec::with_capacity(reps);
    let mut last_allocs = 0u64;
    let mut last_bytes = 0u64;
    for _ in 0..reps {
        let ((elapsed, len), delta) = alloc::measure(|| {
            let start = Instant::now();
            let svg = icon.svg();
            (start.elapsed(), svg.len())
        });
        std::hint::black_box(len);
        samples_us.push(elapsed.as_secs_f64() * 1_000_000.0);
        last_allocs = delta.allocs;
        last_bytes = delta.bytes;
    }
    (samples_us, last_allocs, last_bytes)
}
