//! Following the system's light or dark setting.

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use gpui_kit::{App, Subscription, Window, WindowAppearance, WindowId, base::Root};

use crate::theme::Follower;
use crate::{FluentAppearance, FluentTheme};

/// The subscription on each window a follower watches.
type Watched = Rc<RefCell<HashMap<WindowId, Subscription>>>;

impl FluentTheme {
    /// Shows the system's light or dark appearance, now and each time it
    /// changes while the application runs. Keep the subscription to go on
    /// following. Dropping it leaves the theme as it is.
    ///
    /// One call covers every window open at the time, every window opened
    /// later under [`Root`], and in a browser its `prefers-color-scheme`. With
    /// no window open nothing reports a change. An appearance the application
    /// forces on macOS hides the system's.
    ///
    /// Following changes the appearance, the colours and the default shadows.
    /// It keeps the brand, the fonts, the text scale, the contrast palette and
    /// any other change to the theme, custom shadows among them. A colour role
    /// written by hand belongs to one appearance and is replaced. Shadows
    /// equal to the current appearance's defaults count as defaults, also
    /// where the application set them.
    ///
    /// Choosing a theme ends it for good: [`change`](Self::change),
    /// [`install`](Self::install), another call to this function, or writing a
    /// whole new theme or another appearance in [`update`](Self::update). A
    /// copy of a theme does not follow. A high-contrast theme is never
    /// replaced. To leave one for the system's setting, call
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
        follow(cx).0
    }
}

fn follow(
    cx: &mut App,
) -> (
    Subscription,
    std::rc::Weak<RefCell<HashMap<WindowId, Subscription>>>,
) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let follower = NEXT.fetch_add(1, Ordering::Relaxed);
    if !cx.has_global::<FluentTheme>() {
        cx.set_global(FluentTheme::default());
    }
    cx.global_mut::<FluentTheme>().follower = Follower(Some(follower));
    show(follower, cx.window_appearance(), cx);

    // The closure for new windows owns the subscriptions, so dropping what is
    // returned drops them all.
    let watched = Watched::default();
    let weak = Rc::downgrade(&watched);
    let closed = cx.on_window_closed({
        let watched = weak.clone();
        move |_, id| {
            if let Some(watched) = watched.upgrade() {
                watched.borrow_mut().remove(&id);
            }
        }
    });
    let ended = cx.observe_global::<FluentTheme>({
        let watched = weak.clone();
        move |cx| {
            if !follows(follower, cx)
                && let Some(watched) = watched.upgrade()
            {
                watched.borrow_mut().clear();
            }
        }
    });
    let new_windows = cx.observe_new::<Root>(move |_, window, cx| {
        if let Some(window) = window {
            watch(follower, &watched, window, cx);
        }
    });
    // A window being updated, such as the one whose button asked for this,
    // cannot be reached until the update has ended.
    let open = weak.clone();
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
    let subscription = Subscription::join(new_windows, Subscription::join(closed, ended));
    (subscription, weak)
}

fn follows(follower: u64, cx: &App) -> bool {
    FluentTheme::global(cx).follower.0 == Some(follower)
}

fn watch(follower: u64, watched: &Watched, window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if !follows(follower, cx) || watched.borrow().contains_key(&id) {
        return;
    }
    show(follower, window.appearance(), cx);
    let subscription = window.observe_window_appearance(move |window, cx| {
        show(follower, window.appearance(), cx);
    });
    watched.borrow_mut().insert(id, subscription);
}

