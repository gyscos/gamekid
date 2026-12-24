//! A player's details and actions, the player form, cartridges, and the wait for the next new
//! cartridge that a console reads.

use cursive::Cursive;
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::views::{
    DummyView, EditView, LinearLayout, ListView, RadioButton, RadioGroup, SelectView, TextView,
};
use gamekid_admin_api::{
    Dashboard, FirstCartridge, HistoryDay, NewPlayer, PlayerFields, PlayerState, SeenCartridge,
    WaitState, format, normalize_uid,
};
use gamekid_admin_client::{Client, HistoryQuery};
use gamekid_core::{CapKind, Caps, CartridgeUid, MAX_CAP_MIN, PlayerId};
use jiff::civil::Date;
use jiff::tz::TimeZone;

use super::badge::{self, coloured, muted};
use super::dashboard::{countdown, play_days, replace_items};
use super::theme::{ACCENT, ALERT, LIVE, OK, WARN};
use super::{
    Layout, Tone, Yes, add_dialog, confirm, dialog, edit, field, form_error, form_request, games,
    heading, popup, request, set_form_error,
};

const INFO: &str = "player-info";
const LIMITS: &str = "player-limits";
const CARTRIDGES: &str = "player-cartridges";
const CARTRIDGES_NOTE: &str = "player-cartridges-note";
const DAYS: &str = "player-days";
const SESSIONS: &str = "player-sessions";
const WAIT: &str = "player-wait";
const WAIT_COUNTDOWN: &str = "wait-countdown";
const WAIT_METER: &str = "wait-meter";
const FORM_NAME: &str = "form-name";
const FORM_COLOUR: &str = "form-colour";
const FORM_OTHER: &str = "form-other";
const FORM_SWATCH: &str = "form-swatch";
const FORM_UID: &str = "form-uid";
const FORM_GAMES: &str = "form-games";
/// Days of play on a player's details.
const DETAIL_HISTORY_DAYS: u32 = 7;
/// Ticks between polls of a watched wait.
const WAIT_POLL_TICKS: u64 = 2;
const NEW_PLAYER_COLOUR: [u8; 3] = [150, 92, 200];
const NEW_PLAYER_CAPS: Caps = Caps {
    session_min: 30,
    daily_min: 60,
    wait_min: 30,
};
/// The colours that the player form offers.
const PRESET_COLOURS: [[u8; 3]; 7] = [
    [231, 76, 60],
    [243, 156, 18],
    [241, 196, 15],
    [46, 204, 113],
    [52, 152, 219],
    [150, 92, 200],
    [236, 112, 177],
];
/// Width of the meter of today's play on the details.
const TODAY_METER_CELLS: usize = 24;
/// Width of the day bars on the details.
const DAY_METER_CELLS: usize = 20;
/// Width of the wait's meter.
const WAIT_METER_CELLS: usize = 56;
/// Width of the left column of the details in the wide layout.
const DETAIL_LEFT_COLS: usize = 42;

/// The player whose details are open.
pub struct Detail {
    pub player_id: PlayerId,
}

/// The wait that the wait dialog shows.
pub struct Watch {
    pub player_id: PlayerId,
    pub name: String,
    /// When the wait started (service clock).
    pub since: f64,
    /// Service clock.
    pub until: f64,
    pub is_polling: bool,
}

fn player(siv: &mut Cursive, id: &PlayerId) -> Option<PlayerState> {
    super::dashboard(siv).and_then(|dashboard| dashboard.player(id).cloned())
}

/// The swatch and the name.
fn title(state: &PlayerState) -> StyledString {
    let mut title = badge::swatch(state.player.colour);
    title.append_plain(format!(" {}", state.player.name));
    title
}

// --- Details ---

