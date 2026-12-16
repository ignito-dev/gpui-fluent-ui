//! The Card page.

use gpui_fluent_ui::assets::{FluentIcon, IconName};
use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::component::{
    Button, Card, CardAppearance, CardFooter, CardHeader, CardPreview, Checkbox, Icon,
    Sizable as _, Text, TextRole,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement, Render, ScrollHandle, Styled as _, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "card",
    label: "Card",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| CardPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

const APPEARANCES: &[(CardAppearance, &str, &str)] = &[
    (CardAppearance::Filled, "filled", "Filled"),
    (
        CardAppearance::FilledAlternative,
        "filled-alternative",
        "Filled alternative",
    ),
    (CardAppearance::Outline, "outline", "Outline"),
    (CardAppearance::Subtle, "subtle", "Subtle"),
];

/// The two orientations, by whether the card is horizontal.
const ORIENTATIONS: &[(bool, &str)] = &[(false, "vertical"), (true, "horizontal")];

/// What a card is, and what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// No handlers: a container.
    Static,
    /// A button.
    Interactive,
    /// A toggle, not selected.
    SelectableUnselected,
    /// A toggle, selected.
    SelectableSelected,
    /// A toggle with a visible checkbox over its corner, not selected.
    CheckboxUnselected,
    /// The same, selected.
    CheckboxSelected,
    /// A card with a preview, a full header, body text and a footer.
    Layout,
}

impl Kind {
    fn segment(self) -> &'static str {
        match self {
            Kind::Static | Kind::Layout => "static",
            Kind::Interactive => "interactive",
            Kind::SelectableUnselected => "selectable-unselected",
            Kind::SelectableSelected => "selectable-selected",
            Kind::CheckboxUnselected => "selectable-checkbox-unselected",
            Kind::CheckboxSelected => "selectable-checkbox-selected",
        }
    }

    /// Whether the card is selectable, and selected.
    fn selection(self) -> Option<bool> {
        match self {
            Kind::SelectableUnselected | Kind::CheckboxUnselected => Some(false),
            Kind::SelectableSelected | Kind::CheckboxSelected => Some(true),
            Kind::Static | Kind::Interactive | Kind::Layout => None,
        }
    }
}

/// The kinds published in every state, at medium and vertical.
const INTERACTIVE_KINDS: &[(Kind, &str)] = &[
    (Kind::Interactive, "Interactive"),
    (Kind::SelectableUnselected, "Selectable"),
    (Kind::SelectableSelected, "Selected"),
];

