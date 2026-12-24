//! The dashboard: the wait for a cartridge and the problems, the players, today's timeline, the
//! consoles and the unknown cartridges.

use std::fmt::Write;

use cursive::Cursive;
use cursive::View;
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::views::{
    BoxedView, DummyView, HideableView, LinearLayout, NamedView, SelectView, TextView,
};
use gamekid_admin_api::format::{self, ConsoleState};
use gamekid_admin_api::{Dashboard, HistoryPlay, PlayerState, SeenCartridge, WaitState};
use gamekid_admin_client::HistoryQuery;
use gamekid_core::days::{PlayDays, timestamp};
use gamekid_core::{CartridgeUid, PlayerId};
use jiff::tz::TimeZone;

use super::badge::{self, coloured, fit, muted};
use super::theme::{ALERT, LIVE, WARN};
use super::{Layout, panel, player};

const BANNER: &str = "dashboard-banner";
const BANNER_PANEL: &str = "dashboard-banner-panel";
const BANNER_TEXT: &str = "dashboard-banner-text";
const BANNER_COUNTDOWN: &str = "dashboard-banner-countdown";
const UNKNOWN: &str = "dashboard-unknown";
const UNKNOWN_SECTION: &str = "dashboard-unknown-section";
const PLAYERS: &str = "dashboard-players";
const PLAYERS_HEADER: &str = "dashboard-players-header";
const INSPECTOR: &str = "dashboard-inspector";
const TIMELINE: &str = "dashboard-timeline";
const TIMELINE_PANEL: &str = "dashboard-timeline-panel";
const CONSOLES: &str = "dashboard-consoles";
const NOTE: &str = "dashboard-note";
const NOTE_SECTION: &str = "dashboard-note-section";

/// Width of the right column in the wide layout.
const SIDE_COLS: usize = 40;
/// Dashboard refreshes between two fetches of today's play (5 s each).
pub const TODAY_REFRESHES: u64 = 6;
/// Cells of the timeline: one per [`SLOT_S`].
const SLOTS: usize = 48;
const SLOT_S: f64 = 1800.0;
/// The timeline has an hour label every this many cells.
const LABEL_SLOTS: usize = 4;
/// Width of "37/60 min".
const USE_COLS: usize = 9;

/// The widths of the player rows.
struct Columns {
    name: usize,
    meter: usize,
}

impl Columns {
    /// The name column fits the longest name, within limits that depend on the layout.
    fn new(layout: Layout, dashboard: &Dashboard) -> Self {
        let (max_name, meter) = match layout {
            Layout::Wide => (14, 20),
            Layout::Narrow => (10, 10),
        };
        Self {
            name: name_cols(dashboard, max_name),
            meter,
        }
    }
}

/// The width of the longest player name, from 6 to `max`.
fn name_cols(dashboard: &Dashboard, max: usize) -> usize {
    dashboard
        .players
        .iter()
        .map(|state| state.player.name.chars().count())
        .max()
        .unwrap_or(0)
        .clamp(6, max)
}

