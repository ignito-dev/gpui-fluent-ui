//! Workspace selection, appearance, shortcuts and local storage.
//!
//! Every setting takes effect as it is changed and is written to the
//! workspace file with everything else. The store applies the theme, the
//! brand colour and the density; the shell rebinds the shortcuts.

use std::collections::BTreeMap;

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::input::{InputEvent, InputState};
use gpui_fluent_ui::base::slider::{SliderEvent, SliderState};
use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::layout::{Page, stack};
use gpui_fluent_ui::component::{
    AvatarSize, Button, Dropdown, DropdownState, Field, FieldValidationState, Input, Keycap, Link,
    Radio, RadioGroup, RadioGroupLayout, SettingsCard, SettingsExpander, Sizable as _, Slider,
    Swatch, SwatchPicker, SwatchShape, SwatchSpacing, Switch, Text, TextRole, Toast, ToastIntent,
    control_size,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AppContext as _, Context, ElementId, Entity, EventEmitter, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Render,
    ScrollHandle, SharedString, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _,
};
use planner_core::{BrandColour, Chord, Command, Density, RgbHex, Theme, WorkspaceMode};

use crate::labels;
use crate::layout::{FILTER_TEXT_WIDTH, SHORTCUT_WIDTH};
use crate::metrics::Space;
use crate::route::Request;
use crate::shortcuts;
use crate::store::{Store, StoreEvent};
use crate::theme;

/// Element ids a test finds the screen's parts by.
pub mod id {
    pub const SCREEN: &str = "settings";
    /// The stack of settings expander sections.
    pub const SECTIONS: &str = "settings-sections";
    pub const SECTION_APPEARANCE: &str = "settings-appearance";
    pub const SECTION_SHORTCUTS: &str = "settings-shortcuts";
    pub const SECTION_DATA: &str = "settings-data";
    pub const CHOOSE_PHOTO: &str = "choose-photo";
    pub const REMOVE_PHOTO: &str = "remove-photo";
    pub const MODE_CARD: &str = "workspace-mode-card";
    pub const MODE: &str = "setting-single-user";
    pub const THEME: &str = "setting-theme";
    pub const BRAND: &str = "setting-brand";
    pub const BRAND_CUSTOM: &str = "setting-brand-custom";
    pub const HUE: &str = "setting-hue";
    pub const HEX: &str = "setting-hex";
    pub const SWATCH: &str = "setting-swatch";
    pub const DENSITY: &str = "setting-density";
    pub const ACCOUNT: &str = "setting-account";
    pub const DATA_FILE: &str = "setting-data-file";
    pub const RESET_ALL: &str = "reset-shortcuts";
    /// A command's settings card: `("shortcut", index in Command::ALL)`.
    pub const SHORTCUT: &str = "shortcut";
    /// A command's current binding caps: `("shortcut-keycap", index)`.
    pub const KEYCAP: &str = "shortcut-keycap";
    /// The button that applies a typed shortcut: `("shortcut-apply", index)`.
    pub const APPLY: &str = "shortcut-apply";
    /// A command's shortcut validation error: `("shortcut-error", index)`.
    pub const SHORTCUT_ERROR: &str = "shortcut-error";
    /// The button that puts a command's shortcut back: `("shortcut-reset", index)`.
    pub const RESET: &str = "shortcut-reset";
}

const APPEARANCE: &str = "appearance";
const SHORTCUTS: &str = "shortcuts";
const DATA: &str = "data";

/// What the brand colour setting says in high contrast, where the palette comes
/// from the system and reads none of the brand ramp.
const HIGH_CONTRAST_BRAND: &str = "High contrast takes its colours from the system. Your chosen brand colour returns in Light or Dark.";

fn theme_label(theme: Theme) -> &'static str {
    match theme {
        Theme::Light => "Light",
        Theme::Dark => "Dark",
        Theme::HighContrast => "High contrast",
    }
}

fn brand_label(colour: BrandColour) -> &'static str {
    match colour {
        BrandColour::Blue => "Blue",
        BrandColour::Teal => "Teal",
        BrandColour::Purple => "Purple",
        BrandColour::Coral => "Coral",
        BrandColour::Custom(_) => "Custom",
    }
}

fn command_index(command: Command) -> u64 {
    Command::ALL
        .iter()
        .position(|other| *other == command)
        .unwrap_or_default() as u64
}

