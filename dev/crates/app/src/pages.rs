//! 各ページの描画: トラック一覧 / アルバム / アーティスト。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::prelude::*;
use gpui_kit::AnimationExt;
use gpui_kit::*;
use kp_core::i18n;
use kp_core::model::{format_duration, Track};
use std::ops::Range;

pub fn ymd(secs: i64) -> String {
    // 1970-01-01 からの日数 → 西暦 (Howard Hinnant の civil_from_days)
    let z = secs.div_euclid(86400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

struct Cols {
    artist: bool,
    album: bool,
    duration: bool,
    added: bool,
    fav: bool,
}

impl AppView {
    fn cols(&self, width: f32) -> Cols {
        let s = &self.settings;
        let in_album = matches!(self.page(), Page::AlbumDetail(_));
        Cols {
            artist: s.col_artist && width > 900.0,
            album: s.col_album && width > 1150.0 && !in_album,
            duration: s.col_duration,
            added: s.col_added && width > 1350.0,
            fav: s.col_favorite,
        }
    }

    pub fn render_page(&mut self, width: f32, collapsed: bool, pal: Pal, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.page() {
            Page::Library => {
                let tabs = self.library_tabs(pal, cx);
                let head = self.simple_header(tr(tr("ライブラリ")).to_string(), kp_core::tf!("{}件", self.rows.len()), tabs, pal, cx);
                if self.lib_tab == LibTab::Video && self.video_grid {
                    self.video_grid_page(head, width, collapsed, pal, cx)
                } else {
                    self.track_page(head, true, width, pal, cx)
                }
            }
            Page::Favorites => {
                let acts = self.play_buttons(pal, cx);
                let sub = kp_core::tf!("{}曲", self.rows.len());
                let head = self.simple_header(tr("お気に入り").to_string(), sub, acts, pal, cx);
                self.track_page(head, true, width, pal, cx)
            }
            Page::Queue => {
                let acts = vec![
                    text_button("q-clear", tr("全消去"), false, pal)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.queue.clear();
                            this.stop_playback(cx);
                            this.refresh_rows();
                        }))
                        .into_any_element(),
                    text_button("q-save", tr("プレイリストとして保存"), false, pal)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let ids: Vec<i64> = this.queue.items().iter().filter(|t| t.id > 0).map(|t| t.id).collect();
                            this.open_new_playlist(ids, window, cx);
                        }))
                        .into_any_element(),
                ];
                let head = self.simple_header(tr(tr("再生キュー")).to_string(), kp_core::tf!("{}曲", self.rows.len()), acts, pal, cx);
                self.track_page(head, false, width, pal, cx)
            }
            Page::Playlist(id) => {
                let name = self.playlist(id).map(|p| p.name.clone()).unwrap_or_default();
                let mut acts = self.play_buttons(pal, cx);
                acts.push(text_button("pl-ren", tr("名前変更"), false, pal).on_click(cx.listener(move |this, _, window, cx| this.open_rename_playlist(id, window, cx))).into_any_element());
                acts.push(text_button("pl-dup", tr("複製"), false, pal).on_click(cx.listener(move |this, _, _, cx| this.duplicate_playlist(id, cx))).into_any_element());
                acts.push(text_button("pl-exp", tr("M3U書き出し"), false, pal).on_click(cx.listener(move |this, _, _, cx| this.export_m3u(id, cx))).into_any_element());
                acts.push(text_button("pl-del", tr("削除"), false, pal).on_click(cx.listener(move |this, _, _, cx| {
                    this.modal = Some(Modal::DeletePlaylist { id });
                    cx.notify();
                })).into_any_element());
                let head = self.simple_header(name, kp_core::tf!("{}曲", self.rows.len()), acts, pal, cx);
                self.track_page(head, false, width, pal, cx)
            }
            Page::AlbumDetail(id) => {
                let Some(a) = self.snap.album(id).cloned() else { return div().into_any_element() };
                let sub = format!("{}{}", a.year.map(|y| format!("{y} · ")).unwrap_or_default(), kp_core::tf!("{}曲 · {}", a.track_ids.len(), format_duration(a.duration_ms)));
                let head = div()
                    .flex()
                    .gap_5()
                    .p_5()
                    .items_end()
                    .child(artwork(a.artwork.clone(), 160.0, pal))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_2xl().font_weight(FontWeight::BOLD).truncate().child(a.title.clone()))
                            .child(div().text_color(pal.muted).child(a.artist.clone()))
                            .child(div().text_xs().text_color(pal.muted).child(sub))
                            .child(div().flex().gap_2().mt_2().children(self.play_buttons(pal, cx))),
                    )
                    .into_any_element();
                self.track_page(head, false, width, pal, cx)
            }
            Page::ArtistDetail(id) => {
                let name = self.snap.artist(id).map(|a| a.name.clone()).unwrap_or_default();
                let albums: Vec<_> = self.snap.artist_albums(id).into_iter().take(8).cloned().collect();
                let mut strip = div().flex().gap_3().px_5().pb_3();
                for a in albums {
                    let aid = a.id;
                    strip = strip.child(
                        div()
                            .id(("ar-alb", aid as usize))
                            .w(px(112.0))
                            .flex_none()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| this.navigate(Page::AlbumDetail(aid), cx)))
                            .child(artwork(a.artwork.clone(), 112.0, pal))
                            .child(div().text_xs().mt_1().truncate().child(a.title.clone())),
                    );
                }
                let acts = self.play_buttons(pal, cx);
                let sub = kp_core::tf!("{}曲", self.rows.len());
                let top = self.simple_header(name, sub, acts, pal, cx);
                let head = div()
                    .flex()
                    .flex_col()
                    .child(top)
                    .child(strip)
                    .into_any_element();
                self.track_page(head, false, width, pal, cx)
            }
            Page::Albums => self.albums_page(width, collapsed, pal, cx),
            Page::Artists => self.artists_page(pal, cx),
            Page::Settings => self.settings_page(pal, cx),
            Page::Video => self.render_video_view(window, pal, cx),
            Page::Channels => self.render_channels_page(pal, cx),
        }
    }

    fn play_buttons(&mut self, pal: Pal, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            text_button("play-all", tr("全曲再生"), true, pal).on_click(cx.listener(|this, _, _, cx| this.play_rows_from(0, cx))).into_any_element(),
            text_button("play-shuf", tr("シャッフル再生"), false, pal).on_click(cx.listener(|this, _, _, cx| this.shuffle_play_rows(cx))).into_any_element(),
        ]
    }

    fn simple_header(&mut self, title: String, sub: String, actions: Vec<AnyElement>, pal: Pal, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .h(px(64.0))
            .flex_none()
            .child(div().text_xl().font_weight(FontWeight::BOLD).truncate().child(title))
            .child(div().text_color(pal.muted).child(sub))
            .child(div().ml_auto().flex().gap_2().children(actions))
            .into_any_element()
    }

    // ---------- トラック一覧 ----------

    fn sort_label(&self, key: SortKey, label: &str) -> String {
        if self.sort.0 == key {
            format!("{label} {}", if self.sort.1 { "▲" } else { "▼" })
        } else {
            label.to_string()
        }
    }

    fn track_page(&mut self, head: AnyElement, sortable: bool, width: f32, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        let cols = self.cols(width);
        let hcell = |this: &mut Self, id: &'static str, key: SortKey, label: &str, cx: &mut Context<Self>| {
            let el = div().id(id).truncate().child(this.sort_label(key, label));
            if sortable {
                el.cursor_pointer().hover(move |s| s.text_color(pal.text)).on_click(cx.listener(move |this, _, _, cx| this.set_sort(key, cx)))
            } else {
                el
            }
        };
        let header = div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .h(px(30.0))
            .flex_none()
            .text_xs()
            .text_color(pal.muted)
            .border_b_1()
            .border_color(pal.border)
            .child(div().w(px(28.0)).child("#"))
            .child(div().flex_1().min_w_0().child(hcell(self, "h-title", SortKey::Title, tr("タイトル"), cx)))
            .when(cols.artist, |s| s.child(div().w(px(200.0)).flex_none().child(hcell(self, "h-artist", SortKey::Artist, tr("アーティスト"), cx))))
            .when(cols.album, |s| s.child(div().w(px(200.0)).flex_none().child(hcell(self, "h-album", SortKey::Album, tr("アルバム"), cx))))
            .when(cols.added, |s| s.child(div().w(px(90.0)).flex_none().child(hcell(self, "h-added", SortKey::Added, tr("追加日"), cx))))
            .when(cols.duration, |s| s.child(div().w(px(52.0)).flex_none().flex().justify_end().child(hcell(self, "h-dur", SortKey::Duration, tr("長さ"), cx))))
            .when(cols.fav, |s| s.child(div().w(px(32.0)).flex_none()));

        let body: AnyElement = if self.rows.is_empty() {
            self.empty_state(pal, cx)
        } else {
            uniform_list("tracks", self.list_len(), cx.processor(|this, range: Range<usize>, window, cx| this.track_rows(range, window, cx)))
                .track_scroll(&self.list_scroll)
                .flex_1()
                .min_h_0()
                .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(head).child(header).child(body).into_any_element()
    }

    fn empty_state(&mut self, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        // スキャン中で、まだ何も見つかっていないときは、読み込み中の仮表示を出す
        if self.scan.is_some() && self.snap.tracks.is_empty() {
            let p = self.scan.as_ref().map(|s| s.progress.clone()).unwrap_or_default();
            return div()
                .flex_1()
                .flex()
                .flex_col()
                .child(div().px_5().h(px(44.0)).flex().items_center().gap_2().text_color(pal.muted).child(spinner(18.0, pal.accent)).child(kp_core::tf!("ライブラリを読み込み中… {}/{}", p.scanned, p.total)))
                .child(skeleton_rows(10, pal))
                .into_any_element();
        }
        let lib_empty = self.snap.tracks.is_empty() && self.page() == Page::Library;
        let msg = match (lib_empty, self.query.trim().is_empty()) {
            (true, _) => tr("曲がありません。設定からフォルダを追加してください。").to_string(),
            (_, false) => tr("見つかりませんでした").to_string(),
            _ => tr("まだ何もありません").to_string(),
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .text_color(pal.muted)
            .child(img(asset_path("empty_tachie.png")).h(px(240.0)).w(px(240.0)).object_fit(ObjectFit::Contain))
            .child(msg)
            .when(lib_empty, |s| s.child(text_button("empty-add", tr("設定を開く"), true, pal).on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Settings, cx)))))
            .into_any_element()
    }

    pub fn track_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let pal = Pal::new(&self.palette);
        let width = f32::from(window.viewport_size().width);
        let cols = self.cols(width);
        let cur_id = self.queue.current().map(|t| t.id);
        let cur_idx = self.queue.current_index();
        let in_queue = self.row_ctx == RowCtx::Queue;
        let mut out = Vec::with_capacity(range.len());
        for e in range {
            // 再生キューでは「再生済み / 再生中 / 次に再生」の見出しの行が挟まる
            let i = match self.entry_at(e) {
                Entry::Row(i) => i,
                Entry::Header(label) => {
                    out.push(
                        div()
                            .id(("qhead", e))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_5()
                            .h(px(40.0))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(pal.accent)
                            .child(div().child(label))
                            .child(div().flex_1().h(px(1.0)).bg(pal.border))
                            .into_any_element(),
                    );
                    continue;
                }
            };
            let Some(&id) = self.rows.get(i) else { continue };

            let Some(t) = self.track_by_id(id) else { continue };
            let selected = self.selection.contains(&id);
            let is_cur = if in_queue { cur_idx == Some(i) } else { cur_id == Some(id) };
            let played = in_queue && cur_idx.map(|c| i < c).unwrap_or(false);
            let drag_ids = if selected { self.rows.iter().copied().filter(|r| self.selection.contains(r)).collect() } else { vec![id] };
            let label: SharedString = if drag_ids.len() > 1 { kp_core::tf!("{}曲", drag_ids.len()).into() } else { t.title.clone().into() };
            let text = if t.missing { pal.muted.opacity(0.6) } else if played { pal.muted } else if is_cur { pal.accent } else { pal.text };
            let ctx = self.row_ctx;
            let row = div()
                .id(("row", i))
                .w_full()
                .flex()
                .items_center()
                .gap_3()
                .px_5()
                .h(px(40.0))
                .text_color(text)
                .cursor_pointer()
                .when(selected, |s| s.bg(pal.accent.opacity(0.18)))
                .when(!selected && is_cur, |s| s.bg(pal.accent.opacity(0.07)))
                .hover(move |s| s.bg(pal.accent.opacity(0.10)))
                .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| this.row_click(i, ev, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.open_row_menu(i, ev.position, ctx, cx)),
                )
                .on_drag(DragTracks { ids: drag_ids, label }, |d, _pos, _w, cx| cx.new(|_| DragPreview(d.label.clone())))
                .drag_over::<DragTracks>(move |s, _, _, _| s.border_t_2().border_color(pal.accent))
                .on_drop(cx.listener(move |this, d: &DragTracks, _, cx| this.row_drop(i, d, cx)))
                .child(div().w(px(28.0)).flex().justify_center().text_xs().text_color(if is_cur { pal.accent } else { pal.muted }).child(if is_cur && self.playing {
                    icon("play", 14.0, pal.accent).into_any_element()
                } else {
                    (if t.track_no > 0 && matches!(self.page(), Page::AlbumDetail(_)) { t.track_no as usize } else { i + 1 }).to_string().into_any_element()
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().truncate().child(t.title.clone()))
                        .when(t.missing, |s| s.child(div().flex_none().text_xs().px_1p5().rounded_sm().bg(pal.border).text_color(pal.muted).child(tr("欠落")))),
                )
                .when(cols.artist, |s| s.child(div().w(px(200.0)).flex_none().truncate().text_color(pal.muted).child(t.artist.clone())))
                .when(cols.album, |s| s.child(div().w(px(200.0)).flex_none().truncate().text_color(pal.muted).child(t.album.clone())))
                .when(cols.added, |s| {
                    // お気に入りでは「ハートを付けた日」、それ以外は「ライブラリに追加された日」
                    let at = if self.page() == Page::Favorites { self.snap.favorite_at.get(&id).copied().unwrap_or(t.added_at) } else { t.added_at };
                    s.child(div().w(px(90.0)).flex_none().text_color(pal.muted).child(if at > 0 { ymd(at) } else { String::new() }))
                })
                .when(cols.duration, |s| s.child(div().w(px(52.0)).flex_none().flex().justify_end().text_color(pal.muted).child(if t.duration_ms > 0 { format_duration(t.duration_ms) } else { String::new() })))
                .when(cols.fav, |s| {
                    s.child(
                        icon_button(("fav", i), if t.favorite { "heart-filled" } else { "heart" }, 14.0, if t.favorite { pal.accent } else { pal.muted.opacity(0.5) }, pal.accent.opacity(0.15))
                            .size(px(28.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_favorite(&[id], cx);
                            })),
                    )
                });
            out.push(row.into_any_element());
        }
        out
    }

    pub fn row_click(&mut self, i: usize, ev: &ClickEvent, cx: &mut Context<Self>) {
        let Some(&id) = self.rows.get(i) else { return };
        let m = ev.modifiers();
        if m.control || m.platform {
            if !self.selection.remove(&id) {
                self.selection.insert(id);
            }
            self.anchor = Some(i);
        } else if m.shift {
            let a = self.anchor.unwrap_or(i);
            let (lo, hi) = (a.min(i), a.max(i));
            self.selection = self.rows[lo..=hi].iter().copied().collect();
        } else {
            self.selection = [id].into_iter().collect();
            self.anchor = Some(i);
            if ev.click_count() >= 2 {
                self.cursor = Some(i);
                self.play_rows_from(i, cx);
                return;
            }
        }
        self.cursor = Some(i);
        cx.notify();
    }

    pub fn open_row_menu(&mut self, i: usize, pos: Point<Pixels>, ctx: RowCtx, cx: &mut Context<Self>) {
        let Some(&id) = self.rows.get(i) else { return };
        if !self.selection.contains(&id) {
            self.selection = [id].into_iter().collect();
            self.anchor = Some(i);
        }
        let ids: Vec<i64> = self.rows.iter().copied().filter(|r| self.selection.contains(r)).collect();
        self.menu = Some(ContextMenu { pos, ids, ctx, playlist_sub: false, sidebar: false });
        cx.notify();
    }

    /// 行へのドロップ: キュー / プレイリスト内の並べ替え。
    pub fn row_drop(&mut self, to: usize, d: &DragTracks, cx: &mut Context<Self>) {
        match self.row_ctx {
            RowCtx::Queue => {
                if let Some(&id) = d.ids.first() {
                    if d.ids.len() == 1 {
                        if let Some(from) = self.queue.items().iter().position(|t| t.id == id) {
                            self.queue.move_item(from, to);
                        }
                    } else {
                        let tracks = d.ids.iter().filter_map(|i| self.track_by_id(*i)).collect();
                        self.queue.append(tracks);
                    }
                    self.persist_queue();
                    self.refresh_rows();
                    cx.notify();
                }
            }
            RowCtx::Playlist(pid) => {
                if let (Some(&id), Some(p)) = (d.ids.first(), self.playlist(pid)) {
                    let mut items = p.track_ids.clone();
                    if let Some(from) = items.iter().position(|x| *x == id) {
                        let t = items.remove(from);
                        items.insert(to.min(items.len()), t);
                        self.set_playlist_items(pid, items, cx);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn shuffle_play_rows(&mut self, cx: &mut Context<Self>) {
        let tracks: Vec<Track> = self.rows.iter().filter_map(|id| self.track_by_id(*id)).collect();
        if tracks.is_empty() {
            return;
        }
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
        let start = nanos % tracks.len();
        self.play_list(tracks, start, cx);
        if !self.queue.shuffled() {
            self.queue.toggle_shuffle();
            self.persist_queue();
        }
        cx.notify();
    }

    // ---------- アルバム ----------

    fn albums_page(&mut self, width: f32, collapsed: bool, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        let side = if collapsed { 56.0 } else { 224.0 };
        let per_row = (((width - side - 40.0) / 186.0).floor() as usize).max(2);
        let n_rows = self.album_rows.len().div_ceil(per_row);
        let chip = |this: &mut Self, id: &'static str, label: &str, s: AlbumSort, cx: &mut Context<Self>| {
            let on = this.album_sort == s;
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
                .child(label.to_string())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.album_sort = s;
                    this.refresh_rows();
                    cx.notify();
                }))
        };
        let head = div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .h(px(64.0))
            .flex_none()
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(tr("アルバム")))
            .child(div().text_color(pal.muted).child(kp_core::tf!("{}枚", self.album_rows.len())))
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .gap_2()
                    .child(chip(self, "as-name", tr("名前"), AlbumSort::Name, cx))
                    .child(chip(self, "as-artist", tr("アーティスト"), AlbumSort::Artist, cx))
                    .child(chip(self, "as-year", tr("年"), AlbumSort::Year, cx))
                    .child(chip(self, "as-added", tr("追加日"), AlbumSort::Added, cx)),
            );
        let body: AnyElement = if self.album_rows.is_empty() {
            self.empty_state(pal, cx)
        } else {
            uniform_list(
                "albums",
                n_rows,
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    let pal = Pal::new(&this.palette);
                    let mut rows = Vec::new();
                    for r in range {
                        let mut row = div().flex().gap_4().px_5().w_full().h(px(246.0)).items_start();
                        for k in 0..per_row {
                            let Some(&aid) = this.album_rows.get(r * per_row + k) else { break };
                            let Some(a) = this.snap.album(aid).cloned() else { continue };
                            row = row.child(
                                div()
                                    .id(("album", aid as usize))
                                    .w(px(170.0))
                                    .flex_none()
                                    .p_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(pal.accent.opacity(0.10)))
                                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(Page::AlbumDetail(aid), cx)))
                                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                        let ids = this.snap.album(aid).map(|a| a.track_ids.clone()).unwrap_or_default();
                                        this.menu = Some(ContextMenu { pos: ev.position, ids, ctx: RowCtx::Other, playlist_sub: false, sidebar: false });
                                        cx.notify();
                                    }))
                                    .child(artwork(a.artwork.clone(), 162.0, pal))
                                    .child(div().mt_1().truncate().font_weight(FontWeight::SEMIBOLD).child(a.title))
                                    .child(div().truncate().text_xs().text_color(pal.muted).child(a.artist)),
                            );
                        }
                        rows.push(row.into_any_element());
                    }
                    rows
                }),
            )
            .track_scroll(&self.list_scroll)
            .flex_1()
            .min_h_0()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(head).child(body).into_any_element()
    }

    // ---------- アーティスト ----------

    fn artists_page(&mut self, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        let head = self.simple_header(tr(tr("アーティスト")).to_string(), kp_core::tf!("{}人", self.artist_rows.len()), vec![], pal, cx);
        let body: AnyElement = if self.artist_rows.is_empty() {
            self.empty_state(pal, cx)
        } else {
            uniform_list(
                "artists",
                self.artist_rows.len(),
                cx.processor(|this, range: Range<usize>, _window, cx| {
                    let pal = Pal::new(&this.palette);
                    let mut out = Vec::new();
                    for i in range {
                        let Some(&aid) = this.artist_rows.get(i) else { continue };
                        let Some(a) = this.snap.artist(aid).cloned() else { continue };
                        let (tracks, albums) = this.artist_counts.get(&aid).copied().unwrap_or((0, 0));
                        let initial: String = a.name.chars().next().map(|c| c.to_string()).unwrap_or_default();
                        out.push(
                            div()
                                .id(("artist", aid as usize))
                                .w_full()
                                .flex()
                                .items_center()
                                .gap_3()
                                .px_5()
                                .h(px(56.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(pal.accent.opacity(0.10)))
                                .on_click(cx.listener(move |this, _, _, cx| this.navigate(Page::ArtistDetail(aid), cx)))
                                .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    let ids = this.snap.artist_tracks(aid).into_iter().map(|t| t.id).collect();
                                    this.menu = Some(ContextMenu { pos: ev.position, ids, ctx: RowCtx::Other, playlist_sub: false, sidebar: false });
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .size(px(40.0))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(pal.accent.opacity(0.18))
                                        .text_color(pal.accent)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_weight(FontWeight::BOLD)
                                        .child(initial),
                                )
                                .child(div().flex_1().min_w_0().truncate().child(a.name))
                                .child(div().text_xs().text_color(pal.muted).child(kp_core::tf!("{}枚 · {}曲", albums, tracks)))
                                .into_any_element(),
                        );
                    }
                    out
                }),
            )
            .track_scroll(&self.list_scroll)
            .flex_1()
            .min_h_0()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(head).child(body).into_any_element()
    }
}

