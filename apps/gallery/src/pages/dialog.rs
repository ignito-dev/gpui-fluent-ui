//! The Dialog page.

use gpui_fluent_ui::base::{DialogHandle, h_flex, v_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Button, Dialog, Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    App, AppContext as _, Context, IntoElement, ParentElement, Pixels, Render, ScrollHandle,
    SharedString, Size, Styled, Window, div, px, size,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::layout;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "dialog",
    label: "Dialog",
    group: Group::Overlays,
    cases,
    open: |_, cx| cx.new(|_| DialogPage::new(None)).into(),
    // Every part is a region of its open dialog.
    specimen: |case, _, cx| {
        let modal = modal_of(case)?;
        Some(cx.new(|_| DialogPage::new(Some(modal))).into())
    },
    isolate,
};

/// The one case of a modal that is the whole frame: the open dialog over its
/// backdrop.
const FRAME: &str = "backdrop";

/// One of the reference page's four modals.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Modal {
    /// Composed as Fluent's Default story is: the title has no close button.
    Plain,
    /// The title is given a close button, as Fluent's "Title custom action"
    /// story gives it one.
    Closable,
    /// An action at the start of the row and two at its end, as Fluent's
    /// "Change focus" story composes them.
    Start,
    /// Four actions in one group, as Fluent's "Fluid actions" story composes
    /// them.
    Fluid,
}

impl Modal {
    const ALL: [Self; 4] = [Self::Plain, Self::Closable, Self::Start, Self::Fluid];

    /// The second segment of the modal's case names, and its dialog's id.
    fn id(self) -> &'static str {
        match self {
            Self::Plain => "dialog/modal",
            Self::Closable => "dialog/modal-close",
            Self::Start => "dialog/actions-start",
            Self::Fluid => "dialog/actions-fluid",
        }
    }

    /// The modal's one case that is the whole frame. The reference records
    /// a backdrop for the first two modals only; the others' frame is their
    /// surface's case.
    fn frame(self) -> &'static str {
        match self {
            Self::Plain | Self::Closable => FRAME,
            Self::Start | Self::Fluid => "surface",
        }
    }

    /// The named regions of the modal, in the reference's order.
    fn parts(self) -> &'static [&'static str] {
        match self {
            Self::Plain => &[
                FRAME,
                "surface",
                "body",
                "title",
                "content",
                "actions",
                "action-secondary",
                "action-primary",
            ],
            Self::Closable => &[FRAME, "body", "title", "close"],
            Self::Start => &[
                "surface",
                "body",
                "actions-start",
                "action-start",
                "actions",
                "action-primary",
                "action-secondary",
            ],
            Self::Fluid => &[
                "surface",
                "body",
                "actions",
                "action-primary",
                "action-second",
                "action-third",
                "action-secondary",
            ],
        }
    }

    fn case(self, part: &str) -> Case {
        let support = if part == self.frame() {
            Support::Supported
        } else {
            Support::Unsupported(REGION)
        };
        let variant = self.id().rsplit('/').next().unwrap_or_default();
        Case::new(&[PAGE.slug, variant, part], State::Rest, support)
    }

    fn cases(self) -> impl Iterator<Item = Case> {
        self.parts().iter().map(move |part| self.case(part))
    }
}

/// Why a region of the dialog has no isolated render.
const REGION: &str = "A region of the open dialog, which is laid out against the window and \
     cannot be framed alone. The backdrop case of the same modal (its surface case, when the \
     reference records no backdrop) renders the whole dialog at the reference viewport; the \
     reference comparison suite finds each region in that frame by its element id";

/// The reference page's viewport, which its backdrop fills. The dialog is laid
/// out against the window, so matching the capture means matching this.
pub const REFERENCE_VIEWPORT: Size<Pixels> = size(px(1200.), px(900.));

/// The element id of the secondary action, which is also its case's name.
pub const ACTION_SECONDARY: &str = "dialog/modal/action-secondary";

/// The element id of the primary action, which is also its case's name.
pub const ACTION_PRIMARY: &str = "dialog/modal/action-primary";

/// The element id of the dialog's body text.
pub const BODY_TEXT: &str = "dialog/modal/content/text";

/// The element ids of the actions that are cases, which are their case names.
pub const ACTIONS: &[&str] = &[
    ACTION_SECONDARY,
    ACTION_PRIMARY,
    "dialog/actions-start/action-start",
    "dialog/actions-start/action-primary",
    "dialog/actions-start/action-secondary",
    "dialog/actions-fluid/action-primary",
    "dialog/actions-fluid/action-second",
    "dialog/actions-fluid/action-third",
    "dialog/actions-fluid/action-secondary",
];

/// The close button of the modal that has one.
pub const CLOSE: &str = gpui_fluent_ui::component::dialog::part::CLOSE;

const BODY: &str = "This is the dialog body text. It exists to show the surface padding, the gap \
     between title, content and actions, and the body text colour, size and line height.";

fn cases() -> Vec<Case> {
    Modal::ALL.into_iter().flat_map(Modal::cases).collect()
}

