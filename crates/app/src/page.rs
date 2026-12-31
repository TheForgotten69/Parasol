//! The chosen game: its picture, what is installed in it, and what can be tuned.

use crate::cards::{Card, Column, placed, stacked};
use crate::extras::is_extra;
use crate::lang::{l, l_of, lf};
use crate::menus::Menu;
use crate::panel::Section;
use crate::settings::Page;
use crate::theme::{Fonts, Paint, Theme, corner, text};
use crate::view::{Asks, Main, Then, Waits};
use crate::widgets::{
    Button, callout, code, dim, focusable, ghost, grid, link, menu_item, menu_rule, picture, pill,
    section, tag,
};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Role, Stateful, StatefulInteractiveElement, Styled, Window, div,
    linear_color_stop, linear_gradient, prelude::FluentBuilder, px,
};
use parasol_core::base::pe::Arch;
use parasol_core::base::web::encoded;
use parasol_core::games::proton::Tool;
use parasol_core::games::{Game, Kind, Vulkan};
use parasol_core::install::{Component, native};
use parasol_core::parasol::{self, Launch, Part, Status, Which, to_paste};
use parasol_core::play::Running;
use std::sync::Arc;

/// Between the cards.
pub const GAP: f32 = 20.;

/// A few words, some of them a value to stand out.
type Words = Vec<(String, bool)>;

pub fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}

pub fn wrapping() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.))
}

/// The small title above a group.
pub fn group(t: &Theme, text: impl Into<gpui::SharedString>) -> Div {
    div()
        .text_size(text::SMALL)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.dim)
        .child(text.into())
}

/// How many cards of at least `least` fit beside each other, and no more than there are.
pub fn columns(width: f32, least: f32, cards: usize) -> usize {
    ((width / least) as usize).clamp(1, cards.max(1))
}

/// What is there: one by its name, more by their number.
fn held<'a>(names: impl Iterator<Item = &'a str>, none: &'static str, many: &'static str) -> Words {
    let names: Vec<&str> = names.collect();
    vec![match names.as_slice() {
        [] => (l(none).to_string(), false),
        [one] => (one.to_string(), true),
        _ => (lf(many, &[&names.len()]), true),
    }]
}

/// Pages about a game on other sites.
fn pages(game: &Game) -> Vec<(&'static str, String)> {
    let name = encoded(&game.name);
    let mut out = Vec::new();
    match game.steam_app() {
        Some(app) => {
            let wiki = format!("https://www.pcgamingwiki.com/api/appid.php?appid={app}");
            out.push(("PCGamingWiki", wiki));
            if game.kind == Kind::Windows {
                out.push(("ProtonDB", format!("https://www.protondb.com/app/{app}")));
            }
            let store = format!("https://store.steampowered.com/app/{app}");
            out.push(("Steam page", store));
        }
        None if game.kind != Kind::Emulator => {
            let wiki = format!("https://www.pcgamingwiki.com/w/index.php?search={name}");
            out.push(("PCGamingWiki", wiki));
        }
        None => {}
    }
    if game.kind == Kind::Windows {
        let mods = format!("https://www.nexusmods.com/search/?gsearch={name}");
        out.push(("Nexus Mods", mods));
    }
    out
}

/// How many columns the page is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    One,
    Two,
    /// The achievements, the mods, and what is known of the game.
    Three,
}

impl Shape {
    fn of(width: f32) -> Self {
        match width {
            1640.0.. => Self::Three,
            980.0.. => Self::Two,
            _ => Self::One,
        }
    }
}

/// The shape of Steam's pictures, within what a low window has room for.
fn hero_height(width: f32, height: f32) -> f32 {
    const SHAPE: f32 = 3840. / 1240.;
    let own = (width / SHAPE).clamp(340., 490.);
    own.min((height * 0.46).max(340.)).round()
}

/// A card that opens a section.
fn tile(
    t: &Theme,
    id: impl Into<gpui::ElementId>,
    told: String,
    open: Section,
    cx: &mut Context<Main>,
) -> Stateful<Div> {
    let hover = t.card_hover;
    let element = div().id(id).role(Role::Button).aria_label(told);
    focusable(element, t, t.line)
        .min_w_0()
        .px(px(16.))
        .py(px(14.))
        .rounded(corner::CARD)
        .bg(t.card)
        .hover(move |s| s.bg(hover))
        .cursor_pointer()
        .on_click(cx.listener(move |main, _, window, cx| {
            main.pick_section(open, window, cx);
        }))
}

/// Something installed, or that can be.
struct Installed {
    name: String,
    state: String,
    is_there: bool,
    is_old: bool,
    opens: Section,
}

