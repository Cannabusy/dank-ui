#![allow(unsafe_op_in_unsafe_fn)]

mod bindings;
mod features;
mod overlay;
mod paths;
mod reader;
mod session;

use std::ffi::c_void;
use windows::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};
use windows::Win32::System::Threading::{CreateThread, INFINITE, Sleep};

unsafe extern "system" fn boot(_: *mut c_void) -> u32 {
    session::spawn();
    let _ = dank::dx11_hook::install(|ctx| Box::new(overlay::EftOverlay::new(ctx)));
    loop {
        Sleep(INFINITE);
    }
}

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub unsafe extern "system" fn DllMain(h: HINSTANCE, reason: u32, _: *const c_void) -> BOOL {
    match reason {
        DLL_PROCESS_ATTACH => {
            let _ = DisableThreadLibraryCalls(h);
            let _ = CreateThread(None, 0, Some(boot), None, Default::default(), None);
        }
        DLL_PROCESS_DETACH => dank::dx11_hook::uninstall(),
        _ => {}
    }
    TRUE
}
