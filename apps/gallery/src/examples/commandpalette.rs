//! Search commands and files with one palette.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, row, stack};
use gpui_fluent_ui::component::{
    Button, CommandPalette, CommandPaletteEvent, CommandPaletteState, PaletteGroup, PaletteItem,
    Text,
};
use gpui_fluent_ui::{
    App, AppContext as _, Context, Entity, IntoElement, Keystroke, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window,
};

pub const SOURCE: &str = include_str!("commandpalette.rs");

/// Type part of a command or file name and press Enter to select a result.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    window.use_keyed_state("commandpalette-example", cx, Launcher::new)
}

struct Launcher {
    palette: Entity<CommandPaletteState>,
    files: bool,
    selected: Option<SharedString>,
    _events: Subscription,
}

impl Launcher {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let palette = cx.new(|cx| CommandPaletteState::new(window, cx));
        let events = cx.subscribe(&palette, |this, palette, event, cx| match event {
            CommandPaletteEvent::QueryChange(query) => {
                let groups = results(this.files, query, cx);
                palette.update(cx, |state, cx| state.set_results(groups, cx));
            }
            CommandPaletteEvent::Run(id) => {
                this.selected = Some(id.clone());
                cx.notify();
            }
            _ => {}
        });
        Self {
            palette,
            files: false,
            selected: None,
            _events: events,
        }
    }

    fn open(&mut self, files: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.files = files;
        self.palette.update(cx, |state, cx| {
            // Programmatic query changes are silent. Supply the initial results here.
            state.set_query("", window, cx);
            state.set_placeholder(
                if files {
                    "Search files"
                } else {
                    "Type a command"
                },
                window,
                cx,
            );
            state.set_results(results(files, "", cx), cx);
            state.open(window, cx);
        });
        cx.notify();
    }
}

impl Render for Launcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        stack(Space::S)
            .child(
                row(Space::S)
                    .flex_wrap()
                    .child(
                        Button::new("open-commands")
                            .label("Open commands")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open(false, window, cx)),
                            ),
                    )
                    .child(
                        Button::new("open-files").label("Open files").on_click(
                            cx.listener(|this, _, window, cx| this.open(true, window, cx)),
                        ),
                    ),
            )
            .children(
                self.selected
                    .as_ref()
                    .map(|id| Text::new(format!("Selected {id}"))),
            )
            .child(
                CommandPalette::new("palette", &self.palette).empty_message(if self.files {
                    "No matching files"
                } else {
                    "No matching commands"
                }),
            )
    }
}

/// Match the sample labels with ASCII case folding to preserve highlight offsets.
fn results(files: bool, query: &str, cx: &App) -> Vec<PaletteGroup> {
    let query = query.trim().to_ascii_lowercase();
    let item = |id: &'static str, label: &'static str, icon: IconName| {
        let start = label.to_ascii_lowercase().find(&query)?;
        let item = PaletteItem::new(id, label).icon(icon);
        Some(if query.is_empty() {
            item
        } else {
            item.highlights(std::iter::once(start..start + query.len()))
        })
    };
    let mut groups = Vec::new();
    if files {
        let mut files = PaletteGroup::ungrouped();
        for (id, name) in [
            ("budget", "Q3 budget.xlsx"),
            ("roadmap", "Team roadmap.pdf"),
        ] {
            if let Some(file) = item(id, name, IconName::Document) {
                files = files.item(file);
            }
        }
        groups.push(files);
    } else {
        if let Some(theme) = item("theme", "Switch theme", IconName::DarkTheme) {
            groups.push(PaletteGroup::new("Recently used").item(theme));
        }
        let mut commands = PaletteGroup::new("Workspace");
        if let Some(export) = item("export", "Export project", IconName::Share) {
            commands = commands.item(export);
        }
        if let Some(save) = item("save", "Save project", IconName::Save) {
            let keys = Keystroke::parse_with_os("secondary-s", cx.platform_info().os)
                .expect("Save shortcut");
            commands = commands.item(save.shortcut([keys]));
        }
        if let Some(undo) = item("undo", "Undo last action", IconName::ArrowUndo) {
            commands = commands.item(undo.disabled(true));
        }
        groups.push(commands);
    }
    groups
}
