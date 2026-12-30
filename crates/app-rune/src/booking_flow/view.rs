//! Token-driven Rune view for the booking setup wizard, event-type editor and share times.

use rune::{col, el, row, spacer, text, Color, El, KeyEvent, TextEdit, Tx};

use mailbox_ui_rune::primitives::{self, BadgeTone, ButtonSize, ButtonVariant};
use mailbox_ui_rune::{a11y, icons, lists, metrics, overlay, states, typography, Palette};

use super::state::*;

/// Palette and text scale the booking flow renders with.
#[derive(Clone, Copy)]
pub struct BookingFlowContext<'a> {
    pub palette: &'a Palette,
    pub text_scale: f32,
}

impl<'a> BookingFlowContext<'a> {
    pub fn new(palette: &'a Palette, text_scale: f32) -> Self {
        Self {
            palette,
            text_scale: if text_scale.is_finite() && text_scale > 0.0 {
                text_scale
            } else {
                1.0
            },
        }
    }
}

/// Contract between the booking flow view and the app state that owns a [`BookingFlowState`].
pub trait BookingFlowHost: 'static {
    fn booking_flow(&self) -> &BookingFlowState;
    fn booking_flow_mut(&mut self) -> &mut BookingFlowState;
}

impl BookingFlowHost for BookingFlowState {
    fn booking_flow(&self) -> &BookingFlowState {
        self
    }

    fn booking_flow_mut(&mut self) -> &mut BookingFlowState {
        self
    }
}

/// Renders the booking setup wizard, Done, Hub or Bookings page.
pub fn view<S: BookingFlowHost + 'static>(s: &S, ctx: BookingFlowContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let flow = s.booking_flow();
    let mut root = col()
        .key("booking-flow")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.page_ground())
        .focusable(true)
        .on_key(|s: &mut S, event: &KeyEvent, _tx: &mut Tx| {
            s.booking_flow_mut().handle_key(event)
        })
        .child(header::<S>(p, scale, flow))
        .child(primitives::separator(p));
    match flow.page {
        FlowPage::Setup => {
            let step = flow.step;
            let (next_enabled, next_reason) = flow.next_plan_state();
            root = root
                .child(stepper::<S>(p, scale, step))
                .child(primitives::separator(p));
            if let Some(error) = &flow.error {
                root = root.child(error_banner(p, scale, error));
            }
            if flow.turning {
                root = root.child(turning_body(p, scale, flow));
            } else if flow.stopped {
                root = root.child(stopped_body(p, scale, flow));
            } else {
                let body = match step {
                    SetupStep::Link => link_step::<S>(flow, p, scale),
                    SetupStep::Calendars => calendars_step::<S>(flow, p, scale),
                    SetupStep::Hours => hours_step::<S>(flow, p, scale),
                    SetupStep::EventTypes => event_types_step::<S>(flow, p, scale),
                    SetupStep::Share => share_step::<S>(flow, p, scale),
                };
                root = root.child(
                    lists::page_scroll().key("booking-scroll").child(
                        col()
                            .key("booking-panel")
                            .w_full()
                            .max_w(760.0)
                            .self_center()
                            .px(metrics::space::S6)
                            .py(metrics::space::S6)
                            .gap(metrics::space::S4)
                            .child(body),
                    ),
                );
            }
            root = root.child(footer::<S>(flow, p, scale, next_enabled, next_reason));
        }
        FlowPage::Done => {
            root = root.child(page_scroll(
                "booking-done-page",
                col()
                    .key("booking-done-panel")
                    .w_full()
                    .max_w(680.0)
                    .self_center()
                    .px(metrics::space::S6)
                    .py(metrics::space::S6)
                    .gap(metrics::space::S4)
                    .child(done_page::<S>(flow, p, scale)),
            ));
            root = root.child(done_footer::<S>(p, scale));
        }
        FlowPage::Hub => {
            root = root.child(page_scroll(
                "booking-hub-page",
                col()
                    .key("booking-hub-panel")
                    .w_full()
                    .max_w(760.0)
                    .self_center()
                    .px(metrics::space::S6)
                    .py(metrics::space::S6)
                    .gap(metrics::space::S4)
                    .child(hub_page::<S>(flow, p, scale)),
            ));
            root = root.child(page_footer::<S>(p, scale, "Back to setup", "booking-hub-back", |s| {
                s.booking_flow_mut().open_setup();
            }));
        }
        FlowPage::Bookings => {
            root = root.child(page_scroll(
                "booking-list-page",
                col()
                    .key("booking-list-panel")
                    .w_full()
                    .max_w(980.0)
                    .self_center()
                    .px(metrics::space::S6)
                    .py(metrics::space::S6)
                    .gap(metrics::space::S4)
                    .child(bookings_page::<S>(flow, p, scale)),
            ));
            root = root.child(page_footer::<S>(p, scale, "Back to hub", "booking-list-back", |s| {
                s.booking_flow_mut().back_to_hub();
            }));
        }
    }
    if s.booking_flow().editor.is_some() {
        root = root.child(editor_modal::<S>(s, ctx));
    }
    root
}

fn page_scroll(key: &'static str, content: El) -> El {
    lists::page_scroll().key(key).child(content)
}

fn page_footer<S: BookingFlowHost + 'static>(
    p: &Palette,
    scale: f32,
    label: &str,
    key: &'static str,
    action: impl Fn(&mut S) + 'static,
) -> El {
    row()
        .key("booking-page-footer")
        .w_full()
        .h(metrics::size::BOTTOM_BAR)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .child(spacer())
        .child(
            primitives::button::<S>(p, label, ButtonVariant::Secondary, ButtonSize::Sm, action)
                .key(key),
        )
        .child(
            text("Booking")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        )
}

fn done_footer<S: BookingFlowHost + 'static>(p: &Palette, scale: f32) -> El {
    row()
        .key("booking-done-footer")
        .w_full()
        .h(metrics::size::BOTTOM_BAR)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line())
        .child(
            text("Done opens your booking settings.")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .grow(1.0),
        )
        .child(
            primitives::button::<S>(p, "Done", ButtonVariant::Primary, ButtonSize::Md, |s| {
                s.booking_flow_mut().open_hub();
            })
            .key("booking-done-button"),
        )
}

fn header<S: BookingFlowHost + 'static>(
    p: &Palette,
    scale: f32,
    flow: &BookingFlowState,
) -> El {
    let (label, tone) = if flow.turned_on {
        ("Booking on", BadgeTone::Success)
    } else if flow.offline {
        ("Offline", BadgeTone::Warning)
    } else {
        ("Setup", BadgeTone::Outline)
    };
    let mut bar = row()
        .key("booking-header")
        .w_full()
        .h(56.0)
        .px(metrics::space::S4)
        .gap(metrics::space::S3)
        .center_y()
        .child(
            text("Booking")
                .font(typography::style("text-heading", scale))
                .color(p.fg())
                .role(a11y::HEADING),
        )
        .child(spacer());
    if flow.page != FlowPage::Setup || flow.turned_on {
        bar = bar.child(
            primitives::button::<S>(
                p,
                if flow.page == FlowPage::Hub || flow.page == FlowPage::Bookings {
                    "Setup"
                } else {
                    "Hub"
                },
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |s: &mut S| {
                    if s.booking_flow().page == FlowPage::Hub
                        || s.booking_flow().page == FlowPage::Bookings
                    {
                        s.booking_flow_mut().open_setup();
                    } else {
                        s.booking_flow_mut().open_hub();
                    }
                },
            ),
        );
    }
    bar = bar
        .child(primitives::button::<S>(
            p,
            "Bookings",
            if flow.page == FlowPage::Bookings {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            },
            ButtonSize::Sm,
            |s: &mut S| s.booking_flow_mut().open_bookings(),
        ))
        .child(primitives::badge(p, label, tone, scale));
    bar
}

fn stepper<S: BookingFlowHost + 'static>(p: &Palette, scale: f32, current: SetupStep) -> El {
    let mut bar = row()
        .key("booking-stepper")
        .w_full()
        .px(metrics::space::S4)
        .py(metrics::space::S2)
        .gap(metrics::space::S1)
        .fill(p.nav_ground())
        .role("tablist")
        .label("Booking setup steps");
    for (index, step) in SetupStep::SETUP.iter().enumerate() {
        let step = *step;
        let active = step == current;
        let done = step.index() < current.index();
        let variant = if active {
            ButtonVariant::Primary
        } else if done {
            ButtonVariant::Secondary
        } else {
            ButtonVariant::Ghost
        };
        let label = format!("{}. {}", index + 1, step.label());
        bar = bar.child(
            primitives::button::<S>(p, label, variant, ButtonSize::Sm, move |s: &mut S| {
                s.booking_flow_mut().select_step(step);
            })
            .role("tab")
            .checked(active)
            .description(format!("Step {} of 3", index + 1)),
        );
    }
    let position = if current.index() < SetupStep::SETUP.len() {
        format!("Step {} of 3", current.index() + 1)
    } else {
        format!("Hub · {}", current.label())
    };
    bar.child(spacer()).child(
        text(position)
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle()),
    )
}

fn error_banner(p: &Palette, scale: f32, message: &str) -> El {
    row()
        .key("booking-error")
        .w_full()
        .px(metrics::space::S4)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.danger_soft())
        .role(a11y::STATUS)
        .label(message.to_string())
        .child(icons::icon("alert", 16.0, p.danger()))
        .child(
            text(message.to_string())
                .font(typography::style("text-caption", scale))
                .color(p.danger_on_soft())
                .wrap()
                .grow(1.0),
        )
}

fn step_heading(p: &Palette, scale: f32, title: &str, summary: &str) -> El {
    col()
        .w_full()
        .gap(metrics::space::S1)
        .child(
            text(title.to_string())
                .font(typography::style("text-subtitle", scale))
                .color(p.fg())
                .role(a11y::HEADING),
        )
        .child(
            text(summary.to_string())
                .font(typography::style("text-body", scale))
                .color(p.fg_muted())
                .wrap(),
        )
}

fn label_text(p: &Palette, scale: f32, value: &str) -> El {
    text(value.to_string())
        .font(typography::style("text-label", scale))
        .color(p.fg())
}

fn hint_text(p: &Palette, scale: f32, value: &str, danger: bool) -> El {
    text(value.to_string())
        .font(typography::style("text-caption", scale))
        .color(if danger { p.danger() } else { p.fg_subtle() })
        .wrap()
}

// ---- Fields -------------------------------------------------------------------------

fn field_with<S: 'static>(
    p: &Palette,
    scale: f32,
    key: &'static str,
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    invalid: bool,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    changed: impl Fn(&mut S) + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_string())
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder, p.fg_subtle())
        .invalid(invalid)
        .on_edit(access)
        .on_input_change(move |s: &mut S, _| changed(s));
    col()
        .key(format!("field-{key}"))
        .w_full()
        .gap(metrics::space::S1)
        .child(label_text(p, scale, label))
        .child(primitives::field_shell(p, input, invalid).w_full().min_h(metrics::size::CONTROL_MD))
}

fn editor_field<S: 'static>(
    p: &Palette,
    scale: f32,
    key: &'static str,
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    invalid: bool,
    access: impl for<'a> Fn(&'a mut S) -> Option<&'a mut TextEdit> + 'static,
    changed: impl Fn(&mut S) + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_string())
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder, p.fg_subtle())
        .invalid(invalid)
        .on_edit_opt(access)
        .on_input_change(move |s: &mut S, _| changed(s));
    col()
        .key(format!("field-{key}"))
        .w_full()
        .gap(metrics::space::S1)
        .child(label_text(p, scale, label))
        .child(primitives::field_shell(p, input, invalid).w_full().min_h(metrics::size::CONTROL_MD))
}

fn name_edit<S: BookingFlowHost + 'static>(s: &mut S) -> &mut TextEdit {
    &mut s.booking_flow_mut().name_input
}

fn slug_edit<S: BookingFlowHost + 'static>(s: &mut S) -> &mut TextEdit {
    &mut s.booking_flow_mut().slug_input
}

fn editor_title_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.title_input)
}

fn editor_slug_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.slug_input)
}

fn editor_description_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.description_input)
}

fn editor_question_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.question_input)
}

fn editor_redirect_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.redirect_input)
}

fn editor_confirmation_note_edit<S: BookingFlowHost + 'static>(
    s: &mut S,
) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.confirmation_note_input)
}