/// One card specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: CardAppearance,
    size: Size,
    horizontal: bool,
    kind: Kind,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        let orientation = if self.horizontal {
            "horizontal"
        } else {
            "vertical"
        };
        let appearance = if self.kind == Kind::Layout {
            "layout"
        } else {
            appearance_segment(self.appearance)
        };
        Case::new(
            &[
                PAGE.slug,
                appearance,
                self.size.segment,
                orientation,
                self.kind.segment(),
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

fn appearance_segment(appearance: CardAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("filled", |(_, segment, _)| segment)
}

fn static_spec(appearance: CardAppearance, size: Size, horizontal: bool) -> Spec {
    Spec {
        appearance,
        size,
        horizontal,
        kind: Kind::Static,
        state: State::Rest,
    }
}

fn interactive_spec(appearance: CardAppearance, kind: Kind, state: State) -> Spec {
    Spec {
        appearance,
        size: Size::MEDIUM,
        horizontal: false,
        kind,
        state,
    }
}

fn layout_spec(size: Size, horizontal: bool) -> Spec {
    Spec {
        appearance: CardAppearance::Filled,
        size,
        horizontal,
        kind: Kind::Layout,
        state: State::Rest,
    }
}

/// Every specimen, in the reference's order.
fn specs() -> impl Iterator<Item = Spec> {
    let statics = APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        Size::ALL.iter().flat_map(move |size| {
            ORIENTATIONS
                .iter()
                .map(move |(horizontal, _)| static_spec(*appearance, *size, *horizontal))
        })
    });
    let interactive = APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        INTERACTIVE_KINDS.iter().flat_map(move |(kind, _)| {
            State::CONTROL
                .iter()
                .map(move |state| interactive_spec(*appearance, *kind, *state))
        })
    });
    let checkboxes = [Kind::CheckboxUnselected, Kind::CheckboxSelected]
        .into_iter()
        .map(|kind| interactive_spec(CardAppearance::Filled, kind, State::Rest));
    let layouts = ORIENTATIONS.iter().flat_map(|(horizontal, _)| {
        Size::ALL
            .iter()
            .map(move |size| layout_spec(*size, *horizontal))
    });
    statics.chain(interactive).chain(checkboxes).chain(layouts)
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone, focusable through `handle`.
fn isolated(spec: Spec, handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|_| CardPage::new(Some((spec, handle)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    let handle = cx.focus_handle().tab_stop(true);
    if keyboard_focus {
        window.focus(&handle, cx);
    }
    Some(Isolation {
        view: isolated(spec, handle, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Keep reference values fixed to their cases and retain each isolated specimen’s
/// focus handle across renders.
struct CardPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl CardPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The header every grid card holds: a title over a description.
fn header() -> CardHeader {
    CardHeader::new()
        .header(Text::new("Card title").with_role(TextRole::Body1Strong))
        .description(Text::new("Description").with_role(TextRole::Caption1))
}

/// The reference's icon-only menu button.
fn more(id: &'static str) -> Button {
    Button::new(id)
        .icon(IconName::MoreHorizontal)
        .transparent()
        .accessibility_label("More")
}

/// The ids the reference page gives the content it puts in a card's slots.
const PREVIEW_LOGO_CONTENT: &str = "previewLogoContent";
const HEADER_IMAGE_CONTENT: &str = "headerImageContent";
const BODY: &str = "body";

/// A card holding a preview, a full header, body text and a footer.
fn layout_card(spec: Spec, cx: &App) -> Card {
    let colors = &cx.fluent().colors;
    // The reference's own boxes, which stand for an image and a logo.
    let swatch = |id: &'static str, color| div().id(id).test_support().size(px(32.)).bg(color);
    let preview = CardPreview::new()
        .bg(colors.neutral_background_5)
        .logo(swatch(PREVIEW_LOGO_CONTENT, colors.brand_background))
        .child(div().size_full());
    let preview = if spec.horizontal {
        preview.w(px(128.)).h(px(128.))
    } else {
        preview.h(px(120.))
    };
    let card = Card::new(spec.case().element_id())
        .with_size(spec.size.tier)
        .axis(if spec.horizontal {
            Axis::Horizontal
        } else {
            Axis::Vertical
        })
        .preview(preview)
        .header(
            CardHeader::new()
                .image(swatch(HEADER_IMAGE_CONTENT, colors.brand_background_2))
                .header(Text::new("Card title").with_role(TextRole::Body1Strong))
                .description(Text::new("Description").with_role(TextRole::Caption1))
                .action(more("header-more")),
        );
    let card = if spec.horizontal {
        card.w(px(520.)).h(px(128.))
    } else {
        card.w(px(320.)).child(
            div()
                .id(BODY)
                .test_support()
                .child(Text::new("Body text of the card.")),
        )
    };
    card.footer(
        CardFooter::new()
            .action(more("footer-more"))
            .child(
                Button::new("reply")
                    .icon_element(Icon::new(FluentIcon::ARROW_REPLY_16_REGULAR).with_edge(px(16.)))
                    .label("Reply"),
            )
            .child(
                Button::new("share")
                    .icon_element(Icon::new(FluentIcon::SHARE_16_REGULAR).with_edge(px(16.)))
                    .label("Share"),
            ),
    )
}

fn specimen(spec: Spec, focus: Option<&FocusHandle>, cx: &App) -> Card {
    if spec.kind == Kind::Layout {
        return layout_card(spec, cx);
    }
    let card = Card::new(spec.case().element_id())
        .with_appearance(spec.appearance)
        .with_size(spec.size.tier)
        .axis(if spec.horizontal {
            Axis::Horizontal
        } else {
            Axis::Vertical
        })
        .disabled(spec.state.is_disabled())
        .w(px(240.))
        .header(header());
    let card = match spec.kind.selection() {
        Some(selected) => card
            .selected(selected)
            .on_selection_change(|_, _, _| {})
            .accessibility_label("Card title"),
        None if spec.kind == Kind::Interactive => card
            .on_click(|_, _, _| {})
            .accessibility_label("Card title"),
        None => card,
    };
    let card = if matches!(spec.kind, Kind::CheckboxUnselected | Kind::CheckboxSelected) {
        card.floating_action(
            Checkbox::new("checkbox")
                .accessibility_label("Select card")
                .checked(spec.kind == Kind::CheckboxSelected),
        )
    } else {
        card
    };
    match focus {
        Some(handle) => card.track_focus(handle),
        None => card,
    }
}

impl Render for CardPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle), cx).into_any_element();
        }

        let static_columns = [
            "Small, vertical",
            "Small, horizontal",
            "Medium, vertical",
            "Medium, horizontal",
            "Large, vertical",
            "Large, horizontal",
        ];
        let statics = APPEARANCES.iter().map(|(appearance, _, title)| {
            let cells: Vec<AnyElement> = Size::ALL
                .iter()
                .flat_map(|size| {
                    ORIENTATIONS.iter().map(|(horizontal, _)| {
                        specimen(static_spec(*appearance, *size, *horizontal), None, cx)
                            .into_any_element()
                    })
                })
                .collect();
            specimen::states(
                format!("{title}, static"),
                specimen::matrix(
                    &static_columns,
                    vec![Row::for_state(State::Rest, false, cells)],
                    Lane::Rems(16.),
                ),
            )
        });

        let interactive_columns: Vec<&'static str> =
            INTERACTIVE_KINDS.iter().map(|(_, label)| *label).collect();
        let interactive = APPEARANCES.iter().map(|(appearance, _, title)| {
            let rows = specimen::state_rows(State::CONTROL)
                .map(|state| {
                    let cells: Vec<AnyElement> = INTERACTIVE_KINDS
                        .iter()
                        .map(|(kind, _)| {
                            specimen(interactive_spec(*appearance, *kind, state), None, cx)
                                .into_any_element()
                        })
                        .collect();
                    Row::for_state(state, true, cells)
                })
                .collect();
            specimen::states(
                format!("{title}, interactive and selectable"),
                specimen::matrix(&interactive_columns, rows, Lane::Rems(16.)),
            )
        });

        let checkboxes = {
            let cells: Vec<AnyElement> = [Kind::CheckboxUnselected, Kind::CheckboxSelected]
                .into_iter()
                .map(|kind| {
                    specimen(
                        interactive_spec(CardAppearance::Filled, kind, State::Rest),
                        None,
                        cx,
                    )
                    .into_any_element()
                })
                .collect();
            specimen::states(
                "Selectable, with a visible checkbox",
                specimen::matrix(
                    &["Unselected", "Selected"],
                    vec![Row::for_state(State::Rest, false, cells)],
                    Lane::Rems(16.),
                ),
            )
        };

        let layouts = {
            let rows = ORIENTATIONS
                .iter()
                .map(|(horizontal, _)| {
                    let cells: Vec<AnyElement> = Size::ALL
                        .iter()
                        .map(|size| specimen(layout_spec(*size, *horizontal), None, cx))
                        .map(IntoElement::into_any_element)
                        .collect();
                    Row::new(
                        if *horizontal {
                            "Horizontal"
                        } else {
                            "Vertical"
                        },
                        cells,
                    )
                })
                .collect();
            specimen::states(
                "Preview, header, body and footer",
                specimen::matrix(&["Small", "Medium", "Large"], rows, Lane::Rems(33.)),
            )
        };

        let groups = statics
            .chain(interactive)
            .chain([checkboxes, layouts])
            .collect::<Vec<_>>();
        let header = specimen::page_header(
            PAGE.label,
            "Group a preview, details and actions for a single item, such as a file or an \
             event.",
        )
        .examples([
            example!(lead, card::lead(window, cx)),
            example!("Appearance", card::appearances()),
            example!("Selectable", card::selectable(window, cx)),
            example!("Horizontal", card::horizontal(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
