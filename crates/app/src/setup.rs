//! A game's own settings, in RHI's order: what it is, how it is started, and what is done with it.

use crate::lang::{l, lf};
use crate::page::row;
use crate::settings::line;
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, card, heading};
use gpui::{
    AppContext, Context, Div, ParentElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use parasol_core::base::pe::Api;
use parasol_core::games::{Game, Kind};
use parasol_core::parasol::{Launch, Status};
use std::sync::Arc;

impl Main {
    pub(crate) fn keep_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy(cx) {
            return;
        }
        self.fields.name.update(cx, |field, cx| field.settle(cx));
        let name = self.fields.name.read(cx).text(cx).trim().to_string();
        let name = (!name.is_empty()).then_some(name);
        self.change(window, cx, |c| c.name = name);
    }

    pub(crate) fn keep_arguments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.fields.arguments.read(cx).text(cx);
        self.work(
            l("Working...").into(),
            l("Saved.").into(),
            Then::Status,
            window,
            cx,
            move |parasol, game| parasol.set_arguments(game, &text),
        );
    }

    fn copy_report(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.chosen.clone() else {
            return;
        };
        let parasol = self.parasol.clone();
        let asked = cx.background_spawn(async move { parasol.report(&game) });
        cx.spawn(async move |main, cx| {
            let report = asked.await;
            let _ = main.update(cx, |main, cx| match report {
                Ok(report) => main.copy(report, cx),
                Err(problem) => {
                    main.tell(problem.to_string(), true);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn setup(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        vec![
            self.setup_game(t, game, cx),
            self.setup_launch(t, game, status, cx),
        ]
    }

    /// What was detected, for the user to put right.
    fn setup_game(&self, t: &Theme, game: &Arc<Game>, cx: &mut Context<Self>) -> Div {
        let choice = self.parasol.choice(&game.id);
        let idle = self.busy.is_none();
        let kinds = [
            (None, "Automatic"),
            (Some(Kind::Windows), "Windows"),
            (Some(Kind::Native), "Native"),
        ];
        let kinds = kinds.into_iter().enumerate().map(|(nth, (kind, name))| {
            Button::new(("kind", nth), l(name))
                .chosen(choice.kind == kind)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.change(window, cx, move |c| {
                        // The program of the other kind is another file.
                        (c.kind, c.executable) = (kind, None);
                    });
                }))
        });
        let kinds = row().flex_wrap().children(kinds.collect::<Vec<_>>());
        let apis = std::iter::once(None).chain(Api::ALL.map(Some));
        let apis = apis.enumerate().map(|(nth, api)| {
            Button::new(("api", nth), api.map_or(l("Automatic"), Api::name))
                .chosen(choice.api == api)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.change(window, cx, move |c| c.api = api);
                }))
        });
        let apis = row().flex_wrap().children(apis.collect::<Vec<_>>());
        let reset = cx.listener(|main, _, window, cx| main.change(window, cx, |c| c.name = None));
        let name = row()
            .w_full()
            .child(div().flex_1().child(self.fields.name.clone()))
            .child(
                Button::new("save-name", l("Save"))
                    .enabled(idle)
                    .on_click(cx.listener(|main, _, window, cx| main.keep_name(window, cx))),
            )
            .when(choice.name.is_some(), |d| {
                d.child(
                    Button::new("reset-name", l("Reset"))
                        .enabled(idle)
                        .on_click(reset),
                )
            });
        let is_hidden = choice.is_hidden;
        let marked = game.clone();
        let hide = Button::new("hide", l(if is_hidden { "Show" } else { "Hide" })).on_click(
            cx.listener(move |main, _, _, cx| {
                main.mark(&marked, cx, |c| c.is_hidden = !c.is_hidden);
            }),
        );
        let about = l("The name Parasol displays and uses to find mods for this game.");
        let is_windows = game.kind == Kind::Windows;
        card(t)
            .gap(px(16.))
            .child(heading(t, l("Game")))
            .child(line(t, l("Game name"), about, name))
            .child(line(
                t,
                l("Game type"),
                l(
                    "Remove all installed components before changing the detected game type, \
                   program or graphics API.",
                ),
                kinds,
            ))
            .when(is_windows, |d| {
                d.child(line(t, l("Graphics API"), "", apis))
            })
            .child(line(t, l("Game list"), "", hide))
    }

    fn setup_launch(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        const MOST_PROGRAMS: usize = 6;
        let idle = self.busy.is_none();
        let shown = |path: &std::path::Path| {
            let inside = path.strip_prefix(&game.root).unwrap_or(path);
            inside.display().to_string()
        };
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
        let programs: Vec<_> = programs.collect();
        let browse = Button::new("program-other", l("Choose..."))
            .enabled(idle)
            .on_click(cx.listener(|main, _, window, cx| main.pick_program(window, cx)));
        let is_set = self.parasol.choice(&game.id).executable.is_some();
        let reset = Button::new("program-reset", l("Reset"))
            .enabled(idle)
            .on_click(cx.listener(|main, _, window, cx| {
                main.change(window, cx, |c| c.executable = None);
            }));
        let programs = row()
            .flex_wrap()
            .children(programs)
            .child(browse)
            .when(is_set, |d| d.child(reset));
        let arguments = status.arguments.is_some().then(|| {
            let about = match &status.launch {
                Launch::Options { .. } => lf(
                    "Parasol adds these arguments after the game command in the settings for {0}.",
                    &[&game.launcher_name()],
                ),
                _ => {
                    l("Command-line arguments passed to the game when Parasol launches it.").into()
                }
            };
            let save = cx.listener(|main, _, window, cx| main.keep_arguments(window, cx));
            let holds = row()
                .w_full()
                .child(div().flex_1().child(self.fields.arguments.clone()))
                .child(
                    Button::new("save-arguments", l("Save"))
                        .enabled(idle)
                        .on_click(save),
                );
            line(t, l("Launch arguments"), &about, holds)
        });
        card(t)
            .gap(px(16.))
            .child(heading(t, l("Launching")))
            .child(line(
                t,
                l("Launch executable"),
                l("Mods are installed in the same folder as this program."),
                programs,
            ))
            .children(arguments)
    }

    pub(crate) fn setup_management(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.busy.is_none();
        let root = game.root.clone();
        let folder = Button::new("open-install", l("Open folder"))
            .on_click(move |_, _, cx| cx.open_with_system(&root));
        let report = Button::new("report", l("Copy Report"))
            .on_click(cx.listener(|main, _, _, cx| main.copy_report(cx)));
        let shown = game.clone();
        let shortcut = Button::new("shortcut", l("Create Desktop Shortcut"))
            .enabled(idle)
            .on_click(cx.listener(move |main, _, window, cx| {
                main.make_shortcut(shown.clone(), window, cx);
            }));
        let reset = Button::new("reset-game", l("Reset settings for this game"))
            .enabled(idle)
            .on_click(cx.listener(|main, _, window, cx| {
                main.work(
                    l("Working...").into(),
                    l("Saved.").into(),
                    Then::Games,
                    window,
                    cx,
                    |parasol, game| parasol.reset(game),
                );
            }));
        let done = lf("Removed {0}", &[&game.name]);
        let remove = Button::new("take-out", l("Remove from Parasol"))
            .paint(t.remove)
            .enabled(idle)
            .on_click(cx.listener(move |main, _, window, cx| {
                main.open_section(None, window, cx);
                main.work(
                    l("Working...").into(),
                    done.clone(),
                    Then::Games,
                    window,
                    cx,
                    |parasol, game| parasol.take_out(game),
                );
            }));
        card(t)
            .gap(px(16.))
            .child(line(
                t,
                l("Install folder"),
                &game.root.display().to_string(),
                folder,
            ))
            .child(line(
                t,
                l("Copy Report"),
                l("Copy a diagnostic report for this game to the clipboard. Useful for Discord or GitHub support."),
                report,
            ))
            .child(line(t, l("Create Desktop Shortcut"), "", shortcut))
            .child(line(
                t,
                l("Reset settings for this game"),
                l("Resets the game name, type, program, arguments, HDR and profile to their \
                   original values. Installed files, notes and pictures stay in place."),
                reset,
            ))
            .child(line(
                t,
                l("Remove from Parasol"),
                l("The game files and everything installed in the game stay in place. You can add \
                   the game again in Settings › Library & Folders."),
                remove,
            ))
    }
}
