//! Rust port of Tegridy-Cocaine's `cocaine/core/dankbeat.h` (DANK session heartbeat).
//!
//! After the Sentinel loader hands off, this module owns its own session
//! liveness: it reads the session token from the `Local\DankSessionDiscovery`
//! file mapping (published by Sentinel), signals `Local\DankHandoffDone`, and
//! POSTs `/app/v1/check` on a scheduled interval.
//!
//! Fail-closed guarantees (identical to the C++ reference):
//! 1. Missing discovery block or session token at startup terminates the
//!    process. (A short bounded grace period absorbs loader staging races.)
//! 2. Every `/check` response MUST carry a valid ECDSA P-256 signature
//!    (`X-Dank-Signature`, base64 raw `r||s`) over the exact body bytes, echo
//!    the fresh CSPRNG nonce, pass a +/-300s timestamp freshness check, and
//!    assert `ok:true` + `signed_in:true` + `licensed:true`. Any mismatch,
//!    revocation, or expiry immediately terminates the process.
//! 3. Continuous network failure longer than 20 seconds terminates the process.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::core::{s, PCSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingA, UnmapViewOfFile, FILE_MAP_READ,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenEventA, SetEvent, TerminateProcess, EVENT_MODIFY_STATE,
};

// ---------------------------------------------------------------------------
// Dynamically loaded WinHTTP — parity with the C++ reference's `LoadHttp()`.
// The mapped module must keep winhttp.dll OUT of its static import table:
// Sentinel's mapper resolves imports with remote LoadLibrary calls at map
// time, and the reference implementation deliberately loads WinHTTP (and the
// crypto providers) only when the heartbeat actually needs them.
// ---------------------------------------------------------------------------

type HINTERNET = *mut core::ffi::c_void;

const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_QUERY_CUSTOM: u32 = 65_535;
/// winhttp.h's INTERNET_SCHEME_HTTPS (differs from the wininet constant).
const WINHTTP_SCHEME_HTTPS: i32 = 2;

unsafe extern "system" {
    fn LoadLibraryW(lp_filename: *const u16) -> *mut core::ffi::c_void;
    fn GetProcAddress(
        hmodule: *mut core::ffi::c_void,
        lpprocname: *const u8,
    ) -> *mut core::ffi::c_void;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct UrlComponents {
    dw_struct_size: u32,
    lpsz_scheme: *mut u16,
    dw_scheme_len: u32,
    n_scheme: i32,
    lpsz_host_name: *mut u16,
    dw_host_name_len: u32,
    n_port: u16,
    lpsz_user_name: *mut u16,
    dw_user_name_len: u32,
    lpsz_password: *mut u16,
    dw_password_len: u32,
    lpsz_url_path: *mut u16,
    dw_url_path_len: u32,
    lpsz_extra_info: *mut u16,
    dw_extra_info_len: u32,
}

impl UrlComponents {
    fn zeroed() -> Self {
        // SAFETY: all-zero bit pattern is valid for this plain POD layout.
        unsafe { std::mem::zeroed() }
    }
}

type OpenFn = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> HINTERNET;
type ConnectFn = unsafe extern "system" fn(HINTERNET, *const u16, u16, u32) -> HINTERNET;
type OpenRequestFn = unsafe extern "system" fn(
    HINTERNET,
    *const u16,
    *const u16,
    *const u16,
    *const u16,
    *const *const u16,
    u32,
) -> HINTERNET;
type SendRequestFn = unsafe extern "system" fn(
    HINTERNET,
    *const u16,
    u32,
    *const core::ffi::c_void,
    u32,
    u32,
    usize,
) -> i32;
type ReceiveResponseFn = unsafe extern "system" fn(HINTERNET, *mut core::ffi::c_void) -> i32;
type QueryHeadersFn =
    unsafe extern "system" fn(HINTERNET, u32, *const u16, *mut core::ffi::c_void, *mut u32, *mut u32)
        -> i32;
type QueryDataAvailableFn = unsafe extern "system" fn(HINTERNET, *mut u32) -> i32;
type ReadDataFn =
    unsafe extern "system" fn(HINTERNET, *mut core::ffi::c_void, u32, *mut u32) -> i32;
type CloseHandleFn = unsafe extern "system" fn(HINTERNET) -> i32;
type CrackUrlFn = unsafe extern "system" fn(*const u16, u32, u32, *mut UrlComponents) -> i32;

struct WinHttpApi {
    open: OpenFn,
    connect: ConnectFn,
    open_request: OpenRequestFn,
    send_request: SendRequestFn,
    receive_response: ReceiveResponseFn,
    query_headers: QueryHeadersFn,
    query_data_available: QueryDataAvailableFn,
    read_data: ReadDataFn,
    close_handle: CloseHandleFn,
    crack_url: CrackUrlFn,
}

static WINHTTP_API: OnceLock<WinHttpApi> = OnceLock::new();

/// Resolve every WinHTTP entry point at runtime (mirrors `LoadHttp()`).
unsafe fn winhttp() -> Option<&'static WinHttpApi> {
    if let Some(api) = WINHTTP_API.get() {
        return Some(api);
    }
    let dll = wide("winhttp.dll");
    let h = LoadLibraryW(dll.as_ptr());
    if h.is_null() {
        return None;
    }
    unsafe fn resolve<T>(h: *mut core::ffi::c_void, name: &[u8]) -> Option<T> {
        let p = GetProcAddress(h, name.as_ptr());
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute_copy(&p))
        }
    }
    let api = WinHttpApi {
        open: resolve(h, b"WinHttpOpen\0")?,
        connect: resolve(h, b"WinHttpConnect\0")?,
        open_request: resolve(h, b"WinHttpOpenRequest\0")?,
        send_request: resolve(h, b"WinHttpSendRequest\0")?,
        receive_response: resolve(h, b"WinHttpReceiveResponse\0")?,
        query_headers: resolve(h, b"WinHttpQueryHeaders\0")?,
        query_data_available: resolve(h, b"WinHttpQueryDataAvailable\0")?,
        read_data: resolve(h, b"WinHttpReadData\0")?,
        close_handle: resolve(h, b"WinHttpCloseHandle\0")?,
        crack_url: resolve(h, b"WinHttpCrackUrl\0")?,
    };
    let _ = WINHTTP_API.set(api);
    WINHTTP_API.get()
}

