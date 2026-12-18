//! 映像の補正 (明るさ・コントラスト・彩度・ガンマ・回転・デインターレース) と HDR のトーンマッピング。
//! mpv の brightness などのプロパティはソフトウェア描画に効かないため、vf のフィルターで実現する。

#[derive(Clone, Debug, PartialEq, Default)]
pub struct VideoAdjust {
    /// いずれも -100..=100 (0 = 補正なし)
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub gamma: i32,
    /// 0 / 90 / 180 / 270
    pub rotation: u16,
    pub deinterlace: bool,
}

pub const VF_LABEL: &str = "kpv";

/// HDR (PQ / HLG) → SDR (BT.709) のトーンマッピング
const TONEMAP: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p";

impl VideoAdjust {
    pub fn is_default(&self) -> bool {
        *self == VideoAdjust::default()
    }

    fn needs_eq(&self) -> bool {
        self.brightness != 0 || self.contrast != 0 || self.saturation != 0 || self.gamma != 0
    }

    /// `vf` に設定する文字列。必要なフィルターが無ければ空 (フィルターを外す)。
    /// `hdr_tonemap` が true のときは、先頭に HDR → SDR の変換を入れる。
    pub fn vf_chain(&self, hdr_tonemap: bool) -> String {
        let mut parts: Vec<String> = vec![];
        if hdr_tonemap {
            parts.push(TONEMAP.to_string());
        }
        if self.needs_eq() {
            let b = self.brightness as f32 / 200.0; // -0.5..0.5
            let c = 1.0 + self.contrast as f32 / 100.0; // 0..2
            let s = 1.0 + self.saturation as f32 / 100.0; // 0..2
            let g = 2f32.powf(self.gamma as f32 / 50.0); // 0.25..4
            parts.push(format!("eq=brightness={b:.3}:contrast={c:.3}:saturation={s:.3}:gamma={g:.3}"));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("@{VF_LABEL}:lavfi=[{}]", parts.join(","))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_is_empty_when_default() {
        assert_eq!(VideoAdjust::default().vf_chain(false), "");
        let a = VideoAdjust { rotation: 90, deinterlace: true, ..Default::default() };
        // 回転とデインターレースは vf を使わない (別のプロパティで設定する)
        assert_eq!(a.vf_chain(false), "");
    }

    #[test]
    fn chain_values() {
        let a = VideoAdjust { brightness: 100, contrast: -100, saturation: 50, gamma: 50, ..Default::default() };
        let c = a.vf_chain(false);
        assert!(c.contains("brightness=0.500") && c.contains("contrast=0.000") && c.contains("saturation=1.500") && c.contains("gamma=2.000"), "{c}");
    }

    #[test]
    fn hdr_tonemap_comes_first() {
        let a = VideoAdjust { brightness: 10, ..Default::default() };
        let c = a.vf_chain(true);
        assert!(c.find("zscale").unwrap() < c.find("eq=").unwrap(), "{c}");
        assert!(VideoAdjust::default().vf_chain(true).contains("tonemap"));
    }
}
