# CommandPalette

A floating, keyboard-driven launcher anchored at the top centre of a window
for running application commands or jumping to files, items, or views
supplied by the app.

![Command palette launchers](images/commandpalette.png)

## Sizes

The palette follows `change_control_size`. With `Sizable`, use `.small()` to
give the query, headings and results 24px rows with 12px text and 16px
result icons. The empty state is 40px tall. Page Up and Page Down move by
the number of whole rows that fit. Use `.medium()` to keep the default
measurements below. Large uses the same measurements as medium.

## Parts and tokens

| Part | Fluent tokens and dimensions |
| --- | --- |
| Placement | Centred in the title bar's content area, `spacingVerticalS` (8px) below its top. Width up to 600px, with `spacingHorizontalL` (16px) clear on either side. Height up to 60% of the window, clipped to the available room. The space between the two scroll arrows fits a whole number of rows, so the palette can be up to one row shorter. |
| Surface | `colorNeutralBackground1`, `shadow16`, `borderRadiusXLarge` (8px), `spacingHorizontalXS` (4px) padding, and a `strokeWidthThin` (1px) `colorNeutralStroke2` outline visible in light, dark, and high contrast themes. |
| Query | Medium underline Input (32px) spanning the full inner surface width with a leading `Search` icon (20px, or 16px in a small palette of a [compact application](icon.md#in-a-compact-application), `colorNeutralForeground3`), aligned with the `strokeWidthThin` (1px) `colorNeutralStroke2` divider below it and followed by a `spacingVerticalXS` (4px) gap before results. |
| Option | Menu row (32px), `spacingHorizontalSNudge` (6px) padding, `borderRadiusMedium` (4px), 20px icon, Body 1 (14/20px). Menu supplies the resting, hover, pressed and disabled colours. The keyboard selection uses the hover background. On a disabled option it is a `strokeWidthThick` (2px) `colorStrokeFocus2` ring inside the row, which keeps its resting background. |
| Shortcut and heading | Menu's secondary and heading text (12/20px, `colorNeutralForeground3`). Heading is semibold with `spacingHorizontalS` (8px) inset and 32px height. |
| Scrollbar | Only when the results do not all fit: Fluent's `colorScrollbarOverlay` thumb, always shown, in a 16px track at the end edge of the results. The rows end where the track begins. |
| Highlight | Semibold Body 1, `colorNeutralForeground1`, over app-supplied ranges in enabled options. In high contrast the highlight and shortcut use the row foreground on its interactive background. |
| Empty | Caption 1 (12/16px) with `colorNeutralForeground3`, centred in a 48px (`32 + spacingVerticalL`) row. |
| Entrance | Popover entrance, `spacingVerticalMNudge` (10px) and `durationSlower` (400ms). Skipped under reduced motion. |

## Design decisions

The app provides ordered groups or ungrouped items, the query's placeholder,
empty-state text, and any shortcut hints and highlighted byte ranges. It can
replace the results whenever it receives new data. Recent commands, file mode,
matching, ranking and command execution belong to the app.

While the palette is open, the query reports `Role::EditableComboBox`
with its list expanded, even when there are no results. The query keeps
focus while the arrows and page keys move the selection. The
listbox exposes the selected option and result count. The arrows and page keys
reach disabled results too and skip only headings. Enter and a click on a
disabled result do nothing and leave the palette open. Leave a command out of
the results if it should not be reached. On an enabled result, Enter dismisses the
palette and restores focus before emitting the selected item ID. Escape, outside presses, and opening a modal dialog above its layer dismiss it.
While the query field has marked (composing) text, the palette defers to
the field: arrows, page keys, Tab and Enter stay in the field, and Escape
unmarks the text once before a second Escape dismisses the palette.
Rows and headings grow together with the theme's text scale. Changing the
control size or text scale keeps a visible selection in view and respects
manual scrolling away from it. In a window with room for less than one row,
the results take the room there is.
The app chooses the opening shortcut. Under `LayoutDirection::Rtl`, the query
input places its search icon on the right and aligns the query and placeholder
to the right. Group headings and result rows
lay out right to left with shortcuts on the left, and the scrollbar is on the
left.

An arrow appears at each edge where more rows are out of view. Hover
over an arrow to scroll by row. Click or tap to move a page with one
row of overlap. The popup stays the same height while scrolling. At
either end, the list uses the hidden arrow’s space to show part of
the next row at the opposite edge.

## Usage

Create one state per window, subscribe to its events, and keep the palette
in the view containing the app's opener.

```rust,ignore
let palette = cx.new(|cx| CommandPaletteState::new(window, cx));
let events = cx.subscribe_in(&palette, window, |app, _, event, window, cx| {
    match event {
        CommandPaletteEvent::QueryChange(query) => app.update_results(query, window, cx),
        CommandPaletteEvent::Run(id) => app.run_command(id, window, cx),
        CommandPaletteEvent::Dismissed => {}
        _ => {}
    }
});
palette.update(cx, |state, cx| {
    state.set_results([
        PaletteGroup::new("Workspace").item(PaletteItem::new("export-project", "Export project")),
    ], cx);
    state.open(window, cx);
});
let overlay = CommandPalette::new("commands", &palette);
```

Keep the returned subscription alive alongside the state. Each result
update selects the first option, also when it is disabled. Group headings
are level 3. A query set by the app is silent, so the app can update the
query and results together. While the
palette is open, focused, foreground, and outside IME composition, its polite
`Role::Status` live region announces keyboard opening, arrow and page
navigation, and query-driven result updates with the active command's label,
one-based position, and total result count (excluding group headings). A
disabled command is announced as disabled. With no results the count alone is
announced. Pointer-only opening and hover are silent. Keeping the live region continuously mounted
across `.cached(...)` views requires Fluent's window `Root`.

## High Contrast on rows

Highlighted results use the same foreground for the shortcut and secondary
text as for the command name. A disabled result is never highlighted, so its
text stays on the canvas: the ring shows that it is selected.
