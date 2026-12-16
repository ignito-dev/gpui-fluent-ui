//! The Textarea page.

use std::collections::HashMap;

use gpui_fluent_ui::base::input::TextareaState;
use gpui_fluent_ui::component::{
    FluentSize, Sizable as _, TextRole, Textarea, TextareaAppearance, TextareaResize,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Hsla, IntoElement, Pixels, Render,
    ScrollHandle, SharedString, Styled as _, Window, px,
};

use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "textarea",
    label: "Textarea",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| TextareaPage::new(specs().collect(), Shown::Page, window, cx))
            .into()
    },
    specimen: |case, window, cx| {
        let spec = find(case)?;
        Some(isolated(spec, Shown::Alone, window, cx))
    },
    isolate,
};

const APPEARANCES: &[(TextareaAppearance, &str, &str)] = &[
    (TextareaAppearance::Outline, "outline", "Outline"),
    (
        TextareaAppearance::FilledDarker,
        "filled-darker",
        "Filled darker",
    ),
    (
        TextareaAppearance::FilledLighter,
        "filled-lighter",
        "Filled lighter",
    ),
    (
        TextareaAppearance::FilledDarkerShadow,
        "filled-darker-shadow",
        "Filled darker, shadow",
    ),
    (
        TextareaAppearance::FilledLighterShadow,
        "filled-lighter-shadow",
        "Filled lighter, shadow",
    ),
];

const RESIZES: &[(TextareaResize, &str, &str)] = &[
    (TextareaResize::None, "resize-none", "None"),
    (TextareaResize::Both, "resize-both", "Both"),
    (
        TextareaResize::Horizontal,
        "resize-horizontal",
        "Horizontal",
    ),
    (TextareaResize::Vertical, "resize-vertical", "Vertical"),
];

/// What a textarea holds or shows off, which is the fourth segment of its
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    Value,
    Placeholder,
    Invalid,
    /// A value, in a textarea with this `resize`.
    Resize(TextareaResize),
}

impl Content {
    fn segment(self) -> &'static str {
        match self {
            Self::Value => "value",
            Self::Placeholder => "placeholder",
            Self::Invalid => "invalid",
            Self::Resize(resize) => RESIZES
                .iter()
                .find(|(candidate, _, _)| *candidate == resize)
                .map_or("resize-none", |(_, segment, _)| segment),
        }
    }

    /// The states the reference publishes this content in. A readonly
    /// textarea is not published as invalid, and the `resize` settings are
    /// published at rest.
    fn states(self) -> &'static [State] {
        match self {
            Self::Value | Self::Placeholder => State::FIELD,
            Self::Invalid => State::FIELD_INVALID,
            Self::Resize(_) => &[State::Rest],
        }
    }
}

/// One textarea specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: TextareaAppearance,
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

/// How a page of textarea specimens is shown.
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

fn appearance_segment(appearance: TextareaAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("outline", |(_, segment, _)| segment)
}

/// The width the reference's textarea has at each size. Fluent sets none: it
/// is a browser's twenty columns of the textarea's font, and the component's
/// own unsized width is another, so the page gives every specimen the
/// reference's.
fn reference_width(size: FluentSize) -> Pixels {
    match size {
        FluentSize::Small => px(193.),
        FluentSize::Large => px(250.),
        // Medium, and any size the library adds before the reference
        // measures it.
        _ => px(221.),
    }
}

/// Every textarea specimen, in the reference's order: the value grid, the
/// placeholder and invalid rows at medium, then the `resize` settings.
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
        .chain(RESIZES.iter().map(|(resize, _, _)| resize_spec(*resize)))
}

