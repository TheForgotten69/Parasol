mod addons;
mod art;
mod assets;
mod cards;
mod extras;
mod field;
mod groups;
mod lang;
mod menus;
mod mods;
mod page;
mod panel;
mod proton;
mod reshade;
mod settings;
mod setup;
mod shaders;
mod side;
mod tabs;
mod theme;
mod top;
mod view;
mod widgets;

pub use assets::Assets;
pub use view::Main;

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use parasol_core::parasol::Parasol;
use std::sync::Arc;

pub fn install(cx: &mut App) {
    theme::Fonts::install(cx);
    gpui_base::init(cx);
    field::bind_keys(cx);
    widgets::bind_keys(cx);
}

pub fn run(parasol: Parasol) {
    let parasol = Arc::new(parasol);
    gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            install(cx);
            // Most of the screen: the page has more beside it the wider it is.
            let screen = cx
                .primary_display()
                .or_else(|| cx.displays().into_iter().next());
            let room = screen.as_ref();
            let room = room.map(|screen| screen.bounds().size.map(|side| side * 0.9));
            let room = room.unwrap_or_default().max(&size(px(1440.), px(900.)));
            // As it was left, on a screen that may be smaller by now.
            let left = parasol.look().window;
            let sides = left.map(|one| size(px(one.width.into()), px(one.height.into())));
            let screen = screen.map_or(room, |screen| screen.bounds().size);
            let sides = sides.map_or(room, |sides| sides.min(&screen));
            let bounds = Bounds::centered(None, sides, cx);
            let bounds = match left.is_some_and(|one| one.is_maximised) {
                true => WindowBounds::Maximized(bounds),
                false => WindowBounds::Windowed(bounds),
            };
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(bounds),
                    window_min_size: Some(size(px(960.), px(600.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Parasol".into()),
                        ..TitlebarOptions::default()
                    }),
                    app_id: Some("parasol".into()),
                    ..WindowOptions::default()
                },
                move |window, cx| {
                    cx.new(|cx| {
                        let mut main = Main::new(parasol, window, cx);
                        main.start_refresh(window, cx);
                        main
                    })
                },
            );
            cx.spawn(async move |cx| {
                if let Err(problem) = opened.await {
                    eprintln!("The window did not open: {problem}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
}
