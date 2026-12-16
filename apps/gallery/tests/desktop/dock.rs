//! The Dock workspace and its DocumentTabs interactions in each appearance.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::upstream::dock::id;
use fluent_snapshot::{Interaction, Target};
use gpui_fluent_ui::component::documenttabs::part;
use gpui_fluent_ui::theme::FluentAppearance;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{Bounds, MouseButton, Pixels, Point, Role, Window, point};

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name();
    let spec = suite::spec(theme, case)
        .interaction(Interaction::Rest)
        .viewport(
            if name.as_ref() == "dock/all-tabs/rest" {
                900.
            } else {
                1040.
            },
            760.,
        )
        .fill_window(true);
    let capture = worker.session(spec, page, case, |session| {
        // Establish the split from the viewport's settled bounds. The harness
        // can reuse a window that previously had a different viewport.
        session.click(&Target::element(id::RESET))?;
        session.drive(|window, cx, _| window.pointer_move(Point::default(), None, cx))?;
        match name.as_ref() {
            "dock/all-tabs/rest" => {
                session.drive(|window, cx, _| {
                    let budget = tab_bounds(window, "Q3 budget");
                    let control = window
                        .find_all(part::ALL_TABS)
                        .into_iter()
                        .map(|button| button.bounds())
                        .find(|bounds| {
                            bounds.center().y == budget.center().y
                                && bounds.left() >= budget.right()
                        })
                        .expect("the budget strip has an All tabs menu");
                    let center = control.center();
                    window.pointer_move(center, None, cx);
                    window.pointer_down(center, MouseButton::Left, cx);
                    window.pointer_up(center, MouseButton::Left, cx);
                })?;
                session.drive(|window, _, _| {
                    assert!(!window.find_all_by_role(Role::Menu).is_empty());
                })?;
            }
            "dock/context-menu/rest" => {
                session.drive(|window, cx, _| {
                    let center = tab_bounds(window, "Q3 budget").center();
                    window.pointer_move(center, None, cx);
                    window.pointer_down(center, MouseButton::Right, cx);
                    window.pointer_up(center, MouseButton::Right, cx);
                })?;
                session.drive(|window, _, _| {
                    assert!(!window.find_all_by_role(Role::Menu).is_empty());
                })?;
            }
            "dock/reorder/rest" => {
                session.drive(|window, cx, _| {
                    let from = tab_bounds(window, "Q3 budget").center();
                    let to = tab_bounds(window, "Holiday photos").center();
                    window.pointer_move(from, None, cx);
                    window.pointer_down(from, MouseButton::Left, cx);
                    window.pointer_move(
                        point((from.x + to.x) / 2., from.y),
                        Some(MouseButton::Left),
                        cx,
                    );
                    window.render_frame(cx);
                    window.pointer_move(to, Some(MouseButton::Left), cx);
                    window.render_frame(cx);
                    assert!(cx.has_active_drag(), "the Dock preview is being dragged");
                })?;
            }
            _ => {}
        }
        session.capture_of(&Target::element(id::AREA))
    });
    suite::pictured(case, theme, capture)
}

fn tab_bounds(window: &Window, label: &str) -> Bounds<Pixels> {
    window
        .find_all_by_role(Role::Tab)
        .into_iter()
        .find(|tab| tab.label() == Some(label))
        .expect("the tab is in the workspace")
        .bounds()
}