/// Opens the player's details.
pub fn show(siv: &mut Cursive, id: PlayerId) {
    let Some(state) = player(siv, &id) else {
        return;
    };
    let layout = super::layout(siv);
    let cartridges = SelectView::<CartridgeUid>::new()
        .on_submit(|siv, uid: &CartridgeUid| take_away(siv, uid.clone()))
        .with_name(CARTRIDGES);
    let left = LinearLayout::vertical()
        .child(heading("Today"))
        .child(TextView::new("").with_name(INFO))
        .child(TextView::new("").with_name(WAIT))
        .child(DummyView)
        .child(heading("Limits"))
        .child(TextView::new("").with_name(LIMITS))
        .child(DummyView)
        .child(heading("Cartridges"))
        .child(cartridges)
        .child(TextView::new("").with_name(CARTRIDGES_NOTE));
    let right = LinearLayout::vertical()
        .child(TextView::new("loading…").with_name(DAYS))
        .child(DummyView)
        .child(heading("Today's sessions"))
        .child(TextView::new("").with_name(SESSIONS));
    let content = match layout {
        Layout::Wide => LinearLayout::horizontal()
            .child(left.fixed_width(DETAIL_LEFT_COLS))
            .child(DummyView.fixed_width(2))
            .child(right.min_width(50))
            .min_width(DETAIL_LEFT_COLS + 52),
        Layout::Narrow => LinearLayout::vertical()
            .child(left)
            .child(DummyView)
            .child(right)
            .min_width(64),
    };
    let (edit_id, cartridge_id, games_id) = (id.clone(), id.clone(), id.clone());
    let (reset_id, remove_id) = (id.clone(), id.clone());
    let dialog = dialog(content.scrollable())
        .title(title(&state))
        .button("Edit", move |siv| {
            show_form(siv, FormKind::Edit(edit_id.clone()));
        })
        .button("Cartridge…", move |siv| {
            choose_cartridge(siv, cartridge_id.clone());
        })
        .button("Games…", move |siv| {
            if let Some(state) = player(siv, &games_id) {
                games::show_player(siv, &state.player);
            }
        })
        .button("Reset day", move |siv| reset_day(siv, reset_id.clone()))
        .button(coloured("Remove", ALERT), move |siv| {
            remove(siv, remove_id.clone());
        })
        .button("Close", close_detail);
    if let Some(session) = super::session(siv) {
        session.detail = Some(Detail {
            player_id: id.clone(),
        });
    }
    add_dialog(siv, dialog);
    update(siv);
    load_history(siv, id);
}

fn close_detail(siv: &mut Cursive) {
    super::close_layer(siv, INFO);
    if let Some(session) = super::session(siv) {
        session.detail = None;
    }
}

/// Redraws the open details from the latest dashboard.
pub fn update(siv: &mut Cursive) {
    let Some(id) = super::session(siv)
        .and_then(|session| session.detail.as_ref())
        .map(|detail| detail.player_id.clone())
    else {
        return;
    };
    if siv.find_name::<TextView>(INFO).is_none() {
        // Closed with Esc.
        if let Some(session) = super::session(siv) {
            session.detail = None;
        }
        return;
    }
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let tz = super::timezone(siv);
    let layout = super::layout(siv);
    let Some(state) = dashboard.player(&id) else {
        siv.call_on_name(INFO, |view: &mut TextView| {
            view.set_content(coloured("▲ This player was removed.", ALERT));
        });
        return;
    };
    let info = today_text(state, dashboard.now, &tz);
    siv.call_on_name(INFO, |view: &mut TextView| view.set_content(info));
    let limits = limits_text(state.player.caps, layout);
    siv.call_on_name(LIMITS, |view: &mut TextView| view.set_content(limits));
    let cartridges = state
        .player
        .cartridges
        .iter()
        .map(|uid| (StyledString::plain(uid.as_str()), uid.clone()))
        .collect();
    siv.call_on_name(CARTRIDGES, |select: &mut SelectView<CartridgeUid>| {
        replace_items(select, cartridges, PartialEq::eq);
    });
    let note = if state.player.cartridges.is_empty() {
        coloured("▲ None: Cartridge… gives one.", ALERT)
    } else {
        muted("Enter: take it away")
    };
    siv.call_on_name(CARTRIDGES_NOTE, |view: &mut TextView| {
        view.set_content(note);
    });
    draw_wait(siv);
}

/// The meter of today's play, the standing, the session and the last reset.
fn today_text(state: &PlayerState, now: f64, tz: &TimeZone) -> StyledString {
    let standing = &state.standing;
    let minutes = |seconds: f64| (seconds / 60.0).floor() as u64;
    let mut text = StyledString::new();
    match state.player.caps {
        Some(caps) => {
            text.append(badge::day_meter(state, TODAY_METER_CELLS));
            text.append_plain(format!(
                "  {} of {} min\n",
                minutes(standing.today_s),
                caps.daily_min
            ));
        }
        None => text.append_plain(format!("{} played\n", format::duration(standing.today_s))),
    }
    text.append(badge::standing(state, now, tz));
    if let Some(caps) = state.player.caps {
        text.append(muted(format!(
            "\nsession {} of {} min",
            minutes(standing.session_s),
            caps.session_min
        )));
    }
    if let Some(reset_at) = state.player.reset_at {
        text.append(muted(format!(
            "\nday last reset {}",
            format::moment(reset_at, now, tz)
        )));
    }
    text
}

fn limits_text(caps: Option<Caps>, layout: Layout) -> StyledString {
    let Some(caps) = caps else {
        return coloured("∞ unlimited", super::theme::UNLIMITED);
    };
    match layout {
        Layout::Wide => StyledString::plain(format!(
            "{} min per session\n{} min per day\n{} min wait between sessions",
            caps.session_min, caps.daily_min, caps.wait_min
        )),
        Layout::Narrow => StyledString::plain(format::caps(Some(caps))),
    }
}

