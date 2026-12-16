//! The Tree page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Avatar, Badge, BadgeColor, BadgeSize, Button, FluentSize, Icon, Sizable as _, Tree,
    TreeAppearance, TreeCheck, TreeItem, TreeItemLayout, TreeRow, TreeSelectionMode, TreeState,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, IntoElement, ParentElement,
    Pixels, Render, ScrollHandle, Styled, Svg, Window, div, px, rgb, svg,
};

use super::nav::{DOCUMENT, FOLDER};
use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "tree",
    label: "Tree",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|cx| TreePage::new(None, cx)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|cx| TreePage::new(Some(spec), cx)).into())
    },
    isolate,
};

/// The two ways the reference builds a tree: `Tree`, whose branches hold
/// their items, and `FlatTree`, a list of rows, which is the one to
/// virtualize. Here the first is a tree as it is and the second a
/// virtualized one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Nested,
    Flat,
}

impl Form {
    const ALL: &'static [Form] = &[Form::Nested, Form::Flat];

    fn segment(self) -> &'static str {
        match self {
            Self::Nested => "nested",
            Self::Flat => "flat",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Nested => "Nested",
            Self::Flat => "Flat, virtualized",
        }
    }
}

/// The two sizes a tree has.
const SIZES: &[Size] = &[Size::SMALL, Size::MEDIUM];

const APPEARANCES: &[TreeAppearance] = &[
    TreeAppearance::Subtle,
    TreeAppearance::SubtleAlpha,
    TreeAppearance::Transparent,
];

fn appearance_segment(appearance: TreeAppearance) -> &'static str {
    match appearance {
        TreeAppearance::Subtle => "subtle",
        TreeAppearance::SubtleAlpha => "subtle-alpha",
        TreeAppearance::Transparent => "transparent",
        _ => unreachable!("the page shows the three appearances above"),
    }
}

fn appearance_label(appearance: TreeAppearance) -> &'static str {
    match appearance {
        TreeAppearance::Subtle => "Subtle",
        TreeAppearance::SubtleAlpha => "Subtle alpha",
        TreeAppearance::Transparent => "Transparent",
        _ => unreachable!("the page shows the three appearances above"),
    }
}

/// What a case exercises: the selection mode, whether the Files branch is
/// open, and which row is its target in what checked state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    CollapsedBranch,
    ExpandedBranch,
    Leaf,
    SingleSelected,
    SingleUnchecked,
    MultiChecked,
    MultiMixed,
    MultiUnchecked,
}

impl Variant {
    /// Every variant, in the reference's order.
    const ALL: &'static [Variant] = &[
        Variant::CollapsedBranch,
        Variant::ExpandedBranch,
        Variant::Leaf,
        Variant::SingleSelected,
        Variant::SingleUnchecked,
        Variant::MultiChecked,
        Variant::MultiMixed,
        Variant::MultiUnchecked,
    ];

    /// The selection, expansion and target segments.
    fn segments(self) -> [&'static str; 3] {
        match self {
            Self::CollapsedBranch => ["none", "collapsed", "branch"],
            Self::ExpandedBranch => ["none", "expanded", "branch"],
            Self::Leaf => ["none", "expanded", "leaf"],
            Self::SingleSelected => ["single", "expanded", "selected"],
            Self::SingleUnchecked => ["single", "expanded", "unchecked"],
            Self::MultiChecked => ["multiselect", "expanded", "checked"],
            Self::MultiMixed => ["multiselect", "expanded", "mixed"],
            Self::MultiUnchecked => ["multiselect", "expanded", "unchecked"],
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::CollapsedBranch => "No selection, the closed branch",
            Self::ExpandedBranch => "No selection, the open branch",
            Self::Leaf => "No selection, an item",
            Self::SingleSelected => "Single selection, the selected item",
            Self::SingleUnchecked => "Single selection, an item not selected",
            Self::MultiChecked => "Multiselect, a checked item",
            Self::MultiMixed => "Multiselect, the mixed branch",
            Self::MultiUnchecked => "Multiselect, an unchecked item",
        }
    }

    fn mode(self) -> TreeSelectionMode {
        match self {
            Self::CollapsedBranch | Self::ExpandedBranch | Self::Leaf => TreeSelectionMode::None,
            Self::SingleSelected | Self::SingleUnchecked => TreeSelectionMode::Single,
            Self::MultiChecked | Self::MultiMixed | Self::MultiUnchecked => {
                TreeSelectionMode::Multiselect
            }
        }
    }

    /// Whether the Files branch is open.
    fn expanded(self) -> bool {
        self != Self::CollapsedBranch
    }

    /// The number of the visible row a case's state belongs to: the branch
    /// or its first item.
    fn target(self) -> usize {
        match self {
            Self::CollapsedBranch | Self::ExpandedBranch | Self::MultiMixed => 0,
            _ => 1,
        }
    }

    /// The checked items. The reference gives the mixed branch its state and
    /// leaves the others' as they are, so these are given the same way.
    fn checked(self) -> Vec<(&'static str, TreeCheck)> {
        match self {
            Self::SingleSelected | Self::MultiChecked => vec![("reports", TreeCheck::Checked)],
            Self::MultiMixed => vec![("files", TreeCheck::Mixed), ("reports", TreeCheck::Checked)],
            _ => Vec::new(),
        }
    }
}

