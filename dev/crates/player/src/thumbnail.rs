//! 動画のサムネイル (JPEG) を生成する。ファイルの 10% 付近の 1 フレームを取り出す。
use crate::ffi::{Mpv, MpvEvent};
use std::path::Path;
use std::time::{Duration, Instant};

pub fn generate(src: &Path, out: &Path, width: u32) -> Result<(), String> {
    generate_at(src, out, width, "10%", true)
}

/// `start` は "10%" や "75.5" (秒)。`exact` が false なら、近いキーフレームで止める (速い)。
pub fn generate_at(src: &Path, out: &Path, width: u32, start: &str, exact: bool) -> Result<(), String> {
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        out.hash(&mut h);
        h.finish()
    };
    let tmp = std::env::temp_dir().join(format!("kp_thumb_{}_{:016x}", std::process::id(), key));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = (|| {
        let opts: Vec<(String, String)> = [
            ("vo", "image"),
            ("vo-image-format", "jpg"),
            ("vo-image-jpeg-quality", "85"),
            ("vo-image-outdir", &tmp.to_string_lossy()),
            ("vid", "auto"),
            ("aid", "no"),
            ("sid", "no"),
            ("ao", "null"),
            ("audio-display", "no"),
            ("hr-seek", if exact { "yes" } else { "no" }),
            ("start", start),
            ("frames", "1"),
            ("untimed", "yes"),
            ("hwdec", "no"),
            ("vf", &format!("scale={width}:-2")),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        let m = Mpv::new(&opts)?;
        m.command(&["loadfile", &src.to_string_lossy(), "replace"])?;
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if Instant::now() > deadline {
                return Err("サムネイルの生成がタイムアウトしました".into());
            }
            match m.wait_event(0.1) {
                MpvEvent::EndEof | MpvEvent::Shutdown => break,
                MpvEvent::EndError(e) => return Err(e),
                _ => {}
            }
        }
        Ok(())
    })();
    let r = result.and_then(|_| {
        let produced = std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.extension().map(|x| x == "jpg").unwrap_or(false)).ok_or("画像が出力されませんでした")?;
        if let Some(dir) = out.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::copy(&produced, out).map_err(|e| e.to_string())?;
        Ok(())
    });
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_thumbnail_from_generated_video() {
        // 実ファイルが無くても動くよう lavfi のテスト映像を使う
        let out = std::env::temp_dir().join("kp_thumb_test.jpg");
        let _ = std::fs::remove_file(&out);
        match generate(Path::new("av://lavfi:testsrc2=size=1280x720:rate=30:duration=5"), &out, 320) {
            Ok(()) => {
                let len = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                assert!(len > 1000, "サムネイルが小さすぎる: {len}");
            }
            Err(e) => panic!("{e}"),
        }
    }
}
