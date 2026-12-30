//! Shader packs and presets.

use crate::lang::{l, lf};
use crate::mods::entry;
use crate::page::{group, row, wrapping};
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, Switch, card, dim};
use gpui::{Context, Div, ParentElement, Styled, Window, div, prelude::FluentBuilder, px};
use parasol_core::parasol::{PackState, Status};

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

    /// What a tab shows for a Windows game until ReShade is there.
    pub(crate) fn needs_reshade(&self, t: &Theme) -> Div {
        card(t).child(dim(
            t,
            l("ReShade isn't installed in this game yet. Install it under Components first."),
        ))
    }

    pub(crate) fn shaders(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Div {
        if !status.has_reshade {
            return self.needs_reshade(t);
        }
        let idle = self.busy.is_none();
        let shown = |pack: &&PackState| self.sought(&[&pack.pack.name, &pack.pack.about], cx);
        let packs: Vec<&PackState> = status.packs.iter().filter(shown).collect();
        let any_on = status.packs.iter().any(|p| p.is_on);
        let mut groups: Vec<(&str, Vec<&PackState>)> = Vec::new();
        let on: Vec<_> = packs.iter().copied().filter(|p| p.is_on).collect();
        if !on.is_empty() {
            groups.push((l("Installed"), on));
        }
        for pack in packs.iter().copied().filter(|p| !p.is_on) {
            let category = pack.pack.category.as_str();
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
        let groups: Vec<Div> = groups
            .into_iter()
            .map(|(name, packs)| {
                let rows = packs.into_iter().map(|pack| self.pack(t, pack, cx));
                card(t).child(group(t, name.to_string())).children(rows)
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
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
            .child(dim(
                t,
                l("Each pack is downloaded once and linked into the games that use it."),
            ))
            .children(groups)
    }

    fn pack(&self, t: &Theme, state: &PackState, cx: &mut Context<Self>) -> Div {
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
        entry(t, &state.pack.name, kept, &state.pack.about)
            .children(state.pack.page().map(|page| {
                Button::new(format!("page-{}", state.pack.id), l("Open"))
                    .quiet()
                    .on_click(move |_, _, cx| cx.open_url(&page))
            }))
            .child(Switch::new(
                format!("pack-{}", state.pack.id),
                state.pack.name.clone(),
                state.is_on,
                self.busy.is_none(),
                switch,
            ))
    }

    pub(crate) fn presets(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Div {
        if !status.has_reshade {
            return self.needs_reshade(t);
        }
        let idle = self.busy.is_none();
        let add = cx.listener(|_, _, window, cx| {
            Self::pick_file(window, cx, l("Add preset"), |main, path, window, cx| {
                main.work(
                    l("Working...").into(),
                    l("The preset is added and chosen.").into(),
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
                (true, _) => l("Every effect it uses is here").to_string(),
                (_, true) => lf("Not in any known pack: {0}", &[&preset.missing.join(", ")]),
                _ => lf(
                    "Lacks {0}. Found in {1}",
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
                        Button::new(("get", nth), l("Add those packs"))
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
                        "A preset is a file with the effects someone chose and how they set them. \
                       Add one, or make your own in ReShade's menu in the game, on Home.",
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
