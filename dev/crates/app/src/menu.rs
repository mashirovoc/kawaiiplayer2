//! 右クリックメニューとモーダルダイアログ。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_core::model::Track;

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = cx;
        div().px_3().py_1().rounded_full().bg(rgba(0x000000cc)).text_color(white()).text_sm().child(self.0.clone())
    }
}

#[derive(Clone)]
enum Act {
    Play,
    ShufflePlay,
    PlayNext,
    AddQueue,
    ToggleFav,
    ToPlaylistMenu,
    NewPlaylist,
    ToPlaylist(i64),
    GoAlbum,
    GoArtist,
    Explorer,
    RemoveFromQueue,
    RemoveFromPlaylist(i64),
    // サイドバーのプレイリスト用
    PlRename(i64),
    PlDuplicate(i64),
    PlMoveUp(i64),
    PlMoveDown(i64),
    PlDelete(i64),
    PlExport(i64),
}

impl AppView {
    fn menu_items(&self, m: &ContextMenu) -> Vec<(Act, String, bool)> {
        // (動作, ラベル, 区切りを後ろに入れるか)
        if let (true, RowCtx::Playlist(pid)) = (m.sidebar, m.ctx) {
            return vec![
                (Act::PlRename(pid), tr("名前変更").into(), false),
                (Act::PlDuplicate(pid), tr("複製").into(), false),
                (Act::PlExport(pid), tr("M3U8として書き出し").into(), false),
                (Act::PlMoveUp(pid), tr("上へ移動").into(), false),
                (Act::PlMoveDown(pid), tr("下へ移動").into(), false),
                (Act::PlDelete(pid), tr("削除").into(), false),
            ];
        }
        if m.playlist_sub {
            let mut v: Vec<(Act, String, bool)> = self.snap.playlists.iter().map(|p| (Act::ToPlaylist(p.id), p.name.clone(), false)).collect();
            v.push((Act::NewPlaylist, tr("＋ 新しいプレイリスト…").into(), false));
            return v;
        }
        let all_fav = m.ids.iter().all(|id| self.track_by_id(*id).map(|t| t.favorite).unwrap_or(false));
        let single = m.ids.len() == 1;
        let mut v = vec![
            (Act::Play, tr("再生").to_string(), false),
            (Act::PlayNext, tr("次に再生").into(), false),
            (Act::AddQueue, tr("キューに追加").into(), false),
            (Act::ToPlaylistMenu, tr("プレイリストに追加 ▸").into(), false),
            (Act::ToggleFav, if all_fav { tr("お気に入りから外す").into() } else { tr("お気に入りに追加").into() }, false),
        ];
        if !single {
            v.insert(1, (Act::ShufflePlay, tr("シャッフル再生").into(), false));
        }
        if single {
            v.push((Act::GoAlbum, tr("アルバムへ").into(), false));
            v.push((Act::GoArtist, tr("アーティストへ").into(), false));
            v.push((Act::Explorer, tr("エクスプローラーで表示").into(), false));
        }
        match m.ctx {
            RowCtx::Queue => v.push((Act::RemoveFromQueue, tr("キューから削除").into(), false)),
            RowCtx::Playlist(pid) => v.push((Act::RemoveFromPlaylist(pid), tr("プレイリストから削除").into(), false)),
            _ => {}
        }
        v
    }

