//! An app supplying command and file results to the palette.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, CommandPalette, CommandPaletteState, PaletteGroup, PaletteItem, TITLE_BAR_HEIGHT,
};
use gpui_fluent_ui::{
    AnyView, App, AppContext as _, Bounds, Context, Entity, IntoElement, Keystroke,
    ParentElement as _, Pixels, Render, ScrollHandle, Styled as _, Window, div, point, size,
};

use crate::case::{Case, State, Support};
use crate::layout::desktop::COMMAND_PALETTE_VIEWPORT;
use crate::pages::{Frame, Isolation, Page};
use crate::{example, specimen};

pub static PAGE: Page = Page::desktop(
    "commandpalette",
    "Command palette",
    cases,
    |_, cx| cx.new(|_| PalettePage(ScrollHandle::new())).into(),
    |case, window, cx| Some(isolated(find(case)?, window, cx)),
    |case, window, cx| {
        Some(Isolation {
            view: isolated(find(case).filter(|_| case.is_supported())?, window, cx),
            frame: Frame::Viewport(COMMAND_PALETTE_VIEWPORT),
            keyboard_focus: false,
        })
    },
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sample {
    Commands,
    Filtered,
    Empty,
    Files,
    Hover,
    Pressed,
    Disabled,
    Active,
    Closed,
}

impl Sample {
    fn case(self) -> Case {
        let (segment, state) = match self {
            Self::Commands => ("commands", State::Rest),
            Self::Filtered => ("filtered", State::Rest),
            Self::Empty => ("empty", State::Rest),
            Self::Files => ("files", State::Rest),
            Self::Hover => ("row", State::Hover),
            Self::Pressed => ("row", State::Pressed),
            Self::Disabled => ("row", State::Disabled),
            Self::Active => ("row", State::Focus),
            Self::Closed => ("closed", State::Rest),
        };
        Case::new(
            &[PAGE.slug, segment, state.segment()],
            state,
            match self {
                Self::Hover | Self::Pressed => {
                    Support::Unsupported("The pointer puts the result into this state.")
                }
                _ => Support::Supported,
            },
        )
    }
}

const SAMPLES: &[Sample] = &[
    Sample::Commands,
    Sample::Filtered,
    Sample::Empty,
    Sample::Files,
    Sample::Hover,
    Sample::Pressed,
    Sample::Disabled,
    Sample::Active,
    Sample::Closed,
];

fn cases() -> Vec<Case> {
    SAMPLES.iter().map(|sample| sample.case()).collect()
}

pub fn find(case: &Case) -> Option<Sample> {
    SAMPLES
        .iter()
        .copied()
        .find(|sample| sample.case() == *case)
}

fn isolated(sample: Sample, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| IsolatedPalette::new(sample, window, cx)).into()
}

fn commands() -> Vec<PaletteGroup> {
    vec![
        PaletteGroup::new("Recently used")
            .item(PaletteItem::new("theme", "Switch theme").icon(IconName::DarkTheme)),
        PaletteGroup::new("Workspace")
            .item(PaletteItem::new("export", "Export project").icon(IconName::Share))
            .item(
                PaletteItem::new("save", "Save project")
                    .icon(IconName::Save)
                    .shortcut([Keystroke::parse(if cfg!(target_os = "macos") {
                        "cmd-s"
                    } else {
                        "ctrl-s"
                    })
                    .expect("Save shortcut")]),
            )
            .item(
                PaletteItem::new("undo", "Undo last action")
                    .icon(IconName::ArrowUndo)
                    .disabled(true),
            ),
    ]
}

fn results(sample: Sample) -> Vec<PaletteGroup> {
    match sample {
        Sample::Files => vec![
            PaletteGroup::ungrouped()
                .item(PaletteItem::new("budget", "Q3 budget.xlsx").icon(IconName::Document))
                .item(PaletteItem::new("roadmap", "Team roadmap.pdf").icon(IconName::Document)),
        ],
        Sample::Filtered => vec![
            PaletteGroup::new("Workspace")
                .item(
                    PaletteItem::new("export", "Export project")
                        .icon(IconName::Share)
                        .highlights(std::iter::once(7..14)),
                )
                .item(
                    PaletteItem::new("save", "Save project")
                        .icon(IconName::Save)
                        .highlights(std::iter::once(5..12)),
                ),
        ],
        Sample::Empty => Vec::new(),
        Sample::Disabled => vec![
            PaletteGroup::ungrouped().item(
                PaletteItem::new("undo", "Undo last action")
                    .icon(IconName::ArrowUndo)
                    .disabled(true),
            ),
        ],
        _ => commands(),
    }
}

struct PalettePage(ScrollHandle);

impl Render for PalettePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = specimen::foundation_header(
            PAGE.label,
            "Let people search for commands or files and open them from the keyboard.",
        );
        let launcher =
            specimen::examples([
                example!("Commands and files", commandpalette::lead(window, cx)).wide(),
            ]);
        specimen::page(&self.0, header, [launcher])
    }
}

struct IsolatedPalette {
    palette: Entity<CommandPaletteState>,
    sample: Sample,
}

impl IsolatedPalette {
    fn new(sample: Sample, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let palette = cx.new(|cx| CommandPaletteState::new(window, cx));
        if sample != Sample::Closed {
            palette.update(cx, |state, cx| {
                state.set_results(results(sample), cx);
                match sample {
                    Sample::Filtered => state.set_query("project", window, cx),
                    Sample::Empty => state.set_query("archive", window, cx),
                    Sample::Files => state.set_placeholder("Search files", window, cx),
                    _ => {}
                }
                state.open(window, cx);
            });
        }
        Self { palette, sample }
    }
}

impl Render for IsolatedPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Reserve the standard title bar height even in a window without a title bar.
        let viewport = window.viewport_size();
        let isolated_bounds = Bounds::new(
            point(Pixels::ZERO, TITLE_BAR_HEIGHT),
            size(
                viewport.width,
                (viewport.height - TITLE_BAR_HEIGHT).max(Pixels::ZERO),
            ),
        );
        let palette = CommandPalette::new("palette", &self.palette)
            .within(isolated_bounds)
            .empty_message(if self.sample == Sample::Files {
                "No matching files"
            } else {
                "No matching commands"
            });
        div()
            .size_full()
            .flex()
            .items_start()
            .p(Space::Xl)
            .child(palette)
            .children((self.sample == Sample::Closed).then(|| {
                Button::new("open-commands")
                    .label("Open commands")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.palette.update(cx, |state, cx| {
                            state.set_query("", window, cx);
                            state.set_placeholder("Type a command", window, cx);
                            state.set_results(commands(), cx);
                            state.open(window, cx);
                        });
                    }))
            }))
    }
}
