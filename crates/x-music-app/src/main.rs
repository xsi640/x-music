#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod a11y;
mod components;
mod covers;
mod icons;
mod operations;
mod responsive;
mod storage;
mod system;
mod text_input;
mod theme;
mod updater;

use std::borrow::Cow;

use gpui::{
    App, AppContext as _, KeyBinding, NoAction, TaskExt as _, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, point, px, size,
};
use gpui_platform::application;

#[cfg(target_os = "macos")]
use crate::app::{
    CloseWindow, HideApp, MinimizeWindow, OpenAboutApp, QuitApp, ZoomWindow,
};

use crate::{
    app::{
        CloseModal, CreatePlaylist, GoBack, GoForward, OpenSearch, OpenSettings, SeekBackward,
        SeekForward, SubmitModal, ToggleFullscreen, ToggleLyrics, ToggleMute, ToggleQueue,
        XMusicApp,
    },
    text_input::{
        Backspace, Copy, Cut, Delete, End, Home, Left, Paste, Right, SelectAll, SelectLeft,
        SelectRight, ShowCharacterPalette,
    },
};

const WINDOW_TITLE: &str = "X-MUSIC";

fn main() {
    // Release builds are single-instance: a second launch activates the existing
    // window and exits before loading state or starting audio/tray integration.
    // Debug/dev builds stay multi-instance so several development windows can run.
    let _single_instance = if cfg!(debug_assertions) {
        None
    } else {
        let Some(guard) = system::acquire_single_instance() else {
            return;
        };
        Some(guard)
    };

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
            // Global shortcuts. Space playback is handled as a raw key event
            // so focused buttons and sliders keep their native Space behaviour.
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
            KeyBinding::new("f11", ToggleFullscreen, None),
            // Keep single-letter and seek shortcuts from stealing text input.
            // These must stay after the global bindings: GPUI gives later
            // bindings higher precedence when context depth is equal.
            KeyBinding::new("m", NoAction {}, Some("TextInput")),
            KeyBinding::new("l", NoAction {}, Some("TextInput")),
            KeyBinding::new("q", NoAction {}, Some("TextInput")),
            KeyBinding::new("ctrl-left", NoAction {}, Some("TextInput")),
            KeyBinding::new("ctrl-right", NoAction {}, Some("TextInput")),
            KeyBinding::new("alt-left", NoAction {}, Some("TextInput")),
            KeyBinding::new("alt-right", NoAction {}, Some("TextInput")),
        ]);

        #[cfg(target_os = "macos")]
        cx.bind_keys([
            KeyBinding::new("cmd-a", SelectAll, Some("TextInput")),
            KeyBinding::new("cmd-v", Paste, Some("TextInput")),
            KeyBinding::new("cmd-c", Copy, Some("TextInput")),
            KeyBinding::new("cmd-x", Cut, Some("TextInput")),
            KeyBinding::new("cmd-k", OpenSearch, None),
            KeyBinding::new("cmd-n", CreatePlaylist, None),
            KeyBinding::new("cmd-,", OpenSettings, None),
            KeyBinding::new("cmd-enter", SubmitModal, None),
            KeyBinding::new("cmd-q", QuitApp, None),
            KeyBinding::new("cmd-h", HideApp, None),
            KeyBinding::new("cmd-w", CloseWindow, None),
            KeyBinding::new("cmd-m", MinimizeWindow, None),
            KeyBinding::new("ctrl-cmd-f", ToggleFullscreen, None),
        ]);

        #[cfg(target_os = "macos")]
        cx.set_menus(vec![
            gpui::Menu::new("X-MUSIC").items([
                gpui::MenuItem::action("About X-MUSIC", OpenAboutApp),
                gpui::MenuItem::separator(),
                gpui::MenuItem::action("Settings…", OpenSettings),
                gpui::MenuItem::separator(),
                gpui::MenuItem::action("Hide X-MUSIC", HideApp),
                gpui::MenuItem::separator(),
                gpui::MenuItem::action("Quit X-MUSIC", QuitApp),
            ]),
            gpui::Menu::new("Edit").items([
                gpui::MenuItem::action("Cut", Cut),
                gpui::MenuItem::action("Copy", Copy),
                gpui::MenuItem::action("Paste", Paste),
                gpui::MenuItem::action("Select All", SelectAll),
            ]),
            gpui::Menu::new("Window").items([
                gpui::MenuItem::action("Minimize", MinimizeWindow),
                gpui::MenuItem::action("Zoom", ZoomWindow),
                gpui::MenuItem::separator(),
                gpui::MenuItem::action("Close", CloseWindow),
                gpui::MenuItem::separator(),
                gpui::MenuItem::action("Enter Full Screen", ToggleFullscreen),
            ]),
        ]);

        let fonts = vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/Sora[wght].ttf").as_slice()),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/ChakraPetch-Regular.ttf").as_slice(),
            ),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/ChakraPetch-Medium.ttf").as_slice(),
            ),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/ChakraPetch-SemiBold.ttf").as_slice(),
            ),
            Cow::Borrowed(include_bytes!("../assets/fonts/ChakraPetch-Bold.ttf").as_slice()),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/ShareTechMono-Regular.ttf").as_slice(),
            ),
            Cow::Borrowed(include_bytes!("../assets/fonts/Manrope[wght].ttf").as_slice()),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/CormorantGaramond[wght].ttf").as_slice(),
            ),
            Cow::Borrowed(
                include_bytes!("../assets/fonts/CormorantGaramond-Italic[wght].ttf").as_slice(),
            ),
        ];
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            eprintln!("Failed to register X-MUSIC fonts: {error}");
        }

        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let loaded = storage::load();
        let startup_theme = loaded.state.library.settings.theme;
        components::background::preload(startup_theme);

        let window_bounds = WindowBounds::centered(None, size(px(1120.0), px(720.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(window_bounds),
            window_min_size: Some(size(px(960.0), px(640.0))),
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                appears_transparent: true,
                traffic_light_position: if cfg!(target_os = "macos") {
                    Some(point(px(14.0), px(20.0)))
                } else {
                    None
                },
            }),
            is_resizable: true,
            is_minimizable: true,
            is_movable: true,
            app_owns_titlebar_drag: true,
            window_background: WindowBackgroundAppearance::Opaque,
            ..Default::default()
        };

        cx.open_window(options, move |window, cx| {
            cx.new(|cx| XMusicApp::new(window, cx, loaded))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
