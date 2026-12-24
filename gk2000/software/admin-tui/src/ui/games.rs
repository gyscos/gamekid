//! Games: every game of the consoles, which are enabled, for whom, and what happens to a paused one
//! when another player logs in.

use cursive::Cursive;
use cursive::View;
use cursive::event::{Event, EventResult};
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::views::{
    Checkbox, DummyView, LinearLayout, NamedView, OnEventView, RadioButton, RadioGroup, ScrollView,
    SelectView, TextView,
};
use gamekid_admin_api::{Dashboard, GameEdit, GameList, GameState, Likelihood, Rating};
use gamekid_admin_client::Client;
use gamekid_core::{Access, Audience, GameKey, Handover, Player, PlayerId};

use super::badge::{self, bold, coloured, fit, muted};
use super::dashboard::replace_items;
use super::theme::{OK, WARN};
use super::{
    Layout, Tone, Yes, add_dialog, confirm, dialog, field, form_error, form_request, heading,
    panel, popup, request, set_form_error,
};

const LIST: &str = "games-list";
const HEADER: &str = "games-header";
const COUNT: &str = "games-count";
const INSPECTOR: &str = "games-inspector";
const SCOPE: &str = "games-scope";
const SYSTEM: &str = "games-system";
const SUITS: &str = "games-suits";
const SEARCH: &str = "games-search";
const PLAYER_LIST: &str = "games-player-list";
const PLAYER_SEARCH: &str = "games-player-search";
const PLAYER_COUNT: &str = "games-player-count";
const WHO_ONLY: &str = "game-who-only";
const HANDOVER_CONTINUE: &str = "game-handover-continue";
const HANDOVER_CLOSE: &str = "game-handover-close";

/// Widths of the columns.
const SYSTEM_COLS: usize = 16;
const STATE_COLS: usize = 16;
/// Each of the rating's columns.
const RATING_COLS: usize = 4;
const SUITS_COLS: usize = 20;
const MIN_NAME_COLS: usize = 28;
const MAX_NAME_COLS: usize = 60;
const MAX_PLAYER_COLS: usize = 10;
const SCOPE_COLS: usize = 12;
const PLAYER_LIST_ROWS: usize = 16;
const PLAYER_NAME_COLS: usize = 44;
/// The width of the search fields.
const SEARCH_COLS: usize = 24;

/// Which games the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Scope {
    #[default]
    Enabled,
    All,
}

/// What the games must suit, by their rating. Unrated games suit nothing but `Any`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Suits {
    #[default]
    Any,
    /// The console's own controls, and its N100.
    Console(Likelihood),
    /// An Xbox controller on the console.
    XboxController(Likelihood),
}

impl Suits {
    /// The choices of the popup.
    const ALL: [Self; 5] = [
        Self::Any,
        Self::Console(Likelihood::Yes),
        Self::Console(Likelihood::Maybe),
        Self::XboxController(Likelihood::Yes),
        Self::XboxController(Likelihood::Maybe),
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Any => "Any rating",
            Self::Console(Likelihood::Yes) => "gk2000: likely",
            Self::Console(_) => "gk2000: possible",
            Self::XboxController(Likelihood::Yes) => "Xbox pad: likely",
            Self::XboxController(_) => "Xbox pad: possible",
        }
    }

    fn accepts(self, rating: Option<&Rating>) -> bool {
        let is_at_least = |least: Likelihood, pad: fn(&Rating) -> Likelihood| {
            rating.is_some_and(|rating| pad(rating) >= least && rating.n100 >= least)
        };
        match self {
            Self::Any => true,
            Self::Console(least) => is_at_least(least, |rating| rating.controls),
            Self::XboxController(least) => is_at_least(least, |rating| rating.xbox),
        }
    }
}

