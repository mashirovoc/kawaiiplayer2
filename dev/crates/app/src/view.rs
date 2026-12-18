//! ルートビュー: サイドバー、ヘッダー、プレイヤーバー、キー操作。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::AnimationExt;
use gpui_kit::*;
use kp_core::i18n;
use kp_core::model::format_duration;
use kp_core::queue::Repeat;

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Pal::new(&self.palette);
        let width = f32::from(window.viewport_size().width);
        let collapsed = width < 1000.0;

        // 動画の再生画面 (と全画面) では、サイドバー・ヘッダー・プレイヤーバーを出さず、映像だけを出す
        let fs_video = self.video_active && (self.page() == Page::Video || window.is_fullscreen());
        let main = if fs_video {
            div()
        } else {
            div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.render_header(pal, cx))
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_root(window, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(self.render_page(width, collapsed, pal, window, cx))
                            // ページが切り替わるたびに、ふわっと下から現れる
                            .with_animation(("page", self.page_epoch as usize), gpui_kit::Animation::new(std::time::Duration::from_millis(260)).with_easing(gpui_kit::ease_out_quint()), |el, d| el.opacity(0.15 + 0.85 * d).mt(px((1.0 - d) * 16.0))),
                    ),
            )
        };

        let content: AnyElement = if fs_video {
            let v = self.render_video_view(window, pal, cx);
            div().flex_1().min_h_0().flex().flex_col().child(v).into_any_element()
        } else if self.detail_open && self.queue.current().is_some() {
            self.render_detail(width, pal, cx)
        } else {
            self.detail_open = false;
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(div().flex_1().min_h_0().flex().child(self.render_sidebar(collapsed, pal, cx)).child(main))
                .child(self.render_player_bar(pal, cx))
                .into_any_element()
        };

        div()
            .id("root")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(pal.bg)
            .text_color(pal.text)
            .font_family(kp_core::i18n::language().font_family())
            .text_sm()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                let paths = paths.paths().to_vec();
                // 動画の再生中に字幕ファイルをドロップしたら、字幕として追加する
                if this.video_active && paths.iter().all(|p| crate::video_view::is_subtitle(p)) {
                    for p in paths {
                        this.add_subtitle(p, cx);
                    }
                } else {
                    this.play_external(paths, cx);
                }
            }))
            .child(content)
            .when_some(self.toast.as_ref().map(|t| t.0.clone()), |this, msg| {
                this.child(
                    div().absolute().bottom(px(100.0)).left_0().right_0().flex().justify_center().child(
                        div().px_4().py_2().rounded_lg().bg(pal.text).text_color(pal.bg).shadow_md().max_w(px(640.0)).child(msg),
                    ),
                )
            })
            .child(self.render_menu(pal, cx))
            .child(self.render_modal(pal, cx))
    }
}

impl AppView {
    pub fn focus_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    fn any_input_focused(&self, window: &Window, cx: &App) -> bool {
        let mut hs = vec![self.search.read(cx).focus_handle(cx), self.folder_input.read(cx).focus_handle(cx), self.theme_input.read(cx).focus_handle(cx)];
        match &self.modal {
            Some(Modal::NewPlaylist { input, .. }) | Some(Modal::RenamePlaylist { input, .. }) | Some(Modal::OpenUrl { input }) | Some(Modal::AddIptvSource { input }) => hs.push(input.read(cx).focus_handle(cx)),
            _ => {}
        }
        hs.iter().any(|h| h.is_focused(window))
    }

