//! Following the system's light or dark setting.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use gpui_kit::{App, Subscription, Window, WindowAppearance, base::Root};

use crate::{FluentAppearance, FluentTheme};

/// The subscriptions on the windows a follower watches.
type Watched = Rc<RefCell<Vec<Subscription>>>;

impl FluentTheme {
    /// Shows the system's light or dark appearance, now and each time it
    /// changes while the application runs. Keep the subscription to go on
    /// following. Dropping it leaves the theme as it is.
    ///
    /// One call covers every window opened under [`Root`], those already open
    /// and those opened later, and the browser's `prefers-color-scheme`.
    ///
    /// Following changes the appearance, the colours and the default shadows.
    /// It keeps the brand, the fonts, the text scale, the contrast palette and
    /// any other change to the theme, custom shadows among them. A colour role
    /// written by hand belongs to one appearance and is replaced.
    ///
    /// Choosing a theme ends it: [`change`](Self::change),
    /// [`install`](Self::install), another call to this function, or writing
    /// a whole new theme in [`update`](Self::update). A high-contrast theme is
    /// never replaced. To leave one for the system's setting, call
    /// `change(FluentAppearance::Light, cx)` first.
    ///
    /// A "Light / Dark / System" setting holds the subscription:
    ///
    /// ```
    /// use fluent_theme::{FluentAppearance, FluentTheme};
    /// use gpui_kit::{App, Subscription};
    ///
    /// enum Choice { Light, Dark, System }
    ///
    /// fn apply(choice: Choice, cx: &mut App) -> Option<Subscription> {
    ///     match choice {
    ///         Choice::Light => FluentTheme::change(FluentAppearance::Light, cx),
    ///         Choice::Dark => FluentTheme::change(FluentAppearance::Dark, cx),
    ///         Choice::System => return Some(FluentTheme::follow_system_appearance(cx)),
    ///     }
    ///     None
    /// }
    /// ```
    #[must_use = "dropping the subscription stops following the system"]
    pub fn follow_system_appearance(cx: &mut App) -> Subscription {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let follower = NEXT.fetch_add(1, Ordering::Relaxed);
        Self::update(|theme| theme.follower = Some(follower), cx);
        show(follower, cx.window_appearance(), cx);

        // The closure for new windows owns the subscriptions, so dropping
        // what is returned drops them all.
        let watched = Watched::default();
        let open = Rc::downgrade(&watched);
        let new_windows = cx.observe_new::<Root>(move |_, window, cx| {
            if let Some(window) = window {
                watch(follower, &watched, window, cx);
            }
        });
        // A window being updated, such as the one whose button asked for
        // this, cannot be reached until the update has ended.
        cx.defer(move |cx| {
            let Some(watched) = open.upgrade() else {
                return;
            };
            for handle in cx.windows() {
                // A window that has closed meanwhile has nothing to report.
                handle
                    .update(cx, |_, window, cx| watch(follower, &watched, window, cx))
                    .ok();
            }
        });
        new_windows
    }
}

fn watch(follower: u64, watched: &Watched, window: &mut Window, cx: &mut App) {
    show(follower, window.appearance(), cx);
    watched
        .borrow_mut()
        .push(window.observe_window_appearance(move |window, cx| {
            show(follower, window.appearance(), cx);
        }));
}

