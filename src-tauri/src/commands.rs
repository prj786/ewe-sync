//! The page's commands: thin wrappers over `ewe-sync-core` (crates/sync-core),
//! with the names and argument names the page has always invoked (lib/api.js).
//! Every one of them was a `#[tauri::command]` in the module the core took over.

use std::sync::Arc;

use serde_json::Value;
use sync_core::accounts::MailExtra;
use sync_core::folders::Pair;
use sync_core::{accounts, cloud, folders, overview, Service};
use tauri::State;

type Svc<'a> = State<'a, Arc<Service>>;

// ── account (ewe-cloud) ─────────────────────────────────────────────────────

#[tauri::command]
pub async fn cloud_status(svc: Svc<'_>) -> Result<Value, String> {
    cloud::cloud_status(&svc.bar).await
}

#[tauri::command]
pub async fn cloud_login(
    svc: Svc<'_>,
    server: String,
    user: Option<String>,
    password: Option<String>,
) -> Result<Value, String> {
    cloud::cloud_login(&svc.emit, server, user, password).await
}

#[tauri::command]
pub async fn cloud_logout() -> Result<Value, String> {
    cloud::cloud_logout().await
}

#[tauri::command]
pub async fn cloud_avatar() -> Result<Value, String> {
    cloud::cloud_avatar().await
}

#[tauri::command]
pub async fn keyring_reset() -> Result<Value, String> {
    cloud::keyring_reset().await
}

#[tauri::command]
pub async fn session_logout() -> Result<(), String> {
    cloud::session_logout().await
}

// ── the one file (ewe-conf) ─────────────────────────────────────────────────

#[tauri::command]
pub async fn conf_sync_status(svc: Svc<'_>) -> Result<Value, String> {
    cloud::conf_sync_status(&svc.bar).await
}

#[tauri::command]
pub async fn conf_push(force: Option<bool>) -> Result<Value, String> {
    cloud::conf_push(force).await
}

#[tauri::command]
pub async fn conf_restore() -> Result<Value, String> {
    cloud::conf_restore().await
}

#[tauri::command]
pub async fn conf_get_cmd(key: String) -> Result<Value, String> {
    cloud::conf_get_cmd(key).await
}

#[tauri::command]
pub async fn conf_set_cmd(key: String, value: Value) -> Result<(), String> {
    cloud::conf_set_cmd(key, value).await
}

#[tauri::command]
pub async fn shell_poke_cmd(verb: String) -> Result<(), String> {
    cloud::shell_poke_cmd(verb).await
}

// ── machines ────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn machines_list() -> Result<Value, String> {
    cloud::machines_list().await
}

#[tauri::command]
pub async fn machines_write() -> Result<(), String> {
    cloud::machines_write().await
}

#[tauri::command]
pub fn this_machine() -> Value {
    cloud::this_machine()
}

// ── folders (the runner) ────────────────────────────────────────────────────

#[tauri::command]
pub async fn folders_list(svc: Svc<'_>) -> Result<Value, String> {
    folders::folders_list(&svc.runner).await
}

#[tauri::command]
pub async fn folders_set(svc: Svc<'_>, pairs: Vec<Pair>) -> Result<Value, String> {
    folders::folders_set(&svc.runner, pairs).await
}

#[tauri::command]
pub async fn folders_run(svc: Svc<'_>, key: String) -> Result<Value, String> {
    folders::folders_run(&svc.runner, key).await
}

#[tauri::command]
pub async fn folders_run_all(svc: Svc<'_>) -> Result<Value, String> {
    folders::folders_run_all(&svc.runner).await
}

#[tauri::command]
pub async fn folders_local_override(
    svc: Svc<'_>,
    key: String,
    local: Option<String>,
) -> Result<Value, String> {
    folders::folders_local_override(&svc.runner, key, local).await
}

#[tauri::command]
pub async fn folders_resolve(
    svc: Svc<'_>,
    key: String,
    path: String,
    keep: String,
) -> Result<Value, String> {
    folders::folders_resolve(&svc.runner, key, path, keep).await
}

