//! What can be put in a Windows game, and the DLSS files it has.

use crate::extras::is_extra;
use crate::lang::{l, l_of, lf};
use crate::page::{group, row, wrapping};
use crate::panel::Section;
use crate::theme::{Paint, Theme};
use crate::view::{Main, Then};
use crate::widgets::{Button, Switch, callout, card, dim, heading, link, pill, segment, tag};
use gpui::{
    Context, Div, FontWeight, ParentElement, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use parasol_core::games::Game;
use parasol_core::install::Component;
use parasol_core::parasol::{AddonState, Part, Role, Status, Told};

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

/// A shader pack or an add-on: who made it is told after its name, and what it is for below.
pub fn listed(
    t: &Theme,
    id: &str,
    (name, about): (&str, &str),
    version: Option<String>,
    tags: &[&'static str],
    page: Option<String>,
) -> Div {
    let (name, by) = match name.split_once(" by ") {
        Some((name, by)) => (name, Some(format!("by {by}"))),
        None => (name, None),
    };
    let title = div()
        .font_weight(FontWeight::MEDIUM)
        .child(name.to_string());
    let version = version.map(|text| div().text_size(px(12.)).text_color(t.good).child(text));
    let small = |text| dim(t, text).text_size(px(12.));
    let page = page.map(|page| {
        let text = match page.contains("//github.com/") {
            true => "GitHub",
            false => l("Website"),
        };
        link(format!("page-{id}"), Some("link"), text, move |_, _, cx| {
            cx.open_url(&page)
        })
    });
    let tags = tags.iter().map(|one| tag(t, l(one)).py(px(0.)));
    row().gap(px(12.)).child(
        div()
            .flex_1()
            .min_w_0()
            .child(
                wrapping()
                    .child(title)
                    .children(by.map(small))
                    .children(version),
            )
            .child(dim(t, about.to_string()))
            .child(
                wrapping()
                    .mt(px(5.))
                    .gap(px(6.))
                    .children(tags)
                    .children(page),
            ),
    )
}

/// Core's words in the user's language.
fn told(told: &Told) -> String {
    let holds: Vec<&dyn std::fmt::Display> = told.holds.iter().map(|one| one as _).collect();
    lf(told.text, &holds)
}

/// `ReLimiter by RankFTW` without who made it.
fn short_name(name: &str) -> &str {
    name.split(" by ").next().unwrap_or(name)
}

fn project(component: &Component) -> Option<&'static str> {
    Some(match component {
        Component::ReShade => "https://reshade.me",
        Component::RenoDx => "https://github.com/clshortfuse/renodx/wiki/Mods",
        Component::Luma => "https://github.com/Filoppi/Luma-Framework/wiki/Mods-List",
        Component::OptiScaler => "https://github.com/optiscaler/OptiScaler/wiki/Compatibility-List",
        Component::ReFramework => "https://github.com/praydog/REFramework",
        Component::Dxvk => "https://github.com/EndlesslyFlowering/dxvk",
        Component::AsiLoader => "https://github.com/ThirteenAG/Ultimate-ASI-Loader",
        _ => return None,
    })
}

/// A card for one thing that can be installed: what it is, its version, and its buttons below.
pub fn component(
    t: &Theme,
    what: &'static str,
    name: &str,
    version: Option<Div>,
    about: impl Into<gpui::SharedString>,
) -> Div {
    component_card(t, what, name, version).child(dim(t, about))
}

fn component_card(t: &Theme, what: &'static str, name: &str, version: Option<Div>) -> Div {
    card(t).min_h(px(172.)).min_w_0().child(
        div()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        dim(t, l(what))
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(t.dim),
                    )
                    .child(
                        div()
                            .text_size(px(18.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.to_string()),
                    ),
            )
            .children(version),
    )
}

/// The buttons of a component, at the foot of its card whatever its neighbours' height.
pub fn foot() -> Div {
    row().mt_auto().pt(px(4.))
}