fn editor_confirmation_email_edit<S: BookingFlowHost + 'static>(
    s: &mut S,
) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.confirmation_email_input)
}

fn editor_reminder_email_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.reminder_email_input)
}

fn editor_cancel_email_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    s.booking_flow_mut()
        .editor
        .as_mut()
        .map(|editor| &mut editor.cancel_email_input)
}

fn booking_search_edit<S: BookingFlowHost + 'static>(s: &mut S) -> &mut TextEdit {
    &mut s.booking_flow_mut().booking_list.search_input
}

fn booking_message_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    Some(&mut s.booking_flow_mut().booking_detail.message_input)
}

fn booking_host_note_edit<S: BookingFlowHost + 'static>(s: &mut S) -> Option<&mut TextEdit> {
    Some(&mut s.booking_flow_mut().booking_detail.host_note_input)
}

fn override_date_edit<S: BookingFlowHost + 'static>(s: &mut S) -> &mut TextEdit {
    &mut s.booking_flow_mut().override_date_input
}

fn area_field<S: 'static>(
    p: &Palette,
    scale: f32,
    key: &'static str,
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    access: impl for<'a> Fn(&'a mut S) -> Option<&'a mut TextEdit> + 'static,
    changed: impl Fn(&mut S) + 'static,
) -> El {
    let input = rune::text_input(edit, typography::style("text-control", scale))
        .key(key)
        .label(label.to_string())
        .role(a11y::TEXTBOX)
        .min_h(72.0)
        .grow(1.0)
        .color(p.fg())
        .placeholder(placeholder, p.fg_subtle())
        .return_inserts_newline(true)
        .on_edit_opt(access)
        .on_input_change(move |s: &mut S, _| changed(s));
    col()
        .key(format!("field-{key}"))
        .w_full()
        .gap(metrics::space::S1)
        .child(label_text(p, scale, label))
        .child(
            primitives::field_shell(p, input, false)
                .w_full()
                .min_h(72.0),
        )
}

// ---- Step 1: link ----------------------------------------------------------------

fn link_step<S: BookingFlowHost + 'static>(flow: &BookingFlowState, p: &Palette, scale: f32) -> El {
    let slug_invalid = matches!(
        flow.slug_state,
        SlugState::Taken | SlugState::Invalid | SlugState::Short
    );
    let state_color = match flow.slug_state {
        SlugState::Free => p.success(),
        SlugState::Taken | SlugState::Invalid | SlugState::Short => p.danger(),
        _ => p.fg_subtle(),
    };
    let state_icon = match flow.slug_state {
        SlugState::Free => "check",
        SlugState::Taken | SlugState::Invalid | SlugState::Short => "alert",
        SlugState::Offline => "wifi-off",
        _ => "clock",
    };
    let slug_input = rune::text_input(&flow.slug_input, typography::style("text-control", scale))
        .key("booking-slug")
        .label("Link")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder("your-link", p.fg_subtle())
        .invalid(slug_invalid)
        .on_edit(slug_edit::<S>)
        .on_input_change(|s: &mut S, _| s.booking_flow_mut().apply_slug_input());
    let mut body = col()
        .key("booking-link-step")
        .w_full()
        .gap(metrics::space::S4)
        .child(step_heading(p, scale, SetupStep::Link.title(), SetupStep::Link.summary()))
        .child(field_with::<S>(
            p,
            scale,
            "booking-name",
            "Your name",
            &flow.name_input,
            "Your name",
            false,
            name_edit::<S>,
            |s: &mut S| s.booking_flow_mut().apply_name_input(),
        ))
        .child(hint_text(p, scale, "Shown at the top of your page.", false))
        .child(
            col()
                .key("field-booking-slug")
                .w_full()
                .gap(metrics::space::S1)
                .child(label_text(p, scale, "Link"))
                .child(
                    row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .center_y()
                        .child(
                            text(format!("{BOOKING_BASE_URL}/"))
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle()),
                        )
                        .child(
                            primitives::field_shell(p, slug_input, slug_invalid)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            row()
                                .gap(metrics::space::S1)
                                .center_y()
                                .child(icons::icon(state_icon, 14.0, state_color))
                                .child(
                                    text(flow.slug_state.label().to_string())
                                        .font(typography::style("text-label-sm", scale))
                                        .color(state_color),
                                ),
                        ),
                )
                .child(hint_text(p, scale, &flow.slug_hint(), slug_invalid)),
        );
    if flow.slug_state == SlugState::Taken && !flow.slug_suggestions.is_empty() {
        let mut suggestions = row()
            .key("booking-suggestions")
            .w_full()
            .gap(metrics::space::S1)
            .center_y()
            .child(
                text("Free links:")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_muted()),
            );
        for slug in &flow.slug_suggestions {
            let choice = slug.clone();
            suggestions = suggestions.child(primitives::button::<S>(
                p,
                choice.clone(),
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().use_slug_suggestion(&choice),
            ));
        }
        body = body.child(suggestions);
    }
    body
}

// ---- Step 2: calendars ------------------------------------------------------------

fn account_name(flow: &BookingFlowState, connection_id: &str) -> String {
    flow.accounts
        .iter()
        .find(|account| account.id == connection_id)
        .map(|account| account.name.clone())
        .unwrap_or_default()
}

fn calendars_step<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let mut body = col()
        .key("booking-calendars-step")
        .w_full()
        .gap(metrics::space::S4)
        .child(step_heading(
            p,
            scale,
            SetupStep::Calendars.title(),
            SetupStep::Calendars.summary(),
        ));
    if !flow.has_calendars() {
        return body.child(states::empty_state(
            p,
            "calendar",
            "No calendars yet",
            "Add an account in Settings, then choose the calendars to check.",
            None,
            scale,
        ));
    }
    for account in &flow.accounts {
        let access = if account.kind == "google" {
            ("shield", "Calendar access only")
        } else {
            ("lock", "Password, encrypted")
        };
        let mut block = col()
            .key(format!("booking-account-{}", account.id))
            .w_full()
            .gap(metrics::space::S1)
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(primitives::account_dot(p, account.tone, 12.0))
                    .child(label_text(p, scale, &account.name))
                    .child(
                        text(account.address.clone())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .truncate()
                            .grow(1.0),
                    )
                    .child(icons::icon(access.0, 12.0, p.fg_subtle()))
                    .child(
                        text(access.1)
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    ),
            );
        for choice in flow.visible_choices(&account.id) {
            let connection_id = choice.connection_id.clone();
            let remote_id = choice.remote_id.clone();
            let on = choice.check_busy;
            let meta = flow.calendar_meta(&choice.connection_id, &choice.remote_id);
            let checkbox = el()
                .size(14.0, 14.0)
                .radius(metrics::radius::XS)
                .center()
                .fill(if on { p.accent_solid() } else { Color::TRANSPARENT })
                .border(1.0, if on { p.accent_solid() } else { p.control_off() })
                .a11y_hidden();
            let checkbox = if on {
                checkbox.child(icons::icon("check", 10.0, p.fg_on_primary()))
            } else {
                checkbox
            };
            block = block.child(
                row()
                    .key(format!("booking-cal-{connection_id}-{remote_id}"))
                    .w_full()
                    .min_h(32.0)
                    .px(metrics::space::S2)
                    .gap(metrics::space::S2)
                    .center_y()
                    .radius(metrics::radius::SM)
                    .role("checkbox")
                    .label(format!("{} calendar", choice.name))
                    .description(format!(
                        "{} for {}. {}",
                        choice.name,
                        account.name,
                        if on { "Checked for busy times" } else { "Not checked" }
                    ))
                    .checked(on)
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.focus_color())
                    .hover_fill(p.surface_hover())
                    .press_fill(p.surface_pressed())
                    .on_press(move |s: &mut S| {
                        s.booking_flow_mut()
                            .toggle_calendar(&connection_id, &remote_id);
                    })
                    .child(checkbox)
                    .child(
                        text(choice.name.clone())
                            .font(typography::style("text-row", scale))
                            .color(if on { p.fg() } else { p.fg_muted() })
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(meta.to_string())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    ),
            );
        }
        body = body.child(block);
    }
    body = body
        .child(primitives::separator(p))
        .child(label_text(p, scale, "Add bookings to"));
    let writable = flow.writable_choices();
    if writable.is_empty() {
        body = body.child(hint_text(
            p,
            scale,
            "No writable calendar yet. Add one in Settings.",
            false,
        ));
    } else {
        let mut targets = col()
            .key("booking-targets")
            .w_full()
            .gap(metrics::space::S1)
            .role("radiogroup")
            .label("Calendar for new bookings");
        for choice in writable {
            let key = format!("{}/{}", choice.connection_id, choice.remote_id);
            let on = choice.target;
            let label = format!("{} ({})", choice.name, account_name(flow, &choice.connection_id));
            targets = targets.child(
                row()
                    .key(format!("booking-target-{key}"))
                    .w_full()
                    .min_h(32.0)
                    .px(metrics::space::S2)
                    .gap(metrics::space::S2)
                    .center_y()
                    .radius(metrics::radius::SM)
                    .role("radio")
                    .label(label.clone())
                    .checked(on)
                    .focusable(true)
                    .focus_ring(2.0, 2.0, p.focus_color())
                    .hover_fill(p.surface_hover())
                    .press_fill(p.surface_pressed())
                    .on_press(move |s: &mut S| {
                        s.booking_flow_mut().set_calendar_target(&key);
                    })
                    .child(
                        el()
                            .size(16.0, 16.0)
                            .radius(8.0)
                            .border(2.0, if on { p.accent_solid() } else { p.control_off() })
                            .padding(3.0)
                            .child(if on {
                                el()
                                    .w_full()
                                    .h_full()
                                    .radius(4.0)
                                    .fill(p.accent_solid())
                                    .a11y_hidden()
                            } else {
                                el().a11y_hidden()
                            })
                            .a11y_hidden(),
                    )
                    .child(
                        text(choice.name.clone())
                            .font(typography::style("text-row", scale))
                            .color(if on { p.fg() } else { p.fg_muted() })
                            .grow(1.0),
                    ),
            );
        }
        body = body.child(targets);
    }
    body.child(hint_text(p, scale, &flow.target_hint(), false))
        .child(primitives::separator(p))
        .child(free_preview_card(flow, p, scale))
}

// ---- Step 3: hours ---------------------------------------------------------------

