//! Live examples and their source code.
//!
//! Keep each example in a top-level `pub fn` and call it with
//! [`example!`](crate::example). Show code reads that function and its local
//! helpers from the module's `SOURCE`. Write doc comments for the reader
//! copying the example into an application.
//!
//! Use `Window::use_keyed_state` for values that must survive a redraw,
//! Fluent layout helpers for spacing, and [`pictures`] for sample photographs.

pub mod accordion;
pub mod autosuggestbox;
pub mod avatar;
pub mod avatargroup;
pub mod badge;
pub mod breadcrumb;
pub mod button;
pub mod calendar;
pub mod card;
pub mod carousel;
pub mod charts;
pub mod checkbox;
pub mod colorpicker;
pub mod combobox;
pub mod commandpalette;
pub mod compoundbutton;
pub mod contextmenu;
pub mod counterbadge;
pub mod datagrid;
pub mod datepicker;
pub mod dialog;
pub mod divider;
pub mod dock;
pub mod documenttabs;
pub mod drawer;
pub mod dropdown;
pub mod editor;
pub mod emptystate;
pub mod field;
pub mod findbar;
pub mod fontpicker;
pub mod foundations;
pub mod image;
pub mod infolabel;
pub mod input;
pub mod keycap;
pub mod label;
pub mod link;
pub mod list;
pub mod menu;
pub mod menubar;
pub mod menubutton;
pub mod messagebar;
pub mod nav;
pub mod overflow;
pub mod persona;
pub mod pictures;
pub mod popover;
pub mod presencebadge;
pub mod progressbar;
pub mod radio;
pub mod rating;
pub mod searchbox;
pub mod select;
pub mod settingscard;
pub mod skeleton;
pub mod slider;
pub mod spinbutton;
pub mod spinner;
pub mod splitbutton;
pub mod splitter;
pub mod statusbar;
pub mod swatchpicker;
pub mod switch;
pub mod table;
pub mod tablist;
pub mod tag;
pub mod tagpicker;
pub mod teachingpopover;
pub mod text;
pub mod textarea;
pub mod timepicker;
pub mod toast;
pub mod toolbar;
pub mod tooltip;
pub mod tree;
pub mod virtual_list;

#[cfg(test)]
mod tests {
    use crate::specimen::excerpt;

    /// Every file of examples, by name.
    const FILES: &[(&str, &str)] = &[
        ("accordion", super::accordion::SOURCE),
        ("autosuggestbox", super::autosuggestbox::SOURCE),
        ("avatar", super::avatar::SOURCE),
        ("avatargroup", super::avatargroup::SOURCE),
        ("badge", super::badge::SOURCE),
        ("breadcrumb", super::breadcrumb::SOURCE),
        ("button", super::button::SOURCE),
        ("calendar", super::calendar::SOURCE),
        ("card", super::card::SOURCE),
        ("carousel", super::carousel::SOURCE),
        ("charts", super::charts::SOURCE),
        ("checkbox", super::checkbox::SOURCE),
        ("colorpicker", super::colorpicker::SOURCE),
        ("combobox", super::combobox::SOURCE),
        ("commandpalette", super::commandpalette::SOURCE),
        ("compoundbutton", super::compoundbutton::SOURCE),
        ("contextmenu", super::contextmenu::SOURCE),
        ("counterbadge", super::counterbadge::SOURCE),
        ("datagrid", super::datagrid::SOURCE),
        ("datepicker", super::datepicker::SOURCE),
        ("dialog", super::dialog::SOURCE),
        ("divider", super::divider::SOURCE),
        ("dock", super::dock::SOURCE),
        ("documenttabs", super::documenttabs::SOURCE),
        ("drawer", super::drawer::SOURCE),
        ("dropdown", super::dropdown::SOURCE),
        ("editor", super::editor::SOURCE),
        ("emptystate", super::emptystate::SOURCE),
        ("field", super::field::SOURCE),
        ("findbar", super::findbar::SOURCE),
        ("fontpicker", super::fontpicker::SOURCE),
        ("foundations", super::foundations::SOURCE),
        ("image", super::image::SOURCE),
        ("infolabel", super::infolabel::SOURCE),
        ("input", super::input::SOURCE),
        ("keycap", super::keycap::SOURCE),
        ("label", super::label::SOURCE),
        ("link", super::link::SOURCE),
        ("list", super::list::SOURCE),
        ("menu", super::menu::SOURCE),
        ("menubar", super::menubar::SOURCE),
        ("menubutton", super::menubutton::SOURCE),
        ("messagebar", super::messagebar::SOURCE),
        ("nav", super::nav::SOURCE),
        ("overflow", super::overflow::SOURCE),
        ("persona", super::persona::SOURCE),
        ("popover", super::popover::SOURCE),
        ("presencebadge", super::presencebadge::SOURCE),
        ("progressbar", super::progressbar::SOURCE),
        ("radio", super::radio::SOURCE),
        ("rating", super::rating::SOURCE),
        ("searchbox", super::searchbox::SOURCE),
        ("select", super::select::SOURCE),
        ("settingscard", super::settingscard::SOURCE),
        ("skeleton", super::skeleton::SOURCE),
        ("slider", super::slider::SOURCE),
        ("spinbutton", super::spinbutton::SOURCE),
        ("spinner", super::spinner::SOURCE),
        ("splitbutton", super::splitbutton::SOURCE),
        ("splitter", super::splitter::SOURCE),
        ("statusbar", super::statusbar::SOURCE),
        ("swatchpicker", super::swatchpicker::SOURCE),
        ("switch", super::switch::SOURCE),
        ("table", super::table::SOURCE),
        ("tablist", super::tablist::SOURCE),
        ("tag", super::tag::SOURCE),
        ("tagpicker", super::tagpicker::SOURCE),
        ("teachingpopover", super::teachingpopover::SOURCE),
        ("text", super::text::SOURCE),
        ("textarea", super::textarea::SOURCE),
        ("timepicker", super::timepicker::SOURCE),
        ("toast", super::toast::SOURCE),
        ("toolbar", super::toolbar::SOURCE),
        ("tooltip", super::tooltip::SOURCE),
        ("tree", super::tree::SOURCE),
        ("virtual_list", super::virtual_list::SOURCE),
    ];

