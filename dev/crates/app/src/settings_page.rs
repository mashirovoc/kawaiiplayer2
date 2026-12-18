//! 設定ページ: フォルダ管理 / テーマ / 一般 / 列表示。
use crate::state::*;
use kp_core::i18n::tr;
use crate::widgets::*;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::*;
use kp_core::i18n;
use kp_core::theme::{Accent, CustomTheme, ThemeMode};

impl AppView {
    fn section(&self, title: &str, pal: Pal) -> Div {
        div().flex().flex_col().gap_3().p_4().rounded_xl().bg(pal.surface).border_1().border_color(pal.border).child(div().font_weight(FontWeight::BOLD).text_base().child(title.to_string()))
    }

    fn input_box(&self, input: &Entity<gpui_kit::component::input::InputState>, pal: Pal) -> Div {
        div().flex_1().px_3().min_h(px(34.0)).flex().items_center().rounded_md().border_1().border_color(pal.border).bg(pal.bg).child(Input::new(input).appearance(false).bordered(false))
    }

    pub fn settings_page(&mut self, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        // ---- フォルダ ----
        let mut folders = div().flex().flex_col().gap_2();
        for f in self.snap.folders.clone() {
            let fid = f.id;
            let enabled = f.enabled;
            let path = f.path.clone();
            let scanning = self.scan.is_some();
            folders = folders.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(switch_toggle(("fen", fid as usize), enabled, pal).on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = this.snap.folders.iter_mut().find(|f| f.id == fid) {
                            f.enabled = !f.enabled;
                        }
                        this.db(move |db| {
                            let _ = db.set_folder_enabled(fid, !enabled);
                        });
                        this.reload_snapshot();
                        cx.notify();
                    })))
                    .child(div().flex_1().min_w_0().truncate().text_color(if enabled { pal.text } else { pal.muted }).child(f.path.display().to_string()))
                    .child(text_button(("frescan", fid as usize), tr("再スキャン"), false, pal).on_click(cx.listener(move |this, _, _, cx| {
                        if !scanning {
                            this.start_scan(vec![(fid, path.clone())], cx);
                        }
                    })))
                    .child(text_button(("frm", fid as usize), tr("除外"), false, pal).on_click(cx.listener(move |this, _, _, cx| {
                        this.snap.folders.retain(|f| f.id != fid);
                        this.db(move |db| {
                            let _ = db.remove_folder(fid);
                        });
                        this.reload_snapshot();
                        cx.notify();
                    }))),
            );
        }
        if self.snap.folders.is_empty() {
            folders = folders.child(div().text_color(pal.muted).child(tr("フォルダが登録されていません")));
        }
        let scan_line = self.scan.as_ref().map(|s| {
            let p = &s.progress;
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(spinner(16.0, pal.accent))
                .child(div().text_color(pal.muted).child(kp_core::tf!("スキャン中… {}/{} (更新 {}件)", p.scanned, p.total, p.added_or_updated)))
                .child(text_button("scan-cancel", tr("中断"), false, pal).on_click(cx.listener(|this, _, _, cx| {
                    if let Some(s) = &this.scan {
                        s.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    cx.notify();
                })))
        });
        let folder_sec = self
            .section(tr("フォルダ管理"), pal)
            .child(folders)
            .when_some(scan_line, |s, l| s.child(l))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(self.input_box(&self.folder_input, pal))
                    .child(text_button("f-add-path", tr("パスを追加"), false, pal).on_click(cx.listener(|this, _, window, cx| {
                        let p = this.folder_input.read(cx).value().trim().trim_matches('"').to_string();
                        if !p.is_empty() {
                            this.add_folder(p.into(), cx);
                            this.folder_input.update(cx, |i, cx| i.set_value("", window, cx));
                        }
                    })))
                    .child(text_button("f-pick", tr("選択…"), true, pal).on_click(cx.listener(|this, _, _, cx| {
                        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: true, prompt: None });
                        cx.spawn(async move |this, cx| {
                            if let Ok(Ok(Some(paths))) = rx.await {
                                let _ = this.update(cx, |this, cx| {
                                    for p in paths {
                                        this.add_folder(p, cx);
                                    }
                                });
                            }
                        })
                        .detach();
                    }))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(text_button("rescan-all", tr("すべて再スキャン"), false, pal).on_click(cx.listener(|this, _, _, cx| this.rescan_all(cx))))
                    .child(text_button("m3u-import", tr("M3U/M3U8を読み込み…"), false, pal).on_click(cx.listener(|_this, _, _, cx| {
                        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
                        cx.spawn(async move |this, cx| {
                            if let Ok(Ok(Some(paths))) = rx.await {
                                if let Some(p) = paths.into_iter().next() {
                                    let _ = this.update(cx, |this, cx| this.import_m3u(p, cx));
                                }
                            }
                        })
                        .detach();
                    }))),
            );

        // ---- テーマ ----
        let mode_btn = |id: &'static str, label: &'static str, m: ThemeMode, this: &Self, cx: &mut Context<Self>| {
            let on = this.settings.theme_mode == m;
            text_button(id, label, on, pal).on_click(cx.listener(move |this, _, window, cx| {
                this.settings.theme_mode = m;
                this.save_settings();
                this.recompute_theme(window, cx);
            }))
        };
        let accent_btn = |id: &'static str, label: &'static str, a: Accent, swatch: u32, this: &Self, cx: &mut Context<Self>| {
            let on = this.settings.accent == a;
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .h(px(32.0))
                .rounded_md()
                .cursor_pointer()
                .border_1()
                .border_color(if on { pal.accent } else { pal.border })
                .child(div().size(px(14.0)).rounded_full().bg(rgb(swatch)))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.settings.accent = a.clone();
                    this.save_settings();
                    this.recompute_theme(window, cx);
                }))
        };
        let dark = self.dark;
        let swatch = |a: Accent| (a.preset(dark).map(|c| c.0 >> 8).unwrap_or(0x888888));
        let theme_sec = self
            .section(tr("テーマ"), pal)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(mode_btn("tm-dark", tr("ダーク"), ThemeMode::Dark, self, cx))
                    .child(mode_btn("tm-light", tr("ライト"), ThemeMode::Light, self, cx))
                    .child(mode_btn("tm-sys", tr("システム"), ThemeMode::System, self, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(accent_btn("ac-sky", tr("空色"), Accent::Sky, swatch(Accent::Sky), self, cx))
                    .child(accent_btn("ac-pink", tr("ピンク"), Accent::Pink, swatch(Accent::Pink), self, cx))
                    .child(accent_btn("ac-blue", tr("青"), Accent::Blue, swatch(Accent::Blue), self, cx))
                    .child(accent_btn("ac-green", tr("緑"), Accent::Green, swatch(Accent::Green), self, cx))
                    .child(accent_btn("ac-custom", tr("カスタムJSON"), Accent::Custom, self.palette_accent_u24(), self, cx)),
            )
            .child(div().text_xs().text_color(pal.muted).child(tr("カスタムJSONは下の欄に貼り付けるか、ファイルから読み込みます。省略したキーは既定テーマの値を使います。")))
            .child(
                div()
                    .px_3()
                    .py_2()
                    .h(px(180.0))
                    .rounded_md()
                    .border_1()
                    .border_color(pal.border)
                    .bg(pal.bg)
                    .child(gpui_kit::component::input::Textarea::new(&self.theme_input)),
            )
            .when_some(self.theme_error.clone(), |s, e| s.child(div().text_color(rgb(0xe03131)).child(kp_core::tf!("適用できません: {} (直前のテーマを維持しています)", e))))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(text_button("th-apply", tr("貼り付けたJSONを適用"), true, pal).on_click(cx.listener(|this, _, window, cx| {
                        let text = this.theme_input.read(cx).value().to_string();
                        // 検証に成功したときだけ保存・適用する
                        if CustomTheme::parse(&text).is_ok() {
                            let dir = kp_core::paths::themes_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            if std::fs::write(dir.join("custom.json"), &text).is_ok() {
                                this.settings.custom_theme_file = Some("custom.json".into());
                                this.theme_file_mtime = std::fs::metadata(dir.join("custom.json")).and_then(|m| m.modified()).ok();
                            }
                        }
                        this.apply_theme_json(&text, window, cx);
                        this.save_settings();
                    })))
                    .child(text_button("th-load", tr("ファイルから読み込み…"), false, pal).on_click(cx.listener(|_this, _, _, cx| {
                        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
                        cx.spawn(async move |this, cx| {
                            if let Ok(Ok(Some(paths))) = rx.await {
                                if let Some(p) = paths.into_iter().next() {
                                    let _ = this.update(cx, |this, cx| this.load_theme_file(p, cx));
                                }
                            }
                        })
                        .detach();
                    })))
                    .child(text_button("th-export", tr("現在のテーマをJSONに書き出し"), false, pal).on_click(cx.listener(|this, _, window, cx| this.export_theme(window, cx)))),
            );

        // ---- 一般 ----
        let toggle_row = |id: &'static str, label: &str, on: bool, f: fn(&mut kp_core::settings::Settings), cx: &mut Context<Self>| {
            div().flex().items_center().gap_3().child(switch_toggle(id, on, pal).on_click(cx.listener(move |this, _, _, cx| {
                f(&mut this.settings);
                this.save_settings();
                cx.notify();
            }))).child(label.to_string())
        };
        let s = &self.settings;
        let general = self
            .section(tr("一般"), pal)
            .child(toggle_row("g-scan", tr("起動時にフォルダをスキャンする"), s.scan_on_startup, |s| s.scan_on_startup = !s.scan_on_startup, cx))
            .child(toggle_row("g-watch", tr("フォルダの変更を自動で反映する"), s.watch_changes, |s| s.watch_changes = !s.watch_changes, cx));
        let general = general.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_1().text_color(pal.muted).text_sm().child(tr("音楽・動画ファイルをダブルクリックしたときに、このアプリで開けるようにします。")))
                .child(text_button("g-default", tr("既定のアプリに設定…"), false, pal).on_click(cx.listener(|this, _, _, cx| {
                    match crate::platform_glue::register_file_types() {
                        Ok(()) => {
                            kp_platform::filetypes::open_default_apps_settings();
                            this.toast(tr("「既定のアプリ」の画面で、kawaiiplayer2 を選んでください"), cx);
                        }
                        Err(e) => this.toast(kp_core::tf!("登録できませんでした: {}", e), cx),
                    }
                }))),
        );
        // ---- 言語 (ドロップダウン) ----
        let cur_lang = self.settings.language.clone();
        let mut choices: Vec<(String, String)> = vec![("auto".to_string(), tr("自動").to_string())];
        choices.extend(kp_core::i18n::LANGS.iter().map(|l| (l.code().to_string(), l.native_name().to_string())));
        let current_label = choices.iter().find(|(c, _)| *c == cur_lang || (c == "auto" && cur_lang.is_empty())).map(|(_, l)| l.clone()).unwrap_or_default();
        let open = self.lang_open;
        let mut list = div()
            .id("lang-list")
            .absolute()
            .top(px(40.0))
            .left_0()
            .w(px(260.0))
            .py_1()
            .rounded_md()
            .bg(pal.surface)
            .border_1()
            .border_color(pal.border)
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.lang_open = false;
                cx.notify();
            }));
        for (i, (code, label)) in choices.into_iter().enumerate() {
            let on = code == cur_lang || (code == "auto" && cur_lang.is_empty());
            list = list.child(
                div()
                    .id(("lang", i))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .h(px(34.0))
                    .cursor_pointer()
                    .text_color(if on { pal.accent } else { pal.text })
                    .hover(move |s| s.bg(pal.accent.opacity(0.12)))
                    .child(div().w(px(16.0)).child(if on { icon("check", 14.0, pal.accent).into_any_element() } else { div().into_any_element() }))
                    .child(div().flex_1().truncate().child(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings.language = code.clone();
                        kp_core::i18n::set_language(kp_core::i18n::resolve(&code));
                        crate::fonts::ensure(kp_core::i18n::language(), cx);
                        this.lang_open = false;
                        this.save_settings();
                        cx.notify();
                    })),
            );
        }
        let lang_dd = div()
            .relative()
            .w(px(260.0))
            .child(
                div()
                    .id("lang-btn")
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
                        this.lang_open = !this.lang_open;
                        cx.notify();
                    })),
            )
            .when(open, |s| s.child(deferred(list)));
        let lang_sec = self.section(tr("言語"), pal).child(lang_dd);
        let cols = self
            .section(tr("表示"), pal)
            .child(toggle_row("c-artist", tr("アーティスト"), s.col_artist, |s| s.col_artist = !s.col_artist, cx))
            .child(toggle_row("c-album", tr("アルバム"), s.col_album, |s| s.col_album = !s.col_album, cx))
            .child(toggle_row("c-added", tr("追加日"), s.col_added, |s| s.col_added = !s.col_added, cx))
            .child(toggle_row("c-dur", tr("長さ"), s.col_duration, |s| s.col_duration = !s.col_duration, cx))
            .child(toggle_row("c-fav", tr("お気に入り"), s.col_favorite, |s| s.col_favorite = !s.col_favorite, cx));

        let tab_btn = |id: &'static str, label: &'static str, t: SettingsTab, this: &Self, cx: &mut Context<Self>| {
            let on = this.settings_tab == t;
            div()
                .id(id)
                .px_4()
                .h(px(38.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .border_b_2()
                .border_color(if on { pal.accent } else { gpui_kit::transparent_black() })
                .text_color(if on { pal.accent } else { pal.text })
                .hover(move |s| s.text_color(pal.accent))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_tab = t;
                    cx.notify();
                }))
        };
        let tabs = div()
            .flex()
            .border_b_1()
            .border_color(pal.border)
            .child(tab_btn("st-folder", tr("フォルダ管理"), SettingsTab::Folders, self, cx))
            .child(tab_btn("st-theme", tr("テーマ"), SettingsTab::Theme, self, cx))
            .child(tab_btn("st-sound", tr("サウンド"), SettingsTab::Sound, self, cx));
        let sound_el = self.sound_tab(pal, cx);
        let integration = self.integration_sections(pal, cx);
        let body = match self.settings_tab {
            SettingsTab::Folders => div().flex().flex_col().gap_4().child(folder_sec).child(general),
            SettingsTab::Theme => div().flex().flex_col().gap_4().child(lang_sec).child(theme_sec).child(cols).child(integration),
            SettingsTab::Sound => sound_el,
        };

        div()
            .id("settings")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(tr("設定")))
            .child(tabs)
            .child(body)
            .into_any_element()
    }

    fn palette_accent_u24(&self) -> u32 {
        self.palette.accent.0 >> 8
    }

    pub fn load_theme_file(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        match std::fs::read_to_string(&path) {
            Ok(text) => match CustomTheme::parse(&text) {
                Ok(_) => {
                    let dir = kp_core::paths::themes_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "custom.json".into());
                    let _ = std::fs::copy(&path, dir.join(&name));
                    self.settings.custom_theme_file = Some(name);
                    self.theme_file_mtime = None; // pump が即座に読み込んで適用する
                    self.settings.accent = Accent::Custom;
                    self.save_settings();
                    self.theme_error = None;
                    cx.notify();
                }
                Err(e) => {
                    self.theme_error = Some(e);
                    cx.notify();
                }
            },
            Err(e) => {
                self.theme_error = Some(kp_core::tf!("読み込めません: {}", e));
                cx.notify();
            }
        }
    }

    pub fn export_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = CustomTheme::from_palettes("Exported", kp_core::theme::resolve(false, &self.settings.accent, self.custom_theme.as_ref()), kp_core::theme::resolve(true, &self.settings.accent, self.custom_theme.as_ref()));
        let json = serde_json::to_string_pretty(&t).unwrap_or_default();
        let dir = kp_core::paths::themes_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("exported.json");
        let _ = std::fs::write(&path, &json);
        self.theme_input.update(cx, |i, cx| i.set_value(json, window, cx));
        self.toast(kp_core::tf!("書き出しました: {}", path.display()), cx);
    }
}
