#![allow(unsafe_op_in_unsafe_fn)]

pub mod d3d11_backend;
pub mod dx11_hook;
pub mod overlay_app;
pub mod win32_input;

use std::ffi::c_void;
use windows::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};
use windows::Win32::System::Threading::{
    CreateThread, INFINITE, LPTHREAD_START_ROUTINE, Sleep, THREAD_CREATION_FLAGS,
};

unsafe extern "system" fn init_thread(_param: *mut c_void) -> u32 {
    let _ = dx11_hook::install();
    loop {
        Sleep(INFINITE);
    }
}

/// Standard Windows `DllMain` entrypoint producing `dank.dll` (`cdylib`).
///
/// Spawns a background setup thread that resolves `IDXGISwapChain` (`Present` + `ResizeBuffers`),
/// installs MinHook detours + `GWLP_WNDPROC` input routing, and renders `dank-ui` directly on D3D11.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub unsafe extern "system" fn DllMain(
    hinst_dll: HINSTANCE,
    fdw_reason: u32,
    _lpv_reserved: *const c_void,
) -> BOOL {
    match fdw_reason {
        DLL_PROCESS_ATTACH => {
            let _ = DisableThreadLibraryCalls(hinst_dll);
            let routine: LPTHREAD_START_ROUTINE = Some(init_thread);
            let _ = CreateThread(None, 0, routine, None, THREAD_CREATION_FLAGS(0), None);
        }
        DLL_PROCESS_DETACH => {
            dx11_hook::uninstall();
        }
        _ => {}
    }
    TRUE
}
