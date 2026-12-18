//! OS 連携 (メディアキー/SMTC・Discord・多重起動の防止) と本体の橋渡し。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_core::model::MediaKind;
use kp_platform::discord::Presence;
use kp_platform::smtc::PlaybackState;
use kp_platform::{instance, winutil, PlatformEvent};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// 起動時の引数 (開くファイル)
pub struct StartupArgs {
    pub files: Vec<PathBuf>,
}

pub static STARTUP: OnceLock<StartupArgs> = OnceLock::new();

pub fn startup_args() -> &'static StartupArgs {
    STARTUP.get_or_init(|| StartupArgs { files: vec![] })
}

pub fn parse_args() -> StartupArgs {
    // 引数はすべて「開くファイル」として扱う (--で始まるものは無視)
    let files = std::env::args().skip(1).filter(|a| !a.starts_with("--")).map(PathBuf::from).collect();
    StartupArgs { files }
}

/// 多重起動を防ぐ。2 回目の起動なら true (呼び出し側はそのまま終了する)。
pub fn already_running(args: &StartupArgs) -> bool {
    match instance::acquire(&args.files) {
        instance::Role::Primary(guard) => {
            // ミューテックスは終了まで保持する
            std::mem::forget(guard);
            false
        }
        instance::Role::Secondary => true,
    }
}

impl AppView {
    /// トレイとメディアコントロールは、ウィンドウができてから作る。
    fn init_platform(&mut self) {
        let Some(hwnd) = winutil::find_main() else { return };
        self.platform_ready = true;
        match kp_platform::smtc::Smtc::new(hwnd, self.platform_tx.clone()) {
            Ok(s) => {
                tracing::info!("メディアコントロール (SMTC) を初期化しました");
                self.smtc = Some(s)
            }
            Err(e) => tracing::warn!("メディアコントロール (SMTC) を初期化できません: {e}"),
        }
        self.discord.configure(self.settings.discord_enabled, kp_platform::discord::client_id(&self.settings.discord_client_id));
    }

    pub fn platform_tick(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.platform_ready {
            if self.platform_init_at.elapsed() > Duration::from_millis(800) {
                self.init_platform();
            }
            return;
        }
        let mut events: Vec<PlatformEvent> = vec![];
        while let Ok(e) = self.platform_rx.try_recv() {
            events.push(e);
        }
        for e in events {
            match e {
                PlatformEvent::Toggle => self.toggle_play(cx),
                PlatformEvent::Play => {
                    if !self.playing {
                        self.toggle_play(cx)
                    }
                }
                PlatformEvent::Pause => {
                    if self.playing {
                        self.toggle_play(cx)
                    }
                }
                PlatformEvent::Next => self.next(cx),
                PlatformEvent::Prev => self.prev(cx),
                PlatformEvent::Stop => self.stop_playback(cx),
                PlatformEvent::SeekTo(s) => self.seek_to(s, cx),
                PlatformEvent::SeekBy(d) => self.seek_rel(d, cx),
                PlatformEvent::ShowWindow => {
                    winutil::show_main();
                }
                PlatformEvent::Quit => cx.quit(),
            }
        }
        // 2 回目の起動から渡されたファイルを開く
        if self.last_ipc_poll.elapsed() > Duration::from_millis(500) {
            self.last_ipc_poll = Instant::now();
            let files = instance::take_open_requests();
            if !files.is_empty() {
                self.play_external(files, cx);
            }
        }
        self.sync_platform_state();
    }

