//! 「既定のアプリ」への登録 (ユーザー単位、HKCU のみ・管理者権限は不要)。
//!
//! Windows 10/11 は、アプリが既定のアプリを勝手に切り替えることを禁じている。
//! できるのは「候補として登録する」ところまでで、最後は利用者が「設定 → 既定のアプリ」で選ぶ。
use std::io;
use std::path::Path;
use winreg::enums::*;
use winreg::RegKey;

const APP_KEY: &str = r"Software\kawaiiplayer2";
const AUDIO_PROGID: &str = "kawaiiplayer2.Audio";
const VIDEO_PROGID: &str = "kawaiiplayer2.Video";
pub const REGISTERED_NAME: &str = "kawaiiplayer2";

fn progid(hkcu: &RegKey, id: &str, desc: &str, exe: &Path) -> io::Result<()> {
    let (k, _) = hkcu.create_subkey(format!(r"Software\Classes\{id}"))?;
    k.set_value("", &desc)?;
    let (icon, _) = k.create_subkey("DefaultIcon")?;
    icon.set_value("", &format!("\"{}\",0", exe.display()))?;
    let (cmd, _) = k.create_subkey(r"shell\open\command")?;
    cmd.set_value("", &format!("\"{}\" \"%1\"", exe.display()))?;
    Ok(())
}

/// 拡張子ごとの登録と、「既定のアプリ」の一覧に出すための Capabilities を書く。
pub fn register(exe: &Path, audio: &[&str], video: &[&str], audio_desc: &str, video_desc: &str, app_desc: &str) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    progid(&hkcu, AUDIO_PROGID, audio_desc, exe)?;
    progid(&hkcu, VIDEO_PROGID, video_desc, exe)?;

    let (cap, _) = hkcu.create_subkey(format!(r"{APP_KEY}\Capabilities"))?;
    cap.set_value("ApplicationName", &REGISTERED_NAME)?;
    cap.set_value("ApplicationDescription", &app_desc)?;
    let (assoc, _) = cap.create_subkey("FileAssociations")?;
    for (exts, id) in [(audio, AUDIO_PROGID), (video, VIDEO_PROGID)] {
        for e in exts {
            let dot = format!(".{e}");
            assoc.set_value(&dot, &id)?;
            // 「プログラムから開く」の候補にも出す
            let (ow, _) = hkcu.create_subkey(format!(r"Software\Classes\{dot}\OpenWithProgids"))?;
            ow.set_raw_value(id, &winreg::RegValue { bytes: vec![], vtype: REG_NONE })?;
        }
    }
    let (reg, _) = hkcu.create_subkey(r"Software\RegisteredApplications")?;
    reg.set_value(REGISTERED_NAME, &format!(r"{APP_KEY}\Capabilities"))?;
    notify_changed();
    Ok(())
}

pub fn unregister(audio: &[&str], video: &[&str]) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for e in audio.iter().chain(video.iter()) {
        if let Ok(k) = hkcu.open_subkey_with_flags(format!(r"Software\Classes\.{e}\OpenWithProgids"), KEY_SET_VALUE) {
            let _ = k.delete_value(AUDIO_PROGID);
            let _ = k.delete_value(VIDEO_PROGID);
        }
    }
    let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\{AUDIO_PROGID}"));
    let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\{VIDEO_PROGID}"));
    let _ = hkcu.delete_subkey_all(APP_KEY);
    if let Ok(k) = hkcu.open_subkey_with_flags(r"Software\RegisteredApplications", KEY_SET_VALUE) {
        let _ = k.delete_value(REGISTERED_NAME);
    }
    notify_changed();
}

pub fn is_registered() -> bool {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey(format!(r"{APP_KEY}\Capabilities")).is_ok()
}

fn notify_changed() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// 「設定 → 既定のアプリ」の、このアプリのページを開く。
pub fn open_default_apps_settings() {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", &format!("ms-settings:defaultapps?registeredAppUser={REGISTERED_NAME}")])
        .creation_flags(0x0800_0000)
        .spawn();
}
