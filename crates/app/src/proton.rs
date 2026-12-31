//! The Proton or Wine a Windows game runs with: which one, what it can be told, and what it is told now.

use crate::extras::titled;
use crate::lang::{l, l_of, lf};
use crate::page::{group, row, wrapping};
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, Switch, card, dim, link, pill};
use gpui::{
    Context, Div, FontWeight, ParentElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use parasol_core::games::proton::{From, Setting, Told, Tool};
use parasol_core::games::{Game, Launcher};
use parasol_core::install::launch;
use std::sync::Arc;

fn from(from: From) -> &'static str {
    match from {
        From::Launch => l("in the launch options"),
        From::Game => l("in the Proton config.ini file for this game"),
        From::Games => l("in the Proton config.ini file for all games"),
        From::Build => l("in user_settings.py for all games using this version of Proton"),
    }
}

impl Main {
    /// Reads what the Proton of the chosen game is told, and what its makers say of it.
    pub(crate) fn read_proton(&mut self, game: &Arc<Game>, cx: &mut Context<Self>) {
        self.ask(game, cx, |parasol, game| {
            let told = parasol.proton(game);
            move |main, _| match told {
                Ok(told) => main.proton = told,
                Err(problem) => main.tell(problem.to_string(), true),
            }
        });
    }

