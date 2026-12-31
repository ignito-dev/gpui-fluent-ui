//! Fluent 2 components, themes and assets for GPUI desktop applications
//! on macOS, Windows and Linux.
//!
//! `use gpui_fluent_ui::*;` is GPUI, and each layer is reachable by name:
//!
//! | Path                | Crate               | What it holds                        |
//! | ------------------- | ------------------- | ------------------------------------ |
//! | `gpui_fluent_ui::*`    | `gpui`              | GPUI itself                          |
//! | [`base`]            | `gpui-base`         | Unstyled behaviour                   |
//! | [`component`]       | `fluent-components` | Fluent 2 styled components           |
//! | [`theme`]           | `fluent-theme`      | Appearances, brand ramp, roles       |
//! | [`tokens`]          | `fluent-tokens`     | Raw Fluent 2 token values            |
//! | [`assets`]          | `fluent-assets`     | Component icons, bundled UI fonts (default-on `bundled-fonts`), and bundled monospace font (opt-in `bundled-mono-font`) |
//! | `assets::FluentIcon` | `fluent-icons`     | Every icon (opt-in `all-icons`)      |
//!
//! # Where to start
//!
//! `agents/SKILL.md` in this crate says which component to use for what, and
//! `examples/app_shell.rs` is a whole window.
#![doc = concat!(
    "[Read it online](https://github.com/ignito-dev/gpui-fluent-ui/blob/v",
    env!("CARGO_PKG_VERSION"),
    "/skills/gpui-fluent-ui/SKILL.md)."
)]
//!
//! # An application's own elements and actions
//!
//! GPUI's macros (`#[derive(IntoElement)]`, `actions!`, the `test`
//! attribute) write paths into a crate named `gpui`. An application that
//! depends on `gpui-fluent-ui` alone has no crate of that name, so it points the
//! name here, once, at the top of its `lib.rs` or `main.rs`, and of each
//! integration test file that uses the test attribute:
//!
//! ```ignore
//! extern crate gpui_fluent_ui as gpui;
//! ```
//!
//! Without it the first derive fails with an error that names neither this
//! crate nor the remedy: "cannot find module or crate `gpui`".
//!
//! With the alias, import this crate's items by name in any module below the
//! root that uses those macros. `use gpui_fluent_ui::*;` there fails with
//! "`gpui` is ambiguous".
//!
//! The macros look in the manifest of the crate they expand in, and write
//! `gpui_kit` instead when it lists `gpui-kit`, even as a dev-dependency. An
//! application that depends on `gpui-kit` directly needs no alias; one that
//! lists `gpui-kit` only in `[dev-dependencies]` names the alias `gpui_kit`.
//! An application that depends on this crate alone needs the alias with the
//! `test-support` feature below too, in each test file that uses the test
//! attribute.
//!
//! # What `base` holds that Fluent does not style
//!
//! [`component`] is the place to look first: what a Fluent component needs
//! from Base (`InputState`, `SliderState`, `CheckboxState`, `Selectable`) is
//! re-exported beside it. [`base`] is for the rest, which an application uses
//! as it is:
//!
//! - layout and style helpers: `h_flex`, `v_flex`, `StyledExt`;
//! - the window root every window is opened under, `Root`, and its
//!   `RootPlugin`;
//! - scrolling: `Scrollbar`, `ScrollbarMode`, `ScrollableMask`. For a
//!   region that scrolls with Fluent's scrollbar, use
//!   [`component::layout::ScrollArea`] instead;
//! - behaviour with no Fluent component over it yet, unstyled: among others
//!   `OtpInput`, `Pagination`, `HoverCard`, `Toggle` and `ToggleGroup`,
//!   `Collapsible`, `SelectableText`, the `resizable` panels and the
//!   `questionnaire` module;
//! - what a UI test marks elements with: `TestSupportExt`.
//!
//! These draw nothing of Fluent's: an application that uses one styles it
//! from [`theme`] itself.
//!
//! # Row events
//!
//! [`component::RowActivation`] distinguishes a click from Enter or Space.
//! [`component::RowPress`] gives the position of a secondary press in window
//! coordinates, where a context menu can open.
//!
//! ```
//! use gpui_fluent_ui::component::{RowActivation, RowActivationSource};
//!
//! fn is_double_click(activation: &RowActivation) -> bool {
//!     matches!(activation.source(), RowActivationSource::Pointer { click_count: 2 })
//! }
//! ```
//!
//! # Rebinding keys
//!
//! `KeyBinding::new` takes a keystroke that is known when the program is
//! compiled. A binding read from a settings file is made with
//! `KeyBinding::load`, and since GPUI has no "unbind", the key it replaces
//! is first bound to `NoAction` in the same context. `load` reads the
//! `secondary-` modifier (Cmd on macOS, Ctrl elsewhere); `KeyBinding::new`
//! panics on it.
//!
//! ```ignore
//! let context = Rc::new(KeyBindingContextPredicate::parse("Editor")?);
//! cx.bind_keys([
//!     // The old key no longer does anything here.
//!     KeyBinding::load("ctrl-s", Box::new(NoAction), Some(context.clone()), false, None, cx)?,
//!     // The new one does.
//!     KeyBinding::load("ctrl-shift-s", Box::new(Save), Some(context), false, None, cx)?,
//! ]);
//! ```
//!
//! # Versions
//!
//! `gpui-fluent-ui` re-exports `gpui-kit` and Base, and Base's types are in the
//! components' signatures, so the `gpui-kit` it is built on is part of its
//! API. This version pins `gpui-kit` and `gpui-base` to `=1.1.0` and
//! uses GPUI 0.3.0.
//!
//! During the alpha, APIs can change between prereleases. Pin the exact
//! version with `gpui-fluent-ui = "=0.3.6-alpha"`. After the alpha, during
//! the `0.x` series, upgrading GPUI Kit, breaking this library's API or
//! raising the minimum Rust version requires a new minor release.
//!
//! What counts as breaking this library's API, beyond names and signatures,
//! is in the crate documentation of [`component`]: the `part` ids, and which
//! enums may gain variants.
//!
//! # Choosing components
//!
//! The default `all-components` feature enables every control except charts.
//! For a smaller selection, disable defaults and name the modules you use.
//! Cargo enables their dependencies. Text, icons and basic layout are always
//! available. Enable `app_frame` for the application frame and `charts` for charts.
//!
//! ```toml
//! gpui-fluent-ui = { version = "=0.3.6-alpha", default-features = false, features = ["button", "title_bar", "bundled-fonts"] }
//! ```
//!
//! # Bundled fonts
//!
//! The default `bundled-fonts` feature embeds Selawik and Inter with their
//! SIL OFL 1.1 licence texts (about 1.1 MB compressed). The theme prefers
//! installed Segoe UI Variable Text, then Segoe UI, then bundled Selawik.
//! To use Inter on every platform, call
//! `FluentTheme::update(|theme| theme.set_font_family("Inter"), cx)`
//! after [`init`] or install a theme built with [`theme::FluentTheme::with_font_family`].
//! Applications that prefer a smaller binary and the system UI font (`Segoe UI` on
//! Windows, `.SystemUIFont` on macOS, `DejaVu Sans` on Linux) can turn it off:
//!
//! ```toml
//! gpui-fluent-ui = { version = "=0.3.6-alpha", default-features = false, features = ["all-components"] }
//! ```
//!
//! With `bundled-fonts` disabled, no UI font or UI font-licence files are
//! embedded in [`assets::Assets`], [`init`] skips UI font registration, and
//! [`theme::FluentTheme::font_family`] defaults to the platform's system UI
//! font.
//!
//! For cross-platform monospace metrics, turn on the opt-in `bundled-mono-font`
//! feature (off by default). It embeds JetBrains Mono NL (Regular and Bold) and
//! its SIL OFL 1.1 notice (about 203 KB compressed / ~410 KB raw), registers it
//! in [`init`] alongside the UI fonts (or on its own when `bundled-fonts` is
//! off), and sets [`theme::FluentTheme::mono_family`] to `"JetBrains Mono NL"`:
//!
//! ```toml
//! gpui-fluent-ui = { version = "…", features = ["bundled-mono-font"] }
//! ```
//!
//! JetBrains Mono NL omits the `GSUB` ligature table: on macOS CoreText,
//! ligatured code fonts with large `GSUB` tables (such as standard JetBrains
//! Mono with 460 lookups, 154 in `calt`) cost ~6.1 ms per 54 × 1 KB lines vs
//! ~0.58 ms for Menlo on Apple M4 with `calt` on, and remain ~75% slower
//! (~1.0 ms) even with all OpenType features disabled because CoreText pays
//! for evaluating the `GSUB` table regardless of requested features (Windows
//! DirectWrite is unaffected). For user-chosen or system monospace fonts,
//! [`theme::FluentTheme::mono_font_features`] defaults to
//! `[("calt", 0), ("liga", 0)]` to disable coding ligatures (`!=`, `->`, `=>`)
//! and `calt` shaping cost while keeping `ccmp` and `locl` intact (or disable
//! ligatures on an individual text style with
//! [`FontFeatures::disable_ligatures`] or `("calt", 0)`). Without
//! `bundled-mono-font`, no monospace font or licence is embedded and
//! [`theme::FluentTheme::mono_family`] falls back per platform (`Menlo` on
//! macOS, `Consolas` on Windows, `DejaVu Sans Mono` on Linux).
//!
//! # Every Fluent System Icon
//!
//! By default, `gpui-fluent-ui` bundles only the glyphs the components
//! themselves draw ([`assets::IconName`]); applications can also draw their
//! own SVGs with [`component::Icon::from_svg`] (from bytes) or
//! [`component::Icon::from_path`] (from an asset path).
//!
//! Turn on the opt-in `all-icons` feature to include every Fluent System Icon
//! — 22,143 files in every size and style, as `assets::FluentIcon`, one
//! constant per icon, named after its file, which [`component::Icon`] and
//! every control that takes an icon accept alongside [`assets::IconName`]:
//!
//! ```toml
//! gpui-fluent-ui = { version = "…", features = ["all-icons"] }
//! ```
//!
//! ```
//! # #[cfg(all(feature = "all-icons", feature = "button"))] {
//! use gpui_fluent_ui::assets::FluentIcon;
//! use gpui_fluent_ui::component::{Button, Icon};
//!
//! let team = Button::new("team")
//!     .icon(FluentIcon::PEOPLE_TEAM_20_REGULAR)
//!     .label("Team");
//! let rocket = Icon::new(FluentIcon::ROCKET_24_FILLED);
//! # }
//! ```
//!
//! Enabling `all-icons` adds about 3 MB to a binary. Without it, the
//! `fluent-icons` crate is neither downloaded nor built.
//!
//! # Testing an application
//!
//! The `test-support` feature turns on GPUI's test harness and
//! `gpui_fluent_ui::test`, the native-event driver for UI integration tests.
//! Turn it on for tests only:
//!
//! ```toml
//! [dev-dependencies]
//! gpui-fluent-ui = { version = "…", features = ["test-support"] }
//! ```
//!
//! `gpui_fluent_ui::test` also holds [`LayoutCheck`](component::layout::LayoutCheck),
//! which asserts that what a view laid out is on the layout rule: see
//! [`component::layout`].
//!

