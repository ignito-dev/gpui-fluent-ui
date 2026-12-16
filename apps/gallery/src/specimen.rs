//! Shared layout for live examples and reference tables.
//!
//! Build component pages with [`component_page`] and foundation pages with
//! [`reading_page`]. Both use the Fluent layout grid and a single vertical
//! scroll region. Tables split into bands or stack to fit the available width.

use std::ops::Range;

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::input::Rope;
use gpui_fluent_ui::base::{SelectableText, TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::editor::SyntaxColors;
use gpui_fluent_ui::component::layout::{
    BASE_UNIT, Grid, GridLines, KeptInView, Page, Section, SizeClass, Space, Span, region_width,
    rhythm, row, stack,
};
use gpui_fluent_ui::component::{Button, Sizable as _, Text, TextRole};
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::{
    AnyElement, App, ClipboardItem, Div, ElementId, Entity, FocusHandle, Global, HighlightStyle,
    Hsla, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, RenderOnce, Rgba,
    ScrollHandle, SharedString, Styled, Window, div, prelude::FluentBuilder as _,
};

use gpui_kit::component::highlighter::SyntaxHighlighter;

use crate::case::State;
use crate::layout;

/// Fluent's base font size sets the window's rem scale.
pub fn rem(cx: &App) -> Pixels {
    cx.fluent().font_size.base_400
}

/// Width of the page grid, including gutters and excluding margins.
pub fn content_width(window: &Window, cx: &App) -> Pixels {
    GridLines::of_width(region_width(window, cx)).content_width()
}

/// Fixed column widths keep specimens aligned across rows. Use rems so the
/// columns scale with the base font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lane {
    /// A button, at its own intrinsic width: 8rem.
    Button,
    /// A checkbox and its label: 10rem.
    Checkbox,
    /// A medium text field: 16rem.
    Field,
    /// A text field of any size, wide enough for the large tier: 20rem.
    FieldLarge,
    /// Use a custom width in rems when a standard lane does not fit.
    Rems(f32),
}

impl Lane {
    /// The lane's width in rems.
    fn rems(self) -> f32 {
        match self {
            Self::Button => 8.,
            Self::Checkbox => 10.,
            Self::Field => 16.,
            Self::FieldLarge => 20.,
            Self::Rems(width) => width,
        }
    }
}

/// A labelled row with one specimen per column.
pub struct Row {
    label: &'static str,
    note: Option<&'static str>,
    cells: Vec<AnyElement>,
    /// Whether the row is a state of the control, not a variation of it.
    state: bool,
}

impl Row {
    /// A row with its own heading, for a matrix whose rows are not states.
    pub fn new(label: &'static str, cells: Vec<AnyElement>) -> Self {
        Self {
            label,
            note: None,
            cells,
            state: false,
        }
    }

    /// Set `pressed` when the hover specimen also demonstrates a pressed state.
    pub fn for_state(state: State, pressed: bool, cells: Vec<AnyElement>) -> Self {
        let (label, note) = match state {
            State::Rest => ("Rest", None),
            State::Hover | State::Pressed if pressed => {
                ("Hover and pressed", Some("Point to or press the control"))
            }
            State::Hover | State::Pressed => ("Hover", Some("Point to the control")),
            State::Focus => ("Focus", Some("Press Tab to focus")),
            State::Disabled => ("Disabled", None),
            State::Readonly => ("Read-only", None),
        };
        Self {
            label,
            note,
            cells,
            state: true,
        }
    }
}

/// Give hover and pressed a single row so readers can try both on one control.
pub fn state_rows(states: &[State]) -> impl Iterator<Item = State> + '_ {
    states
        .iter()
        .copied()
        .filter(|state| *state != State::Pressed)
}

/// Page title, summary and optional examples.
pub struct Header {
    label: &'static str,
    summary: &'static str,
    /// Group component tables under a shared Reference heading.
    reference: bool,
    examples: Vec<Example>,
}

impl Header {
    /// Place live examples between the summary and the reference.
    pub fn examples(mut self, examples: impl IntoIterator<Item = Example>) -> Self {
        self.examples.extend(examples);
        self
    }
}

/// Describe the component's purpose in one sentence.
pub fn page_header(label: &'static str, summary: &'static str) -> Header {
    Header {
        label,
        summary,
        reference: true,
        examples: Vec::new(),
    }
}

/// Introduce a foundation topic without adding a Reference heading.
pub fn foundation_header(label: &'static str, summary: &'static str) -> Header {
    Header {
        label,
        summary,
        reference: false,
        examples: Vec::new(),
    }
}

/// A live example with optional source code. Start with [`Example::lead`] for
/// the common use case, then add a titled example for each variation.
pub struct Example {
    title: Option<SharedString>,
    stage: AnyElement,
    code: Option<Excerpt>,
    wide: bool,
}

impl Example {
    /// An example titled `title`, and the working composition itself.
    pub fn new(title: impl Into<SharedString>, stage: impl IntoElement) -> Self {
        Self {
            title: Some(title.into()),
            stage: stage.into_any_element(),
            code: None,
            wide: false,
        }
    }

    /// The page's lead example, which needs no heading.
    pub fn lead(stage: impl IntoElement) -> Self {
        Self {
            title: None,
            stage: stage.into_any_element(),
            code: None,
            wide: true,
        }
    }

