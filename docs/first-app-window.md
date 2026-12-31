# Your first app window

This guide walks through one small application, a job board for a bicycle
workshop. It needs `gpui-fluent-ui` 0.3.6-alpha or later. Its source is
[app_shell.rs](../crates/gpui-fluent-ui/examples/app_shell.rs), with the open
job's pane in [detail.rs](../crates/gpui-fluent-ui/examples/app_shell/detail.rs)
and the sample data and icon in
[jobs.rs](../crates/gpui-fluent-ui/examples/app_shell/jobs.rs). Copy all three
as a start and leave out the three lines that declare `mod tests`, or copy
[tests.rs](../crates/gpui-fluent-ui/examples/app_shell/tests.rs) too and give
your package a `test-support` feature that turns on the library's. Run it from
the repository:

```sh
cargo run -p gpui-fluent-ui --example app_shell
```

![The job board: navigation with counts, a toolbar, a list of jobs and the open job's details](images/app-shell-light.png)

![The same window in the dark theme, on the Edit tab of the open job](images/app-shell-dark.png)

## Start the application

`main` does four things, and every Fluent application does the same:

1. `with_assets(Assets)` serves the library's icons. The application's own
   icon needs no asset source: `Icon::from_svg` takes its bytes. See
   [Icon](components/icon.md).
2. `gpui_fluent_ui::init` sets up the components and registers the fonts.
3. `TitleBar::window_options()` leaves the window's caption to the
   application.
4. `open_window` opens the window with the `Root` that dialogs, menus and
   tooltips need.

## Lay out the window

`AppFrame` holds the [title bar](components/title_bar.md), the navigation and
the page. In a window narrower than `SizeClass::XLarge` it folds the
navigation into a drawer, which the `NavigationToggle` opens. See
[Layout](layout.md).

The [`Nav`](components/nav.md) shows what you give it. The destination shown
and the open categories are fields of the view, and `on_select` asks you to
change them. `count` puts a number at the end of a row, and the number is part
of what a screen reader says.

## Show commands

A [`Toolbar`](components/toolbar.md) is one row of commands that the arrow
keys move through. A command that cannot run is disabled and stays where it
is. Its icon is dimmed with it, also when it is one of your own, because it
was given as an `Icon` to `icon`.

## List and details

The [`Splitter`](components/splitter.md) reports the list's width, which the
view keeps.

The [`List`](components/list.md) keeps its rows and selection in a
`ListState`. The view gives it new rows when the jobs change and shows the job
that `SelectionChange` names. `content` draws two lines in each row, while the
row's label stays its spoken name. `selection_indicator(false)` marks the open row without a check
box.

When there is nothing to show, say so. The library has no empty state
component; `empty_state` is a few lines.

## Views and a form

A [badge](components/badge.md) by the job's name says its stage.
A [`TabList`](components/tablist.md) switches between views of the open job.
Tab enters it, the arrows move and Enter or Space chooses.

Each text input of the form is in a [`Field`](components/field.md), which draws
the label and the message and gives the input its spoken name. A missing
customer name shows an error and disables Save.

The inputs are the one draft. While it differs from the job, choosing another
job or place, Start and Delete show the form and say why instead. Save keeps
the inputs as they are; "Discard changes" loads them again.

Each tab scrolls in a `layout::ScrollArea`, which brings a focused control
into view. The Details tab holds no control, so `tab_stop` makes the region a
stop of its own and the keyboard can scroll it.

## Say what happened

The window has one [`Toaster`](components/toast.md). `notify_user` dispatches
on its state, which needs no window. Deleting a job offers Undo, which puts the
record back and leaves you where you are. Job ids are never reused.

## Follow the system theme

The view keeps the `Subscription` of
`FluentTheme::follow_system_appearance`, so the window is light or dark as the
system is.

## Test it

[tests.rs](../crates/gpui-fluent-ui/examples/app_shell/tests.rs) drives the
window: Undo after moving to another view, a draft that navigation must not
lose, scrolling long details with the keyboard, and where focus is after the
last job of a view is deleted.

```sh
cargo test -p gpui-fluent-ui --features test-support --example app_shell
```

## Next

- [Components](components/README.md)
- [Accessibility](accessibility.md)
- [Layout](layout.md)
