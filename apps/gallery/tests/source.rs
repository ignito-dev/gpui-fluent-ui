//! The gallery is laid out with `gpui_fluent_ui::component::layout` and the
//! theme's tokens. This reads the gallery's own source and fails on any
//! hard-coded layout number outside `layout.rs`.
//!
//! Two kinds of files may hold pixel literals, each for a reason:
//!
//! - `layout.rs` holds the named sizes Fluent has no token for (window sizes,
//!   example widths, foundation lanes, upstream demo boxes), each stated once
//!   as a multiple of `BASE_UNIT`.
//! - The component pages listed in [`REFERENCE_FIXTURE_PX`] carry the exact
//!   Fluent UI React Storybook specimen dimensions (stage boxes, popup
//!   viewports, browser-measured control widths) required by `--case` and
//!   `tests/reference/`. Even in those files, no sized Tailwind helper
//!   (`.gap_4()`, `.p_2()`, `.border_1()`, `.w_16()`), `rems(N)`, `Pixels(N)`
//!   or spacing/padding/margin/fits `px(N)` call is allowed, and adding a new
//!   `px(N)` literal fails the test.
//!
//! It also reads the component crate's source and fails on a GPUI pointer
//! look a component resolves on its own (`.hover(`, `group_hover(`,
//! `group_active(`): see [`POINTER_CALLS`].

use std::fs;
use std::path::{Path, PathBuf};

/// Fluent UI React reference-comparison component pages that carry exact
/// Storybook fixture dimensions (`px(N)`), with the exact number of `px(N)`
/// occurrences each file holds.
///
/// Any new `px(N)` in any file — including these — fails the test, and any
/// stale entry whose count drops fails it too so the list shrinks over time.
const REFERENCE_FIXTURE_PX: &[(&str, usize)] = &[
    ("pages/avatargroup.rs", 3),
    ("pages/button.rs", 1),
    ("pages/card.rs", 10),
    ("pages/carousel.rs", 5),
    ("pages/checkbox.rs", 1),
    ("pages/colorpicker.rs", 1),
    ("pages/combobox.rs", 5),
    ("pages/datagrid.rs", 1),
    ("pages/datepicker.rs", 4),
    ("pages/dialog.rs", 2),
    ("pages/drawer.rs", 7),
    ("pages/dropdown.rs", 2),
    ("pages/infolabel.rs", 3),
    ("pages/list.rs", 1),
    ("pages/menu.rs", 19),
    ("pages/menubutton.rs", 1),
    ("pages/overflow.rs", 12),
    ("pages/popover.rs", 4),
    ("pages/splitbutton.rs", 1),
    ("pages/switch.rs", 1),
    ("pages/table.rs", 2),
    ("pages/tablist.rs", 6),
    ("pages/tag.rs", 1),
    ("pages/teachingpopover.rs", 1),
    ("pages/textarea.rs", 3),
    ("pages/toolbar.rs", 1),
    ("pages/tooltip.rs", 2),
    ("pages/tree.rs", 2),
];

/// The GPUI calls that resolve a pointer look on their own, which a
/// component in `crates/fluent-components/src` does not make: what each is
/// replaced with, and the files that keep one, each with its count and its
/// reason.
///
/// GPUI lays out an element's text with the hover it remembered from the
/// last pointer movement and paints its box from a fresh hit test, which a
/// key press turns off, so a `.hover(…)` look splits a control's label from
/// its fill (`docs/adding-a-component.md`, "Hover"). A `group_active(…)`
/// look shows only on an element GPUI gave a hitbox, which `group_active`
/// alone does not give.
const POINTER_CALLS: &[(&str, &str)] = &[
    (
        ".hover(",
        "draw the look from one `pointer::Hover` answer: `Hover::of` or \
         `Hover::of_part`, `hover.track(element)` on the control, and \
         `.hover_on(hovered, …)` or `.when(hovered, …)` on each part",
    ),
    (
        "group_hover(",
        "give the part the control's `pointer::Hover` answer, `is_on()`, \
         and style it with `.when(hovered, …)`",
    ),
    (
        "group_active(",
        "use `pointer::GroupPressStyle::group_pressed`, which gives the part \
         the hitbox GPUI needs to see the press",
    ),
];

/// The `POINTER_CALLS` kept on purpose: file under
/// `crates/fluent-components/src`, call, how many, and why.
const POINTER_CALLS_KEPT: &[(&str, &str, usize, &str)] = &[
    (
        "documenttabs.rs",
        "group_active(",
        1,
        "close button already has `.group(CLOSE_GROUP)` and `.on_mouse_down(...)` \
         for its hitbox, so it avoids `group_pressed`'s redundant no-op `group_hover`",
    ),
    (
        "pointer.rs",
        ".hover(",
        1,
        "`PressStyle::pressed`: a hover style that changes nothing, for the \
         hitbox GPUI records a press on",
    ),
    (
        "pointer.rs",
        "group_hover(",
        1,
        "`GroupPressStyle::group_pressed`: a group hover style that changes \
         nothing, for the hitbox",
    ),
    (
        "pointer.rs",
        "group_active(",
        1,
        "`GroupPressStyle::group_pressed` itself",
    ),
];

