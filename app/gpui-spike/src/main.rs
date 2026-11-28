//! SPIKE: can GPUI (via gpui-kit) replace Tauri for ears? Throwaway code.
//!
//! - tray: ksni (D-Bus StatusNotifierItem) on its own thread, bridged to GPUI
//!   with an async channel drained by a `cx.spawn` task on the main thread.
//! - main window: undecorated 420x460, custom title bar, three tabs.
//! - overlay: transparent 720x200 panel, layer-shell on Wayland by default
//!   (`EARS_OVERLAY=xdg` opens a plain toplevel titled "ears - live" instead).
//! - the recording pipeline is faked with timers.

mod tray;
mod ui;

use std::borrow::Cow;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::*;

pub const APP_ID: &str = "dev.dvjn.ears";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
    Copied,
}

/// All app state lives in one entity; windows observe it.
pub struct Ears {
    pub phase: Phase,
    pub started: Option<Instant>,
    pub mic: SharedString,
    pub wave: Vec<f32>,
    pub caption: SharedString,
    pub last: Option<SharedString>,
    pub history: Vec<SharedString>,
    pub server_url: String,
    pub api_key: String,
    pub instructions: String,
    pub cleanup: bool,
    tick: u64,
    generation: u64,
    ticker: Option<Task<()>>,
    tray: Option<Arc<ksni::blocking::Handle<tray::EarsTray>>>,
    main_window: Option<AnyWindowHandle>,
    overlay: Option<AnyWindowHandle>,
}

struct EarsGlobal(Entity<Ears>);
impl Global for EarsGlobal {}

pub fn ears(cx: &App) -> Entity<Ears> {
    cx.global::<EarsGlobal>().0.clone()
}

const WORDS: &[&str] = &[
    "so", "the", "plan", "for", "today", "is", "to", "check", "whether", "gpui", "can", "replace",
    "tauri", "in", "ears", "without", "losing", "the", "tray", "or", "the", "overlay",
];

impl Ears {
    fn sync_tray(&self, cx: &App) {
        if let Some(h) = self.tray.clone() {
            let rec = self.phase == Phase::Recording;
            // Handle::update blocks on the tray thread; keep it off the UI thread.
            cx.background_spawn(async move {
                h.update(|t| t.recording = rec);
            })
            .detach();
        }
    }

    fn on_tick(&mut self) {
        self.tick += 1;
        let t = self.tick as f32;
        // Fake mic level: a couple of sines plus cheap noise.
        let noise = ((self.tick.wrapping_mul(2654435761) >> 7) % 1000) as f32 / 1000.0;
        let level = (0.35 + 0.3 * (t * 0.21).sin() + 0.2 * (t * 0.057).sin() + 0.25 * noise)
            .clamp(0.05, 1.0);
        self.wave.remove(0);
        self.wave.push(level);
        if self.tick % 8 == 0 {
            let n = (self.tick / 8) as usize;
            let words: Vec<&str> = WORDS.iter().cycle().take(n).copied().collect();
            let tail = words.len().saturating_sub(12);
            self.caption = words[tail..].join(" ").into();
        }
    }
}

pub fn toggle(cx: &mut App) {
    let e = ears(cx);
    eprintln!("toggle: phase was {:?}", e.read(cx).phase);
    match e.read(cx).phase {
        Phase::Idle | Phase::Copied => start(e, cx),
        Phase::Recording => stop(e, cx),
        Phase::Transcribing => {}
    }
}

fn start(e: Entity<Ears>, cx: &mut App) {
    e.update(cx, |e, cx| {
        e.phase = Phase::Recording;
        e.started = Some(Instant::now());
        e.wave.iter_mut().for_each(|v| *v = 0.0);
        e.caption = "".into();
        e.generation += 1;
        e.ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let go = this
                    .update(cx, |e, cx| {
                        if e.phase != Phase::Recording {
                            return false;
                        }
                        e.on_tick();
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !go {
                    break;
                }
            }
        }));
        e.sync_tray(cx);
        cx.notify();
    });
    ui::overlay::open(cx);
}