fn hours_step<S: BookingFlowHost + 'static>(flow: &BookingFlowState, p: &Palette, scale: f32) -> El {
    let mut body = col()
        .key("booking-hours-step")
        .w_full()
        .gap(metrics::space::S4)
        .child(step_heading(p, scale, SetupStep::Hours.title(), SetupStep::Hours.summary()));
    let mut zones = Vec::new();
    for zone in std::iter::once(flow.computer_zone.clone())
        .chain(["UTC".to_string(), "America/New_York".to_string()])
    {
        if !zones.contains(&zone) {
            zones.push(zone);
        }
    }
    let mut zone_row = row()
        .key("booking-zones")
        .w_full()
        .gap(metrics::space::S2)
        .center_y()
        .role("radiogroup")
        .label("Time zone")
        .child(label_text(p, scale, "Time zone"));
    for zone in zones {
        let active = flow.schedule.timezone == zone;
        let zone_value = zone.clone();
        let name = match flow.computer_zone == zone {
            true => flow.timezone_label(),
            false => zone.replace('_', " ").rsplit('/').next().unwrap_or("").to_string(),
        };
        zone_row = zone_row.child(
            primitives::button::<S>(
                p,
                name,
                if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().set_timezone(&zone_value),
            )
            .role("radio")
            .checked(active),
        );
    }
    zone_row = zone_row.child(
        text(if flow.zone_is_computer() {
            "From this computer"
        } else {
            "Custom zone"
        })
        .font(typography::style("text-caption", scale))
        .color(p.fg_subtle()),
    );
    body = body
        .child(zone_row)
        .child(primitives::separator(p))
        .child(free_preview_card(flow, p, scale));
    for day in WEEK_ORDER {
        let ranges = flow.schedule.weekly.get(day).cloned().unwrap_or_default();
        let day_name = WEEKDAY_SHORT[day];
        let mut content = col().grow(1.0).min_w(0.0).gap(metrics::space::S1);
        if ranges.is_empty() {
            content = content.child(
                text("Unavailable")
                    .font(typography::style("text-row", scale))
                    .color(p.fg_subtle()),
            );
        }
        for (index, (start, end)) in ranges.iter().enumerate() {
            let start_value = *start;
            let end_value = *end;
            let remove_label = format!(
                "Remove {} to {} on {day_name}",
                format_clock(start_value),
                format_clock(end_value)
            );
            let start_open = flow.hours_picker.as_ref().is_some_and(|picker| {
                picker.day == day && picker.index == index && picker.edge == "start"
            });
            let end_open = flow.hours_picker.as_ref().is_some_and(|picker| {
                picker.day == day && picker.index == index && picker.edge == "end"
            });
            content = content.child(
                row()
                    .key(format!("booking-hours-{day}-{index}"))
                    .gap(metrics::space::S1)
                    .center_y()
                    .child(
                        primitives::button::<S>(
                            p,
                            format_clock(start_value),
                            if start_open { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                            ButtonSize::Sm,
                            move |s: &mut S| {
                                s.booking_flow_mut().hours_toggle_picker(day, index, "start");
                            },
                        )
                        .label(format!("Start on {day_name}, {}", format_clock(start_value)))
                        .description(format!("Start on {day_name}, open the 15-minute time picker")),
                    )
                    .child(
                        text("to")
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(
                        primitives::button::<S>(
                            p,
                            format_clock(end_value),
                            if end_open { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                            ButtonSize::Sm,
                            move |s: &mut S| {
                                s.booking_flow_mut().hours_toggle_picker(day, index, "end");
                            },
                        )
                        .label(format!("End on {day_name}, {}", format_clock(end_value)))
                        .description(format!("End on {day_name}, open the 15-minute time picker")),
                    )
                    .child(primitives::icon_button::<S>(
                        p,
                        "x",
                        remove_label,
                        false,
                        ButtonSize::Sm,
                        move |s: &mut S| s.booking_flow_mut().hours_remove_range(day, index),
                    )),
            );
            if let Some(picker) = flow.hours_picker.clone() {
                if picker.day == day && picker.index == index {
                    let edge = picker.edge.clone();
                    let mut options = row()
                        .key(format!("booking-time-picker-{day}-{index}-{edge}"))
                        .w_full()
                        .gap(metrics::space::S1)
                        .flex_wrap()
                        .padding(metrics::space::S2)
                        .radius(metrics::radius::MD)
                        .fill(p.surface_selected());
                    for (minutes, disabled) in flow.hours_time_options(day, index, &edge) {
                        options = options.child(
                            primitives::button::<S>(
                                p,
                                format_clock(minutes),
                                if minutes == start_value || minutes == end_value {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                },
                                ButtonSize::Sm,
                                move |s: &mut S| {
                                    s.booking_flow_mut().hours_pick_time(minutes);
                                },
                            )
                            .disabled(disabled)
                            .opacity(if disabled { 0.4 } else { 1.0 }),
                        );
                    }
                    content = content.child(options);
                }
            }
        }
        body = body.child(
            col()
                .key(format!("booking-day-{day}"))
                .w_full()
                .gap(metrics::space::S1)
                .child(
                    row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .items_start()
                        .child(
                            text(day_name)
                                .font(typography::style("text-label", scale))
                                .color(if ranges.is_empty() { p.fg_muted() } else { p.fg() })
                                .w(40.0),
                        )
                        .child(content)
                        .child(primitives::icon_button::<S>(
                            p,
                            "plus",
                            format!("Add hours on {day_name}"),
                            false,
                            ButtonSize::Sm,
                            move |s: &mut S| s.booking_flow_mut().hours_add_range(day),
                        )),
                )
                .child(primitives::separator(p)),
        );
    }
    body = body.child(
        col()
            .key("booking-overrides")
            .w_full()
            .gap(metrics::space::S2)
            .child(label_text(p, scale, "Dates with other hours"))
            .child(hint_text(
                p,
                scale,
                "Holidays and days off. Add a date to mark it unavailable.",
                false,
            )),
    );
    let override_input = rune::text_input(
        &flow.override_date_input,
        typography::style("text-control", scale),
    )
    .key("booking-override-date")
    .label("Date (YYYY-MM-DD)")
    .role(a11y::TEXTBOX)
    .single_line()
    .grow(1.0)
    .color(p.fg())
    .placeholder("2026-12-25", p.fg_subtle())
    .on_edit(override_date_edit::<S>);
    body = body.child(
        row()
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                primitives::field_shell(p, override_input, false)
                    .grow(1.0)
                    .min_h(metrics::size::CONTROL_MD),
            )
            .child(primitives::button_with_icon::<S>(
                p,
                "plus",
                "Add a date",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |s: &mut S| {
                    s.booking_flow_mut().hours_add_override_input();
                },
            )),
    );
    for (date, ranges) in flow.hours_overrides() {
        let label = if ranges.is_empty() {
            "Unavailable".to_string()
        } else {
            ranges
                .iter()
                .map(|(start, end)| {
                    format!("{} to {}", format_clock(*start), format_clock(*end))
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let remove_date = date.clone();
        body = body.child(
            row()
                .key(format!("booking-override-row-{date}"))
                .w_full()
                .min_h(40.0)
                .px(metrics::space::S3)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::MD)
                .fill(p.surface_selected())
                .child(
                    text(date.clone())
                        .font(typography::style("text-label", scale))
                        .color(p.fg())
                        .w(120.0),
                )
                .child(
                    text(label)
                        .font(typography::style("text-row", scale))
                        .color(p.fg_muted())
                        .grow(1.0),
                )
                .child(primitives::icon_button::<S>(
                    p,
                    "x",
                    format!("Remove {date}"),
                    false,
                    ButtonSize::Sm,
                    move |s: &mut S| {
                        s.booking_flow_mut().hours_remove_override(&remove_date);
                    },
                )),
        );
    }
    body.child(hint_text(
        p,
        scale,
        "Pick a time from the 15-minute options. Add another block for a break.",
        false,
    ))
}

fn free_preview_card(flow: &BookingFlowState, p: &Palette, scale: f32) -> El {
    let preview = flow.free_preview();
    let total = (preview.to - preview.from).max(1) as f32;
    let track_width = 420.0_f32;
    let mut track = row()
        .key("booking-free-preview")
        .w_full()
        .h(20.0)
        .radius(metrics::radius::SM)
        .fill(p.surface_selected())
        .clip_rounded(metrics::radius::SM);
    for piece in &preview.pieces {
        let width = (((piece.b - piece.a) as f32 / total) * track_width).max(2.0);
        track = track.child(
            el()
                .w(width)
                .h(20.0)
                .fill(if piece.busy {
                    p.control_off()
                } else {
                    p.success()
                })
                .a11y_hidden(),
        );
    }
    let free_hours = dispatch_free_hours(preview.free_minutes, preview.hour_minutes);
    col()
        .key("booking-free-preview-card")
        .w_full()
        .gap(metrics::space::S1)
        .child(
            text("Free and busy preview")
                .font(typography::style("text-label", scale))
                .color(p.fg()),
        )
        .child(track)
        .child(
            text(format!(
                "{} · {} free on this day",
                preview.day, free_hours
            ))
            .font(typography::style("text-caption", scale))
            .color(p.fg_subtle())
            .wrap(),
        )
}

fn dispatch_free_hours(free_minutes: i64, hour_minutes: i64) -> String {
    let free = mailbox_app_core::booking_ui::free_hours_text(free_minutes);
    let total = mailbox_app_core::booking_ui::free_hours_text(hour_minutes);
    format!("{free} of {total} hours")
}

// ---- Step 4: event types ---------------------------------------------------------

fn event_types_step<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let mut body = col()
        .key("booking-event-types-step")
        .w_full()
        .gap(metrics::space::S3)
        .child(step_heading(
            p,
            scale,
            SetupStep::EventTypes.title(),
            SetupStep::EventTypes.summary(),
        ))
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .child(primitives::button::<S>(
                    p,
                    "Back to hub",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_hub(),
                ))
                .child(spacer())
                .child(primitives::button_with_icon::<S>(
                    p,
                    "plus",
                    "New event type",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_new_event_type(),
                )),
        );
    let rows = flow.event_type_rows();
    if rows.is_empty() {
        return body.child(states::empty_state(
            p,
            "calendar",
            "No event types yet",
            "Add one so people can book a time.",
            None,
            scale,
        ));
    }
    for row_data in rows {
        let id = row_data.id.clone();
        let active = row_data.active;
        body = body.child(
            row()
                .key(format!("booking-type-{}", row_data.id))
                .w_full()
                .min_h(56.0)
                .px(metrics::space::S3)
                .py(metrics::space::S2)
                .gap(metrics::space::S3)
                .center_y()
                .radius(metrics::radius::MD)
                .fill(p.surface_card())
                .border(1.0, p.line())
                .child(
                    el()
                        .w(4.0)
                        .h(32.0)
                        .radius(2.0)
                        .fill(p.account(row_data.color)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(row_data.title.clone())
                                .font(typography::style("text-label", scale))
                                .color(p.fg())
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{BOOKING_BASE_URL}/{} · {} min",
                                row_data.slug, row_data.duration
                            ))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .truncate(),
                        ),
                )
                .child(if active {
                    primitives::badge(p, "On", BadgeTone::Accent, scale)
                } else {
                    primitives::badge(p, "Off", BadgeTone::Outline, scale)
                })
                .child(primitives::button::<S>(
                    p,
                    "Edit",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |s: &mut S| {
                        s.booking_flow_mut().open_editor(&id);
                    },
                )),
        );
    }
    body.child(hint_text(
        p,
        scale,
        "Open an event type to change its title, link, length, places, questions or reminders.",
        false,
    ))
}

// ---- Step 5: share times ---------------------------------------------------------

fn slot_clock(start: &str) -> String {
    start
        .split_once('T')
        .and_then(|(_, rest)| rest.get(..5))
        .unwrap_or(start)
        .to_string()
}

