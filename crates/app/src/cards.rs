//! The page's cards: what is known of the chosen game beside its mods.

use crate::lang::{l, lf};
use crate::menus::Menu;
use crate::page::{columns, row};
use crate::panel::Section;
use crate::theme::{Theme, corner, text};
use crate::view::Main;
use crate::widgets::{
    Button, Tip, dim, focusable, grid, heading, hint, icon, link, menu_item, open_page, panel,
    progress, segment, thumb, tooltip,
};
use gpui::{
    AnyElement, AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    StyledImage, div, img, list, prelude::FluentBuilder, px, relative,
};
use jiff::{Timestamp, ToSpan, ZonedDateTime, civil::Date, tz::TimeZone};
use parasol_core::base::files::plain_name;
use parasol_core::base::web::encoded;
use parasol_core::games::Game;
use parasol_core::games::achievements::Achievement;
use parasol_core::games::sessions::Session;
use parasol_core::games::steam::Screenshot;
use parasol_core::journal::{Change, What};
use parasol_core::settings::Look;
use parasol_core::sources::about::{About, News};
use parasol_core::sources::beat::Beat;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Card {
    Achievements,
    Screenshots,
    News,
    About,
    Activity,
    Beat,
    Changes,
    Notes,
}

/// A part of the page the cards are in, named so in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Left,
    Middle,
    Right,
}

impl Column {
    const ALL: [Self; 3] = [Self::Left, Self::Middle, Self::Right];
}

/// The cards of each column in their order: as the user moved them, else as RHI has them.
pub fn placed(look: &Look) -> [Vec<Card>; 3] {
    let named = |name: &String| Card::ALL.into_iter().find(|card| card.name() == name);
    let mut out = Column::ALL.map(|column| {
        let names = look
            .places
            .get(&format!("{column:?}"))
            .into_iter()
            .flatten();
        names.filter_map(named).collect::<Vec<_>>()
    });
    for card in Card::ALL {
        if !out.iter().flatten().any(|one| *one == card) {
            out[card.usual() as usize].push(card);
        }
    }
    out
}

/// Puts a card before another, or at the end of a column.
pub fn put(look: &mut Look, card: Card, column: Column, before: Option<Card>) {
    if before == Some(card) {
        return;
    }
    let mut places = placed(look);
    for cards in &mut places {
        cards.retain(|one| *one != card);
    }
    let cards = &mut places[column as usize];
    let at = before.and_then(|before| cards.iter().position(|one| *one == before));
    cards.insert(at.unwrap_or(cards.len()), card);
    look.places = Column::ALL
        .into_iter()
        .zip(places)
        .map(|(column, cards)| {
            let names = cards.into_iter().map(|card| card.name().to_string());
            (format!("{column:?}"), names.collect())
        })
        .collect();
}

/// A card held by the mouse.
pub struct Held(pub Card);

impl Card {
    pub const ALL: [Self; 8] = [
        Self::Achievements,
        Self::Screenshots,
        Self::News,
        Self::About,
        Self::Activity,
        Self::Beat,
        Self::Changes,
        Self::Notes,
    ];

    fn usual(self) -> Column {
        match self {
            Self::Achievements => Column::Left,
            Self::Screenshots | Self::News => Column::Middle,
            _ => Column::Right,
        }
    }

    /// Only there once asked for.
    fn is_extra(self) -> bool {
        matches!(self, Self::Changes | Self::Notes)
    }

    /// It can hold more than there is room for, and so takes the height that is left.
    pub fn is_long(self) -> bool {
        !matches!(self, Self::About | Self::Beat | Self::Notes)
    }

    /// In English, and so in `l`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Achievements => "Achievements",
            Self::Screenshots => "Screenshots",
            Self::News => "News",
            Self::About => "About the game",
            Self::Activity => "Play activity",
            Self::Beat => "Time to beat",
            Self::Changes => "Recent changes",
            Self::Notes => "Notes",
        }
    }
}

/// Of the game with this id, each part as it arrives; none until then.
#[derive(Default)]
pub struct Beside {
    pub id: String,
    pub about: Option<Option<About>>,
    pub news: Option<Vec<News>>,
    pub screenshots: Vec<Screenshot>,
    pub achievements: Option<Vec<Achievement>>,
    pub sessions: Vec<Session>,
    pub changes: Vec<Change>,
    pub beat: Option<Option<Beat>>,
    pub engine: Option<String>,
    pub size: Option<u64>,
    /// The pictures of the news and the achievements that are here, by their address.
    pub pictures: BTreeMap<String, PathBuf>,
}

/// Where each card is scrolled to.
#[derive(Default)]
pub struct Scrolls {
    screenshots: ScrollHandle,
    news: ScrollHandle,
    about: ScrollHandle,
    activity: ScrollHandle,
    changes: ScrollHandle,
}

impl Scrolls {
    pub fn to_top(&self) {
        let Self {
            screenshots,
            news,
            about,
            activity,
            changes,
        } = self;
        for one in [screenshots, news, about, activity, changes] {
            one.set_offset(gpui::point(px(0.), px(0.)));
        }
    }
}

fn here(at: Timestamp) -> ZonedDateTime {
    ZonedDateTime::new(at, TimeZone::system())
}

/// `Today`, `Yesterday`, `5 days ago`, else the date.
fn day_name(at: Date, today: Date) -> String {
    let days = today.since(at).map_or(0, |span| span.get_days());
    match days {
        ..=0 => l("Today").into(),
        1 => l("Yesterday").into(),
        2..14 => lf("{0} days ago", &[&days]),
        _ => at.strftime("%-d %b %Y").to_string(),
    }
}

pub fn lasting(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, 0) => "—".into(),
        (0, minutes) => lf("{0} min", &[&minutes]),
        (hours @ ..10, minutes @ 1..) => lf("{0} h {1} min", &[&hours, &minutes]),
        (hours, _) => lf("{0} h", &[&hours]),
    }
}

