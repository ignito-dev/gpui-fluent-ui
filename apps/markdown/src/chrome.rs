use gpui::{
    Action, App, Context, Div, InteractiveElement as _, IntoElement, KeyBinding, Keystroke,
    ParentElement as _, Render, SharedString, Styled as _, Window,
    assets::{FluentIcon as Glyph, IconName},
    base::{
        h_flex,
        input::{self, RopeExt as _},
        v_flex,
    },
    component::{
        Button, DocumentTab, DocumentTabs, Icon, Menu, MenuBar, MenuBarMenu, MenuItem, StatusBar,
        StatusItem, TitleBar, Tooltip, shortcut_label,
    },
    px, rgb,
    theme::{ActiveFluentTheme as _, FluentTheme},
};

use super::{Close, Format, Pad};

#[derive(Clone, Copy, Debug, PartialEq, Action)]
#[action(namespace = markdown, no_json)]
enum Command {
    New,
    Open,
    Save,
    SaveAs,
    CloseTab,
    Preview,
    InsertImage,
    Next,
    Previous,
    Zoom(i32),
    Format(Format),
}

impl Command {
    fn available(self) -> bool {
        match self {
            Self::Open | Self::Save | Self::SaveAs => !cfg!(target_family = "wasm"),
            #[cfg(target_family = "wasm")]
            Self::InsertImage => false,
            #[cfg(not(target_family = "wasm"))]
            Self::InsertImage => !super::images::FORMATS.is_empty(),
            _ => true,
        }
    }
}

const KEYS: &[(&str, Command)] = &[
    #[cfg(not(target_family = "wasm"))]
    ("secondary-n", Command::New),
    #[cfg(not(target_family = "wasm"))]
    ("secondary-t", Command::New),
    ("secondary-o", Command::Open),
    ("secondary-s", Command::Save),
    ("secondary-shift-s", Command::SaveAs),
    #[cfg(not(target_family = "wasm"))]
    ("secondary-w", Command::CloseTab),
    ("ctrl-tab", Command::Next),
    ("ctrl-shift-tab", Command::Previous),
    ("secondary-shift-v", Command::Preview),
    ("secondary-shift-i", Command::InsertImage),
    ("secondary-=", Command::Zoom(10)),
    ("secondary-+", Command::Zoom(10)),
    ("secondary--", Command::Zoom(-10)),
    ("secondary-0", Command::Zoom(0)),
    ("secondary-b", Command::Format(Format::Bold)),
    ("secondary-i", Command::Format(Format::Italic)),
    ("secondary-k", Command::Format(Format::Link)),
];

pub(super) fn setup(cx: &mut App) {
    let mut theme = FluentTheme::dark().with_mono_family("JetBrains Mono");
    // Join the selected tab to the command row, as in Notepad.
    theme.colors.neutral_background_1 = rgb(0x2c2c2c).into();
    theme.colors.neutral_background_2 = rgb(0x262626).into();
    theme.colors.neutral_background_3 = rgb(0x202020).into();
    theme.install(cx);
    let bindings = KEYS
        .iter()
        .filter(|(_, command)| command.available())
        .map(|&(key, command)| {
            KeyBinding::load(key, Box::new(command), None, false, None, cx).unwrap()
        })
        .collect::<Vec<_>>();
    cx.bind_keys(bindings);
}

fn shortcut(keys: &str, cx: &App) -> SharedString {
    let os = cx.platform_info().os;
    shortcut_label(&Keystroke::parse_with_os(keys, os).unwrap(), os)
}

