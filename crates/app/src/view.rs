//! The window's state, and what its buttons do. Whatever reads the disk or the network runs on
//! the background executor and comes back through `work`.

use crate::field::{Field, Told};
use crate::theme::{Fonts, Theme};
use crate::widgets::{Button, Next, Previous};
use gpui::{
    AppContext, ClipboardItem, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, Render, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use parasol_core::games::Game;
use parasol_core::install::Component;
use parasol_core::parasol::{Parasol, Status};
use parasol_core::settings::Choice;
use parasol_core::update::{self, Update};
use parasol_core::{Error, Result};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Notice {
    pub text: String,
    pub is_problem: bool,
    /// Offered when other programs' files are in the way.
    pub replace: Option<Component>,
}

pub struct Main {
    pub(crate) parasol: Arc<Parasol>,
    pub(crate) games: Vec<Arc<Game>>,
    pub(crate) scanned: bool,
    pub(crate) chosen: Option<Arc<Game>>,
    pub(crate) status: Option<Status>,
    pub(crate) busy: Option<String>,
    pub(crate) notice: Option<Notice>,
    pub(crate) search: Entity<Field>,
    pub(crate) profile: Entity<Field>,
    update: Option<Update>,
    _heard: [Subscription; 2],
}

/// What is read again once work is done.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Status,
    Games,
}

