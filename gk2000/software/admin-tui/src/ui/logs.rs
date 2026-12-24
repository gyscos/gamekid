//! The consoles' logs, from VictoriaLogs: filters, the latest entries, and a live tail.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cursive::Cursive;
use cursive::View;
use cursive::style::{ColorStyle, Effect, Effects, Style};
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::view::ScrollStrategy;
use cursive::views::{
    DummyView, EditView, LastSizeView, LinearLayout, NamedView, ScrollView, SelectView, TextView,
};
use jiff::tz::TimeZone;

use super::badge::{self, coloured, fit, muted};
use super::theme::{ALERT, LIVE, MUTED, OK, WARN};
use super::{Layout, field, panel, popup};
use crate::logs::{Boot, Entry, Error, Filter, Level, LogsClient, Window};

const HOST: &str = "logs-host";
const WINDOW: &str = "logs-window";
const LEVEL: &str = "logs-level";
const BOOT: &str = "logs-boot";
const SOURCE: &str = "logs-source";
const SEARCH: &str = "logs-search";
const STATUS: &str = "logs-status";
const TAIL: &str = "logs-tail";
const TEXT: &str = "logs-text";
const SCROLL: &str = "logs-scroll";
const AREA: &str = "logs-area";
/// Entries that a search returns at most.
const QUERY_LIMIT: usize = 1000;
/// Entries that the live tail keeps on screen.
const TAIL_MAX_LINES: usize = 2000;
/// How far back the live tail starts.
const TAIL_START: Window = Window::Minutes15;
/// Width of the source column.
const SOURCE_COLS: usize = 16;
/// Width of "12-21 13:27:11  inf  " and the source column with its gap: where messages start.
const MESSAGE_START_COLS: usize = 14 + 2 + 3 + 2 + SOURCE_COLS + 2;
/// Columns that the scroll bar takes.
const SCROLLBAR_COLS: usize = 2;
/// Messages narrower than this do not wrap under the message column.
const MIN_MESSAGE_COLS: usize = 20;

/// The text area: its last size tells where to wrap the messages.
type Area = LastSizeView<NamedView<ScrollView<NamedView<TextView>>>>;

/// What the Logs tab keeps between visits.
pub struct LogsState {
    /// The hostname that the tab shows first.
    host: Option<String>,
    window: Window,
    level: Level,
    /// The host whose boots and sources the filters list.
    listed_host: Option<String>,
    boots: Vec<Boot>,
    sources: Vec<String>,
    /// Set to stop the running tail.
    tail_stop: Option<Arc<AtomicBool>>,
    /// The entries on screen, oldest first.
    entries: VecDeque<Entry>,
    /// The width that the entries were wrapped for.
    drawn_cols: usize,
}

impl LogsState {
    pub fn new(host: Option<String>) -> Self {
        Self {
            host,
            window: Window::Hour1,
            level: Level::All,
            listed_host: None,
            boots: Vec::new(),
            sources: Vec::new(),
            tail_stop: None,
            entries: VecDeque::new(),
            drawn_cols: 0,
        }
    }
}

fn logs_state(siv: &mut Cursive) -> &mut LogsState {
    &mut super::state(siv).logs
}

fn client(siv: &mut Cursive) -> Option<LogsClient> {
    super::state(siv).config.logs.clone()
}

pub fn view(siv: &mut Cursive) -> Box<dyn View> {
    let Some(client) = client(siv) else {
        return Box::new(panel(
            "Logs",
            TextView::new(
                "The logs come from VictoriaLogs: start with --logs-url (or GAMEKID_LOGS_URL) set \
                 to its address, e.g. http://nas.example:9428, and --logs-host (or \
                 GAMEKID_LOGS_HOST) set to the console's hostname.",
            ),
        ));
    };
    let first_console = super::dashboard(siv).and_then(|dashboard| {
        dashboard
            .consoles
            .first()
            .map(|console| console.name.clone())
    });
    let layout = super::layout(siv);
    let state = logs_state(siv);
    state.entries.clear();
    let host = state.host.clone().or(first_console).unwrap_or_default();
    let filters = filters(layout, host, state.window, state.level);
    let text = TextView::new("")
        .with_name(TEXT)
        .scrollable()
        .scroll_strategy(ScrollStrategy::StickToBottom)
        .with_name(SCROLL);
    let area: Area = LastSizeView::new(text);
    let layout = LinearLayout::vertical()
        .child(panel("Filter", filters))
        .child(TextView::new(muted(format!("Logs from {}", client.base_url()))).with_name(STATUS))
        .child(area.with_name(AREA).full_height());
    Box::new(layout)
}

