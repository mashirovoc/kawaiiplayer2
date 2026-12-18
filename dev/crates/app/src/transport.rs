//! 再生の切り替え: 2つの再生エンジンを使ったクロスフェードとギャップレス再生。
//!
//! - アクティブな 1 台が再生中の曲を鳴らし、もう 1 台 (予備) が次の曲を一時停止状態で先読みする。
//! - 曲が終わったら予備を再生に切り替える (ギャップレス)。
//! - クロスフェードは、終わる少し前に予備を再生し始め、2台の音量を等パワーカーブで入れ替える。
use crate::state::*;
use kp_core::i18n::tr;
use gpui_kit::*;
use kp_core::model::Track;
use kp_core::queue::Repeat;
use kp_player::Cmd;
use std::time::{Duration, Instant};

/// フェード中でない通常時、先読みを始める残り時間 (秒)
const PRELOAD_WITHIN: f64 = 20.0;

pub struct Fade {
    pub started: Instant,
    pub dur: f64,
    /// 音量を下げていく側のエンジン
    pub out: usize,
}

impl AppView {
    fn spare(&self) -> Option<usize> {
        (self.players.len() == 2).then_some(1 - self.active)
    }

    /// コマンドを適切なエンジンへ送る。
    /// 再生操作はアクティブ側だけ、フィルターやデバイスなどの設定は両方へ。
    pub fn send(&self, cmd: Cmd) {
        // 映像・字幕・トラックの操作は動画エンジンだけへ
        // プロパティ設定・生コマンド・情報取得は、再生中のエンジンへ (動画なら動画エンジン、音楽ならアクティブな側)
        if matches!(cmd, Cmd::Prop(..) | Cmd::Raw(_) | Cmd::QueryInfo) {
            if self.video_active {
                if let Some(v) = &self.video {
                    v.send(cmd);
                }
            } else if let Some(p) = self.players.get(self.active) {
                p.send(cmd);
            }
            return;
        }
        if matches!(cmd, Cmd::SetTrack { .. } | Cmd::AddSub(_) | Cmd::Aspect(_) | Cmd::Fit(_) | Cmd::FrameStep(_)) {
            if let Some(v) = &self.video {
                v.send(cmd);
            }
            return;
        }
        // 動画の再生中は、再生操作を動画エンジンへ送る
        if self.video_active {
            if let Some(v) = &self.video {
                match &cmd {
                    Cmd::Load { .. } | Cmd::Pause(_) | Cmd::Seek(_) | Cmd::SeekRel(_) | Cmd::Stop => {
                        v.send(cmd);
                        return;
                    }
                    _ => {}
                }
            }
        }
        match cmd {
            Cmd::Volume(_) | Cmd::VolumeF(_) => self.apply_volumes(),
            Cmd::Load { .. } | Cmd::Seek(_) | Cmd::SeekRel(_) | Cmd::ListDevices => {
                if let Some(p) = self.players.get(self.active) {
                    p.send(cmd);
                }
            }
            Cmd::Pause(_) => {
                // 先読み中の予備は動かさない。フェード中はフェードアウト側も一緒に止める/動かす。
                self.send_to(self.active, cmd.clone());
                if let Some(f) = &self.fade {
                    self.send_to(f.out, cmd);
                }
            }
            Cmd::Stop => {
                for p in &self.players {
                    p.send(Cmd::Stop);
                }
            }
            other => {
                if let Some(v) = &self.video {
                    v.send(other.clone());
                }
                for p in &self.players {
                    p.send(other.clone());
                }
            }
        }
    }

    fn send_to(&self, idx: usize, cmd: Cmd) {
        if let Some(p) = self.players.get(idx) {
            p.send(cmd);
        }
    }

    /// ユーザーの音量 × フェードのゲインを各エンジンへ反映する。
    pub fn apply_volumes(&self) {
        let base = self.settings.volume as f32;
        let (g_in, g_out) = match &self.fade {
            Some(f) => {
                let t = (f.started.elapsed().as_secs_f64() / f.dur).clamp(0.0, 1.0);
                // 等パワー: 2曲の音量の二乗和が一定になる
                (((t * std::f64::consts::FRAC_PI_2).sin()) as f32, ((t * std::f64::consts::FRAC_PI_2).cos()) as f32)
            }
            None => (1.0, 0.0),
        };
        if let Some(v) = &self.video {
            v.send(Cmd::VolumeF(base));
        }
        for (i, p) in self.players.iter().enumerate() {
            let g = match &self.fade {
                Some(f) if i == f.out => g_out,
                Some(_) if i == self.active => g_in,
                _ => 1.0,
            };
            p.send(Cmd::VolumeF(base * g));
        }
    }

    pub fn fading(&self) -> bool {
        self.fade.is_some()
    }