#![cfg_attr(
    all(feature = "button", feature = "title_bar"),
    doc = include_str!("windows.md")
)]
#![cfg_attr(feature = "all-components", doc = include_str!("rtl.md"))]
#![warn(missing_docs)]

pub use gpui_kit::*;

pub use fluent_assets as assets;
pub use fluent_components as component;
pub use fluent_theme as theme;
pub use fluent_tokens as tokens;

/// What an application's UI integration tests are written with: GPUI Kit's
/// native-event driver and element queries, and the layout check.
#[cfg(feature = "test-support")]
pub mod test {
    pub use fluent_components::layout::{LayoutCheck, LayoutIssue};
    pub use gpui_kit::test::*;
}

// Pages in `docs/components/` combine controls, so test the collection together.
#[cfg(all(doctest, feature = "all-components"))]
mod component_docs;

#[cfg(all(doctest, feature = "button", feature = "title_bar"))]
#[doc = include_str!("../README.md")]
#[allow(dead_code)]
struct CrateReadme;

#[cfg(all(doctest, feature = "button", feature = "title_bar"))]
#[doc = include_str!("../../../README.md")]
#[allow(dead_code)]
struct RepositoryReadme;

// The skill for applications, whose examples use the same controls.
#[cfg(all(doctest, feature = "all-components"))]
mod skill_docs;

