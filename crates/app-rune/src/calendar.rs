//! Calendar and Booking demo screen for the Rune app.
//!
//! This module is self-contained and side-effect free: it owns demo events, demo bookings,
//! draft state, booking decisions and the view elements. No Qt, no network, no store.
//!
//! Integration steps:
//! 1. Add `mod calendar;` to `crates/app-rune/src/main.rs`.
//! 2. Store a `calendar::CalendarState` in the app state and start with `CalendarState::demo()`.
//! 3. Implement `calendar::CalendarHost` for the app state: return that field from `calendar`
//!    and `calendar_mut`.
//! 4. From the screen switch or shell view call
//!    `calendar::view(s, calendar::CalendarContext::new(s.palette().clone(), s.text_scale))`.
//!    The module reads the palette from the context, so dark, light, islands and inverted layouts
//!    all work through the existing `Palette`.
//! 5. Optional: set `s.calendar_mut().today` and `first_day` from the system locale, and expose
//!    mode buttons on the app rail by calling `s.calendar_mut().set_mode(CalendarMode::Month)`.
//!
//! Keyboard map (root `on_key`, ignored while a text field keeps focus): arrows move the selected
//! day or booking, Home/End select the week ends, PageUp/PageDown move the month or week, `t`
//! goes to today, `1`/`2`/`3` switch Month/Week/Bookings, `n` starts a quick create, Enter edits
//! the selected event or creates one, Escape closes the editor or clears the event selection.

mod bookings;
mod service;
mod side;
mod state;
mod types;
mod util;
mod view;
#[cfg(test)]
mod tests;

/// Applies a pending Today scroll request to the transaction through the shared scroll path.
pub fn apply_pending_scroll(cal: &mut CalendarState, tx: &mut rune::Tx) {
    if let Some((key, at)) = cal.take_scroll_to_now() {
        tx.scroll_key_to(key, at);
    }
}

/// Runs a calendar keymap action. `tx` is present on live key presses so Today scrolls the
/// week/day viewport to the now line.
pub fn apply_action(cal: &mut CalendarState, action: &str, tx: Option<&mut rune::Tx>) -> bool {
    match action {
        "calendar.newEvent" => {
            let day = cal.selected_day;
            cal.open_quick_create(day);
        }
        "calendar.today" => {
            cal.go_today();
            if let Some(tx) = tx {
                apply_pending_scroll(cal, tx);
            }
        }
        "calendar.dayView" => cal.set_mode(CalendarMode::Day),
        "calendar.weekView" => cal.set_mode(CalendarMode::Week),
        "calendar.monthView" => cal.set_mode(CalendarMode::Month),
        "calendar.editEvent" => {
            if let Some(id) = cal.selected_event.clone() {
                cal.open_editor(&id);
            }
        }
        _ => return false,
    }
    true
}

pub use state::local_today;
pub use types::*;
pub use view::view;
