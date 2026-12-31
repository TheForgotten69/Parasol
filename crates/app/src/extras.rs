//! What a user picks beyond what most games are given: other versions, ready settings, their own
//! DLLs, what the driver is told of DLSS, and pictures others made.

use crate::lang::{l, l_of, lf};
use crate::mods::entry;
use crate::page::{columns, group, row, wrapping};
use crate::panel::Section;
use crate::theme::Theme;
use crate::view::{Main, Offer, Then};
use crate::widgets::{Button, callout, card, dim, focusable, grid};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, Role, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};
use parasol_core::Result;
use parasol_core::games::Game;
use parasol_core::install::nvapi::{LATEST, RECONSTRUCTION, Render, Scale, UPSCALING};
use parasol_core::install::{Component, NEWEST, NIGHTLY, native, wrappers};
use parasol_core::parasol::{Parasol, Part, Status};
use parasol_core::sources::grids::{Grid, Shape};
use std::path::PathBuf;
use std::sync::Arc;

/// The pictures to choose a cover or a banner from; none while they are asked for.
pub struct Browsed {
    pub shape: Shape,
    pub found: Option<Vec<Grid>>,
}

/// What is not for most games, and so in a section of its own.
pub fn is_extra(component: &Component) -> bool {
    matches!(
        component,
        Component::OptiScaler | Component::Dxvk | Component::AsiLoader
    )
}

pub fn titled(
    title: impl Into<gpui::SharedString>,
    about: impl Into<gpui::SharedString>,
    t: &Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
        .child(dim(t, about))
}

fn name_of(scale: Scale) -> String {
    match scale {
        Scale::Native => l("Native (DLAA)").into(),
        Scale::Quality => l("Quality").into(),
        Scale::Balanced => l("Balanced").into(),
        Scale::Performance => l("Performance").into(),
        Scale::UltraPerformance => l("Ultra performance").into(),
        Scale::Percent(percent) => format!("{percent}%"),
    }
}

