// The desktop pages' picture modules.
//
// One line per desktop page: its id, which is the name of its module here
// (`<id>.rs`, declaring `pub fn case`) and the slug of its page in
// `apps/gallery/src/pages/desktop/`. The approved-image suite pictures each
// case of the page with the module's `case` function.
//
// Keep it to one id per line and nothing else: `.gitattributes` merges this
// file by keeping both sides' lines, so branches that each add a page never
// conflict here.
desktop! {
    keycap,
    timepicker,
    autosuggestbox,
    fontpicker,
    findbar,
    statusbar,
    splitter,
    emptystate,
    settingscard,
    menubar,
    contextmenu,
    commandpalette,
    documenttabs,
    dock,
}
