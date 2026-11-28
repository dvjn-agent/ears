//! Headless checks (GPUI test platform, no display): state flow, pipeline
//! timers, text input editing, IME composition and rendering without panics.
use std::time::Duration;

use gpui_kit::component::Root;
use gpui_kit::component::input::InputState;
use gpui_kit::{AppContext as _, ClipboardItem, Entity, EntityInputHandler, TestAppContext, VisualTestContext};

use crate::ui::main::MainView;
use crate::{Phase, ears, init_state, toggle};

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        init_state(cx);
    });
    let mut main = None;
    let (_root, vcx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| MainView::new(window, cx));
        main = Some(view.clone());
        Root::new(view, window, cx)
    });
    (main.unwrap(), vcx)
}

fn focus(input: &Entity<InputState>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| input.update(cx, |i, cx| i.focus(window, cx)));
}

#[gpui_kit::test]
fn pipeline_runs_on_timers(cx: &mut TestAppContext) {
    let (_main, cx) = setup(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let phase = |cx: &mut VisualTestContext| cx.update(|_, cx| ears(cx).read(cx).phase);

    cx.update(|_, cx| toggle(cx));
    assert_eq!(phase(cx), Phase::Recording);
    cx.executor().advance_clock(Duration::from_millis(2000));
    cx.update(|window, cx| window.draw(cx).clear(cx)); // render while recording
    let caption = cx.update(|_, cx| ears(cx).read(cx).caption.clone());
    assert!(!caption.is_empty(), "ticker should produce captions");

    cx.update(|_, cx| toggle(cx));
    assert_eq!(phase(cx), Phase::Transcribing);
    cx.executor().advance_clock(Duration::from_millis(1300));
    assert_eq!(phase(cx), Phase::Copied);
    let clip = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(clip.as_deref(), Some(format!("{caption}.").as_str()));
    cx.executor().advance_clock(Duration::from_millis(2100));
    assert_eq!(phase(cx), Phase::Idle);
}

#[gpui_kit::test]
fn settings_inputs_type_paste_select_ime(cx: &mut TestAppContext) {
    let (main, cx) = setup(cx);
    main.update(cx, |m, cx| {
        m.tab = 2;
        cx.notify()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let (url, key) = main.read_with(cx, |m, _| (m.url.clone(), m.key.clone()));
    let state_url = |cx: &mut VisualTestContext| cx.update(|_, cx| ears(cx).read(cx).server_url.clone());

    // Typing appends at the end of the default value and reaches app state.
    focus(&url, cx);
    cx.simulate_keystrokes("end");
    cx.simulate_input("/v1");
    assert_eq!(state_url(cx), "http://localhost:8000/v1");

    // Select all + type replaces.
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("https://stt.local");
    assert_eq!(state_url(cx), "https://stt.local");

    // Selection by keyboard + delete.
    cx.simulate_keystrokes("shift-left shift-left shift-left shift-left shift-left shift-left backspace");
    assert_eq!(state_url(cx), "https://stt");

    // Paste from clipboard.
    cx.write_to_clipboard(ClipboardItem::new_string(".example.com".into()));
    cx.simulate_keystrokes("ctrl-v");
    assert_eq!(state_url(cx), "https://stt.example.com");

    // Masked key: real value is kept, render does not panic.
    focus(&key, cx);
    cx.simulate_input("sk-secret");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(cx.update(|_, cx| ears(cx).read(cx).api_key.clone()), "sk-secret");

    // IME: the platform drives InputState through EntityInputHandler; a
    // preedit ("marked") range followed by a commit.
    focus(&url, cx);
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.update(|window, cx| {
        url.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            assert!(s.marked_text_range(window, cx).is_some(), "preedit should be marked");
            s.replace_text_in_range(None, "你", window, cx);
            assert!(s.marked_text_range(window, cx).is_none());
        })
    });
    assert_eq!(state_url(cx), "你");

    // Textarea: newline inserts a line.
    let prompt = main.read_with(cx, |m, _| m.prompt.clone());
    cx.update(|window, cx| prompt.update(cx, |i, cx| i.focus(window, cx)));
    cx.simulate_keystrokes("ctrl-end enter");
    cx.simulate_input("Third line");
    let lines = cx.update(|_, cx| ears(cx).read(cx).instructions.lines().count());
    assert_eq!(lines, 3);
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Real offscreen rendering (WGPU; lavapipe works in a headless box). Writes
/// PNGs to target/shots so the look can be checked without a display.
#[test]
fn screenshots() {
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{Bounds, HeadlessAppContext, WindowBounds, WindowOptions, px, size};
    use std::sync::Arc;
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/shots");
    std::fs::create_dir_all(&out).unwrap();
    let opts = |w: f32, h: f32| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Default::default(),
            size: size(px(w), px(h)),
        })),
        focus: false,
        show: false,
        window_background: gpui_kit::WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    for mode in ["light", "dark"] {
        unsafe { std::env::set_var("EARS_SPIKE_APPEARANCE", mode) };
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(crate::SpikeAssets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(|cx| {
            gpui_kit::init(cx);
            init_state(cx);
        });
        let (h, main) = cx
            .update(|cx| {
                gpui_kit::open_window(opts(420., 460.), cx, |w, cx| {
                    cx.new(|cx| MainView::new(w, cx))
                })
            })
            .unwrap();
        let shot = |cx: &mut HeadlessAppContext, h, name: &str| {
            cx.update_window(h, |_, w, cx| w.render_frame(cx)).unwrap();
            let img = cx.capture_screenshot(h).expect("offscreen renderer");
            img.save(out.join(format!("{name}-{mode}.png"))).unwrap();
        };
        shot(&mut cx, h, "dictate-idle");
        cx.update(|cx| toggle(cx));
        cx.advance_clock(Duration::from_millis(3200));
        shot(&mut cx, h, "dictate-recording");
        // The overlay view, rendered into its own 720x200 image.
        let (oh, _) = cx
            .update(|cx| {
                gpui_kit::open_window(opts(720., 200.), cx, |_, cx| {
                    cx.new(|cx| crate::ui::overlay::Overlay::for_test(cx))
                })
            })
            .unwrap();
        shot(&mut cx, oh, "overlay");
        cx.update(|cx| toggle(cx));
        cx.advance_clock(Duration::from_millis(1300));
        shot(&mut cx, h, "dictate-copied");
        for (tab, name) in [(1, "history"), (2, "settings")] {
            cx.update(|cx| {
                main.update(cx, |m, cx| {
                    m.tab = tab;
                    cx.notify()
                })
            });
            shot(&mut cx, h, name);
        }
    }
}
