//! AppView の構築と起動処理。
use crate::state::*;
use kp_core::i18n::tr;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::*;
use kp_core::queue::{Queue, Repeat};
use kp_core::settings::Settings;
use kp_core::theme::{Accent, CustomTheme, Palette};
use kp_library::Db;
use kp_player::{Cmd, Player};
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// 起動時の重い処理 (設定・DB・スナップショット・libmpv) の結果。背景スレッドで作る。
pub struct Boot {
    pub settings: Settings,
    pub db: Db,
    pub db_path: std::path::PathBuf,
    pub snap: kp_library::Snapshot,
    pub players: Result<Vec<Player>, String>,
    pub video: Option<kp_player::video::VideoPlayer>,
    pub first_run: bool,
}

impl Boot {
    pub fn load() -> Boot {
        // 開発用: KP_DEV_SLOW=<ms> で読み込みを遅らせ、スプラッシュを確認する
        if let Some(ms) = std::env::var("KP_DEV_SLOW").ok().and_then(|v| v.parse::<u64>().ok()) {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        let mut settings = Settings::load();
        kp_core::i18n::set_language(kp_core::i18n::resolve(&settings.language));
        let db_path = kp_core::paths::db_file();
        let db = Db::open(&db_path).expect("ライブラリDBを開けません");
        // 初回起動: Windows の「ミュージック」フォルダを Known Folder API で取得して追加
        // 開発用: KP_DEV_FOLDER=<パス> でそのフォルダだけを登録する (紹介ページ用のスクリーンショット)
        #[cfg(debug_assertions)]
        let dev_folder = std::env::var("KP_DEV_FOLDER").ok().map(std::path::PathBuf::from);
        #[cfg(not(debug_assertions))]
        let dev_folder: Option<std::path::PathBuf> = None;
        let mut first_run = false;
        if let Some(f) = &dev_folder {
            let _ = db.add_folder(f);
            settings.initial_folder_added = true;
            settings.initial_video_folder_added = true;
            first_run = true;
        }
        if !settings.initial_folder_added {
            if let Some(m) = kp_core::paths::music_folder() {
                let _ = db.add_folder(&m);
            }
            settings.initial_folder_added = true;
            settings.save();
            first_run = true;
        }
        // 「ビデオ」フォルダも初期登録する (既存の設定では次の起動で 1 回だけ追加される)
        if !settings.initial_video_folder_added {
            if let Some(v) = kp_core::paths::videos_folder().filter(|v| v.is_dir()) {
                let _ = db.add_folder(&v);
                first_run = true;
            }
            settings.initial_video_folder_added = true;
            settings.save();
        }
        let snap = db.load_snapshot().unwrap_or_default();
        // 2台使う: 再生中の1台と、次の曲を先読みする予備 (ギャップレス/クロスフェード用)
        let players = Player::spawn().map(|first| {
            let mut v = vec![first];
            match Player::spawn() {
                Ok(second) => v.push(second),
                Err(e) => tracing::warn!("予備の再生エンジンを起動できません (ギャップレス/クロスフェード無効): {e}"),
            }
            v
        });
        let video = match kp_player::video::VideoPlayer::spawn() {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!("動画エンジンを起動できません: {e}");
                None
            }
        };
        Boot { settings, db, db_path, snap, players, video, first_run }
    }
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, boot: Boot) -> Self {
        let Boot { settings, db, db_path, snap, players, video, first_run } = boot;

        // DBワーカー: 書き込みは1本のスレッドで順番に処理する (UIスレッドではDBに触れない)
        let (db_tx, db_rx) = channel::<Job>();
        std::thread::Builder::new()
            .name("db".into())
            .spawn(move || {
                while let Ok(job) = db_rx.recv() {
                    job(&db);
                }
            })
            .expect("db thread");
        let (ui_tx, ui_rx) = new_channels();

        let (players, player_error) = match players {
            Ok(p) => (p, None),
            Err(e) => {
                tracing::error!("libmpv: {e}");
                (vec![], Some(e))
            }
        };
        for p in &players {
            p.send(Cmd::Volume(settings.volume));
            p.send(Cmd::Mute(settings.muted));
            p.send(Cmd::SetAf(settings.audio.chain().text));
            if !settings.audio.device.is_empty() {
                p.send(Cmd::SetDevice(settings.audio.device.clone()));
            }
            if settings.audio.exclusive {
                p.send(Cmd::Exclusive(true));
            }
            p.send(Cmd::ListDevices);
            p.send(Cmd::Replaygain(settings.audio.replaygain_mode().to_string()));
        }

        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("タイトル・アーティスト・アルバムを検索 (Ctrl+F)")));
        let folder_input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("フォルダのパス (例: D:\\Music, \\\\NAS\\music)")));
        let (platform_tx, platform_rx) = channel::<kp_platform::PlatformEvent>();
        let preset_input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("プリセット名")));
        let theme_input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(8, 12).placeholder(tr("カスタムテーマのJSONをここに貼り付け")));
        cx.subscribe(&search, |this: &mut AppView, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.query = input.read(cx).value().to_string();
                this.refresh_rows();
                this.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        })
        .detach();

        // カスタムテーマの読み込み
        let mut custom_theme = None;
        let mut theme_file_mtime = None;
        if settings.accent == Accent::Custom {
            if let Some(f) = &settings.custom_theme_file {
                let p = kp_core::paths::themes_dir().join(f);
                custom_theme = std::fs::read_to_string(&p).ok().and_then(|t| CustomTheme::parse(&t).ok());
                theme_file_mtime = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
            }
        }

        let mut queue = Queue::default();
        queue.repeat = Repeat::parse(&settings.repeat);

        let mut this = AppView {
            settings,
            palette: Palette::default_for(false),
            dark: false,
            custom_theme,
            theme_error: None,
            theme_input,
            theme_file_mtime,
            db_path,
            db_tx,
            ui_tx,
            ui_rx,
            snap,
            scan: None,
            pending_scan_new: false,
            dev_autoplay: std::env::var_os("KP_DEV_AUTOPLAY").is_some(),
            dev_mini_done: false,
            dev_iptv_done: false,
            dev_channel_done: false,
            dev_goto_done: false,
            dev_url_done: false,
            dev_panel_done: false,
            detail_open: false,
            lang_open: false,
            page_epoch: 0,
            channels: vec![],
            channel_rows: vec![],
            groups: vec![],
            iptv_group: None,
            iptv_loading: false,
            iptv_auto_tried: false,
            iptv_error: None,
            logos: Default::default(),
            logo_pending: Default::default(),
            logo_active: Default::default(),
            stream_headers: Default::default(),
            seek_thumb_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            seek_ready: Default::default(),
            seek_hover: None,
            url_counter: 0,
            video_panel: None,
            vadj: Default::default(),
            hdr: false,
            hdr_tonemap: true,
            hdr_checked: false,
            sub_delay: 0.0,
            sub_scale: 100.0,
            sub_font: String::new(),
            sub_codepage: String::new(),
            audio_delay: 0.0,
            ab: (None, None),
            chapters: vec![],
            info: vec![],
            last_info_poll: Instant::now(),
            vid_drag: None,
            vslider_bounds: VideoSlider::all().into_iter().map(|s| (s, Rc::new(Cell::new(Bounds::default())))).collect(),
            mini: None,
            mini_pending: false,
            mini_bounds: Rc::new(Cell::new(Bounds::default())),
            platform_ready: false,
            platform_init_at: Instant::now(),
            platform_tx,
            platform_rx,
            smtc: None,
            discord: kp_platform::discord::Discord::spawn(),
            platform_key: (None, false, false, 0, 0, false),
            seek_epoch: 0,
            last_ipc_poll: Instant::now(),
            pending_toast: None,
            video,
            video_active: false,
            video_image: None,
            video_seq: 0,
            video_bounds: Rc::new(Cell::new(Bounds::default())),
            tracks: vec![],
            video_menu: None,
            fullscreen: false,
            exit_fullscreen_pending: false,
            last_mouse_move: Instant::now(),
            video_hover: false,
            controls_hover: false,
            menu_hover: false,
            left_video_at: Instant::now(),
            seek_pending: None,
            aspect: "-1".into(),
            fit: kp_player::Fit::Fit,
            keep_awake: false,
            lib_tab: if std::env::var("KP_DEV_LIBTAB").as_deref() == Ok("video") { LibTab::Video } else { LibTab::All },
            video_grid: true,
            thumbs: Default::default(),
            thumb_job: false,
            device_open: false,
            devices: vec![],
            last_device_poll: Instant::now(),
            sound_drag: None,
            slider_bounds: SoundSlider::all().into_iter().map(|s| (s, Rc::new(Cell::new(Bounds::default())))).collect(),
            preset_input,
            settings_tab: match std::env::var("KP_DEV_TAB").as_deref() {
                Ok("theme") => SettingsTab::Theme,
                Ok("sound") => SettingsTab::Sound,
                _ => SettingsTab::Folders,
            },
            watcher: None,
            watched: vec![],
            players,
            active: 0,
            fade: None,
            preload: None,
            spare_duration: None,
            now_track: None,
            auto_transition: false,
            player_error,
            queue,
            playing: false,
            loaded: false,
            position: 0.0,
            duration: 0.0,
            speed: 1.0,
            error_streak: 0,
            last_pos_save: Instant::now(),
            history: vec![match std::env::var("KP_DEV_PAGE").as_deref() {
                Ok("albums") => Page::Albums,
                Ok("artists") => Page::Artists,
                Ok("queue") => Page::Queue,
                Ok("settings") => Page::Settings,
                Ok("channels") => Page::Channels,
                Ok("favorites") => Page::Favorites,
                _ => Page::Library,
            }],
            hist_idx: 0,
            search,
            query: String::new(),
            folder_input,
            rows: vec![],
            row_ctx: RowCtx::Library,
            album_rows: vec![],
            artist_rows: vec![],
            artist_counts: Default::default(),
            sort: (SortKey::Default, true),
            album_sort: AlbumSort::Name,
            selection: HashSet::new(),
            anchor: None,
            cursor: None,
            list_scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            menu: None,
            modal: None,
            toast: None,
            seek_drag: None,
            vol_drag: false,
            seek_bounds: Rc::new(Cell::new(Bounds::default())),
            vol_bounds: Rc::new(Cell::new(Bounds::default())),
            last_tick: Instant::now(),
        };
        this.recompute_theme(window, cx);
        this.compute_artist_counts();
        this.restart_watcher_if_needed();
        this.start_thumb_job();
        this.refresh_rows();
        window.focus(&this.focus, cx);

        // キューと再生位置を復元 (一時停止状態)
        if !this.players.is_empty() && !this.dev_autoplay && crate::platform_glue::startup_args().files.is_empty() && std::env::var_os("KP_DEV_URL").is_none() {
            let tx = this.ui_tx.clone();
            this.db(move |db| {
                if let Ok((ids, current, original)) = db.load_queue() {
                    if ids.is_empty() {
                        return;
                    }
                    let pos = current.and_then(|c| ids.get(c)).map(|id| db.position_of(*id).unwrap_or(0)).unwrap_or(0);
                    let _ = tx.send(UiMsg::Queue { ids, current, original, position_ms: pos });
                }
            });
        }

        // 起動時に渡されたファイルを再生する
        let files = crate::platform_glue::startup_args().files.clone();
        if !files.is_empty() {
            this.play_external(files, cx);
        }
        // 起動時スキャン (初回は必ず)
        if this.settings.scan_on_startup || first_run {
            this.rescan_all(cx);
        }

        // 100ms ごとにプレイヤーとバックグラウンドの通知を取り込む
        cx.spawn_in(window, async move |this, cx| loop {
            let fast = this.read_with(cx, |this, _| this.fading()).unwrap_or(false);
            let video = this.read_with(cx, |this, _| this.video_active && this.playing && (this.page() == Page::Video || this.fullscreen || this.mini.is_some())).unwrap_or(false);
            cx.background_executor().timer(Duration::from_millis(if video { 16 } else if fast { 40 } else { 100 })).await;
            if this.update_in(cx, |this, window, cx| this.pump(window, cx)).is_err() {
                break;
            }
        })
        .detach();
        this
    }

    /// 有効なフォルダを `notify` で監視し、変更が落ち着いてから (2秒) 再スキャンを依頼する。
    pub fn restart_watcher_if_needed(&mut self) {
        use notify::{RecursiveMode, Watcher};
        let want: Vec<std::path::PathBuf> = if self.settings.watch_changes {
            self.snap.folders.iter().filter(|f| f.enabled).map(|f| f.path.clone()).collect()
        } else {
            vec![]
        };
        if want == self.watched {
            return;
        }
        self.watched = want.clone();
        self.watcher = None;
        if want.is_empty() {
            return;
        }
        let (raw_tx, raw_rx) = channel::<()>();
        let ui_tx = self.ui_tx.clone();
        std::thread::spawn(move || {
            // 最後のイベントから2秒静かになったら1回だけ通知する。送信側が閉じたら終了。
            while raw_rx.recv().is_ok() {
                while raw_rx.recv_timeout(Duration::from_secs(2)).is_ok() {}
                if ui_tx.send(UiMsg::FsChanged).is_err() {
                    break;
                }
            }
        });
        let w = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
            if let Ok(ev) = ev {
                if matches!(ev.kind, notify::EventKind::Create(_) | notify::EventKind::Remove(_) | notify::EventKind::Modify(_)) {
                    let _ = raw_tx.send(());
                }
            }
        });
        match w {
            Ok(mut w) => {
                for p in &want {
                    if let Err(e) = w.watch(p, RecursiveMode::Recursive) {
                        tracing::warn!("監視を開始できません {}: {e}", p.display());
                    }
                }
                self.watcher = Some(w);
            }
            Err(e) => tracing::warn!("ファイル監視を初期化できません: {e}"),
        }
    }

    pub fn compute_artist_counts(&mut self) {
        let mut m: std::collections::HashMap<i64, (usize, std::collections::HashSet<i64>)> = std::collections::HashMap::new();
        for t in &self.snap.tracks {
            for a in &t.artist_ids {
                let e = m.entry(*a).or_default();
                e.0 += 1;
                if let Some(al) = t.album_id {
                    e.1.insert(al);
                }
            }
        }
        self.artist_counts = m.into_iter().map(|(k, (t, a))| (k, (t, a.len()))).collect();
    }
}
