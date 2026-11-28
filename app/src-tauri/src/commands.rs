// The webview's commands: thin wrappers over ears-core's Engine.

use ears_core::{mics, Engine, ProviderStatus, Role, Settings, Status};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

type EngineState<'a> = State<'a, Arc<Engine>>;

fn engine(app: &AppHandle) -> Arc<Engine> {
    app.state::<Arc<Engine>>().inner().clone()
}

/// Start or stop a dictation (tray, second instance, `ears toggle`).
pub async fn toggle_recording(app: &AppHandle) -> anyhow::Result<()> {
    engine(app).toggle().await
}

/// Check a saved server, detect its kind, and list its models. The detected
/// kind is cached on the server for the next dictation.
#[tauri::command]
pub async fn check_provider(
    app: AppHandle,
    role: String,
    id: String,
) -> Result<ProviderStatus, String> {
    let role = Role::parse(&role)?;
    engine(&app).check_provider(role, &id).await
}

/// Copy text to the clipboard (History and the Dictate card).
#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_input_devices() -> Vec<mics::Mic> {
    mics::list_async().await
}

/// Pick the microphone from the live overlay. Saves it as the default and
/// restarts a running dictation on it.
#[tauri::command]
pub async fn switch_mic(app: AppHandle, id: Option<String>) -> Result<(), String> {
    engine(&app).switch_mic(id).await
}

#[tauri::command]
pub fn get_settings(engine: EngineState) -> serde_json::Value {
    engine.settings_view()
}

#[tauri::command]
pub fn save_settings(engine: EngineState, settings: Settings) -> Result<(), String> {
    engine.save_settings(settings)
}

#[tauri::command]
pub fn get_status(engine: EngineState) -> Status {
    engine.status()
}

#[tauri::command]
pub fn get_history(engine: EngineState) -> Vec<String> {
    engine.history()
}

#[tauri::command]
pub fn remove_history_item(engine: EngineState, index: usize) {
    engine.remove_history_item(index);
}

#[tauri::command]
pub fn clear_history(engine: EngineState) {
    engine.clear_history();
}

#[tauri::command]
pub async fn cmd_toggle_recording(app: AppHandle) -> Result<(), String> {
    toggle_recording(&app).await.map_err(|e| e.to_string())
}
