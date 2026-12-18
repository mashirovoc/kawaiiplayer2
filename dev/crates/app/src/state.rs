//! アプリ全体の状態と、UI に依存しないロジック。
use gpui_kit::component::input::InputState;
use kp_core::i18n::tr;
use gpui_kit::*;
use kp_core::model::{Playlist, Track};
use kp_core::queue::{Queue, Repeat};
use kp_core::settings::Settings;
use kp_core::theme::{self, Accent, CustomTheme, Palette, ThemeMode};
use kp_library::{Db, ScanProgress, Snapshot};
use kp_player::{Cmd, EndReason, Event, Player};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Library,
    Albums,
    AlbumDetail(i64),
    Artists,
    ArtistDetail(i64),
    Queue,
    Favorites,
    Playlist(i64),
    Settings,
    /// 動画の再生画面
    Video,
    /// IPTV のチャンネル一覧
    Channels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Default,
    Title,
    Artist,
    Album,
    Duration,
    Added,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlbumSort {
    Name,
    Artist,
    Year,
    Added,
}

/// 一覧の種類 (ダブルクリック時の動作や右クリックメニューの内容が変わる)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowCtx {
    Library,
    Queue,
    Playlist(i64),
    Other,
}

#[derive(Clone)]
pub struct DragTracks {
    pub ids: Vec<i64>,
    pub label: SharedString,
}

pub struct DragPreview(pub SharedString);

pub struct ContextMenu {
    pub pos: Point<Pixels>,
    pub ids: Vec<i64>,
    pub ctx: RowCtx,
    pub playlist_sub: bool,
    /// サイドバーのプレイリスト項目から開いたメニュー
    pub sidebar: bool,
}

pub enum Modal {
    NewPlaylist { input: Entity<InputState>, add: Vec<i64> },
    RenamePlaylist { id: i64, input: Entity<InputState> },
    DeletePlaylist { id: i64 },
    DuplicateAdd { playlist: i64, ids: Vec<i64> },
    OpenUrl { input: Entity<InputState> },
    AddIptvSource { input: Entity<InputState> },
    ResetIptv,
}

pub enum UiMsg {
    Snapshot(Box<Snapshot>),
    Scan(ScanProgress),
    ScanDone,
    /// 監視中のフォルダに変更があった (デバウンス済み)
    FsChanged,
    /// URL の中身を調べた結果 (URL, チャンネル一覧か)
    UrlKind(String, bool),
    /// IPTV の一覧を取得した (取得元の URL, 結果)
    Iptv(String, Result<Vec<kp_core::iptv::Channel>, String>),
    /// チャンネルのロゴを保存した (ロゴの URL)
    Logo(String),
    /// シークバーのプレビュー画像 (動画 id, 番号) ができた
    SeekThumb(i64, usize),
    /// ドロップされたファイルのタグを読み終えた
    External(Vec<Track>),
    /// 動画のサムネイルができた (または既にあった)
    Thumb(i64),
    ThumbsDone,
    Toast(String),
    Queue { ids: Vec<i64>, current: Option<usize>, original: Option<Vec<i64>>, position_ms: u64 },
}

pub type Job = Box<dyn FnOnce(&Db) + Send>;

pub struct ScanState {
    pub cancel: Arc<AtomicBool>,
    pub progress: ScanProgress,
}

pub struct AppView {
    pub settings: Settings,
    pub palette: Palette,
    pub dark: bool,
    pub custom_theme: Option<CustomTheme>,
    pub theme_error: Option<String>,
    pub theme_input: Entity<gpui_kit::component::input::TextareaState>,
    pub theme_file_mtime: Option<std::time::SystemTime>,

    pub db_path: PathBuf,
    pub db_tx: Sender<Job>,
    pub ui_tx: Sender<UiMsg>,
    pub ui_rx: Receiver<UiMsg>,
    pub snap: Snapshot,
    pub scan: Option<ScanState>,
    pub pending_scan_new: bool,
    pub dev_autoplay: bool,
    pub dev_mini_done: bool,
    pub dev_iptv_done: bool,
    pub dev_channel_done: bool,
    pub dev_goto_done: bool,
    pub dev_url_done: bool,
    pub dev_panel_done: bool,
    pub detail_open: bool,
    pub lang_open: bool,
    /// ページ移動のたびに増やし、アニメーションをやり直す目印にする
    pub page_epoch: u64,
    pub channels: Vec<kp_core::iptv::Channel>,
    /// 検索・カテゴリで絞り込んだ後の `channels` の添字
    pub channel_rows: Vec<usize>,
    pub groups: Vec<(String, usize)>,
    pub iptv_group: Option<String>,
    pub iptv_loading: bool,
    pub iptv_auto_tried: bool,
    pub iptv_error: Option<String>,
    pub logos: std::collections::HashSet<String>,
    pub logo_pending: std::collections::HashSet<String>,
    pub logo_active: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// 配信 URL → (Referer, User-Agent)。再生の直前に mpv へ渡す
    pub stream_headers: std::collections::HashMap<String, (String, String)>,
    pub seek_thumb_cancel: Arc<AtomicBool>,
    pub seek_ready: std::collections::HashSet<usize>,
    /// シークバーにマウスを乗せている位置 (0..1)
    pub seek_hover: Option<f32>,
    pub url_counter: u32,
    pub video_panel: Option<PanelTab>,
    pub vadj: kp_core::videoadj::VideoAdjust,
    /// 再生中の映像が HDR (PQ / HLG) か、HDR を SDR に変換するか
    pub hdr: bool,
    pub hdr_tonemap: bool,
    pub hdr_checked: bool,
    pub sub_delay: f64,
    /// 字幕サイズ (%)
    pub sub_scale: f64,
    pub sub_font: String,
    pub sub_codepage: String,
    pub audio_delay: f64,
    pub ab: (Option<f64>, Option<f64>),
    pub chapters: Vec<kp_player::Chapter>,
    pub info: Vec<(String, String)>,
    pub last_info_poll: Instant,
    pub vid_drag: Option<VideoSlider>,
    pub vslider_bounds: std::collections::HashMap<VideoSlider, Rc<Cell<Bounds<Pixels>>>>,
    pub mini: Option<AnyWindowHandle>,
    pub mini_pending: bool,
    pub mini_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub platform_ready: bool,
    pub platform_init_at: Instant,
    pub platform_tx: std::sync::mpsc::Sender<kp_platform::PlatformEvent>,
    pub platform_rx: std::sync::mpsc::Receiver<kp_platform::PlatformEvent>,
    pub smtc: Option<kp_platform::smtc::Smtc>,
    pub discord: kp_platform::discord::Discord,
    pub platform_key: (Option<i64>, bool, bool, u64, u64, bool),
    pub seek_epoch: u64,
    pub last_ipc_poll: Instant,
    pub pending_toast: Option<String>,
    pub video: Option<kp_player::video::VideoPlayer>,
    pub video_active: bool,
    pub video_image: Option<Arc<RenderImage>>,
    pub video_seq: u64,
    pub video_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub tracks: Vec<kp_player::TrackInfo>,
    pub video_menu: Option<VideoMenu>,
    pub fullscreen: bool,
    pub exit_fullscreen_pending: bool,
    pub last_mouse_move: Instant,
    pub video_hover: bool,
    pub controls_hover: bool,
    pub menu_hover: bool,
    pub left_video_at: Instant,
    /// シーク直後は、古い位置の通知で表示が戻らないよう一時的に無視する (目標位置, 時刻)
    pub seek_pending: Option<(f64, Instant)>,
    pub aspect: String,
    pub fit: kp_player::Fit,
    pub keep_awake: bool,
    pub lib_tab: LibTab,
    pub video_grid: bool,
    pub thumbs: std::collections::HashSet<i64>,
    pub thumb_job: bool,
    pub device_open: bool,
    pub devices: Vec<(String, String)>,
    pub last_device_poll: Instant,
    pub sound_drag: Option<SoundSlider>,
    pub slider_bounds: std::collections::HashMap<SoundSlider, Rc<Cell<Bounds<Pixels>>>>,
    pub preset_input: Entity<InputState>,
    pub settings_tab: SettingsTab,
    pub watcher: Option<notify::RecommendedWatcher>,
    pub watched: Vec<PathBuf>,

