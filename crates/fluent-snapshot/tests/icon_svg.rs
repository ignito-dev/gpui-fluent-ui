//! An `Icon::from_svg` is painted as `Icon::from_path` paints the same
//! drawing: in the control's colour in each of its states, at its size and in
//! a compact application's. Only real pixels say what colour a glyph is.

use std::borrow::Cow;

use fluent_assets::{Assets, IconName};
use fluent_components::{
    Breadcrumb, BreadcrumbItem, Button, DataGrid, DataGridColumn, DataGridState, FluentSize, Icon,
    Sizable as _, breadcrumb, change_control_size, control_size, menu,
};
use fluent_snapshot::{Capture, Harness, Interaction, Spec, Target};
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

/// A document in a 20px view box, with `root` as further attributes of its
/// root element.
macro_rules! document {
    ($root:literal, $shape:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" "#,
            $root,
            ">",
            $shape,
            "</svg>"
        )
        .as_bytes()
    };
}

/// A bar that sets no colour, so it takes the item's.
const BAR: &[u8] = document!("", r#"<path d="M2 8h16v4H2z"/>"#);

/// The documents that draw [`BAR`] in the item's colour, however they say so.
const BARS: [(&str, &[u8]); 4] = [
    (
        "fill=currentColor on the shape",
        document!("", r#"<path fill="currentColor" d="M2 8h16v4H2z"/>"#),
    ),
    (
        "stroke=currentColor under a root with no fill",
        document!(
            r#"fill="none""#,
            r#"<path stroke="currentColor" stroke-width="4" d="M2 10h16"/>"#
        ),
    ),
    (
        "a colour on the root",
        document!(r##"fill="#ff0000""##, r#"<path d="M2 8h16v4H2z"/>"#),
    ),
    (
        "currentColor on a root with a color of its own",
        document!(
            r#"color="red" fill='currentColor'"#,
            r#"<path d="M2 8h16v4H2z"/>"#
        ),
    ),
];

#[derive(Clone, Copy, Debug)]
enum Item {
    Ancestor,
    Current,
    Disabled,
}

fn a_breadcrumb_colours_every_shape_that_asks_for_its_colour() {
    let mut harness = Harness::new().expect("the harness starts");
    for theme in [FluentAppearance::Light, FluentAppearance::Dark] {
        for (kind, interaction) in [
            (Item::Ancestor, Interaction::Rest),
            (Item::Ancestor, Interaction::Hover),
            (Item::Ancestor, Interaction::Pressed),
            (Item::Current, Interaction::Rest),
            (Item::Current, Interaction::Pressed),
            (Item::Disabled, Interaction::Rest),
        ] {
            let mut draw = |svg: &'static [u8]| {
                let spec = Spec::new().theme(theme).interaction(interaction);
                capture(&mut harness, spec, FluentSize::Medium, move |_| {
                    Breadcrumb::new("trail").item(
                        BreadcrumbItem::new("files", "Files")
                            .icon_svg(svg)
                            .current(matches!(kind, Item::Current))
                            .disabled(matches!(kind, Item::Disabled)),
                    )
                })
                .image
            };
            let case = format!("{theme:?} {kind:?} {interaction:?}");
            let bar = draw(BAR);
            assert_ne!(bar, draw(document!("", "")), "{case}: no glyph");
            for (name, svg) in BARS {
                assert_eq!(bar, draw(svg), "{case}: {name}");
            }
            // A colour set on a shape is the shape's own.
            let red = document!("", r#"<path fill="red" d="M2 8h16v4H2z"/>"#);
            assert_ne!(bar, draw(red), "{case}");
            // A document that is not an SVG leaves the glyph's box empty.
            assert_eq!(draw(b"<svg <"), draw(document!("", "")), "{case}");
        }
    }
}

/// The overflow menu draws the same glyphs for a collapsed item given them as
/// SVG documents as for one given icons, at rest and under the pointer.
fn an_overflow_menu_draws_documents_as_it_does_icons() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut draw = |glyphs: fn(BreadcrumbItem) -> BreadcrumbItem| {
        let spec = Spec::new()
            .fill_window(true)
            .viewport(400., 240.)
            .reduce_motion(true);
        harness
            .session(
                spec,
                move |_, _| {
                    Breadcrumb::new("trail")
                        .max_displayed_items(3)
                        .overflow_index(1)
                        .item(BreadcrumbItem::new("home", "Home"))
                        .item(glyphs(BreadcrumbItem::new("files", "Files")))
                        .item(BreadcrumbItem::new("reports", "Reports"))
                        .item(BreadcrumbItem::new("year", "2026"))
                },
                |session| {
                    session.click(&Target::element(breadcrumb::part::OVERFLOW))?;
                    let glyph = Target::within("files", menu::part::ICON);
                    let rest = session.capture_of(&glyph)?.image;
                    session.hover(&Target::element("files"))?;
                    Ok((rest, session.capture_of(&glyph)?.image))
                },
            )
            .expect("the menu captures")
    };
    let documents = draw(|item| {
        item.icon_svg(bytes(IconName::Save))
            .hover_icon_svg(bytes(IconName::Delete))
    });
    let icons = draw(|item| {
        item.icon(from_path(IconName::Save))
            .hover_icon(from_path(IconName::Delete))
    });
    assert_eq!(documents, icons);
    // The same pointer with no other glyph to show: the swap is what differs.
    let one = draw(|item| {
        item.icon_svg(bytes(IconName::Save))
            .hover_icon_svg(bytes(IconName::Save))
    });
    assert_eq!(documents.0, one.0);
    assert_ne!(documents.1, one.1);
    // The current page and a disabled item keep their icon.
    let two: fn(BreadcrumbItem) -> BreadcrumbItem = |item| {
        item.icon_svg(bytes(IconName::Save))
            .hover_icon_svg(bytes(IconName::Delete))
            .current(true)
    };
    let one: fn(BreadcrumbItem) -> BreadcrumbItem = |item| {
        item.icon_svg(bytes(IconName::Save))
            .hover_icon_svg(bytes(IconName::Save))
            .current(true)
    };
    assert_eq!(draw(two), draw(one), "current");
    let two: fn(BreadcrumbItem) -> BreadcrumbItem = |item| {
        item.icon_svg(bytes(IconName::Save))
            .hover_icon_svg(bytes(IconName::Delete))
            .disabled(true)
    };
    let one: fn(BreadcrumbItem) -> BreadcrumbItem = |item| {
        item.icon_svg(bytes(IconName::Save))
            .hover_icon_svg(bytes(IconName::Save))
            .disabled(true)
    };
    assert_eq!(draw(two), draw(one), "disabled");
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
        a_breadcrumb_colours_every_shape_that_asks_for_its_colour,
        an_overflow_menu_draws_documents_as_it_does_icons,
    ])
}
