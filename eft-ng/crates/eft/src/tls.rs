//! Manual-Map Static TLS Bootstrap (`blackbone::NoTLS` compatibility).
//!
//! When Sentinel maps this DLL using BlackBone with `blackbone::NoTLS`, the OS loader
//! does not run `LdrpHandleTlsData`, leaving `_tls_index == 0`. On Windows x64, Rust's
//! `thread_local!` macro generates 19-byte static TLS lookups via `_tls_index` and `gs:[0x58]`:
//! ```text
//! 8B 05/0D <disp32>              mov eax/ecx, dword ptr [_tls_index]
//! 65 48/4C 8B xx 25 58 00 00 00  mov reg, qword ptr gs:[0x58]
//! 48/49 8B <modrm> <sib>         mov dest_reg, qword ptr [base + idx*8]
//! ```
//! If `_tls_index` remains `0`, those lookups read and write `ThreadLocalStoragePointer[0]`,
//! which belongs to `EscapeFromTarkov.exe` / `UnityPlayer.dll` and would corrupt engine TLS state.
//!
//! During `DllMain(DLL_PROCESS_ATTACH)` (before any thread or Rust `std` code touches TLS),
//! [`init`] allocates a dedicated OS dynamic TLS slot (`TlsAlloc`) and patches each 19-byte
//! static TLS lookup in `.text` to call a register-preserving trampoline that lazily allocates
//! and copies this module's `.tls` template per thread.
//!
//! (Ported from dank-eft-src `core::tls.rs` — the proven working implementation.)

use std::arch::global_asm;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use windows::Win32::Foundation::{GetLastError, SetLastError, HINSTANCE};
use windows::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows::Win32::System::Memory::{
    GetProcessHeap, HeapAlloc, VirtualProtect, HEAP_ZERO_MEMORY, PAGE_EXECUTE_READWRITE,
    PAGE_PROTECTION_FLAGS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, TlsAlloc, TlsGetValue, TlsSetValue, TLS_OUT_OF_INDEXES,
};

static TLS_SLOT: AtomicU32 = AtomicU32::new(TLS_OUT_OF_INDEXES);
static TLS_TEMPLATE_PTR: AtomicUsize = AtomicUsize::new(0);
static TLS_TEMPLATE_LEN: AtomicUsize = AtomicUsize::new(0);
static TLS_TOTAL_SIZE: AtomicUsize = AtomicUsize::new(1024);

/// Called by the assembly trampolines. Must NEVER touch `thread_local!` variables.
#[unsafe(no_mangle)]
pub unsafe extern "win64" fn dank_get_or_init_tls_block() -> usize {
    let saved_err = GetLastError();
    let slot = TLS_SLOT.load(Ordering::Relaxed);
    let existing = TlsGetValue(slot);
    if !existing.is_null() {
        SetLastError(saved_err);
        return existing as usize;
    }

    let total_size = TLS_TOTAL_SIZE.load(Ordering::Relaxed).max(1024);
    let block = match GetProcessHeap() {
        Ok(heap) => HeapAlloc(heap, HEAP_ZERO_MEMORY, total_size) as *mut u8,
        Err(_) => std::ptr::null_mut(),
    };

    if !block.is_null() {
        let tpl_ptr = TLS_TEMPLATE_PTR.load(Ordering::Relaxed) as *const u8;
        let tpl_len = TLS_TEMPLATE_LEN.load(Ordering::Relaxed);
        if !tpl_ptr.is_null() && tpl_len > 0 && tpl_len <= total_size {
            std::ptr::copy_nonoverlapping(tpl_ptr, block, tpl_len);
        }
        let _ = TlsSetValue(slot, Some(block as *const c_void));
    }

    SetLastError(saved_err);
    block as usize
}

global_asm!(
    ".macro DEFINE_TLS_TRAMPOLINE name, assign_inst",
    ".global \\name",
    "\\name:",
    "    pushfq",
    "    push rax",
    "    push rcx",
    "    push rdx",
    "    push r8",
    "    push r9",
    "    push r10",
    "    push r11",
    "    push rbp",
    "    mov rbp, rsp",
    "    and rsp, -16",
    "    sub rsp, 128",
    "    movaps xmmword ptr [rsp + 32], xmm0",
    "    movaps xmmword ptr [rsp + 48], xmm1",
    "    movaps xmmword ptr [rsp + 64], xmm2",
    "    movaps xmmword ptr [rsp + 80], xmm3",
    "    movaps xmmword ptr [rsp + 96], xmm4",
    "    movaps xmmword ptr [rsp + 112], xmm5",
    "    call dank_get_or_init_tls_block",
    "    movaps xmm0, xmmword ptr [rsp + 32]",
    "    movaps xmm1, xmmword ptr [rsp + 48]",
    "    movaps xmm2, xmmword ptr [rsp + 64]",
    "    movaps xmm3, xmmword ptr [rsp + 80]",
    "    movaps xmm4, xmmword ptr [rsp + 96]",
    "    movaps xmm5, xmmword ptr [rsp + 112]",
    "    mov rsp, rbp",
    "    pop rbp",
    "    pop r11",
    "    pop r10",
    "    pop r9",
    "    pop r8",
    "    pop rdx",
    "    pop rcx",
    "    \\assign_inst",
    "    pop rax",
    "    popfq",
    "    ret",
    ".endm",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_rax, \"mov qword ptr [rsp], rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_rcx, \"mov rcx, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_rdx, \"mov rdx, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_rbx, \"mov rbx, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_rbp, \"mov rbp, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_rsi, \"mov rsi, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_rdi, \"mov rdi, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r8,  \"mov r8, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r9,  \"mov r9, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r10, \"mov r10, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r11, \"mov r11, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r12, \"mov r12, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r13, \"mov r13, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r14, \"mov r14, rax\"",
    "DEFINE_TLS_TRAMPOLINE dank_tls_trampoline_r15, \"mov r15, rax\"",
);

