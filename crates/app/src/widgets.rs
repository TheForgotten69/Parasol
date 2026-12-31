use crate::theme::{Fonts, Paint, Theme, corner, text};
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, App, AppContext, ClickEvent, Context, Div,
    ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, KeyBinding, NoAction, ObjectFit,
    ParentElement, Pixels, Render, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, StyledImage, Svg, Toggled, Window, actions, div, hsla, img,
    prelude::FluentBuilder, px, relative, svg,
};
use parasol_core::games::Game;
use std::path::PathBuf;
use std::time::Duration;

actions!(
    parasol,
    [
        Next,
        Previous,
        Close,
        Find,
        Back,
        Forward,
        Up,
        Down,
        Left,
        Right,
        NextTab,
        PreviousTab,
        Refresh,
        Settings,
        Quit
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Next, None),
        KeyBinding::new("shift-tab", Previous, None),
        KeyBinding::new("escape", Close, None),
        KeyBinding::new("ctrl-f", Find, None),
        KeyBinding::new("alt-left", Back, None),
        KeyBinding::new("alt-right", Forward, None),
        KeyBinding::new("up", Up, None),
        KeyBinding::new("down", Down, None),
        KeyBinding::new("left", Left, None),
        KeyBinding::new("right", Right, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-pagedown", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new("ctrl-pageup", PreviousTab, None),
        KeyBinding::new("f5", Refresh, None),
        KeyBinding::new("ctrl-r", Refresh, None),
        KeyBinding::new("ctrl-,", Settings, None),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("ctrl-w", Quit, None),
    ]);
    // The box that waits for a key takes these too.
    let keys = [
        "tab",
        "shift-tab",
        "up",
        "down",
        "left",
        "right",
        "alt-left",
        "alt-right",
        "f5",
    ];
    cx.bind_keys(keys.map(|key| KeyBinding::new(key, NoAction, Some("KeyBox"))));
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    text: SharedString,
    icon: Option<&'static str>,
    icon_only: bool,
    ending: Option<&'static str>,
    count: Option<usize>,
    tip: Option<SharedString>,
    paint: Paint,
    wide: bool,
    is_strong: bool,
    size: (f32, Pixels),
    enabled: bool,
    on_click: Option<Click>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            icon: None,
            icon_only: false,
            ending: None,
            count: None,
            tip: None,
            paint: Theme::now().plain,
            wide: false,
            is_strong: true,
            size: (34., text::BODY),
            enabled: true,
            on_click: None,
        }
    }

    /// An icon alone; `text` is told when pointed at.
    pub fn icon(
        id: impl Into<ElementId>,
        icon: &'static str,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon_only: true,
            ..Self::new(id, text).with_icon(icon)
        }
    }

    pub fn with_icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }

    /// An icon after the text.
    pub fn ending(mut self, icon: &'static str) -> Self {
        self.ending = Some(icon);
        self
    }

    /// A number in a frame after the text.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Told when pointed at.
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    pub fn paint(mut self, paint: Paint) -> Self {
        self.paint = paint;
        self
    }

    /// The thing to do here.
    pub fn primary(self) -> Self {
        self.paint(Theme::now().action)
    }

    pub fn update(self) -> Self {
        self.paint(Theme::now().update)
    }

    pub fn chosen(self, chosen: bool) -> Self {
        match chosen {
            true => self.paint(Theme::now().chosen),
            false => self,
        }
    }

    /// Its height, and its letters'.
    pub fn sized(mut self, height: f32, text: Pixels) -> Self {
        self.size = (height, text);
        self
    }

    /// As high as the bar above has them.
    pub fn in_bar(self) -> Self {
        self.sized(35., text::LABEL).light()
    }

    pub fn light(mut self) -> Self {
        self.is_strong = false;
        self
    }

    /// As wide as there is room for.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn on_click(mut self, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(run));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let t = Theme::now();
        let paint = self.paint;
        let (height, text) = self.size;
        let element = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.text.clone());
        let name = self.text.clone();
        let tip = self.tip.or_else(|| self.icon_only.then(|| name.clone()));
        focusable(placed(element, &name), &t, paint.line)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(7.))
            .h(px(height))
            .px(px(if height < 30. { 10. } else { 14. }))
            .rounded(if height < 32. {
                corner::SMALL
            } else {
                corner::CONTROL
            })
            .bg(paint.ground)
            .text_color(paint.ink)
            .text_size(text)
            .when(self.is_strong, |d| d.font_weight(FontWeight::SEMIBOLD))
            .whitespace_nowrap()
            .when(self.wide, |d| d.flex_1())
            .when(self.icon_only, |d| d.w(px(height)).px_0())
            .children(
                self.icon
                    .map(|name| icon(name, paint.ink, f32::from(text) + 2.)),
            )
            .when(!self.icon_only, |d| d.child(self.text))
            .when_some(tip, |d, tip| d.tooltip(tooltip(tip)))
            .children(self.count.map(|count| {
                div()
                    .px(px(8.))
                    .rounded(corner::SMALL)
                    .bg(paint.line)
                    .text_size(text::SMALL)
                    .line_height(px(18.))
                    .child(count.to_string())
            }))
            .children(
                self.ending
                    .map(|name| icon(name, paint.ink, f32::from(text) - 1.)),
            )
            .when(!self.enabled, |d| d.opacity(0.45).tab_stop(false))
            .when(self.enabled, |d| {
                d.cursor_pointer().hover(move |s| s.bg(paint.hover))
            })
            .when_some(self.on_click.filter(|_| self.enabled), |d, run| {
                d.on_click(run)
            })
    }
}

