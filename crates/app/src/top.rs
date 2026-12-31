//! The bars above and below: what Parasol is doing, and what is out of date.

use crate::assets::logo;
use crate::lang::{l, l_of, lf};
use crate::menus::Menu;
use crate::panel::Section;
use crate::theme::{Theme, corner, text};
use crate::view::{CHECK_EVERY, Main, Then};
use crate::widgets::{Button, icon, menu_item, pill, tooltip};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, img, prelude::FluentBuilder, px,
};
use parasol_core::update;

pub const TOP: f32 = 58.;
pub const BOTTOM: f32 = 32.;
const HOME: &str = "https://github.com/TheForgotten69/Parasol";

fn ago(minutes: u64) -> String {
    match minutes {
        0 => l("just now").into(),
        1..60 => lf("{0}m ago", &[&minutes]),
        60..1440 => lf("{0}h {1}m ago", &[&(minutes / 60), &(minutes % 60)]),
        _ => lf("{0}d {1}h ago", &[&(minutes / 1440), &(minutes / 60 % 24)]),
    }
}

impl Main {
    /// `width` wide. What is told below too, or by its icon, gives way to the buttons.
    pub(crate) fn top(&self, t: &Theme, width: f32, cx: &mut Context<Self>) -> Div {
        const ROOMY: f32 = 1400.;
        const TIGHT: f32 = 1240.;
        let idle = self.busy.is_none();
        let small = || div().text_size(text::SMALL).text_color(t.dim);
        let old: Vec<&str> = self
            .games
            .iter()
            .filter(|game| self.outdated.iter().any(|one| one.game == game.id))
            .map(|game| game.name.as_str())
            .collect();
        let number = old.len();
        let checked = self
            .checked
            .filter(|_| width >= ROOMY)
            .map(|at| lf("Checked {0}", &[&ago(at.elapsed().as_secs() / 60)]));
        let (mark, told, why) = match self.unread.is_empty() {
            true => (icon("check", t.dots[1], 13.), l("All up to date"), None),
            false => {
                let text = "Parasol could not check for all updates.\n{0}";
                let told: Vec<_> = self.unread.iter().map(|one| l_of(one)).collect();
                let why = lf(text, &[&told.join("\n")]);
                let mark = icon("warning", t.warn, 13.);
                (mark, l("Update check incomplete"), Some(why))
            }
        };
        let state = match (self.checked, number) {
            (None, 0) => None,
            (Some(_), 0) => Some(
                div()
                    .id("state")
                    .when_some(why, |d, why| d.tooltip(tooltip(why)))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(35.))
                    .px(px(16.))
                    .rounded(corner::CONTROL)
                    .bg(t.card)
                    .border_1()
                    .border_color(t.plain.line)
                    .text_size(text::LABEL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.dim)
                    .child(mark)
                    .children((width >= TIGHT).then_some(told))
                    .into_any_element(),
            ),
            _ => Some(
                Button::new("update-all", l("Update All"))
                    .count(number)
                    .tip(lf("Updates for:\n{0}", &[&old.join("\n")]))
                    .sized(35., text::LABEL)
                    .update()
                    .enabled(idle)
                    .on_click(cx.listener(|main, _, window, cx| {
                        let (games, outdated) = (main.games.clone(), main.outdated.clone());
                        main.work(
                            l("Working...").into(),
                            l("All up to date").into(),
                            Then::Games,
                            window,
                            cx,
                            move |parasol, _| parasol.update_all(&games, &outdated),
                        );
                    }))
                    .into_any_element(),
            ),
        };
        let brand = div()
            .id("brand")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .when(width >= TIGHT, |d| d.w(px(206.)))
            .cursor_pointer()
            .on_click(cx.listener(|main, _, window, cx| main.open_section(None, window, cx)))
            .child(img(logo()).flex_none().size(px(32.)))
            .child(
                div()
                    .child(
                        div()
                            .text_size(text::HEADING)
                            .line_height(px(20.))
                            .font_weight(FontWeight::BOLD)
                            .child("Parasol"),
                    )
                    .children((width >= TIGHT).then(|| {
                        small()
                            .text_size(text::CAPTION)
                            .line_height(px(14.))
                            .child(l("ReShade for every game"))
                    })),
            );
        let mods = Button::new("mods", l("Available Mods"))
            .in_bar()
            .chosen(self.open == Some(Section::Mods))
            .on_click(cx.listener(|main, _, window, cx| {
                main.open_section(Some(Section::Mods), window, cx);
            }));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(if width >= TIGHT { 8. } else { 6. }))
            .h(px(TOP))
            .px(px(if width >= TIGHT { 20. } else { 12. }))
            .bg(t.side)
            .border_b_1()
            .border_color(t.line)
            .child(brand)
            .child(mods)
            .child(self.tools(t, cx))
            .child(div().flex_1())
            .children(checked.map(|text| small().child(text)))
            .child(
                Button::icon(
                    "refresh",
                    "refresh",
                    l("Check for updates and rescan your games."),
                )
                .in_bar()
                .tip(format!(
                    "{}\nF5",
                    l("Check for updates and rescan your games.")
                ))
                .enabled(idle)
                .on_click(cx.listener(|main, _, window, cx| main.refresh(window, cx))),
            )
            .children(state)
            .child(self.layout_switch(t, width >= TIGHT, cx))
            .child(self.help(t, cx))
            .child(
                Button::icon("settings", "gear", l("Settings"))
                    .in_bar()
                    .tip(format!("{}\nCtrl+,", l("Settings")))
                    .chosen(self.open == Some(Section::Settings))
                    .on_click(cx.listener(|main, _, window, cx| main.turn_settings(window, cx))),
            )
    }

    fn tools(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let button = Button::new("tools", l("Shaders & Add-ons"))
            .in_bar()
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::Tools, cx)));
        let lines = |cx: &mut Context<Self>| {
            let open = |text, section, cx: &mut Context<Self>| {
                let open = cx.listener(move |main, _, window, cx| {
                    main.open_section(Some(section), window, cx);
                });
                menu_item(t, text, false, open).into_any_element()
            };
            let update = cx.listener(|main, _, window, cx| {
                main.menu = None;
                main.update_packs(window, cx);
            });
            vec![
                open(l("Shaders"), Section::Shaders, cx),
                open(l("Add-ons"), Section::Addons, cx),
                open(l("Presets"), Section::Presets, cx),
                menu_item(t, l("Update every shader pack"), false, update).into_any_element(),
            ]
        };
        self.with_menu(t, Menu::Tools, false, button, lines, cx)
    }

    fn help(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let button = Button::new("help", l("Help"))
            .in_bar()
            .ending("down")
            .on_click(cx.listener(|main, _, _, cx| main.toggle_menu(Menu::Help, cx)));
        let pages = [
            ("Guide", format!("{HOME}#readme")),
            ("ReShade", "https://reshade.me".into()),
            (
                "RenoDX Wiki",
                "https://github.com/clshortfuse/renodx/wiki".into(),
            ),
            (
                "Luma Wiki",
                "https://github.com/Filoppi/Luma-Framework/wiki".into(),
            ),
            (
                "OptiScaler wiki",
                "https://github.com/optiscaler/OptiScaler/wiki".into(),
            ),
            ("Parasol on GitHub", HOME.into()),
        ];
        let lines = |cx: &mut Context<Self>| {
            let line = |(name, url): (&'static str, String)| {
                let open = cx.listener(move |main, _, _, cx| {
                    main.menu = None;
                    cx.open_url(&url);
                    cx.notify();
                });
                menu_item(t, l(name), false, open).into_any_element()
            };
            pages.map(line).into()
        };
        self.with_menu(t, Menu::Help, true, button, lines, cx)
    }

    pub(crate) fn bottom(&self, t: &Theme) -> Div {
        let ink = t.dim.opacity(0.6);
        let checked = self.checked.map(|at| {
            let gone = at.elapsed();
            let left = CHECK_EVERY.saturating_sub(gone).as_secs() / 60;
            let last = ago(gone.as_secs() / 60);
            let last = lf("Last checked: {0}", &[&last]);
            if self.options.checks_less {
                return last;
            }
            let next = l("Next check in");
            format!("{last}  ·  {next} {}h {:02}m", left / 60, left % 60)
        });
        let releases = div()
            .id("releases")
            .cursor_pointer()
            .hover(|s| s.text_color(t.link))
            .on_click(|_, _, cx| cx.open_url(&format!("{HOME}/releases")))
            .child(l("Patch Notes"));
        let guard = self.chosen.as_ref().map(|game| game.anticheat.join(", "));
        let guard = guard.filter(|names| !names.is_empty() && self.open != Some(Section::Settings));
        let share = if guard.is_some() { 1. } else { 0.75 };
        // RHI's words start with a sign that is drawn here instead.
        let warning = match guard {
            Some(names) => lf(
                "⚠ This game comes with {0}. Mods can get you banned if you play online.",
                &[&names],
            ),
            None => l(
                "⚠ Mods can trigger anti-cheat and get you banned. Remove them before you play \
                 online.",
            )
            .into(),
        };
        let warning = warning
            .trim_start_matches(['⚠', '\u{fe0f}', ' '])
            .to_string();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .h(px(BOTTOM))
            .px(px(20.))
            .bg(t.side)
            .border_t_1()
            .border_color(t.line)
            .text_size(text::SMALL)
            .text_color(ink)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(checked.unwrap_or_else(|| match self.is_checking {
                        true => l("Checking for updates...").into(),
                        false => String::new(),
                    })),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .text_color(t.warn.opacity(share))
                    .child(icon("warning", t.warn.opacity(share), 13.))
                    .child(div().min_w_0().truncate().child(warning)),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .gap(px(20.))
                    .child(format!("v{}", update::VERSION))
                    .child(releases),
            )
    }

    /// Drawn over a cover.
    pub(crate) fn update_mark(t: &Theme) -> Div {
        pill(t.update, l("Update"))
            .text_size(text::CAPTION)
            .px(px(7.))
            .py(px(1.))
    }
}
