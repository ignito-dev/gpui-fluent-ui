//! Compare motion tokens with static duration bars and Bézier coordinates.
//! Keep samples deterministic for screenshots and reduced-motion settings.

use std::time::Duration;

use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_fluent_ui::tokens::CubicBezier;
use gpui_fluent_ui::{
    AppContext as _, Context, Div, InteractiveElement as _, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, relative,
};

use crate::layout;
use crate::pages::Page;
use crate::specimen::{self, Reading};

pub static PAGE: Page = Page::foundation("motion", "Motion", |_, cx| {
    cx.new(|cx| MotionPage {
        reading: Reading::new(cx),
    })
    .into()
});

/// One duration token: its name, and how to read it from a theme.
type Timing = (&'static str, fn(&FluentTheme) -> Duration);

const DURATIONS: &[Timing] = &[
    ("durationUltraFast", |theme| theme.duration.ultra_fast),
    ("durationFaster", |theme| theme.duration.faster),
    ("durationFast", |theme| theme.duration.fast),
    ("durationNormal", |theme| theme.duration.normal),
    ("durationGentle", |theme| theme.duration.gentle),
    ("durationSlow", |theme| theme.duration.slow),
    ("durationSlower", |theme| theme.duration.slower),
    ("durationUltraSlow", |theme| theme.duration.ultra_slow),
];

/// One curve token: its name, what it is for, and how to read it.
type Easing = (&'static str, &'static str, fn(&FluentTheme) -> CubicBezier);

const CURVES: &[Easing] = &[
    ("curveAccelerateMax", "Leaving, fast", |theme| {
        theme.curve.accelerate_max
    }),
    ("curveAccelerateMid", "Leaving", |theme| {
        theme.curve.accelerate_mid
    }),
    ("curveAccelerateMin", "Leaving, gently", |theme| {
        theme.curve.accelerate_min
    }),
    ("curveDecelerateMax", "Arriving, fast", |theme| {
        theme.curve.decelerate_max
    }),
    ("curveDecelerateMid", "Arriving", |theme| {
        theme.curve.decelerate_mid
    }),
    ("curveDecelerateMin", "Arriving, gently", |theme| {
        theme.curve.decelerate_min
    }),
    ("curveEasyEaseMax", "Moving, emphasised", |theme| {
        theme.curve.easy_ease_max
    }),
    ("curveEasyEase", "Moving on screen", |theme| {
        theme.curve.easy_ease
    }),
    ("curveLinear", "A constant rate", |theme| theme.curve.linear),
];

/// The element id of the bar that draws the duration named `name`.
pub fn bar_id(name: &str) -> SharedString {
    format!("motion/{name}").into()
}

/// The lane a token's name is written in, on both tables.
fn name_lane() -> Div {
    div()
        .flex_none()
        .w(layout::TOKEN_NAME_LANE_WIDTH)
        .pr(Space::M)
}

struct MotionPage {
    reading: Reading,
}

impl Render for MotionPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        let border = theme.colors.neutral_stroke_2;
        let row = || {
            h_flex()
                .py(Space::S)
                .border_b(theme.stroke.thin)
                .border_color(border)
        };

        let longest = DURATIONS
            .iter()
            .map(|(_, read)| read(theme))
            .max()
            .unwrap_or_default();
        let durations = DURATIONS.iter().map(|(name, read)| {
            let duration = read(theme);
            // A share of the lane, so the bars compare whatever the lane's
            // width is.
            let share = if longest.is_zero() {
                0.
            } else {
                duration.as_secs_f32() / longest.as_secs_f32()
            };
            row()
                .child(name_lane().child(specimen::token_name(*name, cx)))
                .child(div().flex_none().w(layout::DURATION_LANE_WIDTH).child(
                    specimen::token_value(format!("{} ms", duration.as_millis()), cx),
                ))
                .child(
                    h_flex().flex_none().w(layout::CASE_NAME_LANE_WIDTH).child(
                        div()
                            .id(bar_id(name))
                            .test_support()
                            .h(Space::S)
                            .w(relative(share))
                            .rounded(theme.radius.small)
                            .bg(theme.colors.brand_background),
                    ),
                )
        });
        let durations = specimen::group("Duration").child(v_flex().children(durations));

        let curves = CURVES.iter().map(|(name, purpose, read)| {
            let curve = read(theme);
            row()
                .child(name_lane().child(specimen::token_name(*name, cx)))
                .child(div().flex_none().w(layout::CASE_NAME_LANE_WIDTH).child(
                    specimen::token_value(
                        format!(
                            "cubic-bezier({}, {}, {}, {})",
                            curve.x1, curve.y1, curve.x2, curve.y2
                        ),
                        cx,
                    ),
                ))
                .child(specimen::token_value(*purpose, cx))
        });
        let curves = specimen::group("Curve").child(v_flex().children(curves));

        let header = specimen::foundation_header(
            PAGE.label,
            "Compare durations using the bars. Easing curves describe how speed changes during a \
             transition.",
        );
        specimen::reading_page(&self.reading, header, [durations, curves])
    }
}
