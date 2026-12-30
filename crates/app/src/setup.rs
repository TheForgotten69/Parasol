use crate::page::{row, wrapping};
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, card, dim, heading};
use gpui::{Context, Div, ParentElement, Styled, div, prelude::FluentBuilder, px};
use parasol_core::base::pe::Api;
use parasol_core::games::{Game, Kind, Launcher};

impl Main {
    /// What was detected, for the user to put right.
    pub(crate) fn setup(&self, t: &Theme, game: &Game, cx: &mut Context<Self>) -> Div {
        let choice = self.parasol.choice(&game.id);
        let idle = self.busy.is_none();
        let line = |label: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(div().text_size(px(13.)).child(label))
        };
        let kinds = [
            (None, "Detected"),
            (Some(Kind::Windows), "Windows"),
            (Some(Kind::Native), "Native"),
        ];
        let kinds = kinds.into_iter().enumerate().map(|(nth, (kind, name))| {
            Button::new(("kind", nth), name)
                .chosen(choice.kind == kind)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.change(window, cx, move |c| {
                        // The program of the other kind is another file.
                        (c.kind, c.executable) = (kind, None);
                    });
                }))
        });
        let apis = std::iter::once(None).chain(Api::ALL.map(Some));
        let apis = apis.enumerate().map(|(nth, api)| {
            Button::new(("api", nth), api.map_or("Detected", Api::name))
                .chosen(choice.api == api)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.change(window, cx, move |c| c.api = api);
                }))
        });
        let shown = |path: &std::path::Path| {
            let inside = path.strip_prefix(&game.root).unwrap_or(path);
            inside.display().to_string()
        };
        const MOST_PROGRAMS: usize = 6;
        let programs = game.executables.iter().take(MOST_PROGRAMS);
        let programs = programs.enumerate().map(|(nth, path)| {
            let picked = path.clone();
            Button::new(("program", nth), shown(path))
                .chosen(game.executable.as_ref() == Some(path))
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    let picked = picked.clone();
                    main.change(window, cx, move |c| c.executable = Some(picked));
                }))
        });
        let is_added = matches!(game.launcher, Launcher::Own(_)) && self.parasol.is_added(game);
        card(t)
            .child(heading(t, "What was detected"))
            .child(dim(
                t,
                "Change what is wrong. Remove what is installed first.",
            ))
            .child(line("Kind of game").child(wrapping().children(kinds)))
            .child(
                line("Program").child(
                    wrapping().children(programs).child(
                        Button::new("program-other", "Other…")
                            .enabled(idle)
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.pick_program(window, cx);
                            })),
                    ),
                ),
            )
            .when(game.kind == Kind::Windows, |d| {
                d.child(line("Graphics API").child(wrapping().children(apis)))
            })
            .when(is_added, |d| {
                d.child(
                    row().child(
                        Button::new("forget", "Take off the list")
                            .enabled(idle)
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.work(
                                    "Taking it off the list…".into(),
                                    "It is off the list. Its files were not touched.".into(),
                                    Then::Games,
                                    window,
                                    cx,
                                    |parasol, game| parasol.forget(game),
                                );
                            })),
                    ),
                )
            })
    }
}
