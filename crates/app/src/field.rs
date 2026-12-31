use crate::lang::l;
use crate::theme::{Theme, corner, text};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyBinding, NoAction, ParentElement, Render, Role, StatefulInteractiveElement,
    Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_base::input::{InputEditorStyle, InputEvent, InputState, TextareaState};

pub fn bind_keys(cx: &mut App) {
    // In a field of one line these would be swallowed for nothing.
    cx.bind_keys(["up", "down"].map(|key| KeyBinding::new(key, NoAction, Some("Field > Input"))));
}

pub enum Told {
    Edited,
    Entered,
}

enum State {
    Line(Entity<InputState>),
    /// As high as what holds it.
    Many(Entity<TextareaState>),
}

/// The same is done to both kinds.
macro_rules! each {
    ($state:expr, $one:ident => $done:expr) => {
        match $state {
            State::Line($one) => $done,
            State::Many($one) => $done,
        }
    };
}

/// A text box, `label` told in it while it is empty.
pub struct Field {
    state: State,
    label: &'static str,
    /// What the window itself put in it last.
    shown: String,
    _heard: Subscription,
}

impl EventEmitter<Told> for Field {}

impl Field {
    fn heard(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => cx.emit(Told::Edited),
            InputEvent::PressEnter { .. } => cx.emit(Told::Entered),
            InputEvent::Focus | InputEvent::Blur => {}
        }
        cx.notify();
    }

    pub fn new(label: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| InputState::new(window, cx));
        Self {
            _heard: cx.subscribe(&state, |field, _, event, cx| field.heard(event, cx)),
            state: State::Line(state),
            label,
            shown: String::new(),
        }
    }

    /// One whose text is not to be read over a shoulder.
    pub fn secret(label: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = Self::new(label, window, cx);
        if let State::Line(state) = &field.state {
            state.update(cx, |state, cx| state.set_masked(true, window, cx));
        }
        field
    }

    pub fn of_lines(label: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| TextareaState::new(window, cx));
        Self {
            _heard: cx.subscribe(&state, |field, _, event, cx| field.heard(event, cx)),
            state: State::Many(state),
            label,
            shown: String::new(),
        }
    }

    pub fn text(&self, cx: &App) -> String {
        each!(&self.state, one => one.read(cx).value().to_string())
    }

    pub fn set(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_string();
        self.shown.clone_from(&text);
        each!(&self.state, one => one.update(cx, |state, cx| state.set_value(text, window, cx)));
    }

    /// Shows what is so now, unless the user has typed something else since.
    pub fn follow(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.text(cx);
        if now == text {
            self.shown = now;
        } else if [text, &self.shown]
            .iter()
            .any(|one| one.trim() == now.trim())
        {
            self.set(text, window, cx);
        }
    }

    /// What was typed is being kept, so what is so after it may be shown in its place.
    pub fn settle(&mut self, cx: &App) {
        self.shown = self.text(cx);
    }
}

impl Focusable for Field {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        each!(&self.state, one => Focusable::focus_handle(one.read(cx), cx))
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::now();
        let focus = self.focus_handle(cx);
        let focused = focus.is_focused(window);
        let empty = self.text(cx).is_empty();
        let style = InputEditorStyle {
            foreground: t.ink,
            caret: t.ink,
            selection: t.chosen.ground,
            ..InputEditorStyle::default()
        };
        each!(&self.state, one => one.update(cx, |state, _| state.set_editor_style(style)));
        let is_line = matches!(self.state, State::Line(_));
        let label = l(self.label);
        let inside = each!(&self.state, one => one.clone().into_any_element());
        div()
            .id("field")
            .key_context("Field")
            .role(Role::TextInput)
            .aria_label(label)
            .relative()
            .w_full()
            .px(px(10.))
            .flex()
            .rounded(corner::CONTROL)
            .bg(t.side)
            .border_1()
            .border_color(if focused { t.accent } else { t.plain.line })
            .cursor_text()
            .text_size(text::BODY)
            .text_color(t.ink)
            .map(|d| match is_line {
                true => d.h(px(36.)).items_center(),
                false => d.h_full().py(px(8.)),
            })
            .on_click(move |_, window, cx| window.focus(&focus, cx))
            .when(empty, |d| {
                let told = div().absolute().left(px(12.)).right(px(12.)).truncate();
                d.child(told.text_color(t.dim).child(label))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!is_line, |d| d.h_full())
                    .child(inside),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn what_was_typed_is_not_written_over(cx: &mut TestAppContext) {
        cx.update(crate::install);
        let window = cx.add_window(|window, cx| Field::new("Text", window, cx));
        let type_in = |field: &Field, text: &str, window: &mut Window, cx: &mut Context<Field>| {
            let text = text.to_string();
            each!(&field.state, one => one.update(cx, |state, cx| state.set_value(text, window, cx)));
        };
        window
            .update(cx, |field, window, cx| {
                field.follow("-a", window, cx);
                type_in(field, "-b", window, cx);
                field.follow("-c", window, cx);
                assert_eq!(field.text(cx), "-b");
                // Kept meanwhile, so it is the window's again.
                field.follow("-b", window, cx);
                field.follow("-d", window, cx);
                assert_eq!(field.text(cx), "-d");
                type_in(field, "", window, cx);
                field.settle(cx);
                field.follow("Name", window, cx);
                assert_eq!(field.text(cx), "Name");
            })
            .unwrap();
    }
}