// Layout examples use the application frame, navigation and form controls.
#[cfg(all(doctest, feature = "all-components"))]
#[doc = include_str!("../../../docs/layout.md")]
#[allow(dead_code)]
struct LayoutPage;

/// Initializes every layer and registers any enabled bundled fonts.
///
/// Call it once, inside `run`, before opening a window. With the default-on
/// `bundled-fonts` feature enabled it registers both bundled UI typefaces
/// (Selawik and Inter), and with the opt-in `bundled-mono-font` feature enabled it also
/// registers JetBrains Mono NL. It returns an error only if an enabled bundled font
/// cannot be registered, which leaves controls drawing in a fallback face — a
/// failure worth surfacing rather than shipping. When both `bundled-fonts` and
/// `bundled-mono-font` are disabled (`default-features = false`), font loading
/// is a no-op and the theme falls back to each platform's system fonts.
///
/// It also sets text to greyscale anti-aliasing on every platform. Left to
/// the platform, macOS draws greyscale text and Windows and Linux draw
/// subpixel (LCD) text, with coloured fringes that make the same glyph look
/// heavier and differently spaced — the largest single difference between
/// the platforms, and not one a shared font removes. An application that
/// would rather have each platform's own text can put it back after this
/// call with `cx.set_text_rendering_mode(TextRenderingMode::PlatformDefault)`.
pub fn init(cx: &mut App) -> anyhow::Result<()> {
    fluent_components::init(cx);
    fluent_assets::load_fonts(cx)?;
    cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
    Ok(())
}
