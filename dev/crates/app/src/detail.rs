//! 再生中の曲の詳細画面 (大きなアートワーク)。
use crate::state::*;
use crate::widgets::*;
use gpui_kit::prelude::*;
use gpui_kit::*;

impl AppView {
    pub fn render_detail(&mut self, width: f32, pal: Pal, cx: &mut Context<Self>) -> AnyElement {
        let Some(t) = self.queue.current().cloned() else { return div().into_any_element() };
        let album = t.album_id.and_then(|a| self.snap.album(a)).cloned();
        let art_path = self.track_artwork(&t);
        let art = (width * 0.32).clamp(240.0, 440.0);
        let hover = pal.accent.opacity(0.15);
        let id = t.id;
        let fav = t.favorite;

        let art_box = div()
            .flex_none()
            .rounded_xl()
            .overflow_hidden()
            .border_2()
            .border_color(pal.accent.opacity(0.5))
            .shadow_lg()
            .child(artwork_square(art_path, art, pal));

        let actions = div()
            .flex()
            .gap_2()
            .child(icon_button("dt-queue", "list-video", 18.0, pal.text, hover).on_click(cx.listener(|this, _, _, cx| {
                this.detail_open = false;
                this.navigate(Page::Queue, cx);
            })))
            .child(icon_button("dt-fav", if fav { "heart-filled" } else { "heart" }, 18.0, if fav { pal.accent } else { pal.text }, hover).on_click(cx.listener(move |this, _, _, cx| this.toggle_favorite(&[id], cx))))
            .child(icon_button("dt-add", "plus", 18.0, pal.text, hover).on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                let pos = ev.mouse_position().unwrap_or_default();
                this.menu = Some(ContextMenu { pos, ids: vec![id], ctx: RowCtx::Other, playlist_sub: true, sidebar: false });
                cx.notify();
            })));

        let info = div()
            .flex_1()
            .min_w_0()
            .max_w(px(560.0))
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_3xl().font_weight(FontWeight::BOLD).child(t.title.clone()))
            .child(div().text_lg().text_color(pal.text.opacity(0.85)).child(t.artist.clone()))
            .child(div().text_sm().text_color(pal.muted).child(t.album.clone()))
            .child(div().mt_2().child(actions))
            .child(div().mt_2().child(self.seek_el(pal, cx)))
            .child(div().child(self.controls_el(pal, cx)));

        div()
            .id("detail")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_root(window, cx)))
            .child(
                div().h(px(56.0)).flex_none().flex().items_center().px_4().child(
                    icon_button("dt-back", "arrow-left", 18.0, pal.text, hover).on_click(cx.listener(|this, _, _, cx| {
                        this.detail_open = false;
                        cx.notify();
                    })),
                ),
            )
            .child(div().flex_1().min_h_0().flex().items_center().justify_center().gap_10().px_10().child(art_box).child(info))
            .into_any_element()
    }
}

fn artwork_square(path: Option<std::path::PathBuf>, size: f32, pal: Pal) -> AnyElement {
    let p = path.unwrap_or_else(|| asset_path("chibi_popchan.png"));
    div().size(px(size)).bg(pal.surface).child(img(p).size_full().object_fit(ObjectFit::Cover)).into_any_element()
}
