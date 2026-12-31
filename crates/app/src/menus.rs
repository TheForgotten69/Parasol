//! The boxes of choices that open under a button, one at a time.

use crate::lang::{l, lf};
use crate::mods::Cog;
use crate::panel::Section;
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{icon, menu, menu_item, menu_rule};
use gpui::{
    Anchor, AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels,
    Point, StatefulInteractiveElement, Styled, Window, anchored, deferred, div,
    prelude::FluentBuilder, px,
};
use parasol_core::games::Game;
use parasol_core::install::Component;
use parasol_core::play::Running;
use parasol_core::sources::grids::Shape;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Order,
    Filter,
    List,
    Collection,
    Tools,
    Help,
    Launch,
    Tune,
    /// Of the game pointed at with the right button.
    Game,
    /// Of the collection pointed at so, and to delete it.
    Group,
    GroupAway,
    /// The cards to put back on the page.
    Cards,
    /// Of the setting with this name.
    Pick(&'static str),
}

/// The boxes that open beside a line of a game's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    Collections,
    Artwork,
}

impl Menu {
    const ALL: [Self; 7] = [
        Self::Order,
        Self::Filter,
        Self::List,
        Self::Collection,
        Self::Tools,
        Self::Help,
        Self::Launch,
    ];
}

impl Main {
    /// Opens a menu by its name, for a picture.
    pub fn show_menu(&mut self, name: &str, cx: &mut Context<Self>) {
        if name == "Game"
            && let Some(game) = self.chosen.clone()
        {
            self.point_at(game, gpui::point(px(330.), px(230.)), cx);
            return;
        }
        if self.is_tabs() {
            // These are on the page and in the list there.
            self.shows_filters = name == "Filter";
            self.cog = match name {
                "Info" => Some((Component::ReShade, Cog::Info)),
                "Native" => Some((Component::NativeReShade, Cog::Settings)),
                _ => None,
            };
            if self.shows_filters {
                return cx.notify();
            }
        }
        let named = |one: &Menu| format!("{one:?}") == name;
        self.menu = Menu::ALL.into_iter().find(named);
        cx.notify();
    }