fn stop(e: Entity<Ears>, cx: &mut App) {
    e.update(cx, |e, cx| {
        e.phase = Phase::Transcribing;
        e.ticker = None;
        e.sync_tray(cx);
        cx.notify();
        let generation = e.generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            let _ = this.update(cx, |e, cx| {
                if e.generation != generation {
                    return;
                }
                let text: SharedString = if e.caption.is_empty() {
                    "(silence)".into()
                } else {
                    format!("{}.", e.caption).into()
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                e.history.insert(0, text.clone());
                e.last = Some(text.clone());
                e.phase = Phase::Copied;
                eprintln!("phase: Copied ({text})");
                cx.notify();
            });
            cx.background_executor()
                .timer(Duration::from_millis(2000))
                .await;
            let _ = this.update(cx, |e, cx| {
                if e.generation == generation && e.phase == Phase::Copied {
                    e.phase = Phase::Idle;
                    eprintln!("phase: Idle");
                    cx.notify();
                }
            });
        })
        .detach();
    });
    ui::overlay::close(cx);
}

pub fn show_main(cx: &mut App) {
    let e = ears(cx);
    if let Some(h) = e.read(cx).main_window {
        if h.update(cx, |_, w, _| w.activate_window()).is_ok() {
            return;
        }
    }
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(420.), px(460.)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("ears".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(APP_ID.into()),
        window_min_size: Some(size(px(360.), px(380.))),
        ..Default::default()
    };
    let (handle, _) =
        gpui_kit::open_window(opts, cx, |window, cx| cx.new(|cx| ui::main::MainView::new(window, cx)))
            .expect("open main window");
    e.update(cx, |e, _| e.main_window = Some(handle));
}

/// The Lucide icons gpui-kit bundles by default lack `mic`; add our own on top.
struct SpikeAssets;
impl AssetSource for SpikeAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "spike/mic.svg" => include_bytes!("../assets/mic.svg"),
            "spike/x.svg" => include_bytes!("../assets/x.svg"),
            "spike/copy.svg" => include_bytes!("../assets/copy.svg"),
            _ => return gpui_kit::assets::Assets.load(path),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

pub fn init_state(cx: &mut App) -> Entity<Ears> {
    let state = cx.new(|_| Ears {
        phase: Phase::Idle,
        started: None,
        mic: "Built-in Mic".into(),
        wave: vec![0.0; 96],
        caption: "".into(),
        last: None,
        history: vec![],
        server_url: "http://localhost:8000".into(),
        api_key: String::new(),
        instructions: "Fix punctuation and obvious transcription errors.\nKeep the wording.".into(),
        cleanup: true,
        tick: 0,
        generation: 0,
        ticker: None,
        tray: None,
        main_window: None,
        overlay: None,
    });
    cx.set_global(EarsGlobal(state.clone()));
    state
}

fn main() {
    let t0 = Instant::now();
    gpui_kit::application()
        .with_assets(SpikeAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);

            let state = init_state(cx);

            // Tray -> GPUI: menu callbacks run on ksni's thread and push into
            // this channel; a main-thread task drains it.
            let (tx, rx) = async_channel::unbounded();
            match tray::spawn(tx) {
                Ok(h) => state.update(cx, |e, _| e.tray = Some(Arc::new(h))),
                Err(err) => eprintln!("tray unavailable: {err}"),
            }
            cx.spawn(async move |cx| {
                while let Ok(msg) = rx.recv().await {
                    cx.update(|cx| match msg {
                        tray::TrayMsg::Toggle => toggle(cx),
                        tray::TrayMsg::Show => show_main(cx),
                        tray::TrayMsg::Quit => cx.quit(),
                    });
                }
            })
            .detach();

            if std::env::var_os("EARS_SPIKE_HIDDEN").is_none() {
                show_main(cx);
            }
            eprintln!("startup: run() callback done after {:?}", t0.elapsed());
            if let Some(h) = ears(cx).read(cx).main_window {
                let _ = h.update(cx, |_, w, _| {
                    w.on_next_frame(move |_, _| {
                        eprintln!("startup: first frame after {:?}", t0.elapsed())
                    })
                });
            }
        });
}

#[cfg(test)]
mod tests;
