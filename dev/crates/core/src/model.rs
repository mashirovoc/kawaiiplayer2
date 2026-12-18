use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    /// 表示用 (複数アーティストは ", " 連結)
    pub artist: String,
    pub artist_ids: Vec<i64>,
    pub album: String,
    pub album_id: Option<i64>,
    pub track_no: u32,
    pub disc_no: u32,
    pub duration_ms: u64,
    pub added_at: i64,
    pub favorite: bool,
    pub missing: bool,
    pub kind: MediaKind,
    /// ライブラリ外のファイルなど、アルバムを持たない曲のアートワーク
    pub artwork: Option<PathBuf>,
    /// 検索用の小文字連結 (タイトル・アーティスト・アルバム・ファイル名)
    pub search_key: String,
}

impl Track {
    pub fn build_search_key(title: &str, artist: &str, album: &str, path: &std::path::Path) -> String {
        let file = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        format!("{}\n{}\n{}\n{}", title, artist, album, file).to_lowercase()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Album {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub artwork: Option<PathBuf>,
    pub added_at: i64,
    pub track_ids: Vec<i64>,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Artist {
    pub id: i64,
    pub name: String,
    pub sort_name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub id: i64,
    pub path: PathBuf,
    pub enabled: bool,
    pub last_scanned_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub position: i64,
    pub track_ids: Vec<i64>,
}

pub fn format_duration(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MediaKind {
    #[default]
    Audio,
    Video,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MediaKind::Audio => "audio",
            MediaKind::Video => "video",
        }
    }
    pub fn parse(s: &str) -> Self {
        if s == "video" { MediaKind::Video } else { MediaKind::Audio }
    }
}
