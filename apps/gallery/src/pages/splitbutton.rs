//! The SplitButton page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::{
    ButtonAppearance, ButtonShape, IconPosition, Sizable as _, SplitButton,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, Render,
    ScrollHandle, Styled as _, Window, px,
};

use super::button::{APPEARANCES, LONG_LABEL, appearance_names, group_title};
use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, POINTER_ONLY, Size, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "splitbutton",
    label: "Split button",
    group: Group::Actions,
    cases,
    open: |_, cx| cx.new(|_| SplitButtonPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        let handles = Handles::new(cx);
        Some(isolated(spec, handles, cx))
    },
    isolate,
};

/// The glyph of Fluent's Icon and Size stories.
const GLYPH: IconName = IconName::CalendarMonth;

/// The menu half's own glyph in the Icon story.
const MENU_GLYPH: IconName = IconName::Filter;

/// The accessible name of the icon-only primary half.
const GLYPH_NAME: &str = "Calendar";

/// The label of every labelled specimen: the Default story's.
const LABEL: &str = "Example";

/// Which half of the split button a state is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Primary,
    Menu,
}

/// A specimen's state: one of a half's, or the whole control's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Rest,
    /// Hover, pressed or focus, on one half.
    Half(State, On),
    /// The menu is open: `expanded` on the menu half, at rest.
    Expanded,
    Disabled,
}

impl Look {
    fn segment(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Half(State::Hover, On::Primary) => "hover-primary",
            Self::Half(State::Pressed, On::Primary) => "pressed-primary",
            Self::Half(State::Focus, On::Primary) => "focus-primary",
            Self::Half(State::Hover, On::Menu) => "hover-menu",
            Self::Half(State::Pressed, On::Menu) => "pressed-menu",
            Self::Half(State::Focus, On::Menu) => "focus-menu",
            Self::Half(..) => "unlisted",
            Self::Expanded => "expanded",
            Self::Disabled => "disabled",
        }
    }

    /// The state the comparison suite supplies. It aims the pointer and the
    /// keyboard at the half the name says.
    fn state(self) -> State {
        match self {
            Self::Half(state, _) => state,
            Self::Disabled => State::Disabled,
            Self::Rest | Self::Expanded => State::Rest,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Rest => "Rest",
            Self::Half(State::Hover, On::Primary) => "Hover, action",
            Self::Half(State::Pressed, On::Primary) => "Pressed, action",
            Self::Half(State::Focus, On::Primary) => "Focus, action",
            Self::Half(State::Hover, On::Menu) => "Hover, menu",
            Self::Half(State::Pressed, On::Menu) => "Pressed, menu",
            Self::Half(State::Focus, On::Menu) => "Focus, menu",
            Self::Half(..) => "Other",
            Self::Expanded => "Expanded",
            Self::Disabled => "Disabled",
        }
    }
}

const EVERY: &[Look] = &[
    Look::Rest,
    Look::Half(State::Hover, On::Primary),
    Look::Half(State::Pressed, On::Primary),
    Look::Half(State::Focus, On::Primary),
    Look::Half(State::Hover, On::Menu),
    Look::Half(State::Pressed, On::Menu),
    Look::Half(State::Focus, On::Menu),
    Look::Expanded,
    Look::Disabled,
];
const ICON_BEFORE: &[Look] = &[
    Look::Rest,
    Look::Half(State::Hover, On::Primary),
    Look::Expanded,
];
const REST: &[Look] = &[Look::Rest];
const MENU_ICON: &[Look] = &[
    Look::Rest,
    Look::Half(State::Hover, On::Menu),
    Look::Expanded,
];
const ICON_ONLY: &[Look] = &[
    Look::Rest,
    Look::Half(State::Focus, On::Primary),
    Look::Expanded,
];
const FOCUS_EACH: &[Look] = &[
    Look::Rest,
    Look::Half(State::Focus, On::Primary),
    Look::Half(State::Focus, On::Menu),
];

/// Use the variant as the second segment of each reference case name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// A label, in one appearance.
    Appearance(ButtonAppearance),
    /// The glyph before the label.
    IconBefore,
    /// The glyph after the label.
    IconAfter,
    /// The glyph before the label, and the menu half's own glyph.
    MenuIcon,
    IconOnly,
    Shape(ButtonShape),
    DisabledFocusable(ButtonAppearance),
    LongText,
}

impl Variant {
    fn segment(self) -> String {
        match self {
            Self::Appearance(appearance) => appearance_names(appearance).0.to_owned(),
            Self::IconBefore => "icon-before".to_owned(),
            Self::IconAfter => "icon-after".to_owned(),
            Self::MenuIcon => "menu-icon".to_owned(),
            Self::IconOnly => "icon-only".to_owned(),
            Self::LongText => "long-text".to_owned(),
            Self::Shape(ButtonShape::Circular) => "shape-circular".to_owned(),
            Self::Shape(ButtonShape::Square) => "shape-square".to_owned(),
            Self::Shape(_) => "unlisted".to_owned(),
            Self::DisabledFocusable(appearance) => {
                format!("disabled-focusable-{}", appearance_names(appearance).0)
            }
        }
    }

