//! The window's picture with no window shown:
//! `cargo run --example shot -- out.png [game] [WxH] [section or menu] [theme] [language] [layout]`.

use gpui::{AppContext, HeadlessAppContext, px, size};
use parasol_core::base::dirs::Dirs;
use parasol_core::parasol::Parasol;
use std::sync::Arc;
use std::time::Duration;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or("shot.png".into());
    let game = args.next().unwrap_or_default();
    let (width, height) = args
        .next()
        .and_then(|v| v.split_once('x').map(|(w, h)| (w.parse(), h.parse())))
        .and_then(|(w, h)| Some((w.ok()?, h.ok()?)))
        .unwrap_or((1280., 840.));
    let tab = args.next().unwrap_or_default();
    let theme = args.next().unwrap_or_default();
    let language = args.next().unwrap_or_default();
    let layout = args.next().unwrap_or_default();
    let parasol = Parasol::new(Dirs::from_environment().expect("a home folder"));
    let parasol = Arc::new(parasol.expect("readable settings"));
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_platform(true).text_system(),
        Arc::new(parasol_app::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(parasol_app::install);
    let window = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            cx.new(|cx| parasol_app::Main::new(parasol, window, cx))
        })
        .expect("a window opens with no display");
    let settle = |cx: &mut HeadlessAppContext| {
        for _ in 0..60 {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    settle(&mut cx);
    window
        .update(&mut cx, |main, window, cx| {
            main.show_layout(&layout, cx);
            main.show(&game, window, cx);
            main.show_section(&tab, window, cx);
            main.show_menu(&tab, cx);
            if tab == "Edit" {
                main.edit();
            }
            if tab == "Unfold" {
                main.show_unfolded(cx);
            }
            if !theme.is_empty() {
                main.dress(&theme, &language, cx);
            }
        })
        .expect("the window is open");
    settle(&mut cx);
    // The clock stands still here: what moves is drawn again where it ends.
    cx.advance_clock(Duration::from_secs(1));
    window
        .update(&mut cx, |_, window, _| window.refresh())
        .expect("the window is open");
    settle(&mut cx);
    let picture = cx
        .capture_screenshot(window.into())
        .expect("the window is drawn");
    picture.save(&out).expect("the picture is written");
    println!("{out} {}x{}", picture.width(), picture.height());
}
