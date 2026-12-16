//! The MenuBar page: the in-window menu bar of a desktop application.
//!
//! Fluent UI React has no menu bar, so the cases are this page's own, named
//! `menubar/<part>/…/<state>`. Most of them are the bar after some input: a
//! name under the pointer, the keyboard in the bar, a menu open. The page
//! builds each specimen at rest and says, in [`Drive`], what input puts it in
//! its case; `apps/gallery/tests/desktop/menubar.rs` gives that input before
//! it takes the picture.

use gpui_fluent_ui::component::menubar::part;
use gpui_fluent_ui::component::{
    FluentSize, MenuBar, MenuBarMenu, MenuGroup, MenuItem, MenuList, Sizable as _, TitleBar,
    shortcut_label,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyView, App, AppContext as _, Context, IntoElement, Keystroke, ParentElement as _, Render,
    ScrollHandle, SharedString, Styled as _, Window, div,
};

use crate::case::{Case, State};
use crate::example;
use crate::layout::desktop::{
    MENU_BAR_COLLAPSED_HEIGHT, MENU_BAR_COLLAPSED_WIDTH, MENU_BAR_ROOM_HEIGHT, MENU_BAR_ROOM_WIDTH,
};
use crate::pages::{Frame, Isolation, Page};
use crate::specimen;

pub static PAGE: Page = Page::desktop(
    "menubar",
    "Menu bar",
    cases,
    |_, cx| cx.new(|_| MenuBarPage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
);

/// What a specimen is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The bar alone.
    Bar,
    /// The bar at the top of a box with room for its menus.
    Room,
    /// The collapsed form alone.
    Collapsed,
    /// The collapsed form with room for its menu.
    CollapsedRoom,
    /// The bar in a tall title bar.
    TitleBar,
}

/// The input that puts a specimen in its case, given after it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    /// None: the specimen as it is drawn.
    Rest,
    /// The pointer over the element with this id.
    Hover(&'static str),
    /// The left button down on the element with this id, and held.
    Press(&'static str),
    /// A click on the element with this id, then the pointer moved off to
    /// the stage's bottom trailing corner, so nothing is hovered.
    ClickAway(&'static str),
    /// These keys, in order, as GPUI names keystrokes.
    Keys(&'static [&'static str]),
}

/// One menu bar case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// The segments between the slug and the state.
    segments: &'static [&'static str],
    state: State,
    stage: Stage,
    drive: Drive,
    size: Option<FluentSize>,
}

impl Spec {
    fn case(self) -> Case {
        let mut segments = vec![PAGE.slug];
        segments.extend(self.segments);
        segments.push(self.state.segment());
        Case::new(&segments, self.state, self.state.support())
    }

    /// What the case is drawn on.
    pub fn stage(self) -> Stage {
        self.stage
    }

    /// The input that puts the specimen in its case.
    pub fn drive(self) -> Drive {
        self.drive
    }
}

const fn spec(segments: &'static [&'static str], state: State, stage: Stage, drive: Drive) -> Spec {
    Spec {
        segments,
        state,
        stage,
        drive,
        size: None,
    }
}

const fn small_spec(
    segments: &'static [&'static str],
    state: State,
    stage: Stage,
    drive: Drive,
) -> Spec {
    Spec {
        segments,
        state,
        stage,
        drive,
        size: Some(FluentSize::Small),
    }
}

