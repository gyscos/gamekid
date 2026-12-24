//! The screens. Requests run on worker threads; their results come back to the UI thread through
//! Cursive's callback sink. A ticker thread wakes the UI every second: countdowns move, the
//! header says how old the data is, the dashboard refreshes every few seconds, and an open wait
//! for a cartridge is polled.

mod badge;
mod consoles;
mod dashboard;
mod games;
mod history;
mod login;
mod logs;
mod player;
mod reports;
mod settings;
mod theme;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cursive::align::HAlign;
use cursive::direction::Direction;
use cursive::event::{Event, EventResult, EventTrigger, Key, MouseButton, MouseEvent};
use cursive::style::ColorStyle;
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::view::{IntoBoxedView, Margins};
use cursive::views::{
    BoxedView, Dialog, DummyView, EditView, Layer, LayerPosition, LinearLayout, OnEventView,
    OnLayoutView, PaddedView, Panel, SelectView, TextView, ThemedView,
};
use cursive::{CbSink, Cursive, View};
use gamekid_admin_api::{Dashboard, HistoryPlay, format};
use gamekid_admin_client::{Client, Error};
use gamekid_core::days::timestamp;
use jiff::tz::TimeZone;

use crate::logs::LogsClient;
use theme::{ACCENT, ALERT, MUTED, OK, WARN};

/// Time between ticks.
const TICK: Duration = Duration::from_secs(1);
/// Ticks between dashboard refreshes.
const REFRESH_TICKS: u64 = 5;
/// Data older than this, in seconds, makes the freshness dot amber.
const FRESH_S: f64 = 10.0;
/// Columns that a panel's frame and padding take.
const PANEL_COLS: usize = 4;
/// The content never gets wider than this: wider terminals get margins.
const MAX_COLS: usize = 140;
/// From this width on, the screens use the wide layout.
const WIDE_MIN_COLS: usize = 100;

const TABS_VIEW: &str = "tabs";
const CLOCK_VIEW: &str = "clock";
const CONTENT_VIEW: &str = "content";
const STATUS_VIEW: &str = "status";
/// The error line of the open form.
const FORM_ERROR: &str = "form-error";

/// What the command line gave.
pub struct Config {
    /// The service's base URL (empty: ask for it).
    pub url: String,
    /// The parents' password, to log in without asking.
    pub password: Option<String>,
    /// VictoriaLogs, for the Logs tab.
    pub logs: Option<LogsClient>,
    /// The hostname that the Logs tab shows first.
    pub logs_host: Option<String>,
}

/// The tabs of the main screen, in order (key `1` is the first).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Games,
    Consoles,
    History,
    Reports,
    Settings,
    Logs,
}

impl Tab {
    const ALL: [Self; 7] = [
        Self::Dashboard,
        Self::Games,
        Self::Consoles,
        Self::History,
        Self::Reports,
        Self::Settings,
        Self::Logs,
    ];

    /// The tab's label in the tab bar, such as "1 Dashboard".
    fn bar_label(self, index: usize) -> String {
        format!("{} {}", index + 1, self.label())
    }

    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Games => "Games",
            Self::Consoles => "Consoles",
            Self::History => "History",
            Self::Reports => "Reports",
            Self::Settings => "Settings",
            Self::Logs => "Logs",
        }
    }

    /// Whether the tab's screen differs between the layouts.
    fn has_layouts(self) -> bool {
        matches!(
            self,
            Self::Dashboard
                | Self::Games
                | Self::Consoles
                | Self::Reports
                | Self::Settings
                | Self::Logs
        )
    }
}

/// How much room the screens have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Less than [`WIDE_MIN_COLS`] columns: one column, short rows.
    Narrow,
    /// Two columns and more detail.
    Wide,
}

/// A key of the footer: the key, its label in the wide layout, its label in the narrow one.
struct Hint {
    key: &'static str,
    long: &'static str,
    short: &'static str,
}

const fn hint(key: &'static str, long: &'static str, short: &'static str) -> Hint {
    Hint { key, long, short }
}

/// The keys that work everywhere, after those of the tab.
const GLOBAL_HINTS: [Hint; 3] = [
    hint("r", "refresh", "refresh"),
    hint("?", "help", "help"),
    hint("q", "quit", "quit"),
];

