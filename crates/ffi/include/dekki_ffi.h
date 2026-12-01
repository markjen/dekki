/* C ABI for the embedded Dekki mobile host (#104).
 *
 * The Rust implementation lives in `crates/ffi/src/lib.rs`; this header
 * is the contract the iOS xcframework build (`scripts/build-ios-ffi.sh`)
 * ships and the Dart bindings (`app/packages/dekki_host`) are written
 * against. Keep the two in sync: a new export needs the Rust function,
 * this declaration, and the Dart typedef together.
 *
 * Threading: `dekki_host_start` binds the HTTPS listener and serves it
 * on a dedicated Rust thread. The status callback fires on that thread:
 * STARTED once bound, STOPPED on a clean shutdown, ERROR with the
 * failure message when serving fails. Do not call back into this ABI
 * synchronously from the callback.
 *
 * Strings in are NUL-terminated UTF-8; strings out are written
 * NUL-terminated into caller-provided buffers. A string that does not
 * fit returns -2 and leaves the buffer untouched.
 */

#ifndef DEKKI_FFI_H
#define DEKKI_FFI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Status values delivered to the callback. */
#define DEKKI_HOST_STATUS_STARTED 1
#define DEKKI_HOST_STATUS_STOPPED 2
#define DEKKI_HOST_STATUS_ERROR 3

/* Negative returns from dekki_host_start. */
#define DEKKI_HOST_ERR_INVALID_ARGUMENT (-1)
#define DEKKI_HOST_ERR_OPEN (-2)
#define DEKKI_HOST_ERR_BIND (-3)
#define DEKKI_HOST_ERR_RUNTIME (-4)

/* void (*)(int64_t handle, int32_t status, const char *message).
 * `message` is NULL for STARTED and STOPPED, the failure message for
 * ERROR. The pointer is only valid for the duration of the call. */
typedef void (*dekki_host_status_callback)(int64_t handle, int32_t status,
                                           const char *message);

/* Start the embedded host over `data_dir` (created when missing; the
 * host key and local code persist there) and bind its HTTPS listener
 * on `addr`. A NULL or empty `addr` binds 0.0.0.0:0. Returns a handle
 * (>= 1), or a negative DEKKI_HOST_ERR_* code with the reason written
 * to `err_buf` (truncated to `err_len`). */
int64_t dekki_host_start(const char *data_dir, const char *addr,
                         dekki_host_status_callback callback, char *err_buf,
                         size_t err_len);

/* Stop the host for `handle`. Returns 0 on a clean stop, -1 for an
 * unknown handle, -2 when the serve thread did not exit within ten
 * seconds (the handle is already released; the final status arrives
 * through the callback when the thread exits). */
int32_t dekki_host_stop(int64_t handle);

/* The port the host for `handle` is bound to, or -1 for an unknown
 * handle. */
int32_t dekki_host_port(int64_t handle);

/* Copy the host fingerprint (SHA-256 of the host public key) for
 * `handle` NUL-terminated into `buf`. Returns the bytes written
 * excluding the NUL, -1 for an unknown handle, -2 when `buf` is NULL
 * or too small. */
int32_t dekki_host_fingerprint(int64_t handle, char *buf, size_t len);

/* Copy the local pairing code for `handle` NUL-terminated into `buf`.
 * The code is the host owner's own pairing secret — the host UI shows
 * it so guests can pair — and is never served over the network.
 * Returns the bytes written excluding the NUL, -1 for an unknown
 * handle, -2 when `buf` is NULL or too small. */
int32_t dekki_host_local_code(int64_t handle, char *buf, size_t len);

#ifdef __cplusplus
}
#endif

#endif /* DEKKI_FFI_H */