/// Every case of the page, in order.
const SPECS: &[Spec] = &[
    // The bar at rest, with a disabled menu among the others.
    spec(&["bar"], State::Rest, Stage::Bar, Drive::Rest),
    // F10: the keyboard in the bar, the access keys underlined.
    spec(
        &["bar", "keys"],
        State::Focus,
        Stage::Bar,
        Drive::Keys(&["f10"]),
    ),
    spec(&["item"], State::Hover, Stage::Bar, Drive::Hover("file")),
    spec(&["item"], State::Pressed, Stage::Bar, Drive::Press("file")),
    spec(
        &["item"],
        State::Focus,
        Stage::Bar,
        Drive::Keys(&["f10", "right"]),
    ),
    spec(
        &["item", "open"],
        State::Rest,
        Stage::Room,
        Drive::ClickAway("file"),
    ),
    // F10 then Down: the menu opened by the keyboard, its access keys
    // underlined. Not Alt+F, which macOS leaves to the text it types.
    spec(
        &["menu", "keys"],
        State::Focus,
        Stage::Room,
        Drive::Keys(&["f10", "down"]),
    ),
    // Checks, radios, a submenu, shortcuts and a disabled item.
    spec(
        &["menu", "items"],
        State::Rest,
        Stage::Room,
        Drive::ClickAway("view"),
    ),
    spec(
        &["menu", "submenu"],
        State::Focus,
        Stage::Room,
        Drive::Keys(&["f10", "right", "right", "down", "down", "right"]),
    ),
    spec(&["collapsed"], State::Rest, Stage::Collapsed, Drive::Rest),
    spec(
        &["collapsed", "open"],
        State::Rest,
        Stage::CollapsedRoom,
        Drive::ClickAway(part::COLLAPSED),
    ),
    spec(&["title-bar"], State::Rest, Stage::TitleBar, Drive::Rest),
    small_spec(&["small", "bar"], State::Rest, Stage::Bar, Drive::Rest),
    small_spec(
        &["small", "item"],
        State::Focus,
        Stage::Bar,
        Drive::Keys(&["f10", "right"]),
    ),
    small_spec(
        &["small", "item", "open"],
        State::Rest,
        Stage::Room,
        Drive::ClickAway("file"),
    ),
    small_spec(
        &["small", "menu", "items"],
        State::Rest,
        Stage::Room,
        Drive::ClickAway("view"),
    ),
    small_spec(
        &["small", "collapsed", "open"],
        State::Rest,
        Stage::CollapsedRoom,
        Drive::ClickAway(part::COLLAPSED),
    ),
    small_spec(
        &["small", "title-bar"],
        State::Rest,
        Stage::TitleBar,
        Drive::Rest,
    ),
];

fn cases() -> Vec<Case> {
    SPECS.iter().map(|spec| spec.case()).collect()
}

