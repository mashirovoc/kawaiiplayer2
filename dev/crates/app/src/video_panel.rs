//! 動画の設定パネル: 映像の補正 / 字幕・音声 / 再生 (A-B・チャプター・スクリーンショット) / 詳細情報。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_core::model::format_duration;
use kp_player::Cmd;
use std::time::Instant;

const SUB_FONTS: &[(&str, &str)] = &[("既定", ""), ("Yu Gothic UI", "Yu Gothic UI"), ("Meiryo UI", "Meiryo UI"), ("MS Gothic", "MS Gothic"), ("Arial", "Arial")];
const CODEPAGES: &[(&str, &str)] = &[("自動 (UTF-8)", ""), ("Shift_JIS", "shift_jis"), ("EUC-JP", "euc-jp"), ("GBK", "gbk"), ("Big5", "big5"), ("UTF-16", "utf-16")];

impl AppView {
    // ---------- 状態のリセットと適用 ----------

    /// 動画を開くたびに、補正・遅延・A-B などを初期状態へ戻してエンジンへ伝える。
    pub fn reset_video_state(&mut self) {
        self.vadj = Default::default();
        self.hdr = false;
        self.hdr_checked = false;
        self.sub_delay = 0.0;
        self.sub_scale = 100.0;
        self.audio_delay = 0.0;
        self.ab = (None, None);
        self.chapters.clear();
        self.info.clear();
        self.apply_vadj();
        for (k, v) in [("sub-delay", "0"), ("sub-scale", "1"), ("audio-delay", "0"), ("ab-loop-a", "no"), ("ab-loop-b", "no")] {
            self.send(Cmd::Prop(k.into(), v.into()));
        }
        if !self.sub_font.is_empty() {
            self.send(Cmd::Prop("sub-font".into(), self.sub_font.clone()));
        }
        if !self.sub_codepage.is_empty() {
            self.send(Cmd::Prop("sub-codepage".into(), self.sub_codepage.clone()));
        }
    }

    pub fn apply_vadj(&self) {
        self.send(Cmd::Prop("vf".into(), self.vadj.vf_chain(self.hdr && self.hdr_tonemap)));
        self.send(Cmd::Prop("video-rotate".into(), self.vadj.rotation.to_string()));
        self.send(Cmd::Prop("deinterlace".into(), if self.vadj.deinterlace { "yes" } else { "no" }.into()));
    }

    fn slider_value(&self, id: VideoSlider) -> f32 {
        match id {
            VideoSlider::Brightness => self.vadj.brightness as f32,
            VideoSlider::Contrast => self.vadj.contrast as f32,
            VideoSlider::Saturation => self.vadj.saturation as f32,
            VideoSlider::Gamma => self.vadj.gamma as f32,
            VideoSlider::SubScale => self.sub_scale as f32,
        }
    }

    pub fn vslider_from_pos(&mut self, id: VideoSlider, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let b = self.vslider_bounds[&id].get();
        let v = id.value_at(frac_in(b, pos.x));
        if (self.slider_value(id) - v).abs() < f32::EPSILON {
            return;
        }
        match id {
            VideoSlider::Brightness => self.vadj.brightness = v as i32,
            VideoSlider::Contrast => self.vadj.contrast = v as i32,
            VideoSlider::Saturation => self.vadj.saturation = v as i32,
            VideoSlider::Gamma => self.vadj.gamma = v as i32,
            VideoSlider::SubScale => {
                self.sub_scale = v as f64;
                self.send(Cmd::Prop("sub-scale".into(), format!("{:.2}", v / 100.0)));
                cx.notify();
                return;
            }
        }
        self.apply_vadj();
        cx.notify();
    }

    pub fn adjust_sub_delay(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.sub_delay = if delta == 0.0 { 0.0 } else { ((self.sub_delay + delta) * 10.0).round() / 10.0 };
        self.send(Cmd::Prop("sub-delay".into(), format!("{:.1}", self.sub_delay)));
        cx.notify();
    }