/// How many times `code` holds `call`, not as part of a longer name:
/// `.hover(` but not `.hover_on(` or `ctx.hovered(`.
fn count_pointer_calls(code: &str, call: &str) -> usize {
    code.match_indices(call)
        .filter(|(at, _)| {
            call.starts_with('.')
                || !code[..*at]
                    .chars()
                    .next_back()
                    .is_some_and(|before| before.is_alphanumeric() || before == '_')
        })
        .count()
}

/// Every `POINTER_CALLS` call in the component crate's source outside its
/// test modules, less the kept ones.
fn pointer_call_problems() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/fluent-components/src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    files.sort();
    assert!(files.len() > 50, "the component crate's source was found");

    let mut problems = Vec::new();
    let mut counts: Vec<(String, &str, usize, Vec<String>)> = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(&root)
            .expect("the file is under src")
            .to_string_lossy()
            .replace('\\', "/");
        let text = fs::read_to_string(&path).expect("the file can be read");
        let lines: Vec<&str> = text.lines().collect();
        // A test module is skipped to its closing brace: tests drive the
        // pointer with the test window's own `hover`.
        let mut skipping: Option<i64> = None;
        for (index, line) in lines.iter().enumerate() {
            let code = code(line);
            if let Some(depth) = skipping.as_mut() {
                *depth += code.matches('{').count() as i64;
                *depth -= code.matches('}').count() as i64;
                if *depth <= 0 {
                    skipping = None;
                }
                continue;
            }
            if line.trim() == "#[cfg(test)]"
                && lines
                    .get(index + 1)
                    .is_some_and(|next| next.trim_start().starts_with("mod "))
            {
                skipping = Some(0);
                continue;
            }
            for (call, _) in POINTER_CALLS {
                let found = count_pointer_calls(&code, call);
                if found == 0 {
                    continue;
                }
                let site = format!("{name}:{}: {}", index + 1, line.trim());
                match counts
                    .iter_mut()
                    .find(|(file, kept_call, _, _)| *file == name && kept_call == call)
                {
                    Some((_, _, count, sites)) => {
                        *count += found;
                        sites.push(site);
                    }
                    None => counts.push((name.clone(), call, found, vec![site])),
                }
            }
        }
    }

    for (file, call, count, sites) in &counts {
        let kept = POINTER_CALLS_KEPT
            .iter()
            .find(|(kept_file, kept_call, _, _)| kept_file == file && kept_call == call)
            .map_or(0, |(_, _, kept, _)| *kept);
        if *count != kept {
            let instead = POINTER_CALLS
                .iter()
                .find(|(listed, _)| listed == call)
                .map_or("", |(_, instead)| *instead);
            problems.push(format!(
                "{file}: {count} `{call}` call(s), {kept} kept on purpose; instead, {instead}:\n  {}",
                sites.join("\n  ")
            ));
        }
    }
    for (file, call, kept, _) in POINTER_CALLS_KEPT {
        if !counts
            .iter()
            .any(|(found_file, found_call, _, _)| found_file == file && found_call == call)
        {
            problems.push(format!(
                "{file}: listed in POINTER_CALLS_KEPT with {kept} `{call}` call(s), found none"
            ));
        }
    }
    problems
}

