//! The AvatarGroup page.

use std::sync::{Arc, LazyLock};

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    AvatarGroup, AvatarGroupIndicator, AvatarGroupItem, AvatarGroupLayout, AvatarSize,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Image, ImageFormat, IntoElement,
    ParentElement, Render, ScrollHandle, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "avatargroup",
    label: "Avatar group",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| AvatarGroupPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

const SIZES: &[(AvatarSize, &str)] = &[
    (AvatarSize::Size16, "16"),
    (AvatarSize::Size20, "20"),
    (AvatarSize::Size24, "24"),
    (AvatarSize::Size28, "28"),
    (AvatarSize::Size32, "32"),
    (AvatarSize::Size36, "36"),
    (AvatarSize::Size40, "40"),
    (AvatarSize::Size48, "48"),
    (AvatarSize::Size56, "56"),
    (AvatarSize::Size64, "64"),
    (AvatarSize::Size72, "72"),
    (AvatarSize::Size96, "96"),
    (AvatarSize::Size120, "120"),
    (AvatarSize::Size128, "128"),
];

/// One size for each width of the overflow button's border.
const STATE_SIZES: &[(AvatarSize, &str)] = &[
    (AvatarSize::Size32, "32"),
    (AvatarSize::Size40, "40"),
    (AvatarSize::Size64, "64"),
    (AvatarSize::Size96, "96"),
];

/// The reference's people, invented.
pub const PEOPLE: [&str; 11] = [
    "Mira Castell",
    "Jonas Petrov",
    "Aiko Tanabe",
    "Lucia Ferrand",
    "Omar Haddad",
    "Priya Raman",
    "Tomas Lindqvist",
    "Nadia Okafor",
    "Henrik Voss",
    "Carmen Duarte",
    "Felix Abernathy",
];

/// The reference's picture, `reference/src/assets/test-picture.png`.
static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../reference/src/assets/test-picture.png"
        ))
        .to_vec(),
    ))
});

/// What each avatar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    Initials,
    Image,
    /// No name: the person glyph.
    Icon,
}

/// How a specimen is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    /// The group alone, its popover closed and its tooltip hidden whatever
    /// the pointer and the keyboard do.
    Closed,
    /// The group with its popover open above it; the group is the case.
    Open,
    /// The same, with the popover's surface as the case: rows are its height
    /// in the reference's stage.
    Surface(f32),
    /// The group with the overflow button's tooltip held visible; the
    /// tooltip is the case.
    Tooltip,
}

/// One group specimen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spec {
    layout: AvatarGroupLayout,
    size: AvatarSize,
    /// How many of the reference's people, from the first.
    people: usize,
    max: Option<usize>,
    content: Content,
    indicator: Option<AvatarGroupIndicator>,
    count: Option<usize>,
    shown: Shown,
}

impl Spec {
    const fn new(layout: AvatarGroupLayout, size: AvatarSize, people: usize) -> Self {
        Self {
            layout,
            size,
            people,
            max: None,
            content: Content::Initials,
            indicator: None,
            count: None,
            shown: Shown::Closed,
        }
    }

    /// One avatar and the overflow button, which stands for three more.
    const fn overflow(size: AvatarSize, indicator: AvatarGroupIndicator) -> Self {
        Self {
            max: Some(2),
            indicator: Some(indicator),
            ..Self::new(AvatarGroupLayout::Spread, size, 4)
        }
    }
}

const LAYOUTS: [(AvatarGroupLayout, &str); 2] = [
    (AvatarGroupLayout::Spread, "spread"),
    (AvatarGroupLayout::Stack, "stack"),
];

const INDICATORS: [(AvatarGroupIndicator, &str); 2] = [
    (AvatarGroupIndicator::Count, "count"),
    (AvatarGroupIndicator::Icon, "icon"),
];

