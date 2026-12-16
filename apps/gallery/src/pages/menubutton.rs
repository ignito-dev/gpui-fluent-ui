//! The MenuButton page: Fluent's `MenuButton`, which is
//! [`Button::menu_button`] here.

use gpui_fluent_ui::component::{Button, ButtonAppearance, ButtonShape, Sizable as _};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, Render,
    ScrollHandle, Styled as _, Window, px,
};

use super::button::{APPEARANCES, CALENDAR_ICONS, LONG_LABEL, appearance_names, group_title};
use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "menubutton",
    label: "Menu button",
    group: Group::Actions,
    cases,
    open: |_, cx| cx.new(|_| MenuButtonPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// The accessible name of the icon-only specimen.
const GLYPH_NAME: &str = "Calendar";

/// The label of every labelled specimen: the Default story's.
const LABEL: &str = "Example";

/// A specimen's state: an interaction state, or open, which is
/// `aria-expanded` at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    State(State),
    Expanded,
}

impl Look {
    fn segment(self) -> &'static str {
        match self {
            Self::State(state) => state.segment(),
            Self::Expanded => "expanded",
        }
    }

    fn state(self) -> State {
        match self {
            Self::State(state) => state,
            Self::Expanded => State::Rest,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::State(State::Rest) => "Rest",
            Self::State(State::Hover) => "Hover",
            Self::State(State::Pressed) => "Pressed",
            Self::State(State::Focus) => "Focus",
            Self::State(State::Disabled) => "Disabled",
            Self::State(State::Readonly) => "Read-only",
            Self::Expanded => "Expanded",
        }
    }
}

/// Every state of the core grid.
const EVERY: &[Look] = &[
    Look::State(State::Rest),
    Look::State(State::Hover),
    Look::State(State::Pressed),
    Look::State(State::Focus),
    Look::State(State::Disabled),
    Look::Expanded,
];
const REST_HOVER_EXPANDED: &[Look] = &[
    Look::State(State::Rest),
    Look::State(State::Hover),
    Look::Expanded,
];
const REST_FOCUS_EXPANDED: &[Look] = &[
    Look::State(State::Rest),
    Look::State(State::Focus),
    Look::Expanded,
];
const REST_FOCUS: &[Look] = &[Look::State(State::Rest), Look::State(State::Focus)];

/// Use the variant as the second segment of each reference case name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// A label and the chevron, in one appearance.
    Appearance(ButtonAppearance),
    /// The Appearance story's glyph before the label.
    IconLabel(ButtonAppearance),
    IconOnly,
    Shape(ButtonShape),
    DisabledFocusable,
    LongText,
}

impl Variant {
    fn segment(self) -> String {
        match self {
            Self::Appearance(appearance) => appearance_names(appearance).0.to_owned(),
            Self::IconLabel(appearance) => format!("icon-label-{}", appearance_names(appearance).0),
            Self::IconOnly => "icon-only".to_owned(),
            Self::Shape(ButtonShape::Circular) => "shape-circular".to_owned(),
            Self::Shape(ButtonShape::Square) => "shape-square".to_owned(),
            Self::Shape(_) => "unlisted".to_owned(),
            Self::DisabledFocusable => "disabled-focusable".to_owned(),
            Self::LongText => "long-text".to_owned(),
        }
    }

    /// The heading of the variant's group on the page.
    fn title(self) -> String {
        match self {
            Self::Appearance(value) => appearance_names(value).1.to_owned(),
            Self::IconLabel(value) => format!("{}, with a glyph", appearance_names(value).1),
            Self::IconOnly => "Glyph only".to_owned(),
            Self::Shape(ButtonShape::Circular) => "Circular".to_owned(),
            Self::Shape(ButtonShape::Square) => "Square".to_owned(),
            Self::Shape(_) => "Rounded".to_owned(),
            Self::DisabledFocusable => "Disabled, still focusable".to_owned(),
            Self::LongText => "Long label".to_owned(),
        }
    }
}

/// One menu button specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    variant: Variant,
    size: Size,
    look: Look,
}

impl Spec {
    fn case(self) -> Case {
        let state = self.look.state();
        Case::new(
            &[
                PAGE.slug,
                &self.variant.segment(),
                self.size.segment,
                self.look.segment(),
            ],
            state,
            match self.look {
                Look::Expanded => Support::Supported,
                Look::State(state) => state.support(),
            },
        )
    }
}

