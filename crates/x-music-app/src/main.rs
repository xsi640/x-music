mod app;
mod components;
mod covers;
mod icons;
mod responsive;
mod text_input;
mod theme;

use std::borrow::Cow;

use gpui::{
    App, AppContext as _, TaskExt as _, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, px, size,
};
use gpui_platform::application;

use crate::app::XMusicApp;

const WINDOW_TITLE: &str = "X-MUSIC";

fn main() {
    application().run(|cx: &mut App| {
        let font = Cow::Borrowed(include_bytes!("../assets/fonts/Sora[wght].ttf").as_slice());
        if let Err(error) = cx.text_system().add_fonts(vec![font]) {
            eprintln!("Failed to register Sora font: {error}");
        }

        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let window_bounds = WindowBounds::centered(None, size(px(1120.0), px(720.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(window_bounds),
            window_min_size: Some(size(px(960.0), px(640.0))),
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            is_resizable: true,
            is_minimizable: true,
            is_movable: true,
            app_owns_titlebar_drag: true,
            window_background: WindowBackgroundAppearance::Opaque,
            ..Default::default()
        };

        cx.open_window(options, |window, cx| {
            cx.new(|cx| XMusicApp::new(window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
