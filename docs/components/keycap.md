# Keycap

Key caps: a keyboard shortcut drawn as one cap a key, in the names of the
platform the application runs on (`Ctrl` `Shift` `K` on Windows and Linux,
`⌃` `⇧` `K` on macOS). Use it where a shortcut is shown on its own, as a
sheet of shortcuts or a shortcut field does. Where a shortcut is a line of
text beside something else (a menu item's shortcut, a tooltip), use
`shortcut_label` instead, which spells the same shortcut as text.

![Key caps in Windows's, macOS's and Linux's names](images/keycap.png)

## Parts and tokens

Fluent UI React has no key cap. The anatomy follows PowerToys' shortcut
control and Fluent's own tokens; every number below is asserted by
`crates/fluent-components/tests/keycap.rs`.

| part | state | token | px |
| --- | --- | --- | --- |
| cap height | | caption1 line height + 2 × `spacingVerticalXXS` | 16 + 2 × 2 = 20 |
| cap width | | at least its height; otherwise the name and `spacingHorizontalSNudge` either side | ≥ 20; 6 |
| cap stroke | | `strokeWidthThin`, drawn inside the padding | 1 |
| cap corners | | `borderRadiusMedium` | 4 |
| cap fill | rest | `colorNeutralBackground3` | |
| cap stroke colour | rest | `colorNeutralStroke1` | |
| name | rest | caption1 (12/16, regular), `colorNeutralForeground1` | |
| cap fill | disabled | `colorNeutralBackgroundDisabled` | |
| cap stroke colour | disabled | `colorNeutralStrokeDisabled` | |
| name | disabled | `colorNeutralForegroundDisabled` | |
| gap between the caps of a keystroke | | `spacingHorizontalXS` | 4 |
| gap between the keystrokes of a chord | | `spacingHorizontalM` | 12 |

The part ids are `keycap::part::KEYSTROKE` (one keystroke's caps) and
`keycap::part::KEY` (one cap), each numbered from 0: `(part::KEY, 2)` is the
third cap of its keystroke.

## Usage

```rust
use gpui_fluent_ui::{
    component::{Keycap, Text},
    *,
};

struct Shortcuts;

impl Render for Shortcuts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `secondary` is Command on macOS and Ctrl elsewhere.
        let os = cx.platform_info().os;
        let save = Keystroke::parse_with_os("secondary-s", os).expect("a keystroke");
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(Text::new("Save"))
            .child(Keycap::new(save))
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| One keystroke | `Keycap::new(Keystroke)` | `Keystroke::parse("ctrl-shift-k")` |
| A chord | `Keycap::chord(impl IntoIterator<Item = Keystroke>)` | `ctrl-k`, then `ctrl-c`: two groups of caps, 12px apart |
| An action's shortcut | `Keycap::for_action(&dyn Action, Option<&FocusHandle>, &Window) -> Option<Keycap>` | The binding of highest precedence, where the handle is focused or where focus is now; `None` if nothing binds it |
| Whose names | `with_os(OperatingSystem)` | The running platform's by default (`cx.platform_info().os`); `Windows`, `Mac`, `Linux` |
| Disabled | `disabled(bool)` | The disabled colours, for a shortcut of a control that cannot be used now |
| Id | `with_id(impl Into<ElementId>)` | The parts are observed under it |

`Keycap` is `Styled`. Readers: `keystrokes()`, `os()`, `is_disabled()`,
`is_presentational()`.

The same shortcut as text:

| Function | Gives |
| --- | --- |
| `shortcut_label(&Keystroke, OperatingSystem) -> SharedString` | `Ctrl+Shift+K` on Windows and Linux, `⌃⇧K` on macOS |
| `chord_label(&[Keystroke], OperatingSystem) -> SharedString` | each keystroke so, a space between: `Ctrl+K Ctrl+C` |
| `action_shortcut(&dyn Action, Option<&FocusHandle>, &Window, &App) -> Option<SharedString>` | the shortcut bound to an action, in the running platform's names |
| `keycap::action_keystrokes(&dyn Action, Option<&FocusHandle>, &Window) -> Option<Vec<Keystroke>>` | the keystrokes bound to an action |
| `keycap::key_names(&Keystroke, OperatingSystem) -> Vec<SharedString>` | the name on each cap |

The names, in each platform's order:

| | Windows | Linux | macOS |
| --- | --- | --- | --- |
| modifiers, in order | `Fn` `Win` `Ctrl` `Alt` `Shift` | `Fn` `Super` `Ctrl` `Alt` `Shift` | `fn` `⌃` `⌥` `⇧` `⌘` |
| as text | joined by `+` | joined by `+` | written together |
| Enter, Escape, Backspace, Delete, Tab | `Enter` `Esc` `Backspace` `Delete` `Tab` | the same | `↩` `⎋` `⌫` `⌦` `⇥` |
| arrows | `Up` `Down` `Left` `Right` | the same | `↑` `↓` `←` `→` |
| Page Up, Page Down, Home, End | `Page Up` `Page Down` `Home` `End` | the same | `⇞` `⇟` `↖` `↘` |
| a letter, a function key | `K`, `F5`; `ß`, whose capital is two letters, stays as typed | the same | the same |

GPUI finds an action's binding in the frame drawn last, so `for_action`,
`action_keystrokes` and `action_shortcut` find nothing for a focus handle
whose element is drawn for the first time in the frame being drawn.

## Keyboard and accessibility

Key caps take no input and are not a tab stop. A `Keycap` is a label in the
accessibility tree whose value is the shortcut in words: `Ctrl+Shift+K`, or on
macOS `Control+Option+Shift+Command+K`, the symbols spelled out.

- `accessibility_label(impl Into<SharedString>)` replaces those words.
- `presentational(true)` leaves the caps out of the tree, for caps inside a
  control that already names its shortcut in its accessible description.

Each shortcut gets its own label, even when a loop draws the same shortcut
twice. Like `Text`, a `Keycap` without an id takes its place in layout order
at the line that made it. If the shortcuts can change order, give each row
an id or use `Keycap::with_id` so the label moves with its shortcut.

## Design decisions

- **One cap a key, no `+` between them.** PowerToys and the Windows
  keyboard settings draw a shortcut so; the `+` is in the text form only.
- **4px between caps, 12px between keystrokes of a chord.** At 2px two 1px
  strokes nearly touch and the caps read as one block in the high-contrast
  theme; a 3:1 ratio (12px vs 4px) separates a chord's two keystrokes at a
  glance.
- **6px horizontal padding (`spacingHorizontalSNudge`).** Clears the 4px
  `borderRadiusMedium` corner curve so multi-character names (`Ctrl`, `Shift`,
  `Page Down`) do not crowd the cap's border.
- **`borderRadiusMedium`.** A Fluent button's corners, so a cap sitting
  next to a button reads as the same family.
- **The names are this library's, not GPUI's `Keystroke::display`**, which
  spells a keystroke as it is parsed (`ctrl-shift-K`), writes Control as `^`
  on macOS and puts Command before Shift, where Apple's order is ⌃⌥⇧⌘.
- **macOS's symbols need a font that has them.** Inter has every symbol.
  With Selawik, GPUI falls back to a system font for those glyphs.
