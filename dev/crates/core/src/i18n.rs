//! 多言語対応。
//!
//! - コード中の文字列は、日本語の原文をそのままキーにして `tr("…")` / `tf!("…", args)` で包む。
//! - 翻訳は `i18n_table.rs` の表 (ja | en | zh | ko | de | fr | it | es)。繁體中文は `i18n_tw.rs` (原文 | 繁體中文)。
//! - 基準言語は英語 (表に無い言語・文字列は英語、英語の訳も無ければ原文を返す)。
//! - 表にない文字列は原文 (日本語) のまま出るので、抜けは `tests` で検出する。
//!
//! テンプレート (`tf!`) の書き方:
//! - `{}` … 引数を順番に埋める  / `{0}` `{1}` … 番号で埋める (言語によって語順が変わる文のため)
//! - `{N?単数形|複数形}` … N 番目の引数が 1 なら単数形、それ以外は複数形 (英語など用)
use crate::i18n_table::TABLE;
use crate::i18n_tw::TW;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

pub const APP_NAME: &str = "kawaiiplayer2";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En = 0,
    Ja = 1,
    Zh = 2,
    Ko = 3,
    De = 4,
    Fr = 5,
    It = 6,
    Es = 7,
    Tw = 8,
}

pub const LANGS: [Lang; 9] = [Lang::En, Lang::Ja, Lang::Zh, Lang::Tw, Lang::Ko, Lang::De, Lang::Fr, Lang::It, Lang::Es];

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ja => "ja",
            Lang::Zh => "zh",
            Lang::Ko => "ko",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::It => "it",
            Lang::Es => "es",
            Lang::Tw => "zh-tw",
        }
    }

    /// その言語自身での名前 (言語の切り替え欄に出す)
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ja => "日本語",
            Lang::Zh => "简体中文",
            Lang::Ko => "한국어",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
            Lang::It => "Italiano",
            Lang::Es => "Español",
            Lang::Tw => "繁體中文",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let full = code.trim().to_ascii_lowercase().replace('_', "-");
        // 繁体字: zh-TW / zh-HK / zh-MO / zh-Hant (Windows の言語名では zh-Hant-TW など)
        if full == "zh-tw" || full.starts_with("zh-hant") || full == "zh-hk" || full == "zh-mo" {
            return Some(Lang::Tw);
        }
        let c = full.split('-').next().unwrap_or("");
        LANGS.iter().copied().find(|l| l.code() == c)
    }

    /// 表の列番号 (0 = 原文の日本語, 1.. = en zh ko de fr it es)
    fn column(self) -> usize {
        match self {
            Lang::Ja => 0,
            Lang::En => 1,
            Lang::Zh => 2,
            Lang::Ko => 3,
            Lang::De => 4,
            Lang::Fr => 5,
            Lang::It => 6,
            Lang::Es => 7,
            Lang::Tw => 2,
        }
    }

    /// 文字を表示するフォント (CJK は言語ごとに合うものを使う)
    pub fn font_family(self) -> &'static str {
        match self {
            Lang::Zh => "Noto Sans SC",
            Lang::Tw => "LINE Seed TW_OTF",
            Lang::Ko => "LINE Seed Sans KR",
            // LINE Seed JP は日本語と英数字・ヨーロッパの文字を持つ (フォントファイルの家族名は "LINE Seed JP_OTF")
            _ => "LINE Seed JP_OTF",
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::En as u8);

pub fn set_language(l: Lang) {
    CURRENT.store(l as u8, Ordering::Relaxed);
}

pub fn language() -> Lang {
    let v = CURRENT.load(Ordering::Relaxed);
    LANGS.iter().copied().find(|l| *l as u8 == v).unwrap_or(Lang::En)
}

/// Windows の表示言語から、対応している言語を選ぶ (対応外は英語)。
pub fn detect_system_language() -> Lang {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
        if n > 0 {
            let s = String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)]);
            if let Some(l) = Lang::from_code(&s) {
                return l;
            }
        }
    }
    for var in ["LC_ALL", "LANG", "LANGUAGE"] {
        if let Ok(v) = std::env::var(var) {
            if let Some(l) = Lang::from_code(&v) {
                return l;
            }
        }
    }
    Lang::En
}

