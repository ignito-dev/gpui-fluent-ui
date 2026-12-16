//! The CompoundButton page.

use gpui_fluent_ui::component::{
    ButtonAppearance, ButtonShape, CompoundButton, IconPosition, Sizable as _,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, Render,
    ScrollHandle, Styled as _, Window, px,
};

use super::button::{APPEARANCES, CALENDAR_ICONS, LONG_LABEL, appearance_names, group_title};
use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "compoundbutton",
    label: "Compound button",
    group: Group::Actions,
    cases,
    open: |_, cx| cx.new(|_| CompoundButtonPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// The accessible name of the icon-only specimen.
const GLYPH_NAME: &str = "Calendar";

/// The label and second line of every specimen with text: the Default
/// story's.
const LABEL: &str = "Example";
const SECONDARY: &str = "Secondary content";

/// Match the reference width so the long label wraps on the same words.
const LONG_WIDTH: f32 = 280.;

const EVERY: &[State] = State::CONTROL;
const REST_HOVER: &[State] = &[State::Rest, State::Hover];
const REST_DISABLED: &[State] = &[State::Rest, State::Disabled];
const REST_FOCUS: &[State] = &[State::Rest, State::Focus];
const REST_HOVER_FOCUS: &[State] = &[State::Rest, State::Hover, State::Focus];
const REST: &[State] = &[State::Rest];

/// Use the variant as the second segment of each reference case name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// The glyph, the label and the second line, in one appearance.
    Appearance(ButtonAppearance),
    /// The glyph after the text.
    IconAfter,
    /// The text alone, in one appearance.
    NoIcon(ButtonAppearance),
    DisabledFocusable(ButtonAppearance),
    IconOnly,
    Shape(ButtonShape),
    /// A label that wraps.
    LongText,
}

impl Variant {
    fn segment(self) -> String {
        match self {
            Self::Appearance(appearance) => appearance_names(appearance).0.to_owned(),
            Self::IconAfter => "icon-after".to_owned(),
            Self::NoIcon(appearance) => format!("no-icon-{}", appearance_names(appearance).0),
            Self::DisabledFocusable(appearance) => {
                format!("disabled-focusable-{}", appearance_names(appearance).0)
            }
            Self::IconOnly => "icon-only".to_owned(),
            Self::Shape(ButtonShape::Circular) => "shape-circular".to_owned(),
            Self::Shape(ButtonShape::Square) => "shape-square".to_owned(),
            Self::Shape(_) => "unlisted".to_owned(),
            Self::LongText => "long-text".to_owned(),
        }
    }

    /// The heading of the variant's group on the page.
    fn title(self) -> String {
        match self {
            Self::Appearance(appearance) => appearance_names(appearance).1.to_owned(),
            Self::IconAfter => "Glyph after the text".to_owned(),
            Self::NoIcon(appearance) => format!("{}, no glyph", appearance_names(appearance).1),
            Self::DisabledFocusable(appearance) => format!(
                "Disabled, still focusable, {}",
                appearance_names(appearance).1.to_lowercase()
            ),
            Self::IconOnly => "Glyph only".to_owned(),
            Self::Shape(ButtonShape::Circular) => "Circular".to_owned(),
            Self::Shape(ButtonShape::Square) => "Square".to_owned(),
            Self::Shape(_) => "Rounded".to_owned(),
            Self::LongText => "A label that wraps".to_owned(),
        }
    }
}

