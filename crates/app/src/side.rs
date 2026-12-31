//! The games: found, sorted and chosen.

use crate::cards::Card;
use crate::lang::{l, lf};
use crate::menus::Menu;
use crate::theme::{Theme, corner, text};
use crate::view::Main;
use crate::widgets::{
    Button, cover, dim, ghost, menu_item, menu_rule, menu_title, pill, segment, thumb, tooltip,
};
use gpui::{
    AnyElement, Context, Div, Focusable, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Role, Stateful, StatefulInteractiveElement, Styled, Window, div, list,
    prelude::FluentBuilder, px,
};
use jiff::ZonedDateTime;
use parasol_core::games::{Game, Kind};
use parasol_core::play::Running;
use parasol_core::settings::{Covers, Layout, Order};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::SystemTime;

const PAD: (f32, f32) = (14., 18.);
const GAP: f32 = 8.;
const FEWEST: usize = 3;
const MOST: usize = 20;
/// The least that is left for the page.
const PAGE: f32 = 640.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    #[default]
    All,
    Installed,
    Favourites,
    Hidden,
}

/// What the list is narrowed to. A game is to fit one of each group that has any chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fits {
    Kind(Kind),
    From(&'static str),
    Unreal,
    Unity,
    Other,
    Mod(&'static str),
    Outdated,
}

impl Fits {
    fn group(self) -> &'static str {
        match self {
            Self::Kind(_) => "Game type",
            Self::From(_) => "Platform",
            Self::Unreal | Self::Unity | Self::Other => "Engine",
            Self::Mod(_) => "HDR mod",
            Self::Outdated => "Updates",
        }
    }
}

/// The games with an HDR mod made for them. Any other can have it from AutoHDR.
const MODS: [(Fits, &str); 2] = [
    (Fits::Mod("RenoDX"), "RenoDX"),
    (Fits::Mod("Luma"), "Luma HDR"),
];

const ORDERS: [(Order, &str); 4] = [
    (Order::Played, "Last played"),
    (Order::Name, "Name"),
    (Order::Longest, "Time played"),
    (Order::Platform, "Platform"),
];

/// A cover's width; it is half as high again.
fn cover_width(covers: Covers) -> f32 {
    match covers {
        Covers::Small => 90.,
        Covers::Medium => 120.,
        Covers::Large => 180.,
    }
}

/// How many covers are side by side in a window `width` wide, and what the list takes with them.
pub fn measure(chosen: Option<usize>, covers: Covers, width: f32) -> (usize, f32) {
    let slot = cover_width(covers) + GAP;
    let pads = PAD.0 + PAD.1;
    // Of a window as wide as RHI's own picture of itself, its list is a fifth.
    let usual = (width * 0.21 - pads) / slot;
    let fits = (((width - PAGE - pads) / slot) as usize).max(1);
    let least = (290. / slot).ceil() as usize;
    let least = if slot > 150. { 2 } else { least.min(FEWEST) };
    let columns = chosen.unwrap_or(usual as usize);
    let columns = columns.clamp(least, MOST).min(fits);
    (columns, columns as f32 * slot + pads)
}

/// The columns of a list whose edge is dragged to `width`.
pub fn columns_at(width: f32, covers: Covers) -> usize {
    let slot = cover_width(covers) + GAP;
    ((width - PAD.0 - PAD.1) / slot).round().max(1.) as usize
}

pub enum Row {
    Title(&'static str),
    /// Over the games of an emulator, by its name.
    Inside(String),
    Covers(Vec<Arc<Game>>),
}

/// Its group by when it was last played: by the calendar's days, not by hours.
fn when(last: Option<SystemTime>, now: &ZonedDateTime) -> &'static str {
    let last = last.and_then(|last| jiff::Timestamp::try_from(last).ok());
    let days = last.map(|last| {
        let day = ZonedDateTime::new(last, now.time_zone().clone()).date();
        day.duration_until(now.date()).as_hours() / 24
    });
    match days {
        Some(..=0) => "Played today",
        Some(1..=6) => "Played this week",
        Some(7..=29) => "Played this month",
        Some(_) => "Played earlier",
        None => "Never played",
    }
}

/// The games by when they were last played, a title before each group.
fn by_play(mut games: Vec<Arc<Game>>, now: &ZonedDateTime) -> Vec<(&'static str, Vec<Arc<Game>>)> {
    games.sort_by_key(|game| std::cmp::Reverse(game.played.last));
    let mut groups: Vec<(&'static str, Vec<Arc<Game>>)> = Vec::new();
    for game in games {
        let title = when(game.played.last, now);
        match groups.last_mut() {
            Some((last, games)) if *last == title => games.push(game),
            _ => groups.push((title, vec![game])),
        }
    }
    groups
}

const EMULATORS: &str = "Emulators";

/// Where a game is from; emulators are together, however they were installed.
fn platform(game: &Game) -> &'static str {
    match game.kind {
        Kind::Emulator => EMULATORS,
        _ => game.source(),
    }
}