fn whole_minutes(seconds: i64) -> u64 {
    match seconds {
        ..=0 => 0,
        _ => (((seconds + 30) / 60) as u64).max(1),
    }
}

/// How many seconds were played on each of `number` days from `first`: one that runs past
/// midnight counts on both.
fn per_day(sessions: &[Session], first: Date, number: usize, zone: &TimeZone) -> Vec<i64> {
    let starts = |nth: usize| {
        let day = first.checked_add((nth as i64).days()).ok()?;
        let start = zone.to_timestamp(day.at(0, 0, 0, 0)).ok()?;
        Some(start.as_second())
    };
    let edges: Vec<i64> = (0..=number).map_while(starts).collect();
    let part = |edges: &[i64]| {
        let of = |one: &Session| {
            let (start, end) = (one.start.as_second(), one.end.as_second());
            (end.min(edges[1]) - start.max(edges[0])).max(0)
        };
        sessions.iter().map(of).sum()
    };
    edges.windows(2).map(part).collect()
}

/// A bar of the chart: when, the same shorter, and for how many seconds.
type Bar = (String, String, i64);

fn by_day(sessions: &[Session], today: Date, zone: &TimeZone) -> Vec<Bar> {
    const DAYS: usize = 30;
    let first = today.saturating_sub((DAYS as i64 - 1).days());
    let sums = per_day(sessions, first, DAYS, zone).into_iter();
    sums.enumerate()
        .map(|(nth, sum)| {
            let day = first.saturating_add((nth as i64).days());
            let name = day.strftime("%a %-d %b").to_string();
            (name, day.strftime("%-d %b").to_string(), sum)
        })
        .collect()
}

fn by_month(sessions: &[Session], today: Date, zone: &TimeZone) -> Vec<Bar> {
    let first = today.first_of_month().saturating_sub(11.months());
    (0..12)
        .map(|nth: i64| {
            let month = first.saturating_add(nth.months());
            let days = month.days_in_month() as usize;
            let sum = per_day(sessions, month, days, zone).iter().sum();
            let name = month.strftime("%B %Y").to_string();
            (name, month.strftime("%b").to_string(), sum)
        })
        .collect()
}

fn note(t: &Theme, text: impl Into<SharedString>) -> Div {
    dim(t, text).text_color(t.dim)
}

/// A number with what it is above it.
fn figure(t: &Theme, label: &'static str, holds: String, size: f32) -> Div {
    let ink = if holds == "—" { t.dim } else { t.ink };
    div()
        .min_w_0()
        .px(px(if size < 16. { 9. } else { 12. }))
        .py(px(11.))
        .rounded(corner::CARD)
        .bg(t.card)
        .border_1()
        .border_color(t.line)
        .child(hint(t, label).truncate())
        .child(
            div()
                .pt(px(4.))
                .text_size(px(size))
                .line_height(px(size * 1.3))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink)
                .truncate()
                .child(holds),
        )
}

/// What a card holds, scrolled inside it.
fn scrolled(t: &Theme, id: &'static str, at: &ScrollHandle, holds: Div) -> Div {
    let bar = thumb(
        t,
        -f32::from(at.offset().y),
        f32::from(at.max_offset().y),
        f32::from(at.bounds().size.height),
    );
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(at)
                .px(px(20.))
                .pb(px(20.))
                .child(holds),
        )
        .children(bar)
}

fn body() -> Div {
    div().px(px(20.)).pb(px(20.))
}

impl Main {
    pub(crate) fn has_card(&self, card: Card) -> bool {
        match card.is_extra() {
            true => self.look.opened_cards.contains(card.name()),
            false => !self.look.closed_cards.contains(card.name()),
        }
    }

    /// Takes a card off the page, or puts it back.
    pub(crate) fn turn_card(&mut self, card: Card, cx: &mut Context<Self>) {
        self.keep_look(cx, |look| {
            let cards = match card.is_extra() {
                true => &mut look.opened_cards,
                false => &mut look.closed_cards,
            };
            if !cards.remove(card.name()) {
                cards.insert(card.name().into());
            }
        });
    }

    /// A card as it is, or while the page is changed, one to be held and dropped before another.
    pub(crate) fn movable(
        &self,
        t: &Theme,
        card: Card,
        column: Column,
        holds: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        if !self.is_editing {
            return holds;
        }
        let accent = t.accent;
        let drop = cx.listener(move |main, held: &Held, _, cx| {
            main.keep_look(cx, |look| put(look, held.0, column, Some(card)));
        });
        let hide = Button::icon(
            SharedString::from(format!("hide {}", card.name())),
            "close",
            l("Hide this section. Add section brings it back."),
        )
        .on_click(cx.listener(move |main, _, _, cx| main.turn_card(card, cx)));
        let over = div()
            .id(SharedString::from(format!("hold {}", card.name())))
            .absolute()
            .inset_0()
            .flex()
            .justify_end()
            .p(px(10.))
            .rounded(corner::PANEL)
            .border_2()
            .border_dashed()
            .border_color(accent.opacity(0.7))
            .bg(t.page.opacity(0.35))
            .occlude()
            .cursor_grab()
            .on_drag(Held(card), move |held, _, _, cx| {
                let name = l(held.0.name()).into();
                cx.new(|_| Tip(name))
            })
            .drag_over::<Held>(move |style, _, _, _| style.bg(accent.opacity(0.25)))
            .on_drop(drop)
            .child(hide);
        holds.relative().child(over)
    }

