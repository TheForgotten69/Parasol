mod details;
mod field;
mod side;
mod theme;
mod view;
mod widgets;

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
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            install(cx);
            let bounds = Bounds::centered(None, size(px(1080.), px(720.)), cx);
            let opened = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(760.), px(480.))),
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
