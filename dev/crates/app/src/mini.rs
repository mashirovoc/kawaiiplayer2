//! 常に手前に表示するミニウィンドウ。音楽ではアートワークと操作、動画では映像と操作を小さく出す。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_platform::winutil;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

pub const MINI_TITLE: &str = "kawaiiplayer2 mini";
const MUSIC_SIZE: (f32, f32) = (380.0, 132.0);
const VIDEO_SIZE: (f32, f32) = (480.0, 270.0);

pub struct MiniView {
    app: Entity<AppView>,
    topmost_done: bool,
    shown_video: Option<bool>,
    prev_img: Option<Arc<RenderImage>>,
    seek_bounds: Rc<Cell<Bounds<Pixels>>>,
    hovered: bool,
}

impl MiniView {
    pub fn new(app: Entity<AppView>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 本体の状態が変わるたびに描き直す
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        MiniView { app, topmost_done: false, shown_video: None, prev_img: None, seek_bounds: Rc::new(Cell::new(Bounds::default())), hovered: false }
    }
}

impl Render for MiniView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 「常に手前」はウィンドウができてから設定する (できるまで毎回試す)
        if !self.topmost_done {
            self.topmost_done = winutil::set_topmost(MINI_TITLE, true);
        }
        let (pal, video, title, artist, art, playing, frac, image) = {
            let a = self.app.read(cx);
            let t = a.now_track.clone();
            let art = t.as_ref().and_then(|t| a.track_artwork(t));
            let frac = if a.duration > 0.0 { (a.position / a.duration) as f32 } else { 0.0 };
            (Pal::new(&a.palette), a.video_active, t.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| tr("再生していません").into()), t.as_ref().map(|t| t.artist.clone()).unwrap_or_default(), art, a.playing, frac, a.video_image.clone())
        };
        // 音楽 ↔ 動画で切り替わったら、ウィンドウの大きさを変える
        if self.shown_video != Some(video) {
            let (w, h) = if video { VIDEO_SIZE } else { MUSIC_SIZE };
            if self.shown_video.is_some() {
                window.resize(size(px(w), px(h)));
            }
            self.shown_video = Some(video);
        }
        // 映像の描画サイズを本体へ伝える
        if video {
            let b = window.bounds();
            self.app.update(cx, |a, _| a.mini_bounds.set(Bounds { origin: point(px(0.0), px(0.0)), size: b.size }));
        }
        // 前のフレームの画像は、このウィンドウの GPU キャッシュから外す
        if let Some(img) = &image {
            if self.prev_img.as_ref().map(|p| p.id != img.id).unwrap_or(true) {
                if let Some(old) = self.prev_img.replace(img.clone()) {
                    let _ = window.drop_image(old);
                }
            }
        }

        let hover = pal.accent.opacity(0.15);
        let tap = |this: &mut Self, cx: &mut Context<Self>, f: fn(&mut AppView, &mut Context<AppView>)| {
            this.app.update(cx, |a, cx| f(a, cx));
        };
        let buttons = div()
            .flex()
            .items_center()
            .gap_1()
            .child(icon_button("mn-prev", "skip-back", 16.0, if video { white() } else { pal.text }, hover).on_click(cx.listener(move |this, _, _, cx| tap(this, cx, |a, cx| a.prev(cx)))))
            .child(
                div()
                    .id("mn-play")
                    .size(px(34.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(pal.accent)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .child(icon(if playing { "pause" } else { "play" }, 17.0, pal.accent_fg))
                    .on_click(cx.listener(move |this, _, _, cx| tap(this, cx, |a, cx| a.toggle_play(cx)))),
            )
            .child(icon_button("mn-next", "skip-forward", 16.0, if video { white() } else { pal.text }, hover).on_click(cx.listener(move |this, _, _, cx| tap(this, cx, |a, cx| a.next(cx)))));
        let window_btns = div()
            .flex()
            .items_center()
            .child(icon_button("mn-restore", "maximize-2", 14.0, if video { white() } else { pal.muted }, hover).on_click(cx.listener(|this, _, _, cx| {
                // 本体を前面に出してミニウィンドウを閉じる
                winutil::show_main();
                this.app.update(cx, |a, cx| a.close_mini(cx));
            })))
            .child(icon_button("mn-close", "x", 14.0, if video { white() } else { pal.muted }, hover).on_click(cx.listener(|this, _, _, cx| this.app.update(cx, |a, cx| a.close_mini(cx)))));

        let bounds = self.seek_bounds.clone();
        let seek = div()
            .id("mn-seek")
            .relative()
            .w_full()
            .h(px(10.0))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
            .child(div().w_full().h(px(3.0)).rounded_full().bg(pal.border).child(div().h_full().w(relative(frac.clamp(0.0, 1.0))).rounded_full().bg(pal.accent)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    let f = frac_in(this.seek_bounds.get(), ev.position.x);
                    this.app.update(cx, |a, cx| {
                        if a.loaded {
                            let to = f as f64 * a.duration;
                            a.seek_to(to, cx);
                        }
                    });
                }),
            );

        if video {
            let mut root = div()
                .id("mini-video")
                .relative()
                .size_full()
                .bg(black())
                .font_family(kp_core::i18n::language().font_family())
                .border_1()
                .border_color(black().opacity(0.6))
                .on_hover(cx.listener(|this, h: &bool, _, cx| {
                    this.hovered = *h;
                    cx.notify();
                }));
            if let Some(img) = image {
                root = root.child(gpui_kit::img(ImageSource::Render(img)).absolute().size_full().object_fit(ObjectFit::Fill));
            }
            // クリックで再生/一時停止 (操作バーの下の層)
            root = root.child(div().id("mini-click").absolute().size_full().on_click(cx.listener(move |this, _, _, cx| {
                this.app.update(cx, |a, cx| a.toggle_play(cx));
            })));
            // 映像の上端はいつでもドラッグで動かせる (右端はボタン用に空ける)
            root = root.child(div().absolute().top_0().left_0().right(px(76.0)).h(px(26.0)).window_control_area(WindowControlArea::Drag));
            if self.hovered || !playing {
                root = root
                    .child(
                        div()
                            .id("mn-top")
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .px_3()
                            .h(px(34.0))
                            .flex()
                            .items_center()
                            .bg(black().opacity(0.55))
                            .child(div().flex_1().truncate().text_xs().text_color(white()).child(title))
                            .child(window_btns),
                    )
                    .child(
                        div()
                            .id("mn-bottom")
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .px_3()
                            .pb_2()
                            .pt_2()
                            .bg(black().opacity(0.55))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(seek)
                            .child(buttons),
                    );
            }
            return root.into_any_element();
        }

        div()
            .id("mini-music")
            .size_full()
            .bg(pal.bg)
            .text_color(pal.text)
            .font_family(kp_core::i18n::language().font_family())
            .p_2()
            .border_1()
            .border_color(pal.border)
            .flex()
            .gap_3()
            .child(div().flex_none().window_control_area(WindowControlArea::Drag).child(artwork(art, 112.0, pal)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .window_control_area(WindowControlArea::Drag)
                                    .flex_col()
                                    .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(title))
                                    .child(div().truncate().text_xs().text_color(pal.muted).child(artist)),
                            )
                            .child(window_btns),
                    )
                    .child(div().flex().justify_center().child(buttons))
                    .child(seek),
            )
            .into_any_element()
    }
}

