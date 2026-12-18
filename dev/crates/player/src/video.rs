//! 動画再生用のエンジン。libmpv の描画 API (ソフトウェア) で映像をメモリ上のフレームとして受け取る。
//!
//! 映像合成の方式 (spec 7.4) は「B. フレーム転送」を採用した。UI 側が欲しいサイズ
//! (`set_target`) で mpv に描画させ、できた BGRA フレームを UI が画像として描く。
//! 字幕もフレームに焼き込まれるので、操作 UI を映像の上に自由に重ねられる。
use crate::ffi::Mpv;
use crate::{handle_cmd, handle_event, Cmd, Event};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct VideoFrame {
    pub w: u32,
    pub h: u32,
    /// B, G, R, A (A は常に 255)
    pub bgra: Vec<u8>,
    pub seq: u64,
}

#[derive(Default)]
struct Shared {
    frame: Mutex<Option<VideoFrame>>,
    target: Mutex<(u32, u32)>,
}

pub struct VideoPlayer {
    tx: Sender<Cmd>,
    pub events: Receiver<Event>,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

unsafe extern "C" fn no_wake(_: *mut std::ffi::c_void) {}

impl VideoPlayer {
    pub fn spawn() -> Result<VideoPlayer, String> {
        Self::spawn_with(&[])
    }

