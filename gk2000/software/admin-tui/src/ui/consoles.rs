//! Consoles: their contact, tokens (shown once) and play upload.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

use cursive::Cursive;
use cursive::View;
use cursive::style::ColorStyle;
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::views::{DummyView, EditView, LinearLayout, SelectView, TextView};
use gamekid_admin_api::format::{self, ConsoleState};
use gamekid_admin_api::{Console, ConsoleList, ConsoleToken, Epoch, SKEW_WARNING_S};
use gamekid_admin_client::Client;
use jiff::tz::TimeZone;

use super::badge::{self, coloured, fit, muted};
use super::dashboard::replace_items;
use super::theme::{ALERT, DIALOG, FIELD, OK, TEXT, WARN};
use super::{
    Layout, Tone, Yes, add_dialog, add_modal, confirm, dialog, field, form_error, form_request,
    panel, request, set_form_error,
};

const LIST: &str = "consoles-list";
const HEADER: &str = "consoles-header";
const INSPECTOR: &str = "consoles-inspector";
const NEW_NAME: &str = "consoles-new-name";
const TOKEN_PATH: &str = "consoles-token-path";
const TOKEN_TEXT: &str = "consoles-token-text";
/// Only the owner may read a saved token.
const TOKEN_FILE_MODE: u32 = 0o600;
/// Widths of the columns.
const STATE_COLS: usize = 16;
const LAST_COLS: usize = 20;
const CLOCK_COLS: usize = 14;
const TOKEN_COLS: usize = 9;

const ABOUT: &str = "A console sends its play every 30 s while it is on. \"offline\" means that it \
    has not called for 2 min: this is normal at night. A new token replaces the console's old \
    one (same console, same play history). Revoke locks a console out.";

/// A console and the logs of play that it sent.
struct Row {
    console: Console,
    epochs: Vec<Epoch>,
}

pub fn view(layout: Layout) -> impl View + use<> {
    let list = SelectView::<Row>::new()
        .on_submit(|siv, row: &Row| actions(siv, &row.console))
        .on_select(draw_inspector)
        .with_name(LIST);
    let table = LinearLayout::vertical()
        .child(TextView::new("").no_wrap().with_name(HEADER))
        .child(list)
        .child(DummyView)
        .child(TextView::new("").with_name(INSPECTOR));
    let mut content = LinearLayout::vertical().child(panel("Consoles", table));
    if layout == Layout::Wide {
        content.add_child(panel("About consoles", TextView::new(muted(ABOUT))));
    }
    content.scrollable()
}

pub fn reload(siv: &mut Cursive) {
    request(siv, Client::consoles, draw);
}

/// The widths of the name column.
fn name_cols(list: &ConsoleList) -> usize {
    list.consoles
        .iter()
        .map(|console| console.name.chars().count())
        .max()
        .unwrap_or(0)
        .max("Console".len() - 1)
}

fn draw(siv: &mut Cursive, list: ConsoleList) {
    let now = super::service_now(siv);
    let tz = super::timezone(siv);
    let layout = super::layout(siv);
    let name_cols = name_cols(&list);
    let header = header(name_cols, layout);
    let rows: Vec<(StyledString, Row)> = list
        .consoles
        .into_iter()
        .map(|console| {
            let epochs: Vec<Epoch> = list
                .epochs
                .iter()
                .filter(|epoch| epoch.device_id == console.id)
                .cloned()
                .collect();
            let row = Row { console, epochs };
            (row_label(&row, name_cols, layout, now, &tz), row)
        })
        .collect();
    let is_empty = rows.is_empty();
    let mut selected = None;
    siv.call_on_name(LIST, |select: &mut SelectView<Row>| {
        replace_items(select, rows, |a, b| a.console.id == b.console.id);
        selected = select.selection();
    });
    siv.call_on_name(HEADER, |view: &mut TextView| view.set_content(header));
    if let Some(row) = selected {
        draw_inspector(siv, &row);
    } else {
        let text = if is_empty {
            muted("No consoles yet: n adds one.")
        } else {
            StyledString::new()
        };
        siv.call_on_name(INSPECTOR, |view: &mut TextView| view.set_content(text));
    }
    super::refocus(siv);
}

fn header(name_cols: usize, layout: Layout) -> StyledString {
    let text = format!(
        "  {} {} {} {}",
        fit("Console", name_cols + 1),
        fit("State", STATE_COLS),
        fit("Last heard", LAST_COLS),
        fit("Clock", CLOCK_COLS),
    );
    match layout {
        Layout::Wide => muted(format!("{text} {} Play received", fit("Token", TOKEN_COLS))),
        Layout::Narrow => muted(text),
    }
}

