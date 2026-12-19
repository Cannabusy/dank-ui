use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, Vec2};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_INSERT, VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU,
    VK_RSHIFT, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, GWLP_WNDPROC, GetClientRect, PostMessageW, SetWindowLongPtrW, WM_CHAR,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDBLCLK,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDBLCLK,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDBLCLK,
    WM_XBUTTONDOWN, WM_XBUTTONUP, WNDPROC,
};

static MENU_OPEN: AtomicBool = AtomicBool::new(true);
static ORIG_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static HOOKED_HWND: AtomicUsize = AtomicUsize::new(0);

struct InputState {
    events: Vec<Event>,
    pointer_pos: Pos2,
    start_time: Option<Instant>,
}

static INPUT_QUEUE: Mutex<InputState> = Mutex::new(InputState {
    events: Vec::new(),
    pointer_pos: Pos2::ZERO,
    start_time: None,
});

#[inline]
pub fn is_menu_open() -> bool {
    MENU_OPEN.load(Ordering::Acquire)
}

#[inline]
pub fn set_menu_open(open: bool) {
    MENU_OPEN.store(open, Ordering::Release);
}

#[inline]
pub fn toggle_menu() -> bool {
    !MENU_OPEN.fetch_xor(true, Ordering::AcqRel)
}

pub fn ensure_wndproc_installed(hwnd: HWND) {
    let raw = hwnd.0 as usize;
    if raw == 0 || HOOKED_HWND.load(Ordering::Acquire) == raw {
        return;
    }
    unsafe {
        let prev = SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            wndproc_detour as *const () as usize as isize,
        );
        if prev != 0 {
            ORIG_WNDPROC.store(prev, Ordering::Release);
            HOOKED_HWND.store(raw, Ordering::Release);
        }
    }
}

pub fn restore_wndproc() {
    let raw = HOOKED_HWND.swap(0, Ordering::AcqRel);
    let orig = ORIG_WNDPROC.swap(0, Ordering::AcqRel);
    if raw != 0 && orig != 0 {
        unsafe {
            let _ = SetWindowLongPtrW(HWND(raw as *mut _), GWLP_WNDPROC, orig);
        }
    }
}

unsafe extern "system" fn wndproc_detour(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let toggle_vk = VK_INSERT.0 as u32;
    let vk = wparam.0 as u32;

    if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && vk == toggle_vk {
        toggle_menu();
        let _ = unsafe {
            PostMessageW(
                hwnd,
                WM_SETCURSOR,
                WPARAM(hwnd.0 as usize),
                LPARAM((1 | ((WM_MOUSEMOVE as usize) << 16)) as isize),
            )
        };
        return LRESULT(1);
    }

    if (msg == WM_KEYUP || msg == WM_SYSKEYUP) && vk == toggle_vk {
        return LRESULT(1);
    }

    if is_menu_open() {
        process_wndproc(msg, wparam, lparam);
        match msg {
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONUP
            | WM_RBUTTONDBLCLK | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_MBUTTONDBLCLK
            | WM_XBUTTONDOWN | WM_XBUTTONUP | WM_XBUTTONDBLCLK | WM_MOUSEWHEEL
            | WM_MOUSEHWHEEL | WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR => {
                return LRESULT(1);
            }
            _ => {}
        }
    }

    let orig = ORIG_WNDPROC.load(Ordering::Acquire);
    if orig != 0 {
        unsafe {
            let proc: WNDPROC = std::mem::transmute(orig);
            CallWindowProcW(proc, hwnd, msg, wparam, lparam)
        }
    } else {
        LRESULT(0)
    }
}

fn current_modifiers() -> Modifiers {
    unsafe {
        let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_LMENU.0 as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RMENU.0 as i32) as u16 & 0x8000) != 0;
        let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RCONTROL.0 as i32) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_LSHIFT.0 as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RSHIFT.0 as i32) as u16 & 0x8000) != 0;

        Modifiers {
            alt,
            ctrl,
            shift,
            mac_cmd: false,
            command: ctrl,
        }
    }
}