pub struct Tip(pub SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::now();
        div()
            .max_w(px(320.))
            .px(px(10.))
            .py(px(6.))
            .rounded(corner::SMALL)
            .bg(t.card_hover)
            .border_1()
            .border_color(t.plain.line)
            .font_family(cx.global::<Fonts>().text.clone())
            .text_size(text::SMALL)
            .text_color(t.ink)
            .child(self.0.clone())
    }
}

pub fn icon(name: &'static str, ink: Hsla, size: f32) -> Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .flex_none()
        .size(px(size))
        .text_color(ink)
}

/// Text that opens a page or a folder.
pub fn link(
    id: impl Into<ElementId>,
    name: Option<&'static str>,
    text: impl Into<SharedString>,
    run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let t = Theme::now();
    let text = text.into();
    let element = div().id(id).role(Role::Link).aria_label(text.clone());
    focusable(element, &t, gpui::transparent_black())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .rounded(corner::SMALL)
        .text_size(text::BODY)
        .text_color(t.link)
        .hover(move |s| s.text_color(t.focus))
        .cursor_pointer()
        .children(name.map(|name| icon(name, t.link, 14.)))
        .child(text)
        .on_click(run)
}

/// The title above a group of cards, its letters set apart as gpui cannot.
pub fn section(t: &Theme, text: &str) -> Div {
    let mut apart = String::with_capacity(text.len() * 4);
    for letter in text.to_uppercase().chars() {
        apart.extend([letter, '\u{200a}']);
    }
    div()
        .text_size(text::BODY)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.dim)
        .child(apart)
}

/// Cards of one width, `columns` in a row.
pub fn grid(columns: usize) -> Div {
    div().grid().grid_cols(columns as u16).gap(px(10.))
}

#[cfg(test)]
thread_local! {
    /// Where each button and line of a menu was last drawn, for a test to press it.
    pub static PLACES: std::cell::RefCell<std::collections::HashMap<String, gpui::Bounds<gpui::Pixels>>> =
        std::cell::RefCell::default();
}

fn placed(element: Stateful<Div>, name: &SharedString) -> Stateful<Div> {
    #[cfg(test)]
    let element = {
        use gpui_base::ElementExt;
        let name = name.to_string();
        element.on_prepaint(move |bounds, _, _| {
            PLACES.with_borrow_mut(|places| places.insert(name.clone(), bounds));
        })
    };
    let _ = name;
    element
}

/// Reached with Tab, and ringed only when it was.
pub fn focusable(element: Stateful<Div>, t: &Theme, line: Hsla) -> Stateful<Div> {
    let focus = t.focus;
    element
        .focusable()
        .tab_index(0)
        .border_1()
        .border_color(line)
        .focus_visible(move |s| s.border_color(focus))
}

pub fn tag(t: &Theme, text: impl Into<SharedString>) -> Div {
    pill(t.chip, text)
}

pub fn pill(paint: Paint, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(10.))
        .py(px(3.))
        .rounded(corner::SMALL)
        .bg(paint.ground)
        .border_1()
        .border_color(paint.line)
        .text_color(paint.ink)
        .text_size(text::SMALL)
        .whitespace_nowrap()
        .child(text.into())
}

