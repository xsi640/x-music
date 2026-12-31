//! Windows system integration: notification-area icon/menu and media hotkeys.
//!
//! The tray window lives on a dedicated message-loop thread; playback actions
//! are forwarded to the GPUI foreground loop through a channel polled from
//! `XMusicApp::tick`. All user-facing labels are localized by the app and
//! pushed through [`TrayState`], so this module stays copy-agnostic.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemCommand {
    TogglePlayback,
    Play,
    Pause,
    NextTrack,
    PreviousTrack,
    ToggleShuffle,
    SetShuffle(bool),
    SetVolumeMilli(u16),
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
    pub shuffle_label: String,
    pub show_label: String,
    pub quit_label: String,
    pub tooltip: String,
    pub playing: bool,
    pub shuffle: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_id: u64,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub volume_milli: u16,
}

impl Default for TrayState {
    fn default() -> Self {
        Self {
            play_label: "Play".to_owned(),
            pause_label: "Pause".to_owned(),
            previous_label: "Previous".to_owned(),
            next_label: "Next".to_owned(),
            shuffle_label: "Shuffle".to_owned(),
            show_label: "Show X-MUSIC".to_owned(),
            quit_label: "Quit".to_owned(),
            tooltip: "X-MUSIC".to_owned(),
            playing: false,
            shuffle: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            track_id: 0,
            duration_ms: 0,
            position_ms: 0,
            volume_milli: 500,
        }
    }
}

#[cfg(unix)]
pub(crate) mod unix_instance {
    use std::{
        fs,
        os::unix::net::{UnixListener, UnixStream},
        path::PathBuf,
        sync::atomic::{AtomicBool, Ordering},
        thread,
    };

    static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);

    pub struct SingleInstanceGuard {
        path: PathBuf,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    fn socket_path() -> PathBuf {
        #[cfg(target_os = "linux")]
        if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR")
            && !runtime_dir.is_empty()
        {
            return PathBuf::from(runtime_dir).join("x-music-single-instance.sock");
        }
        std::env::temp_dir().join("x-music-single-instance.sock")
    }

    pub fn acquire() -> Option<SingleInstanceGuard> {
        use std::io::Write;

        let path = socket_path();
        if let Ok(mut stream) = UnixStream::connect(&path) {
            let _ = stream.write_all(b"show\n");
            let _ = stream.flush();
            return None;
        }
        let _ = fs::remove_file(&path);
        let listener = UnixListener::bind(&path).ok()?;
        let spawned = thread::Builder::new()
            .name("xmusic-single-instance".to_owned())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stream.is_ok() {
                        SHOW_REQUESTED.store(true, Ordering::SeqCst);
                    }
                }
            });
        if spawned.is_err() {
            let _ = fs::remove_file(&path);
            return None;
        }
        Some(SingleInstanceGuard { path })
    }

    pub fn take_show_request() -> bool {
        SHOW_REQUESTED.swap(false, Ordering::SeqCst)
    }
}

#[cfg(windows)]
mod platform {
    use std::{
        cell::RefCell,
        mem::size_of,
        ptr::{null, null_mut},
        sync::{
            Arc, Mutex,
            atomic::{AtomicIsize, AtomicU32, Ordering},
            mpsc::{self, Receiver},
        },
        thread,
        time::{Duration, Instant},
    };