/// The element id of a part of the row of `command`.
pub fn shortcut_part(part: &'static str, command: Command) -> ElementId {
    ElementId::NamedInteger(part.into(), command_index(command))
}

pub struct SettingsScreen {
    store: Entity<Store>,
    open: Vec<SharedString>,
    hue: Entity<SliderState>,
    hex: Entity<InputState>,
    hex_error: Option<SharedString>,
    shortcut_fields: Vec<(Command, Entity<InputState>)>,
    shortcut_errors: BTreeMap<Command, SharedString>,
    profile_name: Entity<InputState>,
    choosing_photo: bool,
    account: Entity<DropdownState>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Request> for SettingsScreen {}

impl SettingsScreen {
    pub fn new(store: &Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = store.read(cx).settings().clone();
        let custom = match settings.brand_colour() {
            BrandColour::Custom(colour) => colour,
            other => theme::hue_colour(theme::hue_of_brand(other)),
        };
        let hue = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(359.)
                .step(1.)
                .default_value(theme::hue_of(custom) * 360.)
        });
        let hex = cx.new(|cx| InputState::new(window, cx).default_value(custom.to_string()));
        let profile_name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Your name")
                .default_value(settings.profile_name().to_owned())
                .validate(|name, _| name.chars().count() <= 80 && !name.contains(char::is_control))
        });
        let mut subscriptions = vec![
            cx.subscribe(&profile_name, |screen, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let name = field.read(cx).value();
                    screen.store.update(cx, |store, cx| {
                        store.edit_settings(cx, |settings| settings.set_profile_name(&name));
                    });
                }
            }),
            cx.subscribe_in(
                &hue,
                window,
                |screen, _, event: &SliderEvent, window, cx| {
                    let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
                    let colour = theme::hue_colour(value.end() / 360.);
                    screen.hex_error = None;
                    screen.hex.update(cx, |hex, cx| {
                        if hex.value() != colour.to_string() {
                            hex.set_value(colour.to_string(), window, cx);
                        }
                    });
                    screen.set_brand(BrandColour::Custom(colour), cx);
                },
            ),
            cx.subscribe_in(
                &hex,
                window,
                |screen, hex, event: &InputEvent, window, cx| {
                    if !matches!(event, InputEvent::Change) {
                        return;
                    }
                    match hex.read(cx).value().trim().parse::<RgbHex>() {
                        Ok(colour) => {
                            screen.hex_error = None;
                            screen.hue.update(cx, |hue, cx| {
                                hue.set_value(theme::hue_of(colour) * 360., window, cx);
                            });
                            screen.set_brand(BrandColour::Custom(colour), cx);
                        }
                        Err(error) => screen.hex_error = Some(error.to_string().into()),
                    }
                    cx.notify();
                },
            ),
            cx.subscribe_in(
                store,
                window,
                |screen, _, event: &StoreEvent, window, cx| {
                    if *event == StoreEvent::SettingsChanged {
                        screen.write_shortcuts(window, cx);
                    }
                },
            ),
            cx.observe(store, |_, _, cx| cx.notify()),
        ];
        let shortcut_fields: Vec<_> = Command::ALL
            .into_iter()
            .map(|command| {
                let field = cx.new(|cx| {
                    InputState::new(window, cx)
                        .default_value(settings.shortcut(command).to_string())
                });
                subscriptions.push(cx.subscribe_in(
                    &field,
                    window,
                    move |screen, _, event: &InputEvent, window, cx| match event {
                        InputEvent::PressEnter { .. } => screen.apply_shortcut(command, window, cx),
                        // A message about what was typed before is stale.
                        InputEvent::Change if screen.shortcut_errors.remove(&command).is_some() => {
                            cx.notify();
                        }
                        _ => {}
                    },
                ));
                (command, field)
            })
            .collect();
        Self {
            store: store.clone(),
            open: vec![APPEARANCE.into(), SHORTCUTS.into(), DATA.into()],
            hue,
            hex,
            hex_error: None,
            shortcut_fields,
            shortcut_errors: BTreeMap::new(),
            profile_name,
            choosing_photo: false,
            account: cx.new(|cx| DropdownState::new(window, cx)),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn is_open(&self, section: &str) -> bool {
        self.open.iter().any(|item| item.as_ref() == section)
    }

    fn set_open(&mut self, section: &'static str, open: bool, cx: &mut Context<Self>) {
        if open {
            if !self.is_open(section) {
                self.open.push(section.into());
            }
        } else {
            self.open.retain(|item| item.as_ref() != section);
        }
        cx.notify();
    }

    /// The message showing under a command's shortcut, if one is.
    pub fn shortcut_error(&self, command: Command) -> Option<&SharedString> {
        self.shortcut_errors.get(&command)
    }

    /// The field a command's shortcut is typed in.
    pub fn shortcut_field(&self, command: Command) -> Option<&Entity<InputState>> {
        self.shortcut_fields
            .iter()
            .find(|(other, _)| *other == command)
            .map(|(_, field)| field)
    }

    fn set_brand(&mut self, colour: BrandColour, cx: &mut Context<Self>) {
        if self.store.read(cx).settings().theme() == Theme::HighContrast {
            return;
        }
        self.store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.set_brand_colour(colour));
        });
    }

    /// The custom colour the slider and the hex field hold between them.
    fn custom_colour(&self, cx: &Context<Self>) -> RgbHex {
        self.hex
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or_else(|_| theme::hue_colour(self.hue.read(cx).value().end() / 360.))
    }

    /// Binds `command` to what its field holds, or says why not.
    pub fn apply_shortcut(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = self.shortcut_field(command).cloned() else {
            return;
        };
        let text = field.read(cx).value().to_string();
        let chord: Chord = match text.parse() {
            Ok(chord) => chord,
            Err(error) => {
                self.shortcut_errors.insert(
                    command,
                    format!("{error}. Write a shortcut as Ctrl+Shift+N or Primary+Shift+N.").into(),
                );
                cx.notify();
                return;
            }
        };
        let changed = self.store.read(cx).settings().shortcut(command) != chord;
        let result = self.store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.set_shortcut(command, chord))
        });
        match result {
            Ok(()) => {
                self.shortcut_errors.remove(&command);
                let canonical = chord.to_string();
                field.update(cx, |field, cx| {
                    if field.value() != canonical {
                        field.set_value(canonical, window, cx);
                    }
                });
                self.write_shortcuts(window, cx);
                if changed {
                    cx.emit(Request::notify(Toast::new(format!(
                        "{} is now {}",
                        command.label(),
                        shortcuts::label(chord)
                    ))));
                }
            }
            Err(conflict) => {
                self.shortcut_errors
                    .insert(command, conflict.to_string().into());
            }
        }
        cx.notify();
    }

    fn reset_shortcut(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.reset_shortcut(command))
        });
        match result {
            Ok(()) => {
                self.shortcut_errors.remove(&command);
                let text = self.store.read(cx).settings().shortcut(command).to_string();
                if let Some(field) = self.shortcut_field(command).cloned() {
                    field.update(cx, |field, cx| {
                        if field.value() != text {
                            field.set_value(text, window, cx);
                        }
                    });
                }
            }
            Err(conflict) => {
                self.shortcut_errors
                    .insert(command, conflict.to_string().into());
            }
        }
        self.write_shortcuts(window, cx);
        cx.notify();
    }

    fn reset_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.reset_shortcuts());
        });
        self.shortcut_errors.clear();
        let settings = self.store.read(cx).settings().clone();
        for (command, field) in &self.shortcut_fields {
            let text = settings.shortcut(*command).to_string();
            field.update(cx, |field, cx| {
                if field.value() != text {
                    field.set_value(text, window, cx);
                }
            });
        }
        cx.notify();
    }

    /// Writes each command's shortcut into its field, skipping any field that
    /// currently holds focus or an unfixed validation error so unrelated
    /// `SettingsChanged` events never overwrite an active edit.
    fn write_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.store.read(cx).settings().clone();
        for (command, field) in &self.shortcut_fields {
            if self.shortcut_errors.contains_key(command)
                || field.read(cx).focus_handle(cx).is_focused(window)
            {
                continue;
            }
            let text = settings.shortcut(*command).to_string();
            field.update(cx, |field, cx| {
                if field.value() != text {
                    field.set_value(text, window, cx);
                }
            });
        }
    }

    fn render_appearance(&self, cx: &Context<Self>) -> SettingsExpander {
        let space = Space::of(cx);
        let radius = cx.fluent().radius.medium;
        let stroke = cx.fluent().stroke.thin;
        let border = cx.fluent().colors.neutral_stroke_1;
        let settings = self.store.read(cx).settings().clone();
        let brand_applies = settings.theme() != Theme::HighContrast;
        let brand = settings.brand_colour();
        let custom = matches!(brand, BrandColour::Custom(_));

        let theme_card = SettingsCard::new("theme-field")
            .title("Theme")
            .description("Switch between Light, Dark and High contrast.")
            .control(
                RadioGroup::new(id::THEME)
                    .min_w_0()
                    .with_layout(RadioGroupLayout::Horizontal)
                    .flex_wrap()
                    .radios(
                        Theme::ALL
                            .into_iter()
                            .map(|theme| Radio::new(theme_label(theme)).label(theme_label(theme))),
                    )
                    .selected_index(
                        Theme::ALL
                            .iter()
                            .position(|theme| *theme == settings.theme()),
                    )
                    .accessibility_label("Theme")
                    .on_change(cx.listener(|screen, index: &usize, _, cx| {
                        if let Some(theme) = Theme::ALL.get(*index).copied() {
                            screen.store.update(cx, |store, cx| {
                                store.edit_settings(cx, |settings| settings.set_theme(theme));
                            });
                        }
                    })),
            );

        let brand_card = SettingsCard::new("brand-field")
            .title("Brand colour")
            .description(if brand_applies {
                "Buttons, links, selection and progress use this colour."
            } else {
                HIGH_CONTRAST_BRAND
            })
            .disabled(!brand_applies)
            .control(
                h_flex()
                    .items_center()
                    .flex_wrap()
                    .gap(space.group)
                    .child(
                        // SwatchPicker keeps its own default instead of
                        // following the application-wide control size.
                        SwatchPicker::new(id::BRAND)
                            .with_size(control_size(cx))
                            .with_shape(SwatchShape::Rounded)
                            .with_spacing(SwatchSpacing::Medium)
                            .accessibility_label("Brand colour")
                            .when(brand_applies && !custom, |picker| {
                                picker.selected_value(brand_label(brand))
                            })
                            .swatches(BrandColour::PRESETS.into_iter().map(|colour| {
                                let label = brand_label(colour);
                                Swatch::color(label, theme::swatch(colour))
                                    .accessibility_label(label)
                                    .disabled(!brand_applies)
                            }))
                            .on_change(cx.listener(|screen, value: &SharedString, _, cx| {
                                if let Some(colour) = BrandColour::PRESETS
                                    .into_iter()
                                    .find(|colour| brand_label(*colour) == value.as_ref())
                                {
                                    screen.set_brand(colour, cx);
                                }
                            })),
                    )
                    .child(
                        Button::new(id::BRAND_CUSTOM)
                            .icon(IconName::Color)
                            .label("Custom")
                            .selected(custom && brand_applies)
                            .selected_accessible(true)
                            .disabled(!brand_applies)
                            .on_click(cx.listener(|screen, _, _, cx| {
                                let colour = BrandColour::Custom(screen.custom_colour(cx));
                                screen.set_brand(colour, cx);
                            })),
                    )
                    .when(brand_applies && !custom, |row| {
                        row.child(
                            Text::new(brand_label(brand))
                                .with_role(TextRole::Body1)
                                .secondary(),
                        )
                    }),
            );

        let mut expander = SettingsExpander::new(id::SECTION_APPEARANCE)
            .icon(IconName::Color)
            .title("Appearance")
            .description("Theme, brand colour and interface density")
            .open(self.is_open(APPEARANCE))
            .on_open_change(cx.listener(|screen, open: &bool, _, cx| {
                screen.set_open(APPEARANCE, *open, cx);
            }))
            .item(theme_card)
            .item(brand_card);

        if custom && brand_applies {
            let mut hex = Field::new(id::HEX, "Hex colour")
                .control(Input::new(&self.hex))
                .hint("Six hexadecimal digits, as #0F6CBD");
            if let Some(error) = self.hex_error.clone() {
                hex = hex.with_validation(FieldValidationState::Error, error);
            }
            let custom_card = SettingsCard::new("custom-brand-card")
                .title("Custom colour")
                .description("Adjust the hue or enter a six-digit hex value.")
                .control_below(true)
                .control(
                    h_flex()
                        .items_start()
                        .flex_wrap()
                        .gap(space.region)
                        .child(
                            Field::new("hue-field", "Hue").w(SHORTCUT_WIDTH).child(
                                Slider::new(&self.hue)
                                    .accessibility_label("Brand colour hue")
                                    .w_full(),
                            ),
                        )
                        .child(hex.w(FILTER_TEXT_WIDTH))
                        .child(
                            Field::new("swatch-field", "Preview").child(
                                div()
                                    .id(id::SWATCH)
                                    .test_support()
                                    .size(space.section.pixels() + space.close.pixels())
                                    .rounded(radius)
                                    .border(stroke)
                                    .border_color(border)
                                    .bg(theme::swatch(brand)),
                            ),
                        ),
                );
            expander = expander.item(custom_card);
        }

        let density_card = SettingsCard::new("density-field")
            .title("Compact density")
            .description(
                "Draws controls at Fluent\u{2019}s small size and tightens the spacing between them.",
            )
            .control(
                Switch::new(id::DENSITY)
                    .medium()
                    .checked(settings.density() == Density::Compact)
                    .accessibility_label("Compact density")
                    .on_change(cx.listener(|screen, compact: &bool, _, cx| {
                        let density = if *compact {
                            Density::Compact
                        } else {
                            Density::Comfortable
                        };
                        screen.store.update(cx, |store, cx| {
                            store.edit_settings(cx, |settings| settings.set_density(density));
                        });
                    })),
            );
        expander.item(density_card)
    }

    fn render_shortcuts(&self, cx: &Context<Self>) -> SettingsExpander {
        let space = Space::of(cx);
        let os = cx.platform_info().os;
        let settings = self.store.read(cx).settings().clone();
        let any_changed = Command::ALL
            .into_iter()
            .any(|command| settings.shortcut_override(command).is_some());

        let mut expander = SettingsExpander::new(id::SECTION_SHORTCUTS)
            .icon(IconName::Keyboard)
            .title("Keyboard shortcuts")
            .description(
                "Type modifiers and a key joined by +, such as Ctrl+Shift+N or Primary+Shift+N, \
                 then press Enter or Apply",
            )
            .open(self.is_open(SHORTCUTS))
            .on_open_change(cx.listener(|screen, open: &bool, _, cx| {
                screen.set_open(SHORTCUTS, *open, cx);
            }));

        for (command, field) in &self.shortcut_fields {
            let command = *command;
            let chord = settings.shortcut(command);
            let changed = settings.shortcut_override(command).is_some();
            let error = self.shortcut_errors.get(&command).cloned();
            let default_label = shortcuts::label(command.default_chord());
            let keycap = shortcuts::to_keystroke(chord, os).ok().map(|keystroke| {
                Keycap::new(keystroke).with_id(shortcut_part(id::KEYCAP, command))
            });

            let input = Input::new(field)
                .invalid(error.is_some())
                .accessibility_label(format!("Shortcut for {}", command.label()))
                .w(FILTER_TEXT_WIDTH);

            let apply = Button::new(shortcut_part(id::APPLY, command))
                .label("Apply")
                .accessibility_label(format!("Apply the shortcut for {}", command.label()))
                .on_click(cx.listener(move |screen, _, window, cx| {
                    screen.apply_shortcut(command, window, cx);
                }));

            let control = v_flex()
                .items_end()
                .gap(space.hairline)
                .child(
                    h_flex()
                        .items_center()
                        .flex_wrap()
                        .justify_end()
                        .gap(space.close)
                        .children(keycap)
                        .child(input)
                        .child(apply)
                        .when(changed || error.is_some(), |row| {
                            row.child(
                                Button::new(shortcut_part(id::RESET, command))
                                    .subtle()
                                    .label("Reset")
                                    .accessibility_label(format!(
                                        "Reset the shortcut for {}",
                                        command.label()
                                    ))
                                    .on_click(cx.listener(move |screen, _, window, cx| {
                                        screen.reset_shortcut(command, window, cx);
                                    })),
                            )
                        }),
                )
                .children(error.map(|message| {
                    Text::new(message)
                        .with_id(shortcut_part(id::SHORTCUT_ERROR, command))
                        .with_role(TextRole::Caption1)
                        .danger()
                        .wrap(true)
                        .max_w(SHORTCUT_WIDTH)
                }));

            expander = expander.item(
                SettingsCard::new(shortcut_part(id::SHORTCUT, command))
                    .title(command.label())
                    .description(format!("Default: {default_label}"))
                    .control(control),
            );
        }

        expander.item(
            SettingsCard::new("reset-shortcuts-card")
                .title("Reset all shortcuts")
                .description("Restore every command to its default keyboard shortcut.")
                .control(
                    Button::new(id::RESET_ALL)
                        .label("Reset all")
                        .disabled(!any_changed)
                        .on_click(cx.listener(|screen, _, window, cx| {
                            screen.reset_shortcuts(window, cx);
                        })),
                ),
        )
    }

    fn choose_photo(&mut self, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose profile photo".into()),
        });
        self.choosing_photo = true;
        cx.notify();
        cx.spawn(async move |screen, cx| {
            let result = match selection.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(path) => Some(
                        cx.background_spawn(async move { crate::photo::import(&path) })
                            .await,
                    ),
                    None => None,
                },
                Ok(Ok(None)) => None,
                _ => Some(Err("Could not open the file picker. Try again.")),
            };
            // A closed workspace must not receive a late picker response.
            screen
                .update(cx, |screen, cx| {
                    screen.choosing_photo = false;
                    match result {
                        Some(Ok(photo)) => screen.set_photo(Some(photo), cx),
                        Some(Err(message)) => cx.emit(Request::notify(
                            Toast::new("Could not set profile photo")
                                .body(message)
                                .with_intent(ToastIntent::Error),
                        )),
                        None => {}
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    fn set_photo(&self, photo: Option<String>, cx: &mut Context<Self>) {
        self.store.update(cx, |store, cx| {
            store.edit_settings(cx, |settings| settings.set_profile_photo(photo));
        });
    }

    fn render_profile(&self, cx: &Context<Self>) -> SettingsCard {
        let store = self.store.read(cx);
        let can_choose_photo = store.storage().is_some();
        let has_photo = store.settings().profile_photo().is_some();
        let space = Space::of(cx);
        SettingsCard::new("personal-profile")
            .title("Your profile")
            .description(if can_choose_photo {
                "Leave your name blank to use “Planner”. Choose a JPEG, PNG or WebP photo."
            } else {
                "Leave your name blank to use “Planner”."
            })
            .control_below(true)
            .control(
                h_flex()
                    .items_center()
                    .flex_wrap()
                    .gap(space.group)
                    .child(labels::profile_avatar(
                        "profile-preview",
                        store,
                        AvatarSize::Size48,
                    ))
                    .child(
                        Input::new(&self.profile_name)
                            .accessibility_label("Your name")
                            .w(FILTER_TEXT_WIDTH),
                    )
                    .when(can_choose_photo, |row| {
                        row.child(
                            Button::new(id::CHOOSE_PHOTO)
                                .label(if has_photo {
                                    "Change photo"
                                } else {
                                    "Choose photo"
                                })
                                .disabled(self.choosing_photo)
                                .on_click(cx.listener(|screen, _, _, cx| screen.choose_photo(cx))),
                        )
                    })
                    .when(has_photo, |row| {
                        row.child(
                            Button::new(id::REMOVE_PHOTO)
                                .subtle()
                                .label("Remove photo")
                                .disabled(self.choosing_photo)
                                .on_click(
                                    cx.listener(|screen, _, _, cx| screen.set_photo(None, cx)),
                                ),
                        )
                    }),
            )
    }

    fn render_mode(&self, cx: &Context<Self>) -> SettingsCard {
        let store = self.store.read(cx);
        let personal = store.mode() == WorkspaceMode::Personal;
        SettingsCard::new(id::MODE_CARD)
            .icon(IconName::Person)
            .title("Single-user mode")
            .description(if personal && store.storage().is_none() {
                "Your tasks last until you reload this page. Turn off to return to the multi-user demo."
            } else if personal {
                "Your tasks are saved on this device. Turn off to return to the multi-user demo."
            } else {
                "You’re in the multi-user demo. Turn on to open your own planner. Demo tasks stay separate."
            })
            .control(
                Switch::new(id::MODE)
                    .medium()
                    .checked(personal)
                    .accessibility_label("Single-user mode")
                    .on_change(cx.listener(|screen, enabled: &bool, _, cx| {
                        let mode = if *enabled { WorkspaceMode::Personal } else { WorkspaceMode::Demo };
                        screen.store.update(cx, |store, cx| store.set_mode(mode, cx));
                    })),
            )
    }

    fn render_data(&self, cx: &Context<Self>) -> SettingsExpander {
        let mono = cx.fluent().mono_family.clone();
        let mono_features = cx.fluent().mono_font_features.clone();
        let store = self.store.read(cx);
        let document = store.document();
        let active = document.active_person().map(|person| person.id());

        let account_card = SettingsCard::new("account-field")
            .title("Using Planner as")
            .description("My tasks lists the open tasks assigned to this person.")
            .control(
                Dropdown::new(id::ACCOUNT, &self.account)
                    .options(labels::people_options(document))
                    .selected_values(active.map(labels::person_value))
                    .placeholder("Nobody")
                    .accessibility_label("Using Planner as")
                    .with_min_width(FILTER_TEXT_WIDTH)
                    .on_change(cx.listener(|screen, values: &[SharedString], _, cx| {
                        let person = values.first().and_then(|value| {
                            labels::person_from(screen.store.read(cx).document(), value)
                                .map(|person| person.id())
                        });
                        let result = screen.store.update(cx, |store, cx| {
                            store.edit(cx, |document, _| document.set_active_person(person))
                        });
                        if let Err(error) = result {
                            cx.emit(Request::notify(
                                Toast::new("Could not update active person")
                                    .body(error.to_string())
                                    .with_intent(ToastIntent::Error),
                            ));
                        }
                    })),
            );

        let file_card = store.storage().map(|storage| {
            SettingsCard::new("workspace-file-card")
                .title("Workspace file")
                .description(
                    "Planner keeps everything in this one file on this computer and sends nothing \
                     anywhere. Set PLANNER_DATA_FILE to keep it somewhere else.",
                )
                .control_below(true)
                .control(
                    Text::new(storage.path().display().to_string())
                        .with_id(id::DATA_FILE)
                        .with_role(TextRole::Caption1)
                        .font_family(mono)
                        .font_features(mono_features)
                        // A flex item is as wide as its text on one line
                        // unless it may shrink, and only then does it wrap.
                        .min_w_0()
                        .wrap(true)
                        .secondary(),
                )
        });

        let about_card = SettingsCard::new("about-card")
            .title("Design system")
            .description("Planner is built with Fluent 2.")
            .control(
                Link::new("fluent-link", "Read about the design system")
                    .href("https://fluent2.microsoft.design/"),
            );

        let demo = store.mode() == WorkspaceMode::Demo;
        SettingsExpander::new(id::SECTION_DATA)
            .icon(if demo {
                IconName::Person
            } else {
                IconName::Document
            })
            .title(if demo { "Account and data" } else { "Data" })
            .description(match (demo, file_card.is_some()) {
                (true, true) => "Active person and local workspace file",
                (false, true) => "Local workspace file",
                (true, false) => "Active person and design system",
                (false, false) => "Design system",
            })
            .open(self.is_open(DATA))
            .on_open_change(cx.listener(|screen, open: &bool, _, cx| {
                screen.set_open(DATA, *open, cx);
            }))
            .items(demo.then_some(account_card))
            .items(file_card)
            .item(about_card)
    }
}

impl Render for SettingsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cx = &*cx;
        let space = Space::of(cx);
        let sections = stack(space.group)
            .id(id::SECTIONS)
            .test_support()
            .child(self.render_mode(cx))
            .when(
                self.store.read(cx).mode() == WorkspaceMode::Personal,
                |sections| sections.child(self.render_profile(cx)),
            )
            .child(self.render_appearance(cx))
            .child(self.render_shortcuts(cx))
            .child(self.render_data(cx));

        Page::new(id::SCREEN)
            .reading()
            .track_scroll(&self.scroll)
            .title("Settings")
            .description(if self.store.read(cx).storage().is_some() {
                "Changes apply straight away and are saved with your workspace."
            } else {
                "Changes apply straight away. Reload the page to reset all tasks and settings."
            })
            .child(sections)
    }
}
