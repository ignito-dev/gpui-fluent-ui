//! The Text page.

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::text::{TextAlignment, TextSize, TextWeight};
use gpui_fluent_ui::component::{Text, TextRole};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "text",
    label: "Text",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| TextPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The string every width is measured with: mixed case, descenders, digits.
const SAMPLE: &str = "Hamburgefonstiv 0123456789";

/// The text of the cases that are set in a column: longer than one line of
/// it.
const PARAGRAPH: &str = "The quick brown fox jumps over the lazy dog and keeps going for a while.";

/// The width of the column the reference sets its paragraph cases in.
const COLUMN: f32 = 320.;

/// The seventeen presets, with the name segment of each, in the ramp's order.
const PRESETS: &[(TextRole, &str)] = &[
    (TextRole::Caption2, "caption-2"),
    (TextRole::Caption2Strong, "caption-2-strong"),
    (TextRole::Caption1, "caption-1"),
    (TextRole::Caption1Strong, "caption-1-strong"),
    (TextRole::Caption1Stronger, "caption-1-stronger"),
    (TextRole::Body1, "body-1"),
    (TextRole::Body1Strong, "body-1-strong"),
    (TextRole::Body1Stronger, "body-1-stronger"),
    (TextRole::Body2, "body-2"),
    (TextRole::Subtitle2, "subtitle-2"),
    (TextRole::Subtitle2Stronger, "subtitle-2-stronger"),
    (TextRole::Subtitle1, "subtitle-1"),
    (TextRole::Title3, "title-3"),
    (TextRole::Title2, "title-2"),
    (TextRole::Title1, "title-1"),
    (TextRole::LargeTitle, "large-title"),
    (TextRole::Display, "display"),
];

const SIZES: &[(TextSize, &str)] = &[
    (TextSize::Size100, "100"),
    (TextSize::Size200, "200"),
    (TextSize::Size300, "300"),
    (TextSize::Size400, "400"),
    (TextSize::Size500, "500"),
    (TextSize::Size600, "600"),
    (TextSize::Size700, "700"),
    (TextSize::Size800, "800"),
    (TextSize::Size900, "900"),
    (TextSize::Size1000, "1000"),
];

const WEIGHTS: &[(TextWeight, &str)] = &[
    (TextWeight::Regular, "regular"),
    (TextWeight::Medium, "medium"),
    (TextWeight::Semibold, "semibold"),
    (TextWeight::Bold, "bold"),
];

const DECORATIONS: &[(Decoration, &str)] = &[
    (Decoration::Italic, "italic"),
    (Decoration::Underline, "underline"),
    (Decoration::Strikethrough, "strikethrough"),
    (
        Decoration::UnderlineStrikethrough,
        "underline-strikethrough",
    ),
];

const ALIGNMENTS: &[(TextAlignment, &str)] = &[
    (TextAlignment::Start, "start"),
    (TextAlignment::Center, "center"),
    (TextAlignment::End, "end"),
    (TextAlignment::Justify, "justify"),
];

const WRAPS: &[(Wrap, &str)] = &[(Wrap::Off, "off"), (Wrap::Truncate, "truncate")];

/// What a `text/decoration/…` case draws its text with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decoration {
    Italic,
    Underline,
    Strikethrough,
    UnderlineStrikethrough,
}

/// What a `text/wrap/…` case does with a line too long for its column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wrap {
    /// Keeps it on one line, cut at the column's edge.
    Off,
    /// Keeps it on one line and ends it with an ellipsis at the column's
    /// edge.
    Truncate,
}

/// What one specimen shows, which is the second and third segments of its
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A preset. The reference renders it inline.
    Preset(TextRole),
    /// The same preset as a block. GPUI has no inline boxes, so this is the
    /// same element as [`Kind::Preset`]: a text is always as tall as its line.
    PresetBlock(TextRole),
    Size(TextSize),
    Weight(TextWeight),
    Decoration(Decoration),
    Align(TextAlignment),
    Wrap(Wrap),
}

/// One text specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    kind: Kind,
    /// The name's last segment.
    value: &'static str,
}

impl Spec {
    /// The name's second segment.
    fn group(self) -> &'static str {
        match self.kind {
            Kind::Preset(_) => "preset",
            Kind::PresetBlock(_) => "preset-block",
            Kind::Size(_) => "size",
            Kind::Weight(_) => "weight",
            Kind::Decoration(_) => "decoration",
            Kind::Align(_) => "align",
            Kind::Wrap(_) => "wrap",
        }
    }

    /// The case's name is its reference name, segment for segment. Text has
    /// no states, so every case is at rest and a window can show it.
    fn case(self) -> Case {
        Case::new(
            &[PAGE.slug, self.group(), self.value],
            State::Rest,
            Support::Supported,
        )
    }
}

