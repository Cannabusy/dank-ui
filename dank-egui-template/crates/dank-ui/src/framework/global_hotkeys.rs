//! Silent OS-level global hotkey bridge (`RegisterHotKey` on Windows) so bound hotkeys
//! cleanly unminimize & focus standalone apps without triggering a Windows beep sound.
//!
//! Design:
//! - Only active while the window is minimized or unfocused (inactive while focused so
//!   typing in `TextEdit`, Hover-to-Keybind, and local key capture work 100% natively).
//! - Runs on a 0%-idle-CPU blocking `GetMessageW` thread (zero polling!).
//! - Swallows the bound keypress at the OS level via `RegisterHotKey(..., MOD_NOREPEAT, vk)`
//!   so minimized iconic windows NEVER fall through to `DefWindowProc` (`MessageBeep`).
//! - Immediately restores & focuses the cached `HWND` (`ShowWindow(SW_RESTORE)` +
//!   `SetForegroundWindow`), wakes `egui::Context`, and delivers the exact `bind_id`.

use crate::framework::keybinds::{KeybindEntry, KeybindMode, KeybindTrigger};
use egui::{Context, Key};

#[cfg(windows)]
mod platform {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};

    const WM_HOTKEY: u32 = 0x0312;
    const WM_QUIT: u32 = 0x0012;
    const WM_SYNC_HOTKEYS: u32 = 0x8001; // WM_APP + 1
    const MOD_NOREPEAT: u32 = 0x4000;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const PM_NOREMOVE: u32 = 0x0000;
    const GW_OWNER: u32 = 4;

    /// Process-wide cached top-level HWND so window state queries (`IsZoomed`) cost ~50ns.
    static CACHED_PROCESS_HWND: AtomicIsize = AtomicIsize::new(0);

    #[repr(C)]
    #[derive(Default)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MSG {
        hwnd: isize,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: POINT,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterHotKey(h_wnd: isize, id: i32, fs_modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(h_wnd: isize, id: i32) -> i32;
        fn GetMessageW(
            lp_msg: *mut MSG,
            h_wnd: isize,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
        ) -> i32;
        fn PeekMessageW(
            lp_msg: *mut MSG,
            h_wnd: isize,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
            w_remove_msg: u32,
        ) -> i32;
        fn PostThreadMessageW(id_thread: u32, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(h_wnd: isize, lpdw_process_id: *mut u32) -> u32;
        fn IsIconic(h_wnd: isize) -> i32;
        fn IsZoomed(h_wnd: isize) -> i32;
        fn IsWindow(h_wnd: isize) -> i32;
        fn IsWindowVisible(h_wnd: isize) -> i32;
        fn GetWindow(h_wnd: isize, u_cmd: u32) -> isize;
        fn ShowWindow(h_wnd: isize, n_cmd_show: i32) -> i32;
        fn BringWindowToTop(h_wnd: isize) -> i32;
        fn SetForegroundWindow(h_wnd: isize) -> i32;
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(isize, isize) -> i32,
            l_param: isize,
        ) -> i32;
    }

    #[derive(Clone, PartialEq, Eq)]
    struct DesiredBind {
        id: String,
        plugin_id: String,
        mode: KeybindMode,
        vk: u32,
    }

    struct SharedState {
        desired_active: bool,
        desired_binds: Vec<DesiredBind>,
        pending_triggers: Vec<KeybindTrigger>,
        ctx: Option<Context>,
    }

    /// Maps an [`egui::Key`] to its Windows Virtual-Key code (`VK_*`).
    pub fn egui_key_to_vk(key: Key) -> Option<u32> {
        let vk = match key {
            Key::A => 0x41,
            Key::B => 0x42,
            Key::C => 0x43,
            Key::D => 0x44,
            Key::E => 0x45,
            Key::F => 0x46,
            Key::G => 0x47,
            Key::H => 0x48,
            Key::I => 0x49,
            Key::J => 0x4A,
            Key::K => 0x4B,
            Key::L => 0x4C,
            Key::M => 0x4D,
            Key::N => 0x4E,
            Key::O => 0x4F,
            Key::P => 0x50,
            Key::Q => 0x51,
            Key::R => 0x52,
            Key::S => 0x53,
            Key::T => 0x54,
            Key::U => 0x55,
            Key::V => 0x56,
            Key::W => 0x57,
            Key::X => 0x58,
            Key::Y => 0x59,
            Key::Z => 0x5A,
            Key::Num0 => 0x30,
            Key::Num1 => 0x31,
            Key::Num2 => 0x32,
            Key::Num3 => 0x33,
            Key::Num4 => 0x34,
            Key::Num5 => 0x35,
            Key::Num6 => 0x36,
            Key::Num7 => 0x37,
            Key::Num8 => 0x38,
            Key::Num9 => 0x39,
            Key::F1 => 0x70,
            Key::F2 => 0x71,
            Key::F3 => 0x72,
            Key::F4 => 0x73,
            Key::F5 => 0x74,
            Key::F6 => 0x75,
            Key::F7 => 0x76,
            Key::F8 => 0x77,
            Key::F9 => 0x78,
            Key::F10 => 0x79,
            Key::F11 => 0x7A,
            Key::F12 => 0x7B,
            Key::F13 => 0x7C,
            Key::F14 => 0x7D,
            Key::F15 => 0x7E,
            Key::F16 => 0x7F,
            Key::F17 => 0x80,
            Key::F18 => 0x81,
            Key::F19 => 0x82,
            Key::F20 => 0x83,
            Key::Insert => 0x2D,
            Key::Home => 0x24,
            Key::End => 0x23,
            Key::PageUp => 0x21,
            Key::PageDown => 0x22,
            Key::Minus => 0xBD,
            Key::Plus | Key::Equals => 0xBB,
            Key::OpenBracket => 0xDB,
            Key::CloseBracket => 0xDD,
            Key::Backslash => 0xDC,
            Key::Semicolon => 0xBA,
            Key::Quote => 0xDE,
            Key::Comma => 0xBC,
            Key::Period => 0xBE,
            Key::Slash => 0xBF,
            Key::Backtick => 0xC0,
            _ => return None,
        };
        Some(vk)
    }

    struct EnumCtx {
        target_pid: u32,
        found_hwnd: isize,
    }

    unsafe extern "system" fn enum_windows_cb(hwnd: isize, l_param: isize) -> i32 {
        let ctx = unsafe { &mut *(l_param as *mut EnumCtx) };
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == ctx.target_pid {
            let owner = unsafe { GetWindow(hwnd, GW_OWNER) };
            let visible_or_iconic =
                unsafe { IsWindowVisible(hwnd) != 0 || IsIconic(hwnd) != 0 };
            if owner == 0 && visible_or_iconic {
                ctx.found_hwnd = hwnd;
                return 0; // stop enumeration
            }
        }
        1
    }

    fn find_process_hwnd() -> isize {
        unsafe {
            let pid = GetCurrentProcessId();
            let fg = GetForegroundWindow();
            if fg != 0 {
                let mut fg_pid = 0u32;
                GetWindowThreadProcessId(fg, &mut fg_pid);
                if fg_pid == pid && GetWindow(fg, GW_OWNER) == 0 {
                    return fg;
                }
            }
            let mut ctx = EnumCtx {
                target_pid: pid,
                found_hwnd: 0,
            };
            EnumWindows(enum_windows_cb, (&mut ctx as *mut EnumCtx) as isize);
            ctx.found_hwnd
        }
    }

    fn get_or_find_process_hwnd() -> isize {
        let cur = CACHED_PROCESS_HWND.load(Ordering::Acquire);
        if cur != 0 && unsafe { IsWindow(cur) != 0 } {
            return cur;
        }
        let found = find_process_hwnd();
        if found != 0 {
            CACHED_PROCESS_HWND.store(found, Ordering::Release);
        }
        found
    }

    /// Returns `true` if the standalone Windows window is currently maximized (`IsZoomed`).
    pub fn is_window_maximized_os() -> bool {
        let hwnd = get_or_find_process_hwnd();
        hwnd != 0 && unsafe { IsZoomed(hwnd) != 0 }
    }

    /// Immediately restores the standalone Windows window out of `SW_SHOWMAXIMIZED` (`IsZoomed`)
    /// so frameless `winit` windows can never get stuck maximized!
    pub fn unmaximize_window_os() {
        let hwnd = get_or_find_process_hwnd();
        if hwnd != 0 && unsafe { IsZoomed(hwnd) != 0 } {
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
            }
        }
    }

    fn restore_and_focus_hwnd(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            if IsWindow(hwnd) == 0 {
                return;
            }
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
        }
    }

    pub struct GlobalHotkeyManager {
        shared: Arc<Mutex<SharedState>>,
        hwnd: Arc<AtomicIsize>,
        thread_id: Arc<AtomicU32>,
        worker: Option<JoinHandle<()>>,
        last_active: bool,
        last_binds: Vec<DesiredBind>,
    }

    impl GlobalHotkeyManager {
        pub fn new() -> Self {
            let shared = Arc::new(Mutex::new(SharedState {
                desired_active: false,
                desired_binds: Vec::new(),
                pending_triggers: Vec::new(),
                ctx: None,
            }));
            let hwnd = Arc::new(AtomicIsize::new(0));
            let thread_id = Arc::new(AtomicU32::new(0));

            let s_clone = Arc::clone(&shared);
            let h_clone = Arc::clone(&hwnd);
            let tid_clone = Arc::clone(&thread_id);

            let worker = thread::Builder::new()
                .name("dank-global-hotkeys".into())
                .spawn(move || {
                    // Force creation of this thread's Win32 message queue before exposing thread_id
                    let mut msg = MSG::default();
                    unsafe {
                        PeekMessageW(&mut msg, 0, 0, 0, PM_NOREMOVE);
                        let tid = GetCurrentThreadId();
                        tid_clone.store(tid, Ordering::Release);
                    }

                    let mut registered: HashMap<i32, DesiredBind> = HashMap::new();
                    let mut next_hk_id: i32 = 1;

                    let unregister_all = |reg: &mut HashMap<i32, DesiredBind>| {
                        for &hk_id in reg.keys() {
                            unsafe {
                                UnregisterHotKey(0, hk_id);
                            }
                        }
                        reg.clear();
                    };

                    loop {
                        let ret = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
                        if ret <= 0 {
                            break;
                        }

                        if msg.message == WM_SYNC_HOTKEYS {
                            unregister_all(&mut registered);
                            let (active, binds) = if let Ok(st) = s_clone.lock() {
                                (st.desired_active, st.desired_binds.clone())
                            } else {
                                (false, Vec::new())
                            };
                            if active {
                                let mut used_vks = std::collections::HashSet::new();
                                for b in binds {
                                    if !used_vks.insert(b.vk) {
                                        continue;
                                    }
                                    let hk_id = next_hk_id;
                                    next_hk_id = next_hk_id.wrapping_add(1).max(1);
                                    let ok = unsafe {
                                        RegisterHotKey(0, hk_id, MOD_NOREPEAT, b.vk)
                                    };
                                    if ok != 0 {
                                        registered.insert(hk_id, b);
                                    }
                                }
                            }
                        } else if msg.message == WM_HOTKEY {
                            let hk_id = msg.w_param as i32;
                            if let Some(bound) = registered.get(&hk_id).cloned() {
                                // Unregister immediately before focusing so normal app typing works immediately
                                unregister_all(&mut registered);

                                // Restore & focus our window right here on the WM_HOTKEY receiver thread
                                // (Windows grants SetForegroundWindow permission directly to WM_HOTKEY handlers!)
                                let mut target_hwnd = h_clone.load(Ordering::Acquire);
                                if target_hwnd == 0 {
                                    target_hwnd = find_process_hwnd();
                                    if target_hwnd != 0 {
                                        h_clone.store(target_hwnd, Ordering::Release);
                                    }
                                }
                                restore_and_focus_hwnd(target_hwnd);

                                // Deliver trigger to app & wake egui immediately
                                let ctx_opt = if let Ok(mut st) = s_clone.lock() {
                                    st.desired_active = false;
                                    st.pending_triggers.push(KeybindTrigger {
                                        id: bound.id,
                                        plugin_id: bound.plugin_id,
                                        mode: bound.mode,
                                        held: true,
                                    });
                                    st.ctx.clone()
                                } else {
                                    None
                                };
                                if let Some(ctx) = ctx_opt {
                                    ctx.request_repaint();
                                }
                            }
                        }
                    }

                    unregister_all(&mut registered);
                })
                .ok();

            Self {
                shared,
                hwnd,
                thread_id,
                worker,
                last_active: false,
                last_binds: Vec::new(),
            }
        }

        /// Captures the standalone window `HWND` while focused/visible (cheap cached atomic).
        pub fn capture_hwnd(&self) {
            let cur = self.hwnd.load(Ordering::Acquire);
            if cur == 0 || unsafe { IsWindow(cur) == 0 } {
                let found = get_or_find_process_hwnd();
                if found != 0 {
                    self.hwnd.store(found, Ordering::Release);
                }
            }
        }

        /// Synchronizes active state & registered keybinds with the background Win32 thread.
        /// Posts a wake message ONLY when `active` or the bound keys actually change (zero steady-state cost!).
        pub fn sync<'a>(
            &mut self,
            ctx: &Context,
            active: bool,
            entries: impl Iterator<Item = &'a KeybindEntry>,
        ) {
            self.capture_hwnd();

            let desired_binds: Vec<DesiredBind> = if active {
                entries
                    .filter_map(|e| {
                        let vk = egui_key_to_vk(e.key?)?;
                        Some(DesiredBind {
                            id: e.id.clone(),
                            plugin_id: e.plugin_id.clone(),
                            mode: e.mode,
                            vk,
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let tid = self.thread_id.load(Ordering::Acquire);
            if tid == 0 {
                // Worker thread is still initializing its Win32 message queue; retry next frame
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
                return;
            }

            if active == self.last_active && desired_binds == self.last_binds {
                return;
            }

            if let Ok(mut st) = self.shared.lock() {
                st.desired_active = active;
                st.desired_binds = desired_binds.clone();
                if st.ctx.is_none() {
                    st.ctx = Some(ctx.clone());
                }
            }

            let posted = unsafe { PostThreadMessageW(tid, WM_SYNC_HOTKEYS, 0, 0) };
            if posted != 0 {
                self.last_active = active;
                self.last_binds = desired_binds;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        }

        /// Drains any global hotkey triggers fired while the window was minimized/unfocused.
        pub fn drain_triggers(&mut self) -> Vec<KeybindTrigger> {
            let mut out = Vec::new();
            if let Ok(mut st) = self.shared.lock() {
                if !st.pending_triggers.is_empty() {
                    std::mem::swap(&mut out, &mut st.pending_triggers);
                    self.last_active = false;
                }
            }
            out
        }
    }

    impl Default for GlobalHotkeyManager {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for GlobalHotkeyManager {
        fn drop(&mut self) {
            let tid = self.thread_id.load(Ordering::Acquire);
            if tid != 0 {
                unsafe {
                    PostThreadMessageW(tid, WM_QUIT, 0, 0);
                }
            }
            if let Some(handle) = self.worker.take() {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    #[derive(Default)]
    pub struct GlobalHotkeyManager;

    impl GlobalHotkeyManager {
        pub fn new() -> Self {
            Self
        }
        pub fn capture_hwnd(&self) {}
        pub fn sync<'a>(
            &mut self,
            _ctx: &Context,
            _active: bool,
            _entries: impl Iterator<Item = &'a KeybindEntry>,
        ) {
        }
        pub fn drain_triggers(&mut self) -> Vec<KeybindTrigger> {
            Vec::new()
        }
    }

    pub fn egui_key_to_vk(_key: Key) -> Option<u32> {
        None
    }

    pub fn is_window_maximized_os() -> bool {
        false
    }

    pub fn unmaximize_window_os() {}
}

pub use platform::{
    GlobalHotkeyManager, egui_key_to_vk, is_window_maximized_os, unmaximize_window_os,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn key_to_vk_maps_common_keys() {
        assert_eq!(egui_key_to_vk(Key::F1), Some(0x70));
        assert_eq!(egui_key_to_vk(Key::F12), Some(0x7B));
        assert_eq!(egui_key_to_vk(Key::A), Some(0x41));
        assert_eq!(egui_key_to_vk(Key::Num1), Some(0x31));
        assert_eq!(egui_key_to_vk(Key::Insert), Some(0x2D));
    }
}