    #[test]
    fn every_component_has_an_example_module() {
        use crate::pages::{Group, destinations};
        for page in
            destinations().filter(|page| !matches!(page.group, Group::Home | Group::Foundations))
        {
            let module = page.slug.replace('-', "_");
            assert!(
                FILES.iter().any(|(name, _)| *name == module),
                "missing examples for {}",
                page.slug
            );
        }
    }

    /// The names of the top-level functions of `source`.
    fn functions(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter_map(|line| line.strip_prefix("pub fn "))
            .filter_map(|rest| rest.split(['(', '<']).next())
            .collect()
    }

    #[test]
    fn every_example_is_found_in_its_files_own_text() {
        for (file, source) in FILES {
            let functions = functions(source);
            assert!(!functions.is_empty(), "{file} has no example");
            for function in functions {
                let code = excerpt(source, function)
                    .unwrap_or_else(|| panic!("{file}::{function} is not found"));
                assert!(
                    code.starts_with("/// "),
                    "{file}::{function} needs a usage note"
                );
                assert!(code.contains(&format!("pub fn {function}")), "{file}");
                assert_eq!(
                    code.lines()
                        .filter(|line| line.starts_with("pub fn "))
                        .count(),
                    1,
                    "{file}::{function}"
                );
            }
        }
    }

    #[test]
    fn excerpts_include_local_types_implementations_and_shared_constants() {
        let find = excerpt(super::findbar::SOURCE, "lead").unwrap();
        for definition in [
            "struct Messages {",
            "impl Messages {",
            "impl Render for Messages {",
            "fn search(",
            "const TEXT:",
        ] {
            assert_eq!(find.matches(definition).count(), 1, "{definition}");
        }
        let dock = excerpt(super::dock::SOURCE, "lead").unwrap();
        assert!(dock.contains("impl EventEmitter<PanelEvent> for ProjectPanel {}"));
        let chart = excerpt(super::charts::SOURCE, "donut").unwrap();
        assert!(chart.contains("enum TaskStatus"));
        assert!(chart.contains("const STATUSES:"));
        assert!(!chart.contains("const MONTHS:"));
        let font = excerpt(super::fontpicker::SOURCE, "lead").unwrap();
        assert!(font.contains("pub const FAMILIES:"));
        assert!(!font.contains("pub const SOURCE:"));
        assert!(!font.contains("const STYLES:"));
    }

    #[test]
    fn snippets_ignore_helper_names_in_comments_labels_and_methods() {
        let source = r#"fn helper() {}
/// A helper.
pub fn demo() {
    menu.helper("helper");
}
"#;
        assert!(!excerpt(source, "demo").unwrap().contains("fn helper"));
        assert!(
            !excerpt(super::checkbox::SOURCE, "disabled")
                .unwrap()
                .contains("fn checkbox")
        );
    }

    #[test]
    fn an_excerpt_takes_the_doc_comment_and_stops_at_the_closing_brace() {
        let source =
            "use a;\n\n/// Says hello.\npub fn hello() -> u8 {\n    1\n}\n\npub fn other() {}\n";
        assert_eq!(
            excerpt(source, "hello").as_deref(),
            Some("/// Says hello.\npub fn hello() -> u8 {\n    1\n}")
        );
        assert_eq!(excerpt(source, "hell"), None);
        assert_eq!(excerpt(source, "missing"), None);
    }

    #[test]
    fn excerpts_stop_at_unit_and_tuple_structs_and_skip_gallery_plumbing() {
        let source = r#"pub const SOURCE: &str = include_str!("demo.rs");
struct Marker;
struct DocId(usize);
struct Unused;
impl Example for &Unused {
}
pub fn demo() {
    // SOURCE
    let _ = (Marker, DocId(1));
}
"#;
        let code = excerpt(source, "demo").unwrap();
        assert!(code.ends_with("struct Marker;\n\nstruct DocId(usize);"));
        assert!(!code.contains("Unused"));
        assert!(!code.contains("include_str!"));
    }

    #[test]
    fn an_excerpt_brings_the_private_items_it_uses() {
        let source = "const SIZE: u8 = 2;\n\nconst UNUSED: u8 = 3;\n\n/// Doubles.\nfn double(n: \
                      u8) -> u8 {\n    n * SIZE\n}\n\nfn unused() {}\n\npub fn four() -> u8 \
                      {\n    double(2)\n}\n";
        assert_eq!(
            excerpt(source, "four").as_deref(),
            Some(
                "pub fn four() -> u8 {\n    double(2)\n}\n\n/// Doubles.\nfn double(n: u8) -> u8 \
                 {\n    n * SIZE\n}\n\nconst SIZE: u8 = 2;"
            )
        );
    }
}
