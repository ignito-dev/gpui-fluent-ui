//! UI integration tests for [`fluent_components::Label`].

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::label::part;
use fluent_components::{FluentSize, Label, LabelWeight, Sizable as _};
use gpui_kit::base::LayoutDirection;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, IntoElement as _, TestAppContext};

const SIZES: [(FluentSize, &str); 3] = [
    (FluentSize::Small, "small"),
    (FluentSize::Medium, "medium"),
    (FluentSize::Large, "large"),
];

fn mount_label(cx: &mut TestAppContext, build: impl Fn() -> Label + 'static) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![build().into_any_element()]
    })
}

// A label is set on its line: as tall as the line height the reference
// records for its size.
#[gpui_kit::test]
fn a_label_is_as_tall_as_its_line(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        let line = reference()
            .case(&format!("label/{name}/regular/plain/rest"))
            .length("lineHeight");
        let window = mount_label(cx, move || {
            Label::new("Label").with_id("label").with_size(size)
        });
        on(cx, window, |window, _| {
            assert_eq!(bounds_of(window, "label").size.height, line, "{name}");
        });
    }
}

#[gpui_kit::test]
fn the_required_marker_is_drawn_only_when_asked_for(cx: &mut TestAppContext) {
    let plain = mount_label(cx, || Label::new("Label").with_id("label"));
    on(cx, plain, |window, _| {
        assert!(window.try_find(part::REQUIRED).is_none());
    });

    let required = mount_label(cx, || Label::new("Label").with_id("label").required(true));
    on(cx, required, |window, _| {
        let label = bounds_of(window, "label");
        let marker = bounds_of(window, part::REQUIRED);
        // After the text, inside the label, on the same line.
        assert!(marker.origin.x > label.origin.x);
        assert!(
            marker.origin.x + marker.size.width
                <= label.origin.x + label.size.width + gpui_kit::px(1.)
        );
        assert_eq!(marker.origin.y, label.origin.y);
        assert_eq!(marker.size.height, label.size.height);
    });
}

// The marker makes the label wider by its own box, not more.
#[gpui_kit::test]
fn the_marker_widens_the_label_by_its_box(cx: &mut TestAppContext) {
    let plain = mount_label(cx, || Label::new("Label").with_id("label"));
    let plain_width = on(cx, plain, |window, _| bounds_of(window, "label").size.width);
    let required = mount_label(cx, || Label::new("Label").with_id("label").required(true));
    let (width, marker) = on(cx, required, |window, _| {
        (
            bounds_of(window, "label").size.width,
            bounds_of(window, part::REQUIRED).size.width,
        )
    });
    assert!(width > plain_width);
    assert!(width <= plain_width + marker);
}

// A label is not in the accessibility tree: its text is the name of the
// control it labels, which that control carries.
#[gpui_kit::test]
fn a_label_has_no_accessibility_role(cx: &mut TestAppContext) {
    let window = mount_label(cx, || Label::new("Label").with_id("label").required(true));
    on(cx, window, |window, _| {
        assert_eq!(window.find("label").role(), None);
        assert_eq!(window.find(part::REQUIRED).role(), None);
    });
}

#[test]
fn builders_change_what_the_readers_say() {
    let plain = Label::new("Name").with_id("label");
    assert_eq!(plain.text().as_ref(), "Name");
    assert_eq!(plain.size(), None);
    assert_eq!(plain.weight(), LabelWeight::Regular);
    assert!(!plain.is_required());
    assert!(!plain.is_disabled());

    let built = Label::new("Name")
        .with_id("label")
        .large()
        .with_weight(LabelWeight::Semibold)
        .required(true)
        .disabled(true);
    assert_eq!(built.size(), Some(FluentSize::Large));
    assert_eq!(built.weight(), LabelWeight::Semibold);
    assert!(built.is_required());
    assert!(built.is_disabled());
}

#[gpui_kit::test]
fn rtl_places_required_marker_at_the_left_edge(cx: &mut TestAppContext) {
    let window = mount_label(cx, || {
        Label::new("Username").with_id("label").required(true)
    });

    on(cx, window, |window, _| {
        let label = bounds_of(window, "label");
        let marker = bounds_of(window, part::REQUIRED);
        assert!(marker.center().x > label.center().x);
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let label = bounds_of(window, "label");
        let marker = bounds_of(window, part::REQUIRED);
        assert!(
            marker.center().x < label.center().x,
            "required marker should sit on the left edge in RTL: label={label:?}, marker={marker:?}"
        );
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}
