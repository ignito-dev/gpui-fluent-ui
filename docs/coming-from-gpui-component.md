# Coming from `gpui_kit::component`

This is for someone who knows GPUI Kit's styled components, the
`gpui-component` crate that `gpui-kit` exposes as `gpui_kit::component`, and
is moving a view to `gpui_fluent_ui::component`. Each table gives the GPUI Kit
name on the left and the Fluent name beside it.

Both libraries are built on `gpui_kit::base`, and `gpui_fluent_ui` re-exports
all of GPUI Kit. It replaces two of its names, `component` and `assets`:
`gpui_fluent_ui::component` is this library and `gpui_fluent_ui::assets` its
fonts and icons, and GPUI Kit's own stay at `gpui_kit::component` and
`gpui_kit::assets`.

These tables use the names from `gpui-component` 0.13.0. See the
[component guides](components/README.md) for examples and keyboard controls.

## Constructors and ids

Most Fluent components take an id as the first argument of `new`, including
those GPUI Kit builds without one: `Badge`, `Avatar`, `Spinner`, `Skeleton`,
`Tag`, `Tooltip`, and `Divider`, which is GPUI Kit's `Separator`. A component
with a state entity takes the id and then the entity, except the text fields
and the slider, which take the entity alone in both libraries. The id is how
a UI test finds the component.