    /// この切り替えで使うフェードの長さ (秒)。フェードしないなら None。
    fn fade_for(&self, old: &Track, new: &Track, auto: bool) -> Option<f64> {
        let a = &self.settings.audio;
        if a.crossfade_secs <= 0.0 || a.exclusive || self.players.len() < 2 {
            return None;
        }
        // 排他モードでは2系統を同時に出せないので無効 (上で判定済み)
        if !auto && !a.crossfade_manual {
            return None;
        }
        if a.crossfade_skip_album && old.album_id.is_some() && old.album_id == new.album_id {
            return None;
        }
        let remaining = (self.duration - self.position).max(0.0);
        // 曲がフェード時間の2倍より短い場合は、曲長の半分に短縮
        let new_len = if new.duration_ms > 0 { new.duration_ms as f64 / 2000.0 } else { f64::MAX };
        let f = (a.crossfade_secs as f64).min(new_len).min(remaining);
        (f >= 0.2).then_some(f)
    }

    /// 現在のキュー位置の曲を再生する。再生中なら、設定に応じてクロスフェード/ギャップレスで切り替える。
    pub fn start_current(&mut self, paused: bool, start_secs: f64, cx: &mut Context<Self>) {
        let Some(t) = self.queue.current().cloned() else { return };
        if self.players.is_empty() {
            let msg = self.player_error.clone().unwrap_or_else(|| tr("再生エンジンが利用できません").into());
            self.toast(msg, cx);
            return;
        }
        if t.missing {
            self.toast(kp_core::tf!("ファイルが見つかりません: {}", t.title), cx);
            self.on_error_skip(cx);
            return;
        }
        if t.kind == kp_core::model::MediaKind::Video {
            self.start_video(t, paused, start_secs, cx);
            return;
        }
        // 動画から音楽へ切り替わる場合は、動画エンジンを止める
        let was_video = self.video_active;
        if was_video {
            self.stop_video_engine();
        }
        let fresh = !paused && start_secs < 0.5;
        let transition = fresh && self.loaded && self.playing && !was_video;
        let auto = std::mem::take(&mut self.auto_transition);
        let old = self.now_track.clone();
        let preloaded = fresh && self.preload == Some(t.id) && self.spare().is_some();
        let fade = if transition { old.as_ref().and_then(|o| self.fade_for(o, &t, auto)) } else { None };

        // 進行中のフェードがあれば、先に完了させる
        if self.fade.is_some() {
            self.finish_fade();
        }

        match (fade, self.spare()) {
            (Some(f), Some(spare)) => {
                tracing::info!("切り替え: クロスフェード {f:.1}秒 (先読み={preloaded}) → {}", t.title);
                // クロスフェード: 予備を再生開始して、アクティブを入れ替える
                let out = self.active;
                if preloaded {
                    self.send_to(spare, Cmd::Pause(false));
                } else {
                    self.send_to(spare, Cmd::Load { path: t.path.clone(), start_secs: 0.0, paused: false });
                }
                self.fade = Some(Fade { started: Instant::now(), dur: f, out });
                self.active = spare;
                self.apply_volumes();
            }
            (None, Some(spare)) if preloaded => {
                tracing::info!("切り替え: ギャップレス (先読み済み) → {}", t.title);
                // ギャップレス: 先読み済みの予備へ即座に切り替える
                let out = self.active;
                self.send_to(out, Cmd::Stop);
                self.send_to(spare, Cmd::Pause(false));
                self.active = spare;
                self.apply_volumes();
            }
            _ => {
                if self.fade.is_none() && self.players.len() == 2 {
                    tracing::info!("切り替え: 通常ロード → {}", t.title);
                    // 予備に古い先読みが残っていれば無効にする (次の曲が変わった可能性)
                    self.preload = None;
                }
                self.send(Cmd::Load { path: t.path.clone(), start_secs, paused });
                self.apply_volumes();
            }
        }
        if preloaded {
            self.preload = None;
        }
        self.position = start_secs;
        self.seek_pending = None;
        self.duration = if preloaded { self.spare_duration.take().unwrap_or(t.duration_ms as f64 / 1000.0) } else { t.duration_ms as f64 / 1000.0 };
        self.playing = !paused;
        self.loaded = true;
        self.now_track = Some(t.clone());
        self.last_pos_save = Instant::now();
        if t.id > 0 && !paused {
            let id = t.id;
            self.db(move |db| {
                let _ = db.record_play(id);
            });
        }
        self.persist_queue();
        cx.notify();
    }

    fn finish_fade(&mut self) {
        if let Some(f) = self.fade.take() {
            self.send_to(f.out, Cmd::Stop);
            self.apply_volumes();
        }
    }

    pub fn stop_all(&mut self) {
        if let Some(v) = &self.video {
            v.send(Cmd::Stop);
        }
        self.video_active = false;
        self.fade = None;
        self.preload = None;
        for p in &self.players {
            p.send(Cmd::Stop);
        }
        self.apply_volumes();
    }

