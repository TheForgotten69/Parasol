//! The settings, laid out as RHI's: its pages at the left, a search over all of them, and what is
//! set in every game at once.

use crate::cards::Card;
use crate::lang::{LANGUAGES, l, lf};
use crate::menus::Menu;
use crate::page::{columns, row, wrapping};
use crate::panel::Section;
use crate::tabs::LAYOUTS;
use crate::theme::{PRESETS, Theme, USUAL};
use crate::view::{Main, Then};
use crate::widgets::{Button, Switch, card, dim, focusable, grid, link, menu_item, segment};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Role, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
    px,
};
use parasol_core::options::backups;
use parasol_core::parasol::Parasol;
use parasol_core::settings::{Covers, Key, Options};
use parasol_core::sources::grids;

const NAV: f32 = 248.;
const WIDEST: f32 = 1040.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    General,
    Appearance,
    Library,
    Launch,
    Dlss,
    ReShade,
    OptiScaler,
    Tune,
    Accounts,
    Tools,
}

impl Page {
    pub const ALL: [Self; 11] = [
        Self::Home,
        Self::General,
        Self::Appearance,
        Self::Library,
        Self::Launch,
        Self::Dlss,
        Self::ReShade,
        Self::OptiScaler,
        Self::Tune,
        Self::Accounts,
        Self::Tools,
    ];

    /// In English, and so in `l`.
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Quick Settings",
            Self::General => "General",
            Self::Appearance => "Appearance & Theme",
            Self::Library => "Library & Folders",
            Self::Launch => "Launch & Display Modes",
            Self::Dlss => "DLSS & Streamline",
            Self::ReShade => "ReShade",
            Self::OptiScaler => "OptiScaler",
            Self::Tune => "Tune Presets",
            Self::Accounts => "Accounts & Data",
            Self::Tools => "Backup, Data & Tools",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::Home => l("Most-used toggles and quick jumps across Parasol."),
            Self::General => l("Language and updates."),
            Self::Appearance => l("Colour themes, covers and cards on the game page."),
            Self::Library => l("Custom game folders, store scanning and removed games."),
            Self::Launch => l("What Parasol does when a game starts."),
            Self::Dlss => l(
                "Update DLSS and Streamline files to the latest versions for all \
                             games at once.",
            ),
            Self::ReShade => l("Keys, screenshots and brightness"),
            Self::OptiScaler => l("The key that opens the OptiScaler menu."),
            Self::Tune => l("One-click setups for the Tune button next to the game name."),
            Self::Accounts => {
                l("Where Parasol gets its mod information, and the accounts it can use.")
            }
            Self::Tools => l("Backup and restore, and where Parasol keeps its files."),
        }
    }

    /// The title of the group it starts at the left.
    fn group(self) -> Option<&'static str> {
        match self {
            Self::General => Some("APP"),
            Self::Launch => Some("GAMING"),
            Self::Dlss => Some("DISPLAY & GPU"),
            Self::ReShade => Some("MODS"),
            Self::Accounts => Some("SYSTEM"),
            _ => None,
        }
    }
}

/// What the key pressed next is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catches {
    Overlay,
    Screenshot,
}

struct Line {
    title: String,
    about: String,
    control: Option<AnyElement>,
}

impl Line {
    fn new(title: impl Into<String>, about: impl Into<String>, control: impl IntoElement) -> Self {
        Self {
            title: title.into(),
            about: about.into(),
            control: Some(control.into_any_element()),
        }
    }

    fn told(title: impl Into<String>, about: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            about: about.into(),
            control: None,
        }
    }

    fn holds(&self, text: &str) -> bool {
        [&self.title, &self.about]
            .iter()
            .any(|one| one.to_lowercase().contains(text))
    }
}

/// A card of settings.
struct Sheet {
    title: &'static str,
    about: String,
    lines: Vec<Line>,
}

fn sheet(title: &'static str, about: impl Into<String>, lines: Vec<Line>) -> Sheet {
    Sheet {
        title,
        about: about.into(),
        lines,
    }
}

/// What a choice does.
type Chosen = Box<dyn Fn(&mut Main, &mut Window, &mut Context<Main>)>;

fn on(change: impl Fn(&mut Options) + 'static) -> Chosen {
    Box::new(move |main, _, cx| main.keep_options(cx, &change))
}

impl Main {
    fn switch(
        &self,
        id: &'static str,
        is_on: bool,
        change: impl Fn(&mut Options, bool) + 'static,
        cx: &mut Context<Self>,
    ) -> Switch {
        let turn = cx.listener(move |main, _, _, cx| {
            main.keep_options(cx, |options| change(options, !is_on));
        });
        Switch::new(id, id, is_on, true, turn)
    }

    /// A button with what is chosen, and all there is to choose under it.
    fn choices(
        &self,
        t: &Theme,
        id: &'static str,
        choices: Vec<(String, bool, Chosen)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let now = choices.iter().find(|(_, is, _)| *is);
        let now = now.map_or_else(|| l("Not set").to_string(), |(name, ..)| name.clone());
        let which = Menu::Pick(id);
        let button = Button::new(id, now)
            .light()
            .ending("down")
            .on_click(cx.listener(move |main, _, _, cx| main.toggle_menu(which, cx)));
        let lines = |cx: &mut Context<Self>| {
            let line = |(name, is, chosen): (String, bool, Chosen)| {
                let choose = cx.listener(move |main, _, window, cx| {
                    main.menu = None;
                    chosen(main, window, cx);
                    cx.notify();
                });
                menu_item(t, name, is, choose).into_any_element()
            };
            choices.into_iter().map(line).collect()
        };
        self.with_menu(t, which, true, button, lines, cx)
    }

