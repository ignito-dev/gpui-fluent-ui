//! What is drawn on top of what, read from the pixels.
//!
//! A popup can take a press and still be drawn behind the dialog it was
//! opened from: GPUI tests what the pointer is on and paints in two different
//! orders. So the tests here open each kind of popup from each kind of
//! surface, capture the window, and look at what is there.
//!
//! Every surface is filled with a colour that is in no theme. A popup's own
//! surface is opaque, so where it is drawn over the fill none of the colour
//! is left, and where it is drawn under the fill all of it is.
//!
//! This target is its own `main` (`harness = false`) for the reason
//! `tests/reference/main.rs` is.
//!
//! ```text
//! cargo test -p fluent-gallery --test layers
//! ```
//!
//! `FLUENT_LAYERS_DIR=<directory>` writes every capture there.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ::image::Rgba;
use anyhow::{Result, ensure};
use fluent_snapshot::{Capture, Harness, Observed, Rect, Session, Spec, Target};
use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::component::*;
use gpui_fluent_ui::test::TestWindowExt as _;
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Styled as _, Window, base, div, px, rgb,
};

/// The window every case is drawn in.
const VIEWPORT: (f32, f32) = (900., 640.);
/// The room around what is drawn.
const MARGIN: f32 = 24.;
/// The width of the title bar's end the window's buttons are in: three of
/// them.
const BUTTONS: f32 = 120.;
/// The fill of a surface: pure magenta, which no theme has.
const FILL: u32 = 0xff00ff;
/// The size of the fill in a surface, large enough for every popup to land on
/// it.
const FILL_SIZE: (Pixels, Pixels) = (px(520.), px(400.));
/// How far down the fill what opens a popup is: there is room for one above
/// it and for one below.
const FILL_TOP: Pixels = px(130.);

/// What a popup is opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Host {
    Page,
    Drawer,
    Modal,
    /// A modal dialog opened from a modal dialog.
    NestedModal,
    /// A modal dialog three deep.
    ThirdModal,
    NonModal,
    /// A non-modal dialog opened while a modal one is open, over it.
    NonModalOverModal,
    /// A drawer opened from a modal dialog.
    DrawerInModal,
    Popover,
    /// A popover opened from a modal dialog.
    PopoverInModal,
    /// A dialog the application made of Base's own parts.
    BaseDialog,
}

const HOSTS: [Host; 11] = [
    Host::Page,
    Host::Drawer,
    Host::Modal,
    Host::NestedModal,
    Host::ThirdModal,
    Host::NonModal,
    Host::NonModalOverModal,
    Host::DrawerInModal,
    Host::Popover,
    Host::PopoverInModal,
    Host::BaseDialog,
];

/// What is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Popup {
    Dropdown,
    Select,
    Combobox,
    TagPicker,
    AutoSuggestBox,
    DatePicker,
    Menu,
    Submenu,
    ContextMenu,
    Popover,
    InfoLabel,
    TeachingPopover,
    Tooltip,
    CommandPalette,
    Drawer,
    Modal,
    NonModal,
}

const POPUPS: [Popup; 17] = [
    Popup::Dropdown,
    Popup::Select,
    Popup::Combobox,
    Popup::TagPicker,
    Popup::AutoSuggestBox,
    Popup::DatePicker,
    Popup::Menu,
    Popup::Submenu,
    Popup::ContextMenu,
    Popup::Popover,
    Popup::InfoLabel,
    Popup::TeachingPopover,
    Popup::Tooltip,
    Popup::CommandPalette,
    Popup::Drawer,
    Popup::Modal,
    Popup::NonModal,
];

/// The state one session keeps between its frames.
struct States {
    /// What is drawn only while it is open is drawn once this is set.
    shown: Cell<bool>,
    dropdown: Entity<DropdownState>,
    combobox: Entity<ComboboxState>,
    tags: Entity<TagPickerState>,
    suggest: Entity<AutoSuggestBoxState>,
    date: Entity<DatePickerState>,
    palette: Entity<CommandPaletteState>,
    hosts: [base::DialogHandle; 3],
    dialog: base::DialogHandle,
    /// The modal dialog opened over everything else.
    over: base::DialogHandle,
}

