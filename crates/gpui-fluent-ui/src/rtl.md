# Right-to-left (RTL) in 0.1.0

[`base::LayoutDirection::Rtl`] changes layout, directional icons, popup
anchors, and Left/Right navigation in the following controls.

- [`component::Accordion`]: mirrors header rows, expand icon sides, closed
  start chevron orientation, inline header alignment, and panel text.
- [`component::Avatar`] and [`component::AvatarGroup`]: mirror presence
  badge placement, row overlap and stacking, and overflow popover list rows.
- [`component::Badge`] and [`component::CounterBadge`]: mirror icon and
  label order and icon margins.
- [`component::Breadcrumb`]: mirrors list and item rows, icon margins,
  divider chevrons, and Left/Right arrow navigation.
- [`component::Button`] (including menu buttons),
  [`component::CompoundButton`], and [`component::SplitButton`]: mirror
  icon/chevron placement, halves, dividers, joined square corners, focus
  rings, margins, and paddings.
- [`component::Calendar`] and [`component::DatePicker`]: mirror the field's
  calendar glyph and trailing inset, popup alignment, day-grid and picker
  column order, week number edge, header controls, range corners, and
  Left/Right arrow keys while preserving `first_day_of_week` and LTR date
  digit order.
- [`component::Card`], [`component::CardHeader`],
  [`component::CardPreview`], and [`component::CardFooter`]: mirror
  horizontal card order, preview logo/corners, header image/action,
  footer actions, and floating-action corner.
- [`component::Carousel`]: mirrors navigation controls, chevrons, dots,
  horizontal card strip order, scroll-into-view, drag direction, and
  Left/Right arrow navigation.
- `chart::Legend` and `chart::StackedBarChart` (behind the `charts`
  feature): mirror legend entry flow, vertical legend alignment, swatch
  placement, and stacked-bar header layout while keeping plot value/time
  axes left-to-right.
- [`component::Checkbox`]: mirrors indicator/label order, paddings, and
  required marker placement.
- [`component::ColorSlider`] and [`component::AlphaSlider`]: reverse
  horizontal rail direction and thumb position (`ColorArea`'s 2D
  saturation/brightness square stays spatial left-to-right).
- [`component::Combobox`], [`component::Dropdown`], [`component::Select`],
  and [`component::FontPicker`]: mirror control paddings, static labels,
  chevron and clear-button sides, popup alignment, shared listbox option
  rows and check marks, and loading/empty status rows.
- [`component::CommandPalette`]: mirrors the query search icon, group
  headings, and result rows with icons on the right and shortcuts on the
  left.
- [`component::DataGrid`] and [`component::Table`]: mirror column order,
  selection/cell layouts, and sort buttons (`Table` also mirrors trailing
  row actions; `DataGrid` also mirrors Left/Right cell navigation, trailing
  resize handles and drag direction, and vertical scrollbar placement).
- [`component::Dialog`]: mirrors the title row and close button (including
  titleless closable non-modal dialogs), vertical scrollbar edge, and
  start/trailing footer action groups and button order.
- [`component::Divider`]: mirrors horizontal `Start`/`End` label alignment.
- [`component::dock`] ([`component::DockSkin`]): mirrors tab drop
  indicators and left/right dock placement.
- [`component::DocumentTabs`]: mirrors tab strip order, tab internals
  (icon, title, dirty indicator, close button), overflow scroll start from
  the right edge, overflow chevrons, drag drop indicators, Left/Right
  focus/reorder keys, and its menus.
- [`component::Drawer`]: mirrors `Start`/`End` overlay anchoring, entrance
  slide, inline borders, header rows, close button, vertical scrollbar edge,
  and footer actions.
- [`component::Field`]: mirrors vertical label/message/hint alignment,
  validation icon placement, and horizontal label-column side.
- [`component::FindBar`]: mirrors find and replace rows, in-field match
  count slots, glyph sides, trailing controls, and the closed replace
  chevron.
- [`component::InfoLabel`]: mirrors the label/button row and the popover's
  horizontal arrow offset.
- [`component::Input`] and [`component::SearchBox`]: mirror `before`/`after`
  adornment slots, search glyph and clear button sides, start/end insets,
  and live and disabled text/placeholder alignment (explicit
  `.text_left()`/`.text_center()`/`.text_right()` on the control wins in
  either direction).
- [`component::Label`] and [`component::Text`]: mirror `Start`/`End` text
  alignment and the required marker side (unset `Text` inherits centred
  containers in both directions; explicit `Start` overrides in both).
- [`component::List`]: mirrors item row layout, selection checkbox side,
  virtualized scrollbar edge, and composite Left/Right arrow navigation.
- [`component::Menu`], [`component::MenuList`], [`component::MenuBar`], and
  [`component::ContextMenu`]: mirror menu rows, group headers, split items,
  switch indicators, left-pointing submenu chevrons, a preference for
  opening submenus to the left, reversed Left/Right submenu and menu-bar stepping,
  and top-right corner anchoring for `Menu::at` and context menus (including
  bottom-right keyboard placement in `ContextMenu`). Submenus slide away
  from the opener on whichever side has room, in both layout directions.
