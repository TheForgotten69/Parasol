use crate::theme::Theme;
use crate::view::Main;
use crate::widgets::{Button, dim, focusable, picture, segment};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div, px, uniform_list,
};
use parasol_core::games::{Game, Kind};
use std::sync::Arc;

const COLUMNS: usize = 3;
const COVER: (f32, f32) = (98., 147.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shown {
    #[default]
    All,
    Only(Kind),
}

impl Shown {
    fn holds(self, game: &Game) -> bool {
        match self {
            Shown::All => true,
            Shown::Only(kind) => game.kind == kind,
        }
    }
}

impl Main {
    fn listed(&self, cx: &Context<Self>) -> Vec<Arc<Game>> {
        let text = self.search.read(cx).text(cx).to_lowercase();
        let wanted = |game: &&Arc<Game>| {
            self.shown.holds(game) && game.name.to_lowercase().contains(text.trim())
        };
        self.games.iter().filter(wanted).cloned().collect()
    }

    pub(crate) fn side(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let listed = self.listed(cx);
        let empty = match (self.scanned, self.games.is_empty(), listed.is_empty()) {
            (false, ..) => Some("Looking for games…"),
            (_, true, _) => Some("No games found. Add one below."),
            (_, _, true) => Some("No game here has that name."),
            _ => None,
        };
        let windows = if cfg!(target_os = "linux") {
            "Proton"
        } else {
            "Windows"
        };
        let kinds = [
            (Shown::All, "All"),
            (Shown::Only(Kind::Windows), windows),
            (Shown::Only(Kind::Native), "Native"),
            (Shown::Only(Kind::Emulator), "Emulators"),
        ];
        let kinds = kinds.into_iter().enumerate().map(|(nth, (shown, name))| {
            segment(("shown", nth), name, self.shown == shown, t).on_click(cx.listener(
                move |main, _, _, cx| {
                    main.shown = shown;
                    cx.notify();
                },
            ))
        });
        let theme = *t;
        let list = uniform_list(
            "games",
            listed.len().div_ceil(COLUMNS),
            cx.processor(move |main, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|row| {
                        let first = row * COLUMNS;
                        let games = listed.iter().enumerate().skip(first).take(COLUMNS);
                        let covers = games
                            .map(|(nth, game)| main.cover(&theme, nth, game, cx))
                            .collect::<Vec<_>>();
                        div().flex().gap(px(8.)).pb(px(10.)).children(covers)
                    })
                    .collect::<Vec<_>>()
            }),
        );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(350.))
            .h_full()
            .bg(t.side)
            .border_r_1()
            .border_color(t.line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .child(self.search.clone())
                    .child(
                        div()
                            .flex()
                            .p(px(3.))
                            .rounded(px(8.))
                            .bg(t.window)
                            .children(kinds),
                    ),
            )
            .children(empty.map(|text| dim(t, text).px(px(16.))))
            .child(list.flex_1().px(px(12.)))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .p(px(12.))
                    .border_t_1()
                    .border_color(t.line)
                    .child(
                        Button::new("add", "Add game…")
                            .on_click(cx.listener(|main, _, window, cx| main.add_game(window, cx))),
                    )
                    .child(
                        Button::new("refresh", "Refresh")
                            .enabled(self.busy.is_none())
                            .on_click(cx.listener(|main, _, window, cx| main.refresh(window, cx))),
                    ),
            )
    }

    fn cover(
        &self,
        t: &Theme,
        nth: usize,
        game: &Arc<Game>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chosen = self.chosen.as_ref().is_some_and(|g| g.id == game.id);
        let picked = game.clone();
        let element = div()
            .id(("game", nth))
            .role(Role::Button)
            .aria_label(format!("{}, {}", game.name, game.kind_name()))
            .aria_selected(chosen);
        let line = if chosen { t.accent } else { t.side };
        let hover = if chosen { t.accent } else { t.control_hover };
        focusable(element, t, line)
            .flex()
            .flex_col()
            .flex_none()
            .w(px(COVER.0 + 6.))
            .p(px(1.))
            .rounded(px(9.))
            .hover(move |s| s.border_color(hover))
            .cursor_pointer()
            .on_click(cx.listener(move |main, _, window, cx| {
                main.notice = None;
                main.choose_game(picked.clone(), window, cx);
            }))
            .child(
                picture(t, game.art.cover.as_ref(), &game.name, 7.)
                    .w(px(COVER.0))
                    .h(px(COVER.1)),
            )
            .child(
                div()
                    .px(px(3.))
                    .pt(px(4.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(game.name.clone()),
            )
            .child(
                dim(t, game.kind_name())
                    .px(px(3.))
                    .text_size(px(11.))
                    .line_height(px(14.)),
            )
    }
}
