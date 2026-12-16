//! UI integration tests for switching the Fluent theme at runtime.

mod common;

use std::{cell::OnceCell, rc::Rc};

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_components::{Button, Checkbox, Dialog, Input};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use fluent_tokens::BrandRamp;
use gpui_kit::base::input::InputState;
use gpui_kit::base::{DialogHandle, Theme as BaseTheme, ThemeAppearance};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Hsla, IntoElement as _, Pixels, Role,
    Size, Styled as _, TestAppContext, Window, hsla, px, size,
};

const VIEWPORT: Size<Pixels> = size(px(1200.), px(900.));

const APPEARANCES: [FluentAppearance; 3] = [
    FluentAppearance::Light,
    FluentAppearance::Dark,
    FluentAppearance::HighContrast,
];

/// A brand ramp that differs from Microsoft's in the two slots the light and
/// dark `brand_background` roles are derived from.
fn custom_ramp() -> BrandRamp {
    let mut ramp = BrandRamp::web();
    ramp.slot_70 = hsla(0.9, 0.8, 0.3, 1.);
    ramp.slot_80 = hsla(0.9, 0.8, 0.4, 1.);
    ramp
}

/// Draws the frame a theme change asked for.
fn redraw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on(cx, window, |window, cx| window.render_frame(cx));
}

/// Whether the last frame painted a box of exactly `bounds` filled with
/// `color`.
fn painted_with(window: &Window, bounds: Bounds<Pixels>, color: Hsla) -> bool {
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == bounds && painted.has_background(color))
}

/// Mounts a secondary button (`"secondary"`) and a primary one (`"primary"`).
fn mount_buttons(cx: &mut TestAppContext) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("secondary").label("Cancel").into_any_element(),
            Button::new("primary")
                .primary()
                .label("Save")
                .into_any_element(),
        ]
    })
}

struct Gallery {
    window: AnyWindowHandle,
    dialog: DialogHandle,
    input: Rc<OnceCell<Entity<InputState>>>,
}

impl Gallery {
    fn input(&self) -> Entity<InputState> {
        self.input.get().expect("the view has rendered").clone()
    }
}

/// Mounts one of every themed control, with a dialog that starts closed.
fn mount_gallery(cx: &mut TestAppContext) -> Gallery {
    let dialog = DialogHandle::new(false);
    let input = Rc::new(OnceCell::new());
    let window = mount(cx, VIEWPORT, {
        let (dialog, input) = (dialog.clone(), input.clone());
        move |window, cx| {
            let state = input
                .get_or_init(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            vec![
                Button::new("secondary").label("Cancel").into_any_element(),
                Button::new("primary")
                    .primary()
                    .label("Save")
                    .into_any_element(),
                Checkbox::new("checked")
                    .checked(true)
                    .label("Remember me")
                    .into_any_element(),
                Checkbox::new("mixed")
                    .indeterminate(true)
                    .label("Select all")
                    .into_any_element(),
                Input::new(&state).w(px(240.)).into_any_element(),
                Dialog::new("dialog", &dialog)
                    .title("Delete project?")
                    .description("This cannot be undone.")
                    .action(Button::new("keep").label("Keep"))
                    .action(Button::new("delete").primary().label("Delete"))
                    .into_any_element(),
            ]
        }
    });
    Gallery {
        window,
        dialog,
        input,
    }
}

#[gpui_kit::test]
fn init_installs_the_light_theme_with_the_web_brand(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);

    cx.update(|cx| {
        let theme = cx.fluent();
        assert_eq!(theme.appearance, FluentAppearance::Light);
        assert_eq!(theme.brand, BrandRamp::web());
        assert_eq!(theme.colors, FluentTheme::light().colors);
    });
}

#[gpui_kit::test]
fn init_keeps_a_theme_installed_before_it(cx: &mut TestAppContext) {
    cx.update(|cx| FluentTheme::dark().with_brand(custom_ramp()).install(cx));

    cx.update(fluent_components::init);

    cx.update(|cx| {
        let theme = cx.fluent();
        assert_eq!(theme.appearance, FluentAppearance::Dark);
        assert_eq!(theme.brand, custom_ramp());
        assert_eq!(BaseTheme::global(cx).appearance, ThemeAppearance::Dark);
    });
}