    pub fn render_menu(&mut self, pal: Pal, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(m) = self.menu.as_ref() else { return div().into_any_element() };
        let items = self.menu_items(m);
        let pos = m.pos;
        let mut list = div()
            .w(px(220.0))
            .py_1()
            .rounded_lg()
            .bg(pal.surface)
            .border_1()
            .border_color(pal.border)
            .shadow_lg()
            .occlude();
        for (i, (act, label, _)) in items.into_iter().enumerate() {
            let danger = matches!(act, Act::PlDelete(_));
            list = list.child(
                div()
                    .id(("menu", i))
                    .px_3()
                    .h(px(32.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_color(if danger { rgb(0xe03131).into() } else { pal.text })
                    .hover(move |s| s.bg(pal.accent.opacity(0.15)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_menu_action(act.clone(), window, cx);
                    })),
            );
        }
        div()
            .id("menu-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }))
            .child(deferred(anchored().position(pos).snap_to_window_with_margin(px(8.0)).child(list)))
            .into_any_element()
    }

    fn run_menu_action(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else { return };
        let ids = menu.ids.clone();
        let tracks: Vec<Track> = ids.iter().filter_map(|id| self.track_by_id(*id)).collect();
        match act {
            Act::Play => {
                // 選択した曲だけを新しいキューとして再生
                self.play_list(tracks, 0, cx);
            }
            Act::ShufflePlay => self.shuffle_play_list(tracks, cx),
            Act::PlayNext => {
                let n = tracks.len();
                self.queue.play_next(tracks);
                self.persist_queue();
                self.refresh_rows();
                self.toast(kp_core::tf!("{}曲を次に再生します", n), cx);
            }
            Act::AddQueue => {
                let n = tracks.len();
                self.queue.append(tracks);
                self.persist_queue();
                self.refresh_rows();
                self.toast(kp_core::tf!("{}曲をキューに追加しました", n), cx);
            }
            Act::ToggleFav => self.toggle_favorite(&ids, cx),
            Act::ToPlaylistMenu => {
                self.menu = Some(ContextMenu { playlist_sub: true, ..menu });
                cx.notify();
            }
            Act::NewPlaylist => self.open_new_playlist(ids, window, cx),
            Act::ToPlaylist(pid) => self.add_to_playlist(pid, ids, false, cx),
            Act::GoAlbum => {
                if let Some(a) = tracks.first().and_then(|t| t.album_id) {
                    self.navigate(Page::AlbumDetail(a), cx);
                }
            }
            Act::GoArtist => {
                if let Some(a) = tracks.first().and_then(|t| t.artist_ids.first().copied()) {
                    self.navigate(Page::ArtistDetail(a), cx);
                }
            }
            Act::Explorer => {
                if let Some(t) = tracks.first() {
                    #[cfg(windows)]
                    {
                        // `explorer /select,<path>` はカンマや空白を含むパスのため引数を1つにまとめる
                        use std::os::windows::process::CommandExt;
                        let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", t.path.display())).spawn();
                    }
                }
            }
            Act::RemoveFromQueue => {
                let mut idxs: Vec<usize> = ids.iter().filter_map(|id| self.queue.items().iter().position(|t| t.id == *id)).collect();
                idxs.sort_unstable_by(|a, b| b.cmp(a));
                let mut cur_removed = false;
                for i in idxs {
                    cur_removed |= self.queue.remove(i);
                }
                if cur_removed {
                    if self.queue.current().is_some() {
                        self.start_current(false, 0.0, cx);
                    } else {
                        self.stop_playback(cx);
                    }
                }
                self.persist_queue();
                self.refresh_rows();
            }
            Act::RemoveFromPlaylist(pid) => {
                if let Some(p) = self.playlist(pid) {
                    let mut items = p.track_ids.clone();
                    items.retain(|i| !ids.contains(i));
                    self.set_playlist_items(pid, items, cx);
                }
            }
            Act::PlRename(pid) => self.open_rename_playlist(pid, window, cx),
            Act::PlDuplicate(pid) => self.duplicate_playlist(pid, cx),
            Act::PlMoveUp(pid) => self.move_playlist(pid, -1, cx),
            Act::PlMoveDown(pid) => self.move_playlist(pid, 1, cx),
            Act::PlDelete(pid) => self.modal = Some(Modal::DeletePlaylist { id: pid }),
            Act::PlExport(pid) => self.export_m3u(pid, cx),
        }
        cx.notify();
    }

    pub fn open_rename_playlist(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.playlist(id).map(|p| p.name.clone()).unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        input.update(cx, |i, cx| i.focus(window, cx));
        self.modal = Some(Modal::RenamePlaylist { id, input });
        self.menu = None;
        cx.notify();
    }

    /// M3U8 の書き出し。保存先は保存ダイアログで選ぶ。
    pub fn export_m3u(&mut self, pid: i64, cx: &mut Context<Self>) {
        let Some(p) = self.playlist(pid) else { return };
        let entries: Vec<(std::path::PathBuf, String, u64)> =
            p.track_ids.iter().filter_map(|id| self.snap.track(*id)).map(|t| (t.path.clone(), format!("{} - {}", t.artist, t.title), t.duration_ms)).collect();
        let text = kp_core::m3u::write(&entries);
        let safe: String = p.name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let dir = dirs_documents();
        let rx = cx.prompt_for_new_path(&dir, Some(&format!("{safe}.m3u8")));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let r = std::fs::write(&path, text);
                let _ = this.update(cx, |this, cx| match r {
                    Ok(_) => this.toast(kp_core::tf!("書き出しました: {}", path.display()), cx),
                    Err(e) => this.toast(kp_core::tf!("書き出せません: {}", e), cx),
                });
            }
        })
        .detach();
    }

    pub fn import_m3u(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            self.toast(tr("M3Uを読み込めません"), cx);
            return;
        };
        let base = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let paths = kp_core::m3u::parse(&text, &base);
        let by_path: std::collections::HashMap<&std::path::Path, i64> = self.snap.tracks.iter().map(|t| (t.path.as_path(), t.id)).collect();
        let ids: Vec<i64> = paths.iter().filter_map(|p| by_path.get(p.as_path()).copied()).collect();
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| tr("インポート").into());
        let skipped = paths.len() - ids.len();
        self.create_playlist(name, ids, cx);
        if skipped > 0 {
            self.toast(kp_core::tf!("ライブラリにない{}曲は読み込みませんでした", skipped), cx);
        }
    }

    // ---------- モーダル ----------

    pub fn render_modal(&mut self, pal: Pal, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(modal) = self.modal.as_ref() else { return div().into_any_element() };
        let card = div().w(px(380.0)).p_5().rounded_xl().bg(pal.surface).border_1().border_color(pal.border).shadow_lg().flex().flex_col().gap_4().occlude();
        let field = |input: &Entity<InputState>| {
            div().px_3().h(px(36.0)).flex().items_center().rounded_md().border_1().border_color(pal.border).bg(pal.bg).child(Input::new(input).appearance(false).bordered(false))
        };
        let cancel = text_button("m-cancel", tr("キャンセル"), false, pal).on_click(cx.listener(|this, _, _, cx| {
            this.modal = None;
            cx.notify();
        }));
        let body = match modal {
            Modal::NewPlaylist { input, add } => {
                let (inp, add) = (input.clone(), add.clone());
                card.child(div().font_weight(FontWeight::BOLD).text_base().child(tr("新しいプレイリスト")))
                    .child(field(input))
                    .child(div().flex().justify_end().gap_2().child(cancel).child(text_button("m-ok", tr("作成"), true, pal).on_click(cx.listener(move |this, _, _, cx| {
                        let name = inp.read(cx).value().to_string();
                        this.create_playlist(name, add.clone(), cx);
                    }))))
            }
            Modal::RenamePlaylist { id, input } => {
                let (inp, id) = (input.clone(), *id);
                card.child(div().font_weight(FontWeight::BOLD).text_base().child(tr("名前変更")))
                    .child(field(input))
                    .child(div().flex().justify_end().gap_2().child(cancel).child(text_button("m-ok", tr("変更"), true, pal).on_click(cx.listener(move |this, _, _, cx| {
                        let name = inp.read(cx).value().trim().to_string();
                        if !name.is_empty() {
                            if let Some(p) = this.snap.playlists.iter_mut().find(|p| p.id == id) {
                                p.name = name.clone();
                            }
                            this.db(move |db| {
                                let _ = db.rename_playlist(id, &name);
                            });
                        }
                        this.modal = None;
                        cx.notify();
                    }))))
            }
            Modal::DeletePlaylist { id } => {
                let id = *id;
                let name = self.playlist(id).map(|p| p.name.clone()).unwrap_or_default();
                card.child(div().font_weight(FontWeight::BOLD).text_base().child(tr("プレイリストを削除")))
                    .child(div().text_color(pal.muted).child(kp_core::tf!("「{}」を削除しますか? 曲ファイルは削除されません。", name)))
                    .child(div().flex().justify_end().gap_2().child(cancel).child(text_button("m-del", tr("削除"), true, pal).on_click(cx.listener(move |this, _, _, cx| this.delete_playlist(id, cx)))))
            }
            Modal::ResetIptv => card
                .child(div().font_weight(FontWeight::BOLD).text_base().child(tr("チャンネルをリセット")))
                .child(div().text_color(pal.muted).child(tr("追加した M3U の取得元と、保存したチャンネル一覧・ロゴを削除します。")))
                .child(div().flex().justify_end().gap_2().child(cancel).child(text_button("m-iptv-reset", tr("リセット"), true, pal).on_click(cx.listener(|this, _, _, cx| this.reset_iptv(cx))))),
            Modal::OpenUrl { input } => {
                let inp = input.clone();
                card.child(div().font_weight(FontWeight::BOLD).text_base().child(tr("URL を開く")))
                    .child(field(input))
                    .child(div().text_xs().text_color(pal.muted).child(tr("http / https / HLS (.m3u8) / rtsp などの URL を入力します。")))
                    .child(div().flex().justify_end().gap_2().child(cancel).child(text_button("m-url", tr("再生"), true, pal).on_click(cx.listener(move |this, _, _, cx| {
                        let url = inp.read(cx).value().trim().to_string();
                        this.modal = None;
                        this.play_url(url, cx);
                    }))))
            }
            Modal::AddIptvSource { input } => {
                let inp = input.clone();
                card.child(div().font_weight(FontWeight::BOLD).text_base().child(tr("チャンネル一覧を追加")))
                    .child(field(input))
                    .child(div().text_xs().text_color(pal.muted).child(tr("M3U ファイルの URL (https://…) またはパスを入力します。")))
                    .child(div().flex().justify_end().gap_2().child(cancel).child(text_button("m-iptv", tr("追加して読み込む"), true, pal).on_click(cx.listener(move |this, _, _, cx| this.iptv_modal_ok(&inp, cx)))))
            }
            Modal::DuplicateAdd { playlist, ids } => {
                let (pid, ids) = (*playlist, ids.clone());
                card.child(div().font_weight(FontWeight::BOLD).text_base().child(tr("重複する曲があります")))
                    .child(div().text_color(pal.muted).child(tr("すでにプレイリストに入っている曲が含まれています。追加しますか?")))
                    .child(div().flex().justify_end().gap_2().child(cancel).child(text_button("m-add", tr("追加する"), true, pal).on_click(cx.listener(move |this, _, _, cx| {
                        this.modal = None;
                        this.add_to_playlist(pid, ids.clone(), true, cx);
                    }))))
            }
        };
        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .child(body)
            .into_any_element()
    }
}