/// The specimen a case names.
pub fn find(case: &Case) -> Option<Spec> {
    SPECS.iter().copied().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| MenuBarPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// A shortcut as a menu shows it, in the running platform's names.
fn shortcut(keys: &str, cx: &App) -> SharedString {
    let os = cx.platform_info().os;
    let keystroke = Keystroke::parse_with_os(keys, os).expect("the page's keystrokes parse");
    shortcut_label(&keystroke, os)
}

/// The menus every specimen has: everyday desktop menus, with a disabled one.
fn menus(cx: &App) -> Vec<MenuBarMenu> {
    vec![
        MenuBarMenu::new("file", "File")
            .access_key('f')
            .item(
                MenuItem::new("file/new", "New")
                    .access_key('n')
                    .shortcut(shortcut("secondary-n", cx)),
            )
            .item(
                MenuItem::new("file/open", "Open…")
                    .access_key('o')
                    .shortcut(shortcut("secondary-o", cx)),
            )
            .item(
                MenuItem::new("file/save", "Save")
                    .access_key('s')
                    .shortcut(shortcut("secondary-s", cx)),
            )
            .item(MenuItem::new("file/share", "Share").access_key('h'))
            .divider()
            .item(MenuItem::new("file/exit", "Exit").access_key('x')),
        MenuBarMenu::new("edit", "Edit")
            .access_key('e')
            .item(
                MenuItem::new("edit/undo", "Undo")
                    .access_key('u')
                    .shortcut(shortcut("secondary-z", cx)),
            )
            .divider()
            .item(
                MenuItem::new("edit/cut", "Cut")
                    .access_key('t')
                    .shortcut(shortcut("secondary-x", cx)),
            )
            .item(
                MenuItem::new("edit/copy", "Copy")
                    .access_key('c')
                    .shortcut(shortcut("secondary-c", cx)),
            )
            .item(
                MenuItem::new("edit/paste", "Paste")
                    .access_key('p')
                    .shortcut(shortcut("secondary-v", cx)),
            )
            .divider()
            .item(MenuItem::new("edit/preferences", "Preferences…").access_key('r')),
        MenuBarMenu::new("view", "View")
            .access_key('v')
            .has_checkmarks(true)
            .item(
                MenuItem::new("view/sidebar", "Show sidebar")
                    .access_key('s')
                    .checkbox(true),
            )
            .item(
                MenuItem::new("view/zoom", "Zoom").access_key('z').submenu(
                    MenuList::new()
                        .entry(
                            MenuItem::new("view/zoom-in", "Zoom in")
                                .access_key('i')
                                .shortcut(shortcut("secondary-=", cx)),
                        )
                        .entry(
                            MenuItem::new("view/zoom-out", "Zoom out")
                                .access_key('o')
                                .shortcut(shortcut("secondary--", cx)),
                        ),
                ),
            )
            .divider()
            .entry(
                MenuGroup::new("view/density")
                    .header("Density")
                    .entry(
                        MenuItem::new("view/comfortable", "Comfortable")
                            .access_key('c')
                            .radio(true),
                    )
                    .entry(
                        MenuItem::new("view/compact", "Compact")
                            .access_key('m')
                            .radio(false),
                    ),
            )
            .divider()
            .item(
                MenuItem::new("view/fullscreen", "Full screen")
                    .access_key('f')
                    .disabled(true),
            ),
        MenuBarMenu::new("tools", "Tools")
            .access_key('t')
            .disabled(true)
            .item(MenuItem::new("tools/extensions", "Manage extensions")),
        MenuBarMenu::new("help", "Help")
            .access_key('h')
            .item(MenuItem::new("help/about", "About").access_key('a')),
    ]
}

/// The bar of a specimen. Only an isolated specimen, alone in its window,
/// takes the window's Alt and F10; on the full page the lead example has
/// them.
fn bar(
    id: impl Into<gpui_fluent_ui::ElementId>,
    size: Option<FluentSize>,
    window_keys: bool,
    cx: &App,
) -> MenuBar {
    let bar = MenuBar::new(id).menus(menus(cx)).window_keys(window_keys);
    match size {
        Some(size) => bar.with_size(size),
        None => bar,
    }
}

/// A specimen on its stage.
fn specimen(spec: Spec, window_keys: bool, cx: &App) -> gpui_fluent_ui::AnyElement {
    let id = spec.case().element_id();
    match spec.stage {
        Stage::Bar => bar(id, spec.size, window_keys, cx).into_any_element(),
        Stage::Collapsed => bar(id, spec.size, window_keys, cx)
            .collapsed(true)
            .into_any_element(),
        // Room under the bar for a menu, and to its side for a submenu.
        Stage::Room => div()
            .w(MENU_BAR_ROOM_WIDTH)
            .h(MENU_BAR_ROOM_HEIGHT)
            .child(bar(id, spec.size, window_keys, cx))
            .into_any_element(),
        Stage::CollapsedRoom => div()
            .w(MENU_BAR_COLLAPSED_WIDTH)
            .h(MENU_BAR_COLLAPSED_HEIGHT)
            .child(bar(id, spec.size, window_keys, cx).collapsed(true))
            .into_any_element(),
        Stage::TitleBar => {
            let theme = cx.fluent();
            let title_bar = if spec.size == Some(FluentSize::Small) {
                // Small MenuBar is 32px tall, fitting a standard 32px TitleBar.
                TitleBar::new()
            } else {
                TitleBar::new().tall()
            };
            div()
                .w(MENU_BAR_ROOM_WIDTH)
                .rounded(theme.radius.medium)
                .border(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_2)
                .overflow_hidden()
                .child(
                    title_bar
                        // The window's own buttons are the system's choice on
                        // Linux; the picture leaves them out.
                        .window_controls(false)
                        .child(bar(id, spec.size, window_keys, cx)),
                )
                .into_any_element()
        }
    }
}

/// Every menu bar specimen, or one of them.
struct MenuBarPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl MenuBarPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for MenuBarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec, true, cx).into_any_element();
        }

        let figure = |title: &'static str, segments: &'static [&'static str], cx: &App| {
            let spec = SPECS
                .iter()
                .copied()
                .find(|spec| spec.segments == segments && spec.state == State::Rest)
                .expect("the page has the case");
            specimen::figure(title, specimen(spec, false, cx))
        };
        let groups = vec![
            figure("Bar, with a disabled menu", &["bar"], cx),
            figure("Small bar", &["small", "bar"], cx),
            figure("Collapsed", &["collapsed"], cx),
            figure("In a title bar", &["title-bar"], cx),
            figure(
                "Small bar in a standard title bar",
                &["small", "title-bar"],
                cx,
            ),
        ];

        let header = specimen::page_header(
            PAGE.label,
            "Group commands in menus at the top of the window. Press Alt or F10, then use the \
             arrow keys to explore.",
        )
        .examples([
            example!(lead, menubar::lead(window, cx)),
            example!("Collapsed", menubar::collapsed(window, cx)),
            example!("Small", menubar::small(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