/// Every case, with its specimen, in the order of
/// `reference/cases/avatargroup.md`.
fn specs() -> Vec<(Case, Spec)> {
    let case = |segments: &[&str], state: State| {
        let mut all = vec![PAGE.slug];
        all.extend_from_slice(segments);
        Case::new(&all, state, state.support())
    };
    let rest = |segments: &[&str]| case(segments, State::Rest);
    let mut specs = Vec::new();
    for (layout, layout_name) in LAYOUTS {
        for &(size, size_name) in SIZES {
            specs.push((
                rest(&[layout_name, size_name]),
                Spec::new(layout, size, PEOPLE.len()),
            ));
        }
    }
    for (layout, layout_name) in LAYOUTS {
        specs.push((
            rest(&[layout_name, "all-inline"]),
            Spec::new(layout, AvatarSize::Size32, 3),
        ));
    }
    for (indicator, indicator_name) in INDICATORS {
        for &(size, size_name) in SIZES {
            specs.push((
                rest(&["overflow", indicator_name, size_name, "rest"]),
                Spec::overflow(size, indicator),
            ));
        }
    }
    for (indicator, indicator_name) in INDICATORS {
        for &(size, size_name) in STATE_SIZES {
            for state in [State::Hover, State::Pressed, State::Focus] {
                specs.push((
                    case(
                        &["overflow", indicator_name, size_name, state.segment()],
                        state,
                    ),
                    Spec::overflow(size, indicator),
                ));
            }
            specs.push((
                rest(&["overflow", indicator_name, size_name, "open"]),
                Spec {
                    shown: Shown::Open,
                    ..Spec::overflow(size, indicator)
                },
            ));
        }
    }
    specs.push((
        rest(&["overflow", "count-over-99", "32", "rest"]),
        Spec {
            count: Some(120),
            ..Spec::overflow(AvatarSize::Size32, AvatarGroupIndicator::Count)
        },
    ));
    for (people, people_name) in [(2, "2"), (3, "3")] {
        for &(size, size_name) in SIZES {
            specs.push((
                rest(&["pie", people_name, size_name]),
                Spec::new(AvatarGroupLayout::Pie, size, people),
            ));
        }
    }
    specs.push((
        rest(&["pie", "1", "32"]),
        Spec::new(AvatarGroupLayout::Pie, AvatarSize::Size32, 1),
    ));
    for (size, size_name) in [(AvatarSize::Size32, "32"), (AvatarSize::Size64, "64")] {
        specs.push((
            case(&["pie", "focus", size_name], State::Focus),
            Spec::new(AvatarGroupLayout::Pie, size, 3),
        ));
    }
    for (content, content_name) in [(Content::Image, "image"), (Content::Icon, "icon")] {
        for (layout, layout_name) in LAYOUTS {
            specs.push((
                rest(&["content", layout_name, content_name, "32"]),
                Spec {
                    max: Some(3),
                    content,
                    ..Spec::new(layout, AvatarSize::Size32, 4)
                },
            ));
        }
        for (size, size_name) in [(AvatarSize::Size32, "32"), (AvatarSize::Size64, "64")] {
            specs.push((
                rest(&["content", "pie", content_name, size_name]),
                Spec {
                    content,
                    ..Spec::new(AvatarGroupLayout::Pie, size, 3)
                },
            ));
        }
    }
    specs.push((
        rest(&["popover", "two"]),
        Spec {
            max: Some(2),
            shown: Shown::Surface(80.),
            ..Spec::new(AvatarGroupLayout::Spread, AvatarSize::Size32, 3)
        },
    ));
    specs.push((
        rest(&["popover", "scrolling"]),
        Spec {
            shown: Shown::Surface(220.),
            ..Spec::new(AvatarGroupLayout::Spread, AvatarSize::Size32, PEOPLE.len())
        },
    ));
    specs.push((
        rest(&["tooltip"]),
        Spec {
            max: Some(2),
            shown: Shown::Tooltip,
            ..Spec::new(AvatarGroupLayout::Spread, AvatarSize::Size32, 4)
        },
    ));
    specs
}

