//! C ABI bindings for the embedded mobile host (#104).
//!
//! A narrow C ABI over `dekki-host`: start or stop the host, its port
//! and fingerprint, and a status callback. The Dart plugin
//! (`app/packages/dekki_host`) loads the compiled `cdylib` through
//! `dart:ffi` and drives exactly these functions.
//!
//! ```c
//! int64_t handle = dekki_host_start(data_dir, "0.0.0.0:0", callback,
//!                                   err, sizeof(err));
//! int32_t port = dekki_host_port(handle);
//! dekki_host_stop(handle);
//! ```
//!
//! Threading: `dekki_host_start` opens the host, binds its HTTPS
//! listener (so the port is known before the call returns), and serves
//! it on a dedicated Rust thread with its own tokio runtime. The status
//! callback fires on that thread: `STARTED` once the listener is
//! bound, `STOPPED` on a clean shutdown, `ERROR` with the failure
//! message when serving fails. The callback must not call back into
//! this ABI synchronously — it is a notification, not a re-entrant
//! call. `dekki_host_stop` notifies the shutdown signal and waits up
//! to ten seconds for the serve thread to drain (graceful shutdown is
//! five seconds); a timeout returns `-2` and the thread reports its
//! final status through the callback when it exits.
//!
//! All pointers are caller-owned. Strings in are NUL-terminated UTF-8;
//! strings out are written NUL-terminated into caller-provided
//! buffers. A string that does not fit returns `-2` and leaves the
//! buffer untouched. The host is the single writer for its tables
//! (`spec/LocalAuthority.tla`); this crate adds no transitions, it
//! only embeds the existing authority in another process.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dekki_host::host::DEFAULT_ORIGIN;
use dekki_host::timer::DEFAULT_TIMER_INTERVAL;
use dekki_host::{HostConfig, ensure_data_dir, memory_host};
use tokio::sync::Notify;

/// The host is bound and serving.
pub const DEKKI_HOST_STATUS_STARTED: c_int = 1;
/// The host shut down cleanly.
pub const DEKKI_HOST_STATUS_STOPPED: c_int = 2;
/// Serving failed; the callback message carries the reason.
pub const DEKKI_HOST_STATUS_ERROR: c_int = 3;

/// `dekki_host_start` failed: a null, empty, or unparsable argument.
pub const DEKKI_HOST_ERR_INVALID_ARGUMENT: i64 = -1;
/// `dekki_host_start` failed: the host could not be opened
/// (data directory, host key, local code, or TLS identity).
pub const DEKKI_HOST_ERR_OPEN: i64 = -2;
/// `dekki_host_start` failed: the HTTPS listener could not bind.
pub const DEKKI_HOST_ERR_BIND: i64 = -3;
/// `dekki_host_start` failed: the serve thread or runtime could not start.
pub const DEKKI_HOST_ERR_RUNTIME: i64 = -4;

/// Status callback: `void (*)(int64_t handle, int32_t status, const
/// char *message)`. `message` is null for `STARTED` and `STOPPED`, and
/// the failure message for `ERROR`. The pointer is only valid for the
/// duration of the call.
pub type StatusCallback = unsafe extern "C" fn(i64, c_int, *const c_char);

/// A running host: its shutdown signal, serve thread, and the values
/// the Dart side reads back.
struct RunningHost {
    shutdown: Arc<Notify>,
    thread: Option<JoinHandle<()>>,
    port: u16,
    fingerprint: String,
    local_code: String,
}

static HOSTS: OnceLock<Mutex<HashMap<i64, RunningHost>>> = OnceLock::new();
static NEXT_HANDLE: AtomicI64 = AtomicI64::new(1);

fn hosts() -> &'static Mutex<HashMap<i64, RunningHost>> {
    HOSTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_hosts() -> std::sync::MutexGuard<'static, HashMap<i64, RunningHost>> {
    hosts()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A panic payload as a message: the `&str` / `String` a panic was
/// raised with, or a fallback when the payload carries no message.
fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_owned()
    }
}

/// Invoke the status callback, if one was registered. The message is
/// copied to a fresh `CString` for the call, so an interior NUL in an
/// error message degrades to an empty message instead of truncating
/// mid-string or panicking.
fn report(callback: Option<StatusCallback>, handle: i64, status: c_int, message: Option<&str>) {
    let Some(callback) = callback else {
        return;
    };
    let owned = message.map(|text| CString::new(text).unwrap_or_default());
    let pointer = owned
        .as_ref()
        .map_or(std::ptr::null(), |text| text.as_ptr());
    // SAFETY: the callback pointer came from the caller (a Dart
    // `NativeCallable` trampoline or a C function pointer); the handle,
    // status, and message pointer are valid for the duration of the call.
    unsafe { callback(handle, status, pointer) };
}