impl States {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            shown: Cell::new(false),
            dropdown: cx.new(|cx| DropdownState::new(window, cx)),
            combobox: cx.new(|cx| ComboboxState::new(window, cx)),
            tags: cx.new(|cx| TagPickerState::new(window, cx)),
            suggest: cx.new(|cx| AutoSuggestBoxState::new(window, cx)),
            date: cx.new(|cx| DatePickerState::new(window, cx)),
            palette: cx.new(|cx| {
                let mut palette = CommandPaletteState::new(window, cx);
                let items = (0..8).map(|ix| PaletteItem::new(format!("item-{ix}"), "Command"));
                palette.set_results(
                    [items.fold(PaletteGroup::ungrouped(), PaletteGroup::item)],
                    cx,
                );
                palette
            }),
            hosts: std::array::from_fn(|_| base::DialogHandle::new(true)),
            dialog: base::DialogHandle::new(false),
            over: base::DialogHandle::new(false),
        }
    }
}

const FRUIT: [&str; 3] = ["Apple", "Banana", "Cherry"];

fn options() -> impl Iterator<Item = ListboxOption> {
    FRUIT.into_iter().map(|name| ListboxOption::new(name, name))
}

fn rows() -> MenuList {
    MenuList::new()
        .entry(MenuItem::new("row-one", "Export"))
        .entry(MenuItem::new("row-two", "Print"))
}

/// What is in a popup whose content is the application's.
fn content() -> impl IntoElement {
    div().w(px(160.)).h(px(60.)).child("Content")
}

impl Popup {
    /// Draws what opens the popup, and the popup.
    fn draw(self, states: &States) -> AnyElement {
        let button = |label: &'static str| Button::new("opener").label(label);
        match self {
            Self::Dropdown => Dropdown::new("control", &states.dropdown)
                .options(options())
                .placeholder("Pick")
                .into_any_element(),
            Self::Select => Select::new("control", &states.dropdown)
                .options(options())
                .into_any_element(),
            Self::Combobox => Combobox::new("control", &states.combobox)
                .options(options())
                .placeholder("Pick")
                .into_any_element(),
            Self::TagPicker => TagPicker::new("control", &states.tags)
                .options(FRUIT.map(|name| TagPickerOption::new(name, name)))
                .placeholder("Pick")
                .into_any_element(),
            Self::AutoSuggestBox => AutoSuggestBox::new("control", &states.suggest)
                .suggestions(options())
                .into_any_element(),
            Self::DatePicker => DatePicker::new("control", &states.date).into_any_element(),
            Self::Menu => Menu::new("control")
                .trigger(button("Menu"))
                .list(rows())
                .into_any_element(),
            Self::Submenu => Menu::new("control")
                .trigger(button("Menu"))
                .list(
                    MenuList::new().entry(
                        MenuItem::new("parent", "More")
                            .submenu(rows())
                            .default_open(true),
                    ),
                )
                .into_any_element(),
            Self::ContextMenu => ContextMenu::new("control")
                .target(button("Press with the other button"))
                .list(rows())
                .into_any_element(),
            Self::Popover => Popover::new("control")
                .trigger(button("Popover"))
                .child(content())
                .into_any_element(),
            Self::InfoLabel => InfoLabel::new("control", "Label")
                .info("What the label is about")
                .into_any_element(),
            Self::TeachingPopover => TeachingPopover::new("control")
                .trigger(button("Teach"))
                .title("What is new")
                .into_any_element(),
            Self::Tooltip => Tooltip::new("control", "What the button does")
                .visible(states.shown.get())
                .trigger(button("Held"))
                .into_any_element(),
            Self::CommandPalette => {
                CommandPalette::new("control", &states.palette).into_any_element()
            }
            Self::Drawer => Drawer::new("control")
                .overlay()
                .open(states.shown.get())
                .title("Opened drawer")
                .into_any_element(),
            Self::Modal => Dialog::new("control", &states.dialog)
                .title("Opened dialog")
                .into_any_element(),
            Self::NonModal => Dialog::new("control", &states.dialog)
                .non_modal()
                .title("Opened dialog")
                .into_any_element(),
        }
    }