/// A tree of one of Fluent's stories, which fill the slots of a row: Aside,
/// IconBeforeAndAfter and Actions. Its rows are `row1`, `row2` and so on, in
/// the order they are drawn with every branch open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Story {
    Aside,
    Icons,
    Actions,
}

impl Story {
    const ALL: &'static [Story] = &[Story::Aside, Story::Icons, Story::Actions];

    fn segment(self) -> &'static str {
        match self {
            Self::Aside => "aside",
            Self::Icons => "icon-before-and-after",
            Self::Actions => "actions",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Aside => "Nested: an aside on each row",
            Self::Icons => "Nested: icons before and after the label",
            Self::Actions => "Nested: actions on every row, a branch's too",
        }
    }

    /// The states the reference publishes the story in. The pointer and the
    /// keyboard are on a branch of the Actions story: item 1-1.
    fn states(self) -> &'static [State] {
        match self {
            Self::Aside | Self::Icons => &[State::Rest],
            Self::Actions => &[State::Rest, State::Hover, State::Focus],
        }
    }

    /// The number of the visible row the case's state belongs to.
    fn target(self) -> usize {
        match self {
            Self::Aside | Self::Icons => 0,
            Self::Actions => 1,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Aside => "Aside",
            Self::Icons => "Icon Before & After",
            Self::Actions => "Actions",
        }
    }

    /// The story's items, its branches open as the reference page has them.
    fn items(self) -> Vec<TreeItem> {
        let item = TreeItem::new;
        match self {
            Self::Aside => vec![
                item("row1", "level 1, item 1")
                    .expanded(true)
                    .child(item("row2", "level 2, item 1"))
                    .child(item("row3", "level 2, item 2")),
                item("row4", "level 1, item 2").expanded(true).child(
                    item("row5", "level 2, item 1")
                        .expanded(true)
                        .child(item("row6", "level 3, item 1")),
                ),
            ],
            Self::Icons => vec![
                item("row1", "level 1, item 1")
                    .expanded(true)
                    .child(item("row2", "icon before"))
                    .child(item("row3", "icon before")),
                item("row4", "level 1, item 2")
                    .expanded(true)
                    .child(item("row5", "icon after")),
            ],
            Self::Actions => vec![
                item("row1", "item 1")
                    .expanded(true)
                    .child(
                        item("row2", "item 1-1")
                            .expanded(true)
                            .child(item("row3", "item 1-1-1"))
                            .child(item("row4", "item 1-1-2"))
                            .child(item("row5", "item 1-1-3")),
                    )
                    .child(item("row6", "item 1-2"))
                    .child(item("row7", "item 1-3")),
                item("row8", "item 2").child(item("row9", "item 2-1")),
            ],
        }
    }

    /// What a row of the story shows around its label.
    fn layout(self, row: &TreeRow, cx: &App) -> TreeItemLayout {
        let value = row.value().as_ref();
        let layout = TreeItemLayout::new();
        match self {
            // What the story's `AsideContent` renders: a red 16px glyph for
            // an important item, then the count of its messages.
            Self::Aside => {
                let (important, messages) = match value {
                    "row1" => (true, Some("3")),
                    "row2" => (true, None),
                    "row3" => (false, Some("2")),
                    "row4" => (true, Some("1")),
                    "row5" => (false, Some("1")),
                    _ => (false, None),
                };
                // Fluent's aside puts `spacingHorizontalXS` between its
                // children. Ours holds one element, so the row of them
                // carries the gap.
                let glyph = important.then(|| {
                    Icon::new(IconName::Important16)
                        .with_edge(Space::L.pixels())
                        .with_color(rgb(0xff0000).into())
                });
                // Fluent's is a `CounterBadge`, which this library draws as
                // a `Badge` holding the count.
                let badge = messages.map(|count| {
                    Badge::new(ElementId::Name(format!("{value}/messages").into()))
                        .label(count)
                        .with_color(BadgeColor::Danger)
                        .with_badge_size(BadgeSize::Small)
                });
                layout.aside(
                    div()
                        .flex()
                        .items_center()
                        .gap(cx.fluent().spacing.horizontal.xs)
                        .children(glyph)
                        .children(badge),
                )
            }
            Self::Icons => match value {
                "row1" | "row4" => layout
                    .icon(IconName::Image)
                    .icon_after(IconName::LockClosed),
                "row2" | "row3" => layout.icon(IconName::Person),
                _ => layout.icon_after(IconName::Warning),
            },
            // Fluent's `TreeItemLayout` makes the buttons in its actions
            // small, whatever size they were given. Ours are given it.
            Self::Actions => {
                let button = |name: &str, icon: IconName, label: &'static str| {
                    Button::new(ElementId::Name(format!("{value}/{name}").into()))
                        .icon(icon)
                        .subtle()
                        .with_size(FluentSize::Small)
                        .accessibility_label(label)
                };
                layout.actions(
                    div()
                        .flex()
                        .child(button("edit", IconName::Edit, "Edit"))
                        .child(button("more", IconName::MoreHorizontal, "More options")),
                )
            }
        }
    }
}

