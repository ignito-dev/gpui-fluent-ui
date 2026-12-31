//! The pane beside the list: the open job, its tabs and its form.

use gpui_fluent_ui::base::{h_flex, v_flex};
use gpui_fluent_ui::component::layout::{ScrollArea, Space};
use gpui_fluent_ui::component::{
    Badge, BadgeAppearance, Button, Field, FieldValidationState, Input, Tab, TabList, Text,
    TextRole, Textarea,
};
use gpui_fluent_ui::prelude::FluentBuilder as _;
use gpui_fluent_ui::*;

use super::{Workbench, empty_state};

impl Workbench {
    pub(super) fn details(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(job) = self.job() else {
            return empty_state(
                "no-selection",
                "No job selected",
                "Choose one from the list.",
            )
            .into_any_element();
        };
        let (stage, colour) = job.stage_badge();
        let header = v_flex()
            .gap(Space::Xs)
            .child(
                h_flex()
                    .gap(Space::S)
                    .child(
                        Text::new(job.bike.clone())
                            .with_role(TextRole::Subtitle1)
                            .with_heading_level(2)
                            .truncate(),
                    )
                    .child(
                        Badge::new("stage")
                            .label(stage)
                            .with_appearance(BadgeAppearance::Tint)
                            .with_color(colour)
                            .announce(true),
                    ),
            )
            .child(Text::new(job.customer.clone()).secondary());

        let tabs = TabList::new("job-tabs")
            .selected_value(self.tab.clone())
            .on_select(cx.listener(|this, tab: &SharedString, _, cx| {
                this.tab = tab.clone();
                this.scroll.set_offset(Point::default());
                cx.notify();
            }))
            .tab(Tab::new("details").label("Details"))
            .tab(Tab::new("edit").label("Edit"));

        // Each tab is a region that scrolls. The details hold nothing that
        // takes focus, so the region is a Tab stop and the keyboard can
        // scroll it. In the form, Tab brings each control into view.
        let (area, rows) = if self.tab == "edit" {
            (ScrollArea::new("job-form"), self.form(cx))
        } else {
            let facts = [
                fact("Work", job.work.clone()),
                fact("Due", job.due),
                fact("Ticket", format!("WB-{:04}", job.id)),
            ];
            (
                ScrollArea::new("job-details").tab_stop("Job details"),
                facts.map(IntoElement::into_any_element).into(),
            )
        };
        v_flex()
            .size_full()
            .p(Space::L)
            .gap(Space::M)
            .child(header)
            .child(tabs)
            .child(
                div().flex_1().min_h_0().child(
                    area.track_scroll(&self.scroll)
                        .gap(Space::M)
                        // Room for focus rings and the scrollbar.
                        .p(Space::Xs)
                        .pr(Space::L)
                        .children(rows),
                ),
            )
            .into_any_element()
    }

    fn form(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // `Field` lays out the label and the message, and names the control.
        let mut customer = Field::new("customer", "Customer").required(true);
        let missing = self.customer.read(cx).value().is_empty();
        if missing {
            customer = customer.with_validation(FieldValidationState::Error, "Enter a name");
        }
        let edited = self.is_edited(cx);
        // Each change draws the view again, for the message and the buttons.
        let rows = [
            customer
                .control(
                    Input::new(&self.customer).on_change(cx.listener(|_, _, _, cx| cx.notify())),
                )
                .into_any_element(),
            Field::new("bike", "Bike")
                .control(Input::new(&self.bike).on_change(cx.listener(|_, _, _, cx| cx.notify())))
                .into_any_element(),
            Field::new("work", "Work to do")
                .control(
                    Textarea::new(&self.work).on_change(cx.listener(|_, _, _, cx| cx.notify())),
                )
                .into_any_element(),
            h_flex()
                .gap(Space::S)
                .child(
                    Button::new("save")
                        .primary()
                        .label("Save")
                        .disabled(missing)
                        .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                )
                .when(edited, |buttons| {
                    buttons.child(Button::new("discard").label("Discard changes").on_click(
                        cx.listener(|this, _, window, cx| this.open(this.open_job, window, cx)),
                    ))
                })
                .into_any_element(),
        ];
        rows.map(|row| div().max_w(px(420.)).child(row).into_any_element())
            .into()
    }
}

fn fact(label: &'static str, value: impl Into<SharedString>) -> Div {
    v_flex()
        .child(Text::new(label).with_role(TextRole::Caption1).secondary())
        .child(Text::new(value.into()).with_id(label).wrap(true))
}