    pub fn adjust_audio_delay(&mut self, delta: f64, cx: &mut Context<Self>) {
        self.audio_delay = if delta == 0.0 { 0.0 } else { ((self.audio_delay + delta) * 10.0).round() / 10.0 };
        self.send(Cmd::Prop("audio-delay".into(), format!("{:.1}", self.audio_delay)));
        cx.notify();
    }

    /// A-B リピート: 1 回目で A、2 回目で B、3 回目で解除
    pub fn ab_cycle(&mut self, cx: &mut Context<Self>) {
        if !self.loaded {
            return;
        }
        let pos = self.position;
        match self.ab {
            (None, _) => {
                self.ab = (Some(pos), None);
                self.send(Cmd::Prop("ab-loop-a".into(), format!("{pos:.3}")));
                self.toast(kp_core::tf!("A 点を設定しました ({})", format_duration((pos * 1000.0) as u64)), cx);
            }
            (Some(a), None) if pos > a + 0.2 => {
                self.ab = (Some(a), Some(pos));
                self.send(Cmd::Prop("ab-loop-b".into(), format!("{pos:.3}")));
                self.toast(kp_core::tf!("A-B リピート: {} 〜 {}", format_duration((a * 1000.0) as u64), format_duration((pos * 1000.0) as u64)), cx);
            }
            (Some(_), None) => self.toast(tr("B 点は A 点より後ろに設定してください"), cx),
            _ => {
                self.ab = (None, None);
                self.send(Cmd::Prop("ab-loop-a".into(), "no".into()));
                self.send(Cmd::Prop("ab-loop-b".into(), "no".into()));
                self.toast(tr("A-B リピートを解除しました"), cx);
            }
        }
        cx.notify();
    }

    pub fn chapter_step(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.chapters.is_empty() {
            self.toast(tr("チャプターがありません"), cx);
            return;
        }
        self.send(Cmd::Raw(vec!["add".into(), "chapter".into(), delta.to_string()]));
        self.seek_pending = None;
    }

    pub fn screenshot(&mut self, cx: &mut Context<Self>) {
        if !self.video_active {
            return;
        }
        let dir = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Pictures").join("kawaiiplayer2");
        let _ = std::fs::create_dir_all(&dir);
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let title: String = self.now_track.as_ref().map(|t| t.title.clone()).unwrap_or_default().chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let t = secs.rem_euclid(86400);
        let name = format!("{}_{}-{:02}{:02}{:02}.png", title, crate::pages::ymd(secs).replace('-', ""), t / 3600, (t / 60) % 60, t % 60);
        let path = dir.join(name);
        self.send(Cmd::Raw(vec!["screenshot-to-file".into(), path.to_string_lossy().into_owned(), "video".into()]));
        self.toast(kp_core::tf!("スクリーンショットを保存しました: {}", path.display()), cx);
    }

    // ---------- 描画 ----------

