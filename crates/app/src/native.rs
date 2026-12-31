//! The native ReShade, which one install gives to every native game of a launcher.

use crate::lang::{l, lf};
use crate::mods::{component, foot};
use crate::page::row;
use crate::theme::Theme;
use crate::view::{Main, Then, Waits};
use crate::widgets::{Button, Switch, card, code, dim, pill};
use gpui::{Context, Div, ParentElement, Styled, Window, div, prelude::FluentBuilder, px};
use parasol_core::games::Game;
use parasol_core::install::native;
use parasol_core::parasol::{Launch, Status, to_paste};

impl Main {
    pub(crate) fn native(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let Some(runtime) = &status.native else {
            return vec![card(t).child(dim(
                t,
                l("The native version of ReShade runs only on Linux."),
            ))];
        };
        let idle = self.busy.is_none();
        let latest = self.parasol.native_latest();
        let good = |text: String| pill(t.add, text);
        let (version, state, action) = match runtime {
            native::Status::Missing => (None, None, Some(l("Install").to_string())),
            native::Status::Damaged => {
                let state = l("Some of its files are missing");
                (None, Some(state.to_string()), Some(l("Repair").into()))
            }
            native::Status::Installed(now) => match latest.filter(|new| new != now) {
                Some(new) => {
                    let old = pill(t.update, now.clone());
                    (Some(old), None, Some(format!("{} → {new}", l("Update"))))
                }
                None => (Some(good(now.clone())), None, None),
            },
            native::Status::Theirs(at) => {
                let state = lf(
                    "Parasol did not install this native Linux version of ReShade and will leave \
                     it unchanged: {0}",
                    &[&at.display()],
                );
                (Some(good(l("In use").into())), Some(state), None)
            }
        };
        let is_old = matches!(runtime, native::Status::Installed(_));
        let ours = matches!(
            runtime,
            native::Status::Installed(_) | native::Status::Damaged
        );
        let install = cx.listener(|main, _, window, cx| {
            main.work(
                lf("Installing {0}…", &[&"ReShade"]),
                l("The native version of ReShade is installed.").into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.install_native(&game.sandbox),
            );
        });
        let remove = cx.listener(|main, _, window, cx| {
            main.work(
                lf("Uninstalling {0}…", &[&"ReShade"]),
                l(
                    "Parasol removed the native version of ReShade for all games and kept the \
                   presets.",
                )
                .into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.remove_native(&game.sandbox),
            );
        });
        let on = status.native_on;
        let switch = cx.listener(move |main, _, window, cx| main.switch_native(!on, window, cx));
        let switches = !matches!(status.launch, Launch::Unclear(_));
        let launcher = game.launcher_name();
        let to_paste =
            status.switched.as_deref().map(|line| {
                let line = to_paste(game, line);
                let shown = match line.is_empty() {
                    true => l("(empty)").to_string(),
                    false => line.clone(),
                };
                let about = match on {
                    true => lf(
                        "Close {0} to use this switch. To turn it off while {0} is running, add \
                         this to the game launch options in the launcher:",
                        &[&launcher],
                    ),
                    false => lf(
                        "Close {0} to use this switch. To turn it on while {0} is running, add \
                         this to the game launch options in the launcher:",
                        &[&launcher],
                    ),
                };
                card(t)
                    .gap(px(10.))
                    .min_w_0()
                    .child(dim(t, about))
                    .child(code(t, shown, cx))
                    .child(row().child(
                        Button::new("copy-switched", l("Copy")).on_click(
                            cx.listener(move |main, _, _, cx| main.copy(line.clone(), cx)),
                        ),
                    ))
            });
        let state_here = match (on, status.has_loaded) {
            (true, true) => l("On. The log shows it has loaded in this game before"),
            (true, false) => l("On, and will load the next time the game starts"),
            (false, _) => l("Off. Turn it on to use shaders and add-ons here"),
        };
        let shared = lf(
            "One native Linux installation of ReShade for all games from {0}",
            &[&game.sandbox.name()],
        );
        let here = component(t, l("This game"), "ReShade", None, state_here).child(
            foot()
                .child(div().flex_1().child(l(if on { "On" } else { "Off" })))
                .child(Switch::new(
                    "native-switch",
                    l("ReShade for this game"),
                    on,
                    idle,
                    switch,
                )),
        );
        let has_buttons = action.is_some() || ours;
        let runtime = component(
            t,
            l("Injector"),
            "Native ReShade",
            version,
            state.unwrap_or(shared),
        )
        .when(has_buttons, |d| {
            d.child(
                foot()
                    .children(action.map(|text| {
                        let button = Button::new("native-install", text).wide().enabled(idle);
                        match is_old {
                            true => button.update(),
                            false => button.primary(),
                        }
                        .on_click(install)
                    }))
                    .when(ours, |d| {
                        d.child(
                            Button::icon("native-remove", "trash", l("Remove it for every game"))
                                .paint(t.remove)
                                .enabled(idle)
                                .on_click(remove),
                        )
                    }),
            )
        });
        let mut out = vec![runtime];

        if switches {
            out.insert(0, here);
        }
        if !status.reshades.is_empty() {
            out.push(self.native_versions(t, status, cx));
        }
        out.extend(to_paste);
        out
    }

    pub(crate) fn switch_native(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.set_launch(Waits::Native(on), false, window, cx);
    }

    pub(crate) fn profile_card(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let idle = self.busy.is_none();
        card(t)
            .child(dim(
                t,
                l(
                    "Games with the same profile share shaders, addons and a preset. Leave this \
                     blank to use a separate profile for this game.",
                ),
            ))
            .child(
                row()
                    .child(div().flex_1().child(self.profile.clone()))
                    .child(
                        Button::new("keep-profile", l("Save"))
                            .enabled(idle)
                            .on_click(
                                cx.listener(|main, _, window, cx| main.keep_profile(window, cx)),
                            ),
                    ),
            )
    }
}
