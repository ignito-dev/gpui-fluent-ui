//! UI integration tests for [`fluent_components::Keycap`].
//!
//! Key caps have no Fluent UI React reference, so the numbers of the tokens
//! table in `docs/components/keycap.md` are asserted here, one by one.

mod common;

use common::{PaintedBox, SMALL_WINDOW, announced, mount, on, painted_boxes};
use fluent_components::keycap::{self, part};
use fluent_components::{Keycap, action_shortcut, shortcut_label};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Bounds, IntoElement as _, KeyBinding, Keystroke, OperatingSystem, Pixels, PlatformInfo,
    PlatformTarget, Role, TestAppContext, Window, actions, px,
};

actions!(keycap_test, [Save, CloseOthers, Unbound]);

fn keys(source: &'static str) -> Keystroke {
    Keystroke::parse(source).expect("a keystroke")
}

/// The boxes of the caps of keystroke `stroke` of the shortcut `id`, in
/// order: the parts are numbered, `(part::KEYSTROKE, 0)`, `(part::KEY, 0)`.
fn caps(window: &mut Window, id: &'static str, stroke: usize) -> Vec<Bounds<Pixels>> {
    let mut scope = window.within(id);
    let scope = scope.within((part::KEYSTROKE, stroke));
    (0usize..)
        .map_while(|index| scope.try_find((part::KEY, index)))
        .map(|cap| cap.bounds())
        .collect()
}

/// What was painted at exactly `bounds`: a box can be painted as more than
/// one quad, its fill and its border.
fn painted_at(window: &Window, bounds: Bounds<Pixels>) -> Vec<PaintedBox> {
    painted_boxes(window)
        .into_iter()
        .filter(|painted| painted.bounds == bounds)
        .collect()
}

/// The caps of `ctrl-shift-k` and of the chord `ctrl-k ctrl-c`, in
/// Windows's names.
fn mount_caps(cx: &mut TestAppContext, disabled: bool) -> gpui_kit::AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Keycap::new(keys("ctrl-shift-k"))
                .with_id("caps")
                .with_os(OperatingSystem::Windows)
                .disabled(disabled)
                .into_any_element(),
            Keycap::chord([keys("ctrl-k"), keys("ctrl-c")])
                .with_id("chord")
                .with_os(OperatingSystem::Windows)
                .into_any_element(),
        ]
    })
}

/// Every cap is 20px tall: caption1's 16px line and spacingVerticalXXS
/// above and below it. A one-letter cap is a 20px square, and a longer name
/// is spacingHorizontalSNudge (6px) from either side.
#[gpui_kit::test]
fn a_cap_is_caption1s_line_with_the_tables_padding(cx: &mut TestAppContext) {
    let window = mount_caps(cx, false);
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        let caps = caps(window, "caps", 0);
        assert_eq!(caps.len(), 3, "Ctrl, Shift and K");
        for cap in &caps {
            assert_eq!(cap.size.height, px(20.));
        }
        assert_eq!(theme.spacing.vertical.xxs, px(2.));
        assert_eq!(theme.spacing.horizontal.s_nudge, px(6.));
        // K is narrower than the square, so the square is its width.
        assert_eq!(caps[2].size.width, px(20.));
        // "Shift" is wider than the square: its text and 6px either side.
        assert!(caps[1].size.width > px(20.));
        let stroke = window
            .within("caps")
            .find((part::KEYSTROKE, 0usize))
            .bounds();
        assert_eq!(stroke.size.height, px(20.));
    });
}

/// The caps of a keystroke are spacingHorizontalXS (4px) apart, and the
/// keystrokes of a chord spacingHorizontalM (12px).
#[gpui_kit::test]
fn caps_are_4px_apart_and_a_chords_keystrokes_12px(cx: &mut TestAppContext) {
    let window = mount_caps(cx, false);
    on(cx, window, |window, _| {
        let shown = caps(window, "caps", 0);
        for pair in shown.windows(2) {
            assert_eq!(pair[1].left() - pair[0].right(), px(4.));
        }
        let first = window
            .within("chord")
            .find((part::KEYSTROKE, 0usize))
            .bounds();
        let second = window
            .within("chord")
            .find((part::KEYSTROKE, 1usize))
            .bounds();
        assert_eq!(second.left() - first.right(), px(12.));
        // Each keystroke of the chord is two caps: Ctrl, and its key.
        assert_eq!(caps(window, "chord", 0).len(), 2);
        assert_eq!(caps(window, "chord", 1).len(), 2);
    });
}