fn share_step<S: BookingFlowHost + 'static>(flow: &BookingFlowState, p: &Palette, scale: f32) -> El {
    let share = &flow.share;
    let mut type_row = row().key("booking-share-types").gap(metrics::space::S1).center_y();
    for event_type in flow.share_active_types() {
        let id = event_type.id.clone();
        let active = id == share.event_type_id;
        type_row = type_row.child(
            primitives::button::<S>(
                p,
                event_type.title.clone(),
                if active { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().share_select_event_type(&id),
            )
            .checked(active),
        );
    }
    let mut body = col()
        .key("booking-share-step")
        .w_full()
        .gap(metrics::space::S3)
        .child(step_heading(p, scale, SetupStep::Share.title(), SetupStep::Share.summary()))
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(primitives::button::<S>(
                    p,
                    "Back to hub",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_hub(),
                ))
                .child(spacer())
                .child(primitives::button::<S>(
                    p,
                    "Bookings",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_bookings(),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .center_y()
                .child(type_row)
                .child(spacer())
                .child(icons::icon("globe", 13.0, p.fg_muted()))
                .child(
                    text(format!("Your time: {}", flow.share_zone_name()))
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                )
                .child(primitives::icon_button::<S>(
                    p,
                    "chevron-left",
                    "Earlier days",
                    false,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().share_shift(-1),
                ))
                .child(primitives::icon_button::<S>(
                    p,
                    "chevron-right",
                    "Later days",
                    false,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().share_shift(1),
                )),
        );
    match share.status {
        FlowStatus::Loading => {
            body = body.child(
                primitives::card(p)
                    .key("booking-share-loading")
                    .w_full()
                    .padding(metrics::space::S4)
                    .child(states::loading_state(p, "Loading free times", scale)),
            );
        }
        FlowStatus::Error => {
            let retry = primitives::button::<S>(
                p,
                "Try again",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |s: &mut S| s.booking_flow_mut().load_demo_share_days(),
            );
            let description: &str = if share.error.is_empty() {
                "Check the connection, then try again."
            } else {
                share.error.as_str()
            };
            body = body.child(
                primitives::card(p)
                    .key("booking-share-error")
                    .w_full()
                    .padding(metrics::space::S4)
                    .child(states::error_state(
                        p,
                        "Mailbox could not load free times",
                        description,
                        retry,
                        scale,
                    )),
            );
        }
        FlowStatus::Empty => {
            body = body.child(
                primitives::card(p)
                    .key("booking-share-empty")
                    .w_full()
                    .padding(metrics::space::S4)
                    .child(states::empty_state(
                        p,
                        "calendar",
                        "No free times",
                        "No open times in this range. Pick another event type or change your hours.",
                        None,
                        scale,
                    )),
            );
        }
        FlowStatus::Ready => {
            let mut days_row = row().key("booking-share-days").w_full().gap(metrics::space::S2).items_start();
            for day in &share.days {
                let mut column = col()
                    .key(format!("booking-share-day-{}", day.date))
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(metrics::space::S1)
                    .padding(metrics::space::S2)
                    .radius(metrics::radius::MD)
                    .fill(p.surface())
                    .border(1.0, p.line())
                    .child(
                        text(day.date.clone())
                            .font(typography::style("text-label-sm", scale))
                            .color(p.fg_subtle()),
                    );
                for slot in &day.slots {
                    let start = slot.start.clone();
                    let (on, full) = flow.share_slot_state(&slot.start);
                    let label = slot_clock(&slot.start);
                    let range = share_range_label(&slot.start, flow.share_duration());
                    let button = primitives::button::<S>(
                        p,
                        label,
                        if on { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                        ButtonSize::Sm,
                        move |s: &mut S| {
                            s.booking_flow_mut().share_toggle(&start);
                        },
                    )
                    .role("checkbox")
                    .checked(on)
                    .disabled(full)
                    .opacity(if full { 0.45 } else { 1.0 })
                    .description(if full {
                        "You can share up to 6 times. Remove one first.".to_string()
                    } else if on {
                        format!("{range}. Picked. Press to remove.")
                    } else {
                        format!("{range}. Press to pick.")
                    });
                    column = column.child(button.w_full());
                }
                if day.slots.is_empty() {
                    column = column.child(
                        text("No free times")
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    );
                }
                days_row = days_row.child(column);
            }
            body = body.child(days_row);
            let picked = flow.share_picked_rows();
            let count_line = if picked.is_empty() {
                "Pick up to 6 times. Each one books that time at once.".to_string()
            } else if picked.len() < SHARE_MAX_TIMES as usize {
                format!("{} picked. You can pick up to 6.", picked.len())
            } else {
                "6 picked. Remove one to pick another.".to_string()
            };
            body = body.child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        text(count_line)
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_muted())
                            .grow(1.0),
                    )
                    .child(primitives::button_with_icon::<S>(
                        p,
                        if share.copied { "check" } else { "copy" },
                        if share.copied { "Copied" } else { "Copy times" },
                        ButtonVariant::Secondary,
                        ButtonSize::Sm,
                        |s: &mut S| {
                            s.booking_flow_mut().share_copy();
                        },
                    ))
                    .child(primitives::button_with_icon::<S>(
                        p,
                        "send",
                        if share.inserted { "Inserted" } else { "Insert into draft" },
                        ButtonVariant::Primary,
                        ButtonSize::Sm,
                        |s: &mut S| {
                            s.booking_flow_mut().share_insert();
                        },
                    )),
            );
            for row_data in picked {
                let start = row_data.start.clone();
                body = body.child(
                    row()
                        .key(format!("booking-share-row-{}", row_data.start))
                        .w_full()
                        .px(metrics::space::S3)
                        .py(metrics::space::S2)
                        .gap(metrics::space::S2)
                        .center_y()
                        .radius(metrics::radius::MD)
                        .fill(p.surface_selected())
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(row_data.label.clone())
                                        .font(typography::style("text-label", scale))
                                        .color(p.fg()),
                                )
                                .child(
                                    text(row_data.link.clone())
                                        .font(typography::style("text-caption", scale))
                                        .color(p.fg_subtle())
                                        .truncate(),
                                ),
                        )
                        .child(primitives::icon_button::<S>(
                            p,
                            "x",
                            format!("Remove {}", row_data.label),
                            false,
                            ButtonSize::Sm,
                            move |s: &mut S| {
                                s.booking_flow_mut().share_remove(&start);
                            },
                        )),
                );
            }
            let preview = flow.share_preview_text();
            if !preview.is_empty() {
                body = body.child(
                    col()
                        .key("booking-share-preview")
                        .w_full()
                        .gap(metrics::space::S1)
                        .child(hint_text(p, scale, "Text for your message", false))
                        .child(
                            col()
                                .w_full()
                                .padding(metrics::space::S3)
                                .radius(metrics::radius::MD)
                                .fill(p.surface())
                                .border(1.0, p.line())
                                .child(
                                    text(preview)
                                        .font(typography::style("text-caption", scale))
                                        .color(p.fg_muted())
                                        .wrap(),
                                ),
                        ),
                );
            }
        }
    }
    body
}

// ---- Turning on / stopped --------------------------------------------------------

fn turn_steps(p: &Palette, scale: f32, flow: &BookingFlowState) -> El {
    let labels = [
        format!("Reserve {}", flow.link_url()),
        "Copy the calendar access".to_string(),
        "Create the first event type with your hours".to_string(),
    ];
    let mut list = col().key("booking-turn-steps").w_full().gap(metrics::space::S2);
    for (index, label) in labels.iter().enumerate() {
        let n = index as i64 + 1;
        let step_state = flow.turn_step_state(n);
        let (icon_name, color) = match step_state.as_str() {
            "done" => ("check", p.success()),
            "run" => ("clock", p.accent_solid()),
            "warn" => ("alert", p.danger()),
            _ => ("clock", p.fg_subtle()),
        };
        let mut line = row()
            .key(format!("booking-turn-step-{n}"))
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(icons::icon(icon_name, 16.0, color))
            .child(
                text(label.clone())
                    .font(typography::style("text-body", scale))
                    .color(p.fg())
                    .grow(1.0),
            );
        if step_state == "warn" && !flow.turn_error.is_empty() {
            line = line.child(
                text(flow.turn_error.clone())
                    .font(typography::style("text-caption", scale))
                    .color(p.danger()),
            );
        }
        list = list.child(line);
    }
    list
}

fn turning_body(p: &Palette, scale: f32, flow: &BookingFlowState) -> El {
    primitives::card(p)
        .key("booking-turning")
        .w_full()
        .max_w(560.0)
        .self_center()
        .padding(metrics::space::S6)
        .gap(metrics::space::S3)
        .role(a11y::STATUS)
        .label("Turning on booking")
        .child(
            text("Turning on booking")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(hint_text(p, scale, "This takes a few seconds.", false))
        .child(turn_steps(p, scale, flow))
}

fn stopped_body(p: &Palette, scale: f32, flow: &BookingFlowState) -> El {
    col()
        .key("booking-stopped")
        .w_full()
        .max_w(560.0)
        .self_center()
        .padding(metrics::space::S6)
        .gap(metrics::space::S3)
        .role(a11y::STATUS)
        .label("Booking is not on yet")
        .child(
            text("Booking is not on yet")
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(hint_text(
            p,
            scale,
            "The booking service stopped answering. Your choices are saved on this computer.",
            false,
        ))
        .child(turn_steps(p, scale, flow))
}

// ---- Footer ---------------------------------------------------------------------

fn footer<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
    next_enabled: bool,
    next_reason: String,
) -> El {
    let note = flow.footer_note();
    let turning = flow.turning;
    let mut bar = row()
        .key("booking-footer")
        .w_full()
        .h(metrics::size::BOTTOM_BAR)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line());
    if note.is_empty() {
        bar = bar.child(spacer());
    } else {
        bar = bar.child(
            text(note)
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle())
                .wrap()
                .grow(1.0),
        );
    }
    let back_label = if flow.step == SetupStep::Link {
        "Finish later"
    } else {
        "Back"
    };
    bar = bar.child(
        primitives::button::<S>(p, back_label, ButtonVariant::Ghost, ButtonSize::Sm, |s: &mut S| {
            s.booking_flow_mut().go_back();
        })
        .disabled(turning)
        .opacity(if turning { 0.5 } else { 1.0 }),
    );
    let next_label = if flow.stopped {
        "Try again"
    } else if flow.step == SetupStep::Share {
        "Turn on booking"
    } else {
        "Continue"
    };
    let enabled = next_enabled && !turning;
    let reason = BookingFlowState::next_reason_message(&next_reason);
    let mut next = primitives::button::<S>(
        p,
        next_label,
        ButtonVariant::Primary,
        ButtonSize::Md,
        |s: &mut S| {
            s.booking_flow_mut().go_next();
        },
    )
    .disabled(!enabled)
    .opacity(if enabled { 1.0 } else { 0.5 });
    if !reason.is_empty() {
        next = next.description(reason.to_string());
    }
    bar.child(next)
}

// ---- Done, hub and bookings pages ------------------------------------------------

fn done_page<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let link = flow.link_url();
    let event_count = flow.event_type_count();
    col()
        .key("booking-done")
        .w_full()
        .gap(metrics::space::S4)
        .child(step_heading(
            p,
            scale,
            "Your link is ready",
            "People can book you using this link.",
        ))
        .child(
            primitives::card(p)
                .w_full()
                .padding(metrics::space::S4)
                .gap(metrics::space::S2)
                .child(
                    text(link.clone())
                        .font(typography::style("text-body", scale))
                        .color(p.fg())
                        .wrap(),
                )
                .child(
                    row()
                        .gap(metrics::space::S2)
                        .center_y()
                        .child(primitives::button_with_icon::<S>(
                            p,
                            if flow.link_copied { "check" } else { "copy" },
                            if flow.link_copied { "Copied" } else { "Copy link" },
                            ButtonVariant::Primary,
                            ButtonSize::Sm,
                            |s: &mut S| s.booking_flow_mut().copy_link(),
                        ))
                        .child(primitives::badge(
                            p,
                            format!("{event_count} event types"),
                            BadgeTone::Outline,
                            scale,
                        )),
                ),
        )
        .child(editor_section(p, scale, "Next"))
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .flex_wrap()
                .child(primitives::button::<S>(
                    p,
                    "Share times in a message",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_hub_share(),
                ))
                .child(primitives::button::<S>(
                    p,
                    "Add another event type",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |s: &mut S| {
                        s.booking_flow_mut().open_hub_event_types();
                        s.booking_flow_mut().open_new_event_type();
                    },
                ))
                .child(primitives::button::<S>(
                    p,
                    "See bookings",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_bookings(),
                ))
                .child(primitives::button::<S>(
                    p,
                    "Open booking settings",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_hub(),
                )),
        )
}

