use super::{DEFAULT_SIZE, Pad};
use crate::chrome;
use gpui::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, init, px, size};
use gpui::{base::Root, test::TestWindowExt as _};

fn launch(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Pad>) {
    launch_with(cx, Pad::new)
}

fn launch_with(
    cx: &mut TestAppContext,
    create: impl FnOnce(&mut gpui::Window, &mut gpui::Context<Pad>) -> Pad,
) -> (AnyWindowHandle, Entity<Pad>) {
    cx.update(|cx| {
        init(cx).unwrap();
        chrome::setup(cx);
    });
    let mut pad = None;
    let window = cx
        .open_window(
            size(px(DEFAULT_SIZE.0), px(DEFAULT_SIZE.1)),
            |window, cx| {
                let view = cx.new(|cx| create(window, cx));
                pad = Some(view.clone());
                Root::new(view, window, cx)
            },
        )
        .into();
    settle(cx, window);
    (window, pad.unwrap())
}

/// Render the two documentation images using the editor's own UI and code fonts.
/// On Linux the offscreen renderer can run on the standard test harness thread.
#[cfg(target_os = "linux")]
#[test]
fn sample_pictures() {
    use std::{cell::OnceCell, path::Path, rc::Rc};

    use fluent_snapshot::{Harness, Spec, Target};
    use gpui::theme::FluentAppearance;

    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = std::env::var_os("MARKDOWN_PICTURES").map(|path| dir.join("../..").join(path));
    let spec = Spec::new()
        .theme(FluentAppearance::Dark)
        .viewport(DEFAULT_SIZE.0, DEFAULT_SIZE.1)
        .fill_window(true);
    let pad = Rc::new(OnceCell::new());
    let view = pad.clone();
    Harness::for_app()
        .expect("start the offscreen renderer")
        .session_view(
            spec,
            move |window, cx| {
                super::setup_editor(cx);
                let editor = cx.new(|cx| {
                    let mut pad = Pad::new(window, cx);
                    pad.open(Some(dir.join("sample.md")), window, cx);
                    pad
                });
                view.set(editor.clone()).ok();
                editor.into()
            },
            |session| {
                let editor = pad.get().expect("the editor opened");
                session.read(|_, cx| {
                    let doc = editor.read(cx).current();
                    assert_eq!(doc.title(cx), "sample.md");
                    assert_eq!(doc.editor.read(cx).value(), include_str!("../sample.md"));
                    assert!(!doc.preview);
                })?;
                let source = session.capture()?;
                session.click(&Target::element("toggle-preview"))?;
                session.hover(&Target::point(0., 0.))?;
                session.read(|_, cx| assert!(editor.read(cx).current().preview))?;
                let preview = session.capture()?;
                assert!(
                    source.image != preview.image,
                    "preview must repaint the window"
                );
                if let Some(output) = output {
                    source.save(output.join("source.png"))?;
                    preview.save(output.join("preview.png"))?;
                }
                Ok(())
            },
        )
        .expect("render the Markdown sample");
}

fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    cx.update_window(window, |_, window, cx| window.click(id, cx))
        .unwrap();
    settle(cx, window);
}

fn keys(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    let modifier = if cfg!(target_os = "macos") {
        "cmd-"
    } else {
        "ctrl-"
    };
    cx.simulate_keystrokes(window, &keys.replace("mod-", modifier));
    settle(cx, window);
}

#[gpui::test]
fn embedded_sample_can_be_edited_previewed_and_undone_in_memory(cx: &mut TestAppContext) {
    let sample = include_str!("../sample.md").replace("\r\n", "\n");
    let (window, pad) = launch_with(cx, |window, cx| {
        Pad::with_document(Some("sample.md".into()), sample.clone(), window, cx)
    });
    keys(cx, window, "mod-a");
    cx.simulate_input(window, "A");
    click(cx, window, "toggle-preview");
    cx.update(|cx| {
        let doc = pad.read(cx).current();
        assert_eq!(doc.title(cx), "sample.md");
        assert_eq!(doc.editor.read(cx).value(), "A");
        assert!(doc.preview && doc.dirty(cx));
    });
    click(cx, window, "toggle-preview");
    keys(cx, window, "mod-z");
    cx.update(|cx| {
        let doc = pad.read(cx).current();
        assert_eq!(doc.editor.read(cx).value(), sample.as_str());
        assert!(!doc.preview && !doc.dirty(cx));
    });
}

#[gpui::test]
fn source_line_height_follows_zoom(cx: &mut TestAppContext) {
    let (window, pad) = launch(cx);
    let editor = cx.update(|cx| pad.read(cx).current().editor.clone());
    for (shortcut, height) in [("mod-0", 19.), ("mod-=", 21.), ("mod-0", 19.)] {
        keys(cx, window, shortcut);
        cx.update(|cx| assert_eq!(editor.read(cx).line_height(), Some(px(height))));
    }
}

#[gpui::test]
fn formatting_preview_and_tab_history(cx: &mut TestAppContext) {
    let (window, pad) = launch(cx);
    cx.simulate_input(window, "Café");
    keys(cx, window, "mod-a");
    click(cx, window, "Bold");
    click(cx, window, "toggle-preview");
    cx.update(|cx| {
        let doc = pad.read(cx).current();
        assert!(doc.preview);
        assert!(doc.dirty(cx));
        assert_eq!(doc.editor.read(cx).value(), "**Café**");
    });
    keys(cx, window, "mod-n");
    cx.simulate_input(window, "Second");
    keys(cx, window, "ctrl-tab");
    assert!(cx.update(|cx| pad.read(cx).current().preview));
    keys(cx, window, "mod-shift-v");
    click(cx, window, "edit");
    click(cx, window, "Undo");
    cx.update(|cx| {
        let pad = pad.read(cx);
        assert_eq!(pad.current().editor.read(cx).value(), "Café");
        assert_eq!(pad.docs[1].editor.read(cx).value(), "Second");
    });
}

