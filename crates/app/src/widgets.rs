use crate::theme::{Fonts, Theme};
use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, KeyBinding,
    ObjectFit, ParentElement, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, StyledImage, Toggled, Window, actions, div, hsla, img, prelude::FluentBuilder, px,
};
use std::path::PathBuf;

actions!(parasol, [Next, Previous]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Next, None),
        KeyBinding::new("shift-tab", Previous, None),
    ]);
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    text: SharedString,
    primary: bool,
    chosen: bool,
    quiet: bool,
    large: bool,
    enabled: bool,
    on_click: Option<Click>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            primary: false,
            chosen: false,
            quiet: false,
            large: false,
            enabled: true,
            on_click: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    /// Of little weight, beside the one that matters.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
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
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let t = Theme::of(window);
        let (ground, hover, ink) = match (self.primary, self.chosen) {
            (true, _) => (t.accent, t.accent_hover, t.on_accent),
            (_, true) => (t.chosen, t.chosen, t.ink),
            _ if self.quiet => (t.card, t.control, t.dim),
            _ => (t.control, t.control_hover, t.ink),
        };
        let ring = if self.chosen { t.accent } else { ground };
        focusable(
            div()
                .id(self.id)
                .role(Role::Button)
                .aria_label(self.text.clone()),
            &t,
            ring,
        )
        .flex_none()
        .px(px(12.))
        .py(px(5.))
        .rounded(px(6.))
        .bg(ground)
        .text_color(ink)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .when(self.large, |d| {
            d.px(px(30.)).py(px(9.)).rounded(px(9.)).text_size(px(16.))
        })
        .child(self.text)
        .when(!self.enabled, |d| d.opacity(0.45).tab_stop(false))
        .when(self.enabled, |d| {
            d.cursor_pointer().hover(move |s| s.bg(hover))
        })
        .when_some(self.on_click.filter(|_| self.enabled), |d, run| {
            d.on_click(run)
        })
    }
}

/// Reached with Tab, and ringed only when it was.
pub fn focusable(element: Stateful<Div>, t: &Theme, line: Hsla) -> Stateful<Div> {
    let focus = t.focus;
    element
        .focusable()
        .tab_index(0)
        .border_2()
        .border_color(line)
        .focus_visible(move |s| s.border_color(focus))
}

pub fn tag(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(10.))
        .bg(t.control)
        .text_color(t.dim)
        .text_size(px(12.))
        .whitespace_nowrap()
        .child(text.into())
}

pub fn heading(t: &Theme, text: &'static str) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.ink)
        .child(text)
}

pub fn card(t: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .rounded(px(10.))
        .bg(t.card)
        .border_1()
        .border_color(t.line)
}

pub fn dim(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(t.dim)
        .child(text.into())
}

pub fn callout(text: impl Into<SharedString>, ground: Hsla, ink: Hsla) -> Div {
    div()
        .p(px(12.))
        .rounded(px(8.))
        .bg(ground)
        .text_color(ink)
        .text_size(px(13.))
        .child(text.into())
}

/// A line to copy, wrapped rather than cut.
pub fn code(t: &Theme, text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .w_full()
        .p(px(10.))
        .rounded(px(6.))
        .bg(t.window)
        .border_1()
        .border_color(t.line)
        .font_family(cx.global::<Fonts>().mono.clone())
        .text_size(px(12.))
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
    let ground = if chosen { t.chosen } else { t.window };
    let element = div()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        .aria_selected(chosen);
    focusable(element, t, ground)
        .flex_1()
        .flex()
        .justify_center()
        .py(px(3.))
        .rounded(px(6.))
        .bg(ground)
        .text_size(px(12.))
        .text_color(if chosen { t.ink } else { t.dim })
        .font_weight(FontWeight::MEDIUM)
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
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let t = Theme::of(window);
        let (ground, knob) = match self.on {
            true => (t.accent, t.on_accent),
            false => (t.control_hover, t.dim),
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
            .child(div().size(px(14.)).m(px(2.)).rounded(px(7.)).bg(knob))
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
        .bg(t.control);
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
            .text_size(px(13.))
            .line_height(px(17.))
            .text_center()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(gpui::white())
            .child(name.to_string()),
    }
}

/// The same for a name each time, and dark enough for white on it.
pub fn colour(name: &str) -> Hsla {
    let sum = name
        .bytes()
        .fold(7_u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into()));
    hsla((sum % 360) as f32 / 360., 0.35, 0.28, 1.)
}
