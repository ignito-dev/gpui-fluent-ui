//! UI integration tests for [`fluent_components::Text`].

mod common;

use common::{announced, bounds_of, mount, on, reference};
use fluent_components::text::{TextAlignment, TextSize, TextWeight};
use fluent_components::{
    Button, DataGrid, DataGridCell, DataGridColumn, DataGridSelectionAppearance,
    DataGridSelectionMode, DataGridState, Text, TextRole, TextTone,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::LayoutDirection;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Bounds, Hsla, IntoElement as _, ParentElement as _, Pixels, Role, Size,
    Styled as _, TestAppContext, TextAlign, canvas, div, px, size,
};

/// The string the reference measures every width with.
const SAMPLE: &str = "Hamburgefonstiv 0123456789";

/// The paragraph the reference sets in a column.
const PARAGRAPH: &str = "The quick brown fox jumps over the lazy dog and keeps going for a while.";

/// A window wide enough for the display preset, which is 1002px.
const WIDE_WINDOW: Size<Pixels> = size(px(1200.), px(480.));

const PRESETS: [(TextRole, &str); 17] = [
    (TextRole::Caption2, "caption-2"),
    (TextRole::Caption2Strong, "caption-2-strong"),
    (TextRole::Caption1, "caption-1"),
    (TextRole::Caption1Strong, "caption-1-strong"),
    (TextRole::Caption1Stronger, "caption-1-stronger"),
    (TextRole::Body1, "body-1"),
    (TextRole::Body1Strong, "body-1-strong"),
    (TextRole::Body1Stronger, "body-1-stronger"),
    (TextRole::Body2, "body-2"),
    (TextRole::Subtitle2, "subtitle-2"),
    (TextRole::Subtitle2Stronger, "subtitle-2-stronger"),
    (TextRole::Subtitle1, "subtitle-1"),
    (TextRole::Title3, "title-3"),
    (TextRole::Title2, "title-2"),
    (TextRole::Title1, "title-1"),
    (TextRole::LargeTitle, "large-title"),
    (TextRole::Display, "display"),
];

const SIZES: [(TextSize, &str); 10] = [
    (TextSize::Size100, "100"),
    (TextSize::Size200, "200"),
    (TextSize::Size300, "300"),
    (TextSize::Size400, "400"),
    (TextSize::Size500, "500"),
    (TextSize::Size600, "600"),
    (TextSize::Size700, "700"),
    (TextSize::Size800, "800"),
    (TextSize::Size900, "900"),
    (TextSize::Size1000, "1000"),
];

const WEIGHTS: [(TextWeight, &str); 4] = [
    (TextWeight::Regular, "regular"),
    (TextWeight::Medium, "medium"),
    (TextWeight::Semibold, "semibold"),
    (TextWeight::Bold, "bold"),
];

/// Mounts one text, `"text"`.
fn mount_text(cx: &mut TestAppContext, build: impl Fn() -> Text + 'static) -> AnyWindowHandle {
    mount(cx, WIDE_WINDOW, move |_, _| {
        vec![build().with_id("text").into_any_element()]
    })
}

/// The box of the text `build` makes.
fn text_bounds(cx: &mut TestAppContext, build: impl Fn() -> Text + 'static) -> Bounds<Pixels> {
    let window = mount_text(cx, build);
    on(cx, window, |window, _| bounds_of(window, "text"))
}

// The headless window these tests run in does not shape text with the
// bundled faces, so a width here is not the reference's. Widths are compared
// where the real text system runs: `cargo test -p fluent-gallery --test
// reference -- /text/`. What these tests hold is the line each text is set on.

#[gpui_kit::test]
fn each_preset_is_set_on_the_line_the_reference_measured(cx: &mut TestAppContext) {
    for (role, name) in PRESETS {
        let name = format!("text/preset-block/{name}");
        let expected = reference().case(&name).rendered();
        let bounds = text_bounds(cx, move || Text::new(SAMPLE).with_role(role));

        assert_eq!(bounds.size.height, expected.height, "`{name}` height");
    }
}

// `size` sets the font size and the line height that goes with it.
#[gpui_kit::test]
fn a_font_size_sets_the_size_and_its_line(cx: &mut TestAppContext) {
    for (font_size, name) in SIZES {
        let name = format!("text/size/{name}");
        let case = reference().case(&name);
        let bounds = text_bounds(cx, move || Text::new(SAMPLE).with_font_size(font_size));

        assert_eq!(
            bounds.size.height,
            case.length("lineHeight"),
            "`{name}` line"
        );
    }
}