    /// The id of the popup's own surface.
    fn surface(self) -> ElementId {
        match self {
            Self::Dropdown
            | Self::Select
            | Self::Combobox
            | Self::TagPicker
            | Self::AutoSuggestBox => dropdown::part::LISTBOX.into(),
            Self::DatePicker => datepicker::part::POPUP.into(),
            Self::Menu | Self::ContextMenu => menu::part::SURFACE.into(),
            Self::Submenu => menu::part::SUBMENU_SURFACE.into(),
            Self::Popover => popover::part::SURFACE.into(),
            Self::InfoLabel => infolabel::part::SURFACE.into(),
            Self::TeachingPopover => teachingpopover::part::SURFACE.into(),
            Self::Tooltip => tooltip::part::SURFACE.into(),
            Self::CommandPalette => "control".into(),
            Self::Drawer => drawer::part::SURFACE.into(),
            Self::Modal | Self::NonModal => dialog::part::SURFACE.into(),
        }
    }

    /// Opens the popup as the user or the application does.
    fn open(self, session: &mut Session<'_>, states: &Rc<States>) -> Result<()> {
        let states = states.clone();
        match self {
            Self::Dropdown | Self::Select | Self::DatePicker => {
                session.drive(|window, cx, _| window.click("control", cx))
            }
            Self::Combobox | Self::TagPicker => {
                session.click(&Target::within("control", combobox::part::INPUT))
            }
            Self::AutoSuggestBox => {
                session.drive(move |window, cx, _| {
                    let input = states.suggest.read(cx).input().clone();
                    input.update(cx, |input, cx| input.focus(window, cx));
                })?;
                session.text("a")
            }
            Self::Menu | Self::Submenu | Self::Popover | Self::TeachingPopover => {
                session.drive(|window, cx, _| window.click("opener", cx))
            }
            Self::ContextMenu => session.drive(|window, cx, _| window.right_click("opener", cx)),
            Self::InfoLabel => {
                session.drive(|window, cx, _| window.click(infolabel::part::INFO_BUTTON, cx))
            }
            Self::CommandPalette => session.drive(move |window, cx, _| {
                states
                    .palette
                    .update(cx, |palette, cx| palette.open(window, cx));
            }),
            Self::Tooltip | Self::Drawer => session.drive(move |window, _, _| {
                states.shown.set(true);
                window.refresh();
            }),
            Self::Modal | Self::NonModal => {
                session.drive(move |window, cx, _| states.dialog.open(window, cx))
            }
        }
    }
}

/// The fill, with what opens the popup in it.
fn filled(inner: AnyElement) -> AnyElement {
    div()
        .id("fill")
        .test_support()
        .pt(FILL_TOP)
        .w(FILL_SIZE.0)
        .h(FILL_SIZE.1)
        .bg(rgb(FILL))
        .child(inner)
        .into_any_element()
}