impl Pad {
    fn run(&mut self, command: &Command, window: &mut Window, cx: &mut Context<Self>) {
        match *command {
            Command::New => self.new_tab(window, cx),
            #[cfg(target_family = "wasm")]
            Command::Open | Command::Save | Command::SaveAs | Command::InsertImage => {}
            #[cfg(not(target_family = "wasm"))]
            Command::Open => self.open(None, window, cx),
            #[cfg(not(target_family = "wasm"))]
            Command::Save | Command::SaveAs => {
                self.save(*command == Command::SaveAs, None, window, cx)
            }
            Command::CloseTab => self.close(self.active, Close::Tab, window, cx),
            Command::Next | Command::Previous => {
                let n = self.docs.len();
                self.active = (self.active + if *command == Command::Next { 1 } else { n - 1 }) % n;
                self.focus(window, cx);
            }
            #[cfg(not(target_family = "wasm"))]
            Command::InsertImage => self.insert_image(window, cx),
            Command::Preview => {
                self.docs[self.active].preview = !self.current().preview;
                self.focus(window, cx);
            }
            Command::Zoom(delta) => {
                self.zoom = if delta == 0 {
                    100
                } else {
                    (self.zoom + delta).clamp(50, 200)
                };
                cx.notify();
            }
            Command::Format(format) => self.format(format, window, cx),
        }
    }

    fn title_bar(&self, cx: &Context<Self>) -> TitleBar {
        let tabs =
            DocumentTabs::new("documents", &self.tabs)
                .in_title_bar()
                .tabs(self.docs.iter().map(|doc| {
                    DocumentTab::new(doc.id.clone(), doc.title(cx)).modified(doc.dirty(cx))
                }))
                .selected_value(self.current().id.clone())
                .on_new_tab(cx.listener(|pad, _, window, cx| pad.new_tab(window, cx)))
                .on_select(cx.listener(|pad, id: &SharedString, window, cx| {
                    if let Some(i) = pad.docs.iter().position(|d| &d.id == id) {
                        pad.active = i;
                        pad.focus(window, cx);
                    }
                }))
                .on_close(cx.listener(|pad, id: &SharedString, window, cx| {
                    if let Some(i) = pad.docs.iter().position(|d| &d.id == id) {
                        pad.close(i, Close::Tab, window, cx);
                    }
                }));
        // Keep the window controls in the standard 32 px caption. The tabs
        // start 8 px below its top and extend down to the toolbar.
        TitleBar::new()
            .window_controls(!cfg!(target_family = "wasm"))
            .h(px(40.))
            .pb(px(8.))
            .bg(cx.fluent().colors.neutral_background_3)
            .on_close_window(cx.listener(|pad, _, window, cx| pad.close_window(window, cx)))
            .child(
                h_flex()
                    .px(px(10.))
                    .pt(px(8.))
                    .child(Icon::new(Glyph::NOTEPAD_20_FILLED).with_color(rgb(0x52cfec).into())),
            )
            .child(tabs.self_start().h(px(40.)))
    }