fn row_label(row: &Row, name_cols: usize, layout: Layout, now: f64, tz: &TimeZone) -> StyledString {
    let console = &row.console;
    let state = format::console_state(console, now);
    let glyph = badge::console_glyph(state);
    let state = match state {
        ConsoleState::Online => "online",
        ConsoleState::Offline { .. } => "offline",
        ConsoleState::NeverConnected => "never connected",
    };
    let last = console.last_seen.map_or_else(
        || "–".to_owned(),
        |at| {
            format!(
                "{} ({})",
                format::ago(now - at),
                format::moment(at, now, tz)
            )
        },
    );
    let mut label = glyph;
    label.append(badge::bold(format!(" {} ", fit(&console.name, name_cols))));
    label.append_plain(format!(
        " {} {} ",
        fit(state, STATE_COLS),
        fit(&last, LAST_COLS)
    ));
    label.append(clock(console));
    if layout == Layout::Wide {
        label.append(token(console));
        label.append(play_received(&row.epochs));
    }
    label
}

/// "ok", "▲ 3 min ahead" or "–" (never heard), [`CLOCK_COLS`] wide plus a space.
fn clock(console: &Console) -> StyledString {
    let Some(skew_s) = console.skew_s else {
        return StyledString::plain(fit("–", CLOCK_COLS + 1));
    };
    if skew_s.abs() <= SKEW_WARNING_S {
        return coloured(fit("ok", CLOCK_COLS + 1), OK);
    }
    let direction = if skew_s > 0.0 { "ahead" } else { "behind" };
    let text = format!("▲ {} {direction}", format::duration(skew_s.abs()));
    coloured(fit(&text, CLOCK_COLS + 1), WARN)
}

/// "active" or "▲ revoked", [`TOKEN_COLS`] wide plus a space.
fn token(console: &Console) -> StyledString {
    if console.has_token {
        StyledString::plain(fit("active", TOKEN_COLS + 1))
    } else {
        coloured(fit("▲ revoked", TOKEN_COLS + 1), ALERT)
    }
}

/// "all 21 segments", "▲ 3 segments missing" or "none yet".
fn play_received(epochs: &[Epoch]) -> StyledString {
    let highest: u64 = epochs.iter().map(|epoch| epoch.highest_seq).sum();
    let missing: u64 = epochs
        .iter()
        .map(|epoch| epoch.highest_seq.saturating_sub(epoch.acked_seq))
        .sum();
    match (highest, missing) {
        (0, _) => muted("none yet"),
        (_, 0) => StyledString::plain(format!("all {highest} segments")),
        (_, 1) => coloured("▲ 1 segment missing", WARN),
        _ => coloured(format!("▲ {missing} segments missing"), WARN),
    }
}

/// The lines under the table: the selected console's id, creation, play logs and problems.
fn draw_inspector(siv: &mut Cursive, row: &Row) {
    let now = super::service_now(siv);
    let tz = super::timezone(siv);
    let layout = super::layout(siv);
    // One column less than the panel's text: a full line would wrap its newline.
    let rule_cols = super::content_cols(siv).saturating_sub(super::PANEL_COLS + 1);
    let console = &row.console;
    let mut text = muted(format!("{}\n", "─".repeat(rule_cols)));
    text.append(badge::bold(&console.name));
    text.append_plain(format!(
        " · id {} · added {}",
        console.id,
        format::moment(console.created_at, now, &tz)
    ));
    for epoch in &row.epochs {
        text.append_plain(format!(
            " · play log {}: {} of {} segments received",
            epoch.epoch, epoch.acked_seq, epoch.highest_seq
        ));
    }
    if layout == Layout::Narrow {
        text.append_plain("\nToken ");
        if console.has_token {
            text.append_plain("active");
        } else {
            text.append_styled("▲ revoked", ALERT);
        }
        text.append_plain(" · play received: ");
        text.append(play_received(&row.epochs));
    }
    for problem in badge::console_problems(console) {
        text.append_plain("\n");
        text.append(problem);
    }
    text.append(muted("\nEnter: new token or revoke · n: add a console"));
    siv.call_on_name(INSPECTOR, |view: &mut TextView| view.set_content(text));
}

