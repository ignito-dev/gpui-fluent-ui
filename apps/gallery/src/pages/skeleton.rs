//! The Skeleton page.

use gpui_fluent_ui::component::{
    Skeleton, SkeletonAnimation, SkeletonAppearance, SkeletonItem, SkeletonShape,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement, Render,
    ScrollHandle, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "skeleton",
    label: "Skeleton",
    group: Group::Feedback,
    cases,
    open: |_, cx| cx.new(|_| SkeletonPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

const APPEARANCES: &[(SkeletonAppearance, &str, &str)] = &[
    (SkeletonAppearance::Opaque, "opaque", "Opaque"),
    (
        SkeletonAppearance::Translucent,
        "translucent",
        "Translucent",
    ),
];

const ANIMATIONS: &[(SkeletonAnimation, &str, &str)] = &[
    (SkeletonAnimation::Wave, "wave", "Wave"),
    (SkeletonAnimation::Pulse, "pulse", "Pulse"),
];

const SHAPES: &[(SkeletonShape, &str, &str)] = &[
    (SkeletonShape::Circle, "circle", "Circle"),
    (SkeletonShape::Square, "square", "Square"),
    (SkeletonShape::Rectangle, "rectangle", "Rectangle"),
];

/// Fluent's item sizes, each a name segment as it is.
const SIZES: &[(f32, &str)] = &[
    (8., "8"),
    (12., "12"),
    (14., "14"),
    (16., "16"),
    (20., "20"),
    (22., "22"),
    (24., "24"),
    (28., "28"),
    (32., "32"),
    (36., "36"),
    (40., "40"),
    (48., "48"),
    (52., "52"),
    (56., "56"),
    (64., "64"),
    (72., "72"),
    (92., "92"),
    (96., "96"),
    (120., "120"),
    (128., "128"),
];

/// The width of the skeleton the reference puts a rectangle in.
const RECTANGLE_WIDTH: f32 = 152.;

/// The width of the reference's profile skeleton, and the size of its
/// avatar and its two lines.
const PROFILE_WIDTH: f32 = 240.;
const AVATAR_SIZE: f32 = 48.;
const TITLE_SIZE: f32 = 16.;
const DESCRIPTION_SIZE: f32 = 12.;

/// The element ids of the profile's items: the names the reference measures
/// them under.
pub const AVATAR: &str = "avatar";
pub const TITLE: &str = "title";
pub const DESCRIPTION: &str = "description";

/// What a case shows: one item, or the profile of three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// An index into [`SHAPES`] and one into [`SIZES`].
    Item {
        shape: usize,
        size: usize,
    },
    Profile,
}

/// One skeleton specimen: an index into each axis, and what it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: usize,
    animation: usize,
    content: Content,
}

impl Spec {
    /// The case's name is its reference name, segment for segment. A
    /// skeleton has no states, so every case is at rest.
    fn case(self) -> Case {
        let mut segments = vec![
            PAGE.slug,
            APPEARANCES[self.appearance].1,
            ANIMATIONS[self.animation].1,
        ];
        match self.content {
            Content::Item { shape, size } => {
                segments.push(SHAPES[shape].1);
                segments.push(SIZES[size].1);
            }
            Content::Profile => segments.push("profile"),
        }
        Case::new(&segments, State::Rest, Support::Supported)
    }
}

/// Every specimen, in the order of `reference/cases/skeleton.md`: for each
/// appearance and animation, every size of every shape, then the profile.
fn specs() -> impl Iterator<Item = Spec> {
    (0..APPEARANCES.len()).flat_map(|appearance| {
        (0..ANIMATIONS.len()).flat_map(move |animation| {
            (0..SHAPES.len())
                .flat_map(|shape| (0..SIZES.len()).map(move |size| Content::Item { shape, size }))
                .chain([Content::Profile])
                .map(move |content| Spec {
                    appearance,
                    animation,
                    content,
                })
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
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| SkeletonPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every skeleton specimen, or one of them.
struct SkeletonPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SkeletonPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case, as the reference's story renders it: an item
/// alone in a skeleton as wide as it, a rectangle in a 152px skeleton, or
/// the profile: an avatar beside a title and a description.
fn specimen(spec: Spec, cx: &App) -> AnyElement {
    let appearance = APPEARANCES[spec.appearance].0;
    let animation = ANIMATIONS[spec.animation].0;
    let item = |id: &'static str, shape: SkeletonShape, size: f32| {
        SkeletonItem::new(id)
            .with_shape(shape)
            .with_item_size(px(size))
            .with_appearance(appearance)
            .with_animation(animation)
    };
    let skeleton = Skeleton::new(spec.case().element_id()).accessibility_label("Loading");
    match spec.content {
        Content::Item { shape, size } => {
            let (shape, ..) = SHAPES[shape];
            let size = SIZES[size].0;
            let width = match shape {
                SkeletonShape::Rectangle => RECTANGLE_WIDTH,
                SkeletonShape::Circle | SkeletonShape::Square => size,
                _ => unreachable!("the page shows the three shapes above"),
            };
            skeleton
                .w(px(width))
                .child(item("item", shape, size))
                .into_any_element()
        }
        Content::Profile => {
            let spacing = &cx.fluent().spacing.horizontal;
            skeleton
                .w(px(PROFILE_WIDTH))
                .flex()
                .items_center()
                .gap(spacing.m)
                .child(item(AVATAR, SkeletonShape::Circle, AVATAR_SIZE))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_grow(1.)
                        .gap(spacing.s)
                        .child(item(TITLE, SkeletonShape::Rectangle, TITLE_SIZE))
                        .child(item(
                            DESCRIPTION,
                            SkeletonShape::Rectangle,
                            DESCRIPTION_SIZE,
                        )),
                )
                .into_any_element()
        }
    }
}

impl Render for SkeletonPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec, cx);
        }

        let columns: Vec<&'static str> = SHAPES.iter().map(|(_, _, label)| *label).collect();
        let mut groups = Vec::new();
        for (appearance, (_, _, appearance_label)) in APPEARANCES.iter().enumerate() {
            for (animation, (_, _, animation_label)) in ANIMATIONS.iter().enumerate() {
                let rows = (0..SIZES.len())
                    .map(|size| {
                        let cells = (0..SHAPES.len())
                            .map(|shape| {
                                specimen(
                                    Spec {
                                        appearance,
                                        animation,
                                        content: Content::Item { shape, size },
                                    },
                                    cx,
                                )
                            })
                            .collect();
                        Row::new(SIZES[size].1, cells)
                    })
                    .collect();
                groups.push(specimen::states(
                    format!("{appearance_label}, {animation_label}"),
                    // 10rem: room for the 152px rectangle.
                    specimen::matrix(&columns, rows, Lane::Rems(10.)),
                ));
            }
        }

        let profile_columns: Vec<&'static str> =
            ANIMATIONS.iter().map(|(_, _, label)| *label).collect();
        let rows = (0..APPEARANCES.len())
            .map(|appearance| {
                let cells = (0..ANIMATIONS.len())
                    .map(|animation| {
                        specimen(
                            Spec {
                                appearance,
                                animation,
                                content: Content::Profile,
                            },
                            cx,
                        )
                    })
                    .collect();
                Row::new(APPEARANCES[appearance].2, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Profile",
            // 16rem: room for the 240px profile.
            specimen::matrix(&profile_columns, rows, Lane::Rems(16.)),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Preview the shape and position of content while it loads.",
        )
        .examples([
            example!(lead, skeleton::lead(window, cx)),
            example!("A paragraph", skeleton::paragraph()),
            example!("Pulse", skeleton::pulse()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