    /// Where a card is dropped to be the last of a column; there only while the page is changed.
    pub(crate) fn column_end(
        &self,
        t: &Theme,
        column: Column,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let accent = t.accent;
        self.is_editing.then(|| {
            div().flex_none().child(
                div()
                    .id(SharedString::from(format!("end {column:?}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(44.))
                    .rounded(corner::CARD)
                    .border_2()
                    .border_dashed()
                    .border_color(t.plain.line)
                    .text_size(text::SMALL)
                    .text_color(t.dim)
                    .drag_over::<Held>(move |style, _, _, _| style.bg(accent.opacity(0.25)))
                    .on_drop(cx.listener(move |main, held: &Held, _, cx| {
                        main.keep_look(cx, |look| put(look, held.0, column, None));
                    }))
                    .child(l("Drop a section here")),
            )
        })
    }

    /// Over the page while it is changed.
    pub(crate) fn edit_bar(&self, t: &Theme, height: f32, cx: &mut Context<Self>) -> Option<Div> {
        if !self.is_editing {
            return None;
        }
        let hidden: Vec<Card> = Card::ALL
            .into_iter()
            .filter(|card| !self.has_card(*card))
            .collect();
        let add = Button::new("add-section", l("Add section"))
            .ending("down")
            .enabled(!hidden.is_empty())
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::Cards, cx)));
        let lines = |cx: &mut Context<Self>| {
            let line = |card: Card| {
                let add = cx.listener(move |main, _, _, cx| {
                    main.menu = None;
                    main.turn_card(card, cx);
                });
                menu_item(t, l(card.name()), false, add).into_any_element()
            };
            hidden.into_iter().map(line).collect()
        };
        let reset = cx.listener(|main, _, _, cx| {
            main.keep_look(cx, |look| {
                look.places.clear();
                look.closed_cards.clear();
                look.opened_cards.clear();
            });
        });
        let done = cx.listener(|main, _, _, cx| {
            main.is_editing = false;
            cx.notify();
        });
        Some(
            row()
                .flex_none()
                .h(px(height))
                .px(px(20.))
                .bg(t.action.ground)
                .text_size(text::BODY)
                .text_color(t.action.ink)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(l("Drag a section to move it.")),
                )
                .child(self.with_menu(t, Menu::Cards, true, add, lines, cx))
                .child(Button::new("reset-layout", l("Reset layout")).on_click(reset))
                .child(
                    Button::new("done-layout", l("Done"))
                        .primary()
                        .on_click(done),
                ),
        )
    }

    /// The card's title, what is beside it, and the button that takes it off the page.
    fn card_of(&self, t: &Theme, card: Card, more: Vec<AnyElement>, cx: &mut Context<Self>) -> Div {
        let close = Button::icon(
            card.name(),
            "close",
            l("Hide this card. The cog by the game counts brings it back."),
        )
        .sized(28., px(10.))
        .on_click(cx.listener(move |main, _, _, cx| main.turn_card(card, cx)));
        let number = match (card, self.beside.screenshots.len()) {
            (Card::Screenshots, number @ 1..) => Some(number.to_string()),
            _ => None,
        };
        let head = div()
            .child(heading(t, l(card.name())).min_w_0().truncate())
            .child(note(t, number.unwrap_or_default()).flex_1())
            .children(more)
            .child(close);
        panel(t, head)
    }

    /// One card. Of a height its parent gives it when `is_filled`, else as high as it needs.
    pub(crate) fn card(
        &self,
        t: &Theme,
        card: Card,
        game: &Game,
        width: f32,
        is_filled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        match card {
            Card::Achievements => self.achievements(t, width, cx),
            Card::Screenshots => self.screenshots(t, width, is_filled, cx),
            Card::News => self.news(t, game, width, is_filled, cx),
            Card::About => self.about(t, is_filled, cx),
            Card::Activity => self.activity(t, game, width, is_filled, cx),
            Card::Beat => self.beat(t, game, cx),
            Card::Changes => self.changes(t, is_filled, cx),
            Card::Notes => self.note_card(t, cx),
        }
    }

    fn note_card(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let card = self.card_of(t, Card::Notes, Vec::new(), cx);
        // The same box cannot be in two places: the panel has it while it is open.
        let holds = match self.open {
            Some(Section::Notes) => div(),
            _ => div().h(px(130.)).child(self.fields.note.clone()),
        };
        card.child(body().child(holds))
    }

    fn changes(&self, t: &Theme, is_filled: bool, cx: &mut Context<Self>) -> Div {
        let card = self.card_of(t, Card::Changes, Vec::new(), cx);
        let changes = &self.beside.changes;
        if changes.is_empty() {
            let text = l(
                "Nothing has changed yet. Parasol lists everything it installs, updates or \
                 removes here.",
            );
            return card.child(body().child(note(t, text)));
        }
        let today = ZonedDateTime::now().date();
        let lines = changes.iter().map(|one| {
            let text = match one.what {
                What::Installed => "{0} installed",
                What::Updated => "{0} updated",
                What::Removed => "{0} removed",
            };
            let versions = match (&one.from, &one.to) {
                (Some(from), Some(to)) => format!("{from} → {to}"),
                (from, to) => from.as_ref().or(to.as_ref()).cloned().unwrap_or_default(),
            };
            let day = day_name(here(one.at).date(), today);
            row()
                .gap(px(12.))
                .text_size(text::BODY)
                .line_height(px(18.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(lf(text, &[&one.name])))
                        .child(note(t, versions).text_size(text::SMALL).truncate()),
                )
                .child(note(t, day).flex_none().text_size(text::SMALL))
        });
        let holds = div().flex().flex_col().gap(px(10.)).children(lines);
        card.child(self.fill(t, is_filled, "changes", &self.scrolls.changes, holds))
    }

    fn fill(
        &self,
        t: &Theme,
        is_filled: bool,
        id: &'static str,
        at: &ScrollHandle,
        holds: Div,
    ) -> Div {
        match is_filled {
            true => scrolled(t, id, at, holds),
            false => body().child(holds),
        }
    }

    // Achievements

    /// Those the search leaves, a title before the earned and before the others.
    pub(crate) fn sort_achievements(&mut self, cx: &mut Context<Self>) {
        let text = self.seek.read(cx).text(cx).to_lowercase();
        let text = text.trim();
        let shows = self.look.shows_secrets;
        let all = self.beside.achievements.iter().flatten().enumerate();
        let fits = |one: &Achievement| {
            let told = !one.is_secret || one.is_earned || shows;
            text.is_empty()
                || told && one.name.to_lowercase().contains(text)
                || told && one.about.to_lowercase().contains(text)
        };
        let (earned, locked): (Vec<_>, Vec<_>) = all
            .filter(|(_, one)| fits(one))
            .partition(|(_, one)| one.is_earned);
        let group = |title: &'static str, group: Vec<(usize, &Achievement)>| {
            let title = Line::Title(lf(title, &[&group.len()]));
            let ones = group.into_iter().map(|(nth, _)| Line::One(nth));
            std::iter::once(title).chain(ones).collect::<Vec<_>>()
        };
        let mut lines = Vec::new();
        for (title, ones) in [("Unlocked ({0})", earned), ("Locked ({0})", locked)] {
            if !ones.is_empty() {
                lines.extend(group(title, ones));
            }
        }
        self.earned.reset(lines.len());
        self.lines = lines;
        cx.notify();
    }

    fn achievements(&self, t: &Theme, width: f32, cx: &mut Context<Self>) -> Div {
        let card = self.card_of(t, Card::Achievements, Vec::new(), cx);
        let all = match &self.beside.achievements {
            None => return card.child(body().child(note(t, l("Loading...")))),
            Some(all) if all.is_empty() => {
                let text = l("No achievements found for this game on this PC.");
                return card.child(body().child(note(t, text)));
            }
            Some(all) => all,
        };
        let earned = all.iter().filter(|one| one.is_earned).count();
        let share = earned as f32 / all.len() as f32;
        let strong = |text: String| {
            div()
                .text_size(text::LABEL)
                .font_weight(FontWeight::SEMIBOLD)
                .child(text)
        };
        let summary = crate::widgets::card(t)
            .gap(px(10.))
            .child(
                row()
                    .child(
                        strong(lf("{0} of {1} achievements earned", &[&earned, &all.len()]))
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(
                        strong(format!("({}%)", (share * 100.) as u32))
                            .flex_none()
                            .text_color(t.text),
                    ),
            )
            .child(progress(t, share))
            .when(all.iter().all(|one| one.rarity.is_none()), |d| {
                d.child(
                    note(t, l("Steam did not say how rare these achievements are."))
                        .text_size(text::CAPTION),
                )
            });
        let shows = self.look.shows_secrets;
        let secrets = Button::new("secrets", l("Show hidden"))
            .sized(36., text::SMALL)
            .light()
            .when(shows, |b| b.paint(t.on))
            .on_click(cx.listener(|main, _, _, cx| {
                main.keep_look(cx, |look| look.shows_secrets = !look.shows_secrets);
                main.sort_achievements(cx);
            }));
        let theme = *t;
        let is_narrow = width < 490.;
        let list = list(
            self.earned.clone(),
            cx.processor(move |main, nth: usize, _, _| match main.lines.get(nth) {
                Some(line) => main.achievement(&theme, line, is_narrow),
                None => div().into_any_element(),
            }),
        );
        let bar = thumb(
            t,
            -f32::from(self.earned.scroll_px_offset_for_scrollbar().y),
            f32::from(self.earned.max_offset_for_scrollbar().y),
            f32::from(self.earned.viewport_bounds().size.height),
        );
        let none = self.lines.is_empty();
        card.child(div().flex_none().px(px(20.)).child(summary))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(8.))
                    .px(px(20.))
                    .py(px(12.))
                    .child(div().flex_1().min_w_0().child(self.seek.clone()))
                    .child(secrets),
            )
            .when(none, |d| {
                d.child(body().child(note(t, l("No achievements match your search."))))
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .mb(px(8.))
                    .child(list.size_full().px(px(20.)))
                    .children(bar),
            )
    }

    fn achievement(&self, t: &Theme, line: &Line, is_narrow: bool) -> AnyElement {
        let nth = match line {
            Line::Title(title) => {
                return div()
                    .px(px(2.))
                    .pt(px(6.))
                    .pb(px(7.))
                    .text_size(text::SMALL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.dim)
                    .child(title.clone())
                    .into_any_element();
            }
            Line::One(nth) => *nth,
        };
        let all = self.beside.achievements.as_ref();
        let Some(one) = all.and_then(|all| all.get(nth)) else {
            return div().into_any_element();
        };
        let is_kept = one.is_secret && !one.is_earned && !self.look.shows_secrets;
        let (name, about) = match is_kept {
            true => (
                l("Hidden achievement"),
                l("Details are shown once you unlock it."),
            ),
            false => (one.name.as_str(), one.about.as_str()),
        };
        let picture = one.picture.as_ref();
        let picture = picture.and_then(|url| self.beside.pictures.get(url));
        let small = |text: String, ink| {
            div()
                .text_size(text::SMALL)
                .line_height(px(16.))
                .text_color(ink)
                .child(text)
        };
        let earned = one.is_earned.then(|| {
            let when = one.earned.map(here);
            let when = when.map(|at| at.strftime("%-d %b %Y, %H:%M").to_string());
            let text = match when {
                Some(when) => lf("Unlocked {0}", &[&when]),
                None => l("Unlocked").into(),
            };
            small(text, t.text).flex_none()
        });
        let (beside, under) = match is_narrow {
            true => (None, earned),
            false => (earned, None),
        };
        let rare = one.rarity.map(|share| {
            small(
                lf(
                    "{0}% of players have this achievement",
                    &[&format!("{share:.1}")],
                ),
                t.dim,
            )
            .text_size(text::CAPTION)
        });
        let (ground, ink, text) = match one.is_earned {
            true => (t.card, t.ink, t.text),
            false => (t.locked, t.text, t.dim),
        };
        div()
            .pb(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .pl(px(12.))
                    .pr(px(16.))
                    .py(px(10.))
                    .rounded(corner::CONTROL)
                    .bg(ground)
                    .border_1()
                    .border_color(t.line)
                    .child(
                        div()
                            .flex_none()
                            .size(px(56.))
                            .rounded(corner::SMALL)
                            .bg(t.plain.ground)
                            .when(!one.is_earned, |d| d.opacity(0.7))
                            .children(picture.map(|path| {
                                img(path.clone())
                                    .size_full()
                                    .rounded(corner::SMALL)
                                    .object_fit(ObjectFit::Cover)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(text::LABEL)
                                    .line_height(px(19.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink)
                                    .child(name.to_string()),
                            )
                            .when(!about.is_empty(), |d| {
                                d.child(small(about.to_string(), text))
                            })
                            .children(rare)
                            .children(under),
                    )
                    .children(beside),
            )
            .into_any_element()
    }

    // About

    fn about(&self, t: &Theme, is_filled: bool, cx: &mut Context<Self>) -> Div {
        let card = self.card_of(t, Card::About, Vec::new(), cx);
        let about = match &self.beside.about {
            Some(Some(about)) => about,
            None => return card.child(body().child(note(t, l("Loading...")))),
            Some(None) => {
                let text = l("The store has no information about this game.");
                return card.child(body().child(note(t, text)));
            }
        };
        let facts = about.facts.iter().map(|(label, holds)| {
            div()
                .flex()
                .gap(px(12.))
                .text_size(text::BODY)
                .line_height(px(18.))
                .child(
                    div()
                        .flex_none()
                        .w(px(89.))
                        .text_color(t.dim)
                        .child(l(label)),
                )
                .child(div().flex_1().min_w_0().child(holds.clone()))
        });
        let open = |name: &'static str, url: String| {
            link(name, None, name, move |_, _, cx| open_page(&url, cx))
        };
        let store = about.store.clone();
        let holds = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .when(!about.text.is_empty(), |d| {
                d.child(
                    dim(t, about.text.clone())
                        .line_height(px(21.))
                        .text_color(t.plain.ink),
                )
            })
            .child(div().flex().flex_col().gap(px(8.)).children(facts))
            .child(
                div()
                    .flex()
                    .gap(px(18.))
                    .children(store.map(|(name, url)| open(l(name), url)))
                    .children(about.website.clone().map(|url| open(l("Website"), url))),
            );
        card.child(self.fill(t, is_filled, "about", &self.scrolls.about, holds))
    }

    // Play activity

    fn activity(
        &self,
        t: &Theme,
        game: &Game,
        width: f32,
        is_filled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        const SHOWN: usize = 8;
        let card = self.card_of(t, Card::Activity, Vec::new(), cx);
        let sessions = &self.beside.sessions;
        let zone = TimeZone::system();
        let today = ZonedDateTime::now().date();
        let days = by_day(sessions, today, &zone);
        let told = game.played.last.and_then(|at| {
            let since = at.duration_since(SystemTime::UNIX_EPOCH).ok()?;
            Timestamp::from_second(since.as_secs() as i64).ok()
        });
        let last = sessions.last().map(|one| one.end).max(told);
        let counted: i64 = sessions.iter().map(Session::seconds).sum();
        let total = game.played.minutes.max(whole_minutes(counted));
        let lately = whole_minutes(days.iter().map(|(.., sum)| sum).sum());
        let last = last.map_or("—".into(), |at| {
            let day = here(at).date();
            let name = day_name(day, today);
            // A narrow card has no room for a day, a month and a year.
            let is_long = width < 440. && name.ends_with(&day.strftime(" %Y").to_string());
            match is_long {
                true if day.year() == today.year() => day.strftime("%-d %b").to_string(),
                true => day.strftime("%b %Y").to_string(),
                false => name,
            }
        });
        let size = if width < 440. { 15. } else { 17. };
        let figures = grid(3)
            .gap(px(8.))
            .child(figure(t, l("Last played"), last, size))
            .child(figure(t, l("In total"), lasting(total), size))
            .child(figure(t, l("Last 30 days"), lasting(lately), size));
        let mut holds = div().flex().flex_col().gap(px(14.)).child(figures);
        if sessions.is_empty() {
            let text = match game.steam_app() {
                Some(_) => l(
                    "Nothing to show yet. The Steam log has no record of you playing \
                              this game.",
                ),
                None => l(
                    "Nothing to show yet. From now on, Parasol tracks when you play while it is \
                     open.",
                ),
            };
            holds = holds.child(note(t, text));
        } else {
            let bars = match self.by_month {
                true => by_month(sessions, today, &zone),
                false => days,
            };
            holds = holds
                .child(self.chart_head(t, &bars, cx))
                .child(chart(t, bars))
                .child(
                    div()
                        .text_size(text::BODY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text)
                        .child(l("Last sessions")),
                )
                .child(
                    div().flex().flex_col().gap(px(8.)).children(
                        sessions
                            .iter()
                            .rev()
                            .take(SHOWN)
                            .map(|one| session(t, one, today)),
                    ),
                );
        }
        card.child(self.fill(t, is_filled, "activity", &self.scrolls.activity, holds))
    }

    fn chart_head(&self, t: &Theme, bars: &[Bar], cx: &mut Context<Self>) -> Div {
        let most = bars.iter().map(|(.., sum)| *sum).max().unwrap_or_default();
        let played = lasting(whole_minutes(most));
        let text = match (most, self.by_month) {
            (0, true) => l("Not played in the last 12 months").into(),
            (0, false) => l("Not played in the last 30 days").into(),
            (_, true) => lf("Most in a month: {0}", &[&played]),
            (_, false) => lf("Most in a day: {0}", &[&played]),
        };
        let choices = [("30 days", false), ("12 months", true)];
        let choices = choices.map(|(name, by_month)| {
            segment(name, l(name), self.by_month == by_month, t).on_click(cx.listener(
                move |main, _, _, cx| {
                    main.by_month = by_month;
                    cx.notify();
                },
            ))
        });
        row()
            .child(
                note(t, text)
                    .flex_1()
                    .min_w_0()
                    .text_size(text::SMALL)
                    .truncate(),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(190.))
                    .p(px(3.))
                    .rounded(corner::CONTROL)
                    .bg(t.side)
                    .border_1()
                    .border_color(t.line)
                    .children(choices),
            )
    }

    // Time to beat

    fn beat(&self, t: &Theme, game: &Game, cx: &mut Context<Self>) -> Div {
        let card = self.card_of(t, Card::Beat, Vec::new(), cx);
        let mut holds = div().flex().flex_col().gap(px(14.));
        let beat = self.beside.beat.as_ref().and_then(Option::as_ref);
        let goals = beat.map(|beat| {
            [
                (l("Main story"), beat.story),
                (l("Main + extras"), beat.extras),
                ("100%", beat.all),
            ]
        });
        holds = match goals {
            Some(goals) => {
                let goals = goals.map(|(name, long)| figure(t, name, lasting(long), 22.));
                holds.child(grid(3).gap(px(8.)).children(goals))
            }
            None if self.beside.beat.is_none() => holds.child(note(t, l("Loading..."))),
            None => holds.child(note(t, l("IGDB has no times for this game yet."))),
        };
        let played = game.played.minutes;
        if played > 0 {
            let goals = goals.unwrap_or_default();
            let is_told = goals.iter().any(|(_, long)| *long > 0);
            let next = goals.into_iter().find(|(_, long)| *long > played);
            let done = next.map_or(1., |(_, long)| played as f32 / long as f32);
            holds = holds.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        row()
                            .child(
                                dim(t, lf("You have played {0}", &[&lasting(played)]))
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(t.plain.ink),
                            )
                            .children(next.map(|(name, _)| {
                                note(t, lf("Next: {0}", &[&name])).text_size(text::SMALL)
                            })),
                    )
                    .when(is_told, |d| d.child(progress(t, done))),
            );
        }
        let from = beat.map(|beat| {
            let text = match beat.players {
                1 => l("Average of 1 player on IGDB").to_string(),
                number => lf("Average of {0} players on IGDB", &[&number]),
            };
            match beat.page.clone() {
                Some(url) => link("igdb", None, text, move |_, _, cx| open_page(&url, cx))
                    .text_size(text::SMALL)
                    .into_any_element(),
                None => note(t, text).text_size(text::SMALL).into_any_element(),
            }
        });
        let search = encoded(&game.name);
        let search = format!("https://howlongtobeat.com/?q={search}");
        let other = link(
            "hltb",
            None,
            l("Look up on HowLongToBeat"),
            move |_, _, cx| {
                cx.open_url(&search);
            },
        );
        let links = div()
            .flex()
            .flex_wrap()
            .gap_x(px(14.))
            .gap_y(px(4.))
            .children(from)
            .child(other.text_size(text::SMALL));
        card.child(body().pb(px(18.)).child(holds.child(links)))
    }

    // Screenshots and news

    fn screenshots(&self, t: &Theme, width: f32, is_filled: bool, cx: &mut Context<Self>) -> Div {
        let shots = &self.beside.screenshots;
        let number = shots.len();
        let more = match number {
            0 => Vec::new(),
            _ => {
                let all = cx.listener(|main, _, window, cx| {
                    main.open_section(Some(Section::Screenshots), window, cx);
                });
                vec![
                    link("all-shots", None, l("Show all"), all)
                        .text_size(text::LABEL)
                        .into_any_element(),
                ]
            }
        };
        let card = self.card_of(t, Card::Screenshots, more, cx);
        if shots.is_empty() {
            let text = l("No screenshots of this game yet. Press F12 to take one in Steam.");
            return card.child(body().child(note(t, text)));
        }
        const MOST: usize = 24;
        let holds = self.shots(t, MOST, width - 40.);
        card.child(self.fill(
            t,
            is_filled,
            "screenshots",
            &self.scrolls.screenshots,
            holds,
        ))
    }

    /// At most so many, in as many columns as `width` has room for.
    pub(crate) fn shots(&self, t: &Theme, most: usize, width: f32) -> Div {
        let shots = self.beside.screenshots.iter().take(most);
        let small = shots.enumerate().map(|(nth, shot)| {
            let picture = shot.picture.clone();
            let element = div()
                .id(("shot", nth))
                .role(Role::Button)
                .aria_label(l("Open screenshot"));
            focusable(element, t, t.line)
                .aspect_ratio(16. / 9.)
                .rounded(corner::CONTROL)
                .cursor_pointer()
                .on_click(move |_, _, cx| cx.open_with_system(&picture))
                .child(
                    img(shot.small.clone())
                        .size_full()
                        .rounded(corner::CONTROL)
                        .object_fit(ObjectFit::Cover),
                )
        });
        let number = ((width / 190.) as usize).max(2);
        grid(number).children(small)
    }

    fn news(
        &self,
        t: &Theme,
        game: &Game,
        width: f32,
        is_filled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let card = self.card_of(t, Card::News, Vec::new(), cx);
        let news = match (&self.beside.news, game.steam_app()) {
            (Some(news), Some(_)) if !news.is_empty() => news,
            (told, app) => {
                let text = match (told, app) {
                    (_, None) => l("This game is not on Steam, so there is no news for it."),
                    (None, _) => l("Loading..."),
                    _ => l("There are no posts for this game yet."),
                };
                return card.child(body().child(note(t, text)));
            }
        };
        let today = ZonedDateTime::now().date();
        let has_room = width >= 420.;
        let items = news.iter().enumerate().map(|(nth, one)| {
            let url = one.url.clone();
            let hover = t.card_hover;
            let picture = one.picture.as_ref().filter(|_| has_room);
            let picture = picture.and_then(|url| self.beside.pictures.get(url));
            let at = one.at.duration_since(SystemTime::UNIX_EPOCH);
            let at = at.map_or(0, |since| since.as_secs() as i64);
            let day = here(Timestamp::from_second(at).unwrap_or_default()).date();
            let element = div()
                .id(("news", nth))
                .role(Role::Link)
                .aria_label(one.title.clone());
            focusable(element, t, t.line)
                .flex()
                .items_start()
                .gap(px(14.))
                .p(px(12.))
                .rounded(corner::CARD)
                .bg(t.card)
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .on_click(move |_, _, cx| open_page(&url, cx))
                .children(picture.map(|path| {
                    img(path.clone())
                        .flex_none()
                        .w(px(128.))
                        .h(px(72.))
                        .rounded(corner::CONTROL)
                        .object_fit(ObjectFit::Cover)
                }))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_size(text::LABEL)
                                .line_height(px(19.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .overflow_hidden()
                                .text_ellipsis()
                                .line_clamp(2)
                                .child(one.title.clone()),
                        )
                        .child(
                            row()
                                .gap(px(7.))
                                .text_size(text::SMALL)
                                .line_height(px(16.))
                                .text_color(t.dim)
                                .child(day_name(day, today))
                                .when(one.is_patch, |d| {
                                    d.child("·")
                                        .child(div().text_color(t.accent).child(l("Game update")))
                                }),
                        )
                        .child(
                            dim(t, one.text.clone())
                                .line_height(px(18.))
                                .overflow_hidden()
                                .text_ellipsis()
                                .line_clamp(2),
                        ),
                )
        });
        let all = game.steam_app().map(|app| {
            let url = format!("https://store.steampowered.com/news/app/{app}");
            let open = move |_: &_, _: &mut _, cx: &mut gpui::App| open_page(&url, cx);
            div()
                .flex()
                .child(link("all-news", None, l("All news on Steam"), open))
        });
        let holds = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(items)
            .children(all);
        card.child(self.fill(t, is_filled, "news", &self.scrolls.news, holds))
    }
}