/// The states a tree is captured in. A tree item cannot be disabled.
const STATES: &[State] = &[State::Rest, State::Hover, State::Pressed, State::Focus];

/// One tree specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    form: Form,
    size: Size,
    appearance: TreeAppearance,
    variant: Variant,
    state: State,
    /// Whether the first item of the branch is a persona row.
    persona: bool,
    /// The story whose tree this is, in place of the Files branch.
    story: Option<Story>,
}

impl Spec {
    /// The one persona specimen of a form.
    fn persona(form: Form) -> Self {
        Self {
            form,
            size: Size::MEDIUM,
            appearance: TreeAppearance::Subtle,
            variant: Variant::Leaf,
            state: State::Rest,
            persona: true,
            story: None,
        }
    }

    /// One state of a story's tree.
    fn story(story: Story, state: State) -> Self {
        Self {
            form: Form::Nested,
            size: Size::MEDIUM,
            appearance: TreeAppearance::Subtle,
            variant: Variant::Leaf,
            state,
            persona: false,
            story: Some(story),
        }
    }

    fn case(self) -> Case {
        if let Some(story) = self.story {
            return Case::new(
                &[
                    PAGE.slug,
                    self.form.segment(),
                    story.segment(),
                    self.state.segment(),
                ],
                self.state,
                self.state.support(),
            );
        }
        if self.persona {
            return Case::new(
                &[PAGE.slug, self.form.segment(), "persona", "rest"],
                self.state,
                self.state.support(),
            );
        }
        let [selection, expansion, target] = self.variant.segments();
        Case::new(
            &[
                PAGE.slug,
                self.form.segment(),
                self.size.segment,
                appearance_segment(self.appearance),
                selection,
                expansion,
                target,
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }

    /// How tall a row is: what a virtualized tree has to be told. Fluent's
    /// rows are 24px in a small tree and 32px in a medium one or with a
    /// check box or radio button, and a persona row with two lines is 56px.
    fn row_height(self, row: &TreeRow) -> Pixels {
        if self.persona && row.value().as_ref() == "reports" {
            px(56.)
        } else if self.size == Size::SMALL && self.variant.mode() == TreeSelectionMode::None {
            Space::Xxl.pixels()
        } else {
            Space::Xxxl.pixels()
        }
    }
}

fn specs() -> impl Iterator<Item = Spec> {
    Form::ALL
        .iter()
        .flat_map(|form| {
            let plain = SIZES.iter().flat_map(move |size| {
                APPEARANCES.iter().flat_map(move |appearance| {
                    Variant::ALL.iter().flat_map(move |variant| {
                        STATES.iter().map(move |state| Spec {
                            form: *form,
                            size: *size,
                            appearance: *appearance,
                            variant: *variant,
                            state: *state,
                            persona: false,
                            story: None,
                        })
                    })
                })
            });
            plain.chain(std::iter::once(Spec::persona(*form)))
        })
        .chain(story_specs())
}

fn story_specs() -> impl Iterator<Item = Spec> {
    Story::ALL.iter().flat_map(|story| {
        story
            .states()
            .iter()
            .map(|state| Spec::story(*story, *state))
    })
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: cx.new(|cx| TreePage::new(Some(spec), cx)).into(),
        frame: Frame::Fit,
        keyboard_focus: spec.state == State::Focus,
    })
}