impl Main {
    /// The chosen game's page, as RHI's Spotlight lays it out or its Tabs, in `size`.
    pub(crate) fn page(&self, t: &Theme, size: (f32, f32), cx: &mut Context<Self>) -> AnyElement {
        /// The least that is left under the banner before the whole page scrolls instead.
        const LOWEST: f32 = 620.;
        let page = div().id("page").flex_1().min_w_0().h_full().bg(t.page);
        let Some(game) = self.chosen.clone() else {
            // Nothing is on its way to a list that is read and empty.
            return match self.scanned {
                true => page.into_any_element(),
                false => page
                    .p(px(20.))
                    .child(div().h(px(420.)).child(ghost(t, "hero", 16.)))
                    .into_any_element(),
            };
        };
        if self.is_tabs() {
            return self.tabbed(t, page, &game, size.0, cx);
        }
        let pad = if size.0 >= 1500. {
            (34., 26.)
        } else {
            (20., 20.)
        };
        let (width, height) = (size.0 - 2. * pad.0, size.1 - 2. * pad.1);
        let shape = Shape::of(width);
        let on = |cards: &[Card]| -> Vec<Card> {
            cards
                .iter()
                .copied()
                .filter(|one| self.has_card(*one))
                .collect()
        };
        let places = placed(&self.look);
        let on = |column: Column| on(&places[column as usize]);
        let right = match shape {
            Shape::One => Vec::new(),
            _ => on(Column::Right),
        };
        let beside = match (shape, right.is_empty() && !self.is_editing) {
            (Shape::One, _) | (_, true) => 0.,
            (Shape::Three, _) => (width * 0.212).clamp(400., 580.).round(),
            _ => (width * 0.29).clamp(364., 420.).round(),
        };
        let left = width - if beside > 0. { beside + GAP } else { 0. };
        let hero = self.hero(t, &game, (left, height), cx);
        let high = hero_height(left, height);
        let page = page
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(pad.0))
            .py(px(pad.1));
        if shape != Shape::Three {
            let of = |column| on(column).into_iter().map(move |card| (card, column));
            let mut below: Vec<_> = of(Column::Left).chain(of(Column::Middle)).collect();
            if shape == Shape::One {
                below.extend(of(Column::Right));
            }
            let each = left / columns(left, 380., below.len()) as f32;
            let below = below.into_iter().map(|(one, column)| {
                // The list of achievements has no height of its own.
                let card = self.card(t, one, &game, each, false, cx);
                let card = match one {
                    Card::Achievements if self.has_achievements() => card.h(px(520.)),
                    _ => card,
                };
                self.movable(t, one, column, card, cx)
            });
            let below = below.collect();
            let column = div()
                .flex()
                .flex_col()
                .flex_none()
                .w(px(left))
                .gap(px(GAP))
                .child(hero)
                .children(self.mods_of(t, &game, left, cx))
                .children(stacked(below, left))
                .children(self.column_end(t, Column::Middle, cx));
            let right = right.into_iter().map(|one| {
                let card = self.card(t, one, &game, beside, false, cx);
                let card = match one {
                    Card::Achievements if self.has_achievements() => card.h(px(520.)),
                    _ => card,
                };
                self.movable(t, one, Column::Right, card, cx)
            });
            let right: Vec<_> = right.collect();
            let right = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(GAP))
                .children(right)
                .children(self.column_end(t, Column::Right, cx));
            return page
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(GAP))
                        .child(column)
                        .when(beside > 0., |d| d.child(right)),
                )
                .into_any_element();
        }
        let whole = height.max(high + GAP + LOWEST);
        let lower = whole - high - GAP;
        let first = on(Column::Left);
        let wide = (left * 0.193).clamp(340., 420.).round();
        let first = (!first.is_empty() || self.is_editing)
            .then(|| self.column(t, Column::Left, first, &game, wide, cx));
        let middle = match first.is_some() {
            true => left - wide - GAP,
            false => left,
        };
        let shown = on(Column::Middle);
        let number = columns(middle, 300., shown.len());
        let each = (middle - GAP * (number - 1) as f32) / number as f32;
        let rows: Vec<_> = shown
            .chunks(number)
            .map(|cards| {
                let cards = cards.iter().map(|one| {
                    let card = self.card(t, *one, &game, each, true, cx);
                    let card = card.w(px(each)).flex_none().h_full();
                    self.movable(t, *one, Column::Middle, card, cx)
                });
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(260.))
                    .gap(px(GAP))
                    .children(cards.collect::<Vec<_>>())
            })
            .collect();
        let middle = div()
            .id("middle")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .gap(px(GAP))
            .children(self.mods_of(t, &game, middle, cx))
            .children(rows)
            .children(self.column_end(t, Column::Middle, cx));
        let right = (beside > 0.).then(|| self.column(t, Column::Right, right, &game, beside, cx));
        page.child(
            div()
                .flex()
                .h(px(whole))
                .gap(px(GAP))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .w(px(left))
                        .h_full()
                        .gap(px(GAP))
                        .child(hero)
                        .child(
                            div()
                                .flex()
                                .h(px(lower))
                                .gap(px(GAP))
                                .children(first)
                                .child(middle),
                        ),
                )
                .children(right),
        )
        .into_any_element()
    }

    /// Cards over each other, `width` wide; those that can hold much share the height left.
    fn column(
        &self,
        t: &Theme,
        column: Column,
        cards: Vec<Card>,
        game: &Game,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let has_long = cards.iter().any(|card| card.is_long());
        let cards = cards.into_iter().map(|one| {
            let is_filled = one.is_long() || one == Card::About && !has_long;
            let card = self.card(t, one, game, width, is_filled, cx);
            let card = match is_filled {
                true => card.flex_1().min_h(px(200.)),
                false => card.flex_none(),
            };
            self.movable(t, one, column, card, cx)
        });
        let cards: Vec<_> = cards.collect();
        div()
            .id(gpui::SharedString::from(format!("{column:?}")))
            .flex()
            .flex_col()
            .flex_none()
            .w(px(width))
            .h_full()
            .overflow_y_scroll()
            .gap(px(GAP))
            .children(cards)
            .children(self.column_end(t, column, cx))
    }

    fn has_achievements(&self) -> bool {
        let all = self.beside.achievements.as_ref();
        all.is_some_and(|all| !all.is_empty())
    }

    /// What is to be done, what is installed, and what can be tuned.
    fn mods_of(&self, t: &Theme, game: &Game, width: f32, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(status) = &self.status else {
            let tile = |nth: usize| div().h(px(66.)).child(ghost(t, ("tile", nth), 12.));
            let number = columns(width, 225., 3);
            let part = |title, from| {
                let tiles = (from..from + number).map(tile);
                titled(t, title)
                    .child(grid(number).children(tiles))
                    .flex_none()
            };
            return vec![
                part(l("What is installed"), 0),
                part(l("Tune this game"), number),
            ];
        };
        let mut parts = self.banners(t, game, status, cx);
        parts.push(self.installed(t, game, status, width, cx));
        let tunes = Section::of(game).into_iter();
        let tunes: Vec<_> = tunes
            .filter(|one| ![Section::Components, Section::Game].contains(one))
            .collect();
        let number = columns(width, 225., 3);
        let tiles = tunes
            .into_iter()
            .map(|section| self.tune(t, section, status, true, cx));
        parts.push(titled(t, l("Tune this game")).child(grid(number).children(tiles)));

        parts.into_iter().map(|part| part.flex_none()).collect()
    }

    /// What is still to be done, and what is wrong.
    pub(crate) fn banners(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let warnings = status.warnings.iter().cloned();
        let warnings = warnings.map(|text| callout(l_of(&text), t.warn_ground, t.warn));
        let launch = self.launch(t, game, status, cx);
        launch.into_iter().chain(warnings).collect()
    }

    /// The names of what the game is and is drawn with, then what can be done with it at once.
    fn tags(&self, t: &Theme, game: &Game, cx: &mut Context<Self>) -> Div {
        let arch = game.arch.map(|arch| match arch {
            Arch::X86 => "32-bit",
            Arch::X64 => "64-bit",
        });
        let draws = match (game.kind, game.api, game.vulkan) {
            (Kind::Windows, Some(api), _) => api.name().replace("DirectX ", "DX"),
            (Kind::Windows, None, _) => l("Graphics API unknown").into(),
            (_, _, Vulkan::Linked) => "Vulkan".into(),
            (_, _, Vulkan::Loaded) => l("Can use Vulkan").into(),
            (_, _, Vulkan::Absent) => l("No Vulkan found").into(),
        };
        let author = self.status.as_ref().and_then(|s| s.mod_author.as_ref());
        wrapping()
            .gap(px(6.))
            .child(tag(t, game.source()))
            .children(
                (game.source() != game.kind_name()).then(|| match &self.proton {
                    Some(told) => {
                        let name = told.proton.name.clone();
                        let open = cx.listener(|main, _, window, cx| {
                            main.pick_section(Section::Proton, window, cx);
                        });
                        let chip = tag(t, name.clone()).id("runs-with").role(Role::Button);
                        let chip = focusable(chip.aria_label(name), t, t.line).cursor_pointer();
                        chip.on_click(open).into_any_element()
                    }
                    None => tag(t, game.kind_name()).into_any_element(),
                }),
            )
            .children(self.beside.engine.clone().map(|engine| tag(t, engine)))
            .child(tag(t, draws))
            .children(arch.map(|arch| tag(t, arch)))
            .children(author.map(|name| pill(t.action, lf("RenoDX by {0}", &[name]))))
    }

    fn actions(&self, t: &Theme, game: &Game, cx: &mut Context<Self>) -> Option<Div> {
        let parts = self.status.as_ref().map(|status| status.parts.as_slice());
        let parts = parts
            .filter(|_| game.kind == Kind::Windows)
            .unwrap_or_default();
        // One that cannot be had is not waited for.
        let is_there = |one: &Component| {
            let mut parts = parts.iter();
            let part = parts.find(|part| part.component == *one)?;
            let is_there = part.version.is_some();
            (is_there || part.blocked.is_none()).then_some(is_there)
        };
        let found = [Component::ReShade, Component::RenoDx].map(|one| is_there(&one));
        let tune = found[0].map(|_| {
            let is_done = found.iter().all(|one| *one != Some(false));
            let button = match is_done {
                true => Button::new("tune", l("Tuned")).paint(t.update),
                false => Button::new("tune", l("Tune game")).paint(t.action),
            };
            let button = button
                .sized(26., text::SMALL)
                .light()
                .enabled(self.busy.is_none())
                .on_click(cx.listener(move |main, _, window, cx| match is_done {
                    true => main.toggle_menu(Menu::Tune, cx),
                    false => main.tune_game(window, cx),
                }));
            let choice = self.parasol.choice(&game.id);
            let has_own = !choice.tuned.is_empty() || choice.tuned_hdr;
            let lines = |cx: &mut Context<Self>| {
                let again = cx.listener(|main, _, window, cx| main.tune_game(window, cx));
                let open = cx.listener(|main, _, window, cx| {
                    main.open_section(Some(Section::Components), window, cx);
                });
                let edit = cx.listener(|main, _, window, cx| {
                    main.at = Page::Tune;
                    main.open_section(Some(Section::Settings), window, cx);
                });
                let mut lines =
                    vec![menu_item(t, l("Update the tuning"), false, again).into_any_element()];
                if has_own {
                    let away = cx.listener(|main, _, window, cx| main.untune_game(window, cx));
                    let line = menu_item(t, l("Remove tuning"), false, away);
                    lines.push(line.into_any_element());
                }
                lines.push(menu_rule(t).into_any_element());
                lines.push(menu_item(t, l("Components"), false, open).into_any_element());
                lines.push(menu_item(t, l("Tune settings…"), false, edit).into_any_element());
                lines
            };
            self.with_menu(t, Menu::Tune, false, button, lines, cx)
        });
        let small = |button: Button| button.sized(26., text::SMALL).light().paint(t.chip);
        // There is none until the game was started once.
        let folder = match game.compat_folder() {
            Some(at) => Some((l("Open Proton folder"), at)),
            None => game.prefix.as_deref().map(|at| (l("Open Wine folder"), at)),
        };
        let folder = folder.map(|(text, at)| {
            let at = at.to_path_buf();
            small(Button::new("open-prefix", text).with_icon("folder"))
                .on_click(move |_, _, cx| cx.open_with_system(&at))
        });
        let tricks = game.compat_folder().map(|_| {
            let name = Tool::Tricks.name();
            let text = match self.parasol.has_tool(Tool::Tricks) {
                true => lf("Open {0}", &[&name]),
                false => lf("Get {0}", &[&name]),
            };
            small(Button::new("open-tricks", text))
                .on_click(cx.listener(|main, _, _, cx| main.open_tool(Tool::Tricks, cx)))
        });
        if self.is_tabs() {
            // The others have a tab, or are shown in Spotlight only.
            let all = wrapping().gap(px(6.)).children(tune);
            return Some(all.children(folder).children(tricks));
        }
        let shots = Button::new("shots", l("Screenshots"))
            .sized(26., text::SMALL)
            .light()
            .paint(t.chip)
            .on_click(cx.listener(|main, _, window, cx| {
                main.open_section(Some(Section::Screenshots), window, cx);
            }));
        let components = Button::new("components", l("Components"))
            .sized(26., text::SMALL)
            .light()
            .paint(t.chip)
            .on_click(cx.listener(|main, _, window, cx| {
                main.open_section(Some(Section::Components), window, cx);
            }));
        let proton = (game.kind == Kind::Windows).then(|| {
            Button::new("proton", l("Proton"))
                .sized(26., text::SMALL)
                .light()
                .paint(t.chip)
                .on_click(cx.listener(|main, _, window, cx| {
                    main.open_section(Some(Section::Proton), window, cx);
                }))
        });
        let all = wrapping().gap(px(6.)).children(tune).child(components);
        Some(
            all.children(proton)
                .child(shots)
                .children(folder)
                .children(tricks),
        )
    }

    pub(crate) fn tune_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_guarded() {
            self.menu = None;
            return self.ask_guard(Asks::Tune, cx);
        }
        let Some(game) = self.chosen.clone() else {
            return;
        };
        self.menu = None;
        self.work(
            l("Working...").into(),
            lf("Tuned {0}.", &[&game.name]),
            Then::Status,
            window,
            cx,
            |parasol, game| parasol.tune(game),
        );
    }

    fn untune_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.chosen.clone() else {
            return;
        };
        self.menu = None;
        self.work(
            l("Working...").into(),
            lf(
                "Everything Tune installed in {0} is removed.",
                &[&game.name],
            ),
            Then::Status,
            window,
            cx,
            |parasol, game| parasol.untune(game),
        );
    }

    fn hero(&self, t: &Theme, game: &Arc<Game>, size: (f32, f32), cx: &mut Context<Self>) -> Div {
        const ROUND: f32 = 16.;
        let height = hero_height(size.0, size.1);
        let large = if size.0 < 820. { 34. } else { 44. };
        // RHI's fades. A gradient here has two stops, so three take two of them.
        let fade = |angle: f32, from: f32, to: f32| {
            linear_gradient(
                angle,
                linear_color_stop(t.window.opacity(from), 0.),
                linear_color_stop(t.window.opacity(to), 1.),
            )
        };
        // Whole, or a line shows between the two.
        let split = (height * 0.45).round();
        let over = || div().absolute().left_0().right_0();
        // A name on an empty colour would say the title twice.
        let wide = match &game.art.hero {
            Some(_) => picture(t, game.art.hero.as_ref(), "", ROUND),
            None => div()
                .rounded(px(ROUND))
                .bg(crate::widgets::colour(&game.name)),
        };
        let pointed = game.clone();
        div()
            .relative()
            .flex()
            .flex_col()
            .justify_end()
            .flex_none()
            .min_h(px(height))
            .w_full()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |main, event: &gpui::MouseDownEvent, _, cx| {
                    main.point_at(pointed.clone(), event.position, cx);
                }),
            )
            .child(wide.absolute().inset_0().size_full())
            .child(
                over()
                    .top_0()
                    .bottom(px(height - split))
                    .rounded_t(px(ROUND))
                    .bg(fade(180., 0.15, 0.6)),
            )
            .child(
                over()
                    .bottom_0()
                    .h(px(height - split))
                    .rounded_b(px(ROUND))
                    .bg(fade(180., 0.6, 0.95)),
            )
            .child(
                over()
                    .top_0()
                    .bottom_0()
                    .rounded(px(ROUND))
                    .bg(fade(90., 0.7, 0.)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(ROUND))
                    .border_1()
                    .border_color(t.line),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .items_start()
                    .gap(px(20.))
                    .p(px(28.))
                    .child(self.title(t, game, large, cx))
                    .child(self.start_column(t, game, 280., cx)),
            )
    }

    /// The game's name in letters `large` high, and what is known of it under that.
    pub(crate) fn title(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        large: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let marked = game.clone();
        let is_favourite = self.parasol.choice(&game.id).is_favourite;
        let star = match is_favourite {
            true => Button::icon("star", "star-on", l("Remove from Favourites")).paint(t.starred),
            false => Button::icon("star", "star", l("Add to Favourites")),
        };
        let title = wrapping()
            .gap(px(12.))
            .child(
                div()
                    .max_w_full()
                    .text_size(px(large))
                    .line_height(px(large + 4.))
                    .font_weight(match self.is_tabs() {
                        true => FontWeight::BOLD,
                        false => FontWeight::EXTRA_BOLD,
                    })
                    .child(game.name.clone()),
            )
            .child(
                star.sized(36., text::LABEL)
                    .on_click(cx.listener(move |main, _, _, cx| {
                        main.mark(&marked, cx, |c| c.is_favourite = !c.is_favourite);
                    })),
            )
            .child(
                Button::icon("game-settings", "gear", l("Game settings"))
                    .sized(36., text::LABEL)
                    .on_click(cx.listener(|main, _, window, cx| {
                        let is_shut = main.open != Some(Section::Game);
                        main.open_section(is_shut.then_some(Section::Game), window, cx);
                    })),
            );
        let root = game.root.clone();
        let pages = pages(game).into_iter().map(|(name, url)| {
            link(name, None, l(name), move |_, _, cx| cx.open_url(&url)).into_any_element()
        });
        let mut pages: Vec<_> = pages.collect();
        let folders = wrapping()
            .gap_x(px(16.))
            .gap_y(px(4.))
            .child(link(
                "open-folder",
                Some("folder"),
                l("Open game folder"),
                move |_, _, cx| cx.open_with_system(&root),
            ))
            // On one line there, for the page to start higher.
            .children(
                self.is_tabs()
                    .then(|| std::mem::take(&mut pages))
                    .into_iter()
                    .flatten(),
            );
        let pages =
            (!pages.is_empty()).then(|| wrapping().gap_x(px(16.)).gap_y(px(4.)).children(pages));
        let size = self.beside.size.map(|size| {
            // As the launchers count them.
            let size = size as f64 / f64::from(1 << 30);
            div()
                .flex_none()
                .whitespace_nowrap()
                .pl(px(18.))
                .child(format!("·   {size:.2} GB"))
        });
        let path = div()
            .flex()
            .font_family(cx.global::<Fonts>().mono.clone())
            .text_size(text::SMALL)
            .text_color(t.text)
            .child(
                div()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis_start()
                    .child(game.root.display().to_string()),
            )
            .children(size);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(title)
            .child(self.tags(t, game, cx))
            .children(self.actions(t, game, cx))
            .child(path)
            .child(folders)
            .children(pages)
    }

    pub(crate) fn start_column(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.busy.is_none();
        let (played, running) = (game.clone(), self.running);
        let start = cx.listener(move |main, _, window, cx| match running {
            Running::Suspended => main.suspend(played.clone(), false, window, cx),
            _ => main.play(played.clone(), false, window, cx),
        });
        let (start_text, can_start) = match running {
            Running::No => (l("Launch"), true),
            Running::Yes => (l("Running"), false),
            Running::Suspended => (l("Resume"), true),
        };
        let toggle = |id: &'static str, text: &'static str, on: bool| {
            Button::new(id, text)
                .sized(36., text::SMALL)
                .wide()
                .when(on, |b| b.paint(t.on))
                .when(!on, Button::light)
                .enabled(idle)
        };
        let hdr = self.status.as_ref().and_then(|status| status.hdr);
        let hdr = hdr.map(|on| {
            toggle("hdr-toggle", l("HDR on launch"), on).on_click(cx.listener(
                move |main, _, window, cx| {
                    let done = match on {
                        true => l("Proton no longer enables HDR for this game."),
                        false => {
                            l("Proton enables HDR for this game on screens with HDR turned on.")
                        }
                    };
                    main.work(
                        l("Working...").into(),
                        done.into(),
                        Then::Status,
                        window,
                        cx,
                        move |parasol, game| parasol.set_hdr(game, !on),
                    );
                },
            ))
        });
        let bare = Paint {
            line: gpui::transparent_black(),
            ..t.launch
        };
        let more = Paint {
            ground: t.launch_more,
            ..bare
        };
        let launch = div()
            .flex()
            .rounded(corner::MEDIUM)
            .bg(t.launch.ground)
            .border_1()
            .border_color(t.launch.line)
            .child(
                Button::new("launch", start_text)
                    .with_icon("play")
                    .paint(bare)
                    .sized(46., text::HEADING)
                    .wide()
                    .enabled(idle && can_start)
                    .on_click(start),
            )
            .child(div().w(px(1.)).h(px(46.)).bg(t.launch.line))
            .child(self.launch_menu(t, game, more, cx));
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(10.))
            .w(px(width))
            .child(launch)
            .children(hdr.map(|one| div().flex().child(one)))
    }

    fn launch_menu(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        paint: Paint,
        cx: &mut Context<Self>,
    ) -> Div {
        let button = Button::icon("launch-options", "down", l("Launch options"))
            .paint(paint)
            .sized(46., text::BODY)
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::Launch, cx)));
        let program = game.executable.as_ref().and_then(|at| at.file_name());
        let program = program.map(|name| name.to_string_lossy().into_owned());
        let program = lf(
            "Executable: {0}",
            &[&program.unwrap_or_else(|| l("Not found").into())],
        );
        let line = self
            .status
            .as_ref()
            .and_then(|status| match &status.launch {
                Launch::Options { wanted, .. } => Some(to_paste(game, wanted)),
                _ => None,
            });
        let line = line.filter(|line| !line.is_empty());
        let arguments = self.status.as_ref().and_then(|s| s.arguments.clone());
        let arguments = arguments.filter(|text| !text.is_empty());
        let steam = game
            .steam_app()
            .map(|app| format!("steam://gameproperties/{app}"));
        let lines = |cx: &mut Context<Self>| {
            let open = cx.listener(|main, _, window, cx| {
                main.open_section(Some(Section::Game), window, cx);
            });
            let mut lines = vec![menu_item(t, program, false, open).into_any_element()];
            if let Some(arguments) = arguments {
                let open = cx.listener(|main, _, window, cx| {
                    main.open_section(Some(Section::Game), window, cx);
                });
                let text = lf("Launch arguments: {0}", &[&arguments]);
                lines.push(menu_item(t, text, false, open).into_any_element());
            }
            lines.extend(self.play_lines(t, game, self.running, cx));
            lines.extend(line.map(|line| {
                let copy = cx.listener(move |main, _, _, cx| {
                    main.menu = None;
                    main.copy(line.clone(), cx);
                });
                menu_item(t, l("Copy launch options"), false, copy).into_any_element()
            }));
            lines.extend(steam.map(|url| {
                let open = cx.listener(move |main, _, _, cx| {
                    main.menu = None;
                    cx.open_url(&url);
                    cx.notify();
                });
                menu_item(t, l("Launch options in Steam…"), false, open).into_any_element()
            }));
            lines
        };
        self.with_menu(t, Menu::Launch, true, button, lines, cx)
    }

    fn installed(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let shows_buttons = self.look.shows_buttons;
        let text = l(if shows_buttons {
            "Compact view"
        } else {
            "Show buttons"
        });
        let turn = Button::new("shows-buttons", text)
            .sized(22., text::CAPTION)
            .light()
            .on_click(cx.listener(move |main, _, _, cx| {
                main.keep_look(cx, |look| look.shows_buttons = !shows_buttons);
            }));
        let head = div()
            .flex()
            .items_center()
            .child(section(t, l("What is installed")).flex_1())
            .child(turn);
        let body = if shows_buttons {
            self.reshade_and_mods(t, game, status, (width, 290., 10.), cx)
        } else {
            let found = self.found(game, status);
            let number = columns(width, 200., found.len());
            let tiles = found.into_iter().map(|one| {
                let (ink, dot) = match (one.is_old, one.is_there) {
                    (true, _) => (t.update.ink, t.dots[2]),
                    (_, true) => (t.good, t.dots[1]),
                    _ => (t.text, t.dots[0]),
                };
                let told = format!("{}: {}", one.name, one.state);
                tile(t, told.clone(), told, one.opens, cx)
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(div().flex_none().size(px(10.)).rounded(px(5.)).bg(dot))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(text::LABEL)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(one.name),
                            )
                            .child(
                                div()
                                    .text_size(text::SMALL)
                                    .line_height(px(16.))
                                    .text_color(ink)
                                    .line_clamp(2)
                                    .child(one.state),
                            ),
                    )
            });
            grid(number).children(tiles)
        };
        div().flex().flex_col().gap(px(10.)).child(head).child(body)
    }

    fn reshade_found(&self, game: &Game, status: &Status) -> Installed {
        let mut parts = status.parts.iter();
        let part = parts.find(|part| part.component == Component::ReShade);
        let newer = |now: &String| format!("{} · {now}", l("Update available"));
        let (state, is_old) = match (status.reshade, &status.native) {
            (Which::Off, _) if game.kind == Kind::Windows => (l("Not installed").into(), false),
            (Which::Off, _) => (l("Off").into(), false),
            (Which::Windows, _) => match part.and_then(|part| part.version.as_ref()) {
                Some(now) if part.is_some_and(Part::is_outdated) => (newer(now), true),
                Some(now) => (now.clone(), false),
                None => (Component::Luma.name().into(), false),
            },
            (Which::Native, native::Status::Installed(now)) => {
                match self.parasol.native_latest().is_some_and(|new| new != *now) {
                    true => (newer(now), true),
                    false => (now.clone(), false),
                }
            }
            (Which::Native, native::Status::Theirs(_)) => (l("On").into(), false),
            (Which::Native, _) => (l("Needs repair").into(), true),
        };
        let name = match status.reshade {
            Which::Native => l("Native ReShade"),
            Which::Windows | Which::Off => "ReShade",
        };
        Installed {
            name: name.into(),
            state,
            is_there: status.reshade != Which::Off,
            is_old,
            opens: Section::Components,
        }
    }

    fn found(&self, game: &Game, status: &Status) -> Vec<Installed> {
        let one = |name: &str, state: String, is_there, is_old, opens| Installed {
            name: name.to_string(),
            state,
            is_there,
            is_old,
            opens,
        };
        let versioned = |name: &str, version: Option<&String>, new: Option<&String>, opens| {
            let state = match (version, new) {
                (None, _) => l("Not installed").to_string(),
                (Some(now), None) => now.clone(),
                (Some(now), Some(_)) => format!("{} · {now}", l("Update available")),
            };
            one(name, state, version.is_some(), new.is_some(), opens)
        };
        let mut out = Vec::new();
        out.push(self.reshade_found(game, status));
        let parts = status.parts.iter();
        // One that can be had is told of in its own section.
        let parts = parts.filter(|part| match part.component {
            Component::ReShade => false,
            ref one => !is_extra(one) || part.version.is_some(),
        });
        out.extend(parts.map(|part| {
            let new = part.update.as_ref().filter(|_| part.is_outdated());
            let opens = match part.component {
                ref one if is_extra(one) => Section::Extras,
                _ => Section::Components,
            };
            versioned(part.component.name(), part.version.as_ref(), new, opens)
        }));
        out.extend(
            status
                .dlls
                .iter()
                .map(|(one, version)| versioned(one.name(), Some(version), None, Section::Extras)),
        );
        let takes_windows = game.kind == Kind::Windows && !status.native_on;
        if takes_windows {
            let of = |role| status.addons.iter().filter(move |one| one.role == role);
            out.extend(of(parasol::Role::Recommended).map(|one| {
                let (version, new) = (one.version.as_ref(), one.update.as_ref());
                versioned(&one.name, version, new, Section::Components)
            }));
            let limiter = of(parasol::Role::Limiter).find(|one| one.version.is_some());
            out.push(match limiter {
                Some(there) => {
                    let (version, new) = (there.version.as_ref(), there.update.as_ref());
                    versioned(&there.name, version, new, Section::Components)
                }
                None => one(
                    l("Frame limiter"),
                    l("Choose ReLimiter or Display Commander").into(),
                    false,
                    false,
                    Section::Components,
                ),
            });
        }
        let addons = status.addons.iter().filter(|one| one.version.is_some());
        let addons = addons.filter(|one| !takes_windows || one.role == parasol::Role::Other);
        out.extend(addons.map(|addon| {
            let (version, new) = (addon.version.as_ref(), addon.update.as_ref());
            versioned(&addon.name, version, new, Section::Addons)
        }));
        out
    }

    /// A section by its name and what it holds; `is_quick` puts what it can do at once on it.
    pub(crate) fn tune(
        &self,
        t: &Theme,
        section: Section,
        status: &Status,
        is_quick: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let words = match (section, &self.proton) {
            (Section::Proton, Some(told)) => {
                let set = told.settings.iter().filter(|one| one.value.is_some());
                let mut words = vec![(told.proton.name.clone(), true)];
                match set.count() {
                    0 => {}
                    number => words.push((lf("· {0} set", &[&number]), false)),
                }
                words
            }
            _ => holds(section, status),
        };
        let told: String = words.iter().map(|(text, _)| text.as_str()).collect();
        let name = l(section.name());
        let words = words.into_iter().map(|(text, is_value)| {
            let ink = if is_value { t.good } else { t.text };
            div().max_w_full().text_color(ink).child(text)
        });
        let has_quick = is_quick && section == Section::Dlss && !status.dlss.is_empty();
        let quick = has_quick.then(|| {
            let apply = cx.listener(|main, _, window, cx| {
                // Its tile would open too.
                cx.stop_propagation();
                main.quick_dlss(window, cx);
            });
            let button = Button::new("quick-tile", l("Quick Apply"))
                .sized(26., text::SMALL)
                .light()
                .enabled(self.busy.is_none())
                .on_click(apply);
            div().absolute().top(px(10.)).right(px(14.)).child(button)
        });
        tile(t, name, format!("{name}: {told}"), section, cx)
            .relative()
            .children(quick)
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_size(text::LABEL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(5.))
                    .text_size(text::BODY)
                    .children(words),
            )
    }

    /// What is still to be set where the game is started, above all else: nothing works without.
    fn launch(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let copy = |text: String, cx: &mut Context<Self>| {
            Button::new("copy", l("Copy"))
                .on_click(cx.listener(move |main, _, _, cx| main.copy(text.clone(), cx)))
        };
        let shown = |line: &str| match line.is_empty() {
            true => l("(empty)").to_string(),
            false => line.to_string(),
        };
        let launcher = game.launcher_name();
        let banner = |title: String, about: String| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(10.))
                .px(px(16.))
                .py(px(14.))
                .rounded(corner::CARD)
                .bg(t.action.ground)
                .border_1()
                .border_color(t.action.line)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(dim(t, about))
        };
        match &status.launch {
            Launch::Options { now, wanted } if now != wanted => Some(
                banner(
                    lf("One step left: set the launch options in {0}", &[&launcher]),
                    match game.steam_app() {
                        Some(_) => l(
                            "Without these launch options, the game cannot load what you \
                             installed. If Steam is open, Parasol asks before closing it and \
                             reopens it afterwards.",
                        )
                        .into(),
                        None => lf(
                            "Without these launch options, the game cannot load what you \
                             installed. Close {0} to set them here, or set them in the game \
                             settings there.",
                            &[&launcher],
                        ),
                    },
                )
                .child(code(t, shown(&to_paste(game, wanted)), cx))
                .child(
                    row()
                        .child(
                            Button::new("apply", lf("Apply to {0}", &[&launcher]))
                                .primary()
                                .enabled(self.busy.is_none())
                                .on_click(cx.listener(move |main, _, window, cx| {
                                    main.set_launch(Waits::Launch, false, window, cx);
                                })),
                        )
                        .child(copy(to_paste(game, wanted), cx)),
                ),
            ),
            Launch::Unclear(why) if !status.parts.iter().any(|p| p.version.is_some()) => {
                // Nothing is installed, so nothing waits on it.
                (game.executable.is_none() && game.kind == Kind::Windows)
                    .then(|| callout(l_of(why), t.warn_ground, t.warn))
            }
            Launch::Unclear(why) => Some(callout(l_of(why), t.warn_ground, t.warn)),
            _ => None,
        }
    }
}