/// A line of the achievements' list.
pub enum Line {
    Title(String),
    One(usize),
}

fn chart(t: &Theme, bars: Vec<Bar>) -> Div {
    const HIGH: f32 = 110.;
    let most = bars.iter().map(|(.., sum)| *sum).max().unwrap_or(1).max(1);
    let number = bars.len();
    let marks = [0, number / 2, number.saturating_sub(1)]
        .map(|nth| bars.get(nth).map(|(_, short, _)| short.clone()));
    let columns = bars.into_iter().enumerate().map(|(nth, (name, _, sum))| {
        let told: SharedString = match sum {
            0 => lf("{0}: not played", &[&name]).into(),
            _ => format!("{name}: {}", lasting(whole_minutes(sum))).into(),
        };
        div()
            .id(("bar", nth))
            .flex_1()
            .h_full()
            .flex()
            .items_end()
            .tooltip(tooltip(told))
            .when(sum > 0, |d| {
                let bar = div().w_full().rounded_t(px(3.)).bg(t.accent);
                d.child(bar.min_h(px(4.)).h(relative(sum as f32 / most as f32)))
            })
    });
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .flex()
                .h(px(HIGH))
                .gap(px(if number > 20 { 3. } else { 8. }))
                .border_b_1()
                .border_color(t.line)
                .children(columns),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(text::CAPTION)
                .line_height(px(15.))
                .text_color(t.dim)
                .children(marks.map(|mark| div().child(mark.unwrap_or_default()))),
        )
}

