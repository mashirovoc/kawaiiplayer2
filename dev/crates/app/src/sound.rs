//! サウンドタブ: 10バンドEQ・コンプレッサー・ReplayGain。
//! スライダーを動かしている間は `af-command` で値だけ更新し、音を途切れさせない。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_core::audio::{db_to_lin, UserPreset, COMP_PRESETS, EQ_FREQS, EQ_PRESETS, LABEL};
use kp_player::Cmd;

impl AppView {
    /// フィルターチェーン全体を作り直して適用する (ON/OFF やプリセット変更時)。
    pub fn apply_audio_full(&self) {
        self.send(Cmd::SetAf(self.settings.audio.chain().text));
    }

    /// 1つの値だけを実行中のフィルターへ送る。送れない状態なら全体を作り直す。
    fn apply_audio_value(&self, id: SoundSlider) {
        let a = &self.settings.audio;
        let chain = a.chain();
        let cmd = |target: String, param: &str, value: String| Cmd::AfCommand {
            label: LABEL.into(),
            target,
            param: param.into(),
            value,
            fallback: chain.text.clone(),
        };
        let v = id.get(a);
        let msg = match id {
            SoundSlider::Preamp => chain.pre.map(|i| cmd(format!("Parsed_volume_{i}"), "volume", format!("{v:.1}dB"))),
            SoundSlider::Eq(b) => chain.eq0.map(|i| cmd(format!("Parsed_equalizer_{}", i + b), "g", format!("{v:.1}"))),
            SoundSlider::Threshold => chain.comp.map(|i| cmd(format!("Parsed_acompressor_{i}"), "threshold", format!("{:.6}", db_to_lin(v)))),
            SoundSlider::Ratio => chain.comp.map(|i| cmd(format!("Parsed_acompressor_{i}"), "ratio", format!("{v:.2}"))),
            SoundSlider::Attack => chain.comp.map(|i| cmd(format!("Parsed_acompressor_{i}"), "attack", format!("{v:.1}"))),
            SoundSlider::Release => chain.comp.map(|i| cmd(format!("Parsed_acompressor_{i}"), "release", format!("{v:.0}"))),
            SoundSlider::Crossfade => None,
            SoundSlider::Makeup => chain.comp.map(|i| cmd(format!("Parsed_acompressor_{i}"), "makeup", format!("{:.4}", db_to_lin(v)))),
        };
        if let Some(m) = msg {
            self.send(m);
        }
    }

    /// マウス位置からスライダーの値を決める。
    pub fn sound_set_from_pos(&mut self, id: SoundSlider, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let b = self.slider_bounds[&id].get();
        let frac = if id.vertical() {
            1.0 - ((f32::from(pos.y) - f32::from(b.origin.y)) / f32::from(b.size.height).max(1.0)).clamp(0.0, 1.0)
        } else {
            frac_in(b, pos.x)
        };
        let v = id.value_at(frac);
        if (id.get(&self.settings.audio) - v).abs() > f32::EPSILON {
            id.set(&mut self.settings.audio, v);
            self.apply_audio_value(id);
            cx.notify();
        }
    }

    fn set_eq_preset(&mut self, preamp: f32, bands: [f32; 10], cx: &mut Context<Self>) {
        self.settings.audio.eq.preamp = preamp;
        self.settings.audio.eq.bands = bands;
        if self.settings.audio.eq.enabled {
            self.apply_audio_full();
        }
        self.save_settings();
        cx.notify();
    }

    fn chip(&self, id: impl Into<ElementId>, label: String, active: bool, pal: Pal) -> Stateful<Div> {
        div()
            .id(id)
            .px_3()
            .h(px(30.0))
            .flex()
            .items_center()
            .rounded_full()
            .cursor_pointer()
            .text_sm()
            .border_1()
            .border_color(if active { pal.accent } else { pal.border })
            .text_color(if active { pal.accent } else { pal.text })
            .bg(if active { pal.accent.opacity(0.10) } else { pal.surface })
            .hover(move |s| s.border_color(pal.accent))
            .child(label)
    }