fn dirs_documents() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Documents")).unwrap_or_else(|| std::path::PathBuf::from("."))
}

impl AppView {
    pub fn open_url_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("https://example.com/stream.m3u8"));
        input.update(cx, |i, cx| i.focus(window, cx));
        self.modal = Some(Modal::OpenUrl { input });
        self.menu = None;
        cx.notify();
    }

    /// URL (HTTP / HLS / RTSP など) をライブラリに登録せず再生する。
    /// URL を開く。M3U のチャンネル一覧なら「チャンネル」へ、1 つの配信ならそのまま再生する。
    pub fn play_url(&mut self, url: String, cx: &mut Context<Self>) {
        if !url.contains("://") {
            self.toast(tr("URL を入力してください (例: https://…)"), cx);
            return;
        }
        let path_part = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
        if path_part.ends_with(".m3u") || path_part.ends_with(".m3u8") {
            // 中身を見て、チャンネル一覧か、HLS などの 1 つの配信かを判断する (背景で)
            let tx = self.ui_tx.clone();
            std::thread::spawn(move || {
                let is_list = crate::channels::looks_like_channel_list(&url);
                let _ = tx.send(UiMsg::UrlKind(url, is_list));
            });
            return;
        }
        self.play_url_direct(url, cx);
    }

    pub fn play_url_direct(&mut self, url: String, cx: &mut Context<Self>) {
        let name = url.split(['?', '#']).next().unwrap_or(&url).trim_end_matches('/').rsplit('/').next().unwrap_or(&url).to_string();
        let title = if name.is_empty() { url.clone() } else { name };
        let ext = std::path::Path::new(url.split(['?', '#']).next().unwrap_or("")).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        // 音声だけの拡張子なら音楽エンジンで、それ以外 (HLS など) は動画エンジンで再生する
        let audio_only = kp_library::AUDIO_EXTENSIONS.contains(&ext.as_str());
        self.url_counter += 1;
        let track = Track {
            id: -(1000 + self.url_counter as i64),
            search_key: title.to_lowercase(),
            title,
            path: std::path::PathBuf::from(&url),
            artist: String::new(),
            artist_ids: vec![],
            album: String::new(),
            album_id: None,
            track_no: 0,
            disc_no: 0,
            duration_ms: 0,
            added_at: 0,
            favorite: false,
            missing: false,
            kind: if audio_only { kp_core::model::MediaKind::Audio } else { kp_core::model::MediaKind::Video },
            artwork: None,
        };
        self.play_list(vec![track], 0, cx);
    }
}