fn session(t: &Theme, one: &Session, today: Date) -> Div {
    let (start, end) = (here(one.start), here(one.end));
    let day = match start.year() == today.year() {
        true => start.strftime("%a %-d %b"),
        false => start.strftime("%-d %b %Y"),
    };
    let times = format!("{} – {}", start.strftime("%H:%M"), end.strftime("%H:%M"));
    div()
        .flex()
        .gap(px(12.))
        .text_size(text::BODY)
        .line_height(px(18.))
        .child(div().flex_1().child(day.to_string()))
        .child(div().flex_1().text_color(t.dim).child(times))
        .child(
            div()
                .flex_none()
                .w(px(90.))
                .text_right()
                .text_color(t.text)
                .child(lasting(whole_minutes(one.seconds()))),
        )
}

/// Cards in as many columns as `width` has room for, each column as long as it is.
pub fn stacked(cards: Vec<Div>, width: f32) -> Option<Div> {
    if cards.is_empty() {
        return None;
    }
    let number = columns(width, 380., cards.len());
    Some(stacks(cards, number, crate::page::GAP))
}

/// Cards in `number` columns, each as long as it is.
pub fn stacks(cards: Vec<Div>, number: usize, gap: f32) -> Div {
    let mut stacks: Vec<Vec<Div>> = (0..number).map(|_| Vec::new()).collect();
    for (nth, card) in cards.into_iter().enumerate() {
        stacks[nth % number].push(card);
    }
    let stacks = stacks.into_iter().map(|cards| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(gap))
            .children(cards)
    });
    let stacks = stacks.collect::<Vec<_>>();
    div().flex().items_start().gap(px(gap)).children(stacks)
}

