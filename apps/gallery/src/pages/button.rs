//! The Button page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::{
    Button, ButtonAppearance, ButtonShape, IconPosition, Sizable as _,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, Render,
    ScrollHandle, Styled as _, Window, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "button",
    label: "Button",
    group: Group::Actions,
    cases,
    open: |_, cx| cx.new(|_| ButtonPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// Match the reference icon for the Save action (`SaveRegular`).
const GLYPH: IconName = IconName::Save;

/// Name the action for screen readers when the button has no visible label.
const GLYPH_NAME: &str = "Save";

pub(super) const LONG_LABEL: &str = "Long text wraps after it hits the max width of the component";

/// Pair the regular calendar icon with its filled variant for selected and hover states.
pub(super) const CALENDAR_ICONS: (IconName, IconName) =
    (IconName::CalendarMonth, IconName::CalendarMonthFilled);

fn bundled(button: Button) -> Button {
    button
        .icon(CALENDAR_ICONS.0)
        .selected_icon(CALENDAR_ICONS.1)
}

/// Use the variant as the second segment of each reference case name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// The core grid: one appearance, the default shape, a label.
    Appearance(ButtonAppearance),
    /// A non-default shape, in the default appearance.
    Shape(ButtonShape),
    IconOnly,
    IconLabel,
    /// Icon and label on the brand colour, which is what proves the glyph
    /// takes the on-brand foreground.
    IconLabelPrimary,
    /// Icon and label in an appearance that colours the glyph apart from the
    /// label: outline, subtle or transparent.
    IconLabelIn(ButtonAppearance),
    /// The glyph after the label.
    IconAfter,
    /// A toggle button: Fluent's `ToggleButton`, which is
    /// [`Button::selected`] here.
    Toggle {
        appearance: ButtonAppearance,
        checked: bool,
        icon: bool,
    },
    /// Fluent's `disabledFocusable`: drawn disabled, still a tab stop.
    DisabledFocusable(ButtonAppearance),
    /// The Loading story's button while it loads: [`Button::loading`].
    Loading,
    /// A checked toggle in Fluent's accessible style:
    /// [`Button::selected_accessible`].
    ToggleAccessible {
        appearance: ButtonAppearance,
        icon: bool,
    },
    LongText {
        toggle: bool,
    },
}

/// Keep all button pages in the same order as the reference cases.
pub(super) const APPEARANCES: [ButtonAppearance; 5] = [
    ButtonAppearance::Secondary,
    ButtonAppearance::Primary,
    ButtonAppearance::Outline,
    ButtonAppearance::Subtle,
    ButtonAppearance::Transparent,
];

/// The appearances whose glyph has a case of its own beside the label.
const ICON_APPEARANCES: [ButtonAppearance; 3] = [
    ButtonAppearance::Outline,
    ButtonAppearance::Subtle,
    ButtonAppearance::Transparent,
];

/// The appearances Fluent's Disabled story shows `disabledFocusable` in.
const DISABLED_FOCUSABLE: [ButtonAppearance; 2] =
    [ButtonAppearance::Secondary, ButtonAppearance::Primary];

/// Return the stable case segment and the visible heading for a button appearance.
pub(super) fn appearance_names(appearance: ButtonAppearance) -> (&'static str, &'static str) {
    match appearance {
        ButtonAppearance::Secondary => ("secondary", "Secondary"),
        ButtonAppearance::Primary => ("primary", "Primary"),
        ButtonAppearance::Outline => ("outline", "Outline"),
        ButtonAppearance::Subtle => ("subtle", "Subtle"),
        ButtonAppearance::Transparent => ("transparent", "Transparent"),
        _ => ("unlisted", "Unlisted"),
    }
}

/// Include the size in the heading when a separate group repeats the same
/// variant at a non-default size. Section IDs depend on unique headings.
pub(super) fn group_title(title: String, sizes: &[Size]) -> String {
    match sizes {
        [size] if *size != Size::MEDIUM => format!("{title}, {}", size.label.to_lowercase()),
        _ => title,
    }
}

