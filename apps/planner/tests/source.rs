//! Planner is one codebase with no platform-specific styling, laid out from
//! the theme's tokens. This reads the app's own source and fails on what
//! would break either promise.
//!
//! Three files may say things the rest may not, each for a reason that is
//! written in the file itself:
//!
//! - `main.rs` selects the desktop or browser entry point.
//! - `layout.rs` holds the lengths Fluent has no token for (the window, the
//!   navigation, the columns), each stated once with why.
//! - `theme.rs` turns the brand colour a person chose into a ramp, which is
//!   arithmetic on colours.
//!
//! Which modifier `Primary` means is behaviour, not styling, and is decided
//! in `shortcuts.rs` alone.

use std::fs;
use std::path::{Path, PathBuf};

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

/// `line` with its comment and the contents of its string literals removed:
/// a doc comment may mention `px(250.)`, and copy may show a hex colour.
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

/// Whether `code` calls `function` with a number written out: `px(12.)`.
fn calls_with_a_number(code: &str, function: &str) -> bool {
    code.match_indices(function).any(|(at, _)| {
        let named = code[..at]
            .chars()
            .next_back()
            .is_some_and(|before| before.is_alphanumeric() || before == '_');
        let argument = code[at + function.len()..].trim_start();
        !named
            && argument
                .chars()
                .next()
                .is_some_and(|first| first.is_ascii_digit() || first == '.' || first == '-')
    })
}

/// Whether `code` writes a `name` struct literal, `Hsla { h: 0., .. }`:
/// `name {` that is not the end of a signature or a header, as in
/// `fn quiet(..) -> Hsla {` or `impl From<X> for Hsla {`.
fn struct_literal(code: &str, name: &str) -> bool {
    let opening = format!("{name} {{");
    let identifier = |character: char| character.is_alphanumeric() || character == '_';
    code.match_indices(&opening).any(|(at, _)| {
        // Part of a longer name, as `MyHsla {` is.
        let named = code[..at].ends_with(identifier);
        // What comes before the type and its path, `gpui_fluent_ui::`.
        let before = code[..at]
            .trim_end_matches(|character: char| identifier(character) || character == ':')
            .trim_end();
        let header = before.ends_with("->") || before.ends_with(" for") || before == "for";
        !named && !header
    })
}

/// A style helper with a length in its name, such as `.gap_2()`,
/// `.gap_0p5()`, `.border_b_1()` or `.rounded_md()`: a pixel literal under
/// another spelling. `_0` is no length, `flex_1`/`flex_grow_1`/`flex_shrink_1`
/// are flex ratios, and `_full` and the like have no digits.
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
    assert!(files.len() > 10, "the app's source was found");

    let mut problems = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(&root)
            .expect("the file is under src")
            .to_string_lossy()
            .replace('\\', "/");
        let lengths_allowed = name == "layout.rs";
        let colours_allowed = name == "theme.rs";
        let text = fs::read_to_string(&path).expect("the file can be read");
        for (index, line) in text.lines().enumerate() {
            let code = code(line);
            let mut report = |what: &str| {
                problems.push(format!("{name}:{}: {what}: {}", index + 1, line.trim()));
            };
            let entry_point = name == "main.rs" && code.trim_start().starts_with("#[cfg(");
            if code.contains("target_os") || (code.contains("target_family") && !entry_point) {
                report("platform-specific code");
            }
            if code.contains("consts::OS") && name != "shortcuts.rs" {
                report("a platform check outside shortcuts.rs");
            }
            if !lengths_allowed {
                if ["px(", "rems(", "Pixels("]
                    .iter()
                    .any(|function| calls_with_a_number(&code, function))
                {
                    report("a length literal");
                }
                if let Some(helper) = sized_helper(&code) {
                    report(&format!("a length in a style helper (`{helper}`)"));
                }
            }
            let colour_call = ["rgb(", "rgba(", "hsla(", "hsl(", "opaque_grey("]
                .iter()
                .any(|function| calls_with_a_number(&code, function));
            let colour_literal = ["Hsla", "Rgba"]
                .iter()
                .any(|name| struct_literal(&code, name));
            let colour_value = [
                "gpui_fluent_ui::black()",
                "gpui_fluent_ui::white()",
                "gpui_fluent_ui::red()",
                "gpui_fluent_ui::blue()",
                "gpui_fluent_ui::green()",
                "gpui_fluent_ui::yellow()",
            ]
            .iter()
            .any(|value| code.contains(value));
            if !colours_allowed && (colour_call || colour_literal || colour_value) {
                report("a colour literal");
            }
        }
    }
    problems
}

#[test]
fn the_source_holds_no_platform_styling_or_literals() {
    let problems = problems();
    assert!(
        problems.is_empty(),
        "Planner's source must take its lengths and colours from the theme, \
         and keep platform selection in the entry point:\n{}",
        problems.join("\n")
    );
}

#[test]
fn the_check_sees_what_it_is_looking_for() {
    assert!(calls_with_a_number(&code("div().w(px(12.))"), "px("));
    assert!(calls_with_a_number(&code("div().w(px(-4.))"), "px("));
    assert!(!calls_with_a_number(&code("div().px(space.close)"), "px("));
    assert!(!calls_with_a_number(&code("div().w(px(width))"), "px("));
    assert!(!calls_with_a_number(
        &code("// at least px(250.) wide"),
        "px("
    ));
    assert!(!calls_with_a_number(&code(r#"hint("as px(4.)")"#), "px("));
    assert!(code(r#"hint("as #0F6CBD") // rgb(0x0f6cbd)"#).ends_with("\") "));
    assert!(calls_with_a_number(&code("let c = rgb(0x0f6cbd);"), "rgb("));

    assert!(struct_literal(
        &code("let c = Hsla { h: 0., s: 0., l: 0., a: 1. };"),
        "Hsla"
    ));
    assert!(struct_literal(&code("    gpui_fluent_ui::Hsla {"), "Hsla"));
    assert!(struct_literal(&code("    Hsla {"), "Hsla"));
    assert!(struct_literal(
        &code("    .bg(Rgba { r: 0., g: 0., b: 0., a: 1. })"),
        "Rgba"
    ));
    assert!(!struct_literal(
        &code("fn quiet(cx: &App) -> Hsla {"),
        "Hsla"
    ));
    assert!(!struct_literal(
        &code("fn tint(colour: Hsla) -> gpui_fluent_ui::Hsla {"),
        "Hsla"
    ));
    assert!(!struct_literal(
        &code("impl From<Swatch> for Hsla {"),
        "Hsla"
    ));
    assert!(!struct_literal(&code("struct MyHsla {"), "Hsla"));
    assert!(struct_literal(&code("    Tone::Quiet => Hsla {"), "Hsla"));
    assert!(!struct_literal(&code(r#"hint("an Hsla { .. }")"#), "Hsla"));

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