    pub players: Vec<Player>,
    pub active: usize,
    pub fade: Option<crate::transport::Fade>,
    pub preload: Option<i64>,
    pub spare_duration: Option<f64>,
    pub now_track: Option<Track>,
    pub auto_transition: bool,
    pub player_error: Option<String>,
    pub queue: Queue,
    pub playing: bool,
    pub loaded: bool,
    pub position: f64,
    pub duration: f64,
    pub speed: f64,
    pub error_streak: usize,
    pub last_pos_save: Instant,

    pub history: Vec<Page>,
    pub hist_idx: usize,
    pub search: Entity<InputState>,
    pub query: String,
    pub folder_input: Entity<InputState>,

    pub rows: Vec<i64>,
    pub row_ctx: RowCtx,
    pub album_rows: Vec<i64>,
    pub artist_rows: Vec<i64>,
    pub artist_counts: std::collections::HashMap<i64, (usize, usize)>,
    pub sort: (SortKey, bool),
    pub album_sort: AlbumSort,
    pub selection: HashSet<i64>,
    pub anchor: Option<usize>,
    pub cursor: Option<usize>,

    pub list_scroll: UniformListScrollHandle,
    pub focus: FocusHandle,
    pub menu: Option<ContextMenu>,
    pub modal: Option<Modal>,
    pub toast: Option<(String, Instant)>,

    pub seek_drag: Option<f32>,
    pub vol_drag: bool,
    pub seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub vol_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub last_tick: Instant,
}

impl AppView {
    pub fn page(&self) -> Page {
        self.history[self.hist_idx]
    }

