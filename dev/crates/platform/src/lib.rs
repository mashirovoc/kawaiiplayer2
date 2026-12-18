//! Windows 固有の機能: 多重起動の防止、
//! メディアキー/SMTC、Discord アクティビティ。
pub mod discord;
#[cfg(windows)]
pub mod filetypes;
pub mod instance;
pub mod smtc;
pub mod winutil;

/// OS 側 (メディアキー・SMTC) から本体への要求
#[derive(Debug, Clone, PartialEq)]
pub enum PlatformEvent {
    Toggle,
    Play,
    Pause,
    Next,
    Prev,
    Stop,
    /// 絶対位置へシーク (秒)
    SeekTo(f64),
    /// 相対シーク (秒, 負なら戻る)
    SeekBy(f64),
    ShowWindow,
    Quit,
}