pub fn heading(t: &Theme, text: &'static str) -> Div {
    div()
        .text_size(text::TITLE)
        .line_height(px(24.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.ink)
        .child(text)
}

pub fn card(t: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .px(px(16.))
        .py(px(14.))
        .rounded(corner::CARD)
        .bg(t.card)
        .border_1()
        .border_color(t.line)
}

/// A card of the page, its title and what is beside it above what it holds.
pub fn panel(t: &Theme, head: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .rounded(corner::PANEL)
        .bg(t.side)
        .border_1()
        .border_color(t.line)
        .child(
            head.flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .pl(px(20.))
                .pr(px(14.))
                .pt(px(16.))
                .pb(px(12.)),
        )
}

/// How much of something is done, from 0 to 1.
pub fn progress(t: &Theme, done: f32) -> Div {
    let done = done.clamp(0., 1.);
    div()
        .h(px(8.))
        .w_full()
        .rounded(px(4.))
        .bg(t.bar_ground)
        .child(
            div()
                .h_full()
                .w(relative(done))
                .when(done > 0., |d| d.min_w(px(8.)))
                .rounded(px(4.))
                .bg(t.bar),
        )
}

/// Where a list is scrolled to, at the right of it. `at` and `most` are how far, of `view` shown.
pub fn thumb(t: &Theme, at: f32, most: f32, view: f32) -> Option<Div> {
    (most > 1. && view > 40.).then(|| {
        let high = (view * view / (view + most)).max(28.);
        let top = (view - high) * (at / most).clamp(0., 1.);
        div()
            .absolute()
            .right(px(4.))
            .top(px(top))
            .w(px(3.))
            .h(px(high))
            .rounded(px(2.))
            .bg(t.dim.opacity(0.7))
    })
}

/// A box of choices over the window; its lines are `menu_item`s.
pub fn menu(t: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w(px(210.))
        .p(px(5.))
        .rounded(corner::MEDIUM)
        .bg(t.card)
        .border_1()
        .border_color(t.plain.line)
        .shadow_lg()
        .occlude()
}

/// Between two groups of a menu's lines.
pub fn menu_rule(t: &Theme) -> Div {
    div().flex_none().h(px(1.)).my(px(5.)).bg(t.line)
}

/// Holds the place of what is still read, and comes and goes until it is there.
pub fn ghost(t: &Theme, id: impl Into<ElementId>, round: f32) -> AnyElement {
    let slow = Animation::new(Duration::from_millis(1400)).repeat();
    let ground = t.card_hover;
    div()
        .size_full()
        .rounded(px(round))
        .bg(ground)
        .with_animation(id, slow, |d, done| {
            d.opacity(0.45 + 0.4 * (done * std::f32::consts::TAU).cos().abs())
        })
        .into_any_element()
}

pub fn menu_title(t: &Theme, text: &'static str) -> Div {
    div()
        .px(px(10.))
        .pt(px(7.))
        .pb(px(3.))
        .text_size(text::SMALL)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.dim)
        .child(text)
}

pub fn menu_item(
    t: &Theme,
    text: impl Into<SharedString>,
    is_chosen: bool,
    run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let text = text.into();
    let hover = t.plain.hover;
    let element = div()
        .id(text.clone())
        .role(Role::MenuItem)
        .aria_label(text.clone())
        .aria_selected(is_chosen);
    focusable(placed(element, &text), t, gpui::transparent_black())
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(9.))
        .py(px(6.))
        .rounded(corner::SMALL)
        .text_size(text::BODY)
        .whitespace_nowrap()
        .hover(move |s| s.bg(hover))
        .cursor_pointer()
        .child(div().flex_1().child(text))
        .children(is_chosen.then(|| icon("check", t.good, 13.)))
        .on_click(run)
}

/// Text to read, under a title.
pub fn dim(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(text::BODY)
        .text_color(t.text)
        .child(text.into())
}

/// The same, a size smaller.
/// Opens a page in the browser. Its address may be from a list or a store, so nothing but a page.
pub fn open_page(url: &str, cx: &mut gpui::App) {
    if ["https://", "http://"]
        .iter()
        .any(|start| url.starts_with(start))
    {
        cx.open_url(url);
    }
}

pub fn hint(t: &Theme, text: impl Into<SharedString>) -> Div {
    dim(t, text).text_size(text::SMALL)
}

/// What a tooltip is made with.
pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

pub fn callout(text: impl Into<SharedString>, ground: Hsla, ink: Hsla) -> Div {
    div()
        .p(px(12.))
        .rounded(corner::CONTROL)
        .bg(ground)
        .text_color(ink)
        .text_size(text::BODY)
        .child(text.into())
}

/// A line to copy, wrapped rather than cut.
pub fn code(t: &Theme, text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .w_full()
        .p(px(10.))
        .rounded(corner::SMALL)
        .bg(t.window)
        .border_1()
        .border_color(t.line)
        .font_family(cx.global::<Fonts>().mono.clone())
        .text_size(text::SMALL)
        .text_color(t.ink)
        .child(text.into())
}