/// One compound button specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    variant: Variant,
    size: Size,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                &self.variant.segment(),
                self.size.segment,
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// The groups of specimens, in the reference's order: each a variant, its
/// sizes and its states.
fn groups() -> Vec<(Variant, &'static [Size], &'static [State])> {
    let mut groups: Vec<(Variant, &'static [Size], &'static [State])> = APPEARANCES
        .into_iter()
        .map(|appearance| (Variant::Appearance(appearance), &[Size::MEDIUM][..], EVERY))
        .collect();
    for size in [&[Size::SMALL][..], &[Size::LARGE][..]] {
        groups.push((
            Variant::Appearance(ButtonAppearance::Secondary),
            size,
            EVERY,
        ));
    }
    groups.push((Variant::IconAfter, &[Size::MEDIUM], REST_HOVER));
    for appearance in [ButtonAppearance::Secondary, ButtonAppearance::Primary] {
        groups.push((Variant::NoIcon(appearance), &[Size::MEDIUM], REST_DISABLED));
    }
    for appearance in [ButtonAppearance::Secondary, ButtonAppearance::Primary] {
        groups.push((
            Variant::DisabledFocusable(appearance),
            &[Size::MEDIUM],
            REST_FOCUS,
        ));
    }
    groups.push((Variant::IconOnly, Size::ALL, REST_HOVER_FOCUS));
    for shape in [ButtonShape::Circular, ButtonShape::Square] {
        groups.push((Variant::Shape(shape), &[Size::MEDIUM], REST_FOCUS));
    }
    groups.push((Variant::LongText, &[Size::MEDIUM], REST));
    groups
}

fn specs() -> impl Iterator<Item = Spec> {
    groups().into_iter().flat_map(|(variant, sizes, states)| {
        sizes.iter().flat_map(move |size| {
            states.iter().map(move |state| Spec {
                variant,
                size: *size,
                state: *state,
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

/// One specimen alone, focusable through `handle`.
fn isolated(spec: Spec, handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|_| CompoundButtonPage::new(Some((spec, handle))))
        .into()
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

/// The specimen of one case, built from the values its name carries.
fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> CompoundButton {
    let button = CompoundButton::new(spec.case().element_id())
        .with_size(spec.size.tier)
        .disabled(spec.state.is_disabled());
    let with_text = |button: CompoundButton| button.label(LABEL).secondary_content(SECONDARY);
    let button = match spec.variant {
        Variant::Appearance(appearance) => {
            let button = with_text(button.with_appearance(appearance).icon(CALENDAR_ICONS.0));
            // The Appearance story bundles the glyph on outline, subtle and
            // transparent, and passes the regular one alone on the others.
            match appearance {
                ButtonAppearance::Secondary | ButtonAppearance::Primary => button,
                _ => button.selected_icon(CALENDAR_ICONS.1),
            }
        }
        Variant::IconAfter => {
            with_text(button.icon(CALENDAR_ICONS.0)).with_icon_position(IconPosition::After)
        }
        Variant::NoIcon(appearance) => with_text(button.with_appearance(appearance)),
        Variant::DisabledFocusable(appearance) => {
            with_text(button.with_appearance(appearance).disabled_focusable(true))
        }
        Variant::IconOnly => button
            .icon(CALENDAR_ICONS.0)
            .accessibility_label(GLYPH_NAME),
        Variant::Shape(shape) => with_text(button.with_shape(shape)),
        Variant::LongText => button
            .label(LONG_LABEL)
            .secondary_content(SECONDARY)
            .w(px(LONG_WIDTH)),
    };
    match focus {
        Some(handle) => button.track_focus(handle),
        None => button,
    }
}

/// Every compound button specimen, or one of them.
struct CompoundButtonPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl CompoundButtonPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for CompoundButtonPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle)).into_any_element();
        }

        let groups = groups().into_iter().map(|(variant, sizes, states)| {
            let columns: Vec<&'static str> = sizes.iter().map(|size| size.label).collect();
            let rows = states
                .iter()
                .filter(|state| **state != State::Pressed)
                .map(|state| {
                    let cells: Vec<AnyElement> = sizes
                        .iter()
                        .map(|size| {
                            specimen(
                                Spec {
                                    variant,
                                    size: *size,
                                    state: *state,
                                },
                                None,
                            )
                            .into_any_element()
                        })
                        .collect();
                    Row::for_state(*state, true, cells)
                })
                .collect();
            let title = group_title(variant.title(), sizes);
            // 18rem: room for the reference's 280px button.
            specimen::states(title, specimen::matrix(&columns, rows, Lane::Rems(18.)))
        });

        let header = specimen::page_header(
            PAGE.label,
            "Add a short description below the button label when people need more context to \
             choose an action.",
        )
        .examples([
            example!(lead, compoundbutton::lead(window, cx)),
            example!("Appearance", compoundbutton::appearances(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