/// A logged-in session.
struct Session {
    client: Client,
    /// The latest dashboard, once fetched.
    dashboard: Option<Dashboard>,
    /// The service's timezone, for local times.
    timezone: TimeZone,
    /// Service clock minus local clock, in seconds.
    clock_offset_s: f64,
    tab: Tab,
    layout: Layout,
    ticks: u64,
    is_refreshing: bool,
    /// Dashboard fetches that succeeded.
    refreshes: u64,
    /// When the dashboard was last fetched (local clock).
    refreshed_at: Option<f64>,
    /// Today's play, for the dashboard's timeline; latest first.
    today: Vec<HistoryPlay>,
    /// The player whose details are open.
    detail: Option<player::Detail>,
    /// The wait that the wait dialog shows.
    watch: Option<player::Watch>,
    games: games::GamesState,
    /// The player whose games are open.
    player_games: Option<games::PlayerGames>,
}

/// Everything the UI keeps between events (Cursive's user data).
struct State {
    config: Config,
    session: Option<Session>,
    /// Requests that are running.
    requests: usize,
    /// The latest problem to show in the footer.
    problem: Option<String>,
    logs: logs::LogsState,
}

fn state(siv: &mut Cursive) -> &mut State {
    siv.user_data().expect("the state is set at start")
}

fn session(siv: &mut Cursive) -> Option<&mut Session> {
    state(siv).session.as_mut()
}

/// The local clock, in epoch seconds.
fn local_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after 1970")
        .as_secs_f64()
}

/// The service's clock now, estimated.
fn service_now(siv: &mut Cursive) -> f64 {
    local_now() + session(siv).map_or(0.0, |session| session.clock_offset_s)
}

fn timezone(siv: &mut Cursive) -> TimeZone {
    session(siv).map_or(TimeZone::UTC, |session| session.timezone.clone())
}

/// The columns that the content has: the terminal's width, at most [`MAX_COLS`].
fn content_cols(siv: &Cursive) -> usize {
    siv.screen_size().x.min(MAX_COLS)
}

fn layout_for(siv: &Cursive) -> Layout {
    layout_of(siv.screen_size().x)
}

fn layout(siv: &mut Cursive) -> Layout {
    session(siv).map_or(Layout::Narrow, |session| session.layout)
}

pub fn run(config: Config) {
    let mut siv = cursive::default();
    siv.set_theme(theme::main());
    let logs = logs::LogsState::new(config.logs_host.clone());
    let password = config.password.clone();
    siv.set_user_data(State {
        config,
        session: None,
        requests: 0,
        problem: None,
        logs,
    });
    add_global_keys(&mut siv);
    let sink = siv.cb_sink().clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(TICK);
            if sink.send(Box::new(tick)).is_err() {
                // The UI is gone.
                break;
            }
        }
    });
    login::show(&mut siv, password);
    siv.run();
}

/// A key that acts on one tab.
struct TabKey {
    key: Event,
    tab: Tab,
    action: fn(&mut Cursive),
}

/// The keys of the tabs. They are global: a tab can have nothing that takes focus. The Logs
/// tab's key is a control key: the focus is often in one of its text fields.
const TAB_KEYS: [TabKey; 9] = [
    TabKey {
        key: Event::Char('a'),
        tab: Tab::Dashboard,
        action: dashboard::add_player,
    },
    TabKey {
        key: Event::Char('w'),
        tab: Tab::Dashboard,
        action: player::show_wait,
    },
    TabKey {
        key: Event::Char('s'),
        tab: Tab::Dashboard,
        action: player::stop_wait,
    },
    TabKey {
        key: Event::Char('e'),
        tab: Tab::Games,
        action: games::enable_for_everyone,
    },
    TabKey {
        key: Event::Char('d'),
        tab: Tab::Games,
        action: games::disable,
    },
    TabKey {
        key: Event::Char('v'),
        tab: Tab::Games,
        action: games::toggle_scope,
    },
    TabKey {
        key: Event::Char('/'),
        tab: Tab::Games,
        action: games::focus_search,
    },
    TabKey {
        key: Event::Char('n'),
        tab: Tab::Consoles,
        action: consoles::add,
    },
    TabKey {
        key: Event::CtrlChar('t'),
        tab: Tab::Logs,
        action: logs::toggle_tail,
    },
];