/// The filters, with `host`, `window` and `level` selected: two rows in the wide layout, three
/// in the narrow one.
fn filters(layout: Layout, host: String, window: Window, level: Level) -> LinearLayout {
    let mut windows = popup();
    for window in Window::ALL {
        windows.add_item(window.label(), window);
    }
    let window_index = Window::ALL
        .iter()
        .position(|each| *each == window)
        .unwrap_or(0);
    let mut levels = popup();
    for level in Level::ALL {
        levels.add_item(level.label(), level);
    }
    let level_index = Level::ALL
        .iter()
        .position(|each| *each == level)
        .unwrap_or(0);
    let host = pair(
        "Host ",
        field()
            .content(host)
            .on_submit(|siv, _| reload(siv))
            .with_name(HOST)
            .fixed_width(14),
    );
    let window = pair(
        "  Window",
        windows
            .selected(window_index)
            .on_submit(|siv, _: &Window| reload(siv))
            .with_name(WINDOW),
    );
    let level = pair(
        "  Level",
        levels
            .selected(level_index)
            .on_submit(|siv, _: &Level| reload(siv))
            .with_name(LEVEL),
    );
    let boot = pair(
        "Boot",
        popup::<Option<String>>()
            .item("any boot", None)
            .on_submit(|siv, _: &Option<String>| reload(siv))
            .with_name(BOOT),
    );
    let source = pair(
        "  Source",
        popup::<Option<String>>()
            .item("all sources", None)
            .on_submit(|siv, _: &Option<String>| reload(siv))
            .with_name(SOURCE),
    );
    let search = field()
        .on_submit(|siv, _| reload(siv))
        .with_name(SEARCH)
        .fixed_width(24);
    let tail = TextView::new(tail_label(false)).no_wrap().with_name(TAIL);
    match layout {
        Layout::Wide => LinearLayout::vertical()
            .child(
                LinearLayout::horizontal()
                    .child(host)
                    .child(window)
                    .child(level)
                    .child(DummyView.full_width())
                    .child(tail),
            )
            .child(
                LinearLayout::horizontal()
                    .child(boot)
                    .child(source)
                    .child(pair("  Search ", search)),
            ),
        Layout::Narrow => LinearLayout::vertical()
            .child(
                LinearLayout::horizontal()
                    .child(host)
                    .child(window)
                    .child(level),
            )
            .child(LinearLayout::horizontal().child(boot).child(source))
            .child(
                LinearLayout::horizontal()
                    .child(pair("Search ", search))
                    .child(DummyView.full_width())
                    .child(tail),
            ),
    }
}

/// A muted label, then its control.
fn pair(label: &str, control: impl View) -> LinearLayout {
    LinearLayout::horizontal()
        .child(TextView::new(muted(label)).no_wrap())
        .child(control)
}

/// "● live tail on · Ctrl+T" or "○ live tail off · Ctrl+T".
fn tail_label(is_on: bool) -> StyledString {
    let mut text = if is_on {
        coloured("● live tail on", LIVE)
    } else {
        muted("○ live tail off")
    };
    text.append(muted(" · Ctrl+T"));
    text
}

fn draw_tail_label(siv: &mut Cursive, is_on: bool) {
    siv.call_on_name(TAIL, |view: &mut TextView| {
        view.set_content(tail_label(is_on));
    });
}

fn field_text(siv: &mut Cursive, name: &str) -> String {
    siv.call_on_name(name, |view: &mut EditView| {
        view.get_content().trim().to_owned()
    })
    .unwrap_or_default()
}

fn selected<T: Clone + Send + Sync + 'static>(siv: &mut Cursive, name: &str) -> Option<T> {
    siv.call_on_name(name, |select: &mut SelectView<T>| {
        select.selection().map(|item| (*item).clone())
    })
    .flatten()
}