impl Host {
    /// Draws the surface, open, with `inner` in it.
    fn draw(self, inner: AnyElement, states: &States, cx: &mut App) -> AnyElement {
        let modal = |level: usize, inner: AnyElement| {
            let ids = ["host-dialog-0", "host-dialog-1", "host-dialog-2"];
            Dialog::new(ids[level], &states.hosts[level])
                .title("Host")
                .child(inner)
                .into_any_element()
        };
        let drawer = |inner: AnyElement| {
            Drawer::new("host-drawer")
                .overlay()
                .with_drawer_size(DrawerSize::Medium)
                .open(true)
                .title("Host")
                .child(inner)
                .into_any_element()
        };
        let popover = |inner: AnyElement| {
            Popover::new("host-popover")
                .open(true)
                .overlay_closable(false)
                .trigger(Button::new("host-trigger").label("Host"))
                .child(inner)
                .into_any_element()
        };
        match self {
            Self::Page => filled(inner),
            Self::Drawer => drawer(filled(inner)),
            Self::Modal => modal(0, filled(inner)),
            Self::NestedModal => modal(0, modal(1, filled(inner))),
            Self::ThirdModal => modal(0, modal(1, modal(2, filled(inner)))),
            Self::NonModal => Dialog::new("host-dialog-0", &states.hosts[0])
                .non_modal()
                .title("Host")
                .child(filled(inner))
                .into_any_element(),
            Self::NonModalOverModal => div()
                .child(modal(0, div().h(px(40.)).into_any_element()))
                .child(
                    Dialog::new("host-dialog-1", &states.hosts[1])
                        .non_modal()
                        .title("Host")
                        .child(filled(inner)),
                )
                .into_any_element(),
            Self::DrawerInModal => modal(0, drawer(filled(inner))),
            Self::Popover => popover(filled(inner)),
            Self::PopoverInModal => modal(0, popover(filled(inner))),
            Self::BaseDialog => base_dialog(filled(inner), states, cx),
        }
    }

    /// Whether `popup` opened from the surface is drawn over it.
    ///
    /// Everything is, but a drawer or a non-modal dialog opened from a
    /// popover: those are under every popup, the one they came from
    /// included.
    fn is_covered_by(self, popup: Popup) -> bool {
        !(matches!(self, Self::Popover | Self::PopoverInModal)
            && matches!(popup, Popup::Drawer | Popup::NonModal))
    }
}

/// A dialog as an application makes it of Base's parts, with this library's
/// controls in it.
fn base_dialog(inner: AnyElement, states: &States, cx: &mut App) -> AnyElement {
    base::Dialog::new(cx)
        .handle(states.hosts[0].clone())
        .backdrop(
            base::DialogBackdrop::new()
                .absolute()
                .inset_0()
                .bg(cx.fluent().colors.background_overlay),
        )
        .popup(base::DialogPopup::new().child(inner))
        .into_any_element()
}