/// Asks for the name of a new console, then shows its token.
pub fn add(siv: &mut Cursive) {
    let submit = |siv: &mut Cursive| {
        let name = siv
            .call_on_name(NEW_NAME, |view: &mut EditView| {
                view.get_content().trim().to_owned()
            })
            .unwrap_or_default();
        if name.is_empty() {
            set_form_error(siv, "A console needs a name.");
            return;
        }
        let console = name.clone();
        form_request(
            siv,
            move |client| client.create_console(&name),
            move |siv, token| {
                super::close_layer(siv, NEW_NAME);
                reload(siv);
                super::refresh(siv);
                show_token(siv, &console, &token);
            },
        );
    };
    let name_field = field()
        .on_submit(move |siv, _| submit(siv))
        .with_name(NEW_NAME)
        .fixed_width(20);
    let content = LinearLayout::vertical()
        .child(TextView::new(
            "Name of the new console (its hostname, e.g. gk3000):",
        ))
        .child(name_field)
        .child(DummyView)
        .child(form_error());
    let dialog = dialog(content)
        .title("Add a console")
        .dismiss_button("Cancel")
        .button("Add", submit);
    add_dialog(siv, dialog);
}

fn actions(siv: &mut Cursive, console: &Console) {
    let (renew, revoke) = (console.clone(), console.clone());
    let text = format!(
        "{} ({}). A new token replaces the old one; revoking locks the console out.",
        console.name, console.id
    );
    let mut dialog = dialog(TextView::new(text))
        .title(console.name.clone())
        .button("New token", move |siv| {
            siv.pop_layer();
            renew_token(siv, renew.clone());
        });
    if console.has_token {
        dialog.add_button(coloured("Revoke", ALERT), move |siv| {
            siv.pop_layer();
            revoke_token(siv, revoke.clone());
        });
    }
    add_dialog(siv, dialog.dismiss_button("Cancel"));
}

fn renew_token(siv: &mut Cursive, console: Console) {
    confirm(
        siv,
        format!("New token for {}?", console.name),
        "Its current token stops working at once.",
        Yes::new("New token", Tone::Normal),
        move |siv| {
            let (id, name) = (console.id.clone(), console.name.clone());
            request(
                siv,
                move |client| client.renew_token(&id),
                move |siv, token| {
                    reload(siv);
                    show_token(siv, &name, &token);
                },
            );
        },
    );
}

fn revoke_token(siv: &mut Cursive, console: Console) {
    confirm(
        siv,
        format!("Revoke {}'s token?", console.name),
        "The console can no longer connect.",
        Yes::new("Revoke", Tone::Destructive),
        move |siv| {
            let id = console.id.clone();
            request(
                siv,
                move |client| client.revoke_console(&id),
                |siv, ()| {
                    reload(siv);
                    super::refresh(siv);
                    super::notify(siv, "Token revoked: that console can no longer connect.");
                },
            );
        },
    );
}

/// Shows a new token: only now, with a way to save it to a file.
fn show_token(siv: &mut Cursive, console: &str, token: &ConsoleToken) {
    let lines = format::admin_toml(&token.service_url, &token.token);
    let band = StyledString::styled(
        " This token is shown only now. ",
        ColorStyle::new(DIALOG, WARN),
    );
    let mut text = StyledString::plain(format!(
        "Put these lines in {console}'s /etc/gamekid/admin.toml\n\
         (most terminals select text with Shift and the mouse), or save them to a file:\n\n"
    ));
    text.append(badge::strong(StyledString::styled(
        lines.clone(),
        ColorStyle::new(TEXT, FIELD),
    )));
    let save_lines = lines.clone();
    let content = LinearLayout::vertical()
        .child(TextView::new(badge::strong(band)))
        .child(DummyView)
        .child(TextView::new(text).with_name(TOKEN_TEXT))
        .child(DummyView)
        .child(
            LinearLayout::horizontal()
                .child(TextView::new("Save to: "))
                .child(field().with_name(TOKEN_PATH).fixed_width(40)),
        )
        .child(form_error());
    let dialog = dialog(content)
        .title(format!("Token for {console}"))
        .button("Save to file", move |siv| save_token(siv, &save_lines))
        .button("Done", |siv| {
            confirm(
                siv,
                "Close the token?",
                "The token will not be shown again.",
                Yes::new("Close", Tone::Destructive),
                |siv| super::close_layer(siv, TOKEN_TEXT),
            );
        });
    // No Esc: closing loses the token, so it goes through "Done".
    add_modal(siv, dialog);
}

fn save_token(siv: &mut Cursive, lines: &str) {
    let path = siv
        .call_on_name(TOKEN_PATH, |view: &mut EditView| {
            view.get_content().trim().to_owned()
        })
        .unwrap_or_default();
    if path.is_empty() {
        set_form_error(siv, "Type the path of a new file first.");
        return;
    }
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(TOKEN_FILE_MODE)
        .open(&path)
        .and_then(|mut file| file.write_all(lines.as_bytes()));
    match written {
        Ok(()) => {
            super::clear_form_error(siv);
            super::notify(siv, &format!("Saved to {path} (readable by you only)."));
        }
        Err(error) => set_form_error(siv, &format!("Cannot write {path}: {error}")),
    }
}