    pub(crate) fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = (self.menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    /// `button` with its menu under it while that is open; from its right edge when `is_right`.
    pub(crate) fn with_menu(
        &self,
        t: &Theme,
        which: Menu,
        is_right: bool,
        button: impl IntoElement,
        lines: impl FnOnce(&mut Context<Self>) -> Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_open = self.menu == Some(which);
        div()
            .relative()
            .flex_none()
            .child(button)
            .when(is_open, |d| {
                let holds = menu(t)
                    .id("menu")
                    .max_h(px(560.))
                    .overflow_y_scroll()
                    .children(lines(cx));
                let corner = match is_right {
                    true => Anchor::TopRight,
                    false => Anchor::TopLeft,
                };
                let place = div()
                    .absolute()
                    .top_full()
                    .pt(px(6.))
                    .when(is_right, |d| d.right_0())
                    .when(!is_right, |d| d.left_0());
                d.child(
                    place.child(
                        deferred(
                            anchored()
                                .anchor(corner)
                                .snap_to_window_with_margin(px(8.))
                                .child(holds),
                        )
                        .with_priority(2),
                    ),
                )
            })
    }

    /// Opens a game's own menu where it was pointed at.
    pub(crate) fn point_at(&mut self, game: Arc<Game>, at: Point<Pixels>, cx: &mut Context<Self>) {
        let running = self.parasol.state_of(&game);
        self.pointed = Some((game, at, running));
        (self.menu, self.sub) = (Some(Menu::Game), None);
        cx.notify();
    }

    pub(crate) fn play(
        &mut self,
        game: Arc<Game>,
        is_safe: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        let done = match is_safe {
            true => lf(
                "{0} starts without its mods. They come back when the game closes.",
                &[&game.name],
            ),
            false => l("Launching game").into(),
        };
        self.run(
            l("Starting...").into(),
            Then::Status,
            window,
            cx,
            move |parasol| parasol.play(&game, is_safe).map(|()| done),
        );
    }

    pub(crate) fn suspend(
        &mut self,
        game: Arc<Game>,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        let text = if on { "Suspended {0}" } else { "Resumed {0}" };
        let done = lf(text, &[&game.name]);
        self.run(
            l("Working...").into(),
            Then::Status,
            window,
            cx,
            move |parasol| parasol.suspend(&game, on).map(|()| done),
        );
    }

    /// Of the launch menu and a game's own: to stop it where it is, or start it bare.
    pub(crate) fn play_lines(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        running: Running,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (one, other) = (game.clone(), game.clone());
        let mut lines = Vec::new();
        if running != Running::No {
            let on = running == Running::Yes;
            let text = if on { "Suspend game" } else { "Resume game" };
            let turn = cx.listener(move |main, _, window, cx| {
                main.suspend(one.clone(), on, window, cx);
            });
            lines.push(menu_item(t, l(text), false, turn).into_any_element());
        } else if game.kind == parasol_core::games::Kind::Windows && self.modded.contains(&game.id)
        {
            let start = cx.listener(move |main, _, window, cx| {
                main.play(other.clone(), true, window, cx);
            });
            let text = l("Launch in safe mode (no mods)");
            lines.push(menu_item(t, text, false, start).into_any_element());
        }
        lines
    }

    fn pick_art(game: Arc<Game>, is_cover: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = if is_cover {
            "Set custom cover..."
        } else {
            "Set custom banner..."
        };
        Self::pick_file(window, cx, l(text), move |main, path, window, cx| {
            main.set_art(game, is_cover, Some(path), window, cx);
        });
    }

    fn set_art(
        &mut self,
        game: Arc<Game>,
        is_cover: bool,
        path: Option<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run(
            l("Working...").into(),
            Then::Games,
            window,
            cx,
            move |parasol| {
                let set = |choice: &mut parasol_core::settings::Choice| match is_cover {
                    true => choice.cover = path,
                    false => choice.banner = path,
                };
                parasol.choose(&game, set).map(|()| String::new())
            },
        );
    }

    /// The menu of the game pointed at, over all else.
    pub(crate) fn game_menu(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (game, at, running) = self.pointed.clone()?;
        if self.menu != Some(Menu::Game) {
            return None;
        }
        let choice = self.parasol.choice(&game.id);
        type Do = Box<dyn Fn(&mut Main, Arc<Game>, &mut Window, &mut Context<Main>)>;
        let line = |text: &'static str, run: Do, cx: &mut Context<Self>| {
            let game = game.clone();
            let run = cx.listener(move |main, _, window, cx| {
                main.menu = None;
                run(main, game.clone(), window, cx);
                cx.notify();
            });
            menu_item(t, l(text), false, run)
                .on_hover(cx.listener(|main, is_over: &bool, _, cx| {
                    if *is_over && main.sub.take().is_some() {
                        cx.notify();
                    }
                }))
                .into_any_element()
        };
        let mut artwork = vec![
            line(
                "Set custom cover...",
                Box::new(|_, game, window, cx| Self::pick_art(game, true, window, cx)),
                cx,
            ),
            line(
                "Set custom banner...",
                Box::new(|_, game, window, cx| Self::pick_art(game, false, window, cx)),
                cx,
            ),
        ];
        for (text, shape) in [
            ("Browse covers...", Shape::Cover),
            ("Browse banners...", Shape::Banner),
        ] {
            let open: Do = Box::new(move |main, game, window, cx| {
                main.browse(game, shape, window, cx);
            });
            artwork.push(line(text, open, cx));
        }
        for (is_own, text, is_cover) in [
            (choice.cover.is_some(), "Use Steam cover", true),
            (choice.banner.is_some(), "Use Steam banner", false),
        ] {
            if is_own {
                let back: Do = Box::new(move |main, game, window, cx| {
                    main.set_art(game, is_cover, None, window, cx);
                });
                artwork.push(line(text, back, cx));
            }
        }
        let groups = self.look.collections.iter().map(|one| {
            let (name, id) = (one.name.clone(), game.id.clone());
            let turn = cx.listener({
                let name = name.clone();
                move |main, _, _, cx| main.turn_in_collection(&name, &id, cx)
            });
            menu_item(t, name, one.games.contains(&game.id), turn).into_any_element()
        });
        let mut groups: Vec<_> = groups.collect();
        if !groups.is_empty() {
            groups.push(menu_rule(t).into_any_element());
        }
        let new = cx.listener(|main, _, window, cx| main.name_collection(None, window, cx));
        groups.push(menu_item(t, l("New collection…"), false, new).into_any_element());
        let manage = cx.listener(|main, _, window, cx| {
            main.open_section(Some(Section::Collections), window, cx);
        });
        groups.push(menu_item(t, l("Manage collections…"), false, manage).into_any_element());
        let mut lines = vec![
            line(
                "Open Folder",
                Box::new(|_, game, _, cx| cx.open_with_system(&game.root)),
                cx,
            ),
            line(
                if choice.is_favourite {
                    "Unfavourite"
                } else {
                    "Favourite"
                },
                Box::new(|main, game, _, cx| {
                    main.mark(&game, cx, |c| c.is_favourite = !c.is_favourite);
                }),
                cx,
            ),
            line(
                if choice.is_hidden { "Show" } else { "Hide" },
                Box::new(|main, game, _, cx| main.mark(&game, cx, |c| c.is_hidden = !c.is_hidden)),
                cx,
            ),
            self.sub_menu(t, Sub::Collections, "Add to collection", groups, cx),
            line(
                "Game notes…",
                Box::new(|main, game, window, cx| {
                    main.choose_game(game, window, cx);
                    main.open_section(Some(Section::Notes), window, cx);
                }),
                cx,
            ),
            self.sub_menu(t, Sub::Artwork, "Artwork", artwork, cx),
            menu_rule(t).into_any_element(),
        ];
        lines.extend(self.play_lines(t, &game, running, cx));
        lines.push(line(
            "Create Desktop Shortcut",
            Box::new(|main, game, window, cx| main.make_shortcut(game, window, cx)),
            cx,
        ));
        if let Some(app) = game.steam_app() {
            let url = format!("steam://uninstall/{app}");
            lines.push(menu_rule(t).into_any_element());
            lines.push(line(
                "Uninstall game…",
                Box::new(move |_, _, _, cx| cx.open_url(&url)),
                cx,
            ));
        }
        let holds = menu(t).id("menu").children(lines);
        let place = anchored()
            .position(at)
            .snap_to_window_with_margin(px(8.))
            .child(holds);
        Some(deferred(place).with_priority(2).into_any_element())
    }