    use windows::{
        Win32::{
            Foundation::HWND as WinHwnd,
            System::Com::{
                CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            UI::{
                Shell::{
                    ITaskbarList3, THB_FLAGS, THB_ICON, THB_TOOLTIP, THBF_ENABLED, THUMBBUTTON,
                },
                WindowsAndMessaging::HICON as WinHicon,
            },
        },
        core::GUID,
    };
    use windows_sys::Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT,
            WPARAM,
        },
        Graphics::Gdi::{
            BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
            DeleteObject, GetDC, ReleaseDC,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            Threading::{AttachThreadInput, CreateMutexW, GetCurrentThreadId},
        },
        UI::{
            Input::KeyboardAndMouse::{
                MOD_NOREPEAT, RegisterHotKey, SetFocus, UnregisterHotKey, VK_MEDIA_NEXT_TRACK,
                VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
            },
            Shell::{
                DefSubclassProc, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NOTIFYICONDATAW, RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
                ShellExecuteW,
            },
            WindowsAndMessaging::{
                AppendMenuW, BringWindowToTop, CreateIconIndirect, CreatePopupMenu,
                CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow,
                DispatchMessageW, FindWindowW, GetCursorPos, GetForegroundWindow, GetMessageW,
                GetSystemMetrics, GetWindowThreadProcessId, HICON, HWND_MESSAGE, ICONINFO,
                IDI_APPLICATION, IsIconic, KillTimer, LoadIconW, MF_SEPARATOR, MF_STRING, MSG,
                PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
                SM_CXSMICON, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SetForegroundWindow, SetTimer,
                ShowWindow,
                SwitchToThisWindow, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
                TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU,
                WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
                WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW,
            },
        },
    };

    use super::{SystemCommand, TrayState};

    const WM_TRAY: u32 = WM_APP + 1;
    const WM_TRAY_UPDATE: u32 = WM_APP + 2;
    const WM_THUMB_INIT: u32 = WM_APP + 3;
    const WM_TRAY_THEME: u32 = WM_APP + 4;
    const WM_THEMECHANGED: u32 = 0x031A;
    const TRAY_ICON_ID: u32 = 1;
    const MAIN_SUBCLASS_ID: usize = 0x584D_5553;
    const TIMER_THUMB_INIT: usize = 1;
    const THUMB_PREVIOUS: u32 = 1;
    const THUMB_PLAY_PAUSE: u32 = 2;
    const THUMB_NEXT: u32 = 3;
    const THUMB_SHUFFLE: u32 = 4;
    const THBN_CLICKED: u32 = 0x1800;
    const TASKBAR_LIST_CLSID: GUID = GUID::from_u128(0x56fdf344_fd6d_11d0_958a_006097c9a090);
    static TASKBAR_BUTTON_CREATED: AtomicU32 = AtomicU32::new(0);
    const HOTKEY_PLAY_PAUSE: i32 = 1;
    const HOTKEY_NEXT: i32 = 2;
    const HOTKEY_PREVIOUS: i32 = 3;
    const HOTKEY_STOP: i32 = 4;

    struct TrayContext {
        commands: Mutex<mpsc::Sender<SystemCommand>>,
        state: Mutex<TrayState>,
        hwnd: AtomicIsize,
        main_hwnd: AtomicIsize,
        icon: AtomicIsize,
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

    pub fn open_external_url(url: &str) -> bool {
        let operation = wide("open");
        let target = wide(url);
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                operation.as_ptr(),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        (result as isize) > 32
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
                main_hwnd: AtomicIsize::new(0),
                icon: AtomicIsize::new(0),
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

        pub fn attach_window(&self, hwnd: isize) {
            if hwnd == 0 {
                return;
            }
            let previous = self.context.main_hwnd.swap(hwnd, Ordering::SeqCst);
            if previous != 0 && previous != hwnd {
                unsafe {
                    RemoveWindowSubclass(
                        previous as HWND,
                        Some(main_window_proc),
                        MAIN_SUBCLASS_ID,
                    );
                }
            }
            if previous != hwnd {
                let _ = taskbar_button_created_message();
                unsafe {
                    SetWindowSubclass(hwnd as HWND, Some(main_window_proc), MAIN_SUBCLASS_ID, 0);
                }
            }
            let tray = self.context.hwnd.load(Ordering::SeqCst);
            if tray != 0 {
                unsafe {
                    PostMessageW(tray as HWND, WM_THUMB_INIT, 0, 0);
                }
            }
        }

        pub fn try_recv(&self) -> Option<SystemCommand> {
            self.commands.try_recv().ok()
        }

        pub fn shutdown(&self) {
            let main = self.context.main_hwnd.swap(0, Ordering::SeqCst);
            if main != 0 {
                unsafe {
                    RemoveWindowSubclass(main as HWND, Some(main_window_proc), MAIN_SUBCLASS_ID);
                }
            }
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

    fn tray_icon_contains(x: f32, y: f32) -> bool {
        let dx = x - 0.5;
        let dy = y - 0.5;
        let radius_sq = dx * dx + dy * dy;
        (radius_sq <= 0.42 * 0.42 && radius_sq >= 0.31 * 0.31)
            || radius_sq <= 0.16 * 0.16
    }

    fn create_tray_icon(light_theme: bool) -> HICON {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let size = if size <= 0 { 16 } else { size.clamp(16, 32) as u32 };
        let color = if light_theme {
            (24, 32, 44)
        } else {
            (246, 248, 252)
        };
        let icon = create_monochrome_icon(size, color, tray_icon_contains);
        if icon.is_null() {
            unsafe {
                LoadIconW(null_mut(), IDI_APPLICATION)
            }
        } else {
            icon
        }
    }

    fn refresh_tray_icon(hwnd: HWND, context: &TrayContext) {
        let icon = create_tray_icon(system_uses_light_theme());
        let previous = context.icon.swap(icon as isize, Ordering::SeqCst) as HICON;
        let tooltip = context
            .state
            .lock()
            .map(|state| state.tooltip.clone())
            .unwrap_or_default();
        let data = notify_data(hwnd, icon, &tooltip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
            if !previous.is_null() {
                DestroyIcon(previous);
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

    #[derive(Clone, Copy)]
    enum ThumbnailGlyph {
        Previous,
        Play,
        Pause,
        Next,
        Shuffle,
    }

    struct ThumbnailIcons {
        previous: HICON,
        play: HICON,
        pause: HICON,
        next: HICON,
        shuffle_off: HICON,
        shuffle_on: HICON,
    }

    impl Drop for ThumbnailIcons {
        fn drop(&mut self) {
            for icon in [
                self.previous,
                self.play,
                self.pause,
                self.next,
                self.shuffle_off,
                self.shuffle_on,
            ] {
                if !icon.is_null() {
                    unsafe {
                        DestroyIcon(icon);
                    }
                }
            }
        }
    }

    struct ThumbnailState {
        taskbar: ITaskbarList3,
        icons: ThumbnailIcons,
        registered: bool,
    }

    thread_local! {
        static THUMBNAILS: RefCell<Option<ThumbnailState>> = RefCell::new(None);
    }
    static THUMB_REGISTER_ATTEMPTS: AtomicU32 = AtomicU32::new(0);

    fn taskbar_button_created_message() -> u32 {
        let existing = TASKBAR_BUTTON_CREATED.load(Ordering::Acquire);
        if existing != 0 {
            return existing;
        }
        let name = wide("TaskbarButtonCreated");
        let id = unsafe { RegisterWindowMessageW(name.as_ptr()) };
        if id != 0 {
            TASKBAR_BUTTON_CREATED.store(id, Ordering::Release);
        }
        id
    }

    fn system_uses_light_theme() -> bool {
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let value_name = wide("SystemUsesLightTheme");
        let mut value: u32 = 0;
        let mut size = size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value_name.as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                &mut value as *mut u32 as *mut core::ffi::c_void,
                &mut size,
            )
        };
        status == 0 && value != 0
    }

    fn in_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    }

    fn in_tri(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
        let cross = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
            (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
        };
        let p = (px, py);
        let d1 = cross(a, b, p);
        let d2 = cross(b, c, p);
        let d3 = cross(c, a, p);
        let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
        let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
        !(has_neg && has_pos)
    }

    fn in_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32), radius: f32) -> bool {
        let vx = b.0 - a.0;
        let vy = b.1 - a.1;
        let wx = px - a.0;
        let wy = py - a.1;
        let len_sq = vx * vx + vy * vy;
        if len_sq <= f32::EPSILON {
            return (px - a.0).powi(2) + (py - a.1).powi(2) <= radius * radius;
        }
        let t = ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0);
        let dx = px - (a.0 + vx * t);
        let dy = py - (a.1 + vy * t);
        dx * dx + dy * dy <= radius * radius
    }

    fn icon_contains(glyph: ThumbnailGlyph, x: f32, y: f32) -> bool {
        match glyph {
            ThumbnailGlyph::Previous => {
                in_rect(x, y, 0.22, 0.24, 0.32, 0.76)
                    || in_tri(x, y, (0.68, 0.24), (0.68, 0.76), (0.34, 0.5))
            }
            ThumbnailGlyph::Play => {
                in_tri(x, y, (0.34, 0.22), (0.78, 0.50), (0.34, 0.78))
            }
            ThumbnailGlyph::Pause => {
                in_rect(x, y, 0.32, 0.24, 0.44, 0.76)
                    || in_rect(x, y, 0.56, 0.24, 0.68, 0.76)
            }
            ThumbnailGlyph::Next => {
                in_rect(x, y, 0.68, 0.24, 0.78, 0.76)
                    || in_tri(x, y, (0.32, 0.24), (0.32, 0.76), (0.66, 0.5))
            }
            ThumbnailGlyph::Shuffle => {
                let radius = 0.055;
                in_segment(x, y, (0.14, 0.30), (0.26, 0.30), radius)
                    || in_segment(x, y, (0.26, 0.30), (0.66, 0.70), radius)
                    || in_segment(x, y, (0.66, 0.70), (0.80, 0.70), radius)
                    || in_tri(x, y, (0.89, 0.70), (0.74, 0.60), (0.74, 0.80))
                    || in_segment(x, y, (0.14, 0.70), (0.26, 0.70), radius)
                    || in_segment(x, y, (0.26, 0.70), (0.66, 0.30), radius)
                    || in_segment(x, y, (0.66, 0.30), (0.80, 0.30), radius)
                    || in_tri(x, y, (0.89, 0.30), (0.74, 0.20), (0.74, 0.40))
            }
        }
    }

    fn create_monochrome_icon(
        size: u32,
        color: (u8, u8, u8),
        contains: impl Fn(f32, f32) -> bool,
    ) -> HICON {
        let mut pixels = vec![0_u32; (size * size) as usize];
        let samples = 4_u32;
        for y in 0..size {
            for x in 0..size {
                let mut hits = 0_u32;
                for sy in 0..samples {
                    for sx in 0..samples {
                        let px = (x as f32 + (sx as f32 + 0.5) / samples as f32) / size as f32;
                        let py = (y as f32 + (sy as f32 + 0.5) / samples as f32) / size as f32;
                        if contains(px, py) {
                            hits += 1;
                        }
                    }
                }
                if hits > 0 {
                    let alpha = (hits * 255 / (samples * samples)) as u32;
                    let r = (u32::from(color.0) * alpha) / 255;
                    let g = (u32::from(color.1) * alpha) / 255;
                    let b = (u32::from(color.2) * alpha) / 255;
                    pixels[(y * size + x) as usize] = (alpha << 24) | (r << 16) | (g << 8) | b;
                }
            }
        }
        unsafe {
            let dc = GetDC(null_mut());
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size as i32,
                    biHeight: -(size as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let color_bitmap = CreateDIBSection(
                dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                null_mut(),
                0,
            );
            if color_bitmap.is_null() || bits.is_null() {
                ReleaseDC(null_mut(), dc);
                return null_mut();
            }
            std::ptr::copy_nonoverlapping(
                pixels.as_ptr(),
                bits as *mut u32,
                pixels.len(),
            );
            let mask_stride = ((size + 15) / 16) * 2;
            let mask_bits = vec![0_u8; (mask_stride * size) as usize];
            let mask_bitmap = CreateBitmap(
                size as i32,
                size as i32,
                1,
                1,
                mask_bits.as_ptr() as *const core::ffi::c_void,
            );
            if mask_bitmap.is_null() {
                DeleteObject(color_bitmap as _);
                ReleaseDC(null_mut(), dc);
                return null_mut();
            }
            let info = ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask_bitmap,
                hbmColor: color_bitmap,
            };
            let icon = CreateIconIndirect(&info);
            DeleteObject(mask_bitmap as _);
            DeleteObject(color_bitmap as _);
            ReleaseDC(null_mut(), dc);
            icon
        }
    }

    fn create_thumbnail_icon(size: u32, glyph: ThumbnailGlyph, color: (u8, u8, u8)) -> HICON {
        create_monochrome_icon(size, color, |x, y| icon_contains(glyph, x, y))
    }

    impl ThumbnailState {
        fn new() -> Option<Self> {
            let taskbar: ITaskbarList3 =
                unsafe { CoCreateInstance(&TASKBAR_LIST_CLSID, None, CLSCTX_ALL) }.ok()?;
            unsafe {
                taskbar.HrInit().ok()?;
            }
            let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
            let size = if size <= 0 { 16 } else { size.clamp(16, 32) as u32 };
            let light = system_uses_light_theme();
            let fg = if light { (24, 32, 44) } else { (246, 248, 252) };
            let accent = if light { (2, 132, 199) } else { (56, 189, 248) };
            let icons = ThumbnailIcons {
                previous: create_thumbnail_icon(size, ThumbnailGlyph::Previous, fg),
                play: create_thumbnail_icon(size, ThumbnailGlyph::Play, fg),
                pause: create_thumbnail_icon(size, ThumbnailGlyph::Pause, fg),
                next: create_thumbnail_icon(size, ThumbnailGlyph::Next, fg),
                shuffle_off: create_thumbnail_icon(size, ThumbnailGlyph::Shuffle, fg),
                shuffle_on: create_thumbnail_icon(size, ThumbnailGlyph::Shuffle, accent),
            };
            if [
                icons.previous,
                icons.play,
                icons.pause,
                icons.next,
                icons.shuffle_off,
                icons.shuffle_on,
            ]
            .iter()
            .any(|icon| icon.is_null())
            {
                return None;
            }
            Some(Self {
                taskbar,
                icons,
                registered: false,
            })
        }

        fn buttons(&self, state: &TrayState) -> Vec<THUMBBUTTON> {
            let make = |id: u32, icon: HICON, tooltip: &str| {
                let mut button = THUMBBUTTON::default();
                button.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
                button.iId = id;
                button.hIcon = WinHicon(icon);
                let chars: Vec<u16> = tooltip.encode_utf16().take(259).collect();
                button.szTip[..chars.len()].copy_from_slice(&chars);
                button.dwFlags = THBF_ENABLED;
                button
            };
            let play_label = if state.playing {
                state.pause_label.as_str()
            } else {
                state.play_label.as_str()
            };
            let play_icon = if state.playing {
                self.icons.pause
            } else {
                self.icons.play
            };
            let shuffle_icon = if state.shuffle {
                self.icons.shuffle_on
            } else {
                self.icons.shuffle_off
            };
            vec![
                make(THUMB_PREVIOUS, self.icons.previous, &state.previous_label),
                make(THUMB_PLAY_PAUSE, play_icon, play_label),
                make(THUMB_NEXT, self.icons.next, &state.next_label),
                make(THUMB_SHUFFLE, shuffle_icon, &state.shuffle_label),
            ]
        }

        fn register(&mut self, hwnd: HWND, state: &TrayState) -> bool {
            let buttons = self.buttons(state);
            match unsafe { self.taskbar.ThumbBarAddButtons(WinHwnd(hwnd as *mut _), &buttons) } {
                Ok(()) => {
                    self.registered = true;
                    true
                }
                Err(_) => false,
            }
        }

        fn update(&mut self, hwnd: HWND, state: &TrayState) -> bool {
            if !self.registered {
                return false;
            }
            let buttons = self.buttons(state);
            match unsafe {
                self.taskbar
                    .ThumbBarUpdateButtons(WinHwnd(hwnd as *mut _), &buttons)
            } {
                Ok(()) => true,
                Err(_) => {
                    self.registered = false;
                    false
                }
            }
        }
    }

    fn ensure_thumbnail_toolbar(tray_hwnd: HWND, context: &TrayContext) {
        let main = context.main_hwnd.load(Ordering::SeqCst);
        if main == 0 {
            return;
        }
        let state = context
            .state
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        let success = THUMBNAILS.with(|cell| {
            let mut guard = cell.borrow_mut();
            if guard.is_none() {
                *guard = ThumbnailState::new();
            }
            let Some(thumbnails) = guard.as_mut() else {
                return false;
            };
            if thumbnails.registered {
                thumbnails.update(main as HWND, &state)
            } else {
                thumbnails.register(main as HWND, &state)
            }
        });
        unsafe {
            if success {
                THUMB_REGISTER_ATTEMPTS.store(0, Ordering::Relaxed);
                KillTimer(tray_hwnd, TIMER_THUMB_INIT);
            } else if THUMB_REGISTER_ATTEMPTS.fetch_add(1, Ordering::Relaxed) < 20 {
                SetTimer(tray_hwnd, TIMER_THUMB_INIT, 500, None);
            } else {
                KillTimer(tray_hwnd, TIMER_THUMB_INIT);
            }
        }
    }

    fn update_thumbnail_buttons(context: &TrayContext) {
        let main = context.main_hwnd.load(Ordering::SeqCst);
        if main == 0 {
            return;
        }
        let state = context
            .state
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        THUMBNAILS.with(|cell| {
            if let Some(thumbnails) = cell.borrow_mut().as_mut()
                && thumbnails.registered
            {
                let _ = thumbnails.update(main as HWND, &state);
            }
        });
    }

    unsafe extern "system" fn main_window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _uid: usize,
        _refdata: usize,
    ) -> LRESULT {
        if message == WM_COMMAND {
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            let id = (wparam & 0xFFFF) as u32;
            if code == THBN_CLICKED {
                let command = match id {
                    THUMB_PREVIOUS => Some(SystemCommand::PreviousTrack),
                    THUMB_PLAY_PAUSE => Some(SystemCommand::TogglePlayback),
                    THUMB_NEXT => Some(SystemCommand::NextTrack),
                    THUMB_SHUFFLE => Some(SystemCommand::ToggleShuffle),
                    _ => None,
                };
                if let Some(command) = command {
                    if let Some(context) = current_context() {
                        send_command(&context, command);
                    }
                    return 0;
                }
            }
        } else if message == WM_SETTINGCHANGE || message == WM_THEMECHANGED {
            if let Some(context) = current_context() {
                let tray = context.hwnd.load(Ordering::SeqCst);
                if tray != 0 {
                    unsafe {
                        PostMessageW(tray as HWND, WM_TRAY_THEME, 0, 0);
                    }
                }
            }
        } else if message == taskbar_button_created_message() {
            THUMB_REGISTER_ATTEMPTS.store(0, Ordering::Relaxed);
            if let Some(context) = current_context() {
                let tray = context.hwnd.load(Ordering::SeqCst);
                if tray != 0 {
                    unsafe {
                        PostMessageW(tray as HWND, WM_THUMB_INIT, 0, 0);
                    }
                }
            }
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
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
                    update_thumbnail_buttons(&context);
                }
                0
            }
            WM_TRAY_THEME | WM_SETTINGCHANGE => {
                if let Some(context) = current_context() {
                    refresh_tray_icon(hwnd, &context);
                    THUMBNAILS.with(|cell| {
                        cell.borrow_mut().take();
                    });
                    ensure_thumbnail_toolbar(hwnd, &context);
                }
                0
            }
            WM_THUMB_INIT => {
                if let Some(context) = current_context() {
                    ensure_thumbnail_toolbar(hwnd, &context);
                }
                0
            }
            WM_TIMER if wparam == TIMER_THUMB_INIT => {
                if let Some(context) = current_context() {
                    ensure_thumbnail_toolbar(hwnd, &context);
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
                if let Some(context) = current_context() {
                    let main = context.main_hwnd.swap(0, Ordering::SeqCst);
                    if main != 0 {
                        unsafe {
                            RemoveWindowSubclass(
                                main as HWND,
                                Some(main_window_proc),
                                MAIN_SUBCLASS_ID,
                            );
                        }
                    }
                }
                THUMBNAILS.with(|cell| {
                    cell.borrow_mut().take();
                });
                let icon = current_context()
                    .map(|context| context.icon.swap(0, Ordering::SeqCst) as HICON)
                    .unwrap_or(null_mut());
                let data = notify_data(hwnd, icon, "");
                unsafe {
                    KillTimer(hwnd, TIMER_THUMB_INIT);
                    Shell_NotifyIconW(NIM_DELETE, &data);
                    if !icon.is_null() {
                        DestroyIcon(icon);
                    }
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
            let com_initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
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

            let icon = create_tray_icon(system_uses_light_theme());
            context.icon.store(icon as isize, Ordering::SeqCst);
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

            if context.main_hwnd.load(Ordering::SeqCst) != 0 {
                PostMessageW(hwnd, WM_THUMB_INIT, 0, 0);
            }
            let mut message = MSG::default();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            if com_initialized {
                CoUninitialize();
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::{
        ffi::{CStr, CString, c_char, c_long, c_void},
        process::{Command, Stdio},
        sync::{Mutex, mpsc::{self, Receiver, Sender}},
        time::{Duration, Instant},
    };

    use super::{SystemCommand, TrayState};

    pub use super::unix_instance::acquire as acquire_single_instance;

    type Id = *mut c_void;
    type Sel = *const c_void;

    #[link(name = "MediaPlayer", kind = "framework")]
    unsafe extern "C" {
        static MPMediaItemPropertyTitle: Id;
        static MPMediaItemPropertyArtist: Id;
        static MPMediaItemPropertyAlbumTitle: Id;
        static MPMediaItemPropertyPlaybackDuration: Id;
        static MPNowPlayingInfoPropertyElapsedPlaybackTime: Id;
        static MPNowPlayingInfoPropertyPlaybackRate: Id;
    }

    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_allocateClassPair(superclass: Id, name: *const c_char, extra: usize) -> Id;
        fn class_addMethod(cls: Id, name: Sel, imp: *const c_void, types: *const c_char) -> bool;
        fn objc_registerClassPair(cls: Id);
        fn objc_msgSend();
    }

    static COMMAND_TX: Mutex<Option<Sender<SystemCommand>>> = Mutex::new(None);

    fn dispatch(command: SystemCommand) {
        if let Ok(guard) = COMMAND_TX.lock()
            && let Some(tx) = guard.as_ref()
        {
            let _ = tx.send(command);
        }
    }

    unsafe fn selector(name: &CStr) -> Sel {
        unsafe { sel_registerName(name.as_ptr()) }
    }

    unsafe fn class(name: &CStr) -> Id {
        unsafe { objc_getClass(name.as_ptr()) }
    }

    unsafe fn msg_send_address() -> *const c_void {
        objc_msgSend as unsafe extern "C" fn() as *const c_void
    }

    unsafe fn msg0<R>(obj: Id, name: &CStr) -> R {
        let function: unsafe extern "C" fn(Id, Sel) -> R =
            unsafe { std::mem::transmute(unsafe { msg_send_address() }) };
        unsafe { function(obj, selector(name)) }
    }

    unsafe fn msg1<R, A>(obj: Id, name: &CStr, arg: A) -> R {
        let function: unsafe extern "C" fn(Id, Sel, A) -> R =
            unsafe { std::mem::transmute(unsafe { msg_send_address() }) };
        unsafe { function(obj, selector(name), arg) }
    }

    unsafe fn msg2<R, A, B>(obj: Id, name: &CStr, first: A, second: B) -> R {
        let function: unsafe extern "C" fn(Id, Sel, A, B) -> R =
            unsafe { std::mem::transmute(unsafe { msg_send_address() }) };
        unsafe { function(obj, selector(name), first, second) }
    }

    unsafe fn msg3<R, A, B, C>(obj: Id, name: &CStr, first: A, second: B, third: C) -> R {
        let function: unsafe extern "C" fn(Id, Sel, A, B, C) -> R =
            unsafe { std::mem::transmute(unsafe { msg_send_address() }) };
        unsafe { function(obj, selector(name), first, second, third) }
    }

    unsafe fn release(obj: Id) {
        if !obj.is_null() {
            let _: () = unsafe { msg0(obj, c"release") };
        }
    }

    unsafe fn ns_string(value: &str) -> Id {
        let text = CString::new(value.replace('\0', " ")).unwrap_or_default();
        let alloc: Id = unsafe { msg0(unsafe { class(c"NSString") }, c"alloc") };
        unsafe { msg1(alloc, c"initWithUTF8String:", text.as_ptr()) }
    }

    unsafe fn ns_number(value: f64) -> Id {
        let alloc: Id = unsafe { msg0(unsafe { class(c"NSNumber") }, c"alloc") };
        unsafe { msg1(alloc, c"initWithDouble:", value) }
    }

    unsafe extern "C" fn on_menu_item(_this: Id, _cmd: Sel, sender: Id) {
        if sender.is_null() {
            return;
        }
        let tag: c_long = unsafe { msg0(sender, c"tag") };
        let command = match tag {
            1 => SystemCommand::TogglePlayback,
            2 => SystemCommand::PreviousTrack,
            3 => SystemCommand::NextTrack,
            4 => SystemCommand::ToggleShuffle,
            5 => SystemCommand::Show,
            6 => SystemCommand::Quit,
            _ => return,
        };
        dispatch(command);
    }

    unsafe extern "C" fn on_media_play(_this: Id, _cmd: Sel, _event: Id) -> isize {
        dispatch(SystemCommand::Play);
        0
    }

    unsafe extern "C" fn on_media_pause(_this: Id, _cmd: Sel, _event: Id) -> isize {
        dispatch(SystemCommand::Pause);
        0
    }

    unsafe extern "C" fn on_media_toggle(_this: Id, _cmd: Sel, _event: Id) -> isize {
        dispatch(SystemCommand::TogglePlayback);
        0
    }

    unsafe extern "C" fn on_media_next(_this: Id, _cmd: Sel, _event: Id) -> isize {
        dispatch(SystemCommand::NextTrack);
        0
    }

    unsafe extern "C" fn on_media_previous(_this: Id, _cmd: Sel, _event: Id) -> isize {
        dispatch(SystemCommand::PreviousTrack);
        0
    }

    unsafe extern "C" fn on_media_stop(_this: Id, _cmd: Sel, _event: Id) -> isize {
        dispatch(SystemCommand::Stop);
        0
    }

    unsafe fn ensure_target_class() -> Id {
        let existing = unsafe { objc_getClass(c"XMusicSystemTarget".as_ptr()) };
        if !existing.is_null() {
            return existing;
        }
        let superclass = unsafe { class(c"NSObject") };
        let class = unsafe { objc_allocateClassPair(superclass, c"XMusicSystemTarget".as_ptr(), 0) };
        if class.is_null() {
            return class;
        }
        let methods: [(&CStr, *const c_void, &CStr); 7] = [
            (
                c"onMenuItem:",
                on_menu_item as *const () as *const c_void,
                c"v@:@",
            ),
            (
                c"onMediaPlay:",
                on_media_play as *const () as *const c_void,
                c"q@:@",
            ),
            (
                c"onMediaPause:",
                on_media_pause as *const () as *const c_void,
                c"q@:@",
            ),
            (
                c"onMediaToggle:",
                on_media_toggle as *const () as *const c_void,
                c"q@:@",
            ),
            (
                c"onMediaNext:",
                on_media_next as *const () as *const c_void,
                c"q@:@",
            ),
            (
                c"onMediaPrevious:",
                on_media_previous as *const () as *const c_void,
                c"q@:@",
            ),
            (
                c"onMediaStop:",
                on_media_stop as *const () as *const c_void,
                c"q@:@",
            ),
        ];
        for (name, implementation, types) in methods {
            unsafe {
                class_addMethod(class, selector(name), implementation, types.as_ptr());
            }
        }
        unsafe { objc_registerClassPair(class) };
        class
    }

    unsafe fn new_target_object() -> Id {
        let class = unsafe { ensure_target_class() };
        if class.is_null() {
            return std::ptr::null_mut();
        }
        let alloc: Id = unsafe { msg0(class, c"alloc") };
        unsafe { msg0(alloc, c"init") }
    }

    #[derive(Default)]
    struct MenuItems {
        play: usize,
        previous: usize,
        next: usize,
        shuffle: usize,
        show: usize,
        quit: usize,
    }

    unsafe fn add_menu_item(menu: Id, target: Id, title: &str, tag: c_long) -> Id {
        let title = unsafe { ns_string(title) };
        let empty = unsafe { ns_string("") };
        let alloc: Id = unsafe { msg0(unsafe { class(c"NSMenuItem") }, c"alloc") };
        let item: Id = unsafe {
            msg3(
                alloc,
                c"initWithTitle:action:keyEquivalent:",
                title,
                unsafe { selector(c"onMenuItem:") },
                empty,
            )
        };
        unsafe {
            release(title);
            release(empty);
        }
        if item.is_null() {
            return item;
        }
        unsafe {
            let _: () = msg1(item, c"setTarget:", target);
            let _: () = msg1::<(), c_long>(item, c"setTag:", tag);
            let _: () = msg1::<(), Id>(menu, c"addItem:", item);
        }
        item
    }

    unsafe fn add_separator(menu: Id) {
        let item: Id = unsafe { msg0(unsafe { class(c"NSMenuItem") }, c"separatorItem") };
        if item.is_null() {
            return;
        }
        let item = unsafe { msg0::<Id>(item, c"retain") };
        unsafe {
            let _: () = msg1::<(), Id>(menu, c"addItem:", item);
            release(item);
        }
    }

    unsafe fn build_menu(status_item: Id, target: Id) -> (Id, MenuItems) {
        let alloc: Id = unsafe { msg0(unsafe { class(c"NSMenu") }, c"alloc") };
        let menu: Id = unsafe { msg0(alloc, c"init") };
        let mut items = MenuItems::default();
        if menu.is_null() {
            return (menu, items);
        }
        unsafe {
            items.play = add_menu_item(menu, target, "Play", 1) as usize;
            items.previous = add_menu_item(menu, target, "Previous", 2) as usize;
            items.next = add_menu_item(menu, target, "Next", 3) as usize;
            add_separator(menu);
            items.shuffle = add_menu_item(menu, target, "Shuffle", 4) as usize;
            add_separator(menu);
            items.show = add_menu_item(menu, target, "Show X-MUSIC", 5) as usize;
            items.quit = add_menu_item(menu, target, "Quit", 6) as usize;
            let _: () = msg1(status_item, c"setMenu:", menu);
            release(menu);
        }
        (menu, items)
    }

    unsafe fn install_remote_commands(target: Id) {
        if target.is_null() {
            return;
        }
        let center: Id =
            unsafe { msg0(unsafe { class(c"MPRemoteCommandCenter") }, c"sharedCommandCenter") };
        if center.is_null() {
            return;
        }
        let entries: [(&CStr, &CStr, *const c_void); 6] = [
            (
                c"playCommand",
                c"onMediaPlay:",
                on_media_play as *const () as *const c_void,
            ),
            (
                c"pauseCommand",
                c"onMediaPause:",
                on_media_pause as *const () as *const c_void,
            ),
            (
                c"togglePlayPauseCommand",
                c"onMediaToggle:",
                on_media_toggle as *const () as *const c_void,
            ),
            (
                c"nextTrackCommand",
                c"onMediaNext:",
                on_media_next as *const () as *const c_void,
            ),
            (
                c"previousTrackCommand",
                c"onMediaPrevious:",
                on_media_previous as *const () as *const c_void,
            ),
            (
                c"stopCommand",
                c"onMediaStop:",
                on_media_stop as *const () as *const c_void,
            ),
        ];
        for (_command, _action, _implementation) in entries {
            let command: Id = unsafe { msg0(center, _command) };
            if command.is_null() {
                continue;
            }
            unsafe {
                let _: () = msg2::<(), Id, Sel>(
                    command,
                    c"addTarget:action:",
                    target,
                    selector(_action),
                );
                let _: () = msg1::<(), i8>(command, c"setEnabled:", 1);
            }
        }
    }

    unsafe fn set_menu_title(item: usize, title: &str) {
        if item == 0 {
            return;
        }
        let text = unsafe { ns_string(title) };
        unsafe {
            let _: () = msg1::<(), Id>(item as Id, c"setTitle:", text);
            release(text);
        }
    }

    unsafe fn update_now_playing(state: &TrayState) {
        let center: Id = unsafe {
            msg0(
                unsafe { class(c"MPNowPlayingInfoCenter") },
                c"defaultCenter",
            )
        };
        if center.is_null() {
            return;
        }
        if state.track_id == 0 || state.title.trim().is_empty() {
            unsafe {
                let _: () = msg1::<(), Id>(center, c"setNowPlayingInfo:", std::ptr::null_mut());
                let _: () = msg1::<(), c_long>(center, c"setPlaybackState:", 3);
            }
            return;
        }
        let alloc: Id = unsafe { msg0(unsafe { class(c"NSMutableDictionary") }, c"alloc") };
        let dictionary: Id = unsafe { msg0(alloc, c"init") };
        if dictionary.is_null() {
            return;
        }
        let insert = |key: Id, value: Id| {
            if !value.is_null() {
                let _: () = unsafe { msg2::<(), Id, Id>(dictionary, c"setObject:forKey:", value, key) };
            }
        };
        let title = unsafe { ns_string(&state.title) };
        insert(unsafe { MPMediaItemPropertyTitle }, title);
        unsafe { release(title) };
        let artist = unsafe { ns_string(&state.artist) };
        insert(unsafe { MPMediaItemPropertyArtist }, artist);
        unsafe { release(artist) };
        let album = unsafe { ns_string(&state.album) };
        insert(unsafe { MPMediaItemPropertyAlbumTitle }, album);
        unsafe { release(album) };
        let duration = unsafe { ns_number(state.duration_ms as f64 / 1000.0) };
        insert(unsafe { MPMediaItemPropertyPlaybackDuration }, duration);
        unsafe { release(duration) };
        let elapsed = unsafe { ns_number(state.position_ms as f64 / 1000.0) };
        insert(unsafe { MPNowPlayingInfoPropertyElapsedPlaybackTime }, elapsed);
        unsafe { release(elapsed) };
        let rate = unsafe { ns_number(if state.playing { 1.0 } else { 0.0 }) };
        insert(unsafe { MPNowPlayingInfoPropertyPlaybackRate }, rate);
        unsafe { release(rate) };
        unsafe {
            let _: () = msg1::<(), Id>(center, c"setNowPlayingInfo:", dictionary);
            release(dictionary);
            let playback_state: c_long = if state.playing { 1 } else { 2 };
            let _: () = msg1::<(), c_long>(center, c"setPlaybackState:", playback_state);
        }
    }

    pub fn open_external_url(url: &str) -> bool {
        Command::new("open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }

    pub struct SystemIntegration {
        commands: Receiver<SystemCommand>,
        status_item: usize,
        button: usize,
        target: usize,
        menu_items: MenuItems,
        last_state: Mutex<TrayState>,
        last_media_update: Mutex<Instant>,
    }

    impl SystemIntegration {
        pub fn start() -> Self {
            let (tx, rx) = mpsc::channel();
            if let Ok(mut guard) = COMMAND_TX.lock() {
                *guard = Some(tx);
            }
            let mut status_item = 0usize;
            let mut button = 0usize;
            let mut target = 0usize;
            let mut menu_items = MenuItems::default();
            unsafe {
                let target_object = new_target_object();
                target = target_object as usize;
                let status_bar: Id = msg0(class(c"NSStatusBar"), c"systemStatusBar");
                if !status_bar.is_null() {
                    let item: Id = msg1(status_bar, c"statusItemWithLength:", -2.0_f64);
                    if !item.is_null() {
                        let item = msg0::<Id>(item, c"retain");
                        status_item = item as usize;
                        let button_object: Id = msg0(item, c"button");
                        button = button_object as usize;
                        if !button_object.is_null() {
                            let symbol = ns_string("music.note");
                            let description = ns_string("X-MUSIC");
                            let image: Id = msg2(
                                class(c"NSImage"),
                                c"imageWithSystemSymbolName:accessibilityDescription:",
                                symbol,
                                description,
                            );
                            release(symbol);
                            release(description);
                            if !image.is_null() {
                                let image = msg0::<Id>(image, c"retain");
                                let _: () = msg1::<(), i8>(image, c"setTemplate:", 1);
                                let _: () = msg1::<(), Id>(button_object, c"setImage:", image);
                                release(image);
                            } else {
                                let fallback = ns_string("♪");
                                let _: () = msg1::<(), Id>(button_object, c"setTitle:", fallback);
                                release(fallback);
                            }
                        }
                        if !target_object.is_null() {
                            let (_, items) = build_menu(item, target_object);
                            menu_items = items;
                        }
                        install_remote_commands(target_object);
                    }
                }
            }
            Self {
                commands: rx,
                status_item,
                button,
                target,
                menu_items,
                last_state: Mutex::new(TrayState::default()),
                last_media_update: Mutex::new(Instant::now()),
            }
        }

        pub fn update(&self, state: TrayState) {
            let old = match self.last_state.lock() {
                Ok(mut guard) => {
                    if *guard == state {
                        return;
                    }
                    let previous = guard.clone();
                    *guard = state.clone();
                    previous
                }
                Err(_) => return,
            };
            if old.play_label != state.play_label
                || old.pause_label != state.pause_label
                || old.previous_label != state.previous_label
                || old.next_label != state.next_label
                || old.shuffle_label != state.shuffle_label
                || old.show_label != state.show_label
                || old.quit_label != state.quit_label
                || old.playing != state.playing
            {
                let play_label = if state.playing {
                    state.pause_label.as_str()
                } else {
                    state.play_label.as_str()
                };
                unsafe {
                    set_menu_title(self.menu_items.play, play_label);
                    set_menu_title(self.menu_items.previous, &state.previous_label);
                    set_menu_title(self.menu_items.next, &state.next_label);
                    set_menu_title(self.menu_items.shuffle, &state.shuffle_label);
                    set_menu_title(self.menu_items.show, &state.show_label);
                    set_menu_title(self.menu_items.quit, &state.quit_label);
                }
            }
            if old.tooltip != state.tooltip && self.button != 0 {
                unsafe {
                    let tip = ns_string(&state.tooltip);
                    let _: () = msg1::<(), Id>(self.button as Id, c"setToolTip:", tip);
                    release(tip);
                }
            }
            let metadata_changed = old.track_id != state.track_id
                || old.title != state.title
                || old.artist != state.artist
                || old.album != state.album
                || old.duration_ms != state.duration_ms;
            let playback_changed = old.playing != state.playing
                || (old.track_id == 0) != (state.track_id == 0);
            let periodic = if let Ok(mut last) = self.last_media_update.lock() {
                if last.elapsed() >= Duration::from_secs(1) {
                    *last = Instant::now();
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if metadata_changed || playback_changed || periodic {
                unsafe { update_now_playing(&state) };
            }
        }

        pub fn attach_window(&self, _hwnd: isize) {}

        pub fn try_recv(&self) -> Option<SystemCommand> {
            if super::unix_instance::take_show_request() {
                return Some(SystemCommand::Show);
            }
            self.commands.try_recv().ok()
        }

        pub fn shutdown(&self) {
            unsafe {
                let center: Id = msg0(
                    class(c"MPNowPlayingInfoCenter"),
                    c"defaultCenter",
                );
                if !center.is_null() {
                    let _: () =
                        msg1::<(), Id>(center, c"setNowPlayingInfo:", std::ptr::null_mut());
                    let _: () = msg1::<(), c_long>(center, c"setPlaybackState:", 3);
                }
                if self.status_item != 0 {
                    let status_bar: Id = msg0(class(c"NSStatusBar"), c"systemStatusBar");
                    if !status_bar.is_null() {
                        let _: () =
                            msg1::<(), Id>(status_bar, c"removeStatusItem:", self.status_item as Id);
                    }
                    release(self.status_item as Id);
                }
                if self.target != 0 {
                    release(self.target as Id);
                }
            }
            if let Ok(mut guard) = COMMAND_TX.lock() {
                *guard = None;
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::{
        collections::HashMap,
        process::{Command, Stdio},
        sync::{Mutex, OnceLock, mpsc::{self, Receiver, Sender}},
    };

    use zbus::{
        blocking::Connection,
        interface,
        zvariant::{Array, ObjectPath, OwnedObjectPath, OwnedValue, Value},
    };

    use super::{SystemCommand, TrayState};

    pub use super::unix_instance::acquire as acquire_single_instance;

    const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
    const MPRIS_BUS_NAME: &str = "org.mpris.MediaPlayer2.xmusic";

    pub fn open_external_url(url: &str) -> bool {
        Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }

    fn send_command(sender: &Sender<SystemCommand>, command: SystemCommand) {
        let _ = sender.send(command);
    }

    struct MprisRoot {
        commands: Sender<SystemCommand>,
    }

    #[interface(name = "org.mpris.MediaPlayer2")]
    impl MprisRoot {
        fn raise(&self) {
            send_command(&self.commands, SystemCommand::Show);
        }

        fn quit(&self) {
            send_command(&self.commands, SystemCommand::Quit);
        }

        #[zbus(property)]
        fn can_quit(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_raise(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn has_track_list(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn identity(&self) -> String {
            "X-MUSIC".to_owned()
        }

        #[zbus(property)]
        fn desktop_entry(&self) -> String {
            "x-music".to_owned()
        }

        #[zbus(property)]
        fn supported_uri_schemes(&self) -> Vec<String> {
            Vec::new()
        }

        #[zbus(property)]
        fn supported_mime_types(&self) -> Vec<String> {
            Vec::new()
        }
    }

    struct MprisPlayer {
        commands: Sender<SystemCommand>,
        state: TrayState,
    }

    impl MprisPlayer {
        fn current_playback_status(&self) -> String {
            if self.state.track_id == 0 || self.state.title.trim().is_empty() {
                "Stopped".to_owned()
            } else if self.state.playing {
                "Playing".to_owned()
            } else {
                "Paused".to_owned()
            }
        }
    }

    fn owned_str(value: &str) -> OwnedValue {
        OwnedValue::try_from(Value::from(value)).unwrap_or_else(|_| OwnedValue::from(0_u8))
    }

    fn mpris_metadata(state: &TrayState) -> HashMap<String, OwnedValue> {
        let mut metadata = HashMap::new();
        let track_id = if state.track_id == 0 { 0 } else { state.track_id };
        let path = format!("/org/mpris/MediaPlayer2/Track/{track_id}");
        if let Ok(object_path) = ObjectPath::try_from(path.as_str()) {
            metadata.insert("mpris:trackid".to_owned(), OwnedValue::from(object_path));
        }
        if state.duration_ms > 0 {
            metadata.insert(
                "mpris:length".to_owned(),
                OwnedValue::from((state.duration_ms as i64).saturating_mul(1000)),
            );
        }
        metadata.insert("xesam:title".to_owned(), owned_str(&state.title));
        let artists: Vec<String> = if state.artist.trim().is_empty() {
            Vec::new()
        } else {
            vec![state.artist.clone()]
        };
        let array: Array = artists.into();
        if let Ok(value) = OwnedValue::try_from(Value::from(array)) {
            metadata.insert("xesam:artist".to_owned(), value);
        }
        metadata.insert("xesam:album".to_owned(), owned_str(&state.album));
        metadata
    }

    #[interface(name = "org.mpris.MediaPlayer2.Player")]
    impl MprisPlayer {
        fn next(&self) {
            send_command(&self.commands, SystemCommand::NextTrack);
        }

        fn previous(&self) {
            send_command(&self.commands, SystemCommand::PreviousTrack);
        }

        fn pause(&self) {
            send_command(&self.commands, SystemCommand::Pause);
        }

        fn play_pause(&self) {
            send_command(&self.commands, SystemCommand::TogglePlayback);
        }

        fn stop(&self) {
            send_command(&self.commands, SystemCommand::Stop);
        }

        fn play(&self) {
            send_command(&self.commands, SystemCommand::Play);
        }

        fn seek(&self, _offset: i64) -> zbus::fdo::Result<()> {
            Err(zbus::fdo::Error::NotSupported(
                "Seek is not supported".to_owned(),
            ))
        }

        fn set_position(
            &self,
            _track_id: OwnedObjectPath,
            _position: i64,
        ) -> zbus::fdo::Result<()> {
            Err(zbus::fdo::Error::NotSupported(
                "SetPosition is not supported".to_owned(),
            ))
        }

        #[zbus(property)]
        fn playback_status(&self) -> String {
            self.current_playback_status()
        }

        #[zbus(property)]
        fn loop_status(&self) -> String {
            "None".to_owned()
        }

        #[zbus(property)]
        fn set_loop_status(&mut self, _value: String) {}

        #[zbus(property)]
        fn rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn shuffle(&self) -> bool {
            self.state.shuffle
        }

        #[zbus(property)]
        fn set_shuffle(&mut self, value: bool) {
            if value != self.state.shuffle {
                self.state.shuffle = value;
                send_command(&self.commands, SystemCommand::SetShuffle(value));
            }
        }

        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, OwnedValue> {
            mpris_metadata(&self.state)
        }

        #[zbus(property)]
        fn volume(&self) -> f64 {
            f64::from(self.state.volume_milli) / 1000.0
        }

        #[zbus(property)]
        fn set_volume(&mut self, value: f64) {
            let clamped = value.clamp(0.0, 1.0);
            let milli = (clamped * 1000.0).round() as u16;
            self.state.volume_milli = milli;
            send_command(&self.commands, SystemCommand::SetVolumeMilli(milli));
        }

        #[zbus(property)]
        fn position(&self) -> i64 {
            (self.state.position_ms as i64).saturating_mul(1000)
        }

        #[zbus(property)]
        fn minimum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn maximum_rate(&self) -> f64 {
            1.0
        }

        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_play(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_pause(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_seek(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn can_control(&self) -> bool {
            true
        }
    }

    fn tray_icons() -> Vec<ksni::Icon> {
        static ICONS: OnceLock<Vec<ksni::Icon>> = OnceLock::new();
        ICONS
            .get_or_init(|| {
                let Ok(image) = image::load_from_memory_with_format(
                    include_bytes!("../../../packaging/linux/x-music.png"),
                    image::ImageFormat::Png,
                ) else {
                    return Vec::new();
                };
                let rgba = image.into_rgba8();
                let mut icons = Vec::new();
                for size in [22_u32, 32, 64] {
                    let resized = image::imageops::resize(
                        &rgba,
                        size,
                        size,
                        image::imageops::FilterType::Lanczos3,
                    );
                    let mut data = resized.into_vec();
                    for pixel in data.chunks_exact_mut(4) {
                        pixel.rotate_right(1);
                    }
                    icons.push(ksni::Icon {
                        width: size as i32,
                        height: size as i32,
                        data,
                    });
                }
                icons
            })
            .clone()
    }

    struct KsniTray {
        commands: Sender<SystemCommand>,
        state: TrayState,
        icons: Vec<ksni::Icon>,
    }

    impl ksni::Tray for KsniTray {
        fn id(&self) -> String {
            "x-music".to_owned()
        }

        fn title(&self) -> String {
            "X-MUSIC".to_owned()
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            self.icons.clone()
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                icon_name: String::new(),
                icon_pixmap: self.icons.clone(),
                title: self.state.tooltip.clone(),
                description: self.state.title.clone(),
            }
        }

        fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
            send_command(&self.commands, SystemCommand::Show);
        }

        fn secondary_activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
            send_command(&self.commands, SystemCommand::TogglePlayback);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::{CheckmarkItem, MenuItem, StandardItem};
            let play_label = if self.state.playing {
                self.state.pause_label.clone()
            } else {
                self.state.play_label.clone()
            };
            let item = |label: &str, command: SystemCommand| {
                MenuItem::from(StandardItem {
                    label: label.to_owned(),
                    activate: Box::new(move |this: &mut Self, _| {
                        send_command(&this.commands, command);
                    }),
                    ..Default::default()
                })
            };
            vec![
                item(&play_label, SystemCommand::TogglePlayback),
                item(&self.state.previous_label, SystemCommand::PreviousTrack),
                item(&self.state.next_label, SystemCommand::NextTrack),
                MenuItem::Separator,
                MenuItem::from(CheckmarkItem {
                    label: self.state.shuffle_label.clone(),
                    checked: self.state.shuffle,
                    activate: Box::new(|this: &mut Self, _| {
                        send_command(&this.commands, SystemCommand::ToggleShuffle);
                    }),
                    ..Default::default()
                }),
                MenuItem::Separator,
                item(&self.state.show_label, SystemCommand::Show),
                item(&self.state.quit_label, SystemCommand::Quit),
            ]
        }
    }

    pub struct SystemIntegration {
        commands: Receiver<SystemCommand>,
        connection: Option<Connection>,
        tray: Mutex<Option<ksni::blocking::Handle<KsniTray>>>,
        last_state: Mutex<TrayState>,
    }

    impl SystemIntegration {
        pub fn start() -> Self {
            use ksni::blocking::TrayMethods as _;

            let (tx, rx) = mpsc::channel();
            let connection = zbus::blocking::connection::Builder::session()
                .and_then(|builder| builder.name(MPRIS_BUS_NAME))
                .and_then(|builder| {
                    builder.serve_at(
                        MPRIS_PATH,
                        MprisRoot {
                            commands: tx.clone(),
                        },
                    )
                })
                .and_then(|builder| {
                    builder.serve_at(
                        MPRIS_PATH,
                        MprisPlayer {
                            commands: tx.clone(),
                            state: TrayState::default(),
                        },
                    )
                })
                .and_then(|builder| builder.build())
                .ok();
            let tray = KsniTray {
                commands: tx,
                state: TrayState::default(),
                icons: tray_icons(),
            }
            .assume_sni_available(true)
            .spawn()
            .ok();
            Self {
                commands: rx,
                connection,
                tray: Mutex::new(tray),
                last_state: Mutex::new(TrayState::default()),
            }
        }

        pub fn update(&self, state: TrayState) {
            let old = match self.last_state.lock() {
                Ok(mut guard) => {
                    if *guard == state {
                        return;
                    }
                    let previous = guard.clone();
                    *guard = state.clone();
                    previous
                }
                Err(_) => return,
            };
            if let Ok(guard) = self.tray.lock()
                && let Some(tray) = guard.as_ref()
            {
                tray.update(|tray| {
                    tray.state = state.clone();
                });
            }
            let Some(connection) = self.connection.as_ref() else {
                return;
            };
            let Ok(interface) = connection
                .object_server()
                .interface::<_, MprisPlayer>(MPRIS_PATH)
            else {
                return;
            };
            let emitter = interface.signal_emitter().clone();
            let status_changed = old.playing != state.playing
                || (old.track_id == 0) != (state.track_id == 0);
            let metadata_changed = old.track_id != state.track_id
                || old.title != state.title
                || old.artist != state.artist
                || old.album != state.album
                || old.duration_ms != state.duration_ms;
            let shuffle_changed = old.shuffle != state.shuffle;
            let volume_changed = old.volume_milli != state.volume_milli;
            let mut player = interface.get_mut();
            player.state = state;
            if status_changed {
                let _ = zbus::block_on(player.playback_status_changed(&emitter));
            }
            if metadata_changed {
                let _ = zbus::block_on(player.metadata_changed(&emitter));
            }
            if shuffle_changed {
                let _ = zbus::block_on(player.shuffle_changed(&emitter));
            }
            if volume_changed {
                let _ = zbus::block_on(player.volume_changed(&emitter));
            }
        }

        pub fn attach_window(&self, _hwnd: isize) {}

        pub fn try_recv(&self) -> Option<SystemCommand> {
            if super::unix_instance::take_show_request() {
                return Some(SystemCommand::Show);
            }
            self.commands.try_recv().ok()
        }

        pub fn shutdown(&self) {
            if let Ok(mut guard) = self.tray.lock()
                && let Some(tray) = guard.take()
            {
                tray.shutdown().wait();
            }
            if let Some(connection) = self.connection.as_ref() {
                let _ = connection.release_name(MPRIS_BUS_NAME);
            }
        }
    }
}

#[cfg(all(not(windows), not(target_os = "macos"), not(target_os = "linux")))]
mod platform {
    use std::{process::{Command, Stdio}, sync::mpsc};

    use super::{SystemCommand, TrayState};

    #[cfg(unix)]
    pub use super::unix_instance::acquire as acquire_single_instance;

    #[cfg(not(unix))]
    pub struct SingleInstanceGuard;

    #[cfg(not(unix))]
    pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }

    pub fn open_external_url(url: &str) -> bool {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        Command::new(opener)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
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

        pub fn attach_window(&self, _hwnd: isize) {}

        pub fn try_recv(&self) -> Option<SystemCommand> {
            #[cfg(unix)]
            if super::unix_instance::take_show_request() {
                return Some(SystemCommand::Show);
            }
            self.commands.try_recv().ok()
        }

        pub fn shutdown(&self) {}
    }
}

pub use platform::{SystemIntegration, acquire_single_instance, open_external_url};