/// One of a few choices side by side.
pub fn segment(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    chosen: bool,
    t: &Theme,
) -> Stateful<Div> {
    let text = text.into();
    let ground = match chosen {
        true => t.chosen.ground,
        false => gpui::transparent_black(),
    };
    let hover = if chosen { ground } else { t.plain.hover };
    let element = div()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        .aria_selected(chosen);
    focusable(placed(element, &text), t, ground)
        .flex_1()
        .flex()
        .justify_center()
        .items_center()
        .h(px(30.))
        .rounded(corner::SMALL)
        .bg(ground)
        .text_size(text::SMALL)
        .text_color(if chosen { t.ink } else { t.text })
        .font_weight(match chosen {
            true => FontWeight::SEMIBOLD,
            false => FontWeight::NORMAL,
        })
        .hover(move |s| s.bg(hover))
        .cursor_pointer()
        .child(text)
}

/// One of the tabs over a page; the line under the chosen one lies on the strip's own.
pub fn tab(id: &'static str, text: &'static str, chosen: bool, t: &Theme) -> Stateful<Div> {
    let (ink, focus) = (t.ink, t.focus);
    let element = div()
        .id(id)
        .role(Role::Tab)
        .aria_label(text)
        .aria_selected(chosen);
    placed(element, &text.into())
        .focusable()
        .tab_index(0)
        .py(px(10.))
        .mb(px(-1.))
        .border_b_2()
        .border_color(match chosen {
            true => t.accent,
            false => gpui::transparent_black(),
        })
        .focus_visible(move |s| s.border_color(focus))
        .text_size(text::LABEL)
        .text_color(if chosen { t.ink } else { t.text })
        .when(chosen, |d| d.font_weight(FontWeight::SEMIBOLD))
        .hover(move |s| s.text_color(ink))
        .cursor_pointer()
        .child(text)
}

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    on: bool,
    enabled: bool,
    on_click: Click,
}

impl Switch {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on: bool,
        enabled: bool,
        run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            on,
            enabled,
            on_click: Box::new(run),
        }
    }
}

impl RenderOnce for Switch {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let t = Theme::now();
        let (ground, knob) = match self.on {
            true => (t.launch.hover, t.launch.ink),
            false => (t.plain.hover, t.dim),
        };
        let element = div()
            .id(self.id)
            .role(Role::Switch)
            .aria_label(self.label)
            .aria_toggled(if self.on {
                Toggled::True
            } else {
                Toggled::False
            });
        focusable(element, &t, ground)
            .flex()
            .flex_none()
            .items_center()
            .w(px(40.))
            .h(px(22.))
            .rounded(px(11.))
            .bg(ground)
            .when(self.on, |d| d.justify_end())
            .child(div().size(px(14.)).m(px(4.)).rounded(px(7.)).bg(knob))
            .when(!self.enabled, |d| d.opacity(0.45).tab_stop(false))
            .when(self.enabled, |d| d.cursor_pointer().on_click(self.on_click))
    }
}

/// A game's picture, or its name on a colour of its own.
pub fn picture(t: &Theme, path: Option<&PathBuf>, name: &str, round: f32) -> Div {
    let frame = div()
        .relative()
        .flex_none()
        .overflow_hidden()
        .rounded(px(round))
        .bg(t.plain.ground);
    match path {
        Some(path) => frame.child(
            img(path.clone())
                .size_full()
                .rounded(px(round))
                .object_fit(ObjectFit::Cover),
        ),
        None => frame
            .bg(colour(name))
            .flex()
            .items_center()
            .justify_center()
            .p(px(8.))
            .text_size(text::BODY)
            .line_height(px(17.))
            .text_center()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(gpui::white())
            // Of a width, or a long one stays on one line.
            .child(div().w_full().child(name.to_string())),
    }
}

/// A game's cover, or an emulator's icon in the middle of one of its own colour.
pub fn cover(t: &Theme, game: &Game, round: f32) -> Div {
    match (&game.art.cover, &game.art.icon) {
        (None, Some(icon)) => div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(round))
            .bg(colour(&game.name))
            .child(
                img(icon.clone())
                    .w(relative(0.6))
                    .object_fit(ObjectFit::Contain),
            ),
        (cover, _) => picture(t, cover.as_ref(), &game.name, round),
    }
}

/// The same for a name each time, and dark enough for white on it.
pub fn colour(name: &str) -> Hsla {
    let sum = name
        .bytes()
        .fold(7_u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into()));
    hsla((sum % 360) as f32 / 360., 0.35, 0.22, 1.)
}
