//! The window's state, and what its buttons do. Whatever reads the disk or the network runs on
//! the background executor and comes back through `work`.

use crate::cards::{Beside, Line, Scrolls};
use crate::field::{Field, Told};
use crate::lang::{l, lf};
use crate::menus::{Menu, Sub};
use crate::mods::Cog;
use crate::panel::Section;
use crate::settings::{Catches, Page};
use crate::side::{Fits, Shown, Way, columns_at, measure};
use crate::tabs::list_width;
use crate::theme::{Fonts, Theme};
use crate::top::{BOTTOM, TOP};
use crate::widgets::{
    self, Back, Button, Close, Down, Find, Forward, Left, Next, NextTab, Previous, PreviousTab,
    Quit, Refresh, Right, Up,
};
use gpui::{
    AppContext, ClipboardItem, Context, Entity, ExternalPaths, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ListAlignment, ListState, MouseButton, MouseMoveEvent,
    MouseUpEvent, NavigationDirection, ParentElement, PathPromptOptions, Pixels, Point, Render,
    ScrollHandle, StatefulInteractiveElement, Styled, Subscription, Window, WindowBounds, deferred,
    div, point, prelude::FluentBuilder, px,
};
use parasol_core::base::files::plain_name;
use parasol_core::base::screen::{self, Screen};
use parasol_core::games::{Game, Kind};
use parasol_core::install::Component;
use parasol_core::parasol::{Listed, Outdated, Parasol, Status};
use parasol_core::play::Running;
use parasol_core::settings::{Choice, Layout, Look, Options};
use parasol_core::update::{self, Update};
use parasol_core::{Error, Result};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often the lists are read again by themselves.
pub const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// How often the chosen game is looked for among what runs.
const LOOK_EVERY: Duration = Duration::from_secs(3);
/// After the last letter of a note.
const NOTED: Duration = Duration::from_millis(700);

pub struct Notice {
    pub text: String,
    pub is_problem: bool,
    /// Offered when other programs' files are in the way.
    pub replace: Option<Component>,
    /// Installed once the user has read what it may cost.
    pub asks: Option<Component>,
}

pub struct Main {
    pub(crate) parasol: Arc<Parasol>,
    pub(crate) games: Vec<Arc<Game>>,
    pub(crate) scanned: bool,
    pub(crate) chosen: Option<Arc<Game>>,
    pub(crate) status: Option<Status>,
    pub(crate) busy: Option<String>,
    pub(crate) notice: Option<Notice>,
    pub(crate) search: Entity<Field>,
    pub(crate) profile: Entity<Field>,
    pub(crate) fields: Fields,
    /// Narrows the list of shader packs or add-ons.
    pub(crate) find: Entity<Field>,
    pub(crate) shown: Shown,
    pub(crate) list: ListState,
    /// What the rows of the list are; it measures again when this changes.
    pub(crate) shape: RefCell<Vec<usize>>,
    /// One of the user's own groups, shown instead of all.
    pub(crate) collection: Option<String>,
    /// The one whose games are chosen, the one that is given another name, and the one pointed at.
    pub(crate) managed: Option<String>,
    pub(crate) renamed: Option<String>,
    pub(crate) pointed_group: Option<(String, Point<Pixels>)>,
    pub(crate) sub: Option<Sub>,
    pub(crate) fits: Vec<Fits>,
    /// What was shown before and after, and where in it this is.
    trail: (Vec<Place>, usize),
    pub(crate) look: Look,
    pub(crate) options: Options,
    /// The page of the settings.
    pub(crate) at: Page,
    /// The key pressed next is for this.
    pub(crate) catches: Option<Catches>,
    pub(crate) key_box: FocusHandle,
    /// Of the window itself, which has the keys while nothing in it does.
    pub(crate) ground: FocusHandle,
    /// Of the desktop, where it lets them be changed.
    pub(crate) screens: Vec<Screen>,
    /// The game pointed at with the right button, where, and whether it runs.
    pub(crate) pointed: Option<(Arc<Game>, Point<Pixels>, Running)>,
    /// Whether the chosen game runs.
    pub(crate) running: Running,
    /// What each game was made with, by its id.
    pub(crate) engines: BTreeMap<String, String>,
    /// The cards of the page are being moved.
    pub(crate) is_editing: bool,
    /// A note not written yet, and whose it is.
    unwritten: Option<(Arc<Game>, String)>,
    /// The lists were just read again, which the updates by themselves wait for.
    is_fresh: bool,
    /// It is being written.
    is_keeping: bool,
    /// The edge of the list is held.
    pub(crate) is_dragging: bool,
    pub(crate) menu: Option<Menu>,
    /// The name of a new collection.
    pub(crate) naming: Entity<Field>,
    /// Narrows the achievements.
    pub(crate) seek: Entity<Field>,
    pub(crate) earned: ListState,
    pub(crate) lines: Vec<Line>,
    pub(crate) scrolls: Scrolls,
    /// The chart of when it was played, by month rather than by day.
    pub(crate) by_month: bool,
    /// Every mod there is, and the user's game it is for.
    pub(crate) mods: Vec<(Listed, Option<String>)>,
    pub(crate) open: Option<Section>,
    /// Of `Layout::Tabs`: the section on the page itself.
    pub(crate) tab: Section,
    /// The filters are in the list, under its other choices.
    pub(crate) shows_filters: bool,
    /// What is shown of one component in place of the section it is in.
    pub(crate) cog: Option<(Component, Cog)>,
    /// The frame limiter to install, of those there are.
    pub(crate) limiter: usize,
    pub(crate) scroll: ScrollHandle,
    /// The games with something installed, by id.
    pub(crate) modded: BTreeSet<String>,
    pub(crate) outdated: Vec<Outdated>,
    pub(crate) beside: Beside,
    /// When the lists were last read.
    pub(crate) checked: Option<Instant>,
    update: Option<Update>,
    _heard: Vec<Subscription>,
}

/// The text boxes of the settings and of a game's own.
pub struct Fields {
    pub setting: Entity<Field>,
    pub token: Entity<Field>,
    pub peak: Entity<Field>,
    pub name: Entity<Field>,
    pub arguments: Entity<Field>,
    pub note: Entity<Field>,
}

impl Fields {
    fn new(window: &mut Window, cx: &mut Context<Main>) -> Self {
        let mut line = |label| cx.new(|cx| Field::new(label, window, cx));
        let (setting, peak) = (line("Find a setting (Ctrl+F)"), line("nits"));
        let (name, arguments) = (line("Game name"), line("Launch arguments"));
        Self {
            setting,
            peak,
            name,
            arguments,
            token: cx.new(|cx| Field::secret("ghp_...", window, cx)),
            note: cx.new(|cx| Field::of_lines("Codes, routes, settings to remember…", window, cx)),
        }
    }
}

/// What is read again once work is done.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Status,
    Games,
    /// The settings too: others are there now.
    All,
}

/// The game shown, its tab, what is open over it, and the settings' page.
type Place = (Option<String>, Section, Option<Section>, Page);

/// The bar that tells what is being done, or was.
const NOTICE: f32 = 50.;

fn mods_of(parasol: &Parasol, games: &[Arc<Game>]) -> Vec<(Listed, Option<String>)> {
    let mine: BTreeMap<String, &str> = games
        .iter()
        .filter(|game| game.kind == Kind::Windows)
        .map(|game| (plain_name(&game.name), game.id.as_str()))
        .collect();
    let with = |one: Listed| {
        let id = mine.get(&plain_name(&one.game)).map(ToString::to_string);
        (one, id)
    };
    let mut out: Vec<_> = parasol.mods().into_iter().map(with).collect();
    out.sort_by_key(|(_, id)| id.is_none());
    out
}

