// Past dictations, newest first, as a JSON array in `history.json` in the
// app's data directory.

use std::path::Path;

const FILE: &str = "history.json";

/// The saved history, or `None` when there is none or it can't be read.
pub fn load(dir: &Path) -> Option<Vec<String>> {
    let data = std::fs::read_to_string(dir.join(FILE)).ok()?;
    serde_json::from_str(&data).ok()
}

/// Best-effort: a failed write keeps the history in memory only.
pub fn save(dir: &Path, history: &[String]) {
    let _ = std::fs::create_dir_all(dir);
    if let Ok(data) = serde_json::to_string(history) {
        let _ = std::fs::write(dir.join(FILE), data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_the_file() {
        let dir = std::env::temp_dir().join(format!("ears-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir), None);
        save(&dir, &["b".to_string(), "a".to_string()]);
        assert_eq!(
            std::fs::read_to_string(dir.join(FILE)).unwrap(),
            r#"["b","a"]"#
        );
        assert_eq!(load(&dir), Some(vec!["b".to_string(), "a".to_string()]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