/// The state of one specimen: the Files branch holding Reports and Archive,
/// then Notes, with the keyboard on the case's target row.
fn state(spec: Spec, cx: &mut App) -> Entity<TreeState> {
    if let Some(story) = spec.story {
        return cx.new(|cx| {
            let mut state = TreeState::new(cx).with_items(story.items(), cx);
            state.set_cursor(story.target(), cx);
            state
        });
    }
    cx.new(|cx| {
        let reports = if spec.persona {
            "Alex Morgan"
        } else {
            "Reports"
        };
        let mut state = TreeState::new(cx)
            .with_selection_mode(spec.variant.mode())
            .with_checked(spec.variant.checked())
            .with_items(
                [
                    TreeItem::new("files", "Files")
                        .expanded(spec.variant.expanded())
                        .child(TreeItem::new("reports", reports))
                        .child(TreeItem::new("archive", "Archive")),
                    TreeItem::new("notes", "Notes"),
                ],
                cx,
            );
        state.set_cursor(spec.variant.target(), cx);
        state
    })
}

/// One of the reference page's glyphs, which are not among the bundled
/// ones: Fluent System Icons' `folder_20_regular` and `document_20_regular`,
/// at the 20px an icon before a tree item's label is drawn at.
fn glyph(data: &[u8], cx: &App) -> Svg {
    use gpui_fluent_ui::prelude::FluentBuilder as _;
    svg()
        .data(data)
        .size(cx.fluent().font_size.base_500)
        .flex_none()
        .when(!cx.fluent().appearance.is_high_contrast(), |svg| {
            svg.text_color(cx.fluent().colors.neutral_foreground_2)
        })
}

/// What a row of the specimen shows: a folder before Files and a document
/// before the others, a More actions button on Reports, and in the persona
/// specimen a person in place of Reports.
fn layout(spec: Spec, row: &TreeRow, cx: &App) -> TreeItemLayout {
    if let Some(story) = spec.story {
        return story.layout(row, cx);
    }
    match row.value().as_ref() {
        "files" => TreeItemLayout::new().icon_element(glyph(FOLDER, cx)),
        "reports" if spec.persona => TreeItemLayout::new()
            .media(Avatar::new("avatar").name("Alex Morgan"))
            .description("Product design"),
        "reports" => TreeItemLayout::new()
            .icon_element(glyph(DOCUMENT, cx))
            .actions(
                Button::new("more")
                    .icon(IconName::MoreHorizontal)
                    .subtle()
                    .with_size(FluentSize::Small)
                    .accessibility_label("More actions"),
            ),
        _ => TreeItemLayout::new().icon_element(glyph(DOCUMENT, cx)),
    }
}