fn hub_page<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let link = flow.link_url();
    let rows = flow.event_type_rows();
    let checked_calendars = flow.calendars.iter().filter(|c| c.check_busy).count();
    let upcoming = flow
        .bookings
        .iter()
        .filter(|row| row.status == "confirmed" || row.status == "pending")
        .count();
    let pending = flow
        .bookings
        .iter()
        .filter(|row| row.status == "pending")
        .count();
    let mut body = col()
        .key("booking-hub")
        .w_full()
        .gap(metrics::space::S4)
        .child(step_heading(
            p,
            scale,
            "Booking",
            "People use your link to book a time when you are free.",
        ))
        .child(
            primitives::card(p)
                .key("booking-hub-link")
                .w_full()
                .padding(metrics::space::S4)
                .gap(metrics::space::S2)
                .child(
                    text(link)
                        .font(typography::style("text-body", scale))
                        .color(p.fg())
                        .wrap(),
                )
                .child(
                    row()
                        .gap(metrics::space::S2)
                        .center_y()
                        .flex_wrap()
                        .child(primitives::badge(
                            p,
                            if flow.turned_on {
                                "Booking on"
                            } else {
                                "Booking off"
                            },
                            if flow.turned_on {
                                BadgeTone::Success
                            } else {
                                BadgeTone::Outline
                            },
                            scale,
                        ))
                        .child(
                            text(format!("{upcoming} upcoming · {pending} need your OK"))
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle()),
                        )
                        .child(primitives::button_with_icon::<S>(
                            p,
                            if flow.link_copied { "check" } else { "copy" },
                            if flow.link_copied { "Copied" } else { "Copy link" },
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |s: &mut S| s.booking_flow_mut().copy_link(),
                        )),
                ),
        )
        .child(editor_section(p, scale, "Event types"))
        .child(
            col()
                .key("booking-hub-event-types")
                .w_full()
                .gap(metrics::space::S2)
                .children(rows.into_iter().map(|row_data| {
                    let id = row_data.id.clone();
                    row()
                        .key(format!("booking-hub-type-{}", row_data.id))
                        .w_full()
                        .min_h(48.0)
                        .px(metrics::space::S3)
                        .gap(metrics::space::S2)
                        .center_y()
                        .radius(metrics::radius::MD)
                        .fill(p.surface_card())
                        .border(1.0, p.line())
                        .child(
                            el()
                                .w(4.0)
                                .h(28.0)
                                .radius(2.0)
                                .fill(p.account(row_data.color)),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(
                                    text(row_data.title.clone())
                                        .font(typography::style("text-label", scale))
                                        .color(p.fg()),
                                )
                                .child(
                                    text(format!(
                                        "{BOOKING_BASE_URL}/{} · {} min",
                                        row_data.slug, row_data.duration
                                    ))
                                    .font(typography::style("text-caption", scale))
                                    .color(p.fg_subtle())
                                    .truncate(),
                                ),
                        )
                        .child(primitives::button::<S>(
                            p,
                            "Edit",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            move |s: &mut S| {
                                s.booking_flow_mut().open_editor(&id);
                            },
                        ))
                })),
        )
        .child(primitives::button_with_icon::<S>(
            p,
            "plus",
            "New event type",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut().open_hub_event_types();
                s.booking_flow_mut().open_new_event_type();
            },
        ))
        .child(editor_section(p, scale, "Hours and calendars"))
        .child(
            primitives::card(p)
                .key("booking-hub-hours")
                .w_full()
                .padding(metrics::space::S4)
                .gap(metrics::space::S2)
                .child(
                    text(format!(
                        "{} · {} days a week · {}",
                        flow.schedule.name,
                        flow.schedule.weekly.iter().filter(|r| !r.is_empty()).count(),
                        flow.timezone_label()
                    ))
                    .font(typography::style("text-row", scale))
                    .color(p.fg())
                    .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(metrics::space::S2)
                        .flex_wrap()
                        .child(primitives::button::<S>(
                            p,
                            "Edit hours",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |s: &mut S| {
                                let flow = s.booking_flow_mut();
                                flow.open_setup();
                                flow.select_step(SetupStep::Hours);
                            },
                        ))
                        .child(primitives::button::<S>(
                            p,
                            "Change calendars",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |s: &mut S| {
                                let flow = s.booking_flow_mut();
                                flow.open_setup();
                                flow.select_step(SetupStep::Calendars);
                            },
                        ))
                        .child(primitives::button::<S>(
                            p,
                            "Share times",
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            |s: &mut S| s.booking_flow_mut().open_hub_share(),
                        )),
                )
                .child(
                    text(format!(
                        "{checked_calendars} of {} calendars checked for busy times",
                        flow.calendars.len()
                    ))
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle())
                    .wrap(),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(metrics::space::S2)
                .flex_wrap()
                .child(primitives::button::<S>(
                    p,
                    "See bookings",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_bookings(),
                ))
                .child(primitives::button::<S>(
                    p,
                    "Share times in a message",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().open_hub_share(),
                ))
                .child(primitives::button::<S>(
                    p,
                    "Turn off booking",
                    ButtonVariant::Danger,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().turn_off_booking(),
                )),
        )
        .child(primitives::separator(p))
        .child(hint_text(
            p,
            scale,
            "Event types and share times open as hub pages. Setup changes stay saved on this computer.",
            false,
        ));
    body
}

fn bookings_page<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let rows = flow.booking_list_rows();
    let selected = flow.booking_selected();
    let mut body = col()
        .key("booking-list")
        .w_full()
        .gap(metrics::space::S3)
        .child(step_heading(
            p,
            scale,
            "Bookings",
            "Upcoming, pending, past and canceled bookings.",
        ));
    let mut views = row()
        .key("booking-views")
        .w_full()
        .gap(metrics::space::S1)
        .center_y();
    for view in BookingView::ALL {
        let active = flow.booking_list.view == view;
        views = views.child(
            primitives::button::<S>(
                p,
                view.label(),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().booking_set_view(view),
            )
            .role("tab")
            .checked(active),
        );
    }
    body = body.child(views);
    let search_input = rune::text_input(
        &flow.booking_list.search_input,
        typography::style("text-control", scale),
    )
    .key("booking-search")
    .label("Search name or email".to_string())
    .role(a11y::TEXTBOX)
    .single_line()
    .grow(1.0)
    .color(p.fg())
    .placeholder("Search name or email", p.fg_subtle())
    .on_edit(booking_search_edit::<S>)
    .on_input_change(|s: &mut S, _| {
        s.booking_flow_mut().apply_booking_search_input();
    });
    body = body.child(
        row()
            .key("booking-list-toolbar")
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                primitives::field_shell(p, search_input, false)
                    .grow(1.0)
                    .min_h(metrics::size::CONTROL_MD),
            )
            .child(primitives::button::<S>(
                p,
                format!("Event type: {}", flow.booking_type_filter_label()),
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |s: &mut S| s.booking_flow_mut().booking_cycle_event_type_filter(),
            ))
            .child(primitives::button_with_icon::<S>(
                p,
                "download",
                "Export as CSV",
                ButtonVariant::Secondary,
                ButtonSize::Sm,
                |s: &mut S| {
                    let _ = s.booking_flow_mut().booking_export_csv();
                },
            )),
    );
    if !flow.booking_list.export_status.is_empty() {
        body = body.child(
            col()
                .key("booking-export-preview")
                .w_full()
                .gap(metrics::space::S1)
                .child(
                    text(flow.booking_list.export_status.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                )
                .child(
                    col()
                        .w_full()
                        .padding(metrics::space::S3)
                        .radius(metrics::radius::MD)
                        .fill(p.surface())
                        .border(1.0, p.line())
                        .child(
                            text(flow.booking_list.export_preview.clone())
                                .font(typography::style("text-caption", scale))
                                .color(p.fg_subtle())
                                .wrap(),
                        ),
                ),
        );
    }
    if let Some(error) = &flow.booking_detail.error {
        body = body.child(error_banner(p, scale, error));
    }
    if let Some(message) = &flow.booking_detail.confirmation {
        body = body.child(
            row()
                .key("booking-confirmation")
                .w_full()
                .px(metrics::space::S3)
                .py(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::MD)
                .fill(p.accent_soft())
                .role(a11y::STATUS)
                .label(message.clone())
                .child(icons::icon("check", 16.0, p.accent_on_soft()))
                .child(
                    text(message.clone())
                        .font(typography::style("text-caption", scale))
                        .color(p.accent_on_soft())
                        .wrap()
                        .grow(1.0),
                ),
        );
    }
    if rows.is_empty() {
        body = body.child(states::empty_state(
            p,
            "calendar",
            "No bookings here",
            "Share your link, and new bookings show here.",
            None,
            scale,
        ));
        return body;
    }
    let mut list = col()
        .key("booking-rows")
        .w_full()
        .gap(metrics::space::S1);
    for row_data in &rows {
        let id = row_data.id.clone();
        let is_selected = selected.as_ref().is_some_and(|s| s.id == row_data.id);
        let pending = row_data.status == "pending";
        let color_tone = row_data.color;
        list = list.child(
            row()
                .key(format!("booking-row-{}", row_data.id))
                .w_full()
                .min_h(56.0)
                .px(metrics::space::S3)
                .py(metrics::space::S2)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::MD)
                .fill(if is_selected {
                    p.surface_selected()
                } else {
                    p.surface_card()
                })
                .border(1.0, if is_selected { p.accent_solid() } else { p.line() })
                .role("button")
                .label(format!("Open booking for {}", row_data.name))
                .focusable(true)
                .focus_ring(2.0, 2.0, p.focus_color())
                .hover_fill(p.surface_hover())
                .press_fill(p.surface_pressed())
                .on_press(move |s: &mut S| {
                    s.booking_flow_mut().booking_select(&id);
                })
                .child(
                    el()
                        .w(4.0)
                        .h(32.0)
                        .radius(2.0)
                        .fill(p.account(color_tone)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(row_data.name.clone())
                                .font(typography::style("text-label", scale))
                                .color(p.fg())
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{} · {} · {}",
                                row_data.event_type_title, row_data.start, row_data.status
                            ))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .truncate(),
                        ),
                )
                .child(if pending {
                    primitives::badge(p, "Needs your OK", BadgeTone::Accent, scale)
                } else {
                    primitives::badge(
                        p,
                        match row_data.status.as_str() {
                            "canceled" | "declined" => "Canceled",
                            "confirmed" => "Confirmed",
                            _ => "Booking",
                        },
                        BadgeTone::Outline,
                        scale,
                    )
                }),
        );
    }
    body = body
        .child(list)
        .child(primitives::separator(p))
        .child(detail_panel::<S>(flow, selected.as_ref(), p, scale));
    body
}

fn detail_panel<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    booking: Option<&BookingRow>,
    p: &Palette,
    scale: f32,
) -> El {
    let Some(booking) = booking else {
        return col().key("booking-detail-empty").w_full().child(hint_text(
            p,
            scale,
            "Select a booking to see its details.",
            false,
        ));
    };
    let first = booking
        .name
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    let guests = if booking.guests.is_empty() {
        "None".to_string()
    } else {
        booking.guests.join(", ")
    };
    let mut body = col()
        .key("booking-detail")
        .w_full()
        .gap(metrics::space::S3)
        .child(
            text(booking.name.clone())
                .font(typography::style("text-subtitle", scale))
                .color(p.fg()),
        )
        .child(
            text(booking.email.clone())
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    if booking.status == "pending" {
        body = body.child(hint_text(
            p,
            scale,
            &format!(
                "{} asks for your OK before a booking is final. {} gets an email when you accept or decline.",
                booking.event_type_title, first
            ),
            false,
        ));
    }
    let facts = [
        ("When", format!("{} to {}", booking.start, booking.end)),
        (
            "Event type",
            format!(
                "{} · {}",
                booking.event_type_title,
                mailbox_app_core::booking_ui::action_length(&booking.start, &booking.end)
            ),
        ),
        ("Place", booking.location.clone()),
        ("Guests", guests),
        ("Status", booking.status.clone()),
    ];
    for (label, value) in facts {
        if value.trim().is_empty() {
            continue;
        }
        body = body.child(
            row()
                .key(format!("booking-fact-{label}"))
                .w_full()
                .gap(metrics::space::S3)
                .child(
                    text(label)
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .w(110.0),
                )
                .child(
                    text(value)
                        .font(typography::style("text-row", scale))
                        .color(p.fg())
                        .wrap()
                        .grow(1.0),
                ),
        );
    }
    if !booking.answers.is_empty() {
        body = body.child(editor_section(p, scale, "Answers"));
        for (index, answer) in booking.answers.iter().enumerate() {
            body = body.child(
                col()
                    .key(format!("booking-answer-{index}"))
                    .w_full()
                    .gap(2.0)
                    .child(
                        text(answer.label.clone())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(
                        text(answer.value.clone())
                            .font(typography::style("text-row", scale))
                            .color(p.fg())
                            .wrap(),
                    ),
            );
        }
    }
    let mut actions = row()
        .key("booking-detail-actions")
        .w_full()
        .gap(metrics::space::S2)
        .flex_wrap();
    if booking.status == "pending" {
        actions = actions.child(primitives::button_with_icon::<S>(
            p,
            "check",
            "Accept",
            ButtonVariant::Primary,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut().booking_decide(true);
            },
        ));
        actions = actions.child(primitives::button::<S>(
            p,
            "Decline",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut().booking_decide(false);
            },
        ));
    } else if booking.status != "canceled" && booking.status != "declined" {
        actions = actions.child(primitives::button::<S>(
            p,
            "Reschedule",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut()
                    .booking_start_action(BookingActionMode::Reschedule);
            },
        ));
        actions = actions.child(primitives::button::<S>(
            p,
            "Ask to reschedule",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut()
                    .booking_start_action(BookingActionMode::Ask);
            },
        ));
        actions = actions.child(primitives::button::<S>(
            p,
            "Cancel booking",
            ButtonVariant::Danger,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut()
                    .booking_start_action(BookingActionMode::Cancel);
            },
        ));
    }
    actions = actions.child(primitives::button::<S>(
        p,
        if booking.no_show {
            "Marked as no-show"
        } else {
            "Mark as no-show"
        },
        if booking.no_show {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        },
        ButtonSize::Sm,
        |s: &mut S| {
            s.booking_flow_mut().booking_toggle_no_show();
        },
    ));
    body = body.child(actions);
    if flow.booking_detail.mode != BookingActionMode::View {
        let mode = flow.booking_detail.mode;
        let mut card = col()
            .key("booking-action-card")
            .w_full()
            .padding(metrics::space::S4)
            .gap(metrics::space::S2)
            .radius(metrics::radius::MD)
            .fill(p.surface_raised())
            .border(1.0, p.line())
            .child(
                text(mode.label())
                    .font(typography::style("text-label", scale))
                    .color(p.fg()),
            );
        if mode == BookingActionMode::Reschedule {
            let days = flow.booking_move_days();
            if days.is_empty() {
                card = card.child(hint_text(p, scale, "No free times to move to.", false));
            }
            for day in days {
                let mut row_el = row()
                    .key(format!("booking-move-day-{}", day.date))
                    .w_full()
                    .gap(metrics::space::S1)
                    .center_y()
                    .child(
                        text(day.date.clone())
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle())
                            .w(96.0),
                    );
                for start in day.slots {
                    let picked = flow.booking_detail.picked == start;
                    let slot = start.clone();
                    row_el = row_el.child(
                        primitives::button::<S>(
                            p,
                            slot_clock(&start),
                            if picked {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Secondary
                            },
                            ButtonSize::Sm,
                            move |s: &mut S| s.booking_flow_mut().booking_pick_slot(&slot),
                        )
                        .role("checkbox")
                        .checked(picked),
                    );
                }
                card = card.child(row_el);
            }
        } else {
            card = card.child(area_field::<S>(
                p,
                scale,
                "booking-action-message",
                &format!("Message to {first}"),
                &flow.booking_detail.message_input,
                &format!("Message to {first} (optional)"),
                booking_message_edit::<S>,
                |s: &mut S| s.booking_flow_mut().apply_booking_action_message_input(),
            ));
        }
        let ready = flow.booking_action_ready() && !flow.booking_detail.busy;
        let confirm_label = match mode {
            BookingActionMode::Cancel => "Cancel booking".to_string(),
            BookingActionMode::Ask => "Send request".to_string(),
            BookingActionMode::Reschedule => {
                if flow.booking_detail.picked.is_empty() {
                    "Move".to_string()
                } else {
                    format!("Move to {}", slot_clock(&flow.booking_detail.picked))
                }
            }
            BookingActionMode::View => String::new(),
        };
        card = card
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(spacer())
                    .child(primitives::button::<S>(
                        p,
                        "Keep it",
                        ButtonVariant::Ghost,
                        ButtonSize::Sm,
                        |s: &mut S| s.booking_flow_mut().booking_cancel_action(),
                    ))
                    .child(
                        primitives::button::<S>(
                            p,
                            if flow.booking_detail.busy {
                                "Working...".to_string()
                            } else {
                                confirm_label
                            },
                            if mode == BookingActionMode::Cancel {
                                ButtonVariant::Danger
                            } else {
                                ButtonVariant::Primary
                            },
                            ButtonSize::Sm,
                            |s: &mut S| {
                                s.booking_flow_mut().booking_confirm_action();
                            },
                        )
                        .disabled(!ready)
                        .opacity(if ready { 1.0 } else { 0.5 }),
                    ),
            );
        body = body.child(card);
    }
    body = body.child(editor_section(p, scale, "Your note")).child(area_field::<S>(
        p,
        scale,
        "booking-host-note",
        "Your note",
        &flow.booking_detail.host_note_input,
        "Only you see it.",
        booking_host_note_edit::<S>,
        |s: &mut S| s.booking_flow_mut().apply_booking_host_note_input(),
    ));
    body
}