pub fn view(layout: Layout) -> impl View + use<> {
    let players = SelectView::<PlayerId>::new()
        .on_submit(|siv, id: &PlayerId| player::show(siv, id.clone()))
        .on_select(|siv, id: &PlayerId| draw_inspector(siv, id))
        .with_name(PLAYERS);
    let unknown = SelectView::<SeenCartridge>::new()
        .on_submit(player::give_seen)
        .with_name(UNKNOWN);
    let consoles = panel("Consoles", TextView::new("").with_name(CONSOLES));
    match layout {
        Layout::Wide => {
            let players_panel = panel(
                "Players",
                LinearLayout::vertical()
                    .child(TextView::new("").no_wrap().with_name(PLAYERS_HEADER))
                    .child(players)
                    .child(TextView::new("").with_name(INSPECTOR)),
            );
            let timeline = panel("Today", TextView::new("").no_wrap().with_name(TIMELINE))
                .with_name(TIMELINE_PANEL);
            let unknown_panel = panel(
                "Unknown cartridges",
                LinearLayout::vertical()
                    .child(unknown)
                    .child(DummyView)
                    .child(TextView::new(muted("Enter: give it to a player"))),
            );
            let note = panel("", TextView::new("").with_name(NOTE));
            let left = LinearLayout::vertical()
                .child(players_panel)
                .child(timeline)
                .full_width();
            let right = LinearLayout::vertical()
                .child(consoles)
                .child(hidden(unknown_panel, UNKNOWN_SECTION))
                .child(hidden(note, NOTE_SECTION))
                .fixed_width(SIDE_COLS);
            LinearLayout::vertical()
                .child(banner(layout))
                .child(LinearLayout::horizontal().child(left).child(right))
                .scrollable()
        }
        Layout::Narrow => {
            let unknown_panel = panel("Unknown cartridges (Enter: give it to a player)", unknown);
            LinearLayout::vertical()
                .child(banner(layout))
                .child(panel("Players", players))
                .child(consoles)
                .child(hidden(unknown_panel, UNKNOWN_SECTION))
                .scrollable()
        }
    }
}

/// `view`, hidden until [`set_shown`] shows it.
fn hidden(view: impl View, name: &str) -> NamedView<HideableView<BoxedView>> {
    HideableView::new(BoxedView::boxed(view))
        .hidden()
        .with_name(name)
}

fn set_shown(siv: &mut Cursive, name: &str, is_shown: bool) {
    siv.call_on_name(name, |view: &mut HideableView<BoxedView>| {
        view.set_visible(is_shown);
    });
}

/// The panel of the wait for a cartridge and of the problems.
fn banner(layout: Layout) -> impl View + use<> {
    let mut content =
        LinearLayout::horizontal().child(TextView::new("").with_name(BANNER_TEXT).full_width());
    if layout == Layout::Wide {
        content.add_child(TextView::new("").no_wrap().with_name(BANNER_COUNTDOWN));
    }
    hidden(
        panel("Waiting for a cartridge", content).with_name(BANNER_PANEL),
        BANNER,
    )
}

/// Opens the form of a new player.
pub fn add_player(siv: &mut Cursive) {
    player::show_form(siv, player::FormKind::New(None));
}

/// Redraws the dashboard from the latest data.
pub fn update(siv: &mut Cursive) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let tz = super::timezone(siv);
    let layout = super::layout(siv);
    let columns = Columns::new(layout, &dashboard);
    draw_banner(siv);
    let unknown: Vec<(StyledString, SeenCartridge)> = dashboard
        .unknown_cartridges
        .iter()
        .map(|seen| (seen_label(seen, dashboard.now), seen.clone()))
        .collect();
    set_shown(siv, UNKNOWN_SECTION, !unknown.is_empty());
    siv.call_on_name(UNKNOWN, |select: &mut SelectView<SeenCartridge>| {
        replace_items(select, unknown, |a, b| a.uid == b.uid);
    });
    let players = dashboard
        .players
        .iter()
        .map(|state| {
            let row = player_row(state, &columns, dashboard.now, &tz);
            (row, state.player.id.clone())
        })
        .collect();
    let mut selected = None;
    siv.call_on_name(PLAYERS, |select: &mut SelectView<PlayerId>| {
        replace_items(select, players, PartialEq::eq);
        selected = select.selection();
    });
    let header = players_header(&columns);
    siv.call_on_name(PLAYERS_HEADER, |view: &mut TextView| {
        view.set_content(header);
    });
    match selected {
        Some(id) => draw_inspector(siv, &id),
        None => clear_inspector(siv, &dashboard),
    }
    draw_consoles(siv, &dashboard, layout, &tz);
    draw_timeline(siv);
    super::refocus(siv);
}

