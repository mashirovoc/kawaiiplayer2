//! サウンド設定 (EQ・コンプレッサー) と、mpv の音声フィルターチェーンへの変換。
//! 処理順: ReplayGain → イコライザー → コンプレッサー → リミッター → 音量
use serde::{Deserialize, Serialize};

pub const EQ_FREQS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const EQ_PRESETS: [(&str, [f32; 10]); 7] = [
    ("フラット", [0.0; 10]),
    ("ロック", [4.0, 3.0, 2.0, 0.5, -1.0, -0.5, 1.5, 3.0, 4.0, 4.5]),
    ("ポップ", [-1.0, 1.0, 3.0, 4.0, 3.0, 0.5, -1.0, -1.0, 1.0, 1.5]),
    ("ジャズ", [3.0, 2.0, 1.0, 2.0, -1.5, -1.5, 0.0, 1.0, 2.0, 3.0]),
    ("クラシック", [3.5, 2.5, 1.5, 1.0, -0.5, -0.5, 0.0, 1.5, 2.5, 3.5]),
    ("低音強調", [6.0, 5.0, 4.0, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("ボーカル強調", [-2.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.5, 2.0, 0.0, -1.0]),
];

/// (名前, スレッショルド dB, レシオ, アタック ms, リリース ms, メイクアップ dB)
pub const COMP_PRESETS: [(&str, f32, f32, f32, f32, f32); 3] = [
    ("弱", -18.0, 2.0, 20.0, 250.0, 0.0),
    ("中", -24.0, 4.0, 10.0, 200.0, 3.0),
    ("夜間モード", -34.0, 8.0, 5.0, 150.0, 8.0),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eq {
    pub enabled: bool,
    pub preamp: f32,
    pub bands: [f32; 10],
}

impl Default for Eq {
    fn default() -> Self {
        Eq { enabled: false, preamp: 0.0, bands: [0.0; 10] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comp {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

impl Default for Comp {
    fn default() -> Self {
        Comp { enabled: false, threshold_db: -18.0, ratio: 3.0, attack_ms: 10.0, release_ms: 200.0, makeup_db: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserPreset {
    pub name: String,
    pub preamp: f32,
    pub bands: [f32; 10],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub eq: Eq,
    pub comp: Comp,
    pub user_presets: Vec<UserPreset>,
    /// "no" | "track" | "album"
    pub replaygain: String,
    /// mpv の出力デバイス名。空なら自動 (既定のデバイスに追従)
    pub device: String,
    /// クロスフェードの長さ (秒)。0 ならギャップレス再生
    pub crossfade_secs: f32,
    /// 手動スキップでも適用する
    pub crossfade_manual: bool,
    /// 同じアルバムの連続曲には適用しない (ギャップレス)
    pub crossfade_skip_album: bool,
    /// WASAPI 排他モード
    pub exclusive: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        AudioSettings {
            eq: Eq::default(),
            comp: Comp::default(),
            user_presets: vec![],
            replaygain: String::new(),
            device: String::new(),
            exclusive: false,
            crossfade_secs: 0.0,
            crossfade_manual: true,
            crossfade_skip_album: true,
        }
    }
}

/// 組み立てたチェーンと、実行中に値だけ更新するための位置情報。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain {
    pub text: String,
    /// プリアンプ (volume) の Parsed_volume_N
    pub pre: Option<usize>,
    /// 1 本目のイコライザーの添字 (以降 10 本連続)
    pub eq0: Option<usize>,
    pub comp: Option<usize>,
}

pub const LABEL: &str = "kp";

impl AudioSettings {
    pub fn replaygain_mode(&self) -> &str {
        if self.replaygain.is_empty() { "no" } else { &self.replaygain }
    }

    pub fn chain(&self) -> Chain {
        let mut f: Vec<String> = vec![];
        let mut c = Chain::default();
        // イコライザーは周波数がナイキストを超えると不正な状態になり、mpv が異常終了することがある。
        // 低いサンプルレートの曲 (22.05kHz 以下など) は先に 44.1kHz 以上へ変換しておく。
        let needs_rate_guard = self.eq.enabled;
        if needs_rate_guard {
            f.push("aformat=sample_rates=44100|48000|88200|96000|176400|192000".to_string());
        }
        if self.eq.enabled {
            c.pre = Some(f.len());
            f.push(format!("volume=volume={:.1}dB", self.eq.preamp));
            c.eq0 = Some(f.len());
            for (freq, g) in EQ_FREQS.iter().zip(self.eq.bands.iter()) {
                f.push(format!("equalizer=f={freq}:t=o:w=1:g={g:.1}"));
            }
        }
        if self.comp.enabled {
            c.comp = Some(f.len());
            let k = &self.comp;
            f.push(format!(
                "acompressor=threshold={:.6}:ratio={:.2}:attack={:.1}:release={:.0}:makeup={:.4}",
                db_to_lin(k.threshold_db),
                k.ratio,
                k.attack_ms,
                k.release_ms,
                db_to_lin(k.makeup_db)
            ));
        }
        if !f.is_empty() {
            // 音量(mpv)の前でクリップしないようリミッターを入れる
            f.push("alimiter=limit=0.97".to_string());
            c.text = format!("@{LABEL}:lavfi=[{}]", f.join(","));
        }
        c
    }

    pub fn eq_preset_name(&self) -> Option<String> {
        if self.eq.preamp != 0.0 {
            return None;
        }
        EQ_PRESETS.iter().find(|(_, b)| *b == self.eq.bands).map(|(n, _)| n.to_string()).or_else(|| {
            self.user_presets.iter().find(|p| p.preamp == self.eq.preamp && p.bands == self.eq.bands).map(|p| p.name.clone())
        })
    }
}

pub fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_order_and_indices() {
        let mut a = AudioSettings::default();
        assert_eq!(a.chain().text, "");
        a.eq.enabled = true;
        a.comp.enabled = true;
        let c = a.chain();
        assert_eq!((c.pre, c.eq0, c.comp), (Some(1), Some(2), Some(12)));
        // イコライザー → コンプレッサー → リミッターの順
        let t = &c.text;
        assert!(t.find("equalizer").unwrap() < t.find("acompressor").unwrap());
        assert!(t.find("acompressor").unwrap() < t.find("alimiter").unwrap());
        a.eq.enabled = false;
        assert_eq!(a.chain().comp, Some(0));
    }

    #[test]
    fn compressor_values() {
        let mut a = AudioSettings::default();
        a.comp.enabled = true;
        a.comp.threshold_db = -20.0;
        assert!(a.chain().text.contains("threshold=0.100000"));
    }
}