// ---- Event-type editor modal -----------------------------------------------------

/// Renders the event-type editor dialog. Call it inside the root when `editor.is_some()`.
pub fn editor_modal<S: BookingFlowHost + 'static>(s: &S, ctx: BookingFlowContext<'_>) -> El {
    let p = ctx.palette;
    let scale = ctx.text_scale;
    let flow = s.booking_flow();
    let Some(editor) = flow.editor.as_ref() else {
        return el().hidden(true);
    };
    let title = if editor.saved {
        editor
            .title_input
            .text
            .clone()
    } else if editor.title_input.text.trim().is_empty() {
        "New event type".to_string()
    } else {
        editor.title_input.text.clone()
    };
    let mut panel = col()
        .key("booking-editor")
        .w_frac(0.86)
        .min_w(420.0)
        .max_w(680.0)
        .h_frac(0.88)
        .min_h(0.0)
        .fill(p.surface_raised())
        .radius(metrics::radius::XL)
        .clip_rounded(metrics::radius::XL)
        .border(1.0, p.line())
        .role(a11y::DIALOG)
        .label(format!("Event type: {title}"))
        .modal(true, |s: &mut S| {
            if !s.booking_flow().editor_dirty() {
                s.booking_flow_mut().close_editor();
            }
        })
        .child(
            row()
                .key("booking-editor-header")
                .w_full()
                .h(48.0)
                .px(metrics::space::S4)
                .gap(metrics::space::S2)
                .center_y()
                .child(icons::icon("calendar", 16.0, p.fg_muted()))
                .child(
                    text(title)
                        .font(typography::style("text-heading", scale))
                        .color(p.fg())
                        .truncate()
                        .grow(1.0),
                )
                .child(primitives::icon_button::<S>(
                    p,
                    "x",
                    "Close editor",
                    false,
                    ButtonSize::Sm,
                    |s: &mut S| {
                        if !s.booking_flow().editor_dirty() {
                            s.booking_flow_mut().close_editor();
                        }
                    },
                )),
        )
        .child(primitives::separator(p));
    if let Some(notice) = flow.editor_notice() {
        let refused = matches!(
            editor.status,
            EditorStatus::Error | EditorStatus::Refused
        );
        panel = panel.child(editor_notice_banner(p, scale, &notice, refused));
    }
    let mut tabs = row()
        .key("booking-editor-tabs")
        .w_full()
        .px(metrics::space::S4)
        .pt(metrics::space::S2)
        .gap(metrics::space::S1)
        .role("tablist")
        .label("Event type settings");
    for tab in EditorTab::ALL {
        let active = editor.tab == tab;
        tabs = tabs.child(
            primitives::button::<S>(
                p,
                tab.label(),
                if active { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().editor_select_tab(tab),
            )
            .role("tab")
            .checked(active),
        );
    }
    panel = panel.child(tabs);
    let body = match editor.tab {
        EditorTab::Basics => editor_basics::<S>(flow, p, scale),
        EditorTab::When => editor_when::<S>(flow, p, scale),
        EditorTab::Limits => editor_limits::<S>(flow, p, scale),
        EditorTab::Questions => editor_questions::<S>(flow, p, scale),
        EditorTab::Notify => editor_notify::<S>(flow, p, scale),
        EditorTab::Advanced => editor_advanced::<S>(flow, p, scale),
    };
    panel = panel
        .child(lists::vertical_scroll().key("booking-editor-scroll").child(body))
        .child(editor_footer::<S>(flow, p, scale));
    overlay::scrim(p, primitives::apply_shadow(panel, p.shadow_popover()))
}

fn editor_notice_banner(p: &Palette, scale: f32, message: &str, danger: bool) -> El {
    row()
        .key("booking-editor-notice")
        .w_full()
        .px(metrics::space::S4)
        .py(metrics::space::S2)
        .gap(metrics::space::S2)
        .center_y()
        .fill(if danger { p.danger_soft() } else { p.accent_soft() })
        .role(a11y::STATUS)
        .label(message.to_string())
        .child(icons::icon(if danger { "alert" } else { "info" }, 16.0, if danger { p.danger() } else { p.accent_on_soft() }))
        .child(
            text(message.to_string())
                .font(typography::style("text-caption", scale))
                .color(if danger { p.danger_on_soft() } else { p.accent_on_soft() })
                .wrap()
                .grow(1.0),
        )
}

fn editor_section(p: &Palette, scale: f32, title: &str) -> El {
    text(title.to_string())
        .font(typography::style("text-label-sm", scale))
        .color(p.fg_subtle())
}

fn switch_visual(p: &Palette, on: bool) -> El {
    let mut track = row()
        .size(32.0, 18.0)
        .padding(2.0)
        .radius(9.0)
        .center_y()
        .fill(if on { p.primary() } else { p.control_off() });
    if on {
        track = track.justify_end();
    }
    track.child(el().size(14.0, 14.0).radius(7.0).fill(p.canvas()).a11y_hidden())
}

fn toggle_switch<S: 'static>(
    p: &Palette,
    scale: f32,
    key: &'static str,
    title: &str,
    hint: &str,
    on: bool,
    action: impl Fn(&mut S) + 'static,
) -> El {
    row()
        .key(key)
        .w_full()
        .min_h(48.0)
        .py(metrics::space::S1)
        .gap(metrics::space::S4)
        .radius(metrics::radius::MD)
        .center_y()
        .role("switch")
        .label(title.to_string())
        .description(hint.to_string())
        .checked(on)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.accent_solid())
        .hover_fill(p.surface_hover())
        .press_fill(p.surface_pressed())
        .on_press(move |s: &mut S| action(s))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.to_string())
                        .font(typography::style("text-label", scale))
                        .color(p.fg()),
                )
                .child(
                    text(hint.to_string())
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_subtle())
                        .wrap(),
                )
                .a11y_hidden(),
        )
        .child(switch_visual(p, on).a11y_hidden())
}

fn editor_basics<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let Some(editor) = flow.editor.as_ref() else {
        return col();
    };
    let row_data = flow.editor_row();
    let slug_error = editor.slug_error.clone();
    let mut body = col()
        .key("booking-editor-basics")
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S3)
        .child(editor_field::<S>(
            p,
            scale,
            "booking-editor-name",
            "Name",
            &editor.title_input,
            "Name",
            false,
            editor_title_edit::<S>,
            |s: &mut S| s.booking_flow_mut().apply_editor_title_input(),
        ));
    let slug_input = rune::text_input(&editor.slug_input, typography::style("text-control", scale))
        .key("booking-editor-slug")
        .label("Link")
        .role(a11y::TEXTBOX)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .color(p.fg())
        .placeholder("link-name", p.fg_subtle())
        .invalid(!slug_error.is_empty())
        .on_edit_opt(editor_slug_edit::<S>)
        .on_input_change(|s: &mut S, _| s.booking_flow_mut().apply_editor_slug_input());
    body = body.child(
        col()
            .key("field-booking-editor-slug")
            .w_full()
            .gap(metrics::space::S1)
            .child(label_text(p, scale, "Link"))
            .child(
                row()
                    .w_full()
                    .gap(metrics::space::S2)
                    .center_y()
                    .child(
                        text(format!("{BOOKING_BASE_URL}/"))
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    )
                    .child(
                        primitives::field_shell(p, slug_input, !slug_error.is_empty())
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            ),
    );
    if !slug_error.is_empty() {
        body = body.child(hint_text(p, scale, &slug_error, true));
        if !editor.suggestions.is_empty() {
            let mut suggestions = row()
                .key("booking-editor-suggestions")
                .w_full()
                .gap(metrics::space::S1)
                .center_y()
                .child(
                    text("Free links:")
                        .font(typography::style("text-caption", scale))
                        .color(p.fg_muted()),
                );
            for slug in &editor.suggestions {
                let choice = slug.clone();
                suggestions = suggestions.child(primitives::button::<S>(
                    p,
                    choice.clone(),
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    move |s: &mut S| {
                        let flow = s.booking_flow_mut();
                        flow.editor_slug_changed(&choice);
                    },
                ));
            }
            body = body.child(suggestions);
        }
    }
    body = body
        .child(editor_field::<S>(
            p,
            scale,
            "booking-editor-description",
            "Description",
            &editor.description_input,
            "What people can expect",
            false,
            editor_description_edit::<S>,
            |s: &mut S| s.booking_flow_mut().apply_editor_description_input(),
        ))
        .child(editor_section(p, scale, "Length"));
    let durations = row_data
        .as_ref()
        .map(|row_data| row_data.durations.clone())
        .unwrap_or_default();
    let mut length_row = row()
        .key("booking-editor-durations")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap();
    for minutes in [15_i64, 20, 30, 45, 60, 90] {
        let on = durations.contains(&minutes);
        length_row = length_row.child(
            primitives::button::<S>(
                p,
                format!("{minutes} min"),
                if on { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().editor_toggle_duration(minutes),
            )
            .role("checkbox")
            .checked(on),
        );
    }
    body = body.child(length_row).child(editor_section(p, scale, "Place"));
    let locations = row_data
        .as_ref()
        .map(|row_data| row_data.locations.clone())
        .unwrap_or_default();
    let location_count = locations.len();
    for (index, kind) in locations.iter().enumerate() {
        let kind_label = place_label(kind);
        let mut place = row()
            .key(format!("booking-editor-place-{index}"))
            .w_full()
            .gap(metrics::space::S2)
            .center_y()
            .child(
                text(kind_label)
                    .font(typography::style("text-row", scale))
                    .color(p.fg())
                    .grow(1.0),
            );
        if location_count > 1 {
            place = place.child(primitives::icon_button::<S>(
                p,
                "x",
                format!("Remove {kind_label}"),
                false,
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().editor_remove_location(index),
            ));
        }
        body = body.child(place);
    }
    body = body
        .child(
            row().w_full().child(primitives::button_with_icon::<S>(
                p,
                "plus",
                "Add a place",
                ButtonVariant::Ghost,
                ButtonSize::Sm,
                |s: &mut S| s.booking_flow_mut().editor_add_location("phone_invitee"),
            )),
        )
        .child(editor_section(p, scale, "On the page"));
    let active = editor
        .draft_json
        .contains("\"active\":true");
    body.child(
        primitives::button::<S>(
            p,
            if active { "Shown on the page" } else { "Hidden from the page" },
            if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
            ButtonSize::Sm,
            move |s: &mut S| {
                let next = !active;
                s.booking_flow_mut().editor_set_active(next);
            },
        )
        .role("switch")
        .checked(active),
    )
}

fn place_label(kind: &str) -> &'static str {
    match kind {
        "meet" => "Google Meet",
        "phone_invitee" => "Phone call",
        "in_person" => "In person",
        "zoom" => "Zoom",
        _ => "Place",
    }
}

