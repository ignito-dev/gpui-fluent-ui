//! The Carousel page.

use std::sync::{Arc, LazyLock};

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Carousel, CarouselAlign, CarouselAppearance, CarouselCard, CarouselNav, CarouselNavAppearance,
    CarouselNavLayout, Image, ImageFit,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, ElementId, ImageFormat, IntoElement,
    ParentElement, Render, ScrollHandle, SharedString, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "carousel",
    label: "Carousel",
    group: Group::Navigation,
    cases,
    open: |_, cx| cx.new(|_| CarouselPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The reference's picture, 320 by 240: `reference/src/assets/README.md`.
static PICTURE: LazyLock<Arc<gpui_fluent_ui::Image>> = LazyLock::new(|| {
    Arc::new(gpui_fluent_ui::Image::from_bytes(
        ImageFormat::Png,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../reference/src/assets/test-picture.png"
        ))
        .to_vec(),
    ))
});

/// The browser sets an `<img>` on a line of text, and the line's descent
/// leaves 5px under the picture: a card that holds only a picture and no
/// height is 5px taller than it in the reference (`reference/cases/carousel.md`,
/// the ImageSlideshow story's 245px card). GPUI has no line round a
/// picture, so a specimen's card is given that room below it.
const LINE_DESCENT: f32 = 5.;

/// The Default story's cards: 400 by 300.
const CARD_WIDTH: f32 = 400.;
const CARD_HEIGHT: f32 = 300.;
/// The Default story's six cards.
const SLIDES: usize = 6;

const LAYOUTS: &[(CarouselNavLayout, &str)] = &[
    (CarouselNavLayout::Inline, "inline"),
    (CarouselNavLayout::InlineWide, "inline-wide"),
    (CarouselNavLayout::Overlay, "overlay"),
    (CarouselNavLayout::OverlayWide, "overlay-wide"),
    (CarouselNavLayout::OverlayExpanded, "overlay-expanded"),
];

const ALIGNS: &[(&str, CarouselAlign, bool)] = &[
    ("start", CarouselAlign::Start, true),
    ("center", CarouselAlign::Center, true),
    ("end", CarouselAlign::End, true),
    ("center-contained", CarouselAlign::Center, false),
];

const APPEARANCES: &[(CarouselNavAppearance, &str)] = &[
    (CarouselNavAppearance::Neutral, "neutral"),
    (CarouselNavAppearance::Brand, "brand"),
];

const DOT_STATES: &[State] = &[State::Rest, State::Hover, State::Pressed, State::Focus];
const BUTTON_STATES: &[State] = &[
    State::Rest,
    State::Hover,
    State::Pressed,
    State::Focus,
    State::Disabled,
];

/// Which control of the small carousel a case is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Prev,
    Next,
    Autoplay { on: bool },
}

/// One specimen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spec {
    /// The Default story in a layout, or elevated (the Appearance story).
    Banner {
        layout: CarouselNavLayout,
        elevated: bool,
    },
    /// The ImageSlideshow story.
    Slideshow,
    /// AlignmentAndWhitespace: five 160px cards.
    Aligned {
        align: CarouselAlign,
        whitespace: bool,
    },
    /// One dot, the case, in a navigation of two.
    Dot {
        appearance: CarouselNavAppearance,
        selected: bool,
    },
    /// The CarouselNav story: five dots alone.
    Nav(CarouselNavAppearance),
    /// One image dot in a navigation of two.
    ImageDot { selected: bool },
    /// A small carousel of three cards whose button or toggle is the case.
    Control { control: Control, disabled: bool },
}

