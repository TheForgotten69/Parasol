//! What can be put in a Windows game, and the DLSS files it has.

use crate::page::{row, wrapping};
use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, card, dim, heading};
use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, prelude::FluentBuilder, px};
use parasol_core::games::Game;
use parasol_core::install::Component;
use parasol_core::parasol::{Part, Status};

/// A line with a name, what is known of it, and its buttons on the right.
pub fn entry(t: &Theme, name: &str, version: Option<String>, about: &str) -> Div {
    row().gap(px(12.)).child(
        div()
            .flex_1()
            .min_w_0()
            .child(
                wrapping()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(name.to_string()),
                    )
                    .children(
                        version.map(|text| div().text_size(px(12.)).text_color(t.good).child(text)),
                    ),
            )
            .child(dim(t, about.to_string())),
    )
}

impl Main {
    pub(crate) fn mods(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut rows = Vec::new();
        for part in &status.parts {
            rows.push(self.part(t, part, cx));
            if part.component == Component::OptiScaler {
                rows.extend(self.options(t, status, cx));
            }
        }
        let note = |title: &'static str, text: &Option<String>| {
            let text = text.clone()?;
            Some(card(t).child(heading(t, title)).child(dim(t, text)))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                card(t)
                    .gap(px(16.))
                    .children(rows)
                    .when(game.executable.is_none(), |d| {
                        d.child(dim(
                            t,
                            "Choose the program this game starts in the Game tab.",
                        ))
                    }),
            )
            .children(note("About the RenoDX mod", &status.mod_notes))
            .children(note("Notes from RHI", &status.notes))
    }

    fn part(&self, t: &Theme, part: &Part, cx: &mut Context<Self>) -> Div {
        let idle = self.busy.is_none();
        let component = part.component.clone();
        let name = component.name().to_string();
        let version = match (&part.version, &part.update) {
            (Some(now), Some(new)) if !now.starts_with("snapshot") => {
                Some(format!("{now} → {new} is out"))
            }
            (now, _) => now.clone(),
        };
        let about = match &part.blocked {
            Some(why) if part.version.is_none() => why,
            _ => &part.about,
        };
        let install = {
            let component = component.clone();
            cx.listener(move |main, _, window, cx| {
                main.install(component.clone(), false, window, cx);
            })
        };
        let remove = cx.listener(move |main, _, window, cx| {
            main.remove(component.clone(), window, cx);
        });
        let page = part.page.clone().filter(|_| part.version.is_none());
        entry(t, &name, version, about)
            .when_some(page, |d, page| {
                d.child(
                    Button::new(format!("page-{name}"), "Open its page")
                        .on_click(move |_, _, cx| cx.open_url(&page)),
                )
            })
            .map(|d| match part.version.is_some() {
                true => d
                    .when(part.update.is_some() && part.blocked.is_none(), |d| {
                        d.child(
                            Button::new(format!("update-{name}"), "Update")
                                .enabled(idle)
                                .on_click(install),
                        )
                    })
                    .child(
                        Button::new(format!("remove-{name}"), "Remove")
                            .enabled(idle)
                            .on_click(remove),
                    ),
                false if part.page.is_some() => d,
                false => d.child(
                    Button::new(format!("install-{name}"), "Install")
                        .primary()
                        .enabled(idle && part.blocked.is_none())
                        .on_click(install),
                ),
            })
    }

    /// OptiScaler's settings, below it.
    fn options(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Vec<Div> {
        let idle = self.busy.is_none();
        let settings = status.settings.iter();
        settings
            .map(|setting| {
                let name = setting.name;
                let choices = setting.choices.iter().enumerate().map(|(nth, choice)| {
                    Button::new((name, nth), choice.name)
                        .chosen(setting.chosen == Some(nth))
                        .enabled(idle)
                        .on_click(cx.listener(move |main, _, window, cx| {
                            main.work(
                                "Writing OptiScaler's settings…".into(),
                                format!("{name} is set. The rest is in OptiScaler's own menu, on Insert."),
                                Then::Status,
                                window,
                                cx,
                                move |parasol, game| parasol.set_option(game, name, nth),
                            );
                        }))
                });
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .pl(px(14.))
                    .border_l_2()
                    .border_color(t.line)
                    .child(div().text_size(px(13.)).child(name))
                    .child(dim(t, setting.about))
                    .child(wrapping().children(choices))
            })
            .collect()
    }

    pub(crate) fn dlss(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Div {
        const MOST: usize = 6;
        let idle = self.busy.is_none();
        let rows = status.dlss.iter().map(|one| {
            let kind = one.kind;
            let component = Component::Dlss(kind);
            let now = one.version.as_deref();
            let about = match (one.is_swapped, one.versions.is_empty()) {
                (true, _) => "Swapped. The game's own is kept aside.",
                (false, true) => "The game's own. No other version fits it.",
                (false, false) => "The game's own.",
            };
            let versions = one.versions.iter().take(MOST).enumerate();
            let versions = versions.map(|(nth, download)| {
                let version = download.version.clone();
                Button::new((kind.name(), nth), version.clone())
                    .chosen(now == Some(version.as_str()))
                    .enabled(idle && now != Some(version.as_str()))
                    .on_click(cx.listener(move |main, _, window, cx| {
                        let version = version.clone();
                        main.work(
                            format!("Downloading {} {version}…", kind.name()),
                            format!("{} is now {version}.", kind.name()),
                            Then::Status,
                            window,
                            cx,
                            move |parasol, game| parasol.swap_dlss(game, kind, &version),
                        );
                    }))
            });
            let restore = cx.listener(move |main, _, window, cx| {
                main.remove(component.clone(), window, cx);
            });
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(entry(t, kind.name(), one.version.clone(), about).when(
                    one.is_swapped,
                    |d| {
                        d.child(
                            Button::new(("restore", kind as usize), "Put the game's own back")
                                .enabled(idle)
                                .on_click(restore),
                        )
                    },
                ))
                .child(wrapping().children(versions))
        });
        card(t).gap(px(18.)).children(rows).child(dim(
            t,
            "Newer files usually look better at the same setting. Online games may refuse a file \
             that is not theirs.",
        ))
    }
}
