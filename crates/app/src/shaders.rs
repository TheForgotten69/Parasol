//! Shader packs and presets.

use crate::lang::{l, lf};
use crate::mods::{entry, listed};
use crate::page::{group, row, wrapping};
use crate::panel::Section;
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, Switch, card, dim};
use gpui::{Context, Div, ParentElement, Styled, Window, div, prelude::FluentBuilder, px};
use parasol_core::games::{Game, Kind};
use parasol_core::install::Component;
use parasol_core::parasol::{PackState, Status};
use std::sync::Arc;

impl Main {
    pub(crate) fn sought(&self, texts: &[&str], cx: &Context<Self>) -> bool {
        let text = self.find.read(cx).text(cx).to_lowercase();
        let holds = |one: &&str| one.to_lowercase().contains(text.trim());
        texts.iter().any(holds)
    }

    pub(crate) fn update_packs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.work(
            l("Working...").into(),
            l("All up to date").into(),
            Then::Status,
            window,
            cx,
            |parasol, game| parasol.update_packs(&game.sandbox).map(|_| ()),
        );
    }

    /// What a tab shows of a game until ReShade is there.
    fn needs_reshade(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let is_windows = |game: &Arc<Game>| game.kind == Kind::Windows;
        let is_windows = self.chosen.as_ref().is_some_and(is_windows);
        let text = match is_windows {
            true => l("Install ReShade"),
            false => l("Components"),
        };
        let install = cx.listener(move |main, _, window, cx| match is_windows {
            true => main.install(Component::ReShade, false, window, cx),
            // The native one serves every game, and is told of there.
            false => main.open_section(Some(Section::Components), window, cx),
        });
        card(t).child(
            row()
                .child(div().flex_1().min_w_0().child(dim(
                    t,
                    l("This requires ReShade, which is not installed for this game yet."),
                )))
                .child(
                    Button::new("needs-reshade", text)
                        .primary()
                        .enabled(self.busy.is_none())
                        .on_click(install),
                ),
        )
    }

    /// The tags there are, the most used first; one at a time leaves only those that have it.
    pub(crate) fn tag_filter<'a>(
        &self,
        tags: impl Iterator<Item = &'a [&'static str]>,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut all: Vec<(&'static str, usize)> = Vec::new();
        for one in tags.flatten() {
            match all.iter_mut().find(|(name, _)| name == one) {
                Some((_, number)) => *number += 1,
                None => all.push((one, 1)),
            }
        }
        all.sort_by_key(|(_, number)| std::cmp::Reverse(*number));
        let chips = all.into_iter().map(|(name, number)| {
            let is_on = self.tag == Some(name);
            Button::new(format!("tag-{name}"), l(name))
                .sized(26., 12.)
                .light()
                .count(number)
                .chosen(is_on)
                .on_click(cx.listener(move |main, _, _, cx| {
                    main.tag = (!is_on).then_some(name);
                    cx.notify();
                }))
        });
        let chips: Vec<_> = chips.collect();
        wrapping().gap(px(6.)).children(chips)
    }

    pub(crate) fn has_tag(&self, tags: &[&'static str]) -> bool {
        self.tag.is_none_or(|one| tags.contains(&one))
    }

    pub(crate) fn shaders(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Div {
        // They can be looked through all the same.
        let needs = (!status.has_reshade).then(|| self.needs_reshade(t, cx));
        let idle = self.busy.is_none() && status.has_reshade;
        let shown = |pack: &&PackState| {
            self.has_tag(&pack.tags) && self.sought(&[&pack.pack.name, &pack.pack.about], cx)
        };
        let packs: Vec<&PackState> = status.packs.iter().filter(shown).collect();
        let any_on = status.packs.iter().any(|p| p.is_on);
        let mut groups: Vec<(&str, Vec<&PackState>)> = Vec::new();
        let on: Vec<_> = packs.iter().copied().filter(|p| p.is_on).collect();
        if !on.is_empty() {
            groups.push((l("Installed"), on));
        }
        for pack in packs.iter().copied().filter(|p| !p.is_on) {
            let category = match pack.pack.category.as_str() {
                "" => l("More packs"),
                category => category,
            };
            match groups.iter_mut().find(|(name, _)| *name == category) {
                Some((_, packs)) => packs.push(pack),
                None => groups.push((category, vec![pack])),
            }
        }
        let update = cx.listener(|main, _, window, cx| main.update_packs(window, cx));
        let keep = cx.listener(|main, _, window, cx| {
            main.work(
                l("Working...").into(),
                l("New games will start with these packs.").into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.keep_packs_as_default(game),
            );
        });
        let tags = self.tag_filter(status.packs.iter().map(|one| one.tags.as_slice()), cx);
        let groups: Vec<Div> = groups
            .into_iter()
            .map(|(name, packs)| {
                let rows = packs.into_iter().map(|pack| self.pack(t, pack, idle, cx));
                card(t).child(group(t, name.to_string())).children(rows)
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(needs)
            .child(
                row()
                    .child(div().flex_1().child(self.find.clone()))
                    .child(
                        Button::new("update-packs", l("Update"))
                            .enabled(idle)
                            .on_click(update),
                    )
                    .child(
                        Button::new("default-packs", l("Use for new games"))
                            .enabled(idle && any_on)
                            .on_click(keep),
                    ),
            )
            .child(tags)
            .child(dim(
                t,
                l("Each pack is downloaded once and linked into the games that use it."),
            ))
            .children(groups)
    }

    fn pack(&self, t: &Theme, state: &PackState, idle: bool, cx: &mut Context<Self>) -> Div {
        let (id, name) = (state.pack.id.clone(), state.pack.name.clone());
        let on = !state.is_on;
        let kept = (state.is_kept && !state.is_on).then(|| l("Downloaded").to_string());
        let switch = cx.listener(move |main, _, window, cx| {
            let ids = vec![id.clone()];
            main.work(
                match on {
                    true => lf("Adding {0}...", &[&name]),
                    false => lf("Uninstalling {0}…", &[&name]),
                },
                match on {
                    true => lf("{0} is installed", &[&name]),
                    false => lf("{0} removed", &[&name]),
                },
                Then::Status,
                window,
                cx,
                move |parasol, game| parasol.set_packs(game, &ids, on),
            );
        });
        let about = (state.pack.name.as_str(), state.pack.about.as_str());
        let page = state.pack.page();
        listed(t, &state.pack.id, about, kept, &state.tags, page).child(Switch::new(
            format!("pack-{}", state.pack.id),
            state.pack.name.clone(),
            state.is_on,
            idle,
            switch,
        ))
    }

    pub(crate) fn presets(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Div {
        if !status.has_reshade {
            return self.needs_reshade(t, cx);
        }
        let idle = self.busy.is_none();
        let add = cx.listener(|_, _, window, cx| {
            Self::pick_file(window, cx, l("Add preset"), |main, path, window, cx| {
                main.work(
                    l("Working...").into(),
                    l("The preset has been added and selected.").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.add_preset(game, &path),
                );
            });
        });
        let rows = status.presets.iter().enumerate().map(|(nth, preset)| {
            let (file, packs) = (preset.file.clone(), preset.packs.clone());
            let names: Vec<_> = status
                .packs
                .iter()
                .filter(|p| packs.contains(&p.pack.id))
                .map(|p| p.pack.name.clone())
                .collect();
            let about = match (preset.missing.is_empty(), names.is_empty()) {
                (true, _) => l("All effects used by this preset are available").to_string(),
                (_, true) => lf("Not in any known pack: {0}", &[&preset.missing.join(", ")]),
                _ => lf(
                    "Missing {0}. Found in {1}",
                    &[&preset.missing.join(", "), &names.join(", ")],
                ),
            };
            let get = cx.listener(move |main, _, window, cx| {
                let packs = packs.clone();
                main.work(
                    l("Working...").into(),
                    l("Saved.").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.set_packs(game, &packs, true),
                );
            });
            let choose = cx.listener(move |main, _, window, cx| {
                let file = file.clone();
                main.work(
                    l("Working...").into(),
                    l("Saved.").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.choose_preset(game, &file),
                );
            });
            let chosen = preset.is_chosen.then(|| l("Chosen").to_string());
            entry(t, &preset.file, chosen, &about)
                .when(!preset.packs.is_empty(), |d| {
                    d.child(
                        Button::new(("get", nth), l("Add these packs"))
                            .primary()
                            .enabled(idle)
                            .on_click(get),
                    )
                })
                .when(!preset.is_chosen, |d| {
                    d.child(
                        Button::new(("choose", nth), l("Choose"))
                            .enabled(idle)
                            .on_click(choose),
                    )
                })
        });
        card(t)
            .children(rows)
            .when(status.presets.is_empty(), |d| {
                d.child(dim(
                    t,
                    l(
                        "A preset is a file that saves a selection of effects and their settings. \
                         Add a preset or create one on the Home tab of the in-game ReShade menu.",
                    ),
                ))
            })
            .child(
                wrapping().child(
                    Button::new("add-preset", l("Add preset"))
                        .enabled(idle)
                        .on_click(add),
                ),
            )
    }
}
