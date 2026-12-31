//! RHI's Tabs layout: the games by their names, and a page with a tab for each section.

use crate::art::small;
use crate::cards::stacks;
use crate::lang::{l, lf};

use crate::page::{columns, titled};
use crate::panel::Section;
use crate::theme::{Paint, Theme};
use crate::view::Main;
use crate::widgets::{Button, colour, cover, ghost, grid, icon, picture, tab};
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Role, Stateful, StatefulInteractiveElement, Styled, StyledImage, Window, div,
    img, linear_color_stop, linear_gradient, prelude::FluentBuilder, px,
};
use parasol_core::games::Game;
use parasol_core::parasol::Status;
use parasol_core::play::Running;
use parasol_core::settings::Layout;
use std::sync::Arc;

/// The widest a page is, its sides included.
const WIDEST: f32 = 1600.;
const SIDES: f32 = 32.;
/// Between the cards.
const GAP: f32 = 12.;
pub const LAYOUTS: [(Layout, &str, &str); 2] = [
    (
        Layout::Tabs,
        "Tabs",
        "An Overview, then one tab per section",
    ),
    (
        Layout::Spotlight,
        "Spotlight",
        "Game artwork, your games as covers, sections in a side panel",
    ),
];

/// The width of the list of games, which leaves the page its room.
pub fn list_width(chosen: Option<u16>, width: f32) -> f32 {
    const PAGE: f32 = 360.;
    const LEAST: f32 = 240.;
    let most = (width - PAGE).clamp(LEAST, 900.);
    chosen.map_or(300., f32::from).clamp(LEAST, most)
}

/// From one side to another in two shades of a colour: up at 0 degrees, right at 90.
fn fade(ink: Hsla, angle: f32, from: (f32, f32), to: (f32, f32)) -> gpui::Background {
    let stop = |(at, share): (f32, f32)| linear_color_stop(ink.opacity(share), at);
    linear_gradient(angle, stop(from), stop(to))
}

/// The game's wide picture behind what is said of it, going over into the page.
fn backdrop(t: &Theme, game: &Game) -> Div {
    let art = game.art.hero.as_ref().or(game.art.cover.as_ref());
    let over = || div().absolute().inset_0();
    let wide = match art {
        Some(_) => picture(t, art, "", 0.),
        None => div().bg(colour(&game.name)),
    };
    over()
        .child(wide.absolute().inset_0().size_full())
        .child(over().bg(fade(t.page, 90., (0.1, 0.92), (0.85, 0.1))))
        .child(over().bg(fade(t.page, 180., (0.45, 0.), (1., 1.))))
}

fn title_of(section: Section) -> &'static str {
    match section {
        Section::Components => l("Overview"),
        _ => l(section.name()),
    }
}

impl Main {
    pub(crate) fn is_tabs(&self) -> bool {
        self.look.layout == Layout::Tabs
    }

    /// The tab shown: the one chosen last, or the first in a game that has not got it.
    pub(crate) fn tab_of(&self, game: &Game) -> Section {
        let mut tabs = Section::of(game).into_iter();
        let same = tabs.find(|one| one.is_tab() && *one == self.tab);
        same.unwrap_or(Section::Components)
    }

    /// Opened by the user on the page itself, and so shown again when Parasol next starts.
    pub(crate) fn pick_section(
        &mut self,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_section(Some(section), window, cx);
        if self.is_tabs() && section.is_tab() {
            self.keep_look(cx, |look| look.tab = Some(section.name().into()));
        }
    }

    pub(crate) fn lay_out(&mut self, layout: Layout, window: &mut Window, cx: &mut Context<Self>) {
        self.is_editing = false;
        self.keep_look(cx, |look| look.layout = layout);
        // What is open may have a tab of its own now.
        self.open_section(self.open, window, cx);
    }

    /// Shows a layout without keeping it, for a picture.
    pub fn show_layout(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some((layout, ..)) = LAYOUTS.into_iter().find(|(_, one, _)| *one == name) {
            self.look.layout = layout;
            cx.notify();
        }
    }

    /// Opens every emulator in the list without keeping it, for a picture.
    pub fn show_unfolded(&mut self, cx: &mut Context<Self>) {
        self.look.unfolded = self.games.iter().map(|game| game.id.clone()).collect();
        cx.notify();
    }

