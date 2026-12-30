use crate::theme::Theme;
use crate::view::{Main, Then};
use crate::widgets::{Button, callout, card, code, dim, heading, tag};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use parasol_core::base::pe::{Api, Arch};
use parasol_core::games::{Game, Kind, Launcher, Vulkan};
use parasol_core::install::Component;
use parasol_core::install::native;
use parasol_core::parasol::{Installed, Launch, Status};

fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}

fn wrapping() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.))
}

impl Main {
    pub(crate) fn details(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().id("details").flex_1().min_w_0().h_full();
        let Some(game) = self.chosen.clone() else {
            return page;
        };
        let content = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .p(px(24.))
            .max_w(px(860.))
            .child(self.title(t, &game));
        let content = match &self.status {
            None => content.child(dim(t, "Reading the game…")),
            Some(status) => {
                let warnings = status.warnings.iter().cloned();
                let content =
                    content.children(warnings.map(|text| callout(text, t.warn_ground, t.warn)));
                let content = match game.kind {
                    Kind::Windows => content.child(self.windows(t, &game, status, cx)),
                    _ => content.children(self.native(t, &game, status, cx)),
                };
                content
                    .children(self.launch(t, &game, status, cx))
                    .children(status.notes.clone().map(|notes| {
                        card(t)
                            .child(heading(t, "Notes from RHI"))
                            .child(dim(t, notes))
                    }))
            }
        };
        page.overflow_y_scroll()
            .child(content.when(game.kind != Kind::Emulator, |d| {
                d.child(self.corrections(t, &game, cx))
            }))
    }

    fn title(&self, t: &Theme, game: &Game) -> Div {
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
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(24.))
                    .line_height(px(30.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(game.name.clone()),
            )
            .child(
                wrapping()
                    .child(tag(t, game.source()))
                    .child(tag(t, game.kind_name()))
                    .child(tag(t, draws))
                    .children(arch.map(|arch| tag(t, arch))),
            )
    }

    fn windows(&self, t: &Theme, game: &Game, status: &Status, cx: &mut Context<Self>) -> Div {
        let has_reshade = status
            .components
            .iter()
            .any(|c| c.component == Component::ReShade && c.version.is_some());
        let rows = status.components.iter().map(|one| {
            let about = match (one.component, &status.renodx) {
                (Component::RenoDx, None) => "No RenoDX mod is known for this game".to_string(),
                (Component::RenoDx, Some(found)) => {
                    let mut text = found.name.clone();
                    if let Some(author) = &found.author {
                        text += &format!(" by {author}");
                    }
                    if found.in_progress {
                        text += " (work in progress)";
                    }
                    if one.version.is_none() && !has_reshade {
                        text += ". Installs ReShade too";
                    }
                    text
                }
                (component, _) => component.about().to_string(),
            };
            self.component(t, one, about, status, cx)
        });
        let mod_notes = status.renodx.as_ref().and_then(|m| m.notes.clone());
        card(t)
            .child(heading(t, "Components"))
            .children(rows)
            .children(mod_notes.map(|notes| dim(t, format!("RenoDX: {notes}"))))
            .when(game.executable.is_none(), |d| {
                d.child(dim(t, "Choose the program this game starts, below."))
            })
    }

