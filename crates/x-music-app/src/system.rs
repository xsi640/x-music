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
    ToggleShuffle,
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
        }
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

#[cfg(not(windows))]
mod platform {
    use std::{fs, path::PathBuf, process::{Command, Stdio}, sync::mpsc};

    use super::{SystemCommand, TrayState};

    #[cfg(unix)]
    pub struct SingleInstanceGuard {
        path: PathBuf,
        _listener: std::os::unix::net::UnixListener,
    }

    #[cfg(unix)]
    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    #[cfg(unix)]
    pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
        use std::os::unix::net::{UnixListener, UnixStream};
        let path = std::env::temp_dir().join("x-music-single-instance.sock");
        if UnixStream::connect(&path).is_ok() {
            return None;
        }
        let _ = fs::remove_file(&path);
        let listener = UnixListener::bind(&path).ok()?;
        Some(SingleInstanceGuard {
            path,
            _listener: listener,
        })
    }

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
            self.commands.try_recv().ok()
        }

        pub fn shutdown(&self) {}
    }
}

pub use platform::{SystemIntegration, acquire_single_instance, open_external_url};