/// The wait line of the details, with its countdown.
fn draw_wait(siv: &mut Cursive) {
    let Some(id) = super::session(siv)
        .and_then(|session| session.detail.as_ref())
        .map(|detail| detail.player_id.clone())
    else {
        return;
    };
    let now = super::service_now(siv);
    let wait = super::dashboard(siv).and_then(|dashboard| dashboard.wait);
    let text = match wait {
        Some(WaitState::Waiting {
            player_id, until, ..
        }) if player_id == id && until > now => coloured(
            format!("◐ waiting for a new cartridge · {}", countdown(until - now)),
            WARN,
        ),
        _ => StyledString::new(),
    };
    siv.call_on_name(WAIT, |view: &mut TextView| view.set_content(text));
}

fn load_history(siv: &mut Cursive, id: PlayerId) {
    let query = HistoryQuery {
        days: DETAIL_HISTORY_DAYS,
        player: Some(id.clone()),
    };
    request(
        siv,
        move |client| client.history(&query),
        move |siv, history| {
            let Some(dashboard) = super::dashboard(siv) else {
                return;
            };
            let Some(today) = play_days(&dashboard).map(|days| days.day_of(dashboard.now)) else {
                return;
            };
            let tz = super::timezone(siv);
            let daily_s = dashboard
                .player(&id)
                .and_then(|state| state.player.caps)
                .map(|caps| f64::from(caps.daily_min) * 60.0);
            let days = days_text(&history.days, today, daily_s);
            let sessions = sessions_text(&history.days, today, &tz);
            siv.call_on_name(DAYS, |view: &mut TextView| view.set_content(days));
            siv.call_on_name(SESSIONS, |view: &mut TextView| view.set_content(sessions));
        },
    );
}

/// A bar per day for the last [`DETAIL_HISTORY_DAYS`] days, latest first: against `daily_s`
/// (the daily limit), or against the longest day for an unlimited player.
fn days_text(days: &[HistoryDay], today: Date, daily_s: Option<f64>) -> StyledString {
    let longest_s = days.iter().map(|day| day.played_s).fold(0.0, f64::max);
    let (full_s, scale) = match daily_s {
        Some(daily_s) => (daily_s, format!("share of the {} min", daily_s / 60.0)),
        None => (longest_s, "against the longest day".to_owned()),
    };
    let mut text = badge::bold(format!("Last {DETAIL_HISTORY_DAYS} days"));
    text.append(muted(format!(" (bar: {scale})")));
    let mut date = today;
    for _ in 0..DETAIL_HISTORY_DAYS {
        let played_s = days
            .iter()
            .find(|day| day.day == date)
            .map_or(0.0, |day| day.played_s);
        let fraction = if full_s > 0.0 { played_s / full_s } else { 0.0 };
        text.append(muted(format!("\n{}  ", date.strftime("%a %d"))));
        text.append(badge::meter(fraction, DAY_METER_CELLS, ACCENT));
        if played_s > 0.0 {
            text.append_plain(format!("  {}", format::duration(played_s)));
        }
        match date.yesterday() {
            Ok(yesterday) => date = yesterday,
            Err(_) => break,
        }
    }
    text
}

/// Today's plays, latest first.
fn sessions_text(days: &[HistoryDay], today: Date, tz: &TimeZone) -> StyledString {
    let Some(day) = days.iter().find(|day| day.day == today) else {
        return muted("No play today.");
    };
    let mut text = StyledString::new();
    for (index, play) in day.plays.iter().enumerate() {
        if index > 0 {
            text.append_plain("\n");
        }
        text.append(muted(format!(
            "{}–{}  ",
            format::clock(play.play.start, tz),
            format::clock(play.play.end, tz)
        )));
        text.append(badge::bold(format!(
            "{:>7}",
            format::duration(play.play.played_s)
        )));
        text.append_plain(format!("  {}", play.play.game.name));
        text.append(muted(format!("  {}", play.console)));
        if play.play.is_open {
            text.append_styled(" ▶", LIVE);
        }
    }
    text
}

fn reset_day(siv: &mut Cursive, id: PlayerId) {
    let Some(state) = player(siv, &id) else {
        return;
    };
    let name = &state.player.name;
    let played = format::duration(state.standing.today_s);
    let question = match state.player.caps {
        Some(caps) => format!(
            "{name}'s play until now no longer counts today: {played} played, so {} min are \
             free again.",
            caps.daily_min
        ),
        None => format!("{name}'s play until now no longer counts today: {played} played."),
    };
    confirm(
        siv,
        format!("Reset {name}'s day?"),
        question,
        Yes::new("Reset day", Tone::Normal),
        move |siv| {
            let id = id.clone();
            edit(
                siv,
                move |client| client.reset_day(&id),
                "Day reset: earlier play is forgiven.",
            );
        },
    );
}

