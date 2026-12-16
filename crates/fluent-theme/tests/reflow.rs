//! Exercise GPUI text measurement in a narrow, focused reading surface.

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div, px,
};

struct ReadingPanel {
    focus: FocusHandle,
}

impl Render for ReadingPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        let body = theme.typography.body_1;
        div()
            .w(px(260.))
            .flex()
            .flex_col()
            .text_size(body.size)
            .line_height(body.line_height)
            .child(
                div()
                    .id("paragraph")
                    .test_support()
                    .w_full()
                    .child("The library opens at nine. Return books at the desk or use the drop box by the front door."),
            )
            .child(
                div()
                    .id("action")
                    .test_support()
                    .track_focus(&self.focus)
                    .border(theme.stroke.thick)
                    .focus(|style| style.border_color(theme.colors.stroke_focus_2))
                    .child("Continue"),
            )
    }
}

#[gpui_kit::test]
fn text_wraps_above_the_focused_action(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::init(cx);
        fluent_theme::init(cx);
    });
    let (panel, cx) = cx.add_window_view(|_, cx| ReadingPanel {
        focus: cx.focus_handle(),
    });
    let focus = cx.update(|window, cx| {
        let focus = panel.read(cx).focus.clone();
        window.focus(&focus, cx);
        focus
    });
    let mut previous = px(0.);
    for factor in [1., 1.25, 1.5, 1.75, 2., 2.25] {
        cx.update(|window, cx| {
            FluentTheme::update(|t| t.set_text_scale(factor), cx);
            window.render_frame(cx);
            let paragraph = window.find("paragraph").bounds();
            let action = window.find("action").bounds();
            let line = cx.fluent().typography.body_1.line_height;
            assert!(focus.is_focused(window));
            assert_eq!(paragraph.size.width, px(260.));
            assert!(paragraph.size.height >= line * 2.);
            assert!(paragraph.size.height > previous);
            assert!(action.top() >= paragraph.bottom());
            assert_eq!(action.left(), paragraph.left());
            assert_eq!(action.right(), paragraph.right());
            assert!(action.left() >= px(0.));
            assert!(action.right() <= window.viewport_size().width);
            assert!(action.size.height >= line + cx.fluent().stroke.thick * 2.);
            assert!(action.bottom() <= window.viewport_size().height);
            previous = paragraph.size.height;
        });
    }
}
