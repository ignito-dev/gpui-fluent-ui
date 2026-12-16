//! The Popover page.

use gpui_fluent_ui::base::{Selectable, TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, FluentSize, Popover, PopoverAppearance, Sizable as _, SurfacePlacement, Text, TextRole,
};
use gpui_fluent_ui::{
    AppContext as _, Context, Div, InteractiveElement as _, IntoElement, ParentElement, Pixels,
    Render, ScrollHandle, SharedString, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::layout;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "popover",
    label: "Popover",
    group: Group::Overlays,
    cases,
    open: |_, cx| {
        cx.new(|_| PopoverPage {
            scroll: ScrollHandle::new(),
        })
        .into()
    },
    specimen: |case, _, cx| {
        Variant::of(case).map(|variant| cx.new(|_| OpenPopover(variant)).into())
    },
    isolate: |case, _, cx| {
        Variant::of(case).map(|variant| Isolation {
            view: cx.new(|_| OpenPopover(variant)).into(),
            frame: Frame::Fit,
            keyboard_focus: false,
        })
    },
};

/// The element id of the trigger of an open specimen.
pub const TRIGGER: &str = "popover/trigger";

/// The element id of the fixed content box of an open specimen.
pub const CONTENT: &str = "popover/content";

/// The size of the box an open specimen is laid out in: room for the largest
/// surface beside its trigger, on any side.
pub const STAGE: (Pixels, Pixels) = (px(300.), px(160.));

const APPEARANCES: [(&str, PopoverAppearance); 3] = [
    ("default", PopoverAppearance::Default),
    ("brand", PopoverAppearance::Brand),
    ("inverted", PopoverAppearance::Inverted),
];

const SIZES: [(&str, FluentSize); 3] = [
    ("small", FluentSize::Small),
    ("medium", FluentSize::Medium),
    ("large", FluentSize::Large),
];

const ARROWS: [(&str, bool); 2] = [("plain", false), ("arrow", true)];

pub(crate) const POSITIONS: [(&str, SurfacePlacement); 4] = [
    ("above", SurfacePlacement::Above),
    ("below", SurfacePlacement::Below),
    ("before", SurfacePlacement::Before),
    ("after", SurfacePlacement::After),
];

/// What one case names: its segments and the values they stand for.
#[derive(Clone, Copy)]
struct Variant {
    appearance: (&'static str, PopoverAppearance),
    size: (&'static str, FluentSize),
    arrow: (&'static str, bool),
    position: (&'static str, SurfacePlacement),
}

impl Variant {
    fn all() -> impl Iterator<Item = Variant> {
        APPEARANCES.into_iter().flat_map(|appearance| {
            SIZES.into_iter().flat_map(move |size| {
                ARROWS.into_iter().flat_map(move |arrow| {
                    POSITIONS.into_iter().map(move |position| Variant {
                        appearance,
                        size,
                        arrow,
                        position,
                    })
                })
            })
        })
    }

    fn of(case: &Case) -> Option<Variant> {
        Self::all().find(|variant| variant.case() == *case)
    }

    fn case(&self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.appearance.0,
                self.size.0,
                self.arrow.0,
                self.position.0,
            ],
            State::Rest,
            Support::Supported,
        )
    }

    /// The popover the case names, with the reference page's content: a
    /// fixed 120x40 box, so the surface's own padding is what is measured.
    fn popover(
        &self,
        id: SharedString,
        trigger: impl Selectable + IntoElement + 'static,
    ) -> Popover {
        Popover::new(id)
            .trigger(trigger)
            .with_appearance(self.appearance.1)
            .with_size(self.size.1)
            .with_arrow(self.arrow.1)
            .with_placement(self.position.1)
            .accessibility_label("Popover")
            .child(
                div()
                    .id(CONTENT)
                    .test_support()
                    .w(px(120.))
                    .h(px(40.))
                    .child("Popover content"),
            )
    }
}

fn cases() -> Vec<Case> {
    Variant::all().map(|variant| variant.case()).collect()
}

/// A box with a trigger at the edge that leaves the surface room inside it:
/// at the bottom for a surface that opens above, and so on round.
pub(crate) fn stage(position: SurfacePlacement) -> Div {
    let stage = div().flex().flex_none().w(STAGE.0).h(STAGE.1);
    match position {
        SurfacePlacement::Above => stage.items_end().justify_center(),
        SurfacePlacement::Below => stage.items_start().justify_center(),
        SurfacePlacement::Before => stage.items_center().justify_end(),
        SurfacePlacement::After => stage.items_center().justify_start(),
    }
}

/// One case: the popover held open beside its trigger, as the reference
/// page's `open` prop holds it.
struct OpenPopover(Variant);

impl Render for OpenPopover {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let variant = self.0;
        stage(variant.position.1).child(
            variant
                .popover(
                    variant.case().name().clone(),
                    Button::new(TRIGGER).label("Trigger"),
                )
                .open(true),
        )
    }
}

struct PopoverPage {
    scroll: ScrollHandle,
}

impl Render for PopoverPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = specimen::page_header(
            PAGE.label,
            "Show related information or actions next to the control that opens them.",
        )
        .examples([
            example!(lead, popover::lead(window, cx)),
            example!("Brand and inverted", popover::appearances()),
            example!("Opened by the view", popover::controlled(window, cx)),
        ]);
        let groups = APPEARANCES
            .into_iter()
            .flat_map(|appearance| SIZES.into_iter().map(move |size| (appearance, size)));
        let groups: Vec<specimen::StateGroup> = groups
            .map(|(appearance, size)| {
                let rows =
                    ARROWS.into_iter().map(|arrow| {
                        let triggers = POSITIONS.into_iter().map(|position| {
                            let variant = Variant {
                                appearance,
                                size,
                                arrow,
                                position,
                            };
                            let name = variant.case().name().clone();
                            let trigger: SharedString = format!("{name}/trigger").into();
                            variant.popover(name, Button::new(trigger).label(position.0))
                        });
                        h_flex()
                            .gap(Space::L)
                            .child(div().w(layout::LABEL_LANE_WIDTH).flex_none().child(
                                Text::new(arrow.0).with_role(TextRole::Caption1).secondary(),
                            ))
                            .children(triggers)
                    });
                specimen::figure(
                    format!("{} · {}", appearance.0, size.0),
                    v_flex().gap(Space::M).children(rows),
                )
                // A row is its label's lane and four triggers.
                .fits(layout::TRIGGER_ROW_FIT_WIDTH)
            })
            .collect();
        specimen::component_page(&self.scroll, header, groups)
    }
}
