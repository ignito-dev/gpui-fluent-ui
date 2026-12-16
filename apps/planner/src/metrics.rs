//! Planner's spacing at the chosen density.
//!
//! Control sizing is the library's (`change_control_size` / `control_size`),
//! while the layout module has one spacing ramp and no spacing switch.
//! Planner's `Compact` setting therefore does two things: [`ActiveDensity::set`]
//! switches the library's application-wide control size to
//! [`FluentSize::Small`] (and back to [`FluentSize::Medium`] for
//! `Comfortable`), and [`Space::of`] moves every gap inside a region one step
//! down the library's spacing ramp (`Space::tighter`). Planner has no length
//! of its own for either: a gap is a step of the library's ramp.

use gpui_fluent_ui::component::layout::Space as Step;
use gpui_fluent_ui::component::{FluentSize, change_control_size, control_size};
use gpui_fluent_ui::{App, Global};
use planner_core::Density;

/// The density tier mapped onto Fluent's control size scale.
fn control_size_for(density: Density) -> FluentSize {
    match density {
        Density::Comfortable => FluentSize::Medium,
        Density::Compact => FluentSize::Small,
    }
}

/// The density the window is drawn at: a copy of the setting for Planner's
/// spacing ramp, where a `RenderOnce` element can read it without the store.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActiveDensity(pub Density);

impl Global for ActiveDensity {}

impl ActiveDensity {
    pub fn get(cx: &App) -> Density {
        cx.try_global::<Self>()
            .map(|active| active.0)
            .unwrap_or_default()
    }

    /// Sets the density for Planner's spacing and updates the library's
    /// application-wide control size, redrawing every window when either
    /// changed.
    pub fn set(density: Density, cx: &mut App) {
        let tier = control_size_for(density);
        let density_changed = Self::get(cx) != density || !cx.has_global::<Self>();
        let size_changed = control_size(cx) != tier;
        if density_changed {
            cx.set_global(Self(density));
        }
        if density_changed || size_changed {
            change_control_size(tier, cx);
        }
    }
}

/// The steps of the library's spacing ramp as Planner uses them inside a
/// region: each named for the relationship it expresses, at the active
/// density.
///
/// What is between regions (a page's margins, the gutters of its grid, the
/// gaps between its sections) is the library's layout rule, and the same at
/// either density: the page does not move when the density changes, only
/// what is in it draws closer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// An optical correction: an icon against its label's line.
    pub hairline: Step,
    /// Parts of one control or one row: a title and its description.
    pub tight: Step,
    /// Closely related controls: a button beside a button.
    pub close: Step,
    /// One content group: a label and the control it names, a row's cells.
    pub group: Step,
    /// Separate groups in one region.
    pub region: Step,
    /// Separate sections of one region: the end of an accordion's panel.
    pub section: Step,
    /// A major boundary: the breathing room of an empty state.
    pub page: Step,
}

impl Space {
    pub fn of(cx: &App) -> Self {
        let comfortable = Self {
            hairline: Step::Xxs,
            tight: Step::Xs,
            close: Step::S,
            group: Step::M,
            region: Step::L,
            section: Step::Xxl,
            page: Step::Xxxl,
        };
        match ActiveDensity::get(cx) {
            Density::Comfortable => comfortable,
            // One step down the ramp, and never off the four-pixel grid.
            Density::Compact => Self {
                hairline: comfortable.hairline,
                tight: comfortable.tight.tighter(),
                close: comfortable.close.tighter(),
                group: comfortable.group.tighter(),
                region: comfortable.region.tighter(),
                section: comfortable.section.tighter(),
                page: comfortable.page.tighter(),
            },
        }
    }
}
