//! The ReShade a game has: the one for Windows, the native one, or none.

use crate::extras::titled;
use crate::lang::{l, l_of, lf};
use crate::mods::Cog;
use crate::page::{columns, row, wrapping};
use crate::theme::{Theme, corner, text};
use crate::view::{Asks, Main, Switched, Then, Waits};
use crate::widgets::{Button, card, code, dim, grid, link, pill, segment};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};
use parasol_core::games::{Game, Kind};
use parasol_core::install::{Component, native};
use parasol_core::parasol::{Launch, Part, Status, Which, to_paste};

const PROJECT: &str = "https://github.com/TheForgotten69/reshade";

fn title() -> Div {
    div()
        .text_size(text::TITLE)
        .line_height(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .child("ReShade")
}

fn part_of(status: &Status) -> Option<&Part> {
    let mut parts = status.parts.iter();
    parts.find(|part| part.component == Component::ReShade)
}

impl Main {
    /// The ReShade a game has above the mods it can have, in cards of at least `least`.
    pub(crate) fn reshade_and_mods(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        (width, least, gap): (f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> Div {
        let cards = self.components(t, status, cx);
        let number = columns(width + gap, least + gap, cards.len());
        div()
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(self.reshade(t, game, status, cx))
            .when(!cards.is_empty(), |d| {
                d.child(grid(number).gap(px(gap)).children(cards))
            })
    }

    fn reshade(&self, t: &Theme, game: &Game, status: &Status, cx: &mut Context<Self>) -> Div {
        let is_windows = game.kind == Kind::Windows;
        let part = part_of(status);
        let about = match (status.reshade, part) {
            (Which::Native, _) if status.has_loaded => {
                l("On. The log shows it has loaded in this game before").into()
            }
            (Which::Native, _) => l("On, and will load the next time the game starts").into(),
            (Which::Windows, Some(part)) if part.version.is_none() => {
                part.blocked.as_deref().map(l_of).unwrap_or_default()
            }
            (Which::Windows, _) => {
                l("Adds visual effects and loads RenoDX and Windows add-ons").into()
            }
            (Which::Off, _) if is_windows => l(
                "ReShade adds visual effects to the game. Windows ReShade also loads RenoDX and \
                 Windows add-ons. Native ReShade runs on Linux and loads only Linux add-ons.",
            )
            .into(),
            (Which::Off, _) => l("Off. Turn it on to use shaders and add-ons here").into(),
        };
        let (version, buttons) = match status.reshade {
            Which::Windows => self.windows_state(t, part, cx),
            Which::Native => self.native_state(t, status, cx),
            Which::Off if is_windows => (None, Vec::new()),
            Which::Off => (None, vec![self.gear(Component::NativeReShade, cx)]),
        };
        card(t)
            .child(
                wrapping()
                    .gap(px(12.))
                    .child(row().flex_1().gap(px(12.)).child(title()).children(version))
                    .child(self.which(t, game, status, cx)),
            )
            .child(
                row()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(dim(t, about))
                            .children(self.closed_to(t, game, status)),
                    )
                    .children(buttons),
            )
    }

    /// Shown where there is nothing to do before a ReShade is chosen.
    pub(crate) fn needs_reshade(
        &self,
        t: &Theme,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let game = self.chosen.as_ref()?;
        if status.reshade != Which::Off {
            return None;
        }
        let text = match game.kind {
            Kind::Windows => {
                l("Choose a version of ReShade first. Shaders, add-ons and presets need it.")
            }
            _ => l("Off. Turn it on to use shaders and add-ons here"),
        };
        Some(
            card(t)
                .child(
                    wrapping()
                        .gap(px(12.))
                        .child(title())
                        .child(div().flex_1().child(dim(t, text)))
                        .child(self.which(t, game, status, cx)),
                )
                .children(self.closed_to(t, game, status)),
        )
    }

    /// Off, and each ReShade there is for the game.
    fn which(&self, t: &Theme, game: &Game, status: &Status, cx: &mut Context<Self>) -> Div {
        let all = match game.kind {
            Kind::Windows => vec![
                (Which::Off, l("Off"), None),
                (
                    Which::Windows,
                    l("Windows ReShade"),
                    status.windows_blocked.as_ref(),
                ),
                (
                    Which::Native,
                    l("Native ReShade"),
                    status.native_blocked.as_ref(),
                ),
            ],
            _ => vec![
                (Which::Off, l("Off"), None),
                (Which::Native, l("On"), status.native_blocked.as_ref()),
            ],
        };
        let idle = self.busy.is_none();
        let choices = all.into_iter().map(|(which, text, blocked)| {
            let is_now = status.reshade == which;
            let can = idle && (is_now || blocked.is_none());
            let choose = cx.listener(move |main, _, window, cx| {
                main.choose_reshade(Switched::to(which), false, window, cx);
            });
            segment(text, text, is_now, t)
                .flex_none()
                .px(px(14.))
                .when(!can, |d| d.opacity(0.45).tab_stop(false).cursor_default())
                .when(can && !is_now, |d| d.on_click(choose))
        });
        div()
            .flex()
            .flex_none()
            .p(px(3.))
            .rounded(corner::CONTROL)
            .bg(t.side)
            .border_1()
            .border_color(t.line)
            .children(choices.collect::<Vec<_>>())
    }

    /// Why one of them cannot be chosen.
    fn closed_to(&self, t: &Theme, game: &Game, status: &Status) -> Vec<Div> {
        let windows = (Which::Windows, "Windows ReShade", &status.windows_blocked);
        let native = (Which::Native, "Native ReShade", &status.native_blocked);
        let all = [windows, native].into_iter();
        let all = all.filter(|(which, ..)| *which != status.reshade);
        all.filter_map(|(_, name, why)| {
            let why = l_of(why.as_ref()?);
            Some(match game.kind {
                Kind::Windows => dim(t, format!("{}: {why}", l(name))),
                _ => dim(t, why),
            })
        })
        .collect()
    }

    fn windows_state(
        &self,
        t: &Theme,
        part: Option<&Part>,
        cx: &mut Context<Self>,
    ) -> (Option<Div>, Vec<Button>) {
        // Luma's own has no version, and is Luma's to update.
        let Some((part, version)) = part.and_then(|part| Some((part, part.version.as_ref()?)))
        else {
            return (None, Vec::new());
        };
        let is_old = part.is_outdated();
        let install = Button::new(
            "install-ReShade",
            l(if is_old { "Update" } else { "Reinstall" }),
        )
        .when(is_old, Button::update)
        .enabled(self.busy.is_none() && part.blocked.is_none())
        .on_click(cx.listener(|main, _, window, cx| {
            main.install(Component::ReShade, false, window, cx);
        }));
        let info = Button::icon("info-ReShade", "info", l("Info")).on_click(cx.listener(
            |main, _, window, cx| main.turn_cog(Component::ReShade, Cog::Info, window, cx),
        ));
        let paint = if is_old { t.update } else { t.add };
        (
            Some(pill(paint, version.clone())),
            vec![install, info, self.gear(Component::ReShade, cx)],
        )
    }

    fn native_state(
        &self,
        t: &Theme,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> (Option<Div>, Vec<Button>) {
        let latest = self.parasol.native_latest();
        let (version, action) = match &status.native {
            native::Status::Missing => (None, Some(l("Install").to_string())),
            native::Status::Damaged => (
                Some(pill(t.update, l("Needs repair"))),
                Some(l("Repair").into()),
            ),
            native::Status::Installed(now) => match latest.filter(|new| new != now) {
                Some(new) => (
                    Some(pill(t.update, now.clone())),
                    Some(format!("{} → {new}", l("Update"))),
                ),
                None => (Some(pill(t.add, now.clone())), None),
            },
            native::Status::Theirs(_) => (Some(pill(t.add, l("In use"))), None),
        };
        let install = action.map(|text| {
            Button::new("native-install", text)
                .update()
                .enabled(self.busy.is_none())
                .on_click(cx.listener(|main, _, window, cx| {
                    main.work(
                        lf("Installing {0}…", &[&"ReShade"]),
                        l("The native version of ReShade is installed.").into(),
                        Then::Status,
                        window,
                        cx,
                        |parasol, game| parasol.install_native(&game.sandbox),
                    );
                }))
        });
        let gear = self.gear(Component::NativeReShade, cx);
        (version, install.into_iter().chain([gear]).collect())
    }

    fn gear(&self, component: Component, cx: &mut Context<Self>) -> Button {
        let text = lf("{0} settings", &[&component.name()]);
        Button::icon("cog-ReShade", "gear", text).on_click(cx.listener(
            move |main, _, window, cx| {
                main.turn_cog(component.clone(), Cog::Settings, window, cx);
            },
        ))
    }

    /// Changes which ReShade the chosen game has. What goes with the one it has is told first.
    pub(crate) fn choose_reshade(
        &mut self,
        to: Switched,
        is_sure: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if to.which != Which::Off && self.is_guarded() {
            return self.ask_guard(Asks::Switch(to), cx);
        }
        let Some(status) = self.status.as_ref().filter(|_| self.busy.is_none()) else {
            return;
        };
        let has_more = status
            .on_windows
            .iter()
            .any(|one| *one != Component::ReShade);
        if to.which != Which::Windows && has_more && !is_sure {
            let names = status.on_windows.iter();
            let names: Vec<_> = names.map(|one| Self::cog_name(status, one)).collect();
            let text = "If you continue, Parasol will remove {0} from this game. Shader packs and \
                        presets will stay.";
            self.ask_first(lf(text, &[&names.join(", ")]), Asks::Remove(to));
            cx.notify();
            return;
        }
        self.set_launch(Waits::ReShade(to), false, window, cx);
    }

    /// What there is to set of the native ReShade: for this game, then for all it serves.
    pub(crate) fn native_settings(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let mut out = vec![
            self.profile_card(t, cx),
            self.native_shared(t, game, status, cx),
        ];
        out.extend(self.paste_switch(t, game, status, cx));
        out
    }

    /// One install serves every game of a launcher: its version, and taking it out.
    fn native_shared(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_ours = matches!(
            status.native,
            native::Status::Installed(_) | native::Status::Damaged
        );
        let state = match &status.native {
            native::Status::Theirs(at) => Some(lf(
                "Parasol did not install this native Linux version of ReShade and will leave \
                 it unchanged: {0}",
                &[&at.display()],
            )),
            native::Status::Damaged => Some(l("Some of its files are missing").into()),
            _ => None,
        };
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
        let title = lf(
            "Native ReShade shared by all games from {0}",
            &[&game.sandbox.name()],
        );
        let page = link(
            "native-page",
            Some("link"),
            l("Project page"),
            |_, _, cx| cx.open_url(PROJECT),
        );
        card(t)
            .child(titled(title, state.unwrap_or_default(), t))
            .child(self.native_versions(t, status, cx))
            .child(
                row()
                    .gap(px(18.))
                    .when(is_ours, |d| {
                        d.child(
                            Button::new("native-remove", l("Remove for all games"))
                                .paint(t.remove)
                                .enabled(self.busy.is_none())
                                .on_click(remove),
                        )
                    })
                    .child(page),
            )
    }

    /// The options that switch it the other way, for a launcher that is not to be closed.
    fn paste_switch(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if matches!(status.launch, Launch::Unclear(_)) {
            return None;
        }
        let line = to_paste(game, status.switched.as_deref()?);
        let launcher = game.launcher_name();
        let shown = match line.is_empty() {
            true => l("(empty)").to_string(),
            false => line.clone(),
        };
        let about = match status.native_on {
            true => lf(
                "Close {0} to use this switch. To turn it off while {0} is running, add this to \
                 the game launch options in the launcher:",
                &[&launcher],
            ),
            false => lf(
                "Close {0} to use this switch. To turn it on while {0} is running, add this to \
                 the game launch options in the launcher:",
                &[&launcher],
            ),
        };
        let copy = cx.listener(move |main, _, _, cx| main.copy(line.clone(), cx));
        Some(
            card(t)
                .min_w_0()
                .child(dim(t, about))
                .child(code(t, shown, cx))
                .child(row().child(Button::new("copy-switched", l("Copy")).on_click(copy))),
        )
    }

    fn profile_card(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let about = l(
            "Games with the same profile share shaders, addons and a preset. Leave this blank to \
             use a separate profile for this game.",
        );
        let keep = cx.listener(|main, _, window, cx| main.keep_profile(window, cx));
        card(t).child(titled(l("Profile name"), about, t)).child(
            row()
                .child(div().flex_1().child(self.profile.clone()))
                .child(
                    Button::new("keep-profile", l("Save"))
                        .enabled(self.busy.is_none())
                        .on_click(keep),
                ),
        )
    }
}
