//! Live editor examples with selectable Rust source.

use crate::example;
use crate::pages::Page;
use crate::specimen;
use gpui_fluent_ui::{AppContext as _, Context, IntoElement, Render, ScrollHandle, Window};

pub static PAGE: Page = Page::upstream("editor", "Code editor", |_, cx| {
    cx.new(|_| EditorPage::default()).into()
});

/// The element ids a test or a picture drives the page by.
pub mod id {
    /// The box the source editor is drawn in.
    pub const SOURCE: &str = "editor/source";
    /// The box the plain-text editor is drawn in.
    pub const PLAIN: &str = "editor/plain";
    /// Gives the source editor the keyboard and selects a name in it.
    pub const SELECT: &str = "editor/select";
}

#[derive(Default)]
struct EditorPage {
    page: ScrollHandle,
}

impl Render for EditorPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = specimen::foundation_header(
            PAGE.label,
            "Compare a source editor with sample diagnostics and a plain text editor with line wrapping.",
        );
        let editors = specimen::examples([
            example!("Source", editor::source(window, cx)).wide(),
            example!("Plain text, wrapped", editor::plain(window, cx)).wide(),
        ]);
        specimen::page(&self.page, header, [editors])
    }
}