/// The modal a case is a region of.
fn modal_of(case: &Case) -> Option<Modal> {
    Modal::ALL
        .into_iter()
        .find(|modal| modal.cases().any(|listed| listed == *case))
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let modal = modal_of(case).filter(|modal| *case == modal.case(modal.frame()))?;
    Some(Isolation {
        view: cx.new(|_| DialogPage::new(Some(modal))).into(),
        frame: Frame::Viewport(REFERENCE_VIEWPORT),
        keyboard_focus: false,
    })
}

/// The modal specimens and the handles that hold their open state.
struct DialogPage {
    /// One handle for each of [`Modal::ALL`], in its order.
    dialogs: [DialogHandle; 4],
    /// The modal the page is, open and with nothing else, when it is one.
    isolated: Option<Modal>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl DialogPage {
    fn new(isolated: Option<Modal>) -> Self {
        Self {
            dialogs: Modal::ALL.map(|modal| DialogHandle::new(isolated == Some(modal))),
            isolated,
            scroll: ScrollHandle::new(),
        }
    }

    fn handle(&self, modal: Modal) -> &DialogHandle {
        &self.dialogs[modal as usize]
    }

    /// One of the reference page's modals: its copy, a close button if it has
    /// one, and its two actions in its order.
    fn specimen(&self, modal: Modal) -> Dialog {
        let handle = self.handle(modal);
        let close = |dialog: &DialogHandle| {
            let dialog = dialog.clone();
            move |_: &gpui_fluent_ui::ClickEvent, window: &mut Window, cx: &mut App| {
                dialog.close(window, cx)
            }
        };
        let dialog = Dialog::new(modal.id(), handle).title("Dialog title");
        // A modal's parts are found by these ids. An action that is a case
        // is named after it; the rest are named apart.
        let action = |name: &str, label: &'static str| {
            Button::new(SharedString::from(format!("{}/{name}", modal.id())))
                .label(label)
                .on_click(close(handle))
        };
        let body = |dialog: Dialog| {
            dialog.child(
                Text::new(BODY).with_id(SharedString::from(format!("{}/content/text", modal.id()))),
            )
        };
        match modal {
            Modal::Plain | Modal::Closable => body(dialog)
                .closable(modal == Modal::Closable)
                .action(action("action-secondary", "Cancel"))
                .action(action("action-primary", "Do it").primary()),
            Modal::Start => body(dialog)
                .start_action(action("action-start", "Third Action").outline())
                .action(action("action-primary", "Do Something").primary())
                .action(action("action-secondary", "Close")),
            Modal::Fluid => body(dialog)
                .action(action("action-primary", "Do Something").primary())
                .action(action("action-second", "Something Else"))
                .action(action("action-third", "Something Else"))
                .action(action("action-secondary", "Close")),
        }
    }
}

impl Render for DialogPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(modal) = self.isolated {
            return div()
                .size_full()
                .child(self.specimen(modal))
                .into_any_element();
        }

        let mono = cx.fluent().mono_family.clone();
        let parts = |modal: Modal| {
            let mono = mono.clone();
            modal.cases().map(move |case| {
                let capture = if case.is_supported() {
                    "The whole frame"
                } else {
                    "A region of the frame"
                };
                h_flex()
                    .gap(Space::L)
                    .child(
                        div().w(layout::CASE_NAME_LANE_WIDTH).flex_none().child(
                            Text::new(case.name().clone())
                                .with_role(TextRole::Caption1)
                                .font_family(mono.clone()),
                        ),
                    )
                    .child(Text::new(capture).with_role(TextRole::Caption1).secondary())
            })
        };

        // A dialog is rendered beside the button that opens it. It lays
        // itself out against the window, so it takes no room in the row.
        let groups = Modal::ALL.map(|modal| {
            let (title, open, label) = match modal {
                Modal::Plain => ("Modal", "dialog/modal/open", "Open dialog…"),
                Modal::Closable => (
                    "Modal with a close button",
                    "dialog/modal-close/open",
                    "Open dialog with a close button…",
                ),
                Modal::Start => (
                    "Actions at the start and the end",
                    "dialog/actions-start/open",
                    "Open dialog with a start action…",
                ),
                Modal::Fluid => (
                    "Fluid actions",
                    "dialog/actions-fluid/open",
                    "Open dialog with four actions…",
                ),
            };
            let dialog = self.handle(modal).clone();
            specimen::figure(
                title,
                v_flex()
                    .gap(Space::M)
                    .child(
                        h_flex()
                            .child(
                                Button::new(open)
                                    .label(label)
                                    .on_click(move |_, window, cx| dialog.open(window, cx)),
                            )
                            .child(self.specimen(modal)),
                    )
                    .child(v_flex().gap(Space::Xs).children(parts(modal))),
            )
        });

        let header = specimen::page_header(
            PAGE.label,
            "Ask for a decision in a dialog when the current task needs to pause for a \
             response.",
        )
        .examples([
            example!(lead, dialog::lead(window, cx)),
            example!("Localized close button", dialog::closable(window, cx)),
            example!("Default action", dialog::default_action(window, cx)),
            example!("Non-modal", dialog::non_modal(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