fn add_global_keys(siv: &mut Cursive) {
    for TabKey { key, tab, action } in TAB_KEYS {
        siv.add_global_callback(key, move |siv| {
            let current = session(siv).map(|session| session.tab);
            if is_main_screen(siv) && current == Some(tab) {
                action(siv);
            }
        });
    }
    for (index, tab) in Tab::ALL.into_iter().enumerate() {
        let key =
            char::from_digit(u32::try_from(index + 1).expect("few tabs"), 10).expect("a digit");
        // Alt and the digit work in a text field too.
        for event in [Event::Char(key), Event::AltChar(key)] {
            siv.add_global_callback(event, move |siv| {
                if is_main_screen(siv) {
                    show_tab(siv, tab);
                }
            });
        }
    }
    siv.add_global_callback('r', |siv| {
        refresh(siv);
        if is_main_screen(siv) {
            reload_tab(siv);
        }
    });
    siv.add_global_callback('?', show_help);
    siv.add_global_callback('q', |siv| {
        if is_main_screen(siv) || session(siv).is_none() {
            siv.quit();
        }
    });
    siv.add_global_callback('L', |siv| {
        if is_main_screen(siv) {
            confirm(
                siv,
                "Log out?",
                "Log out of the parents' service? The TUI asks for the password again.",
                Yes::new("Log out", Tone::Normal),
                log_out,
            );
        }
    });
}

/// Moves the main screen's focus to a view that can take it, if it is on one that cannot.
///
/// Cursive leaves the focus on the tab bar while a tab has nothing to focus (such as an empty
/// list), and does not move it when the list fills.
fn refocus(siv: &mut Cursive) {
    if session(siv).is_none() {
        return;
    }
    if let Some(main) = siv.screen_mut().get_mut(LayerPosition::FromBack(0)) {
        // CannotFocus only says that nothing on the tab takes focus yet.
        drop(main.take_focus(Direction::none()));
    }
}

/// Whether only the main screen is shown (no dialog over it).
fn is_main_screen(siv: &mut Cursive) -> bool {
    session(siv).is_some() && siv.screen().len() == 1
}

/// The layout for a screen `cols` wide.
fn layout_of(cols: usize) -> Layout {
    if cols.min(MAX_COLS) >= WIDE_MIN_COLS {
        Layout::Wide
    } else {
        Layout::Narrow
    }
}

/// `view` centred, at most [`MAX_COLS`] wide. When the layout that its width calls for changes,
/// it has [`check_layout`] run through `sink`.
fn centred(view: impl View, sink: CbSink, layout: Layout) -> impl View {
    let mut last = layout;
    OnLayoutView::new(
        PaddedView::new(Margins::zeroes(), view),
        move |padded, size| {
            let margin = size.x.saturating_sub(MAX_COLS) / 2;
            padded.set_margins(Margins::lr(margin, margin));
            padded.layout(size);
            let layout = layout_of(size.x);
            if layout != last {
                last = layout;
                // Fails only once the UI is gone.
                let _ = sink.send(Box::new(check_layout));
            }
        },
    )
}

/// Opens the main screen of a new session.
fn start_session(siv: &mut Cursive, client: Client) {
    let layout = layout_for(siv);
    let state = state(siv);
    client.base_url().clone_into(&mut state.config.url);
    state.session = Some(Session {
        client,
        dashboard: None,
        timezone: TimeZone::UTC,
        clock_offset_s: 0.0,
        tab: Tab::Dashboard,
        layout,
        ticks: 0,
        is_refreshing: false,
        refreshes: 0,
        refreshed_at: None,
        today: Vec::new(),
        detail: None,
        watch: None,
        games: games::GamesState::default(),
        player_games: None,
    });
    state.problem = None;
    while siv.pop_layer().is_some() {}
    let header = LinearLayout::horizontal()
        .child(TextView::new("").no_wrap().with_name(TABS_VIEW))
        .child(DummyView.full_width())
        .child(TextView::new("").no_wrap().with_name(CLOCK_VIEW));
    let main = LinearLayout::vertical()
        .child(header)
        .child(
            LinearLayout::vertical()
                .with_name(CONTENT_VIEW)
                .full_screen(),
        )
        .child(TextView::new("").no_wrap().with_name(STATUS_VIEW));
    let main = OnEventView::new(main).on_pre_event_inner(EventTrigger::mouse(), |_, event| {
        click_tab(event)
    });
    let sink = siv.cb_sink().clone();
    siv.add_fullscreen_layer(centred(main, sink, layout));
    show_tab(siv, Tab::Dashboard);
    refresh(siv);
}

fn log_out(siv: &mut Cursive) {
    logs::stop_tail(siv);
    let Some(session) = state(siv).session.take() else {
        return;
    };
    let client = session.client;
    // Ends the session on the service; the UI does not wait for it.
    std::thread::spawn(move || client.log_out());
    while siv.pop_layer().is_some() {}
    login::show(siv, None);
}

