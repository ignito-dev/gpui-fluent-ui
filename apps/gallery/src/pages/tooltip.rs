//! The Tooltip page.

use gpui_fluent_ui::base::{h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, SurfacePlacement, Text, TextRole, Tooltip, TooltipAppearance,
};
use gpui_fluent_ui::{
    AppContext as _, Context, IntoElement, ParentElement, Pixels, Render, ScrollHandle,
    SharedString, Styled, Window, div, px,
};

use super::popover::{POSITIONS, stage};
use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::layout;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "tooltip",
    label: "Tooltip",
    group: Group::Overlays,
    cases,
    open: |_, cx| {
        cx.new(|_| TooltipPage {
            scroll: ScrollHandle::new(),
        })
        .into()
    },
    specimen: |case, _, cx| {
        Variant::of(case).map(|variant| cx.new(|_| VisibleTooltip(variant)).into())
    },
    isolate: |case, _, cx| {
        Variant::of(case).map(|variant| Isolation {
            view: cx.new(|_| VisibleTooltip(variant)).into(),
            frame: Frame::Fit,
            keyboard_focus: false,
        })
    },
};

/// The element id of the trigger of a visible specimen.
pub const TRIGGER: &str = "tooltip/trigger";

/// The size of the box a visible specimen is laid out in, which is the
/// reference page's: room for the tooltip beside its trigger, on any side.
pub const STAGE: (Pixels, Pixels) = (px(260.), px(96.));

const APPEARANCES: [(&str, TooltipAppearance); 2] = [
    ("normal", TooltipAppearance::Normal),
    ("inverted", TooltipAppearance::Inverted),
];

const ARROWS: [(&str, bool); 2] = [("plain", false), ("arrow", true)];

/// What one case names: its segments and the values they stand for.
#[derive(Clone, Copy)]
struct Variant {
    appearance: (&'static str, TooltipAppearance),
    arrow: (&'static str, bool),
    position: (&'static str, SurfacePlacement),
}

impl Variant {
    fn all() -> impl Iterator<Item = Variant> {
        APPEARANCES.into_iter().flat_map(|appearance| {
            ARROWS.into_iter().flat_map(move |arrow| {
                POSITIONS.into_iter().map(move |position| Variant {
                    appearance,
                    arrow,
                    position,
                })
            })
        })
    }

    fn of(case: &Case) -> Option<Variant> {
        Self::all().find(|variant| variant.case() == *case)
    }

    fn case(&self) -> Case {
        Case::new(
            &[PAGE.slug, self.appearance.0, self.arrow.0, self.position.0],
            State::Rest,
            Support::Supported,
        )
    }

    /// The tooltip the case names, with the reference page's text.
    fn tooltip(&self, id: SharedString, trigger: Button) -> Tooltip {
        Tooltip::new(id, "Tooltip text")
            .trigger(trigger)
            .with_appearance(self.appearance.1)
            .with_arrow(self.arrow.1)
            .with_placement(self.position.1)
    }
}

fn cases() -> Vec<Case> {
    Variant::all().map(|variant| variant.case()).collect()
}

/// One case: the tooltip held visible beside its trigger, as the reference
/// page's `visible` prop holds it.
struct VisibleTooltip(Variant);

impl Render for VisibleTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let variant = self.0;
        stage(variant.position.1).w(STAGE.0).h(STAGE.1).child(
            variant
                .tooltip(
                    variant.case().name().clone(),
                    Button::new(TRIGGER).label("Trigger"),
                )
                .visible(true),
        )
    }
}

struct TooltipPage {
    scroll: ScrollHandle,
}

impl Render for TooltipPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = specimen::page_header(
            PAGE.label,
            "Show a short, optional hint when people hover over a control or focus it with the \
             keyboard.",
        )
        .examples([
            example!(lead, tooltip::lead(window, cx)),
            example!("Describing a button", tooltip::description(window, cx)),
        ]);
        let groups: Vec<specimen::StateGroup> = APPEARANCES
            .into_iter()
            .map(|appearance| {
                let rows =
                    ARROWS.into_iter().map(|arrow| {
                        let triggers = POSITIONS.into_iter().map(|position| {
                            let variant = Variant {
                                appearance,
                                arrow,
                                position,
                            };
                            let name = variant.case().name().clone();
                            let trigger: SharedString = format!("{name}/trigger").into();
                            variant.tooltip(name, Button::new(trigger).label(position.0))
                        });
                        h_flex()
                            .gap(Space::L)
                            .child(div().w(layout::LABEL_LANE_WIDTH).flex_none().child(
                                Text::new(arrow.0).with_role(TextRole::Caption1).secondary(),
                            ))
                            .children(triggers)
                    });
                specimen::figure(appearance.0, v_flex().gap(Space::M).children(rows))
                    // A row is its label's lane and four triggers.
                    .fits(layout::TRIGGER_ROW_FIT_WIDTH)
            })
            .collect();
        specimen::component_page(&self.scroll, header, groups)
    }
}