// A font size replaces the preset's size and line, whatever the preset.
#[gpui_kit::test]
fn a_font_size_overrides_the_presets(cx: &mut TestAppContext) {
    let sized = text_bounds(cx, || {
        Text::new(SAMPLE)
            .with_role(TextRole::Title3)
            .with_font_size(TextSize::Size300)
    });

    assert_eq!(
        sized.size.height,
        reference().case("text/size/300").length("lineHeight")
    );
}

#[gpui_kit::test]
fn a_weight_does_not_change_the_line(cx: &mut TestAppContext) {
    for (weight, name) in WEIGHTS {
        let name = format!("text/weight/{name}");
        let case = reference().case(&name);
        let bounds = text_bounds(cx, move || Text::new(SAMPLE).with_weight(weight));

        assert_eq!(
            bounds.size.height,
            case.length("lineHeight"),
            "`{name}` line"
        );
    }
}

// The weights are the theme's, so a theme whose family lacks a face still
// names one it has.
#[gpui_kit::test]
fn sizes_and_weights_are_the_themes(cx: &mut TestAppContext) {
    let _: &'static [TextSize] = TextSize::ALL;
    let _: &'static [TextWeight] = TextWeight::ALL;

    cx.update(fluent_components::init);
    cx.update(|cx| {
        let theme = cx.fluent();
        assert_eq!(
            TextWeight::Regular.font_weight(theme),
            theme.font_weight.regular
        );
        assert_eq!(
            TextWeight::Medium.font_weight(theme),
            theme.font_weight.medium
        );
        assert_eq!(
            TextWeight::Semibold.font_weight(theme),
            theme.font_weight.semibold
        );
        assert_eq!(TextWeight::Bold.font_weight(theme), theme.font_weight.bold);
        assert_eq!(TextSize::Size300.font_size(theme), theme.font_size.base_300);
        assert_eq!(
            TextSize::Size300.line_height(theme),
            theme.line_height.base_300
        );
        assert_eq!(
            TextSize::Size1000.font_size(theme),
            theme.font_size.hero_1000
        );
        assert_eq!(
            TextSize::Size1000.line_height(theme),
            theme.line_height.hero_1000
        );
    });
}

#[gpui_kit::test]
fn a_paragraph_wraps_in_its_column(cx: &mut TestAppContext) {
    let expected = reference().case("text/align/start").rendered();
    let bounds = text_bounds(cx, || Text::new(PARAGRAPH).w(px(320.)));

    assert_eq!(bounds.size, expected);
}

// Alignment moves the lines in the box. The box is the column either way.
#[gpui_kit::test]
fn alignment_leaves_the_box_alone(cx: &mut TestAppContext) {
    let start = text_bounds(cx, || Text::new(PARAGRAPH).w(px(320.)));
    for alignment in [
        TextAlignment::Center,
        TextAlignment::End,
        TextAlignment::Justify,
    ] {
        let aligned = text_bounds(cx, move || {
            Text::new(PARAGRAPH).w(px(320.)).with_alignment(alignment)
        });
        assert_eq!(aligned.size, start.size, "{alignment:?}");
    }
}

#[gpui_kit::test]
fn a_text_told_not_to_wrap_stays_on_one_line_in_its_column(cx: &mut TestAppContext) {
    let expected = reference().case("text/wrap/off").rendered();
    let bounds = text_bounds(cx, || Text::new(PARAGRAPH).w(px(320.)).wrap(false));

    assert_eq!(bounds.size, expected);
}

#[gpui_kit::test]
fn a_truncated_text_stays_on_one_line_in_its_column(cx: &mut TestAppContext) {
    let expected = reference().case("text/wrap/truncate").rendered();
    let bounds = text_bounds(cx, || Text::new(PARAGRAPH).w(px(320.)).truncate());

    assert_eq!(bounds.size, expected);
}

// Text is content: a label whose value is its words, which is where the
// platforms read a label's text from.
#[gpui_kit::test]
fn text_is_a_label_whose_value_is_its_words(cx: &mut TestAppContext) {
    let window = mount_text(cx, || Text::new(SAMPLE));

    on(cx, window, |window, _| {
        let text = window.find("text");
        assert_eq!(text.role(), Some(Role::Label));
        assert_eq!(text.value(), Some(SAMPLE));
        assert_eq!(text.label(), None);
    });
}

