//! Settings: day start, idle lock and timezone; the service's report schedule and MQTT.

use cursive::Cursive;
use cursive::View;
use cursive::traits::{Nameable, Resizable};
use cursive::utils::markup::StyledString;
use cursive::views::{Button, DummyView, EditView, LinearLayout, ListView, TextView};
use gamekid_admin_api::{PlaySettings, Settings, format};
use gamekid_admin_client::Client;
use gamekid_core::{DayStart, MAX_CAP_MIN};

use super::badge::{coloured, muted};
use super::theme::WARN;
use super::{Layout, field, form_error, form_request, panel, request, set_form_error};

const DAY_START: &str = "settings-day-start";
const IDLE_LOCK: &str = "settings-idle-lock";
const TIMEZONE: &str = "settings-timezone";
const REPORT_AT: &str = "settings-report-at";
const MQTT: &str = "settings-mqtt";
const UNSAVED: &str = "settings-unsaved";

/// The hints after the fields show in the wide layout only.
pub fn view(layout: Layout) -> impl View + use<> {
    let row = |name: &str, width: usize, hint: &str| {
        let mut row = LinearLayout::horizontal().child(
            field()
                .on_edit(|siv, _, _| show_unsaved(siv))
                .with_name(name)
                .fixed_width(width),
        );
        if layout == Layout::Wide {
            row.add_child(TextView::new(muted(format!("   {hint}"))));
        }
        row
    };
    let rules = ListView::new()
        .child(
            "Day start (HH:MM)",
            row(
                DAY_START,
                7,
                "A play day starts at this time. Daily limits count from it.",
            ),
        )
        .child(
            "Idle lock (min)",
            row(
                IDLE_LOCK,
                7,
                "A console locks after this long without input.",
            ),
        )
        .child(
            "Timezone (IANA)",
            row(
                TIMEZONE,
                24,
                "For the day start and all times on this screen.",
            ),
        );
    let buttons = LinearLayout::horizontal()
        .child(Button::new("Save", save))
        .child(DummyView)
        .child(Button::new("Reload", reload))
        .child(TextView::new("").with_name(UNSAVED));
    let service = ListView::new()
        .child("Weekly report", TextView::new("").with_name(REPORT_AT))
        .child("Report notifications", TextView::new("").with_name(MQTT));
    LinearLayout::vertical()
        .child(panel(
            "Play rules",
            LinearLayout::vertical()
                .child(rules)
                .child(DummyView)
                .child(buttons)
                .child(form_error()),
        ))
        .child(panel("Set by the service (read only)", service))
}

pub fn reload(siv: &mut Cursive) {
    request(siv, Client::settings, draw);
}

fn draw(siv: &mut Cursive, settings: Settings) {
    let set = |siv: &mut Cursive, name: &str, text: String| {
        siv.call_on_name(name, |view: &mut EditView| {
            // The callback of `on_edit` would mark the settings as changed: drop it.
            drop(view.set_content(text));
        });
    };
    set(siv, DAY_START, settings.play.day_start.to_string());
    set(siv, IDLE_LOCK, settings.play.idle_lock_min.to_string());
    set(siv, TIMEZONE, settings.play.timezone);
    let mut report_at = StyledString::plain(format::report_schedule(&settings.report_at));
    report_at.append(muted(" (GAMEKID_REPORT_AT)"));
    siv.call_on_name(REPORT_AT, |view: &mut TextView| view.set_content(report_at));
    let mqtt = if settings.is_mqtt_enabled {
        StyledString::plain("sent over MQTT (Home Assistant)")
    } else {
        let mut text = StyledString::plain("off: no MQTT broker");
        text.append(muted(" (GAMEKID_MQTT_HOST)"));
        text
    };
    siv.call_on_name(MQTT, |view: &mut TextView| view.set_content(mqtt));
    set_unsaved(siv, StyledString::new());
    super::clear_form_error(siv);
}

fn show_unsaved(siv: &mut Cursive) {
    set_unsaved(siv, coloured("     ◐ unsaved changes", WARN));
}

fn set_unsaved(siv: &mut Cursive, text: StyledString) {
    siv.call_on_name(UNSAVED, |view: &mut TextView| view.set_content(text));
}

fn text(siv: &mut Cursive, name: &str) -> String {
    siv.call_on_name(name, |view: &mut EditView| {
        view.get_content().trim().to_owned()
    })
    .unwrap_or_default()
}

fn save(siv: &mut Cursive) {
    let Ok(day_start) = text(siv, DAY_START).parse::<DayStart>() else {
        set_form_error(siv, "The day start must be HH:MM (24-hour clock).");
        return;
    };
    let Some(idle_lock_min) = text(siv, IDLE_LOCK)
        .parse::<u32>()
        .ok()
        .filter(|minutes| (1..=MAX_CAP_MIN).contains(minutes))
    else {
        set_form_error(
            siv,
            &format!("The idle lock must be a whole number of minutes from 1 to {MAX_CAP_MIN}."),
        );
        return;
    };
    let settings = PlaySettings {
        day_start,
        idle_lock_min,
        timezone: text(siv, TIMEZONE),
    };
    super::clear_form_error(siv);
    form_request(
        siv,
        move |client| client.update_settings(&settings),
        |siv, ()| {
            set_unsaved(siv, StyledString::new());
            super::refresh(siv);
            super::notify(siv, "Settings saved.");
        },
    );
}
