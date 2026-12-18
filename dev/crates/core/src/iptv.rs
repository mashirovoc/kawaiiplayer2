//! IPTV 形式の M3U (拡張 M3U) の読み込み。iptv-org などのチャンネル一覧を想定する。
//!
//! ```text
//! #EXTM3U
//! #EXTINF:-1 tvg-id="X" tvg-logo="https://…/logo.png" group-title="News;Kids",チャンネル名
//! #EXTVLCOPT:http-referrer=https://example.com/
//! #EXTVLCOPT:http-user-agent=Mozilla/5.0
//! https://example.com/stream.m3u8
//! ```

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Channel {
    pub name: String,
    pub url: String,
    pub logo: String,
    /// カテゴリ (group-title を ';' で分けたもの)
    pub groups: Vec<String>,
    pub tvg_id: String,
    pub referrer: String,
    pub user_agent: String,
}

impl Channel {
    pub fn search_key(&self) -> String {
        format!("{} {} {}", self.name, self.groups.join(" "), self.tvg_id).to_lowercase()
    }
}

/// `key="value"` の並びを取り出す (値の中に空白やカンマがあってもよい)
fn attr(line: &str, key: &str) -> String {
    let pat = format!("{key}=\"");
    match line.find(&pat) {
        Some(i) => {
            let rest = &line[i + pat.len()..];
            rest.split('"').next().unwrap_or("").to_string()
        }
        None => String::new(),
    }
}

/// 最初の「引用符の外のカンマ」より後ろがチャンネル名 (名前自体にカンマがあってもよい)
fn title_of(line: &str) -> String {
    let mut in_q = false;
    let mut last = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_q = !in_q,
            ',' if !in_q && last.is_none() => last = Some(i),
            _ => {}
        }
    }
    last.map(|i| line[i + 1..].trim().to_string()).unwrap_or_default()
}

pub fn parse(text: &str) -> Vec<Channel> {
    let mut out = vec![];
    let mut cur: Option<Channel> = None;
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            cur = Some(Channel {
                name: title_of(rest),
                logo: attr(rest, "tvg-logo"),
                tvg_id: attr(rest, "tvg-id"),
                groups: attr(rest, "group-title").split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                referrer: attr(rest, "http-referrer"),
                user_agent: attr(rest, "http-user-agent"),
                ..Default::default()
            });
        } else if let Some(opt) = line.strip_prefix("#EXTVLCOPT:") {
            if let Some(c) = cur.as_mut() {
                if let Some(v) = opt.strip_prefix("http-referrer=").or_else(|| opt.strip_prefix("http-referer=")) {
                    c.referrer = v.trim().to_string();
                } else if let Some(v) = opt.strip_prefix("http-user-agent=") {
                    c.user_agent = v.trim().to_string();
                }
            }
        } else if line.starts_with('#') {
            continue;
        } else if let Some(mut c) = cur.take() {
            c.url = line.to_string();
            if c.name.is_empty() {
                c.name = c.url.clone();
            }
            out.push(c);
        }
        // #EXTINF が無い素の URL 行も 1 チャンネルとして扱う
        else if line.contains("://") {
            out.push(Channel { name: line.to_string(), url: line.to_string(), ..Default::default() });
        }
    }
    out
}

/// すべてのカテゴリを、チャンネル数の多い順に返す
pub fn group_counts(channels: &[Channel]) -> Vec<(String, usize)> {
    let mut m: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for c in channels {
        for g in &c.groups {
            *m.entry(g.as_str()).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = m.into_iter().map(|(k, n)| (k.to_string(), n)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"#EXTM3U
#EXTINF:-1 tvg-id="CartoonNetwork.jp@HD" tvg-logo="https://example.com/cn.png" group-title="Animation;Kids",Cartoon Network (Japan) HD
http://example.com/cs25.m3u8?channel=a&gid=b
#EXTINF:-1 tvg-id="CGNTVJapan.jp@SD" tvg-logo="https://i.imgur.com/x.png" http-referrer="http://japan.cgntv.net/HD_player_jp.html" group-title="Religious",CGNTV Japan (1080p)
#EXTVLCOPT:http-referrer=http://japan.cgntv.net/player.html
#EXTVLCOPT:http-user-agent=Mozilla/5.0
https://example.com/cgn.m3u8
#EXTINF:-1 group-title="News",名前に, カンマを含む "引用" 局
https://example.com/n.m3u8
https://example.com/bare.m3u8
"#;

    #[test]
    fn parses_channels() {
        let v = parse(SAMPLE);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].name, "Cartoon Network (Japan) HD");
        assert_eq!(v[0].groups, vec!["Animation", "Kids"]);
        assert_eq!(v[0].logo, "https://example.com/cn.png");
        assert!(v[0].url.contains("gid=b"));
    }

    #[test]
    fn reads_headers_from_vlcopt_and_attributes() {
        let v = parse(SAMPLE);
        // #EXTVLCOPT が属性より優先 (後から上書き)
        assert_eq!(v[1].referrer, "http://japan.cgntv.net/player.html");
        assert_eq!(v[1].user_agent, "Mozilla/5.0");
    }

    #[test]
    fn handles_commas_and_bare_urls() {
        let v = parse(SAMPLE);
        assert_eq!(v[2].name, "名前に, カンマを含む \"引用\" 局");
        assert_eq!(v[3].url, "https://example.com/bare.m3u8");
        let g = group_counts(&v);
        assert!(g.iter().any(|(k, n)| k == "Kids" && *n == 1));
    }
}
