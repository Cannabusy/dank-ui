#![allow(unsafe_op_in_unsafe_fn)]

mod bindings;
mod dankbeat;
mod diag;
mod features;
mod overlay;
mod paths;
mod reader;
mod session;
mod tls;

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use windows::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};
use windows::Win32::System::Threading::{CreateThread, INFINITE, Sleep};

// Sentinel maps this module with BlackBone using the NoExceptions flag, so the
// image's exception directory is never registered with the OS and the module is
// absent from the loaded-module list. Rust panic unwinding on x64 requires
// registered unwind info: without it the first panic fails to unwind and the
// panic runtime fast-fails the whole process (0xC0000409) — killing the game.
// Register our own .pdata (RUNTIME_FUNCTION table) as soon as we attach so
// panics unwind normally and can be caught/logged. The Rtl* entry points are
// resolved dynamically (kernel32 forwarder, ntdll fallback) — both are always
// loaded, so no new static imports are added to the mapped module.

type RtlAddFn = unsafe extern "system" fn(*mut u8, u32, u64) -> u32;
type RtlDeleteFn = unsafe extern "system" fn(u32) -> u32;

static RTL_FNS: OnceLock<(RtlAddFn, RtlDeleteFn)> = OnceLock::new();
static EXC_TABLE_COOKIE: AtomicU32 = AtomicU32::new(0);

static MODULE_BASE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static MODULE_SIZE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[repr(C)]
struct ExceptionRecord {
    exception_code: i32,
    exception_flags: u32,
    exception_record: *mut ExceptionRecord,
    exception_address: *mut c_void,
    number_parameters: u32,
    exception_information: [usize; 15],
}

#[repr(C)]
struct ExceptionPointers {
    exception_record: *mut ExceptionRecord,
    context_record: *mut c_void,
}

/// Observes fatal exceptions raised inside our own image and logs the RVA so
/// the crash can be matched against the linker map file. First-pass VEH
/// (registered last): never interferes, always continues the search.
unsafe extern "system" fn crash_logger(info: *mut ExceptionPointers) -> i32 {
    if info.is_null() || (*info).exception_record.is_null() {
        return 0;
    }
    let rec = &*(*info).exception_record;
    let addr = rec.exception_address as usize;
    let base = MODULE_BASE.load(Ordering::Relaxed);
    let size = MODULE_SIZE.load(Ordering::Relaxed);
    if base != 0 && size != 0 && addr >= base && addr < base.wrapping_add(size) {
        let code = rec.exception_code;
        let rva = addr - base;
        crate::diag::write(
            "crash.log",
            &format!("exception {code:#010x} at RVA {rva:#x} (base {base:#x})"),
        );
    }
    0 // EXCEPTION_CONTINUE_SEARCH
}

unsafe extern "system" {
    fn AddVectoredExceptionHandler(
        first: u32,
        handler: Option<unsafe extern "system" fn(*mut ExceptionPointers) -> i32>,
    ) -> *mut c_void;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    fn GetProcAddress(hmodule: *mut c_void, lpprocname: *const u8) -> *mut c_void;
}

unsafe fn resolve_rtl_fns() -> Option<(RtlAddFn, RtlDeleteFn)> {
    if let Some(f) = RTL_FNS.get() {
        return Some(*f);
    }
    for dll in ["kernel32.dll", "ntdll.dll"] {
        let name = wide(dll);
        let h = GetModuleHandleW(name.as_ptr());
        if h.is_null() {
            continue;
        }
        let add = GetProcAddress(h, b"RtlAddFunctionTable\0".as_ptr());
        let del = GetProcAddress(h, b"RtlDeleteFunctionTable\0".as_ptr());
        if add.is_null() || del.is_null() {
            continue;
        }
        let pair: (RtlAddFn, RtlDeleteFn) = (std::mem::transmute(add), std::mem::transmute(del));
        let _ = RTL_FNS.set(pair);
        return Some(pair);
    }
    None
}

/// Locate the image's `.pdata` (exception directory) and register it.
/// Returns the RtlAddFunctionTable registration cookie, or 0 on failure.
unsafe fn register_exception_table(h: HINSTANCE) -> u32 {
    let Some((add, _)) = resolve_rtl_fns() else {
        return 0;
    };
    let base = h.0 as usize;
    if base == 0 {
        return 0;
    }
    // DOS header: "MZ"
    if *(base as *const u16) != 0x5A4D {
        return 0;
    }
    let lfanew = *(base.wrapping_add(0x3C) as *const i32);
    if lfanew <= 0 || lfanew > 0x1000 {
        return 0;
    }
    let nt = base.wrapping_add(lfanew as usize);
    // NT signature: "PE\0\0"
    if *(nt as *const u32) != 0x0000_4550 {
        return 0;
    }
    // PE32+ optional header: 112 bytes of fixed fields, then the data directory.
    // Index 3 = IMAGE_DIRECTORY_ENTRY_EXCEPTION; each entry is (u32 va, u32 size).
    let dd = nt + 24 + 112;
    let exc_va = *(dd.wrapping_add(3 * 8) as *const u32) as usize;
    let exc_size = *(dd.wrapping_add(3 * 8 + 4) as *const u32) as usize;
    if exc_va == 0 || exc_size < 12 {
        return 0;
    }
    let count = (exc_size / 12) as u32; // sizeof(RUNTIME_FUNCTION) == 12 on x64
    let table = base.wrapping_add(exc_va) as *mut u8;
    let cookie = add(table, count, base as u64);
    if cookie != 0 {
        // PE32+ optional header: SizeOfImage at +56.
        let size_of_image = *(nt.wrapping_add(24 + 56) as *const u32) as usize;
        MODULE_BASE.store(base, Ordering::Release);
        MODULE_SIZE.store(size_of_image, Ordering::Release);
        AddVectoredExceptionHandler(0, Some(crash_logger));
    }
    cookie
}

/// Write panic details to disk. Runs before unwinding starts, so it survives
/// even if unwinding ultimately fails.
fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "<unknown>".to_owned());
        let msg = info.to_string();
        diag::write("panic.log", &format!("PANIC at {loc}: {msg}"));
        default(info);
    }));
}

unsafe extern "system" fn boot(_: *mut c_void) -> u32 {
    install_panic_hook();
    // Take over the Sentinel session heartbeat FIRST — the loader waits for the
    // module to claim heartbeat ownership after mapping.
    dankbeat::start();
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
            // MUST be the very first statement: bootstraps native TLS for
            // manual-mapped (blackbone::NoTLS) operation before any Rust code
            // or thread touches a thread_local.
            unsafe {
                tls::init(h);
            }
            let _ = DisableThreadLibraryCalls(h);
            unsafe {
                let cookie = register_exception_table(h);
                EXC_TABLE_COOKIE.store(cookie, Ordering::Release);
            }
            let _ = CreateThread(None, 0, Some(boot), None, Default::default(), None);
        }
        DLL_PROCESS_DETACH => {
            dankbeat::stop();
            dank::dx11_hook::uninstall();
            let cookie = EXC_TABLE_COOKIE.swap(0, Ordering::AcqRel);
            if cookie != 0 {
                if let Some((_, del)) = resolve_rtl_fns() {
                    del(cookie);
                }
            }
        }
        _ => {}
    }
    TRUE
}