/// Replaces the items of `select`, keeping the selected one selected (by `is_same`).
pub fn replace_items<T: Send + Sync + 'static>(
    select: &mut SelectView<T>,
    items: Vec<(StyledString, T)>,
    is_same: impl Fn(&T, &T) -> bool,
) {
    let selected = select.selection();
    select.clear();
    let index =
        selected.and_then(|selected| items.iter().position(|(_, item)| is_same(item, &selected)));
    for (label, item) in items {
        select.add_item(label, item);
    }
    if let Some(index) = index {
        // The callers redraw what depends on the selection themselves.
        drop(select.set_selection(index));
    }
}

pub fn tick(siv: &mut Cursive) {
    draw_banner(siv);
}

/// Problems and the wait for a cartridge, with its countdown.
fn draw_banner(siv: &mut Cursive) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let now = super::service_now(siv);
    let tz = super::timezone(siv);
    let layout = super::layout(siv);
    let mut text = StyledString::new();
    let mut countdown_text = StyledString::new();
    let mut title = coloured("Problems", ALERT);
    if let Some(WaitState::Waiting {
        player_id, until, ..
    }) = &dashboard.wait
        && *until > now
    {
        title = coloured("Waiting for a cartridge", WARN);
        let name = dashboard
            .player(player_id)
            .map_or(player_id.as_str(), |state| state.player.name.as_str());
        let left = countdown(*until - now);
        let until = format::clock(*until, &tz);
        match layout {
            Layout::Wide => {
                text.append_styled(
                    format!("◐ The next new cartridge that a console reads becomes {name}'s."),
                    WARN,
                );
                countdown_text.append_styled(left, WARN);
                countdown_text.append(muted(format!(" · until {until}")));
            }
            Layout::Narrow => {
                text.append_styled(
                    format!("◐ {name}'s next new cartridge · {left} (until {until})"),
                    WARN,
                );
            }
        }
    }
    for problem in &dashboard.problems {
        if !text.is_empty() {
            text.append_plain("\n");
        }
        text.append_styled(
            format!("▲ Consoles refuse this configuration: {problem}."),
            ALERT,
        );
    }
    let is_shown = !text.is_empty();
    siv.call_on_name(BANNER_TEXT, |view: &mut TextView| view.set_content(text));
    siv.call_on_name(BANNER_COUNTDOWN, |view: &mut TextView| {
        view.set_content(countdown_text);
    });
    super::set_panel_title(siv, BANNER_PANEL, title);
    set_shown(siv, BANNER, is_shown);
}

/// "12:34 left".
pub fn countdown(seconds: f64) -> String {
    let seconds = seconds.max(0.0).ceil() as u64;
    format!("{}:{:02} left", seconds / 60, seconds % 60)
}

fn seen_label(seen: &SeenCartridge, now: f64) -> StyledString {
    let mut label = badge::bold(format!("{:<10}", seen.uid.as_str()));
    label.append(muted(format!(
        " {} · {}",
        seen.console,
        format::ago(now - seen.seen_at)
    )));
    label
}

/// "   Player   Today, against the daily limit  Now", over the rows.
fn players_header(columns: &Columns) -> StyledString {
    muted(format!(
        "   {} {}  Now",
        fit("Player", columns.name),
        fit(
            "Today, against the daily limit",
            columns.meter + 1 + USE_COLS
        ),
    ))
}

/// Swatch and name, meter, "37/60 min" and the standing.
fn player_row(state: &PlayerState, columns: &Columns, now: f64, tz: &TimeZone) -> StyledString {
    let mut row = badge::swatch(state.player.colour);
    row.append_plain(format!(" {} ", fit(&state.player.name, columns.name)));
    row.append(badge::day_meter(state, columns.meter));
    row.append(muted(format!(" {:>USE_COLS$}  ", badge::day_use(state))));
    row.append(badge::standing(state, now, tz));
    row
}

/// The line under the players: the selected player's use, limits and cartridges.
fn draw_inspector(siv: &mut Cursive, id: &PlayerId) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let Some(state) = dashboard.player(id) else {
        return;
    };
    // One column less than the panel's text: a full line would wrap its newline.
    let rule_cols = super::content_cols(siv).saturating_sub(SIDE_COLS + super::PANEL_COLS + 1);
    let text = inspector_text(state, rule_cols);
    siv.call_on_name(INSPECTOR, |view: &mut TextView| view.set_content(text));
}

