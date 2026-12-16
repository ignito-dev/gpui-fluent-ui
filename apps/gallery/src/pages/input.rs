//! The Input page.

use std::collections::HashMap;

use gpui_fluent_ui::base::input::InputState;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, FluentSize, Icon, IconName, Input, InputAppearance, Sizable as _, Text, TextRole,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, ElementId, Entity, Hsla, IntoElement,
    Pixels, Render, ScrollHandle, SharedString, Window,
};

use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "input",
    label: "Input",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| InputPage::new(specs().collect(), Shown::Page, window, cx))
            .into()
    },
    specimen: |case, window, cx| {
        let spec = find(case)?;
        Some(isolated(spec, Shown::Alone, window, cx))
    },
    isolate,
};

const APPEARANCES: &[(InputAppearance, &str, &str)] = &[
    (InputAppearance::Outline, "outline", "Outline"),
    (InputAppearance::Underline, "underline", "Underline"),
    (
        InputAppearance::FilledDarker,
        "filled-darker",
        "Filled darker",
    ),
    (
        InputAppearance::FilledLighter,
        "filled-lighter",
        "Filled lighter",
    ),
];

/// What a field holds, which is the fourth segment of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    Value,
    Placeholder,
    Invalid,
    /// A value, and an icon before it.
    Before,
    /// A value, and a small transparent button after it.
    After,
    /// A value between two texts.
    BeforeAfter,
}

impl Content {
    fn segment(self) -> &'static str {
        match self {
            Self::Value => "value",
            Self::Placeholder => "placeholder",
            Self::Invalid => "invalid",
            Self::Before => "content-before",
            Self::After => "content-after",
            Self::BeforeAfter => "content-before-after",
        }
    }

    /// The states the reference publishes this content in. A readonly field
    /// is not published as invalid.
    fn states(self) -> &'static [State] {
        match self {
            Self::Value | Self::Placeholder => State::FIELD,
            Self::Invalid => State::FIELD_INVALID,
            // The slots are published one case at a time: see `slot_specs`.
            Self::Before | Self::After | Self::BeforeAfter => &[State::Rest],
        }
    }
}

/// The colours a specimen is composed with, which the theme gives the page.
#[derive(Clone, Copy)]
struct Colors {
    /// What a filled-lighter field is shown on.
    surface: Hsla,
    /// An icon in a slot of a field, and of a disabled field.
    slot: Hsla,
    slot_disabled: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let colors = &cx.fluent().colors;
        Self {
            surface: colors.neutral_background_3,
            slot: colors.neutral_foreground_3,
            slot_disabled: colors.neutral_foreground_disabled,
        }
    }
}

/// The edge Fluent's slot gives an icon nobody has sized.
fn slot_icon_edge(size: FluentSize) -> Pixels {
    match size {
        FluentSize::Small => Space::L.pixels(),
        FluentSize::Large => Space::Xxl.pixels(),
        _ => Space::Xl.pixels(),
    }
}

/// A presentational text in a slot, as Fluent's story writes it:
/// `<Text size={400}>`.
fn slot_text(text: &'static str) -> Text {
    Text::new(text)
        .with_role(TextRole::Body2)
        .presentational(true)
}

/// One field specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: InputAppearance,
    size: Size,
    content: Content,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                appearance_segment(self.appearance),
                self.size.segment,
                self.content.segment(),
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// How a page of field specimens is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// Every specimen, in the gallery's matrices.
    Page,
    /// One specimen and nothing else.
    Alone,
    /// One specimen and nothing else, focused when it is built if its case is
    /// a focus case.
    AloneFocused,
}

fn appearance_segment(appearance: InputAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("outline", |(_, segment, _)| segment)
}

/// Every field specimen, in the reference's order: the value grid, the
/// placeholder and invalid rows at medium, then the extra sizes.
fn specs() -> impl Iterator<Item = Spec> {
    let grid = |content: Content, sizes: &'static [Size]| {
        APPEARANCES.iter().flat_map(move |(appearance, _, _)| {
            sizes.iter().flat_map(move |size| {
                content.states().iter().map(move |state| Spec {
                    appearance: *appearance,
                    size: *size,
                    content,
                    state: *state,
                })
            })
        })
    };
    grid(Content::Value, Size::ALL)
        .chain(grid(Content::Placeholder, &[Size::MEDIUM]))
        .chain(grid(Content::Invalid, &[Size::MEDIUM]))
        .chain(extra_specs())
        .chain(slot_specs())
}