impl Main {
    pub fn new(parasol: Arc<Parasol>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Field::new("Search games", window, cx));
        let profile = cx.new(|cx| Field::new("Profile name", window, cx));
        let heard = [
            cx.subscribe(&search, |_, _, _: &Told, cx| cx.notify()),
            cx.subscribe(&profile, |main, _, told: &Told, cx| {
                if matches!(told, Told::Entered) {
                    main.keep_profile(cx);
                }
            }),
        ];
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        let mut main = Self {
            parasol,
            games: Vec::new(),
            scanned: false,
            chosen: None,
            status: None,
            busy: None,
            notice: None,
            search,
            profile,
            update: None,
            _heard: heard,
        };
        main.scan(window, cx);
        main
    }

    /// The games as they are known now, then again with the newest lists.
    pub fn start_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh(window, cx);
        let asked = cx.background_spawn(async move {
            match update::image() {
                Some(_) => update::available(),
                None => Ok(None),
            }
        });
        cx.spawn(async move |main, cx| {
            // Being offline is said once already, by the lists.
            if let Ok(Some(update)) = asked.await {
                let _ = main.update(cx, |main, cx| {
                    main.update = Some(update);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.begin("Checking for new versions…", cx);
        let parasol = self.parasol.clone();
        let asked = cx.background_spawn(async move { parasol.refresh() });
        cx.spawn_in(window, async move |main, cx| {
            let problems = asked.await;
            let _ = main.update_in(cx, |main, window, cx| {
                main.busy = None;
                if !problems.is_empty() {
                    main.tell(
                        format!(
                            "Some lists could not be updated, so the last ones are used. {}",
                            problems.join(". ")
                        ),
                        true,
                    );
                }
                main.scan(window, cx);
            });
        })
        .detach();
    }

    /// Chooses the first game whose name starts so, for a picture.
    pub fn show(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(game) = self.games.iter().find(|g| g.name.starts_with(name)) {
            self.choose_game(game.clone(), window, cx);
        }
    }

    fn begin(&mut self, what: &str, cx: &mut Context<Self>) {
        self.busy = Some(what.to_string());
        self.notice = None;
        cx.notify();
    }

    fn tell(&mut self, text: impl Into<String>, is_problem: bool) {
        self.notice = Some(Notice {
            text: text.into(),
            is_problem,
            replace: None,
        });
    }

    fn scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parasol = self.parasol.clone();
        let asked = cx.background_spawn(async move { parasol.games() });
        cx.spawn_in(window, async move |main, cx| {
            let games = asked.await;
            let _ = main.update_in(cx, |main, window, cx| {
                main.games = games.into_iter().map(Arc::new).collect();
                main.scanned = true;
                let id = main.chosen.as_ref().map(|g| g.id.clone());
                let same = main.games.iter().find(|g| Some(&g.id) == id.as_ref());
                let game = same.or_else(|| main.games.first()).cloned();
                match game {
                    Some(game) => main.choose_game(game, window, cx),
                    None => (main.chosen, main.status) = (None, None),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn choose_game(
        &mut self,
        game: Arc<Game>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.chosen.as_ref().is_none_or(|g| g.id != game.id) {
            self.status = None;
            let kept = self.parasol.choice(&game.id).profile.unwrap_or_default();
            self.profile
                .update(cx, |field, cx| field.set(&kept, window, cx));
        }
        self.chosen = Some(game);
        self.read_status(cx);
        cx.notify();
    }

    fn read_status(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.chosen.clone() else {
            return;
        };
        let parasol = self.parasol.clone();
        let id = game.id.clone();
        let asked = cx.background_spawn(async move { parasol.status(&game) });
        cx.spawn(async move |main, cx| {
            let status = asked.await;
            let _ = main.update(cx, |main, cx| {
                // Another game may have been chosen meanwhile.
                if main.chosen.as_ref().is_some_and(|g| g.id == id) {
                    match status {
                        Ok(status) => main.status = Some(status),
                        Err(problem) => main.tell(problem.to_string(), true),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// `work` on the chosen game, away from the window's thread; one at a time.
    pub(crate) fn work(
        &mut self,
        doing: String,
        done: String,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Parasol, &Game) -> Result<()> + Send + 'static,
    ) {
        self.work_replacing(None, doing, done, then, window, cx, work);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "each is one thing the window says or does"
    )]
    fn work_replacing(
        &mut self,
        component: Option<Component>,
        doing: String,
        done: String,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Parasol, &Game) -> Result<()> + Send + 'static,
    ) {
        let Some(game) = self.chosen.clone().filter(|_| self.busy.is_none()) else {
            return;
        };
        self.begin(&doing, cx);
        let parasol = self.parasol.clone();
        let asked = cx.background_spawn(async move { work(&parasol, &game) });
        cx.spawn_in(window, async move |main, cx| {
            let result = asked.await;
            let _ = main.update_in(cx, |main, window, cx| {
                main.busy = None;
                match result {
                    Ok(()) => main.tell(done, false),
                    Err(problem) => {
                        let occupied = matches!(problem, Error::Occupied(_));
                        main.tell(problem.to_string(), true);
                        if let Some(notice) = &mut main.notice {
                            notice.replace = component.filter(|_| occupied);
                        }
                    }
                }
                match then {
                    Then::Status => main.read_status(cx),
                    Then::Games => main.scan(window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn install(
        &mut self,
        component: Component,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = component.name();
        self.work_replacing(
            Some(component),
            format!("Installing {name}…"),
            format!("{name} is installed. Check the launch options below."),
            Then::Status,
            window,
            cx,
            move |parasol, game| parasol.install(game, component, replace),
        );
    }

    pub(crate) fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Choice) + Send + 'static,
    ) {
        self.work(
            "Reading the game again…".into(),
            "Your choice is kept.".into(),
            Then::Games,
            window,
            cx,
            move |parasol, game| parasol.choose(game, change),
        );
    }

    pub(crate) fn keep_profile(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.chosen.clone() else {
            return;
        };
        let text = self.profile.read(cx).text(cx).trim().to_string();
        let profile = (!text.is_empty()).then_some(text);
        let parasol = self.parasol.clone();
        match parasol.choose(&game, |c| c.profile = profile) {
            Ok(()) => self.tell("The profile is kept.", false),
            Err(problem) => self.tell(problem.to_string(), true),
        }
        self.read_status(cx);
        cx.notify();
    }

    fn pick_file(
        window: &mut Window,
        cx: &mut Context<Self>,
        prompt: &'static str,
        picked: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |main, cx| {
            let answer = asked.await;
            let _ = main.update_in(cx, |main, window, cx| match answer {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        picked(main, path, window, cx);
                    }
                }
                Ok(Err(problem)) => {
                    main.tell(format!("The file dialog did not open: {problem}"), true);
                    cx.notify();
                }
                _ => {}
            });
        })
        .detach();
    }

    pub(crate) fn add_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::pick_file(window, cx, "Add game", |main, path, window, cx| {
            match main.parasol.add(&path) {
                Ok(()) => main.scan(window, cx),
                Err(problem) => main.tell(problem.to_string(), true),
            }
            cx.notify();
        });
    }

    pub(crate) fn pick_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::pick_file(window, cx, "Choose", |main, path, window, cx| {
            main.change(window, cx, |c| c.executable = Some(path));
        });
    }

    pub(crate) fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.tell("Copied.", false);
        cx.notify();
    }

    fn install_update(&mut self, cx: &mut Context<Self>) {
        let (Some(update), Some(image)) = (self.update.clone(), update::image()) else {
            return;
        };
        self.begin("Downloading the new Parasol…", cx);
        let asked = cx.background_spawn(async move { update::install(&update, &image) });
        cx.spawn(async move |main, cx| {
            let result = asked.await;
            let _ = main.update(cx, |main, cx| {
                main.busy = None;
                match result {
                    Ok(()) => {
                        main.update = None;
                        main.tell("Parasol is updated. Restart it to use the new one.", false);
                    }
                    Err(problem) => main.tell(problem.to_string(), true),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn bar(&self, t: &Theme, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (text, ground, ink) = match (&self.busy, &self.notice) {
            (Some(busy), _) => (busy.clone(), t.control, t.ink),
            (None, Some(notice)) if notice.is_problem => (notice.text.clone(), t.bad_ground, t.bad),
            (None, Some(notice)) => (notice.text.clone(), t.control, t.good),
            (None, None) => return None,
        };
        let replace = self.notice.as_ref().and_then(|n| n.replace);
        let can_close = self.busy.is_none();
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(16.))
                .py(px(8.))
                .bg(ground)
                .text_color(ink)
                .text_size(px(13.))
                .child(div().flex_1().min_w_0().child(text))
                .when_some(replace, |d, component| {
                    d.child(
                        Button::new("replace", "Back up and replace").on_click(cx.listener(
                            move |main, _, window, cx| main.install(component, true, window, cx),
                        )),
                    )
                })
                .when(can_close, |d| {
                    d.child(Button::new("close-notice", "Dismiss").on_click(cx.listener(
                        |main, _, _, cx| {
                            main.notice = None;
                            cx.notify();
                        },
                    )))
                }),
        )
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window);
        let update = self.update.as_ref().map(|u| u.version.clone());
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.window)
            .text_color(t.ink)
            .font_family(cx.global::<Fonts>().text.clone())
            .text_size(px(14.))
            .line_height(px(20.))
            .on_action(|_: &Next, window, cx| window.focus_next(cx))
            .on_action(|_: &Previous, window, cx| window.focus_prev(cx))
            .when_some(update, |d, version| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(16.))
                        .py(px(8.))
                        .bg(t.warn_ground)
                        .text_color(t.warn)
                        .child(
                            div()
                                .flex_1()
                                .child(format!("Parasol {version} is available")),
                        )
                        .child(
                            Button::new("update", "Update")
                                .primary()
                                .enabled(self.busy.is_none())
                                .on_click(cx.listener(|main, _, _, cx| main.install_update(cx))),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.side(&t, cx))
                    .child(self.details(&t, cx)),
            )
            .children(self.bar(&t, cx))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use parasol_core::base::dirs::Dirs;
    use parasol_core::games::Kind;

    fn window(cx: &mut TestAppContext, home: &std::path::Path) -> gpui::WindowHandle<Main> {
        cx.update(crate::install);
        let game = home.join("My Game/game.exe");
        std::fs::create_dir_all(game.parent().unwrap()).unwrap();
        std::fs::write(&game, "").unwrap();
        let parasol = Arc::new(Parasol::new(Dirs::under(home)).unwrap());
        parasol.add(&game).unwrap();
        let window = cx.add_window(|window, cx| Main::new(parasol, window, cx));
        cx.run_until_parked();
        window
            .update(cx, |main, window, cx| main.show("game", window, cx))
            .unwrap();
        cx.run_until_parked();
        window
    }

    #[gpui::test]
    fn a_game_is_listed_corrected_and_forgotten(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        window
            .update(cx, |main, window, cx| {
                assert_eq!(main.chosen.as_ref().unwrap().kind, Kind::Windows);
                assert_eq!(main.status.as_ref().unwrap().components.len(), 3);
                main.change(window, cx, |c| c.kind = Some(Kind::Native));
                assert!(main.busy.is_some());
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |main, window, cx| {
                assert!(main.busy.is_none());
                assert_eq!(main.chosen.as_ref().unwrap().kind, Kind::Native);
                assert!(main.status.as_ref().unwrap().components.is_empty());
                let nothing = String::new;
                main.work(nothing(), nothing(), Then::Games, window, cx, |p, g| {
                    p.forget(g)
                });
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |main, _, _| {
                assert!(main.games.iter().all(|g| g.name != "game"));
            })
            .unwrap();
    }

    #[gpui::test]
    fn a_failure_is_told_and_replacing_is_offered(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        window
            .update(cx, |main, window, cx| {
                main.work_replacing(
                    Some(Component::ReShade),
                    "Installing…".into(),
                    "Done".into(),
                    Then::Status,
                    window,
                    cx,
                    |_, _| Err(Error::Occupied(vec!["dxgi.dll".into()])),
                );
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |main, _, _| {
                let notice = main.notice.as_ref().unwrap();
                assert!(notice.is_problem && notice.text.contains("dxgi.dll"));
                assert_eq!(notice.replace, Some(Component::ReShade));
            })
            .unwrap();
    }
}
