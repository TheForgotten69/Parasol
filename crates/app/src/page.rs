//! The chosen game: its picture, what is in it, and a tab for each thing that can be changed.

use crate::theme::{Fonts, Theme};
use crate::view::{Main, Then};
use crate::widgets::{Button, callout, code, dim, focusable, picture, tag};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div, linear_color_stop, linear_gradient, px,
};
use parasol_core::base::pe::Arch;
use parasol_core::games::{Game, Kind, Launcher, Vulkan};
use parasol_core::install::native;
use parasol_core::parasol::{Launch, Status};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    /// The mods of a Windows game, or the native ReShade.
    #[default]
    Mods,
    Shaders,
    Addons,
    Presets,
    Dlss,
    Setup,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Mods,
        Tab::Shaders,
        Tab::Addons,
        Tab::Presets,
        Tab::Dlss,
        Tab::Setup,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Mods => "Mods",
            Tab::Shaders => "Shaders",
            Tab::Addons => "Add-ons",
            Tab::Presets => "Presets",
            Tab::Dlss => "DLSS",
            Tab::Setup => "Game",
        }
    }
}

pub fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}

pub fn wrapping() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.))
}

/// The small title above a group.
pub fn group(t: &Theme, text: impl Into<gpui::SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.dim)
        .child(text.into())
}

fn count(number: usize, one: &str, many: &str) -> String {
    match number {
        0 => "None yet".into(),
        1 => format!("1 {one}"),
        _ => format!("{number} {many}"),
    }
}

impl Main {
    pub(crate) fn page(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().id("page").flex_1().min_w_0().h_full();
        let Some(game) = self.chosen.clone() else {
            return page;
        };
        let body = div().flex().flex_col().gap(px(16.)).p(px(20.));
        let body = match &self.status {
            None => body.child(dim(t, "Reading the game…")),
            Some(status) => {
                let tabs = self.tabs(&game, status);
                let tab = match tabs.iter().any(|(tab, _)| *tab == self.tab) {
                    true => self.tab,
                    false => Tab::Mods,
                };
                let warnings = status.warnings.iter().cloned();
                body.children(self.launch(t, &game, status, cx))
                    .children(warnings.map(|text| callout(text, t.warn_ground, t.warn)))
                    .children(installed_strip(t, status, self.parasol.native_latest()))
                    .child(self.tab_row(t, tab, tabs, cx))
                    .child(match (tab, game.kind) {
                        (Tab::Mods, Kind::Windows) => self.mods(t, &game, status, cx),
                        (Tab::Mods, _) => self.native(t, &game, status, cx),
                        (Tab::Shaders, _) => self.shaders(t, status, cx),
                        (Tab::Addons, _) => self.addons(t, &game, status, cx),
                        (Tab::Presets, _) => self.presets(t, status, cx),
                        (Tab::Dlss, _) => self.dlss(t, status, cx),
                        (Tab::Setup, _) => self.setup(t, &game, cx),
                    })
            }
        };
        page.overflow_y_scroll()
            .child(self.hero(t, &game, cx))
            .child(body)
    }

