//! 動画の再生画面: 映像フレームの表示、操作 UI のオーバーレイ、トラック/アスペクトのメニュー。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_player::{Cmd, Fit, TrackKind};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 映像を描画する最大ピクセル数 (これを超えるときは縮小して描き、GPU が拡大する)
const MAX_RENDER_PIXELS: f32 = 2_100_000.0;
/// マウスが止まってから操作 UI を隠すまで
const HIDE_AFTER: Duration = Duration::from_millis(1200);
/// マウスが映像の外へ出てから隠すまで
const HIDE_AFTER_LEAVE: Duration = Duration::from_millis(300);
const SUB_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "sup"];

pub fn is_subtitle(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| SUB_EXTS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
}

impl AppView {
    /// 描画サイズを動画エンジンへ伝え、新しいフレームがあれば画像にする。
    pub fn update_video(&mut self, window: &mut Window) -> bool {
        let Some(v) = &self.video else { return false };
        // ミニウィンドウだけに映像が出ているときは、そちらの大きさに合わせて描く
        let b = if self.mini.is_some() && self.page() != Page::Video { self.mini_bounds.get() } else { self.video_bounds.get() };
        let scale = window.scale_factor();
        let (mut w, mut h) = (f32::from(b.size.width) * scale, f32::from(b.size.height) * scale);
        if w >= 2.0 && h >= 2.0 {
            let px = w * h;
            if px > MAX_RENDER_PIXELS {
                let k = (MAX_RENDER_PIXELS / px).sqrt();
                w *= k;
                h *= k;
            }
            v.set_target(w as u32, h as u32);
        }
        let Some(f) = v.take_frame() else { return false };
        self.video_seq = f.seq;
        let Some(img) = image::RgbaImage::from_raw(f.w, f.h, f.bgra) else { return false };
        // RenderImage は BGRA の並びで保持する (mpv の bgr0 + A=255 をそのまま渡す)
        let new = Arc::new(RenderImage::new(vec![image::Frame::new(img)]));
        if let Some(old) = self.video_image.replace(new) {
            let _ = window.drop_image(old);
        }
        true
    }