    /// A box that takes the next key pressed.
    fn key(
        &self,
        t: &Theme,
        which: Catches,
        now: Option<Key>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.catches == Some(which);
        let text = match (is_open, now) {
            (true, _) => l("Press a key...").to_string(),
            (_, Some(key)) => key.name(),
            (_, None) => l("Not set").to_string(),
        };
        let name = format!("{which:?}");
        let element = div()
            .id(gpui::SharedString::from(name))
            .role(Role::Button)
            .aria_label(text.clone());
        let line = if is_open { t.accent } else { t.plain.line };
        focusable(element, t, line)
            .when(is_open, |d| d.track_focus(&self.key_box))
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(150.))
            .h(px(34.))
            .px(px(14.))
            .rounded(px(8.))
            .bg(t.plain.ground)
            .text_size(px(13.))
            .text_color(if is_open { t.accent } else { t.plain.ink })
            .cursor_pointer()
            .child(text)
            .on_click(cx.listener(move |main, _, window, cx| {
                main.catches = Some(which);
                window.focus(&main.key_box.clone(), cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(|main, event: &KeyDownEvent, _, cx| {
                let stroke = &event.keystroke;
                main.catch(&stroke.key, stroke.modifiers, cx);
                cx.stop_propagation();
            }))
            .into_any_element()
    }

    /// A key alone goes on waiting when it is one that only holds, or one Windows has not.
    pub(crate) fn catch(&mut self, name: &str, held: gpui::Modifiers, cx: &mut Context<Self>) {
        let Some(which) = self.catches else {
            return;
        };
        let key = match name {
            "backspace" => None,
            _ => {
                let Some(code) = Key::code(name) else {
                    return;
                };
                Some(Key {
                    code,
                    ctrl: held.control,
                    shift: held.shift,
                    alt: held.alt,
                })
            }
        };
        self.catches = None;
        self.keep_options(cx, |options| match which {
            Catches::Overlay => options.reshade.overlay = key,
            Catches::Screenshot => options.reshade.screenshot = key,
        });
    }

    pub(crate) fn keep_peak(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.fields.peak.read(cx).text(cx);
        let peak = text.trim().parse::<u32>().ok();
        let peak = peak.map(|peak| peak.clamp(80, 10_000));
        let shown = peak.map(|peak| peak.to_string()).unwrap_or_default();
        self.fields
            .peak
            .update(cx, |field, cx| field.set(&shown, window, cx));
        self.keep_options(cx, |options| options.reshade.peak = peak);
    }

    pub(crate) fn keep_grid_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.fields.grid_key.read(cx).text(cx);
        self.fields
            .grid_key
            .update(cx, |field, cx| field.set("", window, cx));
        if key.trim().is_empty() {
            self.tell(l("Enter a key first."), true);
            cx.notify();
            return;
        }
        let done = l("Saved.").to_string();
        self.run(
            l("Working...").into(),
            Then::Games,
            window,
            cx,
            move |parasol| parasol.keep_grid_key(Some(&key)).map(|()| done),
        );
    }

    pub(crate) fn keep_token(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let token = self.fields.token.read(cx).text(cx);
        self.fields
            .token
            .update(cx, |field, cx| field.set("", window, cx));
        if token.trim().is_empty() {
            self.tell(l("Enter a token first."), true);
            cx.notify();
            return;
        }
        let done = l("Saved.").to_string();
        self.run(
            l("Working...").into(),
            Then::Status,
            window,
            cx,
            move |parasol| parasol.keep_token(Some(&token)).map(|()| done),
        );
    }

    /// Does the same in every game, with the settings as they are shown now.
    fn everywhere(
        &mut self,
        told: (&'static str, &'static str),
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(
            &Parasol,
            &[std::sync::Arc<parasol_core::games::Game>],
        ) -> parasol_core::Result<usize>
        + Send
        + 'static,
    ) {
        let (options, games) = (self.options.clone(), self.games.clone());
        // Told in the language of the window's own thread.
        let told = [1, 2].map(|n| if n == 1 { l(told.0) } else { l(told.1) });
        self.run(
            l("Working...").into(),
            Then::Status,
            window,
            cx,
            move |parasol| {
                parasol.keep_options(options)?;
                let number = work(parasol, &games)?;
                let text = told[usize::from(number != 1)];
                Ok(text.replace("{0}", &number.to_string()))
            },
        );
    }

    fn sheets(&self, t: &Theme, page: Page, cx: &mut Context<Self>) -> Vec<Sheet> {
        match page {
            Page::Home => vec![self.quick(cx)],
            Page::General => self.general(t, cx),
            Page::Appearance => self.appearance(t, cx),
            Page::Library => self.library(cx),
            Page::Launch => self.launching(t, cx),
            Page::Dlss => self.all_dlss(cx),
            Page::ReShade => self.all_reshade(t, cx),
            Page::OptiScaler => self.all_optiscaler(t, cx),
            Page::Tune => vec![self.tuning(cx)],
            Page::Accounts => vec![self.account(cx), self.grid_account(cx)],
            Page::Tools => self.tools_page(cx),
        }
    }

    fn update_switch(&self, cx: &mut Context<Self>) -> Switch {
        let is_on = self.options.updates_alone;
        self.switch("updates-alone", is_on, |o, on| o.updates_alone = on, cx)
    }

    fn quick(&self, cx: &mut Context<Self>) -> Sheet {
        let hdr = self.options.screen_hdr;
        let mut lines = vec![Line::new(
            l("Auto-update components"),
            "",
            self.update_switch(cx),
        )];
        if self.screens.iter().any(|screen| screen.hdr.is_some()) {
            let switch = self.switch("quick-hdr", hdr, |o, on| o.screen_hdr = on, cx);
            lines.push(Line::new(l("HDR auto-toggle"), "", switch));
        }
        let buttons = self.buttons_switch("quick-buttons", cx);
        lines.push(Line::new(l("Show buttons on page"), "", buttons));
        let about = l("Changes here update the full setting immediately.");
        sheet(l("Common toggles"), about, lines)
    }

    fn general(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<Sheet> {
        let now = self.options.language.as_deref();
        let mut languages: Vec<(String, bool, Chosen)> =
            vec![("English".into(), now.is_none(), on(|o| o.language = None))];
        languages.extend(LANGUAGES.iter().map(|one| {
            let choose = on(|o| o.language = Some(one.code.into()));
            (one.name.to_string(), now == Some(one.code), choose)
        }));
        let less = self.options.checks_less;
        let checks = vec![
            (l("On").to_string(), !less, on(|o| o.checks_less = false)),
            (l("Minimal").to_string(), less, on(|o| o.checks_less = true)),
        ];
        let known = [
            "ReShade",
            "RenoDX",
            "Luma",
            "OptiScaler",
            "RE Framework",
            "Native ReShade",
        ];
        let checked = known.map(|name| {
            let is_on = !self.options.unchecked.contains(name);
            let turn = move |options: &mut Options, on: bool| {
                match on {
                    true => options.unchecked.remove(name),
                    false => options.unchecked.insert(name.into()),
                };
            };
            Line::new(name, "", self.switch(name, is_on, turn, cx))
        });
        let check = Button::new("check-now", l("Check for updates"))
            .enabled(self.busy.is_none())
            .on_click(cx.listener(|main, _, window, cx| main.refresh(window, cx)));
        vec![
            sheet(
                l("Language"),
                "",
                vec![Line::new(
                    l("Language"),
                    l(
                        "The language Parasol uses. Some interface text and mod descriptions by \
                         their authors stay in English.",
                    ),
                    self.choices(t, "language", languages, cx),
                )],
            ),
            sheet(
                l("Updates"),
                "",
                vec![
                    Line::new(
                        l("Check for updates"),
                        l("Check all components and the app for available updates"),
                        check,
                    ),
                    Line::new(
                        l("Background checks"),
                        l(
                            "On: Parasol checks at startup and every hour while open. Minimal: \
                             Parasol checks only when you ask.",
                        ),
                        self.choices(t, "checks", checks, cx),
                    ),
                    Line::new(
                        l("Automatic updates"),
                        l(
                            "After each check, Parasol updates installed components in all games \
                             except those currently running. It always asks before updating \
                             Parasol itself.",
                        ),
                        self.update_switch(cx),
                    ),
                ],
            ),
            sheet(
                l("Components to check"),
                l(
                    "Choose which components Parasol checks for updates. Components you turn off \
                   are not checked during startup or Update All.",
                ),
                checked.into(),
            ),
        ]
    }

    fn buttons_switch(&self, id: &'static str, cx: &mut Context<Self>) -> Switch {
        let turn = cx.listener(|main, _, _, cx| {
            main.keep_look(cx, |look| look.shows_buttons = !look.shows_buttons);
        });
        Switch::new(id, id, self.look.shows_buttons, true, turn)
    }

    fn appearance(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<Sheet> {
        let now = self.options.theme.as_deref();
        let names = std::iter::once(USUAL).chain(PRESETS.iter().map(|one| one.name));
        let named = names.clone().any(|name| Some(name) == now);
        let mut themes: Vec<(String, bool, Chosen)> =
            vec![(l("System").into(), !named, on(|o| o.theme = None))];
        themes.extend(names.map(|name| {
            let choose = on(|o| o.theme = Some(name.into()));
            (l(name).to_string(), now == Some(name), choose)
        }));
        let sizes = [
            (Covers::Small, l("Small")),
            (Covers::Medium, l("Medium")),
            (Covers::Large, l("Large")),
        ];
        let sizes = sizes.map(|(covers, name)| {
            let choose: Chosen = Box::new(move |main, _, cx| {
                main.keep_look(cx, |look| (look.covers, look.columns) = (covers, None));
            });
            (name.to_string(), self.look.covers == covers, choose)
        });
        let cards = Card::ALL.map(|one| {
            let turn = cx.listener(move |main, _, _, cx| main.turn_card(one, cx));
            let switch = Switch::new(one.name(), l(one.name()), self.has_card(one), true, turn);
            Line::new(l(one.name()), "", switch)
        });
        let edit = Button::new("edit-layout", l("Edit layout")).on_click(cx.listener(
            |main, _, window, cx| {
                main.is_editing = true;
                main.open_section(None, window, cx);
            },
        ));
        let theme = Line::new(
            l("Theme"),
            l("System uses the colours of your desktop."),
            self.choices(t, "theme", themes, cx),
        );
        let layouts = LAYOUTS.map(|(layout, name, _)| {
            let choose: Chosen = Box::new(move |main, window, cx| main.lay_out(layout, window, cx));
            (name.to_string(), self.look.layout == layout, choose)
        });
        let about = LAYOUTS.map(|(_, name, about)| format!("{name}: {}", l(about)));
        let layout = Line::new(
            l("Layout"),
            about.join("\n"),
            self.choices(t, "layouts", layouts.into(), cx),
        );
        if self.is_tabs() {
            // The rest is of Spotlight.
            return vec![sheet(l("Appearance & Theme"), "", vec![layout, theme])];
        }
        vec![
            sheet(
                l("Appearance & Theme"),
                "",
                vec![
                    layout,
                    theme,
                    Line::new(
                        l("Cover size"),
                        l("Size of game cover tiles in the Spotlight strip or list."),
                        self.choices(t, "covers", sizes.into(), cx),
                    ),
                    Line::new(
                        l("Show buttons on page"),
                        l(
                            "Show the full component cards with Install, Info and Settings buttons \
                           directly on the page instead of the slide-out panel.",
                        ),
                        self.buttons_switch("buttons", cx),
                    ),
                    Line::new(
                        l("Edit layout"),
                        l("Move the sections of the game page, change their size, or hide them"),
                        edit,
                    ),
                ],
            ),
            sheet(l("Cards"), "", cards.into()),
        ]
    }

    fn library(&self, cx: &mut Context<Self>) -> Vec<Sheet> {
        let idle = self.busy.is_none();
        let add = cx.listener(|_, _, window, cx| {
            Self::pick(
                true,
                window,
                cx,
                l("Add folder"),
                |main, path, window, cx| {
                    let done = lf("Added {0}. Checking it for games...", &[&path.display()]);
                    main.run(
                        l("Scanning...").into(),
                        Then::Games,
                        window,
                        cx,
                        move |parasol| {
                            let mut folders = parasol.folders();
                            if !folders.contains(&path) {
                                folders.push(path);
                            }
                            parasol.keep_folders(folders).map(|()| done)
                        },
                    );
                },
            );
        });
        let scan = cx.listener(|main, _, window, cx| {
            main.run(l("Scanning...").into(), Then::Games, window, cx, |_| {
                Ok(String::new())
            });
        });
        let buttons = row()
            .child(
                Button::new("add-folder", l("Add folder"))
                    .primary()
                    .enabled(idle)
                    .on_click(add),
            )
            .child(
                Button::new("scan-now", l("Scan now"))
                    .enabled(idle)
                    .on_click(scan),
            );
        let folders = self.parasol.folders();
        let mut own = vec![Line::new(
            l("Add folder"),
            l(
                "Choose a folder that holds your games (one game per subfolder), or the folder \
                 for a single game.",
            ),
            buttons,
        )];
        if folders.is_empty() {
            own.push(Line::told("", l("No folders yet.")));
        }
        own.extend(folders.into_iter().enumerate().map(|(nth, at)| {
            let name = at.display().to_string();
            let done = lf("Removed {0}.", &[&name]);
            let remove = cx.listener(move |main, _, window, cx| {
                let (at, done) = (at.clone(), done.clone());
                main.run(
                    l("Working...").into(),
                    Then::Games,
                    window,
                    cx,
                    move |parasol| {
                        let mut folders = parasol.folders();
                        folders.retain(|one| *one != at);
                        parasol.keep_folders(folders).map(|()| done)
                    },
                );
            });
            let button = Button::new(("folder", nth), l("Remove"))
                .enabled(idle)
                .on_click(remove);
            Line::new(name, "", button)
        }));
        let removed = self.parasol.removed();
        let title = l("Removed games");
        let mut gone: Vec<Line> = removed
            .into_iter()
            .enumerate()
            .map(|(nth, (id, name))| {
                let back = cx.listener(move |main, _, window, cx| {
                    let id = id.clone();
                    main.run(
                        l("Working...").into(),
                        Then::Games,
                        window,
                        cx,
                        move |parasol| parasol.put_back_in(&id).map(|()| String::new()),
                    );
                });
                let button = Button::new(("back", nth), l("Restore"))
                    .enabled(idle)
                    .on_click(back);
                Line::new(name, "", button)
            })
            .collect();
        if gone.is_empty() {
            gone.push(Line::told(
                "",
                l(
                    "No games have been removed. To remove a game from the list, select Remove \
                     from Parasol in the Management section of the game page.",
                ),
            ));
        }
        let manage =
            Button::new("collections", l("Manage")).on_click(cx.listener(|main, _, window, cx| {
                main.open_section(Some(Section::Collections), window, cx);
            }));
        let groups = vec![Line::new(
            l("Collections"),
            l("Your own groups of games, shown above the list."),
            manage,
        )];
        vec![
            sheet(
                l("Custom game folders"),
                l("Games from outside the supported stores, and games you took out of the list."),
                own,
            ),
            sheet(title, l("Restore puts the game back in your list."), gone),
            sheet(l("Manage collections"), "", groups),
        ]
    }

    fn launching(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<Sheet> {
        let about = l(
            "Parasol applies these settings when you launch a game from Parasol and \
                       restores the previous settings when the game closes.",
        );
        let main = self.screens.iter().find(|screen| screen.is_main);
        let Some(main) = main else {
            let text = l(
                "Parasol can only change display settings on Plasma. Plasma did not \
                          respond.",
            );
            return vec![sheet(
                l("When a game starts"),
                about,
                vec![Line::told(l("HDR and resolution"), text)],
            )];
        };
        let mut lines = Vec::new();
        if main.hdr.is_some() {
            let hdr = self.options.screen_hdr;
            lines.push(Line::new(
                l("HDR auto-toggle"),
                l(
                    "Parasol turns on HDR on the main screen while a game with HDR on launch \
                   enabled is running.",
                ),
                self.switch("screen-hdr", hdr, |o, on| o.screen_hdr = on, cx),
            ));
        }
        let now = self.options.resolution.as_deref();
        let mut modes: Vec<(String, bool, Chosen)> = vec![(
            l("Off").into(),
            now.is_none(),
            on(|options| options.resolution = None),
        )];
        modes.extend(main.modes.iter().map(|mode| {
            let name = mode.replacen('x', " × ", 1).replace('@', " · ") + " Hz";
            let wanted = mode.clone();
            let choose = on(move |options| options.resolution = Some(wanted.clone()));
            (name, now == Some(mode.as_str()), choose)
        }));
        lines.push(Line::new(
            l("Change resolution"),
            l("Desktop resolution to switch to before a game launches. Restored on game exit."),
            self.choices(t, "resolution", modes, cx),
        ));
        vec![sheet(l("When a game starts"), about, lines)]
    }

    fn all_dlss(&self, cx: &mut Context<Self>) -> Vec<Sheet> {
        let newest = Button::new("newest-dlss", l("Apply"))
            .enabled(self.busy.is_none())
            .on_click(cx.listener(|main, _, window, cx| {
                let told = ("Updated 1 game.", "Updated {0} games.");
                main.everywhere(told, window, cx, |parasol, games| {
                    parasol.newest_dlss_everywhere(games)
                });
            }));
        vec![sheet(
            l("Batch deploy"),
            "",
            vec![Line::new(
                l("Newest"),
                l(
                    "Parasol replaces the DLSS and Streamline files in every game with the latest \
                     compatible versions. It saves the originals so you can restore them from \
                     each game page.",
                ),
                newest,
            )],
        )]
    }

    fn all_reshade(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<Sheet> {
        let idle = self.busy.is_none();
        let reshade = &self.options.reshade;
        let folder = reshade.folder.as_ref();
        let browse = cx.listener(|_, _, window, cx| {
            let prompt = l("Pick a folder for screenshots");
            Self::pick(true, window, cx, prompt, |main, path, _, cx| {
                main.keep_options(cx, |options| options.reshade.folder = Some(path));
            });
        });
        let forget = cx.listener(|main, _, _, cx| {
            main.keep_options(cx, |options| options.reshade.folder = None);
        });
        let folders = row()
            .child(Button::new("shots-folder", l("Browse")).on_click(browse))
            .when(folder.is_some(), |d| {
                d.child(Button::new("no-shots-folder", l("Reset")).on_click(forget))
            });
        let where_to = match folder {
            Some(at) => at.display().to_string(),
            None => l(
                "Where ReShade saves screenshots. Until you choose a folder, each game has its \
                 own screenshot folder.",
            )
            .into(),
        };
        let tabs = reshade.tabs;
        let styles = [
            (None, "Not set"),
            (Some(true), "Tabs"),
            (Some(false), "Tree"),
        ];
        let styles = styles.map(|(style, name)| {
            let choose = on(move |options| options.reshade.tabs = style);
            (l(name).to_string(), tabs == style, choose)
        });
        let write = |id: &'static str, cx: &mut Context<Self>| {
            Button::new(id, l("Write these to all games"))
                .primary()
                .enabled(idle)
                .on_click(cx.listener(|main, _, window, cx| {
                    main.keep_peak(window, cx);
                    let told = (
                        "ReShade settings written to {0} game.",
                        "ReShade settings written to {0} games.",
                    );
                    main.everywhere(told, window, cx, |parasol, games| {
                        parasol.write_reshade_everywhere(games)
                    });
                }))
        };
        let per_game = reshade.folder_per_game;
        let keys = vec![
            Line::new(
                l("Overlay key"),
                l("Opens the ReShade overlay in game. Click here and press a key to change it."),
                self.key(t, Catches::Overlay, reshade.overlay, cx),
            ),
            Line::new(
                l("Screenshot key"),
                l("Press a key to assign it, or Backspace to clear it."),
                self.key(t, Catches::Screenshot, reshade.screenshot, cx),
            ),
            Line::new(l("Screenshot folder"), where_to, folders),
            Line::new(
                l("Folder per game"),
                l("When On, each game gets its own screenshot subfolder."),
                self.switch(
                    "per-game",
                    per_game,
                    |o, on| o.reshade.folder_per_game = on,
                    cx,
                ),
            ),
            Line::new(
                l("Effect list style"),
                l(
                    "Controls how shaders are displayed in the ReShade overlay. Tabs groups effect \
                   files into named tabs; Tree shows a collapsible hierarchy.",
                ),
                self.choices(t, "list-style", styles.into(), cx),
            ),
            Line::new(
                l("Peak brightness (RenoDX)"),
                l("Set this to the peak brightness of your display in nits."),
                div().w(px(110.)).child(self.fields.peak.clone()),
            ),
            Line::new(
                l("Write these to all games"),
                l(
                    "These settings apply when you install ReShade in a game. Anything you leave \
                     unset stays unchanged.",
                ),
                write("write-reshade", cx),
            ),
        ];
        let packs = Button::new("all-packs", l("Update"))
            .enabled(idle && self.chosen.is_some())
            .on_click(cx.listener(|main, _, window, cx| main.update_packs(window, cx)));
        let preset = Button::new("all-presets", l("Choose..."))
            .enabled(idle)
            .on_click(cx.listener(|_, _, window, cx| {
                Self::pick_file(window, cx, l("Add preset"), |main, path, window, cx| {
                    let told = ("Updated 1 game.", "Updated {0} games.");
                    main.everywhere(told, window, cx, move |parasol, games| {
                        parasol.add_preset_everywhere(games, &path)
                    });
                });
            }));
        vec![
            sheet(
                l("Keys, screenshots and brightness"),
                l("Defaults for every game using ReShade."),
                keys,
            ),
            sheet(
                l("Shaders"),
                "",
                vec![
                    Line::new(
                        l("Shader packs"),
                        l("Updates all downloaded packs in every game."),
                        packs,
                    ),
                    Line::new(
                        l("ReShade preset"),
                        l("Install a ReShade preset into many games at once."),
                        preset,
                    ),
                ],
            ),
        ]
    }

    fn all_optiscaler(&self, t: &Theme, cx: &mut Context<Self>) -> Vec<Sheet> {
        // Those OptiScaler's own menu offers.
        let codes = [0x2D, 0x2E, 0x24, 0x23, 0x21, 0x22]
            .into_iter()
            .chain(0x70..=0x7B);
        let now = self.options.optiscaler_key;
        let mut keys: Vec<(String, bool, Chosen)> = vec![(
            l("Not set").into(),
            now.is_none(),
            on(|options| options.optiscaler_key = None),
        )];
        keys.extend(codes.map(|code| {
            let choose = on(move |options| options.optiscaler_key = Some(code));
            (Key::name_of(code), now == Some(code), choose)
        }));
        let write = Button::new("write-optiscaler", l("Write key to all OptiScaler games"))
            .primary()
            .enabled(self.busy.is_none() && now.is_some())
            .on_click(cx.listener(|main, _, window, cx| {
                let told = ("Updated 1 game.", "Updated {0} games.");
                main.everywhere(told, window, cx, |parasol, games| {
                    parasol.write_optiscaler_key_everywhere(games)
                });
            }));
        vec![sheet(
            l("OptiScaler"),
            "",
            vec![
                Line::new(
                    l("Overlay key"),
                    l(
                        "The key that opens the OptiScaler overlay in game. Saved straight away for \
                       new installs; use the button to update games that already have OptiScaler.",
                    ),
                    self.choices(t, "optiscaler-key", keys, cx),
                ),
                Line::new(l("Write key to all OptiScaler games"), "", write),
            ],
        )]
    }

    fn tuning(&self, cx: &mut Context<Self>) -> Sheet {
        let tune = &self.options.tune;
        let reshade = self.switch(
            "tune-reshade",
            tune.reshade,
            |o, on| o.tune.reshade = on,
            cx,
        );
        let hdr_mod = self.switch("tune-mod", tune.hdr_mod, |o, on| o.tune.hdr_mod = on, cx);
        let optiscaler = self.switch(
            "tune-optiscaler",
            tune.optiscaler,
            |o, on| o.tune.optiscaler = on,
            cx,
        );
        let limiter = self.switch(
            "tune-limiter",
            tune.limiter,
            |o, on| o.tune.limiter = on,
            cx,
        );
        let dlss = self.switch("tune-dlss", tune.dlss, |o, on| o.tune.dlss = on, cx);
        let hdr = self.switch("tune-hdr", tune.hdr, |o, on| o.tune.hdr = on, cx);
        let lines = vec![
            Line::new(l("Install ReShade"), "", reshade),
            Line::new(
                l("HDR mod"),
                l("RenoDX, or Luma for games without a RenoDX mod."),
                hdr_mod,
            ),
            Line::new(l("Install OptiScaler"), "", optiscaler),
            Line::new(
                l("Frame limiter"),
                l("ReLimiter, if nothing else limits the frame rate."),
                limiter,
            ),
            Line::new(
                l("DLSS and Streamline files"),
                l("The latest versions that work with the game."),
                dlss,
            ),
            Line::new(l("HDR on launch"), "", hdr),
        ];
        let about = l(
            "Choose what happens when you click Tune. Parasol skips anything the game \
                       does not support.",
        );
        sheet(l("Tune presets"), about, lines)
    }

    fn account(&self, cx: &mut Context<Self>) -> Sheet {
        let idle = self.busy.is_none();
        let has = self.parasol.has_token();
        let state = match has {
            true => l("Using PAT · 5,000 req/hr"),
            false => l("Not connected · 60 req/hr"),
        };
        let save = cx.listener(|main, _, window, cx| main.keep_token(window, cx));
        let remove = cx.listener(|main, _, window, cx| {
            let done = l("PAT cleared.").to_string();
            main.run(
                l("Working...").into(),
                Then::Status,
                window,
                cx,
                move |parasol| parasol.keep_token(None).map(|()| done),
            );
        });
        let buttons = row()
            .child(div().w(px(260.)).child(self.fields.token.clone()))
            .child(
                Button::new("save-token", l("Save"))
                    .primary()
                    .enabled(idle)
                    .on_click(save),
            )
            .when(has, |d| {
                d.child(
                    Button::new("remove-token", l("Remove"))
                        .enabled(idle)
                        .on_click(remove),
                )
            });
        let make = Button::new("make-token", l("Create a token")).on_click(|_, _, cx| {
            cx.open_url("https://github.com/settings/tokens");
        });
        sheet(
            l("GitHub token"),
            l(
                "Without a token Parasol is limited to 60 GitHub requests an hour; a token raises it to 5,000.",
            ),
            vec![
                Line::new(l("Token"), state, buttons),
                Line::new(
                    l("Create a token"),
                    l(
                        "Opens github.com/settings/tokens. No boxes to tick: generate it and paste it above.",
                    ),
                    make,
                ),
            ],
        )
    }

    fn grid_account(&self, cx: &mut Context<Self>) -> Sheet {
        let idle = self.busy.is_none();
        let has = self.parasol.has_grid_key();
        let state = if has { l("In use") } else { l("Not connected") };
        let save = cx.listener(|main, _, window, cx| main.keep_grid_key(window, cx));
        let remove = cx.listener(|main, _, window, cx| {
            let done = l("The key is removed.").to_string();
            main.run(
                l("Working...").into(),
                Then::Status,
                window,
                cx,
                move |parasol| parasol.keep_grid_key(None).map(|()| done),
            );
        });
        let buttons = row()
            .child(div().w(px(260.)).child(self.fields.grid_key.clone()))
            .child(
                Button::new("save-grid-key", l("Save"))
                    .primary()
                    .enabled(idle)
                    .on_click(save),
            )
            .when(has, |d| {
                d.child(
                    Button::new("remove-grid-key", l("Remove"))
                        .enabled(idle)
                        .on_click(remove),
                )
            });
        let make = Button::new("make-grid-key", l("Get a key"))
            .on_click(|_, _, cx| cx.open_url(grids::KEY_PAGE));
        sheet(
            "SteamGridDB",
            l(
                "With a key, Parasol adds artwork to games that have none. You can also browse \
                 covers and banners from the game menu.",
            ),
            vec![
                Line::new(l("Key"), state, buttons),
                Line::new(
                    l("Get a key"),
                    l(
                        "Opens your SteamGridDB preferences. SteamGridDB is free, but you need an \
                         account.",
                    ),
                    make,
                ),
            ],
        )
    }

    fn tools_page(&self, cx: &mut Context<Self>) -> Vec<Sheet> {
        let idle = self.busy.is_none();
        let folder = self.options.backups.clone();
        let choose = cx.listener(|_, _, window, cx| {
            Self::pick(true, window, cx, l("Backup folder"), |main, path, _, cx| {
                main.keep_options(cx, |options| options.backups = Some(path));
            });
        });
        let stop = cx.listener(|main, _, _, cx| {
            main.keep_options(cx, |options| options.backups = None);
        });
        let where_to = match &folder {
            Some(at) => at.display().to_string(),
            None => l("No backup folder chosen").into(),
        };
        let folders = row()
            .child(Button::new("backup-folder", l("Choose folder...")).on_click(choose))
            .when(folder.is_some(), |d| {
                d.child(Button::new("no-backups", l("Turn off")).on_click(stop))
            });
        let last = folder.as_deref().map(backups).unwrap_or_default().pop();
        let last = last.and_then(|at| Some(at.file_stem()?.to_string_lossy().into_owned()));
        let last = last.unwrap_or_else(|| l("No backup made yet.").into());
        let back_up = folder.clone().map(|at| {
            cx.listener(move |main, _, window, cx| {
                let (at, text) = (at.clone(), l("Saved {0}."));
                main.run(
                    l("Backing up...").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol| {
                        let made = parasol.back_up(&at)?;
                        Ok(text.replace("{0}", &made.display().to_string()))
                    },
                );
            })
        });
        let restore = cx.listener(|_, _, window, cx| {
            Self::pick_file(
                window,
                cx,
                l("Choose a backup..."),
                |main, path, window, cx| {
                    let done = l("Restore finished.").to_string();
                    main.run(
                        l("Working...").into(),
                        Then::All,
                        window,
                        cx,
                        move |parasol| parasol.restore(&path).map(|()| done),
                    );
                },
            );
        });
        let now = Button::new("back-up", l("Back up now")).enabled(idle && back_up.is_some());
        let now = match back_up {
            Some(run) => now.on_click(run),
            None => now,
        };
        let dirs = &self.parasol.dirs;
        let open = |id: &'static str, at: std::path::PathBuf| {
            Button::new(id, l("Open")).on_click(move |_, _, cx| cx.open_with_system(&at))
        };
        let purge = Button::new("purge", l("Purge"))
            .paint(Theme::now().remove)
            .enabled(idle)
            .on_click(cx.listener(|main, _, window, cx| {
                let done = l("Cache Purged").to_string();
                main.run(
                    l("Clearing caches...").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol| parasol.clear_downloads().map(|()| done),
                );
            }));
        vec![
            sheet(
                l("Backup and restore"),
                l("A copy of your Parasol setup for a reformat or a new PC."),
                vec![
                    Line::new(l("Backup folder"), where_to, folders),
                    Line::told(
                        l("Automatic backups"),
                        l(
                            "Makes a backup in the backup folder at most once a day, only when something changed. The newest 5 are kept.",
                        ),
                    ),
                    Line::new(l("Back up now"), last, now),
                    Line::new(
                        l("Restore from a backup"),
                        l(
                            "Restoring replaces your settings and all game settings with those in \
                             the backup. Parasol keeps the previous settings in its data folder. \
                             The backup does not include your GitHub token or the mods themselves.",
                        ),
                        Button::new("restore", l("Restore from a backup..."))
                            .enabled(idle)
                            .on_click(restore),
                    ),
                ],
            ),
            sheet(
                l("Folders"),
                "",
                vec![
                    Line::new(
                        l("Parasol data"),
                        dirs.data.display().to_string(),
                        open("open-data", dirs.data.clone()),
                    ),
                    Line::new(
                        l("Settings"),
                        dirs.config.display().to_string(),
                        open("open-config", dirs.config.clone()),
                    ),
                    Line::new(
                        l("Downloads"),
                        dirs.cache.display().to_string(),
                        open("open-cache", dirs.cache.clone()),
                    ),
                    Line::new(
                        l("Purge staging files"),
                        l(
                            "Deletes files that Parasol can download again. Everything installed \
                             in your games stays in place.",
                        ),
                        purge,
                    ),
                ],
            ),
            credits(),
        ]
    }

    /// The whole of the window between its bars, `width` wide.
    pub(crate) fn settings(&self, t: &Theme, width: f32, cx: &mut Context<Self>) -> Div {
        let text = self.fields.setting.read(cx).text(cx).trim().to_lowercase();
        let room = (width - NAV - 64.).min(WIDEST);
        let mut holds = div().flex().flex_col().gap(px(14.)).max_w(px(WIDEST));
        if text.is_empty() {
            holds = holds.child(head(t, l(self.at.title()), self.at.about()));
            let sheets = self.sheets(t, self.at, cx);
            holds = holds.children(sheets.into_iter().map(|one| shown(t, one)));
            if self.at == Page::Home {
                holds = holds
                    .child(
                        div()
                            .pt(px(6.))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(l("Browse settings")),
                    )
                    .child(self.page_tiles(t, room, cx));
            }
        } else {
            let mut found = Vec::new();
            for page in Page::ALL.into_iter().skip(1) {
                for mut one in self.sheets(t, page, cx) {
                    if !one.title.to_lowercase().contains(&text) {
                        one.lines.retain(|line| line.holds(&text));
                    }
                    if !one.lines.is_empty() {
                        found.push((page, one));
                    }
                }
            }
            let many: usize = found.iter().map(|(_, one)| one.lines.len()).sum();
            let told = match many {
                0 => lf("No settings match \"{0}\"", &[&text]),
                1 => lf("1 setting matches \"{0}\"", &[&text]),
                _ => lf("{0} settings match \"{1}\"", &[&many, &text]),
            };
            holds = holds.child(head(t, l("Search results"), &told));
            for (nth, (page, one)) in found.into_iter().enumerate() {
                let go = cx.listener(move |main, _, window, cx| {
                    main.at = page;
                    main.fields
                        .setting
                        .update(cx, |field, cx| field.set("", window, cx));
                    cx.notify();
                });
                holds = holds
                    .child(link(("found", nth), None, l(page.title()), go))
                    .child(shown(t, one));
            }
        }
        div()
            .flex()
            .size_full()
            .bg(t.page)
            .child(self.nav(t, cx))
            .child(
                div()
                    // Each page has a place of its own to be scrolled to.
                    .id(self.at.title())
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .px(px(32.))
                    .pt(px(24.))
                    .pb(px(44.))
                    .child(holds),
            )
    }

    fn go_to(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        (self.at, self.catches) = (page, None);
        self.fields
            .setting
            .update(cx, |field, cx| field.set("", window, cx));
        cx.notify();
    }

    fn nav(&self, t: &Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut lines: Vec<AnyElement> = Vec::new();
        for page in Page::ALL {
            lines.extend(page.group().map(|name| {
                div()
                    .px(px(12.))
                    .pt(px(14.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.dim)
                    .child(l(name))
                    .into_any_element()
            }));
            let is_on = self.at == page;
            let line = segment(page.title(), l(page.title()), is_on, t)
                .flex_none()
                .justify_start()
                .px(px(12.))
                .h(px(34.))
                .text_size(px(13.))
                .on_click(cx.listener(move |main, _, window, cx| main.go_to(page, window, cx)));
            lines.push(line.into_any_element());
        }
        let back = Button::new("back-to-games", l("← Back to Games"))
            .light()
            .on_click(cx.listener(|main, _, window, cx| main.open_section(None, window, cx)));
        div()
            .id("settings-pages")
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(2.))
            .w(px(NAV))
            .h_full()
            .overflow_y_scroll()
            .bg(t.side)
            .border_r_1()
            .border_color(t.line)
            .pl(px(16.))
            .pr(px(14.))
            .py(px(20.))
            .child(back)
            .child(div().py(px(10.)).child(self.fields.setting.clone()))
            .children(lines)
    }

    fn page_tiles(&self, t: &Theme, width: f32, cx: &mut Context<Self>) -> Div {
        let tiles = Page::ALL.into_iter().skip(1).map(|page| {
            let element = div()
                .id(("page", page as usize))
                .role(Role::Button)
                .aria_label(l(page.title()));
            let hover = t.card_hover;
            focusable(element, t, t.line)
                .flex()
                .flex_col()
                .gap(px(4.))
                .px(px(16.))
                .py(px(14.))
                .rounded(px(10.))
                .bg(t.card)
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .on_click(cx.listener(move |main, _, window, cx| main.go_to(page, window, cx)))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(l(page.title())),
                )
                .child(dim(t, page.about()).text_size(px(12.)).line_height(px(16.)))
        });
        grid(columns(width, 262., Page::ALL.len()))
            .gap(px(12.))
            .children(tiles)
    }
}

fn head(t: &Theme, title: &str, about: &str) -> Div {
    div()
        .pb(px(6.))
        .child(
            div()
                .text_size(px(22.))
                .line_height(px(30.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_string()),
        )
        .child(dim(t, about.to_string()))
}

fn shown(t: &Theme, one: Sheet) -> Div {
    let lines = one.lines.into_iter().map(|line| {
        row()
            .gap(px(20.))
            .py(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!line.title.is_empty(), |d| {
                        d.child(div().text_size(px(13.)).child(line.title))
                    })
                    .when(!line.about.is_empty(), |d| {
                        d.child(dim(t, line.about).text_size(px(12.)).line_height(px(17.)))
                    }),
            )
            .children(line.control.map(|one| div().flex_none().child(one)))
    });
    card(t)
        .px(px(20.))
        .py(px(16.))
        .gap(px(8.))
        .child(
            div()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(one.title),
                )
                .when(!one.about.is_empty(), |d| {
                    d.child(dim(t, one.about).text_size(px(12.)).line_height(px(17.)))
                }),
        )
        .children(lines)
}

fn credits() -> Sheet {
    let works = [
        ("RHI", "RankFTW", "https://github.com/RankFTW/RHI"),
        (
            "RenoDX",
            "clshortfuse",
            "https://github.com/clshortfuse/renodx",
        ),
        ("ReShade", "Crosire", "https://reshade.me"),
        (
            "Luma Framework",
            "Pumbo (Filoppi)",
            "https://github.com/Filoppi/Luma-Framework",
        ),
        (
            "OptiScaler",
            "OptiScaler",
            "https://github.com/optiscaler/OptiScaler",
        ),
        (
            "RE Framework",
            "praydog",
            "https://github.com/praydog/REFramework-nightly",
        ),
        (
            "ReLimiter",
            "RankFTW",
            "https://github.com/RankFTW/ReLimiter",
        ),
    ];
    let lines = works
        .into_iter()
        .map(|(name, by, url)| {
            let page = link(name, Some("link"), url.trim_start_matches("https://"), {
                move |_, _, cx| cx.open_url(url)
            });
            Line::new(name, by, page)
        })
        .collect();

    let about =
        l("This app would not exist without the work of the following people and projects.");
    sheet(l("Credits & Acknowledgements"), about, lines)
}

/// Lines of buttons, for a game's own settings.
pub fn line(t: &Theme, title: &'static str, about: &str, holds: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .child(div().text_size(px(13.)).child(title))
                .when(!about.is_empty(), |d| {
                    d.child(dim(t, about.to_string()).text_size(px(12.)))
                }),
        )
        .child(wrapping().child(holds))
}