// Kernel32 APIs kept as direct declarations so we don't need extra windows
// crate feature modules for a single call each.
unsafe extern "system" {
    fn GlobalAddAtomA(lp_string: *const u8) -> u16;
}

const API_BASE: &str = "https://dank.army/api/index.php/app/v1";
const APP_ID: &str = "22d0ca4be7227e6a997c";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_NETWORK_DISRUPTION: Duration = Duration::from_secs(20);

static STOP: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
static DISC_ATTEMPTS: AtomicU32 = AtomicU32::new(0);

/// Pinned ECDSA P-256 public key (X || Y), matching tools/release.js
/// `DANK_API_PUBLIC_KEY_XY` in Tegridy-Cocaine.
const PINNED_PUBLIC_KEY_XY: [u8; 64] = [
    0xd5, 0xba, 0x40, 0x60, 0x98, 0xb4, 0x83, 0x63, 0x64, 0xd7, 0x04, 0xc0, 0x95, 0x9a, 0x35, 0x3d,
    0xc6, 0xc5, 0x96, 0x0c, 0x96, 0x8c, 0x98, 0x69, 0xee, 0xd5, 0xe1, 0xfd, 0x81, 0x6d, 0x01, 0xca,
    0x03, 0x49, 0xc5, 0xf4, 0xb5, 0x49, 0xcf, 0x4b, 0xe2, 0x1d, 0xe5, 0x76, 0x36, 0x69, 0xea, 0xf9,
    0xcf, 0x1e, 0x47, 0xb9, 0x65, 0xd7, 0x61, 0x07, 0x9a, 0xae, 0x95, 0xce, 0xe9, 0xab, 0xd1, 0x1e,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Check {
    Success,
    /// Signed HTTP 200 with invalid signature / revoked / unlicensed claim.
    Rejected,
    /// Transport-level failure (unreachable, CDN WAF, non-200, timeouts).
    NetworkError,
}

/// Best-effort diagnostic log (dual-rooted via `diag`).
pub(crate) fn log(msg: &str) {
    crate::diag::write("dankbeat.log", msg);
}

/// Fail-closed: immediately terminate the hosting process.
fn fail_closed() -> ! {
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
    // TerminateProcess is asynchronous; never return to normal execution.
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

fn pcstr(raw: &[u8]) -> PCSTR {
    debug_assert!(raw.last() == Some(&0));
    PCSTR::from_raw(raw.as_ptr())
}

/// Read the session token out of the discovery block Sentinel published.
/// Returns a diagnostic reason on failure so the poll loop can log it.
fn read_session_token() -> Result<String, &'static str> {
    unsafe {
        let h_disc = match OpenFileMappingA(FILE_MAP_READ.0, false, s!("Local\\DankSessionDiscovery"))
        {
            Ok(h) => h,
            Err(_) => return Err("discovery mapping not found"),
        };
        let view = MapViewOfFile(h_disc, FILE_MAP_READ, 0, 0, 256);
        if view.Value.is_null() {
            let _ = CloseHandle(h_disc);
            return Err("discovery view failed");
        }
        let d = std::slice::from_raw_parts(view.Value as *const u8, 256);
        if d.len() < 8 || &d[0..4] != b"DNDC" {
            let _ = UnmapViewOfFile(view);
            let _ = CloseHandle(h_disc);
            return Err("bad discovery magic");
        }
        let name_len = d[4..68].iter().position(|&b| b == 0).unwrap_or(63).min(63);
        let map_name = String::from_utf8_lossy(&d[4..4 + name_len]).to_string();
        let _ = UnmapViewOfFile(view);
        let _ = CloseHandle(h_disc);
        if map_name.is_empty() {
            return Err("empty map name");
        }

        let Ok(c_map) = std::ffi::CString::new(map_name.clone()) else {
            return Err("map name not a CString");
        };
        let h_map =
            match OpenFileMappingA(FILE_MAP_READ.0, false, pcstr(c_map.as_bytes_with_nul())) {
                Ok(h) => h,
                Err(_) => return Err("session mapping not found"),
            };
        let view = MapViewOfFile(h_map, FILE_MAP_READ, 0, 0, 0);
        if view.Value.is_null() {
            let _ = CloseHandle(h_map);
            return Err("session view failed");
        }
        let d = std::slice::from_raw_parts(view.Value as *const u8, 64);
        // The C++ reference requires a full 64-char token (no NUL inside).
        if d.contains(&0) {
            let _ = UnmapViewOfFile(view);
            let _ = CloseHandle(h_map);
            return Err("token format invalid");
        }
        let token = String::from_utf8_lossy(d).to_string();
        let _ = UnmapViewOfFile(view);
        let _ = CloseHandle(h_map);

        // Signal Sentinel that the in-game module successfully read the session
        // token and took over heartbeat ownership.
        if let Ok(h_evt) = OpenEventA(EVENT_MODIFY_STATE, false, s!("Local\\DankHandoffDone")) {
            let _ = SetEvent(h_evt);
            let _ = CloseHandle(h_evt);
        }
        GlobalAddAtomA(s!("DankHandoffDone").as_ptr());
        log(&format!("session token acquired via map '{map_name}'; handoff signaled"));

        Ok(token)
    }
}

fn nonce_hex() -> Option<String> {
    let mut rnd = [0u8; 16];
    getrandom::getrandom(&mut rnd).ok()?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(32);
    for b in rnd {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    Some(out)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// # Safety
/// `p` must point to `len` valid UTF-16 code units.
unsafe fn utf16_at(p: *const u16, len: u32) -> String {
    if p.is_null() || len == 0 || len == u32::MAX {
        return String::new();
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len as usize))
}

fn has_json_bool_true(json: &str, key: &str) -> bool {
    json.contains(&format!("\"{key}\":true")) || json.contains(&format!("\"{key}\": true"))
}

fn has_json_key(json: &str, key: &str) -> bool {
    json.contains(&format!("\"{key}\":"))
}

fn extract_json_u64(json: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\":");
    let mut pos = json.find(&pat)? + pat.len();
    let b = json.as_bytes();
    while pos < b.len() && (b[pos] == b' ' || b[pos] == b'\t') {
        pos += 1;
    }
    if pos >= b.len() || !b[pos].is_ascii_digit() {
        return None;
    }
    let mut val = 0u64;
    while pos < b.len() && b[pos].is_ascii_digit() {
        val = val * 10 + (b[pos] - b'0') as u64;
        pos += 1;
    }
    Some(val)
}

/// Verify a signed `/check` response exactly like `VerifyCheckResponse` in the
/// C++ reference: ECDSA P-256 over SHA-256(body), timestamp freshness, nonce
/// echo, and the ok/signed_in/licensed claims.
fn verify_check_response(body: &str, sig_b64: &str, nonce: &str, now_unix: u64) -> bool {
    use base64::Engine;
    use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};

    if body.is_empty() || sig_b64.len() < 22 || nonce.len() < 16 {
        return false;
    }
    let Ok(raw_sig) = base64::engine::general_purpose::STANDARD.decode(sig_b64) else {
        return false;
    };
    if raw_sig.len() != 64 {
        return false;
    }

    let mut sec1 = [0u8; 65];
    sec1[0] = 0x04; // uncompressed point
    sec1[1..].copy_from_slice(&PINNED_PUBLIC_KEY_XY);
    let Ok(vk) = VerifyingKey::from_sec1_bytes(&sec1) else {
        return false;
    };
    let Ok(sig) = Signature::from_slice(&raw_sig) else {
        return false;
    };
    if vk.verify(body.as_bytes(), &sig).is_err() {
        return false;
    }

    let Some(ts) = extract_json_u64(body, "ts") else {
        return false;
    };
    if ts > now_unix + 300 || now_unix > ts + 300 {
        return false;
    }

    if !body.contains(&format!("\"nonce\":\"{nonce}\"")) {
        return false;
    }
    if has_json_key(body, "code") {
        return false;
    }
    has_json_bool_true(body, "ok")
        && has_json_bool_true(body, "signed_in")
        && has_json_bool_true(body, "licensed")
}

