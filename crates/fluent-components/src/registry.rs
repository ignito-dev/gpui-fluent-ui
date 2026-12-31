// The components this crate publishes.
//
// One line per component:
//
//     <module> "<feature>": <Export>, <Export>;
//
// `<module>` is the component's file here, `<module>.rs`, which becomes the
// public module `fluent_components::<module>`. Each `<Export>` is a type or
// function of it to re-export from the crate root, so an application writes
// `gpui_fluent_ui::component::Switch`. Everything else the module publishes,
// such as its `part` ids, stays reachable through the module.
//
// A component that binds keys or registers anything else at startup writes
// `<module> "<feature>"(init): ...` and defines `pub(crate) fn init(cx: &mut App)`, which
// `fluent_components::init` then calls.
//
// Keep it to one component per line and nothing else: `.gitattributes` merges
// this file by keeping both sides' lines, so branches that each add a
// component never conflict here. `text` is not listed: it is declared in
// `lib.rs` with the other modules every component is built from.
components! {
    button "button": Button, ButtonAppearance, ButtonShape;
    checkbox "checkbox": Checkbox, CheckboxLabelPosition, CheckboxShape, CheckboxState;
    calendar "calendar"(init): Calendar, CalendarSelection, Date, DateRangeType, FirstWeekOfYear, Weekday;
    datepicker "datepicker"(init): DatePicker, DatePickerAppearance, DatePickerError, DatePickerInput, DatePickerState, default_format_date, default_parse_date;
    timepicker "timepicker"(init): TimePicker, TimePickerState, Time, HourCycle;
    autosuggestbox "autosuggestbox": AutoSuggestBox, AutoSuggestBoxState, QuerySubmitted;
    combobox "combobox": Combobox, ComboboxState;
    dialog "dialog": Dialog, DialogHandle, DialogModalType, modal_backdrop;
    dropdown "dropdown"(init): Dropdown, DropdownState, ListboxGroup, ListboxOption;
    input "input": Input, InputAppearance, InputEnter, InputEvent, InputState;
    popover "popover": Popover, PopoverAppearance, SurfacePlacement;
    tooltip "tooltip"(init): Tooltip, TooltipAppearance, TooltipRelationship, TooltipTarget;
    menu "menu"(init): Menu, MenuAlign, MenuDivider, MenuEntry, MenuGroup, MenuGroupHeader, MenuItem, MenuList, MenuSplitItem, MenuTrigger;
    spinbutton "spinbutton"(init): SpinButton, SpinButtonAppearance, SpinButtonError;
    textarea "textarea"(init): Textarea, TextareaAppearance, TextareaResize, TextareaState;
    radio "radio": Radio, RadioGroup, RadioGroupLayout, RadioLabelPosition;
    slider "slider": Slider, SliderEvent, SliderState, SliderValue;
    switch "switch": Switch, SwitchLabelPosition;
    label "label": Label, LabelWeight;
    link "link": Link, LinkAppearance, LinkBackgroundAppearance;
    divider "divider": Divider, DividerAppearance, DividerAlignment;
    field "field": Field, FieldControl, FieldValidationState;
    avatar "avatar": Avatar, AvatarActiveAppearance, AvatarActivity, AvatarColor, AvatarShape, AvatarSize, PresenceStatus;
    avatargroup "avatargroup": AvatarGroup, AvatarGroupIndicator, AvatarGroupItem, AvatarGroupLayout;
    badge "badge": Badge, BadgeAppearance, BadgeColor, BadgeShape, BadgeSize;
    progressbar "progressbar": ProgressBar, ProgressBarColor, ProgressBarShape;
    spinner "spinner": Spinner, SpinnerAppearance, SpinnerLabelPosition, SpinnerSize;
    tablist "tablist": TabList, Tab, TabListAppearance;
    card "card": Card, CardAppearance, CardHeader, CardPreview, CardFooter;
    virtual_list "virtual_list": ScrollbarMode, VirtualList, VirtualListScrollHandle;
    dock "dock": DockPanel, DockSkin;
    editor "editor"(init): Editor, EditorState, SyntaxColors;
    persona "persona": Persona, PersonaSize, PersonaTextAlignment, PersonaTextPosition;
    tag "tag": InteractionTag, Tag, TagAppearance, TagGroup, TagGroupItem, TagShape, TagSize;
    tagpicker "tagpicker": TagPicker, TagPickerOption, TagPickerOptionGroup, TagPickerSize, TagPickerState;
    messagebar "messagebar": MessageBar, MessageBarGroup, MessageBarGroupAnimation, MessageBarGroupState, MessageBarIntent, MessageBarLayout, MessageBarShape;
    toast "toast"(init): Toast, ToastAppearance, ToastId, ToastIntent, ToastPoliteness, ToastPlacement, Toaster, ToasterState, dispatch_toast, dismiss_toast;
    searchbox "searchbox": SearchBox, SearchBoxAppearance;
    toolbar "toolbar": Toolbar, ToolbarButton, ToolbarButtonAppearance, ToolbarDivider, ToolbarGroup;
    overflow "overflow": Overflow, OverflowDirection, OverflowDivider, OverflowItem;
    nav "nav": Hamburger, Nav, NavAction, NavAppItem, NavCategory, NavDivider, NavEntry, NavItem, NavRowAction, NavSectionHeader,
        NavSubItem;
    list "list"(init): List, ListAppearance, ListEvent, ListRow, ListSelectionMode, ListState;
    tree "tree"(init): Tree, TreeAppearance, TreeCheck, TreeEvent, TreeItem, TreeItemLayout, TreeRow, TreeSelectionMode, TreeState;
    skeleton "skeleton": Skeleton, SkeletonAnimation, SkeletonAppearance, SkeletonItem, SkeletonShape;
    accordion "accordion": Accordion, AccordionExpandIconPosition, AccordionItem, AccordionSize;
    breadcrumb "breadcrumb": Breadcrumb, BreadcrumbFocusMode, BreadcrumbItem;
    rating "rating": Rating, RatingColor, RatingDisplay, RatingSize, RatingStep;
    datagrid "datagrid"(init): DataGrid, DataGridActive, DataGridCell, DataGridCellFocusMode, DataGridCellLayout, DataGridColumn, DataGridFocusMode, DataGridRowActivation, DataGridRowPress, DataGridSelectionAppearance, DataGridSelectionMode, DataGridSize, DataGridSort, DataGridSortDirection, DataGridState;
    drawer "drawer"(init): Drawer, DrawerModalType, DrawerPlacement, DrawerSize, DrawerState, DrawerType;
    image "image": Image, ImageFit, ImageShape, ImageSource;
    presencebadge "presencebadge": PresenceBadge;
    counterbadge "counterbadge": CounterBadge, CounterBadgeAppearance, CounterBadgeColor, CounterBadgeShape;
    infolabel "infolabel": InfoLabel;
    select "select": Select;
    table "table": Table, TableCell, TableCellLayout, TableColumn, TableRow, TableRowAppearance, TableSelectionType, TableSize, TableSort, TableSortDirection;
    swatchpicker "swatchpicker": SwatchPicker, Swatch, SwatchPickerFocusMode, SwatchPickerLayout, SwatchShape, SwatchSize, SwatchSpacing;
    splitbutton "splitbutton": SplitButton;
    compoundbutton "compoundbutton": CompoundButton;
    teachingpopover "teachingpopover": TeachingPopover, TeachingPage, TeachingPopoverAppearance, TeachingPopoverMedia, TeachingCarouselLayout;
    carousel "carousel": Carousel, CarouselAlign, CarouselAppearance, CarouselCard, CarouselMotion, CarouselNav, CarouselNavAppearance, CarouselNavLayout;
    colorpicker "colorpicker": AlphaSlider, ColorArea, ColorChannel, ColorPicker, ColorPickerEvent, ColorPickerShape, ColorPickerState, ColorSlider, HsvColor;
    keycap "keycap": Keycap, action_shortcut, chord_label, shortcut_label;
    fontpicker "fontpicker"(init): FontPicker, FontPickerState;
    findbar "findbar"(init): FindBar, FindBarLabels, FindEvent, FindOption, FindQuery, FindReplace, FindState;
    statusbar "statusbar": StatusBar, StatusItem;
    splitter "splitter": Splitter;
    settingscard "settingscard": SettingsCard, SettingsExpander;
    menubar "menubar"(init): MenuBar, MenuBarMenu;
    contextmenu "contextmenu"(init): ContextMenu, ShowContextMenu, keyboard_position;
    commandpalette "commandpalette": CommandPalette, CommandPaletteEvent, CommandPaletteState, PaletteGroup, PaletteItem;
    documenttabs "documenttabs"(init): ActivateTab, CloseTab, DocumentTab, DocumentTabs, DocumentTabsAppearance, DocumentTabsCloseButtonOverlayMode, DocumentTabsState, MoveTabLeft, MoveTabRight, NewTab, NextTab, PreviousTab, TabDrag, TabMove;
    politestatus "politestatus": PoliteStatus;
    emptystate "emptystate": EmptyState;
}
