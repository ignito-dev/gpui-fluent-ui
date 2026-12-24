//! The size tiers controls share, and the size an application has chosen for
//! all of them.

use fluent_theme::FluentTheme;
use gpui_kit::{App, Global, Pixels};

/// A Fluent 2 control size tier.
///
/// Fluent publishes three tiers for controls that have them. The tier is
/// semantic: it selects a whole set of heights, paddings and type steps from
/// the theme, not one dimension.
///
/// Fluent has a fourth, extra-small tier on a few controls, which may be
/// added here, so a `match` on this outside the library needs a wildcard arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FluentSize {
    /// The compact tier: 24px controls with 12px labels.
    Small,
    /// The default tier: 32px controls with 14px labels.
    #[default]
    Medium,
    /// The roomy tier: 40px controls with 16px labels.
    Large,
}

/// Selects a control's size tier.
///
/// The method names match GPUI Component's `Sizable`, so anyone moving between
/// the two libraries keeps the same vocabulary. Calling any of these methods
/// sets an explicit tier. See [`control_size`] for which components use the
/// application-wide tier when their size is unset.
pub trait Sizable: Sized {
    /// Sets the size tier.
    #[must_use]
    fn with_size(self, size: FluentSize) -> Self;

    /// The small tier.
    #[must_use]
    fn small(self) -> Self {
        self.with_size(FluentSize::Small)
    }

    /// Sets the medium tier explicitly.
    #[must_use]
    fn medium(self) -> Self {
        self.with_size(FluentSize::Medium)
    }

    /// The large tier.
    #[must_use]
    fn large(self) -> Self {
        self.with_size(FluentSize::Large)
    }
}

impl FluentSize {
    /// The type step this tier labels its controls with.
    pub fn text(self, theme: &FluentTheme) -> fluent_tokens::TextStyleToken {
        match self {
            Self::Small => theme.typography.caption_1,
            Self::Medium => theme.typography.body_1,
            Self::Large => theme.typography.body_2,
        }
    }

    /// The height of a control at this tier: a button, an input, a dropdown.
    ///
    /// 24, 32 and 40px. Fluent expresses the height as padding plus a line
    /// height and has no token for it; something laid out beside a control,
    /// or a row sized to hold one, takes the number from here.
    pub fn control_height(self) -> Pixels {
        match self {
            Self::Small => gpui_kit::px(24.),
            Self::Medium => gpui_kit::px(32.),
            Self::Large => gpui_kit::px(40.),
        }
    }

    /// The icon edge length this tier draws glyphs at.
    ///
    /// Fluent draws 20px glyphs in small and medium controls and 24px in large
    /// ones, so a glyph stays legible as the control grows without the icon
    /// becoming the tallest thing in the row.
    ///
    /// This is the tier's own number. In a compact application a small
    /// control's icons are 16px: see [`Icon`](crate::Icon#in-a-compact-application).
    pub fn icon_size(self) -> Pixels {
        match self {
            Self::Small | Self::Medium => gpui_kit::px(20.),
            Self::Large => gpui_kit::px(24.),
        }
    }
}

/// The size tier the application has chosen for its controls.
struct ControlSize(FluentSize);

impl Global for ControlSize {}

/// The size tier the application draws its controls at: its density.
/// [`FluentSize::Medium`] until [`change_control_size`] says otherwise.
///
/// Set the application density once with [`change_control_size`]. An explicit
/// `.small()`, `.medium()`, `.large()`, `.with_size(...)` or control-specific
/// size setter takes precedence. Until the first change, each control keeps
/// its own default.
///
/// These controls map the application density through [`Sizable`] when enabled:
///
/// - Buttons and commands: `Button`, `CompoundButton`, `SplitButton`, `Toolbar`,
///   `ToolbarButton`, `Menu`, `MenuList`, `ContextMenu`, `MenuBar`, `CommandPalette`.
/// - Inputs: `Input`, `Textarea`, `SearchBox`, `SpinButton`, `Dropdown`, `Select`,
///   `Combobox`, `AutoSuggestBox`, `TimePicker`, `DatePicker`, `FontPicker`,
///   `TagPicker`, `Checkbox`, `Radio`, `RadioGroup`, `Switch`, `Slider`,
///   `ColorPicker`, `ColorArea`, `ColorSlider`, `AlphaSlider`.
/// - Navigation and collections: `TabList`, `Tree`, `List`, `Table`, `DataGrid`, `Nav`,
///   `Hamburger`, `NavigationToggle`, `Breadcrumb`, `Accordion`.
/// - Labels and tags: `Field`, `Label`, `InfoLabel`, `Tag`, `InteractionTag`, `TagGroup`.
/// - Desktop controls: `DocumentTabs`, the dock (through `DockSkin`), `FindBar`,
///   `StatusBar`, `SettingsCard`, `SettingsExpander`.
///
/// `Dialog` and `Drawer` follow the density for their spacing, their title and
/// their close button: see `Dialog::with_density` and `Drawer::with_density`.
/// Each keeps its own extent, and what is in them its own size.
///
/// At [`FluentSize::Small`] the application is compact: the icons of its small
/// controls are 16px in place of 20px, and the crosses that close or clear
/// something 12px. See [`Icon`](crate::Icon#in-a-compact-application) for the
/// rule and for how an icon of your own follows it. The rows of its small menus
/// touch, where Fluent leaves 2px between them; `MenuList::with_row_gap` sets
/// another gap. So do the rows in the small lists of `Dropdown`, `Combobox`,
/// `Select`, `AutoSuggestBox`, `TagPicker` and `FontPicker`.
/// The header of an extra-small `DataGrid` or `Table` is 24px in place of 32px; a
/// grid's selection column, or a checkbox in a table's header, keeps it 32px.
///
/// `Avatar`, `AvatarGroup`, `Persona`, `Badge`, `CounterBadge`, `PresenceBadge`,
/// `Spinner`, `ProgressBar`, `Rating`, `RatingDisplay`, `SwatchPicker`, [`Icon`](crate::Icon),
/// `Card`, `Popover` and `TeachingPopover` keep their own sizes.
pub fn control_size(cx: &App) -> FluentSize {
    cx.try_global::<ControlSize>()
        .map(|size| size.0)
        .unwrap_or_default()
}