/// The filter of the fields, or `None` without a host.
fn filter(siv: &mut Cursive) -> Option<Filter> {
    let host = field_text(siv, HOST);
    if host.is_empty() {
        return None;
    }
    let window = selected(siv, WINDOW).unwrap_or(Window::Hour1);
    let level = selected(siv, LEVEL).unwrap_or(Level::All);
    let state = logs_state(siv);
    state.host = Some(host.clone());
    state.window = window;
    state.level = level;
    Some(Filter {
        host,
        window,
        boot: selected::<Option<String>>(siv, BOOT).flatten(),
        source: selected::<Option<String>>(siv, SOURCE).flatten(),
        level,
        text: field_text(siv, SEARCH),
    })
}

fn set_status(siv: &mut Cursive, text: impl Into<StyledString>) {
    let text = text.into();
    siv.call_on_name(STATUS, |view: &mut TextView| view.set_content(text));
}

/// Runs `work` with the logs client on a worker thread, then `done` with its outcome.
fn spawn<T: Send + 'static>(
    siv: &mut Cursive,
    work: impl FnOnce(&LogsClient) -> Result<T, Error> + Send + 'static,
    done: impl FnOnce(&mut Cursive, Result<T, Error>) + Send + 'static,
) {
    let Some(client) = client(siv) else { return };
    super::state(siv).requests += 1;
    super::draw_status(siv);
    let sink = siv.cb_sink().clone();
    std::thread::spawn(move || {
        let outcome = work(&client);
        // Fails only once the UI is gone.
        let _ = sink.send(Box::new(move |siv: &mut Cursive| {
            super::state(siv).requests -= 1;
            super::draw_status(siv);
            done(siv, outcome);
        }));
    });
}

/// Runs the search of the fields (and lists the host's boots and sources if the host changed).
pub fn reload(siv: &mut Cursive) {
    if client(siv).is_none() {
        return;
    }
    stop_tail(siv);
    let Some(filter) = filter(siv) else {
        set_status(siv, "Type the console's hostname.");
        return;
    };
    if logs_state(siv).listed_host.as_deref() == Some(&filter.host) {
        draw_choices(siv);
    } else {
        list_choices(siv, filter.host.clone());
    }
    set_status(siv, muted("Searching…"));
    spawn(
        siv,
        move |client| client.entries(&filter, QUERY_LIMIT),
        |siv, outcome| match outcome {
            Ok(entries) => {
                let count = entries.len();
                let status = if count == QUERY_LIMIT {
                    format!(
                        "The latest {count} entries (narrow the filters to see older ones) · \
                         Ctrl+T: live tail"
                    )
                } else {
                    format!("{count} entries · Ctrl+T: live tail")
                };
                set_status(siv, muted(status));
                logs_state(siv).entries = entries.into();
                draw_entries(siv);
            }
            Err(error) => set_status(siv, error_text(&error)),
        },
    );
}

/// The width of the text area for the entries, as last laid out.
fn text_cols(siv: &mut Cursive) -> usize {
    siv.call_on_name(AREA, |area: &mut Area| area.size.x)
        .unwrap_or(0)
        .saturating_sub(SCROLLBAR_COLS)
}

/// Redraws the entries after the text area changed width.
pub fn tick(siv: &mut Cursive) {
    let cols = text_cols(siv);
    let state = logs_state(siv);
    if cols != state.drawn_cols && !state.entries.is_empty() {
        draw_entries(siv);
    }
}

/// Draws all the entries, wrapped to the text area.
fn draw_entries(siv: &mut Cursive) {
    let tz = super::timezone(siv);
    let cols = text_cols(siv);
    let state = logs_state(siv);
    state.drawn_cols = cols;
    let mut text = StyledString::new();
    for entry in &state.entries {
        text.append(entry_line(entry, &tz, cols));
    }
    siv.call_on_name(TEXT, |view: &mut TextView| view.set_content(text));
    siv.call_on_name(SCROLL, |scroll: &mut ScrollView<NamedView<TextView>>| {
        // Nothing listens to scrolling.
        drop(scroll.scroll_to_bottom());
    });
}

