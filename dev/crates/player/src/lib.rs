//! libmpv の薄いラッパー。DLL は実行時に読み込む (無ければ `Player::spawn` がエラーを返す)。
//!
//! mpv のハンドルは専用スレッドだけが触る。UI とは `Cmd` / `Event` のチャネルで会話する。
mod ffi;
pub mod thumbnail;
pub mod video;

use ffi::Mpv;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Video,
    Audio,
    Sub,
}

impl TrackKind {
    pub fn property(self) -> &'static str {
        match self {
            TrackKind::Video => "vid",
            TrackKind::Audio => "aid",
            TrackKind::Sub => "sid",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackInfo {
    pub id: i64,
    pub kind: TrackKind,
    pub title: String,
    pub lang: String,
    pub codec: String,
    pub selected: bool,
    pub external: bool,
}

/// 映像の収め方
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// 画面に収める (黒帯あり)
    Fit,
    /// 画面いっぱいに拡大 (はみ出す部分は切り抜き)
    Crop,
    /// 縦横比を無視して引き伸ばす
    Stretch,
}

#[derive(Debug, Clone)]
pub enum Cmd {
    Load { path: PathBuf, start_secs: f64, paused: bool },
    Pause(bool),
    /// 絶対位置へシーク (秒)
    Seek(f64),
    /// 相対シーク (秒)
    SeekRel(f64),
    /// 0..=100
    Volume(u8),
    Mute(bool),
    /// 0.0..=100.0 (クロスフェード中の細かい音量)
    VolumeF(f32),
    Speed(f64),
    Stop,
    Quit,
    /// 映像/音声/字幕トラックを選ぶ (None = 無効)
    SetTrack { kind: TrackKind, id: Option<i64> },
    /// 外部字幕を追加して選ぶ
    AddSub(PathBuf),
    /// "-1" (元の比率) / "16:9" / "4:3" など
    Aspect(String),
    Fit(Fit),
    /// コマ送り (true) / コマ戻し (false)
    FrameStep(bool),
    /// mpv のプロパティを文字列で設定する (字幕の遅延・映像の補正など)
    Prop(String, String),
    /// mpv のコマンドをそのまま実行する (screenshot-to-file など)
    Raw(Vec<String>),
    /// 詳細情報を取得して `Event::Info` で返す
    QueryInfo,
    /// 映像が HDR (PQ / HLG) か調べて `Event::Hdr` で返す
    QueryHdr,
    /// 音声フィルターチェーン全体を置き換える (例: `@kp:lavfi=[...]`)。空文字で解除。
    SetAf(String),
    /// 実行中のフィルターの値だけを更新する (音切れなし)。失敗したら `fallback` のチェーンで作り直す。
    AfCommand { label: String, target: String, param: String, value: String, fallback: String },
    /// "no" | "track" | "album"
    Replaygain(String),
    /// 出力デバイス一覧を取得して `Event::Devices` で返す
    ListDevices,
    /// "auto" または `wasapi/{...}` などの mpv のデバイス名
    SetDevice(String),
    /// WASAPI 排他モード
    Exclusive(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum EndReason {
    Eof,
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    FileLoaded,
    Position(f64),
    Duration(f64),
    Paused(bool),
    /// 再生が自然に終わった、またはエラーで止まった (手動の Stop / Load による置換では来ない)
    Ended(EndReason),
    /// `AfCommand` が失敗してフィルターを作り直した
    AfFallback(String),
    /// (mpv のデバイス名, 表示名)
    Devices(Vec<(String, String)>),
    /// ファイルを開いたとき (字幕追加時も) のトラック一覧
    Tracks(Vec<TrackInfo>),
    Chapters(Vec<Chapter>),
    /// 詳細情報 (表示名, 値)
    Info(Vec<(String, String)>),
    Hdr(bool),
    /// `Cmd::Raw` が失敗した
    CommandFailed(String),
}

pub struct Player {
    tx: Sender<Cmd>,
    pub events: Receiver<Event>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Player {
    pub fn spawn() -> Result<Player, String> {
        Self::spawn_with(&[])
    }

    /// `extra` は mpv の追加オプション (テスト用に `ao=null` など)。
    pub fn spawn_with(extra: &[(&str, &str)]) -> Result<Player, String> {
        let extra: Vec<(String, String)> = extra.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let (tx, cmd_rx) = channel::<Cmd>();
        let (ev_tx, events) = channel::<Event>();
        let (ready_tx, ready_rx) = channel::<Result<(), String>>();
        let thread = std::thread::Builder::new()
            .name("mpv".into())
            .spawn(move || {
                let mpv = match Mpv::new(&extra) {
                    Ok(m) => {
                        let _ = ready_tx.send(Ok(()));
                        m
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                run(mpv, cmd_rx, ev_tx);
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => Ok(Player { tx, events, thread: Some(thread) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("libmpv の初期化がタイムアウトしました".into()),
        }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(mpv: Mpv, cmd_rx: Receiver<Cmd>, ev_tx: Sender<Event>) {
    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            if handle_cmd(&mpv, cmd, &ev_tx) {
                return;
            }
        }
        if handle_event(&mpv, mpv.wait_event(0.05), &ev_tx) {
            return;
        }
    }
}

/// 終了すべきなら true
pub(crate) fn handle_cmd(mpv: &Mpv, cmd: Cmd, ev_tx: &Sender<Event>) -> bool {
    match cmd {
        Cmd::Quit => return true,
        Cmd::Load { path, start_secs, paused } => {
            let _ = mpv.set_property_string("pause", if paused { "yes" } else { "no" });
            let _ = mpv.set_property_string("start", &if start_secs > 0.5 { format!("{start_secs:.3}") } else { "none".to_string() });
            if let Err(e) = mpv.command(&["loadfile", &path.to_string_lossy(), "replace"]) {
                let _ = ev_tx.send(Event::Ended(EndReason::Error(e)));
            }
        }
        Cmd::Pause(p) => {
            let _ = mpv.set_property_string("pause", if p { "yes" } else { "no" });
        }
        Cmd::Seek(s) => {
            let _ = mpv.command(&["seek", &format!("{s:.3}"), "absolute+exact"]);
        }
        Cmd::SeekRel(s) => {
            let _ = mpv.command(&["seek", &format!("{s:.3}"), "relative+exact"]);
        }
        Cmd::Volume(v) => {
            let _ = mpv.set_property_string("volume", &v.min(100).to_string());
        }
        Cmd::VolumeF(v) => {
            let _ = mpv.set_property_string("volume", &format!("{:.2}", v.clamp(0.0, 200.0)));
        }
        Cmd::Mute(m) => {
            let _ = mpv.set_property_string("mute", if m { "yes" } else { "no" });
        }
        Cmd::Speed(s) => {
            let _ = mpv.set_property_string("speed", &format!("{s:.3}"));
        }
        Cmd::SetAf(chain) => {
            if let Err(e) = mpv.set_property_string("af", &chain) {
                tracing::warn!("af の設定に失敗: {e}");
            }
        }
        Cmd::AfCommand { label, target, param, value, fallback } => {
            if let Err(e) = mpv.command(&["af-command", &label, &param, &value, &target]) {
                let _ = ev_tx.send(Event::AfFallback(e));
                let _ = mpv.set_property_string("af", &fallback);
            }
        }
        Cmd::ListDevices => {
            let list = mpv.get_property_string("audio-device-list").map(|j| parse_devices(&j)).unwrap_or_default();
            let _ = ev_tx.send(Event::Devices(list));
        }
        Cmd::SetDevice(name) => {
            if let Err(e) = mpv.set_property_string("audio-device", &name) {
                tracing::warn!("出力デバイスを切り替えられません {name}: {e}");
            }
        }
        Cmd::Exclusive(on) => {
            let _ = mpv.set_property_string("audio-exclusive", if on { "yes" } else { "no" });
        }
        Cmd::Replaygain(mode) => {
            let _ = mpv.set_property_string("replaygain", &mode);
        }
        Cmd::Stop => {
            let _ = mpv.command(&["stop"]);
        }
        Cmd::SetTrack { kind, id } => {
            let _ = mpv.set_property_string(kind.property(), &id.map(|i| i.to_string()).unwrap_or_else(|| "no".into()));
        }
        Cmd::AddSub(path) => {
            let _ = mpv.command(&["sub-add", &path.to_string_lossy(), "select"]);
            let _ = ev_tx.send(Event::Tracks(read_tracks(mpv)));
        }
        Cmd::Aspect(a) => {
            let _ = mpv.set_property_string("video-aspect-override", &a);
        }
        Cmd::Fit(f) => {
            let (panscan, keep) = match f {
                Fit::Fit => ("0", "yes"),
                Fit::Crop => ("1", "yes"),
                Fit::Stretch => ("0", "no"),
            };
            let _ = mpv.set_property_string("panscan", panscan);
            let _ = mpv.set_property_string("keepaspect", keep);
        }
        Cmd::FrameStep(forward) => {
            let _ = mpv.command(&[if forward { "frame-step" } else { "frame-back-step" }]);
        }
        Cmd::Prop(name, value) => {
            if let Err(e) = mpv.set_property_string(&name, &value) {
                tracing::warn!("プロパティを設定できません {name}={value}: {e}");
            }
        }
        Cmd::Raw(args) => {
            let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            if let Err(e) = mpv.command(&a) {
                tracing::warn!("コマンドに失敗 {args:?}: {e}");
                let _ = ev_tx.send(Event::CommandFailed(e));
            }
        }
        Cmd::QueryHdr => {
            // PQ (HDR10) または HLG のガンマなら HDR
            let g = mpv.get_property_string("video-params/gamma").unwrap_or_default();
            let _ = ev_tx.send(Event::Hdr(g == "pq" || g == "hlg"));
        }
        Cmd::QueryInfo => {
            let _ = ev_tx.send(Event::Info(read_info(mpv)));
        }
    }
    false
}

/// 終了すべきなら true
pub(crate) fn handle_event(mpv: &Mpv, ev: ffi::MpvEvent, ev_tx: &Sender<Event>) -> bool {
    use ffi::MpvEvent;
    match ev {
        MpvEvent::None | MpvEvent::Other => {}
        MpvEvent::Shutdown => return true,
        MpvEvent::FileLoaded => {
            let _ = ev_tx.send(Event::FileLoaded);
            let _ = ev_tx.send(Event::Tracks(read_tracks(mpv)));
            let _ = ev_tx.send(Event::Chapters(read_chapters(mpv)));
        }
        MpvEvent::Position(p) => {
            let _ = ev_tx.send(Event::Position(p));
        }
        MpvEvent::Duration(d) => {
            let _ = ev_tx.send(Event::Duration(d));
        }
        MpvEvent::Paused(p) => {
            let _ = ev_tx.send(Event::Paused(p));
        }
        MpvEvent::EndEof => {
            let _ = ev_tx.send(Event::Ended(EndReason::Eof));
        }
        MpvEvent::EndError(msg) => {
            let _ = ev_tx.send(Event::Ended(EndReason::Error(msg)));
        }
    }
    false
}


#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    pub title: String,
    pub time: f64,
}

/// チャプター一覧 (`chapter-list`)
fn read_chapters(mpv: &Mpv) -> Vec<Chapter> {
    let Some(json) = mpv.get_property_string("chapter-list") else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .filter_map(|(i, c)| {
                    Some(Chapter {
                        title: c.get("title").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).map(String::from).unwrap_or_default(),
                        time: c.get("time")?.as_f64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 再生中メディアの詳細情報 (表示名, 値)。取得できない項目は出さない。
fn read_info(mpv: &Mpv) -> Vec<(String, String)> {
    let get = |p: &str| mpv.get_property_string(p).filter(|s| !s.is_empty());
    let kbps = |p: &str| get(p).and_then(|s| s.parse::<f64>().ok()).filter(|v| *v > 0.0).map(|v| format!("{:.0} kbps", v / 1000.0));
    let mut v: Vec<(String, String)> = vec![];
    let mut add = |k: &str, val: Option<String>| {
        if let Some(x) = val {
            v.push((k.to_string(), x));
        }
    };
    add("コンテナ", get("file-format"));
    add("映像コーデック", get("video-codec"));
    let (w, h) = (get("video-params/w"), get("video-params/h"));
    add("解像度", w.zip(h).map(|(w, h)| format!("{w} × {h}")));
    add("フレームレート", get("container-fps").and_then(|s| s.parse::<f64>().ok()).map(|f| format!("{f:.2} fps")));
    add("映像ビットレート", kbps("video-bitrate"));
    add("ハードウェアデコード", get("hwdec-current").filter(|s| s != "no"));
    add("音声コーデック", get("audio-codec"));
    add("音声ビットレート", kbps("audio-bitrate"));
    add("サンプルレート", get("audio-params/samplerate").map(|s| format!("{s} Hz")));
    add("チャンネル数", get("audio-params/channel-count"));
    add("ドロップしたフレーム (出力)", get("frame-drop-count"));
    add("ドロップしたフレーム (デコード)", get("decoder-frame-drop-count"));
    add("再生速度", get("speed").and_then(|s| s.parse::<f64>().ok()).map(|s| format!("{s:.2}x")));
    v
}
/// 映像・音声・字幕トラックの一覧 (`track-list`)
fn read_tracks(mpv: &Mpv) -> Vec<TrackInfo> {
    let Some(json) = mpv.get_property_string("track-list") else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    let kind = match t.get("type")?.as_str()? {
                        "video" => TrackKind::Video,
                        "audio" => TrackKind::Audio,
                        "sub" => TrackKind::Sub,
                        _ => return None,
                    };
                    // アルバムアートなどの「映像トラック」は除外する
                    if kind == TrackKind::Video && t.get("albumart").and_then(|b| b.as_bool()).unwrap_or(false) {
                        return None;
                    }
                    Some(TrackInfo {
                        id: t.get("id")?.as_i64()?,
                        kind,
                        title: t.get("title").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                        lang: t.get("lang").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                        codec: t.get("codec").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                        selected: t.get("selected").and_then(|b| b.as_bool()).unwrap_or(false),
                        external: t.get("external").and_then(|b| b.as_bool()).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0.6秒の無音WAVを作る。
    fn wav(path: &std::path::Path) {
        let rate = 8000u32;
        let n = (rate as f32 * 0.6) as u32;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n * 2).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 2).to_le_bytes());
        b.extend(std::iter::repeat(0u8).take((n * 2) as usize));
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn plays_to_end() {
        let p = match Player::spawn_with(&[("ao", "null")]) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("skip: {e}");
                return;
            }
        };
        let f = std::env::temp_dir().join("kp_test_silence.wav");
        wav(&f);
        p.send(Cmd::Load { path: f, start_secs: 0.0, paused: false });
        let (mut loaded, mut dur, mut ended) = (false, 0.0, false);
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        while std::time::Instant::now() < deadline && !ended {
            if let Ok(ev) = p.events.recv_timeout(Duration::from_millis(200)) {
                match ev {
                    Event::FileLoaded => loaded = true,
                    Event::Duration(d) => dur = d,
                    Event::Ended(EndReason::Eof) => ended = true,
                    Event::Ended(EndReason::Error(e)) => panic!("error: {e}"),
                    _ => {}
                }
            }
        }
        assert!(loaded, "FileLoaded が来ない");
        assert!((dur - 0.6).abs() < 0.1, "duration={dur}");
        assert!(ended, "EOF が来ない");
    }
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    #[test]
    fn live_filter_updates_do_not_rebuild() {
        let Ok(p) = Player::spawn_with(&[("ao", "null")]) else { return };
        let f = std::env::temp_dir().join("kp_filter_test.wav");
        let mut b = Vec::new();
        let n = 8000u32 * 3;
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n * 2).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 8000u32.to_le_bytes().to_vec(), 16000u32.to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()] {
            b.extend(v);
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 2).to_le_bytes());
        b.extend(std::iter::repeat(0u8).take((n * 2) as usize));
        std::fs::write(&f, b).unwrap();
        let chain = "@kp:lavfi=[volume=volume=0.0dB,equalizer=f=1000:t=o:w=1:g=0.0,acompressor=threshold=0.125:ratio=3.00:attack=10.0:release=200:makeup=1.0000,alimiter=limit=0.97]";
        p.send(Cmd::SetAf(chain.into()));
        p.send(Cmd::Load { path: f, start_secs: 0.0, paused: false });
        std::thread::sleep(Duration::from_millis(600));
        let mk = |target: &str, param: &str, value: &str| Cmd::AfCommand { label: "kp".into(), target: target.into(), param: param.into(), value: value.into(), fallback: chain.into() };
        p.send(mk("Parsed_equalizer_1", "g", "5.0"));
        p.send(mk("Parsed_volume_0", "volume", "3.0dB"));
        for (param, v) in [("threshold", "0.25"), ("ratio", "4.0"), ("attack", "20.0"), ("release", "300"), ("makeup", "2.0")] {
            p.send(mk("Parsed_acompressor_2", param, v));
        }
        std::thread::sleep(Duration::from_millis(500));
        let mut fallbacks = vec![];
        while let Ok(ev) = p.events.try_recv() {
            if let Event::AfFallback(e) = ev {
                fallbacks.push(e);
            }
        }
        assert!(fallbacks.is_empty(), "af-command が失敗: {fallbacks:?}");
    }
}

#[cfg(test)]
mod chain_tests {
    use super::*;
    use kp_core::audio::{AudioSettings, LABEL};
    /// 実際に生成するフィルターチェーンが mpv で有効で、再生が最後まで進み、
    /// 値の更新が (作り直しなしで) 通ることを確認する。
    #[test]
    fn generated_chain_plays_and_updates_live() {
        let Ok(p) = Player::spawn_with(&[("ao", "null")]) else { return };
        let mut a = AudioSettings::default();
        a.eq.enabled = true;
        a.eq.bands = [6.0, 5.0, 4.0, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, -3.0];
        a.eq.preamp = -2.0;
        a.comp.enabled = true;
        let chain = a.chain();
        eprintln!("{}", chain.text);
        // 無音の 1 秒 WAV
        let f = std::env::temp_dir().join("kp_app_chain.wav");
        let n = 8000u32;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n * 2).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 8000u32.to_le_bytes().to_vec(), 16000u32.to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec(), 16u16.to_le_bytes().to_vec()] {
            b.extend(v);
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(n * 2).to_le_bytes());
        b.extend(std::iter::repeat(0u8).take((n * 2) as usize));
        std::fs::write(&f, b).unwrap();

        p.send(Cmd::SetAf(chain.text.clone()));
        p.send(Cmd::Load { path: f, start_secs: 0.0, paused: false });
        std::thread::sleep(Duration::from_millis(900));
        for (target, param, value) in [
            (format!("Parsed_volume_{}", chain.pre.unwrap()), "volume", "1.0dB".to_string()),
            (format!("Parsed_equalizer_{}", chain.eq0.unwrap() + 9), "g", "2.5".to_string()),
            (format!("Parsed_acompressor_{}", chain.comp.unwrap()), "ratio", "6.00".to_string()),
        ] {
            p.send(Cmd::AfCommand { label: LABEL.into(), target, param: param.into(), value, fallback: chain.text.clone() });
        }
        let (mut fallback, mut ended) = (false, false);
        let deadline = std::time::Instant::now() + Duration::from_secs(6);
        while std::time::Instant::now() < deadline && !ended {
            if let Ok(ev) = p.events.recv_timeout(Duration::from_millis(100)) {
                match ev {
                    Event::AfFallback(e) => {
                        eprintln!("fallback: {e}");
                        fallback = true
                    }
                    Event::Ended(EndReason::Eof) => ended = true,
                    Event::Ended(EndReason::Error(e)) => panic!("再生エラー: {e}"),
                    _ => {}
                }
            }
        }
        assert!(ended, "フィルター付きで最後まで再生できない");
        assert!(!fallback, "af-command が失敗した");
    }
}

/// `audio-device-list` (JSON) → (name, description)
pub fn parse_devices(json: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return vec![] };
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| Some((d.get("name")?.as_str()?.to_string(), d.get("description").and_then(|s| s.as_str()).unwrap_or("").to_string())))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod device_tests {
    use super::*;

    #[test]
    fn lists_devices() {
        let Ok(p) = Player::spawn_with(&[("ao", "null")]) else { return };
        p.send(Cmd::ListDevices);
        // 他のエンジンが同時に動いていても拾えるよう、Devices が来るまで待つ
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let ev = p.events.recv_timeout(Duration::from_secs(1));
            match ev {
                Ok(Event::Devices(d)) => {
                    assert!(d.iter().any(|(n, _)| n == "auto"), "auto が無い: {d:?}");
                    break;
                }
                _ if std::time::Instant::now() > deadline => panic!("Devices が来ない"),
                _ => {}
            }
        }
    }

    #[test]
    fn parses_json() {
        let d = parse_devices(r#"[{"name":"auto","description":"Autoselect device"},{"name":"wasapi/{x}","description":"Speakers"}]"#);
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].1, "Speakers");
    }
}

#[cfg(test)]
mod render_bench {
    use super::ffi::Mpv;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    static WOKE: AtomicBool = AtomicBool::new(false);
    unsafe extern "C" fn wake(_: *mut std::ffi::c_void) {
        WOKE.store(true, Ordering::Release);
    }

