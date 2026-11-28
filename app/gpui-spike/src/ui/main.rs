use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Sizable, Theme};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Palette, palette};
use crate::{Phase, ears, toggle};

pub struct MainView {
    pub tab: usize,
    pub url: Entity<InputState>,
    pub key: Entity<InputState>,
    pub prompt: Entity<TextareaState>,
    _subs: Vec<Subscription>,
}

impl MainView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = ears(cx);
        let (u, k, i) = {
            let e = state.read(cx);
            (e.server_url.clone(), e.api_key.clone(), e.instructions.clone())
        };
        let url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://stt.example.com")
                .default_value(u)
        });
        let key = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("sk-…")
                .masked(true)
                .default_value(k)
        });
        let prompt = cx.new(|cx| TextareaState::new(window, cx).rows(5).default_value(i));

        // Inputs write back into app state; the window re-renders when it changes.
        let subs = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe(&url, |_, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = s.read(cx).value().to_string();
                    ears(cx).update(cx, |e, cx| {
                        e.server_url = v;
                        cx.notify()
                    });
                }
            }),
            cx.subscribe(&key, |_, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = s.read(cx).value().to_string();
                    ears(cx).update(cx, |e, cx| {
                        e.api_key = v;
                        cx.notify()
                    });
                }
            }),
            cx.subscribe(&prompt, |_, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = s.read(cx).value().to_string();
                    ears(cx).update(cx, |e, cx| {
                        e.instructions = v;
                        cx.notify()
                    });
                }
            }),
            // Follow the system light/dark setting live.
            window.observe_window_appearance(|window, cx| {
                Theme::change(super::appearance(window), None, cx)
            }),
        ];
        Theme::change(super::appearance(window), None, cx);
        Theme::update(cx, |t| {
            t.radius = px(6.);
            t.radius_lg = px(10.);
            t.font_size = px(13.);
        });

        Self {
            tab: 0,
            url,
            key,
            prompt,
            _subs: subs,
        }
    }

    fn title_bar(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = ["Dictate", "History", "Settings"];
        let recording = ears(cx).read(cx).phase == Phase::Recording;
        div()
            .h(px(44.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .pl(px(14.))
            .pr(px(8.))
            .border_b_1()
            .border_color(p.line)
            // Whole bar drags the window; interactive children stop propagation.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .child(
                div()
                    .w(px(76.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .size(px(if recording { 10. } else { 6. }))
                            .rounded_full()
                            .bg(if recording { p.rec } else { p.accent }),
                    )
                    .child("ears"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .gap(px(2.))
                    .p(px(3.))
                    .bg(p.raised)
                    .rounded(px(6.))
                    .children(tabs.iter().enumerate().map(|(i, label)| {
                        let on = self.tab == i;
                        div()
                            .id(("tab", i))
                            .px(px(12.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .when(on, |d| d.bg(p.surface).text_color(p.text).shadow_sm())
                            .when(!on, |d| {
                                let hover = p.text;
                                d.text_color(p.dim).hover(move |s| s.text_color(hover))
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.tab = i;
                                cx.notify();
                            }))
                            .child(*label)
                    })),
            )
            .child(div().flex_1())
            .child(
                div().w(px(76.)).flex().justify_end().child(
                    div()
                        .id("hide")
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover({
                            let bg = p.raised;
                            move |s| s.bg(bg)
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        // GPUI has no hide() on Linux: close it, reopen from the tray.
                        .on_click(|_, window, _| window.remove_window())
                        .child(svg().path("spike/x.svg").size(px(14.)).text_color(p.faint)),
                ),
            )
    }

    fn dictate(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let e = ears(cx).read(cx);
        let phase = e.phase;
        let status: SharedString = match phase {
            Phase::Idle => "Ready".into(),
            Phase::Recording => {
                let s = e.started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                format!("{}:{:02} · {}", s / 60, s % 60, e.mic).into()
            }
            Phase::Transcribing => "Transcribing…".into(),
            Phase::Copied => "Copied".into(),
        };
        let (bg, ink, soft) = match phase {
            Phase::Recording => (p.rec, p.rec_ink, p.rec_soft),
            Phase::Transcribing => (p.raised, p.text, rgba(0)),
            _ => (p.accent, p.accent_ink, p.accent_soft),
        };
        let bars = |vals: Vec<f32>, right: bool| {
            div()
                .flex_1()
                .h(px(44.))
                .flex()
                .items_center()
                .gap(px(3.))
                .when(!right, |d| d.justify_end())
                .children(vals.into_iter().map(|v| {
                    div()
                        .w(px(3.))
                        .h(px(4. + v * 40.))
                        .rounded(px(2.))
                        .bg(p.rec)
                        .opacity(if phase == Phase::Recording { 0.9 } else { 0. })
                }))
        };
        let n = e.wave.len();
        let left: Vec<f32> = e.wave[n - 14..].to_vec();
        let right: Vec<f32> = e.wave[n - 14..].iter().rev().copied().collect();
        let last = e.last.clone();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .pt(px(18.))
                    .px(px(16.))
                    .pb(px(12.))
                    .gap(px(3.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .mb(px(10.))
                            .child(bars(left, false))
                            .child(
                                div().p(px(6.)).rounded_full().bg(soft).child(
                                    div()
                                        .id("rec")
                                        .size(px(72.))
                                        .rounded_full()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .bg(bg)
                                        .text_color(ink)
                                        .cursor_pointer()
                                        .on_click(|_, _, cx| toggle(cx))
                                        .child(match phase {
                                            Phase::Recording => div()
                                                .size(px(22.))
                                                .rounded(px(4.))
                                                .bg(ink)
                                                .into_any_element(),
                                            Phase::Transcribing => div()
                                                .text_size(px(18.))
                                                .child("•••")
                                                .into_any_element(),
                                            _ => svg()
                                                .path("spike/mic.svg")
                                                .size(px(28.))
                                                .text_color(ink)
                                                .into_any_element(),
                                        }),
                                ),
                            )
                            .child(bars(right, true)),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(phase == Phase::Copied, |d| d.text_color(p.ok))
                            .child(status),
                    ),
            )
            .child(
                card(p)
                    .flex_1()
                    .min_h_0()
                    .mx(px(12.))
                    .mb(px(12.))
                    .child(
                        div()
                            .pt(px(9.))
                            .px(px(12.))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.faint)
                            .child("Last transcription"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .pt(px(6.))
                            .px(px(12.))
                            .text_size(px(14.))
                            .map(|d| match &last {
                                Some(t) => d.child(t.clone()),
                                None => d.text_color(p.faint).child("Nothing transcribed yet."),
                            }),
                    ),
            )
    }

    fn history(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let items = ears(cx).read(cx).history.clone();
        div()
            .id("history")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .when(items.is_empty(), |d| {
                d.items_center()
                    .justify_center()
                    .text_color(p.faint)
                    .child(div().text_color(p.text).font_weight(FontWeight::SEMIBOLD).child("No history yet"))
                    .child("Each dictation is kept here so you can copy it again.")
            })
            .children(items.into_iter().map(|t| {
                card(p).px(px(12.)).py(px(9.)).line_clamp(2).child(t)
            }))
    }

    fn settings(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let e = ears(cx).read(cx);
        let cleanup = e.cleanup;
        let echo = format!(
            "state: url={} · key {} chars · {} lines",
            e.server_url,
            e.api_key.chars().count(),
            e.instructions.lines().count()
        );
        let row = |label: &'static str, hint: Option<&'static str>| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .px(px(12.))
                .py(px(9.))
                .min_h(px(46.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::MEDIUM).child(label))
                        .when_some(hint, |d, h| d.child(div().text_size(px(11.5)).text_color(p.faint).child(h))),
                )
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("settings")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(12.))
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        card(p)
                            .child(row("Server URL", None).child(div().w(px(220.)).child(Input::new(&self.url).small())))
                            .child(div().h(px(1.)).bg(p.line))
                            .child(
                                row("API key", None).child(
                                    div().w(px(220.)).child(Input::new(&self.key).small().mask_toggle()),
                                ),
                            ),
                    )
                    .child(
                        card(p).child(
                            row("Clean up transcripts", Some("A language model fixes the text before it is copied"))
                                .child(Switch::new("cleanup").checked(cleanup).on_change(|v, _, cx| {
                                    let v = *v;
                                    ears(cx).update(cx, |e, cx| {
                                        e.cleanup = v;
                                        cx.notify()
                                    });
                                })),
                        ),
                    )
                    .child(
                        card(p)
                            .px(px(12.))
                            .py(px(9.))
                            .gap(px(7.))
                            .opacity(if cleanup { 1. } else { 0.4 })
                            .child(div().font_weight(FontWeight::MEDIUM).child("Instructions"))
                            .child(Textarea::new(&self.prompt).small().h(px(118.))),
                    ),
            )
            .child(
                div()
                    .h(px(28.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(16.))
                    .border_t_1()
                    .border_color(p.line)
                    .text_size(px(11.5))
                    .text_color(p.faint)
                    .child(echo),
            )
    }
}

fn card(p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .rounded(px(10.))
        .overflow_hidden()
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(window);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.text)
            .text_size(px(13.))
            .border_1()
            .border_color(p.line)
            .child(self.title_bar(&p, cx))
            .map(|d| match self.tab {
                0 => d.child(self.dictate(&p, cx).into_any_element()),
                1 => d.child(self.history(&p, cx).into_any_element()),
                _ => d.child(self.settings(&p, cx).into_any_element()),
            })
    }
}