/// Every case, with its specimen, in the order of
/// `reference/cases/carousel.md`.
fn specs() -> Vec<(Case, Spec)> {
    let case = |segments: &[&str], state: State| {
        let mut all = vec![PAGE.slug];
        all.extend_from_slice(segments);
        Case::new(&all, state, state.support())
    };
    let mut specs = Vec::new();
    for &(layout, name) in LAYOUTS {
        specs.push((
            case(&["layout", name], State::Rest),
            Spec::Banner {
                layout,
                elevated: false,
            },
        ));
    }
    specs.push((
        case(&["appearance", "elevated"], State::Rest),
        Spec::Banner {
            layout: CarouselNavLayout::Inline,
            elevated: true,
        },
    ));
    specs.push((case(&["image-slideshow"], State::Rest), Spec::Slideshow));
    for &(name, align, whitespace) in ALIGNS {
        specs.push((
            case(&["align", name], State::Rest),
            Spec::Aligned { align, whitespace },
        ));
    }
    for &(appearance, appearance_name) in APPEARANCES {
        for (selection, selected) in [("unselected", false), ("selected", true)] {
            for &state in DOT_STATES {
                specs.push((
                    case(&["dot", appearance_name, selection, state.segment()], state),
                    Spec::Dot {
                        appearance,
                        selected,
                    },
                ));
            }
        }
    }
    for &(appearance, name) in APPEARANCES {
        specs.push((case(&["nav", name], State::Rest), Spec::Nav(appearance)));
    }
    for (selection, selected) in [("unselected", false), ("selected", true)] {
        specs.push((
            case(&["image-dot", selection], State::Rest),
            Spec::ImageDot { selected },
        ));
    }
    for (control, name) in [(Control::Prev, "prev"), (Control::Next, "next")] {
        for &state in BUTTON_STATES {
            specs.push((
                case(&["button", name, state.segment()], state),
                Spec::Control {
                    control,
                    disabled: state == State::Disabled,
                },
            ));
        }
    }
    for (on, name, states) in [(false, "off", DOT_STATES), (true, "on", &DOT_STATES[..2])] {
        for &state in states {
            specs.push((
                case(&["autoplay", name, state.segment()], state),
                Spec::Control {
                    control: Control::Autoplay { on },
                    disabled: false,
                },
            ));
        }
    }
    specs
}