/// A cap is colorNeutralBackground3 in a 1px colorNeutralStroke1 border,
/// with borderRadiusMedium (4px) corners.
#[gpui_kit::test]
fn a_cap_is_background_3_in_stroke_1_with_medium_corners(cx: &mut TestAppContext) {
    let window = mount_caps(cx, false);
    on(cx, window, |window, cx| {
        let colors = &cx.fluent().colors;
        let radius = cx.fluent().radius.medium;
        assert_eq!(radius, px(4.));
        for cap in caps(window, "caps", 0) {
            let painted = painted_at(window, cap);
            assert!(
                painted
                    .iter()
                    .any(|quad| quad.has_background(colors.neutral_background_3)
                        && quad.has_uniform_radius(radius)),
                "{painted:?}"
            );
            assert!(
                painted
                    .iter()
                    .any(|quad| quad.border_color == colors.neutral_stroke_1
                        && quad.has_uniform_border(px(1.))
                        && quad.has_uniform_radius(radius)),
                "{painted:?}"
            );
        }
    });
}

/// Disabled, a cap takes the disabled background, stroke and foreground.
#[gpui_kit::test]
fn a_disabled_cap_takes_the_disabled_colours(cx: &mut TestAppContext) {
    let window = mount_caps(cx, true);
    on(cx, window, |window, cx| {
        let colors = &cx.fluent().colors;
        for cap in caps(window, "caps", 0) {
            let painted = painted_at(window, cap);
            assert!(
                painted
                    .iter()
                    .any(|quad| quad.has_background(colors.neutral_background_disabled)),
                "{painted:?}"
            );
            assert!(
                painted
                    .iter()
                    .any(|quad| quad.border_color == colors.neutral_stroke_disabled),
                "{painted:?}"
            );
        }
    });
}

/// A shortcut is a label whose value is the shortcut in words; on macOS the
/// symbols are spelled out.
#[gpui_kit::test]
fn a_shortcut_is_a_label_whose_value_is_the_shortcut_in_words(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Keycap::new(keys("ctrl-shift-k"))
                .with_id("windows")
                .with_os(OperatingSystem::Windows)
                .into_any_element(),
            Keycap::new(keys("ctrl-alt-shift-cmd-k"))
                .with_id("mac")
                .with_os(OperatingSystem::Mac)
                .into_any_element(),
            Keycap::chord([keys("ctrl-k"), keys("ctrl-c")])
                .with_id("chord")
                .with_os(OperatingSystem::Linux)
                .into_any_element(),
            Keycap::new(keys("ctrl-s"))
                .with_id("named")
                .accessibility_label("Save")
                .into_any_element(),
            Keycap::new(keys("ctrl-s"))
                .with_id("quiet")
                .presentational(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let windows = window.find("windows");
        assert_eq!(windows.role(), Some(Role::Label));
        assert_eq!(windows.value(), Some("Ctrl+Shift+K"));
        assert_eq!(
            window.find("mac").value(),
            Some("Control+Option+Shift+Command+K")
        );
        assert_eq!(window.find("chord").value(), Some("Ctrl+K Ctrl+C"));
        assert_eq!(window.find("named").value(), Some("Save"));
        let quiet = window.find("quiet");
        assert_eq!(quiet.role(), None);
        assert_eq!(quiet.value(), None);
    });
    let labels = announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Label")
        .count();
    assert_eq!(labels, 4, "no node for quiet or for any individual cap");
}

/// Even two copies of the same shortcut need separate nodes when a loop
/// draws them under the fixture's column, which has no id.
#[gpui_kit::test]
fn shortcuts_made_in_a_loop_are_each_a_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        ["ctrl-s", "ctrl-p", "ctrl-s"]
            .into_iter()
            .map(|stroke| {
                Keycap::new(keys(stroke))
                    .with_os(OperatingSystem::Windows)
                    .into_any_element()
            })
            .collect()
    });
    let nodes = announced(cx, window);
    let mut labels: Vec<_> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "Label")
        .map(|(_, aria)| aria["value"].as_str().expect("a shortcut"))
        .collect();
    labels.sort_unstable();
    assert_eq!(labels, ["Ctrl+P", "Ctrl+S", "Ctrl+S"]);
}

