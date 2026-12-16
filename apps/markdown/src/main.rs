//! A tabbed Markdown editor. Each tab owns its editor, selection and undo history.
extern crate gpui_fluent_ui as gpui;

mod chrome;
mod files;
mod format;
#[cfg(not(target_family = "wasm"))]
mod images;
mod preview;

use std::path::{Path, PathBuf};

#[cfg(not(target_family = "wasm"))]
use gpui::component::TitleBar;
use gpui::{
    base::input::{InputAccessibility, Rope, TextareaState},
    component::DocumentTabsState,
    *,
};

use files::Encoding;
use format::Format;

const MONO_WEIGHT: FontWeight = FontWeight::EXTRA_LIGHT;
#[cfg(not(target_family = "wasm"))]
const DEFAULT_SIZE: (f32, f32) = (920., 780.);

fn setup_editor(cx: &mut App) {
    cx.text_system()
        .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!(
            "../assets/JetBrainsMono-ExtraLight.ttf"
        ))])
        .expect("load JetBrains Mono ExtraLight");
    chrome::setup(cx);
}

fn main() {
    #[cfg(target_family = "wasm")]
    let app = {
        platform::web_init();
        platform::single_threaded_web()
    };
    #[cfg(not(target_family = "wasm"))]
    let app = application();

    app.with_assets(assets::Assets).run(|cx| {
        init(cx).expect("load the bundled fonts");
        setup_editor(cx);
        #[cfg(not(target_family = "wasm"))]
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        #[cfg(target_family = "wasm")]
        let options = WindowOptions::default();
        #[cfg(not(target_family = "wasm"))]
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(DEFAULT_SIZE.0), px(DEFAULT_SIZE.1)),
                cx,
            ))),
            window_min_size: Some(size(px(680.), px(360.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Markdown".into()),
                ..TitleBar::title_bar_options()
            }),
            ..TitleBar::window_options()
        };
        let opening = open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                #[cfg(target_family = "wasm")]
                let pad = Pad::with_document(
                    Some("sample.md".into()),
                    include_str!("../sample.md").replace("\r\n", "\n"),
                    window,
                    cx,
                );
                #[cfg(not(target_family = "wasm"))]
                let mut pad = Pad::new(window, cx);
                #[cfg(not(target_family = "wasm"))]
                if let Some(path) = std::env::args_os().nth(1) {
                    pad.open(Some(path.into()), window, cx);
                }
                pad
            })
        });
        cx.spawn(async move |_| {
            opening.await.expect("open Markdown window");
        })
        .detach();
    });
}

struct Document {
    id: SharedString,
    path: Option<PathBuf>,
    encoding: Encoding,
    editor: Entity<TextareaState>,
    saved: Rope,
    preview: bool,
    _observation: Subscription,
}

impl Document {
    fn new(
        path: Option<PathBuf>,
        text: String,
        encoding: Encoding,
        window: &mut Window,
        cx: &mut Context<Pad>,
    ) -> Self {
        let editor = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx).default_value(text);
            state.set_accessibility(
                InputAccessibility::new(Some(Role::MultilineTextInput))
                    .with_label(Some("Markdown source".into())),
            );
            state.set_editor_paddings(Edges::all(px(20.)));
            state
        });
        // Observe caret movement as well as changes to the document.
        let observation = cx.observe(&editor, |_, _, cx| cx.notify());
        Self {
            id: editor.entity_id().to_string().into(),
            path,
            encoding,
            saved: editor.read(cx).text().clone(),
            editor,
            preview: false,
            _observation: observation,
        }
    }

    fn title(&self, cx: &App) -> SharedString {
        if let Some(name) = self.path.as_deref().and_then(Path::file_name) {
            return name.to_string_lossy().into_owned().into();
        }
        let line: String = self
            .editor
            .read(cx)
            .text()
            .chars()
            .take_while(|c| !matches!(c, '\n' | '\r'))
            .take(48)
            .collect();
        match line.trim() {
            "" => "Untitled".into(),
            title => title.to_owned().into(),
        }
    }

    fn dirty(&self, cx: &App) -> bool {
        self.editor.read(cx).text() != &self.saved
    }
}

struct Pad {
    tabs: Entity<DocumentTabsState>,
    docs: Vec<Document>,
    active: usize,
    preview_focus: FocusHandle,
    zoom: i32,
    busy: bool,
}

#[derive(Clone, Copy)]
enum Close {
    Tab,
    Window,
}