    fn hero(&self, t: &Theme, game: &Game, cx: &mut Context<Self>) -> Div {
        let arch = game.arch.map(|arch| match arch {
            Arch::X86 => "32-bit",
            Arch::X64 => "64-bit",
        });
        let draws = match (game.kind, game.api, game.vulkan) {
            (Kind::Windows, Some(api), _) => api.name(),
            (Kind::Windows, None, _) => "Graphics API unknown",
            (_, _, Vulkan::Linked) => "Vulkan",
            (_, _, Vulkan::Loaded) => "Can use Vulkan",
            (_, _, Vulkan::Absent) => "No Vulkan found",
        };
        let start = cx.listener(|main, _, window, cx| {
            main.work(
                "Starting…".into(),
                "Started.".into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.start(game),
            );
        });
        let clear = gpui::Hsla { a: 0., ..t.window };
        let shade = linear_gradient(
            180.,
            linear_color_stop(clear, 0.1),
            linear_color_stop(t.window, 0.97),
        );
        // A name on an empty colour would say the title twice.
        let wide = match &game.art.hero {
            Some(_) => picture(t, game.art.hero.as_ref(), "", 0.),
            None => div().bg(crate::widgets::colour(&game.name)),
        };
        div()
            .relative()
            .h(px(250.))
            .w_full()
            .overflow_hidden()
            .child(wide.absolute().inset_0().size_full())
            .child(div().absolute().inset_0().bg(shade))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .items_end()
                    .gap(px(16.))
                    .px(px(20.))
                    .pb(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(30.))
                                    .line_height(px(36.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(game.name.clone()),
                            )
                            .child(
                                wrapping()
                                    .child(tag(t, game.source()))
                                    .children(
                                        (game.source() != game.kind_name())
                                            .then(|| tag(t, game.kind_name())),
                                    )
                                    .child(tag(t, draws))
                                    .children(arch.map(|arch| tag(t, arch))),
                            )
                            .child(
                                dim(t, game.root.display().to_string())
                                    .font_family(cx.global::<Fonts>().mono.clone())
                                    .text_size(px(11.))
                                    .truncate(),
                            ),
                    )
                    .child(
                        Button::new("launch", "Launch")
                            .primary()
                            .large()
                            .enabled(self.busy.is_none())
                            .on_click(start),
                    ),
            )
    }

    /// Each tab that has something for this game, with what it holds now.
    fn tabs(&self, game: &Game, status: &Status) -> Vec<(Tab, String)> {
        let on = status.packs.iter().filter(|p| p.is_on).count();
        let own = status.addons.iter().filter(|a| a.version.is_some()).count();
        let shared = status.shared_addons.iter().filter(|a| a.is_on).count();
        let updates = status.parts.iter().filter(|p| p.version.is_some());
        let first = match (game.kind, updates.count()) {
            (Kind::Windows, number) => count(number, "installed", "installed"),
            _ if status.native_on => "ReShade is on".into(),
            _ => "ReShade is off".into(),
        };
        let chosen = status.presets.iter().find(|p| p.is_chosen);
        let mut out = vec![
            (Tab::Mods, first),
            (Tab::Shaders, count(on, "pack", "packs")),
            (Tab::Addons, count(own + shared, "add-on", "add-ons")),
            (
                Tab::Presets,
                chosen.map_or("None chosen".into(), |p| p.file.clone()),
            ),
        ];
        if !status.dlss.is_empty() {
            let version = status.dlss[0].version.clone();
            out.push((Tab::Dlss, version.unwrap_or("Found".into())));
        }
        out.push((Tab::Setup, "What was detected".into()));
        out
    }

    fn tab_row(
        &self,
        t: &Theme,
        open: Tab,
        tabs: Vec<(Tab, String)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_native = self
            .chosen
            .as_ref()
            .is_some_and(|game| game.kind != Kind::Windows);
        let tabs = tabs.into_iter().enumerate().map(|(nth, (tab, holds))| {
            let chosen = tab == open;
            let name = match tab {
                Tab::Mods if is_native => "ReShade",
                tab => tab.name(),
            };
            let (ground, line) = match chosen {
                true => (t.chosen, t.accent),
                false => (t.card, t.line),
            };
            let hover = if chosen { t.chosen } else { t.control };
            let element = div()
                .id(("tab", nth))
                .role(Role::Tab)
                .aria_label(format!("{name}: {holds}"))
                .aria_selected(chosen);
            focusable(element, t, line)
                .flex_1()
                .min_w_0()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(9.))
                .bg(ground)
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.tab = tab;
                    main.find.update(cx, |field, cx| field.set("", window, cx));
                    cx.notify();
                }))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                .child(dim(t, holds).text_size(px(12.)).truncate())
        });
        div().flex().gap(px(8.)).children(tabs)
    }

    /// What is still to be set where the game is started, above all else: nothing works without.
    fn launch(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let copy = |text: String, cx: &mut Context<Self>| {
            Button::new("copy", "Copy")
                .on_click(cx.listener(move |main, _, _, cx| main.copy(text.clone(), cx)))
        };
        let shown = |line: &str| match line.is_empty() {
            true => "(empty)".to_string(),
            false => line.to_string(),
        };
        let banner = |title: &'static str, about: String| {
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(14.))
                .rounded(px(10.))
                .bg(t.card)
                .border_1()
                .border_color(t.accent)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(dim(t, about))
        };
        match &status.launch {
            Launch::Steam { now, wanted } if now != wanted => Some(
                banner(
                    "One step left: Steam's launch options",
                    "Without this the game does not load what is installed. Close Steam to set it \
                     from here, or paste it in the game's Properties in Steam."
                        .into(),
                )
                .child(code(t, shown(wanted), cx))
                .child(
                    row()
                        .child(
                            Button::new("apply", "Apply to Steam")
                                .primary()
                                .enabled(self.busy.is_none())
                                .on_click(cx.listener(|main, _, window, cx| {
                                    main.work(
                                        "Writing Steam's launch options…".into(),
                                        "Steam's launch options are set.".into(),
                                        Then::Status,
                                        window,
                                        cx,
                                        |parasol, game| parasol.apply_launch(game),
                                    );
                                })),
                        )
                        .child(copy(wanted.clone(), cx)),
                ),
            ),
            Launch::Variables(text) if !text.is_empty() => {
                let launcher = match game.launcher {
                    Launcher::Heroic => "Heroic",
                    Launcher::Lutris => "Lutris",
                    _ => "its launcher",
                };
                let about = match game.kind {
                    Kind::Windows => "Without them the game does not load what is installed.",
                    _ => "They switch the native ReShade on for this game.",
                };
                Some(
                    banner(
                        "Environment variables to set",
                        format!("Set these for this game in {launcher}. {about}"),
                    )
                    .child(code(t, text.clone(), cx))
                    .child(row().child(copy(text.clone(), cx))),
                )
            }
            Launch::Unclear(why) if !status.parts.iter().any(|p| p.version.is_some()) => {
                // Nothing is installed, so nothing waits on it.
                (game.executable.is_none() && game.kind == Kind::Windows)
                    .then(|| callout(why.clone(), t.warn_ground, t.warn))
            }
            Launch::Unclear(why) => Some(callout(why.clone(), t.warn_ground, t.warn)),
            _ => None,
        }
    }
}