    /// 100ms (フェード中は 40ms) ごとに呼ぶ: フェード進行、自動クロスフェード開始、先読み。
    pub fn transport_tick(&mut self, cx: &mut Context<Self>) {
        // フェードの進行
        if let Some(f) = &self.fade {
            if f.started.elapsed().as_secs_f64() >= f.dur {
                self.finish_fade();
            } else {
                self.apply_volumes();
            }
        }
        if !(self.loaded && self.playing) || self.video_active || self.fade.is_some() || self.players.len() < 2 {
            return;
        }
        let remaining = self.duration - self.position;
        if self.duration <= 0.0 {
            return;
        }
        let Some(next) = self.queue.peek_auto_next().cloned() else { return };
        let Some(cur) = self.now_track.clone() else { return };
        // 動画が前後にある場合は先読み・クロスフェードをしない
        if next.kind == kp_core::model::MediaKind::Video || cur.kind == kp_core::model::MediaKind::Video {
            return;
        }

        // 先読み: 終わりが近づいたら予備に次の曲を一時停止で読み込んでおく
        if remaining <= PRELOAD_WITHIN.max(self.settings.audio.crossfade_secs as f64 + 5.0) && self.preload != Some(next.id) && !next.missing {
            if let Some(spare) = self.spare() {
                self.send_to(spare, Cmd::Load { path: next.path.clone(), start_secs: 0.0, paused: true });
                self.preload = Some(next.id);
                self.spare_duration = None;
            }
        }

        // 自動クロスフェード: 終わる少し前に次の曲へ移る
        let a = &self.settings.audio;
        if a.crossfade_secs > 0.0 && self.queue.repeat != Repeat::One {
            let want = (a.crossfade_secs as f64).min(if next.duration_ms > 0 { next.duration_ms as f64 / 2000.0 } else { f64::MAX }).min(self.duration / 2.0);
            if want >= 0.2 && remaining <= want + 0.05 && self.fade_for(&cur, &next, true).is_some() {
                self.auto_transition = true;
                if self.queue.advance_auto().is_some() {
                    self.start_current(false, 0.0, cx);
                }
                self.auto_transition = false;
            }
        }
    }
}

impl AppView {
    pub fn stop_video_engine(&mut self) {
        if let Some(v) = &self.video {
            v.send(Cmd::Stop);
        }
        self.video_active = false;
        self.tracks.clear();
        self.video_menu = None;
        self.exit_fullscreen_pending = self.fullscreen;
    }

    /// 動画を再生する。映像は動画エンジン (専用の mpv) が受け持つ。
    fn start_video(&mut self, t: Track, paused: bool, start_secs: f64, cx: &mut Context<Self>) {
        if self.video.is_none() {
            self.toast(tr("動画エンジンを起動できませんでした"), cx);
            self.on_error_skip(cx);
            return;
        }
        // 音楽側のエンジンは止める (クロスフェード・先読みも破棄)
        self.stop_all_audio();
        // 続きから再生 (前回の位置が 5 秒より後で、終わりまで 10 秒以上あるとき)
        let mut start = start_secs;
        if start < 0.5 {
            if let Some(ms) = self.snap.positions.get(&t.id) {
                let s = *ms as f64 / 1000.0;
                let dur = t.duration_ms as f64 / 1000.0;
                if s > 5.0 && (dur <= 0.0 || s < dur - 10.0) {
                    start = s;
                }
            }
        }
        self.video_active = true;
        self.tracks.clear();
        self.video_menu = None;
        self.reset_video_state();
        // 配信ごとの Referer / User-Agent (IPTV の一覧に書かれたもの)。無ければ既定値へ戻す
        let (referrer, ua) = self.stream_headers.get(&*t.path.to_string_lossy()).cloned().unwrap_or_default();
        self.send(Cmd::Prop("referrer".into(), referrer));
        self.send(Cmd::Prop("user-agent".into(), if ua.is_empty() { "libmpv".into() } else { ua }));
        self.start_seek_thumbs(t.id, t.path.clone());
        self.send(Cmd::Load { path: t.path.clone(), start_secs: start, paused });
        self.apply_volumes();
        self.position = start;
        self.seek_pending = None;
        self.duration = t.duration_ms as f64 / 1000.0;
        self.playing = !paused;
        self.loaded = true;
        self.now_track = Some(t.clone());
        self.last_pos_save = Instant::now();
        self.last_mouse_move = Instant::now();
        if t.id > 0 && !paused {
            let id = t.id;
            self.db(move |db| {
                let _ = db.record_play(id);
            });
        }
        self.persist_queue();
        if !paused {
            self.navigate(Page::Video, cx);
        }
        cx.notify();
    }

    fn stop_all_audio(&mut self) {
        self.fade = None;
        self.preload = None;
        for p in &self.players {
            p.send(Cmd::Stop);
        }
    }
}
