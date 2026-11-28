// The History tab: past dictations with copy and remove, and "Clear all"
// behind a confirmation.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::main::act;
use super::{BtnKind, Palette, btn, icon_btn};
use crate::app::Ears;

pub fn render(e: &Ears, p: &Palette) -> impl IntoElement {
    let n = e.history.len();
    let meta = format!(
        "{n} {} · keeps the last {}",
        if n == 1 { "dictation" } else { "dictations" },
        e.settings.history_limit
    );
    let line2 = p.line2;

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .pt(px(10.))
                .pb(px(8.))
                .pl(px(16.))
                .pr(px(12.))
                .min_h(px(46.))
                .child(div().text_size(px(11.5)).text_color(p.faint).child(meta))
                .child(div().flex_1())
                .when(n > 0 && !e.clear_confirm, |d| {
                    d.child(
                        btn("clear-ask", "Clear all", BtnKind::Ghost, p).on_click(act(|e, cx| {
                            e.clear_confirm = true;
                            cx.notify();
                        })),
                    )
                })
                .when(e.clear_confirm, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.faint)
                                    .child("Delete everything?"),
                            )
                            .child(
                                btn("clear-do", "Clear", BtnKind::Danger, p)
                                    .on_click(act(|e, cx| e.clear_history(cx))),
                            )
                            .child(
                                btn("clear-cancel", "Cancel", BtnKind::Ghost, p).on_click(act(
                                    |e, cx| {
                                        e.clear_confirm = false;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                }),
        )
        .when(n == 0, |d| {
            d.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .px(px(40.))
                    .pb(px(30.))
                    .text_color(p.faint)
                    .text_center()
                    .child(
                        div()
                            .text_color(p.text)
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("No history yet"),
                    )
                    .child("Each dictation is kept here so you can copy it again."),
            )
        })
        .when(n > 0, |d| {
            d.child(
                div()
                    .id("h-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(12.))
                    .pb(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(e.history.iter().enumerate().map(|(index, text)| {
                        let copy = text.clone();
                        div()
                            .id(("h-item", index))
                            .flex()
                            .flex_none()
                            .items_start()
                            .gap(px(4.))
                            .pl(px(12.))
                            .pr(px(6.))
                            .py(px(9.))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.line)
                            .rounded(px(10.))
                            .hover(move |s| s.border_color(line2))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(13.))
                                    .line_height(rems(1.5))
                                    .line_clamp(2)
                                    .child(text.clone()),
                            )
                            .child(
                                icon_btn(("h-copy", index), "ears/copy.svg", 13., false, p)
                                    .on_click(act(move |e, cx| e.copy_text(&copy, cx))),
                            )
                            .child(
                                icon_btn(("h-del", index), "ears/trash.svg", 13., true, p)
                                    .on_click(act(move |e, cx| e.remove_history_item(index, cx))),
                            )
                    })),
            )
        })
}
