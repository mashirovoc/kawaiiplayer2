//! 本アプリのパレットを gpui-component の Theme (入力欄などが参照) に反映する。
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use kp_core::theme::{Color, Palette};

pub fn hsla(c: Color) -> Hsla {
    rgba(c.0).into()
}

pub fn apply(p: &Palette, dark: bool, _window: &mut Window, cx: &mut App) {
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let h = hsla;
    Theme::update(cx, |t| {
        t.colors.foreground = h(p.text);
        t.colors.background = h(p.background);
        t.colors.muted_foreground = h(p.text_muted);
        t.colors.border = h(p.border);
        t.colors.input = h(p.border);
        t.colors.caret = h(p.accent);
        t.colors.primary = h(p.accent);
        t.colors.ring = h(p.accent);
        t.colors.selection = h(p.accent).opacity(0.35);
    });
}
