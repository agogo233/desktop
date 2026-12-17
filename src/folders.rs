//! Where the app keeps its files on each system: Application Support and Caches on a Mac,
//! `%APPDATA%` and `%LOCALAPPDATA%` on Windows, the XDG folders elsewhere. A portable
//! copy (`portable.ini` beside the program) keeps `Data`, `Cache` and `Logs` next to
//! itself instead. The engine is told the same folders when the app starts (`install`),
//! so everything Nimbra writes is in one place.

use std::path::{Path, PathBuf};

/// The marker file beside the program that makes it portable: data, cache and logs stay
/// in the program's folder rather than in the user's.
pub const PORTABLE_MARKER: &str = "portable.ini";

/// The program's own folder when `portable.ini` sits beside `exe` (the running program).
fn portable_root_for(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    if dir.join(PORTABLE_MARKER).is_file() {
        Some(dir.to_path_buf())
    } else {
        None
    }
}

/// The program's own folder when the app runs portable.
pub fn portable() -> Option<PathBuf> {
    portable_root_for(&std::env::current_exe().ok()?)
}

/// The tests' own folders, made once a run, with `data` and `cache` in them; the engine is
/// told them too, and keeps its secrets in a keychain in memory (`nimbra_core::testing`).
/// No test reads or writes the user's settings, mail, pictures or keychain.
#[cfg(test)]
pub fn sandbox() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("nimbra-tests-{}", std::process::id()));
        let (data, cache) = (dir.join("data"), dir.join("cache"));
        std::fs::create_dir_all(&data).expect("the tests' data folder");
        std::fs::create_dir_all(&cache).expect("the tests' cache folder");
        nimbra_core::paths::set(&data, &cache).expect("the engine's folders, for the tests");
        nimbra_core::testing::keychain_in_memory();
        dir
    })
}

/// The folder for settings and the encrypted stores.
pub fn data() -> Option<PathBuf> {
    data_in(portable().as_deref())
}

fn data_in(portable: Option<&Path>) -> Option<PathBuf> {
    if let Some(root) = portable {
        return Some(root.join("Data"));
    }
    #[cfg(test)]
    return Some(sandbox().join("data"));
    #[cfg(all(not(test), target_os = "macos"))]
    return home().map(|home| home.join("Library/Application Support/Nimbra"));
    #[cfg(all(not(test), target_os = "windows"))]
    return std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Nimbra"));
    #[cfg(all(not(test), not(any(target_os = "macos", target_os = "windows"))))]
    return xdg("XDG_DATA_HOME", ".local/share");
}

/// The folder for what can be downloaded again (updates, pictures).
pub fn cache() -> Option<PathBuf> {
    cache_in(portable().as_deref())
}

fn cache_in(portable: Option<&Path>) -> Option<PathBuf> {
    if let Some(root) = portable {
        return Some(root.join("Cache"));
    }
    #[cfg(test)]
    return Some(sandbox().join("cache"));
    #[cfg(all(not(test), target_os = "macos"))]
    return home().map(|home| home.join("Library/Caches/Nimbra"));
    #[cfg(all(not(test), target_os = "windows"))]
    return std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Nimbra/Cache"));
    #[cfg(all(not(test), not(any(target_os = "macos", target_os = "windows"))))]
    return xdg("XDG_CACHE_HOME", ".cache");
}

/// The folder for the debug log (`logging::keep_in_file`): Logs on a Mac, the cache
/// folder elsewhere.
pub fn logs() -> Option<PathBuf> {
    logs_in(portable().as_deref())
}

fn logs_in(portable: Option<&Path>) -> Option<PathBuf> {
    if let Some(root) = portable {
        return Some(root.join("Logs"));
    }
    #[cfg(all(not(test), target_os = "macos"))]
    return home().map(|home| home.join("Library/Logs/Nimbra"));
    #[cfg(any(test, not(target_os = "macos")))]
    return cache_in(None);
}

/// A file of the app's own, in `data()`.
pub fn data_file(name: &str) -> Option<PathBuf> {
    data().map(|dir| dir.join(name))
}

/// Writes `bytes` to `path` whole or not at all: into `<path>.partial`, then renamed over
/// it, its folder made first. Blocking: call it off the main thread.
pub fn write_whole(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    // One write at a time: two at once into the same `.partial` would mix.
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = WRITING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    path.parent().map_or(Ok(()), std::fs::create_dir_all)?;
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

/// Where saved attachments go: the user's Downloads folder.
pub fn downloads() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let home = home();
    home.map(|home| home.join("Downloads"))
}

/// Tells the engine the same folders, off a Mac (on a Mac it already uses them) or when
/// portable, and to remember Gmail's slow-downs there over a relaunch.
pub fn install() {
    nimbra_core::quota::keep_slow_downs();
    let root = portable();
    #[cfg(not(target_os = "macos"))]
    let tell = true;
    #[cfg(target_os = "macos")]
    let tell = root.is_some();
    if tell
        && let (Some(data), Some(cache)) = (data_in(root.as_deref()), cache_in(root.as_deref()))
        && let Err(error) = nimbra_core::paths::set(&data, &cache)
    {
        eprintln!("nimbra: {error:#}");
    }
}

#[cfg(not(target_os = "windows"))]
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(all(not(test), not(any(target_os = "macos", target_os = "windows"))))]
fn xdg(variable: &str, fallback: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .or_else(|| home().map(|home| home.join(fallback)))
        .map(|dir| dir.join("nimbra"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_is_written_whole_in_its_new_folder_and_written_over_again() {
        let path = super::data_file("written-whole/one.json").expect("the tests' data folder");
        super::write_whole(&path, b"first").expect("written");
        super::write_whole(&path, b"second").expect("written over");
        assert_eq!(std::fs::read(&path).expect("read back"), b"second");
        assert!(
            !path.with_extension("json.partial").exists(),
            "nothing left half written"
        );
    }

    #[test]
    fn a_portable_copy_keeps_data_cache_and_logs_beside_the_program() {
        let root = std::env::temp_dir().join(format!("nimbra-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("the portable folder");
        let exe = root.join("nimbra.exe");
        assert!(
            super::portable_root_for(&exe).is_none(),
            "no marker, not portable"
        );
        std::fs::write(root.join(super::PORTABLE_MARKER), b"").expect("the marker");
        assert_eq!(
            super::portable_root_for(&exe),
            Some(root.clone()),
            "the marker makes it portable"
        );
        assert_eq!(super::data_in(Some(&root)), Some(root.join("Data")));
        assert_eq!(super::cache_in(Some(&root)), Some(root.join("Cache")));
        assert_eq!(super::logs_in(Some(&root)), Some(root.join("Logs")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
