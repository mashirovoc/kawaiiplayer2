//! 同梱のフォントを登録する (assets/fonts/)。
//! 日本語・英数字・ヨーロッパの言語は LINE Seed JP (SIL Open Font License)、韓国語は LINE Seed KR、繁体字は LINE Seed TW、簡体字は LINE Seed に無いため Noto Sans SC。
//! 起動を軽くするため、使う言語のフォントだけを読み込み、言語を切り替えたときに足す。
use crate::widgets::asset_path;
use gpui_kit::*;
use kp_core::i18n::Lang;
use std::borrow::Cow;
use std::sync::Mutex;

static LOADED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn files_for(l: Lang) -> &'static [&'static str] {
    match l {
        Lang::Zh => &["NotoSansSC-Regular.otf", "NotoSansSC-Bold.otf"],
        Lang::Ko => &["LINESeedKR-Rg.otf", "LINESeedKR-Bd.otf"],
        Lang::Tw => &["LINESeedTW_OTF_Rg.otf", "LINESeedTW_OTF_Bd.otf"],
        _ => &[],
    }
}

/// どの言語でも読み込む (英数字・日本語・ヨーロッパの文字)
const LATIN: &[&str] = &["LINESeedJP_OTF_Rg.otf", "LINESeedJP_OTF_Bd.otf"];

/// 現在の言語に必要なフォントを登録する (登録済みは飛ばす)。
pub fn ensure(l: Lang, cx: &App) {
    let mut loaded = LOADED.lock().unwrap();
    let mut fonts: Vec<Cow<'static, [u8]>> = vec![];
    for f in LATIN.iter().chain(files_for(l).iter()) {
        if loaded.contains(f) {
            continue;
        }
        match std::fs::read(asset_path(&format!("fonts/{f}"))) {
            Ok(b) => {
                fonts.push(Cow::Owned(b));
                loaded.push(f);
            }
            Err(e) => tracing::warn!("フォント {f} を読めません: {e}"),
        }
    }
    if !fonts.is_empty() {
        if let Err(e) = cx.text_system().add_fonts(fonts) {
            tracing::warn!("フォントの登録に失敗: {e}");
        }
    }
}
