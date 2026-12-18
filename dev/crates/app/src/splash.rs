//! 起動時のシェル: 重い読み込みを背景スレッドで行い、時間がかかる場合はスプラッシュを出す。
use crate::app::Boot;
use crate::state::AppView;
use crate::widgets::asset_path;
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
/// ふわっと現れる時間、現れてから消え始めるまでの保持、消える時間。
/// 待つものがなければ合計 0.5 秒ほどで本体に切り替わる。
const FADE_IN: Duration = Duration::from_millis(220);
const HOLD: Duration = Duration::from_millis(100);
const FADE_OUT: Duration = Duration::from_millis(200);

pub struct Shell {
    app: Option<Entity<AppView>>,
    started: Instant,
    rx: Receiver<Boot>,
    pending: Option<Boot>,
    closing_since: Option<Instant>,
    palette: kp_core::theme::Palette,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("boot".into())
            .spawn(move || {
                let _ = tx.send(Boot::load());
            })
            .expect("boot thread");
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(60)).await;
            match this.update_in(cx, |this, window, cx| this.poll(window, cx)) {
                Ok(false) => {}
                _ => break,
            }
        })
        .detach();
        Shell { app: None, started: Instant::now(), rx, pending: None, closing_since: None, palette: Self::load_palette(window) }
    }

    /// 起動が完了したら true
    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.pending.is_none() {
            self.pending = self.rx.try_recv().ok();
        }
        if self.pending.is_some() {
            // 読み込みが終わっていて、現れ終わったら消え始める
            if self.closing_since.is_none() && self.started.elapsed() >= FADE_IN + HOLD {
                self.closing_since = Some(Instant::now());
            }
            if self.closing_since.map(|t| t.elapsed() >= FADE_OUT).unwrap_or(false) {
                let boot = self.pending.take().unwrap();
                self.app = Some(cx.new(|cx| AppView::new(window, cx, boot)));
                cx.notify();
                return true;
            }
        }
        cx.notify(); // ドットのアニメーション
        false
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(app) = &self.app {
            return div().size_full().child(app.clone()).into_any_element();
        }
        let bg = crate::theme_bridge::hsla(self.palette.background);
        let accent = crate::theme_bridge::hsla(self.palette.accent);
        let root = div().size_full().bg(bg).flex().flex_col().items_center().justify_center();
        let elapsed = self.started.elapsed();
        // ふわっと表示
        let fade_in = (elapsed.as_secs_f32() / FADE_IN.as_secs_f32()).min(1.0);
        let fade_out = self.closing_since.map(|t| 1.0 - (t.elapsed().as_secs_f32() / FADE_OUT.as_secs_f32()).min(1.0)).unwrap_or(1.0);
        let fade = fade_in * fade_out;
        let phase = (elapsed.as_millis() / 280) % 3;
        let dot = |i: u128| {
            let on = phase == i;
            div().size(px(if on { 9.0 } else { 6.0 })).rounded_full().bg(accent).opacity(if on { 1.0 } else { 0.45 })
        };
        root.child(
            div()
                .opacity(fade)
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .relative()
                        .size(px(320.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(img(asset_path("splash_tachie.png")).size(px(300.0)).object_fit(ObjectFit::Contain)),
                )
                .child(div().mt_4().flex().items_center().gap_3().h(px(12.0)).child(dot(0)).child(dot(1)).child(dot(2))),
        )
        .into_any_element()
    }
}

impl Shell {
    /// 保存済みの設定から、本体と同じテーマの色を求める (スプラッシュの背景に使う)。
    fn load_palette(window: &Window) -> kp_core::theme::Palette {
        use kp_core::theme::{Accent, CustomTheme, ThemeMode};
        let s = kp_core::settings::Settings::load();
        let dark = match s.theme_mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => AppView::is_dark_system(window),
        };
        let custom = if s.accent == Accent::Custom {
            s.custom_theme_file
                .as_ref()
                .and_then(|f| std::fs::read_to_string(kp_core::paths::themes_dir().join(f)).ok())
                .and_then(|t| CustomTheme::parse(&t).ok())
        } else {
            None
        };
        kp_core::theme::resolve(dark, &s.accent, custom.as_ref())
    }
}
