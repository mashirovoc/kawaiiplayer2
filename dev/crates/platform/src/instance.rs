//! 多重起動の防止。2 回目の起動は、渡されたファイルを 1 回目へ伝えて終了する。
//! 受け渡しは `%LOCALAPPDATA%\mplayer\ipc\open-<pid>.txt` (1 行 1 パス) で行い、1 回目が定期的に拾う。
use std::path::PathBuf;

pub enum Role {
    /// 最初のインスタンス。ガードは終了まで保持すること
    Primary(Guard),
    /// すでに起動済みのインスタンスへ引き渡した
    Secondary,
}

pub struct Guard(#[allow(dead_code)] isize);

fn ipc_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("mplayer").join("ipc")
}

#[cfg(windows)]
pub fn acquire(files: &[PathBuf]) -> Role {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Local\\kawaiiplayer2-single-instance".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        match CreateMutexW(None, true, PCWSTR(name.as_ptr())) {
            Ok(h) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    forward(files);
                    Role::Secondary
                } else {
                    Role::Primary(Guard(h.0 as isize))
                }
            }
            // ミューテックスを作れない場合は多重起動の防止を諦めて起動する
            Err(_) => Role::Primary(Guard(0)),
        }
    }
}

#[cfg(not(windows))]
pub fn acquire(_files: &[PathBuf]) -> Role {
    Role::Primary(Guard(0))
}

fn forward(files: &[PathBuf]) {
    if !files.is_empty() {
        let dir = ipc_dir();
        let _ = std::fs::create_dir_all(&dir);
        let text = files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
        let tmp = dir.join(format!("open-{}.tmp", std::process::id()));
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(format!("open-{}.txt", std::process::id())));
        }
    }
    // 既存のウィンドウを前面へ
    crate::winutil::show_main();
}

/// 2 回目の起動から渡されたファイルを取り出す
pub fn take_open_requests() -> Vec<PathBuf> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(ipc_dir()) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map(|x| x == "txt").unwrap_or(false) {
            if let Ok(t) = std::fs::read_to_string(&p) {
                out.extend(t.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from));
            }
            let _ = std::fs::remove_file(&p);
        }
    }
    out
}