    /// Attach the source for Show code. Prefer [`example!`](crate::example) to
    /// keep the function name and the displayed code in sync.
    pub fn code(mut self, source: &'static str, function: &'static str) -> Self {
        self.code = Some(Excerpt { source, function });
        self
    }

    /// Reserve a full row for a wide composition such as a table or grid.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
}

/// A function's source: the file it is in, and its name.
#[derive(Clone, Copy, Eq)]
struct Excerpt {
    source: &'static str,
    function: &'static str,
}

impl PartialEq for Excerpt {
    fn eq(&self, other: &Self) -> bool {
        self.function == other.function
            && (std::ptr::eq(self.source, other.source) || self.source == other.source)
    }
}

impl Excerpt {
    fn parse(self) -> (Self, Option<Snippet>) {
        (self, excerpt(self.source, self.function).map(Snippet::new))
    }
}

/// Extract the example and only the local helpers it references. Use the
/// editor's Rust grammar so comments, strings and method names stay out of
/// dependency matching.
pub fn excerpt(source: &str, function: &str) -> Option<String> {
    // Reuse the grammar and the last module's syntax tree across examples.
    thread_local! {
        static RUST: std::cell::RefCell<SyntaxHighlighter> =
            std::cell::RefCell::new(SyntaxHighlighter::new("rust"));
    }
    RUST.with_borrow_mut(|parser| extract(parser, source, function))
}

fn extract(parser: &mut SyntaxHighlighter, source: &str, function: &str) -> Option<String> {
    parser.update(None, &Rope::from(source), None);
    let root = parser.tree()?.root_node();
    let mut entry = None;
    let mut helpers = Vec::new();
    for node in root.named_children(&mut root.walk()) {
        let name = match node.kind() {
            "function_item" | "struct_item" | "enum_item" | "const_item" => {
                node.child_by_field_name("name")
            }
            "impl_item" => node.child_by_field_name("type"),
            _ => continue,
        }?;
        let name = &source[name.byte_range()];
        if node.kind() == "function_item" && source[node.byte_range()].starts_with("pub fn ") {
            if name == function {
                entry = Some(node);
            }
        } else if name != "SOURCE" {
            helpers.push((name, node));
        }
    }

    let mut shown = Vec::new();
    let mut names = std::collections::HashSet::new();
    let mut next = entry;
    while let Some(item) = next {
        if item.has_error() {
            return None;
        }
        // Rust attaches doc comments and attributes as preceding siblings.
        let mut first = item;
        while let Some(prev) = first.prev_named_sibling() {
            if prev.kind() != "attribute_item" && !source[prev.byte_range()].starts_with("///") {
                break;
            }
            first = prev;
        }
        shown.push(&source[first.start_byte()..item.end_byte()]);

        let mut pending = vec![item];
        while let Some(node) = pending.pop() {
            match node.kind() {
                "identifier" | "type_identifier" => {
                    names.insert(&source[node.byte_range()]);
                }
                _ => pending.extend(node.named_children(&mut node.walk())),
            }
        }
        // Remove each definition once, including every impl for a local type.
        next = helpers
            .iter()
            .position(|(name, _)| names.contains(name))
            .map(|at| helpers.remove(at).1);
    }
    (!shown.is_empty()).then(|| shown.join("\n\n"))
}

/// Run an example and use the same path to look up its source.
///
/// ```ignore
/// example!("Size", button::sizes(window, cx))
/// example!(lead, button::lead(window, cx))
/// ```
#[macro_export]
macro_rules! example {
    (lead, $module:ident :: $function:ident ( $($argument:expr),* $(,)? )) => {
        $crate::specimen::Example::lead($crate::examples::$module::$function($($argument),*))
            .code($crate::examples::$module::SOURCE, stringify!($function))
    };
    ($title:expr, $module:ident :: $function:ident ( $($argument:expr),* $(,)? )) => {
        $crate::specimen::Example::new($title, $crate::examples::$module::$function($($argument),*))
            .code($crate::examples::$module::SOURCE, stringify!($function))
    };
}

/// A live stage with an optional source panel. The parent grid reads the
/// same disclosure state to give expanded examples a full row.
#[derive(IntoElement)]
struct Canvas {
    id: ElementId,
    stage: AnyElement,
    code: Option<(Excerpt, Entity<bool>)>,
}

impl RenderOnce for Canvas {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent().clone();
        let edge = theme.colors.neutral_stroke_2;
        let hairline = theme.stroke.thin;
        let inset = card_inset(cx);

        // Round the composition up to the grid using its natural height.
        // Measuring the stretched stage would feed its previous padding and
        // device-pixel rounding back into the next frame, moving centred
        // controls on every redraw at fractional display scales.
        let slack = window.use_keyed_state((self.id.clone(), "slack"), cx, |_, _| Pixels::ZERO);
        let extra_padding = *slack.read(cx);
        let stage = v_flex()
            .flex_1()
            .items_start()
            .justify_center()
            .min_h(layout::STAGE_LEAST_HEIGHT - hairline * 2.)
            .p(inset)
            .pb(inset + extra_padding)
            .child(
                v_flex()
                    .id(CANVAS_CONTENT)
                    .test_support()
                    .flex_none()
                    .w_full()
                    .items_start()
                    .child(self.stage),
            )
            .on_children_prepainted(move |children, _, cx| {
                let height = (children[0].size.height + (inset + hairline) * 2.)
                    .max(layout::STAGE_LEAST_HEIGHT);
                let wanted = BASE_UNIT * (height / BASE_UNIT).ceil() - height;
                if wanted != extra_padding {
                    slack.update(cx, |slack, cx| {
                        *slack = wanted;
                        cx.notify();
                    });
                }
            });

