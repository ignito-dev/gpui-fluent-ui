//! The component pages of `docs/components/`, compiled as doc tests.
//!
//! Each page is the documentation of one empty item here, so `rustdoc`
//! compiles and runs every Rust block on it: a page whose example stops
//! compiling fails the build instead of going stale. The module exists only
//! for doc tests with `all-components` enabled. Normal builds and
//! `cargo package` do not read pages outside the crate.
//!
//! ```text
//! cargo test --doc -p gpui-fluent-ui
//! cargo test --doc -p gpui-fluent-ui --all-features
//! ```
//!
//! A page is registered by one line in the `pages!` call below. The doc test
//! on [`registered`] fails when a file in `docs/components/` is not
//! registered, when a registered page has no file, or when the index
//! `docs/components/README.md` does not link a page. `chart` compiles only
//! with the `charts` feature, as the module it documents does.

/// Declares one item per page, documented by the page, and the doc test that
/// compares the registered pages with the files.
macro_rules! pages {
    ($($(#[$cfg:meta])? $id:ident),* $(,)?) => {
        $(
            $(#[$cfg])?
            #[doc = include_str!(concat!("../../../docs/components/", stringify!($id), ".md"))]
            #[allow(non_camel_case_types, dead_code)]
            pub struct $id;
        )*

        /// Every page in `docs/components/` is registered here, and every
        /// registered page is in the index.
        ///
        #[doc = concat!(
            "```\n",
            include_str!("component_docs_check.rs"),
            "check(&[", $("\"", stringify!($id), "\", ",)* "]);\n",
            "```\n",
        )]
        #[allow(non_camel_case_types, dead_code)]
        pub struct registered;
    };
}

pages![
    accordion,
    autosuggestbox,
    avatar,
    avatargroup,
    badge,
    breadcrumb,
    button,
    calendar,
    card,
    carousel,
    #[cfg(feature = "charts")]
    chart,
    checkbox,
    colorpicker,
    combobox,
    commandpalette,
    compoundbutton,
    contextmenu,
    counterbadge,
    datagrid,
    datepicker,
    timepicker,
    dialog,
    divider,
    dock,
    documenttabs,
    drawer,
    dropdown,
    editor,
    emptystate,
    field,
    fontpicker,
    findbar,
    icon,
    image,
    infolabel,
    input,
    keycap,
    label,
    link,
    list,
    menu,
    menubar,
    menubutton,
    messagebar,
    nav,
    overflow,
    persona,
    politestatus,
    popover,
    presencebadge,
    progressbar,
    radio,
    rating,
    searchbox,
    select,
    settingscard,
    skeleton,
    slider,
    spinbutton,
    spinner,
    splitbutton,
    splitter,
    statusbar,
    switch,
    swatchpicker,
    table,
    tablist,
    tag,
    tagpicker,
    teachingpopover,
    text,
    textarea,
    title_bar,
    toast,
    toolbar,
    tooltip,
    tree,
    virtual_list,
];