/// The outline, medium textarea with a `resize` setting.
fn resize_spec(resize: TextareaResize) -> Spec {
    Spec {
        appearance: TextareaAppearance::Outline,
        size: Size::MEDIUM,
        content: Content::Resize(resize),
        state: State::Rest,
    }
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
    cx.new(|cx| TextareaPage::new(vec![spec], shown, window, cx))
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

/// Every textarea specimen, or one of them, with the editor state each
/// retains.
struct TextareaPage {
    /// One retained editor per specimen, keyed by case name.
    states: HashMap<SharedString, Entity<TextareaState>>,
    /// The one specimen an isolated page shows.
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl TextareaPage {
    fn new(specs: Vec<Spec>, shown: Shown, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let states = specs
            .iter()
            .map(|spec| {
                let state = cx.new(|cx| {
                    let state = TextareaState::new(window, cx);
                    match spec.content {
                        Content::Value | Content::Resize(_) => state.default_value("Value text"),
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

    fn specimen(
        &self,
        spec: Spec,
        surface: Hsla,
        reference_line_height: Option<Pixels>,
    ) -> AnyElement {
        let case = spec.case();
        let Some(state) = self.states.get(case.name()) else {
            return specimen::empty_cell();
        };
        let resize = match spec.content {
            Content::Resize(resize) => resize,
            _ => TextareaResize::None,
        };
        let control = Textarea::new(state)
            .with_appearance(spec.appearance)
            .with_size(spec.size.tier)
            .with_resize(resize)
            .invalid(spec.content == Content::Invalid)
            .accessibility_label(case.name().clone())
            .w(reference_width(spec.size.tier));
        let control = match reference_line_height {
            Some(height) => control.line_height(height),
            None => control,
        };
        // A filled-lighter field has the page's own fill: it is shown on
        // Background 3, as Fluent's Appearance story shows it.
        if matches!(
            spec.appearance,
            TextareaAppearance::FilledLighter | TextareaAppearance::FilledLighterShadow
        ) {
            on_surface(&case, control, surface)
        } else {
            control.into_any_element()
        }
    }

    /// One row per state, one column per item of `columns`.
    fn rows<T: Copy>(
        &self,
        surface: Hsla,
        states: &[State],
        columns: &[T],
        spec: impl Fn(T, State) -> Spec,
    ) -> Vec<Row> {
        specimen::state_rows(states)
            .map(|state| {
                let cells = columns
                    .iter()
                    .map(|column| self.specimen(spec(*column, state), surface, None))
                    .collect();
                Row::for_state(state, false, cells)
            })
            .collect()
    }
}

impl Render for TextareaPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = cx.fluent().colors.neutral_background_3;
        if let Some(spec) = self.isolated {
            // The isolated specimens match React's per-size text tokens, just
            // as they match its column widths. The page and app screenshots
            // use the theme's tighter editor spacing.
            let token = TextRole::for_control(spec.size.tier).token(cx.fluent());
            return self.specimen(spec, surface, Some(token.line_height));
        }

        let sizes: Vec<&'static str> = Size::ALL.iter().map(|size| size.label).collect();
        let appearances: Vec<&'static str> =
            APPEARANCES.iter().map(|(_, _, label)| *label).collect();

        // One group per appearance: the value grid.
        let by_appearance = APPEARANCES.iter().map(|(appearance, _, label)| {
            let rows = self.rows(surface, State::FIELD, Size::ALL, |size, state| Spec {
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
                surface,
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

        // The outline appearance with each `resize` setting.
        let resize_labels: Vec<&'static str> = RESIZES.iter().map(|(_, _, label)| *label).collect();
        let resize_rows = self.rows(surface, &[State::Rest], RESIZES, |(resize, _, _), _| {
            resize_spec(resize)
        });
        let resizes = specimen::states(
            "Resize, outline, medium",
            specimen::matrix(&resize_labels, resize_rows, Lane::Field),
        );

        let header = specimen::page_header(
            PAGE.label,
            "Give people room to write a response that spans multiple lines.",
        )
        .examples([
            example!(lead, textarea::lead(window, cx)),
            example!("Resizable", textarea::resizable(window, cx)),
            example!("Filled", textarea::filled(window, cx)),
        ]);
        let groups = by_appearance.chain(by_content).chain([resizes]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
