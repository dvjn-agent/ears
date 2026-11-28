use gpui_kit::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::palette;
use crate::{APP_ID, Phase, ears, toggle};

const W: f32 = 720.;
const H: f32 = 200.;

pub struct Overlay {
    _sub: Subscription,
}

pub fn open(cx: &mut App) {
    let e = ears(cx);
    if let Some(h) = e.read(cx).overlay {
        if h.update(cx, |_, _, _| ()).is_ok() {
            return;
        }
    }
    let force_xdg = std::env::var("EARS_OVERLAY").as_deref() == Ok("xdg")
        || std::env::var_os("WAYLAND_DISPLAY").is_none();
    let layer = WindowKind::LayerShell(LayerShellOptions {
        namespace: "ears-live".into(),
        layer: Layer::Overlay,
        anchor: Anchor::BOTTOM,
        margin: Some((px(0.), px(0.), px(48.), px(0.))),
        keyboard_interactivity: KeyboardInteractivity::None,
        ..Default::default()
    });
    let bounds = Bounds::centered(None, size(px(W), px(H)), cx);
    let opts = |kind| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("ears - live".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        focus: false,
        kind,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(APP_ID.into()),
        ..Default::default()
    };
    let build = |window: &mut Window, cx: &mut App| {
        // Only the panel area takes pointer input; the rest clicks through.
        window.set_input_region(Some(&[Bounds::new(point(px(12.), px(66.)), size(px(W - 24.), px(122.)))]));
        cx.new(|cx| Overlay {
            _sub: cx.observe(&ears(cx), |_, _, cx| cx.notify()),
        })
    };
    let res = if force_xdg {
        cx.open_window(opts(WindowKind::PopUp), build)
    } else {
        cx.open_window(opts(layer), build).or_else(|err| {
            eprintln!("overlay: layer-shell failed ({err:#}), falling back to xdg toplevel");
            cx.open_window(opts(WindowKind::PopUp), build)
        })
    };
    match res {
        Ok(h) => e.update(cx, |e, _| e.overlay = Some(h.into())),
        Err(err) => eprintln!("overlay: {err:#}"),
    }
}

pub fn close(cx: &mut App) {
    if let Some(h) = ears(cx).update(cx, |e, _| e.overlay.take()) {
        // Deferred: when the overlay's own stop button triggers this, the
        // overlay window is mid-dispatch and can't be updated yet.
        cx.defer(move |cx| {
            if let Err(err) = h.update(cx, |_, w, _| w.remove_window()) {
                eprintln!("overlay: close failed: {err:#}");
            }
        });
    }
}

impl Overlay {
    #[cfg(test)]
    pub fn for_test(cx: &mut Context<Self>) -> Self {
        Overlay {
            _sub: cx.observe(&ears(cx), |_, _, cx| cx.notify()),
        }
    }
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(window);
        let e = ears(cx).read(cx);
        let busy = e.phase != Phase::Recording;
        let s = e.started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        let mut panel = p.surface;
        panel.a = 0.88; // translucent
        let caption = e.caption.clone();

        div()
            .size_full()
            .p(px(12.))
            .flex()
            .flex_col()
            .items_center()
            .justify_end()
            .gap(px(10.))
            .text_color(p.text)
            .when(!caption.is_empty(), |d| {
                d.child(
                    div()
                        .max_w(px(640.))
                        .max_h(px(64.))
                        .overflow_hidden()
                        .bg(panel)
                        .rounded(px(10.))
                        .px(px(16.))
                        .py(px(6.))
                        .shadow_lg()
                        .text_size(px(17.))
                        .line_height(px(26.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_center()
                        .child(caption),
                )
            })
            .child(
                div()
                    .w_full()
                    .h(px(44.))
                    .flex_none()
                    .rounded(px(10.))
                    .bg(panel)
                    .border_1()
                    .border_color(p.line)
                    .shadow_lg()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .pl(px(12.))
                    .pr(px(6.))
                    .child(div().size(px(10.)).rounded_full().bg(if busy { p.line2 } else { p.rec }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .children(e.wave.iter().map(|v| {
                                div()
                                    .w(px(3.))
                                    .h(px(3. + v * 29.))
                                    .rounded(px(2.))
                                    .bg(if busy { p.line2 } else { p.accent })
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.dim)
                            .child(format!("{}:{:02}", s / 60, s % 60)),
                    )
                    .child(
                        div()
                            .id("stop")
                            .size(px(32.))
                            .rounded(px(6.))
                            .bg(p.rec)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(|_, _, cx| toggle(cx))
                            .child(div().size(px(10.)).rounded(px(2.)).bg(white())),
                    ),
            )
    }
}