    pub fn is_dark_system(window: &Window) -> bool {
        matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark)
    }

    pub fn recompute_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dark = match self.settings.theme_mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => Self::is_dark_system(window),
        };
        self.palette = theme::resolve(self.dark, &self.settings.accent, self.custom_theme.as_ref());
        crate::theme_bridge::apply(&self.palette, self.dark, window, cx);
        cx.notify();
    }

    pub fn save_settings(&self) {
        let s = self.settings.clone();
        std::thread::spawn(move || s.save());
    }

    // ---------- DB ----------

    pub fn db(&self, f: impl FnOnce(&Db) + Send + 'static) {
        let _ = self.db_tx.send(Box::new(f));
    }

    pub fn reload_snapshot(&self) {
        let tx = self.ui_tx.clone();
        self.db(move |db| match db.load_snapshot() {
            Ok(s) => {
                let _ = tx.send(UiMsg::Snapshot(Box::new(s)));
            }
            Err(e) => {
                let _ = tx.send(UiMsg::Toast(kp_core::tf!("ライブラリの読み込みに失敗: {}", e)));
            }
        });
    }

    pub fn toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some((msg.into(), Instant::now()));
        cx.notify();
    }

    // ---------- スキャン ----------

    pub fn start_scan(&mut self, folders: Vec<(i64, PathBuf)>, cx: &mut Context<Self>) {
        if folders.is_empty() || self.scan.is_some() {
            if self.scan.is_some() {
                self.toast(tr("スキャン中です"), cx);
            }
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.scan = Some(ScanState { cancel: cancel.clone(), progress: ScanProgress::default() });
        let (path, tx) = (self.db_path.clone(), self.ui_tx.clone());
        std::thread::spawn(move || {
            match Db::open(&path) {
                Ok(db) => {
                    for (id, p) in folders {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let txp = tx.clone();
                        if let Err(e) = kp_library::scan_folder(&db, id, &p, &cancel, &mut |pr| {
                            let _ = txp.send(UiMsg::Scan(pr.clone()));
                        }) {
                            let _ = tx.send(UiMsg::Toast(kp_core::tf!("スキャンに失敗: {}", e)));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(UiMsg::Toast(kp_core::tf!("DBを開けません: {}", e)));
                }
            }
            let _ = tx.send(UiMsg::ScanDone);
        });
        cx.notify();
    }

    pub fn rescan_all(&mut self, cx: &mut Context<Self>) {
        let f = self.snap.folders.iter().filter(|f| f.enabled).map(|f| (f.id, f.path.clone())).collect();
        self.start_scan(f, cx);
    }

    pub fn add_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !path.is_dir() {
            self.toast(kp_core::tf!("フォルダが見つかりません: {}", path.display()), cx);
            return;
        }
        let tx = self.ui_tx.clone();
        self.db(move |db| match db.add_folder(&path) {
            Ok(_) => {
                let _ = tx.send(UiMsg::Toast(tr("フォルダを追加しました").into()));
            }
            Err(e) => {
                let _ = tx.send(UiMsg::Toast(kp_core::tf!("追加に失敗: {}", e)));
            }
        });
        // 追加の反映 → スナップショット再読込 → その後スキャン (pump で処理)
        self.reload_snapshot();
        self.pending_scan_new = true;
    }

    // ---------- ナビゲーション ----------

    pub fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page() == page {
            return;
        }
        self.history.truncate(self.hist_idx + 1);
        self.history.push(page);
        self.hist_idx = self.history.len() - 1;
        self.on_page_changed(cx);
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        if self.hist_idx > 0 {
            self.hist_idx -= 1;
            self.on_page_changed(cx);
        }
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) {
        if self.hist_idx + 1 < self.history.len() {
            self.hist_idx += 1;
            self.on_page_changed(cx);
        }
    }

    fn on_page_changed(&mut self, cx: &mut Context<Self>) {
        self.page_epoch += 1;
        self.selection.clear();
        self.anchor = None;
        self.cursor = None;
        self.menu = None;
        self.sort = (SortKey::Default, true);
        self.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.refresh_rows();
        cx.notify();
    }

    // ---------- 一覧の行 ----------

    pub fn track_by_id(&self, id: i64) -> Option<Track> {
        self.snap.track(id).cloned().or_else(|| self.queue.items().iter().find(|t| t.id == id).cloned())
    }

    pub fn refresh_rows(&mut self) {
        let q = self.query.clone();
        let filter = |ids: Vec<i64>, snap: &Snapshot| -> Vec<i64> {
            if q.trim().is_empty() {
                return ids;
            }
            let words: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
            ids.into_iter().filter(|id| snap.track(*id).map(|t| words.iter().all(|w| t.search_key.contains(w))).unwrap_or(false)).collect()
        };
        let (mut rows, ctx) = match self.page() {
            Page::Library => {
                use kp_core::model::MediaKind;
                let tab = self.lib_tab;
                let hits = kp_library::search(&self.snap.tracks, &q);
                let ids = hits
                    .into_iter()
                    .filter(|&i| match tab {
                        LibTab::All => true,
                        LibTab::Music => self.snap.tracks[i].kind == MediaKind::Audio,
                        LibTab::Video => self.snap.tracks[i].kind == MediaKind::Video,
                    })
                    .map(|i| self.snap.tracks[i].id)
                    .collect();
                (ids, RowCtx::Library)
            }
            Page::Favorites => {
                let mut v: Vec<i64> = self.snap.tracks.iter().filter(|t| t.favorite).map(|t| t.id).collect();
                let fav = &self.snap.favorite_at;
                v.sort_by_key(|id| std::cmp::Reverse(fav.get(id).copied().unwrap_or(0)));
                (filter(v, &self.snap), RowCtx::Other)
            }
            Page::AlbumDetail(id) => (filter(self.snap.album(id).map(|a| a.track_ids.clone()).unwrap_or_default(), &self.snap), RowCtx::Other),
            Page::ArtistDetail(id) => {
                let mut tr = self.snap.artist_tracks(id);
                tr.sort_by(|a, b| (a.album.to_lowercase(), a.disc_no, a.track_no).cmp(&(b.album.to_lowercase(), b.disc_no, b.track_no)));
                (filter(tr.into_iter().map(|t| t.id).collect(), &self.snap), RowCtx::Other)
            }
            Page::Playlist(id) => {
                let ids = self.snap.playlists.iter().find(|p| p.id == id).map(|p| p.track_ids.clone()).unwrap_or_default();
                (filter(ids, &self.snap), RowCtx::Playlist(id))
            }
            Page::Queue => (self.queue.items().iter().map(|t| t.id).collect(), RowCtx::Queue),
            Page::Channels => {
                self.refresh_channel_rows();
                (vec![], RowCtx::Other)
            }
            _ => (vec![], RowCtx::Other),
        };
        if self.sort.0 != SortKey::Default && matches!(self.page(), Page::Library | Page::Favorites) {
            let (key, asc) = self.sort;
            let snap = &self.snap;
            let fav_page = self.page() == Page::Favorites;
            rows.sort_by_cached_key(|id| {
                let t = snap.track(*id);
                match (key, t) {
                    (_, None) => (String::new(), 0i64),
                    (SortKey::Title, Some(t)) => (t.title.to_lowercase(), 0),
                    (SortKey::Artist, Some(t)) => (t.artist.to_lowercase(), 0),
                    (SortKey::Album, Some(t)) => (t.album.to_lowercase(), t.disc_no as i64 * 1000 + t.track_no as i64),
                    (SortKey::Duration, Some(t)) => (String::new(), t.duration_ms as i64),
                    (SortKey::Added, Some(t)) => (String::new(), if fav_page { snap.favorite_at.get(id).copied().unwrap_or(t.added_at) } else { t.added_at }),
                    (SortKey::Default, Some(_)) => (String::new(), 0),
                }
            });
            if !asc {
                rows.reverse();
            }
        }
        self.refresh_album_artist_rows();
        self.rows = rows;
        self.row_ctx = ctx;
        self.selection.retain(|id| self.rows.contains(id));
    }

    fn refresh_album_artist_rows(&mut self) {
        let q = self.query.trim().to_lowercase();
        let hit = |s: &str| q.is_empty() || q.split_whitespace().all(|w| s.to_lowercase().contains(w));
        let mut albums: Vec<&kp_core::model::Album> = self.snap.albums.iter().filter(|a| hit(&format!("{} {}", a.title, a.artist))).collect();
        match self.album_sort {
            AlbumSort::Name => albums.sort_by_key(|a| a.title.to_lowercase()),
            AlbumSort::Artist => albums.sort_by_key(|a| (a.artist.to_lowercase(), a.title.to_lowercase())),
            AlbumSort::Year => albums.sort_by_key(|a| (std::cmp::Reverse(a.year.unwrap_or(0)), a.title.to_lowercase())),
            AlbumSort::Added => albums.sort_by_key(|a| std::cmp::Reverse(a.added_at)),
        }
        self.album_rows = albums.into_iter().map(|a| a.id).collect();
        self.artist_rows = self.snap.artists.iter().filter(|a| hit(&a.name)).map(|a| a.id).collect();
    }

    pub fn set_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        self.sort = if self.sort.0 == key { (key, !self.sort.1) } else { (key, true) };
        self.refresh_rows();
        cx.notify();
    }

    // ---------- 再生 ----------


    /// 一覧をキューに入れ、`start` 番目から再生する。
    pub fn play_list(&mut self, tracks: Vec<Track>, start: usize, cx: &mut Context<Self>) {
        if tracks.is_empty() {
            return;
        }
        self.queue.set(tracks, start);
        self.error_streak = 0;
        self.start_current(false, 0.0, cx);
        self.refresh_rows_if_queue();
    }

    pub fn play_rows_from(&mut self, index: usize, cx: &mut Context<Self>) {
        let tracks: Vec<Track> = self.rows.iter().filter_map(|id| self.track_by_id(*id)).collect();
        // 行 → tracks の添字 (欠落した id があればずれるので id で探す)
        let id = self.rows.get(index).copied();
        let start = id.and_then(|id| tracks.iter().position(|t| t.id == id)).unwrap_or(0);
        if self.row_ctx == RowCtx::Queue {
            // キュー内のジャンプはキューを作り直さない
            if self.queue.jump(index).is_some() {
                self.error_streak = 0;
                self.start_current(false, 0.0, cx);
            }
            return;
        }
        self.play_list(tracks, start, cx);
    }



    fn refresh_rows_if_queue(&mut self) {
        if self.page() == Page::Queue {
            self.refresh_rows();
        }
    }

    pub fn toggle_play(&mut self, cx: &mut Context<Self>) {
        if self.queue.current().is_none() {
            return;
        }
        if !self.loaded {
            let start = self.queue.current().map(|t| self.saved_position_hint(t.id)).unwrap_or(0.0);
            self.start_current(false, start, cx);
            return;
        }
        self.playing = !self.playing;
        self.send(Cmd::Pause(!self.playing));
        if !self.playing {
            self.save_position_now();
        }
        cx.notify();
    }

    fn saved_position_hint(&self, _id: i64) -> f64 {
        0.0
    }

    pub fn next(&mut self, cx: &mut Context<Self>) {
        if self.queue.next().is_some() {
            self.start_current(false, 0.0, cx);
        } else {
            self.stop_playback(cx);
        }
    }

    pub fn prev(&mut self, cx: &mut Context<Self>) {
        // 再生3秒以降なら曲の先頭へ戻る
        if self.position > 3.0 || self.queue.current_index().unwrap_or(0) == 0 && self.queue.repeat != Repeat::All {
            self.seek_to(0.0, cx);
            return;
        }
        if self.queue.prev().is_some() {
            self.start_current(false, 0.0, cx);
        }
    }

    pub fn stop_playback(&mut self, cx: &mut Context<Self>) {
        self.stop_all();
        self.now_track = None;
        self.playing = false;
        self.loaded = false;
        self.position = 0.0;
        self.persist_queue();
        cx.notify();
    }

    pub fn seek_to(&mut self, secs: f64, cx: &mut Context<Self>) {
        let secs = secs.clamp(0.0, self.duration.max(0.0));
        self.position = secs;
        self.seek_epoch += 1;
        if self.loaded {
            self.seek_pending = Some((secs, Instant::now()));
            self.send(Cmd::Seek(secs));
        }



        cx.notify();
    }

    pub fn seek_rel(&mut self, delta: f64, cx: &mut Context<Self>) {
        if self.loaded {
            let to = (self.position + delta).clamp(0.0, self.duration.max(0.0));
            self.seek_to(to, cx);
        }
    }

    pub fn set_volume(&mut self, v: u8, cx: &mut Context<Self>) {
        self.settings.volume = v.min(self.vol_max() as u8);
        if v > 0 {
            self.settings.muted = false;
            self.send(Cmd::Mute(false));
        }
        self.send(Cmd::Volume(self.settings.volume));
        self.save_settings();
        cx.notify();
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.settings.muted = !self.settings.muted;
        self.send(Cmd::Mute(self.settings.muted));
        self.save_settings();
        cx.notify();
    }

    pub fn change_speed(&mut self, up: bool, cx: &mut Context<Self>) {
        const STEPS: [f64; 10] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0];
        let cur = STEPS.iter().position(|s| (*s - self.speed).abs() < 0.01).unwrap_or(3);
        let n = if up { (cur + 1).min(STEPS.len() - 1) } else { cur.saturating_sub(1) };
        self.speed = STEPS[n];
        self.send(Cmd::Speed(self.speed));
        self.toast(kp_core::tf!("再生速度 {}x", self.speed), cx);
    }

    pub fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.queue.toggle_shuffle();
        self.persist_queue();
        self.refresh_rows_if_queue();
        cx.notify();
    }

    pub fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.queue.repeat = self.queue.repeat.cycle();
        self.settings.repeat = self.queue.repeat.to_str().into();
        self.save_settings();
        cx.notify();
    }

    pub fn on_error_skip(&mut self, cx: &mut Context<Self>) {
        self.error_streak += 1;
        // 配信 (URL) は、動かないものが多いので、続けて失敗したら 3 本で止める
        let is_stream = self.queue.current().map(|t| t.path.to_string_lossy().contains("://")).unwrap_or(false);
        if self.error_streak >= self.queue.len().max(1) || (is_stream && self.error_streak >= 3) {
            self.toast(tr("再生できませんでした。配信が停止しているか、地域などの制限があるかもしれません"), cx);
            self.stop_playback(cx);
            return;
        }
        if self.queue.next().is_some() {
            self.start_current(false, 0.0, cx);
        } else {
            self.stop_playback(cx);
        }
    }

    pub fn save_position_now(&mut self) {
        if let Some(t) = self.queue.current() {
            if t.id > 0 && self.loaded {
                let (id, ms) = (t.id, (self.position * 1000.0) as u64);
                self.snap.positions.insert(id, ms);
                self.db(move |db| {
                    let _ = db.save_position(id, ms);
                });
            }
        }
        self.last_pos_save = Instant::now();
    }

    pub fn persist_queue(&self) {
        let ids: Vec<i64> = self.queue.items().iter().filter(|t| t.id > 0).map(|t| t.id).collect();
        let cur = self.queue.current().filter(|t| t.id > 0).and_then(|c| ids.iter().position(|&i| i == c.id));
        let orig = self.queue.original_order().cloned();
        self.db(move |db| {
            let _ = db.save_queue(&ids, orig.as_deref(), cur);
        });
    }

    // ---------- 外部ファイルのドロップ ----------

    pub fn play_external(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut files = Vec::new();
        for p in paths {
            if p.is_dir() {
                for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                    if is_media(&e.path()) {
                        files.push(e.path());
                    }
                }
            } else if is_media(&p) || p.extension().is_none() {
                files.push(p);
            }
        }
        files.sort();
        if files.is_empty() {
            self.toast(tr("再生できるファイルがありません"), cx);
            return;
        }
        // タグとアートワークの読み取りは背景スレッドで行い、できたら再生を始める
        let tx = self.ui_tx.clone();
        let art_dir = kp_core::paths::cache_dir().join("art");
        std::thread::spawn(move || {
            let tracks: Vec<Track> = files
                .into_iter()
                .enumerate()
                .map(|(i, path)| {
                    let video = kp_library::is_video_path(&path);
                    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let pr = if video { Default::default() } else { kp_library::probe_file(&path, &art_dir) };
                    let title = if pr.title.is_empty() { stem } else { pr.title.clone() };
                    Track {
                        id: -(i as i64 + 1),
                        search_key: format!("{} {} {}", title, pr.artist, pr.album).to_lowercase(),
                        title,
                        path,
                        artist: pr.artist,
                        artist_ids: vec![],
                        album: pr.album,
                        album_id: None,
                        track_no: 0,
                        disc_no: 0,
                        duration_ms: pr.duration_ms,
                        added_at: 0,
                        favorite: false,
                        missing: false,
                        kind: if video { kp_core::model::MediaKind::Video } else { kp_core::model::MediaKind::Audio },
                        artwork: pr.artwork,
                    }
                })
                .collect();
            let _ = tx.send(UiMsg::External(tracks));
        });
    }

    // ---------- お気に入り・プレイリスト ----------

    pub fn toggle_favorite(&mut self, ids: &[i64], cx: &mut Context<Self>) {
        let ids: Vec<i64> = ids.iter().copied().filter(|i| *i > 0).collect();
        if ids.is_empty() {
            return;
        }
        let on = ids.iter().any(|id| self.snap.track(*id).map(|t| !t.favorite).unwrap_or(false));
        for id in &ids {
            self.snap.set_favorite(*id, on);
        }
        let ids2 = ids.clone();
        self.queue.refresh_with(|t| if ids2.contains(&t.id) { Some(Track { favorite: on, ..t.clone() }) } else { None });
        self.db(move |db| {
            for id in ids {
                let _ = db.set_favorite(id, on);
            }
        });
        self.refresh_rows();
        cx.notify();
    }

    pub fn playlist(&self, id: i64) -> Option<&Playlist> {
        self.snap.playlists.iter().find(|p| p.id == id)
    }

    pub fn open_new_playlist(&mut self, add: Vec<i64>, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("プレイリスト名")));
        input.update(cx, |i, cx| i.focus(window, cx));
        self.modal = Some(Modal::NewPlaylist { input, add });
        self.menu = None;
        cx.notify();
    }

    pub fn create_playlist(&mut self, name: String, add: Vec<i64>, cx: &mut Context<Self>) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let tx = self.ui_tx.clone();
        self.db(move |db| {
            if let Ok(id) = db.create_playlist(&name) {
                if !add.is_empty() {
                    let _ = db.set_playlist_items(id, &add);
                }
            }
            if let Ok(s) = db.load_snapshot() {
                let _ = tx.send(UiMsg::Snapshot(Box::new(s)));
            }
        });
        self.modal = None;
        cx.notify();
    }

    pub fn add_to_playlist(&mut self, pid: i64, ids: Vec<i64>, force: bool, cx: &mut Context<Self>) {
        let ids: Vec<i64> = ids.into_iter().filter(|i| *i > 0).collect();
        let Some(pl) = self.playlist(pid) else { return };
        let dup = ids.iter().any(|i| pl.track_ids.contains(i));
        if dup && !force {
            self.modal = Some(Modal::DuplicateAdd { playlist: pid, ids });
            self.menu = None;
            cx.notify();
            return;
        }
        let mut items = pl.track_ids.clone();
        items.extend(ids.iter().copied());
        let name = pl.name.clone();
        self.set_playlist_items(pid, items, cx);
        self.toast(kp_core::tf!("「{}」に{}曲追加しました", name, ids.len()), cx);
    }

    pub fn set_playlist_items(&mut self, pid: i64, items: Vec<i64>, cx: &mut Context<Self>) {
        if let Some(p) = self.snap.playlists.iter_mut().find(|p| p.id == pid) {
            p.track_ids = items.clone();
        }
        self.db(move |db| {
            let _ = db.set_playlist_items(pid, &items);
        });
        self.refresh_rows();
        cx.notify();
    }

    pub fn delete_playlist(&mut self, pid: i64, cx: &mut Context<Self>) {
        self.snap.playlists.retain(|p| p.id != pid);
        self.db(move |db| {
            let _ = db.delete_playlist(pid);
        });
        if self.page() == Page::Playlist(pid) {
            self.navigate(Page::Library, cx);
        }
        self.modal = None;
        cx.notify();
    }

    pub fn duplicate_playlist(&mut self, pid: i64, cx: &mut Context<Self>) {
        let Some(name) = self.playlist(pid).map(|p| kp_core::tf!("{} のコピー", p.name)) else { return };
        let tx = self.ui_tx.clone();
        self.db(move |db| {
            let _ = db.duplicate_playlist(pid, &name);
            if let Ok(s) = db.load_snapshot() {
                let _ = tx.send(UiMsg::Snapshot(Box::new(s)));
            }
        });
    }

    pub fn move_playlist(&mut self, pid: i64, delta: i32, cx: &mut Context<Self>) {
        let pls = &mut self.snap.playlists;
        let Some(i) = pls.iter().position(|p| p.id == pid) else { return };
        let j = (i as i32 + delta).clamp(0, pls.len() as i32 - 1) as usize;
        if i == j {
            return;
        }
        pls.swap(i, j);
        let ids: Vec<i64> = pls.iter().map(|p| p.id).collect();
        self.db(move |db| {
            let _ = db.reorder_playlists(&ids);
        });
        cx.notify();
    }

    // ---------- 受信 ----------

    pub fn apply_snapshot(&mut self, snap: Snapshot, cx: &mut Context<Self>) {
        self.snap = snap;
        self.restart_watcher_if_needed();
        self.compute_artist_counts();
        self.start_thumb_job();
        let s = &self.snap;
        self.queue.refresh_with(|t| s.track(t.id).cloned().filter(|n| n != t));
        self.refresh_rows();
        if self.pending_scan_new {
            self.pending_scan_new = false;
            let f = self.snap.folders.iter().filter(|f| f.enabled && f.last_scanned_at.is_none()).map(|f| (f.id, f.path.clone())).collect();
            self.start_scan(f, cx);
        }
        cx.notify();
    }

    /// 100ms ごとに呼ばれ、プレイヤーとバックグラウンドからの通知を取り込む。
    pub fn pump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut dirty = false;
        if std::env::var_os("KP_DEV_MINI").is_some() && self.mini.is_none() && self.loaded && !self.dev_mini_done {
            self.dev_mini_done = true;
            tracing::info!("dev: ミニウィンドウを開く");
            self.toggle_mini(cx);
        }
        // 開発用: KP_DEV_URL で URL を再生、KP_DEV_PANEL で動画パネルを開く
        if let Ok(u) = std::env::var("KP_DEV_URL") {
            if !self.dev_url_done && !self.snap.folders.is_empty() {
                self.dev_url_done = true;
                self.play_url(u, cx);
            }
        }
        if self.video_active && self.video_panel.is_none() && !self.dev_panel_done {
            if let Ok(p) = std::env::var("KP_DEV_PANEL") {
                self.dev_panel_done = true;
                self.video_panel = Some(match p.as_str() { "subs" => PanelTab::Subs, "playback" => PanelTab::Playback, "info" => PanelTab::Info, _ => PanelTab::Video });
                self.send(Cmd::QueryInfo);
            }
        }
        if self.loaded && !self.dev_goto_done {
            if let Ok(g) = std::env::var("KP_DEV_GOTO") {
                self.dev_goto_done = true;
                if g == "queue" {
                    self.navigate(Page::Queue, cx);
                }
            }
        }
        if let Some(f) = std::env::var("KP_DEV_SEEKHOVER").ok().and_then(|v| v.parse::<f32>().ok()) {
            if self.video_active && self.seek_ready.len() > 8 {
                self.seek_hover = Some(f);
                self.video_hover = true;
                self.last_mouse_move = Instant::now();
            }
        }
        if let Ok(name) = std::env::var("KP_DEV_CHANNEL") {
            if !self.dev_channel_done && !self.channel_rows.is_empty() {
                if let Some(pos) = self.channel_rows.iter().position(|&i| self.channels[i].name.contains(&name)) {
                    self.dev_channel_done = true;
                    self.play_channel(pos, cx);
                }
            }
        }
        if let Ok(u) = std::env::var("KP_DEV_IPTV") {
            if !self.dev_iptv_done {
                self.dev_iptv_done = true;
                self.add_iptv_source(u, cx);
            }
        }
        // 開発用: KP_DEV_AUTOPLAY=1 で起動直後に先頭の曲を再生する (UI自動操作なしで動作確認するため)
        if self.dev_autoplay && !self.rows.is_empty() {
            self.dev_autoplay = false;
            self.detail_open = std::env::var_os("KP_DEV_DETAIL").is_some();
            self.play_rows_from(0, cx);
        }
        let mut ended: Option<EndReason> = None;
        let mut events = Vec::new();
        for (i, p) in self.players.iter().enumerate() {
            while let Ok(ev) = p.events.try_recv() {
                if i == self.active {
                    events.push(ev);
                } else {
                    // 予備側 (先読み中・フェードアウト中) のイベントは、必要なものだけ拾う
                    match ev {
                        Event::Duration(d) if d > 0.0 => self.spare_duration = Some(d),
                        Event::Ended(EndReason::Error(_)) => self.preload = None,
                        Event::Devices(_) | Event::AfFallback(_) => events.push(ev),
                        _ => {}
                    }
                }
            }
        }
        if let Some(v) = &self.video {
            while let Ok(ev) = v.events.try_recv() {
                if self.video_active {
                    events.push(ev);
                }
            }
        }
        for ev in events {
            match ev {
                Event::Position(p) => {
                    if let Some((target, at)) = self.seek_pending {
                        if (p - target).abs() < 1.5 || at.elapsed() > Duration::from_millis(1500) {
                            self.seek_pending = None;
                        } else {
                            continue;
                        }
                    }
                    self.position = p;
                    dirty = true;
                }
                Event::Duration(d) if d > 0.0 => {
                    self.duration = d;
                    // 動画はスキャンで長さが取れないことがあるので、再生して分かった長さを保存する
                    if let Some(t) = &self.now_track {
                        if t.id > 0 && t.duration_ms == 0 {
                            let (id, ms) = (t.id, (d * 1000.0) as u64);
                            if let Some(i) = self.snap.index.get(&id).copied() {
                                self.snap.tracks[i].duration_ms = ms;
                            }
                            if let Some(n) = &mut self.now_track {
                                n.duration_ms = ms;
                            }
                            self.db(move |db| {
                                let _ = db.set_duration(id, ms);
                            });
                        }
                    }
                    dirty = true;
                }
                Event::Paused(p) => {
                    if self.loaded {
                        self.playing = !p;
                    }
                    dirty = true;
                }
                Event::FileLoaded => {
                    self.error_streak = 0;
                }
                Event::Ended(r) => ended = Some(r),
                Event::Duration(_) => {}
                Event::AfFallback(e) => tracing::info!("af-command が使えないためフィルターを作り直しました: {e}"),
                Event::Tracks(t) => {
                    self.tracks = t;
                    dirty = true;
                }
                Event::Hdr(h) => {
                    if h != self.hdr {
                        self.hdr = h;
                        self.apply_vadj();
                    }
                }
                Event::Chapters(c) => {
                    self.chapters = c;
                    dirty = true;
                }
                Event::Info(i) => {
                    self.info = i;
                    dirty = true;
                }
                Event::CommandFailed(e) => {
                    self.toast(kp_core::tf!("実行できませんでした: {}", e), cx);
                }
                Event::Devices(list) => {
                    // WASAPI のデバイスだけを表示する (openal などは除外)
                    self.devices = list.into_iter().filter(|(n, _)| n == "auto" || n.starts_with("wasapi/")).collect();
                    let sel = self.settings.audio.device.clone();
                    // 選んでいる出力デバイスが抜かれたら一時停止する
                    if !sel.is_empty() && !self.devices.iter().any(|(n, _)| *n == sel) && self.playing {
                        self.playing = false;
                        self.send(Cmd::Pause(true));
                        self.toast(tr("出力デバイスが見つかりません。一時停止しました"), cx);
                    }
                    dirty = true;
                }
            }
        }
        match ended {
            Some(EndReason::Eof) => {
                // 最後まで見た動画は、次回は最初から再生する
                if let Some(id) = self.now_track.as_ref().filter(|t| t.kind == kp_core::model::MediaKind::Video && t.id > 0).map(|t| t.id) {
                    self.snap.positions.remove(&id);
                    self.db(move |db| {
                        let _ = db.save_position(id, 0);
                    });
                }
                if self.queue.advance_auto().is_some() {
                    self.start_current(false, 0.0, cx);
                } else {
                    self.stop_playback(cx);
                }
                dirty = true;
            }
            Some(EndReason::Error(e)) => {
                let title = self.queue.current().map(|t| t.title.clone()).unwrap_or_default();
                tracing::warn!("再生エラー {title}: {e}");
                self.toast(kp_core::tf!("再生できません: {} ({})", title, e), cx);
                self.on_error_skip(cx);
                dirty = true;
            }
            None => {}
        }
        while let Ok(m) = self.ui_rx.try_recv() {
            dirty = true;
            match m {
                UiMsg::Snapshot(s) => self.apply_snapshot(*s, cx),
                UiMsg::Scan(p) => {
                    if let Some(s) = &mut self.scan {
                        s.progress = p;
                    }
                }
                UiMsg::ScanDone => {
                    self.scan = None;
                    self.reload_snapshot();
                }
                UiMsg::Thumb(id) => {
                    self.thumbs.insert(id);
                }
                UiMsg::ThumbsDone => self.thumb_job = false,
                UiMsg::External(tracks) => {
                    self.play_list(tracks, 0, cx);
                }
                UiMsg::SeekThumb(id, i) => {
                    if self.now_track.as_ref().map(|t| t.id == id).unwrap_or(false) {
                        self.seek_ready.insert(i);
                    }
                }
                UiMsg::Iptv(src, r) => self.on_iptv_loaded(src, r, cx),
                UiMsg::Logo(u) => {
                    self.logo_pending.remove(&u);
                    self.logos.insert(u);
                }
                UiMsg::UrlKind(url, is_list) => {
                    if is_list {
                        self.toast(tr("M3U のチャンネル一覧として読み込みます"), cx);
                        self.navigate(Page::Channels, cx);
                        self.add_iptv_source(url, cx);
                    } else {
                        self.play_url_direct(url, cx);
                    }
                }
                UiMsg::FsChanged => {
                    if self.scan.is_none() {
                        self.rescan_all(cx);
                    }
                }
                UiMsg::Toast(t) => self.toast = Some((t, Instant::now())),
                UiMsg::Queue { ids, current, original, position_ms } => {
                    let tracks = self.snap.tracks_by_ids(&ids);
                    // 欠けた id があれば現在位置がずれるため id で補正
                    let cur_id = current.and_then(|c| ids.get(c).copied());
                    let cur = cur_id.and_then(|id| tracks.iter().position(|t| t.id == id));
                    self.queue.restore(tracks, cur, original);
                    self.queue.repeat = Repeat::parse(&self.settings.repeat);
                    if self.queue.current().is_some() {
                        // 次回起動時は一時停止状態で復元
                        self.start_current(true, position_ms as f64 / 1000.0, cx);
                        self.playing = false;
                    }
                    self.refresh_rows();
                }
            }
        }
        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(3) {
                self.toast = None;
                dirty = true;
            }
        }
        self.transport_tick(cx);
        self.poll_video_info();
        // 動画が再生され始めたら、HDR かどうかを調べる (HDR なら SDR へトーンマッピングする)
        if self.video_active && !self.hdr_checked && self.position > 0.3 {
            self.hdr_checked = true;
            self.send(Cmd::QueryHdr);
        }
        self.platform_tick(window, cx);
        if let Some(m) = self.pending_toast.take() {
            self.toast(m, cx);
        }
        self.fullscreen = window.is_fullscreen();
        self.check_mini_alive(cx);
        // 動画: 描画サイズの通知と、新しいフレームの取り込み
        if self.video_active {
            if self.update_video(window) {
                dirty = true;
            }
        } else if let Some(old) = self.video_image.take() {
            let _ = window.drop_image(old);
        }
        // 動画で操作表示が消えているあいだは、マウスカーソルも隠す
        let hide_cursor = self.video_active && (self.page() == Page::Video || self.fullscreen) && self.video_hover && !self.controls_visible() && self.mini.is_none()
            || std::env::var_os("KP_DEV_HIDECURSOR").is_some() && self.video_active;
        kp_platform::winutil::set_cursor_hidden(hide_cursor);
        // 動画の再生中は、スリープと画面消灯を抑止する
        let awake = self.video_active && self.playing;
        if awake != self.keep_awake {
            self.keep_awake = awake;
            kp_core::power::keep_awake(awake);
        }
        if self.exit_fullscreen_pending {
            self.exit_fullscreen_pending = false;
            if window.is_fullscreen() {
                window.toggle_fullscreen();
                dirty = true;
            }
        }
        // 出力デバイスの一覧を更新 (サウンドタブ表示中、または選択中のデバイスの抜き差しを監視)
        let watching = (self.page() == Page::Settings && self.settings_tab == SettingsTab::Sound) || (self.playing && !self.settings.audio.device.is_empty());
        if watching && self.last_device_poll.elapsed() > Duration::from_secs(3) {
            self.last_device_poll = Instant::now();
            self.send(Cmd::ListDevices);
        }
        if self.playing && self.last_pos_save.elapsed() > Duration::from_secs(5) {
            self.save_position_now();
        }
        // カスタムテーマファイルの変更を即時反映
        if self.last_tick.elapsed() > Duration::from_secs(1) {
            self.last_tick = Instant::now();
            if self.settings.accent == Accent::Custom {
                if let Some(file) = self.settings.custom_theme_file.clone() {
                    let path = kp_core::paths::themes_dir().join(file);
                    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                    if mtime != self.theme_file_mtime {
                        self.theme_file_mtime = mtime;
                        self.reload_custom_theme(window, cx);
                    }
                }
            }
            if self.settings.theme_mode == ThemeMode::System {
                let dark = Self::is_dark_system(window);
                if dark != self.dark {
                    self.recompute_theme(window, cx);
                }
            }
        }
        if dirty && self.seek_drag.is_none() {
            cx.notify();
        } else if dirty {
            cx.notify();
        }
    }

    pub fn reload_custom_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.settings.custom_theme_file.clone() else { return };
        let path = kp_core::paths::themes_dir().join(&file);
        match std::fs::read_to_string(&path) {
            Ok(text) => self.apply_theme_json(&text, window, cx),
            Err(e) => self.theme_error = Some(kp_core::tf!("{} を読めません: {}", file, e)),
        }
    }

    /// JSON を検証し、成功した場合のみ適用する。失敗時は直前のテーマを維持する。
    pub fn apply_theme_json(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        match CustomTheme::parse(text) {
            Ok(t) => {
                self.custom_theme = Some(t);
                self.theme_error = None;
                self.settings.accent = Accent::Custom;
                self.recompute_theme(window, cx);
            }
            Err(e) => {
                self.theme_error = Some(e);
                cx.notify();
            }
        }
    }
}