impl AppView {
    /// ミニウィンドウを開く/閉じる
    pub fn toggle_mini(&mut self, cx: &mut Context<Self>) {
        if self.mini_pending {
            return;
        }
        if self.mini.is_some() {
            self.close_mini(cx);
            return;
        }
        let app = cx.entity();
        let (w, h) = if self.video_active { VIDEO_SIZE } else { MUSIC_SIZE };
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(80.0), px(80.0)), size: size(px(w), px(h)) })),
            window_min_size: Some(size(px(300.0), px(110.0))),
            // 枠なし: タイトルバーを隠す (タイトルは検索用に残す)。移動は window_control_area(Drag)、サイズ変更は縁から
            titlebar: Some(TitlebarOptions { title: Some(MINI_TITLE.into()), appears_transparent: true, ..Default::default() }),
            ..Default::default()
        };
        // 開く処理は、本体を更新している最中ではなく、少し後に行う
        // (ウィンドウを開くと最初の描画が走り、そこで本体の状態を読むため)
        self.mini_pending = true;
        cx.spawn(async move |this, cx| {
            let opened = cx.update(|cx| gpui_kit::open_window(opts, cx, |window, cx| cx.new(|cx| MiniView::new(app, window, cx))));
            let _ = this.update(cx, |this, cx| {
                this.mini_pending = false;
                match opened {
                    Ok((handle, _)) => {
                        tracing::info!("ミニウィンドウを開きました");
                        this.mini = Some(handle);
                        // ミニウィンドウを出している間は、本体を隠す
                        winutil::hide_main();
                        this.detail_open = false;
                    }
                    Err(e) => {
                        tracing::warn!("ミニウィンドウを開けません: {e}");
                        this.toast(tr("ミニウィンドウを開けませんでした"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn close_mini(&mut self, cx: &mut Context<Self>) {
        if let Some(h) = self.mini.take() {
            // 本体に戻す
            winutil::show_main();
            // ミニウィンドウ自身の操作の最中に呼ばれることがあるので、後で閉じる
            cx.spawn(async move |_, cx| {
                let _ = cx.update(|cx| h.update(cx, |_, window, _| window.remove_window()));
            })
            .detach();
        }
        cx.notify();
    }

    /// ユーザーが × で閉じたときのために、ウィンドウが残っているか確かめる
    pub fn check_mini_alive(&mut self, cx: &mut Context<Self>) {
        if let Some(h) = &self.mini {
            if !cx.windows().iter().any(|w| w.window_id() == h.window_id()) {
                self.mini = None;
                winutil::show_main();
            }
        }
    }
}