/// What a section holds now.
fn holds(section: Section, status: &Status) -> Words {
    let text = |text: &'static str| vec![(l(text).to_string(), false)];
    let between = |many: Vec<Words>| {
        let mut out = Words::new();
        for (nth, words) in many.into_iter().enumerate() {
            if nth > 0 {
                out.push(("·".into(), false));
            }
            out.extend(words);
        }
        out
    };
    match section {
        Section::Components
        | Section::Screenshots
        | Section::Artwork
        | Section::Notes
        | Section::Settings
        | Section::Collections
        | Section::Mods => Words::new(),
        Section::Shaders => {
            let packs = status.packs.iter().filter(|p| p.is_on);
            held(
                packs.map(|p| p.pack.name.as_str()),
                "Effects to add to the picture",
                "{0} packs",
            )
        }
        Section::Addons => {
            let own = status.addons.iter().filter(|a| a.version.is_some());
            let shared = status.shared_addons.iter().filter(|a| a.is_on);
            let names = own
                .map(|a| a.name.as_str())
                .chain(shared.map(|a| a.file.as_str()));
            held(names, "Frame limiters, HDR and more", "{0} addons")
        }
        Section::Presets => {
            let chosen = status.presets.iter().filter(|p| p.is_chosen);
            let chosen = chosen.map(|p| p.file.as_str());
            held(chosen, "Effects chosen by someone else", "{0} presets")
        }
        Section::Management => text("Install folder, reset and report"),
        Section::Extras if status.settings.is_empty() => {
            text("OptiScaler, frame generation and upscaling")
        }
        Section::Proton => text("Version and available settings"),
        Section::Dlss if status.dlss.is_empty() => text("No DLSS or Streamline files found"),
        Section::Extras => {
            let settings = status.settings.iter().map(|setting| {
                let choice = setting.chosen.and_then(|nth| setting.choices.get(nth));
                let choice = choice.map_or(l("Set by you"), |choice| l(choice.name));
                vec![(l(setting.name).to_string(), false), (choice.into(), true)]
            });
            between(settings.collect())
        }
        Section::Dlss => {
            let found = status.dlss.iter().map(|one| {
                let version = one.version.clone().unwrap_or_else(|| l("Found").into());
                vec![(one.kind.name().to_string(), false), (version, true)]
            });
            between(found.collect())
        }
        Section::Game => text("Detected settings you can correct"),
    }
}

pub fn titled(t: &Theme, title: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(section(t, title))
}