/// What the tab keeps while the session is open.
#[derive(Debug, Default)]
pub struct GamesState {
    games: Vec<GameState>,
    is_loaded: bool,
    /// The tab was just opened: its list gets the focus once it has games.
    is_focus_due: bool,
    filter: Filter,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Filter {
    scope: Scope,
    /// Only this system's games.
    system: Option<String>,
    suits: Suits,
    /// See [`is_match`].
    search: String,
}

impl Filter {
    fn accepts(&self, state: &GameState) -> bool {
        (self.scope == Scope::All || state.access.is_some())
            && self
                .system
                .as_ref()
                .is_none_or(|system| system == &state.system)
            && self.suits.accepts(state.rating.as_ref())
            && is_match(state, &self.search)
    }
}

/// The field of a rating that a search term names.
fn rated_field(name: &str) -> Option<fn(&Rating) -> Likelihood> {
    match name {
        "controls" => Some(|rating| rating.controls),
        "xbox" => Some(|rating| rating.xbox),
        "n100" => Some(|rating| rating.n100),
        _ => None,
    }
}

/// Whether the game matches every word of `search`, in any order and case: a word of its name, or a
/// rating such as `controls:yes` or `n100:yes,maybe`.
fn is_match(state: &GameState, search: &str) -> bool {
    let name = state.game.name.to_lowercase();
    search.to_lowercase().split_whitespace().all(|word| {
        let rated = word
            .split_once(':')
            .and_then(|(field, values)| Some((rated_field(field)?, values)));
        let Some((field, values)) = rated else {
            return name.contains(word);
        };
        state.rating.as_ref().is_some_and(|rating| {
            values
                .split(',')
                .any(|value| value == field(rating).as_str())
        })
    })
}

fn is_installed(state: &GameState) -> bool {
    state.installs.iter().any(|install| install.is_installed)
}

/// What the parents usually want for a paused game: one that only some players see is private.
fn default_handover(audience: &Audience) -> Handover {
    match audience {
        Audience::Everyone => Handover::Continue,
        Audience::Only(_) => Handover::Close,
    }
}

/// The access after `player` is added to a game or taken out of it; `None` switches it off. A game
/// for everyone stays as it is.
fn toggled(access: Option<&Access>, player: &PlayerId) -> Option<Access> {
    let Some(access) = access else {
        let audience = Audience::Only(vec![player.clone()]);
        let handover = default_handover(&audience);
        return Some(Access { audience, handover });
    };
    let Audience::Only(players) = &access.audience else {
        return Some(access.clone());
    };
    let mut players = players.clone();
    if players.contains(player) {
        players.retain(|other| other != player);
    } else {
        players.push(player.clone());
    }
    (!players.is_empty()).then_some(Access {
        audience: Audience::Only(players),
        handover: access.handover,
    })
}

/// The edits that give `to` every game that `from` sees and others don't.
fn copied(games: &[GameState], from: &PlayerId, to: &PlayerId) -> Vec<GameEdit> {
    games
        .iter()
        .filter_map(|state| {
            let access = state.access.as_ref()?;
            let Audience::Only(players) = &access.audience else {
                return None;
            };
            let is_new = players.contains(from) && !players.contains(to);
            is_new.then(|| GameEdit {
                key: state.game.key(),
                access: toggled(Some(access), to),
            })
        })
        .collect()
}

/// Gives the player `to` the games of `from`.
pub fn copy_games(siv: &mut Cursive, from: PlayerId, to: PlayerId) {
    request(
        siv,
        move |client| {
            let edits = copied(&client.games()?.games, &from, &to);
            if edits.is_empty() {
                return Ok(());
            }
            client.edit_games(edits)
        },
        |_, ()| {},
    );
}

// The tab

pub fn view(siv: &mut Cursive) -> Box<dyn View> {
    let layout = super::layout(siv);
    let filter = state(siv).map_or_else(Filter::default, |state| {
        state.is_focus_due = true;
        state.filter.clone()
    });
    let mut scope = popup::<Scope>();
    scope.add_item("Enabled", Scope::Enabled);
    scope.add_item("All games", Scope::All);
    drop(scope.set_selection(usize::from(filter.scope == Scope::All)));
    let scope = scope.on_submit(|siv, scope: &Scope| {
        let scope = *scope;
        change_filter(siv, |filter| filter.scope = scope);
    });
    let system = popup::<Option<String>>()
        .item("All systems", None)
        .on_submit(|siv, system: &Option<String>| {
            let system = system.clone();
            change_filter(siv, |filter| filter.system = system);
        });
    let mut suits = popup::<Suits>();
    for choice in Suits::ALL {
        suits.add_item(choice.label(), choice);
    }
    let index = Suits::ALL.iter().position(|suits| *suits == filter.suits);
    drop(suits.set_selection(index.unwrap_or(0)));
    let suits = suits.on_submit(|siv, suits: &Suits| {
        let suits = *suits;
        change_filter(siv, |filter| filter.suits = suits);
    });
    let search = field()
        .content(filter.search)
        .on_edit(|siv, text, _| {
            let text = text.to_owned();
            change_filter(siv, |filter| filter.search = text);
        })
        .on_submit(|siv, _| {
            // Fails only for an empty list.
            drop(siv.focus_name(LIST));
        });
    let choices = LinearLayout::horizontal()
        .child(scope.with_name(SCOPE).min_width(SCOPE_COLS))
        .child(DummyView.fixed_width(1))
        .child(system.with_name(SYSTEM).min_width(SYSTEM_COLS))
        .child(DummyView.fixed_width(1))
        .child(suits.with_name(SUITS).min_width(SUITS_COLS));
    let search = LinearLayout::horizontal()
        .child(TextView::new(muted("  Search ")))
        .child(search.with_name(SEARCH).fixed_width(SEARCH_COLS))
        .child(TextView::new("").no_wrap().with_name(COUNT));
    let filters = match layout {
        Layout::Wide => choices.child(search),
        Layout::Narrow => LinearLayout::vertical().child(choices).child(search),
    };
    let list = SelectView::<GameKey>::new()
        .on_submit(|siv, key: &GameKey| open(siv, key))
        .on_select(|siv, key: &GameKey| draw_inspector(siv, key))
        .with_name(LIST)
        .scrollable();
    let table = LinearLayout::vertical()
        .child(filters)
        .child(DummyView)
        .child(TextView::new("").no_wrap().with_name(HEADER))
        .child(list.full_height())
        .child(TextView::new("").with_name(INSPECTOR));
    let title = match layout {
        Layout::Wide => "Games: who sees them, and what a paused one does for the next player",
        Layout::Narrow => "Games",
    };
    Box::new(panel(title, table).full_screen())
}

fn state(siv: &mut Cursive) -> Option<&mut GamesState> {
    super::session(siv).map(|session| &mut session.games)
}

pub fn reload(siv: &mut Cursive) {
    if state(siv).is_some_and(|state| state.is_loaded) {
        draw(siv);
    }
    request(siv, Client::games, |siv, GameList { games }| {
        if let Some(state) = state(siv) {
            state.games = games;
            state.is_loaded = true;
        }
        draw_systems(siv);
        draw(siv);
        draw_player_games(siv);
    });
}

fn change_filter(siv: &mut Cursive, change: impl FnOnce(&mut Filter)) {
    if let Some(state) = state(siv) {
        change(&mut state.filter);
    }
    draw(siv);
}

/// Switches between the enabled games and all of them.
pub fn toggle_scope(siv: &mut Cursive) {
    let mut index = 0;
    change_filter(siv, |filter| {
        filter.scope = match filter.scope {
            Scope::Enabled => Scope::All,
            Scope::All => Scope::Enabled,
        };
        index = usize::from(filter.scope == Scope::All);
    });
    siv.call_on_name(SCOPE, |view: &mut SelectView<Scope>| {
        drop(view.set_selection(index));
    });
}

pub fn focus_search(siv: &mut Cursive) {
    // Fails only while another tab is shown.
    drop(siv.focus_name(SEARCH));
}

/// The systems of the games, in the popup.
fn draw_systems(siv: &mut Cursive) {
    let Some(state) = state(siv) else { return };
    let selected = state.filter.system.clone();
    let mut systems: Vec<String> = state.games.iter().map(|game| game.system.clone()).collect();
    systems.sort_unstable();
    systems.dedup();
    siv.call_on_name(SYSTEM, |view: &mut SelectView<Option<String>>| {
        let index = systems
            .iter()
            .position(|system| Some(system) == selected.as_ref());
        view.clear();
        view.add_item("All systems", None);
        for system in systems {
            view.add_item(system.clone(), Some(system));
        }
        drop(view.set_selection(index.map_or(0, |index| index + 1)));
    });
}

/// The columns of the table.
struct Columns {
    name: usize,
    has_rating: bool,
    /// One per player if there is room, else their names in one column.
    players: Option<usize>,
}

impl Columns {
    fn new(cols: usize, layout: Layout, players: &[Player]) -> Self {
        let fixed = SYSTEM_COLS + STATE_COLS + 2 + 3 * (RATING_COLS + 1);
        let widest = players
            .iter()
            .map(|player| player.name.chars().count())
            .max()
            .unwrap_or(0)
            .clamp(3, MAX_PLAYER_COLS);
        let name = cols.saturating_sub(fixed + players.len() * (widest + 1));
        if layout == Layout::Wide && name >= MIN_NAME_COLS {
            return Self {
                name: name.min(MAX_NAME_COLS),
                has_rating: true,
                players: Some(widest),
            };
        }
        let has_rating = layout == Layout::Wide;
        let fixed = if has_rating {
            fixed
        } else {
            SYSTEM_COLS + STATE_COLS + 2
        };
        let name = cols.saturating_sub(fixed + MAX_PLAYER_COLS);
        Self {
            name: name.clamp(MIN_NAME_COLS, MAX_NAME_COLS),
            has_rating,
            players: None,
        }
    }