#[gpui_kit::test]
fn change_switches_the_active_theme_to_dark(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);

    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));

    cx.update(|cx| {
        let theme = cx.fluent();
        assert_eq!(theme.appearance, FluentAppearance::Dark);
        assert_eq!(theme.colors, FluentTheme::dark().colors);
        assert_ne!(theme.colors, FluentTheme::light().colors);
    });
}

#[gpui_kit::test]
fn change_reaches_every_appearance_and_returns_to_light(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);

    for appearance in [
        FluentAppearance::HighContrast,
        FluentAppearance::Dark,
        FluentAppearance::Light,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));

        cx.update(|cx| {
            let theme = cx.fluent();
            assert_eq!(theme.appearance, appearance);
            assert_eq!(
                theme.colors,
                FluentTheme::new(appearance).colors,
                "{appearance:?}"
            );
        });
    }
}

#[gpui_kit::test]
fn change_keeps_the_active_brand_ramp(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    cx.update(|cx| FluentTheme::change_brand(custom_ramp(), cx));

    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));

    cx.update(|cx| {
        let theme = cx.fluent();
        assert_eq!(theme.brand, custom_ramp());
        assert_eq!(
            theme.colors,
            FluentTheme::dark().with_brand(custom_ramp()).colors
        );
        assert_eq!(theme.colors.brand_background, custom_ramp().slot_70);
    });
}

#[gpui_kit::test]
fn change_keeps_a_replaced_font_family(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    cx.update(|cx| FluentTheme::update(|theme| theme.font_family = "Custom Sans".into(), cx));

    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));

    cx.update(|cx| {
        assert_eq!(cx.fluent().appearance, FluentAppearance::Dark);
        assert_eq!(cx.fluent().font_family.as_ref(), "Custom Sans");
    });
}

#[gpui_kit::test]
fn change_brand_rederives_the_brand_roles(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);

    cx.update(|cx| FluentTheme::change_brand(custom_ramp(), cx));

    cx.update(|cx| {
        let theme = cx.fluent();
        assert_eq!(theme.brand, custom_ramp());
        assert_eq!(theme.colors.brand_background, custom_ramp().slot_80);
        assert_ne!(
            theme.colors.brand_background,
            FluentTheme::light().colors.brand_background
        );
        assert_eq!(
            theme.colors,
            FluentTheme::light().with_brand(custom_ramp()).colors
        );
    });
}

#[gpui_kit::test]
fn change_brand_leaves_the_appearance_and_neutrals_alone(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));

    cx.update(|cx| FluentTheme::change_brand(custom_ramp(), cx));

    cx.update(|cx| {
        let theme = cx.fluent();
        let dark = FluentTheme::dark().colors;
        assert_eq!(theme.appearance, FluentAppearance::Dark);
        assert_eq!(theme.colors.brand_background, custom_ramp().slot_70);
        assert_eq!(theme.colors.neutral_background_1, dark.neutral_background_1);
        assert_eq!(theme.colors.neutral_foreground_1, dark.neutral_foreground_1);
        assert_eq!(theme.colors.neutral_stroke_1, dark.neutral_stroke_1);
    });
}

#[gpui_kit::test]
fn change_projects_the_palette_onto_the_base_theme(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);
    cx.update(|cx| {
        let base = BaseTheme::global(cx);
        let light = FluentTheme::light().colors;
        assert_eq!(base.appearance, ThemeAppearance::Light);
        assert_eq!(base.tokens.colors.background, light.neutral_background_1);
    });

    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));

    cx.update(|cx| {
        let base = BaseTheme::global(cx);
        let dark = FluentTheme::dark().colors;
        assert_eq!(base.appearance, ThemeAppearance::Dark);
        assert_eq!(base.tokens.colors.background, dark.neutral_background_1);
        assert_eq!(base.tokens.colors.foreground, dark.neutral_foreground_1);
        assert_eq!(
            base.tokens.colors.muted_foreground,
            dark.neutral_foreground_4
        );
    });
}

#[gpui_kit::test]
fn high_contrast_projects_as_a_dark_base_theme(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);

    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));

    cx.update(|cx| {
        assert_eq!(BaseTheme::global(cx).appearance, ThemeAppearance::Dark);
    });
}