/// Read a caller-owned NUL-terminated UTF-8 string. Returns `None` for
/// a null pointer or invalid UTF-8.
///
/// # Safety
///
/// `pointer` must be null or point to a valid NUL-terminated C string
/// that lives for the call.
unsafe fn read_cstr<'a>(pointer: *const c_char) -> Option<&'a str> {
    if pointer.is_null() {
        return None;
    }
    // SAFETY: the caller guarantees the string is valid (see above).
    unsafe { CStr::from_ptr(pointer) }.to_str().ok()
}

/// Write `message` NUL-terminated into the error buffer, truncating to
/// fit. A null buffer or zero length is a no-op.
///
/// # Safety
///
/// `buffer` must be null or point to a writable buffer of `len` bytes.
unsafe fn write_error(buffer: *mut c_char, len: usize, message: &str) {
    if buffer.is_null() || len == 0 {
        return;
    }
    let bytes = message.as_bytes();
    let take = bytes.len().min(len - 1);
    // SAFETY: bounds checked above; the buffer is caller-owned.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast::<u8>(), take);
        *buffer.add(take) = 0;
    }
}

/// Copy `value` NUL-terminated into the caller buffer. Returns the
/// bytes written excluding the NUL, or `-2` when the buffer is null or
/// too small (the buffer is left untouched in that case).
///
/// # Safety
///
/// `buffer` must be null or point to a writable buffer of `len` bytes.
unsafe fn copy_out(value: &str, buffer: *mut c_char, len: usize) -> c_int {
    let bytes = value.as_bytes();
    if buffer.is_null() || len < bytes.len() + 1 {
        return -2;
    }
    // SAFETY: bounds checked above; the buffer is caller-owned.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast::<u8>(), bytes.len());
        *buffer.add(bytes.len()) = 0;
    }
    bytes.len() as c_int
}