fn remove(siv: &mut Cursive, id: PlayerId) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let name = dashboard
        .player(&id)
        .map(|state| state.player.name.clone())
        .unwrap_or_default();
    let mut question = StyledString::plain(format!(
        "{name} leaves the consoles (their play stays in the history and reports), and their \
         cartridges become free."
    ));
    if dashboard.players.len() == 1 {
        question.append_styled(
            format!(
                "\n\n▲ {name} is the last player: once removed, the consoles are open to \
                 everyone, with no time limits and no play recorded."
            ),
            ALERT,
        );
    }
    confirm(
        siv,
        format!("Remove {name}?"),
        question,
        Yes::new("Remove", Tone::Destructive),
        move |siv| {
            let id = id.clone();
            request(
                siv,
                move |client| client.remove_player(&id),
                |siv, ()| {
                    close_detail(siv);
                    super::refresh(siv);
                    super::notify(siv, "Player removed.");
                },
            );
        },
    );
}

// --- Cartridges ---

/// The ways to give a cartridge to a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CartridgeAction {
    /// One that a console read and that nobody has.
    GiveSeen,
    WaitForNext,
    TypeUid,
}

/// Asks how to give a cartridge to the player.
fn choose_cartridge(siv: &mut Cursive, id: PlayerId) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let seen = match dashboard.unknown_cartridges.as_slice() {
        [] => muted(" (none read yet)"),
        [seen] => muted(format!(
            " ({}, read by {} {})",
            seen.uid,
            seen.console,
            format::ago(dashboard.now - seen.seen_at)
        )),
        all => muted(format!(" ({} read)", all.len())),
    };
    let mut give = StyledString::plain("Give an unknown cartridge");
    give.append(seen);
    let select = SelectView::new()
        .item(give, CartridgeAction::GiveSeen)
        .item(
            "Wait for the next new cartridge",
            CartridgeAction::WaitForNext,
        )
        .item("Type a UID", CartridgeAction::TypeUid)
        .on_submit(move |siv, action: &CartridgeAction| {
            siv.pop_layer();
            let id = id.clone();
            match action {
                CartridgeAction::GiveSeen => give_to(siv, id),
                CartridgeAction::WaitForNext => start_wait(siv, id),
                CartridgeAction::TypeUid => add_uid(siv, id),
            }
        });
    add_dialog(
        siv,
        dialog(select)
            .title("Give a cartridge")
            .dismiss_button("Cancel"),
    );
}

fn take_away(siv: &mut Cursive, uid: CartridgeUid) {
    confirm(
        siv,
        format!("Take cartridge {uid} away?"),
        "It will unlock nothing until given again.",
        Yes::new("Take away", Tone::Destructive),
        move |siv| {
            let uid = uid.clone();
            edit(
                siv,
                move |client| client.unassign_cartridge(&uid),
                "Cartridge taken away.",
            );
        },
    );
}

/// Asks for a UID to give to the player.
fn add_uid(siv: &mut Cursive, id: PlayerId) {
    let submit = move |siv: &mut Cursive| {
        let text = field_text(siv, FORM_UID);
        let uid = normalize_uid(&text);
        if !uid.is_well_formed() {
            set_form_error(siv, "A cartridge UID is hex digits, like 04a1b2c3d4e5f6.");
            return;
        }
        let id = id.clone();
        form_request(
            siv,
            move |client| client.assign_cartridge(&uid, &id),
            |siv, ()| {
                super::close_layer(siv, FORM_UID);
                super::refresh(siv);
                super::notify(siv, "Cartridge added.");
            },
        );
    };
    let submit_on_enter = submit.clone();
    let uid_field = field()
        .on_submit(move |siv, _| submit_on_enter(siv))
        .with_name(FORM_UID)
        .fixed_width(24);
    let content = LinearLayout::vertical()
        .child(TextView::new(
            "Cartridge UID (hex; \":\" and spaces are ignored):",
        ))
        .child(uid_field)
        .child(DummyView)
        .child(form_error());
    let dialog = dialog(content)
        .title("Add a cartridge")
        .dismiss_button("Cancel")
        .button("Add", submit);
    add_dialog(siv, dialog);
}

/// Offers the unknown cartridges that consoles read, to give one to the player.
fn give_to(siv: &mut Cursive, id: PlayerId) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    if dashboard.unknown_cartridges.is_empty() {
        super::notify(
            siv,
            "No console has read an unknown cartridge. Use \"Wait for the next new cartridge\" \
             and put the cartridge in a console.",
        );
        return;
    }
    let mut select = SelectView::<CartridgeUid>::new();
    for seen in &dashboard.unknown_cartridges {
        select.add_item(seen_label(seen, dashboard.now), seen.uid.clone());
    }
    let select = select.on_submit(move |siv, uid: &CartridgeUid| {
        siv.pop_layer();
        let (uid, id) = (uid.clone(), id.clone());
        edit(
            siv,
            move |client| client.assign_cartridge(&uid, &id),
            "Cartridge given.",
        );
    });
    add_dialog(
        siv,
        dialog(select)
            .title("Give an unknown cartridge")
            .dismiss_button("Cancel"),
    );
}