/// The outline field with content in its slots, as Fluent's
/// ContentBeforeAfter story fills them.
fn slot_specs() -> impl Iterator<Item = Spec> {
    [
        (Size::MEDIUM, Content::Before, State::Rest),
        (Size::MEDIUM, Content::Before, State::Disabled),
        (Size::MEDIUM, Content::After, State::Rest),
        (Size::MEDIUM, Content::BeforeAfter, State::Rest),
        (Size::MEDIUM, Content::BeforeAfter, State::Disabled),
        (Size::SMALL, Content::Before, State::Rest),
        (Size::LARGE, Content::Before, State::Rest),
    ]
    .into_iter()
    .map(|(size, content, state)| Spec {
        appearance: InputAppearance::Outline,
        size,
        content,
        state,
    })
}

/// The outline appearance's placeholder and invalid content at the two sizes
/// the medium rows do not cover.
fn extra_specs() -> impl Iterator<Item = Spec> {
    [Size::SMALL, Size::LARGE].into_iter().flat_map(|size| {
        [Content::Placeholder, Content::Invalid].map(|content| Spec {
            appearance: InputAppearance::Outline,
            size,
            content,
            state: State::Rest,
        })
    })
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, shown: Shown, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| InputPage::new(vec![spec], shown, window, cx))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, Shown::AloneFocused, window, cx),
        frame: Frame::Fit,
        keyboard_focus: spec.state == State::Focus,
    })
}

/// Every field specimen, or one of them, with the editor state each retains.
struct InputPage {
    /// One retained editor per specimen, keyed by case name.
    states: HashMap<SharedString, Entity<InputState>>,
    /// The one specimen an isolated page shows.
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl InputPage {
    fn new(specs: Vec<Spec>, shown: Shown, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let states = specs
            .iter()
            .map(|spec| {
                let state = cx.new(|cx| {
                    let state = InputState::new(window, cx);
                    match spec.content {
                        Content::Value
                        | Content::Before
                        | Content::After
                        | Content::BeforeAfter => state.default_value("Value text"),
                        Content::Placeholder => state.placeholder("Placeholder"),
                        Content::Invalid => state.default_value("Not a valid value"),
                    }
                });
                state.update(cx, |state, cx| match spec.state {
                    State::Disabled => state.set_disabled(true, cx),
                    State::Readonly => state.set_readonly(true, cx),
                    // Only a specimen shown alone in a real window takes focus
                    // when it is built: the page must not steal it from the
                    // navigation, and the comparison suite tabs to it.
                    State::Focus if shown == Shown::AloneFocused => state.focus(window, cx),
                    _ => {}
                });
                (spec.case().name().clone(), state)
            })
            .collect();
        Self {
            states,
            isolated: (shown != Shown::Page).then(|| specs[0]),
            scroll: ScrollHandle::new(),
        }
    }

    fn specimen(&self, spec: Spec, colors: Colors) -> AnyElement {
        let case = spec.case();
        let Some(state) = self.states.get(case.name()) else {
            return specimen::empty_cell();
        };
        let control = Input::new(state)
            .with_appearance(spec.appearance)
            .with_size(spec.size.tier)
            .invalid(spec.content == Content::Invalid)
            .accessibility_label(case.name().clone());
        let control = match spec.content {
            // A glyph is painted in its own colour, so the page gives the
            // icon what Fluent's slot gives its own.
            Content::Before => control.before(
                Icon::new(IconName::Person)
                    .with_edge(slot_icon_edge(spec.size.tier))
                    .with_color(if spec.state == State::Disabled {
                        colors.slot_disabled
                    } else {
                        colors.slot
                    }),
            ),
            Content::After => control.after(
                Button::new(ElementId::Name(format!("{}/voice", case.name()).into()))
                    .transparent()
                    .small()
                    .icon(Icon::new(IconName::Mic))
                    .accessibility_label("Enter by voice"),
            ),
            Content::BeforeAfter => control.before(slot_text("$")).after(slot_text(".00")),
            Content::Value | Content::Placeholder | Content::Invalid => control,
        };
        // A filled-lighter field has the page's own fill: it is shown on
        // Background 3, as Fluent's Appearance story shows it.
        if spec.appearance == InputAppearance::FilledLighter {
            on_surface(&case, control, colors.surface)
        } else {
            control.into_any_element()
        }
    }

    /// One row per state, one column per item of `columns`.
    fn rows<T: Copy>(
        &self,
        colors: Colors,
        states: &[State],
        columns: &[T],
        spec: impl Fn(T, State) -> Spec,
    ) -> Vec<Row> {
        specimen::state_rows(states)
            .map(|state| {
                let cells = columns
                    .iter()
                    .map(|column| self.specimen(spec(*column, state), colors))
                    .collect();
                Row::for_state(state, false, cells)
            })
            .collect()
    }
}

impl Render for InputPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = Colors::new(cx);
        if let Some(spec) = self.isolated {
            return self.specimen(spec, colors);
        }