| Component | `gpui_kit::component` | `gpui_fluent_ui::component` |
| --- | --- | --- |
| Button | `Button::new(id)` | `Button::new(id)` |
| Checkbox | `Checkbox::new(id)` | `Checkbox::new(id)` |
| Switch | `Switch::new(id)` | `Switch::new(id)` |
| Radio | `Radio::new(id)` | `Radio::new(id)` |
| Radio group | `RadioGroup::new(id)`, `RadioGroup::vertical(id)`, `RadioGroup::horizontal(id)` | `RadioGroup::new(id)`, then `with_layout(RadioGroupLayout)` |
| Link | `Link::new(id)`, with the text as a child | `Link::new(id, text)` |
| Label | `Label::new(label)` | `Label::new(text)` |
| Badge | `Badge::new()` | `Badge::new(id)` |
| Avatar | `Avatar::new()` | `Avatar::new(id)` |
| Spinner | `Spinner::new()` | `Spinner::new(id)` |
| Skeleton | `Skeleton::new()` | `Skeleton::new(id)` |
| Tag | `Tag::new()`, with the text as a child | `Tag::new(id, label)` |
| Progress bar | `Progress::new(id)` | `ProgressBar::new(id)` |
| Dividing line | `Separator::horizontal()`, `Separator::vertical()` | `Divider::new(id)`, then `vertical()` |
| Message in the page | `Alert::new(id, message)` | `MessageBar::new(id, body)` |
| Tooltip | `Tooltip::new(text)` | `Tooltip::new(id, text)` |
| Popover | `Popover::new(id)` | `Popover::new(id)` |
| Accordion | `Accordion::new(id)` | `Accordion::new(id)` |
| Tabs | `TabBar::new(id)` and `Tab::new()` | `TabList::new(id)` and `Tab::new(value)` |
| Breadcrumb | `Breadcrumb::new()` and `BreadcrumbItem::new(label)` | `Breadcrumb::new(id)` and `BreadcrumbItem::new(value, label)` |
| Rating | `Rating::new(id)` | `Rating::new(id)` |
| Toolbar | `Toolbar::new(id)` | `Toolbar::new(id)` |
| Title bar | `TitleBar::new()` | `TitleBar::new()` |
| Icon | `Icon::new(impl Into<Icon>)`, from an `IconName` | `Icon::new(IconName)`, with `gpui_fluent_ui::assets::IconName` |
| Text field | `Input::new(&Entity<InputState>)` | `Input::new(&Entity<InputState>)` |
| Text field of several lines | `Textarea::new(&Entity<TextareaState>)` | `Textarea::new(&Entity<TextareaState>)` |
| Number field | `NumberInput::new(&Entity<InputState>)` | `SpinButton::new(&Entity<InputState>)` |
| Slider | `Slider::new(&Entity<SliderState>)` | `Slider::new(&Entity<SliderState>)` |
| Choice from a list | `Select::new(&Entity<SelectState<D>>)` | `Dropdown::new(id, &Entity<DropdownState>)` |
| Combobox | `Combobox::new(&Entity<ComboboxState<D>>)` | `Combobox::new(id, &Entity<ComboboxState>)` |
| Date picker | `DatePicker::new(&Entity<DatePickerState>)` | `DatePicker::new(id, &Entity<DatePickerState>)` |
| Calendar | `Calendar::new(&Entity<CalendarState>)` | `Calendar::new(id)` |
| Color picker | `ColorPicker::new(&Entity<ColorPickerState>)` | `ColorPicker::new(id, &Entity<ColorPickerState>)`, or its parts `ColorArea::new`, `ColorSlider::new`, `AlphaSlider::new` |
| Carousel | `Carousel::new(id, &Entity<CarouselState>)` | `Carousel::new(id)` and `CarouselCard::new()`, with `active_index` and `on_active_index_change` |
| List | `List::new(&Entity<ListState<D>>)` | `List::new(id, &Entity<ListState>)` |
| Tree | `Tree::new(&Entity<TreeState>, render_item)` | `Tree::new(id, &Entity<TreeState>)` |
| Table | `DataTable::new(&Entity<TableState<D>>)` | `DataGrid::new(id, &Entity<DataGridState>)` |
| Dialog | `Dialog::new(cx)` | `Dialog::new(id, &DialogHandle)` |
| Panel from the window's edge | `Sheet::new(window, cx)` | `Drawer::new(id)` |
| Passing message | `Notification::new()` | `Toast::new(title)` |
| Command palette | `Command::new(&Entity<CommandState>)` | `CommandPalette::new(id, &Entity<CommandPaletteState>)` with ordered `PaletteGroup` and `PaletteItem` results. Subscribe to `CommandPaletteEvent` for query edits and activation. |
| Context menu | `element.context_menu(\|menu, window, cx\| menu…)` (`ContextMenuExt`); `ShowContextMenu` on Shift+F10 | `ContextMenu::new(id).target(element).list(MenuList)` or `.list_with(\|window, cx\| MenuList)`; `ShowContextMenu` on Shift+F10 and the Menu key; `keyboard_position(bounds)` |
| Document tabs | `TabBar::new(id)` with `menu(true)`, `context_menu`, `suffix` | `DocumentTabs::new(id, &Entity<DocumentTabsState>)` and `DocumentTab::new(id, title)`, with `DocumentTabsAppearance::{Connected, Underline}`, `in_title_bar()`, `all_tabs_menu(true)`, `on_new_tab`, `on_close`, `on_reorder` and `context_menu` |
| Find and replace | The code editor's own search panel, `InputState::searchable(true)` | `FindBar::new(id, &Entity<FindState>)`, searched by the application, which hears `FindEvent`s |
| Key caps | `Kbd::new(Keystroke)`, `Kbd::label(text)`; `Kbd::format(&Keystroke)` for text; `Kbd::binding_for_action(action, context, window)` | `Keycap::new(Keystroke)`, `Keycap::chord(keystrokes)`; `shortcut_label(&Keystroke, os)` for text; `Keycap::for_action(action, focus, window)`, `action_shortcut(action, focus, window, cx)` |
| Application menu bar | `AppMenuBar::new(cx)`, reading the menus given to `cx.set_menus`; no access keys | `MenuBar::new(id).menu(MenuBarMenu::new(id, label).access_key('f').item(MenuItem…))`; Alt, F10 and Alt+letter; `collapsed(true)` |
| One setting of a settings page | `SettingItem::new(title, field)`, `description(…)`, in a `SettingGroup` of a `SettingPage` of `Settings::new(id)` | `SettingsCard::new(id).title(…).description(…).control(…)`, `on_click` for a card that opens a page; `SettingsExpander::new(id)…item(SettingsCard)` for settings that open under one |
| Two resizable panes | `h_resizable(id).child(resizable_panel()…)` (re-exported unstyled from Base) | `Splitter::new(id).start(…).end(…)`, `vertical()`, `start_size`, `on_resize` |
| Status bar | `StatusBar::new().left(element)`, `right(element)` | `StatusBar::new(id).start(StatusItem)`, `end(StatusItem)`, with `StatusItem::new(id, text)` and `on_click`, `menu(MenuList)` |
| Live region | `live_region::LiveRegion::new(id, text)` | `PoliteStatus::new(id)` (with `.message(…)` and `.focus(&handle)`) for focus-gated invisible announcements; keep `gpui_kit::component::live_region::LiveRegion` for visible or focus-independent announcements |