        let code = self.code.map(|(code, open)| {
            let forced = disclosed(cx).code;
            let is_open = forced || *open.read(cx);
            // A different page can reuse this canvas index. Cache by source as well.
            let cached = is_open.then(|| {
                let key = (self.id.clone(), "snippet");
                let cache = window.use_keyed_state(key, cx, |_, _| code.parse());
                if cache.read(cx).0 != code {
                    cache.update(cx, |saved, _| *saved = code.parse());
                }
                cache
            });
            let snippet = cached.as_ref().and_then(|cache| cache.read(cx).1.as_ref());
            let toggle = (!forced).then(|| {
                Button::new("toggle-code")
                    .expanded(is_open)
                    .subtle()
                    .small()
                    .icon(IconName::Code)
                    .label(if is_open { "Hide code" } else { "Show code" })
                    .on_click(move |_, _, cx| {
                        open.update(cx, |open, cx| {
                            *open = !*open;
                            cx.notify();
                        })
                    })
            });
            let copy = snippet.map(|snippet| {
                let text = snippet.text.clone();
                Button::new("copy-code")
                    .subtle()
                    .small()
                    .icon(IconName::Copy)
                    .label("Copy")
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()))
                    })
            });
            v_flex()
                .child(
                    row(Space::S)
                        .flex_none()
                        .h(layout::FOOTER_HEIGHT)
                        .border_t(hairline)
                        .border_color(edge)
                        .justify_end()
                        .px(Space::S)
                        .children(copy)
                        .children(toggle),
                )
                .children(snippet.map(|snippet| snippet.view(inset, &theme)))
        });

        v_flex()
            .id(self.id)
            .test_support()
            .flex_1()
            .bg(theme.colors.neutral_background_1)
            .border(hairline)
            .border_color(edge)
            .rounded(theme.radius.medium)
            .overflow_hidden()
            .child(stage)
            .children(code)
    }
}

/// The code of an example, parsed once, the first time it is shown.
struct Snippet {
    text: SharedString,
    highlighter: SyntaxHighlighter,
}

impl Snippet {
    fn new(text: String) -> Self {
        let mut highlighter = SyntaxHighlighter::new("rust");
        highlighter.update(None, &Rope::from(text.as_str()), None);
        Self {
            text: text.into(),
            highlighter,
        }
    }

    /// The colour and weight of each run of the snippet, in `theme`.
    fn styles(&self, theme: &FluentTheme) -> Vec<(Range<usize>, HighlightStyle)> {
        self.highlighter
            .styles(&(0..self.text.len()), &SyntaxColors::new(theme))
    }

    /// Resolve colours at render time so open snippets follow theme changes.
    fn view(&self, inset: Pixels, theme: &FluentTheme) -> impl IntoElement + use<> {
        let mut selection = theme.colors.brand_background;
        selection.a = 0.4;
        div()
            .px(inset)
            .pb(Space::M)
            .min_w_0()
            .font_family(theme.mono_family.clone())
            .text_size(theme.typography.caption_1.size)
            .line_height(theme.typography.body_1.line_height)
            .text_color(theme.colors.neutral_foreground_1)
            .child(
                div().id(SNIPPET).test_support().child(
                    SelectableText::new(SNIPPET, self.text.clone())
                        .highlights(self.styles(theme))
                        .selection_color(selection),
                ),
            )
    }
}

/// The element id of the text of an example's code.
pub const SNIPPET: &str = "snippet";

/// Apply the editor's Rust syntax colours to an example.
pub fn highlight(code: &str, theme: &FluentTheme) -> Vec<(Range<usize>, HighlightStyle)> {
    Snippet::new(code.to_string()).styles(theme)
}

/// Pair examples from XLarge up. Reserve full rows for lead examples,
/// wide compositions and expanded code so adjacent cards stay compact.
fn canvas_span(wide: bool) -> Span {
    if wide {
        Span::FULL
    } else {
        Span::FULL.at_least(SizeClass::XLarge, 6)
    }
}

/// Lay out examples in reading order below the page summary.
#[derive(IntoElement)]
struct Examples {
    examples: Vec<Example>,
    track_sections: bool,
}

/// Embed named examples alongside workspace demos. Keep section IDs stable
/// so the documentation captures can locate each chart or editor.
pub fn examples(examples: impl IntoIterator<Item = Example>) -> impl IntoElement {
    Examples {
        examples: examples.into_iter().collect(),
        track_sections: true,
    }
}

