# Testing an application

Turn on `test-support` for tests only, with the same version as the project's
dependency:

```toml
[dev-dependencies]
gpui-fluent-ui = { version = "=0.3.6-alpha", features = ["test-support"] }
```

A UI test opens the real view in a headless window, finds elements by the ids
you gave them and drives them with native events. This is a whole test file,
such as `tests/editor.rs`:

```rust,ignore
//! A UI test of an application's view.

// The test macro writes paths into a crate named `gpui`.
extern crate gpui_fluent_ui as gpui;

// Name what you import: a glob would bring GPUI's `test` in place of Rust's.
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::component::Button;
use gpui_fluent_ui::test::TestWindowExt as _;
use gpui_fluent_ui::{
    AppContext as _, Context, IntoElement, Render, TestAppContext, Window, px, size,
};

struct Editor {
    saves: usize,
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("save")
            .label("Save")
            .on_click(cx.listener(|this, _, _, cx| {
                this.saves += 1;
                cx.notify();
            }))
    }
}

#[gpui_fluent_ui::test]
fn a_click_saves(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_fluent_ui::init(cx).expect("the bundled font must load"));
    let view = cx.new(|_| Editor { saves: 0 });
    let window = cx.open_window(size(px(400.), px(300.)), {
        let view = view.clone();
        |window, cx| Root::new(view, window, cx)
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("save", cx);
    })
    .expect("the window is open");
    view.read_with(cx, |view, _| assert_eq!(view.saves, 1));
}
```

A facade-only application needs both lines at the top. Without the alias the
macro fails with "cannot find module or crate `gpui`"; with a glob import,
"recursion limit reached while expanding `#[test]`".

- `window.find(id)` needs exactly one element drawn under that id; for a
  repeated id, `window.within(parent).find(id)`. It gives an
  `ElementSnapshot`: bounds, and what is announced (`label`, `disabled`,
  `selected`, `checked`).
- An element of your own is found only if it calls `test_support()`
  (`base::TestSupportExt`).
- Assert what the user gets: state, names, focus. Not pixels.
- `gpui_fluent_ui::test::LayoutCheck` asserts spacing and grid rules.

For the rest of GPUI's test harness (time, async work, keys), use the
`gpui-kit` skill.