    /// The heading of the variant's group on the page.
    fn title(self) -> String {
        match self {
            Self::Appearance(appearance) => appearance_names(appearance).1.to_owned(),
            Self::IconBefore => "Glyph before the label".to_owned(),
            Self::IconAfter => "Glyph after the label".to_owned(),
            Self::MenuIcon => "A glyph of its own on the menu half".to_owned(),
            Self::IconOnly => "Glyph only".to_owned(),
            Self::LongText => "Long label".to_owned(),
            Self::Shape(ButtonShape::Circular) => "Circular".to_owned(),
            Self::Shape(ButtonShape::Square) => "Square".to_owned(),
            Self::Shape(_) => "Rounded".to_owned(),
            Self::DisabledFocusable(appearance) => format!(
                "Disabled, still focusable, {}",
                appearance_names(appearance).1.to_lowercase()
            ),
        }
    }
}

/// One split button specimen.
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
            match state {
                State::Hover | State::Pressed => Support::Unsupported(POINTER_ONLY),
                _ => Support::Supported,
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
    groups.push((Variant::IconBefore, &[Size::MEDIUM], ICON_BEFORE));
    groups.push((Variant::IconAfter, &[Size::MEDIUM], REST));
    groups.push((Variant::MenuIcon, &[Size::MEDIUM], MENU_ICON));
    groups.push((Variant::IconOnly, Size::ALL, ICON_ONLY));
    groups.push((
        Variant::Shape(ButtonShape::Circular),
        &[Size::MEDIUM],
        FOCUS_EACH,
    ));
    groups.push((
        Variant::Shape(ButtonShape::Square),
        &[Size::MEDIUM],
        FOCUS_EACH,
    ));
    groups.push((
        Variant::DisabledFocusable(ButtonAppearance::Secondary),
        &[Size::MEDIUM],
        FOCUS_EACH,
    ));
    groups.push((
        Variant::DisabledFocusable(ButtonAppearance::Primary),
        &[Size::MEDIUM],
        FOCUS_EACH,
    ));
    groups.push((Variant::LongText, &[Size::MEDIUM], &[Look::Rest]));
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

/// The focus handles of one specimen's two halves.
#[derive(Clone)]
struct Handles {
    primary: FocusHandle,
    menu: FocusHandle,
}

impl Handles {
    fn new(cx: &mut App) -> Self {
        Self {
            primary: cx.focus_handle().tab_stop(true),
            menu: cx.focus_handle().tab_stop(true),
        }
    }
}

/// One specimen alone, its halves focusable through `handles`.
fn isolated(spec: Spec, handles: Handles, cx: &mut App) -> AnyView {
    cx.new(|_| SplitButtonPage::new(Some((spec, handles))))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let handles = Handles::new(cx);
    let focused = match spec.look {
        Look::Half(State::Focus, On::Primary) => Some(&handles.primary),
        Look::Half(State::Focus, On::Menu) => Some(&handles.menu),
        _ => None,
    };
    if let Some(handle) = focused {
        window.focus(handle, cx);
    }
    Some(Isolation {
        keyboard_focus: focused.is_some(),
        view: isolated(spec, handles, cx),
        frame: Frame::Fit,
    })
}

/// The specimen of one case, built from the values its name carries. The
/// menu half is expanded by the menu it opens; here the case says so itself,
/// which is all the menu does to it.
fn specimen(spec: Spec, handles: Option<&Handles>) -> SplitButton {
    let button = SplitButton::new(spec.case().element_id())
        .with_size(spec.size.tier)
        .disabled(spec.look == Look::Disabled)
        .expanded(spec.look == Look::Expanded);
    let button = match spec.variant {
        Variant::Appearance(appearance) => button.with_appearance(appearance).label(LABEL),
        Variant::IconBefore => button.icon(GLYPH).label(LABEL),
        Variant::IconAfter => button
            .icon(GLYPH)
            .with_icon_position(IconPosition::After)
            .label(LABEL),
        Variant::MenuIcon => button.icon(GLYPH).menu_icon(MENU_GLYPH).label(LABEL),
        Variant::IconOnly => button.icon(GLYPH).accessibility_label(GLYPH_NAME),
        Variant::LongText => button.label(LONG_LABEL).wrap_label(true).w(px(304.)),
        Variant::Shape(shape) => button.with_shape(shape).label(LABEL),
        Variant::DisabledFocusable(appearance) => button
            .with_appearance(appearance)
            .disabled_focusable(true)
            .label(LABEL),
    };
    match handles {
        Some(handles) => button
            .track_focus(&handles.primary)
            .track_menu_focus(&handles.menu),
        None => button,
    }
}

/// Every split button specimen, or one of them.
struct SplitButtonPage {
    isolated: Option<(Spec, Handles)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SplitButtonPage {
    fn new(isolated: Option<(Spec, Handles)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for SplitButtonPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handles)) = &self.isolated {
            return specimen(*spec, Some(handles)).into_any_element();
        }

        // Exercise pressed and focus states directly with the pointer or Tab.
        let groups = groups().into_iter().map(|(variant, sizes, looks)| {
            let columns: Vec<&'static str> = sizes.iter().map(|size| size.label).collect();
            let rows = looks
                .iter()
                .filter(|look| matches!(look, Look::Rest | Look::Expanded | Look::Disabled))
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
                        Look::Disabled => Row::for_state(State::Disabled, true, cells),
                        _ => Row::new(look.label(), cells),
                    }
                })
                .collect();
            let title = group_title(variant.title(), sizes);
            let width = if variant == Variant::LongText {
                21.
            } else {
                10.
            };
            specimen::states(title, specimen::matrix(&columns, rows, Lane::Rems(width)))
        });

        let header = specimen::page_header(
            PAGE.label,
            "Put the default action on the button and offer related alternatives in its menu.",
        )
        .examples([
            example!(lead, splitbutton::lead(window, cx)),
            example!("Appearance", splitbutton::appearances(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