/// Back to the login dialog, after the service ended the session.
fn logged_out(siv: &mut Cursive) {
    logs::stop_tail(siv);
    state(siv).session = None;
    while siv.pop_layer().is_some() {}
    login::show_with_error(siv, "The session is over: log in again.");
}

fn show_tab(siv: &mut Cursive, tab: Tab) {
    logs::stop_tail(siv);
    let Some(current) = session(siv) else { return };
    current.tab = tab;
    let layout = current.layout;
    let view: Box<dyn View> = match tab {
        Tab::Dashboard => Box::new(dashboard::view(layout)),
        Tab::Games => games::view(siv),
        Tab::Consoles => Box::new(consoles::view(layout)),
        Tab::History => Box::new(history::view(siv)),
        Tab::Reports => Box::new(reports::view(layout)),
        Tab::Settings => Box::new(settings::view(layout)),
        Tab::Logs => logs::view(siv),
    };
    siv.call_on_name(CONTENT_VIEW, |content: &mut LinearLayout| {
        content.clear();
        content.add_child(view);
    });
    refocus(siv);
    draw_tabs(siv);
    draw_status(siv);
    reload_tab(siv);
}

/// Fetches what the current tab shows beyond the dashboard.
fn reload_tab(siv: &mut Cursive) {
    let Some(tab) = session(siv).map(|session| session.tab) else {
        return;
    };
    match tab {
        Tab::Dashboard => {
            dashboard::update(siv);
            dashboard::load_today(siv);
            refresh(siv);
        }
        Tab::Games => games::reload(siv),
        Tab::Consoles => consoles::reload(siv),
        Tab::History => history::reload(siv),
        Tab::Reports => reports::reload(siv),
        Tab::Settings => settings::reload(siv),
        Tab::Logs => logs::reload(siv),
    }
}

/// Rebuilds the current tab when the terminal's width crosses [`WIDE_MIN_COLS`]. While a dialog
/// is open, the tab waits: the next tick checks again.
fn check_layout(siv: &mut Cursive) {
    let layout = layout_for(siv);
    let is_main = is_main_screen(siv);
    let Some(current) = session(siv) else { return };
    if current.layout == layout {
        return;
    }
    let tab = current.tab;
    if !tab.has_layouts() {
        current.layout = layout;
        draw_tabs(siv);
        draw_status(siv);
        return;
    }
    if is_main {
        current.layout = layout;
        show_tab(siv, tab);
    }
}

/// The text before the tabs in the tab bar, where there is room for it.
const TITLE: &str = " GameKid ";

fn bar_title(layout: Layout) -> &'static str {
    match layout {
        Layout::Wide => TITLE,
        Layout::Narrow => "",
    }
}

/// Opens the tab that a left click on the tab bar (the main screen's first row) hits.
fn click_tab(event: &Event) -> Option<EventResult> {
    let Event::Mouse {
        offset,
        position,
        event: MouseEvent::Press(MouseButton::Left),
    } = *event
    else {
        return None;
    };
    let click = position.checked_sub(offset)?;
    if click.y != 0 {
        return None;
    }
    Some(EventResult::with_cb(move |siv| {
        let title = bar_title(self::layout(siv));
        if let Some(tab) = tab_at(click.x, title.len()) {
            show_tab(siv, tab);
        }
    }))
}

/// The tab whose label covers column `x` of the tab bar, whose title is `title_cols` wide.
fn tab_at(x: usize, title_cols: usize) -> Option<Tab> {
    let mut start = title_cols;
    for (index, tab) in Tab::ALL.into_iter().enumerate() {
        // A pad or a pill end on each side of the label (see `draw_tabs`).
        let end = start + tab.bar_label(index).len() + 2;
        if (start..end).contains(&x) {
            return Some(tab);
        }
        start = end;
    }
    None
}

/// The tabs, the current one as an accent pill.
fn draw_tabs(siv: &mut Cursive) {
    let Some((current, layout)) = session(siv).map(|session| (session.tab, session.layout)) else {
        return;
    };
    let mut text = badge::strong(badge::coloured(bar_title(layout), ACCENT));
    for (index, tab) in Tab::ALL.into_iter().enumerate() {
        let label = tab.bar_label(index);
        if tab == current {
            text.append_styled("▐", ACCENT);
            text.append(badge::strong(StyledString::styled(
                label,
                ColorStyle::new(theme::VIEW, ACCENT),
            )));
            text.append_styled("▌", ACCENT);
        } else {
            text.append_styled(format!(" {label} "), MUTED);
        }
    }
    siv.call_on_name(TABS_VIEW, |view: &mut TextView| view.set_content(text));
}

