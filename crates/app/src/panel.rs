//! The panel that slides over the page: what one of its tiles opens.

use crate::cards::stacks;
use crate::lang::{l, lf};
use crate::page::{columns, row};
use crate::theme::Theme;
use crate::view::Main;
use crate::widgets::{Button, dim, grid};
use gpui::{
    Animation, AnimationExt, Context, Div, FontWeight, InteractiveElement, ParentElement,
    StatefulInteractiveElement, Styled, div, ease_out_quint, px,
};
use parasol_core::games::{Game, Kind};
use parasol_core::parasol::Status;
use std::sync::Arc;
use std::time::Duration;

/// Between the cards of a section.
const BETWEEN: f32 = 14.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Components,
    /// OptiScaler, and what else is not for every game.
    Extras,
    /// What runs a game of Steam's.
    Proton,
    Dlss,
    Shaders,
    Addons,
    Presets,
    /// Of the native ReShade.
    Profile,
    Management,
    Game,
    Screenshots,
    /// Covers or banners to choose from.
    Artwork,
    /// Of every game.
    Collections,
    /// The user's own.
    Notes,
    /// Of no game: the window's own, and every mod there is.
    Settings,
    Mods,
}

impl Section {
    /// Those of a game, one after the other.
    pub const ALL: [Section; 10] = [
        Section::Components,
        Section::Extras,
        Section::Proton,
        Section::Dlss,
        Section::Shaders,
        Section::Addons,
        Section::Presets,
        Section::Profile,
        Section::Management,
        Section::Game,
    ];

    /// In English, and so in `l`.
    pub fn name(self) -> &'static str {
        match self {
            Section::Components => "Components",
            Section::Shaders => "Shaders",
            Section::Addons => "Addons",
            Section::Presets => "Presets",
            Section::Extras => "Extras",
            Section::Proton => "Proton",
            Section::Management => "Management",
            Section::Collections => "Manage collections",
            Section::Dlss => "DLSS / Streamline",
            Section::Profile => "Profile name",
            Section::Game => "Game settings",
            Section::Screenshots => "Screenshots",
            Section::Artwork => "Artwork",
            Section::Notes => "Your notes for this game",
            Section::Settings => "Settings",
            Section::Mods => "Available Mods",
        }
    }

    /// Whether it is a tab of `Layout::Tabs`; the others lie over the page there too.
    pub fn is_tab(self) -> bool {
        self != Section::Game && Self::ALL.contains(&self)
    }

    /// Those that have something for this game.
    pub fn of(game: &Game) -> Vec<Self> {
        let is_windows = game.kind == Kind::Windows;
        let has = |section: &Self| match section {
            Section::Extras | Section::Dlss | Section::Proton => is_windows,
            Section::Profile => !is_windows,
            _ => true,
        };
        Self::ALL.into_iter().filter(has).collect()
    }
}

impl Main {
    pub(crate) fn section(
        &self,
        t: &Theme,
        open: Section,
        game: &Arc<Game>,
        status: &Status,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        match open {
            Section::Shaders => self.shaders(t, status, cx),
            Section::Addons => self.addons(t, game, status, cx),
            Section::Presets => self.presets(t, status, cx),
            Section::Extras => self.extras(t, game, status, width, cx),
            Section::Management => self.setup_management(t, game, cx),
            Section::Proton => self.proton(t, cx),
            Section::Dlss => self.dlss(t, game, status, cx),
            Section::Profile => self.profile_card(t, cx),
            Section::Game => stacks(self.setup(t, game, status, cx), 1, BETWEEN),
            _ => {
                let cards = self.components(t, game, status, cx);
                grid(columns(width, 290., cards.len())).children(cards)
            }
        }
    }

