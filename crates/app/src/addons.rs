use crate::lang::l;
use crate::mods::listed;
use crate::page::{group, row};
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, Switch, card, dim};
use gpui::{Context, Div, ParentElement, Styled, div, prelude::FluentBuilder, px};
use parasol_core::games::{Game, Kind};
use parasol_core::parasol::{AddonState, Status};

impl Main {
    pub(crate) fn addons(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.busy.is_none();
        let is_windows = game.kind == Kind::Windows;
        let add = cx.listener(|_, _, window, cx| {
            Self::pick_file(window, cx, l("Add"), |main, path, window, cx| {
                main.work(
                    l("Working...").into(),
                    l("Addon Installed").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.add_addon(game, &path),
                );
            });
        });
        let tags = self.tag_filter(status.addons.iter().map(|one| one.tags.as_slice()), cx);
        let shown = |addon: &&AddonState| {
            self.has_tag(&addon.tags) && self.sought(&[&addon.name, &addon.about], cx)
        };
        let (on, off): (Vec<_>, Vec<_>) = status
            .addons
            .iter()
            .filter(shown)
            .partition(|addon| addon.version.is_some());
        let mut list = |name: &'static str, addons: Vec<&AddonState>| {
            let rows: Vec<Div> = addons
                .into_iter()
                .map(|addon| self.addon(t, addon, cx))
                .collect();
            (!rows.is_empty()).then(|| card(t).child(group(t, l(name))).children(rows))
        };
        let (on, off) = (list("Installed", on), list("Not installed", off));
        let about = match (is_windows && !status.native_on, status.has_reshade) {
            (true, true) => l(
                "For the Windows version of ReShade. Linux addons do not load in \
                               this game.",
            ),
            (true, false) => l("Adding one also installs ReShade."),
            (false, _) => l(
                "Built for the native Linux version of ReShade. Windows addons such as RenoDX \
                 cannot load in it, so they are not listed.",
            ),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(self.needs_reshade(t, status, cx))
            .child(
                row().child(div().flex_1().child(self.find.clone())).child(
                    Button::new("add-addon", l("Choose..."))
                        .enabled(idle)
                        .on_click(add),
                ),
            )
            .child(tags)
            .child(dim(t, about))
            .children(self.shared_addons(t, status, cx))
            .children(on)
            .children(off)
    }

    fn shared_addons(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Option<Div> {
        if status.shared_addons.is_empty() {
            return None;
        }
        let rows = status.shared_addons.iter().map(|addon| {
            let (file, on) = (addon.file.clone(), !addon.is_on);
            let switch = cx.listener(move |main, _, window, cx| {
                let file = file.clone();
                main.work(
                    l("Working...").into(),
                    l("Saved.").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.switch_shared_addon(game, &file, on),
                );
            });
            row()
                .child(div().flex_1().min_w_0().child(addon.file.clone()))
                .child(Switch::new(
                    format!("shared-{}", addon.file),
                    addon.file.clone(),
                    addon.is_on,
                    self.busy.is_none(),
                    switch,
                ))
        });
        Some(
            card(t)
                .child(group(t, l("Yours, shared by all native games")))
                .children(rows),
        )
    }

    fn addon(&self, t: &Theme, addon: &AddonState, cx: &mut Context<Self>) -> Div {
        let idle = self.busy.is_none();
        let id = String::from(addon.component.clone());
        let install = {
            let component = addon.component.clone();
            cx.listener(move |main, _, window, cx| {
                main.install(component.clone(), false, window, cx);
            })
        };
        let component = addon.component.clone();
        let remove = cx.listener(move |main, _, window, cx| {
            main.remove(component.clone(), window, cx);
        });
        let about = (addon.name.as_str(), addon.about.as_str());
        let (version, page) = (addon.version.clone(), addon.page.clone());
        let row = listed(t, &id, about, version, &addon.tags, page);
        match addon.version.is_some() {
            true => row
                .when(addon.is_listed, |d| {
                    let button = match &addon.update {
                        Some(new) => {
                            Button::new(format!("update-{id}"), format!("{} → {new}", l("Update")))
                                .update()
                        }
                        None => Button::new(format!("update-{id}"), l("Reinstall")),
                    };
                    d.child(button.enabled(idle).on_click(install))
                })
                .child(
                    Button::new(format!("remove-{id}"), l("Remove"))
                        .enabled(idle)
                        .on_click(remove),
                ),
            false => row.child(
                Button::new(format!("install-{id}"), l("Add"))
                    .enabled(idle)
                    .on_click(install),
            ),
        }
    }
}