#[gpui_kit::test]
fn change_brand_projects_the_brand_onto_the_base_theme(cx: &mut TestAppContext) {
    cx.update(fluent_components::init);

    cx.update(|cx| FluentTheme::change_brand(custom_ramp(), cx));

    cx.update(|cx| {
        assert_eq!(
            BaseTheme::global(cx).tokens.colors.primary,
            custom_ramp().slot_80
        );
    });
}

#[gpui_kit::test]
fn change_repaints_a_mounted_window_in_the_new_palette(cx: &mut TestAppContext) {
    let window = mount_buttons(cx);
    let light = FluentTheme::light().colors;
    let dark = FluentTheme::dark().colors;
    assert_ne!(light.neutral_background_1, dark.neutral_background_1);
    on(cx, window, |window, _| {
        let viewport = Bounds::new(Default::default(), window.viewport_size());
        let button = bounds_of(window, "secondary");
        assert!(painted_with(window, viewport, light.neutral_background_1));
        assert!(painted_with(window, button, light.neutral_background_1));
    });

    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));
    redraw(cx, window);

    on(cx, window, |window, _| {
        let viewport = Bounds::new(Default::default(), window.viewport_size());
        let button = bounds_of(window, "secondary");
        assert!(painted_with(window, viewport, dark.neutral_background_1));
        assert!(painted_with(window, button, dark.neutral_background_1));
        assert!(!painted_with(window, viewport, light.neutral_background_1));
    });
}

#[gpui_kit::test]
fn change_brand_repaints_a_mounted_primary_button(cx: &mut TestAppContext) {
    let window = mount_buttons(cx);
    let web = FluentTheme::light().colors.brand_background;
    on(cx, window, |window, _| {
        assert!(painted_with(window, bounds_of(window, "primary"), web));
    });

    cx.update(|cx| FluentTheme::change_brand(custom_ramp(), cx));
    redraw(cx, window);

    on(cx, window, |window, _| {
        let button = bounds_of(window, "primary");
        assert!(painted_with(window, button, custom_ramp().slot_80));
        assert!(!painted_with(window, button, web));
    });
}

#[gpui_kit::test]
fn change_does_not_move_any_control(cx: &mut TestAppContext) {
    let gallery = mount_gallery(cx);
    let ids = ["secondary", "primary", "checked", "mixed"];
    let measure = |window: &Window| ids.map(|id| bounds_of(window, id));
    let light = on(cx, gallery.window, |window, _| measure(window));

    for appearance in [FluentAppearance::Dark, FluentAppearance::HighContrast] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        redraw(cx, gallery.window);

        let themed = on(cx, gallery.window, |window, _| measure(window));
        assert_eq!(themed, light, "{appearance:?}");
    }
}

#[gpui_kit::test]
fn every_appearance_renders_an_open_dialog(cx: &mut TestAppContext) {
    let gallery = mount_gallery(cx);
    on(cx, gallery.window, |window, cx| {
        gallery.dialog.open(window, cx);
        window.render_frame(cx);
    });

    for appearance in APPEARANCES {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        redraw(cx, gallery.window);

        on(cx, gallery.window, |window, _| {
            assert!(gallery.dialog.is_open(), "{appearance:?}");
            assert_eq!(
                window.find_all_by_role(Role::Dialog).len(),
                1,
                "{appearance:?}"
            );
            assert!(window.try_find("delete").is_some(), "{appearance:?}");
        });
    }
}

#[gpui_kit::test]
fn change_keeps_typed_text_and_focus(cx: &mut TestAppContext) {
    let gallery = mount_gallery(cx);
    let input = gallery.input();
    on(cx, gallery.window, |window, cx| {
        let frame = gpui_kit::ElementId::from(("fluent-input", input.entity_id()));
        window.click(frame, cx);
        window.input("draft", cx);
        assert_eq!(input.read(cx).value().as_ref(), "draft");
    });

    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));
    redraw(cx, gallery.window);

    on(cx, gallery.window, |window, cx: &mut App| {
        assert_eq!(input.read(cx).value().as_ref(), "draft");
        window.input("s", cx);
        assert_eq!(input.read(cx).value().as_ref(), "drafts");
    });
}

#[gpui_kit::test]
fn change_keeps_keyboard_focus_on_a_button(cx: &mut TestAppContext) {
    let window = mount_buttons(cx);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.find("secondary").focused(), Some(true));
    });

    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    redraw(cx, window);

    on(cx, window, |window, _| {
        assert_eq!(window.find("secondary").focused(), Some(true));
    });
}