impl RenderOnce for Examples {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let items = self
            .examples
            .into_iter()
            .enumerate()
            .map(|(index, example)| {
                // Use stable indices because example titles can repeat.
                let id = ElementId::NamedInteger(EXAMPLE.into(), index as u64);
                let code = example.code.map(|code| {
                    let open = window.use_keyed_state(
                        ElementId::NamedInteger("example-code".into(), index as u64),
                        cx,
                        |_, _| false,
                    );
                    (code, open)
                });
                let code_open = code
                    .as_ref()
                    .is_some_and(|(_, open)| *open.read(cx) || disclosed(cx).code);
                let span = canvas_span(example.wide || code_open);
                let canvas = Canvas {
                    id,
                    stage: example.stage,
                    code,
                };
                let item = match example.title {
                    Some(title) if self.track_sections => {
                        section(title).child(canvas).into_any_element()
                    }
                    Some(title) => Section::new(title).child(canvas).into_any_element(),
                    None => canvas.into_any_element(),
                };
                (span, item)
            });
        let mut grid = Grid::new("examples");
        for (span, item) in items {
            grid = grid.item(span, item);
        }
        grid
    }
}

/// Combine with the example index to identify a canvas. The lead uses zero.
pub const EXAMPLE: &str = "example";

/// Test ID for the column inside a canvas.
pub const CANVAS_CONTENT: &str = "canvas-content";

/// Share one scroll region across the page title, examples and reference.
fn base(header: &Header, scroll: &ScrollHandle) -> Page {
    Page::new(PAGE_REGION)
        .title(header.label)
        .description(header.summary)
        .track_scroll(scroll)
}

/// Stack full-width groups below the examples. For a responsive grid of
/// [`StateGroup`] cards, use [`component_page`].
pub fn page<G: IntoElement>(
    scroll: &ScrollHandle,
    header: Header,
    groups: impl IntoIterator<Item = G>,
) -> Page {
    let page = base(&header, scroll);
    let reference = header.reference;
    let page = with_examples(page, header.examples);
    if reference {
        page.child(
            Section::new("Reference")
                .child(stack(rhythm::SECTION).children(groups.into_iter().map(KeptInView::new))),
        )
    } else {
        page.children(groups)
    }
}

/// `page` with the examples, if it has any.
fn with_examples(page: Page, examples: Vec<Example>) -> Page {
    page.when(!examples.is_empty(), |page| {
        page.child(Examples {
            examples,
            track_sections: false,
        })
    })
}

/// Place live examples above a grid of reference cards. Each card starts
/// with the variants at rest and can expand in place to show more states.
pub fn component_page(
    scroll: &ScrollHandle,
    header: Header,
    groups: impl IntoIterator<Item = StateGroup>,
) -> Page {
    let page = with_examples(base(&header, scroll), header.examples);
    let groups: Vec<StateGroup> = groups.into_iter().collect();
    let opens = groups.iter().any(StateGroup::opens);
    page.when(!groups.is_empty(), |page| {
        page.child(
            Section::new("Reference")
                .when(opens, |section| {
                    section.child(
                        Text::new(
                            "Select Show all on a card to explore more states and variations.",
                        )
                        .secondary(),
                    )
                })
                .child(Reference { groups }),
        )
    })
}

/// Force content open across pages for screenshots and accessibility audits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Disclosure {
    /// Every group of the reference with all of its states.
    pub states: bool,
    /// Every example with its code.
    pub code: bool,
}

impl Global for Disclosure {}

/// Apply a disclosure override to every component page.
pub fn disclose(disclosure: Disclosure, cx: &mut App) {
    cx.set_global(disclosure);
}

/// Return the active override, defaulting to interactive disclosure.
fn disclosed(cx: &App) -> Disclosure {
    cx.try_global::<Disclosure>().copied().unwrap_or_default()
}

/// A reference card. Use [`states`] for a table or [`figure`] for custom content.
pub struct StateGroup {
    title: SharedString,
    body: Body,
    span: Option<Span>,
    /// Minimum content width for a figure.
    fits: Option<Pixels>,
    /// Additional states shown when a figure expands.
    more: Option<AnyElement>,
    extra: Vec<AnyElement>,
}

enum Body {
    Table(Matrix),
    Figure(AnyElement),
}

impl StateGroup {
    /// Append extra states below a figure when the card expands.
    pub fn more(mut self, more: impl IntoElement) -> Self {
        self.more = Some(more.into_any_element());
        self
    }

    /// Whether the card has states to open to.
    fn opens(&self) -> bool {
        match &self.body {
            Body::Table(table) => table.collapsible(),
            Body::Figure(_) => self.more.is_some(),
        }
    }

    /// Override the automatic grid span.
    pub fn span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    /// Allow a figure to share a row if it has at least `width` of content space.
    pub fn fits(mut self, width: Pixels) -> Self {
        self.fits = Some(width);
        self
    }

    /// Attach window-level overlays, such as drawers opened by a specimen.
    pub fn children(mut self, extra: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.extra
            .extend(extra.into_iter().map(IntoElement::into_any_element));
        self
    }
}

/// A group of a component's reference that is a table of states.
pub fn states(title: impl Into<SharedString>, table: Matrix) -> StateGroup {
    StateGroup {
        title: title.into(),
        body: Body::Table(table),
        span: None,
        fits: None,
        more: None,
        extra: Vec::new(),
    }
}