    fn component(
        &self,
        t: &Theme,
        one: &Installed,
        about: String,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let component = one.component;
        let idle = self.busy.is_none();
        let name = component.name();
        let found = status
            .renodx
            .as_ref()
            .filter(|_| component == Component::RenoDx);
        let elsewhere = found
            .filter(|m| m.download.is_none() && one.version.is_none())
            .map(|m| m.page.clone());
        let unavailable =
            component == Component::RenoDx && found.is_none_or(|m| m.download.is_none());
        let install = cx.listener(move |main, _, window, cx| {
            main.install(component, false, window, cx);
        });
        let remove = cx.listener(move |main, _, window, cx| {
            main.work(
                format!("Removing {name}…"),
                format!("{name} is removed. Settings you edited were kept."),
                Then::Status,
                window,
                cx,
                move |parasol, game| parasol.remove(game, component),
            );
        });
        let version = match (&one.version, &one.update) {
            (Some(now), Some(new)) => Some(format!("{now} → {new} available")),
            (Some(now), None) => Some(now.clone()),
            _ => None,
        };
        // A snapshot has no version to compare, so it can always be fetched again.
        let can_update = one.update.is_some() || component == Component::RenoDx;
        row()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        wrapping()
                            .child(div().font_weight(FontWeight::MEDIUM).child(name))
                            .children(version.map(|text| {
                                div().text_size(px(12.)).text_color(t.good).child(text)
                            })),
                    )
                    .child(dim(t, about)),
            )
            .map(|d| match (&one.version, elsewhere) {
                (Some(_), _) => d
                    .when(can_update && !unavailable, |d| {
                        d.child(
                            Button::new(("update", component as usize), "Update")
                                .enabled(idle)
                                .on_click(install),
                        )
                    })
                    .child(
                        Button::new(("remove", component as usize), "Remove")
                            .enabled(idle)
                            .on_click(remove),
                    ),
                (None, Some(Some(page))) => d.child(
                    Button::new(("page", component as usize), "Open mod page")
                        .on_click(move |_, _, cx| cx.open_url(&page)),
                ),
                (None, _) => d.child(
                    Button::new(("install", component as usize), "Install")
                        .primary()
                        .enabled(idle && !unavailable)
                        .on_click(install),
                ),
            })
    }

    fn native(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let runtime = status.native.as_ref()?;
        let idle = self.busy.is_none();
        let latest = self.parasol.native_latest();
        let (state, action) = match runtime {
            native::Status::Missing => ("Not installed yet".to_string(), Some("Install")),
            native::Status::Damaged => ("Some of its files are missing".into(), Some("Repair")),
            native::Status::Installed(now) => match latest.filter(|new| new != now) {
                Some(new) => (format!("{now} → {new} available"), Some("Update")),
                None => (now.clone(), None),
            },
            native::Status::Theirs(at) => (
                format!("Installed by you, and left as it is: {}", at.display()),
                None,
            ),
        };
        let ours = matches!(
            runtime,
            native::Status::Installed(_) | native::Status::Damaged
        );
        let install = cx.listener(|main, _, window, cx| {
            main.work(
                "Installing the native ReShade…".into(),
                "The native ReShade is installed.".into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.install_native(&game.sandbox),
            );
        });
        let remove = cx.listener(|main, _, window, cx| {
            main.work(
                "Removing the native ReShade…".into(),
                "The native ReShade is removed for every game. Presets were kept.".into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.remove_native(&game.sandbox),
            );
        });
        let on = status.native_on;
        let switch = cx.listener(move |main, _, window, cx| {
            main.work(
                "Changing the launch options…".into(),
                match on {
                    true => "The native ReShade is off for this game.".into(),
                    false => "The native ReShade is on for this game.".into(),
                },
                Then::Status,
                window,
                cx,
                move |parasol, game| parasol.set_native(game, !on),
            );
        });
        // A launcher Parasol does not write to is switched by its variables alone.
        let switches = matches!(status.launch, Launch::Steam { .. } | Launch::Own);
        Some(
            card(t)
                .child(heading(t, "Native ReShade"))
                .child(dim(
                    t,
                    "Runs as a Vulkan layer. Windows add-ons such as RenoDX do not work with it.",
                ))
                .child(
                    row()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(format!("Shared by all games from {}", game.sandbox.name()))
                                .child(dim(t, state)),
                        )
                        .children(action.map(|text| {
                            Button::new("native-install", text)
                                .enabled(idle)
                                .on_click(install)
                        }))
                        .when(ours, |d| {
                            d.child(
                                Button::new("native-remove", "Remove")
                                    .enabled(idle)
                                    .on_click(remove),
                            )
                        }),
                )
                .when(switches, |d| {
                    d.child(
                        row()
                            .child(
                                div()
                                    .flex_1()
                                    .child(match on {
                                        true => "On for this game",
                                        false => "Off for this game",
                                    })
                                    .when(status.has_loaded, |d| {
                                        d.child(dim(t, "Its log shows it has loaded here before"))
                                    }),
                            )
                            .map(|d| {
                                let text = if on { "Turn off" } else { "Turn on" };
                                let button = Button::new("native-switch", text)
                                    .enabled(idle)
                                    .on_click(switch);
                                d.child(if on { button } else { button.primary() })
                            }),
                    )
                })
                .child(
                    row()
                        .child(div().flex_1().child(self.profile.clone()))
                        .child(
                            Button::new("keep-profile", "Save profile")
                                .on_click(cx.listener(|main, _, _, cx| main.keep_profile(cx))),
                        ),
                )
                .child(dim(
                    t,
                    "Games with the same profile share their ReShade settings and preset. Leave it empty \
                     to keep them apart.",
                )),
        )
    }

    fn launch(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let idle = self.busy.is_none();
        let copy = |id: &'static str, text: String, cx: &mut Context<Self>| {
            Button::new(id, "Copy")
                .on_click(cx.listener(move |main, _, _, cx| main.copy(text.clone(), cx)))
        };
        let apply = cx.listener(|main, _, window, cx| {
            main.work(
                "Writing Steam's launch options…".into(),
                "Steam's launch options are set.".into(),
                Then::Status,
                window,
                cx,
                |parasol, game| parasol.apply_launch(game),
            );
        });
        let body = card(t).child(heading(t, "Launch options"));
        Some(match &status.launch {
            Launch::Unclear(why) => body.child(dim(t, why.clone())),
            Launch::Steam { now, wanted } if now != wanted => {
                let shown = match wanted.is_empty() {
                    true => "(empty)".to_string(),
                    false => wanted.clone(),
                };
                body.child(dim(
                    t,
                    "Steam needs these for what is installed. Close Steam to apply them here, or \
                     paste them in the game's Properties in Steam.",
                ))
                .child(code(t, shown, cx))
                .child(
                    row()
                        .child(
                            Button::new("apply", "Apply to Steam")
                                .primary()
                                .enabled(idle)
                                .on_click(apply),
                        )
                        .child(copy("copy", wanted.clone(), cx)),
                )
            }
            Launch::Steam { now, .. } => body
                .child(dim(t, "Set in Steam, with nothing left to change:"))
                .child(code(
                    t,
                    if now.is_empty() { "(empty)" } else { now }.to_string(), cx,
                ))
                .when(game.kind == Kind::Windows && status.native_on, |d| {
                    d.child(dim(
                        t,
                        "RESHADE_ENABLE=1 switches the native ReShade on for this game. Take it \
                         out before installing the Windows ReShade.",
                    ))
                })
                .when_some(status.switched.clone(), |d, line| {
                    let text = match status.native_on {
                        true => "To turn it off while Steam runs, paste this in Steam instead:",
                        false => "To turn it on while Steam runs, paste this in Steam instead:",
                    };
                    let shown = if line.is_empty() { "(empty)".into() } else { line.clone() };
                    d.child(dim(t, text))
                        .child(code(t, shown, cx))
                        .child(row().child(copy("copy", line, cx)))
                }),
            Launch::Variables(text) if text.is_empty() => {
                body.child(dim(t, "Nothing to set for what is installed."))
            }
            Launch::Variables(text) => body
                .child(dim(
                    t,
                    match game.kind {
                        Kind::Windows => "Set these environment variables for this game in its launcher.",
                        _ => "To turn it on, set these environment variables for this game in its launcher.",
                    },
                ))
                .child(code(t, text.clone(), cx))
                .child(row().child(copy("copy", text.clone(), cx))),
            Launch::Own if game.kind == Kind::Windows => return None,
            Launch::Own => body
                .child(dim(t, "Started from here, it gets the settings above."))
                .child(row().child(
                    Button::new("start", format!("Start {}", game.name))
                        .enabled(idle)
                        .on_click(cx.listener(|main, _, window, cx| {
                            main.work(
                                "Starting…".into(),
                                "Started.".into(),
                                Then::Status,
                                window,
                                cx,
                                |parasol, game| parasol.start(game),
                            );
                        })),
                )),
        })
    }

    /// What was detected, for the user to put right.
    fn corrections(&self, t: &Theme, game: &Game, cx: &mut Context<Self>) -> Div {
        let choice = self.parasol.choice(&game.id);
        let idle = self.busy.is_none();
        let line = |label: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(div().text_size(px(13.)).child(label))
        };
        let kinds = [
            (None, "Detected"),
            (Some(Kind::Windows), "Windows"),
            (Some(Kind::Native), "Native"),
        ];
        let kinds = kinds.into_iter().enumerate().map(|(nth, (kind, name))| {
            Button::new(("kind", nth), name)
                .chosen(choice.kind == kind)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.change(window, cx, move |c| {
                        // The program of the other kind is another file.
                        (c.kind, c.executable) = (kind, None);
                    });
                }))
        });
        let apis = std::iter::once(None).chain(Api::ALL.map(Some));
        let apis = apis.enumerate().map(|(nth, api)| {
            Button::new(("api", nth), api.map_or("Detected", Api::name))
                .chosen(choice.api == api)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.change(window, cx, move |c| c.api = api);
                }))
        });
        let shown = |path: &std::path::Path| {
            let inside = path.strip_prefix(&game.root).unwrap_or(path);
            inside.display().to_string()
        };
        const MOST_PROGRAMS: usize = 6;
        let programs = game.executables.iter().take(MOST_PROGRAMS);
        let programs = programs.enumerate().map(|(nth, path)| {
            let picked = path.clone();
            Button::new(("program", nth), shown(path))
                .chosen(game.executable.as_ref() == Some(path))
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    let picked = picked.clone();
                    main.change(window, cx, move |c| c.executable = Some(picked));
                }))
        });
        let is_added = matches!(game.launcher, Launcher::Own(_)) && self.parasol.is_added(game);
        card(t)
            .child(heading(t, "Detected wrongly?"))
            .child(dim(t, game.root.display().to_string()))
            .child(line("Kind of game").child(wrapping().children(kinds)))
            .child(
                line("Program").child(
                    wrapping().children(programs).child(
                        Button::new("program-other", "Other…")
                            .enabled(idle)
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.pick_program(window, cx);
                            })),
                    ),
                ),
            )
            .when(game.kind == Kind::Windows, |d| {
                d.child(line("Graphics API").child(wrapping().children(apis)))
            })
            .when(is_added, |d| {
                d.child(
                    row().child(
                        Button::new("forget", "Take off the list")
                            .enabled(idle)
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.work(
                                    "Taking it off the list…".into(),
                                    "It is off the list. Its files were not touched.".into(),
                                    Then::Games,
                                    window,
                                    cx,
                                    |parasol, game| parasol.forget(game),
                                );
                            })),
                    ),
                )
            })
    }
}
