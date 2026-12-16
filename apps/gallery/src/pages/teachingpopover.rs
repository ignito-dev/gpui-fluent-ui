//! The TeachingPopover page.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, Image, ImageFit, TeachingCarouselLayout, TeachingPage, TeachingPopover,
    TeachingPopoverAppearance, TeachingPopoverMedia,
};
use gpui_fluent_ui::{
    AnyElement, AppContext as _, Axis, Context, Div, ImageFormat, InteractiveElement as _,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "teachingpopover",
    label: "Teaching popover",
    group: Group::Overlays,
    cases,
    open: |_, cx| cx.new(|_| TeachingPopoverPage::new()).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|_| OpenTeachingPopover(spec)).into())
    },
    isolate: |case, window, cx| {
        let spec = find(case).filter(|_| case.is_supported())?;
        let keyboard_focus = case.state() == State::Focus;
        if keyboard_focus && spec.target == Some(Target::Dot) {
            // Focus opens on the dismiss button; the dots' tab stop is two
            // stops on, after the back button.
            window.on_next_frame(|window, cx| {
                window.focus_next(cx);
                window.focus_next(cx);
            });
        }
        Some(Isolation {
            view: cx.new(|_| OpenTeachingPopover(spec)).into(),
            frame: Frame::Fit,
            keyboard_focus,
        })
    },
};

/// The element id of the trigger of an open specimen.
pub const TRIGGER: &str = "teachingpopover/trigger";

/// The trigger's label: the reference's.
const TRIGGER_LABEL: &str = "TeachingPopover trigger";

/// The header's text.
const HEADER: &str = "Tips";

/// Every page's title and text, the first of them a popover's own.
const PAGES: [(&str, &str); 3] = [
    ("Move tasks", "Drag a task to another day to move it."),
    ("Pin tasks", "Pin a task to keep it at the top."),
    ("Share plans", "Send a plan to everyone on the team."),
];

/// The element id of the line of text under the title, the reference's
/// part `text`.
pub const TEXT: &str = "teachingpopover/text";

/// The element id of the picture a body's media shows.
pub const PICTURE_ID: &str = "teachingpopover/picture";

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

const APPEARANCES: [(TeachingPopoverAppearance, &str, &str); 2] = [
    (TeachingPopoverAppearance::Default, "default", "Default"),
    (TeachingPopoverAppearance::Brand, "brand", "Brand"),
];

/// What a popover holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// A body with media of a length, and a footer.
    Media {
        media: Option<TeachingPopoverMedia>,
        axis: Axis,
        secondary: bool,
    },
    /// A tour of the three pages on one of them.
    Carousel {
        page: usize,
        count: bool,
        layout: TeachingCarouselLayout,
    },
}

const fn media(media: TeachingPopoverMedia) -> Content {
    Content::Media {
        media: Some(media),
        axis: Axis::Horizontal,
        secondary: true,
    }
}

const fn carousel(page: usize) -> Content {
    Content::Carousel {
        page,
        count: false,
        layout: TeachingCarouselLayout::Centered,
    }
}

/// Every content, with its name segment, the height of the reference's
/// stage, and its heading on the page.
const CONTENTS: [(Content, &str, f32, &str); 11] = [
    (
        media(TeachingPopoverMedia::Short),
        "media-short",
        380.,
        "Short media",
    ),
    (
        media(TeachingPopoverMedia::Medium),
        "media-medium",
        440.,
        "Medium media",
    ),
    (
        media(TeachingPopoverMedia::Tall),
        "media-tall",
        560.,
        "Tall media",
    ),
    (
        Content::Media {
            media: None,
            axis: Axis::Horizontal,
            secondary: true,
        },
        "text",
        250.,
        "Text only",
    ),
    (
        Content::Media {
            media: Some(TeachingPopoverMedia::Short),
            axis: Axis::Vertical,
            secondary: true,
        },
        "footer-vertical",
        420.,
        "Stacked footer",
    ),
    (
        Content::Media {
            media: Some(TeachingPopoverMedia::Short),
            axis: Axis::Horizontal,
            secondary: false,
        },
        "primary-only",
        380.,
        "One action",
    ),
    (carousel(0), "carousel-first", 380., "Tour, first page"),
    (carousel(1), "carousel-middle", 380., "Tour, middle page"),
    (carousel(2), "carousel-last", 380., "Tour, last page"),
    (
        Content::Carousel {
            page: 1,
            count: true,
            layout: TeachingCarouselLayout::Centered,
        },
        "carousel-count-middle",
        380.,
        "Tour with a page count",
    ),
    (
        Content::Carousel {
            page: 1,
            count: false,
            layout: TeachingCarouselLayout::Offset,
        },
        "carousel-offset-middle",
        380.,
        "Tour, offset footer",
    ),
];

/// The part of a popover a state is forced on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Primary,
    Secondary,
    Dismiss,
    Next,
    Previous,
    Dot,
}

/// The states beyond rest, by the content they are shown for: each name
/// segment, its state, and the part it is on.
const STATES: [(&str, &str, State, Target); 7] = [
    (
        "media-short",
        "primary-hover",
        State::Hover,
        Target::Primary,
    ),
    (
        "media-short",
        "primary-pressed",
        State::Pressed,
        Target::Primary,
    ),
    (
        "media-short",
        "secondary-hover",
        State::Hover,
        Target::Secondary,
    ),
    (
        "media-short",
        "dismiss-focus",
        State::Focus,
        Target::Dismiss,
    ),
    ("carousel-middle", "next-hover", State::Hover, Target::Next),
    (
        "carousel-middle",
        "previous-hover",
        State::Hover,
        Target::Previous,
    ),
    ("carousel-middle", "dot-focus", State::Focus, Target::Dot),
];

