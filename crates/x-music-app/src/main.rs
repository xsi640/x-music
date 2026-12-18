mod app;
mod components;
mod covers;
mod icons;
mod responsive;
mod text_input;
mod theme;

use std::borrow::Cow;

use gpui::{
    App, AppContext as _, KeyBinding, NoAction, TaskExt as _, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::application;

use crate::{
    app::{
        CloseModal, CreatePlaylist, GoBack, GoForward, NextTrack, OpenSearch, OpenSettings,
        PreviousTrack, SeekBackward, SeekForward, SubmitModal, ToggleLyrics, ToggleMute,
        TogglePlayback, ToggleQueue, XMusicApp,
    },
    text_input::{
        Backspace, Copy, Cut, Delete, End, Home, Left, Paste, Right, SelectAll, SelectLeft,
        SelectRight, ShowCharacterPalette,
    },
};

const WINDOW_TITLE: &str = "X-MUSIC";

fn main() {
    application().run(|cx: &mut App| {
        cx.bind_keys([
            // TextInput editing and IME navigation.
            KeyBinding::new("backspace", Backspace, Some("TextInput")),
            KeyBinding::new("delete", Delete, Some("TextInput")),
            KeyBinding::new("left", Left, Some("TextInput")),
            KeyBinding::new("right", Right, Some("TextInput")),
            KeyBinding::new("shift-left", SelectLeft, Some("TextInput")),
            KeyBinding::new("shift-right", SelectRight, Some("TextInput")),
            KeyBinding::new("ctrl-a", SelectAll, Some("TextInput")),
            KeyBinding::new("home", Home, Some("TextInput")),
            KeyBinding::new("end", End, Some("TextInput")),
            KeyBinding::new("ctrl-space", ShowCharacterPalette, Some("TextInput")),
            KeyBinding::new("ctrl-v", Paste, Some("TextInput")),
            KeyBinding::new("ctrl-c", Copy, Some("TextInput")),
            KeyBinding::new("ctrl-x", Cut, Some("TextInput")),
            // Keep single-letter and seek shortcuts from stealing text input.
            KeyBinding::new("space", NoAction {}, Some("TextInput")),
            KeyBinding::new("m", NoAction {}, Some("TextInput")),
            KeyBinding::new("l", NoAction {}, Some("TextInput")),
            KeyBinding::new("q", NoAction {}, Some("TextInput")),
            KeyBinding::new("ctrl-left", NoAction {}, Some("TextInput")),
            KeyBinding::new("ctrl-right", NoAction {}, Some("TextInput")),
            KeyBinding::new("alt-left", NoAction {}, Some("TextInput")),
            KeyBinding::new("alt-right", NoAction {}, Some("TextInput")),
            // Global shortcuts.
            KeyBinding::new("space", TogglePlayback, None),
            KeyBinding::new("m", ToggleMute, None),
            KeyBinding::new("l", ToggleLyrics, None),
            KeyBinding::new("q", ToggleQueue, None),
            KeyBinding::new("ctrl-k", OpenSearch, None),
            KeyBinding::new("ctrl-n", CreatePlaylist, None),
            KeyBinding::new("ctrl-,", OpenSettings, None),
            KeyBinding::new("alt-left", GoBack, None),
            KeyBinding::new("alt-right", GoForward, None),
            KeyBinding::new("ctrl-left", SeekBackward, None),
            KeyBinding::new("ctrl-right", SeekForward, None),
            KeyBinding::new("escape", CloseModal, None),
            KeyBinding::new("ctrl-enter", SubmitModal, None),
        ]);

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