/// "0e0f1a2b  seen 10 min ago on gk3000".
fn seen_label(seen: &SeenCartridge, now: f64) -> StyledString {
    let mut label = badge::bold(seen.uid.as_str());
    label.append(muted(format!(
        "  seen {} on {}",
        format::ago(now - seen.seen_at),
        seen.console
    )));
    label
}

/// Gives an unknown cartridge (from the dashboard) to a player, or to a new one.
pub fn give_seen(siv: &mut Cursive, seen: &SeenCartridge) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let uid = seen.uid.clone();
    let mut select = SelectView::<PlayerId>::new();
    for state in &dashboard.players {
        let mut label = title(state);
        if state.player.cartridges.is_empty() {
            label.append_styled("  ▲ no cartridge", ALERT);
        }
        select.add_item(label, state.player.id.clone());
    }
    let give_uid = uid.clone();
    let select = select.on_submit(move |siv, id: &PlayerId| {
        siv.pop_layer();
        let (uid, id) = (give_uid.clone(), id.clone());
        edit(
            siv,
            move |client| client.assign_cartridge(&uid, &id),
            "Cartridge given.",
        );
    });
    let text = muted(format!(
        "Seen {} on {}. Give it to (Enter):",
        format::ago(dashboard.now - seen.seen_at),
        seen.console
    ));
    let content = LinearLayout::vertical()
        .child(TextView::new(text))
        .child(DummyView)
        .child(select.scrollable());
    let dialog = dialog(content)
        .title(format!("Cartridge {uid}"))
        .button("New player with it", move |siv| {
            siv.pop_layer();
            show_form(siv, FormKind::New(Some(uid.clone())));
        })
        .dismiss_button("Cancel");
    add_dialog(siv, dialog);
}

// --- Form ---

/// What the player form does.
#[derive(Clone)]
pub enum FormKind {
    /// Creates a player; the cartridge choice starts on this unknown cartridge, if any.
    New(Option<CartridgeUid>),
    Edit(PlayerId),
}

/// A new player's cartridge choice.
#[derive(Clone)]
enum Choice {
    Seen(CartridgeUid),
    Next,
    Typed,
    Later,
}

/// Whether a player has time limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limit {
    Limited,
    Unlimited,
}

fn cap_field(kind: CapKind) -> String {
    format!("form-{}", kind.field())
}

pub fn show_form(siv: &mut Cursive, kind: FormKind) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let existing = match &kind {
        FormKind::Edit(id) => dashboard.player(id).map(|state| state.player.clone()),
        FormKind::New(_) => None,
    };
    let (name, colour, caps) = existing.as_ref().map_or(
        (String::new(), NEW_PLAYER_COLOUR, Some(NEW_PLAYER_CAPS)),
        |player| (player.name.clone(), player.colour, player.caps),
    );
    let limit = if caps.is_some() {
        Limit::Limited
    } else {
        Limit::Unlimited
    };
    let mut list = ListView::new().child(
        "Name",
        field().content(name).with_name(FORM_NAME).fixed_width(24),
    );
    add_colour_rows(&mut list, colour);
    list.add_delimiter();
    let limits = add_limit_rows(&mut list, limit, caps.unwrap_or(NEW_PLAYER_CAPS));
    let group: RadioGroup<Choice> = RadioGroup::new();
    if let FormKind::New(preset) = &kind {
        list.add_delimiter();
        add_cartridge_rows(&mut list, &dashboard, preset.as_ref(), group.clone());
        list.add_delimiter();
        list.add_child("Games", games_choice(&dashboard).with_name(FORM_GAMES));
    }
    let content = LinearLayout::vertical()
        .child(list)
        .child(DummyView)
        .child(form_error());
    let (title, action) = match existing {
        Some(player) => (format!("Edit {}", player.name), "Save"),
        None => ("New player".to_owned(), "Add player"),
    };
    let dialog = dialog(content.scrollable())
        .title(title)
        .dismiss_button("Cancel")
        .button(action, move |siv| {
            let limit = *limits.selection();
            save(siv, &kind, limit, &group);
        });
    add_dialog(siv, dialog);
}