    fn menu_bar(&self, cx: &Context<Self>) -> MenuBar {
        let preview = self.current().preview;
        let item = |label: &'static str, command: Command| {
            if !command.available() {
                return MenuItem::new(label, label).disabled(true);
            }
            let mut item = MenuItem::new(label, label)
                .on_click(cx.listener(move |pad, _, window, cx| pad.run(&command, window, cx)));
            if let Some((keys, _)) = KEYS.iter().find(|(_, c)| *c == command) {
                item = item.shortcut(shortcut(keys, cx));
            }
            item
        };
        let edit = |label: &'static str, keys: &str, action: Box<dyn Action>| {
            MenuItem::new(label, label)
                .shortcut(shortcut(keys, cx))
                .on_click(cx.listener(move |pad, _, window, cx| {
                    pad.focus(window, cx);
                    window.dispatch_action(action.boxed_clone(), cx);
                }))
        };
        let redo = if cfg!(target_os = "macos") {
            "cmd-shift-z"
        } else {
            "ctrl-y"
        };
        MenuBar::new("menus")
            .menu(
                MenuBarMenu::new("file", "File")
                    .access_key('f')
                    .item(item("New tab", Command::New))
                    .item(item("Open…", Command::Open))
                    .item(item("Save", Command::Save))
                    .item(item("Save as…", Command::SaveAs))
                    .divider()
                    .item(item("Close tab", Command::CloseTab)),
            )
            .menu(
                MenuBarMenu::new("edit", "Edit")
                    .access_key('e')
                    .disabled(preview)
                    .item(edit("Undo", "secondary-z", Box::new(input::Undo)))
                    .item(edit("Redo", redo, Box::new(input::Redo)))
                    .divider()
                    .item(edit("Cut", "secondary-x", Box::new(input::Cut)))
                    .item(edit("Copy", "secondary-c", Box::new(input::Copy)))
                    .item(edit("Paste", "secondary-v", Box::new(input::Paste)))
                    .item(item("Insert image…", Command::InsertImage))
                    .item(edit(
                        "Select all",
                        "secondary-a",
                        Box::new(input::SelectAll),
                    )),
            )
            .menu(
                MenuBarMenu::new("view", "View")
                    .access_key('v')
                    .item(item(
                        if preview { "Edit source" } else { "Preview" },
                        Command::Preview,
                    ))
                    .divider()
                    .item(item("Zoom in", Command::Zoom(10)).disabled(self.zoom == 200))
                    .item(item("Zoom out", Command::Zoom(-10)).disabled(self.zoom == 50))
                    .item(item("Reset zoom", Command::Zoom(0))),
            )
    }

    fn toolbar(&self, window: &Window, cx: &Context<Self>) -> Div {
        let preview = self.current().preview;
        let menu = |label: &'static str, glyph: Glyph| {
            Menu::new(label).trigger_with_tooltip(
                Button::new(label)
                    .subtle()
                    .icon(glyph)
                    // A menu button with an icon alone omits the disclosure chevron.
                    .label("")
                    .with_min_width(px(60.))
                    .px(px(8.))
                    .menu_button()
                    .accessibility_label(label)
                    .disabled(preview),
                Tooltip::new(format!("{label}-tip"), label),
            )
        };
        let choice = |label: &'static str, command| {
            MenuItem::new(label, label)
                .on_click(cx.listener(move |pad, _, window, cx| pad.format(command, window, cx)))
        };
        let buttons = [
            ("Bold", Glyph::TEXT_BOLD_20_REGULAR, Format::Bold),
            ("Italic", Glyph::TEXT_ITALIC_20_REGULAR, Format::Italic),
            (
                "Strikethrough",
                Glyph::TEXT_STRIKETHROUGH_20_REGULAR,
                Format::Strike,
            ),
            ("Link", Glyph::LINK_20_REGULAR, Format::Link),
            ("Inline code", Glyph::CODE_20_REGULAR, Format::Code),
        ];
        let tools = h_flex()
            .gap(px(2.))
            .child(
                menu("Heading", Glyph::TEXT_HEADER_1_20_REGULAR)
                    .item(choice("Normal text", Format::Heading(0)))
                    .item(choice("Heading 1", Format::Heading(1)))
                    .item(choice("Heading 2", Format::Heading(2)))
                    .item(choice("Heading 3", Format::Heading(3))),
            )
            .child(
                menu("List", Glyph::TEXT_BULLET_LIST_20_REGULAR)
                    .item(choice("Bulleted list", Format::Bullet))
                    .item(choice("Numbered list", Format::Numbered)),
            )
            .children(buttons.map(|(label, icon, command)| {
                let tip = KEYS
                    .iter()
                    .find(|(_, c)| *c == Command::Format(command))
                    .map_or_else(
                        || label.to_owned(),
                        |(key, _)| format!("{label} ({})", shortcut(key, cx)),
                    );
                Tooltip::new(format!("{label}-tip"), tip).trigger(
                    Button::new(label)
                        .icon(icon)
                        .subtle()
                        .w(px(38.))
                        .disabled(preview)
                        .accessibility_label(label)
                        .on_click(
                            cx.listener(move |pad, _, window, cx| pad.format(command, window, cx)),
                        ),
                )
            }));
        #[cfg(not(target_family = "wasm"))]
        let tools = tools.child(
            Tooltip::new(
                "insert-image-tip",
                format!("Insert image ({})", shortcut("secondary-shift-i", cx)),
            )
            .trigger(
                Button::new("insert-image")
                    .icon(IconName::Image)
                    .subtle()
                    .w(px(38.))
                    .disabled(preview || !Command::InsertImage.available())
                    .accessibility_label("Insert image")
                    .on_click(cx.listener(|pad, _, window, cx| pad.insert_image(window, cx))),
            ),
        );
        let toggle = Button::new("toggle-preview")
            .subtle()
            .label_room(["Preview"])
            .icon(if preview {
                IconName::Edit
            } else {
                IconName::Eye
            })
            .label(if preview { "Edit" } else { "Preview" })
            .on_click(cx.listener(|pad, _, window, cx| pad.run(&Command::Preview, window, cx)));
        let row = h_flex()
            .w_full()
            .h(px(40.))
            .flex_none()
            .px(px(8.))
            .bg(cx.fluent().colors.neutral_background_1)
            .child(self.menu_bar(cx));
        if cfg!(target_family = "wasm") && window.viewport_size().width < px(680.) {
            return v_flex()
                .flex_none()
                .bg(cx.fluent().colors.neutral_background_1)
                .child(row.justify_between().child(toggle))
                .child(tools.h(px(40.)).justify_center());
        }
        row.child(h_flex().flex_1().justify_center().child(tools))
            .child(toggle)
    }

    fn status(&self, window: &Window, cx: &App) -> StatusBar {
        let doc = self.current();
        let state = doc.editor.read(cx);
        let text = state.text();
        let cursor = state.cursor();
        let point = text.offset_to_point(cursor);
        let line = point.row + 1;
        let column = text.slice(cursor - point.column..cursor).len_chars() + 1;
        let count = text.len_chars();
        let unit = if count == 1 {
            "character"
        } else {
            "characters"
        };
        if cfg!(target_family = "wasm") {
            return StatusBar::new("status")
                .separators(true)
                .bg(cx.fluent().colors.neutral_background_1)
                .start(StatusItem::new("count", format!("{count} {unit}")))
                .end(StatusItem::new("storage", "In memory only"));
        }
        // Match the six WinUI status columns, reserving space for padding and separators.
        let unit_width = (window.viewport_size().width - px(88.)) / 7.6;
        StatusBar::new("status")
            .separators(true)
            .bg(cx.fluent().colors.neutral_background_1)
            .start(
                StatusItem::new("position", format!("Ln {line}, Col {column}"))
                    .with_min_width(unit_width * 1.2),
            )
            .start(
                StatusItem::new("count", format!("{count} {unit}"))
                    .with_min_width(unit_width * 1.6),
            )
            .start(StatusItem::new(
                "mode",
                if doc.preview { "Preview" } else { "Markdown" },
            ))
            .end(
                StatusItem::new("zoom", format!("{}%", self.zoom)).with_min_width(unit_width * 0.8),
            )
            .end(
                StatusItem::new(
                    "lines",
                    if doc.encoding.crlf {
                        "Windows (CRLF)"
                    } else {
                        "Unix (LF)"
                    },
                )
                .with_min_width(unit_width * 1.5),
            )
            .end(
                StatusItem::new(
                    "encoding",
                    if doc.encoding.bom {
                        "UTF-8 BOM"
                    } else {
                        "UTF-8"
                    },
                )
                .with_min_width(unit_width),
            )
    }
}

impl Render for Pad {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let doc = self.current();
        let size = 16. * self.zoom as f32 / 100.;
        let body = v_flex()
            .id(("document", doc.editor.entity_id()))
            .flex_1()
            .min_h_0()
            .overflow_hidden();
        let body = if doc.preview {
            body.track_focus(&self.preview_focus)
                .child(super::preview::preview(
                    &doc.editor.read(cx).value(),
                    #[cfg(not(target_family = "wasm"))]
                    doc.path.as_deref(),
                    size,
                    cx,
                ))
        } else {
            // The bare Base textarea inherits the same spacing as Fluent's controls.
            body.font_family(cx.fluent().mono_family.clone())
                .font_features(cx.fluent().mono_font_features.clone())
                .font_weight(super::MONO_WEIGHT)
                .text_size(px(size))
                .line_height(cx.fluent().editor_line_height)
                .child(input::Textarea::new(&doc.editor))
        };
        v_flex()
            .size_full()
            .bg(cx.fluent().colors.neutral_background_2)
            .on_action(cx.listener(Self::run))
            .child(self.title_bar(cx))
            .child(self.toolbar(window, cx))
            .child(body)
            .child(self.status(window, cx))
    }
}