    /// 縦スライダー (EQ)。中央 (0dB) から塗る。
    fn eq_slider(&self, id: SoundSlider, n: usize, enabled: bool, pal: Pal, cx: &mut Context<Self>) -> Stateful<Div> {
        let f = id.frac_of(id.get(&self.settings.audio));
        let bounds = self.slider_bounds[&id].clone();
        let (top, height) = if f > 0.5 { (1.0 - f, f - 0.5) } else { (0.5, 0.5 - f) };
        div()
            .id(("eqs", n))
            .relative()
            .w(px(30.0))
            .h(px(150.0))
            .cursor_pointer()
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
            .child(div().absolute().top_0().bottom_0().left(px(13.0)).w(px(4.0)).rounded_full().bg(pal.border))
            .child(div().absolute().left(px(13.0)).w(px(4.0)).top(relative(top)).h(relative(height)).rounded_full().bg(if enabled { pal.accent } else { pal.muted }))
            .child(div().absolute().left(px(9.0)).top(relative(1.0 - f)).mt(px(-6.0)).size(px(12.0)).rounded_full().bg(if enabled { pal.accent } else { pal.muted }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.sound_drag = Some(id);
                    this.sound_set_from_pos(id, ev.position, cx);
                }),
            )
    }

    fn param_row(&self, id: SoundSlider, n: usize, label: &str, text: String, pal: Pal, cx: &mut Context<Self>) -> Div {
        let f = id.frac_of(id.get(&self.settings.audio));
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(div().w(px(110.0)).text_color(pal.muted).child(label.to_string()))
            .child(div().flex_1().child(slider(("cps", n), f, self.slider_bounds[&id].clone(), pal).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.sound_drag = Some(id);
                    this.sound_set_from_pos(id, ev.position, cx);
                }),
            )))
            .child(div().w(px(80.0)).flex().justify_end().text_color(pal.text).child(text))
    }

    pub fn sound_tab(&mut self, pal: Pal, cx: &mut Context<Self>) -> Div {
        let a = self.settings.audio.clone();
        let sec = |title: &str| {
            div().flex().flex_col().gap_3().p_4().rounded_xl().bg(pal.surface).border_1().border_color(pal.border).child(div().font_weight(FontWeight::BOLD).text_base().child(title.to_string()))
        };

        // ---- イコライザー ----
        let eq_on = a.eq.enabled;
        let mut bands = div().flex().justify_between().gap_1();
        for (i, f) in EQ_FREQS.iter().enumerate() {
            let g = a.eq.bands[i];
            let label = if *f >= 1000.0 { format!("{}k", f / 1000.0) } else { format!("{f}") };
            bands = bands.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(div().text_xs().text_color(if eq_on { pal.accent } else { pal.muted }).child(format!("{g:+.1}")))
                    .child(self.eq_slider(SoundSlider::Eq(i), i, eq_on, pal, cx))
                    .child(div().text_xs().text_color(pal.muted).child(label)),
            );
        }
        let cur_preset = a.eq_preset_name();
        let mut presets = div().flex().flex_wrap().gap_2();
        for (i, (name, bands)) in EQ_PRESETS.iter().enumerate() {
            let b = *bands;
            presets = presets.child(self.chip(("eqp", i), tr(name).to_string(), cur_preset.as_deref() == Some(*name), pal).on_click(cx.listener(move |this, _, _, cx| this.set_eq_preset(0.0, b, cx))));
        }
        let mut user = div().flex().flex_wrap().gap_2();
        for (i, p) in a.user_presets.iter().enumerate() {
            let (pp, bb) = (p.preamp, p.bands);
            user = user.child(
                div()
                    .flex()
                    .items_center()
                    .child(self.chip(("equ", i), p.name.clone(), cur_preset.as_deref() == Some(p.name.as_str()), pal).on_click(cx.listener(move |this, _, _, cx| this.set_eq_preset(pp, bb, cx))))
                    .child(icon_button(("equd", i), "x", 12.0, pal.muted, pal.accent.opacity(0.15)).size(px(24.0)).on_click(cx.listener(move |this, _, _, cx| {
                        if i < this.settings.audio.user_presets.len() {
                            this.settings.audio.user_presets.remove(i);
                            this.save_settings();
                            cx.notify();
                        }
                    }))),
            );
        }
        let eq_sec = sec(tr("10バンド イコライザー"))
            .child(
                div().flex().items_center().gap_3().child(switch_toggle("eq-on", eq_on, pal).on_click(cx.listener(|this, _, _, cx| {
                    this.settings.audio.eq.enabled = !this.settings.audio.eq.enabled;
                    this.apply_audio_full();
                    this.save_settings();
                    cx.notify();
                }))).child(if eq_on { "ON" } else { "OFF" }),
            )
            .child(div().opacity(if eq_on { 1.0 } else { 0.55 }).flex().flex_col().gap_3().child(self.param_row(SoundSlider::Preamp, 100, tr("プリアンプ"), format!("{:+.1} dB", a.eq.preamp), pal, cx)).child(bands))
            .child(presets)
            .child(user)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(220.0)).px_3().h(px(34.0)).flex().items_center().rounded_md().border_1().border_color(pal.border).bg(pal.bg).child(Input::new(&self.preset_input).appearance(false).bordered(false)))
                    .child(text_button("eq-save", tr("現在の設定を保存"), false, pal).on_click(cx.listener(|this, _, window, cx| {
                        let name = this.preset_input.read(cx).value().trim().to_string();
                        if name.is_empty() {
                            this.toast(tr("プリセット名を入力してください"), cx);
                            return;
                        }
                        let p = UserPreset { name: name.clone(), preamp: this.settings.audio.eq.preamp, bands: this.settings.audio.eq.bands };
                        let list = &mut this.settings.audio.user_presets;
                        match list.iter_mut().find(|x| x.name == name) {
                            Some(x) => *x = p,
                            None => list.push(p),
                        }
                        this.preset_input.update(cx, |i, cx| i.set_value("", window, cx));
                        this.save_settings();
                        cx.notify();
                    }))),
            );

        // ---- コンプレッサー ----
        let c_on = a.comp.enabled;
        let mut cpresets = div().flex().flex_wrap().gap_2();
        for (i, (name, thr, ratio, atk, rel, mk)) in COMP_PRESETS.iter().enumerate() {
            let (thr, ratio, atk, rel, mk) = (*thr, *ratio, *atk, *rel, *mk);
            let active = a.comp.threshold_db == thr && a.comp.ratio == ratio && a.comp.attack_ms == atk && a.comp.release_ms == rel && a.comp.makeup_db == mk;
            cpresets = cpresets.child(self.chip(("cp", i), tr(name).to_string(), active, pal).on_click(cx.listener(move |this, _, _, cx| {
                let c = &mut this.settings.audio.comp;
                (c.threshold_db, c.ratio, c.attack_ms, c.release_ms, c.makeup_db) = (thr, ratio, atk, rel, mk);
                if this.settings.audio.comp.enabled {
                    this.apply_audio_full();
                }
                this.save_settings();
                cx.notify();
            })));
        }
        let comp_sec = sec(tr("コンプレッサー"))
            .child(
                div().flex().items_center().gap_3().child(switch_toggle("comp-on", c_on, pal).on_click(cx.listener(|this, _, _, cx| {
                    this.settings.audio.comp.enabled = !this.settings.audio.comp.enabled;
                    this.apply_audio_full();
                    this.save_settings();
                    cx.notify();
                }))).child(if c_on { "ON" } else { "OFF" }),
            )
            .child(
                div()
                    .opacity(if c_on { 1.0 } else { 0.55 })
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.param_row(SoundSlider::Threshold, 0, tr("スレッショルド"), format!("{:.0} dB", a.comp.threshold_db), pal, cx))
                    .child(self.param_row(SoundSlider::Ratio, 1, tr("レシオ"), format!("{:.1}:1", a.comp.ratio), pal, cx))
                    .child(self.param_row(SoundSlider::Attack, 2, tr("アタック"), format!("{:.1} ms", a.comp.attack_ms), pal, cx))
                    .child(self.param_row(SoundSlider::Release, 3, tr("リリース"), format!("{:.0} ms", a.comp.release_ms), pal, cx))
                    .child(self.param_row(SoundSlider::Makeup, 4, tr("メイクアップ"), format!("{:.1} dB", a.comp.makeup_db), pal, cx)),
            )
            .child(cpresets);

        // ---- ReplayGain ----
        let mut rg = div().flex().gap_2();
        for (i, (mode, label)) in [("no", "OFF"), ("track", tr("トラック")), ("album", tr("アルバム"))].into_iter().enumerate() {
            rg = rg.child(self.chip(("rg", i), label.to_string(), a.replaygain_mode() == mode, pal).on_click(cx.listener(move |this, _, _, cx| {
                this.settings.audio.replaygain = mode.to_string();
                this.send(Cmd::Replaygain(mode.to_string()));
                this.save_settings();
                cx.notify();
            })));
        }
        let rg_sec = sec("ReplayGain").child(rg).child(div().text_xs().text_color(pal.muted).child(tr("曲のタグにある音量情報で、曲ごとの音量差をそろえます。処理順: ReplayGain → EQ → コンプレッサー → リミッター → 音量")));

        // ---- 出力デバイス ----
        let sel = a.device.clone();
        let mut entries: Vec<(String, String)> = vec![(String::new(), tr("自動 (Windows の既定のデバイス)").to_string())];
        entries.extend(self.devices.iter().filter(|(n, _)| n != "auto").cloned());
        // 選択中だが現在見つからないデバイスも残して分かるようにする
        if !sel.is_empty() && !entries.iter().any(|(n, _)| *n == sel) {
            entries.push((sel.clone(), tr("見つかりません (接続されていません)").to_string()));
        }
        let current_label = entries.iter().find(|(n, _)| *n == sel).map(|(_, d)| d.clone()).unwrap_or_default();
        let open = self.device_open;
        let mut list = div()
            .id("dev-list")
            .absolute()
            .top(px(40.0))
            .left_0()
            .right_0()
            .py_1()
            .rounded_md()
            .bg(pal.surface)
            .border_1()
            .border_color(pal.border)
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.device_open = false;
                cx.notify();
            }));
        for (i, (name, desc)) in entries.into_iter().enumerate() {
            let on = name == sel;
            let n2 = name.clone();
            list = list.child(
                div()
                    .id(("dev", i))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .h(px(34.0))
                    .cursor_pointer()
                    .text_color(if on { pal.accent } else { pal.text })
                    .hover(move |s| s.bg(pal.accent.opacity(0.12)))
                    .child(div().w(px(16.0)).child(if on { icon("check", 14.0, pal.accent).into_any_element() } else { div().into_any_element() }))
                    .child(div().flex_1().truncate().child(desc))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings.audio.device = n2.clone();
                        this.send(Cmd::SetDevice(if n2.is_empty() { "auto".to_string() } else { n2.clone() }));
                        this.device_open = false;
                        this.save_settings();
                        cx.notify();
                    })),
            );
        }
        let devs = div()
            .relative()
            .w_full()
            .child(
                div()
                    .id("dev-btn")
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .h(px(36.0))
                    .rounded_md()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if open { pal.accent } else { pal.border })
                    .bg(pal.bg)
                    .hover(move |s| s.border_color(pal.accent))
                    .child(div().flex_1().truncate().child(current_label))
                    .child(icon(if open { "chevron-up" } else { "chevron-down" }, 16.0, pal.muted))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.device_open = !this.device_open;
                        if this.device_open {
                            this.send(Cmd::ListDevices);
                        }
                        cx.notify();
                    })),
            )
            .when(open, |s| s.child(deferred(list)));
        let ex_on = a.exclusive;
        let dev_sec = sec(tr("出力デバイス"))
            .child(devs)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(switch_toggle("excl", ex_on, pal).on_click(cx.listener(|this, _, _, cx| {
                        this.settings.audio.exclusive = !this.settings.audio.exclusive;
                        this.send(Cmd::Exclusive(this.settings.audio.exclusive));
                        this.save_settings();
                        cx.notify();
                    })))
                    .child(tr("排他モード (WASAPI)")),
            )
            .child(div().text_xs().text_color(pal.muted).child(tr("排他モードは他のアプリの音を止める代わりに、音をそのままデバイスへ出力します。次の曲から有効になります。排他モード中は、今後追加するクロスフェードは使えません。")))
            .child(text_button("dev-refresh", tr("デバイス一覧を更新"), false, pal).on_click(cx.listener(|this, _, _, cx| {
                this.send(Cmd::ListDevices);
                cx.notify();
            })));

        // ---- 音量の増幅 ----
        let boost_on = self.settings.volume_boost;
        let boost_sec = sec(tr("音量の増幅"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(switch_toggle("vboost", boost_on, pal).on_click(cx.listener(|this, _, _, cx| {
                        this.settings.volume_boost = !this.settings.volume_boost;
                        if !this.settings.volume_boost && this.settings.volume > 100 {
                            this.settings.volume = 100;
                        }
                        this.send(Cmd::Volume(this.settings.volume));
                        this.save_settings();
                        cx.notify();
                    })))
                    .child(tr("音量を最大 200% まで上げられるようにする")),
            )
            .child(div().text_xs().text_color(pal.muted).child(tr("100% を超えると、音が割れたりスピーカーを傷めることがあります。音量スライダーの範囲が 0〜200% になります。")));
        // ---- クロスフェード ----
        let xf = a.crossfade_secs;
        let xf_text = if xf <= 0.0 { tr("OFF (ギャップレス)").to_string() } else { kp_core::tf!("{} 秒", format!("{xf:.1}")) };
        let tog = |id: &'static str, label: &str, on: bool, f: fn(&mut kp_core::audio::AudioSettings), cx: &mut Context<Self>| {
            div().flex().items_center().gap_3().child(switch_toggle(id, on, pal).on_click(cx.listener(move |this, _, _, cx| {
                f(&mut this.settings.audio);
                this.save_settings();
                cx.notify();
            }))).child(label.to_string())
        };
        let xf_sec = sec(tr("クロスフェード"))
            .child(self.param_row(SoundSlider::Crossfade, 5, tr("フェード時間"), xf_text, pal, cx))
            .child(div().opacity(if xf > 0.0 { 1.0 } else { 0.55 }).flex().flex_col().gap_2()
                .child(tog("xf-manual", tr("手動でスキップしたときにも適用する"), a.crossfade_manual, |a| a.crossfade_manual = !a.crossfade_manual, cx))
                .child(tog("xf-album", tr("同じアルバムの連続曲には適用しない (ギャップレス)"), a.crossfade_skip_album, |a| a.crossfade_skip_album = !a.crossfade_skip_album, cx)))
            .child(div().text_xs().text_color(pal.muted).child(if a.exclusive {
                tr("排他モードが ON のため、クロスフェードは無効です。").to_string()
            } else {
                tr("0 秒のときは、曲と曲の間を空けずにつなぐギャップレス再生になります。フェードは 2 曲の音量を等パワーで入れ替えます。曲がフェード時間の 2 倍より短い場合は、曲の長さの半分に短縮します。").to_string()
            }));
        let engine = sec(tr("再生エンジン")).child(div().text_color(if !self.players.is_empty() { pal.muted } else { rgb(0xe03131).into() }).child(match (self.players.first(), &self.player_error) {
            (Some(_), _) => tr("libmpv: 利用可能").to_string(),
            (None, Some(e)) => kp_core::tf!("libmpv を読み込めません: {}", e),
            _ => tr("libmpv: 未初期化").to_string(),
        }));
        div().flex().flex_col().gap_4().child(eq_sec).child(comp_sec).child(rg_sec).child(boost_sec).child(dev_sec).child(xf_sec).child(engine)
    }
}
