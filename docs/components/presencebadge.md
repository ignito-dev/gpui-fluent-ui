# PresenceBadge

A presence badge shows whether a person is available, away, busy and so on,
as one small coloured glyph. Use it where a person is named without an
avatar: beside a name in a list, in a status line. On an avatar, use
`Avatar::presence`, which draws the same badge in the avatar's corner. A
presence badge takes no input and has no state.

![Presence badges of each status in each size](images/presencebadge.png)

## Usage

```rust
use gpui_fluent_ui::{
    component::{PresenceBadge, PresenceStatus, Sizable as _},
    *,
};

struct Colleague {
    name: SharedString,
    status: PresenceStatus,
    out_of_office: bool,
}

impl Render for Colleague {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                PresenceBadge::new("presence", self.status)
                    .out_of_office(self.out_of_office)
                    .small(),
            )
            .child(self.name.clone())
    }
}
```

## Variants

| What | Builder | Values |
| --- | --- | --- |
| Status | `PresenceBadge::new(id, PresenceStatus)` | `Available`, `Away`, `Busy`, `DoNotDisturb`, `Offline`, `OutOfOffice`, `Unknown`, `Blocked` |
| Out of office | `out_of_office(bool)` | The person is out of office while in the status |
| Size | `with_badge_size(BadgeSize)` | `Tiny` (6px), `ExtraSmall` (10px), `Small` (12px), `Medium` (16px, default), `Large` (20px), `ExtraLarge` (28px) |
| Size by tier | `small()`, `medium()`, `large()` (`Sizable`) | `BadgeSize::Small`, `Medium`, `Large` |

The sizes have a `Badge`'s names and not its lengths: a presence badge is as
large as its glyph.

What each status draws, and what `out_of_office(true)` makes of it:

| Status | Glyph | Out of office |
| --- | --- | --- |
| `Available` | A green disc with a tick | A green ring with a tick |
| `Away` | A yellow disc with a clock's hands | The out-of-office arrow, in its colour |
| `Busy` | A red disc | A red ring |
| `DoNotDisturb` | A red disc with a bar | A red ring with a bar |
| `Offline` | A grey ring with a cross | The out-of-office arrow, in its colour |
| `OutOfOffice` | A purple ring with an arrow | The same |
| `Blocked` | A red barred ring | The same |
| `Unknown` | A grey ring | The same |

The glyph sits on a disc in the page's colour, so that nothing behind the
badge shows through a ring.

`status()`, `is_out_of_office()`, `edge()` (the badge's edge in pixels),
`glyph()` (the `IconName` it draws) and `status_label()` report what the
builders set. `PresenceBadge` is `Styled`: place it with `absolute()` and an
inset to pin it to the corner of something.

## Keyboard and accessibility

A presence badge is not a tab stop. It is `Role::Image`, named by its status
in the words Fluent uses: "available", "away", "busy", "do not disturb",
"offline", "out of office", "unknown", "blocked", followed by "out of
office" for a person who is that as well ("busy out of office").
`status_label()` is that name.

`accessibility_label(impl Into<SharedString>)` replaces it, for another
language or to say whose presence it is ("Ada is away"). The colour alone
never carries the status: each has its own glyph.

## Differences from Fluent UI React

Fluent's `PresenceBadge` takes a Badge's `appearance`, `color` and `shape`
props and ignores them; there are no such builders here. The `icon` slot is
not replaceable. Fluent has no translated names and neither has this: pass
an `accessibility_label` in another language.

A small glyph is drawn slightly heavier than in the browser, most visibly
at `Tiny`, where a 10px drawing is shown at 6px.