fn cases() -> Vec<Case> {
    specs().into_iter().map(|(case, _)| case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<(Case, Spec)> {
    specs().into_iter().find(|(found, _)| found == case)
}

/// The control of the small carousel a case is, for the reference suite.
pub fn control(case: &Case) -> Option<Control> {
    match find(case)?.1 {
        Spec::Control { control, .. } => Some(control),
        _ => None,
    }
}

/// One specimen alone.
fn isolated((case, spec): (Case, Spec), cx: &mut App) -> AnyView {
    cx.new(|_| CarouselPage::new(Some((case, spec)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let (case, spec) = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = case.state() == State::Focus;
    if keyboard_focus {
        // Focus the selected dot, previous button or autoplay toggle, depending
        // on the controls in this case.
        super::focus_first_tab_stop(window);
    }
    Some(Isolation {
        view: isolated((case, spec), cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every carousel specimen, or one of them.
struct CarouselPage {
    isolated: Option<(Case, Spec)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl CarouselPage {
    fn new(isolated: Option<(Case, Spec)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The picture, its element id `picture<n>`.
fn picture(index: usize) -> Image {
    Image::new(
        ElementId::from(SharedString::from(format!("picture{index}"))),
        PICTURE.clone(),
    )
}

/// The page announced as Fluent's stories announce it.
fn announcement(index: usize, total: usize) -> SharedString {
    format!("Carousel slide {} of {total}", index + 1).into()
}

/// The dots named as the stories name theirs.
fn dot_label(index: usize, _: usize) -> SharedString {
    format!("Carousel Nav Button {index}").into()
}

/// A carousel as the stories set every one up.
fn carousel(case: &Case) -> Carousel {
    Carousel::new(case.element_id())
        .accessibility_label(case.name().replace(['/', '-'], " "))
        .group_size(1)
        .announcement(announcement)
        .dot_label(dot_label)
        .button_labels("go to prev", "go to next")
}

/// The specimen of one case.
fn specimen(case: &Case, spec: Spec) -> AnyElement {
    let id = case.element_id();
    match spec {
        Spec::Banner { layout, elevated } => {
            // The elevated carousel has a margin and a padding of 16px on
            // every side, so its box is 64px wider for the same card.
            let width = if elevated {
                CARD_WIDTH + 64.
            } else {
                CARD_WIDTH
            };
            let cards = (0..SLIDES).map(|index| {
                CarouselCard::new()
                    .accessibility_label(format!("{} of {SLIDES}", index + 1))
                    .h(px(CARD_HEIGHT))
                    .relative()
                    .child(picture(index + 1).with_fit(ImageFit::Cover))
            });
            div()
                .flex()
                .flex_col()
                .w(px(width))
                .child(
                    carousel(case)
                        .circular(true)
                        .autoplay(false)
                        .with_nav_layout(layout)
                        .with_appearance(if elevated {
                            CarouselAppearance::Elevated
                        } else {
                            CarouselAppearance::Flat
                        })
                        .cards(cards),
                )
                .into_any_element()
        }
        Spec::Slideshow => {
            // 52px of padding each side of a 424px card leaves the picture
            // 320 wide.
            const SLIDESHOW_INSET: f32 = 52.;
            let cards = (0..3).map(|index| {
                CarouselCard::new()
                    .accessibility_label(format!("{} of 3", index + 1))
                    .px(px(SLIDESHOW_INSET))
                    .pb(px(LINE_DESCENT))
                    .child(picture(index + 1).w_full())
            });
            div()
                .flex()
                .flex_col()
                .w(px(424.))
                .child(
                    carousel(case)
                        .with_align(CarouselAlign::Center)
                        .with_nav_layout(CarouselNavLayout::OverlayExpanded)
                        .thumbnails((0..3).map(|_| PICTURE.clone()))
                        // The story's `marginBottom: 72` on the viewport:
                        // room for the thumbnails under the picture.
                        .viewport_margin_bottom(px(72.))
                        .cards(cards),
                )
                .into_any_element()
        }
        Spec::Aligned { align, whitespace } => {
            let cards = (0..5).map(|index| {
                CarouselCard::new()
                    .auto_size(true)
                    .accessibility_label(format!("Card {} of 5", index + 1))
                    .pb(px(LINE_DESCENT))
                    .child(picture(index + 1).w(px(160.)).h(px(120.)))
            });
            div()
                .flex()
                .flex_col()
                .w(px(CARD_WIDTH))
                .child(
                    carousel(case)
                        .with_align(align)
                        .whitespace(whitespace)
                        .cards(cards),
                )
                .into_any_element()
        }
        // The first dot is selected, as nothing outside a carousel moves the
        // selection: a selected dot's case is the first, an unselected one's
        // the second.
        Spec::Dot { appearance, .. } => CarouselNav::new(id, 2)
            .with_appearance(appearance)
            .dot_label(dot_label)
            .into_any_element(),
        Spec::Nav(appearance) => CarouselNav::new(id, 5)
            .with_appearance(appearance)
            .dot_label(dot_label)
            .into_any_element(),
        Spec::ImageDot { .. } => CarouselNav::new(id, 2)
            .thumbnails([PICTURE.clone(), PICTURE.clone()])
            .dot_label(dot_label)
            .into_any_element(),
        Spec::Control { control, disabled } => {
            let cards = (0..3).map(|index| {
                CarouselCard::new()
                    .accessibility_label(format!("{} of 3", index + 1))
                    .pb(px(LINE_DESCENT))
                    .child(picture(index + 1))
            });
            // Disabled is Fluent's own: the first page without `circular`
            // for the previous button, the last for the next one.
            let (circular, active) = match (disabled, control) {
                (true, Control::Next) => (false, 2),
                (true, _) => (false, 0),
                (false, _) => (true, 0),
            };
            let carousel = carousel(case)
                .circular(circular)
                .active_index(active)
                .cards(cards);
            let carousel = match control {
                Control::Autoplay { on } => carousel.autoplay(on).autoplay_label("Enable autoplay"),
                _ => carousel,
            };
            div()
                .flex()
                .flex_col()
                .w(px(320.))
                .child(carousel)
                .into_any_element()
        }
    }
}

/// The groups of the page, by the first segments of their cases' names.
const GROUPS: &[(&str, &str)] = &[
    ("Each layout", "carousel/layout/"),
    ("Elevated", "carousel/appearance/"),
    ("Image slideshow", "carousel/image-slideshow"),
    ("Align and whitespace", "carousel/align/"),
    ("Dots", "carousel/nav/"),
    ("Image dots", "carousel/image-dot/"),
];

impl Render for CarouselPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((case, spec)) = &self.isolated {
            return specimen(case, *spec);
        }

        // Each group a figure of its cases at rest, named: the dots' and
        // buttons' other states are the pointer's and the keyboard's own,
        // which the reference suite drives on a specimen alone.
        let all = specs();
        let groups: Vec<specimen::StateGroup> = GROUPS
            .iter()
            .map(|(title, prefix)| {
                let cells = all
                    .iter()
                    .filter(|(case, _)| {
                        case.name().starts_with(prefix) && case.state() == State::Rest
                    })
                    .map(|(case, spec)| {
                        stack(Space::Xs)
                            .items_start()
                            .child(specimen::token_name(case.name().clone(), cx))
                            .child(specimen(case, *spec))
                    });
                specimen::figure(
                    *title,
                    div()
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .gap(Space::Xxl)
                        .children(cells),
                )
            })
            .collect();

        let header = specimen::page_header(
            PAGE.label,
            "Let people browse a collection one page at a time and see their position in it.",
        )
        .examples([
            example!(lead, carousel::lead(window, cx)),
            example!("Thumbnails", carousel::thumbnails(window, cx)),
            example!("Several cards a page", carousel::several(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
