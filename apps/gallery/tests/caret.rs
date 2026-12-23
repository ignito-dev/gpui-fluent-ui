//! Where the caret stands in a text field, with real fonts.
//!
//! The component tests lay text out with a stand-in for a font, which puts
//! the letters of a right-to-left word in the order they are typed in. A
//! system font puts them where they are read, so the tests about the caret in
//! such a word are here.
//!
//! This target is its own `main` (`harness = false`) for the reason
//! `tests/reference/main.rs` is.
//!
//! ```text
//! cargo test -p fluent-gallery --test caret
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::{Context as _, Result, ensure};
use fluent_snapshot::{Capture, Harness, Session, Spec};
use gpui_fluent_ui::base::LayoutDirection;
use gpui_fluent_ui::base::input::InputState;
use gpui_fluent_ui::component::Input;
use gpui_fluent_ui::{
    App, AppContext as _, Bounds, Entity, ParentElement as _, Pixels, Styled as _, Window, div, px,
};

/// A field, as one session draws it.
type Field = Rc<RefCell<Option<Entity<InputState>>>>;

/// How far from its place a caret may be: the rounding of a glyph's edge.
const SLACK: f32 = 1.;

/// Opens a field that holds `value` and shows `placeholder` while empty, laid
/// out in `direction`, puts the focus in it, and hands it to `run`.
fn with_field<R>(
    harness: &mut Harness,
    direction: LayoutDirection,
    placeholder: &'static str,
    value: &'static str,
    run: impl FnOnce(&mut Session<'_>, Entity<InputState>) -> Result<R>,
) -> Result<R> {
    let field: Field = Rc::default();
    harness.session(
        // The window is the specimen, so a capture is in window coordinates.
        Spec::new().viewport(320., 80.).scale(1.).fill_window(true),
        {
            let field = field.clone();
            move |window: &mut Window, cx: &mut App| {
                direction.set_global(cx);
                let state = field
                    .borrow_mut()
                    .get_or_insert_with(|| {
                        cx.new(|cx| {
                            let mut state = InputState::new(window, cx);
                            state.set_placeholder(placeholder, window, cx);
                            state.set_value(value, window, cx);
                            state
                        })
                    })
                    .clone();
                div()
                    .size_full()
                    .p(px(20.))
                    .child(Input::new(&state).w(px(280.)))
            }
        },
        |session| {
            let state = field.borrow().clone().context("the field is drawn")?;
            session.drive({
                let state = state.clone();
                move |window, cx, _| {
                    // A caret is drawn in the active window only.
                    window.activate_window();
                    state.update(cx, |state, cx| state.focus(window, cx))
                }
            })?;
            run(session, state)
        },
    )
}

/// The box the field lays its text out in, in window coordinates.
fn text_box(session: &mut Session<'_>, state: &Entity<InputState>) -> Result<Bounds<Pixels>> {
    let state = state.clone();
    session
        .read(move |_, cx| state.read(cx).text_bounds())?
        .context("the field has laid its text out")
}

/// How far from the left of the text's box the caret before `offset` stands.
fn caret(session: &mut Session<'_>, state: &Entity<InputState>, offset: usize) -> Result<f32> {
    let area = text_box(session, state)?;
    let state = state.clone();
    let caret = session
        .read(move |_, cx| state.read(cx).range_to_bounds(&(offset..offset)))?
        .context("the field has a place for the caret")?;
    Ok((caret.left() - area.left()).as_f32())
}

/// The columns in which two captures differ, as runs from left to right.
fn changed_columns(before: &Capture, after: &Capture) -> Vec<(f32, f32)> {
    let mut runs: Vec<(f32, f32)> = Vec::new();
    for x in 0..before.width as u32 {
        let x = x as f32;
        let changed = (0..before.height as u32).any(|y| {
            let y = y as f32 + 0.5;
            before.pixel(x + 0.5, y) != after.pixel(x + 0.5, y)
        });
        if changed {
            match runs.last_mut() {
                Some((_, end)) if *end == x => *end = x + 1.,
                _ => runs.push((x, x + 1.)),
            }
        }
    }
    runs
}

/// The caret before the first letter of a right-to-left word is at its right
/// end and the one after the last letter at its left, wherever the word is in
/// the field, and that is where the caret is drawn. The word itself starts at
/// the edge its line does.
fn the_caret_is_where_the_text_is_read() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for (value, reads_left) in [
            ("مرحبا", true),
            ("אבגד", true),
            ("Latin", false),
            ("1234", false),
        ] {
            let result = with_field(&mut harness, direction, "", value, |session, state| {
                let width = text_box(session, &state)?.size.width.as_f32();
                let start = caret(session, &state, 0)?;
                let end = caret(session, &state, value.len())?;
                ensure!(
                    (start > end) == reads_left && (start - end).abs() > 10.,
                    "the caret goes from {start} to {end}"
                );
                let (left, right) = (start.min(end), start.max(end));
                match direction {
                    LayoutDirection::Ltr => {
                        ensure!(left.abs() <= SLACK, "the text starts at {left}, not at 0");
                    }
                    LayoutDirection::Rtl => ensure!(
                        (width - right).abs() <= SLACK,
                        "the text ends at {right}, not at {width}"
                    ),
                }

                session.key("home")?;
                let at_start = session.capture()?;
                session.key("end")?;
                let at_end = session.capture()?;
                let origin = text_box(session, &state)?.left().as_f32();
                let drawn = changed_columns(&at_start, &at_end);
                ensure!(
                    drawn.len() == 2,
                    "the caret is drawn in {drawn:?}, not in two places"
                );
                for (at, (from, to)) in [left, right].into_iter().zip(&drawn) {
                    let at = at + origin;
                    ensure!(
                        *from <= at + SLACK && *to >= at - SLACK,
                        "a caret is drawn at {from}..{to}, not at {at}"
                    );
                }
                Ok(())
            });
            if let Err(error) = result {
                wrong.push(format!("{value} in {direction:?}: {error:#}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The caret of an empty field is where its first letter will go, whatever
/// language the placeholder is in.
///
/// Base 1.1 gives the field the caret of its placeholder's first letter,
/// which is at the right of a right-to-left one. That is the place in a
/// right-to-left layout and not in a left-to-right one, where the caret is at
/// the wrong end of the placeholder until something is typed. The library
/// draws neither, so the case is only held here: when it changes, take it out
/// and say so in the changelog.
fn the_caret_of_an_empty_field_is_at_its_start() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    for (direction, placeholder, starts) in [
        (LayoutDirection::Ltr, "Search", true),
        (LayoutDirection::Rtl, "بحث", true),
        (LayoutDirection::Rtl, "חיפוש", true),
        (LayoutDirection::Ltr, "بحث", false),
        (LayoutDirection::Ltr, "חיפוש", false),
    ] {
        let place = |session: &mut Session<'_>, state: Entity<InputState>| {
            let width = text_box(session, &state)?.size.width.as_f32();
            let at = caret(session, &state, 0)?;
            Ok(match direction {
                LayoutDirection::Ltr => at,
                LayoutDirection::Rtl => width - at,
            })
        };
        let from_start = with_field(&mut harness, direction, placeholder, "", place)
            .expect("the field is drawn");
        if (from_start.abs() <= SLACK) != starts {
            wrong.push(format!(
                "{placeholder} in {direction:?}: the caret is {from_start} from the start"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        the_caret_is_where_the_text_is_read,
        the_caret_of_an_empty_field_is_at_its_start,
    ])
}
