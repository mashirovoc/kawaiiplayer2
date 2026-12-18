//! 再生中のスリープ・画面消灯の抑止。
//! `SetThreadExecutionState` は呼び出したスレッドに紐づくので、必ず同じスレッド (UI) から呼ぶこと。

#[cfg(windows)]
pub fn keep_awake(on: bool) {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
    unsafe {
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
}

#[cfg(not(windows))]
pub fn keep_awake(_on: bool) {}
