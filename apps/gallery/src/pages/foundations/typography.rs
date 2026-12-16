//! The Typography page: the seventeen roles of Fluent's type ramp.

use gpui_fluent_ui::base::{h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AppContext as _, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window,
};

use crate::example;
use crate::layout;
use crate::pages::Page;
use crate::specimen::{self, Reading};

pub static PAGE: Page = Page::foundation("typography", "Typography", |_, cx| {
    cx.new(|cx| TypographyPage {
        reading: Reading::new(cx),
    })
    .into()
});

/// The ramp, largest first, with the key each role has in Fluent's
/// `typographyStyles` and the name it is read by.
const ROLES: &[(TextRole, &str, &str)] = &[
    (TextRole::Display, "display", "Display"),
    (TextRole::LargeTitle, "largeTitle", "Large title"),
    (TextRole::Title1, "title1", "Title 1"),
    (TextRole::Title2, "title2", "Title 2"),
    (TextRole::Title3, "title3", "Title 3"),
    (TextRole::Subtitle1, "subtitle1", "Subtitle 1"),
    (
        TextRole::Subtitle2Stronger,
        "subtitle2Stronger",
        "Subtitle 2 stronger",
    ),
    (TextRole::Subtitle2, "subtitle2", "Subtitle 2"),
    (TextRole::Body2, "body2", "Body 2"),
    (TextRole::Body1Stronger, "body1Stronger", "Body 1 stronger"),
    (TextRole::Body1Strong, "body1Strong", "Body 1 strong"),
    (TextRole::Body1, "body1", "Body 1"),
    (
        TextRole::Caption1Stronger,
        "caption1Stronger",
        "Caption 1 stronger",
    ),
    (
        TextRole::Caption1Strong,
        "caption1Strong",
        "Caption 1 strong",
    ),
    (TextRole::Caption1, "caption1", "Caption 1"),
    (
        TextRole::Caption2Strong,
        "caption2Strong",
        "Caption 2 strong",
    ),
    (TextRole::Caption2, "caption2", "Caption 2"),
];

/// The element id of the sample drawn in the role whose key is `key`.
pub fn sample_id(key: &str) -> SharedString {
    format!("typography/{key}").into()
}

struct TypographyPage {
    reading: Reading,
}

impl Render for TypographyPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        let border = theme.colors.neutral_stroke_2;

        let rows = ROLES.iter().map(|(role, key, name)| {
            let token = role.token(theme);
            let measure = format!(
                "{} / {} · {}",
                specimen::pixels(token.size),
                specimen::pixels(token.line_height),
                token.weight.0
            );
            h_flex()
                .py(Space::S)
                .border_b(theme.stroke.thin)
                .border_color(border)
                .child(
                    v_flex()
                        .flex_none()
                        .w(layout::TOKEN_NAME_LANE_WIDTH)
                        .pr(Space::M)
                        .child(specimen::token_name(*key, cx))
                        .child(specimen::token_value(measure, cx)),
                )
                .child(
                    Text::new(*name)
                        .with_id(sample_id(key))
                        .with_role(*role)
                        .whitespace_nowrap(),
                )
        });
        let ramp = specimen::section("Type ramp")
            .w_full()
            .child(v_flex().children(rows));

        let header = specimen::foundation_header(
            PAGE.label,
            "Choose a text role to apply its font size, line height and weight together.",
        );
        let preview = specimen::section("Text scaling")
            .w_full()
            .child(specimen::examples([example!(
                lead,
                foundations::text_scale(window, cx)
            )]));
        specimen::reading_page(&self.reading, header, [ramp, preview])
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use gpui_fluent_ui::theme::FluentTheme;

    use super::ROLES;

    #[test]
    fn the_page_lists_all_seventeen_roles_from_the_largest_down() {
        assert_eq!(ROLES.len(), 17);
        let roles: HashSet<_> = ROLES.iter().map(|(role, _, _)| *role).collect();
        let keys: HashSet<_> = ROLES.iter().map(|(_, key, _)| *key).collect();
        assert_eq!(roles.len(), 17);
        assert_eq!(keys.len(), 17);

        let theme = FluentTheme::light();
        let sizes: Vec<f32> = ROLES
            .iter()
            .map(|(role, _, _)| f32::from(role.token(&theme).size))
            .collect();
        assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1]), "{sizes:?}");
    }
}