/// A row of preset colours, then "other" with the hex field and its preview; `colour` is
/// selected.
fn add_colour_rows(list: &mut ListView, colour: [u8; 3]) {
    let mut group: RadioGroup<Option<[u8; 3]>> =
        RadioGroup::new().on_change(|siv, choice: &Option<[u8; 3]>| {
            // "Other" keeps the hex field as it is.
            let Some(colour) = choice else { return };
            let hex = format::colour_hex(*colour);
            siv.call_on_name(FORM_COLOUR, |view: &mut EditView| view.set_content(hex));
            draw_colour_preview(siv, Some(*colour));
        });
    let mut row = LinearLayout::horizontal();
    for preset in PRESET_COLOURS {
        let button = group.button(Some(preset), badge::swatch(preset));
        row.add_child(if preset == colour {
            button.selected()
        } else {
            button
        });
        row.add_child(DummyView.fixed_width(2));
    }
    list.add_child("Colour", row);
    let other = group.button(None, "other ");
    let other = if PRESET_COLOURS.contains(&colour) {
        other
    } else {
        other.selected()
    };
    let mut row = LinearLayout::horizontal().child(other.with_name(FORM_OTHER));
    let hex = field()
        .content(format::colour_hex(colour))
        .on_edit(|siv, text, _| {
            siv.call_on_name(FORM_OTHER, |button: &mut RadioButton<Option<[u8; 3]>>| {
                // "Other" has no action on change.
                drop(button.select());
            });
            draw_colour_preview(siv, format::parse_colour(text));
        })
        .with_name(FORM_COLOUR)
        .fixed_width(9);
    row.add_child(hex);
    row.add_child(TextView::new(" "));
    row.add_child(TextView::new(badge::swatch(colour)).with_name(FORM_SWATCH));
    list.add_child("", row);
}

fn draw_colour_preview(siv: &mut Cursive, colour: Option<[u8; 3]>) {
    let preview = colour.map_or_else(|| StyledString::plain("??"), badge::swatch);
    siv.call_on_name(FORM_SWATCH, |view: &mut TextView| view.set_content(preview));
}

/// Limited or unlimited, then the three cap fields with their meaning; the fields are disabled
/// while "Unlimited" is selected. Returns the choice of limited or unlimited.
fn add_limit_rows(list: &mut ListView, limit: Limit, caps: Caps) -> RadioGroup<Limit> {
    let mut group: RadioGroup<Limit> = RadioGroup::new().on_change(|siv, limit: &Limit| {
        for kind in CapKind::ALL {
            siv.call_on_name(&cap_field(kind), |view: &mut EditView| {
                view.set_enabled(*limit == Limit::Limited);
            });
        }
    });
    let limited = group.button(Limit::Limited, "Limited    ");
    let unlimited = group.button(Limit::Unlimited, "Unlimited (a grown-up's cartridge)");
    let (limited, unlimited) = match limit {
        Limit::Limited => (limited.selected(), unlimited),
        Limit::Unlimited => (limited, unlimited.selected()),
    };
    list.add_child(
        "Limits",
        LinearLayout::horizontal().child(limited).child(unlimited),
    );
    for (kind, meaning) in [
        (CapKind::Session, " min per session"),
        (CapKind::Daily, " min per day"),
        (
            CapKind::Wait,
            " min wait: a pause this long starts a new session",
        ),
    ] {
        let mut cap = field().content(caps.get(kind).to_string());
        cap.set_enabled(limit == Limit::Limited);
        list.add_child(
            "",
            LinearLayout::horizontal()
                .child(cap.with_name(cap_field(kind)).fixed_width(6))
                .child(TextView::new(muted(meaning))),
        );
    }
    group
}

/// A new player's cartridge choices, `preset` selected (else "the next new cartridge").
fn add_cartridge_rows(
    list: &mut ListView,
    dashboard: &Dashboard,
    preset: Option<&CartridgeUid>,
    mut group: RadioGroup<Choice>,
) {
    let mut label = "Cartridge";
    let mut add = |list: &mut ListView, view: LinearLayout| {
        list.add_child(label, view);
        label = "";
    };
    for seen in &dashboard.unknown_cartridges {
        let text = format!(
            "Unknown cartridge {} (seen {} on {})",
            seen.uid,
            format::ago(dashboard.now - seen.seen_at),
            seen.console
        );
        let button = group.button(Choice::Seen(seen.uid.clone()), text);
        let button = if preset == Some(&seen.uid) {
            button.selected()
        } else {
            button
        };
        add(list, LinearLayout::horizontal().child(button));
    }
    let next = group.button(Choice::Next, "The next new cartridge that a console reads");
    let next = if preset.is_none() {
        next.selected()
    } else {
        next
    };
    add(list, LinearLayout::horizontal().child(next));
    let is_typed = preset.is_some_and(|uid| {
        !dashboard
            .unknown_cartridges
            .iter()
            .any(|seen| &seen.uid == uid)
    });
    let typed = group.button(Choice::Typed, "This UID: ");
    let typed_uid = preset
        .filter(|_| is_typed)
        .map(ToString::to_string)
        .unwrap_or_default();
    add(
        list,
        LinearLayout::horizontal()
            .child(if is_typed { typed.selected() } else { typed })
            .child(
                field()
                    .content(typed_uid)
                    .with_name(FORM_UID)
                    .fixed_width(20),
            ),
    );
    add(
        list,
        LinearLayout::horizontal().child(group.button(Choice::Later, "No cartridge for now")),
    );
}