/// Every Rust file under `directory`.
fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("the directory can be read") {
        let path = entry.expect("the entry can be read").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// `line` with its line comment and the contents of its string literals
/// removed, so doc comments and displayed copy never trip the check.
fn code(line: &str) -> String {
    let mut kept = String::new();
    let mut characters = line.chars().peekable();
    let mut in_string = false;
    while let Some(character) = characters.next() {
        if in_string {
            match character {
                '\\' => {
                    characters.next();
                }
                '"' => {
                    in_string = false;
                    kept.push('"');
                }
                _ => {}
            }
        } else if character == '"' {
            in_string = true;
            kept.push('"');
        } else if character == '/' && characters.peek() == Some(&'/') {
            break;
        } else {
            kept.push(character);
        }
    }
    kept
}

/// How many times `code` calls `function` with a numeric literal: `px(12.)`.
fn count_calls_with_a_number(code: &str, function: &str) -> usize {
    code.match_indices(function)
        .filter(|(at, _)| {
            let named = code[..*at]
                .chars()
                .next_back()
                .is_some_and(|before| before.is_alphanumeric() || before == '_');
            let argument = code[*at + function.len()..].trim_start();
            !named
                && argument
                    .chars()
                    .next()
                    .is_some_and(|first| first.is_ascii_digit() || first == '.' || first == '-')
        })
        .count()
}

/// Whether `code` passes a numeric `px(N)` literal to a spacing, padding,
/// margin, border or grid-fit method, which must always use `Space`, theme
/// tokens, or a named constant in `layout.rs` even in reference fixture files.
fn layout_spacing_px_call(code: &str) -> Option<&'static str> {
    const METHODS: &[&str] = &[
        ".gap(px(",
        ".gap_x(px(",
        ".gap_y(px(",
        ".p(px(",
        ".px(px(",
        ".py(px(",
        ".pt(px(",
        ".pb(px(",
        ".pl(px(",
        ".pr(px(",
        ".m(px(",
        ".mx(px(",
        ".my(px(",
        ".mt(px(",
        ".mb(px(",
        ".ml(px(",
        ".mr(px(",
        ".border(px(",
        ".border_b(px(",
        ".border_t(px(",
        ".border_l(px(",
        ".border_r(px(",
        ".fits(px(",
    ];
    METHODS.iter().copied().find(|pattern| {
        code.match_indices(pattern).any(|(at, _)| {
            let argument = code[at + pattern.len()..].trim_start();
            argument
                .chars()
                .next()
                .is_some_and(|first| first.is_ascii_digit() || first == '.' || first == '-')
        })
    })
}

/// A style helper with a length in its name, such as `.gap_2()`, `.gap_0p5()`,
/// `.border_b_1()` or `.rounded_md()`: a pixel literal under another spelling.
/// `_0` is no length, `flex_1`/`flex_grow_1`/`flex_shrink_1` are flex ratios,
/// `w_1_2` is a fraction, and `_full` has no digits.
fn sized_helper(code: &str) -> Option<&str> {
    const NAMED_SIZE_HELPERS: &[&str] = &[
        "rounded_xs",
        "rounded_sm",
        "rounded_md",
        "rounded_lg",
        "rounded_xl",
        "rounded_2xl",
        "rounded_3xl",
        "text_xs",
        "text_sm",
        "text_base",
        "text_lg",
        "text_xl",
        "text_2xl",
        "text_3xl",
    ];
    code.split('.').skip(1).find_map(|call| {
        let name = call.split('(').next()?;
        let closed = call[name.len()..].starts_with("()");
        if !closed {
            return None;
        }
        if NAMED_SIZE_HELPERS.contains(&name) {
            return Some(name);
        }
        let (stem, suffix) = name.rsplit_once('_')?;
        let is_integer = !suffix.is_empty()
            && suffix.chars().all(|digit| digit.is_ascii_digit())
            && suffix != "0";
        let is_half_step = suffix
            .strip_suffix("p5")
            .is_some_and(|whole| !whole.is_empty() && whole.chars().all(|d| d.is_ascii_digit()));
        ((is_integer || is_half_step)
            && stem
                .chars()
                .all(|letter| letter.is_ascii_lowercase() || letter == '_')
            && !matches!(name, "flex_1" | "flex_grow_1" | "flex_shrink_1"))
        .then_some(name)
    })
}

fn problems() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    files.sort();
    assert!(files.len() > 50, "the gallery's source was found");

    let mut problems = Vec::new();
    let mut seen_allowances = Vec::new();

    for path in files {
        let name = path
            .strip_prefix(&root)
            .expect("the file is under src")
            .to_string_lossy()
            .replace('\\', "/");
        let is_layout_module = name == "layout.rs";
        let allowed_px = REFERENCE_FIXTURE_PX
            .iter()
            .find(|(allowed, _)| *allowed == name)
            .map(|(_, count)| *count);
        if allowed_px.is_some() {
            seen_allowances.push(name.clone());
        }

        let text = fs::read_to_string(&path).expect("the file can be read");
        let mut px_count = 0usize;
        let mut px_lines = Vec::new();

        for (index, line) in text.lines().enumerate() {
            let code = code(line);
            let mut report = |what: &str| {
                problems.push(format!("{name}:{}: {what}: {}", index + 1, line.trim()));
            };
            if let Some(helper) = sized_helper(&code) {
                report(&format!("a length in a style helper (`{helper}`)"));
            }
            if is_layout_module {
                continue;
            }
            if ["rems(", "Pixels("]
                .iter()
                .any(|function| count_calls_with_a_number(&code, function) > 0)
            {
                report("a length literal");
            }
            if let Some(call) = layout_spacing_px_call(&code) {
                report(&format!("a spacing/layout pixel literal (`{call}`)"));
            }
            let found_px = count_calls_with_a_number(&code, "px(");
            if found_px > 0 {
                px_count += found_px;
                px_lines.push((index + 1, line.trim().to_owned()));
            }
        }

        match allowed_px {
            None if px_count > 0 => {
                for (line_no, text) in px_lines {
                    problems.push(format!("{name}:{line_no}: a length literal: {text}"));
                }
            }
            Some(expected) if px_count != expected => {
                problems.push(format!(
                    "{name}: expected {expected} reference-fixture px(N) literal(s), found {px_count}"
                ));
            }
            _ => {}
        }
    }

    for (allowed, _) in REFERENCE_FIXTURE_PX {
        if !seen_allowances.iter().any(|seen| seen == allowed) {
            problems.push(format!(
                "{allowed}: listed in REFERENCE_FIXTURE_PX but file does not exist"
            ));
        }
    }

    problems
}

