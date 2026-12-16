//! The Accordion page's examples.

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Accordion, AccordionExpandIconPosition, AccordionItem, AccordionSize, Button, Text,
};
use gpui_fluent_ui::{App, Entity, IntoElement, ParentElement, SharedString, Styled as _, Window};

pub const SOURCE: &str = include_str!("accordion.rs");

/// Pass the updated item IDs back to `open_items` on each render.
fn keep_open(accordion: Accordion, open: Entity<Vec<SharedString>>, cx: &App) -> Accordion {
    accordion
        .open_items(open.read(cx).clone())
        .on_open_items_change(move |items: &[SharedString], _, cx| {
            let items = items.to_vec();
            open.update(cx, |open, cx| {
                *open = items;
                cx.notify();
            })
        })
}

/// Allow one checkout step at a time and let users collapse the last open step.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let open = window.use_keyed_state("accordion-example/open", cx, |_, _| {
        vec![SharedString::from("delivery")]
    });
    let accordion = Accordion::new("accordion-example/checkout")
        .collapsible(true)
        .item(
            AccordionItem::new("delivery", "Delivery")
                .child(Text::new("Standard delivery, three to five working days.")),
        )
        .item(AccordionItem::new("payment", "Payment").child(Text::new(
            "The card ending 4421, billed when the order ships.",
        )))
        .item(
            AccordionItem::new("review", "Review")
                .child(Text::new("Two items, £38.50 with delivery.")),
        );
    keep_open(accordion, open, cx).w_full()
}

/// Enable `multiple` so readers can compare sections without closing them.
pub fn multiple(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let open = window.use_keyed_state("accordion-example/multiple-open", cx, |_, _| {
        vec![SharedString::from("opening"), SharedString::from("closing")]
    });
    let accordion = Accordion::new("accordion-example/hours")
        .multiple(true)
        .collapsible(true)
        .item(
            AccordionItem::new("opening", "Opening hours")
                .child(Text::new("Monday to Saturday, 9:00 to 17:30.")),
        )
        .item(
            AccordionItem::new("holidays", "Holidays")
                .child(Text::new("Closed on public holidays.")),
        )
        .item(
            AccordionItem::new("closing", "Last entry")
                .child(Text::new("Half an hour before closing.")),
        );
    keep_open(accordion, open, cx).w_full()
}

/// Use small headers with trailing chevrons for a compact settings list.
pub fn compact(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let open = window.use_keyed_state("accordion-example/compact-open", cx, |_, _| {
        Vec::<SharedString>::new()
    });
    let accordion = Accordion::new("accordion-example/settings")
        .collapsible(true)
        .with_accordion_size(AccordionSize::Small)
        .with_expand_icon_position(AccordionExpandIconPosition::End)
        .item(
            AccordionItem::new("account", "Account")
                .child(Text::new("Signed in as the workshop's shared account.")),
        )
        .item(
            AccordionItem::new("sync", "Sync").child(Text::new("Changes sync every five minutes.")),
        )
        .item(AccordionItem::new("billing", "Billing, for owners only").disabled(true));
    keep_open(accordion, open, cx).w_full()
}

/// Jump to a header without opening it. Press Enter to toggle the panel.
pub fn focus_header(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let focus = window.use_keyed_state("checkout/payment-focus", cx, |_, cx| cx.focus_handle());
    let focus = focus.read(cx).clone();
    let open = window.use_keyed_state("checkout/open", cx, |_, _| Vec::<SharedString>::new());
    let sections = Accordion::new("checkout")
        .collapsible(true)
        .item(AccordionItem::new("shipping", "Shipping").child("Standard delivery"))
        .item(
            AccordionItem::new("payment", "Payment")
                .track_focus(&focus)
                .child("Pay by card"),
        );
    stack(Space::S)
        .w_full()
        .child(
            Button::new("jump-payment")
                .self_start()
                .label("Go to payment")
                .on_click(move |_, window, cx| focus.focus(window, cx)),
        )
        .child(keep_open(sections, open, cx).w_full())
}