/// With no platform chosen, the caps use the names of the platform the
/// application runs on.
#[gpui_kit::test]
fn the_caps_use_the_running_platforms_names_by_default(cx: &mut TestAppContext) {
    cx.set_platform_info(PlatformInfo {
        os: OperatingSystem::Mac,
        target: PlatformTarget::Native,
    });
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Keycap::new(keys("cmd-shift-k"))
                .with_id("caps")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(window.find("caps").value(), Some("Shift+Command+K"));
        // ⇧, ⌘ and K: a cap for each symbol.
        assert_eq!(caps(window, "caps", 0).len(), 3);
    });
}

/// The shortcut bound to an action, as caps and as text; a chord is its
/// keystrokes apart, and an action nothing binds has none.
#[gpui_kit::test]
fn an_actions_shortcut_is_found_from_the_keymap(cx: &mut TestAppContext) {
    cx.set_platform_info(PlatformInfo {
        os: OperatingSystem::Windows,
        target: PlatformTarget::Native,
    });
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("ctrl-s", Save, None),
            KeyBinding::new("ctrl-k ctrl-w", CloseOthers, None),
        ]);
    });
    let window = mount(cx, SMALL_WINDOW, |window: &mut Window, _| {
        let save = Keycap::for_action(&Save, None, window)
            .map(|caps| caps.with_id("save").into_any_element());
        (0..2)
            .filter_map(|_| Keycap::for_action(&CloseOthers, None, window))
            .map(|caps| caps.into_any_element())
            .chain(save)
            .collect()
    });
    // The keymap is read from the frame drawn last.
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert_eq!(
            action_shortcut(&Save, None, window, cx).as_deref(),
            Some("Ctrl+S")
        );
        assert_eq!(
            action_shortcut(&CloseOthers, None, window, cx).as_deref(),
            Some("Ctrl+K Ctrl+W")
        );
        assert_eq!(action_shortcut(&Unbound, None, window, cx), None);
        assert_eq!(
            keycap::action_keystrokes(&CloseOthers, None, window).map(|strokes| strokes.len()),
            Some(2)
        );
        assert_eq!(window.find("save").value(), Some("Ctrl+S"));
    });
    let chords = announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Label" && aria["value"] == "Ctrl+K Ctrl+W")
        .count();
    assert_eq!(chords, 2);
}

#[test]
fn readers_report_what_the_builders_set() {
    let caps = Keycap::new(keys("ctrl-s"));
    assert_eq!(caps.keystrokes(), [keys("ctrl-s")]);
    assert_eq!(caps.os(), None);
    assert!(!caps.is_disabled());
    assert!(!caps.is_presentational());
    let caps = caps
        .with_os(OperatingSystem::Mac)
        .disabled(true)
        .presentational(true);
    assert_eq!(caps.os(), Some(OperatingSystem::Mac));
    assert!(caps.is_disabled());
    assert!(caps.is_presentational());
    assert_eq!(
        Keycap::chord([keys("ctrl-k"), keys("ctrl-c")])
            .keystrokes()
            .len(),
        2
    );
    assert_eq!(
        shortcut_label(&keys("ctrl-shift-k"), OperatingSystem::Windows),
        "Ctrl+Shift+K"
    );
}

/// `ß` in capitals is `SS`, which would read as two keys.
#[gpui_kit::test]
fn a_letter_with_no_capital_of_one_character_stays_as_typed(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        [("eszett", "alt-cmd-ß"), ("cyrillic", "alt-cmd-д")]
            .map(|(id, stroke)| {
                Keycap::new(keys(stroke))
                    .with_id(id)
                    .with_os(OperatingSystem::Mac)
                    .into_any_element()
            })
            .into()
    });
    on(cx, window, |window, _| {
        assert_eq!(window.find("eszett").value(), Some("Option+Command+ß"));
        assert_eq!(window.find("cyrillic").value(), Some("Option+Command+Д"));
    });
    assert_eq!(
        shortcut_label(&keys("alt-cmd-ß"), OperatingSystem::Mac),
        "⌥⌘ß"
    );
}
