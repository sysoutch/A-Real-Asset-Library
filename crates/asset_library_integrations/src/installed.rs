//! Finding programs on this computer.

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installation {
    /// The program itself.
    pub path: PathBuf,
    /// Empty if nobody says.
    pub version: String,
    /// Newer than the newest version that the app was tried with.
    pub untested: bool,
}

/// The numbers at the start of a version: "2021.3.45f2" is 2021, 3, 45.
pub fn numbers(version: &str) -> Vec<u32> {
    let parts = version.split('.').map(|part| part.chars().take_while(char::is_ascii_digit).collect::<String>());
    parts.map_while(|part| part.parse().ok()).collect()
}

impl Installation {
    fn new(path: PathBuf, version: String, tested: &str) -> Self {
        let tested = numbers(tested);
        let own: Vec<u32> = numbers(&version).into_iter().take(tested.len()).collect();
        Self { path, version, untested: own > tested }
    }

    /// What a program says about itself. `None` if there is no such file.
    pub fn of(path: &Path, tested: &str) -> Option<Self> {
        // With the slashes of Windows only, as people see the path.
        let path: PathBuf = path.components().collect();
        path.is_file().then(|| Self::new(path.clone(), version_of(&path).unwrap_or_default(), tested))
    }
}

/// The programs that are there, the newest first, each once.
pub fn newest_first(paths: impl IntoIterator<Item = PathBuf>, tested: &str) -> Vec<Installation> {
    let mut found: Vec<Installation> = paths.into_iter().filter_map(|path| Installation::of(&path, tested)).collect();
    found.sort_by_key(|one| std::cmp::Reverse((numbers(&one.version), one.path.clone())));
    found.dedup_by(|one, other| one.path == other.path);
    found
}

/// The version in the properties of a program.
#[cfg(windows)]
fn version_of(program: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    let path: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: The path ends with a zero, and the second argument may be null.
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut()) };
    // Numbers of 32 bits, so that the place of the answer in it fits the type.
    let mut info = vec![0_u32; (size as usize).div_ceil(4)];
    if size == 0 {
        return None;
    }
    let mut place = std::ptr::null_mut();
    let mut length = 0;
    // SAFETY: `info` has room for `size` bytes. The answer points into it, and is only read
    // when it is as long as the type.
    let fixed = unsafe {
        let there = GetFileVersionInfoW(path.as_ptr(), 0, size, info.as_mut_ptr().cast()) != 0
            && VerQueryValueW(info.as_ptr().cast(), [u16::from(b'\\'), 0].as_ptr(), &mut place, &mut length) != 0
            && length as usize >= size_of::<VS_FIXEDFILEINFO>();
        there.then(|| place.cast::<VS_FIXEDFILEINFO>().read_unaligned())?
    };
    let (high, low) = (fixed.dwFileVersionMS, fixed.dwFileVersionLS);
    Some(format!("{}.{}.{}", high >> 16, high & 0xffff, low >> 16))
}

#[cfg(not(windows))]
fn version_of(_program: &Path) -> Option<String> {
    None
}

/// The folders of installed programs in the list of Windows, where `wanted` says yes to
/// the key and the name.
#[cfg(windows)]
pub fn listed(wanted: impl Fn(&str, &str) -> bool) -> Vec<PathBuf> {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
    const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const LIST_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut found = Vec::new();
    for (base, list) in [(CURRENT_USER, LIST), (LOCAL_MACHINE, LIST), (LOCAL_MACHINE, LIST_32)] {
        let Ok(list) = base.open(list) else { continue };
        let Ok(keys) = list.keys() else { continue };
        for key in keys {
            let Ok(entry) = list.open(&key) else { continue };
            let text = |name: &str| entry.get_string(name).unwrap_or_default();
            let folder = text("InstallLocation");
            if !folder.is_empty() && wanted(&key, &text("DisplayName")) {
                found.push(folder.into());
            }
        }
    }
    found
}

#[cfg(not(windows))]
pub fn listed(_wanted: impl Fn(&str, &str) -> bool) -> Vec<PathBuf> {
    Vec::new()
}

/// A program that can be started by its name alone, as is usual on Linux. On Windows,
/// the list of installed programs knows more.
pub fn on_path(name: &str) -> Vec<PathBuf> {
    if cfg!(windows) {
        return Vec::new();
    }
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).filter(|folder| folder.is_absolute()).map(|folder| folder.join(name)).collect()
}

/// Where programs keep the settings of the user.
pub fn settings_folder() -> Option<PathBuf> {
    if cfg!(windows) {
        return known_folder("APPDATA");
    }
    known_folder("XDG_CONFIG_HOME").or_else(|| Some(known_folder("HOME")?.join(".config")))
}

/// A folder that Windows or the user's system names in the environment.
pub fn known_folder(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_versions_are_untested() {
        let is_untested = |version: &str, tested| Installation::new("x".into(), version.into(), tested).untested;
        assert!(!is_untested("0.6.3", "0.6"));
        assert!(is_untested("0.7.0", "0.6"));
        assert!(is_untested("0.10", "0.6"));
        assert!(!is_untested("2021.3.45f2", "6000.3"));
        assert!(!is_untested("", "6000.3"));
    }
}