/// How well a name answers what is searched: it starts with it, a word in it does, or it is
/// somewhere in it.
fn answers(name: &str, text: &str) -> u8 {
    let name = name.to_lowercase();
    let starts_word = || {
        let words = name.split(|c: char| !c.is_alphanumeric());
        words.into_iter().any(|word| word.starts_with(text))
    };
    match name.starts_with(text) {
        true => 0,
        false if starts_word() => 1,
        false => 2,
    }
}

/// By the id of the emulator they run in.
type Inside = BTreeMap<String, Vec<Arc<Game>>>;

/// Takes the games that run in an emulator of the list out of it.
fn apart(games: Vec<Arc<Game>>) -> (Vec<Arc<Game>>, Inside) {
    let ids: BTreeSet<String> = games.iter().map(|game| game.id.clone()).collect();
    let mut inside = Inside::new();
    let mut left = Vec::new();
    for game in games {
        match game.emulator().filter(|id| ids.contains(*id)) {
            Some(id) => inside.entry(id.to_string()).or_default().push(game),
            None => left.push(game),
        }
    }
    (left, inside)
}

/// As `rows`, with the games of each unfolded emulator under the row it is in. A search goes
/// through all of them at once.
fn tree(
    games: Vec<Arc<Game>>,
    order: Order,
    search: &str,
    columns: usize,
    unfolded: &BTreeSet<String>,
) -> Vec<Row> {
    if !search.is_empty() {
        return rows(games, order, search, columns);
    }
    let (games, inside) = apart(games);
    let mut out = Vec::new();
    for row in rows(games, order, search, columns) {
        let mut under = Vec::new();
        if let Row::Covers(games) = &row {
            for game in games.iter().filter(|game| unfolded.contains(&game.id)) {
                let games = inside.get(&game.id).map_or(&[][..], Vec::as_slice);
                if !games.is_empty() {
                    under.push(Row::Inside(game.name.clone()));
                }
                let games = games.chunks(columns);
                under.extend(games.map(|games| Row::Covers(games.to_vec())));
            }
        }
        out.push(row);
        out.extend(under);
    }
    out
}

/// The best answer to a search comes first, whatever the order.
fn rows(mut games: Vec<Arc<Game>>, order: Order, search: &str, columns: usize) -> Vec<Row> {
    let covers = |games: Vec<Arc<Game>>| {
        let rows: Vec<Row> = games
            .chunks(columns)
            .map(|row| Row::Covers(row.to_vec()))
            .collect();
        rows
    };
    if !search.is_empty() {
        games.sort_by_key(|game| answers(&game.name, search));
        return covers(games);
    }
    match order {
        Order::Platform => {
            games.sort_by_key(|game| platform(game));
            let groups = games.chunk_by(|a, b| platform(a) == platform(b));
            groups
                .flat_map(|games| {
                    std::iter::once(Row::Title(platform(&games[0]))).chain(covers(games.to_vec()))
                })
                .collect()
        }
        Order::Name => covers(games),
        Order::Longest => {
            games.sort_by_key(|game| std::cmp::Reverse(game.played.minutes));
            covers(games)
        }
        Order::Played => by_play(
            games,
            &ZonedDateTime::new(jiff::Timestamp::now(), jiff::tz::TimeZone::system()),
        )
        .into_iter()
        .flat_map(|(title, games)| std::iter::once(Row::Title(title)).chain(covers(games)))
        .collect(),
    }
}

/// Which way an arrow key goes in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// The place one step from `at` in rows of these lengths, a row's and one in it.
fn step(rows: &[usize], (row, nth): (usize, usize), way: Way) -> (usize, usize) {
    match way {
        Way::Left if nth > 0 => (row, nth - 1),
        Way::Left if row > 0 => (row - 1, rows[row - 1] - 1),
        Way::Right if nth + 1 < rows[row] => (row, nth + 1),
        Way::Right if row + 1 < rows.len() => (row + 1, 0),
        Way::Up if row > 0 => (row - 1, nth.min(rows[row - 1] - 1)),
        Way::Down if row + 1 < rows.len() => (row + 1, nth.min(rows[row + 1] - 1)),
        _ => (row, nth),
    }
}

