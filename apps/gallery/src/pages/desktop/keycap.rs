//! The Keycap page, key caps: the first page of the desktop application tier.
//!
//! Fluent UI React has no key caps, so the cases are this page's own, named
//! `keycap/<platform>/<shortcut>/<state>`. `<platform>` is whose names the caps
//! use: `windows`, `macos` and `linux` name the keys as that platform does
//! wherever the gallery runs, and `running` as the platform it runs on, so
//! that case differs between the platforms' approved pictures and the others
//! do not.

use gpui_fluent_ui::component::Keycap;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Keystroke, OperatingSystem,
    Render, ScrollHandle, Window,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "keycap",
    "Keycap",
    cases,
    |_, cx| cx.new(|_| KeycapPage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
);

/// Whose names the caps use: a platform's, or `None` for the platform the
/// gallery runs on.
const PLATFORMS: &[(Option<OperatingSystem>, &str)] = &[
    (Some(OperatingSystem::Windows), "windows"),
    (Some(OperatingSystem::Mac), "macos"),
    (Some(OperatingSystem::Linux), "linux"),
    (None, "running"),
];

/// One shortcut of the page: its segment, the keystrokes as GPUI parses
/// them, and whether it is drawn disabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shortcut {
    segment: &'static str,
    keystrokes: &'static [&'static str],
    state: State,
}

const fn shortcut(segment: &'static str, keystrokes: &'static [&'static str]) -> Shortcut {
    Shortcut {
        segment,
        keystrokes,
        state: State::Rest,
    }
}

/// The groups of the page, each a card, and the shortcuts in each.
const GROUPS: &[(&str, &[Shortcut])] = &[
    (
        "Letters and modifiers",
        &[
            shortcut("letter", &["k"]),
            shortcut("modifiers", &["ctrl-shift-k"]),
            shortcut("platform-key", &["cmd-shift-s"]),
            shortcut("all-modifiers", &["ctrl-alt-shift-cmd-k"]),
        ],
    ),
    (
        "Named keys",
        &[
            shortcut("function-key", &["shift-f5"]),
            shortcut("arrow", &["alt-left"]),
            shortcut("enter", &["ctrl-enter"]),
            shortcut("escape", &["escape"]),
            shortcut("page", &["ctrl-pagedown"]),
            shortcut("delete", &["ctrl-backspace"]),
        ],
    ),
    (
        "Chords and states",
        &[
            shortcut("chord", &["ctrl-k", "ctrl-c"]),
            Shortcut {
                segment: "modifiers",
                keystrokes: &["ctrl-shift-k"],
                state: State::Disabled,
            },
        ],
    ),
];

/// One key caps specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    os: Option<OperatingSystem>,
    platform: &'static str,
    shortcut: Shortcut,
}

impl Spec {
    /// Key caps take no input, so every case is at rest or disabled, and a
    /// window can show each.
    fn case(self) -> Case {
        let state = self.shortcut.state;
        Case::new(
            &[
                PAGE.slug,
                self.platform,
                self.shortcut.segment,
                state.segment(),
            ],
            state,
            Support::Supported,
        )
    }

    /// The caps of the case, built from the values its name carries.
    fn caps(self) -> Keycap {
        let keystrokes = self
            .shortcut
            .keystrokes
            .iter()
            .map(|source| Keystroke::parse(source).expect("the page's keystrokes parse"));
        let caps = Keycap::chord(keystrokes)
            .with_id(self.case().element_id())
            .disabled(self.shortcut.state == State::Disabled);
        match self.os {
            Some(os) => caps.with_os(os),
            None => caps,
        }
    }
}

/// Every specimen: platform by platform, the groups' shortcuts in order.
fn specs() -> impl Iterator<Item = Spec> {
    PLATFORMS.iter().flat_map(|(os, platform)| {
        GROUPS.iter().flat_map(move |(_, shortcuts)| {
            shortcuts.iter().map(move |shortcut| Spec {
                os: *os,
                platform,
                shortcut: *shortcut,
            })
        })
    })
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| KeycapPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every key caps specimen, or one of them.
struct KeycapPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl KeycapPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// A row's heading: the shortcut, and its state where it is not at rest.
fn heading(shortcut: &Shortcut) -> &'static str {
    match (shortcut.segment, shortcut.state) {
        ("modifiers", State::Disabled) => "modifiers, disabled",
        (segment, _) => segment,
    }
}

impl Render for KeycapPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return spec.caps().into_any_element();
        }

        let columns: Vec<&'static str> = PLATFORMS.iter().map(|(_, segment)| *segment).collect();
        let groups = GROUPS.iter().map(|(title, shortcuts)| {
            let rows = shortcuts
                .iter()
                .map(|shortcut| {
                    let cells: Vec<AnyElement> = PLATFORMS
                        .iter()
                        .map(|(os, platform)| {
                            Spec {
                                os: *os,
                                platform,
                                shortcut: *shortcut,
                            }
                            .caps()
                            .into_any_element()
                        })
                        .collect();
                    Row::new(heading(shortcut), cells)
                })
                .collect();
            // 14rem: room for the four modifiers and a key on Windows.
            specimen::states(*title, specimen::matrix(&columns, rows, Lane::Rems(14.)))
        });

        let header = specimen::page_header(
            PAGE.label,
            "Show keyboard shortcuts using the key names for the current platform.",
        )
        .examples([
            example!(lead, keycap::lead(window, cx)),
            example!("On each platform", keycap::platforms()),
            example!("As text", keycap::as_text(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