/// One case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    appearance: TeachingPopoverAppearance,
    content: Content,
    /// The height of the stage the reference lays the case out in.
    height: f32,
    /// The part the case's state is on.
    pub target: Option<Target>,
}

fn specs() -> Vec<(Case, Spec)> {
    let mut specs = Vec::new();
    for (appearance, appearance_name, _) in APPEARANCES {
        for (content, content_name, height, _) in CONTENTS {
            let spec = |target| Spec {
                appearance,
                content,
                height,
                target,
            };
            let rest = [PAGE.slug, appearance_name, content_name, "rest"];
            specs.push((
                Case::new(&rest, State::Rest, State::Rest.support()),
                spec(None),
            ));
            for (owner, state_name, state, target) in STATES {
                if owner != content_name {
                    continue;
                }
                let segments = [PAGE.slug, appearance_name, content_name, state_name];
                specs.push((
                    Case::new(&segments, state, state.support()),
                    spec(Some(target)),
                ));
            }
        }
    }
    specs
}

fn cases() -> Vec<Case> {
    specs().into_iter().map(|(case, _)| case).collect()
}

fn find(case: &Case) -> Option<Spec> {
    specs()
        .into_iter()
        .find(|(found, _)| found == case)
        .map(|(_, spec)| spec)
}

/// The box a page's media covers.
fn picture(id: impl Into<gpui_fluent_ui::ElementId>) -> Image {
    Image::new(id, PICTURE.clone())
        .with_fit(ImageFit::Cover)
        .accessibility_label("A test picture")
}

/// One of the pages, with the reference's short media.
fn page(index: usize) -> TeachingPage {
    let (title, text) = PAGES[index];
    TeachingPage::new()
        .media(picture(PICTURE_ID), TeachingPopoverMedia::Short)
        .title(title)
        .child(div().id(TEXT).test_support().child(text))
}

/// The popover a spec describes, opening from `trigger`.
fn popover(
    id: SharedString,
    spec: Spec,
    trigger: Button,
    page_shown: Option<usize>,
) -> TeachingPopover {
    let popover = TeachingPopover::new(id)
        .trigger(trigger)
        .with_appearance(spec.appearance)
        .header(HEADER);
    match spec.content {
        Content::Media {
            media,
            axis,
            secondary,
        } => {
            let (title, text) = PAGES[0];
            let popover = match media {
                Some(length) => popover.media(picture(PICTURE_ID), length),
                None => popover,
            };
            let popover = popover
                .title(title)
                .child(div().id(TEXT).test_support().child(text))
                .footer_axis(axis)
                .primary_action("Learn more", |_, _, _| {});
            if secondary {
                popover.secondary_action("Got it", |_, _, _| {})
            } else {
                popover
            }
        }
        Content::Carousel {
            page: first,
            count,
            layout,
        } => {
            let popover = popover
                .pages((0..PAGES.len()).map(page))
                .with_active_page(page_shown.unwrap_or(first))
                .with_carousel_layout(layout);
            if count {
                popover.with_page_count(|page, count| format!("{page} of {count}").into())
            } else {
                popover
            }
        }
    }
}

/// The reference's stage: 420 wide, the trigger at the bottom, centred.
fn stage(spec: Spec) -> Div {
    div()
        .flex()
        .flex_none()
        .items_end()
        .justify_center()
        .w(px(420.))
        .h(px(spec.height))
        .p(Space::Xxl)
}

/// One case: the popover held open over its trigger.
struct OpenTeachingPopover(Spec);

impl Render for OpenTeachingPopover {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let spec = self.0;
        stage(spec).child(
            popover(
                "teachingpopover/specimen".into(),
                spec,
                Button::new(TRIGGER).label(TRIGGER_LABEL),
                None,
            )
            .open(true),
        )
    }
}

/// The width of a column of triggers.
const LANE: Lane = Lane::Rems(10.);

struct TeachingPopoverPage {
    scroll: ScrollHandle,
    /// The page each tour shows, by its id, once it has been changed.
    pages: HashMap<SharedString, usize>,
}

impl TeachingPopoverPage {
    fn new() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            pages: HashMap::new(),
        }
    }
}

impl Render for TeachingPopoverPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns: Vec<&'static str> = APPEARANCES.iter().map(|(_, _, label)| *label).collect();
        // One row a content: its trigger in each appearance, opening the
        // popover the case names at rest.
        let rows: Vec<Row> = CONTENTS
            .iter()
            .map(|&(content, content_name, height, label)| {
                let cells: Vec<AnyElement> = APPEARANCES
                    .iter()
                    .map(|&(appearance, appearance_name, _)| {
                        let id: SharedString =
                            format!("{}/{appearance_name}/{content_name}", PAGE.slug).into();
                        let spec = Spec {
                            appearance,
                            content,
                            height,
                            target: None,
                        };
                        let key = id.clone();
                        let shown = self.pages.get(&id).copied();
                        let trigger =
                            Button::new(SharedString::from(format!("{id}/trigger"))).label("Open");
                        popover(id, spec, trigger, shown)
                            .on_page_change(cx.listener(move |this, page: &usize, _, cx| {
                                this.pages.insert(key.clone(), *page);
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();
                Row::new(label, cells)
            })
            .collect();
        let groups = vec![specimen::states(
            "Contents",
            specimen::matrix(&columns, rows, LANE),
        )];

        let header = specimen::page_header(
            PAGE.label,
            "Introduce a feature next to the control it explains, with one tip or a short \
             guided tour.",
        )
        .examples([
            example!(lead, teachingpopover::lead(window, cx)),
            example!("A tour", teachingpopover::tour(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups)
    }
}