    fn header(&self, players: &[Player]) -> StyledString {
        let mut text = format!(
            "{} {} {}",
            fit("Game", self.name),
            fit("System", SYSTEM_COLS),
            fit("Next player", STATE_COLS)
        );
        if self.has_rating {
            for title in ["Ctrl", "Xbox", "N100"] {
                text.push_str(&fit(title, RATING_COLS));
                text.push(' ');
            }
        }
        match self.players {
            Some(width) => {
                for player in players {
                    text.push_str(&fit(&player.name, width));
                    text.push(' ');
                }
            }
            None => text.push_str("Who"),
        }
        muted(text)
    }

    fn row(&self, state: &GameState, players: &[Player]) -> StyledString {
        let name = fit(&state.game.name, self.name);
        let mut label = if state.access.is_some() {
            bold(name)
        } else {
            StyledString::plain(name)
        };
        label.append_plain(format!(" {} ", fit(&state.system, SYSTEM_COLS)));
        label.append(state_label(state));
        if self.has_rating {
            label.append(rating_cells(state.rating.as_ref()));
        }
        let Some(access) = &state.access else {
            return label;
        };
        let Some(width) = self.players else {
            label.append(who(access, players));
            return label;
        };
        for player in players {
            if access.audience.includes(&player.id) {
                label.append(coloured(fit("●", width), OK));
            } else {
                label.append(muted(fit("·", width)));
            }
            label.append_plain(" ");
        }
        label
    }
}

fn likelihood_sign(likelihood: Likelihood) -> StyledString {
    match likelihood {
        Likelihood::Yes => coloured("●", OK),
        Likelihood::Maybe => coloured("◐", WARN),
        Likelihood::No => muted("○"),
    }
}

/// The three signs of a rating, each in a column.
fn rating_cells(rating: Option<&Rating>) -> StyledString {
    let Some(rating) = rating else {
        return StyledString::plain(" ".repeat(3 * (RATING_COLS + 1)));
    };
    let mut cells = StyledString::new();
    for likelihood in [rating.controls, rating.xbox, rating.n100] {
        cells.append(likelihood_sign(likelihood));
        cells.append_plain(" ".repeat(RATING_COLS));
    }
    cells
}

/// A rating in words: "gk2000 controls ●  Xbox controller ●  N100 ◐ · slow in towns".
fn rating_line(rating: &Rating) -> StyledString {
    let mut line = StyledString::new();
    for (what, likelihood) in [
        ("gk2000 controls", rating.controls),
        ("Xbox controller", rating.xbox),
        ("N100", rating.n100),
    ] {
        line.append_plain(format!("{what} "));
        line.append(likelihood_sign(likelihood));
        line.append_plain(format!(" {}   ", likelihood.as_str()));
    }
    if !rating.note.is_empty() {
        line.append(muted(format!("· {}", rating.note)));
    }
    line
}

/// What the game does for the next player, or why nobody plays it; [`STATE_COLS`] wide.
fn state_label(state: &GameState) -> StyledString {
    let cell = |text: &str| fit(text, STATE_COLS);
    match (&state.access, is_installed(state)) {
        (Some(_), false) => coloured(cell("▲ not installed"), WARN),
        (None, false) => muted(cell("not installed")),
        (None, true) => muted(cell("off")),
        (Some(access), true) => StyledString::plain(cell(match access.handover {
            Handover::Continue => "continues",
            Handover::Close => "closes",
        })),
    }
}

/// "everyone", or the players' names.
fn who(access: &Access, players: &[Player]) -> StyledString {
    if access.audience == Audience::Everyone {
        return coloured("everyone", OK);
    }
    let names: Vec<&str> = players
        .iter()
        .filter(|player| access.audience.includes(&player.id))
        .map(|player| player.name.as_str())
        .collect();
    if names.is_empty() {
        coloured("▲ nobody", WARN)
    } else {
        StyledString::plain(names.join(", "))
    }
}

fn players(dashboard: &Dashboard) -> Vec<Player> {
    dashboard
        .players
        .iter()
        .map(|state| state.player.clone())
        .collect()
}

fn session_players(siv: &mut Cursive) -> Vec<Player> {
    super::dashboard(siv)
        .as_ref()
        .map_or_else(Vec::new, players)
}

pub fn draw(siv: &mut Cursive) {
    let players = session_players(siv);
    let layout = super::layout(siv);
    let cols = super::content_cols(siv).saturating_sub(super::PANEL_COLS + 1);
    let columns = Columns::new(cols, layout, &players);
    let Some(state) = state(siv) else { return };
    let rows: Vec<(StyledString, GameKey)> = state
        .games
        .iter()
        .filter(|game| state.filter.accepts(game))
        .map(|game| (columns.row(game, &players), game.game.key()))
        .collect();
    let enabled = state
        .games
        .iter()
        .filter(|game| game.access.is_some())
        .count();
    let count = format!(
        "  {} shown · {enabled} enabled of {}",
        rows.len(),
        state.games.len()
    );
    let is_loaded = state.is_loaded;
    let is_focus_due = !rows.is_empty() && std::mem::take(&mut state.is_focus_due);
    let mut selected = None;
    siv.call_on_name(LIST, |view: &mut SelectView<GameKey>| {
        replace_items(view, rows, |a, b| a == b);
        selected = view.selection();
    });
    let header = columns.header(&players);
    siv.call_on_name(HEADER, |view: &mut TextView| view.set_content(header));
    siv.call_on_name(COUNT, |view: &mut TextView| view.set_content(muted(count)));
    if is_focus_due {
        // Fails only while another tab is shown.
        drop(siv.focus_name(LIST));
    }
    if let Some(key) = selected {
        draw_inspector(siv, &key);
        return;
    }
    let text = if is_loaded {
        "No game here. v switches between the enabled games and all games."
    } else {
        "loading…"
    };
    siv.call_on_name(INSPECTOR, |view: &mut TextView| {
        view.set_content(muted(text));
    });
}

fn game(siv: &mut Cursive, key: &GameKey) -> Option<GameState> {
    state(siv)?
        .games
        .iter()
        .find(|state| &state.game.key() == key)
        .cloned()
}

/// "on gk2000, not installed on gk3000".
fn places(state: &GameState) -> String {
    if state.installs.is_empty() {
        return "no console has it".to_owned();
    }
    let places: Vec<String> = state
        .installs
        .iter()
        .map(|install| {
            let prefix = if install.is_installed {
                "on"
            } else {
                "not installed on"
            };
            format!("{prefix} {}", install.console)
        })
        .collect();
    places.join(", ")
}

/// The lines under the table: the selected game's file or id, and where it is.
fn draw_inspector(siv: &mut Cursive, key: &GameKey) {
    let players = session_players(siv);
    let rule_cols = super::content_cols(siv).saturating_sub(super::PANEL_COLS + 1);
    let Some(state) = game(siv, key) else { return };
    let mut text = muted(format!("{}\n", "─".repeat(rule_cols)));
    text.append(bold(&state.game.name));
    text.append_plain(format!(" · {} · {}", state.system, places(&state)));
    if let Some(access) = &state.access {
        text.append_plain(" · ");
        text.append(who(access, &players));
    }
    text.append_plain("\n");
    match &state.rating {
        Some(rating) => text.append(rating_line(rating)),
        None => text.append(muted("not rated")),
    }
    text.append(muted(format!("\n{}", state.game.id)));
    siv.call_on_name(INSPECTOR, |view: &mut TextView| view.set_content(text));
}

fn selected(siv: &mut Cursive) -> Option<GameState> {
    let key = siv
        .call_on_name(LIST, |view: &mut SelectView<GameKey>| view.selection())
        .flatten()?;
    game(siv, &key)
}

fn save_edit(siv: &mut Cursive, edit: GameEdit) {
    request(
        siv,
        move |client| client.edit_games(vec![edit]),
        |siv, ()| reload(siv),
    );
}

/// Enables the selected game for everyone.
pub fn enable_for_everyone(siv: &mut Cursive) {
    let Some(state) = selected(siv) else { return };
    let audience = Audience::Everyone;
    let handover = default_handover(&audience);
    let edit = GameEdit {
        key: state.game.key(),
        access: Some(Access { audience, handover }),
    };
    save_edit(siv, edit);
}

/// Switches the selected game off; asks first if that forgets a choice of players.
pub fn disable(siv: &mut Cursive) {
    let Some(state) = selected(siv) else { return };
    let Some(access) = &state.access else { return };
    let edit = GameEdit {
        key: state.game.key(),
        access: None,
    };
    if access.audience == Audience::Everyone {
        save_edit(siv, edit);
        return;
    }
    let mut question = StyledString::plain(format!("{} is only for ", state.game.name));
    question.append(who(access, &session_players(siv)));
    question.append_plain(". Switch it off for them too?");
    confirm(
        siv,
        "Switch the game off?",
        question,
        Yes::new("Switch off", Tone::Normal),
        move |siv| save_edit(siv, edit.clone()),
    );
}

// The form of one game

/// Who sees the game, in the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Nobody,
    Everyone,
    Only,
}