unsafe extern "C" {
    fn dank_tls_trampoline_rax();
    fn dank_tls_trampoline_rcx();
    fn dank_tls_trampoline_rdx();
    fn dank_tls_trampoline_rbx();
    fn dank_tls_trampoline_rbp();
    fn dank_tls_trampoline_rsi();
    fn dank_tls_trampoline_rdi();
    fn dank_tls_trampoline_r8();
    fn dank_tls_trampoline_r9();
    fn dank_tls_trampoline_r10();
    fn dank_tls_trampoline_r11();
    fn dank_tls_trampoline_r12();
    fn dank_tls_trampoline_r13();
    fn dank_tls_trampoline_r14();
    fn dank_tls_trampoline_r15();
}

#[repr(C)]
struct ImageTlsDirectory64 {
    start_address_of_raw_data: u64,
    end_address_of_raw_data: u64,
    address_of_index: u64,
    address_of_callbacks: u64,
    size_of_zero_fill: u32,
    characteristics: u32,
}

fn trampoline_for_reg(reg: usize) -> Option<usize> {
    match reg {
        0 => Some(dank_tls_trampoline_rax as *const () as usize),
        1 => Some(dank_tls_trampoline_rcx as *const () as usize),
        2 => Some(dank_tls_trampoline_rdx as *const () as usize),
        3 => Some(dank_tls_trampoline_rbx as *const () as usize),
        5 => Some(dank_tls_trampoline_rbp as *const () as usize),
        6 => Some(dank_tls_trampoline_rsi as *const () as usize),
        7 => Some(dank_tls_trampoline_rdi as *const () as usize),
        8 => Some(dank_tls_trampoline_r8 as *const () as usize),
        9 => Some(dank_tls_trampoline_r9 as *const () as usize),
        10 => Some(dank_tls_trampoline_r10 as *const () as usize),
        11 => Some(dank_tls_trampoline_r11 as *const () as usize),
        12 => Some(dank_tls_trampoline_r12 as *const () as usize),
        13 => Some(dank_tls_trampoline_r13 as *const () as usize),
        14 => Some(dank_tls_trampoline_r14 as *const () as usize),
        15 => Some(dank_tls_trampoline_r15 as *const () as usize),
        _ => None,
    }
}

