use std::path::{Path, PathBuf};

/// M3U / M3U8 を読み込み、パス一覧を返す (相対パスは m3u の場所を基準に解決)。
pub fn parse(text: &str, base: &Path) -> Vec<PathBuf> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let p = PathBuf::from(l);
            if p.is_absolute() {
                p
            } else {
                base.join(p)
            }
        })
        .collect()
}

pub fn write(entries: &[(PathBuf, String, u64)]) -> String {
    let mut s = String::from("#EXTM3U\n");
    for (path, title, dur_ms) in entries {
        s.push_str(&format!("#EXTINF:{},{}\n{}\n", dur_ms / 1000, title, path.display()));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let out = write(&[(PathBuf::from(r"C:\a\b.mp3"), "b".into(), 61_000)]);
        let v = parse(&out, Path::new(r"C:\x"));
        assert_eq!(v, vec![PathBuf::from(r"C:\a\b.mp3")]);
    }
    #[test]
    fn relative() {
        let v = parse("#EXTM3U\nsong.mp3\n", Path::new(r"C:\m"));
        assert_eq!(v, vec![PathBuf::from(r"C:\m").join("song.mp3")]);
    }
}