/// The groups of specimens, in the reference's order: each a variant, its
/// sizes and its states.
fn groups() -> Vec<(Variant, &'static [Size], &'static [Look])> {
    let mut groups: Vec<(Variant, &'static [Size], &'static [Look])> = APPEARANCES
        .into_iter()
        .map(|appearance| (Variant::Appearance(appearance), &[Size::MEDIUM][..], EVERY))
        .collect();
    groups.push((
        Variant::Appearance(ButtonAppearance::Secondary),
        &[Size::SMALL],
        EVERY,
    ));
    groups.push((
        Variant::Appearance(ButtonAppearance::Secondary),
        &[Size::LARGE],
        EVERY,
    ));
    groups.extend(APPEARANCES.into_iter().map(|appearance| {
        (
            Variant::IconLabel(appearance),
            &[Size::MEDIUM][..],
            REST_HOVER_EXPANDED,
        )
    }));
    groups.push((Variant::IconOnly, Size::ALL, REST_FOCUS_EXPANDED));
    groups.push((
        Variant::Shape(ButtonShape::Circular),
        &[Size::MEDIUM],
        REST_FOCUS_EXPANDED,
    ));
    groups.push((
        Variant::Shape(ButtonShape::Square),
        &[Size::MEDIUM],
        REST_FOCUS_EXPANDED,
    ));
    groups.push((Variant::DisabledFocusable, &[Size::MEDIUM], REST_FOCUS));
    groups.push((
        Variant::LongText,
        &[Size::MEDIUM],
        &[Look::State(State::Rest)],
    ));
    groups
}

fn specs() -> impl Iterator<Item = Spec> {
    groups().into_iter().flat_map(|(variant, sizes, looks)| {
        sizes.iter().flat_map(move |size| {
            looks.iter().map(move |look| Spec {
                variant,
                size: *size,
                look: *look,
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
    cx.new(|_| MenuButtonPage::new(Some((spec, handle)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.look == Look::State(State::Focus);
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

/// The specimen of one case, built from the values its name carries. A menu
/// button is expanded by the menu it opens; here the case says so itself,
/// which is all the menu does to it.
fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> Button {
    let state = spec.look.state();
    let button = Button::new(spec.case().element_id())
        .menu_button()
        .with_size(spec.size.tier)
        .disabled(state.is_disabled())
        .expanded(spec.look == Look::Expanded);
    let button = match spec.variant {
        Variant::Appearance(appearance) => button.with_appearance(appearance).label(LABEL),
        Variant::IconLabel(appearance) => {
            let button = button
                .with_appearance(appearance)
                .icon(CALENDAR_ICONS.0)
                .label(LABEL);
            // The Appearance story bundles the glyph on outline, subtle and
            // transparent, and passes the regular one alone on the others.
            match appearance {
                ButtonAppearance::Secondary | ButtonAppearance::Primary => button,
                _ => button.selected_icon(CALENDAR_ICONS.1),
            }
        }
        Variant::IconOnly => button
            .icon(CALENDAR_ICONS.0)
            .accessibility_label(GLYPH_NAME),
        Variant::Shape(shape) => button.with_shape(shape).label(LABEL),
        Variant::DisabledFocusable => button.disabled_focusable(true).label(LABEL),
        Variant::LongText => button.label(LONG_LABEL).wrap_label(true).w(px(280.)),
    };
    match focus {
        Some(handle) => button.track_focus(handle),
        None => button,
    }
}

/// Every menu button specimen, or one of them.
struct MenuButtonPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl MenuButtonPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for MenuButtonPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle)).into_any_element();
        }

        let groups = groups().into_iter().map(|(variant, sizes, looks)| {
            let columns: Vec<&'static str> = sizes.iter().map(|size| size.label).collect();
            let rows = looks
                .iter()
                .filter(|look| **look != Look::State(State::Pressed))
                .map(|look| {
                    let cells: Vec<AnyElement> = sizes
                        .iter()
                        .map(|size| {
                            specimen(
                                Spec {
                                    variant,
                                    size: *size,
                                    look: *look,
                                },
                                None,
                            )
                            .into_any_element()
                        })
                        .collect();
                    match look {
                        Look::State(state) => Row::for_state(*state, true, cells),
                        Look::Expanded => Row::new(look.label(), cells),
                    }
                })
                .collect();
            let title = group_title(variant.title(), sizes);
            let lane = if variant == Variant::LongText {
                Lane::Rems(20.)
            } else {
                Lane::Button
            };
            specimen::states(title, specimen::matrix(&columns, rows, lane))
        });

        let header = specimen::page_header(
            PAGE.label,
            "Open a menu of related actions when no single action should be the default.",
        )
        .examples([
            example!(lead, menubutton::lead(window, cx)),
            example!("Appearance", menubutton::appearances(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