/// Which games a new player gets: those for everyone, or also those of another player.
fn games_choice(dashboard: &Dashboard) -> SelectView<Option<PlayerId>> {
    let mut choice = popup();
    choice.add_item("Those for everyone", None);
    for state in &dashboard.players {
        let player = &state.player;
        choice.add_item(format!("The same as {}", player.name), Some(player.id.clone()));
    }
    choice
}

fn field_text(siv: &mut Cursive, name: &str) -> String {
    siv.call_on_name(name, |view: &mut EditView| view.get_content().to_string())
        .unwrap_or_default()
}

/// The form's fields, or what is wrong with them.
fn form_fields(siv: &mut Cursive, limit: Limit) -> Result<PlayerFields, String> {
    let name = field_text(siv, FORM_NAME).trim().to_owned();
    if name.is_empty() {
        return Err("A player needs a name.".to_owned());
    }
    let colour = format::parse_colour(field_text(siv, FORM_COLOUR).trim())
        .ok_or("The colour is not #rrggbb.")?;
    if limit == Limit::Unlimited {
        return Ok(PlayerFields {
            name,
            colour,
            caps: None,
        });
    }
    let mut caps = NEW_PLAYER_CAPS;
    for kind in CapKind::ALL {
        let text = field_text(siv, &cap_field(kind));
        let minutes = text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|minutes| (1..=MAX_CAP_MIN).contains(minutes))
            .ok_or_else(|| {
                format!(
                    "The {} cap must be a whole number of minutes from 1 to {MAX_CAP_MIN}.",
                    kind.field().trim_end_matches("_min")
                )
            })?;
        caps.set(kind, minutes);
    }
    Ok(PlayerFields {
        name,
        colour,
        caps: Some(caps),
    })
}

fn first_cartridge(
    siv: &mut Cursive,
    group: &RadioGroup<Choice>,
) -> Result<FirstCartridge, String> {
    match &*group.selection() {
        Choice::Seen(uid) => Ok(FirstCartridge::Uid(uid.clone())),
        Choice::Next => Ok(FirstCartridge::Next),
        Choice::Later => Ok(FirstCartridge::Later),
        Choice::Typed => {
            let uid = normalize_uid(&field_text(siv, FORM_UID));
            if uid.is_well_formed() {
                Ok(FirstCartridge::Uid(uid))
            } else {
                Err("Type the cartridge's UID (hex digits).".to_owned())
            }
        }
    }
}

fn save(siv: &mut Cursive, kind: &FormKind, limit: Limit, group: &RadioGroup<Choice>) {
    let fields = match form_fields(siv, limit) {
        Ok(fields) => fields,
        Err(error) => return set_form_error(siv, &error),
    };
    match kind {
        FormKind::Edit(id) => {
            let id = id.clone();
            form_request(
                siv,
                move |client| client.update_player(&id, &fields),
                |siv, ()| {
                    super::close_layer(siv, FORM_NAME);
                    super::refresh(siv);
                },
            );
        }
        FormKind::New(_) => {
            let cartridge = match first_cartridge(siv, group) {
                Ok(cartridge) => cartridge,
                Err(error) => return set_form_error(siv, &error),
            };
            let is_waiting = cartridge == FirstCartridge::Next;
            let games_of = siv
                .call_on_name(FORM_GAMES, |view: &mut SelectView<Option<PlayerId>>| {
                    view.selection()
                })
                .flatten()
                .and_then(|choice| (*choice).clone());
            let name = fields.name.clone();
            let new = NewPlayer { fields, cartridge };
            form_request(
                siv,
                move |client| client.create_player(&new),
                move |siv, id| {
                    super::close_layer(siv, FORM_NAME);
                    super::refresh(siv);
                    if let Some(other) = games_of {
                        games::copy_games(siv, other, id.clone());
                    }
                    if is_waiting {
                        let now = super::service_now(siv);
                        open_wait(siv, id, name, now, now + WAIT_UNKNOWN_UNTIL_S);
                    } else {
                        super::notify(siv, "Player added.");
                    }
                },
            );
        }
    }
}

// --- Waiting for a cartridge ---

/// Shown until the first poll gives the wait's end.
const WAIT_UNKNOWN_UNTIL_S: f64 = 15.0 * 60.0;

fn start_wait(siv: &mut Cursive, id: PlayerId) {
    let name = player(siv, &id)
        .map(|state| state.player.name)
        .unwrap_or_default();
    request(
        siv,
        move |client| client.start_wait(&id),
        move |siv, wait| {
            super::refresh(siv);
            if let WaitState::Waiting {
                player_id,
                since,
                until,
            } = wait
            {
                open_wait(siv, player_id, name, since, until);
            }
        },
    );
}