impl Main {
    /// `work` that changes the chosen game's settings, told in few words.
    fn set(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Parasol, &Game) -> Result<()> + Send + 'static,
    ) {
        self.work(
            l("Working...").into(),
            l("Saved.").into(),
            Then::Status,
            window,
            cx,
            work,
        );
    }

    /// What RHI keeps apart from what most games are given.
    pub(crate) fn extras(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        status: &Status,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let parts = status.parts.iter();
        let parts = parts.filter(|part| is_extra(&part.component));
        let cards: Vec<_> = parts.map(|part| self.part(t, part, status, cx)).collect();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(grid(columns(width, 290., cards.len())).children(cards))
            .children(self.optiscaler(t, status, cx))
            .children(self.hdr_levels(t, game, status, cx))
            .child(self.own_dlls(t, game, status, cx))
    }

    /// All there is to set of OptiScaler: its version, and once it is there the rest.
    pub(crate) fn optiscaler(
        &self,
        t: &Theme,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let mut parts = status.parts.iter();
        let is_had = |part: &Part| part.version.is_some() || part.blocked.is_none();
        let part = parts.find(|part| part.component == Component::OptiScaler);
        if !part.is_some_and(is_had) {
            return Vec::new();
        }
        let mut out = vec![self.versions(t, status, &Component::OptiScaler, cx)];
        out.extend(self.ready(t, status, cx));
        if !status.settings.is_empty() {
            out.push(self.options(t, status, cx));
        }
        out
    }

    /// The versions of a component to choose from.
    pub(crate) fn versions(
        &self,
        t: &Theme,
        status: &Status,
        component: &Component,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.busy.is_none();
        let now = status.builds.get(component).map_or(NEWEST, String::as_str);
        let is_scaler = *component == Component::OptiScaler;
        let mut all = vec![
            (l("Newest").to_string(), NEWEST.to_string()),
            (l("Nightly").to_string(), NIGHTLY.to_string()),
        ];
        if !is_scaler {
            let numbers = status.reshades.iter();
            all.extend(numbers.map(|number| (number.clone(), number.clone())));
        }
        let is_own = is_scaler && all.iter().all(|(_, build)| build != now);
        let buttons = all.into_iter().map(|(name, build)| {
            let component = component.clone();
            let is_now = build == now;
            Button::new(format!("build-{}-{build}", component.name()), name)
                .chosen(is_now)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.choose_build(component.clone(), build.clone(), window, cx);
                }))
        });
        let buttons: Vec<_> = buttons.collect();
        let own = is_scaler.then(|| {
            Button::new("build-own", l("Your own archive..."))
                .chosen(is_own)
                .enabled(idle)
                .on_click(cx.listener(|_, _, window, cx| {
                    let prompt = l("An OptiScaler .7z or .zip file");
                    Self::pick_file(window, cx, prompt, |main, path, window, cx| {
                        let build = path.to_string_lossy().into_owned();
                        main.choose_build(Component::OptiScaler, build, window, cx);
                    });
                }))
        });
        let about = match is_scaler {
            true => l(
                "Nightly is OptiScaler 10, with DLSS frame generation. It changes daily and can break.",
            ),
            false => l(
                "Nightly is the latest official ReShade build. Choose an older build if the \
                 latest one fails in your game.",
            ),
        };
        card(t)
            .child(titled(lf("{0} version", &[&component.name()]), about, t))
            .child(wrapping().children(buttons).children(own))
            .when(is_own, |d| d.child(dim(t, now.to_string())))
    }

    fn choose_build(
        &mut self,
        component: Component,
        build: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set(window, cx, move |parasol, game| {
            parasol.choose_build(game, &component, &build)
        });
    }

    /// The settings RHI made ready for OptiScaler.
    fn ready(&self, t: &Theme, status: &Status, cx: &mut Context<Self>) -> Option<Div> {
        let can_choose = status.ready.first()?.can_choose;
        let idle = self.busy.is_none();
        let about = match can_choose {
            true => l("Settings prepared by RHI, with all the files they need."),
            false => l("These need OptiScaler Nightly. Choose that version above first."),
        };
        let lines = status.ready.iter().map(|one| {
            let (id, text) = match one.is_chosen {
                true => (None, l("Take out")),
                false => (Some(one.id.clone()), l("Use")),
            };
            let choose = cx.listener(move |main, _, window, cx| {
                let id = id.clone();
                main.set(window, cx, move |parasol, game| {
                    parasol.choose_ready(game, id.as_deref())
                });
            });
            let using = one.is_chosen.then(|| l("In use").to_string());
            entry(t, &l_of(&one.name), using, &l_of(&one.about)).child(
                Button::new(format!("ready-{}", one.id), text)
                    .enabled(idle && can_choose)
                    .on_click(choose),
            )
        });
        let lines: Vec<_> = lines.collect();
        let title = titled(l("Ready settings"), about, t);
        Some(card(t).gap(px(14.)).child(title).children(lines))
    }

    fn hdr_levels(
        &self,
        t: &Theme,
        game: &Game,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let now = status.hdr_level?;
        let idle = self.busy.is_none();
        let levels = wrappers::LEVELS.iter().take(wrappers::levels(game.api));
        let levels = levels.enumerate().map(|(nth, name)| {
            Button::new(("hdr-level", nth), l(name))
                .chosen(now == nth)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.set(window, cx, move |parasol, game| {
                        parasol.set_hdr_level(game, nth)
                    });
                }))
        });
        let about = l(
            "How much of the game DXVK HDR affects. Higher settings look better but can break \
             more games.",
        );
        let title = titled(l("HDR level"), about, t);
        Some(card(t).child(title).child(wrapping().children(levels)))
    }

    fn own_dlls(
        &self,
        t: &Theme,
        game: &Arc<Game>,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.busy.is_none();
        let add = cx.listener(|_, _, window, cx| {
            let prompt = l("A DLL or an .asi mod");
            Self::pick_file(window, cx, prompt, |main, path, window, cx| {
                main.add_dll(path, None, window, cx);
            });
        });
        let named = wrappers::NAMES.iter().enumerate().map(|(nth, name)| {
            Button::new(("dll-as", nth), *name)
                .enabled(idle)
                .on_click(cx.listener(move |_, _, window, cx| {
                    Self::pick_file(window, cx, l("A DLL"), move |main, path, window, cx| {
                        main.add_dll(path, Some(name), window, cx);
                    });
                }))
        });
        let lines = status.dlls.iter().map(|(component, version)| {
            let gone = component.clone();
            let remove = cx.listener(move |main, _, window, cx| {
                main.remove(gone.clone(), window, cx);
            });
            row()
                .child(div().flex_1().min_w_0().child(component.name().to_string()))
                .child(dim(t, version.clone()))
                .child(
                    Button::icon(
                        format!("remove-{}", component.name()),
                        "close",
                        lf("Remove {0}", &[&component.name()]),
                    )
                    .paint(t.remove)
                    .enabled(idle)
                    .on_click(remove),
                )
        });
        let lines: Vec<_> = lines.collect();
        let guard = (!game.anticheat.is_empty()).then(|| {
            let names = game.anticheat.join(", ");
            let text = "{0} comes with {1}. Mods can get you banned if you play online.";
            callout(lf(text, &[&game.name, &names]), t.warn_ground, t.warn)
        });
        let about = l(
            "Parasol puts DLLs next to the game executable and .asi mods in the scripts folder \
             with their loader. It backs up any game file with the same name.",
        );
        card(t)
            .gap(px(12.))
            .child(titled(l("Your own DLLs and ASI mods"), about, t))
            .children(guard)
            .children(lines)
            .child(
                row().child(
                    Button::new("add-dll", l("Add a DLL or ASI mod..."))
                        .enabled(idle)
                        .on_click(add),
                ),
            )
            .child(group(t, l("Add a DLL under another name")))
            .child(wrapping().children(named))
    }

    pub(crate) fn add_dll(
        &mut self,
        path: PathBuf,
        name: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let file = name.map_or_else(|| file.into_owned(), String::from);
        self.work(
            lf("Installing {0}…", &[&file]),
            lf("{0} is installed", &[&file]),
            Then::Status,
            window,
            cx,
            move |parasol, game| parasol.add_dll(game, &path, name),
        );
    }

    /// What NVIDIA's driver is told of DLSS in the game, over the game's own settings.
    pub(crate) fn render_card(&self, t: &Theme, game: &Game, cx: &mut Context<Self>) -> Div {
        let now = self.parasol.choice(&game.id).render;
        let preset = |one: &str| match one {
            LATEST => l("Latest").to_string(),
            letter => letter.to_string(),
        };
        let letters = |all: &'static [&'static str]| {
            all.iter()
                .map(|one| (preset(one), Some(one.to_string())))
                .collect::<Vec<_>>()
        };
        let scales = Scale::ALL.map(|one| (name_of(one), Some(one)));
        let frames = (2..=6_u8).map(|one| (format!("{one}x"), Some(one)));
        let about = l(
            "For NVIDIA cards. Parasol adds these settings to the game launch options. They \
             override the settings in the game.",
        );
        card(t)
            .gap(px(18.))
            .child(titled(l("DLSS settings"), about, t))
            .child(self.render_line(
                t,
                ("DLSS preset", "The model that upscales the image."),
                (&now, letters(&UPSCALING)),
                |render| &mut render.upscaling,
                cx,
            ))
            .child(self.render_line(
                t,
                (
                    "Ray reconstruction preset",
                    "The model that reduces noise in ray tracing.",
                ),
                (&now, letters(&RECONSTRUCTION)),
                |render| &mut render.reconstruction,
                cx,
            ))
            .child(self.render_line(
                t,
                (
                    "Render scale",
                    "The resolution the game renders at before DLSS upscales the image.",
                ),
                (&now, scales.to_vec()),
                |render| &mut render.scale,
                cx,
            ))
            .child(self.render_line(
                t,
                (
                    "Frame generation",
                    "Frames shown per rendered frame when frame generation is on in the game. \
                     More than 2x requires an RTX 50 card.",
                ),
                (&now, frames.collect()),
                |render| &mut render.frames,
                cx,
            ))
    }

    /// One of the settings above, with the game's own first.
    fn render_line<T: Clone + PartialEq + Send + 'static>(
        &self,
        t: &Theme,
        (name, about): (&'static str, &'static str),
        (now, mut all): (&Render, Vec<(String, Option<T>)>),
        of: fn(&mut Render) -> &mut Option<T>,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.busy.is_none();
        all.insert(0, (l("Let the game decide").into(), None));
        let buttons = all.into_iter().enumerate().map(|(nth, (text, value))| {
            let is_now = *of(&mut now.clone()) == value;
            let mut render = now.clone();
            *of(&mut render) = value;
            Button::new((name, nth), text)
                .chosen(is_now)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    let render = render.clone();
                    main.set(window, cx, move |parasol, game| {
                        parasol.set_render(game, render)
                    });
                }))
        });
        let buttons: Vec<_> = buttons.collect();
        titled(l(name), l(about), t).child(wrapping().children(buttons))
    }

    /// The versions of the native ReShade to choose from.
    pub(crate) fn native_versions(
        &self,
        t: &Theme,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        const MOST: usize = 6;
        let idle = self.busy.is_none();
        let now = self.options.native_reshade.clone();
        let is_theirs = matches!(status.native, native::Status::Theirs(_));
        let numbers = status.native_versions.iter().take(MOST);
        let mut all = vec![(l("Newest").to_string(), None)];
        all.extend(numbers.map(|one| (one.clone(), Some(one.clone()))));
        // One kept to stays shown when there are newer ones.
        if now.is_some() && all.iter().all(|(_, one)| *one != now) {
            all.push((now.clone().unwrap_or_default(), now.clone()));
        }
        let buttons = all.into_iter().enumerate().map(|(nth, (text, version))| {
            let is_now = !is_theirs && version == now;
            Button::new(("native-version", nth), text)
                .chosen(is_now)
                .enabled(idle)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.choose_native(version.clone(), false, window, cx);
                }))
        });
        let about = match is_theirs {
            true => l(
                "Choosing a version replaces the current one with the Parasol version. Parasol \
                 saves the original and restores it when you remove the replacement.",
            ),
            false => l("Applies to all games from this launcher. Newest uses the latest release."),
        };
        let buttons: Vec<_> = buttons.collect();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(dim(t, about))
            .child(wrapping().children(buttons))
    }

    pub(crate) fn choose_native(
        &mut self,
        version: Option<String>,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.work_replacing(
            Some(Offer::ReplaceNative(version.clone())),
            lf("Installing {0}…", &[&"ReShade"]),
            l("The native version of ReShade is installed.").into(),
            Then::All,
            window,
            cx,
            move |parasol, game| parasol.choose_native(&game.sandbox, version.as_deref(), replace),
        );
    }

    /// Opens the pictures others made of a game.
    pub(crate) fn browse(
        &mut self,
        game: Arc<Game>,
        shape: Shape,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choose_game(game.clone(), window, cx);
        self.open_section(Some(Section::Artwork), window, cx);
        self.browsed = Some(Browsed { shape, found: None });
        if !self.parasol.has_grid_key() {
            return;
        }
        self.ask(&game, cx, move |parasol, game| {
            let found = parasol.grids(game, shape);
            move |main, cx| {
                let is_same = |one: &Browsed| one.shape == shape && one.found.is_none();
                if !main.browsed.as_ref().is_some_and(is_same) {
                    return;
                }
                let found = found.unwrap_or_else(|problem| {
                    main.tell(problem.to_string(), true);
                    Vec::new()
                });
                let small = found.iter().map(|one| one.thumb.clone()).collect();
                main.read_pictures(small, cx);
                main.browsed = Some(Browsed {
                    shape,
                    found: Some(found),
                });
            }
        });
    }

    pub(crate) fn artwork(&self, t: &Theme, width: f32, cx: &mut Context<Self>) -> Div {
        if !self.parasol.has_grid_key() {
            let open = cx.listener(|main, _, window, cx| {
                main.open_section(Some(Section::Settings), window, cx);
                main.at = crate::settings::Page::Accounts;
            });
            let text = l(
                "These come from SteamGridDB, which requires your own free key. Add it in the \
                 settings.",
            );
            return card(t).child(dim(t, text)).child(
                row().child(
                    Button::new("to-accounts", l("Open the settings"))
                        .primary()
                        .on_click(open),
                ),
            );
        }
        let Some(Browsed { shape, found }) = &self.browsed else {
            return div();
        };
        let shape = *shape;
        let found = match found {
            None => return dim(t, l("Loading...")),
            Some(found) if found.is_empty() => {
                return dim(t, l("SteamGridDB has none for this game."));
            }
            Some(found) => found,
        };
        let (ratio, wide) = match shape {
            Shape::Cover => (2. / 3., 140.),
            Shape::Banner => (1920. / 620., 380.),
        };
        let idle = self.busy.is_none();
        let all = found.iter().enumerate().map(|(nth, one)| {
            let url = one.url.clone();
            let choose = cx.listener(move |main, _, window, cx| {
                let url = url.clone();
                main.work(
                    l("Working...").into(),
                    l("Saved.").into(),
                    Then::Games,
                    window,
                    cx,
                    move |parasol, game| parasol.choose_grid(game, shape, &url),
                );
            });
            let by = lf("By {0}", &[&one.author.name]);
            let element = div()
                .id(("grid", nth))
                .role(Role::Button)
                .aria_label(by.clone());
            let small = self.beside.pictures.get(&one.thumb);
            let picture = focusable(element, t, t.line)
                .aspect_ratio(ratio)
                .rounded(px(8.))
                .overflow_hidden()
                .bg(t.plain.ground)
                .when(idle, |d| d.cursor_pointer().on_click(choose))
                .children(small.map(|at| crate::widgets::picture(t, Some(at), "", 7.).size_full()));
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .min_w_0()
                .child(picture)
                .child(dim(t, by).text_size(px(12.)).truncate())
        });
        let all: Vec<_> = all.collect();
        grid(((width / wide) as usize).max(2)).children(all)
    }
}