const DASHBOARD_HINTS: [Hint; 4] = [
    hint("Enter", "open", "open"),
    hint("a", "add player", "add"),
    hint("w", "show wait", "wait"),
    hint("s", "stop waiting", "stop"),
];
const GAMES_HINTS: [Hint; 5] = [
    hint("Enter", "who sees it", "edit"),
    hint("e", "for everyone", "all"),
    hint("d", "switch off", "off"),
    hint("v", "enabled or all games", "view"),
    hint("/", "search", "search"),
];
const CONSOLES_HINTS: [Hint; 2] = [
    hint("Enter", "token or revoke", "token"),
    hint("n", "add console", "add"),
];
const HISTORY_HINTS: [Hint; 2] = [
    hint("Enter", "apply the filter", "apply"),
    hint("Alt+1-7", "tabs", "tabs"),
];
const REPORTS_HINTS: [Hint; 1] = [hint("Enter", "open the report", "open")];
const SETTINGS_HINTS: [Hint; 3] = [
    hint("Tab", "next field", "next"),
    hint("Save", "", ""),
    hint("Alt+1-7", "tabs", "tabs"),
];
const LOGS_HINTS: [Hint; 3] = [
    hint("Enter", "search", "search"),
    hint("Ctrl+T", "live tail", "tail"),
    hint("Alt+1-7", "tabs", "tabs"),
];

/// The keys of a tab, for the footer.
fn tab_hints(tab: Tab) -> &'static [Hint] {
    match tab {
        Tab::Dashboard => &DASHBOARD_HINTS,
        Tab::Games => &GAMES_HINTS,
        Tab::Consoles => &CONSOLES_HINTS,
        Tab::History => &HISTORY_HINTS,
        Tab::Reports => &REPORTS_HINTS,
        Tab::Settings => &SETTINGS_HINTS,
        Tab::Logs => &LOGS_HINTS,
    }
}

/// The footer (the problem if any, then the keys) and the header's clock and freshness dot.
fn draw_status(siv: &mut Cursive) {
    let tz = timezone(siv);
    let now = local_now();
    let state = state(siv);
    let Some(session) = &state.session else {
        return;
    };
    let pairs: Vec<(&str, &str)> = tab_hints(session.tab)
        .iter()
        .chain(&GLOBAL_HINTS)
        .map(|hint| match session.layout {
            Layout::Wide => (hint.key, hint.long),
            Layout::Narrow => (hint.key, hint.short),
        })
        .collect();
    let mut footer = StyledString::new();
    if let Some(problem) = &state.problem {
        footer.append_styled(format!(" ▲ {problem} "), ALERT);
    }
    footer.append(badge::keys(&pairs));
    let mut clock = StyledString::new();
    if session.layout == Layout::Wide {
        let service_now = now + session.clock_offset_s;
        clock.append_styled(
            timestamp(service_now)
                .to_zoned_datetime(tz)
                .strftime("%a %H:%M  ")
                .to_string(),
            MUTED,
        );
    }
    clock.append(freshness(state, session, now));
    clock.append_plain(" ");
    siv.call_on_name(STATUS_VIEW, |view: &mut TextView| view.set_content(footer));
    siv.call_on_name(CLOCK_VIEW, |view: &mut TextView| view.set_content(clock));
}

/// The freshness dot, with words in the wide layout: green while the data is recent, amber when
/// it is older or while a request runs (`◐`), red after an error.
fn freshness(state: &State, session: &Session, now: f64) -> StyledString {
    let is_wide = session.layout == Layout::Wide;
    let words = |text: &str| {
        if is_wide {
            format!(" {text}")
        } else {
            String::new()
        }
    };
    if state.problem.is_some() {
        return badge::coloured(format!("▲{}", words("refresh failed")), ALERT);
    }
    let Some(at) = session.refreshed_at else {
        return badge::muted(format!("○{}", words("connecting…")));
    };
    let age_s = now - at;
    let mut text = match (state.requests, age_s <= FRESH_S) {
        (0, true) => badge::coloured("●", OK),
        (0, false) => badge::coloured("●", WARN),
        _ => badge::coloured("◐", WARN),
    };
    text.append_styled(words(&format!("updated {}", format::ago(age_s))), MUTED);
    text
}

/// Once a second.
fn tick(siv: &mut Cursive) {
    let Some(current) = session(siv) else { return };
    current.ticks += 1;
    let ticks = current.ticks;
    let tab = current.tab;
    check_layout(siv);
    dashboard::tick(siv);
    if tab == Tab::Logs {
        logs::tick(siv);
    }
    player::tick(siv, ticks);
    draw_status(siv);
    if ticks.is_multiple_of(REFRESH_TICKS) {
        refresh(siv);
    }
}

