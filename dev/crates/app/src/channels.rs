//! IPTV のチャンネル一覧 (iptv-org など): M3U の取得・絞り込み・ロゴ・再生。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_core::iptv::{self, Channel};
use kp_core::model::{MediaKind, Track};
use kp_core::settings::IptvSource;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const MAX_LOGO_DOWNLOADS: usize = 6;

fn hash_of(s: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn playlist_cache(url: &str) -> PathBuf {
    kp_core::paths::cache_dir().join("iptv").join(format!("{}.m3u", hash_of(url)))
}

fn logo_path(url: &str) -> PathBuf {
    kp_core::paths::cache_dir().join("logos").join(format!("{}.img", hash_of(url)))
}

/// URL またはファイルから M3U を読む。URL の場合は成功時にキャッシュへ保存し、失敗時はキャッシュを使う。
fn fetch_playlist(src: &str, prefer_cache: bool) -> Result<String, String> {
    if src.starts_with("http://") || src.starts_with("https://") {
        let cache = playlist_cache(src);
        if prefer_cache {
            if let Ok(t) = std::fs::read_to_string(&cache) {
                return Ok(t);
            }
        }
        let r = ureq::get(src).config().timeout_global(Some(std::time::Duration::from_secs(30))).build().call().map_err(|e| e.to_string()).and_then(|mut r| r.body_mut().with_config().limit(64 * 1024 * 1024).read_to_string().map_err(|e| e.to_string()));
        match r {
            Ok(text) => {
                if let Some(d) = cache.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::write(&cache, &text);
                Ok(text)
            }
            Err(e) => std::fs::read_to_string(&cache).map_err(|_| kp_core::tf!("取得できません: {}", e)),
        }
    } else {
        std::fs::read_to_string(src.trim_matches('"')).map_err(|e| kp_core::tf!("ファイルを読めません: {}", e))
    }
}

impl AppView {
    /// 取得元からチャンネル一覧を読み込む (背景で)。
    pub fn load_iptv(&mut self, src: String, cx: &mut Context<Self>) {
        self.load_iptv_ex(src, false, cx);
    }

    /// `prefer_cache` なら、保存済みの一覧があればネットに接続せずそれを使う。
    pub fn load_iptv_ex(&mut self, src: String, prefer_cache: bool, cx: &mut Context<Self>) {
        if src.is_empty() {
            return;
        }
        self.settings.iptv_current = src.clone();
        self.save_settings();
        self.iptv_loading = true;
        self.iptv_error = None;
        let tx = self.ui_tx.clone();
        std::thread::spawn(move || {
            let r = fetch_playlist(&src, prefer_cache).map(|t| iptv::parse(&t));
            let _ = tx.send(UiMsg::Iptv(src, r));
        });
        cx.notify();
    }

    pub fn on_iptv_loaded(&mut self, src: String, r: Result<Vec<Channel>, String>, cx: &mut Context<Self>) {
        if src != self.settings.iptv_current {
            return; // 古い要求の結果
        }
        self.iptv_loading = false;
        match r {
            Ok(v) if v.is_empty() => self.iptv_error = Some(tr("チャンネルが見つかりませんでした (M3U の形式を確認してください)").into()),
            Ok(v) => {
                self.groups = iptv::group_counts(&v);
                for c in &v {
                    if !c.referrer.is_empty() || !c.user_agent.is_empty() {
                        self.stream_headers.insert(c.url.clone(), (c.referrer.clone(), c.user_agent.clone()));
                    }
                }
                self.channels = v;
                self.iptv_group = None;
                self.refresh_rows();
            }
            Err(e) => self.iptv_error = Some(e),
        }
        cx.notify();
    }

    pub fn refresh_channel_rows(&mut self) {
        let words: Vec<String> = self.query.to_lowercase().split_whitespace().map(String::from).collect();
        let group = self.iptv_group.clone();
        self.channel_rows = self
            .channels
            .iter()
            .enumerate()
            .filter(|(_, c)| group.as_ref().map(|g| c.groups.contains(g)).unwrap_or(true))
            .filter(|(_, c)| {
                let k = c.search_key();
                words.iter().all(|w| k.contains(w))
            })
            .map(|(i, _)| i)
            .collect();
    }

    /// 絞り込んだ一覧をキューにして、`pos` 番目のチャンネルから再生する (前へ/次へでチャンネルを切り替えられる)。
    pub fn play_channel(&mut self, pos: usize, cx: &mut Context<Self>) {
        let tracks: Vec<Track> = self
            .channel_rows
            .iter()
            .map(|&i| {
                let c = &self.channels[i];
                Track {
                    id: -(10_000 + i as i64),
                    search_key: c.search_key(),
                    title: c.name.clone(),
                    path: PathBuf::from(&c.url),
                    artist: c.groups.first().cloned().unwrap_or_default(),
                    artist_ids: vec![],
                    album: String::new(),
                    album_id: None,
                    track_no: 0,
                    disc_no: 0,
                    duration_ms: 0,
                    added_at: 0,
                    favorite: false,
                    missing: false,
                    kind: MediaKind::Video,
                    artwork: None,
                }
            })
            .collect();
        if tracks.is_empty() {
            return;
        }
        self.error_streak = 0;
        self.play_list(tracks, pos, cx);
    }

    /// ロゴを (まだなければ) 背景で取得する。取得できたら再描画する。
    fn ensure_logo(&mut self, url: &str) -> bool {
        if self.logos.contains(url) {
            return true;
        }
        if self.logo_pending.contains(url) {
            return false;
        }
        if logo_path(url).exists() {
            self.logos.insert(url.to_string());
            return true;
        }
        if !url.starts_with("http") || self.logo_active.load(Ordering::Relaxed) >= MAX_LOGO_DOWNLOADS {
            return false;
        }
        self.logo_pending.insert(url.to_string());
        self.logo_active.fetch_add(1, Ordering::Relaxed);
        let (tx, active, u) = (self.ui_tx.clone(), self.logo_active.clone(), url.to_string());
        std::thread::spawn(move || {
            let r = ureq::get(&u).config().timeout_global(Some(std::time::Duration::from_secs(10))).build().call().ok().and_then(|mut r| r.body_mut().with_config().limit(4 * 1024 * 1024).read_to_vec().ok());
            if let Some(bytes) = r {
                let p = logo_path(&u);
                if let Some(d) = p.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                // 画像として読めるものだけ保存する (SVG などは対象外)
                if image::load_from_memory(&bytes).is_ok() && std::fs::write(&p, &bytes).is_ok() {
                    let _ = tx.send(UiMsg::Logo(u.clone()));
                }
            }
            active.fetch_sub(1, Ordering::Relaxed);
        });
        false
    }

    pub fn open_add_iptv_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("M3U ファイルの URL またはパス")));
        input.update(cx, |i, cx| i.focus(window, cx));
        self.modal = Some(Modal::AddIptvSource { input });
        cx.notify();
    }

    /// 追加した取得元・保存した一覧・ロゴをすべて消す。
    pub fn reset_iptv(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        self.settings.iptv_sources.clear();
        self.settings.iptv_current.clear();
        self.save_settings();
        self.channels.clear();
        self.channel_rows.clear();
        self.groups.clear();
        self.iptv_group = None;
        self.iptv_error = None;
        self.iptv_loading = false;
        self.stream_headers.clear();
        let base = kp_core::paths::cache_dir();
        let _ = std::fs::remove_dir_all(base.join("iptv"));
        let _ = std::fs::remove_dir_all(base.join("logos"));
        self.toast(tr("チャンネルをリセットしました"), cx);
        cx.notify();
    }

    pub fn add_iptv_source(&mut self, src: String, cx: &mut Context<Self>) {
        let src = src.trim().trim_matches('"').to_string();
        if src.is_empty() {
            return;
        }
        if !self.settings.iptv_sources.iter().any(|s| s.url == src) {
            let name = src.split(['?', '#']).next().unwrap_or(&src).trim_end_matches('/').rsplit(['/', '\\']).next().unwrap_or(&src).to_string();
            self.settings.iptv_sources.push(IptvSource { name: if name.is_empty() { src.clone() } else { name }, url: src.clone() });
        }
        self.load_iptv(src, cx);
    }

    pub fn render_channels_page(&mut self, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        // 前回開いていた一覧を、保存済みのデータから自動で表示する (ネット接続なし)
        if !self.iptv_auto_tried {
            self.iptv_auto_tried = true;
            let cur = self.settings.iptv_current.clone();
            if self.channels.is_empty() && !self.iptv_loading && !cur.is_empty() {
                self.load_iptv_ex(cur, true, cx);
            }
        }
        let cur = self.settings.iptv_current.clone();
        let chip = |id: (&'static str, usize), label: String, on: bool| {
            div()
                .id(id)
                .px_3()
                .py_1()
                .rounded_full()
                .cursor_pointer()
                .text_xs()
                .border_1()
                .border_color(if on { pal.accent } else { pal.border })
                .text_color(if on { pal.accent } else { pal.muted })
                .bg(if on { pal.accent.opacity(0.10) } else { gpui_kit::transparent_black() })
                .hover(move |s| s.border_color(pal.accent))
                .child(label)
        };
        let mut sources = div().flex().flex_wrap().items_center().gap_2().px_5();
        for (i, s) in self.settings.iptv_sources.clone().into_iter().enumerate() {
            let on = s.url == cur;
            let url = s.url.clone();
            sources = sources.child(chip(("src", i), s.name.clone(), on).on_click(cx.listener(move |this, _, _, cx| this.load_iptv_ex(url.clone(), true, cx))));
        }
        sources = sources
            .child(chip(("src-add", 0), tr("＋ 追加").into(), false).on_click(cx.listener(|this, _, window, cx| this.open_add_iptv_dialog(window, cx))))
            .when(!self.settings.iptv_current.is_empty(), |s| s.child(chip(("src-reload", 0), tr("再読み込み").into(), false).on_click(cx.listener(|this, _, _, cx| {
                let src = this.settings.iptv_current.clone();
                this.load_iptv(src, cx);
            }))))
            .when(!self.settings.iptv_sources.is_empty(), |s| s.child(chip(("src-reset", 0), tr("リセット").into(), false).on_click(cx.listener(|this, _, _, cx| {
                this.modal = Some(Modal::ResetIptv);
                cx.notify();
            }))));
        let mut groups = div().flex().flex_wrap().gap_2().px_5().pt_2();
        groups = groups.child(chip(("grp", 9999), tr("すべて").into(), self.iptv_group.is_none()).on_click(cx.listener(|this, _, _, cx| {
            this.iptv_group = None;
            this.refresh_rows();
            cx.notify();
        })));
        for (i, (g, n)) in self.groups.iter().take(24).cloned().enumerate() {
            let on = self.iptv_group.as_deref() == Some(g.as_str());
            let g2 = g.clone();
            groups = groups.child(chip(("grp", i), format!("{g} ({n})"), on).on_click(cx.listener(move |this, _, _, cx| {
                this.iptv_group = Some(g2.clone());
                this.refresh_rows();
                this.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            })));
        }

        let body: AnyElement = if self.iptv_loading {
            div().flex_1().flex().flex_col().items_center().justify_center().gap_3().text_color(pal.muted).child(spinner(28.0, pal.accent)).child(tr("チャンネル一覧を読み込み中…")).into_any_element()
        } else if let Some(e) = self.iptv_error.clone() {
            div().flex_1().flex().flex_col().items_center().justify_center().gap_2().text_color(pal.muted).child(e).into_any_element()
        } else if self.channels.is_empty() {
            // 取得元を読み込むまでは、何も表示しない (取得元は利用者が自分で追加する)
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .text_color(pal.muted)
                .child(img(asset_path("empty_tachie.png")).h(px(200.0)).w(px(200.0)).object_fit(ObjectFit::Contain))
                .child(tr("チャンネル一覧は、M3U ファイルを追加すると表示されます"))
                .child(text_button("ch-add", tr("＋ M3U ファイルを追加"), true, pal).on_click(cx.listener(|this, _, window, cx| this.open_add_iptv_dialog(window, cx))))
                .into_any_element()
        } else if self.channel_rows.is_empty() {
            div().flex_1().flex().items_center().justify_center().text_color(pal.muted).child(tr("該当するチャンネルがありません")).into_any_element()
        } else {
            uniform_list("channels", self.channel_rows.len(), cx.processor(|this, range: Range<usize>, _w, cx| this.channel_rows_el(range, cx)))
                .track_scroll(&self.list_scroll)
                .flex_1()
                .min_h_0()
                .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_5()
                    .h(px(64.0))
                    .flex_none()
                    .child(div().text_xl().font_weight(FontWeight::BOLD).child(tr("チャンネル")))
                    .child(div().text_color(pal.muted).child(format!("{} / {}", self.channel_rows.len(), self.channels.len()))),
            )
            .child(sources)
            .child(div().pb_2().child(groups))
            .child(div().h(px(1.0)).bg(pal.border).flex_none())
            .child(body)
            .into_any_element()
    }

    fn channel_rows_el(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let pal = Pal::new(&self.palette);
        let playing_url = self.now_track.as_ref().filter(|_| self.video_active).map(|t| t.path.to_string_lossy().into_owned());
        let mut out = Vec::new();
        for pos in range {
            let Some(&ci) = self.channel_rows.get(pos) else { continue };
            let c = self.channels[ci].clone();
            let logo_ready = !c.logo.is_empty() && self.ensure_logo(&c.logo);
            let is_cur = playing_url.as_deref() == Some(c.url.as_str());
            let initial: String = c.name.chars().next().map(|x| x.to_string()).unwrap_or_default();
            let pic: AnyElement = if logo_ready {
                img(logo_path(&c.logo)).size_full().object_fit(ObjectFit::Contain).into_any_element()
            } else {
                div().size_full().flex().items_center().justify_center().text_color(pal.accent).font_weight(FontWeight::BOLD).child(initial).into_any_element()
            };
            out.push(
                div()
                    .id(("chan", pos))
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_5()
                    .h(px(56.0))
                    .cursor_pointer()
                    .when(is_cur, |s| s.bg(pal.accent.opacity(0.10)))
                    .hover(move |s| s.bg(pal.accent.opacity(0.10)))
                    .on_click(cx.listener(move |this, _, _, cx| this.play_channel(pos, cx)))
                    .child(div().size(px(40.0)).flex_none().rounded_md().overflow_hidden().bg(pal.surface).p_1().child(pic))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().truncate().text_color(if is_cur { pal.accent } else { pal.text }).child(c.name.clone()))
                            .child(div().truncate().text_xs().text_color(pal.muted).child(c.groups.join(" / "))),
                    )
                    .child(div().flex_none().text_xs().text_color(pal.muted).child(if is_cur { tr("再生中") } else { "" }))
                    .into_any_element(),
            );
        }
        out
    }

    pub fn iptv_modal_ok(&mut self, input: &Entity<InputState>, cx: &mut Context<Self>) {
        let src = input.read(cx).value().to_string();
        self.modal = None;
        self.add_iptv_source(src, cx);
    }
}

/// モーダルの入力欄 (menu.rs から使う)
pub fn field(input: &Entity<InputState>, pal: Pal) -> Div {
    div().px_3().h(px(36.0)).flex().items_center().rounded_md().border_1().border_color(pal.border).bg(pal.bg).child(Input::new(input).appearance(false).bordered(false))
}

/// M3U の中身を見て、チャンネルの一覧か (true)、HLS などの 1 つの配信か (false) を判断する。
/// HLS には `#EXT-X-` のタグがあり、チャンネル一覧には無い。取得できなければ配信として扱う。
pub fn looks_like_channel_list(url: &str) -> bool {
    let r = ureq::get(url).config().timeout_global(Some(std::time::Duration::from_secs(20))).build().call().ok().and_then(|mut r| r.body_mut().with_config().limit(64 * 1024 * 1024).read_to_string().ok());
    match r {
        Some(text) => !text.contains("#EXT-X-") && iptv::parse(&text).len() >= 2,
        None => false,
    }
}
