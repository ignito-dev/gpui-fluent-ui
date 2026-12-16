//! The reference reader the component tests share finds a case in whichever
//! file records its component.

mod common;

use common::reference;
use gpui_kit::{point, px, size};

#[test]
fn a_phase_0_case_is_read_from_the_phase_0_manifest() {
    let button = reference().case("button/secondary/medium/rest");
    assert_eq!(button.rendered(), size(px(96.), px(32.)));
    assert_eq!(button.length("minWidth"), px(96.));
    assert_eq!(button.offset(), None);
    // A Phase 0 part records a size and no position.
    let indicator = reference()
        .case("checkbox/unchecked/medium/label-after/rest")
        .part("indicator");
    assert_eq!(indicator.rendered(), size(px(16.), px(16.)));
    assert_eq!(indicator.offset(), None);
}

#[test]
fn a_core_case_is_read_from_its_components_manifest() {
    let switch = reference().case("switch/checked/medium/no-label/rest");
    assert_eq!(switch.rendered(), size(px(56.), px(36.)));
    // A Core part records where it is in the case's box, and takes its
    // style from that manifest's own defaults.
    let thumb = switch.part("thumb");
    assert_eq!(thumb.rendered(), size(px(18.), px(18.)));
    assert_eq!(thumb.offset(), Some(point(px(29.), px(9.))));
    let indicator = switch.part("indicator");
    assert_eq!(indicator.offset(), Some(point(px(8.), px(8.))));
    assert_eq!(indicator.length("borderTopLeftRadius"), px(10000.));
}

#[test]
#[should_panic(expected = "the reference has no component `kanban`")]
fn a_component_the_reference_does_not_have_is_named() {
    reference().case("kanban/default/rest");
}