fn installed_strip(t: &Theme, status: &Status, latest: Option<String>) -> Option<Div> {
    let mut found: Vec<(String, String, bool)> = status
        .parts
        .iter()
        .filter_map(|part| {
            let version = part.version.clone()?;
            let is_old = part.update.is_some() && !version.starts_with("snapshot");
            Some((part.component.name().to_string(), version, is_old))
        })
        .collect();
    if let Some(native::Status::Installed(version)) = &status.native {
        let is_old = latest.is_some_and(|new| new != *version);
        found.push(("Native ReShade".into(), version.clone(), is_old));
    }
    if let Some(native::Status::Theirs(_)) = &status.native {
        found.push(("Native ReShade".into(), "installed by you".into(), false));
    }
    found.extend(status.dlss.iter().filter(|d| d.is_swapped).map(|d| {
        let version = d.version.clone().unwrap_or_default();
        (d.kind.name().to_string(), version, false)
    }));
    found.extend(status.addons.iter().filter_map(|addon| {
        let version = addon.version.clone()?;
        Some((addon.name.clone(), version, false))
    }));
    if found.is_empty() {
        return None;
    }
    let chips = found.into_iter().map(|(name, version, is_old)| {
        let ink = if is_old { t.warn } else { t.good };
        row()
            .px(px(12.))
            .py(px(7.))
            .rounded(px(9.))
            .bg(t.card)
            .border_1()
            .border_color(t.line)
            .child(div().flex_none().size(px(8.)).rounded(px(4.)).bg(ink))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(name),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(ink)
                    .child(match is_old {
                        true => format!("{version}, update ready"),
                        false => version,
                    }),
            )
    });
    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(group(t, "What's installed"))
            .child(wrapping().children(chips)),
    )
}