    pub(crate) fn proton(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let Some(told) = &self.proton else {
            let text = l(
                "Still loading, or the launcher has no Proton version selected for this \
                          game yet.",
            );
            return card(t).child(dim(t, text));
        };
        let shown = |one: &&Setting| self.sought(&[&one.said.name, &one.said.about], cx);
        let is_set = |one: &&Setting| one.value.is_some();
        let set: Vec<_> = told.settings.iter().filter(is_set).filter(shown).collect();
        let mut groups: Vec<(String, Vec<&Setting>)> = Vec::new();
        if !set.is_empty() {
            groups.push((l("Variables with values").into(), set));
        }
        let others = told.settings.iter().filter(|one| !is_set(one));
        for one in others.filter(shown) {
            let name = l_of(&one.said.group);
            match groups.iter_mut().find(|(known, _)| *known == name) {
                Some((_, all)) => all.push(one),
                None => groups.push((name, vec![one])),
            }
        }
        let groups = groups.into_iter().map(|(name, all)| {
            let lines = all.into_iter().map(|one| self.variable(t, one, cx));
            let lines: Vec<_> = lines.collect();
            card(t).gap(px(16.)).child(group(t, name)).children(lines)
        });
        let groups: Vec<_> = groups.collect();
        let is_empty = groups.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.proton_head(t, told, cx))
            .child(self.find.clone())
            .children(groups)
            .when(is_empty, |d| d.child(dim(t, l("Nothing matches."))))
    }

    /// Opens it on the chosen game, or where to get it while it is not installed.
    pub(crate) fn open_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        if !self.parasol.has_tool(tool) {
            return cx.open_url(&tool.page());
        }
        let Some(game) = self.chosen.clone() else {
            return;
        };
        if let Err(problem) = self.parasol.open_tool(tool, &game) {
            self.tell(problem.to_string(), true);
            cx.notify();
        }
    }

    fn proton_head(&self, t: &Theme, told: &Told, cx: &mut Context<Self>) -> Div {
        let version = told.proton.version.clone();
        let about = match (told.proton.is_proton, told.is_read) {
            (false, _) => l(
                "Wine is running without the Proton script. These are the variables that Wine and \
                 the game renderer use.",
            ),
            (_, true) => l(
                "Available settings for this version of Proton, as described by its developers. \
                 Changes go in the game launch options and override all other settings.",
            ),
            (_, false) => l(
                "Parasol could not read the README for this version. The list below shows the \
                 variables found in the scripts, with descriptions by Parasol.",
            ),
        };
        let tools = [
            (
                Tool::Plus,
                l("Installs other versions of Proton and selects one for a game."),
            ),
            (
                Tool::Tricks,
                l("Installs Windows components and fonts in the Wine folder for this game."),
            ),
        ];
        // Protontricks knows Steam's games only.
        let is_steams = |game: &Arc<Game>| game.steam_app().is_some();
        let is_steams = self.chosen.as_ref().is_some_and(is_steams);
        let tools = tools
            .into_iter()
            .filter(|(tool, _)| *tool != Tool::Tricks || is_steams);
        let tools = tools.map(|(tool, about)| {
            let has = self.parasol.has_tool(tool);
            let open = cx.listener(move |main, _, _, cx| main.open_tool(tool, cx));
            let text = if has { "Open {0}" } else { "Get {0}" };
            row()
                .child(Button::new(tool.name(), lf(text, &[&tool.name()])).on_click(open))
                .child(dim(t, about))
        });
        let tools: Vec<_> = tools.collect();
        let page = told.proton.page().map(|page| {
            link("proton-page", Some("link"), l("Developer page"), {
                move |_, _, cx| cx.open_url(&page)
            })
        });
        let name = lf("Runs with {0}", &[&told.proton.name]);
        card(t)
            .gap(px(14.))
            .child(
                row()
                    .child(div().flex_1().min_w_0().child(titled(name, about, t)))
                    .children(version.map(|version| pill(t.add, version))),
            )
            .children(tools)
            .children(page)
    }

    /// One variable: what it does, what it may be, what it is, and where that is set.
    fn variable(&self, t: &Theme, one: &Setting, cx: &mut Context<Self>) -> Div {
        let idle = self.busy.is_none();
        let name = one.said.name.clone();
        let is_kept = launch::is_kept(&name);
        let mut notes = Vec::new();
        if let Some((value, at)) = &one.value {
            let is_own = |game: &Arc<Game>| matches!(game.launcher, Launcher::Own(_));
            let at = match at {
                From::Launch if self.chosen.as_ref().is_some_and(is_own) => l("set in Parasol"),
                at => from(*at),
            };
            let text = format!("{value}, {at}");
            notes.push(dim(t, text).text_color(t.good));
        }
        if let Some(values) = &one.said.values {
            notes.push(dim(
                t,
                match values.strip_prefix("such as ") {
                    Some(example) => lf("For example: {0}", &[&example]),
                    None => lf("Takes: {0}", &[values]),
                },
            ));
        }
        if let Some(usual) = one.said.usual.as_ref().filter(|_| one.value.is_none()) {
            notes.push(dim(t, lf("When not set: {0}", &[usual])));
        }
        if !one.is_known {
            let text = l(
                "Neither the developers nor the scripts for this version of Proton \
                          mention it.",
            );
            notes.push(dim(t, text).text_color(t.warn));
        }
        let about = match (one.said.about.as_str(), is_kept) {
            (_, true) => l(
                "Parasol sets this based on what you install or choose and keeps your own \
                   entries.",
            )
            .to_string(),
            ("", _) if one.is_known => l("The developers do not describe it.").to_string(),
            (about, _) => l_of(about),
        };
        let is_edited = self.edited.as_ref() == Some(&name);
        let turn = one.is_switch().then(|| {
            let (name, to) = (name.clone(), one.turned());
            let turn = cx.listener(move |main, _, window, cx| {
                main.set_variable(name.clone(), to.map(String::from), window, cx);
            });
            Switch::new(
                gpui::SharedString::from(format!("switch-{}", one.said.name)),
                one.said.name.clone(),
                one.is_on(),
                idle,
                turn,
            )
        });
        // Where the makers give no list of values, one may be more than on and off.
        let has_value = !one.is_switch() || one.said.values.is_none();
        let edit = has_value.then(|| {
            let (name, now) = (name.clone(), one.value.clone());
            let text = if one.value.is_some() {
                "Change..."
            } else {
                "Set..."
            };
            Button::new(format!("edit-{}", one.said.name), l(text))
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    let now = now.as_ref().map_or("", |(value, _)| value.as_str());
                    main.fields
                        .value
                        .update(cx, |field, cx| field.set(now, window, cx));
                    main.edited = Some(name.clone());
                    cx.notify();
                }))
        });
        let is_ours = matches!(one.value, Some((_, From::Launch)));
        let away = (is_ours && !one.is_switch()).then(|| {
            let name = name.clone();
            let text = lf("Remove {0}", &[&name]);
            Button::icon(format!("away-{name}"), "close", text)
                .paint(t.remove)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.set_variable(name.clone(), None, window, cx);
                }))
        });
        let field = is_edited.then(|| {
            let save = cx.listener(|main, _, window, cx| main.keep_variable(window, cx));
            let back = cx.listener(|main, _, _, cx| {
                main.edited = None;
                cx.notify();
            });
            row()
                .child(div().flex_1().child(self.fields.value.clone()))
                .child(
                    Button::new("save-variable", l("Save"))
                        .primary()
                        .enabled(idle)
                        .on_click(save),
                )
                .child(Button::new("leave-variable", l("Cancel")).on_click(back))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                row()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(name.clone()))
                            .when(!about.is_empty(), |d| d.child(dim(t, about)))
                            .child(wrapping().gap(px(14.)).children(notes)),
                    )
                    .when(!is_kept, |d| d.children(edit).children(away).children(turn)),
            )
            .children(field)
    }

    pub(crate) fn keep_variable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy(cx) {
            return;
        }
        let Some(name) = self.edited.take() else {
            return;
        };
        let value = self.fields.value.read(cx).text(cx).trim().to_string();
        let value = Some(value).filter(|value| !value.is_empty());
        self.set_variable(name, value, window, cx);
    }

    fn set_variable(
        &mut self,
        name: String,
        value: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edited = None;
        self.work(
            l("Working...").into(),
            l("Saved.").into(),
            Then::Status,
            window,
            cx,
            move |parasol, game| parasol.set_variable(game, &name, value.as_deref()),
        );
    }
}