/// Opens the dialog of the dashboard's wait, if one is on.
pub fn show_wait(siv: &mut Cursive) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let now = super::service_now(siv);
    match &dashboard.wait {
        Some(WaitState::Waiting {
            player_id,
            since,
            until,
        }) if *until > now => {
            let name = dashboard
                .player(player_id)
                .map(|state| state.player.name.clone())
                .unwrap_or_default();
            open_wait(siv, player_id.clone(), name, *since, *until);
        }
        _ => super::notify(siv, "No wait for a cartridge is on."),
    }
}

pub fn stop_wait(siv: &mut Cursive) {
    edit(siv, Client::stop_wait, "Stopped waiting for a cartridge.");
}

fn open_wait(siv: &mut Cursive, player_id: PlayerId, name: String, since: f64, until: f64) {
    let text = format!(
        "Put a new cartridge in the slot of a console that is on.\n\
         It becomes {name}'s as soon as the console reads it."
    );
    let content = LinearLayout::vertical()
        .child(TextView::new(text))
        .child(DummyView)
        .child(TextView::new("").no_wrap().with_name(WAIT_METER))
        .child(TextView::new("").with_name(WAIT_COUNTDOWN));
    let dialog = dialog(content)
        .title(coloured(format!("◐ Waiting for {name}'s cartridge"), WARN))
        .button("Hide", |siv| {
            siv.pop_layer();
        })
        .button("Stop waiting", |siv| {
            siv.pop_layer();
            stop_wait(siv);
        });
    if let Some(session) = super::session(siv) {
        session.watch = Some(Watch {
            player_id,
            name,
            since,
            until,
            is_polling: false,
        });
    }
    add_dialog(siv, dialog);
    draw_countdown(siv);
}

/// The wait's meter, which drains over the wait, and its countdown.
fn draw_countdown(siv: &mut Cursive) {
    let now = super::service_now(siv);
    let tz = super::timezone(siv);
    let Some((since, until)) = super::session(siv)
        .and_then(|session| session.watch.as_ref())
        .map(|watch| (watch.since, watch.until))
    else {
        return;
    };
    let length_s = until - since;
    let fraction = if length_s > 0.0 {
        (until - now) / length_s
    } else {
        0.0
    };
    let meter = badge::meter(fraction, WAIT_METER_CELLS, WARN);
    let mut text = coloured(countdown(until - now), WARN);
    text.append(muted(format!(
        " · the wait ends at {}",
        format::clock(until, &tz)
    )));
    siv.call_on_name(WAIT_METER, |view: &mut TextView| view.set_content(meter));
    siv.call_on_name(WAIT_COUNTDOWN, |view: &mut TextView| view.set_content(text));
}

/// Moves the countdowns; polls the watched wait.
pub fn tick(siv: &mut Cursive, ticks: u64) {
    draw_wait(siv);
    if siv.find_name::<TextView>(WAIT_COUNTDOWN).is_none() {
        // The wait dialog is closed.
        if let Some(session) = super::session(siv) {
            session.watch = None;
        }
        return;
    }
    draw_countdown(siv);
    let Some(watch) = super::session(siv).and_then(|session| session.watch.as_mut()) else {
        return;
    };
    if watch.is_polling || !ticks.is_multiple_of(WAIT_POLL_TICKS) {
        return;
    }
    watch.is_polling = true;
    super::spawn(siv, Client::wait, waited);
}

/// Shows the outcome of a poll of the watched wait.
fn waited(siv: &mut Cursive, outcome: Result<Option<WaitState>, gamekid_admin_client::Error>) {
    let Some(watch) = super::session(siv).and_then(|session| session.watch.as_mut()) else {
        return;
    };
    watch.is_polling = false;
    let name = watch.name.clone();
    let player_id = watch.player_id.clone();
    let wait = match outcome {
        Ok(wait) => wait,
        Err(error) => return super::show_error(siv, &error),
    };
    let ending = match wait {
        Some(WaitState::Waiting {
            since,
            until,
            player_id: waiting,
        }) if waiting == player_id => {
            watch.since = since;
            watch.until = until;
            return;
        }
        Some(WaitState::Done {
            uid,
            player_id: done,
        }) if done == player_id => coloured(format!("● Cartridge {uid} is now {name}'s."), OK),
        Some(WaitState::Expired {
            player_id: expired, ..
        }) if expired == player_id => coloured(
            "▲ No new cartridge was read in time: the wait is over.",
            ALERT,
        ),
        _ => StyledString::plain("The wait was stopped or replaced."),
    };
    super::session(siv).expect("a watch is in a session").watch = None;
    super::close_layer(siv, WAIT_COUNTDOWN);
    super::refresh(siv);
    add_dialog(
        siv,
        dialog(TextView::new(ending))
            .title(format!("{name}'s cartridge"))
            .dismiss_button("OK"),
    );
}