/// Opens a session on what `draw` draws, and hands it and its state to `run`.
fn with_window<R>(
    harness: &mut Harness,
    draw: impl Fn(&States, &mut Window, &mut App) -> AnyElement + 'static,
    run: impl FnOnce(&mut Session<'_>, &Rc<States>) -> Result<R>,
) -> Result<R> {
    let states: Rc<RefCell<Option<Rc<States>>>> = Rc::default();
    harness.session(
        Spec::new()
            .viewport(VIEWPORT.0, VIEWPORT.1)
            .scale(1.)
            .fill_window(true),
        {
            let states = states.clone();
            move |window: &mut Window, cx: &mut App| {
                let states = states
                    .borrow_mut()
                    .get_or_insert_with(|| Rc::new(States::new(window, cx)))
                    .clone();
                div()
                    .size_full()
                    .p(px(MARGIN))
                    .child(draw(&states, window, cx))
            }
        },
        |session| {
            let states = states.borrow().clone().expect("the session drew a frame");
            settle(session)?;
            run(session, &states)
        },
    )
}

/// Draws the frames in which popups find their places.
fn settle(session: &mut Session<'_>) -> Result<()> {
    for _ in 0..4 {
        session.drive(|window, cx, _| window.render_frame(cx))?;
    }
    Ok(())
}

/// The boxes of the elements of `capture` whose own id is `id`.
fn boxes<'a>(capture: &'a Capture, id: &'a ElementId) -> impl Iterator<Item = &'a Observed> {
    capture
        .elements
        .iter()
        .filter(move |observed| observed.path.last() == Some(id))
}

/// How much of `rect`, inside its rounded corners, is the fill, from 0 to 1.
fn filled_share(capture: &Capture, rect: Rect) -> f32 {
    const CORNER: f32 = 12.;
    let fill = Rgba([0xff, 0, 0xff, 0xff]);
    let (mut all, mut hits) = (0u32, 0u32);
    let steps = |start: f32, end: f32| {
        let (start, end) = (start.max(0.), end);
        (0..)
            .map(move |step| start + 0.5 + step as f32)
            .take_while(move |at| *at < end)
    };
    // A surface less than two corners high is sampled along its middle.
    let inset_y = CORNER.min(rect.height / 2. - 1.);
    for y in steps(rect.y + inset_y, rect.bottom() - inset_y) {
        for x in steps(rect.x + CORNER, rect.right() - CORNER) {
            if let Some(pixel) = capture.pixel(x, y) {
                all += 1;
                hits += u32::from(pixel == fill);
            }
        }
    }
    if all == 0 {
        0.
    } else {
        hits as f32 / all as f32
    }
}

/// Writes `capture` where `FLUENT_LAYERS_DIR` says, if it says.
fn keep(capture: &Capture, name: impl AsRef<str>) -> Result<()> {
    match std::env::var_os("FLUENT_LAYERS_DIR") {
        Some(directory) => {
            capture.save(std::path::Path::new(&directory).join(format!("{}.png", name.as_ref())))
        }
        None => Ok(()),
    }
}

/// Opens `popup` from `host` and says what is wrong with what is drawn.
fn popup_over_host(harness: &mut Harness, host: Host, popup: Popup) -> Result<()> {
    with_window(
        harness,
        move |states, _, cx| host.draw(popup.draw(states), states, cx),
        |session, states| {
            let before = session.capture()?;
            popup.open(session, states)?;
            settle(session)?;
            let after = session.capture()?;
            keep(&after, format!("{host:?}-{popup:?}"))?;
            let id = popup.surface();
            let earlier: Vec<_> = boxes(&before, &id).map(|found| &found.path).collect();
            let opened: Vec<_> = boxes(&after, &id)
                .filter(|found| !earlier.contains(&&found.path))
                .collect();
            ensure!(
                opened.len() == 1,
                "{} surfaces opened, not one",
                opened.len()
            );
            let rect = opened[0].rect;
            let (was, is) = (filled_share(&before, rect), filled_share(&after, rect));
            // A palette and a dialog are centred in the window, so part of
            // theirs is beside the fill.
            ensure!(
                was > 0.2,
                "only {:.0}% of the popup's place was the surface's fill: \
                 the test shows nothing",
                was * 100.
            );
            ensure!(
                is == 0.,
                "{:.1}% of the popup is behind the surface it was opened from",
                is * 100.
            );
            Ok(())
        },
    )
}

/// Every popup is drawn over the surface it is opened from.
fn every_popup_is_drawn_over_what_it_is_opened_from() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    let mut checked = 0;
    for host in HOSTS {
        for popup in POPUPS
            .into_iter()
            .filter(|popup| host.is_covered_by(*popup))
        {
            checked += 1;
            if let Err(error) = popup_over_host(&mut harness, host, popup) {
                wrong.push(format!("{popup:?} from {host:?}: {error:#}"));
            }
        }
    }
    println!("{checked} pairs of a surface and a popup");
    assert!(
        wrong.is_empty(),
        "{} of {checked}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A modal dialog is drawn over what was open before it and stays open under
/// it: a tooltip held visible, a drawer and a non-modal dialog, on the page
/// and in the dialog under it. A menu, a list or a popover closes as the
/// dialog opens, so there is none to be over.
///
/// The dialog has the same pixels with the surface under it and without.
fn a_modal_dialog_is_drawn_over_what_stays_open_under_it() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    for host in [
        Host::Page,
        Host::Drawer,
        Host::Modal,
        Host::NestedModal,
        Host::NonModal,
    ] {
        for under in [Popup::Tooltip, Popup::Drawer, Popup::NonModal] {
            let result = with_window(
                &mut harness,
                move |states, _, cx| {
                    let under = div().pl(px(200.)).child(under.draw(states));
                    div()
                        .child(host.draw(under.into_any_element(), states, cx))
                        .child(
                            Dialog::new("over", &states.over)
                                .title("Over everything")
                                .child(div().h(px(420.))),
                        )
                        .into_any_element()
                },
                |session, states| modal_over(session, states, host, under),
            );
            if let Err(error) = result {
                wrong.push(format!("over a {under:?} from {host:?}: {error:#}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Opens `under` and then the dialog, and says what is wrong with what is
/// drawn.
fn modal_over(
    session: &mut Session<'_>,
    states: &Rc<States>,
    host: Host,
    under: Popup,
) -> Result<()> {
    /// The box of the one surface with the id `id` that `earlier` has not.
    fn opened(earlier: &Capture, now: &Capture, id: &ElementId) -> Result<Rect> {
        let earlier: Vec<_> = boxes(earlier, id).map(|found| &found.path).collect();
        let mut opened = boxes(now, id).filter(|found| !earlier.contains(&&found.path));
        match (opened.next(), opened.next()) {
            (Some(found), None) => Ok(found.rect),
            (found, _) => {
                anyhow::bail!("{} surfaces, not one", if found.is_some() { 2 } else { 0 })
            }
        }
    }

    let start = session.capture()?;
    under.open(session, states)?;
    settle(session)?;
    let before = session.capture()?;
    let surface = opened(&start, &before, &under.surface())?;
    session.drive({
        let states = states.clone();
        move |window, cx, _| states.over.open(window, cx)
    })?;
    settle(session)?;
    let with = session.capture()?;
    keep(&with, format!("over-{host:?}-{under:?}"))?;
    let dialog = opened(&before, &with, &dialog::part::SURFACE.into())?;
    ensure!(
        boxes(&with, &under.surface()).any(|found| found.rect == surface),
        "it did not stay open under the dialog"
    );
    let (left, right) = (surface.x.max(dialog.x), surface.right().min(dialog.right()));
    let (top, bottom) = (
        surface.y.max(dialog.y),
        surface.bottom().min(dialog.bottom()),
    );
    ensure!(
        right - left > 20. && bottom - top > 10.,
        "the dialog does not open where it is: the test shows nothing"
    );
    session.drive({
        let states = states.clone();
        move |window, cx, _| {
            states.shown.set(false);
            states.dialog.close(window, cx);
            window.refresh();
        }
    })?;
    settle(session)?;
    let without = session.capture()?;
    ensure!(
        !boxes(&without, &under.surface()).any(|found| found.rect == surface),
        "it did not close"
    );
    let differ = pixels_that_differ(&with, &without, dialog);
    ensure!(differ == 0, "{differ} pixels of the dialog are not its own");
    Ok(())
}

/// How many pixels of `rect`, inside its rounded corners, `one` and `other`
/// do not have in common.
fn pixels_that_differ(one: &Capture, other: &Capture, rect: Rect) -> u32 {
    const CORNER: i32 = 12;
    let mut count = 0;
    for y in rect.y as i32 + CORNER..rect.bottom() as i32 - CORNER {
        for x in rect.x as i32 + CORNER..rect.right() as i32 - CORNER {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            count += u32::from(one.pixel(x, y) != other.pixel(x, y));
        }
    }
    count
}

/// The red of the darkest pixel of the title bar from `left` to `right`.
fn darkest(capture: &Capture, left: f32, right: f32) -> u8 {
    let mut darkest = u8::MAX;
    for y in 0..TITLE_BAR_HEIGHT.as_f32() as u32 {
        for x in left as u32..right as u32 {
            if let Some(pixel) = capture.pixel(x as f32 + 0.5, MARGIN + y as f32 + 0.5) {
                darkest = darkest.min(pixel[0]);
            }
        }
    }
    darkest
}

/// The window's buttons are not under the scrim of a modal dialog, nor of
/// one opened from it, and are under a popup that reaches them.
fn the_window_buttons_are_drawn_over_every_scrim() {
    const PLATFORM_DRAWS_THEM: bool = cfg!(target_os = "macos");
    if PLATFORM_DRAWS_THEM {
        println!("the system draws the window's buttons");
        return;
    }
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    for host in [
        Host::Modal,
        Host::NestedModal,
        Host::ThirdModal,
        Host::BaseDialog,
    ] {
        let result = with_window(
            &mut harness,
            move |states, _, cx| {
                let bar = TitleBar::new().window_controls(true).title("Window");
                let page = div().size_full().child(bar);
                if states.shown.get() {
                    let inner = div().h(px(40.)).into_any_element();
                    page.child(host.draw(inner, states, cx)).into_any_element()
                } else {
                    page.into_any_element()
                }
            },
            |session, states| {
                let before = session.capture()?;
                states.shown.set(true);
                session.drive(|window, _, _| window.refresh())?;
                settle(session)?;
                let after = session.capture()?;
                keep(&after, format!("chrome-{host:?}"))?;
                // The bar ends with the buttons, which are glyphs with nothing
                // behind them. A glyph under the scrim is darker than its own
                // colour; the scrim over the bar alone is not.
                let ink = session.read(|_, cx| cx.fluent().colors.neutral_foreground_1)?;
                let ink = fluent_snapshot::rgba8(ink)[0];
                let right = VIEWPORT.0 - MARGIN;
                let (was, is) = (
                    darkest(&before, right - BUTTONS, right),
                    darkest(&after, right - BUTTONS, right),
                );
                ensure!(
                    was.abs_diff(ink) <= 2,
                    "the title bar draws no buttons: the darkest pixel is {was}, not {ink}"
                );
                let over = is.abs_diff(ink) <= 2;
                // An application's own dialog is not one the title bar knows
                // of: its scrim covers the bar, as it always has.
                let expected = host != Host::BaseDialog;
                ensure!(
                    over == expected,
                    "the window's buttons are {} the scrim",
                    if over { "over" } else { "under" }
                );
                Ok(())
            },
        );
        if let Err(error) = result {
            wrong.push(format!("{host:?}: {error:#}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The marks drawn over a control's neighbours, such as its focus ring, show
/// in whatever surface the control is in.
fn a_focus_ring_is_drawn_in_every_surface() {
    type Control = fn() -> AnyElement;
    let controls: [(&str, Control); 3] = [
        ("toolbar", || {
            Toolbar::new("control")
                .child(ToolbarButton::new("one").label("One"))
                .child(ToolbarButton::new("two").label("Two"))
                .into_any_element()
        }),
        ("menu list", || {
            MenuList::new()
                .with_id("control")
                .entry(MenuItem::new("one", "One"))
                .into_any_element()
        }),
        ("table", || {
            Table::new("control")
                .column(TableColumn::new("name", "Name").sortable(true))
                .rows([TableRow::new("row").cell("Alpha")])
                .on_sort_change(|_, _, _| {})
                .into_any_element()
        }),
    ];
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    for host in HOSTS {
        for (name, control) in controls {
            let result = with_window(
                &mut harness,
                move |states, _, cx| host.draw(control(), states, cx),
                |session, _| {
                    let ring = session.read(|_, cx| cx.fluent().colors.stroke_focus_2)?;
                    let ring = fluent_snapshot::rgba8(ring);
                    let mut seen = 0;
                    for _ in 0..6 {
                        session.key("tab")?;
                        settle(session)?;
                        let capture = session.capture()?;
                        keep(&capture, format!("ring-{host:?}-{name}"))?;
                        let fill: ElementId = "fill".into();
                        let Some(fill) = boxes(&capture, &fill).next() else {
                            anyhow::bail!("the surface is not drawn");
                        };
                        seen = pixels_of(&capture, fill.rect, ring);
                        if seen > 20 {
                            break;
                        }
                    }
                    ensure!(seen > 20, "no ring is drawn: {seen} pixels of its colour");
                    Ok(())
                },
            );
            if let Err(error) = result {
                wrong.push(format!("a {name} in {host:?}: {error:#}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The focus ring of a menu's item is drawn over the menu, however the menu
/// was opened and whatever it was opened from.
fn a_focus_ring_is_drawn_in_every_menu() {
    let menus: [(Popup, &[&str]); 3] = [
        (Popup::Menu, &["down"]),
        (Popup::ContextMenu, &["down"]),
        (Popup::Submenu, &["down", "right"]),
    ];
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    for host in HOSTS {
        for (menu, keys) in menus {
            let result = with_window(
                &mut harness,
                move |states, _, cx| host.draw(menu.draw(states), states, cx),
                |session, states| {
                    menu.open(session, states)?;
                    settle(session)?;
                    for key in keys {
                        session.key(key)?;
                        settle(session)?;
                    }
                    let capture = session.capture()?;
                    keep(&capture, format!("ring-{host:?}-{menu:?}"))?;
                    let ring = session.read(|_, cx| cx.fluent().colors.stroke_focus_2)?;
                    let ring = fluent_snapshot::rgba8(ring);
                    let surface = menu.surface();
                    let Some(surface) = boxes(&capture, &surface).next() else {
                        anyhow::bail!("the menu is not drawn");
                    };
                    let seen = pixels_of(&capture, surface.rect, ring);
                    ensure!(seen > 20, "no ring is drawn: {seen} pixels of its colour");
                    Ok(())
                },
            );
            if let Err(error) = result {
                wrong.push(format!("{menu:?} from {host:?}: {error:#}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The focus ring of a compact option list, whose rows touch, is drawn over
/// the list in every surface the list can open from.
fn a_focus_ring_is_drawn_in_every_compact_option_list() {
    let mut harness = Harness::new().expect("the harness starts");
    let mut wrong = Vec::new();
    for host in HOSTS {
        let result = with_window(
            &mut harness,
            move |states, _, cx| host.draw(Popup::Dropdown.draw(states), states, cx),
            |session, states| {
                session.drive(|_, cx, _| change_control_size(FluentSize::Small, cx))?;
                settle(session)?;
                Popup::Dropdown.open(session, states)?;
                settle(session)?;
                session.key("down")?;
                settle(session)?;
                let capture = session.capture()?;
                keep(&capture, format!("ring-{host:?}-CompactDropdown"))?;
                let ring = session.read(|_, cx| cx.fluent().colors.stroke_focus_2)?;
                let ring = fluent_snapshot::rgba8(ring);
                let surface = Popup::Dropdown.surface();
                let Some(surface) = boxes(&capture, &surface).next() else {
                    anyhow::bail!("the list is not drawn");
                };
                let first: ElementId = FRUIT[0].into();
                let second: ElementId = FRUIT[1].into();
                let Some(first) = boxes(&capture, &first).next() else {
                    anyhow::bail!("the first option is not drawn");
                };
                let Some(second) = boxes(&capture, &second).next() else {
                    anyhow::bail!("the second option is not drawn");
                };
                ensure!(
                    (second.rect.y - first.rect.bottom()).abs() < 0.5,
                    "the rows do not touch: {}px apart",
                    second.rect.y - first.rect.bottom()
                );
                let seen = pixels_of(&capture, surface.rect, ring);
                ensure!(seen > 20, "no ring is drawn: {seen} pixels of its colour");
                Ok(())
            },
        );
        if let Err(error) = result {
            wrong.push(format!("CompactDropdown from {host:?}: {error:#}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How many pixels of `rect` are of `color`.
fn pixels_of(capture: &Capture, rect: Rect, color: Rgba<u8>) -> u32 {
    let mut count = 0;
    for y in rect.y as i32..rect.bottom() as i32 {
        for x in rect.x as i32..rect.right() as i32 {
            let pixel = capture.pixel(x as f32 + 0.5, y as f32 + 0.5);
            count += u32::from(pixel == Some(color));
        }
    }
    count
}

fn main() -> std::process::ExitCode {
    fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
        every_popup_is_drawn_over_what_it_is_opened_from,
        a_modal_dialog_is_drawn_over_what_stays_open_under_it,
        the_window_buttons_are_drawn_over_every_scrim,
        a_focus_ring_is_drawn_in_every_surface,
        a_focus_ring_is_drawn_in_every_menu,
        a_focus_ring_is_drawn_in_every_compact_option_list,
    ])
}