impl Main {
    /// The rows of the list as they are shown, `columns` covers in each.
    fn rows(&self, columns: usize, cx: &Context<Self>) -> Vec<Row> {
        let search = self.search.read(cx).text(cx).trim().to_lowercase();
        let unfolded = &self.look.unfolded;
        let mut rows = tree(self.listed(cx), self.look.order, &search, columns, unfolded);
        if self.is_tabs() {
            // There the order goes without titles.
            rows.retain(|row| matches!(row, Row::Covers(_)));
        }
        rows
    }

    /// The games as they follow each other in the list, without those put away in it.
    pub(crate) fn in_order(&self, cx: &Context<Self>) -> Vec<Arc<Game>> {
        let rows = self.rows(1, cx).into_iter();
        let games = rows.filter_map(|row| match row {
            Row::Covers(games) => Some(games),
            _ => None,
        });
        games.flatten().collect()
    }

    /// How many games run in an emulator; none for any other game.
    pub(crate) fn number_inside(&self, game: &Game) -> usize {
        let games = self.games.iter();
        let inside = games.filter(|one| one.emulator() == Some(&game.id));
        inside
            .filter(|one| !self.parasol.choice(&one.id).is_hidden)
            .count()
    }

    /// Shows the games of an emulator under it, or puts them away.
    pub(crate) fn fold(&mut self, id: &str, cx: &mut Context<Self>) {
        self.is_folding.set(true);
        let id = id.to_string();
        self.keep_look(cx, |look| {
            if !look.unfolded.remove(&id) {
                look.unfolded.insert(id);
            }
        });
    }

    /// The number of games in an emulator, which shows them or puts them away; none for one
    /// that has none, and in a search, which looks in all of them.
    pub(crate) fn fold_button(&self, game: &Game, cx: &mut Context<Self>) -> Option<Button> {
        let number = Some(self.number_inside(game)).filter(|number| *number > 0)?;
        if !self.search.read(cx).text(cx).trim().is_empty() {
            return None;
        }
        let is_open = self.look.unfolded.contains(&game.id);
        let (sign, tip) = match is_open {
            true => ("down", lf("Hide the games in {0}", &[&game.name])),
            false => ("right", lf("Show the games in {0}", &[&game.name])),
        };
        let id = game.id.clone();
        let button = Button::new(
            gpui::SharedString::from(format!("fold {id}")),
            number.to_string(),
        );
        let button = button.sized(24., text::SMALL).ending(sign).tip(tip);
        Some(button.on_click(cx.listener(move |main, _, _, cx| {
            // Not a click on the game it lies over.
            cx.stop_propagation();
            main.fold(&id, cx);
        })))
    }

    /// Left and right open and close an emulator in the list, as in any tree; else none.
    fn fold_by_key(&mut self, way: Way, cx: &mut Context<Self>) -> bool {
        let Some(game) = self.chosen.clone().filter(|_| self.is_tabs()) else {
            return false;
        };
        let is_open = self.look.unfolded.contains(&game.id);
        let turns = match way {
            Way::Right => !is_open,
            Way::Left => is_open,
            _ => false,
        };
        let turns = turns && self.number_inside(&game) > 0;
        if turns {
            self.fold(&game.id, cx);
        }
        turns
    }

    /// Chooses the game one step from the chosen one; what lies over the list keeps the keys.
    pub(crate) fn walk(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() || self.menu.is_some() || self.is_editing {
            return;
        }
        // Keys in a text box are its own, but down goes from the search to what it found.
        let is_typing = window
            .context_stack()
            .iter()
            .any(|one| one.contains("Field"));
        let search = self.search.read(cx).focus_handle(cx);
        if is_typing && !(way == Way::Down && search.contains_focused(window, cx)) {
            return;
        }
        if !is_typing && self.fold_by_key(way, cx) {
            return;
        }
        let columns = self.side_size(window.viewport_size().width.into()).0;
        let rows = self.rows(columns, cx);
        let games: Vec<(usize, &Vec<Arc<Game>>)> = rows
            .iter()
            .enumerate()
            .filter_map(|(nth, row)| match row {
                Row::Covers(games) => Some((nth, games)),
                Row::Title(_) | Row::Inside(_) => None,
            })
            .collect();
        let chosen = self.chosen.as_ref().map(|game| &game.id);
        let at = games.iter().enumerate().find_map(|(row, (_, games))| {
            let nth = games.iter().position(|game| Some(&game.id) == chosen)?;
            Some((row, nth))
        });
        let lengths: Vec<usize> = games.iter().map(|(_, games)| games.len()).collect();
        // One that is not in the list any more is left for the first that is.
        let at = at.filter(|_| !is_typing);
        let (row, nth) = at.map_or((0, 0), |at| step(&lengths, at, way));
        let Some((line, games)) = games.get(row) else {
            return;
        };
        self.list.scroll_to_reveal_item(*line);
        // The ring would stay on the one clicked last.
        window.focus(&self.ground, cx);
        self.pick_game(games[nth].clone(), window, cx);
    }