fn error_text(error: &Error) -> StyledString {
    coloured(format!("▲ {error}"), ALERT)
}

/// Fetches the boots and sources of `host`.
fn list_choices(siv: &mut Cursive, host: String) {
    let listed = host.clone();
    spawn(
        siv,
        move |client| Ok((client.boots(&host)?, client.sources(&host)?)),
        move |siv, outcome| match outcome {
            Ok((boots, sources)) => {
                let state = logs_state(siv);
                state.listed_host = Some(listed);
                state.boots = boots;
                state.sources = sources;
                draw_choices(siv);
            }
            Err(error) => set_status(siv, error_text(&error)),
        },
    );
}

/// Fills the boot and source choices, keeping the selected ones.
fn draw_choices(siv: &mut Cursive) {
    let tz = super::timezone(siv);
    let state = logs_state(siv);
    let mut boots = vec![(StyledString::plain("any boot"), None)];
    for (index, boot) in state.boots.iter().enumerate() {
        let current = if index == 0 { " (latest)" } else { "" };
        let label = format!(
            "{} to {}{current}",
            boot.first
                .to_zoned_datetime(tz.clone())
                .strftime("%a %b %-d %H:%M"),
            boot.last.to_zoned_datetime(tz.clone()).strftime("%H:%M"),
        );
        boots.push((StyledString::plain(label), Some(boot.id.clone())));
    }
    let mut sources = vec![(StyledString::plain("all sources"), None)];
    sources.extend(
        state
            .sources
            .iter()
            .map(|source| (StyledString::plain(source.as_str()), Some(source.clone()))),
    );
    for (name, items) in [(BOOT, boots), (SOURCE, sources)] {
        siv.call_on_name(name, |select: &mut SelectView<Option<String>>| {
            super::dashboard::replace_items(select, items, PartialEq::eq);
        });
    }
}

/// How an entry of a syslog priority looks.
struct LevelLook {
    /// "ERR", "WRN", "NOT", "inf" or "dbg".
    tag: &'static str,
    tag_style: Style,
    message_style: Style,
}

fn level_look(priority: Option<u8>) -> LevelLook {
    let look = |tag, tag_style: Style, message_style: Style| LevelLook {
        tag,
        tag_style,
        message_style,
    };
    match priority {
        Some(0..=3) => look("ERR", ALERT.into(), ALERT.into()),
        Some(4) => look("WRN", WARN.into(), WARN.into()),
        Some(5) => look("NOT", LIVE.into(), Style::none()),
        Some(7) => {
            let dim = Style {
                effects: Effects::only(Effect::Dim),
                color: ColorStyle::front(MUTED),
            };
            look("dbg", dim, MUTED.into())
        }
        _ => look("inf", MUTED.into(), Style::none()),
    }
}

/// One entry: local time, level tag, source and message. A message wider than the text area
/// (`cols` wide) continues under the message column.
fn entry_line(entry: &Entry, tz: &TimeZone, cols: usize) -> StyledString {
    let LevelLook {
        tag,
        tag_style,
        message_style,
    } = level_look(entry.priority);
    let mut line = muted(
        entry
            .time
            .to_zoned_datetime(tz.clone())
            .strftime("%m-%d %H:%M:%S  ")
            .to_string(),
    );
    line.append_styled(format!("{tag}  "), tag_style);
    line.append(badge::bold(format!(
        "{}  ",
        fit(&entry.source, SOURCE_COLS)
    )));
    let message = strip_escapes(&entry.message);
    let message_cols = cols.saturating_sub(MESSAGE_START_COLS);
    if message_cols < MIN_MESSAGE_COLS {
        line.append_styled(format!("{message}\n"), message_style);
        return line;
    }
    let indent = " ".repeat(MESSAGE_START_COLS);
    for (index, part) in wrap(&message, message_cols).into_iter().enumerate() {
        if index > 0 {
            line.append_plain(&indent);
        }
        line.append_styled(format!("{part}\n"), message_style);
    }
    line
}

