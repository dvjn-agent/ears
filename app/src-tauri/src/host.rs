// The Tauri side of ears-core's seams: core events become the webview's
// events, and the shell and store are Tauri's windows, tray and plugins.

use ears_core::{Event, EventSink, Shell, Store, TranscriptionError};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::{menu::MenuItem, AppHandle, Emitter, LogicalPosition, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_store::StoreExt;

use crate::tray;

const STORE_FILE: &str = "settings.json";
const LIVE_LABEL: &str = "live";

/// What the webview receives for an event: the same shapes the backend sent
/// before the core was split out.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum Payload {
    None(()),
    Text(String),
    Level(f32),
    Seconds(Option<u64>),
    Device(Option<String>),
    Caption { text: String },
    Error { kind: &'static str, message: String },
}

/// The webview event name and payload for a core event.
pub fn webview_event(event: Event) -> (&'static str, Payload) {
    match event {
        Event::Phase(phase) => (
            "recording-state-changed",
            Payload::Text(phase.as_str().to_string()),
        ),
        Event::LiveReset => ("live-reset", Payload::None(())),
        Event::LiveCommit(text) => ("live-commit", Payload::Caption { text }),
        Event::LivePartial(text) => ("live-partial", Payload::Caption { text }),
        Event::LiveError(message) => ("live-error", Payload::Text(message)),
        Event::MicLevel(rms) => ("mic-level", Payload::Level(rms)),
        Event::SilenceCountdown(left) => ("silence-countdown", Payload::Seconds(left)),
        Event::TranscriptionDone(text) => ("transcription-done", Payload::Text(text)),
        Event::TranscriptionError(err) => {
            let (kind, message) = match err {
                TranscriptionError::NoSpeech => ("no-speech", String::new()),
                TranscriptionError::Failed(message) => ("failed", message),
            };
            ("transcription-error", Payload::Error { kind, message })
        }
        Event::NoApiKey => ("error-no-api-key", Payload::None(())),
        Event::MicFailed(message) => ("mic-failed", Payload::Text(message)),
        Event::InputDeviceChanged(id) => ("input-device-changed", Payload::Device(id)),
    }
}

/// The app handle and tray items the core's seams need. The engine is
/// created before Tauri's setup, so the handle is filled in there.
#[derive(Default)]
pub struct TauriHost {
    app: OnceLock<AppHandle>,
    pub last_result_menu_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    pub start_stop_menu_item: Mutex<Option<MenuItem<tauri::Wry>>>,
}

impl TauriHost {
    pub fn attach(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    fn app(&self) -> Option<&AppHandle> {
        self.app.get()
    }
}

impl EventSink for TauriHost {
    fn emit(&self, event: Event) {
        if let Some(app) = self.app() {
            let (name, payload) = webview_event(event);
            let _ = app.emit(name, payload);
        }
    }
}

// Window operations must run on the GTK/main thread on Linux, so these are
// marshalled via run_on_main_thread (the core runs on a tokio worker).
impl Shell for TauriHost {
    fn show_overlay(&self) {
        let Some(app) = self.app() else { return };
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(win) = handle.get_webview_window(LIVE_LABEL) else {
                return;
            };
            let _ = win.show();

            // Pin to bottom-center of the current monitor (best-effort: some
            // Wayland compositors ignore programmatic positioning).
            if let Ok(Some(monitor)) = win.current_monitor() {
                let scale = monitor.scale_factor();
                let screen = monitor.size().to_logical::<f64>(scale);
                if let Ok(size) = win.outer_size() {
                    let w = size.to_logical::<f64>(scale);
                    let x = (screen.width - w.width) / 2.0;
                    let y = screen.height - w.height - 90.0;
                    let _ = win.set_position(LogicalPosition::new(x.max(0.0), y.max(0.0)));
                }
            }
        });
    }

    fn hide_overlay(&self) {
        let Some(app) = self.app() else { return };
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(win) = handle.get_webview_window(LIVE_LABEL) {
                let _ = win.hide();
            }
        });
    }

    fn show_main_window(&self) {
        let Some(app) = self.app() else { return };
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(win) = handle.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        });
    }

    fn set_tray_recording(&self, recording: bool) {
        if let Some(app) = self.app() {
            tray::set_tray_recording(app, self, recording);
        }
    }

    fn set_tray_last_result(&self, text: &str) {
        tray::set_tray_last_result(self, text);
    }

    fn write_clipboard(&self, text: &str) -> Result<(), String> {
        let app = self.app().ok_or("the app is not running")?;
        app.clipboard().write_text(text).map_err(|e| e.to_string())
    }

    fn notify(&self, title: &str, body: &str) {
        if let Some(app) = self.app() {
            let _ = app.notification().builder().title(title).body(body).show();
        }
    }
}