/// Give custom content a full row unless [`StateGroup::span`] or
/// [`StateGroup::fits`] specifies a narrower layout.
pub fn figure(title: impl Into<SharedString>, content: impl IntoElement) -> StateGroup {
    StateGroup {
        title: title.into(),
        body: Body::Figure(content.into_any_element()),
        span: None,
        fits: None,
        more: None,
        extra: Vec::new(),
    }
}

/// The id under which the "Show all states" button of a group is found,
/// inside the group's card ([`section_id`]).
pub const SHOW_ALL_STATES: &str = "show-all-states";

/// The reference of a component page: its groups as cards on the grid.
#[derive(IntoElement)]
struct Reference {
    groups: Vec<StateGroup>,
}

/// Count the border as part of the Fluent medium card inset.
fn card_inset(cx: &App) -> Pixels {
    Space::M.pixels() - cx.fluent().stroke.thin
}

/// Prefer a span that fits the table in one band, up to a full row.
fn columns_for(table: &Matrix, lines: &GridLines, cx: &App) -> u16 {
    let rem = rem(cx);
    columns_holding(lines, cx, |available| {
        table.least_width(available, rem) <= available
    })
}

/// Find the smallest supported span that fits the content and card padding.
fn columns_holding(lines: &GridLines, cx: &App, fits: impl Fn(Pixels) -> bool) -> u16 {
    let padding = (card_inset(cx) + cx.fluent().stroke.thin) * 2.;
    let all = lines.columns();
    [3, 4, 6, 8]
        .into_iter()
        .filter(|columns| *columns < all)
        .find(|columns| fits(lines.span_width(*columns) - padding))
        .unwrap_or(all)
}

impl RenderOnce for Reference {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let lines = GridLines::of_width(region_width(window, cx));
        let every_state = disclosed(cx).states;
        let padding = (card_inset(cx) + cx.fluent().stroke.thin) * 2.;

        // Measure cards first, then distribute each row's spare columns.
        let mut cards: Vec<(u16, StateGroup, Option<Entity<bool>>, bool)> = self
            .groups
            .into_iter()
            .enumerate()
            .map(|(index, group)| {
                // Omit the toggle when the audit forces all states open.
                let open = (group.opens() && !every_state).then(|| {
                    window.use_keyed_state(
                        ElementId::NamedInteger("states-open".into(), index as u64),
                        cx,
                        |_, _| false,
                    )
                });
                let is_open = every_state || open.as_ref().is_some_and(|open| *open.read(cx));
                // Measure only visible columns so collapsed cards can share a row.
                let columns = match (&group.span, &group.body) {
                    (Some(span), _) => span.columns(lines.class()),
                    (None, Body::Table(table)) => columns_for(&table.shown(is_open), &lines, cx),
                    (None, Body::Figure(_)) => match group.fits {
                        Some(width) => columns_holding(&lines, cx, |available| width <= available),
                        None => lines.columns(),
                    },
                }
                .min(lines.columns());
                (columns, group, open, is_open)
            })
            .collect();
        let mut start = 0;
        while start < cards.len() {
            let mut end = start;
            let mut used = 0;
            while end < cards.len() && used + cards[end].0 <= lines.columns() {
                used += cards[end].0;
                end += 1;
            }
            let end = end.max(start + 1);
            // Keep the natural width of a single card on the last row.
            let spare = if end - start == 1 && end == cards.len() {
                0
            } else {
                lines.columns().saturating_sub(used)
            };
            let count = (end - start) as u16;
            for (place, card) in cards[start..end].iter_mut().enumerate() {
                card.0 += spare / count + u16::from((place as u16) < spare % count);
            }
            start = end;
        }

        let mut grid = Grid::new("reference");
        for (columns, group, open, is_open) in cards {
            let width = lines.span_width(columns) - padding;
            grid = grid.item(
                Span::new(columns),
                Card {
                    group,
                    open,
                    is_open,
                    width,
                },
            );
        }
        grid
    }
}

/// One group of the reference, as its card.
#[derive(IntoElement)]
struct Card {
    group: StateGroup,
    /// Interactive state is absent when disclosure is forced or unavailable.
    open: Option<Entity<bool>>,
    is_open: bool,
    /// How wide the card's content is.
    width: Pixels,
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            group,
            open,
            is_open,
            width,
        } = self;
        let theme = cx.fluent();
        let hairline = theme.stroke.thin;
        let (count, noun) = match &group.body {
            Body::Table(table) => table.disclosure_count(),
            Body::Figure(_) => (0, "states"),
        };
        let toggle = open.map(|open| {
            let label = if is_open {
                format!("Show fewer {noun}")
            } else if count == 0 {
                format!("Show all {noun}")
            } else {
                format!("Show all {count} {noun}")
            };
            Button::new(SHOW_ALL_STATES)
                .expanded(is_open)
                .subtle()
                .small()
                .icon(if is_open {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                })
                .label(label)
                .on_click(move |_, _, cx| {
                    open.update(cx, |open, cx| {
                        *open = !*open;
                        cx.notify();
                    })
                })
        });
        let body = match group.body {
            Body::Table(table) => table.within(width).collapsed(!is_open).into_any_element(),
            Body::Figure(content) => content,
        };
        // Align to the top so opening a card leaves its neighbours at their own height.
        stack(rhythm::HEADING)
            .id(section_id(&group.title))
            .test_support()
            .self_start()
            .min_w_0()
            .p(card_inset(cx))
            .bg(theme.colors.neutral_background_1)
            .border(hairline)
            .border_color(theme.colors.neutral_stroke_2)
            .rounded(theme.radius.medium)
            .child(
                row(Space::S)
                    .justify_between()
                    .flex_wrap()
                    .child(
                        Text::new(group.title)
                            .with_heading_level(3)
                            .with_role(TextRole::Body1Strong),
                    )
                    .children(toggle),
            )
            .child(div().min_w_0().child(body))
            .children(group.more.filter(|_| is_open))
            .children(group.extra)
    }
}