fn player_box(id: &PlayerId) -> String {
    format!("game-player-{id}")
}

/// Selects the radio button named `name`.
fn select_radio<T: Send + Sync + 'static>(siv: &mut Cursive, name: &str) {
    let result = siv.call_on_name(name, |button: &mut RadioButton<T>| button.select());
    if let Some(result) = result {
        result.process(siv);
    }
}

/// Selects the usual handover for a new choice of `who`.
fn suggest_handover(siv: &mut Cursive, who: Who) {
    let name = match who {
        Who::Nobody => return,
        Who::Everyone => HANDOVER_CONTINUE,
        Who::Only => HANDOVER_CLOSE,
    };
    select_radio::<Handover>(siv, name);
}

fn chosen<T: Send + Sync + 'static>(button: RadioButton<T>, is_chosen: bool) -> RadioButton<T> {
    if is_chosen { button.selected() } else { button }
}

fn open(siv: &mut Cursive, key: &GameKey) {
    let Some(state) = game(siv, key) else { return };
    let players = session_players(siv);
    let access = state.access.clone();
    let who = match access.as_ref().map(|access| &access.audience) {
        None => Who::Nobody,
        Some(Audience::Everyone) => Who::Everyone,
        Some(Audience::Only(_)) => Who::Only,
    };
    let handover = access
        .as_ref()
        .map_or(Handover::Continue, |access| access.handover);
    let mut who_group: RadioGroup<Who> =
        RadioGroup::new().on_change(|siv, who: &Who| suggest_handover(siv, *who));
    let mut audience = LinearLayout::vertical()
        .child(chosen(
            who_group.button(Who::Nobody, "Nobody: the game is off"),
            who == Who::Nobody,
        ))
        .child(chosen(
            who_group.button(Who::Everyone, "Everyone, future players too"),
            who == Who::Everyone,
        ))
        .child(chosen(who_group.button(Who::Only, "Only:"), who == Who::Only).with_name(WHO_ONLY));
    for player in &players {
        let is_checked = who == Who::Only
            && access
                .as_ref()
                .is_some_and(|access| access.audience.includes(&player.id));
        let checkbox = Checkbox::new()
            .with_checked(is_checked)
            .on_change(|siv, is_checked| {
                if is_checked {
                    select_radio::<Who>(siv, WHO_ONLY);
                }
            })
            .with_name(player_box(&player.id));
        let mut name = badge::swatch(player.colour);
        name.append_plain(format!(" {}", player.name));
        audience.add_child(
            LinearLayout::horizontal()
                .child(DummyView.fixed_width(4))
                .child(checkbox)
                .child(DummyView.fixed_width(1))
                .child(TextView::new(name)),
        );
    }
    let mut handover_group: RadioGroup<Handover> = RadioGroup::new();
    let next = LinearLayout::vertical()
        .child(
            chosen(
                handover_group.button(Handover::Continue, "It continues for them"),
                handover == Handover::Continue,
            )
            .with_name(HANDOVER_CONTINUE),
        )
        .child(
            chosen(
                handover_group.button(Handover::Close, "It closes (a private game)"),
                handover == Handover::Close,
            )
            .with_name(HANDOVER_CLOSE),
        );
    let mut about = StyledString::plain(format!("{} · {}\n", state.system, places(&state)));
    about.append(muted(&state.game.id));
    if let Some(rating) = &state.rating {
        about.append_plain("\nA guess, not tested: ");
        about.append(rating_line(rating));
    }
    if !is_installed(&state) {
        about.append(coloured(
            "\n▲ The players see it once it is installed.",
            WARN,
        ));
    }
    let content = LinearLayout::vertical()
        .child(TextView::new(about))
        .child(DummyView)
        .child(heading("Who sees it"))
        .child(audience)
        .child(DummyView)
        .child(heading("If it is paused when another player logs in"))
        .child(next)
        .child(DummyView)
        .child(form_error());
    let key = key.clone();
    let dialog = dialog(content.scrollable())
        .title(state.game.name)
        .dismiss_button("Cancel")
        .button("Save", move |siv| {
            let ids: Vec<PlayerId> = players.iter().map(|player| player.id.clone()).collect();
            save(
                siv,
                &key,
                *who_group.selection(),
                *handover_group.selection(),
                &ids,
            );
        });
    add_dialog(siv, dialog);
}