/// Fetches the dashboard, then redraws what shows it.
fn refresh(siv: &mut Cursive) {
    let Some(current) = session(siv) else { return };
    if current.is_refreshing {
        return;
    }
    current.is_refreshing = true;
    spawn(siv, Client::dashboard, |siv, outcome| {
        if let Some(current) = session(siv) {
            current.is_refreshing = false;
        }
        match outcome {
            Ok(dashboard) => refreshed(siv, dashboard),
            Err(Error::LoggedOut) => logged_out(siv),
            Err(error) => {
                state(siv).problem = Some(error.to_string());
                draw_status(siv);
            }
        }
    });
}

fn refreshed(siv: &mut Cursive, dashboard: Dashboard) {
    let now = local_now();
    let state = state(siv);
    state.problem = None;
    let Some(session) = &mut state.session else {
        return;
    };
    // A bad timezone name is shown as a problem by the service; keep the last good one.
    if let Ok(timezone) = TimeZone::get(&dashboard.timezone) {
        session.timezone = timezone;
    }
    session.clock_offset_s = dashboard.now - now;
    session.refreshed_at = Some(now);
    session.refreshes += 1;
    let names = |dashboard: &Dashboard| -> Vec<String> {
        let players = dashboard.players.iter();
        players.map(|state| state.player.name.clone()).collect()
    };
    let is_games_due = session.tab == Tab::Games
        && session.dashboard.as_ref().map(names) != Some(names(&dashboard));
    session.dashboard = Some(dashboard);
    let is_today_due = session.refreshes.is_multiple_of(dashboard::TODAY_REFRESHES)
        && session.tab == Tab::Dashboard;
    dashboard::update(siv);
    if is_today_due {
        dashboard::load_today(siv);
    }
    if is_games_due {
        games::draw(siv);
    }
    player::update(siv);
    draw_status(siv);
}

/// The latest dashboard (cloned), if any.
fn dashboard(siv: &mut Cursive) -> Option<Dashboard> {
    session(siv).and_then(|session| session.dashboard.clone())
}

/// Runs `work` with the client on a worker thread, then `done` with its outcome on the UI thread.
fn spawn<T: Send + 'static>(
    siv: &mut Cursive,
    work: impl FnOnce(&Client) -> Result<T, Error> + Send + 'static,
    done: impl FnOnce(&mut Cursive, Result<T, Error>) + Send + 'static,
) {
    let Some(client) = session(siv).map(|session| session.client.clone()) else {
        return;
    };
    state(siv).requests += 1;
    draw_status(siv);
    let sink = siv.cb_sink().clone();
    std::thread::spawn(move || {
        let outcome = work(&client);
        // Fails only once the UI is gone: then nobody waits for the outcome.
        let _ = sink.send(Box::new(move |siv: &mut Cursive| {
            state(siv).requests -= 1;
            draw_status(siv);
            done(siv, outcome);
        }));
    });
}

/// Like [`spawn`], showing an error in a dialog.
fn request<T: Send + 'static>(
    siv: &mut Cursive,
    work: impl FnOnce(&Client) -> Result<T, Error> + Send + 'static,
    done: impl FnOnce(&mut Cursive, T) + Send + 'static,
) {
    spawn(siv, work, |siv, outcome| match outcome {
        Ok(value) => done(siv, value),
        Err(error) => show_error(siv, &error),
    });
}

/// Like [`request`] for a form: a refusal shows on the form's error line while the form is
/// open, else in a dialog.
fn form_request<T: Send + 'static>(
    siv: &mut Cursive,
    work: impl FnOnce(&Client) -> Result<T, Error> + Send + 'static,
    done: impl FnOnce(&mut Cursive, T) + Send + 'static,
) {
    spawn(siv, work, |siv, outcome| match outcome {
        Ok(value) => done(siv, value),
        Err(error @ Error::Refused { .. }) if siv.find_name::<TextView>(FORM_ERROR).is_some() => {
            set_form_error(siv, &error.to_string());
        }
        Err(error) => show_error(siv, &error),
    });
}

/// Runs an edit; on success refreshes the dashboard and shows `notice` in a short dialog.
fn edit(
    siv: &mut Cursive,
    work: impl FnOnce(&Client) -> Result<(), Error> + Send + 'static,
    notice: &'static str,
) {
    request(siv, work, move |siv, ()| {
        refresh(siv);
        notify(siv, notice);
    });
}