/// Shows what the system reports, if `follower` is still the one the theme
/// follows.
fn show(follower: u64, system: WindowAppearance, cx: &mut App) {
    let appearance = match system {
        WindowAppearance::Light | WindowAppearance::VibrantLight => FluentAppearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => FluentAppearance::Dark,
    };
    let theme = FluentTheme::global(cx);
    if !follows(follower, cx)
        || theme.appearance.is_high_contrast()
        || theme.appearance == appearance
    {
        return;
    }
    // Not through `update`, to which a new appearance is a choice.
    let theme = cx.global_mut::<FluentTheme>();
    let next = FluentTheme::new(appearance).with_brand(theme.brand);
    if theme.shadows == FluentTheme::new(theme.appearance).shadows {
        theme.shadows = next.shadows;
    }
    theme.appearance = appearance;
    theme.colors = next.colors;
    FluentTheme::apply(cx);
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
        cx.global::<FluentTheme>().follower.0.expect("following")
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

    // Each is tried with the first follower's subscription still held.
    #[gpui_kit::test]
    fn a_saved_theme_put_back_does_not_follow(cx: &mut TestAppContext) {
        init(cx);
        let restores: [fn(FluentTheme, &mut App); 2] = [
            |saved, cx| saved.install(cx),
            |saved, cx| FluentTheme::update(|theme| *theme = saved, cx),
        ];
        for restore in restores {
            let _subscription = cx.update(FluentTheme::follow_system_appearance);
            cx.update(|cx| {
                let followed = follower(cx);
                let saved = FluentTheme::global(cx).clone();
                FluentTheme::change(FluentAppearance::Dark, cx);
                restore(saved, cx);
                show(followed, WindowAppearance::Dark, cx);
            });
            assert_eq!(appearance(cx), FluentAppearance::Light);
        }
    }

    #[gpui_kit::test]
    fn a_theme_moved_out_and_back_does_not_follow(cx: &mut TestAppContext) {
        init(cx);
        let _subscription = cx.update(FluentTheme::follow_system_appearance);
        cx.update(|cx| {
            let followed = follower(cx);
            let mut saved = None;
            FluentTheme::update(
                |theme| saved = Some(std::mem::replace(theme, FluentTheme::light())),
                cx,
            );
            FluentTheme::update(|theme| *theme = saved.take().unwrap(), cx);
            show(followed, WindowAppearance::Dark, cx);
        });
        assert_eq!(appearance(cx), FluentAppearance::Light);
    }

    #[gpui_kit::test]
    fn another_appearance_written_in_an_update_ends_it(cx: &mut TestAppContext) {
        init(cx);
        let _subscription = cx.update(FluentTheme::follow_system_appearance);
        cx.update(|cx| {
            let followed = follower(cx);
            FluentTheme::update(
                |theme| {
                    theme.appearance = FluentAppearance::Dark;
                    theme.colors = FluentTheme::dark().colors;
                },
                cx,
            );
            show(followed, WindowAppearance::Light, cx);
        });
        assert_eq!(appearance(cx), FluentAppearance::Dark);
    }

    #[gpui_kit::test]
    fn each_open_window_has_one_watch(cx: &mut TestAppContext) {
        init(cx);
        let survivor = open(cx);
        let (subscription, watched) = cx.update(follow);
        cx.run_until_parked();
        let watches = || watched.upgrade().map(|watched| watched.borrow().len());
        assert_eq!(watches(), Some(1));
        for _ in 0..3 {
            let window = open(cx);
            assert_eq!(watches(), Some(2));
            cx.update(|cx| window.update(cx, |_, window, _| window.remove_window()))
                .unwrap();
            cx.run_until_parked();
            assert_eq!(watches(), Some(1));
        }
        open(cx);
        assert_eq!(watches(), Some(2));
        assert!(cx.update(|cx| survivor.update(cx, |_, _, _| {})).is_ok());

        cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
        cx.run_until_parked();
        assert_eq!(watches(), Some(0), "once ended");
        open(cx);
        assert_eq!(watches(), Some(0), "nor for a window opened then");
        drop(subscription);
        assert_eq!(watches(), None);
    }

    #[gpui_kit::test]
    fn dropping_before_the_open_windows_are_reached_leaves_nothing(cx: &mut TestAppContext) {
        init(cx);
        open(cx);
        let watched = cx.update(|cx| follow(cx).1);
        cx.run_until_parked();
        assert!(watched.upgrade().is_none());
    }
}
