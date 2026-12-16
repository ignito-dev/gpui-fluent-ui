//! What the packed set holds, read back through the public API: every icon
//! inflates to the SVG its name describes, and every way of naming an icon
//! finds the same one.

use std::collections::BTreeSet;

use fluent_icons::{FluentIcon, IconSize, IconStyle, IconVariant, UPSTREAM_VERSION};

/// The width the root `<svg>` element states.
fn stated_width(svg: &str) -> Option<u16> {
    let root = &svg[svg.find("<svg")?..];
    let root = &root[..root.find('>')?];
    let value = root.split(" width=\"").nth(1)?;
    value[..value.find('"')?].parse().ok()
}

/// The files whose root element states a size one pixel larger than the one
/// in their name, as upstream publishes them. They draw on the named grid.
const STATED_ONE_LARGER: [FluentIcon; 5] = [
    FluentIcon::COMMENT_EDIT_16_FILLED,
    FluentIcon::COMMENT_EDIT_16_REGULAR,
    FluentIcon::MAIL_REWIND_24_FILLED,
    FluentIcon::MAIL_REWIND_24_REGULAR,
    FluentIcon::TEXT_NUMBER_FORMAT_24_FILLED_KO,
];

#[test]
fn every_icon_inflates_to_an_svg_of_its_size() {
    for &icon in FluentIcon::ALL {
        let edge = icon.size().edge();
        let expected = if STATED_ONE_LARGER.contains(&icon) {
            edge + 1
        } else {
            edge
        };
        let bytes = icon.svg();
        let svg = std::str::from_utf8(&bytes).unwrap_or_else(|error| panic!("{icon:?}: {error}"));
        assert!(svg.starts_with("<svg"), "{icon:?} is not an SVG document");
        assert!(svg.trim_end().ends_with("</svg>"), "{icon:?} is cut short");
        assert_eq!(
            stated_width(svg),
            Some(expected),
            "{icon:?} states another size"
        );
    }
}

#[test]
fn the_set_is_the_whole_package() {
    assert_eq!(UPSTREAM_VERSION, "1.1.348");
    // `fileCount` 22,146 in the registry, less `package.json`, `README.md`
    // and `CHANGELOG.md`.
    assert_eq!(FluentIcon::ALL.len(), 22_143);
    let names: BTreeSet<&str> = FluentIcon::ALL.iter().map(|icon| icon.name()).collect();
    assert_eq!(names.len(), 3_038);
    let sizes: BTreeSet<IconSize> = FluentIcon::ALL.iter().map(|icon| icon.size()).collect();
    assert_eq!(sizes.len(), IconSize::ALL.len(), "a size no icon has");
    let styles: BTreeSet<IconStyle> = FluentIcon::ALL.iter().map(|icon| icon.style()).collect();
    assert_eq!(styles.len(), IconStyle::ALL.len(), "a style no icon has");
}

#[test]
fn an_icon_is_found_again_by_every_name_it_has() {
    let mut paths = BTreeSet::new();
    let mut consts = BTreeSet::new();
    for &icon in FluentIcon::ALL {
        let path = icon.upstream_path();
        assert_eq!(FluentIcon::from_upstream_path(&path), Some(icon), "{path}");
        assert_eq!(
            icon.with_size(icon.size()),
            Some(icon),
            "{icon:?} by its size"
        );
        assert_eq!(
            icon.with_style(icon.style()),
            Some(icon),
            "{icon:?} by its style"
        );
        assert_eq!(
            icon.with_variant(icon.variant()),
            Some(icon),
            "{icon:?} by its variant"
        );
        if icon.variant().is_none() {
            assert_eq!(
                FluentIcon::find(icon.name(), icon.size(), icon.style()),
                Some(icon)
            );
        }
        assert!(paths.insert(path));
        assert!(consts.insert(icon.const_name()));
    }
}

#[test]
fn a_constant_is_named_after_its_file() {
    let team = FluentIcon::PEOPLE_TEAM_20_REGULAR;
    assert_eq!(team.upstream_path(), "people_team_20_regular.svg");
    assert_eq!(team.const_name(), "PEOPLE_TEAM_20_REGULAR");
    assert_eq!(format!("{team:?}"), "FluentIcon::PEOPLE_TEAM_20_REGULAR");
    assert_eq!(team.name(), "people_team");
    assert_eq!(team.variant(), None);

    let bulgarian = FluentIcon::TEXT_BOLD_16_REGULAR_BG;
    assert_eq!(bulgarian.upstream_path(), "bg/text_bold_16_regular.svg");
    assert_eq!(bulgarian.variant(), Some(IconVariant::Bg));
    assert_eq!(
        bulgarian.with_variant(None),
        Some(FluentIcon::TEXT_BOLD_16_REGULAR)
    );

    let cyrillic = FluentIcon::TEXT_BOLD_16_FILLED_SR_CYRL;
    assert_eq!(cyrillic.upstream_path(), "sr-cyrl/text_bold_16_filled.svg");
    let rtl = FluentIcon::TEXT_NUMBER_LIST_ROTATE_270_20_FILLED_RTL;
    assert_eq!(
        rtl.upstream_path(),
        "RTL/text_number_list_rotate_270_20_filled.svg"
    );
}

#[test]
fn what_fluent_does_not_draw_is_not_found() {
    assert_eq!(
        FluentIcon::find("people_team", IconSize::Size10, IconStyle::Regular),
        None
    );
    assert_eq!(
        FluentIcon::find("no_such_icon", IconSize::Size20, IconStyle::Regular),
        None
    );
    for path in [
        "",
        "people_team_20_regular",
        "people_team_21_regular.svg",
        "people_team_20_bold.svg",
        "xx/people_team_20_regular.svg",
        "bg/people_team_20_regular.svg",
        "../people_team_20_regular.svg",
        "people_team_99999999_regular.svg",
    ] {
        assert_eq!(FluentIcon::from_upstream_path(path), None, "{path:?}");
    }
}

#[test]
fn the_colour_style_keeps_its_colours() {
    let svg = String::from_utf8(FluentIcon::ADD_CIRCLE_16_COLOR.svg()).unwrap();
    assert!(svg.contains("linearGradient"));
    let plain = String::from_utf8(FluentIcon::ADD_20_REGULAR.svg()).unwrap();
    assert!(!plain.contains("fill=\"#"));
}