fn editor_when<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let row_data = flow.editor_row();
    let duration = row_data.as_ref().map(|r| r.duration).unwrap_or(30);
    let schedule_id = flow.editor_schedule_id();
    let increment = flow.editor_increment();
    let horizon = flow.editor_horizon_days();
    let min_notice = flow.editor_min_notice();
    let current_schedule_name = flow
        .editor_schedule_options()
        .into_iter()
        .find(|(id, _)| id == &schedule_id)
        .map(|(_, name)| name)
        .unwrap_or_else(|| flow.schedule.name.clone());
    let mut body = col()
        .key("booking-editor-when")
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S3)
        .child(editor_section(p, scale, "Hours"));
    let mut schedules = row()
        .key("booking-editor-schedules")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap();
    for (id, name) in flow.editor_schedule_options() {
        let active = id == schedule_id;
        let choice = id.clone();
        schedules = schedules.child(
            primitives::button::<S>(
                p,
                name,
                if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                ButtonSize::Sm,
                move |s: &mut S| {
                    s.booking_flow_mut().editor_set_schedule(&choice);
                },
            )
            .role("radio")
            .checked(active),
        );
    }
    body = body.child(schedules).child(
        primitives::card(p)
            .w_full()
            .padding(metrics::space::S3)
            .gap(metrics::space::S1)
            .child(label_text(p, scale, &current_schedule_name))
            .child(hint_text(
                p,
                scale,
                &format!(
                    "{} · {} hours · {}",
                    format!("{} min at first", duration),
                    flow.schedule.weekly.iter().filter(|r| !r.is_empty()).count(),
                    flow.timezone_label()
                ),
                false,
            )),
    );
    body = body
        .child(editor_section(p, scale, "Start times"))
        .child(hint_text(
            p,
            scale,
            &format!(
                "Times start at 09:00, {}, {} and so on.",
                format_clock(540 + increment),
                format_clock(540 + increment * 2)
            ),
            false,
        ));
    let mut increments = row()
        .key("booking-editor-increments")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap();
    for minutes in [15_i64, 30, 60] {
        let active = increment == minutes;
        let label = match minutes {
            15 => "Every 15 min",
            30 => "Every 30 min",
            _ => "Every hour",
        };
        increments = increments.child(
            primitives::button::<S>(
                p,
                label,
                if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                ButtonSize::Sm,
                move |s: &mut S| {
                    s.booking_flow_mut().editor_set_increment(minutes);
                },
            )
            .role("radio")
            .checked(active),
        );
    }
    body = body.child(increments).child(editor_section(p, scale, "Book up to"));
    let mut horizons = row()
        .key("booking-editor-horizons")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap();
    for days in [30_i64, 60, 90, 0] {
        let active = horizon == days;
        let label = if days == 0 {
            "No limit".to_string()
        } else {
            format!("{days} days")
        };
        horizons = horizons.child(
            primitives::button::<S>(
                p,
                label,
                if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                ButtonSize::Sm,
                move |s: &mut S| {
                    s.booking_flow_mut().editor_set_horizon_days(days);
                },
            )
            .role("radio")
            .checked(active),
        );
    }
    body = body.child(horizons).child(editor_section(p, scale, "Not sooner than"));
    let mut notices = row()
        .key("booking-editor-notices")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap();
    for minutes in [60_i64, 240, 1440] {
        let active = min_notice == minutes;
        let label = match minutes {
            60 => "1 hour from now",
            240 => "4 hours from now",
            _ => "1 day from now",
        };
        notices = notices.child(
            primitives::button::<S>(
                p,
                label,
                if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                ButtonSize::Sm,
                move |s: &mut S| {
                    s.booking_flow_mut().editor_set_min_notice(minutes);
                },
            )
            .role("radio")
            .checked(active),
        );
    }
    body.child(notices).child(hint_text(
        p,
        scale,
        "Other event types that use these hours change too.",
        false,
    ))
}

fn editor_limits<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let buffer_before = flow.editor_config_int("bufferBefore", 0);
    let buffer_after = flow.editor_config_int("bufferAfter", 0);
    let max_per_day = flow.editor_config_int("maxPerDay", 0);
    let max_per_week = flow.editor_config_int("maxPerWeek", 0);
    let buffers = |title: &str, current: i64, before: bool| -> El {
        let mut row_el = row()
            .w_full()
            .gap(metrics::space::S1)
            .flex_wrap();
        for minutes in [0_i64, 5, 10, 15] {
            let active = current == minutes;
            let label = if minutes == 0 {
                "None".to_string()
            } else {
                format!("{minutes} min")
            };
            row_el = row_el.child(
                primitives::button::<S>(
                    p,
                    label,
                    if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                    ButtonSize::Sm,
                    move |s: &mut S| {
                        if before {
                            s.booking_flow_mut().editor_set_buffer_before(minutes);
                        } else {
                            s.booking_flow_mut().editor_set_buffer_after(minutes);
                        }
                    },
                )
                .role("radio")
                .checked(active),
            );
        }
        col()
            .w_full()
            .gap(metrics::space::S1)
            .child(label_text(p, scale, title))
            .child(row_el)
    };
    let limit_row = |title: &str, current: i64, per_day: bool| -> El {
        let mut row_el = row()
            .w_full()
            .gap(metrics::space::S1)
            .flex_wrap();
        for value in [0_i64, 3, 5] {
            let active = current == value.max(0);
            let label = if value == 0 {
                "No limit".to_string()
            } else {
                format!("{value} bookings")
            };
            row_el = row_el.child(
                primitives::button::<S>(
                    p,
                    label,
                    if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                    ButtonSize::Sm,
                    move |s: &mut S| {
                        let next = if value == 0 { None } else { Some(value) };
                        if per_day {
                            s.booking_flow_mut().editor_set_max_per_day(next);
                        } else {
                            s.booking_flow_mut().editor_set_max_per_week(next);
                        }
                    },
                )
                .role("radio")
                .checked(active),
            );
        }
        col()
            .w_full()
            .gap(metrics::space::S1)
            .child(label_text(p, scale, title))
            .child(row_el)
    };
    col()
        .key("booking-editor-limits")
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S3)
        .child(editor_section(p, scale, "Buffers"))
        .child(buffers("Free time before", buffer_before, true))
        .child(buffers("Free time after", buffer_after, false))
        .child(hint_text(
            p,
            scale,
            "A gap around each booking, also next to your other events.",
            false,
        ))
        .child(primitives::separator(p))
        .child(limit_row("At most a day", max_per_day, true))
        .child(limit_row("At most a week", max_per_week, false))
}

fn editor_questions<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let Some(editor) = flow.editor.as_ref() else {
        return col();
    };
    let row_data = flow.editor_row();
    let questions = row_data
        .as_ref()
        .map(|row_data| row_data.questions.clone())
        .unwrap_or_default();
    let allow_guests = row_data.as_ref().map(|r| r.allow_guests).unwrap_or(true);
    let max_guests = row_data.as_ref().map(|r| r.max_guests).unwrap_or(10);
    let editing = editor.question_edit_index;
    let mut body = col()
        .key("booking-editor-questions")
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S3)
        .child(editor_section(p, scale, "Always asked"))
        .child(row().gap(metrics::space::S1).child(
            primitives::badge(p, "Name", BadgeTone::Outline, scale),
        ).child(
            primitives::badge(p, "Email", BadgeTone::Outline, scale),
        ))
        .child(toggle_switch::<S>(
            p,
            scale,
            "booking-guests-switch",
            "Guests",
            &format!("People can add up to {max_guests} guests."),
            allow_guests,
            move |s: &mut S| {
                let next = !s.booking_flow().editor_config_bool("allowGuests", true);
                s.booking_flow_mut().editor_set_allow_guests(next);
            },
        ));
    if allow_guests {
        let mut guest_row = row()
            .key("booking-editor-max-guests")
            .w_full()
            .gap(metrics::space::S1)
            .flex_wrap()
            .child(
                text("Up to")
                    .font(typography::style("text-caption", scale))
                    .color(p.fg_subtle()),
            );
        for limit in [1_i64, 3, 5, 10] {
            let active = max_guests == limit;
            guest_row = guest_row.child(
                primitives::button::<S>(
                    p,
                    format!("{limit} guests"),
                    if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                    ButtonSize::Sm,
                    move |s: &mut S| {
                        s.booking_flow_mut().editor_set_max_guests(limit);
                    },
                )
                .role("radio")
                .checked(active),
            );
        }
        body = body.child(guest_row);
    }
    body = body.child(editor_section(p, scale, "Your questions"));
    if questions.is_empty() {
        body = body.child(hint_text(
            p,
            scale,
            "No extra questions yet.",
            false,
        ));
    }
    for (index, question) in questions.iter().enumerate() {
        let meta = format!(
            "{} · {}",
            question_kind_label(&question.kind),
            if question.required { "Required" } else { "Optional" }
        );
        let active = editing == Some(index);
        let mut line = row()
            .key(format!("booking-editor-question-{index}"))
            .w_full()
            .min_h(48.0)
            .px(metrics::space::S3)
            .gap(metrics::space::S2)
            .center_y()
            .radius(metrics::radius::MD)
            .fill(if active {
                p.surface_hover()
            } else {
                p.surface_selected()
            })
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(question.label.clone())
                            .font(typography::style("text-label", scale))
                            .color(p.fg())
                            .wrap(),
                    )
                    .child(
                        text(meta)
                            .font(typography::style("text-caption", scale))
                            .color(p.fg_subtle()),
                    ),
            )
            .child(primitives::icon_button::<S>(
                p,
                "pencil",
                "Edit the question",
                active,
                ButtonSize::Sm,
                move |s: &mut S| {
                    s.booking_flow_mut().editor_edit_question(index);
                },
            ))
            .child(primitives::icon_button::<S>(
                p,
                "x",
                "Remove the question",
                false,
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().editor_remove_question(index),
            ));
        if active {
            line = line.child(primitives::badge(p, "Editing", BadgeTone::Accent, scale));
        }
        body = body.child(line);
    }
    let input = rune::text_input(
        &editor.question_input,
        typography::style("text-control", scale),
    )
    .key("booking-editor-question-input")
    .label("Question".to_string())
    .role(a11y::TEXTBOX)
    .single_line()
    .grow(1.0)
    .color(p.fg())
    .placeholder("What would you like to know?", p.fg_subtle())
    .on_edit_opt(editor_question_edit::<S>);
    body = body.child(
        col()
            .key("field-booking-editor-question-input")
            .w_full()
            .gap(metrics::space::S1)
            .child(label_text(
                p,
                scale,
                if editing.is_some() {
                    "Edit question"
                } else {
                    "Question"
                },
            ))
            .child(
                primitives::field_shell(p, input, false)
                    .w_full()
                    .min_h(metrics::size::CONTROL_MD),
            ),
    );
    let mut answer_row = row()
        .key("booking-editor-question-options")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap()
        .child(
            text("Answer")
                .font(typography::style("text-caption", scale))
                .color(p.fg_subtle()),
        );
    for (kind, label) in [
        ("line", "One line"),
        ("text", "Several lines"),
        ("phone", "Phone number"),
    ] {
        let active = editor.question_kind == kind;
        answer_row = answer_row.child(
            primitives::button::<S>(
                p,
                label,
                if active { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                ButtonSize::Sm,
                move |s: &mut S| s.booking_flow_mut().editor_set_question_kind(kind),
            )
            .role("radio")
            .checked(active),
        );
    }
    answer_row = answer_row.child(
        primitives::button::<S>(
            p,
            if editor.question_required {
                "Required"
            } else {
                "Optional"
            },
            if editor.question_required {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Sm,
            |s: &mut S| s.booking_flow_mut().editor_toggle_question_required(),
        )
        .role("switch")
        .checked(editor.question_required),
    );
    body = body.child(answer_row);
    if editing.is_some() {
        body = body.child(
            row()
                .w_full()
                .gap(metrics::space::S1)
                .child(primitives::button::<S>(
                    p,
                    "Save question",
                    ButtonVariant::Primary,
                    ButtonSize::Sm,
                    |s: &mut S| {
                        s.booking_flow_mut().editor_update_question();
                    },
                ))
                .child(primitives::button::<S>(
                    p,
                    "Cancel",
                    ButtonVariant::Ghost,
                    ButtonSize::Sm,
                    |s: &mut S| s.booking_flow_mut().editor_cancel_question_edit(),
                )),
        );
    } else {
        body = body.child(primitives::button_with_icon::<S>(
            p,
            "plus",
            "Add a question",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut().editor_add_question();
            },
        ));
    }
    body
}

