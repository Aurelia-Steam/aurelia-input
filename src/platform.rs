//! Windows: Steam location, processes.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(Some(0))
        .collect()
}

/// One REG_SZ value, if set.
fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    let mut buf = vec![0u16; 1024];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: buffer and size match; strings NUL-terminated.
    let rc = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if rc != 0 {
        return None;
    }
    let len = (bytes as usize / 2).saturating_sub(1);
    buf.truncate(len);
    Some(OsString::from_wide(&buf).to_string_lossy().into_owned())
}

/// Steam install folders, registry first.
pub(crate) fn steam_dirs() -> Vec<PathBuf> {
    let candidates = [
        reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        reg_string(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
        std::env::var("ProgramFiles(x86)")
            .ok()
            .map(|p| format!(r"{p}\Steam")),
    ];
    let mut out: Vec<PathBuf> = candidates
        .into_iter()
        .flatten()
        .map(PathBuf::from)
        .filter(|d| d.is_dir())
        .filter_map(|d| canonical(&d))
        .collect();
    out.dedup();
    out
}

/// Canonical path without the \\?\ prefix.
pub(crate) fn canonical(path: &std::path::Path) -> Option<PathBuf> {
    let full = path.canonicalize().ok()?;
    let text = full.to_str()?;
    // Plain drive paths read better.
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => Some(PathBuf::from(rest)),
        _ => Some(full),
    }
}

/// Settings folder: %APPDATA%.
pub(crate) fn config_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

/// Full exe path of a process.
fn image_path(pid: u32) -> Option<String> {
    // SAFETY: handle checked, closed below.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 {
            return None;
        }
        buf.truncate(len as usize);
        Some(String::from_utf16_lossy(&buf))
    }
}

/// pid and exe name of every process.
fn snapshot() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    // SAFETY: snapshot handle checked, closed below.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            let name = &entry.szExeFile;
            let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            out.push((entry.th32ProcessID, String::from_utf16_lossy(&name[..len])));
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// Processes we may open: this user's.
pub(crate) fn processes() -> Vec<(u32, String, String)> {
    snapshot()
        .into_iter()
        .filter(|&(pid, _)| pid != 0 && pid != 4)
        .filter_map(|(pid, name)| Some((pid, name, image_path(pid)?)))
        .collect()
}
