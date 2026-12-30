//! The native ReShade, which one install gives to every native game of a launcher.

use crate::mods::entry;
use crate::page::row;
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, Switch, card, code, dim, heading};
use gpui::{Context, Div, ParentElement, Styled, div, prelude::FluentBuilder, px};
use parasol_core::games::Game;
use parasol_core::install::native;
use parasol_core::parasol::{Launch, Status};

impl Main {
    pub(crate) fn native(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(runtime) = &status.native else {
            return card(t).child(dim(t, "The native ReShade is for Linux only."));
        };
        let idle = self.busy.is_none();
        let latest = self.parasol.native_latest();
        let (state, action) = match runtime {
            native::Status::Missing => ("Not installed yet".to_string(), Some("Install")),
            native::Status::Damaged => ("Some of its files are missing".into(), Some("Repair")),
            native::Status::Installed(now) => match latest.filter(|new| new != now) {
                Some(new) => (format!("{now} → {new} available"), Some("Update")),
                None => (now.clone(), None),
            },
            native::Status::Theirs(at) => (
                format!("Installed by you, and left as it is: {}", at.display()),
                None,
            ),
        };
        let ours = matches!(
            runtime,
            native::Status::Installed(_) | native::Status::Damaged
        );
        let install = cx.listener(|main, _, window, cx| {
            main.work(
                "Installing the native ReShade…".into(),
                "The native ReShade is installed.".into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.install_native(&game.sandbox),
            );
        });
        let remove = cx.listener(|main, _, window, cx| {
            main.work(
                "Removing the native ReShade…".into(),
                "The native ReShade is removed for every game. Presets were kept.".into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.remove_native(&game.sandbox),
            );
        });
        let on = status.native_on;
        let switch = cx.listener(move |main, _, window, cx| {
            main.work(
                "Changing the launch options…".into(),
                match on {
                    true => "The native ReShade is off for this game.".into(),
                    false => "The native ReShade is on for this game.".into(),
                },
                Then::Status,
                window,
                cx,
                move |parasol, game| parasol.set_native(game, !on),
            );
        });
        // A launcher Parasol does not write to is switched by its variables alone.
        let switches = matches!(status.launch, Launch::Steam { .. } | Launch::Own);
        let to_paste = status.switched.clone().map(|line| {
            let shown = match line.is_empty() {
                true => "(empty)".to_string(),
                false => line.clone(),
            };
            let turn = if on { "off" } else { "on" };
            card(t)
                .child(dim(
                    t,
                    format!("Steam has to be closed for the switch. To turn it {turn} while Steam runs, paste this in the game's Properties:"),
                ))
                .child(code(t, shown, cx))
                .child(row().child(
                    Button::new("copy-switched", "Copy")
                        .on_click(cx.listener(move |main, _, _, cx| main.copy(line.clone(), cx))),
                ))
        });
        let state_here = match (on, status.has_loaded) {
            (true, true) => "On for this game. Its log shows it has loaded here before",
            (true, false) => "On for this game",
            (false, _) => "Off for this game",
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                card(t)
                    .when(switches, |d| {
                        d.child(entry(t, "ReShade", None, state_here).child(Switch::new(
                            "native-switch",
                            "ReShade for this game",
                            on,
                            idle,
                            switch,
                        )))
                    })
                    .child(
                        entry(
                            t,
                            "Native ReShade",
                            None,
                            &format!("{state}. Shared by all games from {}", game.sandbox.name()),
                        )
                        .children(action.map(|text| {
                            Button::new("native-install", text)
                                .enabled(idle)
                                .on_click(install)
                        }))
                        .when(ours, |d| {
                            d.child(
                                Button::new("native-remove", "Remove")
                                    .enabled(idle)
                                    .on_click(remove),
                            )
                        }),
                    ),
            )
            .children(to_paste)
            .child(
                card(t)
                    .child(heading(t, "Profile"))
                    .child(dim(
                        t,
                        "Games with the same profile share their shaders, add-ons and preset. \
                         Leave it empty for this game's own.",
                    ))
                    .child(
                        row()
                            .child(div().flex_1().child(self.profile.clone()))
                            .child(Button::new("keep-profile", "Save").enabled(idle).on_click(
                                cx.listener(|main, _, window, cx| main.keep_profile(window, cx)),
                            )),
                    ),
            )
    }
}