/// Shows what the system reports, if `follower` is still the one the theme
/// follows.
fn show(follower: u64, system: WindowAppearance, cx: &mut App) {
    let appearance = match system {
        WindowAppearance::Light | WindowAppearance::VibrantLight => FluentAppearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => FluentAppearance::Dark,
    };
    let theme = FluentTheme::global(cx);
    if theme.follower != Some(follower)
        || theme.appearance.is_high_contrast()
        || theme.appearance == appearance
    {
        return;
    }
    FluentTheme::update(
        |theme| {
            let next = FluentTheme::new(appearance).with_brand(theme.brand);
            if theme.shadows == FluentTheme::new(theme.appearance).shadows {
                theme.shadows = next.shadows;
            }
            theme.appearance = appearance;
            theme.colors = next.colors;
        },
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_tokens::ShadowTokens;
    use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, div};

    struct Empty;

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    fn init(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::init(cx);
        });
    }

    fn open(cx: &mut TestAppContext) -> gpui_kit::AnyWindowHandle {
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|_| Empty);
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        window.into()
    }

    fn follower(cx: &App) -> u64 {
        cx.global::<FluentTheme>().follower.expect("following")
    }

    fn appearance(cx: &mut TestAppContext) -> FluentAppearance {
        cx.update(|cx| FluentTheme::global(cx).appearance)
    }

    /// The system turning dark. GPUI's test windows cannot be told to from
    /// outside GPUI, so this is what their observer calls.
    fn system(appearance: WindowAppearance, cx: &mut TestAppContext) {
        cx.update(|cx| show(follower(cx), appearance, cx));
    }

    #[gpui_kit::test]
    fn follows_and_keeps_the_applications_changes(cx: &mut TestAppContext) {
        init(cx);
        let ramp =
            fluent_tokens::BrandRamp::from_slots([gpui_kit::red(); fluent_tokens::BrandRamp::LEN]);
        let subscription = cx.update(|cx| {
            FluentTheme::update(
                |theme| {
                    *theme = FluentTheme::dark()
                        .with_brand(ramp)
                        .with_mono_family("Mono")
                        .with_text_scale(1.5);
                    theme.radius.medium = gpui_kit::px(9.);
                },
                cx,
            );
            FluentTheme::follow_system_appearance(cx)
        });
        // The test platform reports light, and following shows it at once.
        assert_eq!(appearance(cx), FluentAppearance::Light);

        for (reported, shown) in [
            (WindowAppearance::Dark, FluentAppearance::Dark),
            (WindowAppearance::VibrantLight, FluentAppearance::Light),
            (WindowAppearance::VibrantDark, FluentAppearance::Dark),
        ] {
            system(reported, cx);
            assert_eq!(appearance(cx), shown);
            cx.update(|cx| {
                let theme = FluentTheme::global(cx);
                let fresh = FluentTheme::new(shown).with_brand(ramp);
                assert_eq!(theme.colors, fresh.colors);
                assert_eq!(theme.shadows, fresh.shadows);
                assert_eq!(theme.brand, ramp);
                assert_eq!(theme.mono_family.as_ref(), "Mono");
                assert_eq!(theme.text_scale(), 1.5);
                assert_eq!(theme.radius.medium, gpui_kit::px(9.));
                assert_eq!(gpui_kit::base::Theme::global(cx).appearance, shown.base());
            });
        }
        drop(subscription);
    }

    #[gpui_kit::test]
    fn custom_shadows_stay(cx: &mut TestAppContext) {
        init(cx);
        let _subscription = cx.update(|cx| {
            FluentTheme::update(|theme| theme.shadows = ShadowTokens::none(), cx);
            FluentTheme::follow_system_appearance(cx)
        });
        system(WindowAppearance::Dark, cx);
        cx.update(|cx| assert_eq!(FluentTheme::global(cx).shadows, ShadowTokens::none()));
    }

    #[gpui_kit::test]
    fn a_choice_ends_it(cx: &mut TestAppContext) {
        init(cx);
        let choices: [fn(&mut App); 3] = [
            // The appearance already shown is a choice too.
            |cx| FluentTheme::change(FluentAppearance::Light, cx),
            |cx| FluentTheme::light().install(cx),
            |cx| FluentTheme::update(|theme| *theme = FluentTheme::light(), cx),
        ];
        for choose in choices {
            let _subscription = cx.update(FluentTheme::follow_system_appearance);
            let followed = cx.update(|cx| follower(cx));
            cx.update(|cx| {
                choose(cx);
                show(followed, WindowAppearance::Dark, cx);
            });
            assert_eq!(appearance(cx), FluentAppearance::Light);
        }
    }

    #[gpui_kit::test]
    fn the_latest_call_is_the_one_that_follows(cx: &mut TestAppContext) {
        init(cx);
        let _first = cx.update(FluentTheme::follow_system_appearance);
        let first = cx.update(|cx| follower(cx));
        let _second = cx.update(FluentTheme::follow_system_appearance);
        cx.update(|cx| show(first, WindowAppearance::Dark, cx));
        assert_eq!(appearance(cx), FluentAppearance::Light);
        system(WindowAppearance::Dark, cx);
        assert_eq!(appearance(cx), FluentAppearance::Dark);
    }

    #[gpui_kit::test]
    fn high_contrast_is_never_replaced(cx: &mut TestAppContext) {
        init(cx);
        cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
        let _subscription = cx.update(FluentTheme::follow_system_appearance);
        open(cx);
        for reported in [WindowAppearance::Light, WindowAppearance::Dark] {
            system(reported, cx);
            assert_eq!(appearance(cx), FluentAppearance::HighContrast);
        }
    }

    // A test window reports light, so a window being watched shows as the
    // theme going back to light.
    #[gpui_kit::test]
    fn windows_open_before_and_after_are_watched(cx: &mut TestAppContext) {
        init(cx);
        let window = open(cx);
        // Asked from inside the window, as a settings button would.
        let mut subscription = None;
        cx.update(|cx| {
            window
                .update(cx, |_, _, cx| {
                    subscription = Some(FluentTheme::follow_system_appearance(cx));
                    show(follower(cx), WindowAppearance::Dark, cx);
                })
                .unwrap();
        });
        cx.run_until_parked();
        assert_eq!(appearance(cx), FluentAppearance::Light, "the open window");

        system(WindowAppearance::Dark, cx);
        open(cx);
        assert_eq!(appearance(cx), FluentAppearance::Light, "a new window");

        drop(subscription);
        system(WindowAppearance::Dark, cx);
        open(cx);
        assert_eq!(appearance(cx), FluentAppearance::Dark, "after the drop");
    }
}
