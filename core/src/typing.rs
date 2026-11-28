// Typing the result at the cursor, as if from the keyboard.

use enigo::{Enigo, Keyboard, Settings};

/// Type `text` into the focused window. Best-effort; runs off the async
/// runtime because enigo blocks.
pub async fn type_text(text: String) {
    tokio::task::spawn_blocking(move || {
        if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
            let _ = enigo.text(&text);
        }
    })
    .await
    .ok();
}