fn what(component: &Component) -> &'static str {
    match component {
        Component::RenoDx | Component::Luma | Component::Dxvk => "HDR mod",
        Component::AsiLoader => "Mod loader",
        Component::OptiScaler => "Upscaler",
        Component::ReFramework => "Mod framework",
        _ => "Mod",
    }
}

/// What is shown of a component in the panel, in place of its section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cog {
    Info,
    Settings,
}

/// What the card of a component shows, whether it is one of its own or an add-on.
struct Shown {
    what: &'static str,
    component: Component,
    name: String,
    about: String,
    version: Option<String>,
    /// A newer one; its button says so.
    is_old: bool,
    can_install: bool,
    page: Option<String>,
    /// The game has notes about it.
    has_notes: bool,
}

impl Main {
    /// The mods most games are given, beside their ReShade.
    pub(crate) fn components(
        &self,
        t: &Theme,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        if status.parts.is_empty() {
            return Vec::new();
        }
        let is_shown = |one: &Component| *one != Component::ReShade && !is_extra(one);
        let parts = status.parts.iter();
        let mut out: Vec<_> = parts
            .filter(|part| is_shown(&part.component))
            .map(|part| self.part(t, part, status, cx))
            .collect();
        let of = |role| status.addons.iter().filter(move |one| one.role == role);
        out.extend(of(Role::Recommended).map(|one| self.helper(t, "Recommended", one, cx)));
        let mut limiters: Vec<_> = of(Role::Limiter).collect();
        // RHI's own comes first there.
        limiters.sort_by_key(|one| !one.name.starts_with("ReLimiter"));
        out.extend(self.limiters(t, &limiters, cx));
        out
    }

    fn helper(
        &self,
        t: &Theme,
        what: &'static str,
        one: &AddonState,
        cx: &mut Context<Self>,
    ) -> Div {
        let shown = Shown {
            what,
            component: one.component.clone(),
            name: one.name.clone(),
            about: l_of(&one.about),
            version: one.version.clone(),
            is_old: one.update.is_some(),
            can_install: true,
            page: None,
            has_notes: false,
        };
        self.shown(t, shown, cx)
    }

    /// The one frame limiter there is, or which of them to install.
    fn limiters(&self, t: &Theme, all: &[&AddonState], cx: &mut Context<Self>) -> Option<Div> {
        if let Some(there) = all.iter().find(|one| one.version.is_some()) {
            return Some(self.helper(t, "Frame limiter", there, cx));
        }
        if let [only] = all {
            return Some(self.helper(t, "Frame limiter", only, cx));
        }
        let chosen = all.get(self.limiter).or(all.first())?;
        let choices = all.iter().enumerate().map(|(nth, one)| {
            let name = short_name(&one.name).to_string();
            let is_on = one.component == chosen.component;
            segment(("limiter", nth), name, is_on, t).on_click(cx.listener(
                move |main, _, _, cx| {
                    main.limiter = nth;
                    cx.notify();
                },
            ))
        });
        let choices = div()
            .flex()
            .p(px(3.))
            .rounded(px(8.))
            .bg(t.side)
            .border_1()
            .border_color(t.line)
            .children(choices.collect::<Vec<_>>());
        let component = chosen.component.clone();
        let install = cx.listener(move |main, _, window, cx| {
            main.install(component.clone(), false, window, cx);
        });
        let what = "Frame limiter · choose one";
        let card = component_card(t, what, short_name(&chosen.name), None).child(choices);
        Some(
            card.child(
                foot().child(
                    Button::new("install-limiter", l("Install"))
                        .primary()
                        .wide()
                        .enabled(self.busy.is_none())
                        .on_click(install),
                ),
            ),
        )
    }

    pub(crate) fn part(
        &self,
        t: &Theme,
        part: &Part,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let has_notes = match part.component {
            Component::RenoDx => status.mod_notes.is_some() || status.notes.is_some(),
            _ => false,
        };
        let shown = Shown {
            what: what(&part.component),
            component: part.component.clone(),
            name: part.component.name().into(),
            about: match &part.blocked {
                Some(why) if part.version.is_none() => l_of(why),
                _ => told(&part.about),
            },
            version: part.version.clone(),
            is_old: part.is_outdated(),
            can_install: part.blocked.is_none(),
            page: part.page.clone(),
            has_notes,
        };
        self.shown(t, shown, cx)
    }