        let sizes: Vec<&'static str> = Size::ALL.iter().map(|size| size.label).collect();
        let appearances: Vec<&'static str> =
            APPEARANCES.iter().map(|(_, _, label)| *label).collect();

        // One group per appearance: the value grid.
        let by_appearance = APPEARANCES.iter().map(|(appearance, _, label)| {
            let rows = self.rows(colors, State::FIELD, Size::ALL, |size, state| Spec {
                appearance: *appearance,
                size,
                content: Content::Value,
                state,
            });
            specimen::states(
                format!("{label}, with a value"),
                specimen::matrix(&sizes, rows, Lane::FieldLarge),
            )
        });

        // One group per other content, at medium, across the appearances.
        let by_content = [
            (Content::Placeholder, "Placeholder, medium"),
            (Content::Invalid, "Invalid, medium"),
        ]
        .map(|(content, title)| {
            let rows = self.rows(
                colors,
                content.states(),
                APPEARANCES,
                |(appearance, _, _), state| Spec {
                    appearance,
                    size: Size::MEDIUM,
                    content,
                    state,
                },
            );
            specimen::states(title, specimen::matrix(&appearances, rows, Lane::Field))
        });

        // The outline appearance's other content at the other two sizes.
        let extra_rows = [Content::Placeholder, Content::Invalid]
            .map(|content| {
                let cells = [Size::SMALL, Size::LARGE]
                    .map(|size| {
                        self.specimen(
                            Spec {
                                appearance: InputAppearance::Outline,
                                size,
                                content,
                                state: State::Rest,
                            },
                            colors,
                        )
                    })
                    .into();
                let label = match content {
                    Content::Invalid => "Invalid",
                    _ => "Placeholder",
                };
                Row::new(label, cells)
            })
            .into();
        let extra = specimen::states(
            "Outline, placeholder and invalid, small and large",
            specimen::matrix(
                &[Size::SMALL.label, Size::LARGE.label],
                extra_rows,
                Lane::FieldLarge,
            ),
        );

        // The outline field with content in its slots.
        let slot = |size: Size, content: Content, state: State| {
            self.specimen(
                Spec {
                    appearance: InputAppearance::Outline,
                    size,
                    content,
                    state,
                },
                colors,
            )
        };
        let slot_rows = vec![
            Row::for_state(
                State::Rest,
                false,
                vec![
                    slot(Size::MEDIUM, Content::Before, State::Rest),
                    slot(Size::MEDIUM, Content::After, State::Rest),
                    slot(Size::MEDIUM, Content::BeforeAfter, State::Rest),
                ],
            ),
            Row::for_state(
                State::Disabled,
                false,
                vec![
                    slot(Size::MEDIUM, Content::Before, State::Disabled),
                    specimen::empty_cell(),
                    slot(Size::MEDIUM, Content::BeforeAfter, State::Disabled),
                ],
            ),
        ];
        let slot_sizes = vec![Row::new(
            "Icon before",
            vec![
                slot(Size::SMALL, Content::Before, State::Rest),
                slot(Size::LARGE, Content::Before, State::Rest),
            ],
        )];
        let slots = specimen::states(
            "Outline, content before and after the text",
            specimen::matrix(
                &["Icon before", "Button after", "Text before and after"],
                slot_rows,
                Lane::FieldLarge,
            ),
        );
        let slot_sizes = specimen::states(
            "Outline, content before and after the text, small and large",
            specimen::matrix(
                &[Size::SMALL.label, Size::LARGE.label],
                slot_sizes,
                Lane::FieldLarge,
            ),
        );

        let groups = by_appearance
            .chain(by_content)
            .chain([extra, slots, slot_sizes]);

        let header = specimen::page_header(
            PAGE.label,
            "Use an input for a single line of text and keep its label visible as people type.",
        )
        .examples([
            example!(lead, input::lead(window, cx)),
            example!("Appearance", input::appearances(window, cx)),
            example!("Size", input::sizes(window, cx)),
            example!("Content before and after", input::content(window, cx)),
            example!("Validation", input::validation(window, cx)),
            example!("Read-only and disabled", input::unavailable(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