/// Every tree specimen, or one of them.
///
/// Each specimen has a state of its own, as each tree on the reference page
/// has. A click changes it, as it does there.
struct TreePage {
    isolated: Option<Spec>,
    states: Vec<(Spec, Entity<TreeState>)>,
    /// Whether an isolated focus specimen has had focus moved into it.
    focused: bool,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl TreePage {
    fn new(isolated: Option<Spec>, cx: &mut App) -> Self {
        let states = match isolated {
            Some(spec) => vec![(spec, state(spec, cx))],
            None => specs().map(|spec| (spec, state(spec, cx))).collect(),
        };
        Self {
            isolated,
            states,
            focused: false,
            scroll: ScrollHandle::new(),
        }
    }

    /// The specimen of one case: what the reference page renders under that
    /// name. Every case is the same tree, 270px wide.
    fn specimen(&self, spec: Spec, cx: &App) -> AnyElement {
        let Some((_, state)) = self.states.iter().find(|(held, _)| *held == spec) else {
            return div().into_any_element();
        };
        let tree = Tree::new(spec.case().element_id(), state)
            .accessibility_label(spec.story.map_or("Files", Story::label))
            .with_size(spec.size.tier)
            .with_appearance(spec.appearance)
            .item(move |row, _, cx| layout(spec, row, cx))
            .w(px(270.));
        match spec.form {
            Form::Nested => tree.into_any_element(),
            // A virtualized tree has no rows to take its height from: it is
            // given the height of its rows, 2px apart.
            Form::Flat => {
                let rows = state.read(cx).rows();
                let height = rows
                    .iter()
                    .map(|row| spec.row_height(row))
                    .fold(Pixels::ZERO, |sum, height| sum + height)
                    + Space::Xxs.pixels() * rows.len().saturating_sub(1) as f32;
                tree.virtualized_by(move |row| spec.row_height(row))
                    .h(height)
                    .into_any_element()
            }
        }
    }
}

impl Render for TreePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            // A focus case's tree takes focus the way a keyboard user gives
            // it one: Tab. The keyboard is already on the target row.
            if spec.state == State::Focus && !self.focused {
                self.focused = true;
                cx.on_next_frame(window, |_, window, cx| window.focus_next(cx));
            }
            return self.specimen(spec, cx);
        }

        let columns: Vec<&'static str> = APPEARANCES
            .iter()
            .map(|appearance| appearance_label(*appearance))
            .collect();
        let mut groups = Vec::new();
        for form in Form::ALL {
            for size in SIZES {
                for variant in Variant::ALL {
                    let rows = specimen::state_rows(STATES)
                        .map(|state| {
                            let cells: Vec<AnyElement> = APPEARANCES
                                .iter()
                                .map(|appearance| {
                                    self.specimen(
                                        Spec {
                                            form: *form,
                                            size: *size,
                                            appearance: *appearance,
                                            variant: *variant,
                                            state,
                                            persona: false,
                                            story: None,
                                        },
                                        cx,
                                    )
                                })
                                .collect();
                            Row::for_state(state, true, cells)
                        })
                        .collect();
                    groups.push(specimen::states(
                        format!("{}, {}: {}", form.title(), size.label, variant.title()),
                        // 18rem: room for the reference's 270px tree.
                        specimen::matrix(&columns, rows, Lane::Rems(18.)),
                    ));
                }
            }
            let persona = Spec::persona(*form);
            groups.push(specimen::figure(
                format!("{}: a persona row", form.title()),
                self.specimen(persona, cx),
            ));
        }

        // The slots of a row, as Fluent's stories fill them: one tree per
        // state the reference publishes.
        for story in Story::ALL {
            let labels: Vec<&'static str> = story
                .states()
                .iter()
                .map(|state| match state {
                    State::Hover => "Hover",
                    State::Focus => "Focus",
                    _ => "Rest",
                })
                .collect();
            let cells = story
                .states()
                .iter()
                .map(|state| self.specimen(Spec::story(*story, *state), cx))
                .collect();
            groups.push(specimen::states(
                story.title(),
                specimen::matrix(
                    &labels,
                    vec![Row::new("Medium, subtle", cells)],
                    Lane::Rems(18.),
                ),
            ));
        }

        let header = specimen::page_header(
            PAGE.label,
            "Show a hierarchy of items and let people expand branches to explore deeper levels.",
        )
        .examples([
            example!(lead, tree::lead(window, cx)),
            example!("Checked items", tree::checks(window, cx)),
            example!("Row context menus", tree::context_menus(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
