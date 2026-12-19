use crate::d3d11_backend::EguiDx11Renderer;
use crate::host::{HostFactory, OverlayHost};
use crate::overlay_app::OverlayState;
use crate::win32_input;
use egui::Context;
use minhook::MinHook;
use parking_lot::Mutex;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use windows::Win32::Foundation::{HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION, D3D11CreateDeviceAndSwapChain, ID3D11Device,
    ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH, DXGI_SWAP_EFFECT_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGISwapChain,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW,
    UnregisterClassW, WINDOW_EX_STYLE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{HRESULT, Interface, w};

static PRESENT_ORIG: AtomicUsize = AtomicUsize::new(0);
static RESIZE_ORIG: AtomicUsize = AtomicUsize::new(0);
static PRESENT_TARGET: AtomicUsize = AtomicUsize::new(0);
static RESIZE_TARGET: AtomicUsize = AtomicUsize::new(0);
static FACTORY: AtomicUsize = AtomicUsize::new(0);
static HOOKS_ACTIVE: AtomicBool = AtomicBool::new(false);

struct Dx11State {
    device: Option<ID3D11Device>,
    context: Option<ID3D11DeviceContext>,
    rtv: Option<ID3D11RenderTargetView>,
    renderer: Option<EguiDx11Renderer>,
    egui_ctx: Option<Context>,
    overlay: Option<Box<dyn OverlayHost>>,
}

static STATE: Mutex<Dx11State> = Mutex::new(Dx11State {
    device: None,
    context: None,
    rtv: None,
    renderer: None,
    egui_ctx: None,
    overlay: None,
});

unsafe extern "system" fn dummy_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe fn resolve_swapchain_vtable() -> Option<(usize, usize)> {
    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None) }.ok()?.into();
    let class_name = w!("DankDx11DummyClass");

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(dummy_wndproc),
        hInstance: hinst,
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe { RegisterClassExW(&wc) };

    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("DankDx11Dummy"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            100,
            100,
            None,
            None,
            hinst,
            None,
        )
    }
    .ok()?;

    let sd = DXGI_SWAP_CHAIN_DESC {
        BufferCount: 1,
        BufferDesc: DXGI_MODE_DESC {
            Width: 100,
            Height: 100,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            ..Default::default()
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        OutputWindow: hwnd,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Windowed: true.into(),
        SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
        Flags: DXGI_SWAP_CHAIN_FLAG_ALLOW_MODE_SWITCH.0 as u32,
    };

    let levels = [D3D_FEATURE_LEVEL_11_0];
    let mut swap_chain: Option<IDXGISwapChain> = None;
    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;

    let hr = unsafe {
        D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&sd),
            Some(&mut swap_chain),
            Some(&mut device),
            None,
            Some(&mut context),
        )
    };

    if hr.is_err() {
        unsafe {
            let _ = DestroyWindow(hwnd);
            let _ = UnregisterClassW(class_name, hinst);
        }
        return None;
    }

    let sc = swap_chain?;
    let (present_addr, resize_addr) = unsafe {
        let vtable = *(sc.as_raw() as *const *const usize);
        (*vtable.add(8), *vtable.add(13))
    };

    drop(context);
    drop(device);
    drop(sc);
    unsafe {
        let _ = DestroyWindow(hwnd);
        let _ = UnregisterClassW(class_name, hinst);
    }
    Some((present_addr, resize_addr))
}

/// Detours `IDXGISwapChain::Present` (8) and `ResizeBuffers` (13).
pub fn install(factory: HostFactory) -> bool {
    unsafe {
        while GetModuleHandleW(w!("d3d11.dll")).is_err()
            || GetModuleHandleW(w!("dxgi.dll")).is_err()
        {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        let Some((present_addr, resize_addr)) = resolve_swapchain_vtable() else {
            return false;
        };

        let Ok(orig_present) = MinHook::create_hook(present_addr as *mut c_void, present_detour as *mut c_void) else {
            return false;
        };
        let Ok(orig_resize) = MinHook::create_hook(resize_addr as *mut c_void, resize_buffers_detour as *mut c_void) else {
            let _ = MinHook::remove_hook(present_addr as *mut c_void);
            return false;
        };

        PRESENT_TARGET.store(present_addr, Ordering::Release);
        RESIZE_TARGET.store(resize_addr, Ordering::Release);
        PRESENT_ORIG.store(orig_present as usize, Ordering::Release);
        RESIZE_ORIG.store(orig_resize as usize, Ordering::Release);
        FACTORY.store(factory as usize, Ordering::Release);

        if MinHook::enable_all_hooks().is_err() {
            return false;
        }
        HOOKS_ACTIVE.store(true, Ordering::Release);
        true
    }
}

pub fn install_default() -> bool {
    install(|ctx| Box::new(OverlayState::new(ctx)))
}

pub fn uninstall() {
    if !HOOKS_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }
    win32_input::restore_wndproc();
    unsafe {
        let _ = MinHook::disable_all_hooks();
        let p = PRESENT_TARGET.swap(0, Ordering::AcqRel);
        if p != 0 {
            let _ = MinHook::remove_hook(p as *mut c_void);
        }
        let r = RESIZE_TARGET.swap(0, Ordering::AcqRel);
        if r != 0 {
            let _ = MinHook::remove_hook(r as *mut c_void);
        }
    }
    FACTORY.store(0, Ordering::Release);
    let mut st = STATE.lock();
    st.rtv = None;
    st.renderer = None;
    st.context = None;
    st.device = None;
    st.overlay = None;
    st.egui_ctx = None;
}