    pub(crate) fn listed(&self, cx: &Context<Self>) -> Vec<Arc<Game>> {
        let text = self.search.read(cx).text(cx).to_lowercase();
        let collection = self.collection.as_deref();
        let collection = collection.and_then(|name| self.group(name));
        let wanted = |game: &&Arc<Game>| {
            let choice = self.parasol.choice(&game.id);
            let is_shown = match (collection, self.shown) {
                (None, Shown::Hidden) => choice.is_hidden,
                _ if choice.is_hidden => false,
                (Some(one), _) => one.games.contains(&game.id),
                (_, Shown::Installed) => self.modded.contains(&game.id),
                (_, Shown::Favourites) => choice.is_favourite,
                _ => true,
            };
            is_shown
                && self.fits.iter().all(|one| {
                    let mut group = self.fits.iter().filter(|f| f.group() == one.group());
                    group.any(|fits| self.does_fit(game, *fits))
                })
                && (game.name.to_lowercase().contains(text.trim())
                    || self.has_named(game, text.trim()))
        };
        self.games.iter().filter(wanted).cloned().collect()
    }

    /// Whether a mod of that name is in it. Two letters name none.
    fn has_named(&self, game: &Game, text: &str) -> bool {
        let names = self.named.get(&game.id);
        text.len() > 2 && names.is_some_and(|names| names.contains(text))
    }

    fn does_fit(&self, game: &Game, fits: Fits) -> bool {
        let engine = self.engines.get(&game.id).map_or("", String::as_str);
        let (is_unreal, is_unity) = (engine.starts_with("Unreal"), engine.starts_with("Unity"));
        match fits {
            Fits::Kind(kind) => game.kind == kind,
            Fits::From(source) => platform(game) == source,
            Fits::Outdated => self.is_outdated(game),
            Fits::Unreal => is_unreal,
            Fits::Unity => is_unity,
            Fits::Other => !is_unreal && !is_unity,
            Fits::Mod(name) => {
                let mut mods = self.mods.iter();
                mods.any(|(one, id)| one.by == name && id.as_ref() == Some(&game.id))
            }
        }
    }

    pub(crate) fn is_outdated(&self, game: &Game) -> bool {
        self.outdated.iter().any(|one| one.game == game.id)
    }