Typed parts are added by a builder named after the part. `child` is kept for
arbitrary elements.

| Part | `gpui_kit::component` | `gpui_fluent_ui::component` |
| --- | --- | --- |
| A radio of a group | `RadioGroup::child(impl Into<Radio>)`, `children(…)` | `RadioGroup::radio(Radio)`, `radios(…)` |
| A tab | `TabBar::child(impl Into<Tab>)`, `children(…)` | `TabList::tab(Tab)`, `tabs(…)` |
| An accordion item | `Accordion::item(\|item\| …)`, a closure that builds on an empty `AccordionItem` | `Accordion::item(AccordionItem::new(value, label))`, `items(…)` |
| A breadcrumb item | `Breadcrumb::child(impl Into<BreadcrumbItem>)`, `children(…)` | `Breadcrumb::item(BreadcrumbItem)`, `items(…)` |
| Content inside a field | `Input::prefix(…)`, `Input::suffix(…)` | `Input::before(…)`, `Input::after(…)` |

Options, tabs, accordion items and breadcrumb items are identified in Fluent
by a `SharedString` value the caller chooses. GPUI Kit's
`TabBar::selected_index`, `Accordion::on_toggle_click` and `Select` work
with positions. `RadioGroup` uses `selected_index` in both.

## Sizes

| | `gpui_kit::component` | `gpui_fluent_ui::component` |
| --- | --- | --- |
| The size type | `Size`: `XSmall`, `Small`, `Medium`, `Large`, `Size(Pixels)` | `FluentSize`: `Small`, `Medium`, `Large` |
| The default | `Size::Medium` | `FluentSize::Medium` |
| The trait | `Sizable` | `Sizable` |
| Setting a size | `with_size(impl Into<Size>)` | `with_size(FluentSize)` |
| Shorthands | `xsmall()`, `small()`, `large()` | `small()`, `medium()`, `large()` |
| An application-wide density setting | | `change_control_size(size, cx)` sets the tier and redraws every window. `control_size(cx)` returns the current tier |

Control-tier components follow the application tier when their own size is
unset. See the `control_size` API documentation for the list. An explicit
size pins a control to that tier. Each component uses its own default until
the application first sets a tier. For Drawer, the application setting
applies to density and `with_drawer_size` sets the extent.

There is no extra small tier and no size in pixels. `FluentSize` is
`#[non_exhaustive]`.

## Variants and appearances

Fluent calls the look of a component its appearance, and sets it with
`with_appearance`.

