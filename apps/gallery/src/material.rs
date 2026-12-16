//! Optional system backdrop for the title bar.
//!
//! Keep navigation and content opaque. Tint the title bar so it stays
//! readable when the gallery and system themes differ. High contrast
//! temporarily disables the backdrop without clearing the user's choice.
//!
//! Linux uses a solid background because GPUI cannot confirm whether the
//! compositor applied blur behind a transparent window.

use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{App, Global, Styled as _, Window, WindowBackgroundAppearance};

/// A material the system can put behind this window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    /// What the platform calls it.
    pub name: &'static str,
    appearance: WindowBackgroundAppearance,
}

/// System material available on this platform.
pub fn offered() -> Option<Backdrop> {
    if cfg!(target_os = "windows") {
        Some(Backdrop {
            name: "Mica",
            appearance: WindowBackgroundAppearance::MicaBackdrop,
        })
    } else if cfg!(target_os = "macos") {
        Some(Backdrop {
            name: "the system\u{2019}s blur",
            appearance: WindowBackgroundAppearance::Blurred,
        })
    } else {
        None
    }
}

/// Whether the backdrop was asked for.
#[derive(Clone, Copy)]
struct BackdropAsked(bool);

impl Global for BackdropAsked {}

/// Whether the window currently has the system's backdrop applied.
#[derive(Clone, Copy)]
struct BackdropApplied(bool);

impl Global for BackdropApplied {}

/// Return the stored preference even when high contrast suppresses it.
pub fn backdrop_asked(cx: &App) -> bool {
    cx.try_global::<BackdropAsked>()
        .is_some_and(|asked| asked.0)
}

/// Whether to draw the title bar over the system backdrop this frame.
pub fn backdrop_shown(cx: &App) -> bool {
    backdrop_asked(cx) && offered().is_some() && !cx.fluent().appearance.is_high_contrast()
}

/// Synchronizes `window`'s background appearance and `Root` surface with
/// [`backdrop_shown`]. Switching to high contrast clears any active backdrop
/// so high-contrast surfaces stay solid.
pub fn sync_backdrop(window: &mut Window, cx: &mut App) {
    let Some(backdrop) = offered() else {
        return;
    };
    let should_show = backdrop_shown(cx);
    let was_applied = cx
        .try_global::<BackdropApplied>()
        .is_some_and(|applied| applied.0);
    if should_show == was_applied {
        return;
    }
    cx.set_global(BackdropApplied(should_show));
    window.set_background_appearance(if should_show {
        backdrop.appearance
    } else {
        WindowBackgroundAppearance::Opaque
    });
    // Let the material show through the root behind the tinted title bar.
    Root::update(window, cx, |root, _, cx| {
        root.style().background = should_show.then(|| gpui_fluent_ui::transparent_black().into());
        cx.notify();
    });
    cx.refresh_windows();
}

/// Asks the system for its backdrop behind `window`, or goes back to solid.
/// Nothing happens on a platform that offers none.
pub fn show_backdrop(shown: bool, window: &mut Window, cx: &mut App) {
    if offered().is_none() {
        return;
    }
    cx.set_global(BackdropAsked(shown));
    sync_backdrop(window, cx);
}

#[cfg(test)]
mod tests {
    use super::offered;

    #[test]
    fn only_windows_and_macos_have_a_backdrop() {
        assert_eq!(
            offered().is_some(),
            cfg!(any(target_os = "windows", target_os = "macos"))
        );
    }
}