impl AppView {
    /// ライブラリの「すべて / 音楽 / 動画」タブ (動画タブではグリッド/一覧の切り替えも)
    fn library_tabs(&mut self, pal: Pal, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut v: Vec<AnyElement> = vec![];
        for (id, label, tab) in [("lt-all", tr("すべて"), LibTab::All), ("lt-music", tr("音楽"), LibTab::Music), ("lt-video", tr("動画"), LibTab::Video)] {
            let on = self.lib_tab == tab;
            v.push(
                div()
                    .id(id)
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .cursor_pointer()
                    .text_sm()
                    .border_1()
                    .border_color(if on { pal.accent } else { pal.border })
                    .text_color(if on { pal.accent } else { pal.muted })
                    .bg(if on { pal.accent.opacity(0.10) } else { gpui_kit::transparent_black() })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lib_tab = tab;
                        this.selection.clear();
                        this.refresh_rows();
                        this.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        if self.lib_tab == LibTab::Video {
            for (id, ic, grid) in [("lv-grid", "layout-grid", true), ("lv-list", "list", false)] {
                let on = self.video_grid == grid;
                v.push(
                    icon_button(id, ic, 16.0, if on { pal.accent } else { pal.muted }, pal.accent.opacity(0.15))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.video_grid = grid;
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
        }
        v
    }

    /// 動画のサムネイルグリッド
    fn video_grid_page(&mut self, head: AnyElement, width: f32, collapsed: bool, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        let side = if collapsed { 56.0 } else { 224.0 };
        let per_row = (((width - side - 40.0) / 276.0).floor() as usize).max(1);
        let n_rows = self.rows.len().div_ceil(per_row);
        let body: AnyElement = if self.rows.is_empty() {
            self.empty_state(pal, cx)
        } else {
            uniform_list(
                "video-grid",
                n_rows,
                cx.processor(move |this, range: Range<usize>, _window, cx| {
                    let pal = Pal::new(&this.palette);
                    let mut out = Vec::new();
                    for r in range {
                        let mut row = div().flex().gap_4().px_5().w_full().h(px(236.0)).items_start();
                        for k in 0..per_row {
                            let i = r * per_row + k;
                            let Some(&id) = this.rows.get(i) else { break };
                            let Some(t) = this.track_by_id(id) else { continue };
                            let thumb = this.thumbs.contains(&id).then(|| thumb_path(id));
                            let sel = this.selection.contains(&id);
                            let ctx = this.row_ctx;
                            let pic = match thumb {
                                Some(p) => img(p).size_full().object_fit(ObjectFit::Cover).into_any_element(),
                                // サムネイルを作っている間は、ゆっくり明滅させる
                                None => div().size_full().flex().items_center().justify_center().child(icon("film", 32.0, pal.muted)).with_animation(("thumb-wait", id as usize), gpui_kit::Animation::new(std::time::Duration::from_millis(1300)).repeat().with_easing(gpui_kit::pulsating_between(0.3, 1.0)), |el, d| el.opacity(d)).into_any_element(),
                            };
                            row = row.child(
                                div()
                                    .id(("vcard", id as usize))
                                    .w(px(260.0))
                                    .flex_none()
                                    .p_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .when(sel, |s| s.bg(pal.accent.opacity(0.15)))
                                    .hover(move |s| s.bg(pal.accent.opacity(0.10)))
                                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                                        // 動画は 1 回のクリックで選択、ダブルクリックで再生
                                        this.row_click(i, ev, cx);
                                    }))
                                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.open_row_menu(i, ev.position, ctx, cx)))
                                    .child(div().w(px(252.0)).h(px(142.0)).rounded_md().overflow_hidden().bg(pal.surface).child(pic))
                                    .child(div().mt_1().truncate().font_weight(FontWeight::SEMIBOLD).child(t.title.clone()))
                                    .child(div().text_xs().text_color(pal.muted).child(if t.duration_ms > 0 { format_duration(t.duration_ms) } else { String::new() })),
                            );
                        }
                        out.push(row.into_any_element());
                    }
                    out
                }),
            )
            .track_scroll(&self.list_scroll)
            .flex_1()
            .min_h_0()
            .into_any_element()
        };
        div().flex_1().min_h_0().flex().flex_col().child(head).child(body).into_any_element()
    }
}