    pub fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.toggle_fullscreen();
        self.last_mouse_move = Instant::now();
        cx.notify();
    }

    pub fn controls_visible(&self) -> bool {
        if !self.playing || self.video_menu.is_some() || self.video_panel.is_some() || self.controls_hover {
            return true;
        }
        if self.video_hover {
            self.last_mouse_move.elapsed() < HIDE_AFTER
        } else {
            self.left_video_at.elapsed() < HIDE_AFTER_LEAVE
        }
    }

    pub fn cycle_track(&mut self, kind: TrackKind, cx: &mut Context<Self>) {
        let list: Vec<(i64, bool)> = self.tracks.iter().filter(|t| t.kind == kind).map(|t| (t.id, t.selected)).collect();
        if list.is_empty() {
            return;
        }
        let cur = list.iter().position(|(_, s)| *s);
        // 字幕は「オフ」も循環に含める
        let next: Option<i64> = match (kind, cur) {
            (TrackKind::Sub, Some(i)) if i + 1 >= list.len() => None,
            (_, Some(i)) => Some(list[(i + 1) % list.len()].0),
            (_, None) => Some(list[0].0),
        };
        self.select_track(kind, next, cx);
    }

    pub fn select_track(&mut self, kind: TrackKind, id: Option<i64>, cx: &mut Context<Self>) {
        self.send(Cmd::SetTrack { kind, id });
        for t in self.tracks.iter_mut().filter(|t| t.kind == kind) {
            t.selected = Some(t.id) == id;
        }
        let name = match kind {
            TrackKind::Audio => tr("音声"),
            TrackKind::Sub => tr("字幕"),
            TrackKind::Video => tr("映像"),
        };
        let label = id.and_then(|i| self.tracks.iter().find(|t| t.kind == kind && t.id == i)).map(|t| track_label(t)).unwrap_or_else(|| tr("オフ").into());
        self.toast(format!("{name}: {label}"), cx);
    }

    pub fn set_aspect(&mut self, a: &str, cx: &mut Context<Self>) {
        self.aspect = a.to_string();
        self.send(Cmd::Aspect(a.to_string()));
        cx.notify();
    }

    pub fn set_fit(&mut self, f: Fit, cx: &mut Context<Self>) {
        self.fit = f;
        self.send(Cmd::Fit(f));
        cx.notify();
    }

    pub fn add_subtitle(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        self.send(Cmd::AddSub(path));
        self.toast(tr("字幕を追加しました"), cx);
    }

    pub fn open_subtitle_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(p) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.add_subtitle(p, cx));
                }
            }
        })
        .detach();
    }

    pub fn render_video_view(&mut self, window: &mut Window, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        let Some(t) = self.now_track.clone().filter(|_| self.video_active) else {
            return div().flex_1().flex().items_center().justify_center().text_color(pal.muted).child(tr("再生中の動画はありません")).into_any_element();
        };
        let visible = self.controls_visible();
        let fs = window.is_fullscreen();
        // 映像の上に重ねるので、文字・アイコンは白系で固定する
        let ov = Pal { text: white(), muted: white().opacity(0.7), surface: black().opacity(0.0), border: white().opacity(0.25), ..pal };
        let bounds = self.video_bounds.clone();

        let mut root = div()
            .id("video-view")
            .relative()
            .flex_1()
            .min_h_0()
            .size_full()
            .bg(black())
            .overflow_hidden()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.video_hover = *hovered;
                if *hovered {
                    this.last_mouse_move = Instant::now();
                } else {
                    this.left_video_at = Instant::now();
                }
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                this.last_mouse_move = Instant::now();
                cx.notify();
            }))
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full());

        if let Some(img) = &self.video_image {
            root = root.child(gpui_kit::img(ImageSource::Render(img.clone())).absolute().size_full().object_fit(ObjectFit::Fill));
        }
        // クリックで再生/一時停止、ダブルクリックで全画面
        root = root.child(
            div().id("video-click").absolute().size_full().on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                // 操作バー・メニューの上でのクリックは、再生/一時停止にしない (バーはクリックを下の層へ通すため)
                if this.controls_hover || this.menu_hover {
                    return;
                }
                this.video_menu = None;
                if ev.click_count() >= 2 {
                    this.toggle_fullscreen(window, cx);
                } else {
                    this.toggle_play(cx);
                }
            })),
        );

        if visible {
            // 上部: 戻る + タイトル
            root = root.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(64.0))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .bg(black().opacity(0.55))
                    .id("vv-top")
                    .on_hover(cx.listener(|this, h: &bool, _, cx| {
                        this.controls_hover = *h;
                        cx.notify();
                    }))
                    .child(icon_button("vv-back", "arrow-left", 18.0, ov.text, white().opacity(0.15)).on_click(cx.listener(|this, _, window, cx| {
                        if window.is_fullscreen() {
                            window.toggle_fullscreen();
                        }
                        this.back(cx);
                    })))
                    .child(div().flex_1().truncate().text_color(ov.text).font_weight(FontWeight::SEMIBOLD).child(t.title.clone())),
            );

            // 下部: シーク + 操作
            let speed = format!("{}x", self.speed);
            let hover = white().opacity(0.15);
            let has_audio = self.tracks.iter().filter(|t| t.kind == TrackKind::Audio).count() > 0;
            let has_sub = self.tracks.iter().any(|t| t.kind == TrackKind::Sub);
            let sub_on = self.tracks.iter().any(|t| t.kind == TrackKind::Sub && t.selected);
            let vol = if self.settings.muted { 0.0 } else { self.settings.volume as f32 / self.vol_max() };
            let right = div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .id("vv-speed")
                        .px_2()
                        .h(px(30.0))
                        .flex()
                        .items_center()
                        .rounded_md()
                        .cursor_pointer()
                        .text_color(ov.text)
                        .hover(move |s| s.bg(hover))
                        .child(speed)
                        .on_click(cx.listener(|this, _, _, cx| {
                            // 1x → 1.25x → 1.5x → 2x → 0.5x → 0.75x → 1x
                            const NEXT: [(f64, f64); 8] = [(0.25, 0.5), (0.5, 0.75), (0.75, 1.0), (1.0, 1.25), (1.25, 1.5), (1.5, 2.0), (2.0, 0.5), (4.0, 1.0)];
                            let n = NEXT.iter().find(|(a, _)| (*a - this.speed).abs() < 0.01).map(|(_, b)| *b).unwrap_or(1.0);
                            this.speed = n;
                            this.send(Cmd::Speed(n));
                            cx.notify();
                        })),
                )
                .child(icon_button("vv-audio", "languages", 17.0, if has_audio { ov.text } else { ov.muted }, hover).tooltip(|w, cx| Tooltip::new(tr("音声トラック")).build(w, cx)).on_click(cx.listener(|this, _, _, cx| {
                    this.video_menu = if this.video_menu == Some(VideoMenu::Audio) { None } else { Some(VideoMenu::Audio) };
                    cx.notify();
                })))
                .child(icon_button("vv-sub", "captions", 17.0, if sub_on { pal.accent } else if has_sub { ov.text } else { ov.muted }, hover).tooltip(|w, cx| Tooltip::new(tr("字幕")).build(w, cx)).on_click(cx.listener(|this, _, _, cx| {
                    this.video_menu = if this.video_menu == Some(VideoMenu::Sub) { None } else { Some(VideoMenu::Sub) };
                    cx.notify();
                })))
                .child(icon_button("vv-panel", "sliders-horizontal", 17.0, if self.video_panel.is_some() { pal.accent } else { ov.text }, hover).tooltip(|w, cx| Tooltip::new(tr("映像・字幕・再生・情報の設定")).build(w, cx)).on_click(cx.listener(|this, _, _, cx| {
                    this.video_panel = if this.video_panel.is_some() { None } else { Some(PanelTab::Video) };
                    this.video_menu = None;
                    cx.notify();
                })))
                .child(icon_button("vv-aspect", "ratio", 17.0, ov.text, hover).tooltip(|w, cx| Tooltip::new(tr("画面サイズ・縦横比")).build(w, cx)).on_click(cx.listener(|this, _, _, cx| {
                    this.video_menu = if this.video_menu == Some(VideoMenu::Aspect) { None } else { Some(VideoMenu::Aspect) };
                    cx.notify();
                })))
                .child(icon_button("vv-mute", if self.settings.muted || vol == 0.0 { "volume-x" } else { "volume-2" }, 17.0, ov.text, hover).on_click(cx.listener(|this, _, _, cx| this.toggle_mute(cx))))
                .child(div().w(px(90.0)).child(slider("vv-vol", vol, self.vol_bounds.clone(), ov).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                        this.vol_drag = true;
                        let f = frac_in(this.vol_bounds.get(), ev.position.x);
                        this.set_volume((f * this.vol_max()).round() as u8, cx);
                    }),
                )))
                .child(icon_button("vv-mini", "picture-in-picture-2", 17.0, ov.text, hover).tooltip(|w, cx| Tooltip::new(tr("ミニウィンドウ (常に手前)")).build(w, cx)).on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_mini(cx);
                    if this.mini.is_some() {
                        this.back(cx);
                    }
                })))
                .child(icon_button("vv-fs", if fs { "minimize" } else { "maximize" }, 17.0, ov.text, hover).tooltip(|w, cx| Tooltip::new(tr("全画面 (F)")).build(w, cx)).on_click(cx.listener(|this, _, window, cx| this.toggle_fullscreen(window, cx))));
            let seek = self.seek_el(ov, cx);
            let controls = self.controls_el(ov, cx);
            root = root.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .px_5()
                    .pt_8()
                    .pb_3()
                    .bg(black().opacity(0.6))
                    .id("vv-bottom")
                    .on_hover(cx.listener(|this, h: &bool, _, cx| {
                        this.controls_hover = *h;
                        cx.notify();
                    }))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(seek)
                    .child(div().flex().items_center().child(div().flex_1()).child(div().flex_none().child(controls)).child(div().flex_1().flex().justify_end().child(right))),
            );
            // シークバーにマウスを乗せているときのプレビュー (時間 + 画像)
            if let (Some(f), true) = (self.seek_hover, self.duration > 0.0) {
                let b = self.seek_bounds.get();
                let w = 168.0;
                let x = (f32::from(b.origin.x) + f * f32::from(b.size.width) - w / 2.0).clamp(8.0, (f32::from(window.viewport_size().width) - w - 8.0).max(8.0));
                let secs = f as f64 * self.duration;
                let idx = ((f * SEEK_THUMBS as f32) as usize).min(SEEK_THUMBS - 1);
                let id = self.now_track.as_ref().map(|t| t.id).unwrap_or(0);
                let pic = self.seek_ready.contains(&idx).then(|| seek_thumb_path(id, idx));
                root = root.child(
                    div()
                        .absolute()
                        .left(px(x))
                        .bottom(px(112.0))
                        .w(px(w))
                        .rounded_md()
                        .overflow_hidden()
                        .bg(black().opacity(0.85))
                        .border_1()
                        .border_color(white().opacity(0.25))
                        .flex()
                        .flex_col()
                        .when_some(pic, |s, p| s.child(img(p).w(px(w)).h(px(w * 9.0 / 16.0)).object_fit(ObjectFit::Cover)))
                        .child(div().py_1().flex().justify_center().text_xs().text_color(white()).child(kp_core::model::format_duration((secs * 1000.0) as u64))),
                );
            }
            if let Some(tab) = self.video_panel {
                root = root.child(self.render_video_panel(tab, pal, cx));
            }
            if let Some(menu) = self.video_menu {
                root = root.child(self.render_video_menu(menu, pal, cx));
            }
        }
        root.into_any_element()
    }

    fn render_video_menu(&mut self, menu: VideoMenu, pal: Pal, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut list = div().w(px(300.0)).max_h(px(360.0)).py_1().rounded_lg().bg(pal.surface).border_1().border_color(pal.border).shadow_lg().flex().flex_col();
        let item = |id: (&'static str, usize), label: String, on: bool| {
            div()
                .id(id)
                .px_3()
                .h(px(32.0))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .text_color(if on { pal.accent } else { pal.text })
                .hover(move |s| s.bg(pal.accent.opacity(0.12)))
                .child(div().w(px(16.0)).child(if on { icon("check", 14.0, pal.accent).into_any_element() } else { div().into_any_element() }))
                .child(div().flex_1().truncate().child(label))
        };
        match menu {
            VideoMenu::Audio => {
                let tracks: Vec<_> = self.tracks.iter().filter(|t| t.kind == TrackKind::Audio).cloned().collect();
                if tracks.is_empty() {
                    list = list.child(div().px_3().py_2().text_color(pal.muted).child(tr("音声トラックがありません")));
                }
                for (i, t) in tracks.into_iter().enumerate() {
                    let id = t.id;
                    list = list.child(item(("vm-a", i), track_label(&t), t.selected).on_click(cx.listener(move |this, _, _, cx| {
                        this.video_menu = None;
                        this.select_track(TrackKind::Audio, Some(id), cx);
                    })));
                }
            }
            VideoMenu::Sub => {
                let tracks: Vec<_> = self.tracks.iter().filter(|t| t.kind == TrackKind::Sub).cloned().collect();
                let none_selected = !tracks.iter().any(|t| t.selected);
                list = list.child(item(("vm-s", 999), tr("オフ").into(), none_selected).on_click(cx.listener(|this, _, _, cx| {
                    this.video_menu = None;
                    this.select_track(TrackKind::Sub, None, cx);
                })));
                for (i, t) in tracks.into_iter().enumerate() {
                    let id = t.id;
                    list = list.child(item(("vm-s", i), track_label(&t), t.selected).on_click(cx.listener(move |this, _, _, cx| {
                        this.video_menu = None;
                        this.select_track(TrackKind::Sub, Some(id), cx);
                    })));
                }
                list = list.child(div().my_1().h(px(1.0)).bg(pal.border)).child(item(("vm-s", 1000), tr("字幕ファイルを追加…").into(), false).on_click(cx.listener(|this, _, _, cx| {
                    this.video_menu = None;
                    this.open_subtitle_dialog(cx);
                })));
            }
            VideoMenu::Aspect => {
                for (i, (label, a)) in [(tr("元の比率"), "-1"), ("16:9", "16:9"), ("4:3", "4:3"), ("21:9", "21:9"), ("1:1", "1:1")].into_iter().enumerate() {
                    list = list.child(item(("vm-r", i), label.into(), self.aspect == a).on_click(cx.listener(move |this, _, _, cx| {
                        this.video_menu = None;
                        this.set_aspect(a, cx);
                    })));
                }
                list = list.child(div().my_1().h(px(1.0)).bg(pal.border));
                for (i, (label, f)) in [(tr("画面に収める"), Fit::Fit), (tr("拡大して切り抜き"), Fit::Crop), (tr("引き伸ばし"), Fit::Stretch)].into_iter().enumerate() {
                    list = list.child(item(("vm-f", i), label.into(), self.fit == f).on_click(cx.listener(move |this, _, _, cx| {
                        this.video_menu = None;
                        this.set_fit(f, cx);
                    })));
                }
            }
        }
        div().id("vv-menu").absolute().right(px(20.0)).bottom(px(110.0)).on_hover(cx.listener(|this, h: &bool, _, cx| {
            this.menu_hover = *h;
            cx.notify();
        })).child(list)
    }
}

pub fn track_label(t: &kp_player::TrackInfo) -> String {
    let mut s = String::new();
    if !t.lang.is_empty() {
        s.push_str(&t.lang);
    }
    if !t.title.is_empty() {
        if !s.is_empty() {
            s.push_str(" - ");
        }
        s.push_str(&t.title);
    }
    if s.is_empty() {
        s = kp_core::tf!("トラック {}", t.id);
    }
    if !t.codec.is_empty() {
        s.push_str(&format!(" ({})", t.codec));
    }
    if t.external {
        s.push_str(tr(" [外部]"));
    }
    s
}