fn save(siv: &mut Cursive, key: &GameKey, who: Who, handover: Handover, players: &[PlayerId]) {
    let audience = match who {
        Who::Nobody => None,
        Who::Everyone => Some(Audience::Everyone),
        Who::Only => {
            let mut chosen = Vec::new();
            for player in players {
                let is_checked = siv
                    .call_on_name(&player_box(player), |view: &mut Checkbox| view.is_checked())
                    .unwrap_or_default();
                if is_checked {
                    chosen.push(player.clone());
                }
            }
            if chosen.is_empty() {
                set_form_error(siv, "Choose at least one player, or Nobody.");
                return;
            }
            Some(Audience::Only(chosen))
        }
    };
    let edit = GameEdit {
        key: key.clone(),
        access: audience.map(|audience| Access { audience, handover }),
    };
    form_request(
        siv,
        move |client| client.edit_games(vec![edit]),
        |siv, ()| {
            siv.pop_layer();
            reload(siv);
        },
    );
}

// The games of one player

/// What the open list of a player's games shows.
#[derive(Debug, Clone)]
pub struct PlayerGames {
    player: PlayerId,
    scope: Scope,
    search: String,
}

/// Opens the games of `player`, to add and remove some.
pub fn show_player(siv: &mut Cursive, player: &Player) {
    if let Some(session) = super::session(siv) {
        session.player_games = Some(PlayerGames {
            player: player.id.clone(),
            scope: Scope::Enabled,
            search: String::new(),
        });
    }
    let search = field()
        .on_edit(|siv, text, _| {
            let text = text.to_owned();
            change_player_games(siv, |shown| shown.search = text);
        })
        .on_submit(|siv, _| {
            // Fails only for an empty list.
            drop(siv.focus_name(PLAYER_LIST));
        });
    let list = SelectView::<GameKey>::new()
        .on_submit(|siv, key: &GameKey| toggle_player(siv, key))
        .with_name(PLAYER_LIST);
    let list = OnEventView::new(list).on_event_inner(
        Event::Char(' '),
        |list: &mut NamedView<SelectView<GameKey>>, _| {
            let key = list.get_mut().selection()?;
            Some(EventResult::with_cb(move |siv| toggle_player(siv, &key)))
        },
    );
    let list: ScrollView<_> = list.scrollable();
    let content = LinearLayout::vertical()
        .child(
            LinearLayout::horizontal()
                .child(TextView::new(muted("Search ")))
                .child(search.with_name(PLAYER_SEARCH).fixed_width(SEARCH_COLS))
                .child(TextView::new("").no_wrap().with_name(PLAYER_COUNT)),
        )
        .child(DummyView)
        .child(
            list.fixed_height(PLAYER_LIST_ROWS)
                .min_width(PLAYER_NAME_COLS + SYSTEM_COLS + 24),
        )
        .child(DummyView)
        .child(TextView::new(muted(
            "Space or Enter: add or remove. A game that was off becomes private: it closes when\n\
             another player logs in. The Games tab changes that, and the games for everyone.",
        )));
    let dialog = dialog(content)
        .title(format!("Games of {}", player.name))
        .button("Enabled / all games", |siv| {
            change_player_games(siv, |shown| {
                shown.scope = match shown.scope {
                    Scope::Enabled => Scope::All,
                    Scope::All => Scope::Enabled,
                };
            });
        })
        .dismiss_button("Close");
    add_dialog(siv, dialog);
    draw_player_games(siv);
    reload(siv);
}