    pub fn bench_pub(src: &str, w: u32, h: u32, hwdec: &str) -> Option<(f64, f64)> {
        bench(src, w, h, hwdec)
    }

    fn bench(src: &str, w: u32, h: u32, hwdec: &str) -> Option<(f64, f64)> {
        let m = Mpv::new(&[("vo".into(), "libmpv".into()), ("vid".into(), "auto".into()), ("ao".into(), "null".into()), ("hwdec".into(), hwdec.into()), ("sw-fast".into(), "yes".into()), ("untimed".into(), "yes".into()), ("video-sync".into(), "desync".into())]).ok()?;
        let ctx = m.create_render_ctx(wake, std::ptr::null_mut()).ok()?;
        m.command(&["loadfile", src, "replace"]).ok()?;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let (mut frames, mut total) = (0u32, Duration::ZERO);
        let cpu0 = crate::process_cpu_secs();
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(5) {
            let _ = m.wait_event(0.0);
            if WOKE.swap(false, Ordering::AcqRel) || ctx.has_new_frame() {
                if ctx.has_new_frame() {
                    let t = Instant::now();
                    if ctx.render(w, h, &mut buf).is_ok() {
                        total += t.elapsed();
                        frames += 1;
                    }
                    ctx.report_swap();
                }
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let cpu = (crate::process_cpu_secs() - cpu0) / 5.0 * 100.0;
        eprintln!("  process CPU: {cpu:.0}% of one core");
        drop(ctx);
        Some((frames as f64 / 5.0, if frames > 0 { total.as_secs_f64() * 1000.0 / frames as f64 } else { 0.0 }))
    }

}

#[cfg(test)]
mod render_bench_file {
    #[test]
    fn software_render_real_file() {
        let Ok(f) = std::env::var("KP_BENCH_FILE") else { return };
        for (w, h, hw) in [(1280u32, 720u32, "no"), (1920, 1080, "no"), (1920, 1080, "auto-copy")] {
            match super::render_bench::bench_pub(&f, w, h, hw) {
                Some((fps, ms)) => eprintln!("RESULT {w}x{h} hwdec={hw}: {fps:.1} fps (untimed), {ms:.2} ms/frame"),
                None => eprintln!("RESULT unavailable"),
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn process_cpu_secs() -> f64 {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Ft {
        lo: u32,
        hi: u32,
    }
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(h: isize, c: *mut Ft, e: *mut Ft, k: *mut Ft, u: *mut Ft) -> i32;
    }
    let (mut c, mut e, mut k, mut u) = (Ft::default(), Ft::default(), Ft::default(), Ft::default());
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    let t = |f: Ft| ((f.hi as u64) << 32 | f.lo as u64) as f64 / 1e7;
    t(k) + t(u)
}