fn clear_inspector(siv: &mut Cursive, dashboard: &Dashboard) {
    let text = if dashboard.players.is_empty() {
        muted("No players yet: a adds one.")
    } else {
        StyledString::new()
    };
    siv.call_on_name(INSPECTOR, |view: &mut TextView| view.set_content(text));
}

/// The player's use, limits and cartridges, under a rule `rule_cols` wide.
fn inspector_text(state: &PlayerState, rule_cols: usize) -> StyledString {
    let player = &state.player;
    let standing = &state.standing;
    let minutes = |seconds: f64| (seconds / 60.0).floor() as u64;
    let mut text = muted(format!("{}\n", "─".repeat(rule_cols)));
    text.append(badge::bold(&player.name));
    let uses = match player.caps {
        Some(caps) => format!(
            " · session {} of {} min · day {} of {} min · wait {} min",
            minutes(standing.session_s),
            caps.session_min,
            minutes(standing.today_s),
            caps.daily_min,
            caps.wait_min
        ),
        None => format!(
            " · unlimited · today {}",
            format::duration(standing.today_s)
        ),
    };
    text.append_plain(uses);
    text.append_plain("\n");
    let uids: Vec<&str> = player.cartridges.iter().map(CartridgeUid::as_str).collect();
    match uids.as_slice() {
        [] => text.append_styled("▲ No cartridge", ALERT),
        [uid] => text.append(muted(format!("Cartridge {uid}"))),
        _ => text.append(muted(format!("Cartridges {}", uids.join(", ")))),
    }
    text.append(muted(" · Enter: details, limits, cartridges"));
    text
}

/// The consoles' states, who plays on them and their problems; the note about offline consoles.
fn draw_consoles(siv: &mut Cursive, dashboard: &Dashboard, layout: Layout, tz: &TimeZone) {
    let mut text = StyledString::new();
    if dashboard.consoles.is_empty() {
        text.append(muted("No consoles yet: add one on the Consoles tab (2)."));
    }
    let name_cols = dashboard
        .consoles
        .iter()
        .map(|console| console.name.chars().count())
        .max()
        .unwrap_or(0);
    let indent = " ".repeat(name_cols + 4);
    for (index, console) in dashboard.consoles.iter().enumerate() {
        if index > 0 {
            text.append_plain("\n");
        }
        let state = format::console_state(console, dashboard.now);
        text.append(badge::console_glyph(state));
        text.append(badge::bold(format!(" {:<name_cols$}", console.name)));
        text.append(muted(format!(
            "  {}",
            badge::console_words(state, dashboard.now, tz)
        )));
        let mut notes: Vec<StyledString> = dashboard
            .players
            .iter()
            .filter(|state| state.playing_on.as_deref() == Some(console.name.as_str()))
            .map(|state| match layout {
                Layout::Wide => coloured(format!("▶ {} is playing", state.player.name), LIVE),
                Layout::Narrow => coloured(format!("▶ {}", state.player.name), LIVE),
            })
            .collect();
        notes.extend(badge::console_problems(console));
        for note in notes {
            match layout {
                Layout::Wide => text.append_plain(format!("\n{indent}")),
                Layout::Narrow => text.append(muted(" · ")),
            }
            text.append(note);
        }
    }
    let note = offline_note(dashboard, tz);
    match layout {
        Layout::Wide => {
            let has_note = note.is_some();
            let note = muted(note.unwrap_or_default());
            siv.call_on_name(NOTE, |view: &mut TextView| view.set_content(note));
            set_shown(siv, NOTE_SECTION, has_note);
        }
        Layout::Narrow => {
            if let Some(note) = note {
                text.append(muted(format!("\n{note}")));
            }
        }
    }
    siv.call_on_name(CONSOLES, |view: &mut TextView| view.set_content(text));
}

