//! Render Markdown with native text and local pictures.
use std::mem;
#[cfg(not(target_family = "wasm"))]
use std::{collections::HashMap, path::Path};

#[cfg(not(target_family = "wasm"))]
use super::images::{self, Picture};
use gpui_fluent_ui::{
    AnyElement, App, Div, Font, FontStyle, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, StrikethroughStyle, Styled as _,
    StyledText, TextRun, UnderlineStyle, div, px,
    theme::{ActiveFluentTheme as _, FluentTheme},
};
use markdown::{ParseOptions, mdast::Node, to_mdast};

pub(super) fn preview(
    text: &str,
    #[cfg(not(target_family = "wasm"))] document: Option<&Path>,
    font_size: f32,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.fluent();
    let body = match to_mdast(text, &ParseOptions::gfm()) {
        Ok(root) => {
            #[cfg(not(target_family = "wasm"))]
            let pictures = {
                let mut pictures = Pictures {
                    document,
                    zoom: font_size / 16.,
                    ..Default::default()
                };
                pictures.collect(&root);
                move |node: &Node| pictures.picture(node).map(IntoElement::into_any_element)
            };
            #[cfg(target_family = "wasm")]
            let pictures = |_: &Node| None;
            block(&root, font_size, theme, &pictures)
        }
        Err(_) => div().child(text.to_owned()),
    };
    div()
        .id("markdown-preview")
        .size_full()
        .overflow_y_scroll()
        .p(px(20.))
        .text_size(px(font_size))
        .line_height(px(font_size * 1.5))
        .font_family(theme.font_family.clone())
        .text_color(theme.colors.neutral_foreground_1)
        .child(body)
}

// The web demo has no filesystem. Returning None keeps the image's alt text inline.
type RenderPicture<'a> = dyn Fn(&Node) -> Option<AnyElement> + 'a;

#[cfg(not(target_family = "wasm"))]
#[derive(Default)]
struct Pictures<'a> {
    document: Option<&'a Path>,
    zoom: f32,
    definitions: HashMap<&'a str, &'a str>,
}

#[cfg(not(target_family = "wasm"))]
impl<'a> Pictures<'a> {
    // Reference definitions may follow the picture or be nested in a block.
    fn collect(&mut self, node: &'a Node) {
        if let Node::Definition(definition) = node {
            self.definitions
                .entry(&definition.identifier)
                .or_insert(&definition.url);
        }
        for child in node.children().into_iter().flatten() {
            self.collect(child);
        }
    }

    fn picture(&self, node: &Node) -> Option<Picture> {
        let (url, alt) = match node {
            Node::Image(image) => (image.url.as_str(), &image.alt),
            Node::ImageReference(image) => (
                *self.definitions.get(image.identifier.as_str())?,
                &image.alt,
            ),
            _ => return None,
        };
        Some(Picture {
            offset: node.position()?.start.offset,
            path: images::resolve(self.document, url)?,
            alt: alt.clone(),
            zoom: self.zoom,
        })
    }
}