#[tauri::command]
pub async fn folders_pause(svc: Svc<'_>, key: String, paused: bool) -> Result<Value, String> {
    folders::folders_pause(&svc.runner, key, paused).await
}

#[tauri::command]
pub async fn folders_takeover(svc: Svc<'_>) -> Result<Value, String> {
    folders::folders_takeover(&svc.runner).await
}

#[tauri::command]
pub async fn folders_suggest(svc: Svc<'_>) -> Result<Value, String> {
    folders::folders_suggest(&svc.runner).await
}

#[tauri::command]
pub async fn folder_size(path: String) -> Result<Value, String> {
    folders::folder_size(path).await
}

#[tauri::command]
pub async fn remote_list(svc: Svc<'_>, path: String) -> Result<Value, String> {
    folders::remote_list(&svc.runner, path).await
}

#[tauri::command]
pub async fn folder_open(svc: Svc<'_>, path: String) -> Result<(), String> {
    folders::folder_open(&svc.runner, path).await
}

// ── everything the account carries (overview) ──────────────────────────────

#[tauri::command]
pub async fn browser_status() -> Result<Value, String> {
    overview::browser_status().await
}

#[tauri::command]
pub async fn safe_status() -> Result<Value, String> {
    overview::safe_status().await
}

#[tauri::command]
pub fn open_safe() -> Result<(), String> {
    overview::open_safe()
}

#[tauri::command]
pub async fn sync_everything(svc: Svc<'_>) -> Result<Value, String> {
    overview::sync_everything(&svc).await
}

#[tauri::command]
pub async fn restore_preview(svc: Svc<'_>) -> Result<Value, String> {
    overview::restore_preview(&svc.runner).await
}

#[tauri::command]
pub async fn restore_everything(svc: Svc<'_>) -> Result<Value, String> {
    overview::restore_everything(&svc).await
}

#[tauri::command]
pub async fn after_sign_in(svc: Svc<'_>) -> Result<(), String> {
    overview::after_sign_in(&svc).await
}

#[tauri::command]
pub async fn after_sign_out(svc: Svc<'_>) -> Result<(), String> {
    overview::after_sign_out(&svc).await
}

// ── the other accounts (mail, Google) ───────────────────────────────────────

#[tauri::command]
pub async fn mail_status() -> Result<Value, String> {
    accounts::mail_status().await
}

#[tauri::command]
pub async fn mail_login(
    host: String,
    port: u16,
    user: String,
    password: String,
    starttls: Option<bool>,
    extra: Option<MailExtra>,
) -> Result<Value, String> {
    accounts::mail_login(host, port, user, password, starttls, extra).await
}

#[tauri::command]
pub async fn mail_logout(id: Option<String>) -> Result<Value, String> {
    accounts::mail_logout(id).await
}

#[tauri::command]
pub async fn mail_unseen() -> Result<Value, String> {
    accounts::mail_unseen().await
}

#[tauri::command]
pub async fn mail_accounts() -> Result<Value, String> {
    accounts::mail_accounts().await
}

#[tauri::command]
pub async fn mail_autoconfig(email: String) -> Result<Value, String> {
    accounts::mail_autoconfig(email).await
}

#[tauri::command]
pub async fn mail_set_name(id: String, name: String) -> Result<Value, String> {
    accounts::mail_set_name(id, name).await
}

#[tauri::command]
pub async fn google_client_info() -> Result<Value, String> {
    accounts::google_client_info().await
}

#[tauri::command]
pub async fn google_status() -> Result<Value, String> {
    accounts::google_status().await
}

#[tauri::command]
pub async fn google_login(svc: Svc<'_>) -> Result<Value, String> {
    accounts::google_login(&svc.emit).await
}

#[tauri::command]
pub async fn google_logout() -> Result<Value, String> {
    accounts::google_logout().await
}