/// 設定の言語指定 ("auto" または言語コード) を言語にする。
pub fn resolve(setting: &str) -> Lang {
    if setting.is_empty() || setting == "auto" {
        detect_system_language()
    } else {
        Lang::from_code(setting).unwrap_or(Lang::En)
    }
}

fn index() -> &'static HashMap<&'static str, &'static [&'static str; 8]> {
    static INDEX: OnceLock<HashMap<&'static str, &'static [&'static str; 8]>> = OnceLock::new();
    INDEX.get_or_init(|| TABLE.iter().map(|row| (row[0], row)).collect())
}

/// 原文 (日本語) → 現在の言語の文字列。表に無ければ原文のまま。
pub fn tr(key: &'static str) -> &'static str {
    lookup(key, language()).unwrap_or(key)
}

/// 実行時に作った文字列 (キーが `&'static str` でないもの) の翻訳。
pub fn tr_dyn(key: &str) -> String {
    lookup(key, language()).map(str::to_string).unwrap_or_else(|| key.to_string())
}

fn pick(row: &'static [&'static str; 8], l: Lang) -> &'static str {
    let s = row[l.column()];
    if s.is_empty() {
        // 英語を基準にする。それも無ければ原文
        let en = row[Lang::En.column()];
        if en.is_empty() { row[0] } else { en }
    } else {
        s
    }
}

/// 繁體中文の表 (原文 → 訳)
fn tw_index() -> &'static HashMap<&'static str, &'static str> {
    static INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    INDEX.get_or_init(|| TW.iter().map(|r| (r[0], r[1])).collect())
}

pub fn lookup(key: &str, l: Lang) -> Option<&'static str> {
    if l == Lang::Tw {
        if let Some(s) = tw_index().get(key) {
            return Some(s);
        }
        // 表に無ければ英語
        return index().get(key).map(|row| pick(row, Lang::En));
    }
    index().get(key).map(|row| pick(row, l))
}

/// テンプレートに引数を埋める。
pub fn expand(template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0usize;
    let mut chars = template.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '{' {
            out.push(c);
            continue;
        }
        // 閉じ括弧まで読む
        let Some(end) = template[i..].find('}').map(|e| i + e) else {
            out.push(c);
            continue;
        };
        let inner = &template[i + 1..end];
        // 読み進めた分を飛ばす
        while let Some(&(j, _)) = chars.peek() {
            if j <= end {
                chars.next();
            } else {
                break;
            }
        }
        if inner.is_empty() {
            out.push_str(args.get(next).map(String::as_str).unwrap_or(""));
            next += 1;
        } else if let Ok(n) = inner.parse::<usize>() {
            out.push_str(args.get(n).map(String::as_str).unwrap_or(""));
        } else if let Some((num, forms)) = inner.split_once('?') {
            // {N?単数形|複数形}
            let n = num.parse::<usize>().unwrap_or(0);
            let (one, other) = forms.split_once('|').unwrap_or((forms, forms));
            let is_one = args.get(n).map(|a| a == "1").unwrap_or(false);
            out.push_str(if is_one { one } else { other });
        } else {
            out.push('{');
            out.push_str(inner);
            out.push('}');
        }
    }
    out
}

/// 翻訳してから引数を埋める。
pub fn tf(key: &'static str, args: &[String]) -> String {
    expand(tr(key), args)
}