    pub fn spawn_with(extra: &[(&str, &str)]) -> Result<VideoPlayer, String> {
        let extra: Vec<(String, String)> = extra.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let (tx, cmd_rx) = channel::<Cmd>();
        let (ev_tx, events) = channel::<Event>();
        let (ready_tx, ready_rx) = channel::<Result<(), String>>();
        let shared = Arc::new(Shared::default());
        let sh = shared.clone();
        let thread = std::thread::Builder::new()
            .name("mpv-video".into())
            .spawn(move || {
                let mut opts: Vec<(String, String)> = [
                    ("vo", "libmpv"),
                    ("vid", "auto"),
                    ("audio-display", "no"),
                    // ハードウェアデコード (失敗時は mpv が自動でソフトウェアに切り替える)
                    ("hwdec", "auto-copy"),
                    ("sub-auto", "fuzzy"),
                    ("sid", "auto"),
                    ("slang", "jpn,ja,jp,eng,en"),
                    ("sub-font", "Yu Gothic UI"),
                    ("osd-level", "0"),
                    // 止まっている配信で長く待たないよう、通信のタイムアウトを短くする
                    ("network-timeout", "10"),
                    ("sub-ass-override", "no"),
                ]
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
                opts.extend(extra);
                let mpv = match Mpv::new(&opts) {
                    Ok(m) => m,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let ctx = match mpv.create_render_ctx(no_wake, std::ptr::null_mut()) {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(()));
                let mut last_size = (0u32, 0u32);
                let mut seq = 0u64;
                // 表示先がない (動画を出していない) ときは、待ち時間を長くして CPU を使わない
                let mut wait = 0.05f64;
                loop {
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        if handle_cmd(&mpv, cmd, &ev_tx) {
                            return;
                        }
                    }
                    if handle_event(&mpv, mpv.wait_event(wait), &ev_tx) {
                        return;
                    }
                    let (tw, th) = *sh.target.lock().unwrap();
                    wait = if tw == 0 || th == 0 { 0.05 } else { 0.004 };
                    if tw == 0 || th == 0 {
                        continue;
                    }
                    // update() はフラグを消費するので 1 回だけ呼ぶ
                    let new_frame = ctx.has_new_frame();
                    if new_frame || (tw, th) != last_size {
                        let mut buf = vec![0u8; (tw * th * 4) as usize];
                        if ctx.render(tw, th, &mut buf).is_ok() {
                            for px in buf.chunks_exact_mut(4) {
                                px[3] = 255;
                            }
                            seq += 1;
                            last_size = (tw, th);
                            *sh.frame.lock().unwrap() = Some(VideoFrame { w: tw, h: th, bgra: buf, seq });
                        }
                        ctx.report_swap();
                    }
                }
                // ctx → mpv の順に drop される (宣言と逆順)
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => Ok(VideoPlayer { tx, events, shared, thread: Some(thread) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("動画エンジンの初期化がタイムアウトしました".into()),
        }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    /// 映像を描画してほしいピクセルサイズ
    pub fn set_target(&self, w: u32, h: u32) {
        *self.shared.target.lock().unwrap() = (w.max(2) & !1, h.max(2) & !1);
    }

    /// 新しいフレームがあれば取り出す
    pub fn take_frame(&self) -> Option<VideoFrame> {
        self.shared.frame.lock().unwrap().take()
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_frames_and_lists_tracks() {
        let Ok(p) = VideoPlayer::spawn_with(&[("ao", "null"), ("hwdec", "no")]) else { return };
        p.set_target(640, 360);
        p.send(Cmd::Load { path: "av://lavfi:testsrc2=size=1280x720:rate=30:duration=2".into(), start_secs: 0.0, paused: false });
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let (mut frames, mut last_seq, mut tracks, mut bright) = (0, 0, vec![], false);
        while std::time::Instant::now() < deadline && frames < 20 {
            if let Some(f) = p.take_frame() {
                assert_eq!((f.w, f.h), (640, 360));
                assert!(f.bgra.chunks_exact(4).all(|px| px[3] == 255));
                // 映像が真っ黒でない
                bright |= f.bgra.iter().step_by(4).any(|b| *b > 30);
                assert!(f.seq > last_seq);
                last_seq = f.seq;
                frames += 1;
            }
            while let Ok(ev) = p.events.try_recv() {
                if let Event::Tracks(t) = ev {
                    tracks = t;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(frames >= 20, "フレームが少ない: {frames}");
        assert!(bright, "すべてのフレームが真っ黒");
        assert!(tracks.iter().any(|t| t.kind == crate::TrackKind::Video), "映像トラックが見つからない: {tracks:?}");
    }
}

#[cfg(test)]
mod adjust_tests {
    use super::*;

    fn mean_luma(f: &VideoFrame) -> f64 {
        let n = (f.w * f.h) as usize;
        f.bgra.chunks_exact(4).map(|p| (p[0] as u64 + p[1] as u64 + p[2] as u64) as f64 / 3.0).sum::<f64>() / n as f64
    }

    fn latest_frame(p: &VideoPlayer, ms: u64) -> Option<VideoFrame> {
        let end = std::time::Instant::now() + Duration::from_millis(ms);
        let mut last = None;
        while std::time::Instant::now() < end {
            if let Some(f) = p.take_frame() {
                last = Some(f);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        last
    }

    /// 映像の補正 (vf の eq フィルター。brightness プロパティは SW 描画に効かないため vf を使う) が描画結果に効くこと、情報とチャプター取得が動くことを確認する
    #[test]
    fn brightness_property_changes_output_and_info_works() {
        let Ok(p) = VideoPlayer::spawn_with(&[("ao", "null"), ("hwdec", "no")]) else { return };
        p.set_target(320, 180);
        p.send(Cmd::Load { path: "av://lavfi:testsrc2=size=640x360:rate=30:duration=20".into(), start_secs: 0.0, paused: false });
        let base = latest_frame(&p, 1200).map(|f| mean_luma(&f)).expect("フレーム");
        p.send(Cmd::Prop("vf".into(), "@kpv:lavfi=[eq=brightness=0.3:contrast=1.0:saturation=1.0:gamma=1.0]".into()));
        let bright = latest_frame(&p, 1200).map(|f| mean_luma(&f)).expect("フレーム");
        assert!(bright > base + 5.0, "明るさが効いていない: {base} → {bright}");
        p.send(Cmd::Prop("vf".into(), "".into()));
        p.send(Cmd::QueryInfo);
        let mut info = vec![];
        let end = std::time::Instant::now() + Duration::from_secs(3);
        while std::time::Instant::now() < end && info.is_empty() {
            while let Ok(ev) = p.events.try_recv() {
                if let Event::Info(i) = ev {
                    info = i;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(info.iter().any(|(k, _)| k == "映像コーデック" || k == "解像度"), "情報が取れない: {info:?}");
    }

    #[test]
    fn rotate_and_deinterlace_properties_are_accepted() {
        let Ok(p) = VideoPlayer::spawn_with(&[("ao", "null"), ("hwdec", "no")]) else { return };
        p.set_target(320, 180);
        p.send(Cmd::Load { path: "av://lavfi:testsrc2=size=640x360:rate=30:duration=5".into(), start_secs: 0.0, paused: false });
        let a = latest_frame(&p, 800).expect("フレーム");
        p.send(Cmd::Prop("video-rotate".into(), "90".into()));
        p.send(Cmd::Prop("deinterlace".into(), "yes".into()));
        let b = latest_frame(&p, 1000).expect("回転後もフレームが出る");
        // 回転すると画面の中身が変わる
        assert_ne!(a.bgra, b.bgra, "回転が効いていない");
    }
}

#[cfg(test)]
mod screenshot_tests {
    use super::*;

    #[test]
    fn screenshot_and_ab_loop_work() {
        let Ok(p) = VideoPlayer::spawn_with(&[("ao", "null"), ("hwdec", "no")]) else { return };
        p.set_target(320, 180);
        p.send(Cmd::Load { path: "av://lavfi:testsrc2=size=640x360:rate=30:duration=20".into(), start_secs: 0.0, paused: false });
        std::thread::sleep(Duration::from_millis(1200));
        let out = std::env::temp_dir().join("kp_shot_test.png");
        let _ = std::fs::remove_file(&out);
        p.send(Cmd::Raw(vec!["screenshot-to-file".into(), out.to_string_lossy().into_owned(), "video".into()]));
        let end = std::time::Instant::now() + Duration::from_secs(4);
        while std::time::Instant::now() < end && !out.exists() {
            while p.events.try_recv().is_ok() {}
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(out.exists(), "スクリーンショットが保存されない");
        std::thread::sleep(Duration::from_millis(500)); // 書き込み完了を待つ
        assert!(std::fs::metadata(&out).unwrap().len() > 1000);
        // A-B リピート: 1.0〜2.0 秒を繰り返す → 位置が 2.2 秒を超えない
        p.send(Cmd::Prop("ab-loop-a".into(), "1.0".into()));
        p.send(Cmd::Prop("ab-loop-b".into(), "2.0".into()));
        p.send(Cmd::Seek(1.0));
        let mut max_pos: f64 = 0.0;
        let end = std::time::Instant::now() + Duration::from_secs(4);
        while std::time::Instant::now() < end {
            while let Ok(ev) = p.events.try_recv() {
                if let Event::Position(x) = ev {
                    max_pos = max_pos.max(x);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(max_pos < 2.5, "A-B リピートされていない: max {max_pos}");
    }
}

#[cfg(test)]
mod hdr_tests {
    use super::*;

    fn mean_luma(f: &VideoFrame) -> f64 {
        let n = (f.w * f.h) as usize;
        f.bgra.chunks_exact(4).map(|p| (p[0] as u64 + p[1] as u64 + p[2] as u64) as f64 / 3.0).sum::<f64>() / n as f64
    }

    fn latest(p: &VideoPlayer, ms: u64) -> Option<VideoFrame> {
        let end = std::time::Instant::now() + Duration::from_millis(ms);
        let mut last = None;
        while std::time::Instant::now() < end {
            if let Some(f) = p.take_frame() {
                last = Some(f);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        last
    }

    const HDR_SRC: &str = "av://lavfi:testsrc2=size=640x360:rate=30:duration=30,format=yuv420p10le,setparams=colorspace=bt2020nc:color_primaries=bt2020:color_trc=smpte2084:range=tv";
    pub const TONEMAP_VF: &str = "@kph:lavfi=[zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p]";

    /// PQ (HDR10) の映像を、トーンマッピング用のフィルターで SDR に直せること
    #[test]
    fn hdr_is_detected_and_tone_mapped() {
        let Ok(p) = VideoPlayer::spawn_with(&[("ao", "null"), ("hwdec", "no")]) else { return };
        p.set_target(320, 180);
        p.send(Cmd::Load { path: HDR_SRC.into(), start_secs: 0.0, paused: false });
        let raw = latest(&p, 1500).map(|f| mean_luma(&f)).expect("フレーム");
        p.send(Cmd::QueryHdr);
        let mut hdr = None;
        let end = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < end && hdr.is_none() {
            while let Ok(ev) = p.events.try_recv() {
                if let Event::Hdr(h) = ev {
                    hdr = Some(h);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(hdr, Some(true), "PQ を HDR と判定できない");
        p.send(Cmd::Prop("vf".into(), TONEMAP_VF.into()));
        let mapped = latest(&p, 1500).map(|f| mean_luma(&f)).expect("トーンマップ後もフレームが出る");
        eprintln!("HDR 未処理 {raw:.1} → トーンマップ後 {mapped:.1}");
        assert!((mapped - raw).abs() > 8.0, "トーンマップが効いていない: {raw} → {mapped}");
    }
}

#[cfg(test)]
mod network_probe {
    use super::*;

    /// 手動確認用: `KP_TEST_URLS` に改行区切りの URL を渡すと、それぞれ映像が出るか調べる
    #[test]
    fn probe_stream_urls() {
        let Ok(urls) = std::env::var("KP_TEST_URLS") else { return };
        for url in urls.lines().map(str::trim).filter(|u| !u.is_empty()) {
            let Ok(p) = VideoPlayer::spawn_with(&[("ao", "null"), ("hwdec", "no")]) else { return };
            p.set_target(320, 180);
            p.send(Cmd::Load { path: url.into(), start_secs: 0.0, paused: false });
            let end = std::time::Instant::now() + Duration::from_secs(12);
            let (mut frames, mut err) = (0, None);
            while std::time::Instant::now() < end && frames < 30 {
                if p.take_frame().is_some() {
                    frames += 1;
                }
                while let Ok(ev) = p.events.try_recv() {
                    if let Event::Ended(crate::EndReason::Error(e)) = ev {
                        err = Some(e);
                    }
                }
                if err.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            eprintln!("PROBE {} frames={} err={:?} :: {}", if frames >= 30 { "OK  " } else { "FAIL" }, frames, err, url.chars().take(80).collect::<String>());
        }
    }
}