| | `gpui_kit::component` | `gpui_fluent_ui::component` |
| --- | --- | --- |
| A button's look | `with_variant(ButtonVariant)`, from the `ButtonVariants` trait | `with_appearance(ButtonAppearance)`, a method of `Button` |
| Its values | `Default`, `Primary`, `Secondary`, `Danger`, `Info`, `Success`, `Warning`, `Ghost`, `Link`, `Text`, `Custom(…)` | `Secondary` (the default), `Primary`, `Outline`, `Subtle`, `Transparent` |
| Shorthands | `primary()`, `secondary()`, `danger()`, `warning()`, `success()`, `info()`, `ghost()`, `link()`, `text()`, `outline()` | `primary()`, `outline()`, `subtle()`, `transparent()` |
| A button's corners | `rounded(impl Into<ButtonRounded>)`: `None`, `Small`, `Medium`, `Large`, `Size(Pixels)` | `with_shape(ButtonShape)`: `Rounded`, `Circular`, `Square`; `circular()` |
| A toggled button | `selected(bool)` | `selected(bool)` |
| A button that has opened something | `aria_expanded(bool)` | `expanded(bool)` |
| A field's look | `appearance(bool)`, `bordered(bool)` | `with_appearance(InputAppearance)`: `Outline`, `Underline`, `FilledDarker`, `FilledLighter` |
| The look of tabs | `TabBar::with_variant(TabVariant)`, or `pill()`, `outline()`, `segmented()`, `underline()` | `TabList::with_appearance(TabListAppearance)`: `Transparent`, `Subtle`, `SubtleCircular`, `FilledCircular` |
| The kind of a message in the page | `Alert::with_variant(AlertVariant)`, or `Alert::info(id, message)`, `success`, `warning`, `error` | `MessageBar::with_intent(MessageBarIntent)`: `Info`, `Success`, `Warning`, `Error` |
| The kind of a passing message | `Notification::with_type(NotificationType)`, or `Notification::info(message)`, `success`, `warning`, `error` | `Toast::with_intent(ToastIntent)`: `Info`, `Success`, `Warning`, `Error` |
| The look of a tag | `Tag::with_variant(TagVariant)`, or `Tag::primary()`, `secondary()`, `danger()`, `success()`, `warning()`, `info()`; `outline()` | `Tag::with_appearance(TagAppearance)`: `Filled`, `Outline`, `Brand` |
| A mixed checkbox | `indeterminate(bool)` | `indeterminate(bool)`, or `state(CheckboxState)` |
| The side of a switch's label | `label_side(Side)` | `with_label_position(SwitchLabelPosition)` |
| A field that can be emptied with a button | `cleanable(bool)` on `Input`, `Select` and `DatePicker` | `clearable(bool)` on `Dropdown` and `Combobox`. A `SearchBox` has a clear button of its own |
| The accessible name | `aria_label(…)` on `Input`, `Textarea` and `Tab`; `accessibility_label(…)` on `Button`, `Radio` and `Select` | `accessibility_label(…)` on every component that has one |
| Disabling | `disabled(bool)`, from the `Disableable` trait on `Button`, `Checkbox` and `Switch` | `disabled(bool)`, a method of each component |

`ghost()` is nearest to `subtle()`. For `text()` and `link()`, use
`transparent()` or a `Link`. There is no `danger()`, `warning()`,
`success()` or `info()` button.

## State entities

| State | `gpui_kit::component` | `gpui_fluent_ui::component` |
| --- | --- | --- |
| A text field | `input::InputState` | `InputState`, the same type: both re-export `gpui_kit::base`'s |
| A text field of several lines | `input::TextareaState` | `TextareaState`, the same type |
| A slider | `slider::SliderState` | `SliderState`, the same type |
| A choice from a list | `SelectState::new(delegate, selected_index, window, cx)`, which holds the items through a `SearchableListDelegate` | `DropdownState::new(window, cx)`. The options and the selected values are builders of `Dropdown`: `option(ListboxOption::new(value, text))`, `selected_values(…)` |
| A date picker | `DatePickerState::new(window, cx)` | `DatePickerState::new(window, cx)`, a type of this library |
| A list | `ListState::new(delegate, window, cx)`, with a `ListDelegate` | `ListState::new(cx)` |
| A tree | `TreeState`, GPUI Kit Base's | `TreeState::new(cx)`, a type of this library |
| A table | `TableState::new(delegate, window, cx)`, with a `TableDelegate` | `DataGridState::new(cx)`. The rows are `DataGrid::row_count(…)` and a `cell(…)` renderer |
| Whether a dialog is open | kept by the window: see Overlays | `DialogHandle::new(false)`, kept by the view |
| The toasts of a window | kept by the window: see Overlays | `ToasterState::new(cx)`, kept by the view and drawn with `Toaster::new(&state)` |