/// The label and heading nodes of the tree a screen reader was sent: each
/// one's role, its words and its level, sorted (the dump is keyed by node
/// id, so it has no reading order to keep).
fn spoken(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<(String, String, Option<u64>)> {
    let mut spoken: Vec<_> = announced(cx, window)
        .into_iter()
        .filter_map(|(_, aria)| {
            let role = aria["role"].as_str()?.to_string();
            let words = match role.as_str() {
                "Label" => aria["value"].as_str()?,
                "Heading" => aria["label"].as_str()?,
                _ => return None,
            };
            Some((role, words.to_string(), aria["level"].as_u64()))
        })
        .collect();
    spoken.sort();
    spoken
}

/// The words of every label in the tree, sorted.
fn labels(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    spoken(cx, window)
        .into_iter()
        .filter(|(role, _, _)| role == "Label")
        .map(|(_, words, _)| words)
        .collect()
}

// A text given no id is in the tree all the same.
#[gpui_kit::test]
fn text_with_no_id_reaches_the_tree(cx: &mut TestAppContext) {
    let window = mount(cx, WIDE_WINDOW, |_, _| {
        vec![
            Text::new("First").into_any_element(),
            Text::new("Second").secondary().into_any_element(),
        ]
    });

    assert_eq!(labels(cx, window), ["First", "Second"]);
}

// One line of code that makes many texts under one parent, some of them the
// same words: every one is a node, where GPUI would panic on a shared id
// (this test runs with debug assertions on) or drop all but the first.
#[gpui_kit::test]
fn texts_made_by_one_line_under_one_parent_are_each_a_node(cx: &mut TestAppContext) {
    let window = mount(cx, WIDE_WINDOW, |_, _| {
        ["Open", "Open", "Closed", "Open"]
            .into_iter()
            .map(|status| Text::new(status).into_any_element())
            .collect()
    });

    assert_eq!(labels(cx, window), ["Closed", "Open", "Open", "Open"]);
}

// The ids are the same from one frame to the next: nothing in them counts
// frames, so a screen reader is not told every text left and came back.
#[gpui_kit::test]
fn a_text_keeps_its_node_from_frame_to_frame(cx: &mut TestAppContext) {
    let window = mount(cx, WIDE_WINDOW, |_, _| {
        ["Open", "Open", "Closed"]
            .into_iter()
            .map(|status| Text::new(status).into_any_element())
            .chain([Text::new("Alone").into_any_element()])
            .collect()
    });
    let ids = |cx: &mut TestAppContext| -> Vec<(String, String)> {
        gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
        let json = on(cx, window, |window, cx| {
            window.refresh();
            window.render_frame(cx);
            window.debug_a11y_tree_json().expect("a tree was sent")
        });
        let tree: serde_json::Value = serde_json::from_str(&json).expect("the tree is JSON");
        tree["nodes"]
            .as_object()
            .expect("the tree has nodes")
            .values()
            .filter(|node| node["aria"]["role"] == "Label")
            .map(|node| {
                (
                    node["accesskit_id"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    node["aria"]["value"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                )
            })
            .collect()
    };

    let first = ids(cx);
    let second = ids(cx);
    let third = ids(cx);

    assert_eq!(first.len(), 4);
    assert!(first.iter().all(|(id, _)| !id.is_empty()));
    assert_eq!(first, second);
    assert_eq!(second, third);
}

// A text that repeats a control's name is kept out of the tree, and so is a
// text with no words.
#[gpui_kit::test]
fn a_presentational_or_blank_text_makes_no_node(cx: &mut TestAppContext) {
    let window = mount(cx, WIDE_WINDOW, |_, _| {
        vec![
            Text::new("Named elsewhere")
                .presentational(true)
                .into_any_element(),
            Text::new("Named elsewhere, with an id")
                .with_id("named")
                .presentational(true)
                .into_any_element(),
            Text::new("   ").into_any_element(),
            Text::empty().child("Composed").into_any_element(),
            Text::new("Read").into_any_element(),
        ]
    });

    assert_eq!(labels(cx, window), ["Read"]);
    on(cx, window, |window, _| {
        assert_eq!(window.find("named").role(), None);
    });
}

// A heading is named by its words and gives its level as AccessKit counts
// it, from 0.
#[gpui_kit::test]
fn a_heading_is_named_by_its_words_and_gives_its_level(cx: &mut TestAppContext) {
    let window = mount(cx, WIDE_WINDOW, |_, _| {
        vec![
            Text::new("Settings")
                .with_heading_level(1)
                .with_role(TextRole::Title1)
                .into_any_element(),
            Text::new("Privacy")
                .with_heading_level(2)
                .with_id("privacy")
                .into_any_element(),
            Text::new("Out of range")
                .with_heading_level(9)
                .into_any_element(),
        ]
    });

    assert_eq!(
        spoken(cx, window),
        [
            ("Heading".to_string(), "Out of range".to_string(), Some(5)),
            ("Heading".to_string(), "Privacy".to_string(), Some(1)),
            ("Heading".to_string(), "Settings".to_string(), Some(0)),
        ]
    );
    on(cx, window, |window, _| {
        let heading = window.find("privacy");
        assert_eq!(heading.role(), Some(Role::Heading));
        assert_eq!(heading.label(), Some("Privacy"));
    });
    assert_eq!(
        Text::new("x").with_heading_level(2).heading_level(),
        Some(2)
    );
    assert_eq!(Text::new("x").heading_level(), None);
}

// A button with a name is its name: the text drawn in it is not read again.
// A button with none is named by the text it holds, which stays in the tree
// for AccessKit to read the name from.
#[gpui_kit::test]
fn text_in_a_named_button_is_not_read_twice(cx: &mut TestAppContext) {
    let window = mount(cx, WIDE_WINDOW, |_, _| {
        vec![
            Button::new("labelled").label("Save").into_any_element(),
            Button::new("named")
                .accessibility_label("Save a copy")
                .child(Text::new("Copy"))
                .into_any_element(),
            Button::new("unnamed")
                .child(Text::new("Held"))
                .into_any_element(),
        ]
    });

    assert_eq!(labels(cx, window), ["Held"]);
    on(cx, window, |window, _| {
        assert_eq!(window.find("labelled").label(), Some("Save"));
        assert_eq!(window.find("named").label(), Some("Save a copy"));
        assert_eq!(window.find("unnamed").label(), None);
    });
}

#[test]
fn builders_change_what_the_readers_say() {
    let plain = Text::new(SAMPLE);
    assert_eq!(plain.role(), TextRole::Body1);
    assert_eq!(plain.font_size(), None);
    assert_eq!(plain.weight(), None);
    assert_eq!(plain.alignment(), TextAlignment::Start);
    assert!(plain.is_wrapped());

    let built = Text::new(SAMPLE)
        .with_role(TextRole::Title3)
        .with_font_size(TextSize::Size500)
        .with_weight(TextWeight::Bold)
        .with_alignment(TextAlignment::End)
        .with_tone(TextTone::Secondary)
        .wrap(false);
    assert_eq!(built.role(), TextRole::Title3);
    assert_eq!(built.font_size(), Some(TextSize::Size500));
    assert_eq!(built.weight(), Some(TextWeight::Bold));
    assert_eq!(built.alignment(), TextAlignment::End);
    assert!(!built.is_wrapped());
}

#[gpui_kit::test]
fn rtl_flips_start_and_end_text_alignment(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    let align_for = |cx: &mut TestAppContext, alignment: TextAlignment| -> TextAlign {
        let seen = Rc::new(Cell::new(TextAlign::Center));
        let probe = seen.clone();
        let window = mount(cx, WIDE_WINDOW, move |_, _| {
            let probe = probe.clone();
            vec![
                Text::empty()
                    .w(px(200.))
                    .with_alignment(alignment)
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |_, _, window, _| probe.set(window.text_style().text_align),
                        )
                        .size(px(10.)),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, window, |_, _| seen.get())
    };

    assert_eq!(align_for(cx, TextAlignment::Start), TextAlign::Left);
    assert_eq!(align_for(cx, TextAlignment::End), TextAlign::Right);
    assert_eq!(align_for(cx, TextAlignment::Center), TextAlign::Center);

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    assert_eq!(align_for(cx, TextAlignment::Start), TextAlign::Right);
    assert_eq!(align_for(cx, TextAlignment::Justify), TextAlign::Right);
    assert_eq!(align_for(cx, TextAlignment::End), TextAlign::Left);
    assert_eq!(align_for(cx, TextAlignment::Center), TextAlign::Center);
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn text_in_centered_container_agrees_in_ltr_and_rtl(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    let align_in_centered =
        |cx: &mut TestAppContext, explicit: Option<TextAlignment>| -> TextAlign {
            let seen = Rc::new(Cell::new(TextAlign::Left));
            let probe = seen.clone();
            let window = mount(cx, WIDE_WINDOW, move |_, _| {
                let probe = probe.clone();
                let mut text = Text::empty().w(px(200.)).child(
                    canvas(
                        |_, _, _| (),
                        move |_, _, window, _| probe.set(window.text_style().text_align),
                    )
                    .size(px(10.)),
                );
                if let Some(alignment) = explicit {
                    text = text.with_alignment(alignment);
                }
                vec![
                    gpui_kit::div()
                        .w(px(200.))
                        .text_center()
                        .child(text)
                        .into_any_element(),
                ]
            });
            on(cx, window, |_, _| seen.get())
        };

    // Unset alignment inherits Center in both LTR and RTL.
    assert_eq!(align_in_centered(cx, None), TextAlign::Center);
    // Explicit Start overrides the centered container in LTR.
    assert_eq!(
        align_in_centered(cx, Some(TextAlignment::Start)),
        TextAlign::Left
    );

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    assert_eq!(
        align_in_centered(cx, None),
        TextAlign::Center,
        "unset Text inside a centered container should stay centered in RTL"
    );
    assert_eq!(
        align_in_centered(cx, Some(TextAlignment::Start)),
        TextAlign::Right,
        "explicit Start alignment should override a centered container in RTL"
    );

    // Unset Text in a plain (non-centered) container still aligns to the
    // reading start (Right) in RTL.
    let plain_seen = Rc::new(Cell::new(TextAlign::Left));
    let probe = plain_seen.clone();
    let window = mount(cx, WIDE_WINDOW, move |_, _| {
        let probe = probe.clone();
        vec![
            Text::empty()
                .w(px(200.))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |_, _, window, _| probe.set(window.text_style().text_align),
                    )
                    .size(px(10.)),
                )
                .into_any_element(),
        ]
    });
    assert_eq!(
        on(cx, window, |_, _| plain_seen.get()),
        TextAlign::Right,
        "unset Text in a plain container should right-align in RTL"
    );

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

// A selected row in high contrast is the highlight, and its own foreground is
// what writes on it. Secondary and tertiary tones would otherwise be the
// quieter neutral foregrounds, which vanish there; an explicit colour still
// wins.
#[gpui_kit::test]
fn high_contrast_secondary_text_in_a_selected_row_takes_the_row_foreground(
    cx: &mut TestAppContext,
) {
    use std::{cell::Cell, rc::Rc};

    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let secondary = Rc::new(Cell::new(None));
    let tertiary = Rc::new(Cell::new(None));
    let explicit = Rc::new(Cell::new(None));
    let window = mount(cx, WIDE_WINDOW, {
        let (secondary, tertiary, explicit) =
            (secondary.clone(), tertiary.clone(), explicit.clone());
        move |window, cx| {
            let state = window.use_keyed_state("grid-state", cx, |_, cx| DataGridState::new(cx));
            let (secondary, tertiary, explicit) =
                (secondary.clone(), tertiary.clone(), explicit.clone());
            vec![
                DataGrid::new("grid", &state)
                    .column(DataGridColumn::new("owner", "Owner"))
                    .row_count(1)
                    .selected_rows([0])
                    .with_selection_mode(DataGridSelectionMode::Multiselect)
                    .with_selection_appearance(DataGridSelectionAppearance::Neutral)
                    .cell(move |_: DataGridCell, _, cx| {
                        let (secondary, tertiary, explicit) =
                            (secondary.clone(), tertiary.clone(), explicit.clone());
                        let probe = move |seen: Rc<Cell<Option<Hsla>>>| {
                            canvas(
                                |_, _, _| (),
                                move |_, _, window, _| seen.set(Some(window.text_style().color)),
                            )
                            .size(px(1.))
                        };
                        let chosen = cx.fluent().colors.brand_foreground_link;
                        div()
                            .flex()
                            .child(Text::new("Owner 0").secondary().child(probe(secondary)))
                            .child(Text::new("Owner 1").tertiary().child(probe(tertiary)))
                            .child(
                                Text::new("Owner 2")
                                    .secondary()
                                    .with_color(chosen)
                                    .child(probe(explicit)),
                            )
                            .into_any_element()
                    })
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |_, cx| {
        let theme = cx.fluent();
        assert_eq!(
            secondary.get(),
            Some(theme.colors.neutral_foreground_1_hover),
            "a secondary tone follows the selected row's foreground"
        );
        assert_ne!(
            secondary.get(),
            Some(theme.colors.neutral_foreground_2),
            "not the quiet secondary foreground"
        );
        assert_eq!(
            tertiary.get(),
            Some(theme.colors.neutral_foreground_1_hover),
            "a tertiary tone follows the selected row's foreground"
        );
        assert_ne!(
            tertiary.get(),
            Some(theme.colors.neutral_foreground_3),
            "not the quiet tertiary foreground"
        );
        assert_eq!(
            explicit.get(),
            Some(theme.colors.brand_foreground_link),
            "an explicit colour still wins"
        );
        assert_eq!(
            TextTone::Secondary.color(theme),
            theme.colors.neutral_foreground_2,
            "the secondary tone's own colour is unchanged"
        );
        assert_eq!(
            TextTone::Tertiary.color(theme),
            theme.colors.neutral_foreground_3,
            "the tertiary tone's own colour is unchanged"
        );
    });

    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}
