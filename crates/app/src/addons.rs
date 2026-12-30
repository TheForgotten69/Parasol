use crate::mods::entry;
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
            Self::pick_file(window, cx, "Add add-on", |main, path, window, cx| {
                main.work(
                    "Adding the add-on…".into(),
                    "The add-on is installed.".into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.add_addon(game, &path),
                );
            });
        });
        let shown = |addon: &&AddonState| self.sought(&[&addon.name, &addon.about], cx);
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
            (!rows.is_empty()).then(|| card(t).child(group(t, name)).children(rows))
        };
        let (on, off) = (list("In this game", on), list("To add", off));
        let about = match (is_windows, status.has_reshade) {
            (true, true) => "For the Windows ReShade. Linux add-ons do not load in this game.",
            (true, false) => "Adding one installs ReShade too.",
            (false, _) => {
                "Built for Linux, for the native ReShade. Windows add-ons such as RenoDX do not \
                 load in it, so they are not listed."
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                row().child(div().flex_1().child(self.find.clone())).child(
                    Button::new("add-addon", "Add a file…")
                        .enabled(idle)
                        .on_click(add),
                ),
            )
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
                let (file, said) = (file.clone(), file.clone());
                let state = if on { "on" } else { "off" };
                main.work(
                    "Changing this game's add-ons…".into(),
                    format!("{said} is {state} for this game only."),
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
                .child(group(t, "Yours, shared by every native game"))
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
        let row = entry(t, &addon.name, addon.version.clone(), &addon.about).children(
            addon.page.clone().map(|page| {
                Button::new(format!("page-{id}"), "Page")
                    .quiet()
                    .on_click(move |_, _, cx| cx.open_url(&page))
            }),
        );
        match addon.version.is_some() {
            true => row
                .when(addon.update.is_some(), |d| {
                    d.child(
                        Button::new(format!("update-{id}"), "Update")
                            .enabled(idle)
                            .on_click(install),
                    )
                })
                .child(
                    Button::new(format!("remove-{id}"), "Remove")
                        .enabled(idle)
                        .on_click(remove),
                ),
            false => row.child(
                Button::new(format!("install-{id}"), "Add")
                    .enabled(idle)
                    .on_click(install),
            ),
        }
    }
}