impl Main {
    pub fn new(parasol: Arc<Parasol>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| Field::new("Filter games...", window, cx));
        let profile = cx.new(|cx| Field::new("Profile name", window, cx));
        let find = cx.new(|cx| Field::new("Search", window, cx));
        let naming = cx.new(|cx| Field::new("Name for the new collection", window, cx));
        let seek = cx.new(|cx| Field::new("Search achievements", window, cx));
        let fields = Fields::new(window, cx);
        let options = parasol.options();
        if let Some(peak) = options.reshade.peak {
            fields
                .peak
                .update(cx, |field, cx| field.set(&peak.to_string(), window, cx));
        }
        let heard = vec![
            cx.subscribe(&fields.setting, |_, _, _: &Told, cx| cx.notify()),
            cx.subscribe_in(&fields.token, window, |main, _, told: &Told, window, cx| {
                if matches!(told, Told::Entered) {
                    main.keep_token(window, cx);
                }
            }),
            cx.subscribe_in(&fields.peak, window, |main, _, told: &Told, window, cx| {
                if matches!(told, Told::Entered) {
                    main.keep_peak(window, cx);
                }
            }),
            cx.subscribe_in(&fields.name, window, |main, _, told: &Told, window, cx| {
                if matches!(told, Told::Entered) {
                    main.keep_name(window, cx);
                }
            }),
            cx.subscribe_in(
                &fields.arguments,
                window,
                |main, _, told: &Told, window, cx| {
                    if matches!(told, Told::Entered) {
                        main.keep_arguments(window, cx);
                    }
                },
            ),
            cx.subscribe(&fields.note, |main, _, told: &Told, cx| {
                if matches!(told, Told::Edited) {
                    main.note_edited(cx);
                }
            }),
            cx.subscribe_in(&naming, window, |main, _, told: &Told, window, cx| {
                if matches!(told, Told::Entered) {
                    main.keep_collection(window, cx);
                }
            }),
            cx.subscribe(&seek, |main, _, told: &Told, cx| {
                if matches!(told, Told::Edited) {
                    main.sort_achievements(cx);
                }
            }),
            cx.subscribe(&search, |_, _, _: &Told, cx| cx.notify()),
            cx.subscribe(&find, |_, _, _: &Told, cx| cx.notify()),
            cx.subscribe_in(&profile, window, |main, _, told: &Told, window, cx| {
                if matches!(told, Told::Entered) {
                    main.keep_profile(window, cx);
                }
            }),
        ];
        let look = parasol.look();
        let mut tabs = Section::ALL.into_iter();
        let tab = tabs.find(|one| look.tab.as_deref() == Some(one.name()));
        let mut main = Self {
            look,
            tab: tab.unwrap_or(Section::Components),
            shows_filters: false,
            options,
            fields,
            fits: Vec::new(),
            managed: None,
            renamed: None,
            pointed_group: None,
            sub: None,
            trail: (Vec::new(), 0),
            at: Page::default(),
            catches: None,
            key_box: cx.focus_handle(),
            ground: cx.focus_handle().tab_stop(false),
            screens: Vec::new(),
            pointed: None,
            running: Running::default(),
            engines: BTreeMap::new(),
            is_editing: false,
            unwritten: None,
            is_fresh: false,
            is_keeping: false,
            collection: None,

            is_dragging: false,
            menu: None,
            naming,
            seek,
            earned: ListState::new(0, ListAlignment::Top, px(400.)),
            lines: Vec::new(),
            scrolls: Scrolls::default(),
            by_month: false,
            mods: Vec::new(),
            parasol,
            games: Vec::new(),
            scanned: false,
            chosen: None,
            status: None,
            busy: None,
            notice: None,
            search,
            profile,
            find,
            shown: Shown::default(),

            list: ListState::new(0, ListAlignment::Top, px(400.)),
            shape: RefCell::default(),
            open: None,
            cog: None,
            limiter: 0,
            scroll: ScrollHandle::new(),
            modded: BTreeSet::new(),
            outdated: Vec::new(),
            beside: Beside::default(),
            checked: None,
            update: None,
            _heard: heard,
        };
        window.focus(&main.ground, cx);
        Theme::follow(main.parasol.desktop_colours());
        main.show_options(cx);
        main.scan(window, cx);
        main
    }

    /// The language and the colours chosen, from the next time anything is drawn.
    fn show_options(&self, cx: &mut Context<Self>) {
        crate::lang::choose(self.options.language.as_deref());
        Theme::choose(self.options.theme.as_deref());
        cx.refresh_windows();
    }

    /// The games as they are known now, then again with the newest lists.
    pub fn start_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.options.checks_less {
            self.refresh(window, cx);
        }
        self.watch(cx);
        self._heard.extend([
            cx.observe_window_bounds(window, |main, window, cx| main.keep_window(window, cx)),
            cx.observe_window_activation(window, |main, window, cx| {
                if window.is_window_active() {
                    main.follow_desktop(cx);
                }
            }),
        ]);
        cx.spawn_in(window, async move |main, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                let minute = main.update_in(cx, |main, window, cx| {
                    let is_due = main.checked.is_some_and(|at| at.elapsed() >= CHECK_EVERY);
                    let is_due = is_due && !main.options.checks_less;
                    if is_due && main.busy.is_none() {
                        main.refresh(window, cx);
                    }
                    // A game played meanwhile has ended by now, or not.
                    if let Some(game) = main.chosen.clone() {
                        main.read_sessions(&game, cx);
                    }
                    cx.notify();
                });
                if minute.is_err() {
                    break;
                }
            }
        })
        .detach();
        let cache = self.parasol.dirs.cache.clone();
        let asked = cx.background_spawn(async move {
            match update::image() {
                Some(_) => update::available(&cache),
                None => Ok(None),
            }
        });
        cx.spawn(async move |main, cx| {
            // Being offline is said once already, by the lists.
            if let Ok(Some(update)) = asked.await {
                let _ = main.update(cx, |main, cx| {
                    main.update = Some(update);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Tells whether the chosen game runs, for as long as the window is there.
    fn watch(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |main, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let Ok(chosen) = main.read_with(cx, |main, _| {
                    Some((main.parasol.clone(), main.chosen.clone()?))
                }) else {
                    return;
                };
                let Some((parasol, game)) = chosen else {
                    continue;
                };
                let id = game.id.clone();
                let asked = cx.background_spawn(async move { parasol.state_of(&game) });
                let running = asked.await;
                let _ = main.update(cx, |main, cx| {
                    let is_same = main.chosen.as_ref().is_some_and(|game| game.id == id);
                    if is_same && main.running != running {
                        main.running = running;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.begin(l("Checking for updates..."), cx);
        let parasol = self.parasol.clone();
        let asked = cx.background_spawn(async move { parasol.refresh() });
        cx.spawn_in(window, async move |main, cx| {
            let problems = asked.await;
            let _ = main.update_in(cx, |main, window, cx| {
                main.busy = None;
                main.checked = Some(Instant::now());
                main.is_fresh = true;
                if !problems.is_empty() {
                    let text = "Some lists could not be updated, so the last ones are used. {0}";
                    main.tell(lf(text, &[&problems.join(". ")]), true);
                }
                main.scan(window, cx);
            });
        })
        .detach();
    }

    /// Chooses the first game whose name starts so, for a picture.
    pub fn show(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(game) = self.games.iter().find(|g| g.name.starts_with(name)) {
            self.choose_game(game.clone(), window, cx);
        }
    }

    /// Shows other colours and another language without keeping them, for a picture.
    pub fn dress(&mut self, theme: &str, language: &str, cx: &mut Context<Self>) {
        self.options.theme = Some(theme.into());
        self.options.language = Some(language.into());
        self.show_options(cx);
    }

    /// The page as it is while it is changed, for a picture.
    pub fn edit(&mut self) {
        self.is_editing = true;
    }

    /// Opens a section by its name, for a picture too.
    pub fn show_section(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let more = [
            Section::Screenshots,
            Section::Notes,
            Section::Settings,
            Section::Mods,
        ];
        let mut all = Section::ALL.into_iter().chain(more);
        let mut section = all.find(|one| one.name() == name);
        // A section of the same name comes first.
        if section.is_none()
            && let Some(page) = Page::ALL.into_iter().find(|page| page.title() == name)
        {
            (self.at, section) = (page, Some(Section::Settings));
        }
        self.open_section(section, window, cx);
    }

    pub(crate) fn turn_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_shut = self.open != Some(Section::Settings);
        self.open_section(is_shut.then_some(Section::Settings), window, cx);
    }

    /// The section after the one shown, or before it, around the end.
    fn step_section(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = &self.chosen else {
            return;
        };
        let is_tabs = self.is_tabs();
        let now = match self.open {
            None if is_tabs => Some(self.tab_of(game)),
            open => open,
        };
        let mut all = Section::of(game);
        all.retain(|one| !is_tabs || one.is_tab());
        let Some(at) = all.iter().position(|one| Some(*one) == now) else {
            return;
        };
        let next = (at as isize + by).rem_euclid(all.len() as isize) as usize;
        self.pick_section(all[next], window, cx);
    }

    /// Not in the middle of an install, which the bar below tells of.
    fn quit(&mut self, window: &mut Window) {
        if self.busy.is_some() {
            return;
        }
        if let Some((game, text)) = self.unwritten.take() {
            // The window is gone before anything in the background is done.
            let _ = self.parasol.choose(&game, |c| c.note = text);
        }
        window.remove_window();
    }

    /// Keeps the window's size once it was left as it is for a moment.
    fn keep_window(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (is_maximised, bounds) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (false, bounds),
            WindowBounds::Maximized(bounds) => (true, bounds),
            // It is for a while only.
            WindowBounds::Fullscreen(_) => return,
        };
        let now = Some(parasol_core::settings::Window {
            width: f32::from(bounds.size.width) as u16,
            height: f32::from(bounds.size.height) as u16,
            is_maximised,
        });
        if self.look.window == now {
            return;
        }
        self.look.window = now;
        cx.spawn(async move |main, cx| {
            cx.background_executor().timer(NOTED).await;
            let _ = main.update(cx, |main, cx| {
                if main.look.window == now {
                    main.keep(cx);
                }
            });
        })
        .detach();
    }

    /// Takes the desktop's colours again: they may have been changed while another window was used.
    fn follow_desktop(&self, cx: &mut Context<Self>) {
        let parasol = self.parasol.clone();
        let asked = cx.background_spawn(async move { parasol.desktop_colours() });
        cx.spawn(async move |main, cx| {
            let colours = asked.await;
            let _ = main.update(cx, |main, cx| {
                if Theme::follow(colours) {
                    main.show_options(cx);
                }
            });
        })
        .detach();
    }

    /// How many covers are side by side in a window so wide, and how wide the list is.
    pub(crate) fn side_size(&self, width: f32) -> (usize, f32) {
        match self.look.layout {
            Layout::Spotlight => measure(self.look.columns, self.look.covers, width),
            Layout::Tabs => (1, list_width(self.look.list_width, width)),
        }
    }

    pub(crate) fn open_section(
        &mut self,
        section: Option<Section>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if section == Some(Section::Settings) && self.open != section {
            self.read_screens(cx);
        }
        self.open = match section {
            Some(tab) if self.is_tabs() && tab.is_tab() => {
                self.tab = tab;
                None
            }
            _ => section,
        };
        (self.cog, self.menu, self.catches) = (None, None, None);
        self.find.update(cx, |field, cx| field.set("", window, cx));
        cx.notify();
    }

    fn read_screens(&self, cx: &mut Context<Self>) {
        let asked = cx.background_spawn(async move { screen::all() });
        cx.spawn(async move |main, cx| {
            let screens = asked.await;
            let _ = main.update(cx, |main, cx| {
                main.screens = screens;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn begin(&mut self, what: &str, cx: &mut Context<Self>) {
        self.busy = Some(what.to_string());
        self.notice = None;
        cx.notify();
    }

    pub(crate) fn tell(&mut self, text: impl Into<String>, is_problem: bool) {
        self.notice = Some(Notice {
            text: text.into(),
            is_problem,
            replace: None,
            asks: None,
        });
    }

    pub(crate) fn scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parasol = self.parasol.clone();
        let is_first = !self.scanned;
        let asked = cx.background_spawn(async move {
            // Mods still aside would be taken for removed.
            let problems = match is_first {
                true => parasol.recover(),
                false => Vec::new(),
            };
            let games: Vec<_> = parasol.games().into_iter().map(Arc::new).collect();
            let modded = games.iter().filter(|game| parasol.is_modded(game));
            let modded = modded.map(|game| game.id.clone()).collect();
            let outdated = parasol.outdated(&games);
            let mods = mods_of(&parasol, &games);
            let engines = parasol.engines(&games);
            (games, modded, outdated, mods, engines, problems)
        });
        cx.spawn_in(window, async move |main, cx| {
            let (games, modded, outdated, mods, engines, problems) = asked.await;
            let _ = main.update_in(cx, |main, window, cx| {
                (main.games, main.modded) = (games, modded);
                (main.outdated, main.mods) = (outdated, mods);
                (main.engines, main.scanned) = (engines, true);
                if !problems.is_empty() {
                    main.tell(problems.join(". "), true);
                }
                if std::mem::take(&mut main.is_fresh) {
                    main.after_check(window, cx);
                }
                let id = main.chosen.as_ref().map(|g| g.id.clone());
                let id = id.or_else(|| main.look.last.clone());
                let same = main.games.iter().find(|g| Some(&g.id) == id.as_ref());
                let game = same.or_else(|| main.games.first()).cloned();
                match game {
                    Some(game) => main.choose_game(game, window, cx),
                    None => (main.chosen, main.status) = (None, None),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// What the user has done by itself once the newest versions are known.
    fn after_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (parasol, games) = (self.parasol.clone(), self.games.clone());
        let backed_up = cx.background_spawn(async move { parasol.back_up_daily() });
        cx.spawn(async move |main, cx| {
            if let Err(problem) = backed_up.await {
                let _ = main.update(cx, |main, cx| {
                    main.tell(problem.to_string(), true);
                    cx.notify();
                });
            }
        })
        .detach();
        if self.options.updates_alone && !self.outdated.is_empty() && self.busy.is_none() {
            let (mut outdated, done) = (self.outdated.clone(), l("Automatic updates are done."));
            self.run(
                l("Working...").into(),
                Then::Games,
                window,
                cx,
                move |parasol| {
                    let runs = |one: &Outdated| {
                        let game = games.iter().find(|game| game.id == one.game);
                        game.is_none_or(|game| parasol.state_of(game) != Running::No)
                    };
                    outdated.retain(|one| !runs(one));
                    parasol.update_all(&games, &outdated)?;
                    Ok(match outdated.is_empty() {
                        true => String::new(),
                        false => done.into(),
                    })
                },
            );
        }
    }

    pub(crate) fn choose_game(
        &mut self,
        game: Arc<Game>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.chosen.as_ref().is_none_or(|g| g.id != game.id) {
            self.write_note(cx);
            self.status = None;
            self.running = Running::No;
            let note = self.parasol.choice(&game.id).note;
            self.fields
                .note
                .update(cx, |field, cx| field.set(&note, window, cx));
            self.find.update(cx, |field, cx| field.set("", window, cx));
            self.scroll.set_offset(point(px(0.), px(0.)));
            self.scrolls.to_top();
            self.seek.update(cx, |field, cx| field.set("", window, cx));
            self.read_beside(game.clone(), cx);
            (self.open, self.cog, self.menu) = (None, None, None);
        }
        self.fields
            .name
            .update(cx, |field, cx| field.set(&game.name, window, cx));
        window.set_window_title(&format!("{} — Parasol", game.name));
        self.chosen = Some(game);
        self.read_status(window, cx);
        cx.notify();
    }

    /// Chosen by the user, and so shown again when Parasol next starts.
    pub(crate) fn pick_game(
        &mut self,
        game: Arc<Game>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.look.last.as_ref() != Some(&game.id) {
            let id = game.id.clone();
            self.keep_look(cx, |look| look.last = Some(id));
        }
        self.choose_game(game, window, cx);
    }

    fn place(&self) -> Place {
        let game = self.chosen.as_ref().map(|game| game.id.clone());
        (game, self.tab, self.open, self.at)
    }

    /// Keeps what is shown in mind, to come back to.
    fn leave_trail(&mut self) {
        const LONGEST: usize = 50;
        let here = self.place();
        let (trail, at) = &mut self.trail;
        if here.0.is_none() || trail.get(*at) == Some(&here) {
            return;
        }
        trail.truncate(*at + 1);
        trail.push(here);
        if trail.len() > LONGEST {
            trail.remove(0);
        }
        *at = trail.len() - 1;
    }

    /// Shows again what was shown before, or after.
    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.trail.1.checked_add_signed(by);
        let Some((at, (game, tab, open, page))) =
            at.and_then(|at| Some((at, self.trail.0.get(at)?.clone())))
        else {
            return;
        };
        let known = self.games.iter().find(|one| Some(&one.id) == game.as_ref());
        // One that is gone since is stepped over by what is chosen now.
        if let Some(game) = known.cloned() {
            self.choose_game(game, window, cx);
        }
        (self.tab, self.at) = (tab, page);
        self.open_section(open, window, cx);
        self.trail.1 = at;
        let here = self.place();
        self.trail.0[at] = here;
    }

    /// Files let go of over the window: a game's program, an add-on or a preset.
    fn drop_files(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        for path in paths {
            let end = path
                .extension()
                .map(|end| end.to_string_lossy().to_lowercase());
            let path = path.clone();
            match end.as_deref() {
                Some("addon" | "addon32" | "addon64") => self.work(
                    l("Working...").into(),
                    l("The addon is added.").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.add_addon(game, &path),
                ),
                Some("ini" | "txt") => self.work(
                    l("Working...").into(),
                    l("The preset is added.").into(),
                    Then::Status,
                    window,
                    cx,
                    move |parasol, game| parasol.add_preset(game, &path),
                ),
                None | Some("exe" | "appimage" | "x86_64" | "sh") if path.is_file() => {
                    match self.parasol.add(&path) {
                        Ok(()) => self.scan(window, cx),
                        Err(problem) => self.tell(problem.to_string(), true),
                    }
                }
                _ => {
                    let text = "{0} is not a game's program, an addon or a preset.";
                    self.tell(lf(text, &[&path.display()]), true);
                }
            }
        }
        cx.notify();
    }

    /// Writes the note once nothing was typed for a moment.
    fn note_edited(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.chosen.clone() else {
            return;
        };
        let text = self.fields.note.read(cx).text(cx);
        if text == self.parasol.choice(&game.id).note {
            // Set by the window itself, or typed back to what it was.
            self.unwritten = None;
            return;
        }
        self.unwritten = Some((game, text.clone()));
        cx.spawn(async move |main, cx| {
            cx.background_executor().timer(NOTED).await;
            let _ = main.update(cx, |main, cx| {
                if main.unwritten.as_ref().is_some_and(|(_, now)| *now == text) {
                    main.write_note(cx);
                }
            });
        })
        .detach();
    }

    fn write_note(&mut self, cx: &mut Context<Self>) {
        if let Some((game, text)) = self.unwritten.take() {
            self.mark(&game, cx, |c| c.note = text);
        }
    }

    /// Nothing here depends on these, so a store that does not answer is not a problem to tell.
    fn read_beside(&mut self, game: Arc<Game>, cx: &mut Context<Self>) {
        self.beside = Beside {
            id: game.id.clone(),
            ..Beside::default()
        };
        self.lines.clear();
        self.earned.reset(0);
        self.ask(&game, cx, |parasol, game| {
            let about = parasol.about(game).ok().flatten();
            move |main, _| main.beside.about = Some(about)
        });
        self.ask(&game, cx, |parasol, game| {
            let (engine, size) = parasol.build(game);
            let screenshots = parasol.screenshots(game);
            move |main, _| {
                (main.beside.engine, main.beside.size) = (engine, size);
                main.beside.screenshots = screenshots;
            }
        });
        self.ask(&game, cx, |parasol, game| {
            let beat = parasol.beat(game).ok().flatten();
            move |main, _| main.beside.beat = Some(beat)
        });
        self.ask(&game, cx, |parasol, game| {
            let news = parasol.news(game).unwrap_or_default();
            move |main, cx| {
                let pictures = news.iter().filter_map(|one| one.picture.clone());
                main.read_pictures(pictures.collect(), cx);
                main.beside.news = Some(news);
            }
        });
        self.ask(&game, cx, |parasol, game| {
            let all = parasol.achievements(game).unwrap_or_default();
            move |main, cx| {
                // Those to be earned often share one.
                let mut seen = BTreeSet::new();
                let pictures = all.iter().filter_map(|one| one.picture.clone());
                let pictures = pictures.filter(|url| seen.insert(url.clone()));
                main.read_pictures(pictures.collect(), cx);
                main.beside.achievements = Some(all);
                main.sort_achievements(cx);
            }
        });
        self.read_sessions(&game, cx);
    }

    fn read_changes(&self, game: &Arc<Game>, cx: &mut Context<Self>) {
        self.ask(game, cx, |parasol, game| {
            let changes = parasol.changes(game).unwrap_or_default();
            move |main, _| main.beside.changes = changes
        });
    }

    fn read_sessions(&self, game: &Arc<Game>, cx: &mut Context<Self>) {
        self.ask(game, cx, |parasol, game| {
            let sessions = parasol.sessions(game).unwrap_or_default();
            move |main, _| main.beside.sessions = sessions
        });
    }

    /// A few at once, shown as they come, for as long as their game is chosen. One that cannot
    /// be had is left out.
    fn read_pictures(&self, urls: Vec<String>, cx: &mut Context<Self>) {
        const AT_ONCE: usize = 8;
        let (parasol, id) = (self.parasol.clone(), self.beside.id.clone());
        cx.spawn(async move |main, cx| {
            for some in urls.chunks(AT_ONCE) {
                let (parasol, some) = (parasol.clone(), some.to_vec());
                let asked = cx.background_spawn(async move {
                    std::thread::scope(|scope| {
                        let asked: Vec<_> = some
                            .into_iter()
                            .map(|url| {
                                let parasol = &parasol;
                                scope.spawn(move || Some((parasol.picture(&url).ok()?, url)))
                            })
                            .collect();
                        let had = asked.into_iter().filter_map(|one| one.join().ok()?);
                        had.collect::<Vec<_>>()
                    })
                });
                let had = asked.await;
                let is_wanted = main.update(cx, |main, cx| {
                    let is_same = main.beside.id == id;
                    if is_same {
                        let had = had.into_iter().map(|(path, url)| (url, path));
                        main.beside.pictures.extend(had);
                        cx.notify();
                    }
                    is_same
                });
                if !is_wanted.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Changes how the window is laid out, and keeps it so.
    pub(crate) fn keep_look(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Look)) {
        change(&mut self.look);
        self.keep(cx);
    }

    pub(crate) fn keep_options(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Options),
    ) {
        change(&mut self.options);
        self.show_options(cx);
        self.keep(cx);
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if std::mem::replace(&mut self.is_keeping, true) {
            return;
        }
        // One at a time, or an older look may be written over a newer.
        cx.spawn(async move |main, cx| {
            loop {
                let Ok((parasol, look, options)) = main.read_with(cx, |main, _| {
                    let (look, options) = (main.look.clone(), main.options.clone());
                    (main.parasol.clone(), look, options)
                }) else {
                    return;
                };
                let written = (look.clone(), options.clone());
                let kept = cx.background_spawn(async move {
                    parasol.keep_look(written.0)?;
                    parasol.keep_options(written.1)
                });
                let kept = kept.await;
                let is_done = main.update(cx, |main, cx| {
                    let is_done = kept.is_err() || main.look == look && main.options == options;
                    main.is_keeping = !is_done;
                    if let Err(problem) = kept {
                        main.tell(problem.to_string(), true);
                        cx.notify();
                    }
                    is_done
                });
                if is_done.unwrap_or(true) {
                    return;
                }
            }
        })
        .detach();
    }

    fn ask<F: FnOnce(&mut Self, &mut Context<Self>) + Send + 'static>(
        &self,
        game: &Arc<Game>,
        cx: &mut Context<Self>,
        ask: impl FnOnce(&Parasol, &Game) -> F + Send + 'static,
    ) {
        let (parasol, game) = (self.parasol.clone(), game.clone());
        let id = game.id.clone();
        let asked = cx.background_spawn(async move { ask(&parasol, &game) });
        cx.spawn(async move |main, cx| {
            let told = asked.await;
            let _ = main.update(cx, |main, cx| {
                // Another game may have been chosen meanwhile.
                if main.beside.id == id {
                    told(main, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Changes what is kept of a game and does not change the game.
    pub(crate) fn mark(
        &mut self,
        game: &Arc<Game>,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Choice) + Send + 'static,
    ) {
        let (parasol, game) = (self.parasol.clone(), game.clone());
        let asked = cx.background_spawn(async move { parasol.choose(&game, change) });
        cx.spawn(async move |main, cx| {
            let result = asked.await;
            let _ = main.update(cx, |main, cx| {
                if let Err(problem) = result {
                    main.tell(problem.to_string(), true);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn read_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.chosen.clone() else {
            return;
        };
        self.read_changes(&game, cx);
        let parasol = self.parasol.clone();
        let id = game.id.clone();
        let asked = cx.background_spawn(async move {
            let running = parasol.state_of(&game);
            parasol.status(&game).map(|status| (status, running))
        });
        cx.spawn_in(window, async move |main, cx| {
            let status = asked.await;
            let _ = main.update_in(cx, |main, window, cx| {
                // Another game may have been chosen meanwhile.
                if main.chosen.as_ref().is_some_and(|g| g.id == id) {
                    match status {
                        Ok((status, running)) => {
                            main.running = running;
                            let arguments = status.arguments.clone().unwrap_or_default();
                            main.fields
                                .arguments
                                .update(cx, |field, cx| field.set(&arguments, window, cx));
                            let profile = status.profile.clone().unwrap_or_default();
                            main.profile
                                .update(cx, |field, cx| field.set(&profile, window, cx));
                            match status.is_modded() {
                                true => main.modded.insert(id.clone()),
                                false => main.modded.remove(&id),
                            };
                            main.outdated.retain(|one| one.game != id);
                            if let Some(game) = &main.chosen {
                                let outdated = main.parasol.outdated_in(game, &status);
                                main.outdated.extend(outdated);
                            }
                            main.status = Some(status);
                        }
                        Err(problem) => main.tell(problem.to_string(), true),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// `work` on the chosen game, away from the window's thread; one at a time.
    pub(crate) fn work(
        &mut self,
        doing: String,
        done: String,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Parasol, &Game) -> Result<()> + Send + 'static,
    ) {
        self.work_replacing(None, doing, done, then, window, cx, work);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "each is one thing the window says or does"
    )]
    fn work_replacing(
        &mut self,
        component: Option<Component>,
        doing: String,
        done: String,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Parasol, &Game) -> Result<()> + Send + 'static,
    ) {
        let Some(game) = self.chosen.clone().filter(|_| self.busy.is_none()) else {
            return;
        };
        self.run_replacing(component, doing, then, window, cx, move |parasol| {
            work(parasol, &game).map(|()| done)
        });
    }

    /// `work` on what it is about itself, which gives what to tell once it is done.
    pub(crate) fn run(
        &mut self,
        doing: String,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Parasol) -> Result<String> + Send + 'static,
    ) {
        if self.busy.is_none() {
            self.run_replacing(None, doing, then, window, cx, work);
        }
    }

    fn run_replacing(
        &mut self,
        component: Option<Component>,
        doing: String,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Parasol) -> Result<String> + Send + 'static,
    ) {
        self.begin(&doing, cx);
        let parasol = self.parasol.clone();
        let asked = cx.background_spawn(async move { work(&parasol) });
        cx.spawn_in(window, async move |main, cx| {
            let result = asked.await;
            let _ = main.update_in(cx, |main, window, cx| {
                main.busy = None;
                match result {
                    Ok(done) if done.is_empty() => {}
                    Ok(done) => main.tell(done, false),
                    Err(problem) => {
                        let occupied = matches!(problem, Error::Occupied(_));
                        main.tell(problem.to_string(), true);
                        if let Some(notice) = &mut main.notice {
                            notice.replace = component.filter(|_| occupied);
                        }
                    }
                }
                match then {
                    Then::Status => main.read_status(window, cx),
                    Then::Games => main.scan(window, cx),
                    Then::All => {
                        main.look = main.parasol.look();
                        main.options = main.parasol.options();
                        main.show_options(cx);
                        main.scan(window, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn install(
        &mut self,
        component: Component,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let guarded = self.chosen.as_ref().filter(|game| {
            !game.anticheat.is_empty() && !self.parasol.choice(&game.id).knows_guard
        });
        if let Some(game) = guarded {
            let names = game.anticheat.join(", ");
            let text = "{0} comes with {1}. Mods can get you banned if you play online.";
            self.tell(lf(text, &[&game.name, &names]), true);
            if let Some(notice) = &mut self.notice {
                notice.asks = Some(component);
            }
            cx.notify();
            return;
        }
        let name = component.name().to_string();
        self.work_replacing(
            Some(component.clone()),
            lf("Installing {0}…", &[&name]),
            lf("{0} is installed", &[&name]),
            Then::Status,
            window,
            cx,
            move |parasol, game| parasol.install(game, &component, replace),
        );
    }

    /// The user goes on in a game with an anti-cheat, and is not asked again for it.
    fn know_guard(&mut self, component: Component, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.chosen.clone() else {
            return;
        };
        match self.parasol.choose(&game, |c| c.knows_guard = true) {
            Ok(()) => self.install(component, false, window, cx),
            Err(problem) => self.tell(problem.to_string(), true),
        }
        cx.notify();
    }

    pub(crate) fn remove(
        &mut self,
        component: Component,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = component.name().to_string();
        self.work(
            lf("Uninstalling {0}…", &[&name]),
            lf("{0} removed", &[&name]),
            Then::Status,
            window,
            cx,
            move |parasol, game| parasol.remove(game, &component),
        );
    }

    pub(crate) fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Choice) + Send + 'static,
    ) {
        self.work(
            l("Working...").into(),
            l("Saved.").into(),
            Then::Games,
            window,
            cx,
            move |parasol, game| parasol.choose(game, change),
        );
    }

    pub(crate) fn keep_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.profile.read(cx).text(cx).trim().to_string();
        self.work(
            l("Working...").into(),
            l("Saved.").into(),
            Then::Status,
            window,
            cx,
            move |parasol, game| parasol.choose(game, |c| c.profile = Some(text)),
        );
    }

    pub(crate) fn pick_file(
        window: &mut Window,
        cx: &mut Context<Self>,
        prompt: &'static str,
        picked: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        Self::pick(false, window, cx, prompt, picked);
    }

    /// A folder when `is_folder`, else a file.
    pub(crate) fn pick(
        is_folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        prompt: &'static str,
        picked: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: !is_folder,
            directories: is_folder,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |main, cx| {
            let answer = asked.await;
            let _ = main.update_in(cx, |main, window, cx| match answer {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        picked(main, path, window, cx);
                    }
                }
                Ok(Err(problem)) => {
                    main.tell(lf("The file dialog did not open: {0}", &[&problem]), true);
                    cx.notify();
                }
                _ => {}
            });
        })
        .detach();
    }

    pub(crate) fn add_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::pick_file(window, cx, l("Add Game"), |main, path, window, cx| {
            match main.parasol.add(&path) {
                Ok(()) => main.scan(window, cx),
                Err(problem) => main.tell(problem.to_string(), true),
            }
            cx.notify();
        });
    }

    pub(crate) fn pick_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::pick_file(window, cx, l("Choose"), |main, path, window, cx| {
            main.change(window, cx, |c| c.executable = Some(path));
        });
    }

    pub(crate) fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.tell(l("Copied."), false);
        cx.notify();
    }

    fn install_update(&mut self, cx: &mut Context<Self>) {
        let (Some(update), Some(image)) = (self.update.clone(), update::image()) else {
            return;
        };
        self.begin(l("Downloading the new Parasol…"), cx);
        let asked = cx.background_spawn(async move { update::install(&update, &image) });
        cx.spawn(async move |main, cx| {
            let result = asked.await;
            let _ = main.update(cx, |main, cx| {
                main.busy = None;
                match result {
                    Ok(()) => {
                        main.update = None;
                        main.tell(
                            l("Parasol is updated. Restart it to use the new one."),
                            false,
                        );
                    }
                    Err(problem) => main.tell(problem.to_string(), true),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn bar(&self, t: &Theme, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (text, ground, ink) = match (&self.busy, &self.notice) {
            (Some(busy), _) => (busy.clone(), t.action.ground, t.action.ink),
            (None, Some(notice)) if notice.is_problem => (notice.text.clone(), t.bad_ground, t.bad),
            (None, Some(notice)) => (notice.text.clone(), t.card_hover, t.good),
            (None, None) => return None,
        };
        let replace = self.notice.as_ref().and_then(|n| n.replace.clone());
        let asks = self.notice.as_ref().and_then(|n| n.asks.clone());
        let can_close = self.busy.is_none();
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(20.))
                .h(px(NOTICE))
                .flex_none()
                .bg(ground)
                .text_color(ink)
                .text_size(px(13.))
                .child(div().flex_1().min_w_0().line_clamp(2).child(text))
                .when_some(replace, |d, component| {
                    d.child(
                        Button::new("replace", l("Back up and install")).on_click(cx.listener(
                            move |main, _, window, cx| {
                                main.install(component.clone(), true, window, cx)
                            },
                        )),
                    )
                })
                .when_some(asks, |d, component| {
                    d.child(Button::new("go-on", l("Continue")).on_click(cx.listener(
                        move |main, _, window, cx| {
                            main.know_guard(component.clone(), window, cx);
                        },
                    )))
                })
                .when(can_close, |d| {
                    d.child(
                        Button::new("close-notice", l("Dismiss")).on_click(cx.listener(
                            |main, _, _, cx| {
                                main.notice = None;
                                cx.notify();
                            },
                        )),
                    )
                }),
        )
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.leave_trail();
        // What had the keys may be gone from the window by the next frame.
        cx.on_next_frame(window, |main, window, cx| {
            if !main.ground.contains_focused(window, cx) {
                window.focus(&main.ground, cx);
            }
        });
        let t = Theme::now();
        let window = window.viewport_size();
        let (width, height) = (f32::from(window.width), f32::from(window.height));
        let is_settings = self.open == Some(Section::Settings);
        let side = self.side_size(width);
        // What the bars leave; one of those told of now and then takes its part of it.
        let bars = [
            self.is_editing && !is_settings,
            self.update.is_some(),
            self.busy.is_some() || self.notice.is_some(),
        ];
        let bars = bars.into_iter().filter(|is| *is).count() as f32 * NOTICE;
        let size = (width - side.1, height - TOP - BOTTOM - bars);
        let is_open = self.menu.is_some();
        let update = self.update.as_ref().map(|u| u.version.clone());
        div()
            .track_focus(&self.ground)
            .size_full()
            .flex()
            .flex_col()
            .bg(t.window)
            .text_color(t.ink)
            .font_family(cx.global::<Fonts>().text.clone())
            .text_size(px(14.))
            .line_height(px(20.))
            .on_action(|_: &Next, window, cx| window.focus_next(cx))
            .on_action(|_: &Previous, window, cx| window.focus_prev(cx))
            .on_action(cx.listener(|main, _: &Close, window, cx| {
                let was_open = main.menu.take().is_some() | main.catches.take().is_some();
                match (was_open, main.is_editing) {
                    (true, _) => cx.notify(),
                    _ if main.cog.take().is_some() => cx.notify(),
                    (_, true) if main.open.is_none() => {
                        main.is_editing = false;
                        cx.notify();
                    }
                    _ => main.open_section(None, window, cx),
                }
            }))
            .on_action(cx.listener(|main, _: &Back, window, cx| main.step(-1, window, cx)))
            .on_action(cx.listener(|main, _: &Forward, window, cx| main.step(1, window, cx)))
            .on_action(cx.listener(|main, _: &Up, window, cx| main.walk(Way::Up, window, cx)))
            .on_action(cx.listener(|main, _: &Down, window, cx| main.walk(Way::Down, window, cx)))
            .on_action(cx.listener(|main, _: &Left, window, cx| main.walk(Way::Left, window, cx)))
            .on_action(cx.listener(|main, _: &Right, window, cx| main.walk(Way::Right, window, cx)))
            .on_action(cx.listener(|main, _: &NextTab, window, cx| {
                main.step_section(1, window, cx);
            }))
            .on_action(cx.listener(|main, _: &PreviousTab, window, cx| {
                main.step_section(-1, window, cx);
            }))
            .on_action(cx.listener(|main, _: &Refresh, window, cx| {
                if main.busy.is_none() {
                    main.refresh(window, cx);
                }
            }))
            .on_action(cx.listener(|main, _: &widgets::Settings, window, cx| {
                main.turn_settings(window, cx);
            }))
            .on_action(cx.listener(|main, _: &Quit, window, _| main.quit(window)))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|main, _, window, cx| main.step(-1, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|main, _, window, cx| main.step(1, window, cx)),
            )
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_2().border_color(t.accent))
            .on_drop(cx.listener(|main, files: &ExternalPaths, window, cx| {
                main.drop_files(files.paths(), window, cx);
            }))
            .on_action(cx.listener(|main, _: &Find, window, cx| {
                let field = match main.open {
                    Some(Section::Settings) => &main.fields.setting,
                    _ => &main.search,
                };
                let focus = field.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
            }))
            .when(self.is_dragging, |d| {
                d.cursor_ew_resize()
                    .on_mouse_move(cx.listener(|main, event: &MouseMoveEvent, _, cx| {
                        let at = f32::from(event.position.x);
                        let look = &mut main.look;
                        match look.layout {
                            Layout::Spotlight => look.columns = Some(columns_at(at, look.covers)),
                            Layout::Tabs => look.list_width = Some(at as u16),
                        }
                        cx.notify();
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|main, _: &MouseUpEvent, _, cx| {
                            main.is_dragging = false;
                            main.keep_look(cx, |_| {});
                        }),
                    )
            })
            .child(self.top(&t, width, cx))
            .when_some(update, |d, version| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(20.))
                        .h(px(NOTICE))
                        .flex_none()
                        .bg(t.update.ground)
                        .text_color(t.update.ink)
                        .child(
                            div()
                                .flex_1()
                                .child(lf("Parasol {0} is available", &[&version])),
                        )
                        .child(
                            Button::new("update", l("Update"))
                                .primary()
                                .enabled(self.busy.is_none())
                                .on_click(cx.listener(|main, _, _, cx| main.install_update(cx))),
                        ),
                )
            })
            .when(!is_settings, |d| d.children(self.edit_bar(&t, NOTICE, cx)))
            .child({
                let body = div().relative().flex().flex_1().min_h_0();
                match is_settings {
                    true => body.child(self.settings(&t, width, cx)),
                    false => body
                        .child(self.side(&t, side, cx))
                        .child(self.page(&t, size, cx))
                        .children(self.panel(&t, width, cx)),
                }
            })
            .children(self.bar(&t, cx))
            .child(self.bottom(&t))
            .children(self.game_menu(&t, cx))
            .children(self.group_menu(&t, cx))
            .when(is_open, |d| {
                let close = cx.listener(|main, _, _, cx| {
                    main.menu = None;
                    cx.notify();
                });
                let around = div().id("around").absolute().inset_0().occlude();
                d.child(deferred(around.on_click(close)).with_priority(1))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use parasol_core::base::dirs::Dirs;
    use parasol_core::games::Kind;
    use parasol_core::settings::Order;

    fn window(cx: &mut TestAppContext, home: &std::path::Path) -> gpui::WindowHandle<Main> {
        cx.update(crate::install);
        let game = home.join("My Game/game.exe");
        std::fs::create_dir_all(game.parent().unwrap()).unwrap();
        std::fs::write(&game, "").unwrap();
        let parasol = Arc::new(Parasol::new(Dirs::under(home)).unwrap());
        parasol.add(&game).unwrap();
        let window = cx.add_window(|window, cx| Main::new(parasol, window, cx));
        cx.run_until_parked();
        window
            .update(cx, |main, window, cx| main.show("My Game", window, cx))
            .unwrap();
        cx.run_until_parked();
        window
    }

    #[gpui::test]
    fn a_game_is_listed_corrected_and_forgotten(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        window
            .update(cx, |main, window, cx| {
                assert_eq!(main.chosen.as_ref().unwrap().kind, Kind::Windows);
                assert_eq!(main.status.as_ref().unwrap().parts.len(), 3);
                main.change(window, cx, |c| c.kind = Some(Kind::Native));
                assert!(main.busy.is_some());
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |main, window, cx| {
                assert!(main.busy.is_none());
                assert_eq!(main.chosen.as_ref().unwrap().kind, Kind::Native);
                assert!(main.status.as_ref().unwrap().parts.is_empty());
                let nothing = String::new;
                main.work(nothing(), nothing(), Then::Games, window, cx, |p, g| {
                    p.forget(g)
                });
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |main, _, _| {
                assert!(main.games.iter().all(|g| g.name != "My Game"));
            })
            .unwrap();
    }

    #[gpui::test]
    fn every_section_is_drawn_for_each_kind_of_game(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        for kind in [Kind::Windows, Kind::Native] {
            window
                .update(cx, |main, window, cx| {
                    main.change(window, cx, move |c| c.kind = Some(kind));
                })
                .unwrap();
            cx.run_until_parked();
            for (component, _) in [(Component::ReShade, 0), (Component::RenoDx, 0)] {
                for cog in [Cog::Info, Cog::Settings] {
                    window
                        .update(cx, |main, window, cx| {
                            main.open_section(Some(Section::Components), window, cx);
                            main.cog = Some((component.clone(), cog));
                        })
                        .unwrap();
                    cx.run_until_parked();
                }
            }
            for section in Section::ALL {
                window
                    .update(cx, |main, window, cx| {
                        assert_eq!(main.chosen.as_ref().unwrap().kind, kind);
                        main.show_section(section.name(), window, cx);
                        assert!(main.open == Some(section) && main.status.is_some());
                    })
                    .unwrap();
                cx.run_until_parked();
            }
        }
    }

    #[gpui::test]
    fn a_hidden_game_leaves_the_list_and_a_favourite_is_kept(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        window
            .update(cx, |main, _, cx| {
                let game = main.chosen.clone().unwrap();
                main.mark(&game, cx, |c| (c.is_favourite, c.is_hidden) = (true, true));
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |main, _, cx| {
                let shown = |main: &mut Main, shown| {
                    main.shown = shown;
                    main.listed(cx).iter().any(|g| g.name == "My Game")
                };
                assert!(!shown(main, Shown::All) && !shown(main, Shown::Favourites));
                assert!(shown(main, Shown::Hidden));
                let id = main.chosen.as_ref().unwrap().id.clone();
                assert!(main.parasol.choice(&id).is_favourite);
            })
            .unwrap();
    }

    #[gpui::test]
    fn what_was_shown_is_come_back_to(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        for section in [Section::Shaders, Section::Addons] {
            window
                .update(cx, |main, window, cx| {
                    main.open_section(Some(section), window, cx);
                })
                .unwrap();
            cx.run_until_parked();
        }
        let step = |cx: &mut TestAppContext, by| {
            window
                .update(cx, |main, window, cx| main.step(by, window, cx))
                .unwrap();
            cx.run_until_parked();
            window.read_with(cx, |main, _| main.open).unwrap()
        };
        assert_eq!(step(cx, -1), Some(Section::Shaders));
        assert_eq!(step(cx, -1), None);
        assert_eq!(step(cx, 1), Some(Section::Shaders));
        assert_eq!(step(cx, 1), Some(Section::Addons));
        assert_eq!(step(cx, 1), Some(Section::Addons));
    }

    #[gpui::test]
    fn the_tabs_are_gone_through_and_the_one_shown_is_kept(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        let main = window.root(cx).unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        cx.simulate_resize(gpui::size(px(1440.), px(1000.)));
        let click = |cx: &mut gpui::VisualTestContext, name: &str| {
            crate::widgets::PLACES.take();
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            let places = crate::widgets::PLACES.take();
            let at = places.get(name);
            let at = at.unwrap_or_else(|| panic!("{name} is not shown")).center();
            cx.simulate_click(at, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        let state =
            |cx: &gpui::VisualTestContext| main.read_with(cx, |main, _| (main.tab, main.open));
        click(&mut cx, "Spotlight");
        click(&mut cx, "Tabs");
        assert!(main.read_with(&cx, |main, _| main.is_tabs()));
        for section in Section::ALL.into_iter().filter(|one| one.is_tab()) {
            let is_there = main.read_with(&cx, |main, _| {
                Section::of(main.chosen.as_ref().unwrap()).contains(&section)
            });
            if is_there && section != Section::Components {
                click(&mut cx, section.name());
                assert_eq!(state(&cx), (section, None));
            }
        }
        // What is no tab lies over the page, and leaves the tab as it is.
        click(&mut cx, "Game settings");
        assert_eq!(state(&cx), (Section::Management, Some(Section::Game)));
        click(&mut cx, "Game settings");
        assert_eq!(state(&cx).1, None);
        click(&mut cx, "Overview");
        for _ in 0..2 {
            click(&mut cx, "Info");
        }
        assert!(main.read_with(&cx, |main, _| main.cog.is_none()));
        main.update_in(&mut cx, |main, window, cx| main.step(-1, window, cx));
        assert_eq!(state(&cx).0, Section::Management);
        click(&mut cx, "Shaders");
        let kept = Parasol::new(Dirs::under(home.path())).unwrap().look();
        assert_eq!(
            (kept.layout, kept.tab.as_deref()),
            (Layout::Tabs, Some("Shaders"))
        );
        click(&mut cx, "Tabs");
        click(&mut cx, "Spotlight");
        assert!(!main.read_with(&cx, |main, _| main.is_tabs()));
    }

    #[gpui::test]
    fn the_keys_go_through_games_and_sections_in_both_layouts(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        for name in ["Alpha", "Beta", "Gamma"] {
            let program = home.path().join(name).join("game.exe");
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            std::fs::write(&program, "").unwrap();
            let add = |main: &mut Main, window: &mut Window, cx: &mut Context<Main>| {
                main.parasol.add(&program).unwrap();
                main.scan(window, cx);
            };
            window.update(cx, add).unwrap();
            cx.run_until_parked();
        }
        let main = window.root(cx).unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        for layout in [Layout::Spotlight, Layout::Tabs] {
            main.update_in(&mut cx, |main, window, cx| {
                main.keep_look(cx, |look| (look.order, look.layout) = (Order::Name, layout));
                main.show("Alpha", window, cx);
            });
            cx.run_until_parked();
            let name = |cx: &gpui::VisualTestContext| {
                main.read_with(cx, |main, _| main.chosen.as_ref().unwrap().name.clone())
            };
            let (next, back) = match layout {
                Layout::Spotlight => ("right", "left"),
                Layout::Tabs => ("down", "up"),
            };
            cx.simulate_keystrokes(next);
            assert_eq!(name(&cx), "Beta", "{layout:?}");
            cx.simulate_keystrokes(&format!("{next} {back} {back}"));
            assert_eq!(name(&cx), "Alpha", "{layout:?}");
            main.update_in(&mut cx, |main, window, cx| {
                main.open_section(Some(Section::Extras), window, cx);
            });
            cx.simulate_keystrokes("ctrl-tab");
            let shown = main.read_with(&cx, |main, _| (main.open, main.tab));
            match layout {
                Layout::Spotlight => assert_eq!(shown.0, Some(Section::Dlss)),
                Layout::Tabs => assert_eq!(shown, (None, Section::Dlss)),
            }
            // What is typed in is not walked through.
            cx.simulate_keystrokes("escape ctrl-f up right left");
            assert_eq!(name(&cx), "Alpha", "{layout:?}");
            // Down leaves the search for the first it found.
            cx.simulate_input("gam");
            cx.simulate_keystrokes("down");
            assert_eq!(name(&cx), "Gamma", "{layout:?}");
            main.update_in(&mut cx, |main, window, cx| {
                main.search
                    .update(cx, |field, cx| field.set("", window, cx));
            });
            cx.simulate_keystrokes("ctrl-,");
            let open = main.read_with(&cx, |main, _| main.open);
            assert_eq!(open, Some(Section::Settings));
            cx.simulate_keystrokes("ctrl-,");
            main.update_in(&mut cx, |main, window, cx| window.focus(&main.ground, cx));
        }
    }

    #[gpui::test]
    fn the_bar_above_keeps_its_buttons_in_the_window(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        let main = window.root(cx).unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        let id = main.read_with(&cx, |main, _| main.chosen.as_ref().unwrap().id.clone());
        for width in [960., 1100., 1240., 1400.] {
            for is_old in [false, true] {
                cx.simulate_resize(gpui::size(px(width), px(800.)));
                main.update(&mut cx, |main, cx| {
                    main.checked = Some(Instant::now());
                    main.outdated = match is_old {
                        true => vec![Outdated {
                            game: id.clone(),
                            component: Component::ReShade,
                        }],
                        false => Vec::new(),
                    };
                    cx.notify();
                });
                crate::widgets::PLACES.take();
                cx.update(|window, _| window.refresh());
                cx.run_until_parked();
                let end = crate::widgets::PLACES.take()["Settings"].right();
                assert!(end <= px(width), "{end:?} of {width}, {is_old}");
            }
        }
    }

    #[gpui::test]
    fn files_let_go_over_the_window_are_told_apart(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        let other = home.path().join("Other Game/other.exe");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(&other, "").unwrap();
        window
            .update(cx, |main, window, cx| {
                main.drop_files(&[other, "/x/readme.pdf".into()], window, cx);
                assert!(main.notice.as_ref().unwrap().text.contains("readme.pdf"));
            })
            .unwrap();
        cx.run_until_parked();
        let has = window.read_with(cx, |main, _| {
            main.games.iter().any(|game| game.name == "Other Game")
        });
        assert!(has.unwrap());
    }

    #[gpui::test]
    fn a_menu_opens_chooses_and_closes_by_the_mouse(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        let main = window.root(cx).unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        cx.simulate_resize(gpui::size(px(1440.), px(900.)));
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, name: &'static str| {
            crate::widgets::PLACES.take();
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            let places = crate::widgets::PLACES.take();
            let at = places.get(name);
            let at = at.unwrap_or_else(|| panic!("{name} is not shown")).center();
            cx.simulate_click(at, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        let state = |cx: &mut gpui::VisualTestContext| {
            main.read_with(cx, |main, _| (main.menu, main.look.order))
        };
        click(&mut cx, "Last played");
        assert_eq!(state(&mut cx), (Some(Menu::Order), Order::Played));
        click(&mut cx, "Name");
        assert_eq!(state(&mut cx), (None, Order::Name));
        click(&mut cx, "Launch options");
        assert_eq!(state(&mut cx).0, Some(Menu::Launch));
        // Pressed again, or anywhere else, it closes and nothing under it is pressed.
        click(&mut cx, "Launch options");
        assert_eq!(state(&mut cx).0, None);
        click(&mut cx, "Settings");
        let open = main.read_with(&cx, |main, _| main.open);
        assert_eq!(open, Some(Section::Settings));
    }

    #[gpui::test]
    fn every_page_of_the_settings_is_drawn_and_searched(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        for page in Page::ALL {
            window
                .update(cx, |main, window, cx| {
                    main.open_section(Some(Section::Settings), window, cx);
                    main.at = page;
                    cx.notify();
                })
                .unwrap();
            cx.run_until_parked();
        }
        for text in ["screenshot", "nothing has this"] {
            window
                .update(cx, |main, window, cx| {
                    let field = main.fields.setting.clone();
                    field.update(cx, |field, cx| field.set(text, window, cx));
                })
                .unwrap();
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn a_key_a_theme_and_a_language_are_chosen_and_kept(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        window
            .update(cx, |main, window, cx| {
                main.open_section(Some(Section::Settings), window, cx);
                main.at = Page::ReShade;
                main.catches = Some(crate::settings::Catches::Overlay);
                window.focus(&main.key_box.clone(), cx);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        // One that only holds is waited out.
        cx.simulate_keystrokes(window.into(), "ctrl-shift-f10");
        window
            .update(cx, |main, _, cx| {
                assert_eq!(main.catches, None);
                main.keep_options(cx, |options| {
                    options.theme = Some("Ember".into());
                    options.language = Some("de".into());
                });
                assert_eq!(l("Settings"), "Einstellungen");
            })
            .unwrap();
        cx.run_until_parked();
        let kept = Parasol::new(Dirs::under(home.path())).unwrap().options();
        assert_eq!(kept.reshade.overlay.unwrap().written(), "121,1,1,0");
        assert_eq!(kept.theme.as_deref(), Some("Ember"));
    }

    #[gpui::test]
    fn a_games_menu_marks_it_and_its_note_is_kept(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        let main = window.root(cx).unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        cx.simulate_resize(gpui::size(px(1440.), px(900.)));
        let game = main.read_with(&cx, |main, _| main.chosen.clone().unwrap());
        main.update(&mut cx, |main, cx| {
            main.point_at(game.clone(), point(px(100.), px(100.)), cx);
        });
        main.update_in(&mut cx, |main, window, cx| {
            main.pick_game(game.clone(), window, cx);
        });
        crate::widgets::PLACES.take();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let kept = Parasol::new(Dirs::under(home.path())).unwrap().look();
        assert_eq!(kept.last.as_ref(), Some(&game.id));
        let places = crate::widgets::PLACES.take();
        let at = places.get("Favourite");
        let at = at.unwrap_or_else(|| panic!("{:?}", places.keys())).center();
        cx.simulate_click(at, gpui::Modifiers::none());
        cx.run_until_parked();
        main.update_in(&mut cx, |main, window, cx| {
            assert_eq!(main.menu, None);
            assert!(main.parasol.choice(&game.id).is_favourite);
            main.show_section(Section::Notes.name(), window, cx);
            let note = main.fields.note.clone();
            note.update(cx, |note, cx| {
                note.set("Lever left of the door", window, cx)
            });
            main.note_edited(cx);
        });
        cx.executor().advance_clock(NOTED * 2);
        cx.run_until_parked();
        let kept = Parasol::new(Dirs::under(home.path())).unwrap();
        assert_eq!(kept.choice(&game.id).note, "Lever left of the door");
    }

    #[gpui::test]
    fn the_page_is_drawn_while_it_is_changed(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        let main = window.root(cx).unwrap();
        let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
        for width in [1000., 1500., 3000.] {
            cx.simulate_resize(gpui::size(px(width), px(1200.)));
            main.update(&mut cx, |main, cx| {
                main.is_editing = true;
                main.keep_look(cx, |look| {
                    use crate::cards::{Card, Column, put};
                    look.opened_cards.insert(Card::Notes.name().into());
                    put(look, Card::Notes, Column::Left, None);
                });
            });
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn a_collection_is_made_filled_and_shown_and_a_card_closed(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        let id = window
            .update(cx, |main, window, cx| {
                main.naming
                    .update(cx, |field, cx| field.set("Slow", window, cx));
                main.keep_collection(window, cx);
                assert_eq!(main.open, Some(Section::Collections));
                let id = main.chosen.as_ref().unwrap().id.clone();
                main.collection = Some("Slow".into());
                assert!(main.listed(cx).is_empty());
                let inside = id.clone();
                main.keep_look(cx, |look| {
                    look.collections[0].games.insert(inside);
                    look.closed_cards
                        .insert(crate::cards::Card::News.name().into());
                });
                assert_eq!(main.listed(cx).len(), 1);
                assert!(!main.has_card(crate::cards::Card::News));
                main.name_collection(Some("Slow".into()), window, cx);
                main.naming
                    .update(cx, |field, cx| field.set("Slower", window, cx));
                main.keep_collection(window, cx);
                assert_eq!(main.collection.as_deref(), Some("Slower"));
                id
            })
            .unwrap();
        cx.run_until_parked();
        let kept = Parasol::new(Dirs::under(home.path())).unwrap().look();
        assert_eq!(kept.collections[0].name, "Slower");
        assert!(kept.collections[0].games.contains(&id));

        assert!(kept.closed_cards.contains("News"));
    }

    #[gpui::test]
    fn a_failure_is_told_and_replacing_is_offered(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let window = window(cx, home.path());
        window
            .update(cx, |main, window, cx| {
                main.work_replacing(
                    Some(Component::ReShade),
                    "Installing…".into(),
                    "Done".into(),
                    Then::Status,
                    window,
                    cx,
                    |_, _| Err(Error::Occupied(vec!["dxgi.dll".into()])),
                );
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |main, _, _| {
                let notice = main.notice.as_ref().unwrap();
                assert!(notice.is_problem && notice.text.contains("dxgi.dll"));
                assert_eq!(notice.replace, Some(Component::ReShade));
            })
            .unwrap();
    }
}
