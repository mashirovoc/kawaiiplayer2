//! Discord のアクティビティ表示 (Rich Presence)。
//! Discord が起動していなくても本体は正常に動き、一定間隔で再接続を試みる。
use discord_rich_presence::activity::{Activity, ActivityType, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    /// 動画なら Watching、音楽なら Listening
    pub watching: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub paused: bool,
    /// 一時停止中の表示 (翻訳済みの文字列を呼び出し側が渡す)
    pub paused_text: String,
    pub position_secs: f64,
    pub duration_secs: f64,
}

enum Msg {
    Configure { enabled: bool, client_id: String },
    Update(Presence),
    Clear,
    Quit,
}

pub struct Discord {
    tx: Sender<Msg>,
}

const RECONNECT_EVERY: Duration = Duration::from_secs(15);

impl Discord {
    pub fn spawn() -> Discord {
        let (tx, rx) = channel::<Msg>();
        std::thread::Builder::new()
            .name("discord".into())
            .spawn(move || {
                let (mut enabled, mut client_id) = (false, String::new());
                let mut client: Option<DiscordIpcClient> = None;
                let mut want: Option<Presence> = None;
                let mut dirty = false;
                let mut last_try: Option<Instant> = None;
                loop {
                    match rx.recv_timeout(Duration::from_secs(2)) {
                        Ok(Msg::Configure { enabled: e, client_id: c }) => {
                            if c != client_id || !e {
                                if let Some(mut cl) = client.take() {
                                    let _ = cl.clear_activity();
                                    let _ = cl.close();
                                }
                            }
                            enabled = e;
                            client_id = c;
                            last_try = None;
                            dirty = true;
                        }
                        Ok(Msg::Update(p)) => {
                            want = Some(p);
                            dirty = true;
                        }
                        Ok(Msg::Clear) => {
                            want = None;
                            dirty = true;
                        }
                        Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => {
                            if let Some(mut cl) = client.take() {
                                let _ = cl.clear_activity();
                                let _ = cl.close();
                            }
                            return;
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    if !enabled || client_id.trim().is_empty() {
                        continue;
                    }
                    // 未接続なら間隔を空けて再接続
                    if client.is_none() && want.is_some() && last_try.map(|t| t.elapsed() >= RECONNECT_EVERY).unwrap_or(true) {
                        last_try = Some(Instant::now());
                        let mut c = DiscordIpcClient::new(client_id.trim());
                        if c.connect().is_ok() {
                            client = Some(c);
                            dirty = true;
                        }
                    }
                    if let (true, Some(c)) = (dirty, client.as_mut()) {
                        let r = match &want {
                            Some(p) => c.set_activity(build(p)),
                            None => c.clear_activity(),
                        };
                        match r {
                            Ok(()) => dirty = false,
                            Err(_) => {
                                // 切断された (Discord が終了した等)。次の周期で再接続する
                                client = None;
                                last_try = Some(Instant::now());
                            }
                        }
                    }
                }
            })
            .expect("discord thread");
        Discord { tx }
    }

    pub fn configure(&self, enabled: bool, client_id: &str) {
        let _ = self.tx.send(Msg::Configure { enabled, client_id: client_id.to_string() });
    }

    pub fn update(&self, p: Presence) {
        let _ = self.tx.send(Msg::Update(p));
    }

    pub fn clear(&self) {
        let _ = self.tx.send(Msg::Clear);
    }
}

impl Drop for Discord {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Quit);
    }
}

fn build(p: &Presence) -> Activity<'_> {
    let mut a = Activity::new().details(p.title.as_str()).activity_type(if p.watching { ActivityType::Watching } else { ActivityType::Listening });
    let state = if p.paused {
        p.paused_text.clone()
    } else if !p.artist.is_empty() {
        p.artist.clone()
    } else {
        p.album.clone()
    };
    if !state.is_empty() {
        a = a.state(state);
    }
    // 経過/残り時間: 再生中だけ。開始時刻 = 今 - 経過、終了時刻 = 開始 + 長さ
    if !p.paused {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let start = now - p.position_secs as i64;
        let mut t = Timestamps::new().start(start);
        if p.duration_secs > 0.0 {
            t = t.end(start + p.duration_secs as i64);
        }
        a = a.timestamps(t);
    }
    a
}

/// アプリに組み込む Discord の Application ID (Client ID)。
/// Developer Portal で作成したアプリケーションの ID で、秘密情報ではない。
/// 既定は kawaiiplayer2 用に作成したアプリケーションの ID。ビルド時に環境変数 `KP_DISCORD_CLIENT_ID` で差し替えられる。
pub const EMBEDDED_CLIENT_ID: &str = match option_env!("KP_DISCORD_CLIENT_ID") {
    Some(v) => v,
    None => "1577346172392050708",
};

/// 実際に使う Client ID。設定ファイルの `discord_client_id` (開発者向けの上書き) があればそれを、なければ組み込みの値。
pub fn client_id(override_id: &str) -> &str {
    let o = override_id.trim();
    if o.is_empty() { EMBEDDED_CLIENT_ID } else { o }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_id_is_set() {
        assert_eq!(client_id(""), EMBEDDED_CLIENT_ID);
        assert!(!EMBEDDED_CLIENT_ID.is_empty());
        assert_eq!(client_id("123"), "123");
    }

    /// Discord が起動していれば、実際に接続してアクティビティを送れることを確認する (起動していなければ何もしない)。
    #[test]
    fn connects_if_discord_is_running() {
        let mut c = DiscordIpcClient::new(EMBEDDED_CLIENT_ID);
        match c.connect() {
            Ok(()) => {
                let p = Presence { watching: false, title: "テスト曲".into(), artist: "テスト".into(), album: String::new(), paused: false, paused_text: "Paused".into(), position_secs: 5.0, duration_secs: 120.0 };
                let r = c.set_activity(build(&p));
                eprintln!("Discord に接続できた。set_activity = {:?}", r.as_ref().map(|_| ()).map_err(|e| e.to_string()));
                assert!(r.is_ok());
                let _ = c.clear_activity();
                let _ = c.close();
            }
            Err(e) => eprintln!("Discord に接続できない (未起動?): {e}"),
        }
    }
}