/// `text` without terminal escape sequences (CSI such as colours, OSC such as titles) and with
/// other control characters as spaces.
fn strip_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(if c.is_control() { ' ' } else { c });
            continue;
        }
        match chars.next() {
            // CSI: parameters and intermediates, up to a final byte from '@' to '~'.
            Some('[') => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            // OSC, DCS and the like: up to BEL or ST (ESC \).
            Some(']' | 'P' | '_' | '^') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' {
                        break;
                    }
                    if c == '\x1b' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            // Any other escape is two characters long.
            _ => {}
        }
    }
    out
}

/// `text` in lines of at most `cols` characters, broken at spaces where it can.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest: Vec<char> = text.chars().collect();
    while rest.len() > cols {
        let cut = rest[..=cols]
            .iter()
            .rposition(|c| *c == ' ')
            .filter(|space| *space > 0)
            .unwrap_or(cols);
        lines.push(rest[..cut].iter().collect::<String>().trim_end().to_owned());
        let next = if rest.get(cut) == Some(&' ') {
            cut + 1
        } else {
            cut
        };
        rest.drain(..next);
    }
    lines.push(rest.into_iter().collect());
    lines
}

/// Stops the live tail, if it runs.
pub fn stop_tail(siv: &mut Cursive) {
    if let Some(stop) = logs_state(siv).tail_stop.take() {
        stop.store(true, Ordering::Relaxed);
        draw_tail_label(siv, false);
    }
}

/// Starts the live tail, or stops it.
pub fn toggle_tail(siv: &mut Cursive) {
    if logs_state(siv).tail_stop.is_some() {
        stop_tail(siv);
        set_status(siv, muted("Live tail stopped."));
        return;
    }
    let Some(client) = client(siv) else { return };
    let Some(filter) = filter(siv) else {
        set_status(siv, "Type the console's hostname.");
        return;
    };
    let stop = Arc::new(AtomicBool::new(false));
    let state = logs_state(siv);
    state.tail_stop = Some(stop.clone());
    state.entries.clear();
    draw_entries(siv);
    draw_tail_label(siv, true);
    set_status(
        siv,
        coloured(
            format!(
                "Live tail of {} (from the {}): Ctrl+T stops it",
                filter.host,
                TAIL_START.label()
            ),
            OK,
        ),
    );
    let sink = siv.cb_sink().clone();
    std::thread::spawn(move || {
        let each_stop = stop.clone();
        let each_sink = sink.clone();
        let outcome = client.tail(&filter, TAIL_START, |entry| {
            if each_stop.load(Ordering::Relaxed) {
                return false;
            }
            let stop = each_stop.clone();
            each_sink
                .send(Box::new(move |siv: &mut Cursive| {
                    if !stop.load(Ordering::Relaxed) {
                        add_tail_entry(siv, entry);
                    }
                }))
                .is_ok()
        });
        // Fails only once the UI is gone.
        let _ = sink.send(Box::new(move |siv: &mut Cursive| {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            stop_tail(siv);
            match outcome {
                Ok(()) => set_status(siv, muted("The live tail ended.")),
                Err(error) => set_status(siv, error_text(&error)),
            }
        }));
    });
}

fn add_tail_entry(siv: &mut Cursive, entry: Entry) {
    let tz = super::timezone(siv);
    let cols = text_cols(siv);
    let line = entry_line(&entry, &tz, cols);
    let entries = &mut logs_state(siv).entries;
    entries.push_back(entry);
    if entries.len() <= TAIL_MAX_LINES {
        siv.call_on_name(TEXT, |view: &mut TextView| view.append(line));
        return;
    }
    entries.pop_front();
    draw_entries(siv);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes() {
        assert_eq!(strip_escapes("\x1b[1;31mred\x1b[0m text"), "red text");
        assert_eq!(strip_escapes("\x1b]0;title\x07after"), "after");
        assert_eq!(strip_escapes("\x1b]8;;url\x1b\\link"), "link");
        assert_eq!(strip_escapes("tab\there"), "tab here");
        // An escape at the very end.
        assert_eq!(strip_escapes("end\x1b"), "end");
        assert_eq!(strip_escapes("end\x1b["), "end");
    }

    #[test]
    fn wrapping() {
        assert_eq!(wrap("short", 10), ["short"]);
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), [""]);
    }
}
