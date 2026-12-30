use crate::theme::Theme;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, Focusable, InteractiveElement, IntoElement,
    KeyBinding, NoAction, ParentElement, Render, Role, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_base::input::{InputEditorStyle, InputEvent, InputState};

pub fn bind_keys(cx: &mut App) {
    // In a field of one line these would be swallowed for nothing.
    cx.bind_keys(["up", "down"].map(|key| KeyBinding::new(key, NoAction, Some("Field > Input"))));
}

pub enum Told {
    Edited,
    Entered,
}

/// A text box of one line.
pub struct Field {
    state: Entity<InputState>,
    label: SharedString,
    _heard: Subscription,
}

impl EventEmitter<Told> for Field {}

impl Field {
    pub fn new(label: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| InputState::new(window, cx));
        let heard = cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
            match event {
                InputEvent::Change => cx.emit(Told::Edited),
                InputEvent::PressEnter { .. } => cx.emit(Told::Entered),
                InputEvent::Focus | InputEvent::Blur => {}
            }
            cx.notify();
        });
        Self {
            state,
            label: label.into(),
            _heard: heard,
        }
    }

    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).value().to_string()
    }

    pub fn set(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_string();
        self.state
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::of(window);
        let focus = self.state.read(cx).focus_handle(cx);
        let focused = focus.is_focused(window);
        let empty = self.state.read(cx).value().is_empty();
        self.state.update(cx, |state, _| {
            state.set_editor_style(InputEditorStyle {
                foreground: t.ink,
                caret: t.ink,
                selection: t.chosen,
                ..InputEditorStyle::default()
            });
        });
        div()
            .id("field")
            .key_context("Field")
            .role(Role::TextInput)
            .aria_label(self.label.clone())
            .relative()
            .w_full()
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .bg(t.window)
            .border_2()
            .border_color(if focused { t.focus } else { t.line })
            .cursor_text()
            .text_size(px(13.))
            .text_color(t.ink)
            .on_click(move |_, window, cx| window.focus(&focus, cx))
            .when(empty, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(12.))
                        .text_color(t.dim)
                        .child(self.label.clone()),
                )
            })
            .child(div().flex_1().min_w_0().child(self.state.clone()))
    }
}