A view that keeps an `Entity<InputState>`, `Entity<TextareaState>` or
`Entity<SliderState>` keeps it unchanged when it moves to Fluent.

## Events and callbacks

The callbacks below have the same shape in both libraries,
`impl Fn(&T, &mut Window, &mut App) + 'static`, so one made with
`cx.listener` fits either. What differs is the value handed over, and that
a Fluent text field has a callback as well as the event its state emits.

| What happened | `gpui_kit::component` | `gpui_fluent_ui::component` |
| --- | --- | --- |
| A button was clicked | `Button::on_click(&ClickEvent)` | `Button::on_click(&ClickEvent)` |
| A checkbox changed | `Checkbox::on_change(&bool)` | `Checkbox::on_change(&CheckboxState)` |
| A switch changed | `Switch::on_change(&bool)` | `Switch::on_change(&bool)` |
| A radio group changed | `RadioGroup::on_change(&usize)` | `RadioGroup::on_change(&usize)` |
| The text of a field changed | `cx.subscribe` to the `InputState` for `InputEvent::Change` | the same, or `Input::on_change(&SharedString)` |
| A slider moved | `cx.subscribe` to the `SliderState` for `SliderEvent::Change` and `SliderEvent::Release` | the same |
| A tab was chosen | `TabBar::on_click(&usize)`, the tab's index | `TabList::on_select(&SharedString)`, the tab's value |
| An accordion item was opened or closed | `Accordion::on_toggle_click(&[usize])`, the open indices | `Accordion::on_open_items_change(&[SharedString])`, the open values |
| A choice was made in a list of options | `cx.subscribe` to the `SelectState` for `SelectEvent::Confirm(Option<Value>)` | `Dropdown::on_change(&[SharedString])`, and `on_select(&SharedString)` |
| A date was picked | `cx.subscribe` to the `DatePickerState` for `DatePickerEvent::Change` | `DatePicker::on_change(&Option<Date>)` |
| A rating changed | `Rating::on_click(&usize)` | `Rating::on_change(&f32)` |
| A popover opened or closed | `Popover::on_open_change(&bool)` | `Popover::on_open_change(&bool)` |
| A list row was activated | `ListEvent::Confirm(IndexPath)`, emitted by `ListState<D>` | `ListEvent::Confirm { value, activation }`, emitted by `ListState`: the row's value, and a `RowActivation` saying whether a click (and how many), Enter or Space did it |

A progress value is a fraction in Fluent: `ProgressBar::value(0.5)` is half,
and `max(…)` sets what a finished task has. `Progress::value` takes a
percentage from 0 to 100. A Fluent bar with no value is indeterminate, where
GPUI Kit has `loading(true)`.

## Overlays

GPUI Kit opens a dialog, a sheet and a notification through the window, with
the `WindowExt` trait. Fluent draws each as an element of the view that owns
it.