/// A game and the mods there are for it.
struct ModLine<'a> {
    name: String,
    game: &'a str,
    /// The user's own game, by its id.
    mine: Option<String>,
    mods: Vec<&'a parasol_core::parasol::Listed>,
}

impl Main {
    /// Every game with a mod made for it, a line for each, the user's own games first.
    pub(crate) fn all_mods(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        const MOST: usize = 150;
        const COLUMN: f32 = 130.;
        let mut found: Vec<ModLine> = Vec::new();
        for (one, mine) in &self.mods {
            let author = one.author.as_deref().unwrap_or_default();
            if !self.sought(&[&one.game, author, one.by], cx) {
                continue;
            }
            let name = plain_name(&one.game);
            // Those of one game follow each other.
            match found.last_mut().filter(|last| last.name == name) {
                Some(last) => last.mods.push(one),
                None => found.push(ModLine {
                    name,
                    game: &one.game,
                    mine: mine.clone(),
                    mods: vec![one],
                }),
            }
        }
        let number = found.len();
        let column = |holds: AnyElement| div().flex_none().w(px(COLUMN)).child(holds);
        let cell = |nth: usize, line: &ModLine, by: &'static str| {
            let one = line.mods.iter().find(|one| one.by.starts_with(by));
            let Some(one) = one else {
                return column(dim(t, "–").text_color(t.plain.line).into_any_element());
            };
            let (mark, ink, tip) = match one.in_progress {
                true => ("sliders", t.warn, l("HDR mod in progress")),
                false => ("check", t.dots[1], l("Done")),
            };
            let engine = one.by.strip_prefix("RenoDX for ").unwrap_or(by);
            let author = one.author.clone().unwrap_or_else(|| engine.to_string());
            let text = format!("{tip} · {author}");
            let holds = div()
                .id((by, nth))
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .text_size(text::SMALL)
                .text_color(t.text)
                .tooltip(tooltip(text))
                .child(icon(mark, ink, 13.))
                .child(div().min_w_0().truncate().child(author));
            let holds = match one.page.clone() {
                Some(url) => holds
                    .cursor_pointer()
                    .hover(|s| s.text_color(t.link))
                    .on_click(move |_, _, cx| open_page(&url, cx)),
                None => holds,
            };
            column(holds.into_any_element())
        };
        let lines = found.iter().take(MOST).enumerate();
        let lines = lines.map(|(nth, line)| {
            let open = line.mine.clone().map(|id| {
                Button::new(("mod-game", nth), l("Open the game"))
                    .primary()
                    .on_click(cx.listener(move |main, _, window, cx| {
                        let game = main.games.iter().find(|game| game.id == id).cloned();
                        if let Some(game) = game {
                            main.pick_game(game, window, cx);
                            main.open_section(None, window, cx);
                        }
                    }))
            });
            row()
                .gap(px(12.))
                .min_h(px(44.))
                .border_b_1()
                .border_color(t.line)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(line.game.to_string()),
                )
                .child(cell(nth, line, "RenoDX"))
                .child(cell(nth, line, "Luma"))
                .child(div().flex_none().w(px(COLUMN)).children(open))
        });
        let lines: Vec<_> = lines.collect();
        let title = |text: &'static str| crate::page::group(t, l(text));
        let head = row()
            .gap(px(12.))
            .child(title("Game").flex_1())
            .child(title("RenoDX").w(px(COLUMN)))
            .child(title("Luma").w(px(COLUMN)))
            .child(div().w(px(COLUMN)));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.find.clone())
            .child(note(
                t,
                match number > MOST {
                    true => lf(
                        "Showing the first {0} of {1}. Search to find the rest.",
                        &[&MOST, &number],
                    ),
                    false => lf("{0} games with a mod", &[&number]),
                },
            ))
            .child(head)
            .child(div().flex().flex_col().children(lines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn a_card_is_put_before_another_and_stays_in_one_column() {
        let mut look = Look::default();
        let usual = placed(&look);
        assert_eq!(usual[0], [Card::Achievements]);
        assert_eq!(usual[1], [Card::Screenshots, Card::News]);
        put(&mut look, Card::Beat, Column::Middle, Some(Card::News));
        put(&mut look, Card::Achievements, Column::Right, None);
        put(&mut look, Card::News, Column::Left, Some(Card::News));
        let places = placed(&look);
        assert!(places[0].is_empty());
        assert_eq!(places[1], [Card::Screenshots, Card::Beat, Card::News]);
        assert_eq!(places[2].last(), Some(&Card::Achievements));
        assert_eq!(places.iter().flatten().count(), Card::ALL.len());
    }

    #[test]
    fn times_are_told_in_the_largest_unit_that_fits() {
        assert_eq!(lasting(0), "—");
        assert_eq!(lasting(59), "59 min");
        assert_eq!(lasting(61), "1 h 1 min");
        assert_eq!(lasting(120), "2 h");
        assert_eq!(lasting(601), "10 h");
        assert_eq!(
            (whole_minutes(0), whole_minutes(5), whole_minutes(90)),
            (0, 1, 2)
        );
    }

    #[test]
    fn a_day_is_told_by_how_long_ago_it_was() {
        let today: Date = "2026-03-02".parse().unwrap();
        let name = |day: &str| day_name(day.parse().unwrap(), today);
        assert_eq!(name("2026-03-02"), "Today");
        assert_eq!(name("2026-03-01"), "Yesterday");
        assert_eq!(name("2026-02-20"), "10 days ago");
        assert_eq!(name("2026-01-05"), "5 Jan 2026");
    }

    #[test]
    fn a_session_past_midnight_counts_on_both_days() {
        let sessions = [Session {
            start: at("2026-02-28T23:30:00Z"),
            end: at("2026-03-01T01:00:00Z"),
        }];
        let today = "2026-03-02".parse().unwrap();
        let days = by_day(&sessions, today, &TimeZone::UTC);
        assert_eq!(days.len(), 30);
        let played: Vec<_> = days.iter().filter(|(.., sum)| *sum > 0).collect();
        assert_eq!((played[0].1.as_str(), played[0].2), ("28 Feb", 30 * 60));
        assert_eq!((played[1].1.as_str(), played[1].2), ("1 Mar", 60 * 60));
        let months = by_month(&sessions, today, &TimeZone::UTC);
        assert_eq!(months.len(), 12);
        assert_eq!((months[10].2, months[11].2), (30 * 60, 60 * 60));
        assert_eq!(months[11].0, "March 2026");
    }
}