fn block(node: &Node, size: f32, theme: &FluentTheme, pictures: &RenderPicture<'_>) -> Div {
    let colors = &theme.colors;
    let column = div()
        .flex()
        .flex_col()
        .gap(px(size * 0.75))
        .flex_none()
        .w_full();
    let children = || {
        node.children()
            .into_iter()
            .flatten()
            .map(|n| block(n, size, theme, pictures))
    };
    match node {
        Node::Root(_) | Node::ListItem(_) => column.children(children()),
        Node::Blockquote(_) => column
            .border_l_4()
            .border_color(colors.brand_stroke_1)
            .pl(px(size))
            .children(children()),
        Node::List(list) => column
            .gap(px(4.))
            .children(list.children.iter().enumerate().map(|(i, item)| {
                let marker = match item {
                    Node::ListItem(item) if item.checked == Some(true) => "☑".to_owned(),
                    Node::ListItem(item) if item.checked == Some(false) => "☐".to_owned(),
                    _ if list.ordered => format!("{}.", list.start.unwrap_or(1) as usize + i),
                    _ => "•".to_owned(),
                };
                div()
                    .flex()
                    .flex_none()
                    .gap(px(8.))
                    .child(div().min_w(px(size)).flex_none().text_right().child(marker))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(block(item, size, theme, pictures)),
                    )
            })),
        Node::ThematicBreak(_) => column.h(px(1.)).bg(colors.neutral_stroke_1),
        Node::Code(code) => column
            .rounded_md()
            .bg(colors.neutral_background_4)
            .p(px(12.))
            .font_family(theme.mono_family.clone())
            .font_features(theme.mono_font_features.clone())
            .font_weight(super::MONO_WEIGHT)
            .child(code.value.clone()),
        Node::Table(_) => column.gap_0().children(children()),
        Node::TableRow(row) => {
            column
                .flex_row()
                .gap_0()
                .children(row.children.iter().map(|cell| {
                    div()
                        .min_w_0()
                        .flex_1()
                        .p(px(6.))
                        .border_b_1()
                        .border_color(colors.neutral_stroke_1)
                        .child(block(cell, size, theme, pictures))
                }))
        }
        Node::FootnoteDefinition(note) => column
            .child(format!("[{}]", note.identifier))
            .children(children()),
        Node::Definition(_) => div().hidden(),
        _ => {
            let mut style = TextRun {
                font: Font {
                    family: theme.font_family.clone(),
                    features: theme.font_features.clone(),
                    ..Default::default()
                },
                color: colors.neutral_foreground_1,
                ..Default::default()
            };
            let mut paragraph = Paragraph::default();
            let mut body = column;
            if let Node::Heading(h) = node {
                let scale = [2., 1.65, 1.4, 1.25, 1.1, 1.][h.depth as usize - 1];
                body = body
                    .text_size(px(size * scale))
                    .line_height(px(size * scale * 1.3));
                style.font.weight = theme.font_weight.semibold;
            }
            paragraph.append(node, style, theme, pictures);
            paragraph.flush();
            body.children(paragraph.elements)
        }
    }
}

/// Each leaf inherits its ancestors' formatting. One run per leaf keeps nested
/// styles disjoint and lets the text wrap naturally across formatting changes.
#[derive(Default)]
struct Paragraph {
    text: String,
    runs: Vec<TextRun>,
    elements: Vec<AnyElement>,
}

impl Paragraph {
    fn flush(&mut self) {
        if !self.text.is_empty() {
            self.elements.push(
                StyledText::new(mem::take(&mut self.text))
                    .with_runs(mem::take(&mut self.runs))
                    .into_any_element(),
            );
        }
    }