impl Store for TauriHost {
    fn get(&self, key: &str) -> Option<serde_json::Value> {
        self.app()?.store(STORE_FILE).ok()?.get(key)
    }

    fn save_settings(&self, settings: serde_json::Value) {
        let Some(Ok(store)) = self.app().map(|app| app.store(STORE_FILE)) else {
            return;
        };
        store.clear();
        store.set("settings", settings);
        let _ = store.save();
    }

    fn data_dir(&self) -> Option<PathBuf> {
        self.app()?.path().app_data_dir().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ears_core::Phase;

    /// The JSON the webview gets, as `app.emit` serializes it.
    fn json(event: Event) -> (&'static str, String) {
        let (name, payload) = webview_event(event);
        (name, serde_json::to_string(&payload).unwrap())
    }

    #[test]
    fn phases_are_the_state_names() {
        for (phase, name) in [
            (Phase::Idle, "idle"),
            (Phase::Recording, "recording"),
            (Phase::Transcribing, "transcribing"),
            (Phase::Cleaning, "cleaning"),
        ] {
            assert_eq!(
                json(Event::Phase(phase)),
                ("recording-state-changed", format!("\"{name}\""))
            );
        }
    }

    #[test]
    fn payloads_match_what_the_webview_reads() {
        let cases = [
            (Event::LiveReset, "live-reset", "null"),
            (
                Event::LiveCommit("so far".into()),
                "live-commit",
                r#"{"text":"so far"}"#,
            ),
            (
                Event::LivePartial("…".into()),
                "live-partial",
                r#"{"text":"…"}"#,
            ),
            (
                Event::LivePartial(String::new()),
                "live-partial",
                r#"{"text":""}"#,
            ),
            (Event::LiveError("boom".into()), "live-error", r#""boom""#),
            // f32 serializes as f32, exactly as `app.emit("mic-level", rms)` did.
            (Event::MicLevel(0.1), "mic-level", "0.1"),
            (Event::SilenceCountdown(Some(2)), "silence-countdown", "2"),
            (Event::SilenceCountdown(None), "silence-countdown", "null"),
            (
                Event::TranscriptionDone("hi".into()),
                "transcription-done",
                r#""hi""#,
            ),
            (
                Event::TranscriptionError(TranscriptionError::NoSpeech),
                "transcription-error",
                r#"{"kind":"no-speech","message":""}"#,
            ),
            (
                Event::TranscriptionError(TranscriptionError::Failed("down".into())),
                "transcription-error",
                r#"{"kind":"failed","message":"down"}"#,
            ),
            (Event::NoApiKey, "error-no-api-key", "null"),
            (Event::MicFailed("gone".into()), "mic-failed", r#""gone""#),
            (
                Event::InputDeviceChanged(Some("pulse:x".into())),
                "input-device-changed",
                r#""pulse:x""#,
            ),
            (
                Event::InputDeviceChanged(None),
                "input-device-changed",
                "null",
            ),
        ];
        for (event, name, payload) in cases {
            assert_eq!(json(event), (name, payload.to_string()));
        }
    }

    #[test]
    fn payloads_match_the_old_emit_arguments() {
        // What the backend passed to `app.emit` before the split.
        #[derive(Serialize)]
        struct CaptionPayload {
            text: String,
        }
        #[derive(Serialize)]
        struct OldTranscriptionError {
            kind: &'static str,
            message: String,
        }
        fn old<T: Serialize>(v: &T) -> String {
            serde_json::to_string(v).unwrap()
        }
        assert_eq!(json(Event::LiveReset).1, old(&()));
        assert_eq!(json(Event::MicLevel(0.123_456_7)).1, old(&0.123_456_7f32));
        assert_eq!(json(Event::SilenceCountdown(Some(1))).1, old(&Some(1u64)));
        assert_eq!(
            json(Event::LiveCommit("a b".into())).1,
            old(&CaptionPayload { text: "a b".into() })
        );
        assert_eq!(
            json(Event::TranscriptionError(TranscriptionError::Failed(
                "x".into()
            )))
            .1,
            old(&OldTranscriptionError {
                kind: "failed",
                message: "x".into()
            })
        );
        assert_eq!(
            json(Event::InputDeviceChanged(None)).1,
            old(&None::<String>)
        );
    }
}
