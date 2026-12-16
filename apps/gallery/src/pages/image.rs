//! The Image page.

use std::sync::{Arc, LazyLock};

use gpui_fluent_ui::component::{Image, ImageFit, ImageShape};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, ImageFormat, IntoElement, ParentElement,
    Render, ScrollHandle, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "image",
    label: "Image",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| ImagePage::new(None)).into(),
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

/// The reference's broken picture: bytes that are not one, so that it fails
/// at once and without a request.
static BROKEN: LazyLock<Arc<gpui_fluent_ui::Image>> = LazyLock::new(|| {
    Arc::new(gpui_fluent_ui::Image::from_bytes(
        ImageFormat::Png,
        vec![0; 3],
    ))
});

/// The reference's alternative text.
const ALT: &str = "A sail in front of a low sun";

const SHAPES: &[(ImageShape, &str, &str)] = &[
    (ImageShape::Square, "square", "Square"),
    (ImageShape::Rounded, "rounded", "Rounded"),
    (ImageShape::Circular, "circular", "Circular"),
];

/// Whether an image is bordered and whether it casts a shadow, with the
/// name segment and the column heading of each.
const FRAMES: &[(bool, bool, &str, &str)] = &[
    (false, false, "plain", "Plain"),
    (true, false, "bordered", "Bordered"),
    (false, true, "shadow", "Shadow"),
    (true, true, "bordered-shadow", "Bordered, shadow"),
];

/// A box the reference puts an image in: its width, and its height where it
/// has one.
type Container = (f32, Option<f32>);

/// Each fit with a name segment, a heading, and the boxes the reference
/// shows it in: a name segment, a heading and the box.
#[allow(clippy::type_complexity)]
const FITS: &[(ImageFit, &str, &str, &[(&str, &str, Container)])] = &[
    (
        ImageFit::None,
        "none",
        "None: the top-left corner, at the picture's own size",
        &[
            ("larger", "A smaller box", (240., Some(160.))),
            ("smaller", "A larger box", (400., Some(300.))),
        ],
    ),
    (
        ImageFit::Center,
        "center",
        "Center: the middle, at the picture's own size",
        &[
            ("larger", "A smaller box", (240., Some(160.))),
            ("smaller", "A larger box", (400., Some(300.))),
        ],
    ),
    (
        ImageFit::Contain,
        "contain",
        "Contain: the whole picture, scaled to fit",
        &[
            ("exact", "The picture's shape", (400., Some(300.))),
            ("tall", "Taller", (400., Some(350.))),
            ("wide", "Wider", (450., Some(300.))),
            ("small", "Smaller", (160., Some(160.))),
        ],
    ),
    (
        ImageFit::Cover,
        "cover",
        "Cover: the box filled, the rest cut off",
        &[
            ("wide", "Wide", (400., Some(250.))),
            ("wider", "Wider", (400., Some(220.))),
            ("tall", "Tall", (200., Some(300.))),
            ("small", "Smaller", (120., Some(120.))),
        ],
    ),
];

/// One image specimen: what its name says, as the builders take it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spec {
    /// The name after the page's slug.
    name: &'static [&'static str],
    fit: ImageFit,
    shape: ImageShape,
    bordered: bool,
    shadow: bool,
    block: bool,
    /// The image's own width and height.
    size: (Option<f32>, Option<f32>),
    /// The box the image is in.
    container: Option<Container>,
    /// Whether the picture is the one that fails.
    broken: bool,
}

impl Spec {
    /// A plain square image of the picture at its own size.
    const fn named(name: &'static [&'static str]) -> Self {
        Self {
            name,
            fit: ImageFit::Default,
            shape: ImageShape::Square,
            bordered: false,
            shadow: false,
            block: false,
            size: (None, None),
            container: None,
            broken: false,
        }
    }

    /// The case's name is its reference name, segment for segment. An image
    /// has no states, so every case is at rest and a window can show it.
    fn case(self) -> Case {
        let mut segments = vec![PAGE.slug];
        segments.extend_from_slice(self.name);
        Case::new(&segments, State::Rest, Support::Supported)
    }
}