fn show_error(siv: &mut Cursive, error: &Error) {
    if matches!(error, Error::LoggedOut) {
        logged_out(siv);
        return;
    }
    let title = match error {
        Error::Refused { .. } => "▲ Refused",
        _ => "▲ Error",
    };
    add_dialog(
        siv,
        dialog(TextView::new(error.to_string()))
            .title(title)
            .dismiss_button("OK"),
    );
}

/// A short message, closed with Enter or Esc.
fn notify(siv: &mut Cursive, text: &str) {
    add_dialog(siv, dialog(TextView::new(text)).dismiss_button("OK"));
}

/// What a confirmation does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Normal,
    /// It removes or locks out something: its button is red.
    Destructive,
}

/// The button of a confirmation that runs the action.
#[derive(Debug, Clone, Copy)]
struct Yes<'a> {
    label: &'a str,
    tone: Tone,
}

impl<'a> Yes<'a> {
    fn new(label: &'a str, tone: Tone) -> Self {
        Self { label, tone }
    }

    fn styled(self) -> StyledString {
        match self.tone {
            Tone::Normal => StyledString::plain(self.label),
            Tone::Destructive => badge::coloured(self.label, ALERT),
        }
    }
}

/// Asks `question` before running `action`; Cancel has the focus.
fn confirm(
    siv: &mut Cursive,
    title: impl Into<StyledString>,
    question: impl Into<StyledString>,
    yes: Yes,
    action: impl Fn(&mut Cursive) + Send + Sync + 'static,
) {
    let dialog = dialog(TextView::new(question))
        .title(title)
        .dismiss_button("Cancel")
        .button(yes.styled(), move |siv| {
            siv.pop_layer();
            action(siv);
        });
    add_dialog(siv, dialog);
}

/// Closes the layer that holds the view named `name`, if it is open.
fn close_layer(siv: &mut Cursive, name: &str) {
    if let Some(position) = siv.screen_mut().find_layer_from_name(name) {
        siv.screen_mut().remove_layer(position);
    }
}

/// A dialog around `content`, which gets the dialog theme. Show it with [`add_dialog`] or
/// [`add_modal`].
fn dialog(content: impl IntoBoxedView) -> Dialog {
    Dialog::around(ThemedView::new(
        theme::dialog(),
        BoxedView::new(content.into_boxed_view()),
    ))
}

/// `dialog` with its frame, its background and its buttons themed.
fn framed_dialog(dialog: Dialog) -> impl View {
    ThemedView::new(theme::dialog_frame(), Layer::new(dialog))
}

/// Adds a dialog that Esc closes.
fn add_dialog(siv: &mut Cursive, dialog: Dialog) {
    siv.add_layer(
        OnEventView::new(framed_dialog(dialog)).on_event(Key::Esc, |siv| {
            siv.pop_layer();
        }),
    );
}

/// Adds a dialog that Esc does not close.
fn add_modal(siv: &mut Cursive, dialog: Dialog) {
    siv.add_layer(framed_dialog(dialog));
}

/// A panel made by [`panel`].
type Framed = ThemedView<Panel<ThemedView<PaddedView<BoxedView>>>>;

/// A panel with `title` (none if empty) on its frame, one cell of padding left and right.
fn panel(title: impl Into<StyledString>, content: impl IntoBoxedView) -> Framed {
    let inner = ThemedView::new(
        theme::main(),
        PaddedView::lrtb(1, 1, 0, 0, BoxedView::new(content.into_boxed_view())),
    );
    let title = title.into();
    let mut panel = Panel::new(inner).title_position(HAlign::Left);
    if !title.is_empty() {
        panel = panel.title(badge::strong(title));
    }
    ThemedView::new(theme::panel_frame(), panel)
}

/// Sets the title of the panel named `name`.
fn set_panel_title(siv: &mut Cursive, name: &str, title: StyledString) {
    siv.call_on_name(name, |framed: &mut Framed| {
        framed.get_inner_mut().set_title(badge::strong(title));
    });
}

/// A popup list, with an arrow that says so.
fn popup<T: Send + Sync + 'static>() -> SelectView<T> {
    SelectView::new().popup().decorators(" ", " ▾")
}

/// A text field: the field's background shows its size.
fn field() -> EditView {
    EditView::new().filler(" ")
}

/// The empty error line of a form; [`set_form_error`] fills it.
fn form_error() -> impl View {
    TextView::new("").with_name(FORM_ERROR)
}