/// Sets the application-wide control size tier returned by [`control_size`]
/// and redraws every window, so unsized controls switch density without a
/// restart.
pub fn change_control_size(size: FluentSize, cx: &mut App) {
    cx.set_global(ControlSize(size));
    cx.refresh_windows();
}

/// Whether a control of `size` is a small control of a compact application,
/// one whose [`control_size`] is [`FluentSize::Small`].
///
/// A small control of any other application, and a control of another size in
/// a compact one, look as Fluent draws them.
pub(crate) fn is_compact(size: FluentSize, cx: &App) -> bool {
    size == FluentSize::Small && control_size(cx) == FluentSize::Small
}

/// Resolves a control's size on its own scale `T`:
/// 1. an explicit size always wins;
/// 2. otherwise, if [`change_control_size`] has been called, that tier mapped
///    through `map`;
/// 3. otherwise `default`, the control's own default when no global size has
///    been set.
pub(crate) fn resolve_size<T>(
    explicit: Option<T>,
    default: T,
    map: impl FnOnce(FluentSize) -> T,
    cx: &App,
) -> T {
    explicit.unwrap_or_else(|| {
        cx.try_global::<ControlSize>()
            .map(|size| map(size.0))
            .unwrap_or(default)
    })
}

/// Resolves a [`FluentSize`] control's size: explicit wins, then the global
/// set by [`change_control_size`], then [`FluentSize::Medium`].
pub(crate) fn resolve_control_size(explicit: Option<FluentSize>, cx: &App) -> FluentSize {
    resolve_size(explicit, FluentSize::Medium, |size| size, cx)
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;

    #[gpui_kit::test]
    fn resolve_size_distinguishes_unset_global_from_explicit_medium(cx: &mut TestAppContext) {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum CustomScale {
            DefaultUnset,
            Small,
            Medium,
            Large,
        }

        let map = |tier| match tier {
            FluentSize::Small => CustomScale::Small,
            FluentSize::Medium => CustomScale::Medium,
            FluentSize::Large => CustomScale::Large,
        };

        cx.update(|cx| {
            // Global never set: control_size reports Medium, but resolve_size
            // preserves the control's own default.
            assert_eq!(control_size(cx), FluentSize::Medium);
            assert_eq!(
                resolve_size(None, CustomScale::DefaultUnset, map, cx),
                CustomScale::DefaultUnset
            );
            assert_eq!(resolve_control_size(None, cx), FluentSize::Medium);
            assert_eq!(
                resolve_size(Some(CustomScale::Large), CustomScale::DefaultUnset, map, cx),
                CustomScale::Large
            );

            // Global explicitly set to Medium: now map(Medium) is used.
            change_control_size(FluentSize::Medium, cx);
            assert_eq!(control_size(cx), FluentSize::Medium);
            assert_eq!(
                resolve_size(None, CustomScale::DefaultUnset, map, cx),
                CustomScale::Medium
            );

            // Global set to Small: unset follows Small; explicit still wins.
            change_control_size(FluentSize::Small, cx);
            assert_eq!(control_size(cx), FluentSize::Small);
            assert_eq!(
                resolve_size(None, CustomScale::DefaultUnset, map, cx),
                CustomScale::Small
            );
            assert_eq!(resolve_control_size(None, cx), FluentSize::Small);
            assert_eq!(
                resolve_control_size(Some(FluentSize::Large), cx),
                FluentSize::Large
            );

            // Global set to Large: unset follows Large; explicit still wins.
            change_control_size(FluentSize::Large, cx);
            assert_eq!(control_size(cx), FluentSize::Large);
            assert_eq!(
                resolve_size(None, CustomScale::DefaultUnset, map, cx),
                CustomScale::Large
            );
            assert_eq!(resolve_control_size(None, cx), FluentSize::Large);
            assert_eq!(
                resolve_control_size(Some(FluentSize::Small), cx),
                FluentSize::Small
            );
        });
    }
}