    /// Both layouts by their names; their icons go first where there is little room.
    pub(crate) fn layout_switch(&self, t: &Theme, is_roomy: bool, cx: &mut Context<Self>) -> Div {
        let bare = Paint {
            ground: gpui::transparent_black(),
            line: gpui::transparent_black(),
            ..t.plain
        };
        let choices = LAYOUTS.map(|(layout, name, about)| {
            let picture = match layout {
                Layout::Tabs => "lines",
                Layout::Spotlight => "covers",
            };
            let button = Button::new(name, name)
                .paint(bare)
                .chosen(self.look.layout == layout)
                .sized(27., 13.)
                .light()
                .tip(l(about))
                .on_click(cx.listener(move |main, _, window, cx| main.lay_out(layout, window, cx)));
            match is_roomy {
                true => button.with_icon(picture),
                false => button,
            }
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .h(px(35.))
            .px(px(3.))
            .rounded(px(8.))
            .bg(t.card)
            .border_1()
            .border_color(t.plain.line)
            .children(choices)
    }

    /// The chosen game in `page`, which is `width` wide.
    pub(crate) fn tabbed(
        &self,
        t: &Theme,
        page: Stateful<Div>,
        game: &Arc<Game>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        /// The least a page is that has room for the cover too.
        const ROOMY: f32 = 860.;
        const COVER: f32 = 112.;
        let width = width.min(WIDEST) - 2. * SIDES;
        let has_one = game.art.cover.is_some() || game.art.icon.is_some();
        let cover = (has_one && width >= ROOMY).then(|| {
            cover(t, game, 8.)
                .w(px(COVER))
                .h(px(COVER * 1.5))
                .shadow_lg()
        });
        let head = div()
            .relative()
            .flex()
            .items_start()
            .gap(px(20.))
            .w(px(width))
            .mx_auto()
            .children(cover)
            .child(self.title(t, game, 32., cx))
            .child(self.start_column(t, game, 260., cx));
        let head = div()
            .relative()
            .pt(px(16.))
            .pb(px(10.))
            .child(backdrop(t, game))
            .child(head);
        let now = self.tab_of(game);
        let tabs = Section::of(game).into_iter().filter(|one| one.is_tab());
        let tabs = tabs.map(|one| {
            tab(one.name(), title_of(one), one == now, t).on_click(
                cx.listener(move |main, _, window, cx| main.pick_section(one, window, cx)),
            )
        });
        let tabs: Vec<_> = tabs.collect();
        let tabs = div()
            .flex()
            .flex_wrap()
            .gap_x(px(24.))
            .gap_y(px(4.))
            .border_b_1()
            .border_color(t.line)
            .children(tabs);
        let status = self.status.as_ref();
        let settings = status.filter(|_| self.open == Some(Section::Game));
        let settings = settings.map(|status| {
            let parts = self.setup(t, game, status, cx);
            let name = l(Section::Game.name()).to_string();
            self.in_place(t, name, parts, width, cx)
        });
        let banners = status.map(|status| self.banners(t, game, status, cx));
        let holds = match status {
            Some(status) => self.tab_holds(t, now, game, status, width, cx),
            None => {
                let ghosts =
                    (0..3_usize).map(|nth| div().h(px(172.)).child(ghost(t, ("part", nth), 12.)));
                vec![grid(columns(width, 272., 3)).gap(px(GAP)).children(ghosts)]
            }
        };
        page.overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(head)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .w(px(width))
                    .mx_auto()
                    .pb(px(SIDES))
                    .children(settings)
                    .children(banners.into_iter().flatten())
                    .child(tabs)
                    .children(holds),
            )
            .into_any_element()
    }

    fn tab_holds(
        &self,
        t: &Theme,
        now: Section,
        game: &Arc<Game>,
        status: &Status,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let cog = self.cog.as_ref().map(|cog| {
            let parts = self.cog_view(t, game, status, cog, cx);
            self.in_place(t, Self::cog_name(status, &cog.0), parts, width, cx)
        });
        // As many as fit with the gaps between them.
        let fits = |least: f32, number| columns(width + GAP, least + GAP, number);
        if now != Section::Components {
            let holds = self.section(t, now, game, status, width, cx);
            return std::iter::once(holds).chain(cog).collect();
        }
        let cards = self.components(t, game, status, cx);
        let cards = grid(fits(260., cards.len())).gap(px(GAP)).children(cards);
        let others = Section::of(game).into_iter();
        let others = others.filter(|one| one.is_tab() && *one != Section::Components);
        let tiles = others.map(|one| self.tune(t, one, status, false, cx));
        let tiles: Vec<_> = tiles.collect();
        let tiles = grid(fits(220., tiles.len())).gap(px(GAP)).children(tiles);
        std::iter::once(titled(t, l("Components")).gap(px(GAP)).child(cards))
            .chain(cog)
            .chain([titled(t, l("At a glance")).gap(px(GAP)).child(tiles)])
            .collect()
    }

    /// The settings of something on the page, under it rather than over it.
    fn in_place(
        &self,
        t: &Theme,
        name: String,
        parts: Vec<Div>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        const APART: f32 = 14.;
        let number = columns(width, 460. + APART, parts.len()).min(2);
        let close = Button::icon("close-settings", "close", l("Close")).on_click(cx.listener(
            |main, _, _, cx| {
                (main.open, main.cog) = (None, None);
                cx.notify();
            },
        ));
        div()
            .flex()
            .flex_col()
            .gap(px(APART))
            .px(px(18.))
            .pt(px(14.))
            .pb(px(18.))
            .rounded(px(12.))
            .bg(t.side)
            .border_1()
            .border_color(t.action.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(close),
            )
            .child(stacks(parts, number, APART))
    }

    /// A game in the list: its name on its wide picture, beside its cover.
    pub(crate) fn line(&self, t: &Theme, game: &Arc<Game>, cx: &mut Context<Self>) -> AnyElement {
        const HIGH: f32 = 38.;
        const ROUND: f32 = 6.;
        const COVER: (f32, f32) = (24., 36.);
        let is_chosen = self.chosen.as_ref().is_some_and(|one| one.id == game.id);
        let is_modded = self.modded.contains(&game.id);
        let edge = match (is_chosen, self.running) {
            (true, Running::No) => t.accent,
            (true, _) => t.good,
            _ => t.line,
        };
        let ink = if is_chosen || is_modded {
            t.ink
        } else {
            t.text
        };
        let is_outdated = self.is_outdated(game);
        let mut tip = match is_outdated {
            true => lf("{0}: update available", &[&game.name]),
            false => game.name.clone(),
        };
        if !is_modded {
            tip = format!("{tip}\n{}", l("ReShade is not installed for this game."));
        }
        let store = match crate::assets::store(game.source()) {
            Some(picture) => img(picture).size(px(14.)).into_any_element(),
            None => icon("pad", ink, 14.).into_any_element(),
        };
        // Twice as fine as they are shown, for a screen that is drawn at twice the size.
        let cover = match (&game.art.cover, &game.art.icon) {
            (Some(file), _) => Some(
                small(file, (COVER.0 as u32 * 2, COVER.1 as u32 * 2))
                    .w(px(COVER.0))
                    .h(px(COVER.1))
                    .flex_none()
                    .rounded_l(px(ROUND)),
            ),
            (None, Some(file)) => Some(small(file, (48, 48)).size(px(24.)).flex_none().ml(px(8.))),
            _ => None,
        };
        let wide = game.art.hero.as_ref().or(game.art.cover.as_ref());
        let wide = match wide {
            Some(file) => small(file, (640, 100))
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(ROUND))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => {
                let plain = div().absolute().inset_0().rounded(px(ROUND));
                plain.bg(colour(&game.name)).into_any_element()
            }
        };
        let light = if is_chosen { 0.3 } else { 0.4 };
        let shade = |light| fade(t.side, 90., (0.3, 0.92), (1., light));
        let over = div().absolute().inset_0().rounded(px(ROUND));
        let over = over
            .bg(shade(light))
            .group_hover("line", move |s| s.bg(shade(0.3)));
        let element = div()
            .id(gpui::SharedString::from(game.id.clone()))
            .role(Role::Button)
            .aria_label(format!("{}, {}", game.name, game.kind_name()))
            .aria_selected(is_chosen);
        let frame = div().absolute().inset_0().rounded(px(ROUND));
        let frame = match is_chosen {
            true => frame.border_2(),
            false => frame.border_1(),
        };
        let fold = self.fold_button(game, cx);
        // Under its emulator, but for a list that has not got that.
        let is_searched = !self.search.read(cx).text(cx).trim().is_empty();
        let is_inside = !is_searched
            && game
                .emulator()
                .is_some_and(|id| self.look.unfolded.contains(id));
        let line = self
            .answering(element, t, game, tip, cx)
            .group("line")
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(COVER.1))
            .rounded(px(ROUND))
            .pr(px(10.))
            .when(cover.is_none(), |d| d.pl(px(10.)))
            .text_color(ink)
            .text_size(px(13.))
            .line_height(px(17.))
            .when(is_chosen || is_modded, |d| {
                d.font_weight(FontWeight::SEMIBOLD)
            })
            .child(wide)
            .child(over)
            .children(cover)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(game.name.clone()),
            )
            .children(is_outdated.then(|| {
                let dot = div().relative().flex_none().size(px(8.));
                dot.rounded_full().bg(t.good)
            }))
            .children(is_modded.then(|| icon("check", t.good, 13.)))
            .children(fold)
            .child(div().relative().flex_none().w(px(14.)).child(store))
            .child(frame.border_color(edge));
        div()
            .h(px(HIGH))
            .pl(px(if is_inside { 36. } else { 16. }))
            .pr(px(14.))
            .py(px((HIGH - COVER.1) / 2.))
            .child(line)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_as_wide_as_chosen_and_leaves_the_page_its_room() {
        assert_eq!(list_width(None, 1440.), 300.);
        assert_eq!(list_width(Some(500), 1440.), 500.);
        assert_eq!(list_width(Some(10), 1440.), 240.);
        assert_eq!(list_width(Some(900), 1000.), 640.);
        assert_eq!(list_width(Some(900), 400.), 240.);
    }
}
