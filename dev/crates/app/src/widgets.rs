//! 小さな共通部品。
use crate::theme_bridge::hsla;
use gpui_kit::component::{Icon, Sizable, Size};
use gpui_kit::prelude::*;
use gpui_kit::AnimationExt;
use gpui_kit::*;
use kp_core::theme::Palette;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub struct Pal {
    pub accent: Hsla,
    pub accent_fg: Hsla,
    pub bg: Hsla,
    pub surface: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
}

impl Pal {
    pub fn new(p: &Palette) -> Pal {
        Pal {
            accent: hsla(p.accent),
            accent_fg: hsla(p.accent_foreground),
            bg: hsla(p.background),
            surface: hsla(p.surface),
            text: hsla(p.text),
            muted: hsla(p.text_muted),
            border: hsla(p.border),
        }
    }
}

/// Lucide アイコン (`icons/<name>.svg`)
pub fn icon(name: &str, size: f32, color: Hsla) -> Icon {
    Icon::empty().path(format!("icons/{name}.svg")).text_color(color).with_size(Size::Size(px(size)))
}

/// 実行ファイルの隣、または開発時のリポジトリ直下の assets/ を探す。
pub fn asset_path(name: &str) -> PathBuf {
    let mut cands = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        for dir in exe.ancestors().skip(1).take(6) {
            cands.push(dir.join("assets").join(name));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("assets").join(name));
    }
    cands.iter().find(|p| p.exists()).cloned().unwrap_or_else(|| PathBuf::from("assets").join(name))
}

/// アートワーク。なければ既定画像 (キャラクター)。
pub fn artwork(path: Option<PathBuf>, size: f32, pal: Pal) -> AnyElement {
    let base = div().size(px(size)).flex_none().rounded_md().overflow_hidden().bg(pal.surface);
    match path {
        Some(p) => base.child(img(p).size_full().object_fit(ObjectFit::Cover)).into_any_element(),
        None => base.child(img(asset_path("default_art.png")).size_full().object_fit(ObjectFit::Cover)).into_any_element(),
    }
}

/// 丸いアイコンボタン。
pub fn icon_button(id: impl Into<ElementId>, name: &str, size: f32, color: Hsla, hover: Hsla) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(size + 14.0))
        .rounded_full()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon(name, size, color))
}

/// テキストボタン。
pub fn text_button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, pal: Pal) -> Stateful<Div> {
    let b = div().id(id).flex().items_center().justify_center().h(px(32.0)).px_4().rounded_md().cursor_pointer().text_sm();
    if primary {
        b.bg(pal.accent).text_color(pal.accent_fg).hover(|s| s.opacity(0.9)).child(label.into())
    } else {
        b.border_1().border_color(pal.border).bg(pal.surface).hover(move |s| s.border_color(pal.accent)).child(label.into())
    }
}

/// 横スライダー (シークバー・音量)。ドラッグ処理は呼び出し側で行うため、描画した範囲を `bounds` に保存する。
pub fn slider(id: impl Into<ElementId>, frac: f32, bounds: Rc<Cell<Bounds<Pixels>>>, pal: Pal) -> Stateful<Div> {
    let frac = frac.clamp(0.0, 1.0);
    div()
        .id(id)
        .relative()
        .w_full()
        .h(px(16.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
        .child(
            div()
                .relative()
                .w_full()
                .h(px(4.0))
                .rounded_full()
                .bg(pal.border)
                .child(div().absolute().top_0().left_0().h_full().w(relative(frac)).rounded_full().bg(pal.accent))
                .child(div().absolute().top(px(-4.0)).left(relative(frac)).ml(px(-6.0)).size(px(12.0)).rounded_full().bg(pal.accent)),
        )
}

pub fn frac_in(bounds: Bounds<Pixels>, x: Pixels) -> f32 {
    let w = f32::from(bounds.size.width).max(1.0);
    ((f32::from(x) - f32::from(bounds.origin.x)) / w).clamp(0.0, 1.0)
}

pub fn switch_toggle(id: impl Into<ElementId>, on: bool, pal: Pal) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .w(px(36.0))
        .h(px(20.0))
        .rounded_full()
        .cursor_pointer()
        .bg(if on { pal.accent } else { pal.border })
        .child(div().absolute().top(px(2.0)).left(px(if on { 18.0 } else { 2.0 })).size(px(16.0)).rounded_full().bg(if on { pal.accent_fg } else { pal.bg }))
}

/// くるくる回る読み込み表示
pub fn spinner(size: f32, color: Hsla) -> AnyElement {
    div()
        .size(px(size))
        .flex_none()
        .with_animation("spinner", gpui_kit::Animation::new(std::time::Duration::from_millis(900)).repeat(), move |el, d| {
            el.child(icon("loader-circle", size, color).rotate(gpui_kit::radians(d * std::f32::consts::TAU)))
        })
        .into_any_element()
}

/// 読み込み中の一覧の仮表示 (ゆっくり明滅する行)
pub fn skeleton_rows(n: usize, pal: Pal) -> AnyElement {
    let mut col = div().w_full().flex().flex_col().gap_1();
    for i in 0..n {
        // 行ごとに少し幅を変えて、それらしく見せる
        let w = 0.35 + ((i * 37) % 30) as f32 / 100.0;
        col = col.child(
            div()
                .h(px(40.0))
                .px_5()
                .flex()
                .items_center()
                .gap_3()
                .child(div().size(px(26.0)).rounded_md().bg(pal.border))
                .child(div().h(px(10.0)).w(relative(w)).rounded_full().bg(pal.border))
                .child(div().flex_1())
                .child(div().h(px(10.0)).w(px(44.0)).rounded_full().bg(pal.border)),
        );
    }
    col.with_animation("skeleton", gpui_kit::Animation::new(std::time::Duration::from_millis(1300)).repeat().with_easing(gpui_kit::pulsating_between(0.35, 0.95)), |el, d| el.opacity(d)).into_any_element()
}