/// Preserve the scroll position of a foundation page between frames.
pub struct Reading {
    scroll: ScrollHandle,
}

impl Reading {
    pub fn new(_: &mut App) -> Self {
        Self {
            scroll: ScrollHandle::new(),
        }
    }
}

/// Make the scroll region a Tab stop when its contents have no focusable
/// controls. Readers can then scroll with the keyboard.
pub fn reading_page<G: IntoElement>(
    reading: &Reading,
    header: Header,
    groups: impl IntoIterator<Item = G>,
) -> Page {
    page(&reading.scroll, header, groups).tab_stop()
}

/// Test ID for the active page's scroll region.
pub const PAGE_REGION: &str = "page";

/// Keyboard scrolling for nested lists such as the one on the Colour page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollStep {
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    Start,
    End,
}

impl ScrollStep {
    /// The step a key asks for, or `None` for a key that does not scroll.
    pub fn for_key(event: &KeyDownEvent) -> Option<Self> {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.control || keystroke.modifiers.alt || keystroke.modifiers.platform {
            return None;
        }
        match keystroke.key.as_str() {
            "up" => Some(Self::LineUp),
            "down" => Some(Self::LineDown),
            "pageup" => Some(Self::PageUp),
            "pagedown" => Some(Self::PageDown),
            "space" if keystroke.modifiers.shift => Some(Self::PageUp),
            "space" => Some(Self::PageDown),
            "home" => Some(Self::Start),
            "end" => Some(Self::End),
            _ => None,
        }
    }

    /// How far down the step moves a region whose viewport is `viewport`
    /// tall, or `None` for a step that goes to one end.
    ///
    /// A line is three rems, about two lines of body text. A page leaves a
    /// tenth of the viewport in view, so the reader keeps their place.
    pub fn distance(self, viewport: Pixels, window: &Window) -> Option<Pixels> {
        let line = window.rem_size() * 3.;
        let page = viewport * 0.9;
        match self {
            Self::LineUp => Some(-line),
            Self::LineDown => Some(line),
            Self::PageUp => Some(-page),
            Self::PageDown => Some(page),
            Self::Start | Self::End => None,
        }
    }
}

/// The focus indicator of a scrolling region: a ring just inside its edge,
/// where nothing can clip it, shown only for focus that arrived by keyboard.
pub fn region_focus_ring(focus: &FocusHandle, window: &Window, cx: &App) -> Option<Div> {
    let theme = cx.fluent();
    (focus.is_focused(window) && window.last_input_was_keyboard()).then(|| {
        div()
            .absolute()
            .inset_0()
            .border(theme.stroke.thick)
            .border_color(theme.colors.stroke_focus_2)
    })
}

/// Add a level-three heading under Reference. An absolute test marker lets
/// tests measure the whole group without changing layout.
pub fn group(title: impl Into<SharedString>) -> Div {
    let title = title.into();
    let observed = div()
        .id(section_id(&title))
        .test_support()
        .absolute()
        .inset_0();
    stack(rhythm::HEADING)
        .relative()
        .flex_none()
        .max_w_full()
        .child(observed)
        .child(
            Text::new(title)
                .with_heading_level(3)
                .with_role(TextRole::Body1Strong),
        )
}

/// Create a full-width section with a stable test ID.
pub fn section(title: impl Into<SharedString>) -> Section {
    let title = title.into();
    Section::new(title.clone()).with_id(section_id(&title))
}

/// The element id under which the group titled `title` is observed: see
/// [`group`] and [`section`].
pub fn section_id(title: &str) -> ElementId {
    ElementId::Name(format!("section: {title}").into())
}