impl Variant {
    /// The variants the page lays out one matrix each, by size.
    const BY_SIZE: &'static [Variant] = &[
        Variant::Appearance(ButtonAppearance::Secondary),
        Variant::Appearance(ButtonAppearance::Primary),
        Variant::Appearance(ButtonAppearance::Outline),
        Variant::Appearance(ButtonAppearance::Subtle),
        Variant::Appearance(ButtonAppearance::Transparent),
        Variant::Shape(ButtonShape::Circular),
        Variant::Shape(ButtonShape::Square),
        Variant::IconOnly,
        Variant::IconLabel,
        Variant::IconLabelPrimary,
    ];

    /// Every variant, in the reference's order.
    fn all() -> impl Iterator<Item = Variant> {
        let toggles = [false, true].into_iter().flat_map(|icon| {
            APPEARANCES.into_iter().flat_map(move |appearance| {
                [false, true]
                    .into_iter()
                    .map(move |checked| Variant::Toggle {
                        appearance,
                        checked,
                        icon,
                    })
            })
        });
        let accessible = [false, true].into_iter().flat_map(|icon| {
            APPEARANCES
                .into_iter()
                .map(move |appearance| Variant::ToggleAccessible { appearance, icon })
        });
        Self::BY_SIZE
            .iter()
            .copied()
            .chain(ICON_APPEARANCES.map(Variant::IconLabelIn))
            .chain([Variant::IconAfter])
            .chain(toggles)
            .chain(DISABLED_FOCUSABLE.map(Variant::DisabledFocusable))
            .chain([Variant::Loading])
            .chain(accessible)
            .chain([
                Variant::LongText { toggle: false },
                Variant::LongText { toggle: true },
            ])
    }

    /// The states the reference publishes the variant in.
    fn states(self) -> &'static [State] {
        match self {
            // The pointer reaches a disabled-focusable button, which keeps
            // its disabled look under it; it is never disabled outright.
            Self::DisabledFocusable(_) => {
                &[State::Rest, State::Hover, State::Pressed, State::Focus]
            }
            // The Loading story's class stops the pointer.
            Self::Loading => &[State::Rest, State::Focus],
            Self::LongText { .. } => &[State::Rest],
            _ => State::CONTROL,
        }
    }

    fn segment(self) -> String {
        match self {
            Self::Appearance(appearance) => appearance_names(appearance).0,
            Self::Shape(ButtonShape::Circular) => "shape-circular",
            Self::Shape(ButtonShape::Square) => "shape-square",
            // Rounded is the default shape and lives in the core grid, under
            // the appearance's name.
            Self::Shape(ButtonShape::Rounded) => "secondary",
            Self::Shape(_) => "unlisted",
            Self::IconOnly => "icon-only",
            Self::IconLabel => "icon-label",
            Self::IconLabelPrimary => "icon-label-primary",
            Self::IconAfter => "icon-after",
            Self::IconLabelIn(appearance) => {
                return format!("icon-label-{}", appearance_names(appearance).0);
            }
            Self::Toggle {
                appearance,
                checked,
                icon,
            } => {
                return format!(
                    "toggle-{}{}{}",
                    if icon { "icon-" } else { "" },
                    appearance_names(appearance).0,
                    if checked { "-checked" } else { "" },
                );
            }
            Self::DisabledFocusable(ButtonAppearance::Secondary) => "disabled-focusable",
            Self::DisabledFocusable(appearance) => {
                return format!("disabled-focusable-{}", appearance_names(appearance).0);
            }
            Self::Loading => "loading",
            Self::LongText { toggle: false } => "long-text",
            Self::LongText { toggle: true } => "toggle-long-text",
            Self::ToggleAccessible { appearance, icon } => {
                return format!(
                    "toggle-{}accessible-{}-checked",
                    if icon { "icon-" } else { "" },
                    appearance_names(appearance).0,
                );
            }
        }
        .to_string()
    }

    fn title(self) -> &'static str {
        match self {
            Self::Appearance(appearance)
            | Self::IconLabelIn(appearance)
            | Self::Toggle { appearance, .. }
            | Self::DisabledFocusable(appearance)
            | Self::ToggleAccessible { appearance, .. } => appearance_names(appearance).1,
            Self::Loading => "Loading",
            Self::LongText { toggle: false } => "Button",
            Self::LongText { toggle: true } => "Toggle button",
            Self::Shape(ButtonShape::Circular) => "Circular",
            Self::Shape(ButtonShape::Square) => "Square",
            Self::Shape(ButtonShape::Rounded) => "Rounded",
            Self::Shape(_) => "Unlisted",
            Self::IconOnly => "Icon only",
            Self::IconLabel => "Icon and label",
            Self::IconLabelPrimary => "Icon and label, primary",
            Self::IconAfter => "Icon after the label",
        }
    }

    fn sizes(self) -> &'static [Size] {
        match self {
            Self::IconLabelPrimary
            | Self::IconLabelIn(_)
            | Self::IconAfter
            | Self::Toggle { .. }
            | Self::LongText { .. }
            | Self::DisabledFocusable(_)
            | Self::ToggleAccessible { .. } => &[Size::MEDIUM],
            _ => Size::ALL,
        }
    }
}

/// One button specimen.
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

