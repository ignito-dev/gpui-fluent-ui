# Build a desktop layout with Planner

From the [repository root](../README.md#build-the-demo-apps), run
`cargo run --locked --release -p fluent-planner` to explore the sample team.
The desktop app saves your workspace and supports profile photos.
The [browser demo](https://ignito-dev.github.io/gpui-fluent-ui/planner/) resets when you reload.

The examples below show how [Planner](../apps/planner/src) uses the
[Fluent 2 design language](https://fluent2.microsoft.design/) for navigation,
layout and interaction.

![Planner's task list in dark mode](captures/planner/dark-task-list.png)

Planner composes the library's controls and takes colours, shadows, radii,
spacing, type and motion from `FluentTheme`. Use the [layout module](layout.md)
for regions and grids. Keep app-specific dimensions such as panel widths in
[layout.rs](../apps/planner/src/layout.rs).

## Workspace modes

The demo badge shortens to “Demo” in narrow windows. Single-user mode
shows the personal title and avatar. The full title remains available to
the operating system when space beside the search box is limited.
The first card in Settings switches workspaces and opens the selected task
list. Each workspace has its own tasks, projects and tags. Appearance and
keyboard shortcuts apply to both.

- **Multi-user demo** opens My tasks for the selected sample person. Switch
  people from the account menu. All changes stay on this device.
- **Single user** opens All tasks. Create a task in the Inbox or make a
  project. Completed replaces Unassigned in navigation, and the editor
  omits the assignee picker. Select the avatar to open Settings and edit
  your name or choose a photo. Blank names use “Planner”. Without a photo,
  the avatar shows initials or a person icon.

See [workspace settings](captures/planner/light-settings.png),
[the empty Inbox](captures/planner/light-personal-inbox.png) and
[profile settings](captures/planner/light-personal-settings.png).
Compare the [personal task list](captures/planner/dark-personal.png)
with an [open task](captures/planner/light-personal-detail.png).

## Design principles

- **Natural on every platform.** One codebase and one look on Windows, macOS
  and Linux, with the window's own buttons where each platform puts them.
  The source has no branch on the platform.
- **Built for focus.** A page has one title, one primary action and one
  region that keeps the width. Neutrals carry every surface, so the few
  colours on a page are the things to act on: the selected destination, the
  primary button, what is overdue or blocked.
- **One for all, all for one.** Light, dark and high contrast are all
  first-class: `apps/planner/tests/pictures.rs` draws every screen in all
  three themes (with showcase captures in `docs/captures/planner/`).
  Nothing is said by colour alone, every control has a name, the
  whole window is reachable from the keyboard, and reduced motion is
  honoured.
- **Unmistakably Fluent.** The three layers, the type ramp, the regular and
  filled icons, the card shadow and the brand colour are Fluent's, used as
  Fluent uses them.

## Color

Neutrals are the surfaces: `neutral_background_4` for the base,
`neutral_background_2` for the page, `neutral_background_1` for cards and
the task panel (`surface.rs`).

The brand colour marks what is selected (the navigation's indicator and
selected glyph, the open task's row, a checked box) and the one primary
action in a view. With a task open that action is the task's own "Mark as
done", and "New task" steps back to a secondary button until the panel
closes.

A status colour means that status and nothing else, and always comes with
words or a glyph. Green is done and red is blocked or overdue. Work that is
neither is neutral (`labels::status_badge`), not the brand colour, which a
person can change in Settings to one that would read as a status. A badge
is a box only where it asks to be looked at: work under way, blocked work,
a high or urgent priority. What has not begun, what is done and the usual
priorities are the word alone, so a long list is not a column of boxes. The Overview's "Overdue" count is red only when it is not zero, and
an empty state's glyph is red only when the region is empty because
something failed.

The workload chart follows the same rules (`overview::load_fills`): two
neutrals for work under way and work not started, both foreground roles so
that the quieter one is still three to one against the card, and red for
blocked work, the only hue in the chart. Every bar has its count written at
its end. High contrast has no neutrals to tell apart, so there the bars
take the library's three chart inks.

A project's colour is identity, not status: its tile (`labels::project_tile`)
is a square `Avatar` in one of Fluent's named avatar colours, the same in
the navigation, on the Overview and beside the project's title.

## Elevation

Fluent tells regions apart by how far they are raised. Planner's window is
three layers: the first two are the library's `AppFrame`, and the cards are
made in `surface.rs`:

| Layer | What is on it | Background | Shadow |
| --- | --- | --- | --- |
| Base | title bar, navigation | `neutral_background_4` | none |
| Page | the screen that is showing | `neutral_background_2` | none; a hairline and a rounded corner toward the navigation |
| Card | the task list, a count, a project, the workload, a group of settings, a kind of search result | `neutral_background_1` | `shadow_4` (a `Card`; `shadow_8` while a card that can be pressed is hovered) |

The task panel is an inline `Drawer` at the page's end: the card's neutral,
flat, with a stroke toward the list, as Fluent's inline drawer is. Menus,
date pickers and comboboxes float at `shadow_16`, toasts at `shadow_8` and
dialogs at `shadow_64` over a dimmed window; those are their components'
own.

High contrast paints every neutral black and shows no shadow, so the layers
are told apart there by strokes: the roles used for the page's edge and a
card's edge are a visible line in high contrast and nothing, or nearly
nothing, in the other two themes.

## Iconography

One family (Fluent System Icons, through `IconName`), one size in each
context: 20 in the navigation, the control's own size in a button or a
field.

Regular at rest, filled while selected: every destination in the navigation
has both halves of its glyph (`app.rs`, `render_navigation`). A project's
row has its tile where a glyph would be. In high contrast a selected row
keeps the regular glyph; see "Found on the way".

No glyph stands alone without a name: the title bar's toggle, a row's menu
button and the panel's close button are each named for assistive
technology, and the first two have a tooltip.

## Layout

Planner is laid out with the library's layout module
(`gpui_fluent_ui::component::layout`, [its page](layout.md)) and keeps no
layout number of its own: the window is an `AppFrame`, every screen is a
`Page`, the Overview's cards are on a `Grid`, and every gap is a `Space`
step. What `layout.rs` still holds is the width of Planner's own things: the
task panel, the search box, a filter, the list's columns.

The rule, which is the library's:

| What | Value |
| --- | --- |
| Base unit | 4. Every edge Planner places is on a 4px row counted from the window's top |
| Title bar | 48 (`TitleBar::tall()`): it holds a search box and the account, as Windows 11's bar does when it holds either |
| Navigation | 260 wide (`NAVIGATION_WIDTH`) |
| Task panel | Up to 400 wide, overlaid when the list would have less than 480 left |
| Page margin, every side | 16 in a small page, 24 from medium to x-large, 32 from xx-large up |
| Columns and gutter | 4 columns in a small page, 8 in a medium one, 12 above; the gutter between columns and between rows of cards is 16, and 24 from xx-large up |
| Title to the line under it | 4 (`rhythm::TITLE`) |
| Section heading to what it heads | 12 (`rhythm::HEADING`) |
| A message over the list it is about | 16 (`rhythm::GROUP`) |
| Page heading to the first section, and section to section | 24 (`rhythm::SECTION`) |
| Card padding, and the gap between a card's children | 12: Fluent's medium `Card`. 8 at the compact density, its small one |
| Reading width | 720 (`READING_WIDTH`): Settings and search results |

| Size class | Page width | Where Planner is in it |
| --- | --- | --- |
| Small | 320 to 479 | Phone viewports in portrait |
| Medium | 480 to 639 | Wider phones and the default window with a task open |
| Large | 640 to 1023 | The smallest native window, even with a task open |
| X-large | 1024 to 1365 | The default window |
| Xx-large, xxx-large | 1366 and up | A wide or maximised window |

The window opens at 1284 by 800, with the navigation beside the narrowest
x-large page (`layout::window_default`). The native minimum is 640 by 600, the
width of the narrowest large page (`layout::window_minimum`). The task
panel sits beside the list only when the list can keep at least 480 pixels
(`layout::panel_inline_width`).

Inside a card the steps are Planner's names for the same ramp
(`metrics::Space`), each one step tighter at the compact density.

Content adapts to the page by Fluent's responsive techniques:

- **Resize.** A count on the Overview spans three of twelve columns, four of
  eight, or two of four: always a share of the row that leaves the cards
  equal. The task list's title column takes what the others leave.
- **Reflow.** The task list's filters are one line where they fit and equal
  columns where they do not, so every line of them ends where the list
  does. A page's commands go under its title where one line would leave the
  title less than half of it.
- **Reposition.** From an x-large page up the projects and the workload are
  side by side, six columns each; below it the workload is under the
  projects, across the page.
- **Show and hide.** The task list drops columns, least useful first, as it
  narrows (`layout::Columns`); every dropped value is in the task panel.
  The navigation can be hidden from the title bar.

`apps/planner/tests/layout.rs` measures every view at three window sizes
and at the compact density. It checks each measurement against the
library’s `LayoutCheck` rules.
Its exceptions are named in it, each with its reason. `PLANNER_GRID=1` draws
the grid over the pictures `tests/pictures.rs` writes, and over the window of
a debug build of Planner.

Where a component's own metrics are off the four-pixel grid, the component
is left as Fluent draws it and the page absorbs the difference:

| Component | Measurement | What Planner does |
| --- | --- | --- |
| `Field` with no hint | 24 label, 2, then the control: 2px off | Nothing; Settings' card ends 2px off a row, the test's named exception |
| `DataGrid` row | 44 cells and a 1px line: 45 (35 small) | The grid fills its card, so the card's edges are on the grid and the rows drift inside it |
| `Divider` | 1px | Not used between groups; space parts them |
| `ProgressBar` | 2px | A project's caption, a 6px step and the bar make 24 |
| `Breadcrumb` item | Its label starts 7px in (a 1px stroke and a 6px inset) | Nothing; the breadcrumb's hover box starts on the page's margin and its words 7px after it |
| `Drawer` | Pads itself 24 | Nothing; in a small page, whose margin is 16, the page's title is 8px higher than the panel's |

## Material

Fluent's materials are Mica, behind a window's base layer on Windows 11,
and Acrylic, behind transient surfaces such as menus. Both let what is
behind show through, and both have a solid fallback: the neutral layer
colours.

**Planner uses the solid layer colours on every platform, and no material.**
That is a decision made from what a GPUI window can do, read from GPUI's
source at the version this workspace pins (`gpui` 0.3.0):

| Platform | What `Window::set_background_appearance` can do | Why Planner does not use it |
| --- | --- | --- |
| Windows | `MicaBackdrop` and `MicaAltBackdrop` set `DWMWA_SYSTEMBACKDROP_TYPE` (`gpui_platform_windows`, `window.rs`). It returns without doing anything on a build before 22621. | GPUI does not tell the application whether the backdrop was granted, so there is nothing to choose the solid fallback by: a transparent base on an older build, or with transparency effects turned off, would be a hole. |
| macOS | `Blurred` blurs what is behind the window (`gpui_platform_macos`, `window.rs`). | It is not Mica: it blurs the windows behind, where Mica samples the desktop wallpaper once. Calling it Mica would be imitating one material with another. |
| Linux | On Wayland `Blurred` asks the compositor to blur, through `ext-background-effect` or KDE's blur protocol, where the compositor has one (`gpui_platform_linux`, `linux/wayland/window.rs`). On X11 the window can only be made transparent. | No material is promised. |

Three things hold on every platform besides. GPUI has no backdrop blur for
an element inside a window, so there is no Acrylic for a menu or a popover
to use. The library's `Root` paints an opaque canvas under an application
and its `Nav` paints opaque rows, so a base layer that lets a material
through would need both changed. And Planner's source has no branch on the
platform, which a material that exists on one of them would need.

So the base layer is `neutral_background_4`, which is what Fluent falls back
to, and it is not tinted, graded or textured to look like anything else.
High contrast uses no material in Fluent either. If GPUI comes to report
whether a backdrop was granted, Mica behind the base layer on Windows is
the one material worth adding: `surface::base` is the one place it would
go.

## Motion

Motion says what changed and where it came from, and nothing moves for
decoration. Most of it is a component's own, from the theme's duration and
curve tokens: the task panel and a dialog enter and leave, a menu, a date
picker and a toast arrive, a progress bar and the bars of the workload chart
grow to their values, and the skeleton of a workspace being read pulses
until the workspace is there, which is the only thing that repeats.

Planner adds one transition, in `motion.rs`: a page fades in when it
replaces another, on `duration.normal` and `curve.decelerate_mid`. Fluent
gives a change between top-level pages a fade and no travel, because
neither page comes from anywhere. It is drawn as a veil of the page's
colour lifting off the page, so a screen keeps its state across it and a
press lands where it was aimed at any moment of it.

When the system asks for reduced motion there is no veil, and the
components' transitions stand still. The picture tests ask for reduced
motion, which is why every picture is the same on every run.

## Shapes

Radii come from the theme by the size and kind of the thing: `radius.small`
for a bar of the chart, `radius.medium` for controls and for a count or a
project card, `radius.large` for the larger cards that hold a region,
`radius.xlarge` for the page's corner toward the navigation, and a circle
for a person. A project's tile is a rounded square, so that a project is
never mistaken for a person.

Nested corners agree: a card's corner is larger than that of any control in
it. Fluent leaves corners square at the screen's edge, and the page's other
corners are the window's own. Every line is `stroke.thin`; the focus ring
is the components' `stroke.thick`.

## Typography

One ramp, Fluent's, through `Text` and `TextRole`:

| Role | Where |
| --- | --- |
| Title 3 | a page's title: the one title in the window |
| Title 1 | the Overview's four counts, the only type larger than the title, because the number is the card |
| Subtitle 1 | the task panel's and a dialog's title |
| Subtitle 2 | a section's heading on a page, an empty state's title |
| Body 1 Strong | a project's name on its card, a search result's title, the checklist's heading |
| Body 1 | everything that is read |
| Caption 1 | what qualifies something else: a due date, a count of tasks done, a person's totals |

Weight and colour carry emphasis; nothing is underlined or set in capitals.
Secondary text is `neutral_foreground_2` or `3`, never a lighter weight.
Numbers that are compared are aligned: the counts are in one row at one
size, a card's percentage is at the end of the line over its bar, and each
bar of the chart has its count at its end on one scale.

## States

- **Empty.** A region with nothing in it says what is missing, why, and the
  one thing to do about it (`form::EmptyState`), inside the card the content
  would be in. A list its filters have emptied offers "Clear filters" there
  and nowhere else: the button at the end of the filters, which is the way
  out while the list has rows, is left out, so the page does not hold one
  command twice under one name.
- **Loading.** While the workspace is read the window shows the shape of
  what is coming, on the layers it will be drawn on (`app.rs`,
  `render_loading`).
- **Failed.** A workspace that cannot be opened is an empty state with a
  red glyph, the reason in words and "Try again"; a save that failed is a
  message bar over the page with "Save again".
- **Compact.** Controls at Fluent's small size and every gap one step down
  the ladder (`metrics.rs`).
- **Phone viewports.** Below the native minimum in either dimension, the
  title bar gives search the space between navigation and the account.
  Task details fit the viewport and can be dismissed with the close button.
  Below 480 pixels wide or 600 tall, use **Filters** to show the filter
  controls and **…** for project actions. Short pages scroll so the list
  remains reachable when filters are open. On small pages, search results
  put the project and status below the title.
- **The smallest native window.** At 640 by 600 the navigation folds into an overlay
  drawer and the task panel opens over the list. The list keeps the full
  width of the window.

## High-contrast navigation

![Planner in high contrast with a task open beside the list](captures/planner/high-contrast-task-detail.png)

Use more than colour to mark the selected page. Planner combines a navigation
indicator with a bold label. See the [selection colour guide](high-contrast-rows.md)
for custom row content.
