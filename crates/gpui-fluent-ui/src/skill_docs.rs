//! The Rust blocks of the skill for applications, compiled as doc tests, as
//! the component guides are. `scripts/check-skill.sh` fails when a file of the
//! skill with a Rust block is not listed here.

/// One empty item per file, documented by the file.
macro_rules! pages {
    ($($id:ident: $path:literal,)*) => {
        $(
            #[doc = include_str!(concat!("../../../", $path))]
            #[allow(dead_code)]
            pub struct $id;
        )*
    };
}

pages! {
    Skill: "skills/gpui-fluent-ui/SKILL.md",
    AppShell: "skills/gpui-fluent-ui/references/app-shell.md",
    Icons: "skills/gpui-fluent-ui/references/icons.md",
    ColourAndType: "skills/gpui-fluent-ui/references/colour-and-type.md",
    Accessibility: "skills/gpui-fluent-ui/references/accessibility.md",
}