    pub fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let key = ks.key.as_str();
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        if key == "escape" && window.is_fullscreen() {
            window.toggle_fullscreen();
            cx.notify();
            return;
        }
        if key == "escape" {
            if self.menu.is_none() && self.modal.is_none() && self.detail_open {
                self.detail_open = false;
                cx.notify();
                return;
            }
            if self.menu.is_some() || self.modal.is_some() {
                self.menu = None;
                self.modal = None;
                cx.notify();
            }
            self.focus_root(window, cx);
            return;
        }
        if key == "u" && ctrl {
            self.open_url_dialog(window, cx);
            return;
        }
        if key == "f" && ctrl {
            self.search.update(cx, |s, cx| s.focus(window, cx));
            return;
        }
        // テキスト入力中は単独キーのショートカットを無効化
        if self.any_input_focused(window, cx) || self.modal.is_some() {
            return;
        }
        if self.video_active {
            let vol = self.settings.volume as i32;
            match (key, ctrl) {
                ("up", false) => {
                    self.set_volume((vol + 5).min(self.vol_max() as i32) as u8, cx);
                    return;
                }
                ("down", false) => {
                    self.set_volume((vol - 5).max(0) as u8, cx);
                    return;
                }
                ("pageup", false) => {
                    self.chapter_step(-1, cx);
                    return;
                }
                ("pagedown", false) => {
                    self.chapter_step(1, cx);
                    return;
                }
                ("s", false) => {
                    self.screenshot(cx);
                    return;
                }
                (".", false) => {
                    self.toggle_fullscreen(window, cx);
                    return;
                }
                ("pageup", false) => {
                    self.chapter_step(-1, cx);
                    return;
                }
                ("pagedown", false) => {
                    self.chapter_step(1, cx);
                    return;
                }
                ("s", false) => {
                    self.screenshot(cx);
                    return;
                }
                (".", false) => {
                    self.cycle_track(kp_player::TrackKind::Sub, cx);
                    return;
                }
                ("pageup", false) => {
                    self.chapter_step(-1, cx);
                    return;
                }
                ("pagedown", false) => {
                    self.chapter_step(1, cx);
                    return;
                }
                ("s", false) => {
                    self.screenshot(cx);
                    return;
                }
                (".", false) => {
                    self.cycle_track(kp_player::TrackKind::Audio, cx);
                    return;
                }
                ("pageup", false) => {
                    self.chapter_step(-1, cx);
                    return;
                }
                ("pagedown", false) => {
                    self.chapter_step(1, cx);
                    return;
                }
                ("s", false) => {
                    self.screenshot(cx);
                    return;
                }
                (".", false) => {
                    self.send(kp_player::Cmd::FrameStep(false));
                    return;
                }
                ("pageup", false) => {
                    self.chapter_step(-1, cx);
                    return;
                }
                ("pagedown", false) => {
                    self.chapter_step(1, cx);
                    return;
                }
                ("s", false) => {
                    self.screenshot(cx);
                    return;
                }
                (".", false) => {
                    self.send(kp_player::Cmd::FrameStep(true));
                    return;
                }
                _ => {}
            }
        }
        match (key, ctrl) {
            ("space", false) => self.toggle_play(cx),
            ("left", false) if ks.modifiers.shift => self.seek_rel(-60.0, cx),
            ("right", false) if ks.modifiers.shift => self.seek_rel(60.0, cx),
            ("left", false) => self.seek_rel(-5.0, cx),
            ("right", false) => self.seek_rel(5.0, cx),
            ("left", true) => self.prev(cx),
            ("right", true) => self.next(cx),
            ("m", false) => self.toggle_mute(cx),
            ("l", false) => self.ab_cycle(cx),
            ("[", false) => self.change_speed(false, cx),
            ("]", false) => self.change_speed(true, cx),
            ("up", false) => self.move_cursor(-1, ks.modifiers.shift, cx),
            ("down", false) => self.move_cursor(1, ks.modifiers.shift, cx),
            ("enter", false) => {
                if let Some(i) = self.cursor.or_else(|| self.rows.iter().position(|id| self.selection.contains(id))) {
                    self.play_rows_from(i, cx);
                }
            }
            ("a", true) => {
                self.selection = self.rows.iter().copied().collect();
                cx.notify();
            }
            _ => {}
        }
    }

    fn move_cursor(&mut self, delta: i32, extend: bool, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let cur = self.cursor.unwrap_or(if delta > 0 { usize::MAX } else { 0 });
        let next = if cur == usize::MAX { 0 } else { (cur as i32 + delta).clamp(0, self.rows.len() as i32 - 1) as usize };
        self.cursor = Some(next);
        if extend {
            let a = self.anchor.unwrap_or(next);
            let (lo, hi) = (a.min(next), a.max(next));
            self.selection = self.rows[lo..=hi].iter().copied().collect();
        } else {
            self.selection = [self.rows[next]].into_iter().collect();
            self.anchor = Some(next);
        }
        let target = self.row_to_entry(next);
        self.list_scroll.scroll_to_item(target, ScrollStrategy::Nearest);
        cx.notify();
    }

    pub fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.vid_drag {
            self.vslider_from_pos(id, ev.position, cx);
        } else if let Some(id) = self.sound_drag {
            self.sound_set_from_pos(id, ev.position, cx);
        } else if self.seek_drag.is_some() {
            self.seek_drag = Some(frac_in(self.seek_bounds.get(), ev.position.x));
            cx.notify();
        } else if self.vol_drag {
            let f = frac_in(self.vol_bounds.get(), ev.position.x);
            self.set_volume((f * self.vol_max()).round() as u8, cx);
        }
    }

    pub fn on_mouse_up(&mut self, _ev: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.seek_drag.take() {
            let to = f as f64 * self.duration;
            self.seek_to(to, cx);
        }
        self.vol_drag = false;
        self.vid_drag = None;
        if self.sound_drag.take().is_some() {
            self.save_settings();
        }
    }

    // ---------- サイドバー ----------

    fn nav_item(&self, id: impl Into<ElementId>, ic: &str, label: String, active: bool, collapsed: bool, pal: Pal, cx: &mut Context<Self>, page: Page) -> Stateful<Div> {
        let color = if active { pal.accent } else { pal.text };
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_3()
            .h(px(36.0))
            .px_3()
            .mx_2()
            .rounded_md()
            .cursor_pointer()
            .text_color(color)
            .when(active, |s| s.bg(pal.accent.opacity(0.14)).font_weight(FontWeight::SEMIBOLD))
            .hover(move |s| s.bg(pal.accent.opacity(0.10)))
            .child(icon(ic, 18.0, color))
            .when(!collapsed, |s| s.child(div().flex_1().truncate().child(label)))
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(page, cx)))
    }

    fn render_sidebar(&mut self, collapsed: bool, pal: Pal, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page();
        let w = if collapsed { 56.0 } else { 224.0 };
        let mut pls = div().flex().flex_col().gap_0p5();
        for p in self.snap.playlists.iter() {
            let pid = p.id;
            let active = page == Page::Playlist(pid);
            let item = self
                .nav_item(("pl", pid as usize), "list-music", p.name.clone(), active, collapsed, pal, cx, Page::Playlist(pid))
                .drag_over::<DragTracks>(move |s, _, _, _| s.bg(pal.accent.opacity(0.28)))
                .on_drop(cx.listener(move |this, d: &DragTracks, _, cx| this.add_to_playlist(pid, d.ids.clone(), false, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        this.menu = Some(ContextMenu { pos: ev.position, ids: vec![pid], ctx: RowCtx::Playlist(pid), playlist_sub: false, sidebar: true });
                        cx.notify();
                    }),
                );
            pls = pls.child(item);
        }
        let queue_item = self
            .nav_item("nav-queue", "list-video", tr("再生キュー").into(), page == Page::Queue, collapsed, pal, cx, Page::Queue)
            .drag_over::<DragTracks>(move |s, _, _, _| s.bg(pal.accent.opacity(0.28)))
            .on_drop(cx.listener(|this, d: &DragTracks, _, cx| {
                let tracks = d.ids.iter().filter_map(|id| this.track_by_id(*id)).collect();
                this.queue.append(tracks);
                this.persist_queue();
                this.refresh_rows();
                cx.notify();
            }));

        div()
            .id("sidebar")
            .w(px(w))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(pal.surface)
            .border_r_1()
            .border_color(pal.border)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_root(window, cx)))
            .child(
                div()
                    .h(px(64.0))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .child(img(asset_path("default_art.png")).size(px(36.0)).rounded_full().object_fit(ObjectFit::Cover))
            )
            .child(self.nav_item("nav-lib", "music", tr("ライブラリ").into(), page == Page::Library, collapsed, pal, cx, Page::Library))
            .child(self.nav_item("nav-alb", "disc-3", tr("アルバム").into(), matches!(page, Page::Albums | Page::AlbumDetail(_)), collapsed, pal, cx, Page::Albums))
            .child(self.nav_item("nav-art", "mic-vocal", tr("アーティスト").into(), matches!(page, Page::Artists | Page::ArtistDetail(_)), collapsed, pal, cx, Page::Artists))
            .child(queue_item)
            .child(self.nav_item("nav-ch", "tv", tr("チャンネル").into(), page == Page::Channels, collapsed, pal, cx, Page::Channels))
            .child(self.nav_item("nav-fav", "heart", tr("お気に入り").into(), page == Page::Favorites, collapsed, pal, cx, Page::Favorites))
            .child(div().my_2().mx_3().h(px(1.0)).bg(pal.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .h(px(28.0))
                    .text_xs()
                    .text_color(pal.muted)
                    .when(!collapsed, |s| s.child(tr("プレイリスト")))
                    .child(
                        icon_button("pl-add", "plus", 14.0, pal.text, pal.accent.opacity(0.15))
                            .size(px(24.0))
                            .on_click(cx.listener(|this, _, window, cx| this.open_new_playlist(vec![], window, cx))),
                    ),
            )
            .child(div().id("pl-list").flex_1().min_h_0().overflow_y_scroll().child(pls))
            .child(div().my_2().mx_3().h(px(1.0)).bg(pal.border))
            .child(div().pb_2().child(self.nav_item("nav-set", "settings", tr("設定").into(), page == Page::Settings, collapsed, pal, cx, Page::Settings)))
    }

    // ---------- ヘッダー ----------

    fn render_header(&mut self, pal: Pal, cx: &mut Context<Self>) -> impl IntoElement {
        let can_back = self.hist_idx > 0;
        let can_fwd = self.hist_idx + 1 < self.history.len();
        let dim = |on: bool| if on { pal.text } else { pal.muted.opacity(0.5) };
        div()
            .h(px(56.0))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .border_b_1()
            .border_color(pal.border)
            .child(icon_button("back", "arrow-left", 16.0, dim(can_back), pal.accent.opacity(0.15)).on_click(cx.listener(|this, _, _, cx| this.back(cx))))
            .child(icon_button("fwd", "arrow-right", 16.0, dim(can_fwd), pal.accent.opacity(0.15)).on_click(cx.listener(|this, _, _, cx| this.forward(cx))))
            .child(
                div()
                    .ml_2()
                    .w(px(440.0))
                    .max_w_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .h(px(34.0))
                    .rounded_full()
                    .bg(pal.surface)
                    .border_1()
                    .border_color(pal.border)
                    .child(icon("search", 15.0, pal.muted))
                    .child(div().flex_1().child(Input::new(&self.search).appearance(false).bordered(false).cleanable(true))),
            )
            .child(icon_button("hd-url", "link", 16.0, pal.text, pal.accent.opacity(0.15)).tooltip(|w, cx| Tooltip::new(tr("URL を開く (Ctrl+U)")).build(w, cx)).on_click(cx.listener(|this, _, window, cx| this.open_url_dialog(window, cx))))
            .when(self.scan.is_some(), |s| {
                let p = self.scan.as_ref().map(|s| s.progress.clone()).unwrap_or_default();
                s.child(div().ml_auto().flex().items_center().gap_2().text_xs().text_color(pal.muted).child(spinner(14.0, pal.accent)).child(kp_core::tf!("スキャン中… {}/{}", p.scanned, p.total)))
            })
    }

    // ---------- プレイヤーバー ----------

    fn render_player_bar(&mut self, pal: Pal, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.queue.current().cloned();
        let art = cur.as_ref().and_then(|t| self.track_artwork(t));
        let vol = if self.settings.muted { 0.0 } else { self.settings.volume as f32 / self.vol_max() };
        let hover = pal.accent.opacity(0.15);
        let active_or = |on: bool| if on { pal.accent } else { pal.text };
        let fav = cur.as_ref().map(|t| t.favorite).unwrap_or(false);
        let cur_id = cur.as_ref().map(|t| t.id);

        let left = div()
            .w(px(280.0))
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .id("pb-info")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_3()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.video_active {
                            this.navigate(Page::Video, cx);
                        } else if this.queue.current().is_some() {
                            this.detail_open = true;
                            cx.notify();
                        }
                    }))
                    .child(artwork(art, 56.0, pal))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(cur.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| tr("再生していません").into())))
                            .child(div().truncate().text_xs().text_color(pal.muted).child(cur.as_ref().map(|t| t.artist.clone()).unwrap_or_default())),
                    ),
            )
            .child(
                icon_button("pb-fav", if fav { "heart-filled" } else { "heart" }, 16.0, if fav { pal.accent } else { pal.muted }, hover).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(id) = cur_id {
                        this.toggle_favorite(&[id], cx);
                    }
                })),
            );

        let controls = self.controls_el(pal, cx);
        let seek = self.seek_el(pal, cx);

        let right = div()
            .w(px(240.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .gap_1()
            .child(icon_button("pb-mini", "picture-in-picture-2", 16.0, active_or(self.mini.is_some()), hover).on_click(cx.listener(|this, _, _, cx| this.toggle_mini(cx))))
            .child(icon_button("pb-queue", "list-video", 16.0, active_or(self.page() == Page::Queue), hover).on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Queue, cx))))
            .child(
                icon_button("pb-mute", if self.settings.muted || vol == 0.0 { "volume-x" } else { "volume-2" }, 16.0, pal.text, hover)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_mute(cx))),
            )
            .child(div().w(px(96.0)).child(slider("vol", vol, self.vol_bounds.clone(), pal).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.vol_drag = true;
                    let f = frac_in(this.vol_bounds.get(), ev.position.x);
                    this.set_volume((f * this.vol_max()).round() as u8, cx);
                }),
            )));

        div()
            .id("player-bar")
            .h(px(88.0))
            .flex_none()
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .bg(pal.surface)
            .border_t_1()
            .border_color(pal.border)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_root(window, cx)))
            .child(left)
            .child(div().flex_1().min_w_0().flex().flex_col().items_center().gap_0p5().child(controls).child(seek))
            .child(right)
    }

    pub fn controls_el(&mut self, pal: Pal, cx: &mut Context<Self>) -> Div {
        let hover = pal.accent.opacity(0.15);
        let active_or = |on: bool| if on { pal.accent } else { pal.text };
        let repeat_icon = if self.queue.repeat == Repeat::One { "repeat-1" } else { "repeat" };
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .child(icon_button("pb-shuf", "shuffle", 16.0, active_or(self.queue.shuffled()), hover).on_click(cx.listener(|this, _, _, cx| this.toggle_shuffle(cx))))
            .child(icon_button("pb-prev", "skip-back", 18.0, pal.text, hover).on_click(cx.listener(|this, _, _, cx| this.prev(cx))))
            .child(
                div()
                    .id("pb-play")
                    .size(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(pal.accent)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .child(icon(if self.playing { "pause" } else { "play" }, 20.0, pal.accent_fg))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx))),
            )
            .child(icon_button("pb-next", "skip-forward", 18.0, pal.text, hover).on_click(cx.listener(|this, _, _, cx| this.next(cx))))
            .child(icon_button("pb-rep", repeat_icon, 16.0, active_or(self.queue.repeat != Repeat::Off), hover).on_click(cx.listener(|this, _, _, cx| this.cycle_repeat(cx))))
    }

    pub fn seek_el(&mut self, pal: Pal, cx: &mut Context<Self>) -> Div {
        let pos = self.seek_drag.map(|f| f as f64 * self.duration).unwrap_or(self.position);
        let frac = if self.duration > 0.0 { (pos / self.duration) as f32 } else { 0.0 };
        let remain = (self.duration - pos).max(0.0);
        let fmt = |s: f64| format_duration((s * 1000.0) as u64);
        div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .child(div().w(px(44.0)).text_xs().text_color(pal.muted).flex().justify_end().child(fmt(pos)))
            .child(div().flex_1().child(
                slider("seek", frac, self.seek_bounds.clone(), pal)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            if this.loaded {
                                this.seek_drag = Some(frac_in(this.seek_bounds.get(), ev.position.x));
                                cx.notify();
                            }
                        }),
                    )
                    // 動画ではマウスを乗せた位置のプレビューを出す
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                        if this.video_active {
                            this.seek_hover = Some(frac_in(this.seek_bounds.get(), ev.position.x));
                            cx.notify();
                        }
                    }))
                    .on_hover(cx.listener(|this, h: &bool, _, cx| {
                        if !*h && this.seek_hover.is_some() {
                            this.seek_hover = None;
                            cx.notify();
                        }
                    })),
            ))
            .child(div().w(px(44.0)).text_xs().text_color(pal.muted).child(format!("-{}", fmt(remain))))
    }
}