fn change_player_games(siv: &mut Cursive, change: impl FnOnce(&mut PlayerGames)) {
    if let Some(shown) = super::session(siv).and_then(|session| session.player_games.as_mut()) {
        change(shown);
    }
    draw_player_games(siv);
}

/// "[x]", or "all" for a game that everyone sees.
fn player_mark(access: Option<&Access>, player: &PlayerId) -> StyledString {
    match access {
        Some(access) if access.audience == Audience::Everyone => muted("all"),
        Some(access) if access.audience.includes(player) => coloured("[x]", OK),
        _ => StyledString::plain("[ ]"),
    }
}

fn draw_player_games(siv: &mut Cursive) {
    let players = session_players(siv);
    let Some(session) = super::session(siv) else {
        return;
    };
    let Some(shown) = session.player_games.clone() else {
        return;
    };
    let filter = Filter {
        scope: shown.scope,
        system: None,
        suits: Suits::Any,
        search: shown.search,
    };
    let games = &session.games.games;
    let rows: Vec<(StyledString, GameKey)> = games
        .iter()
        .filter(|state| filter.accepts(state))
        .map(|state| {
            let mut label = player_mark(state.access.as_ref(), &shown.player);
            label.append_plain(format!(
                " {} {} ",
                fit(&state.game.name, PLAYER_NAME_COLS),
                fit(&state.system, SYSTEM_COLS)
            ));
            match &state.access {
                Some(access) if access.audience != Audience::Everyone => {
                    label.append(who(access, &players));
                }
                Some(_) => {}
                None => label.append(muted("off")),
            }
            (label, state.game.key())
        })
        .collect();
    let seen = games
        .iter()
        .filter_map(|state| state.access.as_ref())
        .filter(|access| access.audience.includes(&shown.player))
        .count();
    let count = format!("  {} shown · sees {seen}", rows.len());
    siv.call_on_name(PLAYER_LIST, |view: &mut SelectView<GameKey>| {
        replace_items(view, rows, |a, b| a == b);
    });
    siv.call_on_name(PLAYER_COUNT, |view: &mut TextView| {
        view.set_content(muted(count));
    });
}