fn specs() -> impl Iterator<Item = Spec> {
    Variant::all().flat_map(|variant| {
        variant.sizes().iter().flat_map(move |size| {
            variant.states().iter().map(move |state| Spec {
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
    cx.new(|_| ButtonPage::new(Some((spec, handle)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    // A tab stop, because that is what a button's own handle is: the specimen
    // under focus should be the control a user could have tabbed to.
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

/// Retain the isolated button’s focus handle across renders.
struct ButtonPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl ButtonPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> Button {
    let button = Button::new(spec.case().element_id())
        .with_size(spec.size.tier)
        .disabled(spec.state.is_disabled());
    let button = match spec.variant {
        Variant::Appearance(appearance) => button.with_appearance(appearance).label("Button"),
        Variant::Shape(shape) => button.with_shape(shape).label("Button"),
        Variant::IconOnly => button.icon(GLYPH).accessibility_label(GLYPH_NAME),
        Variant::IconLabel => button.icon(GLYPH).label("Button"),
        Variant::IconLabelPrimary => button.primary().icon(GLYPH).label("Button"),
        Variant::IconLabelIn(appearance) => {
            bundled(button.with_appearance(appearance)).label("Button")
        }
        Variant::IconAfter => button
            .icon(CALENDAR_ICONS.0)
            .with_icon_position(IconPosition::After)
            .label("Button"),
        Variant::Toggle {
            appearance,
            checked,
            icon,
        } => {
            let button = button
                .with_appearance(appearance)
                .selected(checked)
                .label("Button");
            if icon { bundled(button) } else { button }
        }
        Variant::DisabledFocusable(appearance) => button
            .with_appearance(appearance)
            .disabled_focusable(true)
            .label("Button"),
        Variant::Loading => button.loading(true).label("Loading"),
        Variant::LongText { toggle } => {
            let button = button.label(LONG_LABEL).wrap_label(true).w(px(280.));
            if toggle {
                button.selected(false)
            } else {
                button
            }
        }
        Variant::ToggleAccessible { appearance, icon } => {
            let button = button
                .with_appearance(appearance)
                .selected(true)
                .selected_accessible(true)
                .label("Button");
            if icon { bundled(button) } else { button }
        }
    };
    match focus {
        Some(handle) => button.track_focus(handle),
        None => button,
    }
}

impl Render for ButtonPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle)).into_any_element();
        }

        // Group loading buttons with the other variants that support multiple sizes.
        let by_size = Variant::BY_SIZE
            .iter()
            .chain(&[Variant::Loading])
            .map(|variant| {
                let columns: Vec<&'static str> =
                    variant.sizes().iter().map(|size| size.label).collect();
                let rows = specimen::state_rows(variant.states())
                    .map(|state| {
                        let cells: Vec<AnyElement> = variant
                            .sizes()
                            .iter()
                            .map(|size| {
                                let spec = Spec {
                                    variant: *variant,
                                    size: *size,
                                    state,
                                };
                                specimen(spec, None).into_any_element()
                            })
                            .collect();
                        Row::for_state(state, true, cells)
                    })
                    .collect();
                specimen::states(
                    variant.title(),
                    specimen::matrix(&columns, rows, Lane::Button),
                )
            });
        // For medium-only variants, use the columns to compare appearances.
        let by_appearance = |title: &'static str, variants: &[Variant]| {
            let columns: Vec<&'static str> =
                variants.iter().map(|variant| variant.title()).collect();
            let rows = specimen::state_rows(variants[0].states())
                .map(|state| {
                    let cells: Vec<AnyElement> = variants
                        .iter()
                        .map(|variant| {
                            let spec = Spec {
                                variant: *variant,
                                size: Size::MEDIUM,
                                state,
                            };
                            specimen(spec, None).into_any_element()
                        })
                        .collect();
                    Row::for_state(state, true, cells)
                })
                .collect();
            specimen::states(title, specimen::matrix(&columns, rows, Lane::Button))
        };
        let mut groups: Vec<_> = by_size.collect();
        groups.push(by_appearance(
            "Icon and label, other appearances",
            &ICON_APPEARANCES.map(Variant::IconLabelIn),
        ));
        groups.push(by_appearance("Icon after the label", &[Variant::IconAfter]));
        for (icon, checked, title) in [
            (false, false, "Toggle, not checked"),
            (false, true, "Toggle, checked"),
            (true, false, "Toggle with a glyph, not checked"),
            (true, true, "Toggle with a glyph, checked"),
        ] {
            groups.push(by_appearance(
                title,
                &APPEARANCES.map(|appearance| Variant::Toggle {
                    appearance,
                    checked,
                    icon,
                }),
            ));
        }
        groups.push(by_appearance(
            "Disabled, still focusable",
            &DISABLED_FOCUSABLE.map(Variant::DisabledFocusable),
        ));
        for (icon, title) in [
            (false, "Toggle, checked, accessible style"),
            (true, "Toggle with a glyph, checked, accessible style"),
        ] {
            groups.push(by_appearance(
                title,
                &APPEARANCES.map(|appearance| Variant::ToggleAccessible { appearance, icon }),
            ));
        }

        groups.push(specimen::states(
            "Long labels",
            specimen::matrix(
                &["Button", "Toggle button"],
                vec![Row::new(
                    "Rest",
                    [false, true]
                        .into_iter()
                        .map(|toggle| {
                            specimen(
                                Spec {
                                    variant: Variant::LongText { toggle },
                                    size: Size::MEDIUM,
                                    state: State::Rest,
                                },
                                None,
                            )
                            .into_any_element()
                        })
                        .collect(),
                )],
                Lane::Rems(20.),
            ),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Use a button for a single action and reserve the primary style for the most \
             important action in a group.",
        )
        .examples([
            example!(lead, button::lead(window, cx)),
            example!("Appearance", button::appearances(window, cx)),
            example!("Icon", button::icons(window, cx)),
            example!("Size", button::sizes(window, cx)),
            example!("Shape", button::shapes(window, cx)),
            example!("Toggle", button::toggles(window, cx)),
            example!("Disabled", button::disabled(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
