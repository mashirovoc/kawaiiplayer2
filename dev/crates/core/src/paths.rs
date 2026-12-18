use std::path::PathBuf;

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// `%APPDATA%\mplayer`
pub fn config_dir() -> PathBuf {
    env_dir("APPDATA").join("mplayer")
}
/// `%LOCALAPPDATA%\mplayer`
pub fn data_dir() -> PathBuf {
    env_dir("LOCALAPPDATA").join("mplayer")
}
pub fn config_file() -> PathBuf {
    config_dir().join("config.toml")
}
pub fn themes_dir() -> PathBuf {
    config_dir().join("themes")
}
pub fn db_file() -> PathBuf {
    data_dir().join("library.db")
}
pub fn cache_dir() -> PathBuf {
    data_dir().join("cache")
}
pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

/// Known Folder API で既知のフォルダを取得する。
#[cfg(windows)]
fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// `FOLDERID_Music` (「ミュージック」フォルダ)
#[cfg(windows)]
pub fn music_folder() -> Option<PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Music)
}

/// `FOLDERID_Videos` (「ビデオ」フォルダ)
#[cfg(windows)]
pub fn videos_folder() -> Option<PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Videos)
}

#[cfg(not(windows))]
pub fn music_folder() -> Option<PathBuf> {
    None
}
#[cfg(not(windows))]
pub fn videos_folder() -> Option<PathBuf> {
    None
}