/// Arrange specimens in a responsive table. Repeat headings in each band
/// and stack specimens when no column fits beside the row heading.
///
/// Keep rows individually in view so Tab scrolls to the focused specimen.
pub fn matrix(columns: &[&'static str], rows: Vec<Row>, lane: Lane) -> Matrix {
    Matrix {
        columns: columns.to_vec(),
        rows,
        lane,
        available: None,
        collapsed: false,
    }
}

/// A [`matrix`], laid out when it is drawn, for the width the page has then.
#[derive(IntoElement)]
pub struct Matrix {
    columns: Vec<&'static str>,
    rows: Vec<Row>,
    lane: Lane,
    /// Use the containing card's width when supplied.
    available: Option<Pixels>,
    /// Show only the first row or state column.
    collapsed: bool,
}

impl Matrix {
    /// Constrain the table to the card's content width.
    fn within(mut self, width: Pixels) -> Self {
        self.available = Some(width);
        self
    }

    /// Collapse along the state axis, which can run across or down.
    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed && self.collapsible();
        self
    }

    /// The table as a card shows it, open or not, for measuring.
    fn shown(&self, open: bool) -> Matrix {
        Matrix {
            columns: if !open && self.states_across() {
                self.columns[..1].to_vec()
            } else {
                self.columns.clone()
            },
            rows: Vec::new(),
            lane: self.lane,
            available: self.available,
            collapsed: false,
        }
    }

    /// Whether the table's rows are states of the control.
    fn of_states(&self) -> bool {
        self.rows.iter().all(|row| row.state)
    }

    /// Whether columns represent states and rows represent variants.
    fn states_across(&self) -> bool {
        states_across(&self.columns, &self.rows)
    }

    /// Whether the table has more to show than its variants at rest.
    fn collapsible(&self) -> bool {
        self.states_across() || self.rows.len() > 1
    }

    /// Total and unit for the disclosure label, including the visible state.
    fn disclosure_count(&self) -> (usize, &'static str) {
        if self.states_across() {
            (self.columns.len(), "states")
        } else if self.of_states() {
            (self.rows.len(), "states")
        } else {
            (self.rows.len(), "rows")
        }
    }

    /// Narrow row headings first to preserve room for specimens.
    fn heading_lane(available: Pixels, rem: Pixels) -> Pixels {
        if available < rem * 36. {
            rem * 7.
        } else {
            rem * 10.
        }
    }

    /// How wide the table is in one band, laid out for `available`.
    fn least_width(&self, available: Pixels, rem: Pixels) -> Pixels {
        Self::heading_lane(available, rem) + rem * self.lane.rems() * self.columns.len() as f32
    }
}

impl RenderOnce for Matrix {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            columns,
            mut rows,
            lane,
            available,
            collapsed,
        } = self;
        let mut columns = columns;
        if collapsed {
            if states_across(&columns, &rows) {
                columns.truncate(1);
                for row in &mut rows {
                    row.cells.truncate(1);
                }
            } else {
                rows.truncate(1);
            }
        }
        let columns = columns.as_slice();
        let theme = cx.fluent();
        let border = theme.colors.neutral_stroke_2;
        let rem = rem(cx);
        let available = available.unwrap_or_else(|| content_width(window, cx));
        let heading_lane = Matrix::heading_lane(available, rem);
        let lane_width = rem * lane.rems();
        let count = columns.len().max(1);
        let fit = ((available - heading_lane) / lane_width).floor() as usize;

        // Allow long headings to wrap inside their lane.
        let row_heading = |row: &Row| {
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    Text::new(row.label)
                        .with_role(TextRole::Caption1Strong)
                        .secondary(),
                )
                .children(
                    row.note
                        .map(|note| Text::new(note).with_role(TextRole::Caption2).tertiary()),
                )
        };
        let column_heading = |label: &'static str| {
            Text::new(label)
                .with_role(TextRole::Caption1Strong)
                .secondary()
        };

        if fit == 0 {
            // Stack each specimen below its column label.
            let width = lane_width.min(available);
            let named = columns.len() > 1;
            return v_flex()
                .w(width)
                .gap(theme.spacing.vertical.l)
                .children(rows.into_iter().map(|row| {
                    KeptInView::new(
                        v_flex()
                            .gap(theme.spacing.vertical.s)
                            .pb(theme.spacing.vertical.m)
                            .border_b(theme.stroke.thin)
                            .border_color(border)
                            .child(row_heading(&row))
                            .children(row.cells.into_iter().zip(columns).map(|(cell, label)| {
                                v_flex()
                                    .gap(theme.spacing.vertical.xs)
                                    .when(named && !label.is_empty(), |this| {
                                        this.child(column_heading(label))
                                    })
                                    .child(h_flex().w(width).child(cell))
                            })),
                    )
                }));
        }

        // Balance the bands so eight columns with room for five split four and four.
        let bands = count.div_ceil(fit);
        let per_band = count.div_ceil(bands);
        let heading_cell = move || h_flex().w(heading_lane).pr(Space::M).flex_none();
        let cell = move || h_flex().w(lane_width).flex_none();

        let mut rows: Vec<(Row, std::vec::IntoIter<AnyElement>)> = rows
            .into_iter()
            .map(|mut row| {
                let cells = std::mem::take(&mut row.cells).into_iter();
                (row, cells)
            })
            .collect();

        v_flex()
            .gap(theme.spacing.vertical.xl)
            .children(columns.chunks(per_band).map(|labels| {
                let heading = h_flex()
                    .pb(Space::Xs)
                    .border_b(theme.stroke.thin)
                    .border_color(border)
                    .child(heading_cell())
                    .children(
                        labels
                            .iter()
                            .map(|label| cell().child(column_heading(label))),
                    );
                v_flex()
                    .child(heading)
                    .children(rows.iter_mut().map(|(row, cells)| {
                        KeptInView::new(
                            h_flex()
                                .py(Space::S)
                                .child(heading_cell().child(row_heading(row)))
                                .children(
                                    cells
                                        .by_ref()
                                        .take(labels.len())
                                        .map(|specimen| cell().child(specimen)),
                                ),
                        )
                    }))
            }))
    }
}