fn check_once(token: &str) -> Check {
    let Some(api) = (unsafe { winhttp() }) else {
        return Check::NetworkError;
    };
    let Some(nonce) = nonce_hex() else {
        return Check::NetworkError;
    };
    let url = format!("{API_BASE}/check");
    let url_w = wide(&url);

    let mut uc = UrlComponents::zeroed();
    uc.dw_struct_size = std::mem::size_of::<UrlComponents>() as u32;
    uc.dw_scheme_len = u32::MAX;
    uc.dw_host_name_len = u32::MAX;
    uc.dw_url_path_len = u32::MAX;
    uc.dw_extra_info_len = u32::MAX;

    unsafe {
        if (api.crack_url)(url_w.as_ptr(), url_w.len() as u32 - 1, 0, &mut uc) == 0 {
            return Check::Rejected;
        }
        if uc.n_scheme != WINHTTP_SCHEME_HTTPS {
            return Check::Rejected;
        }
    }
    let host = unsafe { utf16_at(uc.lpsz_host_name, uc.dw_host_name_len) };
    let path = unsafe { utf16_at(uc.lpsz_url_path, uc.dw_url_path_len) };
    if host.is_empty() {
        return Check::Rejected;
    }

    let agent = wide(USER_AGENT);
    let host_w = wide(&host);
    let path_w = wide(&path);
    let verb_w = wide("POST");
    let headers_u16: Vec<u16> = "Content-Type: application/json\r\nAccept: application/json\r\n"
        .encode_utf16()
        .collect();
    let body = format!("{{\"app\":\"{APP_ID}\",\"nonce\":\"{nonce}\",\"session\":\"{token}\"}}");
    let body_bytes = body.as_bytes();

    unsafe {
        let h_session = (api.open)(
            agent.as_ptr(),
            0, // WINHTTP_ACCESS_TYPE_DEFAULT_PROXY
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if h_session.is_null() {
            return Check::NetworkError;
        }
        let h_connect = (api.connect)(h_session, host_w.as_ptr(), uc.n_port, 0);
        if h_connect.is_null() {
            (api.close_handle)(h_session);
            return Check::NetworkError;
        }
        let h_req = (api.open_request)(
            h_connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_req.is_null() {
            (api.close_handle)(h_connect);
            (api.close_handle)(h_session);
            return Check::NetworkError;
        }

        let sent = (api.send_request)(
            h_req,
            headers_u16.as_ptr(),
            headers_u16.len() as u32,
            body_bytes.as_ptr() as *const core::ffi::c_void,
            body_bytes.len() as u32,
            body_bytes.len() as u32,
            0,
        ) != 0;

        let mut res = Check::NetworkError;
        if sent && (api.receive_response)(h_req, std::ptr::null_mut()) != 0 {
            let mut status = 0u32;
            let mut sz = std::mem::size_of::<u32>() as u32;
            if (api.query_headers)(
                h_req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status as *mut u32 as *mut core::ffi::c_void,
                &mut sz,
                std::ptr::null_mut(),
            ) != 0
            {
                if status == 200 {
                    let sig_name = wide("X-Dank-Signature");
                    let mut sig_buf = [0u16; 256];
                    let mut sig_bytes = (sig_buf.len() * 2) as u32;
                    let sig = if (api.query_headers)(
                        h_req,
                        WINHTTP_QUERY_CUSTOM,
                        sig_name.as_ptr(),
                        sig_buf.as_mut_ptr() as *mut core::ffi::c_void,
                        &mut sig_bytes,
                        std::ptr::null_mut(),
                    ) != 0
                    {
                        let wlen = (sig_bytes / 2) as usize;
                        let mut s = String::new();
                        for &u in sig_buf.iter().take(wlen) {
                            if u == 0 {
                                break;
                            }
                            s.push(u as u8 as char); // base64 payload is ASCII
                        }
                        s
                    } else {
                        String::new()
                    };

                    let mut resp: Vec<u8> = Vec::new();
                    loop {
                        let mut avail = 0u32;
                        if (api.query_data_available)(h_req, &mut avail) == 0 || avail == 0 {
                            break;
                        }
                        if resp.len() + avail as usize > 65536 {
                            resp.clear();
                            break;
                        }
                        let mut chunk = vec![0u8; avail as usize];
                        let mut got = 0u32;
                        if (api.read_data)(
                            h_req,
                            chunk.as_mut_ptr() as *mut core::ffi::c_void,
                            avail,
                            &mut got,
                        ) == 0
                            || got == 0
                        {
                            break;
                        }
                        resp.extend_from_slice(&chunk[..got as usize]);
                    }

                    let body_str = String::from_utf8_lossy(&resp).to_string();
                    res = if verify_check_response(&body_str, &sig, &nonce, now_unix()) {
                        Check::Success
                    } else {
                        Check::Rejected
                    };
                }
                // Unsigned non-200 responses (CDN WAF 403/5xx) are transient
                // network errors; genuine rejections are signed HTTP 200.
            }
        }

        (api.close_handle)(h_req);
        (api.close_handle)(h_connect);
        (api.close_handle)(h_session);
        res
    }
}

fn run_heartbeat(token: String) {
    let mut failure: Option<Instant> = None;
    log("heartbeat loop running (60s interval, 20s network threshold)");
    loop {
        if STOP.load(Ordering::Acquire) {
            return;
        }
        let interval = if failure.is_some() { 2 } else { 60 };
        for _ in 0..interval {
            if STOP.load(Ordering::Acquire) {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        if STOP.load(Ordering::Acquire) {
            return;
        }

        match check_once(&token) {
            Check::Success => {
                log("heartbeat check OK");
                failure = None;
            }
            Check::Rejected => {
                // License rejection / revocation / signature mismatch.
                log("heartbeat REJECTED - terminating");
                fail_closed()
            }
            Check::NetworkError => match failure {
                None => {
                    log("heartbeat network error (grace window opened)");
                    failure = Some(Instant::now());
                }
                Some(t0) if t0.elapsed() >= MAX_NETWORK_DISRUPTION => {
                    log("network outage exceeded threshold - terminating");
                    fail_closed()
                }
                Some(_) => {}
            },
        }
    }
}

fn heartbeat_loop() {
    log("heartbeat thread started; polling for DankSessionDiscovery block");
    // The discovery block is staged by the loader around map time. Poll
    // indefinitely and signal the handoff as soon as it appears. The loader is
    // the watchdog for this phase; we never terminate the game ourselves for a
    // missing block (that was killing the game ~10s after attach).
    let token = loop {
        if STOP.load(Ordering::Acquire) {
            log("stop requested before handoff");
            return;
        }
        match read_session_token() {
            Ok(token) => break token,
            Err(reason) => {
                let n = DISC_ATTEMPTS.fetch_add(1, Ordering::Relaxed);
                if n % 8 == 0 {
                    log(&format!("discovery poll #{n}: {reason}"));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    run_heartbeat(token);
}

/// Start the background heartbeat. Call once from the boot thread.
pub fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    STOP.store(false, Ordering::Release);
    let _ = std::thread::Builder::new()
        .name("dankbeat".into())
        .spawn(|| {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(heartbeat_loop)).is_err() {
                log("heartbeat thread PANICKED");
            }
        });
}

/// Request shutdown of the heartbeat thread (DLL_PROCESS_DETACH).
pub fn stop() {
    STOP.store(true, Ordering::Release);
}




