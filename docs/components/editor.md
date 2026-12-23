# Editor

The editor shows source text with line numbers, a gutter, indent guides, the
line the caret is on, and diagnostics. Use it for code or other text that is
edited by line; for prose or a form field, use a `Textarea` or an `Input`.
It has no syntax highlighting: the text is in one colour unless the
application installs a highlighter.

![An editor with line numbers and a warning underlined](images/editor.png)

## Usage

The text and everything about it are in an `EditorState` entity, which is
upstream's, re-exported. `Editor` draws it.

```rust
use gpui_fluent_ui::{
    component::editor::{
        Diagnostic, DiagnosticSeverity, Editor, EditorState, InputEvent, Position,
    },
    *,
};

struct Source {
    text: Entity<EditorState>,
    changed: bool,
}

impl Source {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| {
            let mut state = EditorState::new(window, cx).default_value("fn main() {}\n");
            // Zero-based line and column. `default_value` clears the
            // diagnostics, so they go on after the text.
            if let Some(diagnostics) = state.diagnostics_mut() {
                diagnostics.push(
                    Diagnostic::new(
                        Position::new(0, 3)..Position::new(0, 7),
                        "`main` is never called",
                    )
                    .with_severity(DiagnosticSeverity::Warning),
                );
            }
            state
        });
        cx.subscribe(&text, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.changed = true;
                cx.notify();
            }
        })
        .detach();
        Self { text, changed: false }
    }
}

impl Render for Source {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The editor fills its parent: the box sizes it.
        div()
            .w_full()
            .h_96()
            .child(Editor::new(&self.text).accessibility_label("Source of main.rs"))
    }
}
```

`EditorState` has `default_value`, `value`, `set_value`, `selected_range`,
`set_selected_range`, `cursor_position`, `focus`, `line_number(false)`,
`soft_wrap`, `folding(false)` and `diagnostics_mut`. After changing the
diagnostics of a state that is shown, call `cx.notify()` on it. The state
emits `InputEvent`: `Change`, `Focus`, `Blur` and `PressEnter`.

## Variants

`Editor::new(&Entity<EditorState>)` has two builders: `id(impl
Into<ElementId>)` and `accessibility_label(impl Into<SharedString>)`. Every
other choice is on the state.

A diagnostic is underlined in its severity's colour:
`colorStatusDangerForeground1` for an error, `colorStatusWarningForeground1`
for a warning, `colorCompoundBrandForeground1` for information and
`colorNeutralForeground3` for a hint. Its message shows under the range
while the pointer is on it.

The editor uses the theme's monospace family (`theme.mono_family`) and
monospace OpenType features (`theme.mono_font_features`, defaulting to
`[("calt", 0), ("liga", 0)]`) at Body 1's size. It shares
`theme.editor_line_height` with `Textarea`. A 14 px font gets 16 px rows by
default. Use `.line_height(...)` to override one editor, and
`FluentTheme::with_mono_font_features` to change the monospace OpenType
features across the theme. By default, the editor uses the platform's
monospace family. Enable `features = ["bundled-mono-font"]` for JetBrains Mono
NL Regular and Bold (about 203 KB compressed).

> **macOS CoreText shaping cost:** On macOS, ligatured monospace fonts with
> large `GSUB` tables (such as standard JetBrains Mono, which carries 460
> `GSUB` lookups, 154 in `calt`) are expensive for CoreText to shape—around
> 6.1 ms per 54 × 1 KB lines with `calt` enabled versus ~0.58 ms for Menlo on
> Apple M4, and still ~75% slower (~1.0 ms) even with all OpenType features
> disabled because CoreText pays to evaluate the `GSUB` table regardless of
> requested features (Windows DirectWrite is unaffected). `bundled-mono-font`
> therefore embeds **JetBrains Mono NL** (the no-ligature build with no `GSUB`
> table), and `theme.mono_font_features` defaults to
> `[("calt", 0), ("liga", 0)]` so user-chosen or system monospace fonts avoid
> coding ligatures and `calt`/`liga` shaping overhead while keeping `ccmp`,
> `locl`, and `rlig` intact.

### Syntax highlighting

There is none. Base's editor takes a highlighter through a seam and imports
no parser, and upstream's tree-sitter highlighter cannot be put on Base's
editor from outside its crate. An application with a highlighter installs it
with `EditorState::set_highlighter_factory`; the trait and its types are
re-exported from `gpui_fluent_ui::component::editor`: `InputHighlighter`,
`InputHighlighterFactory`, `InputEdit`, `Rope`, `FoldRange` and
`HighlightStyleResolver`. The names its grammar uses are coloured by
`SyntaxColors`: `comment`, `keyword`, `string`, `number`, `function`,
`type`, `attribute` and `punctuation`, from the Fluent palette.
`SyntaxColors::new(&FluentTheme)` builds them and `color(name)` reads one.
In high contrast they are all the text colour.

Folding comes from the same seam, so without a highlighter nothing folds.
So that diagnostics show, the editor installs a highlighter that styles
nothing and folds nothing; an application's own replaces it.

## Keyboard and accessibility

The editor has a `Role::MultilineTextInput` node named by
`accessibility_label`, which holds the keyboard focus. Base handles carets,
selections, undo, indentation and bracket pairing. During composition,
movement and both Tab directions stay in the editor without indenting.
Escape unmarks the text without arming the exit. The keys that copy, cut and
paste are [Input's](input.md#keyboard-and-accessibility).

Tab indents and Shift+Tab outdents, so the keyboard leaves the editor in two
keys: Escape and then Tab moves the focus on to the next stop, and Escape and
then Shift+Tab moves it back to the previous one. If Base handles Escape to
close a menu, dismiss a hover or collapse multiple carets, press Escape
again to arm the exit. The exit lasts until the next key, an edit, a click
in the editor or the focus leaving it.

Press F8 with the caret on an underline to show the diagnostic and announce
its severity, line, column and message. Focus stays in the editor. The next
key, click in the editor, edit or loss of focus dismisses the inspection.
When Base passes Escape on, the editor dismisses a diagnostic shown by F8 or hover and
arms the exit without closing a surrounding dialog. Otherwise the armed
editor passes Escape on to the dialog.

For a keyboard-accessible overview, iterate `state.diagnostics()` and its
entries. Give each diagnostic a button labelled with its severity,
one-based location and message. Use `state.set_cursor_position` with the
entry’s zero-based start to focus the marked text. Rebuild the list when the
set changes. Base clears diagnostics on edit until the application supplies
fresh results. See the [gallery example](../../apps/gallery/src/examples/editor.rs).

The gutter, indent guides and active-line marker are visual aids.

## Upstream and this library

The editor is GPUI Kit's `gpui_base::input::Editor` over `EditorState`, and
none of it is rebuilt: the text, selections and multiple carets, undo,
indentation, bracket pairing, wrapping, scrolling, the line numbers, the
squiggles and the key bindings are upstream's. This library's `Editor` gives
Base the Fluent theme's colours at every frame, and adds the frame around
it, the Fluent scrollbar and diagnostic inspection by pointer or keyboard.

The styled layer's search panel, completion and code-action menus, hover
popover and right-click menu are not brought over. In high contrast the
active line is not marked. Fluent UI React has no code editor, so there is
no reference to compare it with.