/// Initializes manual-map safe TLS if the OS loader did not assign a non-zero `_tls_index`.
/// Must be called as the very first statement in `DllMain(DLL_PROCESS_ATTACH)`.
pub unsafe fn init(hinst_dll: HINSTANCE) {
    let base = hinst_dll.0 as usize;
    if base == 0 {
        return;
    }

    // Verify DOS and NT headers before reading TLS directory
    let dos_magic = *(base as *const u16);
    if dos_magic != 0x5A4D {
        return;
    }
    let e_lfanew = *((base + 0x3C) as *const i32) as usize;
    let nt = base + e_lfanew;
    if *(nt as *const u32) != 0x0000_4550 {
        return;
    }

    let num_sections = *((nt + 6) as *const u16) as usize;
    let size_of_opt = *((nt + 20) as *const u16) as usize;
    let opt = nt + 24;

    // DataDirectory[9] is IMAGE_DIRECTORY_ENTRY_TLS
    let tls_dir_rva = *((opt + 112 + 9 * 8) as *const u32) as usize;
    let tls_dir_size = *((opt + 112 + 9 * 8 + 4) as *const u32) as usize;
    if tls_dir_rva == 0 || tls_dir_size < std::mem::size_of::<ImageTlsDirectory64>() {
        return;
    }

    let tls_dir = &*((base + tls_dir_rva) as *const ImageTlsDirectory64);
    let tls_index_va = tls_dir.address_of_index as usize;
    if tls_index_va == 0 {
        return;
    }

    // If loaded via standard LoadLibraryW, LdrpHandleTlsData already assigned a non-zero _tls_index.
    // When manual-mapped with blackbone::NoTLS, _tls_index is 0.
    let current_tls_index = *(tls_index_va as *const u32);
    if current_tls_index != 0 {
        return;
    }

    let slot = TlsAlloc();
    if slot == TLS_OUT_OF_INDEXES {
        return;
    }
    TLS_SLOT.store(slot, Ordering::Relaxed);

    let start_va = tls_dir.start_address_of_raw_data as usize;
    let end_va = tls_dir.end_address_of_raw_data as usize;
    let raw_len = end_va.saturating_sub(start_va);
    let zero_fill = tls_dir.size_of_zero_fill as usize;
    let total_size = (raw_len + zero_fill + 128).max(1024);

    TLS_TEMPLATE_PTR.store(start_va, Ordering::Relaxed);
    TLS_TEMPLATE_LEN.store(raw_len, Ordering::Relaxed);
    TLS_TOTAL_SIZE.store(total_size, Ordering::Relaxed);

    // Pre-initialize TLS block for the current (DllMain) thread immediately.
    let _ = dank_get_or_init_tls_block();

    // Scan executable sections (.text) for 19-byte static TLS access sequences referencing `tls_index_va`.
    let sec_table = opt + size_of_opt;
    for i in 0..num_sections {
        let sec = sec_table + i * 40;
        let virtual_size = *((sec + 8) as *const u32) as usize;
        let virtual_addr = *((sec + 12) as *const u32) as usize;
        let characteristics = *((sec + 36) as *const u32);

        // IMAGE_SCN_MEM_EXECUTE = 0x20000000
        if (characteristics & 0x2000_0000) == 0 || virtual_size < 19 {
            continue;
        }

        let sec_start = base + virtual_addr;
        let mut old_protect = PAGE_PROTECTION_FLAGS(0);
        if VirtualProtect(
            sec_start as *const c_void,
            virtual_size,
            PAGE_EXECUTE_READWRITE,
            &mut old_protect,
        )
        .is_err()
        {
            continue;
        }

        let bytes = std::slice::from_raw_parts_mut(sec_start as *mut u8, virtual_size);
        let mut offset = 0usize;
        while offset + 19 <= virtual_size {
            // Pattern:
            // [0..6]:   8B <modrm: 05|0D|15|1D|25|2D|35|3D> <disp32 to _tls_index>
            // [6..15]:  65 <48|4C> 8B <modrm> 25 58 00 00 00
            // [15..19]: <48|49|4C|4D> 8B <modrm> <sib>
            if bytes[offset] == 0x8B && (bytes[offset + 1] & 0xC7) == 0x05 {
                let disp = i32::from_le_bytes([
                    bytes[offset + 2],
                    bytes[offset + 3],
                    bytes[offset + 4],
                    bytes[offset + 5],
                ]);
                let next_ip = (sec_start + offset + 6) as isize;
                let target_va = next_ip.wrapping_add(disp as isize) as usize;

                if target_va == tls_index_va
                    && bytes[offset + 6] == 0x65
                    && (bytes[offset + 7] == 0x48 || bytes[offset + 7] == 0x4C)
                    && bytes[offset + 8] == 0x8B
                    && bytes[offset + 10] == 0x25
                    && bytes[offset + 11] == 0x58
                    && bytes[offset + 12] == 0x00
                    && bytes[offset + 13] == 0x00
                    && bytes[offset + 14] == 0x00
                    && (bytes[offset + 15] & 0xF8) == 0x48
                    && bytes[offset + 16] == 0x8B
                {
                    let rex = bytes[offset + 15];
                    let modrm = bytes[offset + 17];
                    let dest_reg = (((modrm >> 3) & 7) | (((rex >> 2) & 1) << 3)) as usize;

                    if let Some(tramp_addr) = trampoline_for_reg(dest_reg) {
                        let call_site = sec_start + offset;
                        let rel = (tramp_addr as isize) - ((call_site + 5) as isize);
                        if let Ok(rel32) = i32::try_from(rel) {
                            let rel_bytes = rel32.to_le_bytes();
                            bytes[offset] = 0xE8;
                            bytes[offset + 1] = rel_bytes[0];
                            bytes[offset + 2] = rel_bytes[1];
                            bytes[offset + 3] = rel_bytes[2];
                            bytes[offset + 4] = rel_bytes[3];
                            for nop_idx in 5..19 {
                                bytes[offset + nop_idx] = 0x90;
                            }
                            offset += 19;
                            continue;
                        }
                    }
                }
            }
            offset += 1;
        }

        let _ = VirtualProtect(
            sec_start as *const c_void,
            virtual_size,
            old_protect,
            &mut old_protect,
        );
        let _ = FlushInstructionCache(
            GetCurrentProcess(),
            Some(sec_start as *const c_void),
            virtual_size,
        );
    }
}




