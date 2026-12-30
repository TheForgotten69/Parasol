use crate::theme::Theme;
use crate::view::Main;
use crate::widgets::{Button, dim, focusable};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Role, StatefulInteractiveElement,
    Styled, div, px, uniform_list,
};
use parasol_core::games::Game;
use std::sync::Arc;

impl Main {
    fn listed(&self, cx: &Context<Self>) -> Vec<Arc<Game>> {
        let text = self.search.read(cx).text(cx).to_lowercase();
        let wanted = |game: &&Arc<Game>| game.name.to_lowercase().contains(text.trim());
        self.games.iter().filter(wanted).cloned().collect()
    }

    pub(crate) fn side(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let listed = self.listed(cx);
        let empty = match (self.scanned, self.games.is_empty(), listed.is_empty()) {
            (false, ..) => Some("Looking for games…"),
            (_, true, _) => Some("No games found. Add one below."),
            (_, _, true) => Some("No game has that name."),
            _ => None,
        };
        let theme = *t;
        let list = uniform_list(
            "games",
            listed.len(),
            cx.processor(move |main, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|nth| Some(main.row(&theme, nth, listed.get(nth)?, cx)))
                    .collect::<Vec<_>>()
            }),
        );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(280.))
            .h_full()
            .bg(t.side)
            .border_r_1()
            .border_color(t.line)
            .child(div().p(px(12.)).child(self.search.clone()))
            .children(empty.map(|text| dim(t, text).px(px(16.))))
            .child(list.flex_1().px(px(8.)))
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

    fn row(
        &self,
        t: &Theme,
        nth: usize,
        game: &Arc<Game>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chosen = self.chosen.as_ref().is_some_and(|g| g.id == game.id);
        let ground = if chosen { t.chosen } else { t.side };
        let hover = if chosen { t.chosen } else { t.control };
        let picked = game.clone();
        let element = div()
            .id(("game", nth))
            .role(Role::Button)
            .aria_label(format!("{}, {}", game.name, game.kind_name()))
            .aria_selected(chosen);
        focusable(element, t, ground)
            .w_full()
            .px(px(8.))
            .py(px(5.))
            .rounded(px(6.))
            .bg(ground)
            .hover(move |s| s.bg(hover))
            .cursor_pointer()
            .on_click(cx.listener(move |main, _, window, cx| {
                main.notice = None;
                main.choose_game(picked.clone(), window, cx);
            }))
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(game.name.clone()),
            )
            .child(dim(t, format!("{} · {}", game.kind_name(), game.source())).text_size(px(12.)))
    }
}