fn question_kind_label(kind: &str) -> &'static str {
    match kind {
        "line" => "One line",
        "text" => "Several lines",
        "phone" => "Phone number",
        "choice" => "One choice",
        "choices" => "Several choices",
        "select" => "Drop-down",
        _ => "Answer",
    }
}

fn editor_notify<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let Some(editor) = flow.editor.as_ref() else {
        return col();
    };
    let row_data = flow.editor_row();
    let reminders = row_data
        .as_ref()
        .map(|row_data| row_data.reminders.clone())
        .unwrap_or_default();
    let invitee: Vec<i64> = reminders
        .iter()
        .filter(|reminder| reminder.to == "invitee")
        .map(|reminder| reminder.before)
        .collect();
    let host_on = reminders.iter().any(|reminder| reminder.to == "host");
    let notify_host = row_data
        .as_ref()
        .map(|row_data| row_data.notify_host)
        .unwrap_or(true);
    let options = flow.editor_reminder_options();
    let mut body = col()
        .key("booking-editor-notify")
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S3)
        .child(editor_section(p, scale, "Reminders to people who book"));
    if invitee.is_empty() {
        body = body.child(hint_text(p, scale, "No reminders yet.", false));
    }
    for minutes in invitee {
        body = body.child(
            row()
                .key(format!("booking-editor-reminder-{minutes}"))
                .w_full()
                .min_h(40.0)
                .px(metrics::space::S3)
                .gap(metrics::space::S2)
                .center_y()
                .radius(metrics::radius::MD)
                .fill(p.surface_selected())
                .child(
                    text(flow.editor_before_label(minutes))
                        .font(typography::style("text-label", scale))
                        .color(p.fg())
                        .grow(1.0),
                )
                .child(primitives::icon_button::<S>(
                    p,
                    "x",
                    "Remove the reminder",
                    false,
                    ButtonSize::Sm,
                    move |s: &mut S| s.booking_flow_mut().editor_remove_reminder(minutes),
                )),
        );
    }
    let mut add_row = row()
        .key("booking-editor-reminder-options")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap();
    for minutes in options {
        let label = flow.editor_before_label(minutes);
        add_row = add_row.child(primitives::button::<S>(
            p,
            format!("+ {label}"),
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            move |s: &mut S| s.booking_flow_mut().editor_add_reminder(minutes),
        ));
    }
    body = body
        .child(add_row)
        .child(primitives::separator(p))
        .child(toggle_switch::<S>(
            p,
            scale,
            "booking-host-reminders",
            "Remind me too",
            "The same reminders go to you by email.",
            host_on,
            move |s: &mut S| s.booking_flow_mut().editor_toggle_host_reminders(!host_on),
        ))
        .child(toggle_switch::<S>(
            p,
            scale,
            "booking-notify-host",
            "Email me about each booking",
            "Send a message when someone books or asks.",
            notify_host,
            move |s: &mut S| s.booking_flow_mut().editor_set_notify_host(!notify_host),
        ))
        .child(editor_section(p, scale, "Email texts"))
        .child(hint_text(
            p,
            scale,
            "Empty fields use Mailbox's text. You can use {invitee_name}, {event_time} and {location}.",
            false,
        ))
        .child(area_field::<S>(
            p,
            scale,
            "booking-email-confirmation",
            "Confirmation",
            &editor.confirmation_email_input,
            "The confirmation email text",
            editor_confirmation_email_edit::<S>,
            |s: &mut S| s.booking_flow_mut().apply_editor_email_input("confirmation"),
        ))
        .child(area_field::<S>(
            p,
            scale,
            "booking-email-reminder",
            "Reminder",
            &editor.reminder_email_input,
            "The reminder email text",
            editor_reminder_email_edit::<S>,
            |s: &mut S| s.booking_flow_mut().apply_editor_email_input("reminder"),
        ))
        .child(area_field::<S>(
            p,
            scale,
            "booking-email-cancel",
            "Cancel",
            &editor.cancel_email_input,
            "The cancel email text",
            editor_cancel_email_edit::<S>,
            |s: &mut S| s.booking_flow_mut().apply_editor_email_input("cancel"),
        ));
    body
}

fn editor_advanced<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let Some(editor) = flow.editor.as_ref() else {
        return col();
    };
    let row_data = flow.editor_row();
    let secret = row_data.as_ref().map(|row| row.secret).unwrap_or(false);
    let requires_approval = row_data
        .as_ref()
        .map(|row| row.requires_approval)
        .unwrap_or(false);
    let invitee_change = row_data
        .as_ref()
        .map(|row| row.allow_invitee_cancel && row.allow_invitee_reschedule)
        .unwrap_or(true);
    let redirect_url = flow.editor_redirect_url();
    let has_redirect = redirect_url.is_some();
    let mut body = col()
        .key("booking-editor-advanced")
        .w_full()
        .padding(metrics::space::S4)
        .gap(metrics::space::S3);
    body = body
        .child(toggle_switch::<S>(
            p,
            scale,
            "booking-advanced-secret",
            "Link only",
            "Not on your page. Only people with the link can book it.",
            secret,
            move |s: &mut S| s.booking_flow_mut().editor_set_secret(!secret),
        ))
        .child(toggle_switch::<S>(
            p,
            scale,
            "booking-advanced-approval",
            "Ask me before each booking",
            "A booking waits for your OK. You get a notification and an email.",
            requires_approval,
            move |s: &mut S| {
                s.booking_flow_mut().editor_set_requires_approval(!requires_approval);
            },
        ))
        .child(toggle_switch::<S>(
            p,
            scale,
            "booking-advanced-invitee-change",
            "People can cancel or move it",
            "Not within 24 hours of the start.",
            invitee_change,
            move |s: &mut S| {
                s.booking_flow_mut().editor_set_allow_invitee_change(!invitee_change);
            },
        ))
        .child(editor_section(p, scale, "After booking"));
    let mut after_row = row()
        .key("booking-editor-after-booking")
        .w_full()
        .gap(metrics::space::S1)
        .flex_wrap();
    after_row = after_row.child(
        primitives::button::<S>(
            p,
            "Show a confirmation",
            if !has_redirect {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Sm,
            |s: &mut S| s.booking_flow_mut().editor_set_redirect_url(None),
        )
        .role("radio")
        .checked(!has_redirect),
    );
    after_row = after_row.child(
        primitives::button::<S>(
            p,
            "Go to a link",
            if has_redirect {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Sm,
            |s: &mut S| s.booking_flow_mut().editor_set_redirect_url(Some("https://")),
        )
        .role("radio")
        .checked(has_redirect),
    );
    body = body
        .child(after_row)
        .child(
            editor_field::<S>(
                p,
                scale,
                "booking-editor-redirect-url",
                "Link",
                &editor.redirect_input,
                "https://example.com/thanks",
                false,
                editor_redirect_edit::<S>,
                |s: &mut S| s.booking_flow_mut().apply_editor_redirect_input(),
            )
            .hidden(!has_redirect),
        )
        .child(area_field::<S>(
            p,
            scale,
            "booking-editor-confirmation-note",
            "Note on the confirmation",
            &editor.confirmation_note_input,
            "For example: I will send an agenda the day before.",
            editor_confirmation_note_edit::<S>,
            |s: &mut S| s.booking_flow_mut().apply_editor_confirmation_note_input(),
        ));
    if editor.saved {
        let title = editor.title_input.text.clone();
        let mut danger_row = row()
            .key("booking-editor-danger")
            .w_full()
            .gap(metrics::space::S2)
            .center_y();
        danger_row = danger_row.child(
            text(format!("Delete {title}"))
                .font(typography::style("text-row", scale))
                .color(p.fg_muted())
                .grow(1.0),
        );
        danger_row = danger_row.child(primitives::button::<S>(
            p,
            "Delete event type",
            ButtonVariant::Danger,
            ButtonSize::Sm,
            |s: &mut S| {
                s.booking_flow_mut().editor_delete();
            },
        ));
        body = body
            .child(primitives::separator(p))
            .child(danger_row);
    }
    body
}

fn editor_footer<S: BookingFlowHost + 'static>(
    flow: &BookingFlowState,
    p: &Palette,
    scale: f32,
) -> El {
    let status = flow.editor_status_label();
    let dirty = flow.editor_dirty();
    let has_error = flow
        .editor
        .as_ref()
        .is_some_and(|editor| !editor.slug_error.is_empty());
    let save_enabled = dirty && !has_error;
    let mut bar = row()
        .key("booking-editor-footer")
        .w_full()
        .h(metrics::size::BOTTOM_BAR)
        .px(metrics::space::S4)
        .gap(metrics::space::S2)
        .center_y()
        .fill(p.surface())
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line());
    if status.is_empty() {
        bar = bar.child(spacer());
    } else {
        bar = bar.child(
            text(status)
                .font(typography::style("text-caption", scale))
                .color(if has_error { p.danger() } else { p.fg_subtle() })
                .wrap()
                .grow(1.0),
        );
    }
    let show_unsaved = dirty || has_error;
    if show_unsaved {
        bar = bar.child(primitives::button::<S>(
            p,
            "Discard",
            ButtonVariant::Ghost,
            ButtonSize::Sm,
            |s: &mut S| s.booking_flow_mut().editor_discard(),
        ));
    }
    bar = bar
        .child(primitives::button::<S>(
            p,
            "Close",
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            |s: &mut S| {
                if s.booking_flow().editor.is_some() && !s.booking_flow().editor_dirty() {
                    s.booking_flow_mut().close_editor();
                } else {
                    s.booking_flow_mut().editor_discard();
                    s.booking_flow_mut().close_editor();
                }
            },
        ))
        .child(
            primitives::button::<S>(p, "Save", ButtonVariant::Primary, ButtonSize::Md, |s: &mut S| {
                s.booking_flow_mut().editor_save();
            })
            .disabled(!save_enabled)
            .opacity(if save_enabled { 1.0 } else { 0.5 })
            .description(if has_error {
                "Change the link first".to_string()
            } else if !dirty {
                "No changes to save".to_string()
            } else {
                "Save event type".to_string()
            }),
        );
    bar
}
