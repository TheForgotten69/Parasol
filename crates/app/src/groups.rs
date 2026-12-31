//! The user's own collections of games: their chips above the list, and the panel to fill them in.

use crate::field::Field;
use crate::lang::{l, lf};
use crate::menus::Menu;
use crate::page::{row, wrapping};
use crate::panel::Section;
use crate::theme::{Theme, corner, text};
use crate::view::Main;
use crate::widgets::{
    Button, card, dim, focusable, menu, menu_item, menu_rule, menu_title, section,
};
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, anchored,
    deferred, div, prelude::FluentBuilder, px,
};
use parasol_core::games::Game;
use parasol_core::settings::Collection;
use std::sync::Arc;

/// As many games as are listed before the search is needed.
const MOST: usize = 150;

impl Main {
    pub(crate) fn group(&self, name: &str) -> Option<&Collection> {
        self.look.collections.iter().find(|one| one.name == name)
    }

    /// Makes a collection of the name typed, or gives it to the one that is renamed.
    pub(crate) fn keep_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.naming.read(cx).text(cx).trim().to_string();
        let old = self.renamed.clone();
        if name.is_empty() {
            return;
        }
        if old.as_ref() != Some(&name) && self.group(&name).is_some() {
            self.tell(
                lf("There is already a collection named {0}.", &[&name]),
                true,
            );
            cx.notify();
            return;
        }
        self.naming
            .update(cx, |field, cx| field.set("", window, cx));
        (self.menu, self.renamed) = (None, None);
        if self.collection == old && old.is_some() {
            self.collection = Some(name.clone());
        }
        let is_new = old.is_none();
        let kept = name.clone();
        self.keep_look(cx, |look| {
            let known = look.collections.iter_mut();
            match known
                .into_iter()
                .find(|one| Some(&one.name) == old.as_ref())
            {
                Some(one) => one.name = kept,
                None => look.collections.push(Collection {
                    name: kept,
                    ..Collection::default()
                }),
            }
        });
        self.managed = Some(name);
        // What goes in it is chosen there.
        if is_new {
            self.open_section(Some(Section::Collections), window, cx);
        }
    }

    pub(crate) fn turn_in_collection(&mut self, name: &str, id: &str, cx: &mut Context<Self>) {
        self.keep_look(cx, |look| {
            let one = look.collections.iter_mut().find(|one| one.name == name);
            if let Some(one) = one
                && !one.games.remove(id)
            {
                one.games.insert(id.to_string());
            }
        });
    }

    fn move_collection(&mut self, name: &str, by: isize, cx: &mut Context<Self>) {
        self.keep_look(cx, |look| {
            let at = look.collections.iter().position(|one| one.name == name);
            let to = at.and_then(|at| at.checked_add_signed(by));
            if let (Some(at), Some(to)) = (at, to)
                && to < look.collections.len()
            {
                look.collections.swap(at, to);
            }
        });
    }

    fn delete_collection(&mut self, name: &str, cx: &mut Context<Self>) {
        self.collection.take_if(|shown| shown == name);
        self.managed.take_if(|shown| shown == name);
        self.keep_look(cx, |look| look.collections.retain(|one| one.name != name));
    }

    pub(crate) fn name_collection(
        &mut self,
        renamed: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = renamed.clone().unwrap_or_default();
        self.naming
            .update(cx, |field, cx| field.set(&text, window, cx));
        self.renamed = renamed;
        self.menu = Some(Menu::Collection);
        let focus = gpui::Focusable::focus_handle(self.naming.read(cx), cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn manage(&mut self, name: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.managed = name;
        self.open_section(Some(Section::Collections), window, cx);
    }

    /// The chips under the search.
    pub(crate) fn collections(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let chip = |id: String, name: String, is_on: bool| {
            let paint = if is_on { t.chosen } else { t.chip };
            let element = div()
                .id(SharedString::from(id))
                .role(Role::Button)
                .aria_label(name.clone())
                .aria_selected(is_on);
            focusable(element, t, paint.line)
                .flex_none()
                .max_w(px(220.))
                .px(px(12.))
                .h(px(28.))
                .flex()
                .items_center()
                .rounded(corner::CARD)
                .bg(paint.ground)
                .hover(move |s| s.bg(paint.hover))
                .text_size(text::SMALL)
                .text_color(if is_on { paint.ink } else { t.text })
                .when(is_on, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
                .cursor_pointer()
                .child(div().truncate().child(name))
        };
        let known = self.look.collections.iter().map(|one| {
            let is_on = self.collection.as_ref() == Some(&one.name);
            let (picked, pointed) = (one.name.clone(), one.name.clone());
            chip(format!("collection {}", one.name), one.name.clone(), is_on)
                .on_click(cx.listener(move |main, _, _, cx| {
                    main.collection = (!is_on).then(|| picked.clone());
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |main, event: &gpui::MouseDownEvent, _, cx| {
                        main.pointed_group = Some((pointed.clone(), event.position));
                        main.menu = Some(Menu::Group);
                        cx.notify();
                    }),
                )
        });
        let known: Vec<_> = known.collect();
        let new = chip("new-collection".into(), l("+ Collection").into(), false).on_click(
            cx.listener(|main, _, window, cx| match main.menu {
                Some(Menu::Collection) => main.toggle_menu(Menu::Collection, cx),
                _ => main.name_collection(None, window, cx),
            }),
        );
        let is_new = self.renamed.is_none();
        let lines = |cx: &mut Context<Self>| {
            let naming: Entity<Field> = self.naming.clone();
            let (title, done) = match is_new {
                true => ("New collection", "Create"),
                false => ("Rename collection", "Rename"),
            };
            let keep = Button::new("create-collection", l(done))
                .primary()
                .on_click(cx.listener(|main, _, window, cx| main.keep_collection(window, cx)));
            vec![
                menu_title(t, l(title)).into_any_element(),
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .p(px(6.))
                    .w(px(300.))
                    .child(div().flex_1().min_w_0().child(naming))
                    .child(keep)
                    .into_any_element(),
            ]
        };
        let new = self.with_menu(t, Menu::Collection, false, new, lines, cx);
        let manage = chip("manage-collections".into(), l("Manage").into(), false).on_click(
            cx.listener(|main, _, window, cx| main.manage(main.collection.clone(), window, cx)),
        );
        div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(known)
            .child(new)
            .child(manage)
    }

    /// The menu of the chip pointed at.
    pub(crate) fn group_menu(&self, t: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        type Do = Box<dyn Fn(&mut Main, String, &mut Window, &mut Context<Main>)>;
        let is_sure = match self.menu {
            Some(Menu::Group) => false,
            Some(Menu::GroupAway) => true,
            _ => return None,
        };
        let (name, at) = self.pointed_group.clone()?;
        let nth = self
            .look
            .collections
            .iter()
            .position(|one| one.name == name)?;
        let line = |text: &'static str, run: Do, cx: &mut Context<Self>| {
            let name = name.clone();
            let run = cx.listener(move |main, _, window, cx| {
                main.menu = None;
                run(main, name.clone(), window, cx);
                cx.notify();
            });
            menu_item(t, l(text), false, run).into_any_element()
        };
        let mut lines = Vec::new();
        if is_sure {
            let text = l("Delete this collection. The games stay in your library.");
            lines.push(dim(t, text).p(px(8.)).max_w(px(260.)).into_any_element());
            let away: Do = Box::new(|main, name, _, cx| main.delete_collection(&name, cx));
            lines.push(line("Delete", away, cx));
        } else {
            let manage: Do = Box::new(|main, name, window, cx| main.manage(Some(name), window, cx));
            lines.push(line("Manage collections…", manage, cx));
            lines.push(menu_rule(t).into_any_element());
            let rename: Do = Box::new(|main, name, window, cx| {
                main.name_collection(Some(name), window, cx);
            });
            lines.push(line("Rename…", rename, cx));
            if nth > 0 {
                let left: Do = Box::new(|main, name, _, cx| main.move_collection(&name, -1, cx));
                lines.push(line("Move left", left, cx));
            }
            if nth + 1 < self.look.collections.len() {
                let right: Do = Box::new(|main, name, _, cx| main.move_collection(&name, 1, cx));
                lines.push(line("Move right", right, cx));
            }
            lines.push(menu_rule(t).into_any_element());
            let away: Do = Box::new(|main, _, _, _| main.menu = Some(Menu::GroupAway));
            lines.push(line("Delete…", away, cx));
        }
        let holds = menu(t).id("menu").children(lines);
        let place = anchored()
            .position(at)
            .snap_to_window_with_margin(px(8.))
            .child(holds);
        Some(deferred(place).with_priority(2).into_any_element())
    }

    /// Every collection, and the games to put in the one chosen.
    pub(crate) fn manager(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let shown = self.managed.as_deref().and_then(|name| self.group(name));
        let shown = shown.or(self.look.collections.first());
        let names = self.look.collections.iter().map(|one| {
            let picked = one.name.clone();
            let id = SharedString::from(format!("manage {}", one.name));
            let text = format!("{}  ·  {}", one.name, one.games.len());
            Button::new(id, text)
                .chosen(shown.is_some_and(|shown| shown.name == one.name))
                .light()
                .on_click(cx.listener(move |main, _, _, cx| {
                    main.managed = Some(picked.clone());
                    cx.notify();
                }))
        });
        let names = wrapping().children(names.collect::<Vec<_>>());
        let new = Button::new("manage-new", l("New…"))
            .primary()
            .on_click(cx.listener(|main, _, window, cx| {
                main.open_section(None, window, cx);
                main.name_collection(None, window, cx);
            }));
        let out = div().flex().flex_col().gap(px(16.));
        let Some(shown) = shown else {
            let text = l("Create a collection to group your games.");
            return out.child(dim(t, text)).child(row().child(new));
        };
        let change = |id: &'static str, text: &'static str, by: isize, cx: &mut Context<Self>| {
            let name = shown.name.clone();
            Button::new(id, l(text))
                .on_click(cx.listener(move |main, _, _, cx| main.move_collection(&name, by, cx)))
        };
        let (renamed, away) = (shown.name.clone(), shown.name.clone());
        let buttons = row()
            .flex_wrap()
            .child(new)
            .child(
                Button::new("manage-rename", l("Rename…")).on_click(cx.listener(
                    move |main, _, window, cx| {
                        main.open_section(None, window, cx);
                        main.name_collection(Some(renamed.clone()), window, cx);
                    },
                )),
            )
            .child(change("manage-up", "Move left", -1, cx))
            .child(change("manage-down", "Move right", 1, cx))
            .child(
                Button::icon(
                    "manage-away",
                    "trash",
                    l("Delete this collection. The games stay in your library."),
                )
                .paint(t.remove)
                .on_click(cx.listener(move |main, event: &ClickEvent, _, cx| {
                    main.pointed_group = Some((away.clone(), event.position()));
                    main.menu = Some(Menu::GroupAway);
                    cx.notify();
                })),
            );
        let text = self.find.read(cx).text(cx).trim().to_lowercase();
        let found = self
            .games
            .iter()
            .filter(|game| game.name.to_lowercase().contains(&text));
        let (inside, others): (Vec<_>, Vec<_>) =
            found.partition(|game| shown.games.contains(&game.id));
        let list = |title: &'static str, games: Vec<&Arc<Game>>, is_in, cx: &mut Context<Self>| {
            self.pickable(t, shown, title, &games, is_in, cx)
        };
        out.child(names)
            .child(buttons)
            .child(self.find.clone())
            .child(list("In collection", inside, true, cx))
            .child(list("All games", others, false, cx))
    }

    /// Games to put in a collection, or to take out.
    fn pickable(
        &self,
        t: &Theme,
        of: &Collection,
        title: &'static str,
        games: &[&Arc<Game>],
        is_in: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let lines = games.iter().take(MOST).map(|game| {
            let (name, id) = (of.name.clone(), game.id.clone());
            menu_item(t, game.name.clone(), is_in, move |_, _, _| {}).on_click(cx.listener(
                move |main, _, _, cx| {
                    main.turn_in_collection(&name, &id, cx);
                },
            ))
        });
        let lines: Vec<_> = lines.collect();
        let left = games.len().saturating_sub(MOST);
        let all = (!games.is_empty()).then(|| {
            let ids: Vec<String> = games.iter().map(|game| game.id.clone()).collect();
            let (name, number) = (of.name.clone(), games.len());
            let (id, text) = match is_in {
                true => ("take-all", lf("Remove all ({0})", &[&number])),
                false => ("put-all", lf("Add all ({0})", &[&number])),
            };
            Button::new(id, text)
                .sized(26., text::SMALL)
                .light()
                .on_click(cx.listener(move |main, _, _, cx| {
                    main.keep_look(cx, |look| {
                        let one = look.collections.iter_mut().find(|one| one.name == name);
                        if let Some(one) = one {
                            match is_in {
                                true => one.games.retain(|id| !ids.contains(id)),
                                false => one.games.extend(ids.iter().cloned()),
                            }
                        }
                    });
                }))
        });
        let nothing = games
            .is_empty()
            .then(|| dim(t, l("No games to show here.")));
        let head = row()
            .child(div().flex_1().child(section(t, l(title))))
            .children(all);
        card(t)
            .gap(px(4.))
            .child(head)
            .children(nothing)
            .children(lines)
            .when(left > 0, |d| {
                d.child(dim(t, lf("{0} more. Search to find them.", &[&left])))
            })
    }
}