    /// 曲の切り替え・一時停止・シーク・長さの判明があったときだけ、SMTC と Discord を更新する。
    fn sync_platform_state(&mut self) {
        let key = (self.now_track.as_ref().map(|t| t.id), self.playing, self.loaded, self.seek_epoch, self.duration as u64, self.video_active);
        if key == self.platform_key {
            return;
        }
        self.platform_key = key;
        let Some(t) = self.now_track.clone().filter(|_| self.loaded) else {
            if let Some(s) = &mut self.smtc {
                s.set_playback(PlaybackState::Stopped, 0.0);
            }
            self.discord.clear();
            return;
        };
        let cover = self.track_artwork(&t).unwrap_or_else(|| asset_path("default_art.png"));
        let duration = self.duration;
        if let Some(s) = &mut self.smtc {
            s.set_metadata(&t.title, &t.artist, &t.album, duration, Some(&cover));
            s.set_playback(if self.playing { PlaybackState::Playing } else { PlaybackState::Paused }, self.position);
        }
        // Discord
        let st = &self.settings;
        let is_video = t.kind == MediaKind::Video;
        if !st.discord_enabled || (st.discord_hide_paused && !self.playing) || (is_video && st.discord_hide_video) {
            self.discord.clear();
            return;
        }
        let stem = t.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        // タグがない (曲名がファイル名のまま) 場合にファイル名を出さない設定
        let untagged = t.artist.is_empty() && t.album.is_empty() && t.title == stem;
        let title = if st.discord_hide_filename && untagged { tr("ローカルファイル").to_string() } else { t.title.clone() };
        self.discord.update(Presence {
            watching: is_video,
            title,
            artist: t.artist.clone(),
            album: t.album.clone(),
            paused: !self.playing,
            paused_text: tr("一時停止中").to_string(),
            position_secs: self.position,
            duration_secs: self.duration,
        });
    }

    fn apply_discord_settings(&mut self) {
        self.discord.configure(self.settings.discord_enabled, kp_platform::discord::client_id(&self.settings.discord_client_id));
        self.platform_key = (None, false, false, u64::MAX, 0, false); // 次の周期で再送する
        self.save_settings();
    }

    /// 設定 > テーマ タブの下に出す「Discord」
    pub fn integration_sections(&mut self, pal: Pal, cx: &mut Context<Self>) -> Div {
        let sec = |title: &str| div().flex().flex_col().gap_3().p_4().rounded_xl().bg(pal.surface).border_1().border_color(pal.border).child(div().font_weight(FontWeight::BOLD).text_base().child(title.to_string()));
        let tog = |id: &'static str, label: &str, on: bool, f: fn(&mut AppView), cx: &mut Context<Self>| {
            div().flex().items_center().gap_3().child(switch_toggle(id, on, pal).on_click(cx.listener(move |this, _, _, cx| {
                f(this);
                cx.notify();
            }))).child(label.to_string())
        };
        let s = self.settings.clone();
        let discord = sec(tr("Discord アクティビティ"))
            .child(tog("dc-on", tr("再生中の曲・動画を Discord のステータスに表示する"), s.discord_enabled, |t| {
                t.settings.discord_enabled = !t.settings.discord_enabled;
                t.apply_discord_settings();
            }, cx))
            .child(div().text_xs().text_color(pal.muted).child(if kp_platform::discord::client_id(&s.discord_client_id).is_empty() { tr("この版には Discord アプリケーション ID (Client ID) が組み込まれていないため、まだ使えません。") } else { tr("Discord が起動していなくてもそのまま使え、起動すると自動で接続します。") }))
            .child(tog("dc-paused", tr("一時停止中は表示しない"), s.discord_hide_paused, |t| {
                t.settings.discord_hide_paused = !t.settings.discord_hide_paused;
                t.apply_discord_settings();
            }, cx))
            .child(tog("dc-video", tr("動画は表示しない"), s.discord_hide_video, |t| {
                t.settings.discord_hide_video = !t.settings.discord_hide_video;
                t.apply_discord_settings();
            }, cx))
            .child(tog("dc-file", tr("ファイル名を表示しない (タグがない場合は「ローカルファイル」と表示)"), s.discord_hide_filename, |t| {
                t.settings.discord_hide_filename = !t.settings.discord_hide_filename;
                t.apply_discord_settings();
            }, cx));
        div().flex().flex_col().gap_4().child(discord)
    }
}

/// 「既定のアプリ」に登録する (音楽・動画の拡張子)。インストーラーの `--register` と、設定のボタンから呼ぶ。
pub fn register_file_types() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let audio: Vec<&str> = kp_library::AUDIO_EXTENSIONS.to_vec();
    let video: Vec<&str> = kp_library::VIDEO_EXTENSIONS.to_vec();
    kp_platform::filetypes::register(&exe, &audio, &video, tr("音楽ファイル"), tr("動画ファイル"), tr("かわいい音楽・動画プレイヤー"))
}

pub fn unregister_file_types() {
    kp_platform::filetypes::unregister(kp_library::AUDIO_EXTENSIONS, kp_library::VIDEO_EXTENSIONS);
}
