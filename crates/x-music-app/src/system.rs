//! Windows system integration: notification-area icon/menu and media hotkeys.
//!
//! The tray window lives on a dedicated message-loop thread; playback actions
//! are forwarded to the GPUI foreground loop through a channel polled from
//! `XMusicApp::tick`. All user-facing labels are localized by the app and
//! pushed through [`TrayState`], so this module stays copy-agnostic.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemCommand {
    TogglePlayback,
    NextTrack,
    PreviousTrack,
    Stop,
    Show,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayState {
    pub play_label: String,
    pub pause_label: String,
    pub previous_label: String,
    pub next_label: String,
    pub show_label: String,
    pub quit_label: String,
    pub tooltip: String,
    pub playing: bool,
}

impl Default for TrayState {
    fn default() -> Self {
        Self {
            play_label: "Play".to_owned(),
            pause_label: "Pause".to_owned(),
            previous_label: "Previous".to_owned(),
            next_label: "Next".to_owned(),
            show_label: "Show X-MUSIC".to_owned(),
            quit_label: "Quit".to_owned(),
            tooltip: "X-MUSIC".to_owned(),
            playing: false,
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::{
        mem::size_of,
        ptr::{null, null_mut},
        sync::{
            Arc, Mutex,
            atomic::{AtomicIsize, Ordering},
            mpsc::{self, Receiver},
        },
        thread,
        time::{Duration, Instant},
    };

    use windows_sys::Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT,
            WPARAM,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::{AttachThreadInput, CreateMutexW, GetCurrentThreadId},
        },
        UI::{
            Input::KeyboardAndMouse::{
                MOD_NOREPEAT, RegisterHotKey, SetFocus, UnregisterHotKey, VK_MEDIA_NEXT_TRACK,
                VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
            },
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, BringWindowToTop, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
                DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
                GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HICON, HWND_MESSAGE,
                IDI_APPLICATION, IsIconic, LoadIconW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
                PostQuitMessage, RegisterClassExW, SW_RESTORE, SW_SHOW, SetForegroundWindow,
                ShowWindow, SwitchToThisWindow, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
                TrackPopupMenu, TranslateMessage, WM_APP,
                WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
                WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
            },
        },
    };

    use super::{SystemCommand, TrayState};

    const WM_TRAY: u32 = WM_APP + 1;
    const WM_TRAY_UPDATE: u32 = WM_APP + 2;
    const TRAY_ICON_ID: u32 = 1;
    const HOTKEY_PLAY_PAUSE: i32 = 1;
    const HOTKEY_NEXT: i32 = 2;
    const HOTKEY_PREVIOUS: i32 = 3;
    const HOTKEY_STOP: i32 = 4;

    struct TrayContext {
        commands: Mutex<mpsc::Sender<SystemCommand>>,
        state: Mutex<TrayState>,
        hwnd: AtomicIsize,
    }

    static TRAY_CONTEXT: Mutex<Option<Arc<TrayContext>>> = Mutex::new(None);

    /// Keeps the release-build single-instance mutex alive while the app runs.
    /// Dev/debug builds skip acquiring it and deliberately allow multiple instances.
    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }

    /// Returns Some(guard) when this process may start, or None after activating
    /// the already running release instance. Call before loading state, starting
    /// the audio engine, or registering tray/hotkey integration.
    pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
        let name = wide("Local\\X-MUSIC-SingleInstance");
        let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if handle.is_null() {
            // Fail open if the OS rejects the mutex; never prevent the app from starting.
            return Some(SingleInstanceGuard { handle });
        }
        let already_exists = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
        if already_exists {
            unsafe {
                CloseHandle(handle);
            }
            activate_existing_window();
            return None;
        }
        Some(SingleInstanceGuard { handle })
    }

    fn activate_existing_window() {
        let class_name = wide("Zed::Window");
        let title = wide("X-MUSIC");
        let deadline = Instant::now() + Duration::from_secs(3);
        let hwnd = loop {
            let hwnd = unsafe { FindWindowW(class_name.as_ptr(), title.as_ptr()) };
            if !hwnd.is_null() || Instant::now() >= deadline {
                break hwnd;
            }
            thread::sleep(Duration::from_millis(50));
        };
        if hwnd.is_null() {
            return;
        }
        unsafe {
            let foreground = GetForegroundWindow();
            let foreground_thread = if foreground.is_null() {
                0
            } else {
                GetWindowThreadProcessId(foreground, null_mut())
            };
            let target_thread = GetWindowThreadProcessId(hwnd, null_mut());
            let current_thread = GetCurrentThreadId();
            let attach_foreground = foreground_thread != 0 && foreground_thread != current_thread;
            let attach_target = target_thread != 0
                && target_thread != current_thread
                && target_thread != foreground_thread;
            if attach_foreground {
                AttachThreadInput(current_thread, foreground_thread, 1);
            }
            if attach_target {
                AttachThreadInput(current_thread, target_thread, 1);
            }
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
            SwitchToThisWindow(hwnd, 1);
            SetFocus(hwnd);
            if attach_target {
                AttachThreadInput(current_thread, target_thread, 0);
            }
            if attach_foreground {
                AttachThreadInput(current_thread, foreground_thread, 0);
            }
        }
    }

    pub struct SystemIntegration {
        commands: Receiver<SystemCommand>,
        context: Arc<TrayContext>,
    }

    impl SystemIntegration {
        pub fn start() -> Self {
            let (tx, rx) = mpsc::channel();
            let context = Arc::new(TrayContext {
                commands: Mutex::new(tx),
                state: Mutex::new(TrayState::default()),
                hwnd: AtomicIsize::new(0),
            });
            if let Ok(mut guard) = TRAY_CONTEXT.lock() {
                *guard = Some(context.clone());
            }
            let thread_context = context.clone();
            let _ = thread::Builder::new()
                .name("xmusic-tray".to_owned())
                .spawn(move || run_message_loop(thread_context));
            Self {
                commands: rx,
                context,
            }
        }

        pub fn update(&self, state: TrayState) {
            let changed = match self.context.state.lock() {
                Ok(mut guard) => {
                    if *guard == state {
                        false
                    } else {
                        *guard = state;
                        true
                    }
                }
                Err(_) => false,
            };
            if changed {
                let hwnd = self.context.hwnd.load(Ordering::SeqCst);
                if hwnd != 0 {
                    unsafe {
                        PostMessageW(hwnd as HWND, WM_TRAY_UPDATE, 0, 0);
                    }
                }
            }
        }

        pub fn try_recv(&self) -> Option<SystemCommand> {
            self.commands.try_recv().ok()
        }

        pub fn shutdown(&self) {
            let hwnd = self.context.hwnd.load(Ordering::SeqCst);
            if hwnd != 0 {
                unsafe {
                    PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
                }
            }
        }
    }

    impl Drop for SystemIntegration {
        fn drop(&mut self) {
            self.shutdown();
            if let Ok(mut guard) = TRAY_CONTEXT.lock() {
                if guard
                    .as_ref()
                    .is_some_and(|existing| Arc::ptr_eq(existing, &self.context))
                {
                    *guard = None;
                }
            }
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn load_app_icon() -> HICON {
        unsafe {
            let module = GetModuleHandleW(null());
            let icon = LoadIconW(module, 1 as *const u16);
            if icon.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                icon
            }
        }
    }

    fn send_command(context: &TrayContext, command: SystemCommand) {
        if let Ok(sender) = context.commands.lock() {
            let _ = sender.send(command);
        }
    }

    fn notify_data(hwnd: HWND, icon: *mut core::ffi::c_void, tooltip: &str) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: icon,
            ..Default::default()
        };
        let chars: Vec<u16> = tooltip.encode_utf16().take(127).collect();
        data.szTip[..chars.len()].copy_from_slice(&chars);
        data
    }

    fn update_tooltip(hwnd: HWND, context: &TrayContext) {
        let tooltip = context
            .state
            .lock()
            .map(|state| state.tooltip.clone())
            .unwrap_or_default();
        let chars: Vec<u16> = tooltip.encode_utf16().take(127).collect();
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        data.szTip[..chars.len()].copy_from_slice(&chars);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    fn append_item(menu: *mut core::ffi::c_void, id: usize, label: &str) {
        let text = wide(label);
        unsafe {
            AppendMenuW(menu, MF_STRING, id, text.as_ptr());
        }
    }

    fn show_menu(hwnd: HWND, context: &TrayContext) {
        let state = context
            .state
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let play_label = if state.playing {
                &state.pause_label
            } else {
                &state.play_label
            };
            append_item(menu, 1, play_label);
            append_item(menu, 2, &state.previous_label);
            append_item(menu, 3, &state.next_label);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            append_item(menu, 4, &state.show_label);
            append_item(menu, 5, &state.quit_label);

            let mut point = POINT { x: 0, y: 0 };
            GetCursorPos(&mut point);
            SetForegroundWindow(hwnd);
            let selected = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_BOTTOMALIGN,
                point.x,
                point.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(hwnd, WM_NULL, 0, 0);

            match selected {
                1 => send_command(context, SystemCommand::TogglePlayback),
                2 => send_command(context, SystemCommand::PreviousTrack),
                3 => send_command(context, SystemCommand::NextTrack),
                4 => send_command(context, SystemCommand::Show),
                5 => send_command(context, SystemCommand::Quit),
                _ => {}
            }
        }
    }

    fn current_context() -> Option<Arc<TrayContext>> {
        TRAY_CONTEXT.lock().ok().and_then(|guard| guard.clone())
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_TRAY => {
                let event = (lparam as usize & 0xFFFF) as u32;
                if let Some(context) = current_context() {
                    match event {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                            send_command(&context, SystemCommand::Show)
                        }
                        WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd, &context),
                        _ => {}
                    }
                }
                0
            }
            WM_HOTKEY => {
                if let Some(context) = current_context() {
                    let command = match wparam as i32 {
                        HOTKEY_PLAY_PAUSE => Some(SystemCommand::TogglePlayback),
                        HOTKEY_NEXT => Some(SystemCommand::NextTrack),
                        HOTKEY_PREVIOUS => Some(SystemCommand::PreviousTrack),
                        HOTKEY_STOP => Some(SystemCommand::Stop),
                        _ => None,
                    };
                    if let Some(command) = command {
                        send_command(&context, command);
                    }
                }
                0
            }
            WM_TRAY_UPDATE => {
                if let Some(context) = current_context() {
                    update_tooltip(hwnd, &context);
                }
                0
            }
            WM_CLOSE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                let icon = load_app_icon();
                let data = notify_data(hwnd, icon, "");
                unsafe {
                    Shell_NotifyIconW(NIM_DELETE, &data);
                    for id in [
                        HOTKEY_PLAY_PAUSE,
                        HOTKEY_NEXT,
                        HOTKEY_PREVIOUS,
                        HOTKEY_STOP,
                    ] {
                        UnregisterHotKey(hwnd, id);
                    }
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    fn run_message_loop(context: Arc<TrayContext>) {
        unsafe {
            let hinstance = GetModuleHandleW(null());
            let class_name = wide("XMusicTrayWindow");
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(window_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: null_mut(),
            };
            RegisterClassExW(&class);
            let title = wide("X-MUSIC");
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                hinstance,
                null(),
            );
            if hwnd.is_null() {
                return;
            }
            context.hwnd.store(hwnd as isize, Ordering::SeqCst);

            let icon = load_app_icon();
            RegisterHotKey(
                hwnd,
                HOTKEY_PLAY_PAUSE,
                MOD_NOREPEAT,
                VK_MEDIA_PLAY_PAUSE as u32,
            );
            RegisterHotKey(hwnd, HOTKEY_NEXT, MOD_NOREPEAT, VK_MEDIA_NEXT_TRACK as u32);
            RegisterHotKey(
                hwnd,
                HOTKEY_PREVIOUS,
                MOD_NOREPEAT,
                VK_MEDIA_PREV_TRACK as u32,
            );
            RegisterHotKey(hwnd, HOTKEY_STOP, MOD_NOREPEAT, VK_MEDIA_STOP as u32);

            let tooltip = context
                .state
                .lock()
                .map(|state| state.tooltip.clone())
                .unwrap_or_default();
            let data = notify_data(hwnd, icon, &tooltip);
            Shell_NotifyIconW(NIM_ADD, &data);

            let mut message = MSG::default();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::sync::mpsc;

    use super::{SystemCommand, TrayState};

    pub struct SingleInstanceGuard;

    pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }

    pub struct SystemIntegration {
        commands: mpsc::Receiver<SystemCommand>,
    }

    impl SystemIntegration {
        pub fn start() -> Self {
            let (tx, rx) = mpsc::channel();
            drop(tx);
            Self { commands: rx }
        }

        pub fn update(&self, _state: TrayState) {}

        pub fn try_recv(&self) -> Option<SystemCommand> {
            self.commands.try_recv().ok()
        }

        pub fn shutdown(&self) {}
    }
}

pub use platform::{SystemIntegration, acquire_single_instance};