    /// Over everything between the bars, which is `width` wide.
    pub(crate) fn panel(&self, t: &Theme, width: f32, cx: &mut Context<Self>) -> Option<Div> {
        const PADDING: f32 = 24.;
        // The settings have the whole window.
        let open = self.open.filter(|open| *open != Section::Settings)?;
        if self.is_tabs() && Section::ALL.contains(&open) {
            return None;
        }
        let wide = (width * 0.62).clamp(560., 980.).min(width);
        let game = self.chosen.clone();
        let of_game = game.as_ref().zip(self.status.as_ref());
        let sections = of_game.map(|(game, _)| Section::of(game));
        let sections = sections.unwrap_or_default();
        let nth = sections.iter().position(|one| *one == open);
        let holds = match open {
            Section::Mods => self.all_mods(t, cx),
            Section::Collections => self.manager(t, cx),
            Section::Screenshots => match self.beside.screenshots.len() {
                0 => dim(
                    t,
                    l("No screenshots of this game yet. Press F12 to take one in Steam."),
                ),
                _ => self.shots(t, usize::MAX, wide - 2. * PADDING),
            },
            Section::Artwork => self.artwork(t, wide - 2. * PADDING, cx),
            Section::Notes => {
                of_game?;
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(dim(t, l("Only you see these.")))
                    .child(div().h(px(320.)).child(self.fields.note.clone()))
            }
            _ => {
                nth?;
                let (game, status) = of_game?;
                match &self.cog {
                    Some(cog) => stacks(self.cog_view(t, game, status, cog, cx), 1, BETWEEN),
                    None => self.section(t, open, game, status, wide - 2. * PADDING, cx),
                }
            }
        };
        let cog = self.cog.as_ref().zip(self.status.as_ref());
        let back = cog.is_some().then(|| {
            Button::new("back", l(open.name()))
                .with_icon("left")
                .tip(l("Back"))
                .on_click(cx.listener(|main, _, _, cx| {
                    main.cog = None;
                    cx.notify();
                }))
        });
        let title = cog.map_or_else(
            || l(open.name()).to_string(),
            |((component, _), status)| Self::cog_name(status, component),
        );
        let beside = |step: usize| {
            let nth = nth.filter(|_| cog.is_none())?;
            sections.get((nth + step) % sections.len()).copied()
        };
        let arrow = |icon: &'static str, text: &'static str, to: Section| {
            Button::icon(icon, icon, lf(text, &[&l(to.name())])).on_click(cx.listener(
                move |main, _, window, cx| {
                    main.open_section(Some(to), window, cx);
                },
            ))
        };
        let arrows = [
            beside(sections.len().max(1) - 1).map(|to| arrow("left", "Previous: {0}", to)),
            beside(1).map(|to| arrow("right", "Next: {0}", to)),
        ];
        let close = Button::icon("close-panel", "close", l("Close"))
            .on_click(cx.listener(|main, _, window, cx| main.open_section(None, window, cx)));
        let title = div()
            .flex_1()
            .text_size(px(20.))
            .line_height(px(28.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title);
        let sheet = div()
            .id("sheet")
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(wide))
            .flex()
            .flex_col()
            .occlude()
            .bg(t.side)
            .border_l_1()
            .border_color(t.line)
            .child(
                row()
                    .flex_none()
                    .px(px(PADDING))
                    .pt(px(20.))
                    .pb(px(14.))
                    .children(back)
                    .child(title)
                    .children(arrows.into_iter().flatten())
                    .child(close),
            )
            .child(
                // Each has a place of its own to be scrolled to.
                div()
                    .id(open.name())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(PADDING))
                    .pt(px(4.))
                    .pb(px(32.))
                    .child(holds),
            );
        let slide = Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint());
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("shade")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(t.shade)
                        .on_click(cx.listener(|main, _, window, cx| {
                            main.open_section(None, window, cx);
                        })),
                )
                .child(sheet.with_animation("slide", slide, move |sheet, done| {
                    sheet.right(px((done - 1.) * wide))
                }))
                .overflow_hidden(),
        )
    }
}