fn cases() -> Vec<Case> {
    specs().into_iter().map(|(case, _)| case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<(Case, Spec)> {
    specs().into_iter().find(|(found, _)| found == case)
}

/// One specimen alone.
fn isolated((case, spec): (Case, Spec), cx: &mut App) -> AnyView {
    cx.new(|_| AvatarGroupPage::new(Some((case, spec)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let found = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = case.state() == State::Focus;
    if keyboard_focus {
        // The overflow button is the group’s only tab stop.
        super::focus_first_tab_stop(window);
    }
    Some(Isolation {
        view: isolated(found, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every group specimen, or one of them.
struct AvatarGroupPage {
    isolated: Option<(Case, Spec)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl AvatarGroupPage {
    fn new(isolated: Option<(Case, Spec)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The group a spec describes, live: its popover and its tooltip left to
/// the pointer and the keyboard.
fn group(id: impl Into<gpui_fluent_ui::ElementId>, spec: Spec) -> AvatarGroup {
    let people = PEOPLE[..spec.people].iter().map(|name| match spec.content {
        Content::Initials => AvatarGroupItem::new().name(*name),
        Content::Image => AvatarGroupItem::new().name(*name).image(IMAGE.clone()),
        Content::Icon => AvatarGroupItem::new(),
    });
    AvatarGroup::new(id)
        .with_layout(spec.layout)
        .with_avatar_size(spec.size)
        .items(people)
        .when_some(spec.max, AvatarGroup::max_inline_items)
        .when_some(spec.indicator, AvatarGroup::with_indicator)
        .when_some(spec.count, AvatarGroup::count)
}

/// The specimen of one case.
fn specimen(case: &Case, spec: Spec) -> AnyElement {
    let group = group(case.element_id(), spec);
    // The reference's stage for an open surface: the group at its foot,
    // with room above for the surface.
    let stage = |height: f32| {
        div()
            .flex()
            .flex_none()
            .items_end()
            .justify_center()
            .w(px(380.))
            .h(px(height))
            .p(Space::S)
    };
    match spec.shown {
        // A press opens the popover and a hover or the focus brings up the
        // tooltip, neither of which the reference's forced states do.
        Shown::Closed => group.open(false).tooltip_visible(false).into_any_element(),
        Shown::Open => stage(112. + f32::from(spec.size.edge()) + 16.)
            .child(group.open(true).tooltip_visible(false))
            .into_any_element(),
        Shown::Surface(height) => stage(height + 32. + 16.)
            .child(group.open(true).tooltip_visible(false))
            .into_any_element(),
        Shown::Tooltip => div()
            .flex()
            .flex_none()
            .items_end()
            .justify_center()
            .w(px(260.))
            .h(px(96.))
            .p(Space::S)
            .child(group.open(false).tooltip_visible(true))
            .into_any_element(),
    }
}

/// The groups of the page, by the first segments of their cases' names.
/// The states, the open popover and the tooltip are the live groups'.
const GROUPS: &[(&str, &str)] = &[
    ("Spread", "avatargroup/spread/"),
    ("Stack", "avatargroup/stack/"),
    ("Pie, three people", "avatargroup/pie/3/"),
    ("Pie, two people", "avatargroup/pie/2/"),
    ("Pie, one person", "avatargroup/pie/1/"),
    ("Overflow button, count", "avatargroup/overflow/count/"),
    ("Overflow button, icon", "avatargroup/overflow/icon/"),
    ("A count over 99", "avatargroup/overflow/count-over-99/"),
    ("Pictures and glyphs", "avatargroup/content/"),
];

impl Render for AvatarGroupPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((case, spec)) = &self.isolated {
            return specimen(case, *spec);
        }

        // Room inside a card's padding and a cell's padding so wide groups
        // (such as 128px avatars) overflow into their own overflow button at
        // narrow windows rather than running past the page's right edge.
        let available = specimen::content_width(window, cx) - Space::M.pixels() * 4.;
        let all = specs();
        let mut groups = Vec::new();
        for (title, prefix) in GROUPS {
            let cells: Vec<AnyElement> = all
                .iter()
                .filter(|(case, spec)| {
                    case.name().starts_with(prefix)
                        && case.state() == State::Rest
                        && spec.shown == Shown::Closed
                })
                .map(|(case, spec)| {
                    let mut spec = *spec;
                    if spec.layout != AvatarGroupLayout::Pie && spec.max.is_none() {
                        let edge = f32::from(spec.size.edge());
                        let step = match spec.layout {
                            AvatarGroupLayout::Spread => edge + f32::from(Space::Xs.pixels()),
                            AvatarGroupLayout::Stack => edge * 0.85,
                            AvatarGroupLayout::Pie => edge,
                        };
                        let slots = (f32::from(available) / step).floor().max(2.) as usize;
                        // Default `max_inline_items` is 5, plus 1 overflow button
                        // when more people exist than fit inline.
                        let needed = if spec.people > 5 { 6 } else { spec.people };
                        if slots < needed {
                            spec.max = Some(slots.saturating_sub(1).max(1));
                        }
                    }
                    // Room round each for the stack's rings.
                    div()
                        .p(Space::M)
                        .child(group(case.element_id(), spec))
                        .into_any_element()
                })
                .collect();
            groups.push(specimen::figure(
                *title,
                div().flex().flex_wrap().items_center().children(cells),
            ));
        }

        let header = specimen::page_header(
            PAGE.label,
            "Show who belongs to a group and let people open the overflow list to see everyone.",
        )
        .examples([
            example!(lead, avatargroup::lead(cx)),
            example!("Layout", avatargroup::layouts()),
            example!("Overflow", avatargroup::overflow()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