/// Adds the shown player to the game, or takes them out of it.
fn toggle_player(siv: &mut Cursive, key: &GameKey) {
    let Some(player) = super::session(siv)
        .and_then(|session| session.player_games.as_ref())
        .map(|shown| shown.player.clone())
    else {
        return;
    };
    let Some(state) = game(siv, key) else { return };
    if state
        .access
        .as_ref()
        .is_some_and(|access| access.audience == Audience::Everyone)
    {
        super::notify(
            siv,
            "This game is for everyone. Change that in the Games tab.",
        );
        return;
    }
    let access = toggled(state.access.as_ref(), &player);
    save_edit(
        siv,
        GameEdit {
            key: key.clone(),
            access,
        },
    );
}

#[cfg(test)]
mod tests {
    use gamekid_admin_api::GameInstall;
    use gamekid_core::{Game, GameKind};

    use super::*;

    fn id(text: &str) -> PlayerId {
        PlayerId(text.to_owned())
    }

    fn only(players: &[&str]) -> Access {
        Access {
            audience: Audience::Only(players.iter().map(|player| id(player)).collect()),
            handover: Handover::Close,
        }
    }

    fn everyone() -> Access {
        Access {
            audience: Audience::Everyone,
            handover: Handover::Continue,
        }
    }

    fn state(name: &str, system: &str, access: Option<Access>) -> GameState {
        GameState {
            game: Game {
                kind: GameKind::Retroarch,
                id: format!("{system}/{name}.zip"),
                name: name.to_owned(),
            },
            system: system.to_owned(),
            installs: vec![GameInstall {
                console: "gk2000".to_owned(),
                is_installed: true,
            }],
            access,
            rating: None,
        }
    }

