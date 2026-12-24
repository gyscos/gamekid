//! The login dialog: the service's URL and the parents' password.

use cursive::Cursive;
use cursive::traits::{Nameable, Resizable};
use cursive::views::{EditView, LinearLayout, ListView, TextView};
use gamekid_admin_client::Client;

use super::badge::coloured;
use super::theme::ALERT;
use super::{add_modal, dialog, field};

const URL: &str = "login-url";
const PASSWORD: &str = "login-password";
const MESSAGE: &str = "login-message";

/// Shows the login dialog; with `password`, logs in at once.
pub fn show(siv: &mut Cursive, password: Option<String>) {
    add(siv);
    let url = super::state(siv).config.url.clone();
    if let Some(password) = password.filter(|_| !url.is_empty()) {
        log_in(siv, url, password);
    }
}

/// Shows the login dialog with a message.
pub fn show_with_error(siv: &mut Cursive, message: &str) {
    add(siv);
    set_message(siv, message);
}

fn add(siv: &mut Cursive) {
    let url = super::state(siv).config.url.clone();
    let fields = ListView::new()
        .child(
            "Service URL",
            field()
                .content(url)
                .on_submit(|siv, _| focus_password(siv))
                .with_name(URL)
                .fixed_width(40),
        )
        .child(
            "Password",
            field()
                .secret()
                .on_submit(|siv, _| submit(siv))
                .with_name(PASSWORD)
                .fixed_width(40),
        );
    let dialog = dialog(
        LinearLayout::vertical()
            .child(fields)
            .child(TextView::new("").with_name(MESSAGE)),
    )
    .title("GameKid parents' service")
    .button("Log in", submit)
    .button("Quit", Cursive::quit);
    add_modal(siv, dialog);
    if !super::state(siv).config.url.is_empty() {
        focus_password(siv);
    }
}

fn focus_password(siv: &mut Cursive) {
    // The field exists: it was just added.
    drop(siv.focus_name(PASSWORD));
}

fn set_message(siv: &mut Cursive, message: &str) {
    let text = coloured(message, ALERT);
    siv.call_on_name(MESSAGE, |view: &mut TextView| view.set_content(text));
}

fn submit(siv: &mut Cursive) {
    let read = |siv: &mut Cursive, name: &str| {
        siv.call_on_name(name, |view: &mut EditView| view.get_content().to_string())
            .unwrap_or_default()
    };
    let url = read(siv, URL).trim().to_owned();
    let password = read(siv, PASSWORD);
    if url.is_empty() {
        set_message(
            siv,
            "Type the service's URL, e.g. http://nas.example:30470.",
        );
        return;
    }
    log_in(siv, url, password);
}

/// Logs in on a worker thread; opens the main screen, or says why it failed.
fn log_in(siv: &mut Cursive, url: String, password: String) {
    set_message(siv, "Logging in…");
    let sink = siv.cb_sink().clone();
    std::thread::spawn(move || {
        let outcome = Client::log_in(&url, &password);
        // Fails only once the UI is gone.
        let _ = sink.send(Box::new(move |siv: &mut Cursive| match outcome {
            Ok(client) => super::start_session(siv, client),
            Err(error) => set_message(siv, &error.to_string()),
        }));
    });
}