fn vk_to_egui_key(vk: u32) -> Option<Key> {
    match vk {
        0x08 => Some(Key::Backspace),
        0x09 => Some(Key::Tab),
        0x0D => Some(Key::Enter),
        0x1B => Some(Key::Escape),
        0x20 => Some(Key::Space),
        0x21 => Some(Key::PageUp),
        0x22 => Some(Key::PageDown),
        0x23 => Some(Key::End),
        0x24 => Some(Key::Home),
        0x25 => Some(Key::ArrowLeft),
        0x26 => Some(Key::ArrowUp),
        0x27 => Some(Key::ArrowRight),
        0x28 => Some(Key::ArrowDown),
        0x2D => Some(Key::Insert),
        0x2E => Some(Key::Delete),
        0x30 => Some(Key::Num0),
        0x31 => Some(Key::Num1),
        0x32 => Some(Key::Num2),
        0x33 => Some(Key::Num3),
        0x34 => Some(Key::Num4),
        0x35 => Some(Key::Num5),
        0x36 => Some(Key::Num6),
        0x37 => Some(Key::Num7),
        0x38 => Some(Key::Num8),
        0x39 => Some(Key::Num9),
        0x41 => Some(Key::A),
        0x42 => Some(Key::B),
        0x43 => Some(Key::C),
        0x44 => Some(Key::D),
        0x45 => Some(Key::E),
        0x46 => Some(Key::F),
        0x47 => Some(Key::G),
        0x48 => Some(Key::H),
        0x49 => Some(Key::I),
        0x4A => Some(Key::J),
        0x4B => Some(Key::K),
        0x4C => Some(Key::L),
        0x4D => Some(Key::M),
        0x4E => Some(Key::N),
        0x4F => Some(Key::O),
        0x50 => Some(Key::P),
        0x51 => Some(Key::Q),
        0x52 => Some(Key::R),
        0x53 => Some(Key::S),
        0x54 => Some(Key::T),
        0x55 => Some(Key::U),
        0x56 => Some(Key::V),
        0x57 => Some(Key::W),
        0x58 => Some(Key::X),
        0x59 => Some(Key::Y),
        0x5A => Some(Key::Z),
        0x70 => Some(Key::F1),
        0x71 => Some(Key::F2),
        0x72 => Some(Key::F3),
        0x73 => Some(Key::F4),
        0x74 => Some(Key::F5),
        0x75 => Some(Key::F6),
        0x76 => Some(Key::F7),
        0x77 => Some(Key::F8),
        0x78 => Some(Key::F9),
        0x79 => Some(Key::F10),
        0x7A => Some(Key::F11),
        0x7B => Some(Key::F12),
        _ => None,
    }
}

fn process_wndproc(msg: u32, wparam: WPARAM, lparam: LPARAM) {
    let mut st = INPUT_QUEUE.lock();
    let modifiers = current_modifiers();

    match msg {
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let pos = Pos2::new(x, y);
            st.pointer_pos = pos;
            st.events.push(Event::PointerMoved(pos));
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let pos = st.pointer_pos;
            st.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers,
            });
        }
        WM_LBUTTONUP => {
            let pos = st.pointer_pos;
            st.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers,
            });
        }
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => {
            let pos = st.pointer_pos;
            st.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed: true,
                modifiers,
            });
        }
        WM_RBUTTONUP => {
            let pos = st.pointer_pos;
            st.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed: false,
                modifiers,
            });
        }
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => {
            let pos = st.pointer_pos;
            st.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Middle,
                pressed: true,
                modifiers,
            });
        }
        WM_MBUTTONUP => {
            let pos = st.pointer_pos;
            st.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Middle,
                pressed: false,
                modifiers,
            });
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16 as f32) / 120.0;
            st.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: Vec2::new(0.0, delta * 2.5),
                modifiers,
            });
        }
        WM_MOUSEHWHEEL => {
            let delta = ((wparam.0 >> 16) as i16 as f32) / 120.0;
            st.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: Vec2::new(delta * 2.5, 0.0),
                modifiers,
            });
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if let Some(key) = vk_to_egui_key(wparam.0 as u32) {
                let repeat = (lparam.0 & (1 << 30)) != 0;
                st.events.push(Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat,
                    modifiers,
                });
            }
        }
        WM_KEYUP | WM_SYSKEYUP => {
            if let Some(key) = vk_to_egui_key(wparam.0 as u32) {
                st.events.push(Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: false,
                    repeat: false,
                    modifiers,
                });
            }
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if !ch.is_control() {
                    let mut buf = [0u8; 4];
                    st.events.push(Event::Text(ch.encode_utf8(&mut buf).to_owned()));
                }
            }
        }
        _ => {}
    }
}

pub fn take_raw_input(hwnd: HWND, screen_w: f32, screen_h: f32) -> RawInput {
    let mut st = INPUT_QUEUE.lock();
    let start = *st.start_time.get_or_insert_with(Instant::now);
    let mut w = screen_w.max(1.0);
    let mut h = screen_h.max(1.0);

    unsafe {
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect).is_ok() {
            let cw = (rect.right - rect.left) as f32;
            let ch = (rect.bottom - rect.top) as f32;
            if cw > 1.0 && ch > 1.0 {
                w = cw;
                h = ch;
            }
        }
    }

    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
        time: Some(start.elapsed().as_secs_f64()),
        modifiers: current_modifiers(),
        events: std::mem::take(&mut st.events),
        ..Default::default()
    }
}