/// Start the embedded host over `data_dir` and bind its HTTPS
/// listener on `addr` (an empty or null `addr` binds `0.0.0.0:0`, all
/// interfaces with an OS-assigned port, so LAN clients can reach it).
/// Returns a handle (`>= 1`) on success, or a negative
/// `DEKKI_HOST_ERR_*` code on failure with the reason written to
/// `err_buf` (truncated to `err_len`).
///
/// The host key and local code are loaded or created in `data_dir`,
/// exactly as the `dekki-host` daemon does, so restarting with the
/// same directory keeps the host fingerprint.
///
/// # Safety
///
/// `data_dir` and `addr` must be null or point to valid
/// NUL-terminated UTF-8 C strings; `err_buf` must be null or point to
/// a writable buffer of `err_len` bytes; `callback`, when non-null,
/// must be a valid function pointer of the documented signature.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dekki_host_start(
    data_dir: *const c_char,
    addr: *const c_char,
    callback: Option<StatusCallback>,
    err_buf: *mut c_char,
    err_len: usize,
) -> i64 {
    // SAFETY: the caller guarantees the string arguments (see above).
    let Some(data_dir) = (unsafe { read_cstr(data_dir) }) else {
        // SAFETY: the caller guarantees the error buffer (see above).
        unsafe { write_error(err_buf, err_len, "data_dir must not be null") };
        return DEKKI_HOST_ERR_INVALID_ARGUMENT;
    };
    if data_dir.is_empty() {
        // SAFETY: the caller guarantees the error buffer (see above).
        unsafe { write_error(err_buf, err_len, "data_dir must not be empty") };
        return DEKKI_HOST_ERR_INVALID_ARGUMENT;
    }
    // SAFETY: the caller guarantees the string arguments (see above).
    let addr = unsafe { read_cstr(addr) }.unwrap_or("");
    let addr = if addr.is_empty() { "0.0.0.0:0" } else { addr };
    let addr: std::net::SocketAddr = match addr.parse() {
        Ok(addr) => addr,
        Err(error) => {
            // SAFETY: the caller guarantees the error buffer (see above).
            unsafe {
                write_error(
                    err_buf,
                    err_len,
                    &format!("bad bind address {addr}: {error}"),
                );
            }
            return DEKKI_HOST_ERR_INVALID_ARGUMENT;
        }
    };
    let data_dir = match ensure_data_dir(PathBuf::from(data_dir)) {
        Ok(dir) => dir,
        Err(error) => {
            // SAFETY: the caller guarantees the error buffer (see above).
            unsafe { write_error(err_buf, err_len, &error.to_string()) };
            return DEKKI_HOST_ERR_OPEN;
        }
    };
    let config = HostConfig {
        data_dir,
        addr,
        origin: http::HeaderValue::from_static(DEFAULT_ORIGIN),
        timer_interval: DEFAULT_TIMER_INTERVAL,
    };
    let host = match memory_host(config) {
        Ok(host) => host,
        Err(error) => {
            // SAFETY: the caller guarantees the error buffer (see above).
            unsafe { write_error(err_buf, err_len, &error.to_string()) };
            return DEKKI_HOST_ERR_OPEN;
        }
    };
    let fingerprint = host.fingerprint();
    let local_code = host.local_code();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            // SAFETY: the caller guarantees the error buffer (see above).
            unsafe { write_error(err_buf, err_len, &error.to_string()) };
            return DEKKI_HOST_ERR_RUNTIME;
        }
    };
    let bound = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        runtime.block_on(host.bind())
    })) {
        // A panic must never cross the FFI boundary: this runs on the
        // caller's thread (Dart), where an uncaught panic aborts the
        // whole process instead of unwinding. Report it as a runtime
        // failure and let the caller retry or report it.
        Ok(Ok(bound)) => bound,
        Ok(Err(error)) => {
            // SAFETY: the caller guarantees the error buffer (see above).
            unsafe { write_error(err_buf, err_len, &error.to_string()) };
            return DEKKI_HOST_ERR_BIND;
        }
        Err(payload) => {
            // SAFETY: the caller guarantees the error buffer (see above).
            unsafe {
                write_error(
                    err_buf,
                    err_len,
                    &format!(
                        "embedded host panicked while binding: {}",
                        panic_message(&payload)
                    ),
                );
            }
            return DEKKI_HOST_ERR_RUNTIME;
        }
    };
    let port = bound.addr().port();
    let handle = NEXT_HANDLE.fetch_add(1, Ordering::SeqCst);
    let shutdown = Arc::new(Notify::new());
    let serve_shutdown = Arc::clone(&shutdown);
    let thread = std::thread::Builder::new()
        .name(format!("dekki-host-{handle}"))
        .spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                runtime.block_on(bound.run_until(serve_shutdown))
            }));
            match outcome {
                Ok(Ok(())) => report(callback, handle, DEKKI_HOST_STATUS_STOPPED, None),
                Ok(Err(error)) => report(
                    callback,
                    handle,
                    DEKKI_HOST_STATUS_ERROR,
                    Some(&error.to_string()),
                ),
                // As in `dekki_host_start`: a serve panic is reported
                // as an error, never left to abort the process.
                Err(payload) => report(
                    callback,
                    handle,
                    DEKKI_HOST_STATUS_ERROR,
                    Some(&format!(
                        "embedded host serve thread panicked: {}",
                        panic_message(&payload)
                    )),
                ),
            }
        });
    let thread = match thread {
        Ok(thread) => thread,
        Err(error) => {
            // SAFETY: the caller guarantees the error buffer (see above).
            unsafe { write_error(err_buf, err_len, &error.to_string()) };
            return DEKKI_HOST_ERR_RUNTIME;
        }
    };
    lock_hosts().insert(
        handle,
        RunningHost {
            shutdown,
            thread: Some(thread),
            port,
            fingerprint,
            local_code,
        },
    );
    report(callback, handle, DEKKI_HOST_STATUS_STARTED, None);
    handle
}

/// Stop the host for `handle`: notify its shutdown signal and wait up
/// to ten seconds for the serve thread to drain. Returns `0` on a
/// clean stop, `-1` for an unknown handle, and `-2` when the thread
/// did not exit in time (the handle is already released; the thread
/// reports its final status through the callback when it exits).
///
/// # Safety
///
/// The handle must have come from [`dekki_host_start`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dekki_host_stop(handle: i64) -> c_int {
    let Some(mut running) = lock_hosts().remove(&handle) else {
        return -1;
    };
    // `notify_one`, not `notify_waiters`: `run_until` is the single
    // waiter on this `Notify`, and a stop issued before the serve
    // task's first poll is stored as a permit instead of being lost
    // (see `BoundHost::run_until`).
    running.shutdown.notify_one();
    let Some(thread) = running.thread.take() else {
        return -2;
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while !thread.is_finished() {
        if Instant::now() >= deadline {
            return -2;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = thread.join();
    0
}

/// The port the host for `handle` is bound to, or `-1` for an unknown
/// handle.
///
/// # Safety
///
/// The handle must have come from [`dekki_host_start`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dekki_host_port(handle: i64) -> c_int {
    match lock_hosts().get(&handle) {
        Some(running) => running.port as c_int,
        None => -1,
    }
}

/// Copy the host fingerprint (the SHA-256 of the host public key) for
/// `handle` NUL-terminated into `buf`. Returns the bytes written
/// excluding the NUL, `-1` for an unknown handle, and `-2` when `buf`
/// is null or too small.
///
/// # Safety
///
/// The handle must have come from [`dekki_host_start`]; `buf` must be
/// null or point to a writable buffer of `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dekki_host_fingerprint(
    handle: i64,
    buf: *mut c_char,
    len: usize,
) -> c_int {
    let Some(fingerprint) = lock_hosts()
        .get(&handle)
        .map(|running| running.fingerprint.clone())
    else {
        return -1;
    };
    // SAFETY: the caller guarantees the buffer (see above).
    unsafe { copy_out(&fingerprint, buf, len) }
}