/// Whether a table of `columns` and `rows` has a state in each column, from
/// rest, and a variant in each row.
fn states_across(columns: &[&'static str], rows: &[Row]) -> bool {
    !rows.iter().all(|row| row.state)
        && columns.len() > 1
        && columns[0].eq_ignore_ascii_case(State::Rest.segment())
}

/// An empty cell, for a variant that is not published in a row's state.
pub fn empty_cell() -> AnyElement {
    gpui_fluent_ui::div().into_any_element()
}

/// Set token names in the theme's monospace face for comparison.
pub fn token_name(name: impl Into<SharedString>, cx: &App) -> Text {
    Text::new(name)
        .with_role(TextRole::Caption1)
        .font_family(cx.fluent().mono_family.clone())
}

/// A token's value, as supporting text beside its name.
pub fn token_value(value: impl Into<SharedString>, cx: &App) -> Text {
    Text::new(value)
        .with_role(TextRole::Caption2)
        .tertiary()
        .font_family(cx.fluent().mono_family.clone())
}

/// A length in the unit Fluent states it in.
pub fn pixels(length: Pixels) -> String {
    format!("{}px", f32::from(length))
}

/// A colour as Fluent writes it: `#0F6CBD`, with its opacity when it has one.
pub fn colour_value(colour: Hsla) -> String {
    let rgba = Rgba::from(colour);
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    let hex = format!(
        "#{:02X}{:02X}{:02X}",
        channel(rgba.r),
        channel(rgba.g),
        channel(rgba.b)
    );
    match colour.a {
        alpha if alpha <= 0. => "transparent".to_string(),
        alpha if alpha >= 1. => hex,
        alpha => format!("{hex} at {:.0}%", alpha * 100.),
    }
}

/// How large a swatch is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwatchSize {
    /// Beside a name, in a dense list.
    Chip,
    /// On its own, as a step of a ramp.
    Step,
}

/// Show transparency against both the canvas and its inverse. Keep the
/// outline visible when the fill matches either background, including in
/// high contrast. Tests locate the fill by `id`.
pub fn swatch(id: impl Into<ElementId>, colour: Hsla, size: SwatchSize, cx: &App) -> Div {
    let theme = cx.fluent();
    let radius = theme.radius.medium;
    let ground = |half: Div| half.absolute().top_0().bottom_0().w_1_2();
    let frame = match size {
        SwatchSize::Chip => div()
            .w(layout::SWATCH_CHIP_WIDTH)
            .h(layout::SWATCH_CHIP_HEIGHT),
        SwatchSize::Step => div()
            .w(layout::SWATCH_STEP_WIDTH)
            .h(layout::SWATCH_STEP_HEIGHT),
    };
    frame
        .relative()
        .flex_none()
        .child(
            ground(div())
                .left_0()
                .rounded_l(radius)
                .bg(theme.colors.neutral_background_1),
        )
        .child(
            ground(div())
                .right_0()
                .rounded_r(radius)
                .bg(theme.colors.neutral_background_inverted),
        )
        .child(
            div()
                .id(id)
                .test_support()
                .absolute()
                .inset_0()
                .rounded(radius)
                .bg(colour),
        )
        // Last, so the outline lies over the fill instead of under it.
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(radius)
                .border(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_accessible),
        )
}

#[cfg(test)]
mod tests {
    use gpui_fluent_ui::{hsla, rgba};

    use gpui_fluent_ui::theme::FluentTheme;

    use super::{colour_value, highlight};

    #[test]
    fn a_colour_is_written_as_fluent_writes_it() {
        assert_eq!(colour_value(rgba(0x0f6cbdff).into()), "#0F6CBD");
        assert_eq!(colour_value(rgba(0xffffffff).into()), "#FFFFFF");
        assert_eq!(colour_value(rgba(0x00000066).into()), "#000000 at 40%");
        assert_eq!(colour_value(hsla(0., 0., 0., 0.)), "transparent");
    }

    /// The colour the run of `code` that covers `word` is drawn in.
    fn colour_of(code: &str, word: &str, theme: &FluentTheme) -> Option<gpui_fluent_ui::Hsla> {
        let at = code.find(word).expect("the word is in the code");
        highlight(code, theme)
            .into_iter()
            .find(|(range, _)| range.contains(&at))
            .and_then(|(_, style)| style.color)
    }

    #[test]
    fn an_examples_code_is_coloured_by_kind_of_token_from_the_theme() {
        let code = "/// Says hello.\npub fn hello() -> &'static str {\n    \"hello\"\n}\n";
        for theme in [FluentTheme::light(), FluentTheme::dark()] {
            let colors = &theme.colors;
            assert_eq!(
                colour_of(code, "fn", &theme),
                Some(colors.brand_foreground_1)
            );
            assert_eq!(
                colour_of(code, "\"hello\"", &theme),
                Some(colors.palette_dark_orange_foreground_2)
            );
            assert_eq!(
                colour_of(code, "/// Says", &theme),
                Some(colors.neutral_foreground_3)
            );
            let keyword = colour_of(code, "fn", &theme);
            assert_ne!(keyword, colour_of(code, "\"hello\"", &theme));
        }
        // High contrast uses the system text colour for every token.
        let theme = FluentTheme::high_contrast();
        for word in ["fn", "\"hello\"", "/// Says"] {
            assert_eq!(
                colour_of(code, word, &theme),
                Some(theme.colors.neutral_foreground_1),
                "{word}"
            );
        }
    }
}