pub fn is_audio(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| kp_library::AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
}

pub fn new_channels() -> (Sender<UiMsg>, Receiver<UiMsg>) {
    channel()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Folders,
    Theme,
    Sound,
}

/// サウンドタブのスライダー
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoundSlider {
    Preamp,
    Eq(usize),
    Threshold,
    Ratio,
    Attack,
    Release,
    Makeup,
    Crossfade,
}

impl SoundSlider {
    pub fn all() -> Vec<SoundSlider> {
        let mut v = vec![SoundSlider::Preamp];
        v.extend((0..10).map(SoundSlider::Eq));
        v.extend([SoundSlider::Threshold, SoundSlider::Ratio, SoundSlider::Attack, SoundSlider::Release, SoundSlider::Makeup, SoundSlider::Crossfade]);
        v
    }
    pub fn vertical(self) -> bool {
        matches!(self, SoundSlider::Eq(_))
    }
    /// (最小, 最大, 刻み, 対数スケールか)
    pub fn range(self) -> (f32, f32, f32, bool) {
        match self {
            SoundSlider::Preamp | SoundSlider::Eq(_) => (-12.0, 12.0, 0.5, false),
            SoundSlider::Threshold => (-60.0, 0.0, 1.0, false),
            SoundSlider::Ratio => (1.0, 20.0, 0.5, false),
            SoundSlider::Attack => (0.1, 200.0, 0.1, true),
            SoundSlider::Release => (10.0, 2000.0, 1.0, true),
            SoundSlider::Makeup => (0.0, 24.0, 0.5, false),
            SoundSlider::Crossfade => (0.0, 12.0, 0.5, false),
        }
    }
    pub fn get(self, a: &kp_core::audio::AudioSettings) -> f32 {
        match self {
            SoundSlider::Preamp => a.eq.preamp,
            SoundSlider::Eq(i) => a.eq.bands[i],
            SoundSlider::Threshold => a.comp.threshold_db,
            SoundSlider::Ratio => a.comp.ratio,
            SoundSlider::Attack => a.comp.attack_ms,
            SoundSlider::Release => a.comp.release_ms,
            SoundSlider::Makeup => a.comp.makeup_db,
            SoundSlider::Crossfade => a.crossfade_secs,
        }
    }
    pub fn set(self, a: &mut kp_core::audio::AudioSettings, v: f32) {
        match self {
            SoundSlider::Preamp => a.eq.preamp = v,
            SoundSlider::Eq(i) => a.eq.bands[i] = v,
            SoundSlider::Threshold => a.comp.threshold_db = v,
            SoundSlider::Ratio => a.comp.ratio = v,
            SoundSlider::Attack => a.comp.attack_ms = v,
            SoundSlider::Release => a.comp.release_ms = v,
            SoundSlider::Makeup => a.comp.makeup_db = v,
            SoundSlider::Crossfade => a.crossfade_secs = v,
        }
    }
    pub fn frac_of(self, v: f32) -> f32 {
        let (lo, hi, _, log) = self.range();
        let f = if log { (v / lo).ln() / (hi / lo).ln() } else { (v - lo) / (hi - lo) };
        f.clamp(0.0, 1.0)
    }
    pub fn value_at(self, f: f32) -> f32 {
        let (lo, hi, step, log) = self.range();
        let f = f.clamp(0.0, 1.0);
        let v = if log { lo * (hi / lo).powf(f) } else { lo + (hi - lo) * f };
        ((v / step).round() * step).clamp(lo, hi)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoMenu {
    Audio,
    Sub,
    Aspect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibTab {
    All,
    Music,
    Video,
}

pub fn thumb_path(id: i64) -> PathBuf {
    kp_core::paths::cache_dir().join("thumbs").join(format!("{id}.jpg"))
}

impl AppView {
    /// 動画のサムネイルを背景で順に作る (既にあるものは飛ばす)。
    pub fn start_thumb_job(&mut self) {
        if self.thumb_job {
            return;
        }
        let todo: Vec<(i64, PathBuf)> = self.snap.tracks.iter().filter(|t| t.kind == kp_core::model::MediaKind::Video && !t.missing && !self.thumbs.contains(&t.id)).map(|t| (t.id, t.path.clone())).collect();
        if todo.is_empty() {
            return;
        }
        self.thumb_job = true;
        let tx = self.ui_tx.clone();
        std::thread::spawn(move || {
            for (id, path) in todo {
                let out = thumb_path(id);
                if out.exists() || kp_player::thumbnail::generate(&path, &out, 360).is_ok() {
                    let _ = tx.send(UiMsg::Thumb(id));
                } else {
                    tracing::warn!("サムネイルを作れません: {}", path.display());
                }
            }
            let _ = tx.send(UiMsg::ThumbsDone);
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelTab {
    Video,
    Subs,
    Playback,
    Info,
}

/// 動画の設定パネルのスライダー
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VideoSlider {
    Brightness,
    Contrast,
    Saturation,
    Gamma,
    SubScale,
}

impl VideoSlider {
    pub fn all() -> [VideoSlider; 5] {
        [VideoSlider::Brightness, VideoSlider::Contrast, VideoSlider::Saturation, VideoSlider::Gamma, VideoSlider::SubScale]
    }
    /// (最小, 最大, 刻み)
    pub fn range(self) -> (f32, f32, f32) {
        match self {
            VideoSlider::SubScale => (50.0, 200.0, 5.0),
            _ => (-100.0, 100.0, 1.0),
        }
    }
    pub fn frac_of(self, v: f32) -> f32 {
        let (lo, hi, _) = self.range();
        ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
    }
    pub fn value_at(self, f: f32) -> f32 {
        let (lo, hi, step) = self.range();
        (((lo + (hi - lo) * f.clamp(0.0, 1.0)) / step).round() * step).clamp(lo, hi)
    }
}

impl AppView {
    /// 音量スライダーの最大値 (増幅を有効にすると 200)
    pub fn vol_max(&self) -> f32 {
        if self.settings.volume_boost { 200.0 } else { 100.0 }
    }
}

/// 音楽・動画のどちらかの拡張子か
pub fn is_media(p: &std::path::Path) -> bool {
    is_audio(p) || kp_library::is_video_path(p)
}

impl AppView {
    /// 曲のアートワーク: 曲自身 (ライブラリ外のファイル) → アルバム
    pub fn track_artwork(&self, t: &Track) -> Option<PathBuf> {
        t.artwork.clone().or_else(|| t.album_id.and_then(|a| self.snap.album(a)).and_then(|a| a.artwork.clone()))
    }
}

/// シークバー用プレビュー画像の枚数 (動画 1 本あたり)
pub const SEEK_THUMBS: usize = 24;

pub fn seek_thumb_path(id: i64, i: usize) -> PathBuf {
    kp_core::paths::cache_dir().join("seek").join(id.to_string()).join(format!("{i}.jpg"))
}

impl AppView {
    /// 動画のシークバーに出すプレビュー画像を背景で作る (ライブラリの動画だけ)。
    pub fn start_seek_thumbs(&mut self, id: i64, path: PathBuf) {
        // 前の動画の作業は中止する
        self.seek_thumb_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        self.seek_ready.clear();
        self.seek_hover = None;
        if id <= 0 {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.seek_thumb_cancel = cancel.clone();
        let tx = self.ui_tx.clone();
        std::thread::spawn(move || {
            for i in 0..SEEK_THUMBS {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let out = seek_thumb_path(id, i);
                if out.exists() {
                    let _ = tx.send(UiMsg::SeekThumb(id, i));
                    continue;
                }
                let start = format!("{:.2}%", (i as f32 + 0.5) / SEEK_THUMBS as f32 * 100.0);
                if kp_player::thumbnail::generate_at(&path, &out, 240, &start, false).is_ok() {
                    let _ = tx.send(UiMsg::SeekThumb(id, i));
                }
            }
        });
    }
}
