//! An `Icon::from_svg` is painted as `Icon::from_path` paints the same
//! drawing: in the control's colour in each of its states, at its size and in
//! a compact application's. Only real pixels say what colour a glyph is.

use std::borrow::Cow;

use fluent_assets::{Assets, IconName};
use fluent_components::{
    Breadcrumb, BreadcrumbItem, Button, DataGrid, DataGridColumn, DataGridState, FluentSize, Icon,
    Sizable as _, change_control_size, control_size,
};
use fluent_snapshot::{Capture, Harness, Interaction, Spec};
use fluent_theme::FluentAppearance;
use gpui_kit::{AssetSource as _, IntoElement, ParentElement as _, Styled as _, Window, div, px};

/// The bundled drawing's own bytes, which live as long as the program.
fn bytes(name: IconName) -> &'static [u8] {
    match Assets.load(&name.path()).expect("the assets are served") {
        Some(Cow::Borrowed(bytes)) => bytes,
        _ => panic!("a bundled icon is a static slice"),
    }
}

fn from_svg(name: IconName) -> Icon {
    Icon::from_svg(bytes(name))
}

fn from_path(name: IconName) -> Icon {
    Icon::from_path(name.path())
}

fn capture<E: IntoElement>(
    harness: &mut Harness,
    spec: Spec,
    size: FluentSize,
    render: impl Fn(&mut Window) -> E + 'static,
) -> Capture {
    harness
        .capture(spec, move |window, cx| {
            if control_size(cx) != size {
                change_control_size(size, cx);
            }
            render(window)
        })
        .expect("the specimen captures")
}

#[derive(Clone, Copy, Debug)]
enum State {
    Rest,
    Hover,
    Pressed,
    Selected,
    Disabled,
}

fn button(
    harness: &mut Harness,
    theme: FluentAppearance,
    density: FluentSize,
    tier: FluentSize,
    state: State,
    icon: Icon,
) -> Capture {
    let interaction = match state {
        State::Hover => Interaction::Hover,
        State::Pressed => Interaction::Pressed,
        _ => Interaction::Rest,
    };
    let spec = Spec::new().theme(theme).interaction(interaction);
    capture(harness, spec, density, move |_| {
        Button::new("specimen")
            .subtle()
            .with_size(tier)
            .icon(icon.clone())
            .selected(matches!(state, State::Selected))
            .disabled(matches!(state, State::Disabled))
    })
}

fn a_button_colours_and_sizes_bytes_as_it_does_a_path() {
    let mut harness = Harness::new().expect("the harness starts");
    for theme in [FluentAppearance::Light, FluentAppearance::HighContrast] {
        for (density, tier) in [
            (FluentSize::Medium, FluentSize::Small),
            (FluentSize::Medium, FluentSize::Medium),
            (FluentSize::Medium, FluentSize::Large),
            (FluentSize::Small, FluentSize::Small),
        ] {
            let mut rest = None;
            for state in [
                State::Rest,
                State::Hover,
                State::Pressed,
                State::Selected,
                State::Disabled,
            ] {
                let case = format!("{theme:?} {density:?} {tier:?} {state:?}");
                let [bytes, path] = [from_svg(IconName::Save), from_path(IconName::Save)]
                    .map(|icon| button(&mut harness, theme, density, tier, state, icon).image);
                assert_eq!(bytes, path, "{case}");
                // The comparison means something only if the state shows.
                match &rest {
                    None => rest = Some(bytes),
                    Some(rest) => assert_ne!(&bytes, rest, "{case} looks as at rest"),
                }
            }
        }
    }
}

fn two_documents_are_two_pictures() {
    let mut harness = Harness::new().expect("the harness starts");
    let row = |a: Icon, b: Icon| {
        move |_: &mut Window| {
            div()
                .flex()
                .child(Button::new("a").icon(a.clone()))
                .child(Button::new("b").icon(b.clone()))
        }
    };
    let mixed = row(from_svg(IconName::Save), from_svg(IconName::Delete));
    let paths = row(from_path(IconName::Save), from_path(IconName::Delete));
    let twice = row(from_svg(IconName::Save), from_svg(IconName::Save));
    let medium = FluentSize::Medium;
    let mixed = capture(&mut harness, Spec::new(), medium, mixed).image;
    assert_eq!(
        mixed,
        capture(&mut harness, Spec::new(), medium, paths).image
    );
    assert_ne!(
        mixed,
        capture(&mut harness, Spec::new(), medium, twice).image
    );
}

/// A breadcrumb rasterizes its glyphs itself.
fn a_breadcrumb_draws_bytes_as_it_does_a_path() {
    let mut harness = Harness::new().expect("the harness starts");
    for interaction in [Interaction::Rest, Interaction::Hover] {
        let mut draw = |icon: Option<Icon>| {
            let spec = Spec::new().interaction(interaction);
            capture(&mut harness, spec, FluentSize::Medium, move |_| {
                let mut item = BreadcrumbItem::new("files", "Files");
                if let Some(icon) = icon.clone() {
                    item = item.icon(icon);
                }
                Breadcrumb::new("trail").item(item)
            })
            .image
        };
        let bytes = draw(Some(from_svg(IconName::Save)));
        assert_eq!(bytes, draw(Some(from_path(IconName::Save))));
        assert_ne!(bytes, draw(Some(from_svg(IconName::Delete))));
    }
}

/// A grid cell outside a compact application draws its icon itself.
fn a_grid_cell_draws_bytes_as_it_does_a_path() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut draw = |icon: Icon| {
        let spec = Spec::new().fill_window(true).viewport(240., 120.);
        harness
            .capture(spec, move |window, cx| {
                if control_size(cx) != FluentSize::Medium {
                    change_control_size(FluentSize::Medium, cx);
                }
                let state =
                    window.use_keyed_state("grid-state", cx, |_, cx| DataGridState::new(cx));
                let icon = icon.clone();
                div().w(px(240.)).h(px(120.)).child(
                    DataGrid::new("grid", &state)
                        .column(DataGridColumn::new("file", "File"))
                        .row_count(1)
                        .cell(move |cell, _, _| cell.layout("Notes").icon(icon.clone())),
                )
            })
            .expect("the grid captures")
            .image
    };
    let bytes = draw(from_svg(IconName::Save));
    assert_eq!(bytes, draw(from_path(IconName::Save)));
    assert_ne!(bytes, draw(from_svg(IconName::Delete)));
}

fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        a_button_colours_and_sizes_bytes_as_it_does_a_path,
        two_documents_are_two_pictures,
        a_breadcrumb_draws_bytes_as_it_does_a_path,
        a_grid_cell_draws_bytes_as_it_does_a_path,
    ])
}
