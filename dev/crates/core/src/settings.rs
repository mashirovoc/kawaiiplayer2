use crate::{paths, theme::{Accent, ThemeMode}};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub theme_mode: ThemeMode,
    pub accent: Accent,
    /// themes ディレクトリ内のカスタムテーマのファイル名 (例: "sakura.json")
    pub custom_theme_file: Option<String>,
    pub volume: u8,
    pub muted: bool,
    pub repeat: String,
    pub scan_on_startup: bool,
    pub watch_changes: bool,
    /// 音量を最大 200% まで上げられるようにする
    pub volume_boost: bool,
    /// "auto" (Windows の表示言語に合わせる) または言語コード (en ja zh ko de fr it es)
    pub language: String,
    pub iptv_sources: Vec<IptvSource>,
    /// 最後に開いた取得元の URL
    pub iptv_current: String,
    pub discord_enabled: bool,
    pub discord_client_id: String,
    pub discord_hide_paused: bool,
    pub discord_hide_video: bool,
    pub discord_hide_filename: bool,
    pub audio: crate::audio::AudioSettings,
    /// 列の表示 (ライブラリ)
    pub col_artist: bool,
    pub col_album: bool,
    pub col_duration: bool,
    pub col_added: bool,
    pub col_favorite: bool,
    /// 初回起動でミュージックフォルダを追加済みか
    pub initial_folder_added: bool,
    /// 「ビデオ」フォルダを初期登録済みか (ミュージックとは別に管理)
    pub initial_video_folder_added: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme_mode: ThemeMode::System,
            accent: Accent::Sky,
            custom_theme_file: None,
            volume: 70,
            muted: false,
            repeat: "off".into(),
            scan_on_startup: true,
            watch_changes: true,
            volume_boost: false,
            language: "auto".into(),
            iptv_sources: vec![],
            iptv_current: String::new(),
            discord_enabled: false,
            discord_client_id: String::new(),
            discord_hide_paused: false,
            discord_hide_video: false,
            discord_hide_filename: false,
            audio: Default::default(),
            col_artist: true,
            col_album: true,
            col_duration: true,
            col_added: true,
            col_favorite: true,
            initial_folder_added: false,
            initial_video_folder_added: false,
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let s: Settings = std::fs::read_to_string(paths::config_file())
            .ok()
            .and_then(|s| toml::from_str(&s).map_err(|e| tracing::warn!("config.toml の読み込みに失敗: {e}")).ok())
            .unwrap_or_default();
        s
    }

    pub fn save(&self) {
        let path = paths::config_file();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match toml::to_string_pretty(self) {
            Ok(s) => {
                // 書き込み途中で壊れないよう一時ファイル経由
                let tmp = path.with_extension("toml.tmp");
                if std::fs::write(&tmp, s).is_ok() {
                    let _ = std::fs::rename(&tmp, &path);
                }
            }
            Err(e) => tracing::warn!("設定の保存に失敗: {e}"),
        }
    }
}

/// IPTV のチャンネル一覧の取得元 (M3U の URL またはファイル)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IptvSource {
    pub name: String,
    pub url: String,
}

