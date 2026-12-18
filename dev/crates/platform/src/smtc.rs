//! メディアキーと Windows のメディアコントロール (SMTC)。
use crate::PlatformEvent;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};
use std::sync::mpsc::Sender;
use std::time::Duration;

pub struct Smtc {
    controls: MediaControls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    Stopped,
}

impl Smtc {
    /// `hwnd` はメインウィンドウのハンドル
    pub fn new(hwnd: isize, tx: Sender<PlatformEvent>) -> Result<Smtc, String> {
        let mut controls = MediaControls::new(PlatformConfig { dbus_name: "kawaiiplayer2", display_name: "kawaiiplayer2", hwnd: Some(hwnd as *mut std::ffi::c_void) }).map_err(|e| format!("{e:?}"))?;
        controls
            .attach(move |ev| {
                let e = match ev {
                    MediaControlEvent::Play => PlatformEvent::Play,
                    MediaControlEvent::Pause => PlatformEvent::Pause,
                    MediaControlEvent::Toggle => PlatformEvent::Toggle,
                    MediaControlEvent::Next => PlatformEvent::Next,
                    MediaControlEvent::Previous => PlatformEvent::Prev,
                    MediaControlEvent::Stop => PlatformEvent::Stop,
                    MediaControlEvent::SetPosition(MediaPosition(d)) => PlatformEvent::SeekTo(d.as_secs_f64()),
                    MediaControlEvent::SeekBy(dir, d) => PlatformEvent::SeekBy(if matches!(dir, SeekDirection::Backward) { -d.as_secs_f64() } else { d.as_secs_f64() }),
                    MediaControlEvent::Seek(dir) => PlatformEvent::SeekBy(if matches!(dir, SeekDirection::Backward) { -10.0 } else { 10.0 }),
                    MediaControlEvent::Raise => PlatformEvent::ShowWindow,
                    MediaControlEvent::Quit => PlatformEvent::Quit,
                    _ => return,
                };
                let _ = tx.send(e);
            })
            .map_err(|e| format!("{e:?}"))?;
        Ok(Smtc { controls })
    }

    pub fn set_metadata(&mut self, title: &str, artist: &str, album: &str, duration_secs: f64, cover: Option<&std::path::Path>) {
        // ロック画面やメディアオーバーレイに出すサムネイル (file:// の URL にする)
        // souvlaki は "file://" の後ろを、そのまま Windows のパスとして開く (エンコードや / への置換は不要)
        let url = cover.filter(|p| p.exists()).map(|p| format!("file://{}", p.to_string_lossy().trim_start_matches(r"\\?\").replace('/', "\\")));
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(title),
            artist: (!artist.is_empty()).then_some(artist),
            album: (!album.is_empty()).then_some(album),
            cover_url: url.as_deref(),
            duration: (duration_secs > 0.0).then(|| Duration::from_secs_f64(duration_secs)),
        });
    }

    pub fn set_playback(&mut self, state: PlaybackState, position_secs: f64) {
        let progress = Some(MediaPosition(Duration::from_secs_f64(position_secs.max(0.0))));
        let _ = self.controls.set_playback(match state {
            PlaybackState::Playing => MediaPlayback::Playing { progress },
            PlaybackState::Paused => MediaPlayback::Paused { progress },
            PlaybackState::Stopped => MediaPlayback::Stopped,
        });
    }
}