impl Pad {
    #[cfg(not(target_family = "wasm"))]
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_document(None, String::new(), window, cx)
    }

    fn with_document(
        path: Option<PathBuf>,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let pad = Self {
            tabs: cx.new(DocumentTabsState::new),
            docs: vec![Document::new(path, text, Encoding::NATIVE, window, cx)],
            active: 0,
            preview_focus: cx.focus_handle(),
            zoom: 100,
            busy: false,
        };
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            view.update(cx, |pad, cx| pad.can_close_window(window, cx))
                .unwrap_or(true)
        });
        pad.focus(window, cx);
        pad
    }

    fn current(&self) -> &Document {
        &self.docs[self.active]
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current().preview {
            self.preview_focus.focus(window, cx);
        } else {
            self.current()
                .editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
        cx.notify();
    }

    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.docs.push(Document::new(
            None,
            String::new(),
            Encoding::NATIVE,
            window,
            cx,
        ));
        self.active = self.docs.len() - 1;
        self.focus(window, cx);
    }

    fn format(&self, command: Format, window: &mut Window, cx: &mut Context<Self>) {
        if self.current().preview {
            return;
        }
        self.current().editor.update(cx, |editor, cx| {
            let edit = format::format(&editor.value(), editor.selected_range(), command);
            editor.focus(window, cx);
            editor.set_selected_range(edit.range, cx);
            editor.replace(edit.replacement, window, cx);
            editor.set_selected_range(edit.selection, cx);
        });
    }

    #[cfg(not(target_family = "wasm"))]
    fn insert_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.current().preview || images::FORMATS.is_empty() {
            return;
        }
        let id = self.current().id.clone();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Insert image".into()),
        });
        self.busy = true;
        cx.spawn_in(window, async move |pad, cx| {
            let selection = picker
                .await
                .map_err(|e| e.to_string())
                .and_then(|paths| paths.map_err(|e| e.to_string()))
                .map(|paths| paths.and_then(|mut paths| paths.pop()));
            pad.update_in(cx, |pad, window, cx| {
                pad.busy = false;
                if pad.current().id != id || pad.current().preview {
                    return;
                }
                pad.focus(window, cx);
                let path = match selection {
                    Ok(Some(path)) => path,
                    Ok(None) => return,
                    Err(error) => return show_error("Could not select image", &error, window, cx),
                };
                let doc = pad.current();
                let Some(destination) = images::destination(doc.path.as_deref(), &path) else {
                    let formats = images::FORMATS.join(", ");
                    return show_error(
                        "Could not insert image",
                        &format!("Choose a local image ({formats})."),
                        window,
                        cx,
                    );
                };
                doc.editor.update(cx, |editor, cx| {
                    let range = editor.selected_range();
                    let text = editor.value();
                    let label = if range.is_empty() {
                        path.file_stem()
                            .and_then(|name| name.to_str())
                            .unwrap_or("image")
                    } else {
                        &text[range.clone()]
                    };
                    let label = label
                        .replace('\\', "\\\\")
                        .replace('[', "\\[")
                        .replace(']', "\\]");
                    let start = range.start + 2;
                    editor.replace(format!("![{label}]({destination})"), window, cx);
                    editor.set_selected_range(start..start + label.len(), cx);
                });
            })
            .ok();
        })
        .detach();
    }

    #[cfg(not(target_family = "wasm"))]
    fn open(&mut self, path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let picker = path.is_none().then(|| {
            cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("Open".into()),
            })
        });
        cx.spawn_in(window, async move |pad, cx| {
            let path = match picker {
                Some(picker) => picker
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|paths| paths.map_err(|e| e.to_string()))
                    .map(|paths| paths.and_then(|mut paths| paths.pop())),
                None => Ok(path),
            };
            let result = match path {
                Ok(Some(path)) => {
                    cx.background_spawn(async move {
                        let path = path.canonicalize().unwrap_or(path);
                        files::read(&path)
                            .map_err(|e| format!("{}\n{e}", path.display()))
                            .map(|(text, encoding)| Some((path, text, encoding)))
                    })
                    .await
                }
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            };
            pad.update_in(cx, |pad, window, cx| {
                pad.busy = false;
                match result {
                    Ok(Some((path, text, encoding))) => {
                        if let Some(i) = pad
                            .docs
                            .iter()
                            .position(|doc| doc.path.as_ref() == Some(&path))
                        {
                            pad.active = i;
                        } else {
                            let doc = Document::new(Some(path), text, encoding, window, cx);
                            if pad.docs.len() == 1
                                && pad.current().path.is_none()
                                && !pad.current().dirty(cx)
                            {
                                pad.docs.clear();
                            }
                            pad.docs.push(doc);
                            pad.active = pad.docs.len() - 1;
                        }
                        pad.focus(window, cx);
                    }
                    Ok(None) => {}
                    Err(error) => show_error("Could not open file", &error, window, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    #[cfg(not(target_family = "wasm"))]
    fn save(
        &mut self,
        save_as: bool,
        close: Option<Close>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        let doc = self.current();
        let id = doc.id.clone();
        let text = doc.editor.read(cx).text().clone();
        let encoding = doc.encoding;
        let path = doc.path.clone();
        let picker = (save_as || path.is_none()).then(|| {
            let folder = std::env::current_dir().unwrap_or_default();
            let directory = path.as_deref().and_then(Path::parent).unwrap_or(&folder);
            let name = path
                .as_deref()
                .and_then(Path::file_name)
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled.md");
            cx.prompt_for_new_path(directory, Some(name))
        });
        let other_paths: Vec<_> = self
            .docs
            .iter()
            .filter(|doc| doc.id != id)
            .filter_map(|doc| doc.path.clone())
            .collect();
        cx.spawn_in(window, async move |pad, cx| {
            let path = match picker {
                Some(picker) => picker
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|p| p.map_err(|e| e.to_string())),
                None => Ok(path),
            };
            let result = match path {
                Ok(Some(path)) => {
                    cx.background_spawn(async move {
                        let path = path.canonicalize().unwrap_or(path);
                        if other_paths.contains(&path) {
                            return Err("This file is open in another tab.".to_owned());
                        }
                        files::write(&path, &text.to_string(), encoding)
                            .map_err(|e| format!("{}\n{e}", path.display()))?;
                        Ok(Some((path, text)))
                    })
                    .await
                }
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            };
            pad.update_in(cx, |pad, window, cx| {
                pad.busy = false;
                match result {
                    Ok(Some((path, saved))) => {
                        let i = pad.docs.iter().position(|doc| doc.id == id).unwrap();
                        pad.docs[i].path = Some(path);
                        pad.docs[i].saved = saved;
                        // An edit while the picker or write was pending must survive.
                        if let Some(close) = close
                            && !pad.docs[i].dirty(cx)
                        {
                            pad.remove(i, close, window, cx);
                        }
                        cx.notify();
                    }
                    Ok(None) => {}
                    Err(error) => show_error("Could not save file", &error, window, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    // The system asks permission to close. The Linux caption button and
    // the continuation after a save must also remove the window themselves.
    fn can_close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.busy {
            return false;
        }
        if let Some(i) = self.docs.iter().position(|d| d.dirty(cx)) {
            self.close(i, Close::Window, window, cx);
            return false;
        }
        true
    }

    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_close_window(window, cx) {
            window.remove_window();
        }
    }

    fn close(&mut self, i: usize, close: Close, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if !self.docs[i].dirty(cx) {
            self.remove(i, close, window, cx);
            return;
        }
        self.active = i;
        self.focus(window, cx);
        self.busy = true;
        #[cfg(not(target_family = "wasm"))]
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Save changes to {}?", self.current().title(cx)),
            None,
            &["Save", "Discard", "Cancel"],
            cx,
        );
        #[cfg(target_family = "wasm")]
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Discard changes to {}?", self.current().title(cx)),
            Some("This demo only keeps your edits while the tab is open."),
            &["Cancel", "Discard"],
            cx,
        );
        cx.spawn_in(window, async move |pad, cx| {
            let answer = answer.await;
            pad.update_in(cx, |pad, window, cx| {
                pad.busy = false;
                match answer {
                    #[cfg(not(target_family = "wasm"))]
                    Ok(0) => pad.save(false, Some(close), window, cx),
                    Ok(1) => pad.remove(i, close, window, cx),
                    _ => pad.focus(window, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    fn remove(&mut self, i: usize, close: Close, window: &mut Window, cx: &mut Context<Self>) {
        self.docs.remove(i);
        if self.docs.is_empty() {
            if matches!(close, Close::Window) {
                window.remove_window();
            } else {
                self.new_tab(window, cx);
            }
            return;
        }
        self.active = (self.active - usize::from(i < self.active)).min(self.docs.len() - 1);
        self.focus(window, cx);
        if matches!(close, Close::Window) {
            self.close_window(window, cx);
        }
    }
}

#[cfg(not(target_family = "wasm"))]
fn show_error(message: &str, detail: &str, window: &mut Window, cx: &mut App) {
    drop(window.prompt(PromptLevel::Critical, message, Some(detail), &["OK"], cx));
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests;