/// One group of specimens: a kind for each of a table's values.
fn group<T: Copy + 'static>(
    table: &'static [(T, &'static str)],
    kind: fn(T) -> Kind,
) -> impl Iterator<Item = Spec> {
    table.iter().map(move |(value, segment)| Spec {
        kind: kind(*value),
        value: segment,
    })
}

/// Every specimen, in the order of `reference/cases/text.md`.
fn specs() -> impl Iterator<Item = Spec> {
    group(PRESETS, Kind::Preset)
        .chain(group(PRESETS, Kind::PresetBlock))
        .chain(group(SIZES, Kind::Size))
        .chain(group(WEIGHTS, Kind::Weight))
        .chain(group(DECORATIONS, Kind::Decoration))
        .chain(group(ALIGNMENTS, Kind::Align))
        .chain(group(WRAPS, Kind::Wrap))
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| TextPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every text specimen, or one of them.
struct TextPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl TextPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case: what the reference page renders under that
/// name. A text set on its own is as wide as its string; the paragraph cases
/// fill the reference's 320px column.
fn specimen(spec: Spec) -> AnyElement {
    let id = spec.case().element_id();
    let sample = || Text::new(SAMPLE).with_id(id.clone());
    let paragraph = || Text::new(PARAGRAPH).with_id(id.clone()).w(px(COLUMN));
    match spec.kind {
        Kind::Preset(role) | Kind::PresetBlock(role) => sample().with_role(role),
        Kind::Size(size) => sample().with_font_size(size),
        Kind::Weight(weight) => sample().with_weight(weight),
        Kind::Decoration(Decoration::Italic) => sample().italic(),
        Kind::Decoration(Decoration::Underline) => sample().underline(),
        Kind::Decoration(Decoration::Strikethrough) => sample().line_through(),
        Kind::Decoration(Decoration::UnderlineStrikethrough) => sample().underline().line_through(),
        Kind::Align(alignment) => paragraph().with_alignment(alignment),
        Kind::Wrap(Wrap::Off) => paragraph().wrap(false),
        Kind::Wrap(Wrap::Truncate) => paragraph().truncate(),
    }
    .into_any_element()
}

/// A column of specimens, each under its name's last segment.
fn column(specs: impl Iterator<Item = Spec>, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(Space::M)
        .children(specs.map(|spec| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(Space::Xs)
                .child(specimen::token_name(spec.value, cx))
                .child(specimen(spec))
        }))
        .into_any_element()
}

impl Render for TextPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec);
        }

        // The ramp runs to 68px, so a specimen is a row of its own rather
        // than a cell of a matrix.
        let ramp = [
            (
                "Presets",
                "preset",
                group(PRESETS, Kind::Preset).collect::<Vec<_>>(),
            ),
            (
                "Presets, as blocks",
                "preset-block",
                group(PRESETS, Kind::PresetBlock).collect(),
            ),
            ("Sizes, regular", "size", group(SIZES, Kind::Size).collect()),
            (
                "Weights, at size 300",
                "weight",
                group(WEIGHTS, Kind::Weight).collect(),
            ),
        ]
        .map(|(title, _, specs)| specimen::figure(title, column(specs.into_iter(), cx)));

        let decorations = {
            let cells = group(DECORATIONS, Kind::Decoration).map(specimen).collect();
            let columns: Vec<&'static str> =
                DECORATIONS.iter().map(|(_, segment)| *segment).collect();
            specimen::states(
                "Decorations, at size 300",
                specimen::matrix(&columns, vec![Row::new("Rest", cells)], Lane::Rems(15.)),
            )
        };

        let wrapped = group(WRAPS, Kind::Wrap).map(specimen).collect();
        let paragraphs = {
            let aligned = group(ALIGNMENTS, Kind::Align).map(specimen).collect();
            let columns: Vec<&'static str> =
                ALIGNMENTS.iter().map(|(_, segment)| *segment).collect();
            specimen::states(
                "In a 320px column",
                // 21rem: room for the reference's 320px column.
                specimen::matrix(
                    &columns,
                    vec![Row::new("Aligned", aligned)],
                    Lane::Rems(21.),
                ),
            )
        };
        let one_line = specimen::states(
            "On one line, in a 320px column",
            specimen::matrix(
                &["off", "truncate"],
                vec![Row::new("One line", wrapped)],
                Lane::Rems(21.),
            ),
        );

        let header = specimen::page_header(
            PAGE.label,
            "Choose a type style that reflects the role of the text, from a page title to a \
             caption.",
        )
        .examples([
            example!(lead, text::lead()),
            example!("The type ramp", text::ramp()),
            example!("Tone, and one line", text::tones()),
        ]);
        let groups = ramp.into_iter().chain([decorations, paragraphs, one_line]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