/// A name's segments, kept for the life of the gallery: there are 35.
fn name(segments: &[&'static str]) -> &'static [&'static str] {
    Box::leak(segments.to_vec().into_boxed_slice())
}

/// Every specimen, in the order of `reference/cases/image.md`.
static SPECS: LazyLock<Vec<Spec>> = LazyLock::new(|| {
    let mut specs = Vec::new();
    // The picture at its own size.
    for &(bordered, shadow, frame, _) in &FRAMES[..3] {
        specs.push(Spec {
            bordered,
            shadow,
            ..Spec::named(name(&["default", frame]))
        });
    }
    // The Shape and Bordered stories: 200 by 200.
    for &(shape, shape_name, _) in SHAPES {
        for &(bordered, shadow, frame, _) in FRAMES {
            specs.push(Spec {
                shape,
                bordered,
                shadow,
                size: (Some(200.), Some(200.)),
                ..Spec::named(name(&["shape", shape_name, frame]))
            });
        }
    }
    // The Fit story: no size, in a box.
    for &(fit, fit_name, _, boxes) in FITS {
        for &(variant, _, container) in boxes {
            specs.push(Spec {
                fit,
                container: Some(container),
                ..Spec::named(name(&["fit", fit_name, variant]))
            });
        }
    }
    // A size of the image's own.
    specs.extend([
        Spec {
            size: (Some(200.), None),
            ..Spec::named(&["sized", "width"])
        },
        Spec {
            size: (None, Some(120.)),
            ..Spec::named(&["sized", "height"])
        },
        Spec {
            fit: ImageFit::Cover,
            shape: ImageShape::Circular,
            bordered: true,
            size: (Some(200.), Some(200.)),
            ..Spec::named(&["sized", "cover", "circular-bordered"])
        },
        Spec {
            fit: ImageFit::None,
            shape: ImageShape::Rounded,
            bordered: true,
            size: (Some(200.), Some(140.)),
            ..Spec::named(&["sized", "none", "rounded-bordered"])
        },
        Spec {
            fit: ImageFit::Contain,
            shape: ImageShape::Rounded,
            size: (Some(200.), Some(200.)),
            ..Spec::named(&["sized", "contain", "rounded"])
        },
    ]);
    // The Block story: as wide as its box.
    specs.extend([
        Spec {
            block: true,
            container: Some((400., None)),
            ..Spec::named(&["block", "wide"])
        },
        Spec {
            block: true,
            container: Some((160., None)),
            ..Spec::named(&["block", "narrow"])
        },
    ]);
    // The Fallback story.
    specs.push(Spec {
        bordered: true,
        size: (Some(200.), Some(200.)),
        broken: true,
        ..Spec::named(&["fallback", "broken"])
    });
    specs
});

fn cases() -> Vec<Case> {
    SPECS.iter().map(|spec| spec.case()).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    SPECS.iter().copied().find(|spec| spec.case() == *case)
}

/// The specimen named by the segments after the page's slug.
fn named(segments: &[&str]) -> Spec {
    *SPECS
        .iter()
        .find(|spec| spec.name == segments)
        .unwrap_or_else(|| panic!("no image case is named {segments:?}"))
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| ImagePage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every image specimen, or one of them.
struct ImagePage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl ImagePage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case: what the reference page renders under that
/// name. Where the reference puts the image in a box of a fixed size, so
/// does this.
fn specimen(spec: Spec) -> AnyElement {
    let source = if spec.broken {
        BROKEN.clone()
    } else {
        PICTURE.clone()
    };
    let image = Image::new(spec.case().element_id(), source)
        .accessibility_label(ALT)
        .with_fit(spec.fit)
        .with_shape(spec.shape)
        .bordered(spec.bordered)
        .shadow(spec.shadow)
        .block(spec.block)
        .when_some(spec.size.0, |this, width| this.w(px(width)))
        .when_some(spec.size.1, |this, height| this.h(px(height)));
    match spec.container {
        Some((width, height)) => div()
            .flex_none()
            .w(px(width))
            .when_some(height, |this, height| this.h(px(height)))
            .child(image)
            .into_any_element(),
        None => image.into_any_element(),
    }
}

impl Render for ImagePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec);
        }

        let row = |label: &'static str, names: &[&[&str]]| {
            Row::new(
                label,
                names.iter().map(|name| specimen(named(name))).collect(),
            )
        };
        let frames: Vec<&'static str> = FRAMES.iter().map(|frame| frame.3).collect();

        let mut groups = vec![
            specimen::states(
                "The picture's own size",
                // 22rem: room for the 320px picture with its border.
                specimen::matrix(
                    &frames[..3],
                    vec![row(
                        "No size",
                        &[
                            &["default", "plain"],
                            &["default", "bordered"],
                            &["default", "shadow"],
                        ],
                    )],
                    Lane::Rems(22.),
                ),
            ),
            specimen::states(
                "Shape, 200 by 200",
                // 14rem: room for the 200px image and its shadow.
                specimen::matrix(
                    &frames,
                    SHAPES
                        .iter()
                        .map(|(_, shape, label)| {
                            Row::new(
                                label,
                                FRAMES
                                    .iter()
                                    .map(|frame| specimen(named(&["shape", shape, frame.2])))
                                    .collect(),
                            )
                        })
                        .collect(),
                    Lane::Rems(14.),
                ),
            ),
        ];
        for (_, fit, title, boxes) in FITS {
            let columns: Vec<&'static str> = boxes.iter().map(|variant| variant.1).collect();
            let cells = boxes
                .iter()
                .map(|variant| specimen(named(&["fit", fit, variant.0])))
                .collect();
            groups.push(specimen::states(
                *title,
                // 30rem: room for the widest box, 450px.
                specimen::matrix(&columns, vec![Row::new("In a box", cells)], Lane::Rems(30.)),
            ));
        }
        groups.push(specimen::states(
            "A size of its own",
            specimen::matrix(
                &[
                    "A width",
                    "A height",
                    "Cover, circular",
                    "None, rounded",
                    "Contain, rounded",
                ],
                vec![row(
                    "Sized",
                    &[
                        &["sized", "width"],
                        &["sized", "height"],
                        &["sized", "cover", "circular-bordered"],
                        &["sized", "none", "rounded-bordered"],
                        &["sized", "contain", "rounded"],
                    ],
                )],
                Lane::Rems(14.),
            ),
        ));
        groups.push(specimen::states(
            "Block: as wide as its box",
            specimen::matrix(
                &["A 400px box", "A 160px box"],
                vec![row("Block", &[&["block", "wide"], &["block", "narrow"]])],
                Lane::Rems(27.),
            ),
        ));
        groups.push(specimen::states(
            "A picture that fails to load",
            specimen::matrix(
                &["Bordered, 200 by 200"],
                vec![row("Broken", &[&["fallback", "broken"]])],
                Lane::Rems(14.),
            ),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Choose how a picture fits its frame to keep the important part in view.",
        )
        .examples([
            example!(lead, image::lead()),
            example!("Fit", image::fits()),
            example!("Shape", image::shapes()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