/// "gk3000 is offline: its play since 13:45 is not counted here yet." (`None` if all the
/// consoles that ever connected are online).
fn offline_note(dashboard: &Dashboard, tz: &TimeZone) -> Option<String> {
    let offline: Vec<(&str, f64)> = dashboard
        .consoles
        .iter()
        .filter_map(
            |console| match format::console_state(console, dashboard.now) {
                ConsoleState::Offline { since } => Some((console.name.as_str(), since)),
                ConsoleState::Online | ConsoleState::NeverConnected => None,
            },
        )
        .collect();
    match offline.as_slice() {
        [] => None,
        [(name, since)] => Some(format!(
            "{name} is offline: its play since {} is not counted here yet.",
            format::moment(*since, dashboard.now, tz)
        )),
        _ => {
            let names: Vec<&str> = offline.iter().map(|(name, _)| *name).collect();
            Some(format!(
                "{} are offline: their latest play is not counted here yet.",
                names.join(", ")
            ))
        }
    }
}

/// The service's play days (`None` if its timezone is unknown here).
pub fn play_days(dashboard: &Dashboard) -> Option<PlayDays> {
    PlayDays::new(dashboard.day_start, &dashboard.timezone).ok()
}

/// Fetches today's play for the timeline (wide layout only).
pub fn load_today(siv: &mut Cursive) {
    if super::layout(siv) != Layout::Wide {
        return;
    }
    let query = HistoryQuery {
        days: 1,
        player: None,
    };
    super::spawn(
        siv,
        move |client| client.history(&query),
        |siv, outcome| {
            // The timeline is extra: after an error, it keeps the play that it has.
            let Ok(history) = outcome else { return };
            if let Some(session) = super::session(siv) {
                session.today = history.days.into_iter().flat_map(|day| day.plays).collect();
            }
            draw_timeline(siv);
        },
    );
}

/// Today's play, one row per player, one cell per 30 min since the day start.
fn draw_timeline(siv: &mut Cursive) {
    let Some(dashboard) = super::dashboard(siv) else {
        return;
    };
    let tz = super::timezone(siv);
    let Some(plays) = super::session(siv).map(|session| session.today.clone()) else {
        return;
    };
    let Some(days) = play_days(&dashboard) else {
        return;
    };
    let day_start = days.start_of(days.day_of(dashboard.now));
    let text = timeline_text(&dashboard, &plays, day_start, &tz);
    let title = StyledString::plain(format!("Today since {}", dashboard.day_start));
    siv.call_on_name(TIMELINE, |view: &mut TextView| view.set_content(text));
    super::set_panel_title(siv, TIMELINE_PANEL, title);
}

fn timeline_text(
    dashboard: &Dashboard,
    plays: &[HistoryPlay],
    day_start: f64,
    tz: &TimeZone,
) -> StyledString {
    let name_cols = name_cols(dashboard, 14);
    let mut labels = " ".repeat(name_cols + 4);
    for slot in (0..SLOTS).step_by(LABEL_SLOTS) {
        let at = day_start + slot as f64 * SLOT_S;
        let hour = timestamp(at)
            .to_zoned_datetime(tz.clone())
            .strftime("%H")
            .to_string();
        // Writing to a String cannot fail.
        let _ = write!(labels, "{hour:<LABEL_SLOTS$}");
    }
    let mut text = muted(labels);
    let now_slot = ((dashboard.now - day_start) / SLOT_S).floor() as usize;
    for state in &dashboard.players {
        text.append_plain("\n");
        text.append(badge::swatch(state.player.colour));
        text.append_plain(format!(" {} ", fit(&state.player.name, name_cols)));
        let colour = badge::rgb(state.player.colour);
        for slot in 0..SLOTS {
            let start = day_start + slot as f64 * SLOT_S;
            let end = start + SLOT_S;
            let has_play = plays.iter().any(|play| {
                play.play.player_id == state.player.id
                    && play.play.start < end
                    && play.play.end > start
            });
            if has_play {
                text.append_styled("█", colour);
            } else if slot <= now_slot {
                text.append(muted("·"));
            } else {
                text.append_plain(" ");
            }
        }
    }
    text
}