| Overlay | `gpui_kit::component` | `gpui_fluent_ui::component` |
| --- | --- | --- |
| Open a dialog | `window.open_dialog(cx, \|dialog, window, cx\| …)`, which returns a `DialogId` | Render `Dialog::new(id, &handle)` in the view, and call `handle.open(window, cx)` |
| Close a dialog | `window.close_dialog(cx)`, `close_dialog_by_id(id, cx)`, `close_all_dialogs(cx)` | `handle.close(window, cx)` |
| Is a dialog open | `window.has_active_dialog(cx)` | `handle.is_open()` |
| Hear how a dialog ended | `Dialog::on_ok(…)`, `on_cancel(…)` | `Dialog::on_open_change(&bool)`. Its buttons are the caller's, added with `action(…)` |
| Open a panel from the edge | `window.open_sheet(cx, \|sheet, window, cx\| …)`, `open_sheet_at(placement, cx, …)` | Render `Drawer::new(id).open(bool)`, with `with_placement(DrawerPlacement)` |
| Close it | `window.close_sheet(cx)` | Render it with `open(false)`. `Drawer::on_open_change(&bool)` says when it asks to close |
| Show a passing message | `window.push_notification(note, cx)` | `dispatch_toast(toast, window, cx)`, which returns the `ToastId`, or `None` when the window has drawn no `Toaster` |
| Take one away | `window.remove_notification::<T>(cx)`, `clear_notifications(cx)` | `dismiss_toast(&id, window, cx)`, or `ToasterState::dismiss_all(cx)` |
| A popover | `Popover::new(id).trigger(…)`, with `open(bool)`, `default_open(bool)` | `Popover::new(id).trigger(…)`, with `open(bool)`, `default_open(bool)` |
| A tooltip | `Button::tooltip(text)` | `Tooltip::new(id, text).trigger(button)` |
| A menu on a button | `button.dropdown_menu(…)`, from the `DropdownMenu` trait, which builds a `PopupMenu` | `Menu::new(id).trigger(button)`, with `item(MenuItem)`, `entries(…)` |

Keep rendering a closed overlay drawer with `open(false)` rather than
leaving it out: it gives focus back in the render that sees it closed.

## Theme access

| | `gpui_kit::component` | `gpui_fluent_ui` |
| --- | --- | --- |
| Start-up | `gpui_kit::component::init(cx)` | `gpui_fluent_ui::init(cx)`, which returns a `Result` because it loads any enabled bundled fonts (`bundled-fonts`, on by default, and opt-in `bundled-mono-font`) |
| The theme in a render | `cx.theme()`, from the `ActiveTheme` trait | `cx.fluent()`, from `theme::ActiveFluentTheme` |
| The theme type | `Theme` | `theme::FluentTheme` |
| The global theme | `Theme::global(cx)`, `Theme::global_mut(cx)` | `FluentTheme::global(cx)`, changed with `FluentTheme::update(build, cx)` |
| Light and dark | `ThemeMode`: `Light`, `Dark` | `theme::FluentAppearance`: `Light`, `Dark`, `HighContrast` |
| Switching | `Theme::change(mode, window, cx)`, where the window is an `Option` | `FluentTheme::change(appearance, cx)` |
| Following the system | `Theme::sync_system_appearance(window, cx)`, called again from the application's appearance observer | `FluentTheme::follow_system_appearance(cx)`, once; keep the subscription |
| Is it dark | `theme.is_dark()` | `appearance.is_dark()`, and `is_high_contrast()` |
| The brand colour | | `FluentTheme::change_brand(ramp, cx)`, with a `tokens::BrandRamp` |
| Flat (no elevation shadows) | | `FluentTheme::update(\|t\| t.shadows = tokens::ShadowTokens::none(), cx)` — clears token-based elevation shadows; reapply after `FluentTheme::change` |

The two theme traits have different names and different methods, so a view
can read both while an application moves over.

## Without a counterpart

In `gpui_kit::component` and not in this library:

- `input::OtpInput`
- `pagination::Pagination`
- `stepper::Stepper`
- the settings pages, `setting::Settings`, with their navigation, search and fields bound to values (one setting's card is `SettingsCard`)
- `hover_card::HoverCard`
- `clipboard::Clipboard`
- `description_list::DescriptionList`
- `group_box::GroupBox`
- `time_field::TimeField`
- `button::ButtonGroup` and `button::DropdownButton`
- the diff, speech, chat message and attachment components

In this library and not in `gpui_kit::component`:

- `Persona`
- `Card`, with `CardHeader`, `CardPreview` and `CardFooter`
- `Overflow`, which hides what does not fit a row behind a menu
- `TagPicker`, and the tag variants `InteractionTag` and `TagGroup`
- the high-contrast appearance, `FluentAppearance::HighContrast`