impl AppView {
    /// 与えられた曲をシャッフルして再生する (ランダムな曲から始める)。
    pub fn shuffle_play_list(&mut self, tracks: Vec<Track>, cx: &mut Context<Self>) {
        if tracks.is_empty() {
            return;
        }
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
        let start = nanos % tracks.len();
        self.play_list(tracks, start, cx);
        if !self.queue.shuffled() {
            self.queue.toggle_shuffle();
            self.persist_queue();
        }
        cx.notify();
    }
}

/// 一覧の 1 行分 (トラックの行、または再生キューの見出し)
pub enum Entry {
    Row(usize),
    Header(&'static str),
}

impl AppView {
    /// 再生キューで見出しを挟む場合の、現在位置 (見出しなし = None)
    fn queue_layout(&self) -> Option<usize> {
        if self.row_ctx == RowCtx::Queue {
            self.queue.current_index().filter(|c| *c < self.rows.len())
        } else {
            None
        }
    }

    /// uniform_list の行数 (見出しを含む)
    pub fn list_len(&self) -> usize {
        let n = self.rows.len();
        match self.queue_layout() {
            None => n,
            Some(c) => (c > 0) as usize + c + 2 + if c + 1 < n { 1 + (n - c - 1) } else { 0 },
        }
    }

    pub fn entry_at(&self, e: usize) -> Entry {
        let n = self.rows.len();
        let Some(c) = self.queue_layout() else { return Entry::Row(e) };
        let h1 = (c > 0) as usize;
        if e < h1 {
            Entry::Header(tr("再生済み"))
        } else if e < h1 + c {
            Entry::Row(e - h1)
        } else if e == h1 + c {
            Entry::Header(tr("再生中"))
        } else if e == h1 + c + 1 {
            Entry::Row(c)
        } else if c + 1 < n && e == h1 + c + 2 {
            Entry::Header(tr("次に再生"))
        } else {
            Entry::Row(c + 1 + (e - (h1 + c + 3)))
        }
    }

    /// トラックの行番号 → uniform_list の行番号
    pub fn row_to_entry(&self, i: usize) -> usize {
        match self.queue_layout() {
            None => i,
            Some(c) => {
                let h1 = (c > 0) as usize;
                if i < c { h1 + i } else if i == c { h1 + c + 1 } else { h1 + c + 3 + (i - c - 1) }
            }
        }
    }
}