    pub(crate) fn turn_cog(
        &mut self,
        component: Component,
        cog: Cog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let one = Some((component, cog));
        if self.is_tabs() {
            self.cog = if self.cog == one { None } else { one };
        } else {
            // It is the same view from the page itself, where the buttons may be too.
            if self.open.is_none() {
                self.open_section(Some(Section::Components), window, cx);
            }
            self.cog = one;
        }
        cx.notify();
    }

    fn shown(&self, t: &Theme, one: Shown, cx: &mut Context<Self>) -> Div {
        let idle = self.busy.is_none();
        let (component, name, is_old) = (one.component, one.name, one.is_old);
        let version = one.version.as_ref().map(|version| match is_old {
            true => pill(t.update, version.clone()),
            false => pill(t.add, version.clone()),
        });
        let is_there = one.version.is_some();
        let install = {
            let component = component.clone();
            cx.listener(move |main, _, window, cx| {
                main.install(component.clone(), false, window, cx);
            })
        };
        type Click = Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)>;
        let turn = |cog: Cog, cx: &mut Context<Self>| -> Click {
            let component = component.clone();
            Box::new(cx.listener(move |main, _, window, cx| {
                main.turn_cog(component.clone(), cog, window, cx);
            }))
        };
        let info_text = match one.has_notes {
            true => l("This game has notes. Click to read them."),
            false => l("Info"),
        };
        let info = Button::icon(format!("info-{name}"), "info", info_text)
            .when(one.has_notes, |b| {
                b.paint(Paint {
                    line: t.accent,
                    ..t.plain
                })
            })
            .on_click(turn(Cog::Info, cx));
        let settings = is_there.then(|| {
            let text = lf("{0} settings", &[&name]);
            Button::icon(format!("cog-{name}"), "gear", text).on_click(turn(Cog::Settings, cx))
        });
        let remove = cx.listener(move |main, _, window, cx| {
            main.remove(component.clone(), window, cx);
        });
        let open = one
            .page
            .map(|page| move |_: &_, _: &mut _, cx: &mut gpui::App| cx.open_url(&page));
        let id = format!("install-{name}");
        let main = match (is_there, open) {
            (false, Some(open)) => Button::new(id, l("Open")).on_click(open),
            (false, None) => Button::new(id, l("Install"))
                .primary()
                .enabled(idle && one.can_install)
                .on_click(install),
            (true, _) if is_old => Button::new(id, l("Update"))
                .update()
                .enabled(idle)
                .on_click(install),
            (true, _) => Button::new(id, l("Reinstall"))
                .enabled(idle && one.can_install)
                .on_click(install),
        };
        self::component(t, one.what, &name, version, one.about)
            .when(is_old, |d| d.border_color(t.update.line))
            .child(
                foot()
                    .child(main.wide())
                    .child(info)
                    .children(settings)
                    .when(is_there, |d| {
                        let text = lf("Remove {0}", &[&name]);
                        d.child(
                            Button::icon(format!("remove-{name}"), "close", text)
                                .paint(t.remove)
                                .enabled(idle)
                                .on_click(remove),
                        )
                    }),
            )
    }

    /// What there is to read, or to set, of one component of the game.
    pub(crate) fn cog_view(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        (component, cog): &(Component, Cog),
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        match cog {
            Cog::Info => self.cog_info(t, status, component),
            Cog::Settings => self.cog_settings(t, game, status, component, cx),
        }
    }

    /// Its name, as its card has it.
    pub(crate) fn cog_name(status: &Status, component: &Component) -> String {
        let addon = status.addons.iter().find(|one| one.component == *component);
        addon.map_or_else(|| component.name().to_string(), |one| one.name.clone())
    }

    fn cog_info(&self, t: &Theme, status: &Status, component: &Component) -> Vec<Div> {
        let part = status.parts.iter().find(|one| one.component == *component);
        let addon = status.addons.iter().find(|one| one.component == *component);
        let version = part.and_then(|one| one.version.as_ref());
        let version = version.or_else(|| addon.and_then(|one| one.version.as_ref()));
        let state = match version {
            Some(version) => lf("Installed: {0}", &[version]),
            None => l("Not installed").to_string(),
        };
        let about = part.map(|one| told(&one.about));
        let about = about.or_else(|| addon.map(|one| l_of(&one.about)));
        let is_reno = *component == Component::RenoDx;
        let progress = (is_reno && status.mod_in_progress).then(|| l("HDR mod in progress"));
        let first = card(t)
            .gap(px(6.))
            .children(about.map(|about| div().text_size(px(14.)).child(about)))
            .child(dim(t, state))
            .children(progress.map(|text| dim(t, text).text_color(t.warn)));
        let mut out = vec![first];
        let blocked = part.and_then(|one| one.blocked.as_ref());
        if let Some(why) = blocked.filter(|_| version.is_some()) {
            out.push(callout(l_of(why), t.warn_ground, t.warn));
        }
        if is_reno {
            let notes = [
                (l("RenoDX notes"), &status.mod_notes),
                (l("Mod notes"), &status.notes),
            ];
            let notes = notes.into_iter().filter_map(|(title, text)| {
                let title = heading(t, title).text_size(px(14.));
                Some(
                    card(t)
                        .gap(px(5.))
                        .child(title)
                        .child(dim(t, text.clone()?)),
                )
            });
            let notes: Vec<_> = notes.collect();
            if notes.is_empty() {
                let text = l("No additional RenoDX notes for this game.");
                out.push(card(t).child(dim(t, text)));
            }
            out.extend(notes);
        }
        let own = part.and_then(|one| one.page.clone());
        let own = own.or_else(|| addon.and_then(|one| one.page.clone()));
        let more = status.notes_page.clone().filter(|_| is_reno);
        let project = project(component).map(String::from);
        let pages = [
            ("info-own", l("Open its page"), own),
            ("info-more", l("More about this game"), more),
            ("info-project", l("Project page"), project),
        ];
        let pages = pages.into_iter().filter_map(|(id, text, url)| {
            let url = url?;
            Some(link(id, Some("link"), text, move |_, _, cx| {
                cx.open_url(&url)
            }))
        });
        out.push(wrapping().gap(px(18.)).children(pages.collect::<Vec<_>>()));
        out
    }

    fn cog_settings(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        component: &Component,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        if *component == Component::NativeReShade {
            let mut out = self.native_settings(t, game, status, cx);
            out.extend(self.files_card(t, game, component, cx));
            return out;
        }
        let name = Self::cog_name(status, component);
        let is_alone = self.parasol.choice(&game.id).left_alone.contains(component);
        let turn = {
            let component = component.clone();
            cx.listener(move |main, _, window, cx| {
                let component = component.clone();
                main.work(
                    l("Working...").into(),
                    l("Saved.").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| {
                        parasol.choose(game, |c| {
                            if !c.left_alone.remove(&component) {
                                c.left_alone.insert(component);
                            }
                        })
                    },
                );
            })
        };
        let idle = self.busy.is_none();
        let about = lf(
            "Include: Update All and automatic updates update {0} in this game. Exclude: they \
             leave it as it is.",
            &[&name],
        );
        let updates = card(t).child(
            row()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(14.)).child(l("Update All")))
                        .child(dim(t, about)),
                )
                .child(Switch::new(
                    "in-update-all",
                    l("Update All"),
                    !is_alone,
                    idle,
                    turn,
                )),
        );
        let mut out = Vec::new();
        if *component == Component::OptiScaler {
            out.extend(self.optiscaler(t, status, cx));
        }
        if *component == Component::ReShade {
            out.push(self.versions(t, status, component, cx));
            let to = [Section::Shaders, Section::Addons, Section::Presets];
            let to = to.map(|section| {
                Button::new(section.name(), l(section.name())).on_click(cx.listener(
                    move |main, _, window, cx| main.open_section(Some(section), window, cx),
                ))
            });
            out.push(
                card(t)
                    .child(group(t, l("Shaders and addons")))
                    .child(wrapping().children(to)),
            );
        }
        out.push(updates);
        out.extend(self.files_card(t, game, component, cx));
        out
    }

    fn files_card(
        &self,
        t: &Theme,
        game: &Game,
        component: &Component,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let files = self.parasol.files_of(game, component);
        if files.is_empty() {
            return None;
        }
        let buttons = files.into_iter().flat_map(|(name, at)| {
            let copied = at.clone();
            let copy = name.ends_with(".log").then(|| {
                Button::new(format!("copy-{name}"), lf("Copy {0}", &[&name])).on_click(cx.listener(
                    move |main, _, _, cx| {
                        match std::fs::read(&copied) {
                            Ok(text) => {
                                main.copy(String::from_utf8_lossy(&text).into_owned(), cx);
                            }
                            Err(problem) => main.tell(problem.to_string(), true),
                        }
                        cx.notify();
                    },
                ))
            });
            let open = Button::new(format!("open-{name}"), lf("Open {0}", &[&name]))
                .on_click(move |_, _, cx| cx.open_with_system(&at));
            std::iter::once(open).chain(copy)
        });
        let buttons: Vec<_> = buttons.collect();
        Some(
            card(t)
                .child(group(t, l("Files")))
                .child(wrapping().children(buttons)),
        )
    }

    pub(crate) fn options(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Div {
        let idle = self.busy.is_none();
        let settings = status.settings.iter();
        card(t).gap(px(18.)).children(settings.map(|setting| {
            let name = setting.name;
            let choices = setting.choices.iter().enumerate().map(|(nth, choice)| {
                Button::new((name, nth), l(choice.name))
                    .chosen(setting.chosen == Some(nth))
                    .enabled(idle)
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.work(
                            l("Working...").into(),
                            l("Saved.").into(),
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
                .child(div().font_weight(FontWeight::MEDIUM).child(l(name)))
                .child(dim(t, l(setting.about)))
                .child(wrapping().children(choices))
        }))
    }

    /// The newest of each file that fits the game.
    pub(crate) fn quick_dlss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.work(
            l("Applying...").into(),
            l("All up to date").into(),
            Then::Status,
            window,
            cx,
            |parasol, game| parasol.newest_dlss(game).map(|_| ()),
        );
    }

    pub(crate) fn dlss(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let has_any = !status.dlss.is_empty() || !self.parasol.choice(&game.id).render.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.dlss_files(t, status, cx))
            .when(has_any, |d| d.child(self.render_card(t, game, cx)))
    }

    fn dlss_files(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Div {
        const MOST: usize = 6;
        let idle = self.busy.is_none();
        let rows = status.dlss.iter().map(|one| {
            let kind = one.kind;
            let component = Component::Dlss(kind);
            let now = one.version.as_deref();
            let about = match (one.is_swapped, one.versions.is_empty()) {
                (true, _) => l("Replaced. Parasol saved the original game version."),
                (false, true) => l("Original game version. No other version is compatible."),
                (false, false) => l("Original game version."),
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
                            lf("Downloading {0} {1}...", &[&kind.name(), &version]),
                            lf("{0} is now {1}.", &[&kind.name(), &version]),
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
                            Button::new(
                                ("restore", kind as usize),
                                l("Restore the original game \
                                                         version"),
                            )
                            .enabled(idle)
                            .on_click(restore),
                        )
                    },
                ))
                .child(wrapping().children(versions))
        });
        let rows: Vec<_> = rows.collect();
        if rows.is_empty() {
            return card(t).child(dim(t, l("No DLSS or Streamline files found")));
        }
        let newest = row()
            .child(
                Button::new("quick-apply", l("Quick Apply"))
                    .primary()
                    .enabled(idle)
                    .on_click(cx.listener(|main, _, window, cx| main.quick_dlss(window, cx))),
            )
            .child(dim(t, l("The latest compatible version of each file.")));
        card(t).gap(px(18.)).child(newest).children(rows).child(dim(
            t,
            l(
                "Newer files usually improve image quality at the same setting. Online games may \
               reject replacement files.",
            ),
        ))
    }
}
