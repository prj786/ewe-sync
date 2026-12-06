//! What only the web page needs: its theme (the DE's look, `ewe-theme show`)
//! and the deep link it takes once mounted. The libewe app has neither: its
//! runtime follows `theme-tokens.json`, and a launch's pane is a message.

use std::sync::Mutex as StdMutex;

use serde_json::{json, Value};
use sync_core::tools::{home, run_tool};
use tauri::{AppHandle, Emitter, Manager};

/// `ewe-sync --pane folders` / `--add-folder <path>` from the command line,
/// held until the window asks for it (the first launch), or sent as an
/// event (a second launch: single-instance forwards argv).
pub struct DeepLink(pub StdMutex<Option<Value>>);

/// Hand a link to the page: stored for `take_deep_link`, and the page is
/// told to come and get it. Stored first because there may be no page yet
/// (the window is built on demand — tray.rs — and its page mounts a moment
/// later); an open page takes it at once, a fresh one on mount, never both.
pub fn deliver(app: &AppHandle, link: Value) {
    if let Ok(mut g) = app.state::<DeepLink>().0.lock() {
        *g = Some(link);
    }
    let _ = app.emit("deep-link", ());
}

#[tauri::command]
pub fn take_deep_link(app: AppHandle) -> Value {
    app.state::<DeepLink>()
        .0
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or(Value::Null)
}

/// The DE's live look (accent, scheme, surface), like Komble reads it.
#[tauri::command]
pub async fn de_prefs() -> Result<Value, String> {
    let p = home().join(".config/quickshell/user-theme.json");
    let Ok(text) = std::fs::read_to_string(&p) else {
        return Ok(Value::Null);
    };
    let j: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if j.is_null() {
        return Ok(Value::Null);
    }
    Ok(json!({
        // "" = the user has never picked one, so the app leaves the theme
        // default from tokens.css in place instead of overriding it
        "accent": j["accent"].as_str().unwrap_or(""),
        "themeName": j["themeName"].as_str().unwrap_or("flock"),
        "colorScheme": j["colorScheme"].as_str().unwrap_or("dark"),
        // The SHAPE half travels too: the front end keys its token injection
        // on this object, and keying on the accent alone meant a corner or
        // density change moved the shell and stopped at the app boundary.
        "themeCorner": j["themeCorner"].as_str().unwrap_or(""),
        "themeDensity": j["themeDensity"].as_str().unwrap_or(""),
        "themeStroke": j["themeStroke"].as_str().unwrap_or(""),
        "neutralTint": j["neutralTint"].as_i64().unwrap_or(-1),
        // the whole file too: the scheme, look presets and accessibility
        // modes ride in it as well, and the front end keys its theme
        // refresh on all of it (lib/theme.js watchTheme)
        "raw": j.clone(),
    }))
}

/// The generated tokens for one look, straight from `ewe-theme show` — which
/// reads ewe-theme.conf, the single source of truth for every colour and shape
/// in ewe. The app compiles design/tokens.css in as a fallback, so this is
/// what lets an edit to the conf land WITHOUT rebuilding the app: the values
/// are re-injected as CSS custom properties when the window regains focus.
/// The generator is reused rather than reimplemented here, so the mapping
/// (hover = "invert" -> --btn-hover-*, and the rest) exists in exactly one
/// place.
#[tauri::command]
pub async fn theme_tokens(theme: String) -> Result<Value, String> {
    if theme.is_empty()
        || theme.len() > 64
        || !theme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("bad theme name".into());
    }
    Ok(run_tool("ewe-theme", &["show", theme.as_str()], None, &[])
        .await?
        .json)
}