#[test]
fn the_gallery_source_holds_no_untracked_layout_literals() {
    let problems = problems();
    assert!(
        problems.is_empty(),
        "Gallery's source must take its spacing from `Space`/theme tokens and its named \
         layout sizes from `layout.rs`:\n{}",
        problems.join("\n")
    );
}

#[test]
fn components_take_their_pointer_look_from_one_answer() {
    let problems = pointer_call_problems();
    assert!(
        problems.is_empty(),
        "A component draws its hover look from one `pointer::Hover` answer and its group \
         press look with `group_pressed` (docs/adding-a-component.md, \"Hover\"). A call \
         kept on purpose goes in `POINTER_CALLS_KEPT` with its reason:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_pointer_check_sees_what_it_is_looking_for() {
    assert_eq!(
        count_pointer_calls(&code("div().hover(|s| s)"), ".hover("),
        1
    );
    assert_eq!(
        count_pointer_calls(&code("div().hover_on(on, |s| s)"), ".hover("),
        0
    );
    assert_eq!(
        count_pointer_calls(&code("ctx.hovered(part)"), ".hover("),
        0
    );
    assert_eq!(count_pointer_calls(&code("// .hover(|s| s)"), ".hover("), 0);
    assert_eq!(
        count_pointer_calls(&code("x.group_hover(GROUP, |s| s)"), "group_hover("),
        1
    );
    assert_eq!(
        count_pointer_calls(&code("x.when(a, |x| group_hover(x))"), "group_hover("),
        1
    );
    assert_eq!(
        count_pointer_calls(&code("x.not_group_hover(GROUP)"), "group_hover("),
        0
    );
    assert_eq!(
        count_pointer_calls(&code("x.group_active(GROUP, |s| s)"), "group_active("),
        1
    );
}

#[test]
fn the_check_sees_what_it_is_looking_for() {
    assert_eq!(
        count_calls_with_a_number(&code("div().w(px(12.))"), "px("),
        1
    );
    assert_eq!(
        count_calls_with_a_number(&code("div().w(px(12.)).h(px(24.))"), "px("),
        2
    );
    assert_eq!(
        count_calls_with_a_number(&code("div().w(px(-4.))"), "px("),
        1
    );
    assert_eq!(
        count_calls_with_a_number(&code("div().px(Space::S)"), "px("),
        0
    );
    assert_eq!(
        count_calls_with_a_number(&code("div().w(px(width))"), "px("),
        0
    );
    assert_eq!(
        count_calls_with_a_number(&code("// at least px(250.) wide"), "px("),
        0
    );
    assert_eq!(
        count_calls_with_a_number(&code(r#"hint("as px(4.)")"#), "px("),
        0
    );

    assert_eq!(
        layout_spacing_px_call("div().gap(px(12.))"),
        Some(".gap(px(")
    );
    assert_eq!(layout_spacing_px_call("div().p(px(8.))"), Some(".p(px("));
    assert_eq!(
        layout_spacing_px_call("figure.fits(px(320.))"),
        Some(".fits(px(")
    );
    assert_eq!(layout_spacing_px_call("div().px(px(INSET))"), None);
    assert_eq!(layout_spacing_px_call("div().gap(Space::M)"), None);

    assert_eq!(sized_helper("div().gap_2()"), Some("gap_2"));
    assert_eq!(sized_helper("div().gap_0p5()"), Some("gap_0p5"));
    assert_eq!(sized_helper("div().border_b_1()"), Some("border_b_1"));
    assert_eq!(sized_helper("div().rounded_md()"), Some("rounded_md"));
    assert_eq!(
        sized_helper("div().flex_1().flex_shrink_1().min_w_0().left_0()"),
        None
    );
    assert_eq!(sized_helper("div().w_full().size_full().w_1_2()"), None);
    assert_eq!(sized_helper("theme.typography.body_1.line_height"), None);
}