    /// `columns` covers side by side, `width` wide.
    pub(crate) fn side(
        &self,
        t: &Theme,
        (columns, width): (usize, f32),
        cx: &mut Context<Self>,
    ) -> Div {
        let search = self.search.read(cx).text(cx).trim().to_lowercase();
        let group = self.collection.as_deref();
        let group = group.and_then(|name| self.group(name));
        let rows = self.rows(columns, cx);
        let number = self.in_order(cx).len();
        let empty: Option<String> = match (self.scanned, self.games.is_empty(), number) {
            (false, ..) => Some(l("Looking for games…").into()),
            (_, true, _) => Some(l("No games found. Add one with the + above.").into()),
            (_, _, 0) => Some(match group {
                Some(one) if one.games.is_empty() => lf(
                    "No games in {0} yet. Add games from the game menu or with Manage.",
                    &[&one.name],
                ),
                Some(one) if !search.is_empty() || !self.fits.is_empty() => {
                    lf("None of the games in {0} match the search.", &[&one.name])
                }
                Some(one) => lf(
                    "The games in {0} are hidden or no longer detected.",
                    &[&one.name],
                ),
                None => l("No games to show here.").into(),
            }),
            _ => None,
        };
        let is_tabs = self.is_tabs();
        let ghosts = (!self.scanned && is_tabs).then(|| {
            let ghosts =
                (0..12_usize).map(|nth| div().h(px(32.)).child(ghost(t, ("line", nth), 6.)));
            let lines = div().flex().flex_col().flex_none().gap(px(8.)).px(px(8.));
            lines.children(ghosts)
        });
        let ghosts = ghosts.or((!self.scanned).then(|| {
            let high = cover_width(self.look.covers) * 1.5;
            let ghosts = (0..columns * 4).map(|nth| {
                div()
                    .w(px(cover_width(self.look.covers)))
                    .h(px(high))
                    .child(ghost(t, ("cover", nth), 10.))
            });
            div()
                .flex()
                .flex_wrap()
                .flex_none()
                .overflow_hidden()
                .gap_x(px(GAP))
                .gap_y(px(42.))
                .pl(px(PAD.0 + GAP / 2.))
                .pt(px(18.))
                .children(ghosts)
        }));
        let layout = self.look.layout as usize;
        let mut shape: Vec<usize> = vec![columns, self.look.covers as usize, layout];
        shape.extend(rows.iter().map(|row| match row {
            Row::Title(_) | Row::Inside(_) => 0,
            Row::Covers(_) => 1,
        }));
        let is_folding = self.is_folding.take();
        if *self.shape.borrow() != shape {
            let top = self.list.logical_scroll_top();
            self.list.reset(rows.len());
            if is_folding {
                // What is above an emulator stays as it was.
                self.list.scroll_to(top);
            }
            self.shape.replace(shape);
        }

        let theme = *t;
        let list = list(
            self.list.clone(),
            cx.processor(move |main, nth: usize, _, cx| match rows.get(nth) {
                Some(row) => main.row(&theme, row, cx),
                None => div().into_any_element(),
            }),
        );
        let bar = thumb(
            t,
            -f32::from(self.list.scroll_px_offset_for_scrollbar().y),
            f32::from(self.list.max_offset_for_scrollbar().y),
            f32::from(self.list.viewport_bounds().size.height),
        );
        let edge = div()
            .id("edge")
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(-4.))
            .w(px(8.))
            .cursor_ew_resize()
            .hover(|s| s.bg(t.accent.opacity(0.35)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|main, event: &gpui::MouseDownEvent, _, cx| {
                    if event.click_count == 2 {
                        main.is_dragging = false;
                        main.keep_look(cx, |look| match look.layout {
                            Layout::Spotlight => look.columns = None,
                            Layout::Tabs => look.list_width = None,
                        });
                    } else {
                        main.is_dragging = true;
                    }
                }),
            );
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(width))
            .h_full()
            .bg(t.side)
            .border_r_1()
            .border_color(t.line)
            .child(self.filters(t, number, cx))
            .children(empty.map(|text| dim(t, text).px(px(18.)).pt(px(12.))))
            .children(ghosts)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(list.size_full().when(!is_tabs, |d| d.pl(px(PAD.0))))
                    .children(bar),
            )
            .child(edge)
    }

    fn filters(&self, t: &Theme, number: usize, cx: &mut Context<Self>) -> Div {
        let shown = [
            (Shown::All, "All"),
            (Shown::Installed, "Modded"),
            (Shown::Favourites, "Favourites"),
            (Shown::Hidden, "Hidden"),
        ];
        let shown = shown.into_iter().enumerate().map(|(nth, (shown, name))| {
            let is_chosen = self.collection.is_none() && self.shown == shown;
            segment(("shown", nth), l(name), is_chosen, t).on_click(cx.listener(
                move |main, _, _, cx| {
                    (main.shown, main.collection) = (shown, None);
                    cx.notify();
                },
            ))
        });
        let shown: Vec<_> = shown.collect();
        let modded = self.modded.len();
        let hidden = self.games.iter();
        let hidden = hidden.filter(|game| self.parasol.choice(&game.id).is_hidden);
        let hidden = Some(hidden.count()).filter(|number| *number > 0);
        let is_tabs = self.is_tabs();
        let mods = MODS.map(|(fits, name)| {
            let chip = self.fits_chip(gpui::SharedString::from(format!("only {name}")), fits, name);
            chip.sized(28., text::SMALL)
                .on_click(Self::turn_fits(fits, cx))
        });
        let chips = (is_tabs && self.shows_filters).then(|| {
            let lines = self.filter_lines(t, cx);
            // Its groups are padded for a menu.
            div().flex().flex_col().mx(px(-9.)).children(lines)
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(if is_tabs { 8. } else { 12. }))
            .px(px(16.))
            .pt(px(if is_tabs { 12. } else { 16. }))
            .pb(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().flex_1().min_w_0().child(self.search.clone()))
                    .child(self.order_menu(t, cx))
                    .child(
                        Button::icon("add", "plus", l("Add Game"))
                            .sized(32., text::SMALL)
                            .paint(t.add)
                            .on_click(cx.listener(|main, _, window, cx| main.add_game(window, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .p(px(3.))
                    .rounded(corner::CONTROL)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.line)
                    .children(shown),
            )
            .child(self.collections(t, cx))
            .children(chips)
            .child(
                div()
                    .flex()
                    .when(is_tabs, Styled::flex_wrap)
                    .items_center()
                    .gap_x(px(8.))
                    .gap_y(px(6.))
                    .child(match is_tabs {
                        true => div().child(self.filter_switch(cx)),
                        false => self.filter_menu(t, cx),
                    })
                    .children(is_tabs.then_some(mods).into_iter().flatten())
                    .children((!is_tabs).then(|| self.list_menu(t, cx)))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(8.))
                            .child(div().size(px(7.)).rounded(px(4.)).bg(t.good))
                            .child(
                                div()
                                    .text_size(text::SMALL)
                                    .text_color(t.dim.opacity(0.6))
                                    .child(lf("{0} shown", &[&number])),
                            )
                            .child(
                                div()
                                    .text_size(text::SMALL)
                                    .text_color(t.good.opacity(0.7))
                                    .child(lf("{0} modded", &[&modded])),
                            )
                            .children(hidden.map(|number| {
                                div()
                                    .text_size(text::SMALL)
                                    .text_color(t.dots[2].opacity(0.7))
                                    .child(lf("· {0} hidden", &[&number]))
                            })),
                    ),
            )
    }

    fn order_menu(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let now = self.look.order;
        let name = ORDERS.iter().find(|(order, _)| *order == now);
        let button = Button::new("order", name.map_or("", |(_, name)| l(name)))
            .sized(32., text::SMALL)
            .light()
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::Order, cx)));
        let lines = |cx: &mut Context<Self>| {
            let line = |(order, name)| {
                let choose = cx.listener(move |main, _, _, cx| {
                    main.menu = None;
                    main.keep_look(cx, |look| look.order = order);
                });
                menu_item(t, l(name), now == order, choose).into_any_element()
            };
            ORDERS.map(line).into()
        };
        self.with_menu(t, Menu::Order, false, button, lines, cx)
    }

    fn filter_menu(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let button = match self.fits.len() {
            0 => Button::icon("filter", "funnel", l("Filters")),
            number => Button::new("filter", number.to_string())
                .with_icon("funnel")
                .chosen(true),
        };
        let button = button
            .sized(30., text::SMALL)
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::Filter, cx)));
        let lines = |cx: &mut Context<Self>| self.filter_lines(t, cx);
        self.with_menu(t, Menu::Filter, false, button, lines, cx)
    }

    /// Shows the filters in the list itself, or puts them away.
    fn filter_switch(&self, cx: &mut Context<Self>) -> Button {
        // Those of `MODS` are beside it, and tell for themselves that they are on.
        let inside = self.fits.iter().filter(|one| !matches!(one, Fits::Mod(_)));
        let text = match inside.count() {
            0 => l("Filters").into(),
            number => lf("Filters ({0})", &[&number]),
        };
        Button::new("filter", text)
            .with_icon("funnel")
            .sized(28., text::SMALL)
            .light()
            .chosen(self.shows_filters)
            .on_click(cx.listener(|main, _, _, cx| {
                main.shows_filters = !main.shows_filters;
                cx.notify();
            }))
    }

    fn fits_chip(&self, id: gpui::SharedString, fits: Fits, name: &'static str) -> Button {
        Button::new(id, l(name))
            .light()
            .chosen(self.fits.contains(&fits))
    }

    /// More than one may be chosen.
    fn turn_fits(
        fits: Fits,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
        cx.listener(move |main, _, _, cx| {
            match main.fits.iter().position(|one| *one == fits) {
                Some(at) => drop(main.fits.remove(at)),
                None => main.fits.push(fits),
            }
            cx.notify();
        })
    }

    fn filter_lines(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut sources: Vec<_> = self.games.iter().map(|game| platform(game)).collect();
        sources.sort_unstable();
        sources.dedup();
        // It is a kind of game already.
        sources.retain(|name| *name != EMULATORS);
        let sources = sources.into_iter().map(|name| (Fits::From(name), name));
        let mut fits = match self.is_tabs() {
            // They are beside its button there.
            true => Vec::new(),
            false => MODS.to_vec(),
        };
        fits.extend([
            (Fits::Kind(Kind::Windows), "Proton and Wine"),
            (Fits::Kind(Kind::Native), "Native"),
            (Fits::Kind(Kind::Emulator), EMULATORS),
        ]);
        fits.extend(sources);
        fits.extend([
            (Fits::Unreal, "Unreal"),
            (Fits::Unity, "Unity"),
            (Fits::Other, "Other"),
            (Fits::Outdated, "Update available"),
        ]);
        let mut lines = Vec::new();
        for group in fits.chunk_by(|(a, _), (b, _)| a.group() == b.group()) {
            let chips = group.iter().map(|(fits, name)| {
                let chip = self.fits_chip((*name).into(), *fits, name);
                chip.sized(28., text::SMALL)
                    .on_click(Self::turn_fits(*fits, cx))
            });
            lines.push(menu_title(t, l(group[0].0.group())).into_any_element());
            let chips = div().flex().flex_wrap().gap(px(6.)).children(chips);
            lines.push(
                chips
                    .max_w(px(400.))
                    .px(px(9.))
                    .py(px(4.))
                    .into_any_element(),
            );
        }
        if !self.fits.is_empty() {
            let clear = cx.listener(|main, _, _, cx| {
                main.fits.clear();
                cx.notify();
            });
            lines.push(menu_rule(t).into_any_element());
            lines.push(menu_item(t, l("Clear filters"), false, clear).into_any_element());
        }
        lines
    }

    fn list_menu(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let button = Button::icon("list", "gear", l("Game list options"))
            .sized(30., text::BODY)
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::List, cx)));
        let sizes = [
            (Covers::Small, "Small"),
            (Covers::Medium, "Medium"),
            (Covers::Large, "Large"),
        ];
        let lines = |cx: &mut Context<Self>| {
            let sizes = sizes.map(|(covers, name)| {
                let choose = cx.listener(move |main, _, _, cx| {
                    main.menu = None;
                    main.keep_look(cx, |look| (look.covers, look.columns) = (covers, None));
                });
                menu_item(t, l(name), self.look.covers == covers, choose).into_any_element()
            });
            let reset = cx.listener(|main, _, _, cx| {
                main.menu = None;
                main.keep_look(cx, |look| look.columns = None);
            });
            let edit = cx.listener(|main, _, window, cx| {
                main.open_section(None, window, cx);
                main.is_editing = true;
            });
            let mut lines = vec![
                menu_item(t, l("Edit layout"), false, edit).into_any_element(),
                menu_rule(t).into_any_element(),
                menu_title(t, l("Cover size")).into_any_element(),
            ];
            lines.extend(sizes);
            lines.push(menu_title(t, l("Width")).into_any_element());
            let is_usual = self.look.columns.is_none();
            let line = menu_item(t, l("Fits the window"), is_usual, reset);
            lines.push(line.into_any_element());
            lines.push(menu_title(t, l("Cards")).into_any_element());
            lines.extend(Card::ALL.map(|card| {
                let turn = cx.listener(move |main, _, _, cx| main.turn_card(card, cx));
                menu_item(t, l(card.name()), self.has_card(card), turn).into_any_element()
            }));
            lines
        };
        self.with_menu(t, Menu::List, false, button, lines, cx)
    }

    fn over_covers(t: &Theme, title: String) -> AnyElement {
        div()
            .flex()
            .items_end()
            .h(px(34.))
            .pb(px(8.))
            .px(px(6.))
            .text_size(text::BODY)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.text)
            .child(title)
            .into_any_element()
    }

    fn row(&self, t: &Theme, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        match row {
            Row::Title(title) => Self::over_covers(t, l(title).into()),
            Row::Inside(name) => Self::over_covers(t, lf("Games in {0}", &[name])),
            Row::Covers(games) if self.is_tabs() => {
                let lines: Vec<_> = games.iter().map(|game| self.line(t, game, cx)).collect();
                div().children(lines).into_any_element()
            }
            Row::Covers(games) => {
                let covers: Vec<_> = games.iter().map(|game| self.cover(t, game, cx)).collect();
                div()
                    .flex()
                    .px(px(GAP / 2.))
                    .gap(px(GAP))
                    .pb(px(17.))
                    .children(covers)
                    .into_any_element()
            }
        }
    }

    /// What a game in the list does when it is pointed at, chosen or started.
    pub(crate) fn answering(
        &self,
        element: Stateful<Div>,
        t: &Theme,
        game: &Arc<Game>,
        tip: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (picked, pointed, focus) = (game.clone(), game.clone(), t.focus);
        element
            .focusable()
            .tab_index(0)
            .focus_visible(move |s| s.bg(focus.opacity(0.2)))
            .cursor_pointer()
            .tooltip(tooltip(tip))
            .on_click(
                cx.listener(move |main, event: &gpui::ClickEvent, window, cx| {
                    main.notice = None;
                    main.pick_game(picked.clone(), window, cx);
                    if event.click_count() == 2 && main.running == Running::No {
                        main.play(picked.clone(), false, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |main, event: &gpui::MouseDownEvent, _, cx| {
                    main.point_at(pointed.clone(), event.position, cx);
                }),
            )
    }

    fn cover(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let wide = cover_width(self.look.covers);
        let fold = self.fold_button(game, cx);
        let chosen = self.chosen.as_ref().is_some_and(|g| g.id == game.id);
        let is_outdated = self.is_outdated(game);
        let is_suspended = chosen && self.running == Running::Suspended;
        let tip = match is_outdated {
            true => lf("{0}: update available", &[&game.name]),
            false => game.name.clone(),
        };
        let element = div()
            .id(gpui::SharedString::from(game.id.clone()))
            .role(Role::Button)
            .aria_label(format!("{}, {}", game.name, game.kind_name()))
            .aria_selected(chosen);
        // RHI's own purple around a game with an update is brighter than its marks'.
        let line = match (chosen, is_suspended, is_outdated) {
            (true, false, _) => t.accent,
            (_, true, _) => t.warn,
            (_, _, true) => t.dots[2].opacity(0.8),
            _ => t.line,
        };
        let hover = if chosen || is_outdated {
            line
        } else {
            t.cover_hover
        };
        self.answering(element, t, game, tip, cx)
            .group("cover")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(wide))
            .rounded(corner::MEDIUM)
            .child(
                div()
                    .relative()
                    .w(px(wide))
                    .h(px(wide * 1.5))
                    .rounded(corner::MEDIUM)
                    .border_2()
                    .border_color(line)
                    .group_hover("cover", move |s| s.border_color(hover))
                    .child(cover(t, game, 8.).size_full())
                    .when(is_outdated, |d| {
                        let mark = Self::update_mark(t);
                        d.child(mark.absolute().top(px(6.)).left(px(6.)))
                    })
                    .children(fold.map(|fold| {
                        let place = div().absolute().bottom(px(6.)).right(px(6.));
                        place.child(fold)
                    }))
                    .when(is_suspended, |d| {
                        let mark = pill(t.starred, l("Suspended")).text_size(text::CAPTION);
                        let place = div().absolute().bottom(px(5.)).left_0().right_0();
                        d.child(
                            place
                                .flex()
                                .justify_center()
                                .child(mark.px(px(5.)).py(px(1.))),
                        )
                    })
                    .when(self.parasol.choice(&game.id).is_hidden, |d| d.opacity(0.6)),
            )
            .child(
                div()
                    .px(px(2.))
                    .pt(px(8.))
                    .text_size(text::SMALL)
                    .line_height(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(game.name.clone()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_played_last_night_was_not_played_today() {
        let now = "2026-03-10T09:00:00Z".parse().unwrap();
        let now = ZonedDateTime::new(now, jiff::tz::TimeZone::UTC);
        let at = |text: &str| {
            let at: jiff::Timestamp = text.parse().unwrap();
            when(Some(at.try_into().unwrap()), &now)
        };
        assert_eq!(at("2026-03-10T00:10:00Z"), "Played today");
        assert_eq!(at("2026-03-09T23:50:00Z"), "Played this week");
        assert_eq!(at("2026-03-03T10:00:00Z"), "Played this month");
        assert_eq!(at("2026-02-01T10:00:00Z"), "Played earlier");
        assert_eq!(when(None, &now), "Never played");
    }

    #[test]
    fn the_arrows_go_through_rows_of_any_length() {
        let rows = [3, 1, 2];
        let go = |at, way| step(&rows, at, way);
        assert_eq!(go((0, 2), Way::Right), (1, 0));
        assert_eq!(go((1, 0), Way::Left), (0, 2));
        assert_eq!(go((0, 2), Way::Down), (1, 0));
        assert_eq!(go((2, 1), Way::Up), (1, 0));
        assert_eq!(go((0, 1), Way::Up), (0, 1));
        assert_eq!(go((2, 1), Way::Right), (2, 1));
    }

    #[test]
    fn the_name_that_starts_with_the_search_answers_best() {
        let best = ["War Thunder", "Total War", "Stewart"].map(|name| answers(name, "war"));
        assert_eq!(best, [0, 1, 2]);
    }

    #[test]
    fn the_list_keeps_whole_columns_and_leaves_the_page_its_room() {
        let small = |chosen, width| measure(chosen, Covers::Small, width);
        assert_eq!(small(None, 3440.), (7, 718.));
        assert_eq!(small(None, 1440.).0, 3);
        assert_eq!(small(Some(12), 1440.).0, 7);
        assert_eq!(small(Some(1), 3440.).0, 3);
        assert_eq!(columns_at(718., Covers::Small), 7);
        assert_eq!(columns_at(760., Covers::Small), 7);
    }
}