/// `tf!("{}曲", n)` のように使う。引数は `Display` なら何でもよい。
#[macro_export]
macro_rules! tf {
    ($key:literal $(, $arg:expr)* $(,)?) => {
        $crate::i18n::tf($key, &[$(($arg).to_string()),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_sequential_numbered_and_plural() {
        assert_eq!(expand("{} / {}", &["1".into(), "2".into()]), "1 / 2");
        assert_eq!(expand("{1} then {0}", &["a".into(), "b".into()]), "b then a");
        assert_eq!(expand("{0} {0?track|tracks}", &["1".into()]), "1 track");
        assert_eq!(expand("{0} {0?track|tracks}", &["5".into()]), "5 tracks");
        assert_eq!(expand("100%", &[]), "100%");
        assert_eq!(expand("a {x} b", &[]), "a {x} b");
    }

    #[test]
    fn language_codes() {
        assert_eq!(Lang::from_code("ja-JP"), Some(Lang::Ja));
        assert_eq!(Lang::from_code("zh-Hans-CN"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("pt-BR"), None);
        assert_eq!(resolve("de"), Lang::De);
        assert_eq!(resolve("xx"), Lang::En);
    }

    /// すべての行に全言語の訳があり、`{}` の数や番号がそろっていること
    #[test]
    fn table_is_complete_and_consistent() {
        fn placeholders(s: &str) -> Vec<String> {
            let mut v = vec![];
            let mut seq = 0;
            let mut rest = s;
            while let Some(i) = rest.find('{') {
                let Some(e) = rest[i..].find('}') else { break };
                let inner = &rest[i + 1..i + e];
                if inner.is_empty() {
                    v.push(seq.to_string());
                    seq += 1;
                } else if let Some((n, _)) = inner.split_once('?') {
                    v.push(n.to_string());
                } else if inner.chars().all(|c| c.is_ascii_digit()) {
                    v.push(inner.to_string());
                }
                rest = &rest[i + e + 1..];
            }
            v.sort();
            v.dedup();
            v
        }
        let mut seen = std::collections::HashSet::new();
        for row in TABLE {
            assert!(seen.insert(row[0]), "キーが重複: {}", row[0]);
            for (i, s) in row.iter().enumerate() {
                assert!(!s.is_empty(), "訳が空: {} (列 {i})", row[0]);
            }
            let base = placeholders(row[0]);
            for (i, s) in row.iter().enumerate().skip(1) {
                assert_eq!(placeholders(s), base, "プレースホルダーが違う: {} (列 {i}: {s})", row[0]);
            }
        }
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    /// アプリのソースにある `tr("…")` / `tf!("…")` の原文が、すべて翻訳表にあること
    #[test]
    fn every_used_key_is_in_the_table() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/src");
        let mut missing = vec![];
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            if path.extension().map(|x| x != "rs").unwrap_or(true) {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            for marker in ["tr(\"", "tf!(\"", "tr_dyn(\""] {
                let mut rest = src.as_str();
                while let Some(i) = rest.find(marker) {
                    let after = &rest[i + marker.len()..];
                    // `push_str("…")` の `str(` などを拾わないよう、前が識別子の文字なら飛ばす
                    if rest[..i].chars().last().map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
                        rest = after;
                        continue;
                    }
                    // 閉じる " まで (\" は飛ばす)
                    let mut end = 0;
                    let b = after.as_bytes();
                    while end < b.len() && !(b[end] == b'"' && (end == 0 || b[end - 1] != b'\\')) {
                        end += 1;
                    }
                    let lit = &after[..end];
                    let key = lit.replace("\\\"", "\"").replace("\\\\", "\\");
                    if lookup(&key, Lang::En).is_none() {
                        missing.push(format!("{}: {}", path.file_name().unwrap().to_string_lossy(), key));
                    }
                    rest = &after[end..];
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "翻訳表にない文字列:\n{}", missing.join("\n"));
    }
}

#[cfg(test)]
mod tw_tests {
    use super::*;

    #[test]
    fn traditional_chinese_is_detected() {
        assert_eq!(Lang::from_code("zh-TW"), Some(Lang::Tw));
        assert_eq!(Lang::from_code("zh-Hant-TW"), Some(Lang::Tw));
        assert_eq!(Lang::from_code("zh-HK"), Some(Lang::Tw));
        assert_eq!(Lang::from_code("zh-CN"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("zh"), Some(Lang::Zh));
        assert_eq!(resolve("zh-tw"), Lang::Tw);
    }

    /// 繁體中文の表が、本表のすべての原文を持ち、`{` の数がそろっていること
    #[test]
    fn traditional_table_matches_main_table() {
        let tw = tw_index();
        assert_eq!(TW.len(), TABLE.len());
        for row in TABLE {
            let t = tw.get(row[0]).unwrap_or_else(|| panic!("繁體中文の訳が無い: {}", row[0]));
            assert!(!t.is_empty(), "訳が空: {}", row[0]);
            assert_eq!(row[0].matches('{').count(), t.matches('{').count(), "プレースホルダーが違う: {} → {t}", row[0]);
        }
    }
}