unsafe fn ensure_rtv(swap_chain: &IDXGISwapChain, st: &mut Dx11State) -> bool {
    if st.device.is_none() {
        let Ok(device) = (unsafe { swap_chain.GetDevice::<ID3D11Device>() }) else {
            return false;
        };
        let Ok(context) = (unsafe { device.GetImmediateContext() }) else {
            return false;
        };
        let Some(renderer) = (unsafe { EguiDx11Renderer::new(&device) }) else {
            return false;
        };
        st.device = Some(device);
        st.context = Some(context);
        st.renderer = Some(renderer);
    }

    if st.rtv.is_none() {
        let Ok(back_buf) = (unsafe { swap_chain.GetBuffer::<ID3D11Texture2D>(0) }) else {
            return false;
        };
        let Some(device) = &st.device else {
            return false;
        };
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        if unsafe { device.CreateRenderTargetView(&back_buf, None, Some(&mut rtv)) }.is_err() {
            return false;
        }
        st.rtv = rtv;
    }

    st.device.is_some() && st.context.is_some() && st.rtv.is_some() && st.renderer.is_some()
}

type FnPresent = unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT;
type FnResizeBuffers =
    unsafe extern "system" fn(*mut c_void, u32, u32, u32, DXGI_FORMAT, u32) -> HRESULT;

unsafe extern "system" fn present_detour(
    swap_chain_ptr: *mut c_void,
    sync_interval: u32,
    flags: u32,
) -> HRESULT {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && !swap_chain_ptr.is_null() {
        let swap_chain = unsafe { IDXGISwapChain::from_raw_borrowed(&swap_chain_ptr) };
        if let Some(sc) = swap_chain {
            if let Ok(desc) = unsafe { sc.GetDesc() } {
                win32_input::ensure_wndproc_installed(desc.OutputWindow);

                let screen_w = desc.BufferDesc.Width.max(1) as f32;
                let screen_h = desc.BufferDesc.Height.max(1) as f32;

                let mut st = STATE.lock();
                if unsafe { ensure_rtv(sc, &mut st) } {
                    let raw_input =
                        win32_input::take_raw_input(desc.OutputWindow, screen_w, screen_h);

                    let ctx = st.egui_ctx.get_or_insert_with(Context::default).clone();

                    let faddr = FACTORY.load(Ordering::Acquire);
                    if faddr != 0 {
                        let factory: HostFactory = unsafe { std::mem::transmute(faddr) };
                        let overlay = st.overlay.get_or_insert_with(|| factory(&ctx));

                        let full_output = ctx.run(raw_input, |ctx| {
                            overlay.render(ctx, win32_input::is_menu_open());
                        });
                        let primitives =
                            ctx.tessellate(full_output.shapes, full_output.pixels_per_point);

                        let Dx11State {
                            device: Some(device),
                            context: Some(context),
                            rtv: Some(rtv),
                            renderer: Some(renderer),
                            ..
                        } = &mut *st
                        else {
                            unreachable!()
                        };

                        unsafe {
                            renderer.render(
                                device,
                                context,
                                rtv,
                                [screen_w, screen_h],
                                &full_output.textures_delta,
                                &primitives,
                            );
                        }
                    }
                }
            }
        }
    }

    let orig_addr = PRESENT_ORIG.load(Ordering::Acquire);
    let orig: FnPresent = unsafe { std::mem::transmute(orig_addr) };
    unsafe { orig(swap_chain_ptr, sync_interval, flags) }
}

unsafe extern "system" fn resize_buffers_detour(
    swap_chain_ptr: *mut c_void,
    buffer_count: u32,
    width: u32,
    height: u32,
    new_format: DXGI_FORMAT,
    swap_chain_flags: u32,
) -> HRESULT {
    {
        let mut st = STATE.lock();
        st.rtv = None;
    }

    let orig_addr = RESIZE_ORIG.load(Ordering::Acquire);
    let orig: FnResizeBuffers = unsafe { std::mem::transmute(orig_addr) };
    unsafe {
        orig(
            swap_chain_ptr,
            buffer_count,
            width,
            height,
            new_format,
            swap_chain_flags,
        )
    }
}