/// Shows `message` on the open form's error line.
fn set_form_error(siv: &mut Cursive, message: &str) {
    let text = badge::coloured(format!("▲ {message}"), ALERT);
    siv.call_on_name(FORM_ERROR, |view: &mut TextView| view.set_content(text));
}

/// Empties the open form's error line.
fn clear_form_error(siv: &mut Cursive) {
    siv.call_on_name(FORM_ERROR, |view: &mut TextView| view.set_content(""));
}

/// A section title.
fn heading(text: &str) -> TextView {
    TextView::new(badge::bold(text))
}

fn show_help(siv: &mut Cursive) {
    let mut text = StyledString::new();
    for line in HELP.lines() {
        match line.strip_prefix('#') {
            Some(title) => text.append(badge::strong(badge::coloured(title, ACCENT))),
            None => text.append_plain(line),
        }
        text.append_plain("\n");
    }
    add_dialog(
        siv,
        dialog(TextView::new(text).scrollable())
            .title("Keys")
            .dismiss_button("Close"),
    );
}

/// The help: lines that start with `#` are section titles.
const HELP: &str = "\
#Everywhere
  1 to 7      Dashboard, Games, Consoles, History, Reports, Settings, Logs
              (in a text field, a digit is text: use Alt+1 to Alt+7)
              (or click a tab's name in the top row)
  r           refresh now (the dashboard refreshes by itself every 5 s)
  Tab, arrows move between fields, lists and buttons
  Enter       open or confirm the selected item
  Esc         close a dialog
  ?           this help
  L           log out
  q           quit

#Dashboard
  Enter on a player: their details and actions (edit, cartridges, reset
    the day, remove). \"Cartridge…\" gives an unknown cartridge, waits
    for the next new cartridge, or takes a typed UID.
  Enter on an unknown cartridge: give it to a player, or to a new one
  a  add a player     w  show the wait for a cartridge     s  stop it

#Games
  A game is off until you enable it. \"All games\" lists everything that
  the consoles have, and the Steam games that they can install.
  Enter on a game: who sees it, and if a paused one continues or closes
    when another player logs in
  e  enable for everyone    d  switch off    v  enabled games or all
  /  search by name (Enter goes to the list)
  \"Games\" in a player's details: that player's games
  Ctrl, Xbox, N100: guesses of what works, not tests. ● likely, ◐ maybe,
    ○ no. Ctrl is the gk2000's own controls, N100 its speed.
    \"gk2000: likely\" in the filter needs ● for Ctrl and N100. In the
    search, controls:yes, xbox:no or n100:yes,maybe filter one of them.

#Signs
  ● free, or a console online       ◐ waiting until the end of the wait
  ■ done for the day                ▶ playing now
  ∞ unlimited                       ▲ something for you to act on
  ○ console offline                 bar: today against the daily limit

#Consoles
  n  add a console    Enter on a console: new token, or revoke it
  A console's token is shown once: copy it (most terminals select text
  with Shift and the mouse) or save it to a file.

#Other tabs
  History      choose a player and the days, then Enter
  Reports      Enter opens a weekly report
  Settings     edit the fields, then Save
  Logs         set the host and filters, then Enter; Ctrl+T starts or
               stops the live tail; levels: ERR error, WRN warning,
               NOT notice, inf info, dbg debug";

/// A full-width text area that scrolls.
fn scrolled_text(name: &str) -> impl View + use<> {
    TextView::new("").with_name(name).scrollable().full_width()
}

#[cfg(test)]
mod tests {
    use super::{TITLE, Tab, tab_at};

    #[test]
    fn a_click_on_a_label_or_its_ends_picks_its_tab() {
        // " GameKid " then " 1 Dashboard " (13 columns) then " 2 Games ".
        let title = TITLE.len();
        assert_eq!(tab_at(title - 1, title), None);
        assert_eq!(tab_at(title, title), Some(Tab::Dashboard));
        assert_eq!(tab_at(title + 12, title), Some(Tab::Dashboard));
        assert_eq!(tab_at(title + 13, title), Some(Tab::Games));
        assert_eq!(tab_at(13, 0), Some(Tab::Games));
    }

    #[test]
    fn a_click_after_the_last_tab_picks_nothing() {
        let width: usize = Tab::ALL
            .into_iter()
            .enumerate()
            .map(|(index, tab)| tab.bar_label(index).len() + 2)
            .sum();
        assert_eq!(tab_at(width - 1, 0), Some(Tab::Logs));
        assert_eq!(tab_at(width, 0), None);
        assert!(width + 2 <= 80, "the tabs and the freshness dot fit in 80 columns");
    }
}