#[gpui::test]
fn open_save_and_cancel_closing_a_modified_tab(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "# Notes\r\n").unwrap();
    let (window, pad) = launch(cx);
    keys(cx, window, "mod-o");
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    settle(cx, window);
    cx.update(|cx| {
        let pad = pad.read(cx);
        assert_eq!(pad.docs.len(), 1);
        assert_eq!(pad.current().editor.read(cx).value(), "# Notes\n");
        assert!(!pad.current().dirty(cx));
    });
    keys(cx, window, "mod-a");
    cx.simulate_input(window, "Draft");
    keys(cx, window, "mod-w");
    cx.simulate_prompt_answer("Cancel");
    settle(cx, window);
    assert!(cx.update(|cx| pad.read(cx).current().dirty(cx)));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Notes\r\n");
    keys(cx, window, "mod-w");
    cx.simulate_prompt_answer("Save");
    settle(cx, window);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "Draft");
    assert!(cx.update(|cx| pad.read(cx).current().path.is_none()));
}

#[gpui::test]
fn cancelled_save_as_keeps_the_active_document(cx: &mut TestAppContext) {
    let (window, pad) = launch(cx);
    cx.simulate_input(window, "Keep this");
    keys(cx, window, "mod-w");
    cx.simulate_prompt_answer("Save");
    settle(cx, window);
    cx.simulate_new_path_selection(|_| None);
    settle(cx, window);
    cx.update(|cx| {
        let doc = pad.read(cx).current();
        assert!(doc.dirty(cx));
        assert_eq!(doc.editor.read(cx).value(), "Keep this");
    });
    keys(cx, window, "mod-w");
    cx.simulate_prompt_answer("Discard");
    settle(cx, window);
    assert!(!cx.update(|cx| pad.read(cx).current().dirty(cx)));
}

#[gpui::test]
fn full_height_tabs_extend_below_the_caption(cx: &mut TestAppContext) {
    use gpui::component::{TitleBar, documenttabs::part};

    let (window, pad) = launch(cx);
    cx.simulate_input(window, "Test");
    settle(cx, window);
    cx.update_window(window, |_, window, cx| {
        let doc = pad.read(cx).current();
        assert_eq!(doc.title(cx), "Test");
        let strip = window.find("documents").bounds();
        let tab = window.find(part::tab(&doc.id)).bounds();
        assert_eq!(
            TitleBar::content_bounds(window).top(),
            strip.top() + px(32.)
        );
        assert_eq!(tab.top(), strip.top() + px(8.));
        assert_eq!(tab.size.height, px(32.));
        assert_eq!(tab.bottom(), strip.bottom());
    })
    .unwrap();
}

#[gpui::test]
fn changes_during_save_as_stay_dirty(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("draft.md");
    let (window, pad) = launch(cx);
    cx.simulate_input(window, "First");
    keys(cx, window, "mod-shift-s");
    cx.simulate_input(window, " edit");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    settle(cx, window);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "First");
    cx.update(|cx| {
        let doc = pad.read(cx).current();
        assert_eq!(doc.title(cx), "draft.md");
        assert!(doc.dirty(cx));
        assert_eq!(doc.editor.read(cx).value(), "First edit");
    });
    keys(cx, window, "mod-s");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "First edit");
    assert!(!cx.update(|cx| pad.read(cx).current().dirty(cx)));
}

#[cfg(feature = "png")]
#[gpui::test]
fn insert_image_uses_selection_and_relative_path_as_one_undo_step(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let doc = dir.path().join("trip.md");
    let photo = dir.path().join("coast view.png");
    std::fs::write(&doc, "Café").unwrap();
    let (window, pad) = launch(cx);
    keys(cx, window, "mod-o");
    cx.simulate_path_prompt_response(|_| Some(vec![doc]));
    settle(cx, window);
    keys(cx, window, "mod-a");
    click(cx, window, "insert-image");
    cx.simulate_path_prompt_response(|_| Some(vec![photo]));
    settle(cx, window);
    let editor = cx.update(|cx| pad.read(cx).current().editor.clone());
    cx.update(|cx| {
        let state = editor.read(cx);
        let text = state.value();
        assert_eq!(text, "![Café](coast%20view.png)");
        assert_eq!(&text[state.selected_range()], "Café");
    });
    keys(cx, window, "mod-z");
    assert_eq!(cx.update(|cx| editor.read(cx).value()), "Café");
    keys(cx, window, "mod-shift-i");
    cx.simulate_path_prompt_response(|_| None);
    settle(cx, window);
    assert_eq!(cx.update(|cx| editor.read(cx).value()), "Café");
}

#[cfg(feature = "png")]
#[gpui::test]
fn unsaved_tab_inserts_an_absolute_image_and_selects_the_escaped_stem(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("Coast [1].png");
    let (window, pad) = launch(cx);
    keys(cx, window, "mod-shift-i");
    cx.simulate_path_prompt_response(|_| Some(vec![photo.clone()]));
    settle(cx, window);
    cx.update(|cx| {
        let editor = pad.read(cx).current().editor.read(cx);
        let text = editor.value();
        assert_eq!(&text[editor.selected_range()], r"Coast \[1\]");
        let tree = markdown::to_mdast(&text, &markdown::ParseOptions::gfm()).unwrap();
        let paragraph = &tree.children().unwrap()[0];
        let markdown::mdast::Node::Image(image) = &paragraph.children().unwrap()[0] else {
            panic!("expected an image");
        };
        assert_eq!(image.alt, "Coast [1]");
        assert_eq!(super::images::resolve(None, &image.url), Some(photo));
    });
}
