//! RHI's Tabs layout: the games by their names, and a page with a tab for each section.

use crate::cards::stacks;
use crate::lang::{l, lf};
use crate::menus::Menu;
use crate::page::{columns, titled};
use crate::panel::Section;
use crate::theme::{Paint, Theme};
use crate::view::Main;
use crate::widgets::{Button, ghost, grid, icon, menu_item, tab};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    Stateful, StatefulInteractiveElement, Styled, Window, div, img, prelude::FluentBuilder, px,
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

    pub(crate) fn layout_menu(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let now = self.look.layout;
        let name = LAYOUTS.iter().find(|(layout, ..)| *layout == now);
        let tips = LAYOUTS.map(|(_, name, about)| format!("{name}: {}", l(about)));
        let button = Button::new("layout", name.map_or("", |(_, name, _)| *name))
            .in_bar()
            .ending("down")
            .tip(tips.join("\n"))
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::Layout, cx)));
        let lines = |cx: &mut Context<Self>| {
            let line = |(layout, name, _)| {
                let choose =
                    cx.listener(move |main, _, window, cx| main.lay_out(layout, window, cx));
                menu_item(t, name, now == layout, choose).into_any_element()
            };
            LAYOUTS.map(line).into()
        };
        self.with_menu(t, Menu::Layout, true, button, lines, cx)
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
        let width = width.min(WIDEST) - 2. * SIDES;
        let head = div()
            .flex()
            .items_start()
            .gap(px(20.))
            .child(self.title(t, game, 32., cx))
            .child(self.start_column(t, game, 260., cx));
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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .w(px(width))
                    .mx_auto()
                    .pt(px(24.))
                    .pb(px(SIDES))
                    .child(head)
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

    /// A game in the list by its name.
    pub(crate) fn line(&self, t: &Theme, game: &Arc<Game>, cx: &mut Context<Self>) -> AnyElement {
        const HIGH: f32 = 40.;
        let is_chosen = self.chosen.as_ref().is_some_and(|one| one.id == game.id);
        let is_modded = self.modded.contains(&game.id);
        let clear = Paint {
            ground: gpui::transparent_black(),
            hover: t.card_hover,
            line: gpui::transparent_black(),
            ink: match is_modded {
                true => t.plain.ink,
                false => t.dim.opacity(0.6),
            },
        };
        let paint = match (is_chosen, self.running) {
            (true, Running::No) => Paint {
                ink: t.ink,
                ground: t.action.hover,
                ..t.action
            },
            (true, _) => Paint {
                ink: t.ink,
                ..t.add
            },
            _ => clear,
        };
        let is_outdated = self.is_outdated(game);
        let mut tip = match is_outdated {
            true => lf("{0}: update available", &[&game.name]),
            false => game.name.clone(),
        };
        if !is_modded {
            tip = format!("{tip}\n{}", l("ReShade isn't installed for this game."));
        }
        let store = match crate::assets::store(game.source()) {
            Some(picture) => img(picture).size(px(14.)).into_any_element(),
            None => icon("pad", paint.ink, 14.).into_any_element(),
        };
        let element = div()
            .id(gpui::SharedString::from(game.id.clone()))
            .role(Role::Button)
            .aria_label(format!("{}, {}", game.name, game.kind_name()))
            .aria_selected(is_chosen);
        let hover = paint.hover;
        let line = self
            .answering(element, t, game, tip, cx)
            .relative()
            .flex()
            .items_center()
            .h(px(HIGH - 4.))
            .rounded(px(4.))
            .px(px(12.))
            .when(is_chosen, |d| {
                let mark = div().absolute().left_0().top(px(10.)).w(px(3.)).h(px(16.));
                d.bg(paint.ground.opacity(0.6))
                    .child(mark.rounded(px(2.)).bg(t.accent))
            })
            .when(!is_chosen, |d| d.hover(move |s| s.bg(hover)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(6.))
                    .bg(paint.ground)
                    .border_1()
                    .border_color(paint.line)
                    .text_color(paint.ink)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child(div().flex_none().w(px(16.)).child(store))
                    .child(div().flex_1().min_w_0().truncate().child(game.name.clone()))
                    .children(
                        is_outdated
                            .then(|| div().flex_none().size(px(8.)).rounded_full().bg(t.good)),
                    ),
            );
        div()
            .h(px(HIGH))
            .px(px(4.))
            .py(px(2.))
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