    fn append(
        &mut self,
        node: &Node,
        mut run: TextRun,
        theme: &FluentTheme,
        pictures: &RenderPicture<'_>,
    ) {
        match node {
            Node::Strong(_) => run.font.weight = theme.font_weight.bold,
            Node::Emphasis(_) => run.font.style = FontStyle::Italic,
            Node::Delete(_) => {
                run.strikethrough = Some(StrikethroughStyle {
                    thickness: px(1.),
                    color: None,
                })
            }
            Node::InlineCode(_) => {
                run.font.family = theme.mono_family.clone();
                run.font.features = theme.mono_font_features.clone();
                if run.font.weight == gpui::FontWeight::NORMAL {
                    run.font.weight = super::MONO_WEIGHT;
                }
                run.background_color = Some(theme.colors.neutral_background_4);
            }
            Node::Link(_) | Node::LinkReference(_) => {
                run.color = theme.colors.brand_foreground_link;
                run.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    ..Default::default()
                });
            }
            _ => {}
        }
        if let Some(children) = node.children() {
            for child in children {
                self.append(child, run.clone(), theme, pictures);
            }
            return;
        }
        // Split at pictures so nested emphasis and links keep their text runs
        // on either side. Unsupported destinations stay inline as alt text.
        if let Some(picture) = pictures(node) {
            self.flush();
            self.elements.push(picture);
            return;
        }
        let start = self.text.len();
        match node {
            Node::Text(text) => self.text.push_str(&text.value.replace('\n', " ")),
            Node::Break(_) => self.text.push('\n'),
            Node::Image(image) => self.text.push_str(&image.alt),
            Node::ImageReference(image) => self.text.push_str(&image.alt),
            Node::FootnoteReference(note) => self.text.push_str(&format!("[{}]", note.identifier)),
            _ => self.text.push_str(&node.to_string()),
        }
        run.len = self.text.len() - start;
        if run.len > 0 {
            self.runs.push(run);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraph(markdown: &str) -> Paragraph {
        let root = to_mdast(markdown, &ParseOptions::gfm()).unwrap();
        let mut paragraph = Paragraph::default();
        paragraph.append(&root, TextRun::default(), &FluentTheme::dark(), &|_| None);
        paragraph
    }

    #[test]
    fn nested_formatting_uses_utf8_byte_lengths() {
        let p = paragraph("**é *早*** ~~old~~");
        assert_eq!(p.text, "é 早 old");
        assert_eq!(p.runs.iter().map(|r| r.len).sum::<usize>(), p.text.len());
        assert_eq!(p.runs[1].len, "早".len());
        assert_eq!(p.runs[1].font.weight, FluentTheme::dark().font_weight.bold);
        assert_eq!(p.runs[1].font.style, FontStyle::Italic);
        assert!(p.runs.last().unwrap().strikethrough.is_some());
    }

    #[test]
    fn code_uses_extra_light_weight_and_preserves_explicit_bold() {
        let p = paragraph("plain `code` **`bold`**");
        assert_eq!(p.runs[0].font.weight, gpui::FontWeight::NORMAL);
        assert_eq!(p.runs[1].font.weight, gpui::FontWeight::EXTRA_LIGHT);
        assert_eq!(
            p.runs.last().unwrap().font.weight,
            FluentTheme::dark().font_weight.bold
        );
    }

    #[test]
    fn keeps_labels_and_hard_breaks_without_loading_external_content() {
        let p = paragraph("[title](https://example.org)  \n![alt](image.png)\n`**literal**`");
        assert_eq!(p.text, "title\nalt **literal**");
        assert!(p.runs[0].underline.is_some());
        assert_eq!(
            p.runs.last().unwrap().font.family,
            FluentTheme::dark().mono_family
        );
    }

    #[test]
    fn inline_code_uses_mono_font_features_while_prose_keeps_font_features() {
        use std::sync::Arc;

        use gpui_fluent_ui::FontFeatures;

        let default_theme = FluentTheme::dark();
        let custom_theme =
            FluentTheme::dark().with_mono_font_features(FontFeatures(Arc::new(vec![
                ("calt".to_owned(), 1),
                ("liga".to_owned(), 1),
            ])));

        for theme in [&default_theme, &custom_theme] {
            let root = to_mdast("before `a != b` after", &ParseOptions::gfm()).unwrap();
            let style = TextRun {
                font: Font {
                    family: theme.font_family.clone(),
                    features: theme.font_features.clone(),
                    ..Default::default()
                },
                color: theme.colors.neutral_foreground_1,
                ..Default::default()
            };
            let mut paragraph = Paragraph::default();
            paragraph.append(&root, style, theme, &|_| None);

            assert_eq!(paragraph.text, "before a != b after");
            assert_eq!(paragraph.runs.len(), 3);
            assert_eq!(paragraph.runs[0].font.family, theme.font_family);
            assert_eq!(paragraph.runs[0].font.features, theme.font_features);
            assert_eq!(paragraph.runs[1].font.family, theme.mono_family);
            assert_eq!(paragraph.runs[1].font.features, theme.mono_font_features);
            assert_eq!(paragraph.runs[2].font.family, theme.font_family);
            assert_eq!(paragraph.runs[2].font.features, theme.font_features);
        }
    }

    #[cfg(all(feature = "png", not(target_family = "wasm")))]
    #[test]
    fn local_references_split_text_and_preserve_formatting() {
        let tree = to_mdast(
            "**before ![coast][A] after**\n\n[a]: pics/coast.png",
            &ParseOptions::gfm(),
        )
        .unwrap();
        let mut images = Pictures {
            document: Some(Path::new("notes/test.md")),
            zoom: 1.,
            ..Default::default()
        };
        images.collect(&tree);
        let mut p = Paragraph::default();
        p.append(
            &tree.children().unwrap()[0],
            TextRun::default(),
            &FluentTheme::dark(),
            &|node| images.picture(node).map(IntoElement::into_any_element),
        );
        assert_eq!(p.elements.len(), 2);
        assert_eq!(p.text, " after");
        assert_eq!(p.runs[0].font.weight, FluentTheme::dark().font_weight.bold);
    }
}
