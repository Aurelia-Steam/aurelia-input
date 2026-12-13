//! Local socket types per platform.
//!
//! Windows 10+ has AF_UNIX sockets too.

#[cfg(all(unix, feature = "daemon"))]
pub(crate) use std::os::unix::net::UnixListener;
#[cfg(unix)]
pub(crate) use std::os::unix::net::UnixStream;
#[cfg(all(windows, feature = "daemon"))]
pub(crate) use uds_windows::UnixListener;
#[cfg(windows)]
pub(crate) use uds_windows::UnixStream;

/// Is a socket file there?
///
/// Windows can't stat AF_UNIX files;
/// lstat works on both.
#[cfg(feature = "daemon")]
pub(crate) fn socket_exists(path: &std::path::Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}