    #[test]
    fn a_filter_needs_every_word() {
        let kirby = state("Kirby's Dream Land 3", "SNES", None);
        let mut filter = Filter {
            scope: Scope::All,
            system: None,
            suits: Suits::Any,
            search: "land KIRBY".to_owned(),
        };
        assert!(filter.accepts(&kirby));
        filter.system = Some("GameCube".to_owned());
        assert!(!filter.accepts(&kirby));
        filter.system = Some("SNES".to_owned());
        filter.search = "land mario".to_owned();
        assert!(!filter.accepts(&kirby));
        filter.search.clear();
        filter.scope = Scope::Enabled;
        assert!(!filter.accepts(&kirby), "it is off");
    }

    #[test]
    fn a_filter_by_rating() {
        let rated = |controls, xbox, n100| GameState {
            rating: Some(Rating {
                controls,
                xbox,
                n100,
                note: String::new(),
            }),
            ..state("Kirby Super Star", "SNES", None)
        };
        let (yes, maybe, no) = (Likelihood::Yes, Likelihood::Maybe, Likelihood::No);
        let suits = |suits: Suits, game: &GameState| suits.accepts(game.rating.as_ref());
        let console = Suits::Console(yes);
        assert!(suits(console, &rated(yes, no, yes)));
        assert!(!suits(console, &rated(yes, yes, maybe)), "too slow, maybe");
        assert!(suits(Suits::Console(maybe), &rated(yes, no, maybe)));
        assert!(!suits(Suits::Console(maybe), &rated(no, yes, yes)));
        assert!(suits(Suits::XboxController(yes), &rated(no, yes, yes)));
        let unrated = state("Kirby Super Star", "SNES", None);
        assert!(suits(Suits::Any, &unrated) && !suits(Suits::Console(maybe), &unrated));

        let game = rated(no, yes, maybe);
        assert!(is_match(&game, "kirby xbox:yes"));
        assert!(is_match(&game, "N100:yes,maybe Controls:no"));
        assert!(!is_match(&game, "kirby n100:yes"));
        assert!(!is_match(&unrated, "n100:no"));
        let subtitle = state("Zelda: Echoes", "Steam", None);
        assert!(is_match(&subtitle, "zelda:"), "a colon in a name");
    }

    #[test]
    fn a_player_joins_and_leaves_a_game() {
        let robin = id("p_robin");
        assert_eq!(toggled(None, &robin), Some(only(&["p_robin"])));
        let both = toggled(Some(&only(&["p_sam"])), &robin).unwrap();
        assert_eq!(both, only(&["p_sam", "p_robin"]));
        assert_eq!(toggled(Some(&both), &robin), Some(only(&["p_sam"])));
        assert_eq!(
            toggled(Some(&only(&["p_robin"])), &robin),
            None,
            "the last player switches it off"
        );
        assert_eq!(toggled(Some(&everyone()), &robin), Some(everyone()));
    }

    #[test]
    fn a_new_player_gets_the_games_of_another() {
        let games = [
            state("For all", "SNES", Some(everyone())),
            state("Off", "SNES", None),
            state("For Sam", "SNES", Some(only(&["p_sam"]))),
            state("For Robin", "SNES", Some(only(&["p_robin"]))),
        ];
        let edits = copied(&games, &id("p_sam"), &id("p_new"));
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].key, games[2].game.key());
        assert_eq!(edits[0].access, Some(only(&["p_sam", "p_new"])));
    }

    #[test]
    fn players_share_a_column_when_there_is_no_room() {
        let players: Vec<Player> = ["Alex", "Robin", "Sam"]
            .into_iter()
            .map(|name| Player {
                id: id(name),
                name: name.to_owned(),
                ..Default::default()
            })
            .collect();
        let wide = Columns::new(110, Layout::Wide, &players);
        assert_eq!(wide.players, Some(5));
        let narrow = Columns::new(75, Layout::Narrow, &players);
        assert_eq!(narrow.players, None);
        let row = narrow.row(
            &state("A game", "SNES", Some(only(&["Alex", "Sam"]))),
            &players,
        );
        assert!(row.source().ends_with("Alex, Sam"), "{}", row.source());
    }
}