/// Copy the local pairing code for `handle` NUL-terminated into `buf`.
/// The code is the host owner's own pairing secret — the host UI shows
/// it so guests can pair — and is never served over the network.
/// Returns the bytes written excluding the NUL, `-1` for an unknown
/// handle, and `-2` when `buf` is null or too small.
///
/// # Safety
///
/// The handle must have come from [`dekki_host_start`]; `buf` must be
/// null or point to a writable buffer of `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dekki_host_local_code(handle: i64, buf: *mut c_char, len: usize) -> c_int {
    let Some(code) = lock_hosts()
        .get(&handle)
        .map(|running| running.local_code.clone())
    else {
        return -1;
    };
    // SAFETY: the caller guarantees the buffer (see above).
    unsafe { copy_out(&code, buf, len) }
}

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_ffi::crate_name(), "dekki-ffi");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-ffi"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::sync::Mutex as StdMutex;

    static EVENTS: StdMutex<Vec<(i64, c_int, String)>> = StdMutex::new(Vec::new());

    /// Test status callback: records every event for the handle filter.
    ///
    /// # Safety
    ///
    /// `message` is null or a valid NUL-terminated C string, per the ABI.
    unsafe extern "C" fn record_event(handle: i64, status: c_int, message: *const c_char) {
        let text = if message.is_null() {
            String::new()
        } else {
            // SAFETY: the FFI guarantees a valid string for the call.
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        };
        EVENTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push((handle, status, text));
    }

    fn events_for(handle: i64) -> Vec<(c_int, String)> {
        EVENTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .filter(|(event_handle, _, _)| *event_handle == handle)
            .map(|(_, status, message)| (*status, message.clone()))
            .collect()
    }

    fn wait_for_status(handle: i64, status: c_int) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if events_for(handle)
                .iter()
                .any(|(event_status, _)| *event_status == status)
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!(
            "handle {handle} never reported status {status}: {:?}",
            events_for(handle)
        );
    }

    fn start_host(dir: &std::path::Path, addr: &str) -> (i64, [c_char; 256]) {
        let dir = CString::new(dir.to_str().expect("temp dir is UTF-8")).expect("CString");
        let addr = CString::new(addr).expect("CString");
        let mut err = [0 as c_char; 256];
        // SAFETY: the strings and buffer are valid for the call.
        let handle = unsafe {
            dekki_host_start(
                dir.as_ptr(),
                addr.as_ptr(),
                Some(record_event),
                err.as_mut_ptr(),
                err.len(),
            )
        };
        assert!(
            handle > 0,
            "start succeeds: code={handle} err={}",
            // SAFETY: the buffer holds a valid NUL-terminated string.
            unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy()
        );
        (handle, err)
    }

    fn stop_host(handle: i64) {
        // SAFETY: the handle came from `dekki_host_start`.
        let stopped = unsafe { dekki_host_stop(handle) };
        assert_eq!(stopped, 0, "stop succeeds for handle {handle}");
        wait_for_status(handle, DEKKI_HOST_STATUS_STOPPED);
    }

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-ffi");
    }

    #[test]
    fn start_stop_lifecycle_reports_status_port_fingerprint_and_code() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (handle, _) = start_host(dir.path(), "127.0.0.1:0");
        assert!(
            events_for(handle)
                .iter()
                .any(|(status, _)| *status == DEKKI_HOST_STATUS_STARTED),
            "STARTED fires on start: {:?}",
            events_for(handle)
        );
        // SAFETY: the handle came from `dekki_host_start`.
        let port = unsafe { dekki_host_port(handle) };
        assert!(port > 0, "the host binds a real port");
        let mut buf = [0 as c_char; 128];
        // SAFETY: the handle came from `dekki_host_start`; the buffer is valid.
        let written = unsafe { dekki_host_fingerprint(handle, buf.as_mut_ptr(), buf.len()) };
        assert_eq!(written, 64, "the fingerprint is a 64-hex SHA-256");
        // SAFETY: the buffer holds a valid NUL-terminated string.
        let fingerprint = unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_str()
            .expect("UTF-8");
        assert!(
            fingerprint.chars().all(|c| c.is_ascii_hexdigit()),
            "fingerprint is hex: {fingerprint}"
        );
        let mut code_buf = [0 as c_char; 64];
        // SAFETY: the handle came from `dekki_host_start`; the buffer is valid.
        let written =
            unsafe { dekki_host_local_code(handle, code_buf.as_mut_ptr(), code_buf.len()) };
        assert!(written > 0, "the local code is served to the host UI");
        stop_host(handle);
    }

    #[test]
    fn two_hosts_coexist_on_different_ports() {
        let first_dir = tempfile::tempdir().expect("temp dir");
        let second_dir = tempfile::tempdir().expect("temp dir");
        let (first, _) = start_host(first_dir.path(), "127.0.0.1:0");
        let (second, _) = start_host(second_dir.path(), "127.0.0.1:0");
        // SAFETY: both handles came from `dekki_host_start`.
        let first_port = unsafe { dekki_host_port(first) };
        let second_port = unsafe { dekki_host_port(second) };
        assert_ne!(first_port, second_port, "each host binds its own port");
        stop_host(first);
        stop_host(second);
    }

    #[test]
    fn start_rejects_a_bad_address_with_a_message() {
        let dir = tempfile::tempdir().expect("temp dir");
        let dir = CString::new(dir.path().to_str().expect("UTF-8")).expect("CString");
        let addr = CString::new("not-an-address").expect("CString");
        let mut err = [0 as c_char; 256];
        // SAFETY: the strings and buffer are valid for the call.
        let handle = unsafe {
            dekki_host_start(
                dir.as_ptr(),
                addr.as_ptr(),
                Some(record_event),
                err.as_mut_ptr(),
                err.len(),
            )
        };
        assert_eq!(handle, DEKKI_HOST_ERR_INVALID_ARGUMENT);
        // SAFETY: the buffer holds a valid NUL-terminated string.
        let message = unsafe { CStr::from_ptr(err.as_ptr()) }
            .to_str()
            .expect("UTF-8");
        assert!(
            message.contains("bad bind address"),
            "the reason is reported: {message}"
        );
    }

    #[test]
    fn start_rejects_a_null_data_dir() {
        let addr = CString::new("127.0.0.1:0").expect("CString");
        let mut err = [0 as c_char; 256];
        // SAFETY: the address string and buffer are valid; the data dir
        // is deliberately null for this test.
        let handle = unsafe {
            dekki_host_start(
                std::ptr::null(),
                addr.as_ptr(),
                Some(record_event),
                err.as_mut_ptr(),
                err.len(),
            )
        };
        assert_eq!(handle, DEKKI_HOST_ERR_INVALID_ARGUMENT);
    }

    #[test]
    fn unknown_handles_and_small_buffers_fail_cleanly() {
        // SAFETY: 999_999 is a handle `dekki_host_start` never returns.
        assert_eq!(unsafe { dekki_host_port(999_999) }, -1);
        assert_eq!(unsafe { dekki_host_stop(999_999) }, -1);
        let mut buf = [0 as c_char; 128];
        assert_eq!(
            // SAFETY: the buffer is valid for the call.
            unsafe { dekki_host_fingerprint(999_999, buf.as_mut_ptr(), buf.len()) },
            -1
        );

        let dir = tempfile::tempdir().expect("temp dir");
        let (handle, _) = start_host(dir.path(), "127.0.0.1:0");
        let mut tiny = [0 as c_char; 4];
        assert_eq!(
            // SAFETY: the handle came from `dekki_host_start`; the buffer is valid.
            unsafe { dekki_host_fingerprint(handle, tiny.as_mut_ptr(), tiny.len()) },
            -2,
            "a buffer too small for the fingerprint reports -2"
        );
        // SAFETY: the handle came from `dekki_host_start`.
        assert_eq!(unsafe { dekki_host_stop(handle) }, 0);
        // SAFETY: the handle is released; a second stop is unknown.
        assert_eq!(unsafe { dekki_host_stop(handle) }, -1);
        wait_for_status(handle, DEKKI_HOST_STATUS_STOPPED);
    }
}