    fn vslider_row(&self, id: VideoSlider, n: usize, label: &str, text: String, pal: Pal, cx: &mut Context<Self>) -> Div {
        let f = id.frac_of(self.slider_value(id));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().flex().justify_between().text_xs().child(div().text_color(pal.muted).child(label.to_string())).child(text))
            .child(slider(("vps", n), f, self.vslider_bounds[&id].clone(), pal).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.vid_drag = Some(id);
                    this.vslider_from_pos(id, ev.position, cx);
                }),
            ))
    }

    fn delay_row(&self, label: &str, value: f64, n: usize, pal: Pal, cx: &mut Context<Self>, sub: bool) -> Div {
        let btn = |id: (&'static str, usize), text: &'static str| div().id(id).w(px(30.0)).h(px(28.0)).flex().items_center().justify_center().rounded_md().cursor_pointer().border_1().border_color(pal.border).hover(move |s| s.border_color(pal.accent)).child(text);
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(80.0)).text_xs().text_color(pal.muted).child(label.to_string()))
            .child(btn(("dl-m", n), "−").on_click(cx.listener(move |this, _, _, cx| if sub { this.adjust_sub_delay(-0.1, cx) } else { this.adjust_audio_delay(-0.1, cx) })))
            .child(div().w(px(64.0)).flex().justify_center().text_sm().child(kp_core::tf!("{} 秒", format!("{value:+.1}"))))
            .child(btn(("dl-p", n), "+").on_click(cx.listener(move |this, _, _, cx| if sub { this.adjust_sub_delay(0.1, cx) } else { this.adjust_audio_delay(0.1, cx) })))
            .child(btn(("dl-0", n), "0").on_click(cx.listener(move |this, _, _, cx| if sub { this.adjust_sub_delay(0.0, cx) } else { this.adjust_audio_delay(0.0, cx) })))
    }

    fn pchip(&self, id: impl Into<ElementId>, label: &str, on: bool, pal: Pal) -> Stateful<Div> {
        div()
            .id(id)
            .px_2()
            .h(px(26.0))
            .flex()
            .items_center()
            .rounded_full()
            .cursor_pointer()
            .text_xs()
            .border_1()
            .border_color(if on { pal.accent } else { pal.border })
            .text_color(if on { pal.accent } else { pal.text })
            .bg(if on { pal.accent.opacity(0.12) } else { gpui_kit::transparent_black() })
            .hover(move |s| s.border_color(pal.accent))
            .child(label.to_string())
    }

    pub fn render_video_panel(&mut self, tab: PanelTab, pal: Pal, cx: &mut Context<Self>) -> Stateful<Div> {
        let tabs = div().flex().gap_1().children([(PanelTab::Video, tr("映像")), (PanelTab::Subs, tr("字幕・音声")), (PanelTab::Playback, tr("再生")), (PanelTab::Info, tr("情報"))].into_iter().enumerate().map(|(i, (t, label))| {
            let on = tab == t;
            div()
                .id(("vpt", i))
                .px_3()
                .h(px(30.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .border_b_2()
                .border_color(if on { pal.accent } else { gpui_kit::transparent_black() })
                .text_color(if on { pal.accent } else { pal.text })
                .text_sm()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.video_panel = Some(t);
                    if t == PanelTab::Info {
                        this.send(Cmd::QueryInfo);
                    }
                    cx.notify();
                }))
        }));

        let body: Div = match tab {
            PanelTab::Video => {
                let a = self.vadj.clone();
                let rot = a.rotation;
                let mut rots = div().flex().gap_2();
                for (i, r) in [0u16, 90, 180, 270].into_iter().enumerate() {
                    rots = rots.child(self.pchip(("vp-rot", i), &format!("{r}°"), rot == r, pal).on_click(cx.listener(move |this, _, _, cx| {
                        this.vadj.rotation = r;
                        this.apply_vadj();
                        cx.notify();
                    })));
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.vslider_row(VideoSlider::Brightness, 0, tr("明るさ"), format!("{:+}", a.brightness), pal, cx))
                    .child(self.vslider_row(VideoSlider::Contrast, 1, tr("コントラスト"), format!("{:+}", a.contrast), pal, cx))
                    .child(self.vslider_row(VideoSlider::Saturation, 2, tr("彩度"), format!("{:+}", a.saturation), pal, cx))
                    .child(self.vslider_row(VideoSlider::Gamma, 3, tr("ガンマ"), format!("{:+}", a.gamma), pal, cx))
                    .child(div().text_xs().text_color(pal.muted).child(tr("回転")))
                    .child(rots)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(switch_toggle("vp-deint", a.deinterlace, pal).on_click(cx.listener(|this, _, _, cx| {
                                this.vadj.deinterlace = !this.vadj.deinterlace;
                                this.apply_vadj();
                                cx.notify();
                            })))
                            .child(div().text_sm().child(tr("デインターレース"))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(switch_toggle("vp-hdr", self.hdr_tonemap, pal).on_click(cx.listener(|this, _, _, cx| {
                                        this.hdr_tonemap = !this.hdr_tonemap;
                                        this.apply_vadj();
                                        cx.notify();
                                    })))
                                    .child(div().text_sm().child(tr("HDR を SDR に変換 (トーンマッピング)"))),
                            )
                            .child(div().text_xs().text_color(pal.muted).child(if self.hdr { tr("この映像は HDR です。変換を切ると、色が暗く見えます。") } else { tr("この映像は SDR です (変換は HDR のときだけ働きます)。") })),
                    )
                    .child(text_button("vp-reset", tr("補正をリセット"), false, pal).on_click(cx.listener(|this, _, _, cx| {
                        this.vadj = Default::default();
                        this.apply_vadj();
                        cx.notify();
                    })))
            }
            PanelTab::Subs => {
                let mut fonts = div().flex().flex_wrap().gap_1();
                for (i, (label, val)) in SUB_FONTS.iter().enumerate() {
                    let val = val.to_string();
                    let on = self.sub_font == val;
                    fonts = fonts.child(self.pchip(("vp-font", i), tr(label), on, pal).on_click(cx.listener(move |this, _, _, cx| {
                        this.sub_font = val.clone();
                        this.send(Cmd::Prop("sub-font".into(), if val.is_empty() { "Yu Gothic UI".into() } else { val.clone() }));
                        cx.notify();
                    })));
                }
                let mut cps = div().flex().flex_wrap().gap_1();
                for (i, (label, val)) in CODEPAGES.iter().enumerate() {
                    let val = val.to_string();
                    let on = self.sub_codepage == val;
                    cps = cps.child(self.pchip(("vp-cp", i), tr(label), on, pal).on_click(cx.listener(move |this, _, _, cx| {
                        this.sub_codepage = val.clone();
                        // 文字コードは字幕を読み込むときに使われるので、変えたら読み込み直す
                        this.send(Cmd::Prop("sub-codepage".into(), if val.is_empty() { "auto".into() } else { val.clone() }));
                        this.send(Cmd::Raw(vec!["sub-reload".into()]));
                        cx.notify();
                    })));
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.delay_row(tr("字幕の遅延"), self.sub_delay, 0, pal, cx, true))
                    .child(self.vslider_row(VideoSlider::SubScale, 4, tr("字幕のサイズ"), format!("{:.0}%", self.sub_scale), pal, cx))
                    .child(div().text_xs().text_color(pal.muted).child(tr("字幕のフォント")))
                    .child(fonts)
                    .child(div().text_xs().text_color(pal.muted).child(tr("字幕の文字コード")))
                    .child(cps)
                    .child(div().my_1().h(px(1.0)).bg(pal.border))
                    .child(self.delay_row(tr("音声の遅延"), self.audio_delay, 1, pal, cx, false))
            }
            PanelTab::Playback => {
                let fmt = |s: f64| format_duration((s * 1000.0) as u64);
                let ab_text = match self.ab {
                    (None, _) => tr("未設定").to_string(),
                    (Some(a), None) => kp_core::tf!("A {} 〜 (B 未設定)", fmt(a)),
                    (Some(a), Some(b)) => kp_core::tf!("A {} 〜 B {}", fmt(a), fmt(b)),
                };
                let cur_ch = self.chapters.iter().rposition(|c| c.time <= self.position + 0.05);
                let mut list = div().id("vp-chapters").max_h(px(150.0)).overflow_y_scroll().flex().flex_col();
                for (i, c) in self.chapters.iter().enumerate() {
                    let t = c.time;
                    list = list.child(
                        div()
                            .id(("vp-ch", i))
                            .flex()
                            .gap_2()
                            .px_2()
                            .h(px(26.0))
                            .items_center()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(if cur_ch == Some(i) { pal.accent } else { pal.text })
                            .hover(move |s| s.bg(pal.accent.opacity(0.12)))
                            .child(div().w(px(46.0)).text_color(pal.muted).child(fmt(c.time)))
                            .child(div().flex_1().truncate().child(if c.title.is_empty() { kp_core::tf!("チャプター {}", i + 1) } else { c.title.clone() }))
                            .on_click(cx.listener(move |this, _, _, cx| this.seek_to(t, cx))),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_xs().text_color(pal.muted).child(tr("A-B リピート (キー: L)")))
                    .child(div().flex().items_center().gap_2().child(text_button("vp-ab", match self.ab { (None, _) => tr("A 点を設定"), (Some(_), None) => tr("B 点を設定"), _ => tr("解除") }, true, pal).on_click(cx.listener(|this, _, _, cx| this.ab_cycle(cx)))).child(div().text_xs().child(ab_text)))
                    .child(div().text_xs().text_color(pal.muted).child(tr("チャプター (PageUp / PageDown)")))
                    .child(if self.chapters.is_empty() {
                        div().text_xs().text_color(pal.muted).child(tr("この動画にはチャプターがありません")).into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().flex().gap_2().child(text_button("vp-chp", tr("前のチャプター"), false, pal).on_click(cx.listener(|this, _, _, cx| this.chapter_step(-1, cx)))).child(text_button("vp-chn", tr("次のチャプター"), false, pal).on_click(cx.listener(|this, _, _, cx| this.chapter_step(1, cx)))))
                            .child(list)
                            .into_any_element()
                    })
                    .child(div().text_xs().text_color(pal.muted).child(tr("コマ送り (, と .)")))
                    .child(div().flex().gap_2().child(text_button("vp-fb", tr("◀ 1コマ戻る"), false, pal).on_click(cx.listener(|this, _, _, _| this.send(Cmd::FrameStep(false))))).child(text_button("vp-ff", tr("1コマ進む ▶"), false, pal).on_click(cx.listener(|this, _, _, _| this.send(Cmd::FrameStep(true))))))
                    .child(text_button("vp-shot", tr("スクリーンショットを保存"), true, pal).on_click(cx.listener(|this, _, _, cx| this.screenshot(cx))))
            }
            PanelTab::Info => {
                let mut rows = div().flex().flex_col().gap_1();
                if self.info.is_empty() {
                    rows = rows.child(div().text_xs().text_color(pal.muted).child(tr("読み込み中…")));
                }
                for (k, v) in &self.info {
                    rows = rows.child(div().flex().justify_between().gap_3().text_xs().child(div().text_color(pal.muted).child(kp_core::i18n::tr_dyn(k))).child(div().truncate().child(v.clone())));
                }
                rows
            }
        };
        div()
            .id("video-panel")
            .absolute()
            .top(px(70.0))
            .right(px(16.0))
            .bottom(px(130.0))
            .w(px(340.0))
            .rounded_lg()
            .bg(pal.surface.opacity(0.96))
            .border_1()
            .border_color(pal.border)
            .shadow_lg()
            .text_color(pal.text)
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .on_hover(cx.listener(|this, h: &bool, _, cx| {
                this.menu_hover = *h;
                cx.notify();
            }))
            .child(tabs)
            .child(div().id("vp-body").flex_1().min_h_0().overflow_y_scroll().child(body))
    }

    /// 動画パネルが「情報」のとき、1 秒おきに更新する
    pub fn poll_video_info(&mut self) {
        if self.video_panel == Some(PanelTab::Info) && self.video_active && self.last_info_poll.elapsed() > std::time::Duration::from_secs(1) {
            self.last_info_poll = Instant::now();
            self.send(Cmd::QueryInfo);
        }
    }
}