    /// A line of a game's menu with a box of its own beside it, once pointed at or pressed.
    fn sub_menu(
        &self,
        t: &Theme,
        which: Sub,
        text: &'static str,
        lines: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.sub == Some(which);
        let open = cx.listener(move |main, _: &gpui::ClickEvent, _, cx| {
            main.sub = Some(which);
            cx.notify();
        });
        let point = cx.listener(move |main, is_over: &bool, _, cx| {
            if *is_over && main.sub != Some(which) {
                main.sub = Some(which);
                cx.notify();
            }
        });
        div()
            .relative()
            .child(
                menu_item(t, l(text), false, open)
                    .on_hover(point)
                    .child(icon("right", t.dim, 12.)),
            )
            .when(is_open, |d| {
                let holds = menu(t)
                    .id("sub-menu")
                    .max_h(px(480.))
                    .overflow_y_scroll()
                    .children(lines);
                let place = div().absolute().top(px(-5.)).left_full();
                d.child(place.child(anchored().snap_to_window_with_margin(px(8.)).child(holds)))
            })
            .into_any_element()
    }

    pub(crate) fn make_shortcut(
        &mut self,
        game: Arc<Game>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let done = lf("Shortcut created on Desktop for {0}", &[&game.name]);
        self.run(
            l("Working...").into(),
            Then::Status,
            window,
            cx,
            move |parasol| parasol.make_shortcut(&game).map(|_| done),
        );
    }
}