- [`component::MessageBar`]: mirrors singleline, multiline, and auto-reflow
  rows, paddings, wrapped action alignment, and dismiss button placement.
- [`component::Nav`]: mirrors header, rows, split buttons, section headers,
  selection indicator edge, nested indentation, and drawer border.
- [`component::Overflow`]: lays items out right-to-left from the start edge
  and places the overflow menu on the trailing left edge.
- [`component::Persona`]: mirrors `Before`/`After` avatar and text
  positions and right-aligns text.
- [`component::Popover`] and [`component::Tooltip`]: mirror
  `SurfacePlacement::Before`/`After` placement, arrow edge, and entrance
  slide.
- [`component::ProgressBar`]: determinate bars fill from the right and
  indeterminate bars sweep right to left.
- [`component::Radio`] and [`component::RadioGroup`]: mirror radio rows,
  group layout, and horizontal Left/Right arrow navigation.
- [`component::Rating`] and [`component::RatingDisplay`]: fill stars from
  right to left, mirror half-star fills and hitboxes, and follow visual
  Left/Right arrow keys.
- [`component::SettingsCard`] and [`component::SettingsExpander`]: mirror
  card rows, stacked controls, expander sub-items, and the clickable
  forward chevron.
- [`component::Skeleton`]: sweeps the wave shimmer from right to left.
- [`component::Slider`]: mirrors horizontal rail fill, thumb position,
  pointer drag, and Left/Right arrow navigation.
- [`component::SpinButton`]: mirrors step buttons to the left edge,
  swaps start padding, and right-aligns text by default while keeping
  numeric digit order left-to-right.
- [`component::Spinner`]: mirrors `Before`/`After` label positions.
- [`component::Splitter`]: mirrors horizontal pane order and Left/Right
  keyboard resize while keeping pointer drag aligned with the pointer.
- [`component::StatusBar`]: mirrors start/end groups, item rows, text-item
  icons, and arrow-key navigation.
- [`component::SwatchPicker`]: mirrors single-row and grid rows and
  Left/Right arrow navigation.
- [`component::Switch`]: mirrors track/label order, `Above` alignment, and
  thumb travel (resting right when off, sliding left when on).
- [`component::TabList`]: mirrors horizontal tab order, icon/label order,
  vertical selection indicator edge, and Left/Right arrow navigation.
- [`component::Tag`], [`component::InteractionTag`],
  [`component::TagGroup`], and [`component::TagPicker`]: mirror tag media,
  icons, dismiss buttons, split corners/dividers/focus rings, group flow
  and Left/Right arrow keys, picker aside chevron/secondary action, and
  option rows.
- [`component::TeachingPopover`]: mirrors header, dismiss button, body,
  tour footer and pagination dots, and horizontal placement/entrance.
- [`component::Textarea`]: moves the resize grip to the bottom-left edge so
  dragging left widens the field.
- [`component::TitleBar`]: mirrors content order and start padding while
  leaving platform window caption controls where the OS places them.
- [`component::Toast`] and [`component::Toaster`]: mirror toast grid
  columns, footer links, and `Start`/`End` toaster edge placements.
- [`component::Toolbar`], [`component::ToolbarGroup`], and
  [`component::ToolbarButton`]: mirror horizontal bar, group, and button
  rows to match Left/Right arrow navigation.
- [`component::Tree`]: mirrors row order, level indentation from the right,
  closed branch chevrons, persona rows, actions/asides, and Left/Right
  expand/collapse keys.
- [`component::VirtualList`] places its vertical scrollbar on the left.
- [`component::layout`] ([`component::layout::AppFrame`],
  [`component::layout::Page`], [`component::layout::Section`],
  [`component::layout::Grid`], and [`component::layout::GridOverlay`]):
  mirror navigation pane and folded drawer edge, trailing side panel, page
  header and margins, reading column anchor, scrollbar side, section
  heading, and grid cell flow.

Code in [`component::Editor`], digits in [`component::SpinButton`] and
[`component::DatePicker`], numeric table values, and keyboard chords in
[`component::Keycap`] keep their left-to-right order. [`component::ColorArea`]
coordinates, chart axes, and platform window controls keep their physical
positions. [`component::layout::row`] needs `.flex_row_dir(cx)` to mirror.
Horizontal [`component::VirtualList`] columns still run left to right.

[`component::TimePicker`] anchors to the right in RTL and keeps the hour,
minute and period in left-to-right order. [`component::AutoSuggestBox`]
follows the single-line editor alignment rules.

Single-line editors and placeholders default to the right (start) edge in
RTL and follow `.text_left()`, `.text_center()`, or `.text_right()` set on
the control in either direction (applying to both live and disabled text).
An unstyled LTR field preserves alignment set directly on `InputState`; if
the layout direction changes while a field is hidden (such as a closed
palette, collapsed replace row, or inactive dock tab), returning to unstyled
LTR restores `Left` once unless a caller wrote to the state in between. One
state has one alignment; the last change wins (including for styled disabled
text). [`component::FindBar`] applies a style to both fields. The command
palette query aligns to the start edge in RTL. A [`component::Textarea`]
aligns each paragraph by its first strong character, falling back to left.
